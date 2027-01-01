//! Draws the live desktop, bent as by a thick sheet of glass, right below the
//! windows of Steam. Everything stays on the graphics card.
//!
//!   steam-glass.exe                   follow Steam until it is closed
//!   steam-glass.exe --exe NAME        follow another program (for tests)
//!   steam-glass.exe --freeze          hold one picture, for a screenshot
//!   steam-glass.exe --margins N --accent N --square    see `steam::Clear`
//!   steam-glass.exe --off             let Steam be captured again and end
//!   steam-glass.exe --shot FILE.bmp   write one picture of the glass and end
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod gpu;
mod steam;

use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let after = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let exe = after("--exe").unwrap_or_else(|| "steamwebhelper.exe".into());
    let shot = after("--shot");
    let log = after("--log");
    let say = |s: String| {
        if let Some(f) = &log {
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(f) {
                let _ = writeln!(f, "{s}");
            }
        }
    };
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    if args.iter().any(|a| a == "--off") {
        for t in steam::find(&exe) {
            steam::hide(t.hwnd, false);
            steam::restore(t.hwnd);
        }
        return Ok(());
    }
    let number = |name: &str| after(name).and_then(|v| v.parse::<i32>().ok());
    let how = steam::Clear {
        margins: number("--margins"),
        accent: number("--accent"),
        square: args.iter().any(|a| a == "--square"),
    };
    let freeze = args.iter().any(|a| a == "--freeze");
    let mut frozen = false;
    let mut cleared: Vec<isize> = Vec::new();
    let start = Instant::now();
    let mut desk: Option<gpu::Desk> = None;
    let mut panes: Vec<gpu::Pane> = Vec::new();
    let mut targets: Vec<steam::Target> = Vec::new();
    let mut looked: Option<Instant> = None;
    let mut seen = false;
    let (mut frames, mut told) = (0u32, Instant::now());
    loop {
        unsafe {
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&m);
            }
        }
        if looked.is_none_or(|t| t.elapsed() > Duration::from_millis(250)) {
            looked = Some(Instant::now());
            targets = steam::find(&exe);
            seen |= !targets.is_empty();
            cleared.retain(|h| targets.iter().any(|t| t.hwnd.0 as isize == *h));
            for t in &targets {
                if !cleared.contains(&(t.hwnd.0 as isize)) {
                    steam::clear(t.hwnd, how);
                    cleared.push(t.hwnd.0 as isize);
                }
                if !frozen && !steam::hidden(t.hwnd) {
                    let ok = steam::hide(t.hwnd, true);
                    say(format!("hide {:?}: {ok}", t.hwnd));
                }
            }
            if !steam::runs(&exe) && (seen || start.elapsed() > Duration::from_secs(60)) {
                return Ok(());
            }
        }
        for t in &mut targets {
            t.refresh();
        }
        targets.retain(|t| t.shown);
        panes.retain(|p| targets.iter().any(|t| t.hwnd == p.target));
        if targets.is_empty() {
            desk = None;
            std::thread::sleep(Duration::from_millis(60));
            continue;
        }

        // One monitor at a time: that of the topmost window.
        let monitor = targets[0].monitor;
        if desk.as_ref().is_none_or(|d| d.monitor != monitor) {
            panes.clear();
            desk = match gpu::Desk::new(monitor) {
                Ok(d) => Some(d),
                Err(e) => {
                    say(format!("desktop: {}", e.message()));
                    std::thread::sleep(Duration::from_millis(400));
                    continue;
                }
            };
        }
        let d = desk.as_mut().unwrap();
        let areas: Vec<_> = targets.iter().map(|t| t.rect).collect();
        let fresh = if frozen {
            std::thread::sleep(Duration::from_millis(8));
            false
        } else { match d.update(&areas) {
            Ok(f) => f,
            Err(e) => {
                say(format!("lost: {}", e.message()));
                (desk, looked) = (None, None);
                panes.clear();
                std::thread::sleep(Duration::from_millis(300));
                continue;
            }
        } };
        if !d.ready {
            continue;
        }
        for t in targets.iter().filter(|t| t.monitor == monitor) {
            let i = match panes.iter().position(|p| p.target == t.hwnd) {
                Some(i) => i,
                None => {
                    panes.push(gpu::Pane::new(d, t.hwnd)?);
                    panes.len() - 1
                }
            };
            if panes[i].draw(d, t, fresh, shot.as_deref())? {
                frames += 1;
            }
        }
        if freeze && !frozen && !panes.is_empty() && start.elapsed() > Duration::from_millis(1500) {
            frozen = true;
            panes.iter().for_each(|p| p.show_in_capture());
            for t in &targets {
                steam::hide(t.hwnd, false);
            }
            say("frozen".into());
        }
        if shot.is_some() {
            for t in &targets {
                steam::hide(t.hwnd, false);
            }
            return Ok(());
        }
        if told.elapsed() > Duration::from_secs(2) {
            say(format!("{} windows, {:.0} frames/s", panes.len(), frames as f32 / told.elapsed().as_secs_f32()));
            (frames, told) = (0, Instant::now());
        }
    }
}
