//! The smart sorter: finds out which series, game, film or artist a song belongs to.
//! What it knows comes from three places: the built-in database, the big download from Wikidata, and live searches.
//! Nothing is moved or renamed, the categories only exist inside the app.
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, hash::{Hash, Hasher}, io::Read};

/// Every clue is looked for in every place: 10 x 10 = 100 checks for each song
pub const CLUES: [&str; 10] = ["name of the series", "short name", "song title", "character", "first name", "singer or composer", "title with singer", "hint words", "found online", "learned from you"];
pub const PLACES: [&str; 10] = ["the first part of the name", "another part of the name", "the brackets", "the whole name", "words written together", "a name with typos", "the title inside the file", "the track names", "the lyrics", "a twin of this song"];
const TRUST: [f32; 10] = [1.0, 1.0, 1.0, 0.95, 0.85, 0.7, 0.9, 0.5, 0.45, 0.8];
pub const KINDS: [&str; 6] = ["anime", "game", "film", "classical", "music", "artist"];
pub const OTHER: &str = "Not recognized";
const ENOUGH: f32 = 45.0;

#[derive(Clone, Copy, PartialEq, Debug)]
struct Fact { hash: u64, cat: u32, clue: u8, weight: u8, with: u32 }
pub struct Cat { pub name: String, pub kind: u8 }
pub struct Know {
    pub cats: Vec<Cat>,
    by_name: HashMap<u64, u32>,
    facts: Vec<Fact>,
    glued: Vec<(u64, u64)>,
    fuzzy: Vec<(String, u64)>, // well-known names, for typos
    words: HashMap<u64, u16>, // how often a word is in song titles
    pub extra: usize, // facts from the download
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hit { pub cat: String, pub kind: u8, pub score: f32, pub why: String }
#[derive(Clone, Debug, Default)]
pub struct Verdict { pub hits: Vec<Hit>, pub found: usize, pub online: bool }
impl Verdict { pub fn sure(&self) -> f32 { self.hits.first().map_or(0.0, |h| (h.score / 110.0).min(0.99)) } }

/// What a live search said
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Vote { pub cat: String, pub kind: u8, pub weight: f32, pub source: String }
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Learned {
    pub online: HashMap<String, (Vec<Vote>, u64)>, // cleaned name: votes, day
    pub fixed: HashMap<String, Vec<String>>, // song: categories chosen by hand
    pub taught: Vec<(String, String, f32)>, // words: category
}

pub fn hash(s: &str) -> u64 { let mut h = std::collections::hash_map::DefaultHasher::new(); s.hash(&mut h); h.finish() }
fn fold(c: char) -> &'static str {
    match c {
        'à'..='å' | 'ā' | 'ă' | 'ą' | 'ạ' | 'ả' => "a", 'æ' => "ae", 'ç' | 'ć' | 'č' => "c", 'ď' | 'đ' => "d", 'è'..='ë' | 'ē' | 'ę' | 'ě' | 'ə' => "e", 'ì'..='ï' | 'ī' | 'ı' => "i",
        'ł' => "l", 'ñ' | 'ń' | 'ň' => "n", 'ò'..='ö' | 'ø' | 'ō' | 'ő' => "o", 'œ' => "oe", 'ř' => "r", 'ß' => "ss", 'ś' | 'š' | 'ş' => "s", 'ť' | 'ţ' => "t", 'ù'..='ü' | 'ū' | 'ů' | 'ű' => "u", 'ý' | 'ÿ' => "y", 'ź' | 'ż' | 'ž' => "z", _ => "" }
}
fn asian(c: char) -> bool { matches!(c as u32, 0x3040..=0x30ff | 0x3400..=0x9fff | 0xac00..=0xd7af) && c != '・' }
/// Small letters without accents, split into words. Chinese and Japanese letters count as words.
pub fn tokens(s: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut w = String::new();
    for c in s.chars().flat_map(|c| c.to_lowercase()) {
        if asian(c) { if !w.is_empty() { out.push(std::mem::take(&mut w)); } out.push(c.to_string()); }
        else if !fold(c).is_empty() { w += fold(c); }
        else if c.is_alphanumeric() { w.push(c); }
        else if matches!(c, '\'' | '’' | '`' | '´' | '\u{300}'..='\u{36f}') {}
        else if !w.is_empty() { out.push(std::mem::take(&mut w)); }
    }
    if !w.is_empty() { out.push(w); }
    out
}
pub fn norm(s: &str) -> String { tokens(s).join(" ") }

/// Words that say nothing about the song
const NOISE: [&str; 62] = ["mid", "midi", "piano", "wip", "w", "i", "p", "easy", "hard", "medium", "expert", "full", "version", "ver", "v", "song", "cover", "tutorial", "sheet", "sheets", "music", "arr", "arranged", "arrangement", "by",
    "synthesia", "remastered", "final", "fixed", "new", "official", "audio", "video", "lyrics", "hd", "hq", "solo", "duet", "transcription", "transcribed", "musescore", "roblox", "virtual", "download", "free", "copy", "kopie", "edit", "short", "long", "extended",
    "simple", "advanced", "beginner", "intermediate", "impossible", "black", "drum", "drums", "s", "os", "track"];
