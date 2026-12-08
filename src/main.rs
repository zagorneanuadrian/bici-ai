#![windows_subsystem = "windows"]

mod audio;
mod canvas;
mod dock;
mod tray;
mod whip;
mod win_util;

use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::time::Instant;

use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, RegisterHotKey, ReleaseCapture, SetCapture, TrackMouseEvent,
    UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, TME_LEAVE, TRACKMOUSEEVENT, VK_ESCAPE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetCursorPos, GetMessageW,
    GetWindowLongPtrW, KillTimer, LoadCursorW, PostQuitMessage, RegisterClassExW, SetCursor,
    SetTimer, SetWindowLongPtrW, SetWindowPos, ShowWindow, TranslateMessage, CS_HREDRAW,
    CS_VREDRAW, GWL_EXSTYLE, HWND_TOPMOST, IDC_ARROW, IDC_CROSS, IDC_HAND, MSG, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SW_HIDE, SW_SHOWNOACTIVATE, WM_COMMAND, WM_DESTROY,
    WM_HOTKEY, WM_KEYDOWN, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEMOVE, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SETCURSOR, WM_TIMER, WNDCLASSEXW,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
    WS_POPUP,
};

use audio::WhipAudio;
use canvas::{Canvas, FontBank};
use dock::{DockAction, DockWidget};
use tray::{
    TrayIcon, CMD_CYCLE_AUTO, CMD_EXIT, CMD_RESET_COUNT, CMD_STRIKE_NOW, CMD_THEME_CLASSIC,
    CMD_THEME_FIRE, CMD_THEME_NEON, CMD_TOGGLE_DOCK, CMD_TOGGLE_MUTE, CMD_TOGGLE_WHIP_MODE,
    WM_TRAY_ICON,
};
use whip::{WhipEngine, WhipTheme};
use win_util::{
    create_whip_hicon, enable_dpi_awareness, get_monitor_info_at, to_wide, LayeredSurface, RectI,
};

const TIMER_ANIM_ID: usize = 1;
const WM_MOUSELEAVE: u32 = 0x02A3;
const HOTKEY_STRIKE: i32 = 1;
const HOTKEY_WHIP_MODE: i32 = 2;
const HOTKEY_AUTO: i32 = 3;
const HOTKEY_THEME: i32 = 4;
const HOTKEY_TOGGLE_DOCK: i32 = 5;

struct AppState {
    overlay_hwnd: HWND,
    dock_hwnd: HWND,

    overlay_bounds: RectI,
    work_area: RectI,
    scale: f32,

    overlay_surf: LayeredSurface,
    overlay_prev_dirty: RectI,

    dock_surf: LayeredSurface,
    dock_pos: POINT,
    dock_visible: bool,
    dock_dragging: bool,
    dock_drag_offset: POINT,
    dock_tracking_leave: bool,
    dock_needs_redraw: bool,

    fonts: FontBank,
    audio: WhipAudio,
    engine: WhipEngine,
    dock: DockWidget,
    tray: Option<TrayIcon>,

    timer_running: bool,
    last_tick: Instant,
    esc_was_down: bool,
}

thread_local! {
    static APP: RefCell<Option<AppState>> = const { RefCell::new(None) };
}

fn loword(v: usize) -> i16 {
    (v & 0xFFFF) as i16
}

fn hiword(v: usize) -> i16 {
    ((v >> 16) & 0xFFFF) as i16
}

impl AppState {
    fn sync_monitor_to_point(&mut self, screen_x: i32, screen_y: i32) {
        let (full, work, scale) = get_monitor_info_at(screen_x, screen_y);
        if full != self.overlay_bounds {
            // Clear old frame cleanly before moving overlay to another monitor
            if !self.overlay_prev_dirty.is_empty() {
                self.overlay_surf.clear_rect(self.overlay_prev_dirty);
                self.overlay_surf.present(
                    self.overlay_hwnd,
                    self.overlay_bounds.x,
                    self.overlay_bounds.y,
                    Some(self.overlay_prev_dirty),
                );
                self.overlay_prev_dirty = RectI::empty();
            }
            self.overlay_bounds = full;
            self.work_area = work;
            self.scale = scale;
            self.overlay_surf.resize(full.w, full.h);
            self.overlay_surf.clear_all();
            self.overlay_surf.present(self.overlay_hwnd, full.x, full.y, None);
            unsafe {
                SetWindowPos(
                    self.overlay_hwnd,
                    self.dock_hwnd,
                    full.x,
                    full.y,
                    full.w,
                    full.h,
                    SWP_NOACTIVATE,
                );
            }
        }
    }

