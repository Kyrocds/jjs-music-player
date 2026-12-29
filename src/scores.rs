//! Sheet music and rhythm game charts: MusicXML, ABC, .chart, osu!, piano sheets
use crate::model::*;
use std::collections::HashMap;

// ---- MusicXML -------------------------------------------------------------------
pub fn musicxml(doc: &roxmltree::Document) -> Result<Raw, String> {
    let root = doc.root_element();
    if root.tag_name().name() != "score-partwise" {
        return Err("this MusicXML type (timewise) isn't supported, export it as partwise".into());
    }
    fn child<'a>(n: roxmltree::Node<'a, 'a>, name: &str) -> Option<roxmltree::Node<'a, 'a>> {
        n.children().find(|c| c.has_tag_name(name))
    }
    fn num(n: roxmltree::Node, name: &str) -> Option<f64> {
        n.children().find(|c| c.has_tag_name(name))?.text()?.trim().parse().ok()
    }
    // Which drum sound each percussion instrument stands for
    let mut unpitched: HashMap<&str, u8> = HashMap::new();
    let mut drum_parts: Vec<&str> = vec![];
    for i in root.descendants().filter(|n| n.has_tag_name("midi-instrument")) {
        let id = i.attribute("id").unwrap_or("");
        if let Some(p) = num(i, "midi-unpitched") { unpitched.insert(id, (p as u8).saturating_sub(1)); }
        if num(i, "midi-channel") == Some(10.0) {
            if let Some(p) = i.parent().and_then(|p| p.attribute("id")) { drum_parts.push(p); }
        }
    }
    let parts: Vec<_> = root.children().filter(|n| n.has_tag_name("part")).collect();
    let count = parts.iter().map(|p| p.children().filter(|n| n.has_tag_name("measure")).count()).max().unwrap_or(0);
    let mut lengths = vec![0.0f64; count];
    let mut marks: Vec<(bool, bool, Option<String>)> = vec![(false, false, None); count];
    let mut tempos: Vec<(usize, f64, f64)> = vec![];
    // measure, position, length, pitch, is drum, velocity, part, tie start, tie stop
    let mut found: Vec<(usize, f64, f64, u8, bool, u8, usize, bool, bool)> = vec![];
    let mut raw = Raw::new("MusicXML");
    let mut meter = None;
    for (pi, part) in parts.iter().enumerate() {
        raw.tracks.push(String::new());
        let is_drum = drum_parts.contains(&part.attribute("id").unwrap_or(""));
        let (mut divisions, mut transpose, mut vel) = (1.0, 0.0, 80u8);
        for (mi, m) in part.children().filter(|n| n.has_tag_name("measure")).enumerate() {
            let (mut now, mut longest, mut last) = (0.0f64, 0.0f64, 0.0f64);
            for e in m.children().filter(|n| n.is_element()) {
                match e.tag_name().name() {
                    "attributes" => {
                        if let Some(d) = num(e, "divisions") { if d > 0.0 { divisions = d; } }
                        if let Some(t) = child(e, "transpose") {
                            transpose = num(t, "chromatic").unwrap_or(0.0) + 12.0 * num(t, "octave-change").unwrap_or(0.0);
                        }
                        if let (None, Some(t)) = (meter, child(e, "time")) {
                            if let (Some(a), Some(b)) = (num(t, "beats"), num(t, "beat-type")) {
                                if a > 0.0 && b > 0.0 { meter = Some((a, b)); }
                            }
                        }
                    }
                    "backup" => now = (now - num(e, "duration").unwrap_or(0.0) / divisions).max(0.0),
                    "forward" => now += num(e, "duration").unwrap_or(0.0) / divisions,
                    "direction" | "sound" => {
                        for s in e.descendants().filter(|n| n.has_tag_name("sound")) {
                            if let Some(t) = s.attribute("tempo").and_then(|t| t.parse::<f64>().ok()) {
                                if t > 0.0 && pi == 0 { tempos.push((mi, now, 60.0 / t)); }
                            }
                            if let Some(d) = s.attribute("dynamics").and_then(|t| t.parse::<f64>().ok()) {
                                vel = (d * 0.9).clamp(30.0, 127.0) as u8;
                            }
                        }
                    }
                    "barline" => {
                        if let Some(r) = child(e, "repeat") {
                            if r.attribute("direction") == Some("forward") { marks[mi].0 = true } else { marks[mi].1 = true }
                        }
                        if let Some(n) = child(e, "ending") {
                            if n.attribute("type") == Some("start") { marks[mi].2 = n.attribute("number").map(|s| s.to_string()); }
                        }
                    }
                    "note" => {
                        if child(e, "grace").is_some() || child(e, "cue").is_some() { continue; }
                        let length = num(e, "duration").unwrap_or(0.0) / divisions;
                        let at = if child(e, "chord").is_some() { last } else { last = now; now += length; last };
                        let ties: Vec<_> = e.children().filter(|n| n.has_tag_name("tie")).filter_map(|t| t.attribute("type")).collect();
                        let (ts, te) = (ties.contains(&"start"), ties.contains(&"stop"));
                        if let Some(p) = child(e, "pitch") {
                            let step = match child(p, "step").and_then(|s| s.text()).unwrap_or("C").trim() {
                                "D" => 2.0, "E" => 4.0, "F" => 5.0, "G" => 7.0, "A" => 9.0, "B" => 11.0, _ => 0.0 };
                            let midi = step + num(p, "alter").unwrap_or(0.0) + 12.0 * (num(p, "octave").unwrap_or(4.0) + 1.0) + transpose;
                            found.push((mi, at, length, midi.clamp(0.0, 127.0) as u8, is_drum, vel, pi, ts, te));
                        } else if child(e, "unpitched").is_some() {
                            let id = child(e, "instrument").and_then(|i| i.attribute("id")).unwrap_or("");
                            found.push((mi, at, length, *unpitched.get(id).unwrap_or(&38), true, vel, pi, false, false));
                        }
                    }
                    _ => {}
                }
                longest = longest.max(now);
            }
            lengths[mi] = lengths[mi].max(longest);
        }
    }
    let (a, b) = meter.unwrap_or((4.0, 4.0));
    raw.bar = a * 4.0 / b;
    raw.beats = if b >= 8.0 && a % 3.0 == 0.0 { (a / 3.0) as u32 } else { (raw.bar.round() as u32).max(1) };

    // Play repeats and first/second endings in order
    let (mut order, mut from, mut pass, mut i) = (vec![], 0, 1, 0);
    let mut skipping = false;
    while i < count && order.len() < 20000 {
        if marks[i].0 && i != from { from = i; pass = 1; }
        if let Some(e) = &marks[i].2 { skipping = !e.split([',', ' ']).any(|n| n.trim() == pass.to_string()); }
        if !skipping { order.push(i); }
        if marks[i].1 && !skipping {
            if pass == 1 { pass = 2; i = from; continue; }
            from = i + 1; pass = 1;
        } else if marks[i].1 { skipping = false; }
        i += 1;
    }
    let mut by_measure: Vec<Vec<usize>> = vec![vec![]; count];
    for (n, f) in found.iter().enumerate() { by_measure[f.0].push(n); }
    let mut beat = 0.0;
    let mut changes = vec![];
    let mut open: HashMap<(usize, u8), usize> = HashMap::new();
    let mut spans: Vec<(f64, f64, usize)> = vec![];
    for m in order {
        changes.extend(tempos.iter().filter(|t| t.0 == m).map(|t| (beat + t.1, t.2)));
        for &n in &by_measure[m] {
            let f = &found[n];
            let (start, end) = (beat + f.1, beat + f.1 + f.2);
            let key = (f.6, f.3);
            if f.8 {
                if let Some(&s) = open.get(&key) {
                    if (spans[s].1 - start).abs() < 0.01 {
                        spans[s].1 = end;
                        if !f.7 { open.remove(&key); }
                        continue;
                    }
                }
            }
            if f.7 { open.insert(key, spans.len()); }
            spans.push((start, end, n));
        }
        beat += lengths[m];
    }
    raw.tempo = TempoMap::new(changes);
    raw.notes = spans.iter().map(|&(s, e, n)| {
        let f = &found[n];
        RawNote { start: raw.tempo.at(s), end: raw.tempo.at(e), channel: if f.4 { 9 } else { 0 },
                  pitch: f.3, vel: f.5, beat: s, track: f.6 }
    }).collect();
    raw.sort();
    Ok(raw)
}