fn noise(w: &str) -> bool { NOISE.contains(&w) || w.chars().all(|c| c.is_ascii_digit()) }
/// The name as you would type it into a search
pub fn plain(name: &str) -> String {
    let t = tokens(name);
    let k: Vec<&str> = t.iter().map(|s| s.as_str()).filter(|w| !noise(w)).collect();
    if k.is_empty() { t.join(" ") } else { k.join(" ") }
}
/// "Persona 5 (OST) - Last Surprise" in its parts: (place, words)
fn parts(name: &str) -> Vec<(usize, Vec<String>)> {
    let mut out = vec![];
    let (mut cur, mut deep) = (String::new(), 0);
    let mut seg: Vec<(usize, String)> = vec![];
    let chars: Vec<char> = name.chars().collect();
    let mut n = 0;
    for (i, c) in chars.iter().enumerate() {
        let gap = |k: usize| chars.get(k).is_none_or(|c| c.is_whitespace());
        let dash = matches!(c, '-' | '–' | '—' | '~' | '|' | '/' | ':' | '_' | '+') && ((gap(i + 1) && (i == 0 || gap(i - 1))) || matches!(c, '|' | '—' | '+') || (*c == ':' && gap(i + 1)));
        let open = matches!(c, '(' | '[' | '{' | '【' | '「' | '『');
        let shut = matches!(c, ')' | ']' | '}' | '】' | '」' | '』');
        if dash || open || shut {
            if !cur.trim().is_empty() { seg.push((if deep > 0 { 2 } else if n == 0 { 0 } else { 1 }, std::mem::take(&mut cur))); if deep == 0 { n += 1; } }
            cur.clear();
            if open { deep += 1; } if shut && deep > 0 { deep -= 1; }
        } else { cur.push(*c); }
    }
    if !cur.trim().is_empty() { seg.push((if deep > 0 { 2 } else if n == 0 { 0 } else { 1 }, cur)); }
    for (p, s) in seg { let t = tokens(&s); if !t.is_empty() { out.push((p, t)); } }
    out
}
/// The name of a series without "Season 2", "Part 5: ..." and the like
fn base(t: &str) -> String {
    let mut s = t.to_string();
    for cut in [" (", ":", " - ", "~", " Season", " Part ", " The Movie", " Original", " O.S.T", " OST", " Soundtrack", " ["] { if let Some(i) = s.find(cut) { if s[..i].trim().chars().count() >= 4 { s.truncate(i); } } }
    s.trim().trim_matches(|c| c == '"' || c == '-').trim().to_string()
}
fn far(a: &str, b: &str, max: usize) -> bool { // more than max letters different
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len().abs_diff(b.len()) > max { return true; }
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut last = row[0]; row[0] = i; let mut least = i;
        for j in 1..=b.len() { let v = (last + (a[i - 1] != b[j - 1]) as usize).min(row[j] + 1).min(row[j - 1] + 1); last = row[j]; row[j] = v; least = least.min(v); }
        if least > max { return true; }
    }
    row[b.len()] > max
}

