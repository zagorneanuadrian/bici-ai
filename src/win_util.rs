use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{HWND, POINT, RECT, SIZE};
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetMonitorInfoW,
    MonitorFromPoint, SelectObject, AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO,
    BITMAPINFOHEADER, BLENDFUNCTION, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ, MONITORINFO,
    MONITOR_DEFAULTTONEAREST,
};
use windows_sys::Win32::UI::HiDpi::{
    GetDpiForMonitor, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    MDT_EFFECTIVE_DPI,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, GetSystemMetrics, SystemParametersInfoW, UpdateLayeredWindowIndirect,
    HICON, ICONINFO, SM_CXSCREEN, SM_CYSCREEN, SPI_GETWORKAREA, ULW_ALPHA,
    UPDATELAYEREDWINDOWINFO,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RectI {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl RectI {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    pub fn empty() -> Self {
        Self {
            x: 0,
            y: 0,
            w: 0,
            h: 0,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.w <= 0 || self.h <= 0
    }

    pub fn right(&self) -> i32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> i32 {
        self.y + self.h
    }

    pub fn union(self, other: Self) -> Self {
        if self.is_empty() {
            return other;
        }
        if other.is_empty() {
            return self;
        }
        let x0 = self.x.min(other.x);
        let y0 = self.y.min(other.y);
        let x1 = self.right().max(other.right());
        let y1 = self.bottom().max(other.bottom());
        Self {
            x: x0,
            y: y0,
            w: (x1 - x0).max(0),
            h: (y1 - y0).max(0),
        }
    }

    pub fn clamp_to(self, max_w: i32, max_h: i32) -> Self {
        if self.is_empty() || max_w <= 0 || max_h <= 0 {
            return Self::empty();
        }
        let x0 = self.x.clamp(0, max_w);
        let y0 = self.y.clamp(0, max_h);
        let x1 = self.right().clamp(0, max_w);
        let y1 = self.bottom().clamp(0, max_h);
        Self {
            x: x0,
            y: y0,
            w: (x1 - x0).max(0),
            h: (y1 - y0).max(0),
        }
    }

    pub fn to_win_rect(self) -> RECT {
        RECT {
            left: self.x,
            top: self.y,
            right: self.right(),
            bottom: self.bottom(),
        }
    }
}

pub fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

pub fn enable_dpi_awareness() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

pub fn get_monitor_info_at(x: i32, y: i32) -> (RectI, RectI, f32) {
    unsafe {
        let hmon = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(hmon, &mut mi) != 0 {
            let full = RectI::new(
                mi.rcMonitor.left,
                mi.rcMonitor.top,
                mi.rcMonitor.right - mi.rcMonitor.left,
                mi.rcMonitor.bottom - mi.rcMonitor.top,
            );
            let work = RectI::new(
                mi.rcWork.left,
                mi.rcWork.top,
                mi.rcWork.right - mi.rcWork.left,
                mi.rcWork.bottom - mi.rcWork.top,
            );
            let mut dpi_x: u32 = 96;
            let mut dpi_y: u32 = 96;
            let scale = if GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) == 0
                && dpi_x >= 96
            {
                (dpi_x as f32 / 96.0).clamp(1.0, 3.0)
            } else {
                1.0
            };
            return (full, work, scale);
        }

        let w = GetSystemMetrics(SM_CXSCREEN).max(800);
        let h = GetSystemMetrics(SM_CYSCREEN).max(600);
        let mut wr: RECT = std::mem::zeroed();
        let work = if SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            (&mut wr as *mut RECT).cast(),
            0,
        ) != 0
        {
            RectI::new(wr.left, wr.top, wr.right - wr.left, wr.bottom - wr.top)
        } else {
            RectI::new(0, 0, w, h)
        };
        (RectI::new(0, 0, w, h), work, 1.0)
    }
}

/// Top-down 32-bit premultiplied BGRA DIB surface backed by a GDI memory DC.
/// Supports ultra-fast dirty-rect updates via `UpdateLayeredWindowIndirect`.
pub struct LayeredSurface {
    hdc: HDC,
    hbmp: HBITMAP,
    old_obj: HGDIOBJ,
    bits: *mut u32,
    width: i32,
    height: i32,
}

impl LayeredSurface {
    pub fn new(width: i32, height: i32) -> Option<Self> {
        let width = width.max(1);
        let height = height.max(1);
        unsafe {
            let hdc = CreateCompatibleDC(null_mut());
            if hdc.is_null() {
                return None;
            }
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    biHeight: -height, // top-down DIB
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    biSizeImage: 0,
                    biXPelsPerMeter: 0,
                    biYPelsPerMeter: 0,
                    biClrUsed: 0,
                    biClrImportant: 0,
                },
                bmiColors: [std::mem::zeroed()],
            };
            let mut bits: *mut core::ffi::c_void = null_mut();
            let hbmp = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if hbmp.is_null() || bits.is_null() {
                DeleteDC(hdc);
                return None;
            }
            let old_obj = SelectObject(hdc, hbmp as HGDIOBJ);
            let len = (width as usize) * (height as usize);
            std::ptr::write_bytes(bits as *mut u32, 0, len);
            Some(Self {
                hdc,
                hbmp,
                old_obj,
                bits: bits as *mut u32,
                width,
                height,
            })
        }
    }

    pub fn resize(&mut self, width: i32, height: i32) -> bool {
        if self.width == width && self.height == height {
            return true;
        }
        if let Some(new_surf) = Self::new(width, height) {
            *self = new_surf;
            true
        } else {
            false
        }
    }

    pub fn width(&self) -> i32 {
        self.width
    }

    pub fn height(&self) -> i32 {
        self.height
    }

    pub fn pixels_mut(&mut self) -> &mut [u32] {
        unsafe { std::slice::from_raw_parts_mut(self.bits, (self.width * self.height) as usize) }
    }

    pub fn clear_all(&mut self) {
        self.pixels_mut().fill(0);
    }

    pub fn clear_rect(&mut self, rect: RectI) {
        let r = rect.clamp_to(self.width, self.height);
        if r.is_empty() {
            return;
        }
        let stride = self.width as usize;
        let pixels = self.pixels_mut();
        for y in r.y..r.bottom() {
            let row = (y as usize) * stride;
            let start = row + (r.x as usize);
            let end = start + (r.w as usize);
            pixels[start..end].fill(0);
        }
    }

    /// Commits the layered window bitmap to DWM.
    /// When `dirty` is `Some(r)` and valid, only `r` is uploaded to DWM!
    pub fn present(&self, hwnd: HWND, screen_x: i32, screen_y: i32, dirty: Option<RectI>) {
        let pt_dst = POINT {
            x: screen_x,
            y: screen_y,
        };
        let size = SIZE {
            cx: self.width,
            cy: self.height,
        };
        let pt_src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let dirty_rect = dirty.and_then(|d| {
            let c = d.clamp_to(self.width, self.height);
            if c.is_empty() {
                None
            } else {
                Some(c.to_win_rect())
            }
        });
        let info = UPDATELAYEREDWINDOWINFO {
            cbSize: std::mem::size_of::<UPDATELAYEREDWINDOWINFO>() as u32,
            hdcDst: null_mut(),
            pptDst: &pt_dst,
            psize: &size,
            hdcSrc: self.hdc,
            pptSrc: &pt_src,
            crKey: 0,
            pblend: &blend,
            dwFlags: ULW_ALPHA,
            prcDirty: match &dirty_rect {
                Some(r) => r as *const RECT,
                None => null(),
            },
        };
        unsafe {
            let _ = UpdateLayeredWindowIndirect(hwnd, &info);
        }
    }
}

