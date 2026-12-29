//! Effects: small machines that change the notes of a song. Each has one strength from 1 to 100.
use crate::{arrange::{is_black, piano_key, Event}, human::Dice, model::*};
use std::collections::BTreeMap;

pub struct Fx { pub id: &'static str, pub name: &'static str, pub about: &'static str, pub group: &'static str, pub on: u8, pub start: u8 } // on: 1 drums, 2 piano, 3 both
const fn f(id: &'static str, group: &'static str, on: u8, start: u8, name: &'static str, about: &'static str) -> Fx { Fx { id, name, about, group, on, start } }
pub const GROUPS: [&str; 8] = ["Tempo", "Rhythm", "Notes in, notes out", "Scales", "Harmony", "Piano style", "Drum style", "Whole song"];
pub static ALL: [Fx; 92] = [
    f("accel", "Tempo", 3, 30, "Speed up", "Gets faster and faster until the end"),
    f("decel", "Tempo", 3, 30, "Slow down", "Gets slower and slower until the end"),
    f("grand", "Tempo", 3, 50, "Grand ending", "Takes its time for the last two bars"),
    f("wake", "Tempo", 3, 50, "Slow start", "The first four bars get up to speed"),
    f("waves", "Tempo", 3, 30, "Waves", "The tempo swells and sinks again"),
    f("panic", "Tempo", 3, 40, "Nervous", "Jumps between too fast and too slow every bar"),
    f("rushbar", "Tempo", 3, 30, "Rush the fills", "The last beat of every fourth bar hurries"),
    f("breath", "Tempo", 3, 40, "Take a breath", "A tiny pause before every eighth bar"),
    f("laid", "Rhythm", 3, 40, "Laid back", "Notes between the beats come a little late"),
    f("push", "Rhythm", 3, 40, "Pushed", "Notes between the beats come a little early"),
    f("swing16", "Rhythm", 3, 60, "Swing sixteenths", "Every second sixteenth note swings"),
    f("grid8", "Rhythm", 3, 100, "Snap to eighths", "Pulls notes to the eighth note grid"),
    f("grid16", "Rhythm", 3, 100, "Snap to sixteenths", "Pulls notes to the sixteenth note grid"),
    f("grid3", "Rhythm", 3, 100, "Snap to triplets", "Turns straight rhythms into triplets"),
    f("stutter", "Rhythm", 3, 50, "Stutter", "Repeats the first notes of every fourth bar quickly"),
    f("echo", "Rhythm", 3, 50, "Echo", "Every note comes back once, a moment later"),
    f("echo3", "Rhythm", 3, 50, "Triple echo", "Every note comes back three times"),
    f("gate", "Rhythm", 3, 50, "Chopped", "Notes only sound in the first part of each beat"),
    f("offbeat", "Rhythm", 3, 100, "Off the beat", "Moves everything half a beat later"),
    f("dotted", "Rhythm", 3, 100, "Dotted", "Long, short, long, short"),
    f("thin", "Notes in, notes out", 3, 30, "Thin out", "Leaves out single notes by chance"),
    f("second", "Notes in, notes out", 3, 100, "Every second note", "Leaves out every other moment"),
    f("strong", "Notes in, notes out", 3, 100, "Strong beats only", "Keeps only notes that fall on a beat"),
    f("weak", "Notes in, notes out", 3, 100, "Weak beats only", "Keeps only notes between the beats"),
    f("limit", "Notes in, notes out", 3, 50, "Calm hands", "Limits how many notes come per second"),
    f("repeats", "Notes in, notes out", 3, 50, "No fast repeats", "The same key isn't hammered any more"),
    f("holes", "Notes in, notes out", 3, 50, "Breaks", "Silence on the last beat of every eighth bar"),
    f("dropout", "Notes in, notes out", 3, 25, "Dropouts", "Whole beats go missing now and then"),
    f("dense", "Notes in, notes out", 3, 50, "Double hits", "Long gaps get a second hit of the same note"),
    f("soft", "Notes in, notes out", 3, 40, "Only loud notes", "Leaves out the quietest notes"),
    f("quiet", "Notes in, notes out", 3, 40, "Only quiet notes", "Leaves out the loudest notes"),
    f("minor", "Scales", 2, 100, "Major to minor", "Makes happy songs sad"),
    f("major", "Scales", 2, 100, "Minor to major", "Makes sad songs happy"),
    f("penta", "Scales", 2, 100, "Five notes", "Uses only the pentatonic scale, nothing sounds wrong"),
    f("blues", "Scales", 2, 100, "Blues", "Moves the notes to the blues scale"),
    f("japan", "Scales", 2, 100, "Japanese", "Moves the notes to the in scale"),
    f("desert", "Scales", 2, 100, "Desert", "Moves the notes to a double harmonic scale"),
    f("whole", "Scales", 2, 100, "Dream", "Moves the notes to the whole tone scale"),
    f("dorian", "Scales", 2, 100, "Dorian", "Minor, but a bit brighter"),
    f("lydian", "Scales", 2, 100, "Lydian", "Major, but floating"),
    f("harmonic", "Scales", 2, 100, "Dramatic", "Moves the notes to harmonic minor"),
    f("whitekeys", "Scales", 2, 100, "White keys only", "No Shift needed"),
    f("blackkeys", "Scales", 2, 100, "Black keys only", "Everything with Shift"),
    f("thirds", "Harmony", 2, 100, "Add thirds", "A second voice above the melody"),
    f("sixths", "Harmony", 2, 100, "Add sixths", "A second voice below the melody"),
    f("fifths", "Harmony", 2, 100, "Power chords", "Every low note gets a fifth"),
    f("root", "Harmony", 2, 100, "Deep bass", "The lowest note of each bar, one octave deeper"),
    f("oompah", "Harmony", 2, 100, "Oom-pah", "Bass on the beat, chord after it"),
    f("alberti", "Harmony", 2, 100, "Classical left hand", "Breaks chords the way Mozart did"),
    f("canon", "Harmony", 2, 100, "Canon", "The melody follows itself one bar later"),
    f("bells", "Harmony", 2, 100, "Bells", "The highest note of each beat rings an octave above"),
    f("closing", "Harmony", 2, 100, "Closing chord", "Ends with a big chord"),
    f("one", "Harmony", 2, 100, "One finger", "Only one note at a time, the highest"),
    f("bassonly", "Harmony", 2, 100, "One finger, low", "Only one note at a time, the lowest"),
    f("few", "Harmony", 2, 50, "Small chords", "Limits how many keys are pressed together"),
    f("trill", "Piano style", 2, 50, "Trills", "Long notes shake with the note above"),
    f("tremolo", "Piano style", 2, 50, "Tremolo", "Long notes are repeated quickly"),
    f("grace", "Piano style", 2, 50, "Grace notes", "A short note leads into the important ones"),
    f("mordent", "Piano style", 2, 50, "Mordents", "Quick bite of the note next to it"),
    f("gliss", "Piano style", 2, 50, "Slides", "Runs over the keys when the melody jumps far"),
    f("rollup", "Piano style", 2, 50, "Roll chords up", "Chords open from low to high"),
    f("rolldown", "Piano style", 2, 50, "Roll chords down", "Chords open from high to low"),
    f("stacc", "Piano style", 2, 70, "Short and dry", "Lets go of every key early"),
    f("legato", "Piano style", 2, 100, "Smooth", "Holds each note until the next one"),
    f("pedal", "Piano style", 2, 100, "Pedal", "Holds the notes until the end of the bar"),
    f("fill", "Piano style", 2, 50, "Fill the gaps", "Little runs where the song pauses"),
    f("octjump", "Piano style", 2, 50, "Octave jumps", "Repeated notes jump an octave"),
    f("up", "Piano style", 2, 100, "Melody higher", "The top voice moves up an octave"),
    f("down", "Piano style", 2, 100, "Bass lower", "The bottom voice moves down an octave"),
    f("middle", "Piano style", 2, 100, "Hands together", "Folds everything into the middle of the piano"),
    f("musicbox", "Piano style", 2, 100, "Music box", "High, short and sparkling"),
    f("nolow", "Piano style", 2, 40, "Without the lowest keys", "Leaves out notes at the left end"),
    f("nohigh", "Piano style", 2, 40, "Without the highest keys", "Leaves out notes at the right end"),
    f("lift", "Piano style", 2, 50, "Key change", "The last third goes up, like in a pop song"),
    f("dkick", "Drum style", 1, 50, "Double kick", "Every kick is followed by another"),
    f("four", "Drum style", 1, 100, "Four on the floor", "A kick on every beat"),
    f("hats8", "Drum style", 1, 100, "Hi-hat eighths", "Adds a steady hi-hat"),
    f("hats16", "Drum style", 1, 100, "Hi-hat sixteenths", "Adds a fast hi-hat"),
    f("traphat", "Drum style", 1, 50, "Trap rolls", "The hi-hat rolls before the beat"),
    f("ridehalf", "Drum style", 1, 100, "Ride in the loud parts", "Swaps the hi-hat for the ride where the song is busy"),
    f("crash8", "Drum style", 1, 100, "Crash every eight bars", "Marks every new part"),
    f("back", "Drum style", 1, 100, "Backbeat", "A snare on two and four"),
    f("ghost", "Drum style", 1, 40, "Ghost notes", "Extra snare hits between the beats"),
    f("roll", "Drum style", 1, 50, "Snare rolls", "Builds up before every eighth bar"),
    f("flam", "Drum style", 1, 50, "Flams", "Two hits almost together on snare and toms"),
    f("tomrun", "Drum style", 1, 100, "Tom runs", "Runs over the toms every fourth bar"),
    f("blast", "Drum style", 1, 50, "Blast beat", "Kick and snare as fast as it goes in the loud parts"),
    f("chaos", "Drum style", 1, 20, "Wrong drum", "Hits another drum now and then"),
    f("countin", "Drum style", 1, 100, "Count in", "Four clicks on the hi-hat before the song"),
    f("reverse", "Whole song", 3, 100, "Backwards", "Plays the song from the end to the start"),
    f("barback", "Whole song", 3, 100, "Backwards bars", "Every bar runs backwards"),
    f("puzzle", "Whole song", 3, 50, "Puzzle", "Bars swap their places"),
];
pub fn find(id: &str) -> Option<&'static Fx> { ALL.iter().find(|f| f.id == id) }

