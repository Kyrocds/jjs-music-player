//! Changes how a song sounds: tracks, rhythm, drum styles, fills.
use crate::model::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const EASY: u8 = 0;
pub const NORMAL: u8 = 1;
pub const STYLES: [&str; 5] = ["As in the song", "Rock", "Funk", "Metal", "Trap"];

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Sound {
    pub difficulty: u8, // easy, normal, full
    pub part: u8,       // everything, melody, chords
    pub hand: u8,       // both, left, right
    pub style: u8,
    pub fills: u8,      // 0, 4 or 8 bars
    pub muted: u8,      // one bit per drum
    pub swap: [u8; 8],
    pub fix: bool,
    pub best_pitch: bool,
    pub swing: u8,      // percent
    pub arp: bool,      // chords one note after the other
    pub double: u8,     // 1: add an octave below, 2: above
    pub mirror: bool,   // upside down
    pub fx: std::collections::BTreeMap<String, u8>, // effects and their strength
    pub off: Vec<(usize, u8)>, // tracks that are switched off
}
impl Default for Sound {
    fn default() -> Self {
        Sound { difficulty: NORMAL, part: 0, hand: 0, style: 0, fills: 0, muted: 0, swap: [0, 1, 2, 3, 4, 5, 6, 7], fix: false, best_pitch: false, swing: 0, arp: false, double: 0, mirror: false, fx: Default::default(), off: vec![] }
    }
}

/// One instrument inside a file
#[derive(Clone, Debug)]
pub struct Part { pub id: (usize, u8), pub name: String, pub count: usize }

pub fn parts(raw: &Raw) -> Vec<Part> {
    const FAMILY: [&str; 16] = ["Piano", "Bells", "Organ", "Guitar", "Bass", "Strings", "Ensemble", "Brass", "Reed", "Flute",
        "Synth lead", "Synth pad", "Synth effects", "World", "Percussion", "Sound effects"];
    let mut count: BTreeMap<(usize, u8), usize> = BTreeMap::new();
    for n in &raw.notes { *count.entry((n.track, n.channel)).or_default() += 1; }
    count.into_iter().map(|(id, count)| {
        let kind = if id.1 == 9 { "Drums" } else { raw.programs.get(&id).map_or("Piano", |p| FAMILY[*p as usize / 8 % 16]) };
        let title = raw.tracks.get(id.0).map(|t| t.trim()).filter(|t| !t.is_empty() && !t.chars().any(|c| c.is_control()));
        let name = match title { Some(t) if !t.eq_ignore_ascii_case(kind) => format!("{t} ({})", kind.to_lowercase()), _ => format!("{kind} {}", id.0.max(1)) };
        Part { id, name, count }
    }).collect()
}

/// Switched-off tracks go, and crooked rhythm is straightened
pub fn prepare(raw: &Raw, s: &Sound) -> Raw {
    let mut r = raw.clone();
    if !s.off.is_empty() { r.notes.retain(|n| !s.off.contains(&(n.track, n.channel))); }
    if s.fix { straighten(&mut r); }
    if s.swing > 0 { // the second half of every beat comes later
        let late = s.swing.min(100) as f64 / 100.0 / 6.0;
        let tempo = r.tempo.clone();
        let sway = |t: f64| { let b = tempo.beat(t); let f = b - b.floor(); let g = if f < 0.5 { f * (0.5 + late) / 0.5 } else { 0.5 + late + (f - 0.5) * (0.5 - late) / 0.5 }; tempo.at(b.floor() + g) };
        for n in &mut r.notes { let d = n.end - n.start; n.start = sway(n.start); n.end = n.start + d; }
        for h in &mut r.hits { h.0 = sway(h.0); }
    }
    if s.mirror {
        let (lo, hi) = r.notes.iter().filter(|n| n.channel != 9).fold((127, 0), |a, n| (a.0.min(n.pitch), a.1.max(n.pitch)));
        for n in r.notes.iter_mut().filter(|n| n.channel != 9) { n.pitch = lo + (hi - n.pitch); }
    }
    r
}

fn straighten(raw: &mut Raw) {
    let mut times: Vec<f64> = raw.notes.iter().map(|n| n.start).chain(raw.hits.iter().map(|h| h.0)).chain(raw.keys.iter().map(|k| k.start)).collect();
    times.sort_by(f64::total_cmp);
    times.dedup_by(|b, a| *b - *a < 0.035);
    if times.len() < 4 { return; }
    let snap = |b: f64| {
        let near = |n: f64| (b * n).round() / n;
        if (b - near(4.0)).abs() < 0.09 { near(4.0) } else if (b - near(3.0)).abs() < 0.06 { near(3.0) }
        else if (b - near(8.0)).abs() < (b - near(6.0)).abs() { near(8.0) } else { near(6.0) }
    };
    let good = times.iter().filter(|t| { let b = raw.tempo.beat(**t); (b * 4.0 - (b * 4.0).round()).abs() < 0.3 || (b * 3.0 - (b * 3.0).round()).abs() < 0.25 }).count();
    let on_grid = !raw.notes.is_empty() && good * 10 > times.len() * 8;
    let straight: Vec<f64> = if on_grid { times.iter().map(|t| raw.tempo.at(snap(raw.tempo.beat(*t)))).collect() } else {
        // Played by hand: find the smallest common step and follow it as the player speeds up or slows down
        let mut gaps: Vec<f64> = times.windows(2).map(|w| w[1] - w[0]).filter(|g| *g > 0.07 && *g < 1.5).collect();
        if gaps.is_empty() { return; }
        gaps.sort_by(f64::total_cmp);
        let mut step = gaps[gaps.len() / 5];
        let mut at = times[0];
        times.iter().map(|t| {
            let n = ((t - at) / step).round();
            if n >= 1.0 {
                let error = t - (at + n * step);
                at += n * step + 0.3 * error;
                step = (step + 0.08 * error / n).clamp(0.05, 1.0);
            }
            at
        }).collect()
    };
    let fix = |t: f64| {
        let i = times.partition_point(|x| *x <= t + 1e-9).max(1) - 1;
        straight[i]
    };
    for n in &mut raw.notes { let d = n.end - n.start; n.start = fix(n.start); n.end = n.start + d; n.beat = raw.tempo.beat(n.start); }
    for h in &mut raw.hits { h.0 = fix(h.0); }
    for k in &mut raw.keys { let d = k.end - k.start; k.start = fix(k.start); k.end = k.start + d; }
    raw.sort();
}