    fn set_overlay_interactive(&mut self, interactive: bool) {
        unsafe {
            let ex = GetWindowLongPtrW(self.overlay_hwnd, GWL_EXSTYLE);
            let new_ex = if interactive {
                ex & !(WS_EX_TRANSPARENT as isize)
            } else {
                ex | (WS_EX_TRANSPARENT as isize)
            };
            SetWindowLongPtrW(self.overlay_hwnd, GWL_EXSTYLE, new_ex);
            // Keep overlay topmost, and keep the floating dock strictly ABOVE the overlay!
            SetWindowPos(
                self.dock_hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
            SetWindowPos(
                self.overlay_hwnd,
                self.dock_hwnd,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }

    fn ensure_timer(&mut self) {
        if !self.timer_running {
            self.last_tick = Instant::now();
            unsafe {
                SetTimer(self.overlay_hwnd, TIMER_ANIM_ID, 16, None);
            }
            self.timer_running = true;
        }
    }

    fn stop_timer_if_idle(&mut self) {
        if self.timer_running && !self.engine.is_active() && self.overlay_prev_dirty.is_empty() {
            unsafe {
                KillTimer(self.overlay_hwnd, TIMER_ANIM_ID);
            }
            self.timer_running = false;
        }
    }

    fn cursor_local(&self) -> (f32, f32, i32, i32) {
        let mut pt = POINT { x: 0, y: 0 };
        unsafe {
            GetCursorPos(&mut pt);
        }
        (
            (pt.x - self.overlay_bounds.x) as f32,
            (pt.y - self.overlay_bounds.y) as f32,
            pt.x,
            pt.y,
        )
    }

    fn dock_rect_local(&self) -> RectI {
        if !self.dock_visible {
            return RectI::empty();
        }
        RectI::new(
            self.dock_pos.x - self.overlay_bounds.x,
            self.dock_pos.y - self.overlay_bounds.y,
            self.dock_surf.width(),
            self.dock_surf.height(),
        )
    }

    fn trigger_strike_at_cursor(&mut self) {
        let (_, _, sx, sy) = self.cursor_local();
        self.sync_monitor_to_point(sx, sy);
        let lx = (sx - self.overlay_bounds.x) as f32;
        let ly = (sy - self.overlay_bounds.y) as f32;
        self.engine
            .trigger_strike(lx, ly, self.overlay_bounds, self.scale);
        self.ensure_timer();
    }

    fn trigger_strike_screen_center(&mut self) {
        let cx = self.overlay_bounds.w as f32 * 0.5;
        let cy = self.overlay_bounds.h as f32 * 0.46;
        self.engine
            .trigger_strike(cx, cy, self.overlay_bounds, self.scale);
        self.ensure_timer();
    }

    fn toggle_whip_mode(&mut self) {
        let enable = !self.engine.whip_mode;
        let (_, _, sx, sy) = self.cursor_local();
        if enable {
            self.sync_monitor_to_point(sx, sy);
        }
        let lx = (sx - self.overlay_bounds.x) as f32;
        let ly = (sy - self.overlay_bounds.y) as f32;
        self.engine.set_whip_mode(enable, lx, ly, self.scale);
        self.set_overlay_interactive(enable);
        self.dock_needs_redraw = true;
        self.render_dock_if_needed();
        self.ensure_timer();
    }

    fn disable_whip_mode(&mut self) {
        if self.engine.whip_mode {
            let (lx, ly, _, _) = self.cursor_local();
            self.engine.set_whip_mode(false, lx, ly, self.scale);
            self.set_overlay_interactive(false);
            self.dock_needs_redraw = true;
            self.render_dock_if_needed();
            self.ensure_timer();
        }
    }

    fn cycle_auto(&mut self) {
        self.engine.cycle_auto_mode();
        self.dock_needs_redraw = true;
        self.render_dock_if_needed();
        self.ensure_timer();
    }

    fn set_theme(&mut self, theme: WhipTheme) {
        self.engine.theme = theme;
        self.engine
            .show_toast(format!("Stil bici: {}", theme.name_ro()));
        self.dock_needs_redraw = true;
        self.render_dock_if_needed();
        self.ensure_timer();
    }

    fn cycle_theme(&mut self) {
        self.engine.cycle_theme();
        self.dock_needs_redraw = true;
        self.render_dock_if_needed();
        self.ensure_timer();
    }

    fn toggle_mute(&mut self) {
        self.audio.muted = !self.audio.muted;
        self.engine.show_toast(if self.audio.muted {
            "Sunet oprit"
        } else {
            "Sunet pornit"
        });
        self.dock_needs_redraw = true;
        self.render_dock_if_needed();
        self.ensure_timer();
    }

    fn toggle_dock_visibility(&mut self) {
        self.dock_visible = !self.dock_visible;
        unsafe {
            ShowWindow(
                self.dock_hwnd,
                if self.dock_visible {
                    SW_SHOWNOACTIVATE
                } else {
                    SW_HIDE
                },
            );
            if self.dock_visible {
                SetWindowPos(
                    self.dock_hwnd,
                    HWND_TOPMOST,
                    self.dock_pos.x,
                    self.dock_pos.y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
        }
        if self.dock_visible {
            self.dock_needs_redraw = true;
            self.render_dock_if_needed();
        }
    }

    fn render_dock_if_needed(&mut self) {
        if !self.dock_needs_redraw || !self.dock_visible {
            return;
        }
        self.dock_needs_redraw = false;
        self.dock_surf.clear_all();
        let w = self.dock_surf.width();
        let h = self.dock_surf.height();
        let mut canvas = Canvas::new(self.dock_surf.pixels_mut(), w, h);
        self.dock
            .render(&mut canvas, &self.fonts, &self.engine, self.audio.muted);
        self.dock_surf
            .present(self.dock_hwnd, self.dock_pos.x, self.dock_pos.y, None);
    }

    fn tick(&mut self) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick).as_secs_f32();
        self.last_tick = now;

        // Global Escape check so Esc ALWAYS cleanly exits Mod Bici even without window focus
        if self.engine.whip_mode {
            let esc_down = unsafe { (GetAsyncKeyState(VK_ESCAPE as i32) as u16 & 0x8000) != 0 };
            if esc_down && !self.esc_was_down {
                self.disable_whip_mode();
            }
            self.esc_was_down = esc_down;
        } else {
            self.esc_was_down = false;
        }

        let (lx, ly, _, _) = self.cursor_local();
        let dock_local = self.dock_rect_local();

        let ev = self.engine.update(
            dt,
            lx,
            ly,
            self.overlay_bounds,
            dock_local,
            self.scale,
        );
        if ev.cracked {
            self.audio.play_crack();
        }
        if ev.state_changed {
            self.dock_needs_redraw = true;
        }

        // Render transparent overlay with dirty-rect clearing & UpdateLayeredWindowIndirect!
        let has_vis = self.engine.has_overlay_visuals();
        if has_vis || !self.overlay_prev_dirty.is_empty() {
            if !self.overlay_prev_dirty.is_empty() {
                self.overlay_surf.clear_rect(self.overlay_prev_dirty);
            }
            let new_dirty = if has_vis {
                let w = self.overlay_surf.width();
                let h = self.overlay_surf.height();
                let mut canvas = Canvas::new(self.overlay_surf.pixels_mut(), w, h);
                self.engine.render(&mut canvas, &self.fonts, self.scale);
                canvas.dirty
            } else {
                RectI::empty()
            };
            let commit_rect = self.overlay_prev_dirty.union(new_dirty);
            if !commit_rect.is_empty() {
                self.overlay_surf.present(
                    self.overlay_hwnd,
                    self.overlay_bounds.x,
                    self.overlay_bounds.y,
                    Some(commit_rect),
                );
            }
            self.overlay_prev_dirty = new_dirty;
        }

        self.render_dock_if_needed();
        self.stop_timer_if_idle();
    }

    fn handle_command(&mut self, cmd_id: usize) {
        match cmd_id {
            CMD_STRIKE_NOW => self.trigger_strike_at_cursor(),
            CMD_TOGGLE_WHIP_MODE => self.toggle_whip_mode(),
            CMD_CYCLE_AUTO => self.cycle_auto(),
            CMD_THEME_CLASSIC => self.set_theme(WhipTheme::ClassicLeather),
            CMD_THEME_NEON => self.set_theme(WhipTheme::CyberNeon),
            CMD_THEME_FIRE => self.set_theme(WhipTheme::InfernalFire),
            CMD_TOGGLE_MUTE => self.toggle_mute(),
            CMD_TOGGLE_DOCK => self.toggle_dock_visibility(),
            CMD_RESET_COUNT => {
                self.engine.reset_stats();
                self.dock_needs_redraw = true;
                self.render_dock_if_needed();
                self.ensure_timer();
            }
            CMD_EXIT => unsafe {
                PostQuitMessage(0);
            },
            _ => {}
        }
    }
}

unsafe extern "system" fn overlay_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TIMER if wparam == TIMER_ANIM_ID => {
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    app.tick();
                }
            });
            0
        }
        WM_LBUTTONDOWN => {
            // Active Mod Bici click: fast snappy whip strike right onto clicked spot!
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    if app.engine.whip_mode {
                        let x = loword(lparam as usize) as f32;
                        let y = hiword(lparam as usize) as f32;
                        app.engine
                            .trigger_mod_bici_click(x, y, app.overlay_bounds, app.scale);
                        app.ensure_timer();
                    }
                }
            });
            0
        }
        WM_RBUTTONDOWN => {
            // Right-click immediately exits Mod Bici back to normal mouse
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    if app.engine.whip_mode {
                        app.disable_whip_mode();
                    }
                }
            });
            0
        }
        WM_KEYDOWN => {
            if wparam == VK_ESCAPE as usize {
                APP.with(|cell| {
                    if let Some(app) = cell.borrow_mut().as_mut() {
                        app.disable_whip_mode();
                    }
                });
            }
            0
        }
        WM_SETCURSOR => {
            let whip_on = APP.with(|cell| {
                cell.borrow()
                    .as_ref()
                    .map(|a| a.engine.whip_mode)
                    .unwrap_or(false)
            });
            if whip_on {
                SetCursor(LoadCursorW(null_mut(), IDC_CROSS));
                1
            } else {
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
        }
        WM_HOTKEY => {
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    match wparam as i32 {
                        HOTKEY_STRIKE => app.trigger_strike_at_cursor(),
                        HOTKEY_WHIP_MODE => app.toggle_whip_mode(),
                        HOTKEY_AUTO => app.cycle_auto(),
                        HOTKEY_THEME => app.cycle_theme(),
                        HOTKEY_TOGGLE_DOCK => app.toggle_dock_visibility(),
                        _ => {}
                    }
                }
            });
            0
        }
        WM_TRAY_ICON => {
            let ev = (lparam & 0xFFFF) as u32;
            if ev == WM_RBUTTONUP {
                APP.with(|cell| {
                    if let Some(app) = cell.borrow().as_ref() {
                        if let Some(tray) = &app.tray {
                            tray.show_context_menu(&app.engine, app.audio.muted, app.dock_visible);
                        }
                    }
                });
            } else if ev == WM_LBUTTONUP || ev == WM_LBUTTONDBLCLK {
                APP.with(|cell| {
                    if let Some(app) = cell.borrow_mut().as_mut() {
                        app.toggle_dock_visibility();
                    }
                });
            }
            0
        }
        WM_COMMAND => {
            let cmd = (wparam & 0xFFFF) as usize;
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    app.handle_command(cmd);
                }
            });
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn dock_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_MOUSEMOVE => {
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    if app.dock_dragging {
                        let mut pt = POINT { x: 0, y: 0 };
                        GetCursorPos(&mut pt);
                        let nx = pt.x - app.dock_drag_offset.x;
                        let ny = pt.y - app.dock_drag_offset.y;
                        let dw = app.dock_surf.width();
                        let dh = app.dock_surf.height();
                        let (_, work, _) = get_monitor_info_at(pt.x, pt.y);
                        let margin = (DockWidget::PAD * app.scale) as i32;
                        app.dock_pos.x =
                            nx.clamp(work.x - margin, work.right() - dw + margin);
                        app.dock_pos.y =
                            ny.clamp(work.y - margin, work.bottom() - dh + margin);
                        app.dock_surf.present(
                            app.dock_hwnd,
                            app.dock_pos.x,
                            app.dock_pos.y,
                            None,
                        );
                        return;
                    }

                    if !app.dock_tracking_leave {
                        let mut tme = TRACKMOUSEEVENT {
                            cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE,
                            hwndTrack: hwnd,
                            dwHoverTime: 0,
                        };
                        TrackMouseEvent(&mut tme);
                        app.dock_tracking_leave = true;
                    }

                    let mx = loword(lparam as usize) as i32;
                    let my = hiword(lparam as usize) as i32;
                    let hit = app.dock.hit_test(mx, my);
                    if hit != app.dock.hover {
                        app.dock.hover = hit;
                        app.dock_needs_redraw = true;
                        app.render_dock_if_needed();
                    }
                }
            });
            0
        }
        WM_MOUSELEAVE => {
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    app.dock_tracking_leave = false;
                    if app.dock.hover != DockAction::None || app.dock.pressed != DockAction::None {
                        app.dock.hover = DockAction::None;
                        app.dock.pressed = DockAction::None;
                        app.dock_needs_redraw = true;
                        app.render_dock_if_needed();
                    }
                }
            });
            0
        }
        WM_LBUTTONDOWN => {
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    let mx = loword(lparam as usize) as i32;
                    let my = hiword(lparam as usize) as i32;
                    let hit = app.dock.hit_test(mx, my);
                    if hit == DockAction::Drag {
                        let mut pt = POINT { x: 0, y: 0 };
                        GetCursorPos(&mut pt);
                        app.dock_dragging = true;
                        app.dock_drag_offset = POINT {
                            x: pt.x - app.dock_pos.x,
                            y: pt.y - app.dock_pos.y,
                        };
                        SetCapture(hwnd);
                    } else if hit != DockAction::None {
                        app.dock.pressed = hit;
                        SetCapture(hwnd);
                        app.dock_needs_redraw = true;
                        app.render_dock_if_needed();
                    }
                }
            });
            0
        }
        WM_LBUTTONUP => {
            APP.with(|cell| {
                if let Some(app) = cell.borrow_mut().as_mut() {
                    if app.dock_dragging {
                        app.dock_dragging = false;
                        ReleaseCapture();
                        return;
                    }
                    let pressed = app.dock.pressed;
                    if pressed != DockAction::None {
                        ReleaseCapture();
                        app.dock.pressed = DockAction::None;
                        let mx = loword(lparam as usize) as i32;
                        let my = hiword(lparam as usize) as i32;
                        let hit = app.dock.hit_test(mx, my);
                        app.dock.hover = hit;
                        app.dock_needs_redraw = true;
                        app.render_dock_if_needed();

                        if hit == pressed {
                            match pressed {
                                DockAction::StrikeNow => app.trigger_strike_screen_center(),
                                DockAction::ToggleWhipMode => app.toggle_whip_mode(),
                                DockAction::CycleAuto => app.cycle_auto(),
                                DockAction::CycleTheme => app.cycle_theme(),
                                DockAction::ToggleMute => app.toggle_mute(),
                                DockAction::HideToTray => app.toggle_dock_visibility(),
                                DockAction::Exit => PostQuitMessage(0),
                                _ => {}
                            }
                        }
                    }
                }
            });
            0
        }
        WM_RBUTTONUP => {
            APP.with(|cell| {
                if let Some(app) = cell.borrow().as_ref() {
                    if let Some(tray) = &app.tray {
                        tray.show_context_menu(&app.engine, app.audio.muted, app.dock_visible);
                    }
                }
            });
            0
        }
        WM_SETCURSOR => {
            let hover = APP.with(|cell| {
                cell.borrow()
                    .as_ref()
                    .map(|a| a.dock.hover)
                    .unwrap_or(DockAction::None)
            });
            let cur = match hover {
                DockAction::None | DockAction::Drag => IDC_ARROW,
                _ => IDC_HAND,
            };
            SetCursor(LoadCursorW(null_mut(), cur));
            1
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn main() {
    enable_dpi_awareness();

    let args: Vec<String> = std::env::args().collect();
    let demo_mode = args.iter().any(|a| a == "--demo");

    let Some(fonts) = FontBank::load_system() else {
        return;
    };

    let (overlay_bounds, work_area, scale) = get_monitor_info_at(0, 0);
    let Some(overlay_surf) = LayeredSurface::new(overlay_bounds.w, overlay_bounds.h) else {
        return;
    };
    let dock = DockWidget::new(scale);
    let (dock_w, dock_h) = dock.pixel_size();
    let Some(dock_surf) = LayeredSurface::new(dock_w, dock_h) else {
        return;
    };

    // Place floating pill neatly at bottom-center of the work area
    let dock_pos = POINT {
        x: work_area.x + (work_area.w - dock_w) / 2,
        y: work_area.bottom() - dock_h - (12.0 * scale) as i32,
    };

    unsafe {
        let hinst: HINSTANCE = GetModuleHandleW(null());
        let hicon = create_whip_hicon();

        let overlay_class = to_wide("BiciAI_OverlayWindow");
        let dock_class = to_wide("BiciAI_DockWindow");

        let wc_overlay = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(overlay_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: hicon,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: overlay_class.as_ptr(),
            hIconSm: hicon,
        };
        RegisterClassExW(&wc_overlay);

        let wc_dock = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(dock_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: hicon,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: dock_class.as_ptr(),
            hIconSm: hicon,
        };
        RegisterClassExW(&wc_dock);

        let title = to_wide("BiciAI");
        let overlay_hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            overlay_class.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            overlay_bounds.x,
            overlay_bounds.y,
            overlay_bounds.w,
            overlay_bounds.h,
            null_mut(),
            null_mut(),
            hinst,
            null(),
        );
        let dock_hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            dock_class.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            dock_pos.x,
            dock_pos.y,
            dock_w,
            dock_h,
            null_mut(),
            null_mut(),
            hinst,
            null(),
        );
        if overlay_hwnd.is_null() || dock_hwnd.is_null() {
            return;
        }

        // Register convenient global hotkeys
        let mods = MOD_CONTROL | MOD_ALT | MOD_NOREPEAT;
        RegisterHotKey(overlay_hwnd, HOTKEY_STRIKE, mods, 'B' as u32);
        RegisterHotKey(overlay_hwnd, HOTKEY_WHIP_MODE, mods, 'M' as u32);
        RegisterHotKey(overlay_hwnd, HOTKEY_AUTO, mods, 'A' as u32);
        RegisterHotKey(overlay_hwnd, HOTKEY_THEME, mods, 'T' as u32);
        RegisterHotKey(overlay_hwnd, HOTKEY_TOGGLE_DOCK, mods, 'H' as u32);

        let tray = TrayIcon::new(overlay_hwnd, hicon);
        let mut engine = WhipEngine::new(scale);
        engine.show_toast("BiciAI gata! Apasă Bici! sau Ctrl+Alt+B ca să motivezi AI-ul");

        let mut app = AppState {
            overlay_hwnd,
            dock_hwnd,
            overlay_bounds,
            work_area,
            scale,
            overlay_surf,
            overlay_prev_dirty: RectI::empty(),
            dock_surf,
            dock_pos,
            dock_visible: true,
            dock_dragging: false,
            dock_drag_offset: POINT { x: 0, y: 0 },
            dock_tracking_leave: false,
            dock_needs_redraw: true,
            fonts,
            audio: WhipAudio::new(),
            engine,
            dock,
            tray: Some(tray),
            timer_running: false,
            last_tick: Instant::now(),
            esc_was_down: false,
        };

        // Initial layered commit & show
        app.overlay_surf.present(
            overlay_hwnd,
            overlay_bounds.x,
            overlay_bounds.y,
            None,
        );
        app.render_dock_if_needed();
        ShowWindow(overlay_hwnd, SW_SHOWNOACTIVATE);
        ShowWindow(dock_hwnd, SW_SHOWNOACTIVATE);
        SetWindowPos(
            dock_hwnd,
            HWND_TOPMOST,
            dock_pos.x,
            dock_pos.y,
            0,
            0,
            SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        SetWindowPos(
            overlay_hwnd,
            dock_hwnd,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );

        if demo_mode {
            app.audio.muted = true; // quiet during automated screenshot test
            app.engine.trigger_strike(
                overlay_bounds.w as f32 * 0.50,
                overlay_bounds.h as f32 * 0.45,
                overlay_bounds,
                scale,
            );
        }
        app.ensure_timer();

        APP.with(|cell| {
            *cell.borrow_mut() = Some(app);
        });

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        // Clean shutdown: unregister hotkeys and drop tray icon cleanly
        UnregisterHotKey(overlay_hwnd, HOTKEY_STRIKE);
        UnregisterHotKey(overlay_hwnd, HOTKEY_WHIP_MODE);
        UnregisterHotKey(overlay_hwnd, HOTKEY_AUTO);
        UnregisterHotKey(overlay_hwnd, HOTKEY_THEME);
        UnregisterHotKey(overlay_hwnd, HOTKEY_TOGGLE_DOCK);

        APP.with(|cell| {
            *cell.borrow_mut() = None;
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn composite_premul_over_bg(bg: &mut [u32], fg: &[u32], bw: i32, fx: i32, fy: i32, fw: i32, fh: i32) {
        let bh = (bg.len() as i32) / bw;
        for y in 0..fh {
            let dy = fy + y;
            if dy < 0 || dy >= bh {
                continue;
            }
            for x in 0..fw {
                let dx = fx + x;
                if dx < 0 || dx >= bw {
                    continue;
                }
                let s = fg[(y * fw + x) as usize];
                let sa = (s >> 24) & 0xFF;
                if sa == 0 {
                    continue;
                }
                let sr = (s >> 16) & 0xFF;
                let sg = (s >> 8) & 0xFF;
                let sb = s & 0xFF;
                let idx = (dy * bw + dx) as usize;
                let d = bg[idx];
                let dr = (d >> 16) & 0xFF;
                let dg = (d >> 8) & 0xFF;
                let db = d & 0xFF;
                let inv = 255 - sa;
                let r = (sr + (dr * inv + 127) / 255).min(255);
                let g = (sg + (dg * inv + 127) / 255).min(255);
                let b = (sb + (db * inv + 127) / 255).min(255);
                bg[idx] = (255u32 << 24) | (r << 16) | (g << 8) | b;
            }
        }
    }

    fn write_bmp(path: &str, pixels: &[u32], w: i32, h: i32) {
        let row_bytes = (w * 3) as usize;
        let pad = (4 - (row_bytes % 4)) % 4;
        let img_size = ((row_bytes + pad) * (h as usize)) as u32;
        let file_size = 54 + img_size;
        let mut out = Vec::with_capacity(file_size as usize);
        out.extend_from_slice(b"BM");
        out.extend_from_slice(&file_size.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&54u32.to_le_bytes());
        out.extend_from_slice(&40u32.to_le_bytes());
        out.extend_from_slice(&w.to_le_bytes());
        out.extend_from_slice(&h.to_le_bytes()); // bottom-up BMP
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&24u16.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&img_size.to_le_bytes());
        out.extend_from_slice(&2835i32.to_le_bytes());
        out.extend_from_slice(&2835i32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        for y in (0..h).rev() {
            for x in 0..w {
                let p = pixels[(y * w + x) as usize];
                out.push((p & 0xFF) as u8);
                out.push(((p >> 8) & 0xFF) as u8);
                out.push(((p >> 16) & 0xFF) as u8);
            }
            for _ in 0..pad {
                out.push(0);
            }
        }
        std::fs::write(path, out).expect("write bmp");
    }

    #[test]
    fn render_visual_snapshots_and_verify_audio() {
        let fonts = FontBank::load_system().expect("system fonts");
        let audio = WhipAudio::new();
        assert!(!audio.muted);

        let Ok(out_dir) = std::env::var("BICIAI_SNAPSHOT_DIR") else {
            return;
        };

        let w = 960i32;
        let h = 600i32;
        let bounds = RectI::new(0, 0, w, h);

        let cases = [
            ("classic", WhipTheme::ClassicLeather, false, 3u32),
            ("neon", WhipTheme::CyberNeon, true, 6u32),
            ("fire", WhipTheme::InfernalFire, false, 10u32),
        ];

        for (tag, theme, whip_mode, seed_combo) in cases {
            let mut bg = vec![0u32; (w * h) as usize];
            // Simulated modern dark desktop/IDE backdrop gradient
            for y in 0..h {
                for x in 0..w {
                    let tx = x as f32 / w as f32;
                    let ty = y as f32 / h as f32;
                    let r = (20.0 + 14.0 * tx + 8.0 * (1.0 - ty)) as u32;
                    let g = (23.0 + 10.0 * tx + 10.0 * (1.0 - ty)) as u32;
                    let b = (34.0 + 18.0 * tx + 12.0 * (1.0 - ty)) as u32;
                    bg[(y * w + x) as usize] = (255u32 << 24) | (r << 16) | (g << 8) | b;
                }
            }

            let mut engine = WhipEngine::new(1.0);
            engine.theme = theme;
            engine.whip_mode = whip_mode;
            engine.strike_count = (seed_combo as u64) * 4;
            engine.combo = seed_combo.saturating_sub(1);
            engine.motivation = 0.72;
            engine.show_toast(format!("Stil bici: {} — Ctrl+Alt+B pt. bici", theme.name_ro()));
            // Step to right after supersonic impact peak (0.23s) so shockwave, sparks, combo & quote shine
            engine.trigger_strike(440.0, 265.0, bounds, 1.0);
            for _ in 0..15 {
                engine.update(0.016, 440.0, 265.0, bounds, RectI::empty(), 1.0);
            }

            let mut ov_px = vec![0u32; (w * h) as usize];
            let mut ov_canvas = Canvas::new(&mut ov_px, w, h);
            engine.render(&mut ov_canvas, &fonts, 1.0);
            composite_premul_over_bg(&mut bg, &ov_px, w, 0, 0, w, h);

            let mut dock = DockWidget::new(1.0);
            dock.hover = DockAction::StrikeNow;
            let (dw, dh) = dock.pixel_size();
            let mut dock_px = vec![0u32; (dw * dh) as usize];
            let mut dock_canvas = Canvas::new(&mut dock_px, dw, dh);
            dock.render(&mut dock_canvas, &fonts, &engine, false);
            composite_premul_over_bg(&mut bg, &dock_px, w, (w - dw) / 2, h - dh - 18, dw, dh);

            write_bmp(&format!("{out_dir}/preview_{tag}.bmp"), &bg, w, h);
        }
    }
}