impl Drop for LayeredSurface {
    fn drop(&mut self) {
        unsafe {
            if !self.hdc.is_null() {
                SelectObject(self.hdc, self.old_obj);
                DeleteObject(self.hbmp as HGDIOBJ);
                DeleteDC(self.hdc);
            }
        }
    }
}

/// Generates a crisp 32x32 ARGB HICON for the system tray & window icon without any .ico asset.
pub fn create_whip_hicon() -> HICON {
    let size = 32i32;
    let Some(mut surf) = LayeredSurface::new(size, size) else {
        return null_mut();
    };
    let pixels = surf.pixels_mut();

    // Draw a dark obsidian circular badge with golden rim + stylized coiled whip + spark.
    let cx = 15.5f32;
    let cy = 15.5f32;
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            let dist = (dx * dx + dy * dy).sqrt();
            let idx = (y * size + x) as usize;
            if dist <= 15.0 {
                let edge_cov = (15.0 - dist).clamp(0.0, 1.0);
                // Dark warm charcoal interior + warm amber gold ring
                let t = ((y as f32) / 31.0).clamp(0.0, 1.0);
                let mut r = 28.0 + 18.0 * (1.0 - t);
                let mut g = 22.0 + 12.0 * (1.0 - t);
                let mut b = 30.0 + 14.0 * (1.0 - t);
                let a = edge_cov;

                if dist >= 12.6 {
                    let rim = ((dist - 12.6) / 1.2).clamp(0.0, 1.0);
                    r = r * (1.0 - rim) + 245.0 * rim;
                    g = g * (1.0 - rim) + 172.0 * rim;
                    b = b * (1.0 - rim) + 64.0 * rim;
                }

                // Stylized whip curve: S-curve from bottom-left handle to top-right spark
                let px = x as f32;
                let py = y as f32;
                let pts: [(f32, f32, f32); 7] = [
                    (8.0, 23.0, 2.3),
                    (12.5, 19.0, 1.9),
                    (11.0, 13.5, 1.6),
                    (15.5, 9.5, 1.35),
                    (21.0, 11.0, 1.1),
                    (23.5, 15.5, 0.9),
                    (21.0, 19.5, 0.7),
                ];
                let mut min_d = 999.0f32;
                for i in 0..pts.len() - 1 {
                    let (x0, y0, r0) = pts[i];
                    let (x1, y1, r1) = pts[i + 1];
                    let vx = x1 - x0;
                    let vy = y1 - y0;
                    let l2 = vx * vx + vy * vy;
                    let proj = (((px - x0) * vx + (py - y0) * vy) / l2).clamp(0.0, 1.0);
                    let qx = x0 + vx * proj;
                    let qy = y0 + vy * proj;
                    let rad = r0 + (r1 - r0) * proj;
                    let d = ((px - qx).hypot(py - qy)) - rad;
                    if d < min_d {
                        min_d = d;
                    }
                }
                if min_d < 1.0 {
                    let cov = (1.0 - min_d).clamp(0.0, 1.0);
                    r = r * (1.0 - cov) + 248.0 * cov;
                    g = g * (1.0 - cov) + 176.0 * cov;
                    b = b * (1.0 - cov) + 74.0 * cov;
                }

                // Bright golden-white spark at top-right (22.5, 9.5)
                let sd = (px - 22.5).hypot(py - 9.0);
                if sd < 4.5 {
                    let glow = ((1.0 - sd / 4.5).powi(2)).clamp(0.0, 1.0);
                    r = (r + 255.0 * glow).min(255.0);
                    g = (g + 230.0 * glow).min(255.0);
                    b = (b + 160.0 * glow).min(255.0);
                }

                let ai = (a * 255.0).round() as u32;
                let ri = (r * a).round().clamp(0.0, 255.0) as u32;
                let gi = (g * a).round().clamp(0.0, 255.0) as u32;
                let bi = (b * a).round().clamp(0.0, 255.0) as u32;
                pixels[idx] = (ai << 24) | (ri << 16) | (gi << 8) | bi;
            }
        }
    }

    unsafe {
        // Create empty 1-bit mask bitmap (Windows uses the 32-bit DIB's alpha channel).
        let mask_surf = LayeredSurface::new(size, size);
        let hbm_mask = match &mask_surf {
            Some(m) => m.hbmp,
            None => return null_mut(),
        };
        let info = ICONINFO {
            fIcon: 1,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: hbm_mask,
            hbmColor: surf.hbmp,
        };
        CreateIconIndirect(&info)
    }
}
