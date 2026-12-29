//! Macro recordings. Only key presses and pauses are read, nothing in them is ever run.
use crate::model::*;
use serde_json::Value;
use std::collections::HashMap;

/// The key and Shift that type this character on a US keyboard
pub fn typed(c: char) -> Option<(u8, bool)> {
    if c.is_ascii_lowercase() || c.is_ascii_digit() { return Some((c as u8, false)); }
    if c.is_ascii_uppercase() { return Some((c.to_ascii_lowercase() as u8, true)); }
    "!@#$%^&*()".find(c).map(|i| (b"1234567890"[i], true))
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Key { Char(u8), Shift }

fn key_name(name: &str) -> Option<Key> {
    let n = name.trim().trim_matches(['"', '\'']).to_lowercase();
    let n = n.trim_start_matches("key.").trim_start_matches("vk_");
    if n.contains("shift") { return Some(Key::Shift); }
    for p in ["key", "digit", "d", "numpad"] {
        if let Some(r) = n.strip_prefix(p) { if r.len() == 1 && r.as_bytes()[0].is_ascii_alphanumeric() { return Some(Key::Char(r.as_bytes()[0])); } }
    }
    (n.len() == 1 && n.as_bytes()[0].is_ascii_alphanumeric()).then(|| Key::Char(n.as_bytes()[0]))
}

#[derive(Default)]
struct Recorder { now: f64, down: HashMap<Key, (f64, bool)>, out: Vec<KeyPress> }

impl Recorder {
    fn full(&self) -> bool { self.out.len() > 200_000 || self.now > 36_000.0 }
    fn press(&mut self, k: Key) {
        let shift = self.down.contains_key(&Key::Shift);
        self.down.entry(k).or_insert((self.now, shift)); // key repeat is ignored
    }
    fn release(&mut self, k: Key) {
        if let (Some((start, shift)), Key::Char(key)) = (self.down.remove(&k), k) {
            self.out.push(KeyPress { start, end: self.now, key, shift });
        }
    }
    fn tap(&mut self, k: Key, extra_shift: bool) {
        if let Key::Char(key) = k {
            let shift = extra_shift || self.down.contains_key(&Key::Shift);
            self.out.push(KeyPress { start: self.now, end: self.now + 0.1, key, shift });
        }
    }
    fn finish(mut self, kind: &'static str) -> Raw {
        for k in self.down.keys().copied().collect::<Vec<_>>() { self.release(k); }
        let mut raw = Raw::new(kind);
        raw.keys = self.out;
        raw.sort();
        raw
    }
}

// ---- AutoHotkey -----------------------------------------------------------------
pub fn autohotkey(text: &str) -> Raw {
    let lines: Vec<String> = text.lines().map(|l| {
        let l = l.trim();
        if l.starts_with(';') { return String::new(); }
        l.split(" ;").next().unwrap_or("").trim().to_string()
    }).collect();
    let mut r = Recorder::default();
    ahk_block(&lines, 0, lines.len(), &mut r, 0);
    r.finish("AutoHotkey macro")
}

fn ahk_block(lines: &[String], mut i: usize, end: usize, r: &mut Recorder, depth: usize) {
    while i < end && !r.full() {
        let mut line = lines[i].trim_start_matches(['{', '}', ' ', '\t']);
        if let Some(p) = line.find("::") { line = line[p + 2..].trim(); } // "F1::Send a"
        let word: String = line.chars().take_while(|c| c.is_ascii_alphabetic()).collect::<String>().to_lowercase();
        let rest = line[word.len()..].trim_start_matches([',', ' ', '(', '\t']).trim_end_matches(')');
        match word.as_str() {
            "sleep" => r.now += rest.trim().parse::<f64>().unwrap_or(0.0).clamp(0.0, 600_000.0) / 1000.0,
            "send" | "sendinput" | "sendevent" | "sendplay" => ahk_send(rest.trim().trim_matches('"'), r),
            "loop" if depth < 8 => {
                let count = rest.trim_end_matches('{').trim().parse::<usize>().unwrap_or(1).min(10_000);
                let mut from = i + 1;
                let mut to = from + 1;
                if lines[i].ends_with('{') || lines.get(from).is_some_and(|l| l.starts_with('{')) {
                    if !lines[i].ends_with('{') { from += 1; }
                    let mut open = 1;
                    to = from;
                    while to < end {
                        if lines[to].starts_with('}') { open -= 1; }
                        if open == 0 { break; }
                        if lines[to].ends_with('{') { open += 1; }
                        to += 1;
                    }
                }
                for _ in 0..count { ahk_block(lines, from, to.min(end), r, depth + 1); if r.full() { break; } }
                i = to; continue;
            }
            _ => {}
        }
        i += 1;
    }
}

fn ahk_send(text: &str, r: &mut Recorder) {
    let c: Vec<char> = text.chars().collect();
    let (mut i, mut shift, mut other) = (0, false, false);
    while i < c.len() {
        match c[i] {
            '+' => { shift = true; i += 1; continue; }
            '^' | '!' | '#' => { other = true; i += 1; continue; }
            '{' => {
                let end = c[i + 1..].iter().position(|x| *x == '}').map_or(c.len(), |p| i + 1 + p);
                let inner: String = c[i + 1..end].iter().collect();
                let mut w = inner.split_whitespace();
                if let Some(k) = w.next().and_then(key_name) {
                    match w.next().map(|s| s.to_lowercase()).as_deref() {
                        Some("down") => r.press(k), Some("up") => r.release(k), _ => if !other { r.tap(k, shift) } }
                } else if let Some((k, _)) = inner.chars().next().filter(|_| inner.chars().count() == 1).and_then(typed) {
                    r.tap(Key::Char(k), true);
                }
                i = end;
            }
            x => if let (Some((k, s)), false) = (typed(x), other) { r.tap(Key::Char(k), s || shift); },
        }
        shift = false; other = false; i += 1;
    }
}

// ---- Logitech G HUB -------------------------------------------------------------
pub fn logitech(text: &str) -> Raw {
    let mut r = Recorder::default();
    for line in text.lines() {
        let line = line.split("--").next().unwrap_or("");
        for call in line.split(')') {
            let Some((name, args)) = call.rsplit_once('(') else { continue };
            let args = args.split(',').map(|a| a.trim());
            let name = name.trim_end();
            if name.ends_with("Sleep") {
                r.now += args.filter_map(|a| a.parse::<f64>().ok()).next().unwrap_or(0.0).clamp(0.0, 600_000.0) / 1000.0;
            } else {
                for k in args.filter(|a| a.starts_with(['"', '\''])).filter_map(key_name) {
                    if name.ends_with("PressAndReleaseKey") { r.tap(k, false) }
                    else if name.ends_with("PressKey") { r.press(k) }
                    else if name.ends_with("ReleaseKey") { r.release(k) }
                }
            }
        }
        if r.full() { break; }
    }
    r.finish("Logitech macro")
}

// ---- TinyTask -------------------------------------------------------------------
pub fn tinytask(data: &[u8]) -> Result<Raw, String> {
    let mut r = Recorder::default();
    let mut first = None;
    let word = |c: &[u8], i: usize| u32::from_le_bytes([c[i], c[i + 1], c[i + 2], c[i + 3]]);
    for c in data.chunks_exact(20) { // Windows EVENTMSG records
        let (message, key, time) = (word(c, 0), word(c, 4) & 0xff, word(c, 12));
        if !(0x100..=0x20e).contains(&message) { return Err("this isn't a TinyTask recording I can read".into()); }
        r.now = time.wrapping_sub(*first.get_or_insert(time)) as f64 / 1000.0;
        let k = match key { 0x10 | 0xa0 | 0xa1 => Key::Shift, 0x30..=0x39 => Key::Char(key as u8),
            0x41..=0x5a => Key::Char(key as u8 + 32), _ => continue };
        match message { 0x100 | 0x104 => r.press(k), 0x101 | 0x105 => r.release(k), _ => {} }
    }
    Ok(r.finish("TinyTask macro"))
}

// ---- Razer Synapse --------------------------------------------------------------
pub fn razer(doc: &roxmltree::Document) -> Raw {
    let mut r = Recorder::default();
    let mut code = None;
    let flush = |code: &mut Option<Key>, r: &mut Recorder| if let Some(k) = code.take() { r.tap(k, false) };
    for n in doc.descendants().filter(|n| n.is_element()) {
        let text = n.text().unwrap_or("").trim();
        match n.tag_name().name().to_lowercase().as_str() {
            "delay" => {
                flush(&mut code, &mut r);
                let v = text.parse::<f64>().unwrap_or(0.0).clamp(0.0, 600_000.0);
                r.now += if text.contains('.') { v } else { v / 1000.0 };
            }
            "makecode" => {
                flush(&mut code, &mut r);
                code = text.parse::<u16>().ok().and_then(|s| if s == 42 || s == 54 { Some(Key::Shift) } else {
                    crate::output::SCAN.iter().find(|x| x.1 == s).map(|x| Key::Char(x.0)) });
            }
            "state" => if let Some(k) = code.take() {
                if text == "1" || text.eq_ignore_ascii_case("up") { r.release(k) } else { r.press(k) }
            },
            _ => {}
        }
    }
    flush(&mut code, &mut r);
    r.finish("Razer macro")
}

// ---- JSON and CSV recordings ----------------------------------------------------
struct Row { time: Option<f64>, delay: Option<f64>, key: String, state: String, length: Option<f64>, ms: bool }

pub fn json(text: &str) -> Result<Raw, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("this JSON is damaged ({e})"))?;
    if let Some(raw) = tone_js(&v) { return Ok(raw); }
    fn find(v: &Value) -> Option<Vec<Row>> {
        match v {
            Value::Array(a) => {
                let rows: Vec<Row> = a.iter().filter_map(row).collect();
                if !rows.is_empty() { Some(rows) } else { a.iter().find_map(find) }
            }
            Value::Object(o) => o.values().find_map(find),
            _ => None,
        }
    }
    fn row(v: &Value) -> Option<Row> {
        let o = v.as_object()?;
        let get = |names: &[&str]| o.iter().find(|(k, _)| names.contains(&k.to_lowercase().as_str()));
        let n = |v: Option<(&String, &Value)>| v.and_then(|(_, v)| v.as_f64().or_else(|| v.as_str()?.parse().ok()));
        let key = get(&["key", "k", "char", "keyname", "button", "code"])?.1;
        let time = get(&["time", "t", "timestamp", "start", "at", "ms", "time_ms"]);
        Some(Row { ms: time.is_some_and(|t| t.0.contains("ms")),
            time: n(time), delay: n(get(&["delay", "wait", "delta"])),
            key: key.as_str().map(|s| s.to_string()).unwrap_or_else(|| key.to_string()),
            state: get(&["type", "event", "action", "state", "event_type"]).map(|v| v.1.to_string().to_lowercase()).unwrap_or_default(),
            length: n(get(&["duration", "hold", "length"])) })
    }
    rows(find(&v).ok_or("I found no key presses or notes in this JSON file")?, "JSON recording")
}