pub struct Ctx<'a> { pub drums: bool, pub keys: [u8; 8], pub low: u8, pub high: u8, pub tempo: &'a TempoMap, pub offset: f64, pub bar: f64 }
impl Ctx<'_> {
    fn beat(&self, t: f64) -> f64 { self.tempo.beat(t + self.offset) }
    fn at(&self, b: f64) -> f64 { self.tempo.at(b) - self.offset }
    fn len(&self, t: f64) -> f64 { let b = self.beat(t); (self.at(b + 1.0) - self.at(b)).clamp(0.1, 4.0) }
    fn to(&self, e: &Event, pitch: i32) -> Event {
        let (lo, hi) = (self.low as i32, self.high as i32);
        let mut p = pitch;
        while p < lo { p += 12; } while p > hi { p -= 12; }
        let p = p.clamp(lo, hi) as u8;
        let (key, shift) = piano_key(p);
        Event { key, shift, sound: p, ..e.clone() }
    }
    fn hit(&self, t: f64, d: u8, vel: u8) -> Event { Event { start: t, end: t, key: self.keys[d as usize], shift: false, sound: DRUM_SOUND[d as usize], vel } }
}
fn drum(e: &Event) -> u8 { DRUM_SOUND.iter().position(|d| *d == e.sound).unwrap_or(0) as u8 }