/// Beats per 16th step, adjusted so patterns come out at a natural speed
fn step(raw: &Raw, from: f64) -> f64 {
    let quarter = raw.tempo.at(from + 1.0) - raw.tempo.at(from);
    if quarter < 0.32 { 0.5 } else if quarter > 0.9 { 0.125 } else { 0.25 }
}

/// Plays a drum style along with a song
pub fn style(raw: &Raw, which: u8) -> Vec<(f64, u8, u8)> {
    // two bars each: hi-hat or cymbal, snare, kick
    type Bar = (u8, &'static [u8; 16], &'static [u8; 16], &'static [u8; 16]);
    const P: [[Bar; 2]; 4] = [
        [(HIHAT, b"x-x-x-x-x-x-x-x-", b"----x-------x---", b"x-------x-x-----"), (HIHAT, b"x-x-x-x-x-x-x-x-", b"----x-------x---", b"x-----x-x-x-----")],
        [(HIHAT, b"x-x-x-x-x-x-x-x-", b"----x-------x--x", b"x-x-------x--x--"), (HIHAT, b"x-x-x-x-x-x-x-x-", b"----x--x----x---", b"x-x---x---x-----")],
        [(CRASH, b"x---x---x---x---", b"----x-------x---", b"x-x-x-x-x-x-x-x-"), (RIDE, b"x---x---x---x---", b"----x-------x---", b"x-xxx-x-x-xxx-x-")],
        [(HIHAT, b"x-x-x-x-x-x-x-x-", b"--------x-------", b"x-----x---x-----"), (HIHAT, b"x-x-x-xxx-x-x-xx", b"--------x-------", b"x--x------x--x--")]];
    let Some(first) = raw.notes.iter().map(|n| n.beat).min_by(f64::total_cmp) else { return vec![] };
    let last = raw.notes.iter().map(|n| n.beat).fold(first, f64::max);
    let step = step(raw, first);
    let whole = step * 4.0 * if raw.beats == 3 && raw.bar < 3.5 { 3.0 } else { 4.0 };
    let steps = (whole / step).round() as usize;
    let from = (first / raw.bar + 1e-6).floor() * raw.bar;
    let mut out = vec![];
    let mut starts: Vec<i64> = raw.notes.iter().map(|n| ((n.beat - from) / whole + 1e-6) as i64).collect();
    starts.sort();
    starts.dedup();
    for (count, bar) in starts.into_iter().enumerate() {
        let p = &P[(which.clamp(1, 4) - 1) as usize][bar as usize % 2];
        for s in 0..steps {
            let beat = from + bar as f64 * whole + s as f64 * step;
            if beat < first - 0.01 || beat > last + 0.01 { continue; }
            let t = raw.tempo.at(beat);
            let crash = s == 0 && count % 8 == 0;
            if crash { out.push((t, CRASH, 110)); } else if p.1[s] == b'x' { out.push((t, p.0, 100)); }
            if p.2[s] == b'x' { out.push((t, SNARE, 110)); }
            if p.3[s] == b'x' { out.push((t, KICK, 110)); }
        }
    }
    out
}

/// Ends every 4th or 8th bar with a drum fill
pub fn fills(raw: &Raw, hits: &mut Vec<(f64, u8, u8)>, every: u8) {
    if every == 0 || hits.is_empty() { return; }
    const F: [[u8; 8]; 4] = [[SNARE, SNARE, TOM1, TOM1, TOM2, TOM2, FLOOR, FLOOR], [SNARE, TOM1, SNARE, TOM2, SNARE, FLOOR, TOM2, FLOOR],
        [TOM1, TOM1, TOM1, TOM2, TOM2, TOM2, FLOOR, FLOOR], [SNARE, SNARE, SNARE, TOM1, SNARE, SNARE, TOM2, FLOOR]];
    let (first, last) = (raw.tempo.beat(hits[0].0), raw.tempo.beat(hits[hits.len() - 1].0));
    let step = step(raw, first);
    let whole = step * 16.0;
    let from = (first / raw.bar + 1e-6).floor() * raw.bar;
    let mut n = every as i64;
    while from + n as f64 * whole <= last + 0.01 && n < 4000 {
        let end = from + n as f64 * whole;
        let (a, b) = (raw.tempo.at(end - 8.0 * step), raw.tempo.at(end));
        hits.retain(|h| h.1 == KICK || h.0 < a - 0.02 || h.0 >= b - 0.02);
        let pattern = &F[(n / every as i64) as usize % 4];
        let jump = if (b - a) / 8.0 < 0.1 { 2 } else { 1 };
        for i in (0..8).step_by(jump) { hits.push((raw.tempo.at(end - (8 - i) as f64 * step), pattern[i], 110)); }
        hits.retain(|h| !(matches!(h.1, HIHAT | RIDE) && (h.0 - b).abs() < 0.02));
        hits.push((b, CRASH, 110));
        n += every as i64;
    }
    hits.sort_by(|a, b| a.0.total_cmp(&b.0));
}