// ---- ABC notation ---------------------------------------------------------------
fn fraction(s: &str) -> Option<f64> {
    match s.trim().split_once('/') {
        Some((a, b)) => Some(a.trim().parse::<f64>().ok()? / b.trim().parse::<f64>().ok()?),
        None => s.trim().parse().ok(),
    }
}

/// Sharps (+) or flats (-) of a key like "Em", "Bb", "D dorian"
fn abc_key(text: &str) -> [i32; 7] {
    let t = text.trim();
    let mut c = t.chars();
    let base = match c.next().map(|c| c.to_ascii_uppercase()) {
        Some('C') => 0, Some('D') => 2, Some('E') => 4, Some('F') => -1, Some('G') => 1, Some('A') => 3, Some('B') => 5, _ => return [0; 7] };
    let mut rest = c.as_str();
    let mut n = base;
    if let Some(r) = rest.strip_prefix('#') { n += 7; rest = r } else if let Some(r) = rest.strip_prefix('b') { n -= 7; rest = r }
    let mode: String = rest.trim().to_lowercase().chars().take(3).collect();
    n += match mode.as_str() { "dor" => -2, "phr" => -4, "lyd" => 1, "mix" => -1, "aeo" | "min" => -3, "loc" => -5,
        m if m.starts_with('m') && !m.starts_with("maj") => -3, _ => 0 };
    let mut acc = [0; 7]; // C D E F G A B
    for (i, s) in [3, 0, 4, 1, 5, 2, 6].iter().enumerate() {
        if n > i as i32 { acc[*s] = 1; }
        if -n > (6 - i) as i32 { acc[*s] = -1; }
    }
    acc
}

