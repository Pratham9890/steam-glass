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

#[derive(Clone)]
pub struct Target {
    pub hwnd: HWND,
    pub rect: RECT,
    pub monitor: HMONITOR,
    pub ppp: f32,
    pub zoomed: bool,
    /// A menu: smaller corners, and frosted, as it is mostly text.
    pub menu: bool,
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

/// Windows and menus from top to bottom, also hidden ones, so that a menu is
/// ready before it opens. Tooltips and helper windows are left out.
pub fn find(exe: &str) -> Vec<Target> {
    unsafe {
        let all = windows_of(exe);
        all.into_iter()
            .map(|hwnd| {
                let mut t = Target { hwnd, rect: RECT::default(), monitor: HMONITOR::default(), ppp: 1.0, zoomed: false, menu: false, shown: false };
                t.refresh();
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
            .collect()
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
