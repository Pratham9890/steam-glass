//! The windows to put glass under.

use std::collections::HashMap;
use windows::core::{s, w, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::area::{covers, grown};

#[derive(Clone)]
pub struct Target {
    pub hwnd: HWND,
    pub rect: RECT,
    pub monitor: HMONITOR,
    pub ppp: f32,
    pub zoomed: bool,
    /// A menu: smaller corners, and frosted, as it is mostly text.
    pub menu: bool,
    /// The window with the library and the store.
    pub main: bool,
    pub shown: bool,
    /// Where windows of other programs lie in front of it.
    pub front: Vec<RECT>,
    /// One of them hides it completely.
    pub covered: bool,
}

impl Target {
    pub fn refresh(&mut self) {
        unsafe {
            let mut cloaked = 0u32;
            let _ = DwmGetWindowAttribute(self.hwnd, DWMWA_CLOAKED, &mut cloaked as *mut _ as _, 4);
            self.shown = IsWindowVisible(self.hwnd).as_bool() && !IsIconic(self.hwnd).as_bool() && cloaked == 0;
            let size = size_of::<RECT>() as u32;
            if DwmGetWindowAttribute(self.hwnd, DWMWA_EXTENDED_FRAME_BOUNDS, &mut self.rect as *mut _ as _, size).is_err() {
                self.shown = false;
            }
            self.monitor = MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST);
            self.ppp = GetDpiForWindow(self.hwnd).max(96) as f32 / 96.0;
            self.zoomed = IsZoomed(self.hwnd).as_bool();
        }
    }
}

unsafe fn program(pid: u32) -> Option<String> {
    let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
    let mut buf = [0u16; 512];
    let mut n = 512;
    let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut n).is_ok();
    let _ = CloseHandle(p);
    ok.then(|| String::from_utf16_lossy(&buf[..n as usize]).rsplit('\\').next().unwrap_or("").to_lowercase())
}

unsafe extern "system" fn add(h: HWND, l: LPARAM) -> BOOL {
    (*(l.0 as *mut Vec<HWND>)).push(h);
    true.into()
}

/// The windows of a program. `known` keeps which processes belong to it.
unsafe fn windows_of(exe: &str, known: &mut HashMap<u32, bool>) -> Vec<HWND> {
    let mut all: Vec<HWND> = Vec::new();
    let _ = EnumWindows(Some(add), LPARAM(&mut all as *mut _ as isize));
    let mut now = HashMap::new();
    all.retain(|&h| {
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        *now.entry(pid).or_insert_with(|| known.get(&pid).copied().unwrap_or_else(|| program(pid).is_some_and(|n| n == exe.to_lowercase())))
    });
    *known = now;
    all
}

/// The shadow of a window reaches about this far, in pixels.
const SHADOW: i32 = 24;

/// Finds out what lies in front of the windows, `all` being all of Steam.
pub fn order(all: &mut [Target]) {
    let mut front: Vec<(RECT, bool)> = Vec::new();
    let mut left = all.iter().filter(|t| t.shown).count();
    unsafe {
        let mut next = GetTopWindow(None);
        // The order can change on the way, so it does not walk forever.
        for _ in 0..3000 {
            let Ok(h) = next else { break };
            if left == 0 || h.0.is_null() {
                break;
            }
            next = GetWindow(h, GW_HWNDNEXT);
            if let Some(t) = all.iter_mut().find(|t| t.hwnd == h) {
                if t.shown {
                    left -= 1;
                    t.covered = front.iter().any(|(r, solid)| *solid && covers(*r, t.rect));
                    // Overlays of games and recorders lie over everything and are clear.
                    t.front = front.iter().filter(|(r, solid)| *solid || !covers(*r, t.rect)).map(|(r, _)| grown(*r, SHADOW)).collect();
                }
                continue;
            }
            let style = GetWindowLongW(h, GWL_EXSTYLE) as u32;
            if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() || style & WS_EX_TRANSPARENT.0 != 0 {
                continue;
            }
            let mut cloaked = 0u32;
            let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as _, 4);
            let mut r = RECT::default();
            if cloaked != 0 || DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, size_of::<RECT>() as u32).is_err() {
                continue;
            }
            // The taskbar is part of the desktop. What is hidden from capture,
            // like this glass, is not in the picture anyway.
            let mut name = [0u16; 32];
            let n = GetClassNameW(h, &mut name).max(0) as usize;
            let taskbar = matches!(String::from_utf16_lossy(&name[..n]).as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd");
            if r.right - r.left < 2 || r.bottom - r.top < 2 || taskbar || hidden(h) {
                continue;
            }
            front.push((r, style & WS_EX_LAYERED.0 == 0));
        }
    }
}

