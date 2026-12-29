//! Fits a song onto the 8 drums or the 61 piano keys.
use crate::{model::*, shape::{self, Sound, EASY, NORMAL}};
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Debug, PartialEq)]
pub struct Event { pub start: f64, pub end: f64, pub key: u8, pub shift: bool, pub sound: u8, pub vel: u8 }

/// kind: 0 = let go, 1 = press, 2 = press with Shift
#[derive(Clone, Debug)]
pub struct Action { pub t: f64, pub kind: u8, pub key: u8, pub sound: u8, pub vel: u8 }

pub const LOW: u8 = 36;
pub const HIGH: u8 = 96;

/// Piano pitch -> (key, Shift)
pub fn piano_key(pitch: u8) -> (u8, bool) {
    const WHITE: [usize; 12] = [0, 0, 1, 1, 2, 3, 3, 4, 4, 5, 5, 6];
    let n = (pitch - LOW) as usize;
    (b"1234567890qwertyuiopasdfghjklzxcvbnm"[n / 12 * 7 + WHITE[n % 12]], is_black(pitch))
}
pub fn is_black(pitch: u8) -> bool { matches!(pitch % 12, 1 | 3 | 6 | 8 | 10) }

fn drum_of(note: u8) -> Option<u8> {
    Some(match note {
        35 | 36 => KICK, 37..=40 => SNARE, 22 | 26 | 42 | 44 | 46 => HIHAT,
        49 | 55 => CRASH, 51 | 53 | 59 => RIDE, _ => return None })
}
const TOMS: [u8; 7] = [50, 48, 47, 45, 58, 43, 41]; // high to low

pub struct Arranged { pub events: Vec<Event>, pub made_up: bool, pub offset: f64 }

/// `made_up` tells whether the drum part was invented from a melody.
pub fn drums(raw: &Raw, s: &Sound, keys: &[u8; 8]) -> Result<Arranged, String> {
    let raw = &shape::prepare(raw, s);
    let clean = s.difficulty <= NORMAL;
    let mut made_up = false;
    let mut hits: Vec<(f64, u8, u8)> = raw.hits.clone();
    if s.style > 0 && !raw.notes.is_empty() { hits = shape::style(raw, s.style); made_up = true; }
    if hits.is_empty() && !raw.keys.is_empty() {
        hits = raw.keys.iter().filter_map(|k| Some((k.start, keys.iter().position(|x| *x == k.key)? as u8, 100))).collect();
        if hits.is_empty() { return Err("this macro doesn't use any of your drum keys".into()); }
    }
    if hits.is_empty() {
        let mut d: Vec<&RawNote> = raw.notes.iter().filter(|n| n.channel == 9).collect();
        if d.is_empty() { d = raw.notes.iter().filter(|n| raw.tracks.get(n.track).is_some_and(|t| t.contains("drum"))).collect(); }
        let others: Vec<&RawNote> = raw.notes.iter().filter(|n| n.channel != 9).collect();
        if d.len() < 8 && !others.is_empty() {
            hits = make_drums(&others, raw);
            made_up = true;
        } else {
            let mut used = [false; 128];
            d.iter().for_each(|n| used[n.pitch as usize & 127] = true);
            let mut map: Vec<Option<u8>> = (0..128).map(|n| drum_of(n as u8)).collect();
            // Spread the toms this song uses over our three, so fills really move around
            let toms: Vec<u8> = TOMS.into_iter().filter(|t| used[*t as usize]).collect();
            for (i, t) in toms.iter().enumerate() {
                map[*t as usize] = Some([TOM1, TOM2, FLOOR][(i * 3 / toms.len().max(2)).min(2)]);
            }
            if toms.len() == 2 { map[toms[1] as usize] = Some(FLOOR); }
            if toms.len() == 1 { map[toms[0] as usize] = Some(if toms[0] <= 43 { FLOOR } else { TOM1 }); }
            // Without a ride part, the right cymbal is free to be the second crash
            let ride = (0..128).any(|n| used[n] && map[n] == Some(RIDE));
            for n in [52, 57] { map[n] = Some(if ride { CRASH } else { RIDE }); }
            hits = d.iter().filter_map(|n| Some((n.start, map[n.pitch as usize & 127]?, n.vel))).collect();
        }
        if clean && !made_up { // the game plays every hit equally loud, so leave out the very soft ones
            let mut volumes: [Vec<u8>; 8] = Default::default();
            hits.iter().for_each(|h| volumes[h.1 as usize].push(h.2));
            let limit = volumes.map(|mut v| { v.sort(); v.get(v.len() * 9 / 10).map_or(0.0, |x| *x as f64 * 0.5) });
            hits.retain(|h| h.2 as f64 >= limit[h.1 as usize]);
        }
    }
    if hits.is_empty() { return Err("there are no drums in this file".into()); }
    hits.sort_by(|a, b| a.0.total_cmp(&b.0));
    shape::fills(raw, &mut hits, s.fills);
    hits.retain(|h| s.muted >> h.1 & 1 == 0);
    for h in &mut hits { h.1 = s.swap[h.1 as usize].min(7); }
    if s.difficulty == EASY { easy_drums(&mut hits); }
    if hits.is_empty() { return Err("all drums are switched off".into()); }
    let first = hits[0].0;
    Ok(Arranged { offset: first, made_up, events: hits.iter().map(|&(t, d, v)| Event { start: t - first, end: t - first, key: keys[d as usize], shift: false,
        sound: DRUM_SOUND[d as usize], vel: v }).collect() })
}