pub fn csv(text: &str) -> Result<Raw, String> {
    let sep = if text.contains(';') { ';' } else if text.contains(',') { ',' } else { '\t' };
    let mut out = vec![];
    for line in text.lines() {
        let f: Vec<&str> = line.split(sep).map(|x| x.trim().trim_matches('"')).collect();
        let time = f.iter().find_map(|x| x.parse::<f64>().ok().filter(|_| x.len() > 1 || f.len() == 2));
        let state = f.iter().find(|x| ["down", "up", "press", "release", "keydown", "keyup"].contains(&x.to_lowercase().as_str()));
        let key = f.iter().rev().find(|x| key_name(x).is_some() && Some(*x) != state);
        if let (Some(t), Some(k)) = (time, key) {
            out.push(Row { time: Some(t), delay: None, key: k.to_string(), state: state.map(|s| s.to_lowercase()).unwrap_or_default(), length: None, ms: false });
        }
    }
    rows(out, "CSV recording")
}

fn rows(rows: Vec<Row>, kind: &'static str) -> Result<Raw, String> {
    if rows.is_empty() { return Err("I found no key presses in this file".into()); }
    // Milliseconds or seconds? Real songs have gaps well under 5 seconds
    let times: Vec<f64> = rows.iter().filter_map(|r| r.time).collect();
    let mut gaps: Vec<f64> = times.windows(2).map(|w| w[1] - w[0]).filter(|g| *g > 0.0).collect();
    gaps.sort_by(f64::total_cmp);
    let ms = rows.iter().any(|r| r.ms) || gaps.get(gaps.len() / 2).is_some_and(|g| *g >= 5.0);
    let delays_ms = rows.iter().filter_map(|r| r.delay).fold(0.0, f64::max) >= 10.0;
    let first = times.iter().copied().fold(f64::MAX, f64::min);
    let mut r = Recorder::default();
    for row in rows {
        if let Some(t) = row.time { r.now = (t - first) / if ms { 1000.0 } else { 1.0 }; }
        else if let Some(d) = row.delay { r.now += d.max(0.0) / if delays_ms { 1000.0 } else { 1.0 }; }
        let single = row.key.chars().next().filter(|_| row.key.chars().count() == 1).and_then(typed);
        let (k, shift) = match (single, key_name(&row.key)) { (Some((c, s)), _) => (Key::Char(c), s), (None, Some(k)) => (k, false), _ => continue };
        if row.state.contains("down") || row.state.contains("press") { r.press(k) }
        else if row.state.contains("up") || row.state.contains("release") { r.release(k) }
        else {
            r.tap(k, shift);
            if let (Some(l), Some(o)) = (row.length, r.out.last_mut()) { o.end = o.start + l.max(0.0) / if ms { 1000.0 } else { 1.0 }; }
        }
        if r.full() { break; }
    }
    Ok(r.finish(kind))
}

/// JSON made by Tone.js / @tonejs/midi
fn tone_js(v: &Value) -> Option<Raw> {
    let mut raw = Raw::new("Tone.js JSON");
    for (i, t) in v.get("tracks")?.as_array()?.iter().enumerate() {
        raw.tracks.push(String::new());
        let drum = t.get("channel").and_then(|c| c.as_u64()) == Some(9)
            || t.pointer("/instrument/percussion").and_then(|p| p.as_bool()) == Some(true);
        for n in t.get("notes").and_then(|n| n.as_array()).into_iter().flatten() {
            let (Some(p), Some(s)) = (n.get("midi").and_then(|m| m.as_u64()), n.get("time").and_then(|m| m.as_f64())) else { continue };
            let f = |k: &str, d: f64| n.get(k).and_then(|x| x.as_f64()).unwrap_or(d);
            raw.notes.push(RawNote { start: s, end: s + f("duration", 0.2), channel: if drum { 9 } else { 0 }, pitch: p.min(127) as u8,
                vel: (f("velocity", 0.7) * 127.0).clamp(1.0, 127.0) as u8, beat: s * 2.0, track: i });
        }
    }
    raw.sort();
    (!raw.notes.is_empty()).then_some(raw)
}