/// Windows and menus from top to bottom, also hidden ones, so that a menu is
/// ready before it opens. Tooltips and helper windows are left out. `None` if
/// the program does not run.
pub fn find(exe: &str, known: &mut HashMap<u32, bool>) -> Option<Vec<Target>> {
    unsafe {
        let all = windows_of(exe, known);
        if all.is_empty() {
            return None;
        }
        let found = all.into_iter()
            .map(|hwnd| {
                let mut t = Target { hwnd, rect: RECT::default(), monitor: HMONITOR::default(), ppp: 1.0, zoomed: false, menu: false, main: false, shown: false, front: Vec::new(), covered: false };
                t.refresh();
                let mut title = [0u16; 16];
                let n = GetWindowTextW(hwnd, &mut title).max(0) as usize;
                t.main = String::from_utf16_lossy(&title[..n]) == "Steam";
                t.menu = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0;
                t
            })
            .filter(|t| {
                let (w, h) = (t.rect.right - t.rect.left, t.rect.bottom - t.rect.top);
                let mut class = [0u16; 32];
                let n = GetClassNameW(t.hwnd, &mut class) as usize;
                let small = if t.menu { (90, 60) } else { (240, 240) };
                // Steam's own windows, or any visible one of a test program.
                (String::from_utf16_lossy(&class[..n]) == "SDL_app" || t.shown && exe != "steamwebhelper.exe")
                    && w > small.0 && h > small.1
            })
            .collect();
        Some(found)
    }
}

unsafe fn frame(hwnd: HWND, margin: i32, corner: DWM_WINDOW_CORNER_PREFERENCE, border: u32, see_through: bool) {
    let m = MARGINS { cxLeftWidth: margin, cxRightWidth: margin, cyTopHeight: margin, cyBottomHeight: margin };
    let _ = DwmExtendFrameIntoClientArea(hwnd, &m);
    let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &corner as *const _ as _, 4);
    let _ = DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, &border as *const _ as _, 4);
    // An empty region: nothing is blurred, but Windows respects what is clear.
    let region = CreateRectRgn(0, 0, -1, -1);
    let b = DWM_BLURBEHIND { dwFlags: DWM_BB_ENABLE | DWM_BB_BLURREGION, fEnable: see_through.into(), hRgnBlur: region, ..Default::default() };
    let _ = DwmEnableBlurBehindWindow(hwnd, &b);
    let _ = DeleteObject(region);
}

/// Makes Windows paint nothing behind the clear parts of a window. Steam
/// stretches its frame over the whole window, which would be dark there.
pub fn clear(hwnd: HWND) {
    unsafe { frame(hwnd, 0, DWMWCP_DONOTROUND, 0xFFFF_FFFE, true) }
}

/// Undoes `clear`.
pub fn restore(hwnd: HWND) {
    unsafe { frame(hwnd, -1, DWMWCP_DEFAULT, 0xFFFF_FFFF, false) }
}

pub fn hidden(hwnd: HWND) -> bool {
    let mut a = 0u32;
    unsafe { GetWindowDisplayAffinity(hwnd, &mut a).is_ok() && a == WDA_EXCLUDEFROMCAPTURE.0 }
}

/// Hides a window of another process from capture, or shows it again.
pub fn hide(hwnd: HWND, on: bool) -> bool {
    unsafe {
        let Ok(lib) = LoadLibraryW(w!("steam_glass_hook.dll")) else { return false };
        let Some(f) = GetProcAddress(lib, s!("steam_glass_hook")) else { return false };
        let f: HOOKPROC = Some(std::mem::transmute(f));
        let thread = GetWindowThreadProcessId(hwnd, None);
        let Ok(hook) = SetWindowsHookExW(WH_CALLWNDPROC, f, lib, thread) else { return false };
        let msg = RegisterWindowMessageW(w!("SteamGlass.Affinity"));
        let how = if on { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE };
        SendMessageTimeoutW(hwnd, msg, WPARAM(how.0 as usize), LPARAM(0), SMTO_ABORTIFHUNG, 1000, None);
        let _ = UnhookWindowsHookEx(hook);
        hidden(hwnd) == on
    }
}