/// Best guess for the key of a song: (note 0 to 11, minor?)
pub fn key_of(ev: &[Event]) -> (u8, bool) {
    let mut w = [0.0f64; 12];
    for e in ev { w[e.sound as usize % 12] += (e.end - e.start).clamp(0.05, 2.0); }
    const MAJ: [f64; 12] = [6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88];
    const MIN: [f64; 12] = [6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17];
    let mean = w.iter().sum::<f64>() / 12.0;
    let mut best = (f64::MIN, 0, false);
    for k in 0..12 { for (m, minor) in [(MAJ, false), (MIN, true)] {
        let mm = m.iter().sum::<f64>() / 12.0;
        let (mut s, mut a, mut b) = (0.0, 0.0, 0.0);
        for i in 0..12 { let (x, y) = (w[(k + i) % 12] - mean, m[i] - mm); s += x * y; a += x * x; b += y * y; }
        let c = s / (a * b).sqrt().max(1e-9);
        if c > best.0 { best = (c, k, minor); }
    } }
    (best.1 as u8, best.2)
}
pub const NOTES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
/// The name of a chord, if these notes are one
pub fn chord(notes: &[u8]) -> Option<String> {
    let mut set: Vec<u8> = notes.iter().map(|n| n % 12).collect();
    let low = *notes.iter().min()? % 12;
    set.sort(); set.dedup();
    if set.len() < 3 { return None; }
    const KINDS: [(&[u8], &str); 12] = [(&[0, 4, 7], ""), (&[0, 3, 7], "m"), (&[0, 4, 7, 10], "7"), (&[0, 4, 7, 11], "maj7"), (&[0, 3, 7, 10], "m7"), (&[0, 3, 6], "dim"), (&[0, 4, 8], "aug"), (&[0, 5, 7], "sus4"), (&[0, 2, 7], "sus2"), (&[0, 3, 6, 9], "dim7"), (&[0, 4, 7, 9], "6"), (&[0, 2, 4, 7], "add9")];
    let mut roots: Vec<u8> = set.clone();
    roots.sort_by_key(|r| *r != low);
    for r in roots { for (k, name) in KINDS { if k.len() == set.len() && k.iter().all(|i| set.contains(&((r + i) % 12))) { return Some(format!("{}{name}{}", NOTES[r as usize], if r == low { String::new() } else { format!("/{}", NOTES[low as usize]) })); } } }
    None
}

/// Groups of notes that start together
fn moments(ev: &[Event]) -> Vec<(usize, usize)> {
    let mut out = vec![];
    let mut i = 0;
    while i < ev.len() { let n = ev[i..].iter().take_while(|e| e.start - ev[i].start < 0.02).count(); out.push((i, i + n)); i += n; }
    out
}
fn warp(ev: &mut [Event], f: impl Fn(f64) -> f64) { for e in ev { let l = e.end - e.start; let s = f(e.start); e.end = if l > 0.0 { f(e.end).max(s) } else { s }; e.start = s; } }
fn snap_scale(p: i32, root: i32, scale: &[i32]) -> i32 { (0..7).flat_map(|d| [p - d, p + d]).find(|q| scale.contains(&(q - root).rem_euclid(12))).unwrap_or(p) }