impl Know {
    pub fn load(download: Option<&[u8]>) -> Know {
        let mut k = Know { cats: vec![], by_name: HashMap::new(), facts: Vec::with_capacity(600_000), glued: vec![], fuzzy: vec![], words: HashMap::new(), extra: 0 };
        let mut text = String::new();
        let _ = flate2::read::ZlibDecoder::new(&include_bytes!("../assets/known.bin")[..]).read_to_string(&mut text);
        let mut mode = "pack";
        let mut cat = 0;
        // Count the words first, common ones prove little
        if let Some(i) = text.find("!songs\n") { for l in text[i..].lines().skip(1) { for t in l.split('\t').skip(2) { for w in tokens(t) { *k.words.entry(hash(&w)).or_default() += 1; } } } }
        for l in text.lines() {
            if let Some(m) = l.strip_prefix('!').filter(|m| ["anime", "themes", "games", "albums", "pokemon", "songs"].contains(m)) { mode = m; continue; }
            let mut f = l.split('\t');
            match mode {
                "pack" => {
                    if let Some(h) = l.strip_prefix('@') { let (n, kind) = h.split_once('|').unwrap_or((h, "music")); cat = k.cat(n, KINDS.iter().position(|x| *x == kind).unwrap_or(4) as u8); k.add(n, cat, 0, 100, 0, true); continue; }
                    if l.len() < 3 || l.starts_with('#') { continue; }
                    let (clue, weight) = match &l[..1] { "n" => (0, 100), "w" => (1, 45), "c" => (3, 82), "g" => (4, 70), "s" => (2, 92), "t" => (2, 52), "a" => (5, 34), _ => continue };
                    for t in l[2..].split(';') { k.add(t.trim(), cat, clue, weight, 0, clue != 4 && clue != 5); }
                }
                "anime" | "games" => { let c = k.cat(f.next().unwrap_or(""), if mode == "anime" { 0 } else { 1 }); for t in f { match t.strip_prefix('?') { Some(t) => k.add(t, c, 0, 30, 0, false), None => k.add(t, c, 0, 88, 0, false) } } }
                "themes" => {
                    let c = k.cat(f.next().unwrap_or(""), 0);
                    let (t, who) = (f.next().unwrap_or(""), f.next().unwrap_or(""));
                    let (t, w) = t.strip_prefix('?').map_or((t, 76), |t| (t, 40));
                    let mut any = false;
                    for a in who.split('/').filter(|a| a.len() > 1) { any = true; k.add(t, c, 2, w, hash(&norm(a)) as u32 | 1, w > 70 && t.contains(' ')); }
                    if !any { k.add(t, c, 2, w, 0, w > 70 && t.contains(' ')); }
                }
                "albums" => { let c = k.cat(f.next().unwrap_or(""), 2); let t = f.next().unwrap_or(""); match t.strip_prefix('?') { Some(t) => k.add(t, c, 2, 32, 0, false), None => k.add(t, c, 2, 70, 0, false) } }
                "pokemon" => { let c = k.cat("Pokémon", 1); for t in l.split('\t') { k.add(t, c, 3, 60, 0, true); } }
                _ => {
                    let a = f.next().unwrap_or("");
                    let c = match f.next() { Some("classical") => k.cat(a, 5), _ => k.cat(a, 5) };
                    let who = hash(&norm(a)) as u32 | 1;
                    k.add(a, c, 5, if a.split(' ').count() > 1 { 62 } else { 44 }, 0, false);
                    for t in f { k.add(t, c, 2, 26, who, false); }
                }
            }
        }
        k.finish();
        if let Some(d) = download { let n = k.facts.len(); k.more(d); k.finish(); k.extra = k.facts.len().saturating_sub(n); k.main_series(); }
        k
    }
    fn finish(&mut self) {
        self.facts.sort_by_key(|f| (f.hash, f.cat, f.clue, f.with, std::cmp::Reverse(f.weight)));
        self.facts.dedup_by_key(|f| (f.hash, f.cat, f.clue, f.with));
        self.glued.sort(); self.glued.dedup();
        self.fuzzy.sort(); self.fuzzy.dedup();
    }
    /// Characters visit many games and films. They belong to the one with the most characters, usually their own.
    fn main_series(&mut self) {
        let mut size = vec![0u32; self.cats.len()];
        for f in &self.facts { if f.clue == 3 || f.clue == 4 { size[f.cat as usize] += if f.weight >= 60 { 20 } else { 1 }; } }
        let mut best: HashMap<u64, (u32, u32)> = HashMap::new();
        for f in self.facts.iter().filter(|f| f.clue == 3) { let e = best.entry(f.hash).or_insert((0, f.cat)); if size[f.cat as usize] > e.0 { *e = (size[f.cat as usize], f.cat); } }
        self.facts.retain(|f| f.clue != 3 || f.weight >= 60 || best[&f.hash].1 == f.cat);
    }
    pub fn len(&self) -> usize { self.facts.len() }
    fn cat(&mut self, name: &str, kind: u8) -> u32 {
        let h = hash(&norm(name)) ^ (kind == 5) as u64;
        if let Some(c) = self.by_name.get(&h) { return *c; }
        self.cats.push(Cat { name: name.trim().into(), kind });
        self.by_name.insert(h, self.cats.len() as u32 - 1);
        self.cats.len() as u32 - 1
    }
    fn add(&mut self, term: &str, cat: u32, clue: u8, weight: u8, with: u32, known: bool) {
        let t = norm(term);
        if t.chars().count() < 2 { return; }
        let h = hash(&t);
        self.facts.push(Fact { hash: h, cat, clue, weight, with });
        let g: String = t.split(' ').collect();
        if weight >= 60 && g.len() >= 7 { self.glued.push((hash(&g), h)); }
        if known && t.len() >= 7 { self.fuzzy.push((t, h)); }
    }
    fn of(&self, h: u64) -> &[Fact] { let a = self.facts.partition_point(|f| f.hash < h); let b = a + self.facts[a..].partition_point(|f| f.hash == h); &self.facts[a..b] }
    fn count(&self, w: &str) -> u16 { *self.words.get(&hash(w)).unwrap_or(&0) }
    fn common(&self, t: &str) -> bool {
        let w: Vec<&str> = t.split(' ').collect();
        if w.len() == 1 { return self.count(t) > 1 || t.len() < 5; }
        self.of(hash(t)).iter().any(|f| f.clue == 2 && f.with != 0) || w.len() < 4 && w.iter().all(|w| self.count(w) > 25)
    }
    /// The series that a longer title belongs to: "JoJo's Bizarre Adventure: Golden Wind" is JoJo
    pub fn home(&self, title: &str) -> Option<u32> {
        let w = tokens(title);
        for k in (1..=w.len().min(9)).rev() { for a in 0..=(w.len() - k).min(6) {
            let t = w[a..a + k].join(" ");
            if t.len() < if k == 1 && a > 0 { 7 } else { 4 } { continue; }
            if let Some(f) = self.of(hash(&t)).iter().filter(|f| f.clue == 0 && self.cats[f.cat as usize].kind != 5 && f.weight >= if a == 0 && k == w.len() { 30 } else if a == 0 { 88 } else { 100 }).max_by_key(|f| f.weight) { return Some(f.cat); }
        } }
        None
    }
    /// The download: lines of kind, name, work
    fn more(&mut self, d: &[u8]) {
        let mut text = String::new();
        if flate2::read::ZlibDecoder::new(d).read_to_string(&mut text).is_err() { return; }
        let mut homes: HashMap<String, u32> = HashMap::new();
        for l in text.lines() {
            let mut f = l.split('\t');
            let (Some(what), Some(name), Some(work)) = (f.next(), f.next(), f.next()) else { continue };
            let t = norm(name);
            if t.chars().count() < 4 || t.split(' ').count() > 9 { continue; }
            let (clue, kind) = match what { "ca" => (3u8, 0u8), "cg" => (3, 1), "cf" => (3, 2), "g" => (0, 1), "f" => (0, 2), "t" => (2, 2), "s" => (2, 5), _ => continue };
            let rare = !self.common(&t);
            if clue == 3 && !rare { continue; }
            let c = if kind == 5 { self.cat(work, 5) } else { let s = if work.is_empty() { name } else { work }; match homes.get(s) { Some(c) => *c, None => { let c = self.home(s).unwrap_or_else(|| self.cat(&base(s), kind)); homes.insert(s.into(), c); c } } };
            let two = t.contains(' ');
            let weight = match clue { 3 => if two { 58 } else { 47 }, 0 => if rare && (two || t.len() > 6) { 80 } else { 28 }, _ => if kind == 5 { 26 } else if rare { 60 } else { 34 } };
            let with = if kind == 5 { hash(&norm(work)) as u32 | 1 } else { 0 };
            let h = hash(&t);
            self.facts.push(Fact { hash: h, cat: c, clue, weight, with });
        }
        text.clear();
    }

