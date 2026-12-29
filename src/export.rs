//! Saves songs as MIDI, piano sheet or AutoHotkey macro.
use crate::{arrange::{Action, Event}, model::TempoMap};

fn number(mut n: u32, out: &mut Vec<u8>) {
    let mut b = vec![n as u8 & 127];
    n >>= 7;
    while n > 0 { b.push(n as u8 & 127 | 128); n >>= 7; }
    out.extend(b.iter().rev());
}

/// `offset` is where the first event sits in the original song, so bars stay in place.
pub fn midi(events: &[Event], drums: bool, tempo: &TempoMap, offset: f64, bar: f64) -> Vec<u8> {
    let bar = if bar > 0.0 { bar } else { 4.0 };
    let zero = (tempo.beat(offset) / bar + 1e-6).floor() * bar;
    let tick = |t: f64| ((tempo.beat(t + offset) - zero).max(0.0) * 480.0).round() as u32;
    let mut list: Vec<(u32, u8, Vec<u8>)> = vec![];
    let start = tempo.0.partition_point(|m| m.0 <= zero).max(1) - 1;
    for (i, m) in tempo.0.iter().enumerate().skip(start) {
        let micros = (m.2 * 1e6).clamp(1.0, 16_000_000.0) as u32;
        let at = if i == start { 0 } else { ((m.0 - zero) * 480.0).round() as u32 };
        list.push((at, 0, [&[0xff, 0x51, 3][..], &micros.to_be_bytes()[1..]].concat()));
    }
    // 6/8 and 3/4 are written by their length in eighths
    let eighths = (bar * 2.0).round() as u8;
    let meter = if eighths % 2 == 0 { [eighths / 2, 2] } else { [eighths, 3] };
    list.push((0, 0, vec![0xff, 0x58, 4, meter[0], meter[1], 24, 8]));
    let ch = if drums { 9 } else { 0 };
    for e in events {
        let (a, b) = (tick(e.start), tick(e.end));
        list.push((a, 2, vec![0x90 | ch, e.sound, e.vel.clamp(1, 127)]));
        list.push((b.max(a + 30), 1, vec![0x80 | ch, e.sound, 0]));
    }
    list.sort_by_key(|x| (x.0, x.1));
    let mut track = vec![];
    let mut last = 0;
    for (t, _, m) in list { number(t - last, &mut track); track.extend(m); last = t; }
    track.extend([0, 0xff, 0x2f, 0]);
    [&b"MThd\0\0\0\x06\0\0\0\x01\x01\xe0MTrk"[..], &(track.len() as u32).to_be_bytes(), &track].concat()
}

fn typed(e: &Event) -> char {
    let c = e.key as char;
    if !e.shift { return c; }
    if let Some(i) = "1234567890".find(c) { b"!@#$%^&*()"[i] as char } else { c.to_ascii_uppercase() }
}

pub fn sheet(events: &[Event]) -> String {
    const STEP: f64 = 0.17;
    let (mut out, mut width, mut i) = (String::new(), 0, 0);
    while i < events.len() {
        let n = events[i..].iter().take_while(|e| e.start - events[i].start < 0.04).count();
        let keys: String = events[i..i + n].iter().map(typed).collect();
        let text = if n > 1 { format!("[{keys}]") } else { keys };
        width += text.len();
        out += &text;
        if let Some(next) = events.get(i + n) {
            let mut wait = ((next.start - events[i].start) / STEP).round() as i64 - 1;
            if wait > 0 && width > 60 { out += "\n"; width = 0; wait -= 1; }
            while wait >= 3 && width > 0 { out += " |"; wait -= 3; width += 2; if width > 90 { break; } }
            for _ in 0..wait.clamp(0, 2) { out += " "; width += 1; }
        }
        i += n;
    }
    out
}

/// Uses the finished key presses, so repeated notes never overlap
pub fn autohotkey(actions: &[Action]) -> String {
    let list: Vec<(f64, String)> = actions.iter().map(|a| {
        let k = a.key as char;
        (a.t, match a.kind { 0 => format!("{{{k} up}}"), 1 => format!("{{{k} down}}"), _ => format!("{{Shift down}}{{{k} down}}{{Shift up}}") })
    }).collect();
    let mut out = String::from("; Made with Music Player. Needs AutoHotkey v2.\n; F1 plays the song, Esc stops it.\n#Requires AutoHotkey v2.0\nSendMode \"Event\"\nSetKeyDelay -1, -1\nEsc::ExitApp\nF1::\n{\n");
    let (mut now, mut i) = (0i64, 0);
    while i < list.len() {
        let at = (list[i].0 * 1000.0).round() as i64;
        if at > now { out += &format!("    Sleep {}\n", at - now); now = at; }
        out += "    Send \"";
        while i < list.len() && (list[i].0 * 1000.0).round() as i64 == at { out += &list[i].1; i += 1; }
        out += "\"\n";
    }
    out + "}\n"
}
