//! Windows only lets a process hide its own windows from capture. The engine
//! hooks the thread of a Steam window for one message, and this code, running
//! there, sets the flag. It does nothing else and is unloaded right after.

use windows::core::w;
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::*;

#[no_mangle]
pub unsafe extern "system" fn steam_glass_hook(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0 && lp.0 != 0 {
        let m = &*(lp.0 as *const CWPSTRUCT);
        if m.message == RegisterWindowMessageW(w!("SteamGlass.Affinity")) {
            let _ = SetWindowDisplayAffinity(m.hwnd, WINDOW_DISPLAY_AFFINITY(m.wParam.0 as u32));
        }
    }
    CallNextHookEx(None, code, wp, lp)
}