    /// The 100 checks
    pub fn check(&self, name: &str, inside: &[(usize, String)], online: &[Vote], learned: &Learned, twin: &[Hit]) -> Verdict {
        let mut segs = parts(name);
        segs.push((3, tokens(name)));
        for (p, t) in inside { segs.push((*p, tokens(t))); }
        // Every group of words in the name, to see if a singer stands next to a title
        let whole = tokens(name);
        let mut said = std::collections::HashSet::new();
        for a in 0..whole.len() { for b in a + 1..=whole.len().min(a + 5) { said.insert(hash(&whole[a..b].join(" ")) as u32 | 1); } }
        const THEME: [&str; 24] = ["theme", "themes", "vs", "versus", "battle", "ost", "boss", "phase", "fight", "opening", "ending", "op", "ed", "requiem", "soundtrack", "character", "leitmotif", "motif", "final", "form", "sans", "arc", "tribute", "song"];
        let themed = whole.iter().any(|w| THEME.contains(&w.as_str())) || name.contains("'s ") || name.contains("’s ");
        let mut best: HashMap<(u32, u8), (f32, String)> = HashMap::new();
        let mut put = |cat: u32, clue: u8, score: f32, why: String| { let e = best.entry((cat, clue)).or_insert((0.0, String::new())); if score > e.0 { *e = (score, why); } };
        // The singer must stand next to the title, not inside it
        let beside = |t: &[String], who: u32| {
            let at = whole.windows(t.len()).position(|x| x == t).map_or((0, 0), |i| (i, i + t.len()));
            (0..whole.len()).any(|a| (a + 1..=whole.len().min(a + 5)).any(|b| (b <= at.0 || a >= at.1) && hash(&whole[a..b].join(" ")) as u32 | 1 == who))
        };
        let mut found = std::collections::HashSet::new();
        let mut longer: Vec<(u32, String)> = vec![];
        for (place, w) in &segs {
            let meat: Vec<&String> = w.iter().filter(|x| !noise(x)).collect();
            for a in 0..w.len() { for b in a + 1..=w.len().min(a + 10) {
                let t = w[a..b].join(" ");
                let exact = b - a == w.len() || w[a..b].iter().filter(|x| !noise(x)).count() == meat.len() && b - a >= meat.len();
                let n = b - a;
                let mut look = |h: u64, place: usize| for f in self.of(h) {
                    let c = &self.cats[f.cat as usize];
                    let letters = t.chars().count();
                    let with = f.with != 0 && said.contains(&f.with) && beside(&w[a..b], f.with);
                    let mut s = f.weight as f32 * TRUST[place];
                    let mut clue = f.clue;
                    match f.clue {
                        0 => if n == 1 && f.weight < 40 { if exact && place < 3 { s = 32.0 } else { continue } } else if f.weight < 40 { if exact && place < 4 { s = 40.0 } else { s = 22.0 } } else if n == 1 && place == 8 { continue } else if n == 1 && f.weight < 100 && !(exact && meat.len() == whole.iter().filter(|x| !noise(x)).count()) { s *= if letters > 6 { 0.62 } else { 0.4 }; },
                        2 => {
                            if place == 8 || (place == 7 && !(n > 2)) { continue; }
                            if with { s = if c.kind == 5 { 88.0 } else { 98.0 }; clue = 6; }
                            else if c.kind == 5 { if !exact || place > 6 { continue; } s = if n > 2 { 47.0 } else if n == 2 && !w[a..b].iter().all(|w| self.count(w) > 25) && self.of(h).iter().filter(|x| x.clue == 2 && x.with != 0).count() < 4 { 46.0 } else { 20.0 }; }
                            else if n == 1 { if exact { s *= 0.8; } else if f.weight > 80 && letters > 6 { s *= 0.6; } else { continue; } }
                            else if !exact { s *= if n == 2 && w.len() > 6 { 0.6 } else { 0.88 }; }
                        }
                        3 => if n == 1 && place >= 7 { s *= 0.6 },
                        4 => if themed && place < 7 && (n > 1 || w.get(b).is_none_or(|x| noise(x) || THEME.contains(&x.as_str()) || self.count(x) > 2 || !self.of(hash(x)).is_empty())) { if letters < 3 { continue; } } else if exact && place < 4 && letters > 4 && self.count(&t) < 2 { s = 58.0; } else { s = 24.0 * TRUST[place]; },
                        5 => if c.kind == 5 { if n == 1 && (letters < 5 || !(exact || place == 3 && w.len() < 5)) { continue; } if !exact { s *= 0.8; } if n == 1 && self.count(&t) > 2 { s *= 0.6; } if place > 6 { continue; } } else if place > 7 { continue; },
                        _ => {}
                    }
                    if n > 1 && s > 50.0 && matches!(clue, 0 | 2 | 3 | 6) && c.kind != 5 { longer.push((f.cat, format!(" {t} "))); }
                    if s > 12.0 { found.insert((clue, place)); put(f.cat, clue, s, format!("{} \"{}\" in {}", CLUES[clue as usize], t, PLACES[place])); }
                };
                look(hash(&t), *place);
                if *place < 7 && n < 4 { let g = w[a..b].concat(); if g.len() >= 7 { let h = hash(&g); let i = self.glued.partition_point(|x| x.0 < h); for x in self.glued[i..].iter().take_while(|x| x.0 == h) { if x.1 != hash(&t) { look(x.1, 4); } } } }
                if *place < 3 && exact && t.len() >= 7 && self.of(hash(&t)).is_empty() {
                    let max = if t.len() > 11 { 2 } else { 1 };
                    for (f, h) in &self.fuzzy { if f.as_bytes()[0] == t.as_bytes()[0] && !far(f, &t, max) { look(*h, 5); } }
                }
            } }
        }
        drop(put);
        // "Lucy" says nothing if it's really "Lucy Heartfilia"
        best.retain(|(c, _), (_, why)| { let w = why.split('"').nth(1).unwrap_or("").to_string(); !longer.iter().any(|l| l.0 != *c && l.1.len() > w.len() + 2 && l.1.contains(&format!(" {w} "))) || longer.iter().any(|l| l.0 == *c) });
        // Names to numbers for what comes from outside
        let mut score: HashMap<(String, bool), (u8, f32, String, f32)> = HashMap::new(); // kind, sum, best reason, its score
        for ((c, clue), (s, why)) in &best {
            let c = &self.cats[*c as usize];
            let e = score.entry((c.name.clone(), c.kind == 5)).or_insert((c.kind, 0.0, String::new(), 0.0));
            e.1 += if *clue == 5 || *clue == 4 { s * 0.8 } else { *s };
            if *s > e.3 { e.2 = why.clone(); e.3 = *s; }
        }
        let mut votes: HashMap<&str, usize> = HashMap::new();
        for v in online { *votes.entry(&v.cat).or_default() += 1; }
        for v in online {
            found.insert((8, 3));
            let e = score.entry((v.cat.clone(), v.kind == 5)).or_insert((v.kind, 0.0, String::new(), 0.0));
            e.1 += v.weight / votes[v.cat.as_str()] as f32 + if votes[v.cat.as_str()] > 1 { 14.0 } else { 0.0 };
            if v.weight > e.3 { e.2 = format!("found on {}", v.source); e.3 = v.weight; }
        }
        for h in twin { found.insert((9, 9)); let e = score.entry((h.cat.clone(), h.kind == 5)).or_insert((h.kind, 0.0, String::new(), 0.0)); e.1 += h.score * 0.8; if e.3 == 0.0 { e.2 = "same music as another song".into(); e.3 = 1.0; } }
        let has = format!(" {} ", whole.join(" "));
        for (t, c, w) in &learned.taught { if has.contains(&format!(" {t} ")) { found.insert((9, 3)); let kind = self.kind(c); let e = score.entry((c.clone(), kind == 5)).or_insert((kind, 0.0, String::new(), 0.0)); e.1 += w; if *w > e.3 { e.2 = format!("learned from you: \"{t}\""); e.3 = *w; } } }
        // Hint words only help what is already likely
        let hint = |k: u8| whole.iter().any(|w| match k { 0 => ["op", "ed", "opening", "ending", "anime"].contains(&w.as_str()), 1 => ["ost", "boss", "game", "phase"].contains(&w.as_str()), 2 => ["ost", "movie", "film", "soundtrack"].contains(&w.as_str()), 3 => ["op", "nocturne", "etude", "sonata", "minor", "major", "no"].contains(&w.as_str()), _ => false });
        for e in score.values_mut() { if e.1 > 30.0 && hint(e.0) { e.1 += 12.0; found.insert((7, 3)); } }
        let mut hits: Vec<Hit> = score.into_iter().filter(|(_, e)| e.1 >= ENOUGH).map(|((cat, _), e)| Hit { cat, kind: e.0, score: e.1, why: e.2 }).collect();
        hits.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.cat.cmp(&b.cat)));
        // A mashup may belong to two series, a guess may not
        let top = hits.iter().filter(|h| h.kind != 5).map(|h| h.score).fold(0.0, f32::max);
        let most = hits.first().map_or(0.0, |h| h.score);
        hits.retain(|h| if h.kind == 5 { h.score >= most * 0.6 && h.score >= 55.0 || top == 0.0 && h.score == most } else { h.score >= top * 0.62 && h.score >= most * 0.62 });
        let mut n = [0; 2];
        hits.retain(|h| { let k = (h.kind == 5) as usize; n[k] += 1; n[k] <= [3, 1][k] });
        hits.sort_by_key(|h| h.kind == 5);
        if let Some(f) = learned.fixed.get(name) { hits = f.iter().map(|c| Hit { cat: c.clone(), kind: self.kind(c), score: 200.0, why: "chosen by you".into() }).collect(); }
        Verdict { hits, found: found.len(), online: !online.is_empty() }
    }
    fn kind(&self, c: &str) -> u8 { let h = hash(&norm(c)); self.by_name.get(&h).or_else(|| self.by_name.get(&(h ^ 1))).map_or(4, |c| self.cats[*c as usize].kind) }
    /// Remembers what the user says about a song, so similar ones follow
    pub fn teach(&self, learned: &mut Learned, name: &str, cats: Vec<String>) {
        learned.taught.retain(|t| !cats.is_empty() || !norm(name).contains(&t.0));
        if let [c] = &cats[..] {
            for (p, w) in parts(name) {
                let meat: Vec<&str> = w.iter().map(|s| s.as_str()).filter(|x| !noise(x)).collect();
                if p < 3 && !meat.is_empty() && meat.len() < 8 { let t = meat.join(" "); if t.chars().count() > 3 { learned.taught.push((t, c.clone(), if meat.len() > 1 { 90.0 } else { 60.0 })); } }
                for x in meat { if x.chars().count() > 4 && self.count(x) < 2 { learned.taught.push((x.into(), c.clone(), 48.0)); } }
            }
            learned.taught.sort_by(|a, b| a.0.cmp(&b.0).then(b.2.total_cmp(&a.2)));
            learned.taught.dedup_by(|a, b| a.0 == b.0);
        }
        learned.fixed.insert(name.into(), cats);
    }
}