/// At most two drums at once, and no quick cymbals between the main beats
fn easy_drums(hits: &mut Vec<(f64, u8, u8)>) {
    const FIRST: [u8; 8] = [0, 1, 7, 2, 6, 3, 4, 5]; // kick, snare, crash, toms, ride, hi-hat
    let mut out: Vec<(f64, u8, u8)> = vec![];
    let mut before = -1.0;
    let mut i = 0;
    while i < hits.len() {
        let end = i + hits[i..].iter().take_while(|h| h.0 - hits[i].0 < 0.02).count();
        let mut group = hits[i..end].to_vec();
        group.sort_by_key(|h| FIRST[h.1 as usize]);
        group.dedup_by_key(|h| h.1);
        group.truncate(2);
        if group[0].1 <= SNARE || group[0].0 - before >= 0.2 { before = group[0].0; out.extend(group); }
        i = end;
    }
    *hits = out;
}

pub fn piano(raw: &Raw, s: &Sound, transpose: i32) -> Result<Arranged, String> { piano_in(raw, s, transpose, (LOW, HIGH)) }

/// `range`: the lowest and highest key the piano in the game has
pub fn piano_in(raw: &Raw, s: &Sound, transpose: i32, range: (u8, u8)) -> Result<Arranged, String> {
    let raw = &shape::prepare(raw, s);
    let clean = s.difficulty <= NORMAL;
    let mut notes: Vec<(f64, f64, i32, u8)> = raw.notes.iter().filter(|n| n.channel != 9)
        .map(|n| (n.start, n.end, n.pitch as i32, n.vel)).collect();
    if notes.is_empty() {
        notes = raw.keys.iter().filter_map(|k| {
            let p = (LOW..=HIGH).find(|p| piano_key(*p) == (k.key, k.shift))?;
            Some((k.start, k.end, p as i32, 90))
        }).collect();
    }
    if notes.is_empty() { return Err(if raw.has_drums() { "this file only has drums, play it on the drums".into() } else { "everything in it is switched off".to_string() }); }
    let (low, high) = (range.0.clamp(LOW, HIGH - 12) as i32, range.1.clamp(range.0.clamp(LOW, HIGH - 12) + 12, HIGH) as i32);
    let outside = |s: i32| notes.iter().filter(|n| !(low..=high).contains(&(n.2 + s))).count();
    let octave = [0, 12, -12, 24, -24].into_iter().min_by_key(|s| (outside(s + transpose), s.abs())).unwrap();
    let transpose = transpose + if s.best_pitch {
        // The key with the fewest notes off the piano, then the fewest black keys
        (-6..=6).min_by_key(|t| {
            let away = [0, 12, -12, 24, -24].into_iter().map(|o| outside(o + t + transpose)).min().unwrap();
            let black = notes.iter().filter(|n| matches!((n.2 + t + transpose).rem_euclid(12), 1 | 3 | 6 | 8 | 10)).count();
            (away * 20 + black, i32::abs(*t))
        }).unwrap()
    } else { 0 };
    let octave = [0, 12, -12, 24, -24].into_iter().min_by_key(|s| (outside(s + transpose), s.abs())).unwrap_or(octave);
    let mut chords: Vec<(f64, BTreeMap<i32, (f64, u8)>)> = vec![];
    for (start, end, pitch, vel) in notes {
        let mut p = pitch + octave + transpose;
        while p < low { p += 12; }
        while p > high { p -= 12; }
        if chords.last().is_none_or(|c| start - c.0 > 0.012) { chords.push((start, BTreeMap::new())); }
        let e = chords.last_mut().unwrap().1.entry(p).or_insert((0.0, 0));
        *e = (e.0.max(end), e.1.max(vel));
    }
    if s.hand > 0 { for c in &mut chords { c.1.retain(|p, _| (*p < 60) == (s.hand == 1)); } }
    if s.part > 0 {
        let mut top = (0, 0.0); // the melody note that still sounds
        for c in &mut chords {
            let high = *c.1.keys().next_back().unwrap_or(&0);
            let melody = c.0 >= top.1 || high >= top.0;
            if melody && !c.1.is_empty() { top = (high, c.1[&high].0.min(c.0 + 0.45)); }
            if s.part == 1 { c.1.retain(|p, _| melody && *p == high); } else if melody { c.1.remove(&high); }
        }
    }
    if s.difficulty == EASY {
        let mut before = -1.0;
        chords.retain_mut(|c| {
            if c.0 - before < 0.13 || c.1.is_empty() { return false; }
            before = c.0;
            let (low, high) = (*c.1.keys().next().unwrap(), *c.1.keys().next_back().unwrap());
            c.1.retain(|p, _| *p == low || *p == high);
            true
        });
    }
    if s.double > 0 {
        for c in &mut chords {
            let edge = if s.double == 1 { c.1.iter().next() } else { c.1.iter().next_back() }.map(|(p, v)| (*p, *v));
            if let Some((p, v)) = edge { let q = p + if s.double == 1 { -12 } else { 12 }; if (low..=high).contains(&q) { c.1.entry(q).or_insert(v); } }
        }
    }
    if s.arp {
        let mut out: Vec<(f64, BTreeMap<i32, (f64, u8)>)> = vec![];
        for i in 0..chords.len() {
            let (t, c) = &chords[i];
            let room = chords.get(i + 1).map_or(0.6, |n| n.0 - t).min(0.6);
            let step = (room / c.len().max(1) as f64).min(0.11);
            if step < 0.035 { out.push(chords[i].clone()); continue; }
            for (k, (p, v)) in c.iter().enumerate() { let at = t + k as f64 * step; out.push((at, BTreeMap::from([(*p, (v.0.max(at + 0.06), v.1))]))); }
        }
        chords = out;
    }
    chords.retain(|c| !c.1.is_empty());
    if chords.is_empty() { return Err("no notes are left with these settings".into()); }
    let first = chords[0].0;
    let mut out = vec![];
    for (start, chord) in &chords {
        let mut keep: Vec<i32> = chord.keys().copied().collect();
        if clean && keep.len() > 8 { // keep melody, bass and the loudest in between
            let mut inner = keep[1..keep.len() - 1].to_vec();
            inner.sort_by_key(|n| std::cmp::Reverse(chord[n].1));
            keep = [keep[0], keep[keep.len() - 1]].into_iter().chain(inner.into_iter().take(6)).collect();
            keep.sort();
        }
        for p in keep {
            let (end, vel) = chord[&p];
            let (key, shift) = piano_key(p as u8);
            out.push(Event { start: start - first, end: end - first, key, shift, sound: p as u8, vel });
        }
    }
    Ok(Arranged { events: out, made_up: false, offset: first })
}