pub fn abc(text: &str) -> Result<Raw, String> {
    let mut raw = Raw::new("ABC notation");
    raw.tracks.push(String::new());
    let (mut unit, mut meter, mut key, mut bpm) = (None, (4.0, 4.0), [0; 7], None);
    let mut voices: Vec<(String, String)> = vec![("1".into(), String::new())];
    let (mut current, mut in_body, mut seen) = (0, false, false);
    for line in text.lines() {
        let line = line.split('%').next().unwrap_or("").trim_end();
        let b = line.as_bytes();
        if b.len() >= 2 && b[1] == b':' && b[0].is_ascii_alphabetic() {
            let value = line[2..].trim();
            match b[0] {
                b'X' => { if seen { break; } seen = true; }
                b'L' if !in_body => unit = fraction(value),
                b'M' if !in_body => meter = match value {
                    "C" => (4.0, 4.0), "C|" => (2.0, 2.0),
                    v => v.split_once('/').and_then(|(a, b)| Some((a.trim().parse().ok()?, b.trim().parse().ok()?))).unwrap_or((4.0, 4.0)) },
                b'Q' => {
                    let v = value.rsplit('"').next().unwrap_or(value).trim();
                    bpm = match v.split_once('=') {
                        Some((f, n)) => n.trim().parse::<f64>().ok().map(|n| n * fraction(f).unwrap_or(0.25) * 4.0),
                        None => v.parse().ok() };
                }
                b'K' if !in_body => { key = abc_key(value); in_body = true; }
                b'K' => voices[current].1.push_str(&format!("[K:{value}]")),
                b'V' if in_body => {
                    let id = value.split_whitespace().next().unwrap_or("1").to_string();
                    current = voices.iter().position(|v| v.0 == id).unwrap_or_else(|| { voices.push((id, String::new())); voices.len() - 1 });
                }
                _ => {}
            }
        } else if in_body {
            voices[current].1.push_str(line.trim_end_matches('\\'));
            voices[current].1.push(' ');
        }
    }
    if !in_body { return Err("this ABC file has no key line (K:)".into()); }
    let bar = if meter.0 > 0.0 && meter.1 > 0.0 { meter.0 * 4.0 / meter.1 } else { 4.0 };
    let unit = 4.0 * unit.unwrap_or(if bar < 3.0 { 1.0 / 16.0 } else { 1.0 / 8.0 });
    raw.bar = bar;
    raw.beats = if meter.1 >= 8.0 && meter.0 % 3.0 == 0.0 { (meter.0 / 3.0) as u32 } else { (bar.round() as u32).max(1) };
    raw.tempo = TempoMap::new(vec![(0.0, 60.0 / bpm.unwrap_or(120.0).clamp(10.0, 1000.0))]);
    let mut out: Vec<(f64, f64, u8)> = vec![];
    for (_, body) in &voices { abc_voice(body, unit, key, &mut out); }
    raw.notes = out.iter().map(|n| RawNote { start: raw.tempo.at(n.0), end: raw.tempo.at(n.0 + n.1), channel: 0,
        pitch: n.2, vel: 85, beat: n.0, track: 0 }).collect();
    raw.sort();
    Ok(raw)
}

