//! Windows monitor control.
//!
//! The display list comes straight from the Windows display manager (the CCD API,
//! `QueryDisplayConfig`). That is the authoritative view of the desktop: every attached
//! monitor appears, whether it is currently switched on or not, with its EDID name,
//! desktop rectangle and rotation.
//!
//! Switching is target based as well:
//!
//! * switching off removes the monitor's path from the supplied configuration
//!   (`SetDisplayConfig`), with a GDI fallback for reluctant drivers;
//! * before that, the exact source/target mode is stored, so switching on replays the
//!   same mode, rotation and position for that specific monitor.
//!
//! Nothing identifies a monitor by its transient `\\.\DISPLAYn` name when switching back
//! on: Windows reassigns those names as the topology changes, and replaying a mode on a
//! reused name can put the wrong mode on the wrong monitor.

use std::collections::HashMap;
use std::mem::{size_of, zeroed};
use std::sync::Mutex;
use std::thread::sleep;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use windows::core::PCWSTR;
use windows::Win32::Devices::Display::{
    DisplayConfigGetDeviceInfo, QueryDisplayConfig, SetDisplayConfig, DISPLAYCONFIG_2DREGION,
    DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
    DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE, DISPLAYCONFIG_PATH_INFO,
    DISPLAYCONFIG_PIXELFORMAT, DISPLAYCONFIG_RATIONAL, DISPLAYCONFIG_ROTATION,
    DISPLAYCONFIG_SCALING, DISPLAYCONFIG_SCANLINE_ORDERING, DISPLAYCONFIG_SOURCE_DEVICE_NAME,
    DISPLAYCONFIG_SOURCE_MODE, DISPLAYCONFIG_TARGET_DEVICE_NAME, DISPLAYCONFIG_TARGET_MODE,
    DISPLAYCONFIG_VIDEO_SIGNAL_INFO, QDC_ALL_PATHS, SDC_ALLOW_CHANGES, SDC_APPLY,
    SDC_SAVE_TO_DATABASE, SDC_USE_SUPPLIED_DISPLAY_CONFIG,
};
use windows::Win32::Foundation::POINTL;
use windows::Win32::Graphics::Gdi::{
    ChangeDisplaySettingsExW, CDS_NORESET, CDS_TYPE, CDS_UPDATEREGISTRY, DEVMODEW, DM_PELSHEIGHT,
    DM_PELSWIDTH, DM_POSITION,
};

use super::{Display, DisplayControl, DisplayError, Result};

const DISP_CHANGE_SUCCESSFUL: i32 = 0;
const ERROR_INSUFFICIENT_BUFFER: u32 = 122;
/// `DISPLAYCONFIG_PATH_ACTIVE`
const PATH_ACTIVE: u32 = 0x1;
/// `DISPLAYCONFIG_PATH_MODE_IDX_INVALID`
const MODE_IDX_INVALID: u32 = 0xFFFF_FFFF;
/// How long Windows gets to make a display change visible.
const CHANGE_TIMEOUT: Duration = Duration::from_secs(3);

pub struct WindowsDisplays {
    /// The exact mode a monitor was using when it was last switched off.
    saved: Mutex<HashMap<String, SavedMode>>,
}

