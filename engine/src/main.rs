//! Draws the live desktop, bent as by a thick sheet of glass, right below the
//! windows of Steam. Everything stays on the graphics card.
//!
//!   steam-glass.exe                   follow Steam until it is closed
//!   steam-glass.exe --stay            wait for Steam, also after it is closed
//!   steam-glass.exe --exe NAME        follow another program (for tests)
//!   steam-glass.exe --freeze          hold one picture, for a screenshot
//!   steam-glass.exe --off             let Steam be captured again and end
//!   steam-glass.exe --shot FILE.bmp   write one picture of the glass and end
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod area;
mod gpu;
mod link;
mod look;
mod steam;

use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::Foundation::E_ACCESSDENIED;
use windows::Win32::Graphics::Dxgi::DXGI_ERROR_ACCESS_LOST;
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
        for t in steam::find(&exe, &mut Default::default()).unwrap_or_default() {
            steam::hide(t.hwnd, false);
            steam::restore(t.hwnd);
        }
        return Ok(());
    }
    look::load();
    // Two at once would put glass below glass.
    if !link::listen() && shot.is_none() {
        return Ok(());
    }
    let stay = args.iter().any(|a| a == "--stay");
    let freeze = args.iter().any(|a| a == "--freeze");
    let mut frozen = false;
    let mut cleared: Vec<isize> = Vec::new();
    let start = Instant::now();
    // Each monitor with the glass on it.
    let mut desks: Vec<(gpu::Desk, Vec<gpu::Pane>)> = Vec::new();
    let mut known = Default::default();
    // When something last moved or changed, and when Steam was last in sight.
    let (mut active, mut sight) = (Instant::now(), Instant::now());
    let mut looked: Option<Instant> = None;
    let mut seen = false;
    let mut all: Vec<steam::Target> = Vec::new();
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
            let found = steam::find(&exe, &mut known);
            let runs = found.is_some();
            all = found.unwrap_or_default();
            seen |= !all.is_empty();
            cleared.retain(|h| all.iter().any(|t| t.hwnd.0 as isize == *h));
            for t in &all {
                if !cleared.contains(&(t.hwnd.0 as isize)) {
                    steam::clear(t.hwnd);
                    cleared.push(t.hwnd.0 as isize);
                }
            }
            if !runs && stay {
                desks.clear();
                frozen = false;
                std::thread::sleep(Duration::from_secs(1));
                looked = None;
                continue;
            }
            if !runs && (seen || start.elapsed() > Duration::from_secs(60)) {
                return Ok(());
            }
        }
        for t in &mut all {
            let was = (t.rect, t.shown);
            t.refresh();
            if was != (t.rect, t.shown) {
                active = Instant::now();
            }
            // Windows refuses this for a window that is not open yet.
            // Steam may also be too busy to listen, so it is told until it does.
            if t.shown && frozen == steam::hidden(t.hwnd) {
                let ok = steam::hide(t.hwnd, !frozen);
                say(format!("hide {:?} {}: {ok}", t.hwnd, !frozen));
            }
        }
        steam::order(&mut all);
        let targets: Vec<&steam::Target> = all.iter().filter(|t| t.shown).collect();
        for (d, panes) in &mut desks {
            panes.retain(|p| targets.iter().any(|t| t.hwnd == p.target && t.monitor == d.monitor));
        }
        if targets.iter().any(|t| !t.covered) {
            sight = Instant::now();
        } else {
            // Nothing to see: a game in full screen gets the whole computer.
            if sight.elapsed() > Duration::from_millis(600) {
                desks.iter_mut().for_each(|(d, _)| d.rest());
            }
            if targets.is_empty() && sight.elapsed() > Duration::from_secs(20) {
                desks.clear();
            }
            std::thread::sleep(Duration::from_millis(30));
            continue;
        }
        desks.retain(|(d, _)| targets.iter().any(|t| t.monitor == d.monitor));
        for t in &targets {
            if !desks.iter().any(|(d, _)| d.monitor == t.monitor) {
                match gpu::Desk::new(t.monitor) {
                    Ok(d) => desks.push((d, Vec::new())),
                    Err(e) => {
                        say(format!("desktop: {}", e.message()));
                        std::thread::sleep(Duration::from_millis(400));
                    }
                }
            }
        }

        let wait = 12 / desks.len().max(1) as u32;
        let mut lost = Vec::new();
        for (d, panes) in &mut desks {
            let here: Vec<&&steam::Target> = targets.iter().filter(|t| t.monitor == d.monitor && !t.covered).collect();
            // What changes while it is covered is caught up with later.
            panes.iter_mut().filter(|p| !here.iter().any(|t| t.hwnd == p.target)).for_each(|p| p.stale());
            if here.is_empty() {
                d.rest();
                continue;
            }
            let fresh = if frozen {
                std::thread::sleep(Duration::from_millis(8));
                None
            } else {
                match d.update(wait) {
                    Ok(f) => f,
                    Err(e) => {
                        say(format!("lost: {}", e.message()));
                        // Another resolution or graphics card needs a new start.
                        if e.code() != DXGI_ERROR_ACCESS_LOST && e.code() != E_ACCESSDENIED {
                            lost.push(d.monitor);
                        }
                        std::thread::sleep(Duration::from_millis(100));
                        continue;
                    }
                }
            };
            for t in here {
                let i = match panes.iter().position(|p| p.target == t.hwnd) {
                    Some(i) => i,
                    None if !d.ready => continue,
                    None => {
                        panes.push(gpu::Pane::new(d, t.hwnd)?);
                        if frozen {
                            panes[panes.len() - 1].show_in_capture();
                        }
                        panes.len() - 1
                    }
                };
                // Held or not, a window that moves needs what is behind it there.
                let part = panes[i].sync(d, t, fresh.as_deref().unwrap_or(&[]))?;
                if part.is_some() {
                    active = Instant::now();
                }
                if panes[i].draw(d, t, part, shot.as_deref())? {
                    frames += 1;
                }
            }
        }
        desks.retain(|(d, _)| !lost.contains(&d.monitor));
        let any = desks.iter().any(|(_, p)| !p.is_empty());
        let hold = freeze && start.elapsed() > Duration::from_millis(1500) || look::get().shots;
        if frozen && !hold {
            // Steam hides again at the next turn.
            frozen = false;
            desks.iter_mut().flat_map(|(_, p)| p).for_each(|p| p.hide_from_capture());
        }
        if hold && !frozen && any {
            frozen = true;
            desks.iter().flat_map(|(_, p)| p).for_each(|p| p.show_in_capture());
            for t in &targets {
                steam::hide(t.hwnd, false);
            }
            say("frozen".into());
        }
        if shot.is_some() && any {
            for t in &targets {
                steam::hide(t.hwnd, false);
            }
            return Ok(());
        }
        // Windows keeps adding up what changes in the meantime.
        if active.elapsed() > Duration::from_millis(300) {
            std::thread::sleep(Duration::from_millis(14));
        }
        if told.elapsed() > Duration::from_secs(2) {
            say(format!("{} windows, {:.0} frames/s", desks.iter().map(|(_, p)| p.len()).sum::<usize>(), frames as f32 / told.elapsed().as_secs_f32()));
            (frames, told) = (0, Instant::now());
        }
    }
}
