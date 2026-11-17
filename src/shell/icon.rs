//! The tray icon, drawn in code so the binary has no assets.
//!
//! The picture is two monitors: the left one is always "on", the right one is blue while
//! every display is enabled and grey once an external display is switched off.

/// Square icon edge length. Windows and most Linux trays scale this down as needed.
pub const ICON_SIZE: u32 = 32;

const OUTLINE: [u8; 4] = [26, 30, 38, 255];
const PANEL: [u8; 4] = [238, 241, 246, 255];
const PANEL_OFF: [u8; 4] = [206, 210, 216, 255];
const SCREEN: [u8; 4] = [58, 132, 255, 255];
const SCREEN_OFF: [u8; 4] = [140, 144, 151, 255];

/// RGBA, top-down, `ICON_SIZE` × `ICON_SIZE`.
pub fn monitor_icon(externals_off: bool) -> Vec<u8> {
    let mut canvas = Canvas::new(ICON_SIZE);

    // Left monitor (always shown as on).
    canvas.rect(1, 5, 19, 19, OUTLINE);
    canvas.rect(2, 6, 18, 18, PANEL);
    canvas.rect(4, 8, 16, 16, SCREEN);
    canvas.rect(8, 19, 12, 24, OUTLINE);
    canvas.rect(5, 24, 15, 26, OUTLINE);

    // Right monitor, overlapping, reflecting the state of the external displays.
    let (panel, screen) = if externals_off {
        (PANEL_OFF, SCREEN_OFF)
    } else {
        (PANEL, SCREEN)
    };
    canvas.rect(12, 10, 31, 25, OUTLINE);
    canvas.rect(13, 11, 30, 24, panel);
    canvas.rect(15, 13, 28, 22, screen);
    canvas.rect(20, 25, 24, 29, OUTLINE);
    canvas.rect(17, 29, 28, 31, OUTLINE);

    canvas.into_rgba()
}

struct Canvas {
    size: u32,
    pixels: Vec<u8>,
}

impl Canvas {
    fn new(size: u32) -> Self {
        Self {
            size,
            pixels: vec![0; (size * size * 4) as usize],
        }
    }

    /// Filled rectangle in `x0..x1`, `y0..y1`, clipped to the icon.
    fn rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: [u8; 4]) {
        for y in y0.max(0)..y1.min(self.size as i32) {
            for x in x0.max(0)..x1.min(self.size as i32) {
                let offset = ((y as u32 * self.size + x as u32) * 4) as usize;
                self.pixels[offset..offset + 4].copy_from_slice(&color);
            }
        }
    }

    fn into_rgba(self) -> Vec<u8> {
        self.pixels
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_has_the_right_shape_and_transparent_corners() {
        let icon = monitor_icon(false);
        assert_eq!(icon.len(), (ICON_SIZE * ICON_SIZE * 4) as usize);
        assert_eq!(&icon[0..4], &[0, 0, 0, 0], "top-left corner is transparent");
        let centre = ((16 * ICON_SIZE + 20) * 4) as usize;
        assert_eq!(
            &icon[centre..centre + 4],
            &SCREEN,
            "the right screen is lit"
        );
    }

    #[test]
    fn the_icon_changes_when_externals_are_off() {
        let on = monitor_icon(false);
        let off = monitor_icon(true);
        assert_ne!(on, off);
        let pixel = ((18 * ICON_SIZE + 15) * 4) as usize;
        assert_eq!(&off[pixel..pixel + 4], &SCREEN_OFF);
    }
}
