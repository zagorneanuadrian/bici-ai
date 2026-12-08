use std::ptr::null;

use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos, SetForegroundWindow,
    TrackPopupMenu, HICON, MF_CHECKED, MF_SEPARATOR, MF_STRING, TPM_BOTTOMALIGN, TPM_LEFTALIGN,
    TPM_RIGHTBUTTON, WM_APP,
};

use crate::whip::{AutoMode, WhipEngine, WhipTheme};
use crate::win_util::to_wide;

pub const WM_TRAY_ICON: u32 = WM_APP + 1;

pub const CMD_STRIKE_NOW: usize = 1001;
pub const CMD_TOGGLE_WHIP_MODE: usize = 1002;
pub const CMD_CYCLE_AUTO: usize = 1003;
pub const CMD_THEME_CLASSIC: usize = 1004;
pub const CMD_THEME_NEON: usize = 1005;
pub const CMD_THEME_FIRE: usize = 1006;
pub const CMD_TOGGLE_MUTE: usize = 1007;
pub const CMD_TOGGLE_DOCK: usize = 1008;
pub const CMD_RESET_COUNT: usize = 1009;
pub const CMD_EXIT: usize = 1010;

pub struct TrayIcon {
    hwnd: HWND,
    hicon: HICON,
    added: bool,
}

impl TrayIcon {
    pub fn new(hwnd: HWND, hicon: HICON) -> Self {
        let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = 1;
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY_ICON;
        nid.hIcon = hicon;

        let tip = to_wide("BiciAI — Bici pentru AI (Ctrl+Alt+B)");
        let copy_len = tip.len().min(nid.szTip.len());
        nid.szTip[..copy_len].copy_from_slice(&tip[..copy_len]);

        let added = unsafe { Shell_NotifyIconW(NIM_ADD, &nid) != 0 };
        Self { hwnd, hicon, added }
    }

    pub fn show_context_menu(&self, engine: &WhipEngine, muted: bool, dock_visible: bool) {
        unsafe {
            let hmenu = CreatePopupMenu();
            if hmenu.is_null() {
                return;
            }

            let add_item = |id: usize, label: &str, checked: bool| {
                let w = to_wide(label);
                let flags = MF_STRING | if checked { MF_CHECKED } else { 0 };
                AppendMenuW(hmenu, flags, id, w.as_ptr());
            };

            add_item(CMD_STRIKE_NOW, "Biciuiește acum! (Ctrl+Alt+B)", false);
            add_item(
                CMD_TOGGLE_WHIP_MODE,
                "Mod Bici interactiv (Ctrl+Alt+M)",
                engine.whip_mode,
            );
            let auto_label = match engine.auto_mode {
                AutoMode::Off => "Auto-Bici: Oprit (Ctrl+Alt+A)",
                AutoMode::Normal => "Auto-Bici: Pornit (2.6s)",
                AutoMode::Turbo => "Auto-Bici: TURBO (1.0s)",
            };
            add_item(CMD_CYCLE_AUTO, auto_label, engine.auto_mode != AutoMode::Off);

            AppendMenuW(hmenu, MF_SEPARATOR, 0, null());

            add_item(
                CMD_THEME_CLASSIC,
                "Stil: Piele Clasică",
                engine.theme == WhipTheme::ClassicLeather,
            );
            add_item(
                CMD_THEME_NEON,
                "Stil: Cyber Neon",
                engine.theme == WhipTheme::CyberNeon,
            );
            add_item(
                CMD_THEME_FIRE,
                "Stil: Foc Infernal",
                engine.theme == WhipTheme::InfernalFire,
            );

            AppendMenuW(hmenu, MF_SEPARATOR, 0, null());

            add_item(CMD_TOGGLE_MUTE, "Sunet bici activ", !muted);
            add_item(
                CMD_TOGGLE_DOCK,
                if dock_visible {
                    "Ascunde panoul (Ctrl+Alt+H)"
                } else {
                    "Afișează panoul (Ctrl+Alt+H)"
                },
                false,
            );
            add_item(
                CMD_RESET_COUNT,
                &format!("Resetează contorul ({})", engine.strike_count),
                false,
            );

            AppendMenuW(hmenu, MF_SEPARATOR, 0, null());
            add_item(CMD_EXIT, "Ieșire", false);

            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            SetForegroundWindow(self.hwnd);
            TrackPopupMenu(
                hmenu,
                TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON,
                pt.x,
                pt.y,
                0,
                self.hwnd,
                null(),
            );
            DestroyMenu(hmenu);
        }
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        unsafe {
            if self.added {
                let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
                nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
                nid.hWnd = self.hwnd;
                nid.uID = 1;
                Shell_NotifyIconW(NIM_DELETE, &nid);
            }
            if !self.hicon.is_null() {
                DestroyIcon(self.hicon);
            }
        }
    }
}
