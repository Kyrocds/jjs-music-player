//! Where notes go: key presses for the game, or the PC's speakers.

/// Position of each key on the keyboard (US layout), which is what games look at
pub const SCAN: [(u8, u16); 36] = [
    (b'1', 2), (b'2', 3), (b'3', 4), (b'4', 5), (b'5', 6), (b'6', 7), (b'7', 8), (b'8', 9), (b'9', 10), (b'0', 11),
    (b'q', 16), (b'w', 17), (b'e', 18), (b'r', 19), (b't', 20), (b'y', 21), (b'u', 22), (b'i', 23), (b'o', 24), (b'p', 25),
    (b'a', 30), (b's', 31), (b'd', 32), (b'f', 33), (b'g', 34), (b'h', 35), (b'j', 36), (b'k', 37), (b'l', 38),
    (b'z', 44), (b'x', 45), (b'c', 46), (b'v', 47), (b'b', 48), (b'n', 49), (b'm', 50)];
const SHIFT: u16 = 42;

/// Press or release keys in one go, so nothing can slip in between
fn send(scans: &[u16], up: bool) {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
        let list: Vec<INPUT> = scans.iter().map(|s| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT {
            wVk: MapVirtualKeyW(*s as u32, MAPVK_VSC_TO_VK) as u16, wScan: *s, dwFlags: if up { KEYEVENTF_KEYUP } else { 0 }, time: 0,
            dwExtraInfo: crate::input::OURS } } }).collect();
        if !list.is_empty() { SendInput(list.len() as u32, list.as_ptr(), std::mem::size_of::<INPUT>() as i32); }
    }
    #[cfg(not(windows))]
    LOG.lock().unwrap().extend(scans.iter().map(|s| (*s, up)));
}
#[cfg(not(windows))]
pub static LOG: std::sync::Mutex<Vec<(u16, bool)>> = std::sync::Mutex::new(vec![]);

#[derive(Clone)]
pub enum Output { Game { shift_ms: u64, swap_yz: bool }, Speakers { channel: u8, program: u8, volume: u8 } }

/// The Windows synthesizer takes a moment to open, so it is opened once and kept
#[cfg(windows)]
fn synth() -> Result<isize, String> {
    use windows_sys::Win32::Media::Audio::*;
    static OPEN: std::sync::Mutex<isize> = std::sync::Mutex::new(0);
    let mut h = OPEN.lock().unwrap();
    if *h == 0 && unsafe { midiOutOpen(&mut *h as *mut isize as *mut _, u32::MAX, 0, 0, 0) } != 0 {
        *h = 0;
        return Err("Windows could not open its built-in instrument sounds".into());
    }
    Ok(*h)
}

impl Output {
    pub fn is_game(&self) -> bool { matches!(self, Output::Game { .. }) }
    pub fn open(&self) -> Result<(), String> {
        #[cfg(windows)]
        if !self.is_game() { synth()?; }
        self.dress();
        Ok(())
    }
    /// Chosen instrument and volume
    pub fn dress(&self) {
        if let Output::Speakers { channel, program, volume } = self {
            let ch = *channel as u32;
            if ch != 9 { self.sound(0xc0 | ch | (*program as u32) << 8); }
            for c in [ch, 9] { self.sound(0xb0 | c | 7 << 8 | (*volume as u32) << 16); }
        }
    }
    fn scan(&self, key: u8) -> Option<u16> {
        let key = match (self, key) {
            (Output::Game { swap_yz: true, .. }, b'y') => b'z',
            (Output::Game { swap_yz: true, .. }, b'z') => b'y',
            (_, k) => k };
        SCAN.iter().find(|s| s.0 == key).map(|s| s.1)
    }
    fn sound(&self, _message: u32) {
        #[cfg(windows)]
        if let Ok(h) = synth() { unsafe { windows_sys::Win32::Media::Audio::midiOutShortMsg(h as _, _message); } }
    }
    /// group: (key, sound, loudness), all at the same moment
    pub fn press(&self, group: &[(u8, u8, u8)], shift: bool) {
        match self {
            Output::Game { shift_ms, .. } => {
                let pause = || if *shift_ms > 0 { std::thread::sleep(std::time::Duration::from_millis(*shift_ms)) };
                let keys: Vec<u16> = group.iter().filter_map(|g| self.scan(g.0)).collect();
                if shift { pause(); send(&[SHIFT], false); pause(); }
                send(&keys, false);
                if shift { pause(); send(&[SHIFT], true); }
            }
            Output::Speakers { channel, .. } => for g in group {
                let (ch, note) = if g.1 > 127 { (9, g.1 - 128) } else { (*channel, g.1) };
                self.sound(0x90 | ch as u32 | (note as u32) << 8 | (g.2 as u32) << 16);
            },
        }
    }
    pub fn release(&self, key: u8, sound: u8) {
        match self {
            Output::Game { .. } => if let Some(s) = self.scan(key) { send(&[s], true) },
            Output::Speakers { channel, .. } => self.sound(0x80 | if sound > 127 { 9 } else { *channel as u32 } | ((sound & 127) as u32) << 8),
        }
    }
}

