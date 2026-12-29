//! Hotkeys: hears real key presses everywhere in Windows, and tells them apart from our own.
use serde::{Deserialize, Serialize};
use std::sync::mpsc::Sender;

/// Marks the key presses this app makes, so they can never trigger its hotkeys
pub const OURS: usize = 0x4D55_5349;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Hotkey { pub vk: u8, #[serde(default)] pub ctrl: bool, #[serde(default)] pub alt: bool, #[serde(default)] pub shift: bool, pub name: String }

impl Hotkey {
    pub fn plain(vk: u8) -> Self { Hotkey { vk, ctrl: false, alt: false, shift: false, name: known_name(vk).unwrap_or_default() } }
    pub fn label(&self) -> String {
        format!("{}{}{}{}", if self.ctrl { "Ctrl + " } else { "" }, if self.alt { "Alt + " } else { "" }, if self.shift { "Shift + " } else { "" }, self.name)
    }
    pub fn same_keys(&self, o: &Hotkey) -> bool { (self.vk, self.ctrl, self.alt, self.shift) == (o.vk, o.ctrl, o.alt, o.shift) }
    /// Does this key write something when it's pressed alone?
    pub fn types(&self) -> bool { !self.ctrl && !self.alt && matches!(self.vk, 0x08 | 0x09 | 0x0d | 0x20 | 0x30..=0x39 | 0x41..=0x5a | 0x60..=0x6f | 0xba..=0xc0 | 0xdb..=0xdf | 0xe2) }
}

pub fn known_name(vk: u8) -> Option<String> {
    Some(match vk {
        0x70..=0x87 => format!("F{}", vk - 0x6f),
        0x30..=0x39 | 0x41..=0x5a => (vk as char).to_string(),
        0x60..=0x69 => format!("Num {}", vk - 0x60),
        0x6a => "Num *".into(), 0x6b => "Num +".into(), 0x6d => "Num -".into(), 0x6e => "Num .".into(), 0x6f => "Num /".into(),
        0x08 => "Backspace".into(), 0x09 => "Tab".into(), 0x0d => "Enter".into(), 0x20 => "Space".into(), 0x14 => "Caps Lock".into(), 0x90 => "Num Lock".into(),
        0x21 => "Page Up".into(), 0x22 => "Page Down".into(), 0x23 => "End".into(), 0x24 => "Home".into(),
        0x25 => "Left".into(), 0x26 => "Up".into(), 0x27 => "Right".into(), 0x28 => "Down".into(),
        0x2c => "Print Screen".into(), 0x2d => "Insert".into(), 0x2e => "Delete".into(), 0x13 => "Pause".into(), 0x91 => "Scroll Lock".into(), 0x5d => "Menu".into(),
        0xad => "Mute".into(), 0xae => "Volume Down".into(), 0xaf => "Volume Up".into(),
        0xb0 => "Media Next".into(), 0xb1 => "Media Previous".into(), 0xb2 => "Media Stop".into(), 0xb3 => "Media Play".into(),
        _ => return None })
}

/// A note key going down or up, for the recorder
#[derive(Clone, Debug)]
pub struct NoteKey { pub key: u8, pub shift: bool, pub down: bool, pub at: std::time::Instant }
/// Set only while recording. Nothing is listened to otherwise.
pub static NOTES: std::sync::Mutex<Option<Sender<NoteKey>>> = std::sync::Mutex::new(None);

/// Remembers which keys are down, so holding a key counts as one press
pub struct Keys { down: [Option<u32>; 256] }
impl Keys {
    pub fn new() -> Self { Keys { down: [None; 256] } }
    /// Returns true for a new press. `time` is in milliseconds.
    pub fn event(&mut self, vk: u8, press: bool, time: u32) -> bool {
        let before = std::mem::replace(&mut self.down[vk as usize], press.then_some(time));
        // A held key repeats many times a second. After a longer silence its release got lost
        // (this happens when an administrator window is in front), so it counts as a new press.
        press && before.is_none_or(|t| time.wrapping_sub(t) > 1200)
    }
    pub fn is_down(&self, vk: u8) -> bool { self.down[vk as usize].is_some() }
}

#[cfg(windows)]
pub fn listen(send: Sender<Hotkey>) -> bool {
    use std::cell::RefCell;
    use windows_sys::Win32::{Foundation::*, System::{LibraryLoader::GetModuleHandleW, Threading::*}, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};
    struct State { send: Sender<Hotkey>, keys: Keys }
    thread_local!(static STATE: RefCell<Option<State>> = const { RefCell::new(None) });

    unsafe extern "system" fn hook(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
        if code == HC_ACTION as i32 {
            let k = &*(l as *const KBDLLHOOKSTRUCT);
            if k.dwExtraInfo != OURS && k.vkCode < 256 {
                STATE.with_borrow_mut(|s| if let Some(s) = s {
                    let vk = k.vkCode as usize;
                    let press = matches!(w as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
                    let fresh = s.keys.event(vk as u8, press, k.time);
                    if let Ok(notes) = NOTES.try_lock() {
                        if let (Some(n), Some(key)) = (&*notes, crate::output::SCAN.iter().find(|x| x.1 as u32 == k.scanCode)) {
                            let shift = s.keys.is_down(VK_LSHIFT as u8) || s.keys.is_down(VK_RSHIFT as u8);
                            if fresh || !press { let _ = n.send(NoteKey { key: key.0, shift, down: press, at: std::time::Instant::now() }); }
                        }
                    }
                    // Shift, Ctrl, Alt and Windows only count together with another key
                    if fresh && !matches!(vk as u16, VK_SHIFT | VK_CONTROL | VK_MENU | VK_LSHIFT..=VK_RMENU | VK_LWIN | VK_RWIN) {
                        // The app itself only ever presses Shift, so Windows can be asked about the others
                        let on = |v: u16| GetAsyncKeyState(v as i32) as u16 & 0x8000 != 0;
                        let shift = s.keys.is_down(VK_LSHIFT as u8) || s.keys.is_down(VK_RSHIFT as u8);
                        let name = known_name(vk as u8).unwrap_or_else(|| {
                            let mut text = [0u16; 40];
                            let n = GetKeyNameTextW(((k.scanCode & 0xff) << 16 | (k.flags & 1) << 24) as i32, text.as_mut_ptr(), 40);
                            if n > 0 { String::from_utf16_lossy(&text[..n as usize]) } else { format!("Key {vk}") }
                        });
                        let _ = s.send.send(Hotkey { vk: vk as u8, ctrl: on(VK_CONTROL), alt: on(VK_MENU), shift: shift && on(VK_SHIFT), name });
                    }
                });
            }
        }
        CallNextHookEx(std::ptr::null_mut(), code, w, l)
    }

    let (tell, told) = std::sync::mpsc::channel();
    std::thread::spawn(move || unsafe {
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        STATE.set(Some(State { send, keys: Keys::new() }));
        let h = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), GetModuleHandleW(std::ptr::null()), 0);
        let _ = tell.send(!h.is_null());
        let mut m: MSG = std::mem::zeroed();
        while GetMessageW(&mut m, std::ptr::null_mut(), 0, 0) > 0 {}
    });
    told.recv().unwrap_or(false)
}
#[cfg(not(windows))]
pub fn listen(send: Sender<Hotkey>) -> bool { *TEST_KEYS.lock().unwrap() = Some(send); true }
#[cfg(not(windows))]
pub static TEST_KEYS: std::sync::Mutex<Option<Sender<Hotkey>>> = std::sync::Mutex::new(None);