fn abc_voice(body: &str, unit: f64, start_key: [i32; 7], out: &mut Vec<(f64, f64, u8)>) {
    let s: Vec<char> = body.chars().collect();
    let (mut key, mut bar_acc): ([i32; 7], HashMap<i32, i32>) = (start_key, HashMap::new());
    let (mut i, mut now) = (0, 0.0f64);
    let (mut from, mut pass, mut skip) = (0usize, 1, false);
    let mut broken = 1.0;
    let (mut tuplet_left, mut tuplet) = (0, 1.0);
    let mut tied: Vec<usize> = vec![];
    let mut last: Vec<usize> = vec![]; // notes of the previous step, for > and <
    let mut last_len = 0.0;
    let mut steps = 0;
    fn length(s: &[char], i: &mut usize) -> f64 {
        let digits = |i: &mut usize| { let a = *i; while *i < s.len() && s[*i].is_ascii_digit() { *i += 1; }
            s[a..*i].iter().collect::<String>().parse::<f64>().ok() };
        let mut v = digits(i).unwrap_or(1.0);
        while *i < s.len() && s[*i] == '/' { *i += 1; v /= digits(i).filter(|d| *d > 0.0).unwrap_or(2.0); }
        v
    }
    while i < s.len() && steps < 200_000 {
        steps += 1;
        let c = s[i];
        match c {
            '"' | '!' | '+' => { i += 1; while i < s.len() && s[i] != c { i += 1; } i += 1; continue; }
            '{' => { while i < s.len() && s[i] != '}' { i += 1; } i += 1; continue; }
            '[' if i + 2 < s.len() && s[i + 2] == ':' => {
                let end = s[i..].iter().position(|c| *c == ']').map_or(s.len(), |p| i + p);
                if s[i + 1] == 'K' { key = abc_key(&s[i + 3..end].iter().collect::<String>()); }
                i = end + 1; continue;
            }
            '[' if i + 1 < s.len() && s[i + 1].is_ascii_digit() => { skip = s[i + 1].to_digit(10) != Some(pass); i += 2; continue; }
            '|' | ':' => {
                let a = i;
                while i < s.len() && "|:]".contains(s[i]) { i += 1; }
                let mark: String = s[a..i].iter().collect();
                bar_acc.clear();
                if mark.starts_with(':') && !skip {
                    if pass == 1 { pass = 2; i = from; skip = false; continue; }
                    pass = 1; from = i;
                } else if mark.starts_with(':') { skip = false; }
                if mark.ends_with(':') && mark.len() > 1 { from = i; if !mark.starts_with(':') { pass = 1; } }
                if mark.contains("||") || mark.contains("|]") { skip = false; }
                if i < s.len() && s[i].is_ascii_digit() { skip = s[i].to_digit(10) != Some(pass); i += 1; }
                continue;
            }
            '(' if i + 1 < s.len() && s[i + 1].is_ascii_digit() => {
                let n = s[i + 1].to_digit(10).unwrap();
                tuplet = match n { 2 => 1.5, 3 => 2.0 / 3.0, 4 => 0.75, 5 => 0.4, 6 => 1.0 / 3.0, 8 => 0.375, _ => 1.0 };
                tuplet_left = n; i += 2;
                while i < s.len() && (s[i] == ':' || s[i].is_ascii_digit()) { i += 1; }
                continue;
            }
            '>' | '<' => {
                let mut n = 0; while i < s.len() && s[i] == c { n += 1; i += 1; }
                let short = 0.5f64.powi(n);
                let (first, second) = if c == '>' { (2.0 - short, short) } else { (short, 2.0 - short) };
                if !skip {
                    for &l in &last { out[l].1 *= first; }
                    now += last_len * (first - 1.0);
                }
                broken = second; continue;
            }
            _ => {}
        }
        let chord = c == '[';
        let is_note = |c: char| "^_=ABCDEFGabcdefg".contains(c);
        if !(chord || is_note(c) || "zxZ".contains(c)) { i += 1; continue; }
        let mut pitches: Vec<(i32, f64)> = vec![];
        if chord { i += 1; }
        loop {
            if i >= s.len() { break; }
            if chord && s[i] == ']' { i += 1; break; }
            if "zxZ".contains(s[i]) { i += 1; if !chord { break; } continue; }
            if !is_note(s[i]) { i += 1; if !chord { break; } continue; }
            let mut acc = None;
            while i < s.len() && "^_=".contains(s[i]) {
                acc = Some(acc.unwrap_or(0) + match s[i] { '^' => 1, '_' => -1, _ => 0 }); i += 1;
            }
            let Some(&n) = s.get(i) else { break };
            let Some(step) = "CDEFGAB".find(n.to_ascii_uppercase()) else { i += 1; if !chord { break; } continue };
            i += 1;
            let mut octave = if n.is_ascii_lowercase() { 1 } else { 0 };
            while i < s.len() && "',".contains(s[i]) { octave += if s[i] == '\'' { 1 } else { -1 }; i += 1; }
            let place = octave * 7 + step as i32;
            if let Some(a) = acc { bar_acc.insert(place, a); }
            let a = *bar_acc.get(&place).unwrap_or(&key[step]);
            let l = if chord { length(&s, &mut i) } else { 1.0 };
            pitches.push((60 + octave * 12 + [0, 2, 4, 5, 7, 9, 11][step] + a, l));
            if !chord { break; }
            if i < s.len() && s[i] == '-' { i += 1; }
        }
        let mut len = length(&s, &mut i) * unit * broken;
        broken = 1.0;
        if c == 'Z' { len = 4.0; }
        if chord { if let Some(p) = pitches.first() { len *= p.1; } }
        if tuplet_left > 0 { len *= tuplet; tuplet_left -= 1; }
        if skip { continue; }
        let mut group = vec![];
        for (p, _) in pitches {
            let p = p.clamp(0, 127) as u8;
            if let Some(&t) = tied.iter().find(|t| out[**t].2 == p) { out[t].1 += len; group.push(t); }
            else { group.push(out.len()); out.push((now, len, p)); }
        }
        tied.clear();
        if i < s.len() && s[i] == '-' { tied = group.clone(); i += 1; }
        last = group; last_len = len;
        now += len;
    }
}

