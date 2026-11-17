//! Windows: `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.

use windows::core::PCWSTR;
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ,
};

use super::Autostart;
use crate::APP_NAME;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "QuickDisplayManager";

pub struct WindowsAutostart;

impl WindowsAutostart {
    pub fn new() -> Self {
        Self
    }
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

fn open_key(access: u32) -> Result<HKEY, String> {
    let subkey = wide(RUN_KEY);
    let mut key = HKEY::default();
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            None,
            windows::Win32::System::Registry::REG_SAM_FLAGS(access),
            &mut key,
        )
    };
    if status.is_err() {
        return Err(format!(
            "could not open the Run registry key ({})",
            status.0
        ));
    }
    Ok(key)
}

impl Autostart for WindowsAutostart {
    fn enabled(&self) -> Result<bool, String> {
        let key = open_key(KEY_QUERY_VALUE.0)?;
        let name = wide(VALUE_NAME);
        let mut kind = REG_SZ;
        let mut size = 0u32;
        let status = unsafe {
            RegQueryValueExW(
                key,
                PCWSTR(name.as_ptr()),
                None,
                Some(&mut kind),
                None,
                Some(&mut size),
            )
        };
        unsafe {
            let _ = RegCloseKey(key);
        }
        if status.is_err() {
            // ERROR_FILE_NOT_FOUND simply means "not enabled".
            return Ok(false);
        }
        if size == 0 {
            return Ok(true);
        }

        let key = open_key(KEY_QUERY_VALUE.0)?;
        let mut buffer = vec![0u8; size as usize];
        let mut kind = REG_SZ;
        let status = unsafe {
            RegQueryValueExW(
                key,
                PCWSTR(name.as_ptr()),
                None,
                Some(&mut kind),
                Some(buffer.as_mut_ptr()),
                Some(&mut size),
            )
        };
        unsafe {
            let _ = RegCloseKey(key);
        }
        if status.is_err() {
            return Ok(false);
        }
        buffer.truncate(size as usize);
        let text = String::from_utf16_lossy(
            &buffer
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect::<Vec<u16>>(),
        );
        Ok(!text.trim_end_matches('\0').is_empty())
    }

    fn set(&self, enabled: bool) -> Result<(), String> {
        let key = open_key(KEY_QUERY_VALUE.0 | KEY_SET_VALUE.0)?;
        let name = wide(VALUE_NAME);
        let status = if enabled {
            let exe = super::program_path()?;
            let command = format!("\"{}\"", exe.display());
            let data = wide(&command);
            let bytes = unsafe {
                std::slice::from_raw_parts(
                    data.as_ptr() as *const u8,
                    data.len() * std::mem::size_of::<u16>(),
                )
            };
            unsafe { RegSetValueExW(key, PCWSTR(name.as_ptr()), None, REG_SZ, Some(bytes)) }
        } else {
            unsafe { RegDeleteValueW(key, PCWSTR(name.as_ptr())) }
        };
        unsafe {
            let _ = RegCloseKey(key);
        }
        if status.is_err() && enabled {
            return Err(format!(
                "could not update the Run registry key ({})",
                status.0
            ));
        }
        let _ = APP_NAME;
        Ok(())
    }
}