/// Windows doesn't send the listener above any keys while our own window is in front
/// (the window toolkit reads the keyboard itself). Then the keyboard is asked directly.
pub struct OwnWindow { keys: [bool; 256], active: bool }
impl OwnWindow {
    pub fn new() -> Self { OwnWindow { keys: [false; 256], active: false } }
    #[cfg(windows)]
    pub fn pressed(&mut self, in_front: bool) -> Vec<Hotkey> {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
        let entering = in_front && !self.active;
        self.active = in_front;
        let mut out = vec![];
        if !in_front { return out; }
        let state = |v: u16| unsafe { GetAsyncKeyState(v as i32) as u16 };
        for vk in 0x08..=0xfeu16 {
            if matches!(vk, VK_SHIFT | VK_CONTROL | VK_MENU | VK_LSHIFT..=VK_RMENU | VK_LWIN | VK_RWIN | VK_PACKET) { continue; }
            let s = state(vk);
            let (down, tapped) = (s & 0x8000 != 0, s & 1 != 0); // tapped: pressed since the last look
            let before = std::mem::replace(&mut self.keys[vk as usize], down);
            if entering || before || !(down || tapped) { continue; }
            let on = |v: u16| state(v) & 0x8000 != 0;
            let name = known_name(vk as u8).unwrap_or_else(|| unsafe {
                let mut text = [0u16; 40];
                let n = GetKeyNameTextW((MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) << 16) as i32, text.as_mut_ptr(), 40);
                if n > 0 { String::from_utf16_lossy(&text[..n as usize]) } else { format!("Key {vk}") }
            });
            out.push(Hotkey { vk: vk as u8, ctrl: on(VK_CONTROL), alt: on(VK_MENU), shift: on(VK_SHIFT), name });
        }
        out
    }
    #[cfg(not(windows))]
    pub fn pressed(&mut self, in_front: bool) -> Vec<Hotkey> { self.active = in_front; self.keys[0] = false; vec![] }
}