/// Lets go of every key this app can press, in case one got stuck
pub fn release_everything() {
    let mut all: Vec<u16> = SCAN.iter().map(|s| s.1).collect();
    all.push(SHIFT);
    send(&all, true);
}

/// What is in front right now
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Front { Ours, Desktop, Window(isize) }

pub fn front() -> Front {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        let h = GetForegroundWindow();
        if h.is_null() { return Front::Desktop; }
        let mut pid = 0;
        GetWindowThreadProcessId(h, &mut pid);
        if pid == std::process::id() { return Front::Ours; }
        let mut class = [0u16; 64];
        let n = GetClassNameW(h, class.as_mut_ptr(), 64).max(0) as usize;
        let class = String::from_utf16_lossy(&class[..n]);
        // Desktop, taskbar, Alt+Tab, Start and the like are never "the game"
        if ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd", "XamlExplorerHostIslandWindow", "MultitaskingViewFrame", "ForegroundStaging",
            "Windows.UI.Core.CoreWindow", "TaskSwitcherWnd", "TopLevelWindowForOverflowXamlIsland"].contains(&class.as_str()) { return Front::Desktop; }
        Front::Window(h as isize)
    }
    #[cfg(not(windows))]
    match TEST_FRONT.load(std::sync::atomic::Ordering::Relaxed) { 0 => Front::Ours, 1 => Front::Desktop, n => Front::Window(n) }
}
#[cfg(not(windows))]
pub static TEST_FRONT: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(7);

pub fn title(_window: isize) -> String {
    #[cfg(windows)]
    unsafe {
        let mut t = [0u16; 80];
        let n = windows_sys::Win32::UI::WindowsAndMessaging::GetWindowTextW(_window as _, t.as_mut_ptr(), 80).max(0) as usize;
        if n > 0 { return String::from_utf16_lossy(&t[..n]); }
    }
    "the game".into()
}

/// Our own window
#[cfg(windows)]
fn own_window() -> Option<windows_sys::Win32::Foundation::HWND> {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let title: Vec<u16> = "Music Player".encode_utf16().chain([0]).collect();
    let mut w = std::ptr::null_mut();
    unsafe { loop {
        w = FindWindowExW(std::ptr::null_mut(), w, std::ptr::null(), title.as_ptr());
        if w.is_null() { return None; }
        let mut pid = 0;
        GetWindowThreadProcessId(w, &mut pid);
        if pid == std::process::id() { return Some(w); }
    } }
}
/// Blurs what is behind the window (Windows 11). Elsewhere the window is simply see-through.
#[cfg(windows)]
pub fn glass(on: bool) {
    use windows_sys::Win32::Graphics::Dwm::*;
    static WAS: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(9);
    if WAS.load(std::sync::atomic::Ordering::Relaxed) == on as u8 { return; }
    let Some(w) = own_window() else { return };
    unsafe {
        let set = |what: u32, v: u32| DwmSetWindowAttribute(w, what, &v as *const _ as _, 4);
        set(20, 1); // dark title bar
        set(38, if on { 3 } else { 1 }); // acrylic
    }
    WAS.store(on as u8, std::sync::atomic::Ordering::Relaxed);
}

/// While the mini player is open, clicking it must not take the keyboard away from the game
#[cfg(windows)]
pub fn keep_game_in_front(on: bool) {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    static WAS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !on && !WAS.load(std::sync::atomic::Ordering::Relaxed) { return; }
    unsafe {
        let Some(w) = own_window() else { return };
        let style = GetWindowLongPtrW(w, GWL_EXSTYLE);
        let new = if on { style | WS_EX_NOACTIVATE as isize } else { style & !(WS_EX_NOACTIVATE as isize) };
        if new != style { SetWindowLongPtrW(w, GWL_EXSTYLE, new); }
    }
    WAS.store(on, std::sync::atomic::Ordering::Relaxed);
}

#[cfg(windows)]
pub fn time_of_day() -> String { unsafe { let mut t = std::mem::zeroed(); windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t); format!("{}:{:02}", t.wHour, t.wMinute) } }
#[cfg(not(windows))]
pub fn time_of_day() -> String { let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()); format!("{}:{:02}", s / 3600 % 24, s / 60 % 60) }