/// Invent a drum part for a song that has none. The cymbals follow the rhythm of the
/// notes, kick and snare keep the beat, and every fourth bar ends in a fill that
/// follows the melody up and down.
fn make_drums(notes: &[&RawNote], raw: &Raw) -> Vec<(f64, u8, u8)> {
    struct Group { t: f64, beat: f64, low: u8, high: u8, loud: u32 }
    let mut groups: Vec<Group> = vec![];
    for n in notes {
        match groups.last_mut() {
            Some(g) if n.start - g.t < 0.04 => { g.low = g.low.min(n.pitch); g.high = g.high.max(n.pitch); g.loud += n.vel as u32; }
            _ => groups.push(Group { t: n.start, beat: n.beat, low: n.pitch, high: n.pitch, loud: n.vel as u32 }),
        }
    }
    let sorted = |f: &dyn Fn(&Group) -> u32| { let mut v: Vec<u32> = groups.iter().map(f).collect(); v.sort(); v };
    let (highs, lows, louds) = (sorted(&|g| g.high as u32), sorted(&|g| g.low as u32), sorted(&|g| g.loud));
    let len = groups.len();
    let limits = [1, 2, 3].map(|i| highs[len * i / 4]);
    let (bass, accent) = (lows[len / 4] as u8, louds[len * 4 / 5]);
    let melody = |p: u8| [FLOOR, TOM2, TOM1, SNARE][limits.iter().filter(|l| p as u32 >= **l).count()];
    let off = |b: f64| [4.0, 6.0].map(|n| (b * n - (b * n).round()).abs() / n).into_iter().fold(1.0, f64::min);
    let steady = groups.iter().filter(|g| off(g.beat) < 0.02).count() as f64 > 0.7 * len as f64;
    let mut hits: BTreeMap<i64, u8> = BTreeMap::new();
    let mut hit = |t: f64, d: u8| *hits.entry((t * 1e4).round() as i64).or_default() |= 1 << d;
    let (start, last) = (groups[0].t, groups[len - 1].t);
    if !steady {
        for g in &groups {
            if g.low <= bass { hit(g.t, KICK); }
            hit(g.t, if g.loud >= accent && g.low > bass { SNARE } else if g.low <= bass { HIHAT } else { melody(g.high) });
        }
        hit(start, CRASH);
    } else {
        let bar = raw.bar;
        let of = |b: f64| (b / bar + 1e-6) as i64;
        let first = of(groups[0].beat);
        let mut bars: Vec<i64> = groups.iter().map(|g| of(g.beat) - first).collect();
        bars.dedup();
        bars.sort();
        bars.dedup();
        let pulse = bar / raw.beats as f64;
        let in_fill = |b: f64| { let x = b - first as f64 * bar + 1e-6; let n = (x / bar).floor(); n as i64 % 4 == 3 && x - n * bar >= bar / 2.0 };
        for g in &groups {
            if in_fill(g.beat) { hit(g.t, melody(g.high)); continue; }
            hit(g.t, if (of(g.beat) - first) / 8 % 2 == 1 { RIDE } else { HIHAT });
            if g.low <= bass && g.loud >= accent { hit(g.t, KICK); }
        }
        for n in bars {
            for i in 0..raw.beats {
                let beat = (first + n) as f64 * bar + i as f64 * pulse;
                let t = raw.tempo.at(beat);
                if t < start - 0.01 || t > last + 0.01 { continue; }
                let back = if raw.beats == 3 { i > 0 } else { i % 2 == 1 };
                hit(t, if in_fill(beat) || !back { KICK } else { SNARE });
                if i == 0 && n % 8 == 0 { hit(t, CRASH); }
            }
        }
        hit(last, CRASH);
        hit(last, KICK);
    }
    // Join hits at the same moment and drop repeats that are too fast to play
    let (mut out, mut before): (Vec<(f64, u8)>, [f64; 8]) = (vec![], [-1.0; 8]);
    for (t, mask) in hits {
        let t = t as f64 / 1e4;
        let mut m = (0..8).filter(|d| mask >> d & 1 == 1 && t - before[*d as usize] >= 0.07).fold(0u8, |a, d| a | 1 << d);
        if m >> CRASH & 1 == 1 { m &= !(1 << HIHAT | 1 << RIDE); }
        if m == 0 { continue; }
        for d in 0..8 { if m >> d & 1 == 1 { before[d] = t; } }
        match out.last_mut() { Some(o) if t - o.0 < 0.03 => o.1 |= m, _ => out.push((t, m)) }
    }
    out.iter().flat_map(|(t, m)| (0..8u8).filter(move |d| m >> d & 1 == 1).map(move |d| (*t, d, 100))).collect()
}

