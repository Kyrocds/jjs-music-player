//! Standard MIDI files (.mid .midi .kar .smf .rmi .sty) and DOOM .mus
use crate::model::*;
use std::collections::HashMap;

struct Reader<'a> { data: &'a [u8], pos: usize }

impl<'a> Reader<'a> {
    fn byte(&mut self) -> Option<u8> {
        let b = *self.data.get(self.pos)?;
        self.pos += 1;
        Some(b)
    }
    fn number(&mut self) -> Option<u64> {
        let mut value = 0u64;
        loop {
            let b = self.byte()?;
            value = (value << 7 | (b & 0x7f) as u64) & 0xffff_ffff;
            if b < 0x80 { return Some(value); }
        }
    }
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.pos.checked_add(n)?;
        let s = self.data.get(self.pos..end)?;
        self.pos = end;
        Some(s)
    }
}

fn be(b: &[u8]) -> usize { b.iter().fold(0, |a, x| a << 8 | *x as usize) }

#[derive(Default)]
struct Found {
    notes: Vec<(u64, u8, u8, u8, u64, usize)>, // start, channel, note, velocity, end, track
    tempos: Vec<(u64, f64)>,
    meters: Vec<(u64, f64, u32)>,
    pedals: Vec<(u64, u8, bool)>,
    names: Vec<String>,
    words: Vec<(u64, String, bool)>,
    programs: HashMap<(usize, u8), u8>,
}