// ---------------------------------------------------------------- live search

pub type Net<'a> = &'a dyn Fn(&str, &str, Option<&str>) -> Result<String, String>;
pub fn code(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }

fn vote(k: &Know, out: &mut Vec<Vote>, title: &str, kind: u8, weight: f32, source: &str) {
    let (cat, kind) = match (kind, k.home(title)) { (5, _) => (title.trim().to_string(), 5), (_, Some(c)) => (k.cats[c as usize].name.clone(), k.cats[c as usize].kind), _ => (base(title), kind) };
    if cat.chars().count() < 2 || cat.chars().count() > 60 { return; }
    if let Some(v) = out.iter_mut().find(|v| v.cat == cat && v.source == source) { v.weight = v.weight.max(weight); } else { out.push(Vote { cat, kind, weight, source: source.into() }); }
}
/// Searches the internet for a song. The second value says whether everybody answered.
pub fn search(k: &Know, name: &str, net: Net) -> Result<(Vec<Vote>, bool), String> {
    let q = plain(name);
    if q.chars().count() < 3 { return Ok((vec![], true)); }
    let segs: Vec<String> = parts(name).into_iter().map(|p| p.1.iter().filter(|w| !noise(w)).cloned().collect::<Vec<_>>().join(" ")).filter(|s| s.chars().count() > 2).collect();
    let has = format!(" {q} ");
    // A result counts if it's really about this name
    let same = |t: &str| { let t = norm(base(t).as_str()); let n = t.split(' ').count(); t.chars().count() > 2 && (segs.contains(&t) || q == t || n > 1 && has.contains(&format!(" {t} "))) };
    let inside = |t: &str| { let t = norm(t); t.chars().count() > 2 && has.contains(&format!(" {t} ")) };
    let (mut out, mut reached, mut err) = (vec![], false, String::new());
    let mut json = |host: &str, path: String| -> Option<serde_json::Value> { match net(host, &path, None) { Ok(t) => { reached = true; serde_json::from_str(&t).ok() } Err(e) => { err = e; None } } };
    let clear = |o: &[Vote]| o.iter().any(|v| v.kind != 5 && v.weight >= 57.0);

    // Apple Music knows on which soundtrack a song is
    if let Some(v) = json("itunes.apple.com", format!("/search?term={}&entity=song&limit=12", code(&q))) {
        let mut albums: HashMap<String, usize> = HashMap::new();
        for r in v["results"].as_array().into_iter().flatten() {
            let s = |k: &str| r[k].as_str().unwrap_or("");
            let (t, artist, album, genre) = (s("trackName"), s("artistName"), s("collectionName"), s("primaryGenreName"));
            if !same(t) { continue; }
            let who = inside(artist);
            let low = album.to_lowercase();
            let score = ["soundtrack", "o.s.t", " ost", "original score", "original game", "music from"].iter().any(|x| low.contains(x)) && !["best of", "greatest", "collection", "piano", "covers", "peaceful", "lofi", "hits", "vol."].iter().any(|x| low.contains(x)) && norm(&base(album)) != norm(&base(t));
            let kind = match genre { "Anime" => 0, "Video Game" => 1, _ => 2 };
            let single = norm(&base(album.trim_end_matches(" - Single").trim_end_matches(" - EP"))) == norm(&base(t));
            if let Some(c) = k.home(album).filter(|_| !single) { let n = k.cats[c as usize].name.clone(); *albums.entry(n.clone()).or_insert(0) += 1; let own = tokens(&n).first() == tokens(album).first(); vote(k, &mut out, &n, kind, if who { 85.0 } else if own || albums[&n] > 1 { 58.0 } else { 46.0 }, "Apple Music"); }
            else if score && album.len() > 3 { vote(k, &mut out, album, kind, if who { 70.0 } else { 50.0 }, "Apple Music"); }
            if who { vote(k, &mut out, artist, 5, 66.0, "Apple Music"); }
        }
    }
    // Wikidata knows characters and what things are part of
    let mut seen = std::collections::HashSet::new();
    if !clear(&out) { for s in segs.iter().chain([&q]).filter(|s| seen.insert((*s).clone())).take(3) {
        let short = s.split(' ').filter(|w| !["theme", "themes", "opening", "ending", "ost", "op", "ed", "vs"].contains(w)).collect::<Vec<_>>().join(" ");
        if short.chars().count() < 3 { continue; }
        let Some(v) = json("www.wikidata.org", format!("/w/api.php?action=wbsearchentities&format=json&language=en&uselang=en&limit=5&search={}", code(&short))) else { continue };
        let ids: Vec<&str> = v["search"].as_array().into_iter().flatten().filter(|r| { let l = norm(r["label"].as_str().unwrap_or("")); let m = norm(r["match"]["text"].as_str().unwrap_or("")); l == short || m == short }).filter_map(|r| r["id"].as_str()).collect();
        if ids.is_empty() { continue; }
        let Some(v) = json("www.wikidata.org", format!("/w/api.php?action=wbgetentities&format=json&props=claims&ids={}", ids.join("%7C"))) else { continue };
        let mut want: Vec<(String, u8, f32)> = vec![];
        for (i, id) in ids.iter().enumerate() {
            let c = &v["entities"][*id]["claims"];
            for (p, kind, w) in [("P1441", 2u8, 62.0f32), ("P8345", 2, 62.0), ("P179", 2, 58.0), ("P361", 2, 46.0), ("P175", 5, 48.0), ("P86", 5, 46.0)] {
                for x in c[p].as_array().into_iter().flatten().take(3) { if let Some(t) = x["mainsnak"]["datavalue"]["value"]["id"].as_str() { want.push((t.into(), kind, w - i as f32 * 5.0)); } }
            }
        }
        want.truncate(20);
        if want.is_empty() { continue; }
        let mut u: Vec<&str> = want.iter().map(|w| w.0.as_str()).collect(); u.sort(); u.dedup();
        let Some(v) = json("www.wikidata.org", format!("/w/api.php?action=wbgetentities&format=json&props=labels%7Cdescriptions&languages=en%7Cmul&ids={}", u.join("%7C"))) else { continue };
        for (id, kind, w) in &want {
            let e = &v["entities"][id];
            let Some(l) = e["labels"]["en"]["value"].as_str().or(e["labels"]["mul"]["value"].as_str()) else { continue };
            if *kind == 5 { if inside(l) { vote(k, &mut out, l, 5, *w, "Wikidata"); } continue; }
            // Only things with music in them: a car maker is also "part of" a stock index
            let what = e["descriptions"]["en"]["value"].as_str().unwrap_or("").to_lowercase();
            let kind = if ["anime", "manga", "light novel"].iter().any(|x| what.contains(x)) { 0 } else if what.contains("game") { 1 } else if ["film", "movie", "series", "franchise", "musical", "comic", "novel", "television", "fictional", "opera", "cartoon", "book"].iter().any(|x| what.contains(x)) { 2 } else { continue };
            vote(k, &mut out, l, kind, *w, "Wikidata");
        }
        if clear(&out) { break; }
    } }
    // Wikipedia: read the first sentences of the best pages
    if clear(&out) {} else if let Some(v) = json("en.wikipedia.org", format!("/w/api.php?action=query&format=json&generator=search&gsrlimit=4&prop=extracts&exintro=1&explaintext=1&exlimit=4&exchars=900&gsrsearch={}", code(&q))) {
        for p in v["query"]["pages"].as_object().into_iter().flat_map(|o| o.values()) {
            let (title, text) = (p["title"].as_str().unwrap_or(""), p["extract"].as_str().unwrap_or(""));
            let place = p["index"].as_u64().unwrap_or(9);
            let bare = title.split(" (").next().unwrap_or(title);
            let low = norm(text);
            let about = same(bare) || segs.iter().any(|s| s.contains(' ') && low.contains(s.as_str()));
            if !about { continue; }
            if let Some((kind, w)) = said_in(text) { vote(k, &mut out, &w, kind, 60.0 - place as f32 * 3.0, "Wikipedia"); }
            else if let Some(c) = k.home(title).filter(|_| place < 3) { let n = k.cats[c as usize].name.clone(); vote(k, &mut out, &n, 2, 48.0, "Wikipedia"); }
        }
    }
    // MusicBrainz, if the others are not sure
    if !clear(&out) {
        if let Some(v) = json("musicbrainz.org", format!("/ws/2/recording?fmt=json&limit=8&query={}", code(&q))) {
            for r in v["recordings"].as_array().into_iter().flatten() {
                if !same(r["title"].as_str().unwrap_or("")) || r["score"].as_u64().unwrap_or(0) < 70 { continue; }
                let artist = r["artist-credit"][0]["name"].as_str().unwrap_or("");
                let who = inside(artist);
                for a in r["releases"].as_array().into_iter().flatten().take(4) {
                    let album = a["title"].as_str().unwrap_or("");
                    let ost = a["release-group"]["secondary-types"].as_array().is_some_and(|t| t.iter().any(|x| x == "Soundtrack"));
                    if let Some(c) = k.home(album) { let n = k.cats[c as usize].name.clone(); vote(k, &mut out, &n, 2, if who { 74.0 } else { 50.0 }, "MusicBrainz"); } else if ost { vote(k, &mut out, album, 2, if who { 66.0 } else { 46.0 }, "MusicBrainz"); }
                }
                if who { vote(k, &mut out, artist, 5, 62.0, "MusicBrainz"); }
            }
        }
    }
    if !reached { return Err(err); }
    out.sort_by(|a, b| b.weight.total_cmp(&a.weight));
    out.truncate(8);
    let sure = err.is_empty() || clear(&out);
    Ok((out, sure))
}
/// "is the opening theme of the anime X." gives (anime, X)
fn said_in(text: &str) -> Option<(u8, String)> {
    let first: String = text.chars().take(700).collect();
    let low = first.to_lowercase();
    if low.len() != first.len() { return None; }
    if low.contains("may refer to") { return None; }
    let mut best: Option<(usize, u8, String)> = None;
    for (mark, kind) in [("anime series ", 0u8), ("anime television series ", 0), ("anime adaptation of ", 0), ("anime ", 0), ("manga series ", 0), ("manga ", 0), ("light novel series ", 0), ("video game series ", 1), ("video games ", 1), ("video game ", 1), ("game series ", 1), ("role-playing game ", 1), ("film series ", 2), ("animated film ", 2), ("film ", 2), ("movie ", 2), ("television series ", 2), ("tv series ", 2), ("web series ", 2), ("franchise ", 2), ("musical ", 2)] {
        let mut from = 0;
        while let Some(i) = low[from..].find(mark) {
            let at = from + i + mark.len();
            from = at;
            // "the anime X", not "an anime by X"
            let before: String = low[..at - mark.len()].chars().rev().take(48).collect::<Vec<_>>().into_iter().rev().collect();
            let person = low.chars().take(260).collect::<String>().contains("character");
            if ![" of ", " for ", " from ", "theme", "soundtrack"].iter().any(|w| before.contains(w)) && !(person && before.contains(" in ")) { continue; }
            let rest = &first[at..];
            let name: String = rest.trim_start_matches(['"', '“']).split(['.', ',', ';', '(', '\n', '"', '”']).next().unwrap_or("").split_whitespace().scan(true, |go, w| { let small = ["of", "the", "and", "no", "to", "in", "a", "x", "&", "vs", "for", "on", "de", "ni", "wa", "ga"].contains(&w); let up = w.chars().next().is_some_and(|c| c.is_uppercase() || c.is_ascii_digit()); if !*go || !(up || small) { *go = false; None } else { Some(w) } }).collect::<Vec<_>>().join(" ");
            let name = name.trim_end_matches(" and").trim_end_matches(" in").trim_end_matches(" by").trim().to_string();
            if name.chars().next().is_some_and(|c| c.is_uppercase() || c.is_ascii_digit()) && name.len() > 2 && best.as_ref().is_none_or(|b| at < b.0) { best = Some((at, kind, name)); }
        }
    }
    best.map(|b| (b.1, b.2))
}