pub struct Plan { pub actions: Vec<Action>, pub bars: Vec<(f64, f64, u8)>, pub length: f64 }

/// Turn events into exactly timed key presses. `bars` is what the picture shows.
pub fn plan(events: &[Event], is_drums: bool, speed: f64, difficulty: u8, hold: f64) -> Plan {
    const GAP: f64 = 0.02; // the game needs to see a key up before it goes down again
    let fastest = match (difficulty, is_drums) { (0, true) => 0.2, (0, false) => 0.13, (1, true) => 0.1, (1, false) => 0.07, _ => 0.04 };
    let mut per_key: HashMap<u8, Vec<Event>> = HashMap::new();
    for e in events {
        let (mut start, end) = (e.start / speed, e.end / speed);
        let presses = per_key.entry(e.key).or_default();
        if let Some(l) = presses.last() {
            if e.shift != l.shift && start - l.start < 0.035 { start = l.start + 0.035; } // C and C# share a key
            else if start - l.start < fastest { continue; }
        }
        presses.push(Event { start, end: end.max(start + hold), ..e.clone() });
    }
    let (mut actions, mut bars) = (vec![], vec![]);
    for presses in per_key.values() {
        for (i, p) in presses.iter().enumerate() {
            let mut end = p.end;
            if let Some(n) = presses.get(i + 1) { end = end.min((n.start - GAP).max((p.start + n.start) / 2.0)); }
            actions.push(Action { t: p.start, kind: if p.shift { 2 } else { 1 }, key: p.key, sound: p.sound, vel: p.vel });
            actions.push(Action { t: end, kind: 0, key: p.key, sound: p.sound, vel: 0 });
            bars.push((p.start, end, p.sound));
        }
    }
    actions.sort_by(|a, b| a.t.total_cmp(&b.t).then(a.kind.cmp(&b.kind)).then(a.key.cmp(&b.key)));
    bars.sort_by(|a, b| a.0.total_cmp(&b.0));
    Plan { length: actions.last().map_or(0.0, |a| a.t), actions, bars }
}