pub fn read(data: &[u8], at: usize) -> Result<Raw, String> {
    if data.len() < at + 14 { return Err("the file is cut off".into()); }
    let division = be(&data[at + 12..at + 14]);
    let mut pos = at + 8 + be(&data[at + 4..at + 8]);
    let mut f = Found::default();
    while pos + 8 <= data.len() {
        let size = be(&data[pos + 4..pos + 8]);
        let end = (pos + 8).saturating_add(size).min(data.len());
        if &data[pos..pos + 4] == b"MTrk" { track(&data[pos + 8..end], &mut f); }
        pos = (pos + 8).saturating_add(size);
    }
    let per_beat = if division & 0x8000 != 0 { // rare: time given in film frames
        f.tempos.clear();
        ((256 - (division >> 8)) * (division & 0xff)) as f64 / 2.0
    } else { division as f64 };
    let per_beat = if per_beat > 0.0 { per_beat } else { 480.0 };
    let beat = |t: u64| t as f64 / per_beat;

    let mut raw = Raw::new("MIDI");
    raw.tempo = TempoMap::new(f.tempos.iter().map(|t| (beat(t.0), t.1)).collect());
    f.meters.sort_by_key(|m| m.0);
    if let Some(m) = f.meters.first() { raw.bar = m.1; raw.beats = m.2; }

    // While the pedal is down, notes keep sounding until it comes up
    f.pedals.sort_by_key(|p| p.0);
    let mut spans: HashMap<u8, Vec<(u64, Option<u64>)>> = HashMap::new();
    for (tick, ch, down) in &f.pedals {
        let s = spans.entry(*ch).or_default();
        let open = s.last().is_some_and(|x| x.1.is_none());
        if *down && !open { s.push((*tick, None)); }
        else if !*down && open { s.last_mut().unwrap().1 = Some(*tick); }
    }
    let ending = |ch: u8, end: u64| {
        let plain = raw.tempo.at(beat(end));
        if let Some(s) = spans.get(&ch) {
            let i = s.partition_point(|x| x.0 <= end);
            if i > 0 {
                if let Some(up) = s[i - 1].1 {
                    if up > end { return raw.tempo.at(beat(up)).min(plain + 4.0); }
                }
            }
        }
        plain
    };
    raw.notes = f.notes.iter().map(|n| RawNote {
        start: raw.tempo.at(beat(n.0)), end: ending(n.1, n.4), channel: n.1, pitch: n.2,
        vel: n.3, beat: beat(n.0), track: n.5 }).collect();
    raw.tracks = f.names;
    raw.programs = f.programs;
    // Real lyrics count first. Plain text is only lyrics if there is a lot of it.
    let real = f.words.iter().filter(|w| w.2).count();
    if real > 4 || f.words.len() > 30 {
        raw.words = f.words.iter().filter(|w| w.2 || real <= 4).map(|w| (raw.tempo.at(beat(w.0)), w.1.clone())).collect();
        raw.words.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    rock_band(&mut raw);
    raw.sort();
    Ok(raw)
}

fn track(data: &[u8], f: &mut Found) {
    let index = f.names.len();
    f.names.push(String::new());
    let mut r = Reader { data, pos: 0 };
    let mut tick = 0u64;
    let mut sounding: HashMap<(u8, u8), Vec<(u64, u8)>> = HashMap::new();
    let mut status = 0u8;
    // Returns None at the end of the data: a cut-off file keeps everything up to there
    let mut step = |f: &mut Found, tick: &mut u64, sounding: &mut HashMap<(u8, u8), Vec<(u64, u8)>>| -> Option<()> {
        *tick += r.number()?;
        if *r.data.get(r.pos)? >= 0x80 { status = r.byte()?; }
        match status {
            0xff => {
                let kind = r.byte()?;
                let size = r.number()? as usize;
                let body = r.take(size)?;
                match kind {
                    0x51 if size == 3 => f.tempos.push((*tick, be(body) as f64 / 1e6)),
                    0x58 if size >= 2 && body[0] > 0 && body[1] < 8 => {
                        let length = body[0] as f64 * 4.0 / (1u32 << body[1]) as f64;
                        let compound = body[1] >= 3 && body[0] % 3 == 0; // 6/8, 9/8, 12/8
                        let beats = if compound { body[0] as u32 / 3 } else { (length.round() as u32).max(1) };
                        f.meters.push((*tick, length, beats));
                    }
                    0x03 => f.names[index] = body.iter().map(|b| *b as char).collect::<String>().to_lowercase(),
                    0x01 | 0x05 => {
                        let t = String::from_utf8(body.to_vec()).unwrap_or_else(|_| body.iter().map(|b| *b as char).collect());
                        if !t.starts_with('@') && f.words.len() < 20_000 { f.words.push((*tick, t, kind == 5)); }
                    }
                    0x2f => return None,
                    _ => {}
                }
            }
            0xf0 | 0xf7 => { let n = r.number()? as usize; r.take(n)?; }
            0x80..=0xef => {
                let (kind, ch) = (status & 0xf0, status & 0x0f);
                let one = r.byte()? & 0x7f;
                if kind == 0xc0 { f.programs.entry((index, ch)).or_insert(one); }
                if kind == 0xc0 || kind == 0xd0 { return Some(()); }
                let two = r.byte()?;
                if kind == 0x90 && two > 0 {
                    sounding.entry((ch, one)).or_default().push((*tick, two.min(127)));
                } else if kind == 0x80 || kind == 0x90 {
                    if let Some(s) = sounding.get_mut(&(ch, one)) {
                        if !s.is_empty() {
                            let (start, vel) = s.remove(0);
                            f.notes.push((start, ch, one, vel, *tick, index));
                        }
                    }
                } else if kind == 0xb0 && one == 64 { f.pedals.push((*tick, ch, two >= 64)); }
            }
            _ => { r.byte()?; }
        }
        Some(())
    };
    while step(f, &mut tick, &mut sounding).is_some() {}
    for ((ch, note), left) in sounding {
        for (start, vel) in left { f.notes.push((start, ch, note, vel, tick, index)); }
    }
}

/// Rock Band and Clone Hero "notes.mid": the drum chart is in the track PART DRUMS
fn rock_band(raw: &mut Raw) {
    let Some(t) = raw.tracks.iter().position(|n| n == "part drums") else { return };
    let part: Vec<RawNote> = raw.notes.iter().filter(|n| n.track == t).cloned().collect();
    let base = [96u8, 84, 72, 60].into_iter().find(|b| part.iter().any(|n| (*b..b + 5).contains(&n.pitch)));
    let Some(base) = base else { return };
    let tom = |marker: u8, at: f64| part.iter()
        .any(|n| n.pitch == marker && n.start <= at + 0.001 && at < n.end - 0.001);
    let hits = part.iter().filter_map(|n| {
        if base == 96 && n.pitch == 95 { return Some((n.start, KICK, 100)); }
        let drum = match n.pitch.checked_sub(base)? {
            0 => KICK, 1 => SNARE,
            2 => if tom(110, n.start) { TOM1 } else { HIHAT },
            3 => if tom(111, n.start) { TOM2 } else { RIDE },
            4 => if tom(112, n.start) { FLOOR } else { CRASH },
            _ => return None,
        };
        Some((n.start, drum, 100))
    }).collect();
    raw.kind = "Rock Band chart";
    raw.hits = hits;
    // The other tracks hold button charts, not real notes
    raw.notes.retain(|n| raw.tracks[n.track].contains("real_keys_x"));
}

/// Music of DOOM and its relatives
pub fn read_mus(data: &[u8]) -> Result<Raw, String> {
    let cut = || "the file is cut off".to_string();
    let start = *data.get(6).ok_or_else(cut)? as usize | (*data.get(7).ok_or_else(cut)? as usize) << 8;
    let mut r = Reader { data, pos: start };
    let mut raw = Raw::new("DOOM music");
    raw.tracks.push(String::new());
    let (mut tick, mut vols) = (0u64, [100u8; 16]);
    let mut on: HashMap<(u8, u8), (u64, u8)> = HashMap::new();
    let mut out = vec![];
    let mut step = || -> Option<()> {
        let event = r.byte()?;
        let ch = event & 15;
        let real = if ch == 15 { 9 } else if ch >= 9 { ch + 1 } else { ch };
        match event >> 4 & 7 {
            0 => { let n = r.byte()? & 127;
                   if let Some((s, v)) = on.remove(&(real, n)) { out.push((s, tick, real, n, v)); } }
            1 => {
                let n = r.byte()?;
                if n & 128 != 0 { vols[ch as usize] = r.byte()? & 127; }
                if let Some((s, v)) = on.insert((real, n & 127), (tick, vols[ch as usize])) {
                    out.push((s, tick, real, n & 127, v));
                }
            }
            2 | 3 => { r.byte()?; }
            4 => { r.byte()?; r.byte()?; }
            6 => return None,
            _ => {}
        }
        if event & 128 != 0 { tick += r.number()?; }
        Some(())
    };
    while step().is_some() {}
    out.extend(on.iter().map(|((c, n), (s, v))| (*s, tick, *c, *n, *v)));
    raw.notes = out.iter().map(|n| RawNote {
        start: n.0 as f64 / 140.0, end: n.1 as f64 / 140.0, channel: n.2, pitch: n.3,
        vel: n.4.max(1), beat: n.0 as f64 / 70.0, track: 0 }).collect();
    raw.sort();
    Ok(raw)
}
