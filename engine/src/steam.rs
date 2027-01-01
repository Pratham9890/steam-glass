//! The windows to put glass under.

use std::collections::HashSet;
use windows::core::{s, w, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct Target {
    pub hwnd: HWND,
    pub rect: RECT,
    pub monitor: HMONITOR,
    pub ppp: f32,
    pub zoomed: bool,
    pub shown: bool,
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

unsafe fn windows_of(exe: &str) -> Vec<HWND> {
    let mut all: Vec<HWND> = Vec::new();
    let _ = EnumWindows(Some(add), LPARAM(&mut all as *mut _ as isize));
    let (mut yes, mut no) = (HashSet::new(), HashSet::new());
    all.retain(|&h| {
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if !yes.contains(&pid) && !no.contains(&pid) {
            if program(pid).is_some_and(|n| n == exe.to_lowercase()) { yes.insert(pid) } else { no.insert(pid) };
        }
        yes.contains(&pid)
    });
    all
}

pub fn runs(exe: &str) -> bool {
    unsafe { !windows_of(exe).is_empty() }
}

/// Visible windows from top to bottom. Tooltips, menus and toasts are left out.
pub fn find(exe: &str) -> Vec<Target> {
    unsafe {
        let all = windows_of(exe);
        all.into_iter()
            .map(|hwnd| {
                let mut t = Target { hwnd, rect: RECT::default(), monitor: HMONITOR::default(), ppp: 1.0, zoomed: false, shown: false };
                t.refresh();
                t
            })
            .filter(|t| {
                let (w, h) = (t.rect.right - t.rect.left, t.rect.bottom - t.rect.top);
                let ex = GetWindowLongW(t.hwnd, GWL_EXSTYLE) as u32;
                t.shown && w > 240 && h > 240 && ex & WS_EX_TOOLWINDOW.0 == 0
            })
            .collect()
    }
}

#[repr(C)]
struct Accent {
    state: i32,
    flags: i32,
    color: u32,
    animation: i32,
}
#[repr(C)]
struct Attribute {
    which: u32,
    data: *mut Accent,
    size: usize,
}

/// How Windows treats the clear parts of a window of Steam.
#[derive(Clone, Copy)]
pub struct Clear {
    /// -1 stretches the frame over the whole window, 0 takes it away.
    pub margins: Option<i32>,
    /// 0 off, 2 clear with a colour, 3 blurred.
    pub accent: Option<i32>,
    /// Square corners, as the glass brings its own.
    pub square: bool,
}

pub fn clear(hwnd: HWND, how: Clear) {
    unsafe {
        if how.square {
            let v = DWMWCP_DONOTROUND;
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &v as *const _ as _, 4);
            let none = 0xFFFF_FFFEu32;
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, &none as *const _ as _, 4);
        }
        if let Some(m) = how.margins {
            let m = MARGINS { cxLeftWidth: m, cxRightWidth: m, cyTopHeight: m, cyBottomHeight: m };
            let _ = DwmExtendFrameIntoClientArea(hwnd, &m);
        }
        if let Some(state) = how.accent {
            let Ok(user) = GetModuleHandleW(w!("user32.dll")) else { return };
            let Some(set) = GetProcAddress(user, s!("SetWindowCompositionAttribute")) else { return };
            let set: unsafe extern "system" fn(HWND, *mut Attribute) -> BOOL = std::mem::transmute(set);
            let mut a = Accent { state, flags: 0, color: 0, animation: 0 };
            let mut d = Attribute { which: 19, data: &mut a, size: size_of::<Accent>() };
            let _ = set(hwnd, &mut d);
        }
    }
}

/// Undoes `clear`.
pub fn restore(hwnd: HWND) {
    clear(hwnd, Clear { margins: Some(-1), accent: Some(0), square: false });
    unsafe {
        let (round, color) = (DWMWCP_DEFAULT, 0xFFFF_FFFFu32);
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as _, 4);
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, &color as *const _ as _, 4);
    }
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