// ---------------------------------------------------------------- the big download

fn ask(kind: &str, class: &str, link: &str, more: &str) -> (String, String) {
    (kind.into(), format!("SELECT ?cLabel ?wLabel WHERE {{ {{ SELECT DISTINCT ?c ?w WHERE {{ ?c wdt:P31 wd:{class}; {link} {more} }} LIMIT 70000 }} SERVICE wikibase:label {{ bd:serviceParam wikibase:language \"en,mul\". }} }}"))
}
/// What to download from Wikidata, in pieces that it can answer
pub fn questions() -> Vec<(String, String)> {
    let mut q = vec![];
    for (k, c) in [("ca", "Q80447738"), ("ca", "Q87576284"), ("cg", "Q1569167"), ("cf", "Q15773317"), ("cf", "Q15773347"), ("cf", "Q15632617"), ("cf", "Q1114461"), ("cf", "Q15711870")] { q.push(ask(k, c, "wdt:P1441 ?w.", "")); }
    q.push(ask("g", "Q7889", "wdt:P179 ?w.", "")); // games and their series
    for (lo, hi) in [(3, 5), (5, 9), (9, 999)] { q.push(ask("g", "Q7889", "wikibase:sitelinks ?s.", &format!("BIND(?c AS ?w) FILTER(?s >= {lo} && ?s < {hi})"))); }
    for (lo, hi) in [(18, 25), (25, 40), (40, 999)] { q.push(ask("f", "Q11424", "wikibase:sitelinks ?s.", &format!("BIND(?c AS ?w) FILTER(?s >= {lo} && ?s < {hi})"))); }
    q.push(ask("f", "Q5398426", "wikibase:sitelinks ?s.", "BIND(?c AS ?w) FILTER(?s >= 9)"));
    for link in ["?w wdt:P942 ?c.", "?w wdt:P406 ?c.", "?c wdt:P8345 ?w."] { q.push((if link.contains("8345") { "f" } else { "t" }.into(), format!("SELECT ?cLabel ?wLabel WHERE {{ {{ SELECT DISTINCT ?c ?w WHERE {{ {link} }} LIMIT 60000 }} SERVICE wikibase:label {{ bd:serviceParam wikibase:language \"en,mul\". }} }}"))); }
    for c in ["Q134556", "Q7366", "Q105543609"] { for (lo, hi) in [(2, 3), (3, 5), (5, 999)] { q.push(ask("s", c, "wdt:P175 ?w; wikibase:sitelinks ?s.", &format!("FILTER(?s >= {lo} && ?s < {hi})"))); } }
    q
}
/// Turns an answer into lines of the download
pub fn rows(kind: &str, tsv: &str, out: &mut String) -> usize {
    let mut n = 0;
    let name = |s: &str| s.strip_suffix("@en").or(s.strip_suffix("@mul")).and_then(|s| s.strip_prefix('"')).and_then(|s| s.strip_suffix('"')).map(|s| s.replace("\\\"", "\"").replace("\\t", " ").replace('\n', " "));
    for l in tsv.lines().skip(1) {
        let mut f = l.trim_end().split('\t');
        if let (Some(a), Some(b)) = (f.next().and_then(name), f.next().and_then(name)) { out.push_str(kind); out.push('\t'); out.push_str(&a); out.push('\t'); out.push_str(&b); out.push('\n'); n += 1; }
    }
    n
}
pub fn squeeze(text: &str) -> Vec<u8> { use std::io::Write; let mut e = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::best()); let _ = e.write_all(text.as_bytes()); e.finish().unwrap_or_default() }