pub fn apply(ev: &mut Vec<Event>, list: &BTreeMap<String, u8>, c: &Ctx) {
    if list.is_empty() || ev.is_empty() { return; }
    for x in ALL.iter() {
        let Some(&v) = list.get(x.id) else { continue };
        if v == 0 || x.on & if c.drums { 1 } else { 2 } == 0 || ev.is_empty() { continue; }
        one(ev, x.id, v.min(100) as f64 / 100.0, c);
        clean(ev, c);
    }
}
fn clean(ev: &mut Vec<Event>, c: &Ctx) {
    ev.retain(|e| e.start.is_finite() && e.end.is_finite());
    let first = ev.iter().map(|e| e.start).fold(0.0, f64::min);
    for e in ev.iter_mut() { e.start -= first; e.end = (e.end - first).max(e.start); if c.drums { e.end = e.start; } }
    ev.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.sound.cmp(&b.sound)));
    let mut last: [f64; 128] = [-9.0; 128];
    ev.retain(|e| { let l = &mut last[e.sound as usize & 127]; let ok = e.start - *l > 0.012; if ok { *l = e.start; } ok });
    ev.truncate(150_000);
}
fn one(ev: &mut Vec<Event>, id: &str, v: f64, c: &Ctx) {
    let end = ev.iter().map(|e| e.end).fold(0.0, f64::max).max(0.01);
    let mut d = Dice(0x9E37 + ev.len() as u64 * 7919 + id.len() as u64);
    let bar = c.bar.max(1.0);
    let bars = |t: f64| (c.beat(t) / bar + 1e-6).floor();
    let place = |t: f64| (c.beat(t) + 1e-6).rem_euclid(1.0); // where in the beat
    let on_beat = |t: f64| { let p = place(t); !(0.12..=0.88).contains(&p) };
    let old = ev.clone();
    let add = |ev: &mut Vec<Event>, more: Vec<Event>| ev.extend(more);
    // How busy each bar is, to find the loud parts
    let busy = || { let mut m: BTreeMap<i64, usize> = BTreeMap::new(); for e in &old { *m.entry(bars(e.start) as i64).or_default() += 1; } let mut s: Vec<usize> = m.values().copied().collect(); s.sort(); let mid = s.get(s.len() * 6 / 10).copied().unwrap_or(0); move |t: f64| m.get(&(bars(t) as i64)).is_some_and(|n| *n >= mid) };
    let (b0, b1) = (c.beat(old[0].start).ceil() as i64, c.beat(end).floor() as i64);
    let b1 = b1.min(b0 + 20_000);
    match id {
        // ---- tempo
        "accel" => warp(ev, |t| { let x = t / end; end * (x - v * 0.5 * x * x) }),
        "decel" => warp(ev, |t| { let x = t / end; end * (x + v * 0.8 * x * x) }),
        "grand" => { let from = (end - c.len(end) * bar * 2.0).max(0.0); warp(ev, |t| if t <= from { t } else { let x = t - from; t + v * x * x / (end - from).max(0.1) }) }
        "wake" => { let to = (c.len(0.0) * bar * 4.0).min(end); warp(ev, |t| if t >= to { t + v * to * 0.5 } else { t + v * (t - t * t / (2.0 * to)) }) }
        "waves" => warp(ev, |t| t + v * 0.35 * (t * 0.7).sin()),
        "panic" => { let l = c.len(0.0) * bar; warp(ev, |t| { let k = (t / l).floor(); let x = t / l - k; let up = (k as i64 * 7 % 3) as f64 - 1.0; (k + x + up * v * 0.45 * x * (1.0 - x)) * l }) }
        "rushbar" => warp(ev, |t| { let b = c.beat(t); let x = b.rem_euclid(bar * 4.0) - (bar * 4.0 - 1.0); if x > 0.0 { c.at(b - v * 0.4 * x * (1.0 - x)) } else { t } }),
        "breath" => { let l = c.len(0.0); warp(ev, |t| t + (bars(t) / 8.0).floor().max(0.0) * v * 0.6 * l) }
        // ---- rhythm
        "laid" => for e in ev { if !on_beat(e.start) { let s = v * 0.09 * c.len(e.start); e.start += s; e.end += s; } },
        "push" => for e in ev { if !on_beat(e.start) { let s = (v * 0.09 * c.len(e.start)).min(e.start); e.start -= s; e.end -= s; } },
        "swing16" => for e in ev { let x = (place(e.start) * 4.0).round() as i32 % 4; if x % 2 == 1 { let s = v * 0.083 * c.len(e.start); e.start += s; e.end = (e.end + s).max(e.start); } },
        "grid8" | "grid16" | "grid3" => { let g = match id { "grid8" => 2.0, "grid16" => 4.0, _ => 3.0 }; for e in ev { let b = c.beat(e.start); let s = (c.at((b * g).round() / g) - e.start) * v; e.start += s; e.end += s; } }
        "stutter" => { let l = |t: f64| c.len(t) / 4.0; let mut out: Vec<Event> = vec![]; for e in &old { let b = c.beat(e.start).rem_euclid(bar * 4.0); if b < 1.0 { if b < 0.24 { for k in 0..(1.0 + v * 3.0).round() as usize + 1 { let s = k as f64 * l(e.start); out.push(Event { start: e.start + s, end: (e.start + s + (e.end - e.start).min(l(e.start) * 0.7)).max(e.start + s), ..e.clone() }); } } } else { out.push(e.clone()); } } *ev = out; }
        "echo" | "echo3" => { let n = if id == "echo" { 1 } else { 3 }; for k in 1..=n { add(ev, old.iter().map(|e| { let s = c.len(e.start) * (0.25 + v * 0.75).max(0.25) * k as f64; Event { start: e.start + s, end: e.end + s, vel: (e.vel as f64 * 0.7f64.powi(k)) as u8, ..e.clone() } }).collect()); } }
        "gate" => ev.retain_mut(|e| { let p = place(e.start); let open = 1.0 - v * 0.7; if p > open && p < 0.97 { return false; } e.end = e.end.min(e.start + (open - p).max(0.1) * c.len(e.start)).max(e.start); true }),
        "offbeat" => warp(ev, |t| c.at(c.beat(t) + 0.5 * v)),
        "dotted" => warp(ev, |t| { let b = c.beat(t); let p = b.rem_euclid(1.0); let to = if p < 0.5 { p * (1.0 + v * 0.5) } else { 0.5 + v * 0.25 + (p - 0.5) * (1.0 - v * 0.5) }; c.at(b - p + to) }),
        // ---- notes in and out
        "thin" => ev.retain(|_| d.flat() > v * 0.9),
        "second" => { let m = moments(&old); *ev = m.iter().enumerate().filter(|(i, _)| i % 2 == 0).flat_map(|(_, r)| old[r.0..r.1].to_vec()).collect(); }
        "strong" => ev.retain(|e| on_beat(e.start)),
        "weak" => ev.retain(|e| !on_beat(e.start)),
        "limit" => { let gap = 1.0 / (24.0 - v * 21.0).max(2.0); let mut last = -9.0; let mut keep = -9.0; ev.retain(|e| if e.start - last >= gap { last = e.start; keep = e.start; true } else { e.start - keep < 0.02 }); }
        "repeats" => { let gap = 0.1 + v * 0.4; let mut l = [-9.0f64; 128]; ev.retain(|e| { let x = &mut l[e.sound as usize & 127]; let ok = e.start - *x >= gap; if ok { *x = e.start; } ok }); }
        "holes" => { let w = (v * 2.0).max(0.25); ev.retain(|e| c.beat(e.start).rem_euclid(bar * 8.0) < bar * 8.0 - w); }
        "dropout" => { let mut m: BTreeMap<i64, bool> = BTreeMap::new(); ev.retain(|e| { let b = c.beat(e.start).floor() as i64; *m.entry(b).or_insert_with(|| d.flat() > v * 0.8) }); }
        "dense" => { let m = moments(&old); let mut more = vec![]; for w in m.windows(2) { let (a, b) = (old[w[0].0].start, old[w[1].0].start); if b - a > 0.9 - v * 0.6 { let s = (b - a) / 2.0; for e in &old[w[0].0..w[0].1] { more.push(Event { start: e.start + s, end: (e.end + s).min(b).max(e.start + s), ..e.clone() }); } } } add(ev, more); for e in ev.iter_mut() { if e.end - e.start > 0.6 { e.end = e.start + 0.4; } } }
        "soft" | "quiet" => { let mut s: Vec<u8> = old.iter().map(|e| e.vel).collect(); s.sort(); let k = ((s.len() - 1) as f64 * v * 0.8) as usize; let edge = if id == "soft" { s[k] } else { s[s.len() - 1 - k] }; if s[0] != s[s.len() - 1] { ev.retain(|e| if id == "soft" { e.vel >= edge } else { e.vel <= edge }); } }
        // ---- scales
        "minor" | "major" | "penta" | "blues" | "japan" | "desert" | "whole" | "dorian" | "lydian" | "harmonic" => {
            let (k, was_minor) = key_of(&old);
            let k = k as i32;
            let scale: &[i32] = match id { "minor" => &[0, 2, 3, 5, 7, 8, 10], "major" => &[0, 2, 4, 5, 7, 9, 11], "penta" => if was_minor { &[0, 3, 5, 7, 10] } else { &[0, 2, 4, 7, 9] }, "blues" => &[0, 3, 5, 6, 7, 10], "japan" => &[0, 1, 5, 7, 8], "desert" => &[0, 1, 4, 5, 7, 8, 11], "whole" => &[0, 2, 4, 6, 8, 10], "dorian" => &[0, 2, 3, 5, 7, 9, 10], "lydian" => &[0, 2, 4, 6, 7, 9, 11], _ => &[0, 2, 3, 5, 7, 8, 11] };
            for e in ev.iter_mut() {
                if v < 1.0 && d.flat() > v { continue; }
                let p = e.sound as i32;
                let r = (p - k).rem_euclid(12);
                // Third, sixth and seventh step change places, the rest stays
                let q = match (id, r) { ("minor", 4 | 9 | 11) => p - 1, ("major", 3 | 8 | 10) => p + 1, ("minor" | "major", _) => p, _ => snap_scale(p, k, scale) };
                *e = c.to(e, q);
            }
        }
        "whitekeys" => for e in ev.iter_mut() { if is_black(e.sound) && (v >= 1.0 || d.flat() < v) { *e = c.to(e, e.sound as i32 - 1); } },
        "blackkeys" => for e in ev.iter_mut() { if v >= 1.0 || d.flat() < v { let p = (0..4).flat_map(|k| [e.sound as i32 - k, e.sound as i32 + k]).find(|p| is_black(p.rem_euclid(12) as u8)).unwrap_or(37); *e = c.to(e, p); } },
        // ---- harmony
        "thirds" | "sixths" => { let (k, m) = key_of(&old); let s: [i32; 7] = if m { [0, 2, 3, 5, 7, 8, 10] } else { [0, 2, 4, 5, 7, 9, 11] }; let mut more = vec![]; for (a, b) in moments(&old) { if v < 1.0 && d.flat() > v { continue; } let top = old[a..b].iter().max_by_key(|e| e.sound).unwrap(); let p = top.sound as i32; let r = (p - k as i32).rem_euclid(12); let i = s.iter().position(|x| *x >= r).unwrap_or(0); let step = |n: usize| (s[(i + n) % 7] - s[i]).rem_euclid(12); more.push(if id == "thirds" { c.to(top, p + step(2)) } else { c.to(top, p + step(2) - 12) }); } add(ev, more); }
        "fifths" => { let more = old.iter().filter(|e| e.sound < 60 && (v >= 1.0 || d.flat() < v)).map(|e| c.to(e, e.sound as i32 + 7)).collect(); add(ev, more) }
        "root" => { let mut m: BTreeMap<i64, Event> = BTreeMap::new(); for e in &old { let b = bars(e.start) as i64; if m.get(&b).is_none_or(|x| e.sound < x.sound) { m.insert(b, e.clone()); } } let more = m.into_iter().filter(|_| v >= 1.0 || d.flat() < v).map(|(b, e)| { let t = c.at(b as f64 * bar).max(0.0); let mut x = c.to(&e, e.sound as i32 - 12); while x.sound >= c.low + 12 && x.sound > 47 { x = c.to(&x, x.sound as i32 - 12); } x.start = t; x.end = c.at((b + 1) as f64 * bar) - 0.05; x }).collect(); add(ev, more) }
        "oompah" | "alberti" => {
            let mut more = vec![];
            ev.retain(|e| e.sound >= 60);
            for b in b0..=b1 {
                let (t, u) = (c.at(b as f64), c.at(b as f64 + 1.0));
                let mut now: Vec<u8> = old.iter().filter(|e| e.start < u - 0.02 && e.end > t - 0.05 && e.start > t - 4.0).map(|e| e.sound).collect();
                now.sort(); now.dedup_by_key(|n| *n % 12);
                if now.is_empty() || (v < 1.0 && d.flat() > v) { continue; }
                let l = u - t;
                let e = Event { start: t, end: t + l * 0.4, key: 0, shift: false, sound: 48, vel: 80 };
                let bass = 36 + now[0] as i32 % 12;
                let ch: Vec<i32> = now.iter().take(3).map(|n| 48 + *n as i32 % 12).collect();
                if id == "oompah" { more.push(c.to(&e, bass)); for n in &ch { more.push(Event { start: t + l * 0.5, end: t + l * 0.8, ..c.to(&e, *n) }); } }
                else { let mut s = ch.clone(); s.sort(); let (lo, hi, mid) = (s[0], s[s.len() - 1], s[s.len() / 2]); for (k, n) in [lo, hi, mid, hi].into_iter().enumerate() { more.push(Event { start: t + l * k as f64 / 4.0, end: t + l * (k as f64 + 0.8) / 4.0, ..c.to(&e, n) }); } }
            }
            add(ev, more)
        }
        "canon" => { let more = moments(&old).into_iter().filter(|_| v >= 1.0 || d.flat() < v).map(|(a, b)| { let e = old[a..b].iter().max_by_key(|e| e.sound).unwrap(); let s = c.at(c.beat(e.start) + bar) - e.start; let mut x = c.to(e, e.sound as i32 - 12); x.start += s; x.end += s; x }).collect(); add(ev, more) }
        "bells" => { let mut m: BTreeMap<i64, Event> = BTreeMap::new(); for e in &old { let b = c.beat(e.start).floor() as i64; if m.get(&b).is_none_or(|x| e.sound > x.sound) { m.insert(b, e.clone()); } } let more = m.into_values().filter(|_| v >= 1.0 || d.flat() < v).map(|e| c.to(&e, e.sound as i32 + 12)).collect(); add(ev, more) }
        "closing" => { let (k, m) = key_of(&old); let t = c.at(c.beat(end).ceil()).max(end + 0.05); let e = Event { start: t, end: t + 1.0 + v * 2.0, key: 0, shift: false, sound: 60, vel: 110 }; let more = [36, 48, 55, 60, if m { 63 } else { 64 }, 67, 72].iter().map(|p| c.to(&e, p + k as i32)).collect(); add(ev, more) }
        "one" | "bassonly" => { *ev = moments(&old).into_iter().map(|(a, b)| { let r = &old[a..b]; if id == "one" { r.iter().max_by_key(|e| e.sound) } else { r.iter().min_by_key(|e| e.sound) }.unwrap().clone() }).collect(); for i in 1..ev.len() { let s = ev[i].start; if ev[i - 1].end > s { ev[i - 1].end = s; } } }
        "few" => { let n = ((1.0 - v) * 6.0).round() as usize + 1; *ev = moments(&old).into_iter().flat_map(|(a, b)| { let mut r = old[a..b].to_vec(); r.sort_by_key(|e| std::cmp::Reverse(e.sound)); if r.len() > n { let low = r.pop().unwrap(); r.truncate(n.max(2) - 1); if n > 1 { r.push(low); } } r }).collect(); }
        // ---- piano style
        "trill" | "tremolo" => { let gap = 0.16 - v * 0.09; let (k, m) = key_of(&old); let s: [i32; 7] = if m { [0, 2, 3, 5, 7, 8, 10] } else { [0, 2, 4, 5, 7, 9, 11] }; let mut out = vec![]; for (a, b) in moments(&old) { let top = old[a..b].iter().map(|e| e.sound).max().unwrap(); for e in &old[a..b] { let l = e.end - e.start; if l > 0.45 && e.sound == top { let up = (1..3).map(|x| e.sound as i32 + x).find(|p| s.contains(&(p - k as i32).rem_euclid(12))).unwrap_or(e.sound as i32 + 2); let n = (l / gap) as usize; for i in 0..n { let t = e.start + gap * i as f64; let x = if id == "trill" && i % 2 == 1 { c.to(e, up) } else { e.clone() }; out.push(Event { start: t, end: t + gap * 0.7, ..x }); } } else { out.push(e.clone()); } } } *ev = out; }
        "grace" | "mordent" => { let l = 0.05 + (1.0 - v) * 0.05; let mut more = vec![]; for (a, b) in moments(&old) { let e = old[a..b].iter().max_by_key(|e| e.sound).unwrap(); if !on_beat(e.start) || d.flat() > 0.2 + v * 0.8 { continue; } if id == "grace" { if e.start > l { more.push(Event { start: e.start - l, end: e.start - 0.01, ..c.to(e, e.sound as i32 - 1) }); } } else if e.end - e.start > l * 4.0 { more.push(Event { start: e.start + l, end: e.start + l * 2.0 - 0.01, ..c.to(e, e.sound as i32 + 1) }); more.push(Event { start: e.start + l * 2.0, end: e.end, ..e.clone() }); if let Some(x) = ev.iter_mut().find(|x| **x == *e) { x.end = x.start + l - 0.01; } } } add(ev, more) }
        "gliss" => { let m = moments(&old); let top: Vec<&Event> = m.iter().map(|(a, b)| old[*a..*b].iter().max_by_key(|e| e.sound).unwrap()).collect(); let mut more = vec![]; for w in top.windows(2) { let (a, b) = (w[0], w[1]); let far = b.sound as i32 - a.sound as i32; let room = b.start - a.start; if far.abs() as f64 >= 14.0 - v * 9.0 && room > 0.3 { let step = far.signum(); let n: Vec<i32> = (1..far.abs()).map(|k| a.sound as i32 + k * step).filter(|p| !is_black(p.rem_euclid(12) as u8)).collect(); let l = (room * 0.45 / n.len().max(1) as f64).min(0.05); for (i, p) in n.iter().enumerate() { let t = b.start - l * (n.len() - i) as f64; more.push(Event { start: t, end: t + l * 0.8, ..c.to(b, *p) }); } } } add(ev, more) }
        "rollup" | "rolldown" => for (a, b) in moments(&old) { if b - a < 2 { continue; } let mut o: Vec<usize> = (a..b).collect(); o.sort_by_key(|i| old[*i].sound); if id == "rolldown" { o.reverse(); } for (k, i) in o.into_iter().enumerate() { ev[i].start += k as f64 * (0.02 + v * 0.09); ev[i].end = ev[i].end.max(ev[i].start + 0.08); } },
        "stacc" => for e in ev { e.end = e.start + (e.end - e.start) * (1.0 - v * 0.85); },
        "legato" => { let m = moments(&old); for (i, (a, b)) in m.iter().enumerate() { let next = m.get(i + 1).map_or(old[*a].start + 1.0, |n| old[n.0].start); for e in &mut ev[*a..*b] { let to = next.min(e.start + 3.0); e.end = e.end.max(e.start + (to - e.start) * v); } } }
        "pedal" => for e in ev { let to = c.at((bars(e.start) + 1.0) * bar) - 0.05; e.end = e.end + (to - e.end).max(0.0) * v; },
        "fill" => { let m = moments(&old); let (k, mi) = key_of(&old); let s: &[i32] = if mi { &[0, 3, 7] } else { &[0, 4, 7] }; let mut more = vec![]; for w in m.windows(2) { let (a, b) = (&old[w[0].0], &old[w[1].0]); let gap = b.start - a.start; if gap < 1.6 - v { continue; } let step = c.len(a.start) / 4.0; let mut t = a.start + step * 2.0; let mut p = 60 + k as i32; while t < b.start - step { while !s.contains(&(p - k as i32).rem_euclid(12)) { p += 1; } more.push(Event { start: t, end: t + step * 0.8, vel: 60, ..c.to(a, p) }); p += 1; if p > 86 { p = 60 + k as i32; } t += step; } } add(ev, more) }
        "octjump" => { let mut l = [(-9.0f64, false); 128]; for e in ev.iter_mut() { let x = &mut l[e.sound as usize & 127]; let again = e.start - x.0 < 0.3 + v; *x = (e.start, again && !x.1); if x.1 { *e = c.to(e, e.sound as i32 + 12); } } }
        "up" | "down" => { let m = moments(&old); for (a, b) in m { if v < 1.0 && d.flat() > v { continue; } let i = if id == "up" { (a..b).max_by_key(|i| old[*i].sound) } else { (a..b).min_by_key(|i| old[*i].sound) }.unwrap(); let p = old[i].sound as i32 + if id == "up" { 12 } else { -12 }; if (id == "up") == (old[i].sound >= 60) { ev[i] = c.to(&old[i], p); } } }
        "middle" => { let half = (30.0 - v * 18.0) as i32; let mid = (c.low as i32 + c.high as i32) / 2; for e in ev.iter_mut() { let mut p = e.sound as i32; while p > mid + half { p -= 12; } while p < mid - half { p += 12; } *e = c.to(e, p); } }
        "musicbox" => for e in ev.iter_mut() { let mut p = e.sound as i32; while p < 72 { p += 12; } *e = c.to(e, p); e.end = e.start + (e.end - e.start).min(0.25 - v * 0.15); },
        "nolow" => { let edge = c.low as f64 + v * 36.0; ev.retain(|e| e.sound as f64 >= edge); }
        "nohigh" => { let edge = c.high as f64 - v * 36.0; ev.retain(|e| e.sound as f64 <= edge); }
        "lift" => { let from = c.at((c.beat(end * 0.67) / bar).ceil() * bar); let up = (1.0 + v * 4.0).round() as i32; for e in ev.iter_mut().filter(|e| e.start >= from - 0.02) { *e = c.to(e, e.sound as i32 + up); } }
        // ---- drums
        "dkick" => { let more = old.iter().filter(|e| drum(e) == KICK && (v >= 1.0 || d.flat() < v * 1.2)).map(|e| c.hit(e.start + c.len(e.start) / 4.0, KICK, e.vel)).collect(); add(ev, more) }
        "four" => { let more = (b0..=b1).filter(|_| v >= 1.0 || d.flat() < v).map(|b| c.hit(c.at(b as f64), KICK, 110)).collect(); add(ev, more) }
        "hats8" | "hats16" => { let g = if id == "hats8" { 2 } else { 4 }; let more = (b0 * g..=b1 * g).filter(|_| v >= 1.0 || d.flat() < v).map(|b| c.hit(c.at(b as f64 / g as f64), HIHAT, 80)).collect(); add(ev, more) }
        "traphat" => { let mut more = vec![]; for b in b0..=b1 { if d.flat() < v * 0.6 { let n = if d.flat() < 0.5 { 6 } else { 8 }; for k in n / 2..n { more.push(c.hit(c.at(b as f64 + k as f64 / n as f64), HIHAT, 75)); } } } add(ev, more) }
        "ridehalf" => { let loud = busy(); for e in ev.iter_mut() { if drum(e) == HIHAT && loud(e.start) && (v >= 1.0 || d.flat() < v) { *e = c.hit(e.start, RIDE, e.vel); } } }
        "crash8" => { let n = (17.0 - v * 9.0).round().max(4.0) as i64; let more = (0..).map(|k| k as f64 * n as f64 * bar).take_while(|b| *b <= b1 as f64).map(|b| c.hit(c.at(b).max(0.0), CRASH, 115)).collect(); add(ev, more) }
        "back" => { let more = (b0..=b1).filter(|b| (*b as f64).rem_euclid(2.0) == 1.0 && (v >= 1.0 || d.flat() < v)).map(|b| c.hit(c.at(b as f64), SNARE, 110)).collect(); add(ev, more) }
        "ghost" => { let mut more = vec![]; for b in b0 * 4..b1 * 4 { if b % 4 != 0 && d.flat() < v * 0.6 { more.push(c.hit(c.at(b as f64 / 4.0), SNARE, 40)); } } add(ev, more) }
        "roll" => { let l = (v * bar).max(1.0); let n = 8.0 * bar; let mut b = n; while b <= b1 as f64 { let mut x = b - l; ev.retain(|e| { let q = c.beat(e.start); !(q >= x - 0.01 && q < b - 0.01 && drum(e) != KICK) }); while x < b - 0.01 { ev.push(c.hit(c.at(x), SNARE, 90)); x += if b - x > l / 2.0 { 0.25 } else { 0.125 }; } b += n; } }
        "flam" => { let more = old.iter().filter(|e| matches!(drum(e), SNARE | TOM1 | TOM2 | FLOOR) && e.start > 0.05 && (v >= 1.0 || d.flat() < v * 1.2)).map(|e| c.hit(e.start - 0.045, if drum(e) == SNARE { TOM1 } else { SNARE }, 60)).collect(); add(ev, more) }
        "tomrun" => { let n = 4.0 * bar; let mut b = n; while b <= b1 as f64 { if v >= 1.0 || d.flat() < v { ev.retain(|e| { let q = c.beat(e.start); !(q >= b - 1.01 && q < b - 0.01 && drum(e) != KICK) }); for (k, t) in [SNARE, TOM1, TOM2, FLOOR].into_iter().enumerate() { ev.push(c.hit(c.at(b - 1.0 + k as f64 / 4.0), t, 105)); } ev.push(c.hit(c.at(b), CRASH, 115)); } b += n; } }
        "blast" => { let loud = busy(); let g = 4 + (v * 2.0).round() as i64; let more = (b0 * g..b1 * g).map(|b| (b, c.at(b as f64 / g as f64))).filter(|(_, t)| loud(*t)).map(|(b, t)| c.hit(t, if b % 2 == 0 { KICK } else { SNARE }, 100)).collect(); add(ev, more) }
        "chaos" => for e in ev.iter_mut() { if d.flat() < v { *e = c.hit(e.start, (d.flat() * 8.0) as u8 % 8, e.vel); } },
        "countin" => { let l = c.len(old[0].start); for e in ev.iter_mut() { e.start += l * 4.0; e.end += l * 4.0; } let more = (0..4).map(|k| c.hit(old[0].start + l * k as f64, HIHAT, 100)).collect(); add(ev, more) }
        // ---- whole song
        "reverse" => for e in ev.iter_mut() { let (a, b) = (end - e.end, end - e.start); e.start = a.max(0.0); e.end = b; },
        "barback" => for e in ev.iter_mut() { let b = bars(e.start); let (t, u) = (c.at(b * bar), c.at((b + 1.0) * bar)); let l = e.end - e.start; e.start = (t + u - e.end).max(t); e.end = e.start + l; },
        "puzzle" => { let n = (b1 as f64 / bar).ceil().max(1.0) as usize; let mut o: Vec<usize> = (0..n).collect(); for i in 0..n { if d.flat() < v { let j = (i + 1 + (d.flat() * 6.0) as usize).min(n - 1); o.swap(i, j); } } let mut to = vec![0; n]; for (i, x) in o.iter().enumerate() { to[*x] = i; } for e in ev.iter_mut() { let b = c.beat(e.start).max(0.0); let i = ((b / bar) as usize).min(n - 1); let l = e.end - e.start; e.start = c.at(b + (to[i] as f64 - i as f64) * bar); e.end = e.start + l; } }
        _ => {}
    }
}
