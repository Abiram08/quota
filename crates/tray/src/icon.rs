//! Tray icon: the website's mark (`#i-mark` in `site/index.html`) — a ring
//! with a faded track and its gap at 12 o'clock, with no background. White,
//! as on the site; dark on a light taskbar, where white would not show. When
//! a limit is almost gone (10% left or less) it turns red; the tooltip and
//! popup show the numbers. `scripts/make-icon.py` draws the app icon.

use std::collections::HashMap;
use windows_sys::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, DeleteObject, GetDC, ReleaseDC, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, DestroyIcon, HICON, ICONINFO};

const WHITE: [u8; 3] = [255, 255, 255];
/// The mark on a light taskbar.
const INK: [u8; 3] = [27, 27, 27];
/// Popup "almost gone" red.
const ALERT: [u8; 3] = [235, 64, 52];
/// How strong the track is, as on the site.
const TRACK: f64 = 0.35;

/// True when the most urgent limit is almost gone (or used up).
pub fn alert(percent_left: Option<f64>) -> bool {
    percent_left.is_some_and(|l| l <= 10.0)
}

/// Straight-alpha BGRA pixels, top-down rows, `size * size * 4` bytes.
pub fn render(size: usize, alert: bool, light_taskbar: bool) -> Vec<u8> {
    const SS: usize = 4; // 4x4 supersampling
    let rgb = if alert { ALERT } else if light_taskbar { INK } else { WHITE };
    // The site's mark: radius 11, stroke 5, in a box that just holds it.
    let unit = 28.0 / size as f64;
    let ends = [cap_point(0.125, 11.0), cap_point(0.875, 11.0)];
    let mut px = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let mut cover = 0.0;
            for sy in 0..SS {
                for sx in 0..SS {
                    let fx = (x as f64 + (sx as f64 + 0.5) / SS as f64) * unit - 14.0;
                    let fy = (y as f64 + (sy as f64 + 0.5) / SS as f64) * unit - 14.0;
                    let on_ring = ((fx * fx + fy * fy).sqrt() - 11.0).abs() <= 2.5;
                    // 0 at 12 o'clock, increasing clockwise.
                    let a = fx.atan2(-fy).rem_euclid(std::f64::consts::TAU) / std::f64::consts::TAU;
                    let on_arc = (on_ring && (0.125..=0.875).contains(&a))
                        || ends.iter().any(|&e| dist(fx, fy, e) <= 2.5);
                    cover += if on_arc { 1.0 } else if on_ring { TRACK } else { 0.0 };
                }
            }
            if cover > 0.0 {
                let i = (y * size + x) * 4;
                px[i] = rgb[2];
                px[i + 1] = rgb[1];
                px[i + 2] = rgb[0];
                px[i + 3] = (cover / (SS * SS) as f64 * 255.0).round() as u8;
            }
        }
    }
    px
}

fn dist(x: f64, y: f64, p: (f64, f64)) -> f64 {
    let (dx, dy) = (x - p.0, y - p.1);
    (dx * dx + dy * dy).sqrt()
}

fn cap_point(frac: f64, mid: f64) -> (f64, f64) {
    let ang = frac * std::f64::consts::TAU;
    // 0 = 12 o'clock, clockwise: x = sin, y = -cos
    (mid * ang.sin(), -mid * ang.cos())
}

fn create_hicon(size: usize, bgra: &[u8]) -> HICON {
    unsafe {
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size as i32,
            biHeight: -(size as i32), // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..std::mem::zeroed()
        };
        let dc = GetDC(std::ptr::null_mut());
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let color = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        ReleaseDC(std::ptr::null_mut(), dc);
        if color.is_null() || bits.is_null() {
            return std::ptr::null_mut();
        }
        // SAFETY: the DIB section holds exactly size*size 32-bit pixels.
        std::ptr::copy_nonoverlapping(bgra.as_ptr(), bits as *mut u8, size * size * 4);
        let mask_bytes = vec![0u8; size.div_ceil(16) * 2 * size];
        let mask = CreateBitmap(size as i32, size as i32, 1, 1, mask_bytes.as_ptr() as *const _);
        let ii = ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color };
        let icon = CreateIconIndirect(&ii);
        DeleteObject(color);
        DeleteObject(mask);
        icon
    }
}

/// Cache of rendered icons; destroys them on drop.
pub struct IconCache {
    size: usize,
    icons: HashMap<(bool, bool), HICON>,
}

impl IconCache {
    pub fn new(size: usize) -> Self {
        IconCache { size: size.clamp(16, 64), icons: HashMap::new() }
    }

    pub fn get(&mut self, percent_left: Option<f64>, light_taskbar: bool) -> HICON {
        let key = (alert(percent_left), light_taskbar);
        let size = self.size;
        *self.icons.entry(key).or_insert_with(|| create_hicon(size, &render(size, key.0, key.1)))
    }
}

impl Drop for IconCache {
    fn drop(&mut self) {
        for (_, icon) in self.icons.drain() {
            if !icon.is_null() {
                unsafe { DestroyIcon(icon) };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alpha(px: &[u8], size: usize, x: usize, y: usize) -> u8 {
        px[(y * size + x) * 4 + 3]
    }

    fn rgb(px: &[u8], size: usize, x: usize, y: usize) -> [u8; 3] {
        let i = (y * size + x) * 4;
        [px[i + 2], px[i + 1], px[i]]
    }

    #[test]
    fn alert_only_when_almost_gone() {
        assert!(!alert(None));
        assert!(!alert(Some(11.0)));
        assert!(alert(Some(10.0)));
        assert!(alert(Some(0.0)));
    }

    #[test]
    fn the_mark_has_no_background() {
        let s = 32;
        let px = render(s, false, false);
        assert_eq!(px.len(), s * s * 4);
        // Corners and centre are clear.
        assert_eq!(alpha(&px, s, 0, 0), 0);
        assert_eq!(alpha(&px, s, 16, 16), 0);
        // 3 and 6 o'clock are on the white arc.
        assert_eq!(rgb(&px, s, 28, 16), WHITE);
        assert_eq!(alpha(&px, s, 28, 16), 255);
        assert_eq!(alpha(&px, s, 16, 28), 255);
        // 12 o'clock is the gap: only the faded track.
        let gap = alpha(&px, s, 16, 3);
        assert!(gap > 0 && gap < 128, "{gap}");
    }

    #[test]
    fn dark_on_a_light_taskbar_and_red_when_almost_gone() {
        assert_eq!(rgb(&render(32, false, true), 32, 28, 16), INK);
        assert_eq!(rgb(&render(32, true, false), 32, 28, 16), ALERT);
    }
}
