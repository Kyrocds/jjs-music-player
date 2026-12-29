#![cfg_attr(windows, windows_subsystem = "windows")]
mod arrange;
mod builtin;
mod core;
mod export;
mod human;
mod input;
mod library;
mod load;
mod macros;
mod midi;
mod model;
mod output;
mod player;
mod practice;
mod remote;
mod scores;
mod shape;
mod fx;
mod more;
mod smart;
mod sng;
#[cfg(test)]
mod tests;
mod ui;

use eframe::egui;
use std::sync::{Arc, Mutex};

/// "Music Player.exe" --sort-test out.txt "Song one;Song two" shows how the smart sorter decides
fn sort_test(to: &str, names: &str) {
    let k = smart::Know::load(std::fs::read(core::home().join("knowledge.bin")).ok().as_deref());
    let mut out = format!("{} facts, {} from Wikidata\n", k.len(), k.extra);
    for n in names.split(';') {
        let show = |c: smart::Verdict| c.hits.iter().map(|h| format!("{} {:.0} [{}]", h.cat, h.score, h.why)).collect::<Vec<_>>().join(" | ");
        let log = std::cell::RefCell::new(String::new());
        let net = |h: &str, p: &str, b: Option<&str>| { let r = smart::fetch_gently(h, p, b); *log.borrow_mut() += &format!("   {h} {}\n", match &r { Ok(t) => format!("{} bytes", t.len()), Err(e) => e.clone() }); r };
        let v = smart::search(&k, n, &net);
        out += &log.borrow();
        out += &format!("## {n}\n   offline: {}\n   found: {}\n   result: {}\n", show(k.check(n, &[], &[], &Default::default(), &[])), match &v { Ok(v) => v.0.iter().map(|v| format!("{} {:.0} {}", v.cat, v.weight, v.source)).collect::<Vec<_>>().join(" | "), Err(e) => e.clone() }, show(k.check(n, &[], v.as_ref().map_or(&[][..], |v| &v.0), &Default::default(), &[])));
        let _ = std::fs::write(to, &out);
        std::thread::sleep(std::time::Duration::from_millis(2500));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let [_, a, to, names] = &args[..] { if a == "--sort-test" { sort_test(to, names); return; } }
    #[cfg(windows)]
    if !windows_setup() { return; }
    let root = core::home();
    let log = root.join("error.txt");
    std::panic::set_hook(Box::new(move |info| { let _ = std::fs::write(&log, info.to_string()); trouble(&info.to_string()); }));
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1360.0, 820.0]).with_min_inner_size([1120.0, 660.0])
            .with_title("Music Player").with_drag_and_drop(true).with_transparent(true).with_icon(ui::icon()),
        vsync: true, ..Default::default()
    };
    let core = Arc::new(Mutex::new(core::Core::new(root)));
    let (send, keys) = std::sync::mpsc::channel();
    let hears = input::listen(send);
    if let Err(e) = eframe::run_native("Music Player", options, Box::new(move |cc| {
        let ctx = cc.egui_ctx.clone();
        core::background(core.clone(), keys, move || ctx.request_repaint());
        Ok(Box::new(ui::App::new(cc, core, hears)))
    })) {
        trouble(&format!("The window could not open: {e}"));
    }
}

/// Returns false if the app is already open; two copies would both press keys.
#[cfg(windows)]
fn windows_setup() -> bool {
    use windows_sys::Win32::{Foundation::*, Media::timeBeginPeriod, System::Threading::*, UI::WindowsAndMessaging::*};
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    unsafe {
        CreateMutexW(std::ptr::null(), 0, wide("MusicPlayerForGames").as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS && std::env::var_os("MUSIC_PLAYER_HOME").is_none() {
            let w = FindWindowW(std::ptr::null(), wide("Music Player").as_ptr());
            if !w.is_null() { ShowWindow(w, SW_RESTORE); SetForegroundWindow(w); }
            return false;
        }
        timeBeginPeriod(1);
        // Windows slows down apps that are covered by a game. Not this one, or the rhythm would suffer.
        let state = PROCESS_POWER_THROTTLING_STATE { Version: 1, ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED | PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION, StateMask: 0 };
        SetProcessInformation(GetCurrentProcess(), ProcessPowerThrottling, &state as *const _ as _, std::mem::size_of_val(&state) as u32);
    }
    true
}

fn trouble(_text: &str) {
    #[cfg(windows)]
    unsafe {
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(std::ptr::null_mut(), wide(_text).as_ptr(), wide("Music Player").as_ptr(), 0x10);
    }
    #[cfg(not(windows))]
    eprintln!("{_text}");
}