/// Like fetch, but never in a hurry. If a service asks for a break, it gets one.
pub fn fetch_gently(host: &str, path: &str, body: Option<&str>) -> Result<String, String> {
    use std::{sync::Mutex, time::{Duration, Instant}};
    static NEXT: Mutex<Option<HashMap<String, Instant>>> = Mutex::new(None);
    let gap = match host { "itunes.apple.com" => 3100, "query.wikidata.org" => 1500, _ => 1600 };
    let at = { *NEXT.lock().unwrap().get_or_insert_default().get(host).unwrap_or(&Instant::now()) };
    let wait = at.saturating_duration_since(Instant::now());
    if wait > Duration::from_secs(8) { return Err("taking a break".into()); }
    std::thread::sleep(wait);
    let r = fetch(host, path, body);
    let pause = if r.as_ref().is_err_and(|e| e.ends_with("429") || e.ends_with("503") || e.ends_with("403")) { 75_000 } else { gap };
    NEXT.lock().unwrap().get_or_insert_default().insert(host.into(), Instant::now() + Duration::from_millis(pause));
    r
}

/// Fetches a page. Windows does the work, so its proxy and certificates are used.
#[cfg(windows)]
pub fn fetch(host: &str, path: &str, body: Option<&str>) -> Result<String, String> {
    use windows_sys::Win32::Networking::WinHttp::*;
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    struct Handle(*mut core::ffi::c_void);
    impl Drop for Handle { fn drop(&mut self) { if !self.0.is_null() { unsafe { WinHttpCloseHandle(self.0); } } } }
    let fail = || format!("no connection ({})", std::io::Error::last_os_error().raw_os_error().unwrap_or(0));
    unsafe {
        let s = Handle(WinHttpOpen(wide("MusicPlayerSorter/3.2 (personal hobby project)").as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, std::ptr::null(), std::ptr::null(), 0));
        if s.0.is_null() { return Err(fail()); }
        WinHttpSetTimeouts(s.0, 8000, 8000, 15000, 75000);
        let all: u32 = 3;
        WinHttpSetOption(s.0, WINHTTP_OPTION_DECOMPRESSION, &all as *const u32 as _, 4);
        let c = Handle(WinHttpConnect(s.0, wide(host).as_ptr(), 443, 0));
        if c.0.is_null() { return Err(fail()); }
        let r = Handle(WinHttpOpenRequest(c.0, wide(if body.is_some() { "POST" } else { "GET" }).as_ptr(), wide(path).as_ptr(), std::ptr::null(), std::ptr::null(), std::ptr::null(), WINHTTP_FLAG_SECURE));
        if r.0.is_null() { return Err(fail()); }
        let head = wide(if body.is_some() { "Content-Type: application/x-www-form-urlencoded\r\nAccept: text/tab-separated-values" } else { "Accept: application/json" });
        let b = body.unwrap_or("").as_bytes();
        if WinHttpSendRequest(r.0, head.as_ptr(), u32::MAX, if b.is_empty() { std::ptr::null() } else { b.as_ptr() as _ }, b.len() as u32, b.len() as u32, 0) == 0 || WinHttpReceiveResponse(r.0, std::ptr::null_mut()) == 0 { return Err(fail()); }
        let (mut code, mut size) = (0u32, 4u32);
        WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, std::ptr::null(), &mut code as *mut u32 as _, &mut size, std::ptr::null_mut());
        let mut out = vec![];
        let mut buf = vec![0u8; 65536];
        loop {
            let mut n = 0;
            if WinHttpReadData(r.0, buf.as_mut_ptr() as _, buf.len() as u32, &mut n) == 0 { return Err(fail()); }
            if n == 0 || out.len() > 60_000_000 { break; }
            out.extend_from_slice(&buf[..n as usize]);
        }
        if code != 200 { return Err(format!("{host} answered {code}")); }
        Ok(String::from_utf8_lossy(&out).into_owned())
    }
}
#[cfg(not(windows))]
pub fn fetch(_: &str, _: &str, _: Option<&str>) -> Result<String, String> { Err("only on Windows".into()) }