/// One physical monitor, as reported by the Windows display manager.
#[derive(Debug, Clone)]
struct CcdTarget {
    key: TargetKey,
    /// Monitor interface path; stable and unique, used as [`Display::id`].
    id: String,
    name: String,
    available: bool,
    active: bool,
    /// GDI device name of the active source (e.g. `\\.\DISPLAY2`), empty while off.
    source: String,
    /// Visible desktop rectangle (rotation already applied).
    width: u32,
    height: u32,
    x: i32,
    y: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TargetKey {
    adapter_low: u32,
    adapter_high: i32,
    id: u32,
}

impl CcdTarget {
    /// The primary display is the one whose desktop rectangle starts at (0, 0).
    fn is_primary(&self) -> bool {
        self.active && self.x == 0 && self.y == 0
    }
}

/// The exact mode and desktop position a monitor had when it was last switched off.
///
/// The first group of fields is the CCD mode (source desktop rectangle and target signal).
/// The last group only exists in state files written before the CCD switch and is used to
/// migrate them: such an entry has no signal information (`active_cx == 0`).
#[derive(Debug, Clone, Serialize, Deserialize)]
struct SavedMode {
    id: String,
    #[serde(default)]
    name: String,
    /// Desktop rectangle (source mode).
    #[serde(default)]
    source_width: u32,
    #[serde(default)]
    source_height: u32,
    #[serde(default)]
    pixel_format: i32,
    /// Path settings.
    #[serde(default)]
    rotation: i32,
    #[serde(default)]
    scaling: i32,
    /// Signal (target mode).
    #[serde(default)]
    pixel_rate: u64,
    #[serde(default)]
    hsync_num: u32,
    #[serde(default)]
    hsync_den: u32,
    #[serde(default)]
    vsync_num: u32,
    #[serde(default)]
    vsync_den: u32,
    #[serde(default)]
    active_cx: u32,
    #[serde(default)]
    active_cy: u32,
    #[serde(default)]
    total_cx: u32,
    #[serde(default)]
    total_cy: u32,
    #[serde(default)]
    video_standard: u32,
    #[serde(default)]
    scanline: i32,
    /// Legacy fields from the GDI-based versions.
    #[serde(default)]
    width: u32,
    #[serde(default)]
    height: u32,
    #[serde(default)]
    x: i32,
    #[serde(default)]
    y: i32,
    #[serde(default)]
    orientation: u32,
    #[serde(default)]
    device: String,
}

impl SavedMode {
    fn is_legacy(&self) -> bool {
        self.active_cx == 0 || self.source_width == 0
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct SavedModesFile {
    #[serde(default, rename = "display", alias = "displays")]
    displays: Vec<SavedMode>,
}

impl WindowsDisplays {
    pub fn new() -> Self {
        Self {
            saved: Mutex::new(load_saved_modes()),
        }
    }

    fn saved_mode(&self, id: &str, name: &str) -> Option<SavedMode> {
        let map = self.saved.lock().ok()?;
        if let Some(mode) = map.get(id) {
            return Some(mode.clone());
        }
        // Migrate entries written by older versions, which used different ids.
        let mut matches = map
            .values()
            .filter(|mode| mode.name.eq_ignore_ascii_case(name));
        let first = matches.next()?;
        if matches.next().is_none() {
            Some(first.clone())
        } else {
            None
        }
    }

    fn remember_mode(&self, saved: SavedMode) {
        if let Ok(mut map) = self.saved.lock() {
            // Keep one entry per monitor name: drop the migrated/older id variant.
            map.retain(|existing_id, existing| {
                existing_id == &saved.id || !existing.name.eq_ignore_ascii_case(&saved.name)
            });
            map.insert(saved.id.clone(), saved);
            persist_saved_modes(&map);
        }
    }

    /// Every attached monitor, as the Windows display manager sees it.
    fn snapshot(&self) -> Result<Vec<CcdTarget>> {
        let (paths, modes) = query_all_paths()?;
        let mut targets: Vec<CcdTarget> = Vec::new();

        for path in &paths {
            let name = target_name(path);
            if name.trim().is_empty() {
                continue; // pseudo targets such as "WinDisc"
            }
            let key = TargetKey {
                adapter_low: path.targetInfo.adapterId.LowPart,
                adapter_high: path.targetInfo.adapterId.HighPart,
                id: path.targetInfo.id,
            };
            let index = match targets.iter().position(|entry| entry.key == key) {
                Some(index) => index,
                None => {
                    targets.push(CcdTarget {
                        key,
                        id: target_path(path),
                        name: name.trim().to_string(),
                        available: false,
                        active: false,
                        source: String::new(),
                        width: 0,
                        height: 0,
                        x: 0,
                        y: 0,
                    });
                    targets.len() - 1
                }
            };
            let target = &mut targets[index];
            target.available |= path.targetInfo.targetAvailable.as_bool();

            if path.flags & PATH_ACTIVE == 0 {
                continue;
            }
            target.active = true;
            let source = source_name(path);
            if !source.is_empty() {
                target.source = source;
            }
            if let Some((width, height, x, y)) = source_geometry(path, &modes) {
                // Source modes are pre-rotation; the desktop rectangle is what the user sees.
                let rotated = matches!(path.targetInfo.rotation.0, 2 | 4);
                target.width = if rotated { height } else { width };
                target.height = if rotated { width } else { height };
                target.x = x;
                target.y = y;
            }
        }

        targets.retain(|target| target.available);
        targets.sort_by_key(|target| (!target.is_primary(), target.x, target.y));
        Ok(targets)
    }

    fn target(&self, id: &str) -> Option<CcdTarget> {
        self.snapshot()
            .ok()?
            .into_iter()
            .find(|target| target.id == id)
    }

    fn is_on(&self, id: &str) -> bool {
        self.snapshot()
            .map(|targets| {
                targets
                    .iter()
                    .any(|target| target.id == id && target.active)
            })
            .unwrap_or(false)
    }

    fn wait_for_state(&self, id: &str, enabled: bool) -> bool {
        let deadline = Instant::now() + CHANGE_TIMEOUT;
        loop {
            if self.is_on(id) == enabled {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            sleep(Duration::from_millis(120));
        }
    }

    /// Read the active mode of a monitor from the display manager.
    fn capture_mode(&self, id: &str, name: &str) -> Option<SavedMode> {
        let (paths, modes) = query_all_paths().ok()?;
        let path = paths
            .iter()
            .find(|path| path.flags & PATH_ACTIVE != 0 && target_path(path) == id)?;
        let source = source_mode(path, &modes)?;
        let signal = target_mode(path, &modes)?;

        Some(SavedMode {
            id: id.to_string(),
            name: name.to_string(),
            source_width: source.width,
            source_height: source.height,
            pixel_format: source.pixelFormat.0,
            rotation: path.targetInfo.rotation.0,
            scaling: path.targetInfo.scaling.0,
            pixel_rate: signal.pixelRate,
            hsync_num: signal.hSyncFreq.Numerator,
            hsync_den: signal.hSyncFreq.Denominator,
            vsync_num: signal.vSyncFreq.Numerator,
            vsync_den: signal.vSyncFreq.Denominator,
            active_cx: signal.activeSize.cx,
            active_cy: signal.activeSize.cy,
            total_cx: signal.totalSize.cx,
            total_cy: signal.totalSize.cy,
            video_standard: unsafe { signal.Anonymous.videoStandard },
            scanline: signal.scanLineOrdering.0,
            width: source.width,
            height: source.height,
            x: source.position.x,
            y: source.position.y,
            orientation: 0,
            device: String::new(),
        })
    }

    /// Detach a monitor by removing its path from the supplied configuration.
    fn disable_ccd(&self, id: &str) -> Result<()> {
        let (paths, modes) = query_all_paths()?;
        let mut supplied: Vec<DISPLAYCONFIG_PATH_INFO> = Vec::new();
        let mut active_source = String::new();
        let mut found = false;

        for path in &paths {
            if path.flags & PATH_ACTIVE == 0 {
                continue;
            }
            if target_path(path) == id {
                found = true;
                active_source = source_name(path);
                continue;
            }
            supplied.push(*path);
        }
        if !found {
            return Ok(()); // already off
        }

        let status = unsafe {
            SetDisplayConfig(
                Some(&supplied),
                Some(&modes),
                SDC_USE_SUPPLIED_DISPLAY_CONFIG | SDC_APPLY | SDC_SAVE_TO_DATABASE,
            )
        };
        if status == 0 && self.wait_for_state(id, false) {
            return Ok(());
        }

        // Fallback for drivers that insist on the legacy detach: the monitor is active,
        // so its source name is unambiguous right now.
        log::debug!("SetDisplayConfig could not disable the display (error {status}); using GDI");
        self.disable_gdi(&active_source)
    }

    fn disable_gdi(&self, source: &str) -> Result<()> {
        if source.is_empty() {
            return Err(DisplayError::new("could not determine the display device"));
        }
        let name = wide(source);
        let mut mode: DEVMODEW = unsafe { zeroed() };
        mode.dmSize = size_of::<DEVMODEW>() as u16;
        mode.dmFields = DM_POSITION | DM_PELSWIDTH | DM_PELSHEIGHT;
        mode.dmPelsWidth = 0;
        mode.dmPelsHeight = 0;
        let status = unsafe {
            ChangeDisplaySettingsExW(
                PCWSTR(name.as_ptr()),
                Some(&mode),
                None,
                CDS_UPDATEREGISTRY | CDS_NORESET,
                None,
            )
        }
        .0;
        if status != DISP_CHANGE_SUCCESSFUL {
            return Err(DisplayError::new(format!(
                "Windows refused to switch the display off ({})",
                describe(status)
            )));
        }
        apply()
    }

    /// Switch a monitor on by replaying its saved CCD mode for that specific target.
    fn enable_ccd_exact(&self, id: &str, saved: &SavedMode) -> Result<()> {
        let (paths, mut modes) = query_all_paths()?;
        let mut supplied: Vec<DISPLAYCONFIG_PATH_INFO> = Vec::new();
        let mut active_sources: Vec<(u32, i32, u32)> = Vec::new();
        let mut candidate: Option<DISPLAYCONFIG_PATH_INFO> = None;

        for path in &paths {
            let source_key = (
                path.sourceInfo.adapterId.LowPart,
                path.sourceInfo.adapterId.HighPart,
                path.sourceInfo.id,
            );
            if path.flags & PATH_ACTIVE != 0 {
                supplied.push(*path);
                active_sources.push(source_key);
                continue;
            }
            if target_path(path) == id && path.targetInfo.targetAvailable.as_bool() {
                candidate = choose_candidate(candidate, *path, &active_sources);
            }
        }
        let Some(mut chosen) = candidate else {
            return Err(DisplayError::new(
                "the display manager does not offer a free source for this monitor",
            ));
        };

        // Source (desktop) mode.
        let mut source_entry: DISPLAYCONFIG_MODE_INFO = unsafe { zeroed() };
        source_entry.infoType = DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE;
        source_entry.id = chosen.sourceInfo.id;
        source_entry.adapterId = chosen.sourceInfo.adapterId;
        source_entry.Anonymous.sourceMode = DISPLAYCONFIG_SOURCE_MODE {
            width: saved.source_width,
            height: saved.source_height,
            pixelFormat: DISPLAYCONFIG_PIXELFORMAT(saved.pixel_format),
            position: POINTL {
                x: saved.x,
                y: saved.y,
            },
        };
        modes.push(source_entry);
        let source_index = (modes.len() - 1) as u32;

        // Target (signal) mode.
        let mut target_entry: DISPLAYCONFIG_MODE_INFO = unsafe { zeroed() };
        target_entry.infoType =
            windows::Win32::Devices::Display::DISPLAYCONFIG_MODE_INFO_TYPE_TARGET;
        target_entry.id = chosen.targetInfo.id;
        target_entry.adapterId = chosen.targetInfo.adapterId;
        let mut signal: DISPLAYCONFIG_VIDEO_SIGNAL_INFO = unsafe { zeroed() };
        signal.pixelRate = saved.pixel_rate;
        signal.hSyncFreq = DISPLAYCONFIG_RATIONAL {
            Numerator: saved.hsync_num,
            Denominator: saved.hsync_den,
        };
        signal.vSyncFreq = DISPLAYCONFIG_RATIONAL {
            Numerator: saved.vsync_num,
            Denominator: saved.vsync_den,
        };
        signal.activeSize = DISPLAYCONFIG_2DREGION {
            cx: saved.active_cx,
            cy: saved.active_cy,
        };
        signal.totalSize = DISPLAYCONFIG_2DREGION {
            cx: saved.total_cx,
            cy: saved.total_cy,
        };
        signal.Anonymous.videoStandard = saved.video_standard;
        signal.scanLineOrdering = DISPLAYCONFIG_SCANLINE_ORDERING(saved.scanline);
        target_entry.Anonymous.targetMode = DISPLAYCONFIG_TARGET_MODE {
            targetVideoSignalInfo: signal,
        };
        modes.push(target_entry);
        let target_index = (modes.len() - 1) as u32;

        chosen.flags |= PATH_ACTIVE;
        chosen.sourceInfo.Anonymous.modeInfoIdx = source_index;
        chosen.targetInfo.Anonymous.modeInfoIdx = target_index;
        if saved.rotation != 0 {
            chosen.targetInfo.rotation = DISPLAYCONFIG_ROTATION(saved.rotation);
        }
        if saved.scaling != 0 {
            chosen.targetInfo.scaling = DISPLAYCONFIG_SCALING(saved.scaling);
        }
        supplied.push(chosen);

        let status = unsafe {
            SetDisplayConfig(
                Some(&supplied),
                Some(&modes),
                SDC_USE_SUPPLIED_DISPLAY_CONFIG
                    | SDC_ALLOW_CHANGES
                    | SDC_APPLY
                    | SDC_SAVE_TO_DATABASE,
            )
        };
        if status != 0 {
            return Err(DisplayError::new(format!(
                "the display manager could not restore the saved mode (error {status})"
            )));
        }
        Ok(())
    }

    /// Switch a monitor on and let Windows pick a preferred mode.
    fn enable_ccd_preferred(&self, id: &str) -> Result<()> {
        let (paths, modes) = query_all_paths()?;
        let mut supplied: Vec<DISPLAYCONFIG_PATH_INFO> = Vec::new();
        let mut active_sources: Vec<(u32, i32, u32)> = Vec::new();
        let mut candidate: Option<DISPLAYCONFIG_PATH_INFO> = None;

        for path in &paths {
            let source_key = (
                path.sourceInfo.adapterId.LowPart,
                path.sourceInfo.adapterId.HighPart,
                path.sourceInfo.id,
            );
            if path.flags & PATH_ACTIVE != 0 {
                supplied.push(*path);
                active_sources.push(source_key);
                continue;
            }
            if target_path(path) == id && path.targetInfo.targetAvailable.as_bool() {
                candidate = choose_candidate(candidate, *path, &active_sources);
            }
        }

        let Some(mut chosen) = candidate else {
            return Err(DisplayError::new(
                "the display manager does not offer a free source for this monitor",
            ));
        };
        chosen.flags |= PATH_ACTIVE;
        chosen.sourceInfo.Anonymous.modeInfoIdx = MODE_IDX_INVALID;
        chosen.targetInfo.Anonymous.modeInfoIdx = MODE_IDX_INVALID;
        supplied.push(chosen);

        let status = unsafe {
            SetDisplayConfig(
                Some(&supplied),
                Some(&modes),
                SDC_USE_SUPPLIED_DISPLAY_CONFIG
                    | SDC_ALLOW_CHANGES
                    | SDC_APPLY
                    | SDC_SAVE_TO_DATABASE,
            )
        };
        if status != 0 {
            return Err(DisplayError::new(format!(
                "the display manager could not switch the display on (error {status})"
            )));
        }
        Ok(())
    }

    /// After activating a monitor with a legacy state entry, restore its rotation and
    /// position. The signal mode is left at the driver preferred mode.
    fn apply_legacy_geometry(&self, id: &str, saved: &SavedMode) -> Result<()> {
        let (mut paths, mut modes) = query_all_paths()?;
        let Some(index) = paths
            .iter()
            .position(|path| path.flags & PATH_ACTIVE != 0 && target_path(path) == id)
        else {
            return Err(DisplayError::new("the display did not become active"));
        };

        let Some(source) = source_mode(&paths[index], &modes) else {
            return Err(DisplayError::new("the display has no source mode"));
        };
        let mut entry: DISPLAYCONFIG_MODE_INFO = unsafe { zeroed() };
        entry.infoType = DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE;
        entry.id = paths[index].sourceInfo.id;
        entry.adapterId = paths[index].sourceInfo.adapterId;
        entry.Anonymous.sourceMode = DISPLAYCONFIG_SOURCE_MODE {
            width: source.width,
            height: source.height,
            pixelFormat: source.pixelFormat,
            position: POINTL {
                x: saved.x,
                y: saved.y,
            },
        };
        modes.push(entry);
        paths[index].sourceInfo.Anonymous.modeInfoIdx = (modes.len() - 1) as u32;
        paths[index].targetInfo.rotation =
            DISPLAYCONFIG_ROTATION(rotation_from_orientation(saved.orientation));

        let supplied: Vec<DISPLAYCONFIG_PATH_INFO> = paths
            .iter()
            .filter(|path| path.flags & PATH_ACTIVE != 0)
            .cloned()
            .collect();
        let status = unsafe {
            SetDisplayConfig(
                Some(&supplied),
                Some(&modes),
                SDC_USE_SUPPLIED_DISPLAY_CONFIG
                    | SDC_ALLOW_CHANGES
                    | SDC_APPLY
                    | SDC_SAVE_TO_DATABASE,
            )
        };
        if status != 0 {
            return Err(DisplayError::new(format!(
                "the display manager could not restore the position (error {status})"
            )));
        }
        Ok(())
    }
}

fn rotation_from_orientation(orientation: u32) -> i32 {
    match orientation {
        1 => 2, // 90°
        2 => 3, // 180°
        3 => 4, // 270°
        _ => 1, // identity
    }
}

fn choose_candidate(
    current: Option<DISPLAYCONFIG_PATH_INFO>,
    candidate: DISPLAYCONFIG_PATH_INFO,
    active_sources: &[(u32, i32, u32)],
) -> Option<DISPLAYCONFIG_PATH_INFO> {
    let key = (
        candidate.sourceInfo.adapterId.LowPart,
        candidate.sourceInfo.adapterId.HighPart,
        candidate.sourceInfo.id,
    );
    // Prefer a path whose source is not already driving another display.
    if !active_sources.contains(&key) {
        return Some(candidate);
    }
    current.or(Some(candidate))
}

/// Query the full display configuration (active and inactive paths).
fn query_all_paths() -> Result<(Vec<DISPLAYCONFIG_PATH_INFO>, Vec<DISPLAYCONFIG_MODE_INFO>)> {
    let mut capacity = 32u32;
    for _ in 0..4 {
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); capacity as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); capacity as usize];
        let mut path_count = capacity;
        let mut mode_count = capacity;
        let status = unsafe {
            QueryDisplayConfig(
                QDC_ALL_PATHS,
                &mut path_count,
                paths.as_mut_ptr(),
                &mut mode_count,
                modes.as_mut_ptr(),
                None,
            )
        };
        if status.0 == 0 {
            paths.truncate(path_count as usize);
            modes.truncate(mode_count as usize);
            return Ok((paths, modes));
        }
        if status.0 != ERROR_INSUFFICIENT_BUFFER {
            return Err(DisplayError::new(format!(
                "the Windows display manager could not be queried (error {})",
                status.0
            )));
        }
        capacity *= 4;
    }
    Err(DisplayError::new(
        "the Windows display manager returned too many display paths",
    ))
}

fn target_name(path: &DISPLAYCONFIG_PATH_INFO) -> String {
    let mut target: DISPLAYCONFIG_TARGET_DEVICE_NAME = unsafe { zeroed() };
    target.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
    target.header.size = size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
    target.header.adapterId = path.targetInfo.adapterId;
    target.header.id = path.targetInfo.id;
    if unsafe { DisplayConfigGetDeviceInfo(&mut target.header) } != 0 {
        return String::new();
    }
    utf16(&target.monitorFriendlyDeviceName)
}

fn target_path(path: &DISPLAYCONFIG_PATH_INFO) -> String {
    let mut target: DISPLAYCONFIG_TARGET_DEVICE_NAME = unsafe { zeroed() };
    target.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
    target.header.size = size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
    target.header.adapterId = path.targetInfo.adapterId;
    target.header.id = path.targetInfo.id;
    if unsafe { DisplayConfigGetDeviceInfo(&mut target.header) } == 0 {
        let path = utf16(&target.monitorDevicePath);
        if !path.trim().is_empty() {
            return path.trim().to_string();
        }
    }
    format!(
        "display:{}-{}",
        path.targetInfo.adapterId.LowPart, path.targetInfo.id
    )
}

fn source_name(path: &DISPLAYCONFIG_PATH_INFO) -> String {
    let mut source: DISPLAYCONFIG_SOURCE_DEVICE_NAME = unsafe { zeroed() };
    source.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
    source.header.size = size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32;
    source.header.adapterId = path.sourceInfo.adapterId;
    source.header.id = path.sourceInfo.id;
    if unsafe { DisplayConfigGetDeviceInfo(&mut source.header) } != 0 {
        return String::new();
    }
    utf16(&source.viewGdiDeviceName)
}

fn mode_index(raw: u32) -> Option<usize> {
    if raw == MODE_IDX_INVALID {
        return None;
    }
    // Virtual-mode aware indexes keep flags in the high bits; the index is in the low 16.
    Some((raw & 0xFFFF) as usize)
}

fn source_mode(
    path: &DISPLAYCONFIG_PATH_INFO,
    modes: &[DISPLAYCONFIG_MODE_INFO],
) -> Option<DISPLAYCONFIG_SOURCE_MODE> {
    let index = mode_index(unsafe { path.sourceInfo.Anonymous.modeInfoIdx })?;
    let mode = modes.get(index)?;
    if mode.infoType != DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE {
        return None;
    }
    Some(unsafe { mode.Anonymous.sourceMode })
}

fn target_mode(
    path: &DISPLAYCONFIG_PATH_INFO,
    modes: &[DISPLAYCONFIG_MODE_INFO],
) -> Option<DISPLAYCONFIG_VIDEO_SIGNAL_INFO> {
    let index = mode_index(unsafe { path.targetInfo.Anonymous.modeInfoIdx })?;
    let mode = modes.get(index)?;
    if mode.infoType != windows::Win32::Devices::Display::DISPLAYCONFIG_MODE_INFO_TYPE_TARGET {
        return None;
    }
    Some(unsafe { mode.Anonymous.targetMode }.targetVideoSignalInfo)
}

/// Width, height and position of the desktop rectangle driven by this path.
fn source_geometry(
    path: &DISPLAYCONFIG_PATH_INFO,
    modes: &[DISPLAYCONFIG_MODE_INFO],
) -> Option<(u32, u32, i32, i32)> {
    let mode = source_mode(path, modes)?;
    Some((mode.width, mode.height, mode.position.x, mode.position.y))
}

fn apply() -> Result<()> {
    let status = unsafe { ChangeDisplaySettingsExW(PCWSTR::null(), None, None, CDS_TYPE(0), None) };
    if status.0 == DISP_CHANGE_SUCCESSFUL {
        Ok(())
    } else {
        Err(DisplayError::new(format!(
            "Windows could not apply the display change ({})",
            describe(status.0)
        )))
    }
}

fn describe(status: i32) -> String {
    let text = match status {
        1 => "the change will take effect after a restart",
        -1 => "general failure",
        -2 => "the graphics mode is not supported",
        -3 => "the display driver could not update the registry",
        -4 => "invalid flags",
        -5 => "invalid parameters",
        -6 => "the change is not compatible with a DualView configuration",
        -7 => "the requested mode is not available",
        _ => "unknown error",
    };
    format!("code {status}: {text}")
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

fn utf16(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}

fn state_path() -> std::path::PathBuf {
    crate::paths::state_dir().join("display-modes.toml")
}

fn load_saved_modes() -> HashMap<String, SavedMode> {
    let path = state_path();
    let Ok(text) = std::fs::read_to_string(&path) else {
        return HashMap::new();
    };
    match toml::from_str::<SavedModesFile>(&text) {
        Ok(file) => file
            .displays
            .into_iter()
            .map(|mode| (mode.id.clone(), mode))
            .collect(),
        Err(err) => {
            log::warn!("could not parse {}: {err}", path.display());
            HashMap::new()
        }
    }
}

fn persist_saved_modes(modes: &HashMap<String, SavedMode>) {
    let path = state_path();
    if let Some(parent) = path.parent() {
        if let Err(err) = std::fs::create_dir_all(parent) {
            log::warn!("could not create {}: {err}", parent.display());
            return;
        }
    }
    let file = SavedModesFile {
        displays: modes.values().cloned().collect(),
    };
    match toml::to_string(&file) {
        Ok(text) => {
            if let Err(err) = std::fs::write(&path, text) {
                log::warn!("could not write {}: {err}", path.display());
            }
        }
        Err(err) => log::warn!("could not serialise the saved display modes: {err}"),
    }
}

impl DisplayControl for WindowsDisplays {
    fn list(&self) -> Result<Vec<Display>> {
        Ok(self
            .snapshot()?
            .into_iter()
            .map(|target| {
                let saved_device = self
                    .saved_mode(&target.id, &target.name)
                    .map(|mode| mode.device)
                    .unwrap_or_default();
                Display {
                    id: target.id.clone(),
                    name: target.name.clone(),
                    enabled: target.active,
                    primary: target.is_primary(),
                    width: target.width,
                    height: target.height,
                    x: target.x,
                    y: target.y,
                    device_name: if target.active {
                        target.source.clone()
                    } else {
                        saved_device
                    },
                }
            })
            .collect())
    }

    fn set_enabled(&self, id: &str, enabled: bool) -> Result<()> {
        let Some(target) = self.target(id) else {
            return Err(DisplayError::new("that display is no longer connected"));
        };
        if target.active == enabled {
            return Ok(());
        }
        if !enabled && target.is_primary() {
            return Err(DisplayError::new(
                "refusing to switch off the primary display",
            ));
        }

        if enabled {
            if let Some(saved) = self.saved_mode(id, &target.name) {
                if !saved.is_legacy() {
                    match self.enable_ccd_exact(id, &saved) {
                        Ok(()) if self.wait_for_state(id, true) => {
                            log::info!("{}: switched on at its saved mode", target.name);
                            return Ok(());
                        }
                        Ok(()) => {
                            log::warn!(
                                "{}: saved mode applied but display is not active",
                                target.name
                            )
                        }
                        Err(err) => log::warn!(
                            "{}: saved mode failed ({err}); using the preferred mode",
                            target.name
                        ),
                    }
                }
            }

            self.enable_ccd_preferred(id)?;
            if !self.wait_for_state(id, true) {
                return Err(DisplayError::new("Windows did not switch the display on"));
            }

            // Old state files have no signal mode; restore rotation/position at least.
            if let Some(saved) = self.saved_mode(id, &target.name) {
                if saved.is_legacy() {
                    if let Err(err) = self.apply_legacy_geometry(id, &saved) {
                        log::warn!(
                            "{}: could not restore the old position ({err})",
                            target.name
                        );
                    }
                }
            }
            Ok(())
        } else {
            if let Some(saved) = self.capture_mode(id, &target.name) {
                self.remember_mode(saved);
            }
            self.disable_ccd(id)?;
            if self.wait_for_state(id, false) {
                Ok(())
            } else {
                Err(DisplayError::new("Windows did not switch the display off"))
            }
        }
    }

    fn backend_name(&self) -> &'static str {
        "Windows display manager (CCD)"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(x: i32, y: i32, active: bool) -> CcdTarget {
        CcdTarget {
            key: TargetKey {
                adapter_low: 0,
                adapter_high: 0,
                id: 1,
            },
            id: "display:0-1".to_string(),
            name: "Test".to_string(),
            available: true,
            active,
            source: String::new(),
            width: 2560,
            height: 1440,
            x,
            y,
        }
    }

    #[test]
    fn the_display_at_the_origin_is_primary() {
        assert!(target(0, 0, true).is_primary());
        assert!(!target(-1440, -701, true).is_primary());
        assert!(
            !target(0, 0, false).is_primary(),
            "an off target is not primary"
        );
    }

    #[test]
    fn legacy_orientations_map_to_ccd_rotations() {
        assert_eq!(rotation_from_orientation(0), 1);
        assert_eq!(rotation_from_orientation(1), 2);
        assert_eq!(rotation_from_orientation(2), 3);
        assert_eq!(rotation_from_orientation(3), 4);
        assert_eq!(rotation_from_orientation(99), 1);
    }

    #[test]
    fn legacy_entries_are_detected() {
        let legacy: SavedMode = toml::from_str(
            r#"
            id = "MONITOR\\OLD\\0001"
            width = 1440
            height = 2560
            x = -1440
            y = -701
            orientation = 1
            "#,
        )
        .unwrap();
        assert!(legacy.is_legacy());
        assert_eq!(legacy.width, 1440);
    }
}