// ---- Clone Hero .chart ----------------------------------------------------------
pub fn chart(text: &str) -> Result<Raw, String> {
    let mut raw = Raw::new("Clone Hero chart");
    let mut sections: HashMap<String, Vec<(&str, &str)>> = HashMap::new();
    let mut name = String::new();
    for line in text.lines().map(|l| l.trim()) {
        if line.starts_with('[') { name = line.trim_matches(['[', ']']).to_string(); }
        else if let Some((a, b)) = line.split_once('=') { sections.entry(name.clone()).or_default().push((a.trim(), b.trim())); }
    }
    let res = sections.get("Song").and_then(|s| s.iter().find(|l| l.0 == "Resolution"))
        .and_then(|l| l.1.parse::<f64>().ok()).filter(|r| *r > 0.0).unwrap_or(192.0);
    let mut tempos = vec![];
    for (t, v) in sections.get("SyncTrack").into_iter().flatten() {
        if let (Ok(t), Some(b)) = (t.parse::<f64>(), v.strip_prefix("B ").and_then(|b| b.trim().parse::<f64>().ok())) {
            if b > 0.0 { tempos.push((t / res, 60000.0 / b)); }
        }
    }
    raw.tempo = TempoMap::new(tempos);
    let part = ["Expert", "Hard", "Medium", "Easy"].iter().find_map(|d| sections.get(&format!("{d}Drums")))
        .ok_or("this chart has no drum part")?;
    let notes: Vec<(u64, u32)> = part.iter().filter_map(|(t, v)| {
        let mut v = v.split_whitespace();
        if v.next()? != "N" { return None; }
        Some((t.parse().ok()?, v.next()?.parse().ok()?))
    }).collect();
    let marks: std::collections::HashSet<(u64, u32)> = notes.iter().copied().collect();
    let pro = notes.iter().any(|n| (66..=68).contains(&n.1));
    let five = notes.iter().any(|n| n.1 == 5);
    for &(t, n) in &notes {
        let cymbal = |m: u32| !pro || marks.contains(&(t, m));
        let drum = match n {
            0 | 32 => KICK, 1 => SNARE,
            2 => if cymbal(66) { HIHAT } else { TOM1 },
            3 => if five { TOM1 } else if cymbal(67) { RIDE } else { TOM2 },
            4 => if five || cymbal(68) { CRASH } else { FLOOR },
            5 => FLOOR, _ => continue };
        raw.hits.push((raw.tempo.at(t as f64 / res), drum, 100));
    }
    raw.sort();
    Ok(raw)
}

// ---- osu! beatmaps --------------------------------------------------------------
pub fn osu(text: &str) -> Result<Raw, String> {
    let mut raw = Raw::new("osu! beatmap");
    let taiko = text.lines().any(|l| l.replace(' ', "").trim() == "Mode:1");
    for line in text.lines().skip_while(|l| l.trim() != "[HitObjects]").skip(1) {
        if line.starts_with('[') { break; }
        let f: Vec<&str> = line.split(',').collect();
        let (Some(Ok(ms)), Some(Ok(sound))) = (f.get(2).map(|v| v.trim().parse::<f64>()), f.get(4).map(|v| v.trim().parse::<u32>())) else { continue };
        let t = ms / 1000.0;
        raw.hits.push((t, if sound & 10 != 0 { SNARE } else { KICK }, 100)); // rim or centre
        if sound & 4 != 0 { raw.hits.push((t, CRASH, 100)); }
        else if !taiko { raw.hits.push((t, HIHAT, 100)); }
    }
    raw.sort();
    Ok(raw)
}

// ---- Piano sheets like "[tyu] a S d | f" ----------------------------------------
pub fn piano_sheet(text: &str) -> Result<Raw, String> {
    let mut raw = Raw::new("Piano sheet");
    const STEP: f64 = 0.17;
    let (mut now, mut chord) = (0.0, false);
    let mut held = 0; // how many notes since the bracket opened
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with("//") || l.starts_with('#') || l.contains("http") || l.contains(": ") { continue; }
        for c in l.chars() {
            match c {
                '[' | '{' => { chord = true; held = 0; }
                ']' | '}' => { chord = false; if held > 0 { now += STEP; } }
                ' ' => if !chord { now += STEP; },
                '|' => now += STEP * 2.0,
                '-' | '.' | '\u{2026}' => now += STEP,
                c => if let Some((key, shift)) = crate::macros::typed(c) {
                    raw.keys.push(KeyPress { start: now, end: now + 0.35, key, shift });
                    if chord { held += 1; } else { now += STEP; }
                },
            }
        }
        now += STEP;
        chord = false;
    }
    Ok(raw)
}
