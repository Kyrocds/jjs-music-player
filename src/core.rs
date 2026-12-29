//! The app without its window: songs, playlists, settings, and what every button does.
use crate::{fx, more, smart, human::{self, Human}, practice::Practice, arrange::{self, Action, Arranged, Event}, export, input::{Hotkey, NoteKey, NOTES}, library::*, load, model::*, output::{front, Front, Output}, player::Player, shape::{self, Sound}};
use serde::{Deserialize, Serialize};
use std::{collections::{HashMap, HashSet}, path::{Path, PathBuf}, sync::{mpsc::{channel, Receiver}, Arc, Mutex}, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Mode { Drums, Piano, Hybrid }

pub const ACTIONS: [&str; 20] = ["Play / pause", "Stop", "Previous song", "Next song", "Let go of all keys", "Slower", "Faster",
    "Favorite", "Switch instrument", "Record", "Mini player", "Listen on PC",
    "Random song", "Loop from here", "Loop to here", "Play whole song", "Humanoid mode", "Start in sync", "Set a mark", "Next mark"];

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Settings {
    pub mode: Mode, pub repeat: bool, pub autoplay: bool, pub shuffle: bool,
    pub hold_ms: u32, pub shift_ms: u32, pub swap_yz: bool, pub on_top: bool, pub color: usize, pub import: bool,
    pub human: Human,
    pub countdown: u32, pub gap: u32, pub squeeze: bool, pub trainer: bool, pub ask_first: bool, // wait for Play before each song
    pub volume: u8, pub program: u8, pub low: u8, pub high: u8,
    pub smart_online: bool, pub skin: usize, pub glass: u32, pub effects: bool, pub deep: bool, // looks
    pub sort: (u8, bool), pub games: Vec<Game>, pub secret: String,
    pub opts: std::collections::BTreeMap<String, f32>, // only what differs from more::OPTS
    pub hot: Vec<Option<Hotkey>>, // one for each of ACTIONS
    pub drum_keys: [char; 8],
    // Only read from older versions
    #[serde(skip_serializing)] pub keys: Vec<Hotkey>,
    #[serde(skip_serializing)] pub favorites: Vec<String>,
    #[serde(skip_serializing)] pub playlists: Vec<OldList>,
}
/// Everything that differs from game to game
#[derive(Serialize, Deserialize, Clone)]
pub struct Game { pub name: String, pub drum_keys: [char; 8], pub low: u8, pub high: u8, pub hold_ms: u32, pub shift_ms: u32, pub swap_yz: bool }
#[derive(Deserialize, Clone)]
pub struct OldList { name: String, #[serde(default)] songs: Vec<String> }

impl Default for Settings {
    fn default() -> Self {
        Settings { mode: Mode::Piano, repeat: false, autoplay: false, shuffle: false, hold_ms: 40, shift_ms: 4,
            swap_yz: false, on_top: false, color: 0, import: true, hot: vec![], human: Human::default(), countdown: 0, gap: 0, squeeze: false, trainer: false, ask_first: false,
            volume: 100, program: 0, low: arrange::LOW, high: arrange::HIGH, smart_online: true, skin: 0, glass: 60, effects: false, deep: false, sort: (1, false), games: vec![], secret: String::new(), opts: Default::default(),
            drum_keys: ['c', 'a', 'j', 'h', 'k', 'w', 's', 'd'], keys: vec![], favorites: vec![], playlists: vec![] }
    }
}

impl Settings {
    pub fn opt(&self, id: &str) -> f32 { self.opts.get(id).copied().unwrap_or_else(|| more::base(id)) }
    pub fn on(&self, id: &str) -> bool { self.opt(id) >= 0.5 }
    pub fn set(&mut self, id: &str, v: f32) { if v == more::base(id) { self.opts.remove(id); } else { self.opts.insert(id.into(), v); } }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum View { All, Favorites, Queue, Recent, Most, Fast, Short, Doubles, Best, Never, Odd, Smart(usize), List(usize) }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Capture { Action(usize), List(usize) }
/// What is being played right now
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Job { Song, Edit, Beat, Loop }
pub const COLUMNS: [&str; 7] = ["", "Name", "Length", "Notes", "Stars", "Plays", "Type"];

#[derive(Clone)]
pub struct Entry { pub path: PathBuf, pub id: String, pub name: String, pub kind: String }

pub struct Toast { pub text: String, pub undo: bool, pub at: Instant }
struct Undo { moves: Vec<(PathBuf, PathBuf)>, library: Library }

#[derive(Default)]
pub struct Recording { pub drums: bool, pub start: Option<Instant>, pub events: Vec<Event>, open: HashMap<u8, usize>, target: Option<isize> }

pub struct Looper { pub bpm: u32, pub bars: usize, pub layers: Vec<(Vec<Event>, bool)>, pub armed: bool, pub taking: bool, take: Vec<Event>, open: HashMap<u8, usize>, lap: u32, pub snap: bool, pub click: bool }
impl Looper { pub fn length(&self) -> f64 { self.bars as f64 * 240.0 / self.bpm as f64 } }

pub struct Beat { pub bpm: u32, pub swing: u32, pub grid: Vec<[bool; 8]>, pub undo: Vec<Vec<[bool; 8]>> }
impl Beat {
    pub fn length(&self) -> f64 { self.grid.len() as f64 * 15.0 / self.bpm as f64 }
    pub fn events(&self, keys: &[u8; 8], repeats: usize) -> Vec<Event> {
        let step = 15.0 / self.bpm as f64;
        (0..self.grid.len() * repeats).flat_map(|i| {
            let t = i as f64 * step + if i % 2 == 1 { step * self.swing as f64 / 100.0 } else { 0.0 };
            let row = self.grid[i % self.grid.len()];
            (0..8).filter(move |d| row[*d]).map(move |d| Event { start: t, end: t, key: keys[d], shift: false, sound: DRUM_SOUND[d], vel: 110 })
        }).collect()
    }
}

pub struct Editor {
    pub notes: Vec<Event>, pub picked: Vec<bool>, pub drums: bool, pub name: String, pub tempo: TempoMap, pub offset: f64, pub bar: f64,
    pub undo: Vec<Vec<Event>>, pub redo: Vec<Vec<Event>>, pub changed: bool, pub own: Option<PathBuf>,
}
impl Editor {
    pub fn remember(&mut self) { self.undo.push(self.notes.clone()); if self.undo.len() > 200 { self.undo.remove(0); } self.redo.clear(); self.changed = true; }
    pub fn back(&mut self, forward: bool) {
        let (from, to) = if forward { (&mut self.redo, &mut self.undo) } else { (&mut self.undo, &mut self.redo) };
        if let Some(n) = from.pop() { to.push(std::mem::replace(&mut self.notes, n)); self.picked = vec![false; self.notes.len()]; self.changed = true; }
    }
}

/// A category that the smart sorter made. It only lives as long as the app is open.
#[derive(Clone, PartialEq)]
pub struct SmartCat { pub name: String, pub kind: u8, pub songs: Vec<String> }
#[derive(Default)]
pub struct Smart {
    pub verdicts: HashMap<String, smart::Verdict>,
    pub cats: Vec<SmartCat>,
    pub learned: smart::Learned,
    pub want: u64, // goes up when the songs should be looked at again
    pub again: bool, // also search for what is already known
    pub busy: Option<(usize, usize, String)>,
    pub facts: (usize, usize), // built-in, downloaded
    pub fetch: bool, // download the big database now
    pub fetching: Option<(usize, usize)>,
    pub fetched: bool,
    pub offline: bool,
    pub teach: Vec<(String, Vec<String>)>,
}
pub struct Core {
    pub smart: Smart,
    pub copied: Option<Prefs>, // settings of a song
    pub out: Option<more::Out>, // for the clipboard or a file
    pub clip: Vec<Event>, // notes copied in the editor
    pub sleep: Option<Instant>,
    pub last_one: bool, // stop after this song
    after: u32, // songs since the start
    rounds: u32, // of the loop
    heard: HashSet<String>, // played today

    pub settings: Settings,
    pub library: Library,
    pub root: PathBuf,
    pub files: Vec<Entry>,
    pub song: Option<Entry>,
    /// The instrument the song is played on
    pub instrument: Mode,
    pub raw: Option<Raw>,
    pub parts: Vec<shape::Part>,
    pub events: Vec<Event>,
    pub offset: f64,
    source: Arc<Mutex<Arc<Vec<Action>>>>,
    pub actions: Arc<Vec<Action>>,
    pub bars: Arc<Vec<(f64, f64, u8)>>,
    pub length: f64,
    pub position: f64,
    pub paused: bool,
    pub preview: bool,
    pub message: String,
    pub trouble: bool,
    pub player: Player,
    pub job: Job,
    pub capturing: Option<Capture>,
    pub version: u64, // goes up when the song or its timing changes
    pub view: View,
    pub next: Vec<String>, // the queue
    pub toast: Option<Toast>,
    undo: Vec<Undo>,
    history: Vec<String>, // for Previous while shuffling
    seed: u64,
    pub note: String, // shown in Settings after choosing a hotkey
    pub mini: bool,
    pub recording: Option<Recording>,
    pub looper: Looper,
    pub beat: Beat,
    pub editor: Option<Editor>,
    monitor: Option<Output>,
    keys_in: Option<Receiver<NoteKey>>,
    dirty: Option<Instant>,
    pub practice: Option<Practice>,
    pub words: Vec<(f64, f64, String)>, // karaoke lines
    dice: u64, // one performance in Humanoid mode
    pub resting: bool, // waiting for Play before the next song
    lead: f64,
    sync: Option<Instant>,
    counted: Instant,
}

/// Songs and settings live next to the program if a songs folder is there. Otherwise they
/// go to the user's app data, so they survive when the program is opened inside a zip.
pub fn home() -> PathBuf {
    if let Some(h) = std::env::var_os("MUSIC_PLAYER_HOME") { return h.into(); }
    let beside = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.to_path_buf()));
    if let Some(b) = &beside { if b.join("songs").is_dir() && !b.starts_with(std::env::temp_dir()) { return b.clone(); } }
    let data = std::env::var_os("LOCALAPPDATA").or_else(|| std::env::var_os("HOME")).map(|d| PathBuf::from(d).join("Music Player"));
    match data { Some(d) if std::fs::create_dir_all(&d).is_ok() => d, _ => beside.unwrap_or_else(|| ".".into()) }
}
fn downloads() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("MUSIC_PLAYER_DOWNLOADS") { return Some(d.into()); }
    if std::env::var_os("MUSIC_PLAYER_HOME").is_some() { return None; }
    Some(PathBuf::from(std::env::var_os("USERPROFILE")?).join("Downloads")).filter(|d| d.is_dir())
}
fn today() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

pub fn show_name(path: &Path) -> String {
    let mut n = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    for e in [".mid", ".midi", ".MID"] { if let Some(s) = n.strip_suffix(e) { n = s.into(); } }
    n.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Core {
    pub fn new(root: PathBuf) -> Self {
        let mut settings: Settings = std::fs::read(root.join("settings.json")).ok()
            .and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        settings.hold_ms = settings.hold_ms.clamp(20, 100);
        settings.shift_ms = settings.shift_ms.min(20);
        if settings.drum_keys.iter().any(|k| !k.is_ascii_alphanumeric()) { settings.drum_keys = Settings::default().drum_keys; }
        if settings.hot.is_empty() {
            let old = std::mem::take(&mut settings.keys);
            settings.hot = if old.len() == 4 { old.into_iter().map(Some).collect() } else { [0x75, 0x77, 0x74, 0x76].map(|k| Some(Hotkey::plain(k))).to_vec() };
        }
        settings.hot.resize(ACTIONS.len(), None);
        settings.volume = settings.volume.min(127);
        settings.program = settings.program.min(127);
        settings.low = settings.low.clamp(arrange::LOW, arrange::HIGH - 12);
        settings.high = settings.high.clamp(settings.low + 12, arrange::HIGH);
        if settings.secret.len() < 12 { // the secret part of the phone remote's address
            use std::hash::{BuildHasher, Hasher};
            settings.secret = format!("{:016x}", std::collections::hash_map::RandomState::new().build_hasher().finish());
        }
        let library = Library::load(&root);
        let begin = if settings.mode == Mode::Drums { Mode::Drums } else { Mode::Piano };
        let first = library.is_none();
        let learned = std::fs::read(root.join("smart.json")).ok().and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_default();
        let mut c = Core { settings, library: library.unwrap_or_default(), root, files: vec![], song: None, instrument: begin, raw: None, parts: vec![], events: vec![], offset: 0.0,
            source: Default::default(), actions: Default::default(), bars: Default::default(), length: 0.0, position: 0.0, paused: false, preview: false,
            copied: None, out: None, clip: vec![], sleep: None, last_one: false, after: 0, rounds: 0, heard: HashSet::new(), smart: Smart { learned, want: 1, ..Default::default() }, message: String::new(), trouble: false, player: Player::new(), job: Job::Song, capturing: None, version: 0, view: View::All, next: vec![], toast: None,
            undo: vec![], history: vec![], note: String::new(), seed: SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64) | 1,
            mini: false, recording: None, looper: Looper { bpm: 110, bars: 2, layers: vec![], armed: false, taking: false, take: vec![], open: HashMap::new(), lap: 0, snap: true, click: true },
            beat: Beat { bpm: 110, swing: 0, grid: vec![[false; 8]; 16], undo: vec![] }, editor: None, monitor: None, keys_in: None, dirty: None, practice: None, words: vec![], dice: 1, resting: false, lead: 0.0, sync: None, counted: Instant::now() };
        // The installer makes an empty song folder, so an empty one counts as new on the first start
        let empty = std::fs::read_dir(c.songs()).map_or(true, |mut d| d.next().is_none());
        if empty && (first || !c.songs().exists()) {
            for (name, data) in crate::builtin::SONGS {
                let p = c.songs().join(name);
                let _ = std::fs::create_dir_all(p.parent().unwrap());
                let _ = std::fs::write(p, data);
            }
        }
        if first { // bring over favorites and playlists from the version before
            c.library.favorites = std::mem::take(&mut c.settings.favorites);
            c.refresh();
            for l in std::mem::take(&mut c.settings.playlists) {
                let n = c.new_list(&l.name);
                c.add_to_list(n, &l.songs, None);
            }
        }
        c.refresh();
        c.save();
        c.select_first();
        c
    }
    pub fn songs(&self) -> PathBuf { self.root.join("songs") }
    pub fn save(&self) {
        if let Ok(t) = serde_json::to_vec_pretty(&self.settings) { let _ = write_safely(&self.root.join("settings.json"), &t); }
        self.library.save(&self.root);
    }
    /// Save soon, but not on every single change
    pub fn save_soon(&mut self) { if self.dirty.is_none() { self.dirty = Some(Instant::now()); } }
    /// Puts the songs into their categories
    pub fn smart_cats(&mut self) {
        let open = match self.view { View::Smart(i) => self.smart.cats.get(i).map(|c| c.name.clone()), _ => None };
        let mut m: HashMap<&str, SmartCat> = HashMap::new();
        let mut left = vec![];
        for f in &self.files {
            if f.id.starts_with("Playlists/") { continue; }
            let hits = self.smart.verdicts.get(&f.id).map_or(&[][..], |v| &v.hits);
            for h in hits { m.entry(&h.cat).or_insert_with(|| SmartCat { name: h.cat.clone(), kind: h.kind, songs: vec![] }).songs.push(f.id.clone()); }
            if hits.is_empty() && self.smart.verdicts.contains_key(&f.id) { left.push(f.id.clone()); }
        }
        // An artist needs two songs for a category of their own
        let mut singles: Vec<String> = vec![];
        let mut cats: Vec<SmartCat> = m.into_values().collect();
        let chosen = |c: &str| self.smart.learned.fixed.values().any(|f| f.iter().any(|x| x == c));
        cats.retain(|c| { let ok = c.kind != 5 || c.songs.len() > 1 || chosen(&c.name); if !ok { singles.push(c.songs[0].clone()); } ok });
        singles.retain(|s| !cats.iter().any(|c| c.songs.contains(s)));
        singles.sort_by_key(|s| self.files.iter().position(|f| f.id == *s)); singles.dedup();
        cats.sort_by(|a, b| b.songs.len().cmp(&a.songs.len()).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
        if !singles.is_empty() { cats.push(SmartCat { name: "Other artists".into(), kind: 5, songs: singles }); }
        if !left.is_empty() { cats.push(SmartCat { name: smart::OTHER.into(), kind: 9, songs: left }); }
        if let Some(n) = open { self.view = cats.iter().position(|c| c.name == n).map_or(View::All, View::Smart); }
        self.smart.cats = cats;
    }
    /// The user knows better
    pub fn smart_move(&mut self, ids: &[String], cats: Option<Vec<String>>) {
        for id in ids {
            let Some(f) = self.find(id).cloned() else { continue };
            match &cats {
                Some(c) => { self.smart.teach.push((f.name.clone(), c.clone())); if let Some(v) = self.smart.verdicts.get_mut(id) { v.hits = c.iter().map(|c| smart::Hit { cat: c.clone(), kind: self.smart.cats.iter().find(|x| x.name == *c).map_or(4, |x| x.kind), score: 200.0, why: "chosen by you".into() }).collect(); } }
                None => { self.smart.learned.fixed.remove(&f.name); self.smart.learned.taught.retain(|t| !smart::norm(&f.name).contains(&t.0)); }
            }
        }
        self.smart.want += 1;
        self.smart_cats();
    }
    /// Makes real playlists out of the temporary categories
    pub fn smart_keep(&mut self, only: Option<usize>) {
        let cats: Vec<SmartCat> = self.smart.cats.iter().enumerate().filter(|(i, c)| only.map_or(c.kind != 9 && c.songs.len() > 1, |o| o == *i)).map(|x| x.1.clone()).collect();
        let n = cats.len();
        for c in cats { let l = match self.library.lists.iter().position(|l| l.name == c.name) { Some(l) => l, None => self.new_list(&c.name) }; self.add_to_list(l, &c.songs, None); }
        self.tell(if n == 1 { "Saved as a playlist".into() } else { format!("Saved {n} playlists") }, false);
    }
    pub fn is_drums(&self) -> bool { self.instrument == Mode::Drums }
    pub fn keys(&self) -> [u8; 8] { self.settings.drum_keys.map(|c| c as u8) }
    pub fn say(&mut self, text: &str, trouble: bool) { self.message = text.into(); self.trouble = trouble; }
    pub fn tell(&mut self, text: impl Into<String>, undo: bool) { self.toast = Some(Toast { text: text.into(), undo, at: Instant::now() }); }

    // -- songs
    pub fn id(&self, path: &Path) -> String { path.strip_prefix(self.songs()).unwrap_or(path).to_string_lossy().replace('\\', "/") }
    pub fn path(&self, id: &str) -> PathBuf { id.split('/').fold(self.songs(), |p, x| p.join(x)) }
    pub fn refresh(&mut self) {
        let songs = self.songs();
        let mut found = vec![];
        walk(&songs, &mut found, 0);
        let ids: Vec<String> = found.iter().map(|p| self.id(p)).collect();
        let only: HashSet<String> = self.library.sync(&songs, &ids).into_iter().collect();
        let prefix = format!("{FOLDER}/");
        self.files = ids.into_iter().filter(|i| !i.starts_with(&prefix) || only.contains(i) || self.library.lists.iter().any(|l| l.songs.iter().any(|s| s.id == *i)))
            .map(|id| { let path = self.path(&id); Entry { name: show_name(&path), kind: path.extension().unwrap_or_default().to_string_lossy().to_uppercase(), path, id } }).collect();
        self.files.sort_by_cached_key(|f| f.name.to_lowercase());
        let there: HashSet<&String> = self.files.iter().map(|f| &f.id).collect();
        self.smart.want += 1;
        self.next.retain(|n| there.contains(n));
        self.library.infos.retain(|k, _| there.contains(k));
        self.library.links.retain(|l| there.contains(&l.0) && there.contains(&l.1));
        self.save_soon();
    }
    pub fn find(&self, id: &str) -> Option<&Entry> { self.files.iter().find(|f| f.id == id) }
    pub fn prefs(&self, id: &str) -> Prefs { self.library.songs.get(id).cloned().unwrap_or_default() }
    pub fn now_prefs(&self) -> Prefs { self.song.as_ref().map(|s| self.prefs(&s.id)).unwrap_or_default() }
    pub fn seconds(&self, id: &str) -> f64 { self.library.infos.get(id).map_or(0.0, |i| i.length) * 100.0 / self.library.songs.get(id).map_or(100, |p| p.speed.max(25)) as f64 }

    /// Which instrument a song starts with
    pub fn instrument_of(&self, id: &str) -> Mode {
        if self.settings.mode != Mode::Hybrid { return self.settings.mode; }
        if let Some(m) = self.library.songs.get(id).and_then(|p| p.instrument) { return m; }
        if id.starts_with("drums/") { return Mode::Drums; }
        if id.starts_with("piano/") { return Mode::Piano; }
        match self.library.infos.get(id) { Some(i) if i.drums && !i.pitched => Mode::Drums, _ => Mode::Piano }
    }
    /// The file to read: linked songs have one file for each instrument
    fn file_for(&self, id: &str, m: Mode) -> String {
        match self.library.links.iter().find(|l| l.0 == id || l.1 == id) { Some(l) => if m == Mode::Drums { l.0.clone() } else { l.1.clone() }, None => id.into() }
    }
    pub fn linked(&self, id: &str) -> bool { self.library.links.iter().any(|l| l.0 == id || l.1 == id) }
    pub fn link_songs(&mut self, a: &str, b: &str) {
        let drums = |c: &Core, i: &str| i.starts_with("drums/") || c.library.infos.get(i).is_some_and(|x| x.drums && !x.pitched);
        let (d, p) = if drums(self, b) && !drums(self, a) { (b, a) } else { (a, b) };
        self.library.links.retain(|l| ![&l.0, &l.1].iter().any(|x| *x == a || *x == b));
        self.library.links.push((d.into(), p.into()));
        self.save_soon();
        self.tell("Linked. This song now uses one file for drums and one for piano.", false);
    }
    pub fn unlink(&mut self, id: &str) { self.library.links.retain(|l| l.0 != id && l.1 != id); self.save_soon(); }

    /// The songs of the chosen view. Next, Previous, shuffle and autoplay stay inside it.
    pub fn list(&self, view: View) -> Vec<Entry> {
        let mode = self.settings.mode;
        let linked_away: HashSet<&String> = self.library.links.iter().map(|l| if mode == Mode::Piano { &l.0 } else { &l.1 }).collect();
        let hidden = |id: &String| linked_away.contains(id) || match mode { Mode::Drums => id.starts_with("piano/"), Mode::Piano => id.starts_with("drums/"), Mode::Hybrid => false };
        let all = || self.files.iter().filter(|f| !hidden(&f.id));
        let info = |f: &Entry| self.library.infos.get(&f.id);
        let ids = |v: Vec<&String>| v.into_iter().filter_map(|i| self.find(i)).cloned().collect::<Vec<_>>();
        match view {
            View::All => { let mut v: Vec<Entry> = all().cloned().collect(); self.arrange_list(&mut v); v }
            View::Favorites => all().filter(|f| self.library.favorites.contains(&f.id)).cloned().collect(),
            View::Best => { let mut v: Vec<&Entry> = all().filter(|f| self.library.songs.get(&f.id).is_some_and(|p| p.stars > 0)).collect(); v.sort_by_key(|f| std::cmp::Reverse(self.library.songs[&f.id].stars)); v.into_iter().cloned().collect() }
            View::Never => all().filter(|f| self.library.songs.get(&f.id).is_none_or(|p| p.plays == 0)).cloned().collect(),
            View::Odd => all().filter(|f| info(f).is_some_and(|i| i.broken || i.odd)).cloned().collect(),
            View::Smart(i) => self.smart.cats.get(i).map_or(vec![], |c| c.songs.iter().filter_map(|i| self.find(i)).filter(|f| !hidden(&f.id)).cloned().collect()),
            View::Queue => ids(self.next.iter().collect()),
            View::List(i) => self.library.lists.get(i).map_or(vec![], |l| ids(l.songs.iter().map(|s| &s.id).collect())),
            View::Recent | View::Most => {
                let mut v: Vec<(u64, &Entry)> = all().filter_map(|f| { let p = self.library.songs.get(&f.id)?; (p.plays > 0).then_some((if view == View::Most { p.plays as u64 } else { p.last }, f)) }).collect();
                v.sort_by_key(|x| std::cmp::Reverse(x.0));
                v.into_iter().take(50).map(|x| x.1.clone()).collect()
            }
            View::Fast => { let mut v: Vec<_> = all().filter(|f| info(f).is_some_and(|i| i.pace >= 7.0)).collect(); v.sort_by(|a, b| info(b).unwrap().pace.total_cmp(&info(a).unwrap().pace)); v.into_iter().cloned().collect() }
            View::Short => { let mut v: Vec<_> = all().filter(|f| info(f).is_some_and(|i| i.length > 0.0 && i.length <= 90.0)).collect(); v.sort_by(|a, b| info(a).unwrap().length.total_cmp(&info(b).unwrap().length)); v.into_iter().cloned().collect() }
            View::Doubles => {
                let mut count: HashMap<u64, usize> = HashMap::new();
                for f in &self.files { if let Some(i) = info(f).filter(|i| i.print != 0) { *count.entry(i.print).or_default() += 1; } }
                let mut v: Vec<_> = self.files.iter().filter(|f| info(f).is_some_and(|i| count.get(&i.print).is_some_and(|c| *c > 1))).collect();
                v.sort_by_key(|f| info(f).unwrap().print);
                v.into_iter().cloned().collect()
            }
        }
    }
    fn arrange_list(&self, v: &mut [Entry]) {
        let (by, down) = self.settings.sort;
        let info = |f: &Entry| self.library.infos.get(&f.id);
        let pref = |f: &Entry| self.library.songs.get(&f.id);
        match by { // names are sorted already
            2 => v.sort_by(|a, b| self.seconds(&a.id).total_cmp(&self.seconds(&b.id))),
            3 => v.sort_by_key(|f| info(f).map_or(0, |i| i.notes)),
            4 => v.sort_by_key(|f| pref(f).map_or(0, |p| p.stars)),
            5 => v.sort_by_key(|f| pref(f).map_or(0, |p| p.plays)),
            6 => v.sort_by(|a, b| a.kind.cmp(&b.kind)),
            _ => {}
        }
        if down { v.reverse(); }
    }
    pub fn toggle_favorite(&mut self, id: &str) {
        let f = &mut self.library.favorites;
        match f.iter().position(|x| x == id) { Some(i) => { f.remove(i); } None => f.push(id.into()) }
        self.save_soon();
    }

    // -- playlists
    fn list_dir(&self, i: usize) -> PathBuf { self.songs().join(FOLDER).join(&self.library.lists[i].name) }
    pub fn open_list_folder(&self, i: usize) { if i < self.library.lists.len() { open_folder(&self.list_dir(i)); } }
    pub fn new_list(&mut self, name: &str) -> usize {
        let name = self.library.free_list_name(&self.songs(), name, None);
        if let Err(e) = std::fs::create_dir_all(self.songs().join(FOLDER).join(&name)) { self.tell(format!("Couldn't make the playlist folder: {e}"), false); }
        self.library.lists.push(Playlist { name, color: self.library.lists.len() % 8, ..Default::default() });
        self.save_soon();
        self.library.lists.len() - 1
    }
    /// Adds songs, or moves them if they are in the list already
    pub fn add_to_list(&mut self, list: usize, ids: &[String], at: Option<usize>) {
        if list >= self.library.lists.len() { return; }
        let dir = self.list_dir(list);
        let mut at = at.unwrap_or(self.library.lists[list].songs.len());
        for id in ids {
            let songs = &self.library.lists[list].songs;
            let item = if let Some(p) = songs.iter().position(|s| s.id == *id) {
                if p < at { at -= 1; }
                self.library.lists[list].songs.remove(p)
            } else {
                let from = self.path(id);
                let to = free(&dir, &from.file_name().unwrap_or_default().to_string_lossy());
                if let Err(e) = link(&from, &to) { self.tell(format!("Couldn't add a song: {e}"), false); continue; }
                Item { id: id.clone(), file: to.file_name().unwrap().to_string_lossy().into_owned() }
            };
            let songs = &mut self.library.lists[list].songs;
            at = at.min(songs.len());
            songs.insert(at, item);
            at += 1;
        }
        self.save_soon();
    }
    pub fn remove_from_list(&mut self, list: usize, ids: &[String]) {
        for id in ids {
            let Some(p) = self.library.lists.get(list).and_then(|l| l.songs.iter().position(|s| s.id == *id)) else { continue };
            let item = self.library.lists[list].songs.remove(p);
            let file = self.list_dir(list).join(&item.file);
            if self.id(&file) == *id { // the only copy: it moves to the library instead
                let to = free(&self.songs(), &item.file);
                if shift(&file, &to).is_ok() { let new = self.id(&to); self.library.rekey(id, &new); self.moved(id, &new); }
            } else { let _ = std::fs::remove_file(file); }
        }
        self.refresh();
    }
    pub fn rename_list(&mut self, i: usize, name: &str) {
        if i >= self.library.lists.len() { return; }
        let new = self.library.free_list_name(&self.songs(), name, Some(i));
        let old = self.library.lists[i].name.clone();
        if new == old { return; }
        if let Err(e) = std::fs::rename(self.list_dir(i), self.songs().join(FOLDER).join(&new)) { self.tell(format!("Couldn't rename the folder: {e}"), false); return; }
        self.library.lists[i].name = new.clone();
        let (a, b) = (format!("{FOLDER}/{old}/"), format!("{FOLDER}/{new}/"));
        for id in self.files.iter().filter(|f| f.id.starts_with(&a)).map(|f| f.id.clone()).collect::<Vec<_>>() {
            let to = format!("{b}{}", &id[a.len()..]);
            self.library.rekey(&id, &to);
            self.moved(&id, &to);
        }
        self.refresh();
    }
    pub fn copy_list(&mut self, i: usize) {
        let Some(l) = self.library.lists.get(i).cloned() else { return };
        let n = self.new_list(&format!("{} copy", l.name));
        self.library.lists[n].color = l.color;
        self.add_to_list(n, &l.songs.iter().map(|s| s.id.clone()).collect::<Vec<_>>(), None);
        self.view = View::List(n);
    }
    pub fn merge_list(&mut self, from: usize, to: usize) {
        let Some(l) = self.library.lists.get(from).cloned() else { return };
        let have: HashSet<String> = self.library.lists[to].songs.iter().map(|s| s.id.clone()).collect();
        let ids: Vec<String> = l.songs.iter().map(|s| s.id.clone()).filter(|i| !have.contains(i)).collect();
        self.add_to_list(to, &ids, None);
        self.tell(format!("Added {} songs to {}", ids.len(), self.library.lists[to].name), false);
    }
    pub fn delete_list(&mut self, i: usize) {
        if i >= self.library.lists.len() { return; }
        let before = self.library.clone();
        let (dir, name) = (self.list_dir(i), self.library.lists[i].name.clone());
        let mut moves = vec![];
        // Songs that exist only in this playlist stay in the library
        for s in self.library.lists[i].songs.clone() {
            let file = dir.join(&s.file);
            if self.id(&file) == s.id {
                let to = free(&self.songs(), &s.file);
                if shift(&file, &to).is_ok() { let new = self.id(&to); self.library.rekey(&s.id, &new); self.moved(&s.id, &new); moves.push((file, to)); }
            }
        }
        let bin = free(&self.root.join("Deleted"), &name);
        let _ = std::fs::create_dir_all(bin.parent().unwrap());
        match std::fs::rename(&dir, &bin) {
            Ok(()) => { moves.push((dir, bin)); self.library.lists.remove(i); }
            Err(e) => { self.refresh(); self.tell(format!("Couldn't delete the folder: {e}"), false); return; }
        }
        self.view = View::All;
        self.undo.push(Undo { moves, library: before });
        self.refresh();
        self.tell(format!("Deleted the playlist {name}. Its songs are still in your library."), true);
    }

    // -- rename, delete, undo
    fn moved(&mut self, old: &str, new: &str) {
        let path = self.path(new);
        if let Some(s) = self.song.as_mut().filter(|s| s.id == old) { s.id = new.into(); s.name = show_name(&path); s.path = path; }
        for n in self.next.iter_mut().chain(self.history.iter_mut()) { if n == old { *n = new.into(); } }
    }
    pub fn rename_song(&mut self, id: &str, name: &str) {
        let from = self.path(id);
        let ext = from.extension().unwrap_or_default().to_string_lossy().into_owned();
        let file = format!("{}.{ext}", clean_name(name, "Song"));
        if from.file_name().is_some_and(|f| f.to_string_lossy() == file) { return; }
        let dir = from.parent().unwrap().to_path_buf();
        // Only big and small letters changed: the name is "taken" by the song itself
        let same = from.file_name().is_some_and(|f| f.to_string_lossy().to_lowercase() == file.to_lowercase());
        let to = if same { dir.join(&file) } else { free(&dir, &file) };
        if let Err(e) = std::fs::rename(&from, &to) { self.tell(format!("Couldn't rename it: {e}"), false); return; }
        // The copies in playlist folders get the new name too
        for l in 0..self.library.lists.len() {
            let d = self.list_dir(l);
            for i in 0..self.library.lists[l].songs.len() {
                let s = self.library.lists[l].songs[i].clone();
                if s.id != id { continue; }
                if d.join(&s.file) == from { self.library.lists[l].songs[i].file = to.file_name().unwrap().to_string_lossy().into_owned(); continue; }
                let t = free(&d, &file);
                if std::fs::rename(d.join(&s.file), &t).is_ok() { self.library.lists[l].songs[i].file = t.file_name().unwrap().to_string_lossy().into_owned(); }
            }
        }
        let new = self.id(&to);
        self.library.rekey(id, &new);
        self.moved(id, &new);
        self.refresh();
    }
    pub fn delete_songs(&mut self, ids: &[String]) {
        let before = self.library.clone();
        let bin = self.root.join("Deleted");
        let mut moves = vec![];
        let was = self.song.as_ref().map(|s| s.id.clone());
        if was.as_ref().is_some_and(|w| ids.contains(w)) { self.stop(); }
        let mut n = 0;
        for id in ids {
            let mut files = vec![self.path(id)];
            for l in 0..self.library.lists.len() {
                for s in self.library.lists[l].songs.iter().filter(|s| s.id == *id) { let p = self.list_dir(l).join(&s.file); if !files.contains(&p) { files.push(p); } }
            }
            let mut gone = false;
            for f in files {
                let to = free(&bin, &f.file_name().unwrap_or_default().to_string_lossy());
                match shift(&f, &to) { Ok(()) => { moves.push((f, to)); gone = true; } Err(e) => self.tell(format!("Couldn't delete a file: {e}"), false) }
            }
            if gone { n += 1; self.library.favorites.retain(|f| f != id); }
        }
        if n == 0 { return; }
        self.undo.push(Undo { moves, library: before });
        self.refresh();
        if was.is_some_and(|w| self.find(&w).is_none()) { self.select_first(); }
        self.tell(if n == 1 { "Deleted 1 song".into() } else { format!("Deleted {n} songs") }, true);
    }
    pub fn delete_copies(&mut self) {
        let mut seen = HashSet::new();
        // Keep the copy that is used the most
        let mut v = self.list(View::Doubles);
        v.sort_by_key(|f| std::cmp::Reverse((self.library.favorites.contains(&f.id), self.library.lists.iter().any(|l| l.songs.iter().any(|s| s.id == f.id)), self.prefs(&f.id).plays)));
        let extra: Vec<String> = v.into_iter().filter(|f| !seen.insert(self.library.infos[&f.id].print)).map(|f| f.id).collect();
        self.delete_songs(&extra);
    }
    pub fn undo(&mut self) {
        let Some(u) = self.undo.pop() else { return };
        for (from, to) in u.moves.iter().rev() { if from.symlink_metadata().is_err() { let _ = shift(to, from); } }
        let seen = self.library.seen.take();
        self.library = u.library;
        self.library.seen = seen;
        self.refresh();
        self.tell("It's back", false);
    }

    // -- choosing and shaping a song
    fn select_first(&mut self) {
        match self.list(View::All).first().cloned() { Some(f) => self.select(f), None => {
            self.song = None; self.raw = None; self.parts.clear(); self.events.clear(); self.build();
            self.say("No songs yet. Drop files into this window to add them.", false);
        } }
    }
    pub fn set_mode(&mut self, mode: Mode) {
        if self.settings.mode == mode { return; }
        self.stop();
        self.settings.mode = mode;
        self.save_soon();
        let again = self.song.clone().filter(|s| self.list(View::All).iter().any(|f| f.id == s.id));
        match again { Some(f) => self.select(f), None => self.select_first() }
    }
    pub fn set_instrument(&mut self, m: Mode) {
        let Some(s) = self.song.clone() else { return };
        if self.settings.mode != Mode::Hybrid { self.set_mode(m); return; }
        let playing = self.player.running() && self.job == Job::Song;
        self.library.songs.entry(s.id.clone()).or_default().instrument = Some(m);
        self.select(s);
        if playing { self.start(); }
        self.save_soon();
    }
    pub fn select(&mut self, song: Entry) {
        self.stop();
        self.rounds = 0;
        let (speed, level) = (self.settings.opt("newspeed").round() as u32, self.settings.opt("newlevel") as u8);
        if (speed, level) != (100, 1) && !self.library.songs.contains_key(&song.id) { let mut p = Prefs { speed, ..Default::default() }; p.sound.difficulty = level; self.library.songs.insert(song.id.clone(), p); }
        self.job = Job::Song;
        self.message.clear();
        self.instrument = self.instrument_of(&song.id);
        let file = self.path(&self.file_for(&song.id, self.instrument));
        match load::load(&file) {
            Ok(r) => { self.parts = shape::parts(&r); self.raw = Some(r); self.trouble = false; }
            Err(e) => { self.raw = None; self.parts.clear(); self.say(&format!("Can't play this song: {e}."), true); }
        }
        if self.settings.on("announce") { self.tell(song.name.clone(), false); }
        self.song = Some(song);
        self.arrange();
        if self.settings.on("resume") { let at = self.now_prefs().at; if at < self.length - 10.0 { self.position = at; } }
    }
    /// Plays notes that belong to no song
    pub fn play_events(&mut self, v: Vec<Event>) {
        let drums = self.is_drums();
        let a = Arc::new(self.plan(&v, 1.0, 2, drums).actions);
        self.stop();
        self.preview = false;
        self.run(Job::Edit, a, 0.0, drums, None);
    }
    pub fn arranged(&self, raw: &Raw, p: &Prefs) -> Result<Arranged, String> {
        let drums = self.is_drums();
        let mut a = if drums { arrange::drums(raw, &p.sound, &self.keys()) } else { arrange::piano_in(raw, &p.sound, p.pitch, (self.settings.low, self.settings.high)) }?;
        fx::apply(&mut a.events, &p.sound.fx, &fx::Ctx { drums, keys: self.keys(), low: self.settings.low, high: self.settings.high, tempo: &raw.tempo, offset: a.offset, bar: raw.bar });
        Ok(a)
    }
    fn arrange(&mut self) {
        self.events.clear();
        self.words.clear();
        if let Some(raw) = &self.raw {
            match self.arranged(raw, &self.now_prefs()) {
                Ok(a) => {
                    let text = format!("{}{}", raw.kind, if a.made_up { ". The app made this drum part." } else { "" });
                    self.words = lines(&raw.words, a.offset);
                    self.events = a.events;
                    self.offset = a.offset;
                    self.say(&text, false);
                }
                Err(e) => self.say(&format!("Can't play this: {e}."), true),
            }
        }
        self.build();
    }
    pub fn plan(&self, events: &[Event], speed: f64, difficulty: u8, drums: bool) -> arrange::Plan {
        arrange::plan(events, drums, speed, difficulty, self.settings.hold_ms as f64 / 1000.0)
    }
    fn build(&mut self) {
        let prefs = self.now_prefs();
        let mut events = human::play(&self.events, &self.settings.human, self.is_drums(), self.dice);
        if self.settings.squeeze { squeeze(&mut events); }
        self.ease_off(&mut events, prefs.speed.clamp(25, 200) as f64 / 100.0);
        let p = self.plan(&events, prefs.speed.clamp(25, 200) as f64 / 100.0, prefs.sound.difficulty, self.is_drums());
        self.length = p.length;
        self.actions = Arc::new(p.actions);
        self.bars = Arc::new(p.bars);
        self.version += 1;
    }
    /// For games that can't take every note
    fn ease_off(&self, ev: &mut Vec<Event>, speed: f64) {
        let (keys, nps) = (self.settings.opt("maxkeys").round() as usize, self.settings.opt("maxnps").round() as usize);
        if keys > 0 {
            let mut out: Vec<Event> = Vec::with_capacity(ev.len());
            let mut i = 0;
            while i < ev.len() {
                let n = ev[i..].iter().take_while(|e| e.start - ev[i].start < 0.02).count();
                let mut g = ev[i..i + n].to_vec();
                if g.len() > keys { g.sort_by_key(|e| std::cmp::Reverse(e.sound)); let low = g.pop().unwrap(); g.truncate(keys - 1); g.push(low); }
                out.extend(g);
                i += n;
            }
            out.sort_by(|a, b| a.start.total_cmp(&b.start));
            *ev = out;
        }
        if nps > 0 {
            let mut last: std::collections::VecDeque<f64> = Default::default();
            ev.retain(|e| { let t = e.start / speed; while last.front().is_some_and(|x| t - x >= 1.0) { last.pop_front(); } let ok = last.len() < nps; if ok { last.push_back(t); } ok });
        }
    }
    /// A new performance: Humanoid mode never plays the same way twice
    fn reroll(&mut self) { if self.settings.human.on { self.dice = (self.random() * 1e15) as u64 | 1; self.build(); } }
    /// Change the song's own settings and carry on from the same place
    pub fn tune(&mut self, f: impl FnOnce(&mut Prefs)) {
        let Some(s) = self.song.clone() else { return };
        let mut p = self.prefs(&s.id);
        let old = p.speed;
        f(&mut p);
        p.speed = p.speed.clamp(25, 200);
        p.pitch = p.pitch.clamp(-12, 12);
        let new = p.speed;
        self.library.songs.insert(s.id, p);
        self.rebuild(old as f64 / new as f64);
        self.save_soon();
    }
    pub fn change(&mut self, f: impl FnOnce(&mut Settings)) { f(&mut self.settings); self.rebuild(1.0); self.save_soon(); }
    fn rebuild(&mut self, stretch: f64) {
        if self.job != Job::Song { return; }
        let running = self.player.running();
        let at = self.now() * stretch;
        self.player.stop();
        self.arrange();
        self.position = at.min(self.length);
        if running { self.start(); }
    }

    // -- adding files
    pub fn add(&mut self, paths: &[PathBuf]) -> usize {
        let mut added: Vec<PathBuf> = vec![];
        let mut problem = None;
        for p in paths {
            let mut files = vec![];
            if p.is_dir() { walk(p, &mut files, 0) } else { files.push(p.clone()) }
            for f in files {
                let mut name = f.file_name().unwrap_or_default().to_string_lossy().into_owned();
                let low = name.to_lowercase();
                if low.ends_with(".zip") {
                    match load::unzip(&f) {
                        Ok(list) => {
                            if list.is_empty() { problem = Some(format!("{name}: there are no songs in this zip")); }
                            for (n, data) in list { added.extend(self.store(&n, &data)); }
                        }
                        Err(e) => problem = Some(format!("{name}: {e}")),
                    }
                    continue;
                }
                if !load::supported(&f) { problem = Some(format!("{name}: this file type isn't supported")); continue; }
                if low.starts_with("notes.") { if let Some(d) = f.parent().and_then(|d| d.file_name()) { name = format!("{}.{}", d.to_string_lossy(), &name[6..]); } }
                let data = match std::fs::read(&f) { Ok(d) => d, Err(e) => { problem = Some(format!("{name}: {e}")); continue; } };
                if low.ends_with(".sng") { // only the notes are kept, not the big recording
                    match crate::sng::open(&data) {
                        Ok(s) => {
                            let title = if s.title.is_empty() { show_name(&f) } else { s.title };
                            added.extend(self.store(&format!("{}.{}", clean_name(&title, "Song"), s.ext), &s.notes));
                        }
                        Err(e) => problem = Some(format!("{name}: {e}")),
                    }
                    continue;
                }
                match load::parse(&data, &f.extension().unwrap_or_default().to_string_lossy().to_lowercase()) {
                    Ok(r) if r.notes.is_empty() && r.hits.is_empty() && r.keys.is_empty() => problem = Some(format!("{name}: there are no notes in this file")),
                    Ok(_) => added.extend(self.store(&name, &data)),
                    Err(e) => problem = Some(format!("{name}: {e}")),
                }
            }
        }
        self.refresh();
        let ids: Vec<String> = added.iter().map(|a| self.id(a)).collect();
        if let View::List(l) = self.view { self.add_to_list(l, &ids, None); }
        let n = ids.len();
        match (n, problem) {
            (0, Some(p)) => self.tell(format!("Not added. {p}."), false),
            (_, Some(p)) => self.tell(format!("Added {n}. Skipped some: {p}."), false),
            (0, None) => self.tell("I found no songs there.", false),
            (1, None) => self.tell(format!("Added {}", show_name(&added[0])), false),
            _ => self.tell(format!("Added {n} songs"), false),
        }
        if !self.player.running() { if let Some(f) = ids.first().and_then(|i| self.find(i)).cloned() { self.select(f); } }
        n
    }
    fn store(&self, name: &str, data: &[u8]) -> Option<PathBuf> {
        let name = clean_name(name, "Song.mid");
        let ext = Path::new(&name).extension()?.to_string_lossy().to_lowercase();
        let raw = load::parse(data, &ext).ok()?;
        if raw.notes.is_empty() && raw.hits.is_empty() && raw.keys.is_empty() { return None; }
        // Drum charts go to drums and piano pieces to piano. Songs with both show up in both.
        let folder = if !raw.keys.is_empty() { if self.settings.mode == Mode::Drums { "drums" } else { "piano" } }
            else if raw.has_drums() && !raw.has_pitched() { "drums" }
            else if raw.has_drums() || self.settings.mode == Mode::Drums { "" } else { "piano" };
        let folder = if folder.is_empty() { self.songs() } else { self.songs().join(folder) };
        std::fs::create_dir_all(&folder).ok()?;
        let same = folder.join(&name);
        if std::fs::read(&same).is_ok_and(|d| d == data) { return Some(same); }
        let target = free(&folder, &name);
        std::fs::write(&target, data).ok()?;
        Some(target)
    }
    /// Saves something made in the app as a new song
    pub fn store_made(&mut self, name: &str, data: &[u8], drums: bool) -> Option<Entry> {
        self.library.stats.made += 1;
        let dir = self.songs().join(if drums { "drums" } else { "piano" });
        let _ = std::fs::create_dir_all(&dir);
        let to = free(&dir, &format!("{}.mid", clean_name(name, "Song")));
        if let Err(e) = std::fs::write(&to, data) { self.tell(format!("Couldn't save it: {e}"), false); return None; }
        self.refresh();
        let id = self.id(&to);
        self.find(&id).cloned()
    }

    // -- playing
    pub fn now(&self) -> f64 { if let Some(p) = &self.practice { return p.at; } if self.player.running() { let p = self.player.position(); if self.job == Job::Song { p.min(self.length) } else { p } } else { self.position } }
    fn speakers(&self, drums: bool) -> Output { Output::Speakers { channel: if drums { 9 } else { 0 }, program: self.settings.program, volume: self.settings.volume } }
    /// Volume or instrument changed
    pub fn dress(&self) { self.speakers(false).dress(); }
    fn output(&self, drums: bool) -> Output {
        if self.preview { self.speakers(drums) } else { Output::Game { shift_ms: self.settings.shift_ms as u64, swap_yz: self.settings.swap_yz } }
    }
    fn run(&mut self, job: Job, actions: Arc<Vec<Action>>, at: f64, drums: bool, cycle: Option<f64>) {
        self.job = job;
        self.paused = false;
        self.source = Arc::new(Mutex::new(actions));
        let (lead, sync) = (std::mem::take(&mut self.lead), self.sync.take());
        self.player.start(self.source.clone(), at, self.output(drums), cycle, lead, sync);
    }
    pub fn start(&mut self) {
        if self.actions.is_empty() { return; }
        self.resting = false;
        self.practice = None;
        if self.position < 0.01 && self.settings.on("newplayer") && self.settings.human.on { let v = human::PLAYERS[(self.random() * 4.0) as usize % 4].1; self.settings.human = Human { on: true, timing: v[0], drift: v[1], roll: v[2], touch: v[3], mistakes: v[4] }; }
        if self.position < 0.01 { self.reroll(); if let Some((a, _)) = self.part() { self.position = a; } }
        if !self.preview && self.sync.is_none() { self.lead += self.settings.countdown as f64; }
        if self.position < 1.0 {
            if let Some(s) = &self.song { let p = self.library.songs.entry(s.id.clone()).or_default(); p.plays += 1; p.last = today(); let n = p.plays; let id = s.id.clone(); self.heard.insert(id.clone());
                let need = self.settings.opt("autostar").round() as u32; if need > 0 && n == need && !self.library.favorites.contains(&id) { self.toggle_favorite(&id); } }
            self.save_soon();
        }
        if !self.preview && self.settings.on("automini") { self.mini = true; }
        self.run(Job::Song, self.actions.clone(), self.position, self.is_drums(), None);
    }
    pub fn toggle(&mut self, preview: bool) {
        if self.job != Job::Song { self.stop(); self.job = Job::Song; }
        if self.player.running() {
            self.position = self.now();
            self.player.stop();
            if self.preview == preview { self.paused = true; return; }
        }
        self.preview = preview;
        self.start();
    }
    pub fn stop(&mut self) {
        if self.settings.on("resume") && self.job == Job::Song && self.practice.is_none() {
            let (at, len) = (self.now(), self.length);
            if let (Some(s), true) = (&self.song, at > 0.0) { let id = s.id.clone(); if let Some(p) = self.library.songs.get_mut(&id) { p.at = if at > 5.0 && at < len - 10.0 { at } else { 0.0 }; self.save_soon(); } }
        }
        self.player.stop();
        self.resting = false;
        self.lead = 0.0;
        self.sync = None;
        self.practice = None;
        self.position = 0.0;
        self.paused = false;
        self.looper.armed = false;
        self.looper.taking = false;
        if self.recording.is_none() { self.listen(false); }
    }
    /// The repeated part, in seconds at the current speed
    pub fn part(&self) -> Option<(f64, f64)> {
        let p = self.now_prefs();
        let k = 100.0 / p.speed.max(25) as f64;
        p.part.map(|(a, b)| (a * k, (b * k).min(self.length))).filter(|(a, b)| b - a > 0.2)
    }
    pub fn set_part(&mut self, end: bool) {
        let Some(s) = self.song.clone() else { return };
        let k = self.now_prefs().speed.max(25) as f64 / 100.0;
        let (now, all) = (self.now().max(0.0) * k, self.length * k);
        let p = self.library.songs.entry(s.id).or_default();
        let (a, b) = p.part.unwrap_or((0.0, all));
        p.part = Some(if end { (if a < now { a } else { 0.0 }, now) } else { (now, if b > now { b } else { all }) });
        self.save_soon();
        self.tell(if end { "The loop ends here" } else { "The loop starts here" }, false);
    }
    pub fn clear_part(&mut self) { if let Some(s) = &self.song { self.library.songs.entry(s.id.clone()).or_default().part = None; self.save_soon(); } }
    pub fn mark(&mut self) {
        let Some(s) = self.song.clone() else { return };
        let k = self.now_prefs().speed.max(25) as f64 / 100.0;
        let now = self.now().max(0.0) * k;
        let m = &mut self.library.songs.entry(s.id).or_default().marks;
        if let Some(i) = m.iter().position(|x| (x - now).abs() < 0.7) { m.remove(i); } else { m.push(now); m.sort_by(f64::total_cmp); }
        self.save_soon();
    }
    pub fn next_mark(&mut self) {
        let p = self.now_prefs();
        let k = 100.0 / p.speed.max(25) as f64;
        let now = self.now();
        let to = p.marks.iter().map(|m| m * k).find(|m| *m > now + 0.3).or(p.marks.first().map(|m| m * k));
        match to { Some(t) => self.seek(t), None => self.tell("This song has no marks yet", false) }
    }
    pub fn random_song(&mut self) {
        let v = self.list(self.view);
        if v.is_empty() { return; }
        let playing = self.player.running();
        let i = (self.random() * v.len() as f64) as usize;
        self.select(v[i.min(v.len() - 1)].clone());
        if playing { self.start(); }
    }
    /// Everyone who presses this starts at the same moment: the next full ten seconds on the clock
    pub fn start_in_sync(&mut self) {
        self.stop();
        let clock = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
        let mut wait = 10.0 - clock % 10.0;
        if wait < 3.0 { wait += 10.0; }
        self.preview = false;
        self.sync = Some(Instant::now() + Duration::from_secs_f64(wait));
        self.start();
        self.tell("Everyone who presses this now starts together", false);
    }
    pub fn mix(&mut self, minutes: f64) {
        let mut v = self.list(View::All);
        let mut ids = vec![];
        let mut time = 0.0;
        while time < minutes * 60.0 && !v.is_empty() { let f = v.swap_remove((self.random() * v.len() as f64) as usize % v.len()); let t = self.seconds(&f.id); if t > 5.0 && t < 900.0 { time += t; ids.push(f.id); } }
        if ids.is_empty() { self.tell("There are no songs to mix yet", false); return; }
        let l = self.new_list("Random mix");
        self.add_to_list(l, &ids, None);
        self.view = View::List(l);
    }
    pub fn save_game(&mut self, name: &str) {
        let s = &mut self.settings;
        let g = Game { name: name.trim().into(), drum_keys: s.drum_keys, low: s.low, high: s.high, hold_ms: s.hold_ms, shift_ms: s.shift_ms, swap_yz: s.swap_yz };
        match s.games.iter_mut().find(|x| x.name == g.name) { Some(x) => *x = g, None => s.games.push(g) }
        self.save_soon();
    }
    pub fn load_game(&mut self, i: usize) {
        let Some(g) = self.settings.games.get(i).cloned() else { return };
        self.change(|s| { s.drum_keys = g.drum_keys; s.low = g.low; s.high = g.high; s.hold_ms = g.hold_ms; s.shift_ms = g.shift_ms; s.swap_yz = g.swap_yz; });
        self.tell(format!("Set up for {}", g.name), false);
    }
    // -- practice
    pub fn practise(&mut self, wait: bool) {
        self.stop();
        if self.events.is_empty() { return; }
        let p = self.now_prefs();
        let speed = p.speed as f64 / 100.0 * self.settings.opt("practspeed") as f64 / 100.0;
        let part = if self.settings.on("prepart") { p.part.map(|(a, b)| (a / speed, b / speed)) } else { None };
        let mut plan = self.plan(&self.events, speed, p.sound.difficulty, self.is_drums());
        if let Some((a, b)) = part { plan.actions.retain(|x| x.t >= a - 0.01 && x.t < b); plan.bars.retain(|x| x.0 >= a - 0.01 && x.0 < b); plan.length = b.min(plan.length); }
        let notes: Vec<_> = plan.actions.iter().filter(|a| a.kind > 0).map(|a| (a.t, a.key, a.kind == 2, a.sound)).collect();
        self.length = plan.length;
        self.bars = Arc::new(plan.bars);
        self.version += 1;
        let mut q = Practice::new(notes.into_iter(), plan.length, wait);
        q.at = part.map_or(0.0, |x| x.0) - self.settings.opt("leadin") as f64;
        q.window = self.settings.opt("strict") as f64 / 1000.0;
        q.lives = self.settings.opt("lives").round() as u32;
        q.kind = self.settings.on("kind");
        self.practice = Some(q);
    }
    fn practice_done(&mut self) {
        let Some(p) = &self.practice else { return };
        let (points, combo, wait) = (p.points, p.best_combo, p.wait);
        if !wait && !p.dead && p.accuracy() >= 95.0 && self.settings.on("speedup") { if let Some(s) = &self.song { let q = self.library.songs.entry(s.id.clone()).or_default(); q.speed = (q.speed + 5).min(200); let v = q.speed; self.tell(format!("Great. The next round has {v}% speed."), false); } }
        let st = &mut self.library.stats;
        st.practice += 1;
        st.best_combo = st.best_combo.max(combo);
        if let (Some(s), false) = (&self.song, wait) { let r = &mut self.library.songs.entry(s.id.clone()).or_default().record; if points > *r { *r = points; self.tell(format!("New record: {points} points"), false); } }
        self.save_soon();
    }
    // -- statistics
    pub const GOALS: [(&'static str, &'static str); 30] = [("First song", "Play a song to the end"), ("Regular", "Finish 25 songs"), ("Marathon", "Finish 100 songs"), ("One hour", "Play for an hour"), ("Ten hours", "Play for ten hours"),
        ("Ten thousand", "Play 10,000 notes"), ("Machine gun", "Play 250,000 notes"), ("Collector", "Own 50 songs"), ("Organized", "Make 3 playlists"), ("Composer", "Save something you made"), ("Student", "Finish a practice round"),
        ("On a roll", "50 right notes in a row"), ("Almost human", "10 minutes in Humanoid mode"), ("Streak", "Play on 7 days"),
        ("Five hundred", "Finish 500 songs"), ("Fifty hours", "Play for fifty hours"), ("One million", "Play a million notes"), ("Library", "Own 200 songs"), ("Curator", "Make 10 playlists"), ("Critic", "Rate 20 songs"),
        ("Fan", "Have 10 favorites"), ("Alchemist", "Use an effect"), ("Mad scientist", "Use five effects on one song"), ("Diligent", "Finish 25 practice rounds"), ("Unstoppable", "200 right notes in a row"), ("True human", "Two hours in Humanoid mode"),
        ("A month", "Play on 30 days"), ("Obsessed", "Play one song 50 times"), ("Long evening", "Two hours in one day"), ("Explorer", "Songs from 10 categories")];
    fn count(&mut self) {
        let dt = self.counted.elapsed().as_secs_f64();
        if dt < 1.0 { return; }
        self.counted = Instant::now();
        let waiting = self.player.live.lock().unwrap().waiting;
        if self.player.running() && self.job == Job::Song && !waiting && dt < 5.0 {
            let now = self.now();
            let n = self.bars.partition_point(|b| b.0 < now) - self.bars.partition_point(|b| b.0 < now - dt);
            let s = &mut self.library.stats;
            s.seconds += dt;
            s.notes += n as u64;
            if self.settings.human.on { s.human += dt; }
            *s.days.entry(today() / 86400).or_default() += dt;
        }
        let s = &self.library.stats;
        let ok = [s.songs >= 1, s.songs >= 25, s.songs >= 100, s.seconds >= 3600.0, s.seconds >= 36000.0, s.notes >= 10_000, s.notes >= 250_000, self.files.len() >= 50, self.library.lists.len() >= 3, s.made >= 1,
            s.practice >= 1, s.best_combo >= 50, s.human >= 600.0, s.days.len() >= 7,
            s.songs >= 500, s.seconds >= 180_000.0, s.notes >= 1_000_000, self.files.len() >= 200, self.library.lists.len() >= 10, self.library.songs.values().filter(|p| p.stars > 0).count() >= 20,
            self.library.favorites.len() >= 10, self.library.songs.values().any(|p| !p.sound.fx.is_empty()), self.library.songs.values().any(|p| p.sound.fx.len() >= 5), s.practice >= 25, s.best_combo >= 200, s.human >= 7200.0,
            s.days.len() >= 30, self.library.songs.values().any(|p| p.plays >= 50), s.days.values().any(|d| *d >= 7200.0), self.smart.cats.iter().filter(|c| c.kind != 9).count() >= 10];
        for (i, g) in Self::GOALS.iter().enumerate() {
            if ok[i] && !self.library.stats.done.iter().any(|d| d == g.0) { self.library.stats.done.push(g.0.into()); self.tell(format!("Goal reached: {}", g.0), false); self.save_soon(); }
        }
    }
    // -- backup
    pub fn backup_files(&self) -> Vec<(String, PathBuf)> {
        let mut v: Vec<(String, PathBuf)> = vec![("library.json".into(), self.root.join("library.json")), ("settings.json".into(), self.root.join("settings.json"))];
        let mut f = vec![];
        walk(&self.songs(), &mut f, 0);
        v.extend(f.into_iter().map(|p| (format!("songs/{}", self.id(&p)), p)));
        v
    }
    pub fn restore(&mut self, from: &Path) {
        match load::restore(from, &self.root) {
            Ok((n, lib)) => {
                self.refresh();
                if let Some(old) = lib.and_then(|l| serde_json::from_slice::<Library>(&l).ok()) {
                    for (k, p) in old.songs { self.library.songs.entry(k).or_insert(p); }
                    for f in old.favorites { if !self.library.favorites.contains(&f) { self.library.favorites.push(f); } }
                    for l in old.lists { if let Some(x) = self.library.lists.iter_mut().find(|x| x.name == l.name) { x.color = l.color; x.songs.sort_by_key(|s| l.songs.iter().position(|o| o.file == s.file).unwrap_or(usize::MAX)); } }
                }
                self.save_soon();
                self.tell(format!("Restored {n} songs. Nothing you have was replaced."), false);
            }
            Err(e) => self.tell(format!("Couldn't restore it: {e}"), false),
        }
    }

    pub fn panic(&mut self) { self.stop(); crate::output::release_everything(); self.tell("Stopped, and let go of every key", false); }
    pub fn seek(&mut self, to: f64) {
        self.position = to.clamp(0.0, self.length);
        if self.player.running() && self.job == Job::Song { self.start(); }
    }
    pub fn play_next(&mut self, ids: &[String], first: bool) {
        self.next.retain(|n| !ids.contains(n));
        let at = if first { 0 } else { self.next.len() };
        self.next.splice(at..at, ids.iter().cloned());
        self.tell(if ids.len() == 1 { format!("{} {}", show_name(Path::new(&ids[0])), if first { "plays next" } else { "is in the queue" }) } else { format!("{} songs are in the queue", ids.len()) }, false);
    }
    pub fn play_view(&mut self, v: View) {
        let songs = self.list(v);
        if songs.is_empty() { self.tell("There are no songs in it yet", false); return; }
        self.view = v;
        self.settings.autoplay = true;
        self.seed ^= self.seed << 13; self.seed ^= self.seed >> 7; self.seed ^= self.seed << 17;
        let i = if self.settings.shuffle { (self.seed % songs.len() as u64) as usize } else { 0 };
        self.select(songs[i].clone());
        self.start();
        self.save_soon();
    }
    pub fn step(&mut self, by: isize, play: bool) {
        if by < 0 && self.settings.on("restart") && self.now() > 3.0 { self.seek(0.0); if play && !self.player.running() { self.start(); } return; }
        let now = self.song.as_ref().map(|s| s.id.clone());
        if by > 0 && !self.next.is_empty() {
            let id = self.next.remove(0);
            if let Some(e) = self.find(&id).cloned() {
                if let Some(n) = now { self.history.push(n); }
                self.select(e);
                if play { self.start(); }
                return;
            }
        }
        let queue = self.list(if self.view == View::Queue { View::All } else { self.view });
        if queue.is_empty() { return; }
        // Leave out what the options say, unless nothing would be left
        let (odd, long, once) = (self.settings.on("skipodd"), self.settings.opt("skiplong").round() as f64 * 60.0, self.settings.on("skiptoday"));
        let same = self.settings.on("samecat") && self.settings.shuffle;
        let cats: HashSet<&String> = now.as_ref().and_then(|n| self.smart.verdicts.get(n)).map_or(HashSet::new(), |v| v.hits.iter().map(|h| &h.cat).collect());
        let fits = |f: &Entry| Some(&f.id) == now.as_ref() || !(odd && self.library.infos.get(&f.id).is_some_and(|i| i.broken) || long > 0.0 && self.seconds(&f.id) > long || once && self.heard.contains(&f.id)
            || same && !cats.is_empty() && !self.smart.verdicts.get(&f.id).is_some_and(|v| v.hits.iter().any(|h| cats.contains(&h.cat))));
        let left: Vec<Entry> = queue.iter().filter(|f| fits(f)).cloned().collect();
        let queue = if left.iter().any(|f| Some(&f.id) != now.as_ref()) { left } else { queue };
        let i = queue.iter().position(|f| Some(&f.id) == now.as_ref());
        let mut next = queue[(i.map_or(if by > 0 { -1 } else { 0 }, |i| i as isize) + by).rem_euclid(queue.len() as isize) as usize].clone();
        if self.settings.shuffle && by > 0 && queue.len() > 1 {
            self.seed ^= self.seed << 13; self.seed ^= self.seed >> 7; self.seed ^= self.seed << 17;
            let mut n = (self.seed % queue.len() as u64) as usize;
            if self.settings.on("fair") { // of three candidates the one played least
                for k in 1..3 { let o = (self.seed >> (k * 13)) as usize % queue.len(); if Some(o) != i && (Some(n) == i || self.prefs(&queue[o].id).plays < self.prefs(&queue[n].id).plays) { n = o; } }
            }
            if Some(n) == i { n = (n + 1) % queue.len(); }
            next = queue[n].clone();
            if let Some(p) = now { self.history.push(p); }
        } else if self.settings.shuffle && by < 0 {
            if let Some(f) = self.history.pop().and_then(|p| self.find(&p).cloned()) { next = f; }
        }
        self.select(next);
        if play { self.start(); }
    }

    // -- recorder
    fn listen(&mut self, on: bool) {
        let mut sink = NOTES.lock().unwrap();
        if on { let (s, r) = channel(); *sink = Some(s); self.keys_in = Some(r); } else { *sink = None; self.keys_in = None; self.monitor = None; }
    }
    /// What a key plays on an instrument
    fn sound_of(&self, key: u8, shift: bool, drums: bool) -> Option<u8> {
        if drums { self.keys().iter().position(|k| *k == key).map(|d| DRUM_SOUND[d]) } else { (arrange::LOW..=arrange::HIGH).find(|p| arrange::piano_key(*p) == (key, shift)) }
    }
    pub fn record(&mut self) {
        match self.recording.take() {
            None => {
                self.stop();
                self.recording = Some(Recording { drums: self.is_drums(), ..Default::default() });
                self.listen(true);
                self.tell("Recording starts with your first note", false);
            }
            Some(r) => {
                self.listen(false);
                if r.events.is_empty() { self.tell("Nothing was played, so nothing was saved", false); return; }
                let mut e = r.events;
                let end = r.start.map_or(0.0, |s| s.elapsed().as_secs_f64());
                for x in &mut e { if x.end < 0.0 { x.end = end.max(x.start + 0.1); } }
                let data = export::midi(&e, r.drums, &TempoMap::new(vec![]), 0.0, 4.0);
                if let Some(f) = self.store_made(if r.drums { "Drum recording" } else { "Piano recording" }, &data, r.drums) {
                    self.library.songs.entry(f.id.clone()).or_default().sound.difficulty = 2; // keep every note
                    self.tell(format!("Saved as {}", f.name), false);
                    self.select(f);
                }
            }
        }
    }
    /// A note key was pressed or released, in the game or in this window
    pub fn note_key(&mut self, k: NoteKey, ours: bool) {
        if let (Some(p), true) = (&mut self.practice, ours) {
            if k.down && p.running { p.press(k.key, k.shift); }
        }
        let looping = self.job == Job::Loop && self.player.running();
        if self.practice.is_some() && ours && self.recording.is_none() {
            let drums = self.is_drums();
            let s = self.sound_of(k.key, k.shift, drums);
            if self.monitor.is_none() { let o = self.speakers(drums); let _ = o.open(); self.monitor = Some(o); }
            if let (Some(s), Some(m)) = (s, &self.monitor) { if k.down { m.press(&[(k.key, s, 105)], false); if self.settings.on("ownkeys") { self.player.live.lock().unwrap().hits.push((s, Instant::now())); } } else if !drums { m.release(k.key, s); } }
            return;
        }
        if self.recording.is_none() && !looping { return; }
        if !ours { // only notes played in one window count, never what is typed elsewhere
            let Front::Window(w) = front() else { return };
            if let Some(r) = &mut self.recording { if *r.target.get_or_insert(w) != w { return; } }
        }
        let drums = self.recording.as_ref().map_or(self.is_drums(), |r| r.drums);
        let found = self.sound_of(k.key, k.shift, drums);
        if ours && (self.recording.is_some() || self.preview) { // hear yourself
            if self.monitor.is_none() { let o = self.speakers(drums); let _ = o.open(); self.monitor = Some(o); }
            let m = self.monitor.as_ref().unwrap();
            match (k.down, found) { (true, Some(s)) => m.press(&[(k.key, s, 105)], false), (false, Some(s)) if !drums => m.release(k.key, s), _ => {} }
        }
        if let Some(r) = &mut self.recording {
            let start = *r.start.get_or_insert(k.at);
            take(&mut r.events, &mut r.open, &k, found, k.at.saturating_duration_since(start).as_secs_f64());
        } else {
            let at = { let l = self.player.live.lock().unwrap(); if l.waiting { return; } k.at.saturating_duration_since(l.base).as_secs_f64() };
            let l = &mut self.looper;
            let len = l.length();
            // A note just before the loop starts again belongs to its beginning
            let at = if at > len - 0.09 { if l.armed && !l.taking { l.taking = true; l.lap = l.lap.wrapping_add(1); } 0.0 } else { at };
            if l.taking || !k.down { take(&mut l.take, &mut l.open, &k, found, at); }
        }
    }

    // -- loop station
    fn loop_actions(&self) -> Arc<Vec<Action>> {
        let l = &self.looper;
        let len = l.length();
        let mut e: Vec<Event> = l.layers.iter().filter(|x| x.1).flat_map(|x| x.0.iter().cloned()).collect();
        e.sort_by(|a, b| a.start.total_cmp(&b.start));
        let mut a = self.plan(&e, 1.0, 2, self.is_drums()).actions;
        for x in &mut a { x.t = x.t.min(len - 0.012); }
        if l.click && self.preview {
            for i in 0..l.bars * 4 {
                let t = i as f64 * 60.0 / l.bpm as f64;
                a.push(Action { t, kind: 1, key: 255, sound: 128 + if i % 4 == 0 { 76 } else { 77 }, vel: 90 });
                a.push(Action { t: t + 0.05, kind: 0, key: 255, sound: 128 + 76, vel: 0 });
            }
        }
        a.sort_by(|a, b| a.t.total_cmp(&b.t).then(a.kind.cmp(&b.kind)));
        Arc::new(a)
    }
    pub fn loop_play(&mut self, preview: bool) {
        if self.job == Job::Loop && self.player.running() { self.stop(); return; }
        self.stop();
        self.preview = preview;
        self.listen(true);
        self.looper.lap = 0;
        let len = self.looper.length();
        self.run(Job::Loop, self.loop_actions(), 0.0, self.is_drums(), Some(len));
    }
    pub fn loop_changed(&mut self) { if self.job == Job::Loop { let a = self.loop_actions(); *self.source.lock().unwrap() = a; } }
    /// Record one layer, from the next time the loop starts
    pub fn loop_record(&mut self) {
        if self.job != Job::Loop || !self.player.running() { return; }
        let l = &mut self.looper;
        l.armed = !l.armed;
        l.take.clear();
        l.open.clear();
        if !l.armed { l.taking = false; }
    }
    fn loop_tick(&mut self) {
        let laps = self.player.live.lock().unwrap().laps;
        if laps == self.looper.lap { return; }
        let len = self.looper.length();
        let l = &mut self.looper;
        if l.taking && laps > l.lap {
            let mut e = std::mem::take(&mut l.take);
            for x in &mut e { if x.end < 0.0 { x.end = if x.start > 0.0 { len } else { 0.2 }; } } // still held when the loop started again
            if l.snap { let s = 15.0 / l.bpm as f64; for x in &mut e { let d = x.end - x.start; x.start = (x.start / s).round() * s; if x.start >= len - 0.01 { x.start = 0.0; } x.end = (x.start + d).min(len); } }
            e.sort_by(|a, b| a.start.total_cmp(&b.start));
            if !e.is_empty() { l.layers.push((e, true)); }
            l.taking = false;
            l.armed = false;
            l.open.clear();
            self.loop_changed();
        } else if l.armed && !l.taking { self.looper.taking = true; }
        self.looper.lap = laps;
    }
    pub fn loop_save(&mut self) {
        let len = self.looper.length();
        let mut one: Vec<Event> = self.looper.layers.iter().filter(|x| x.1).flat_map(|x| x.0.iter().cloned()).collect();
        if one.is_empty() { self.tell("Record a layer first", false); return; }
        one.sort_by(|a, b| a.start.total_cmp(&b.start));
        let all: Vec<Event> = (0..4).flat_map(|r| one.iter().map(move |e| Event { start: e.start + r as f64 * len, end: e.end + r as f64 * len, ..e.clone() })).collect();
        let data = export::midi(&all, self.is_drums(), &TempoMap::new(vec![(0.0, 60.0 / self.looper.bpm as f64)]), 0.0, 4.0);
        if let Some(f) = self.store_made("My loop", &data, self.is_drums()) { self.tell(format!("Saved as {}", f.name), false); }
    }

    // -- beat maker
    pub fn beat_play(&mut self, preview: bool) {
        if self.job == Job::Beat && self.player.running() { let same = self.preview == preview; self.stop(); if same { return; } }
        self.stop();
        self.preview = preview;
        self.run(Job::Beat, self.beat_actions(), 0.0, true, Some(self.beat.length()));
    }
    fn beat_actions(&self) -> Arc<Vec<Action>> {
        let len = self.beat.length();
        let mut a = self.plan(&self.beat.events(&self.keys(), 1), 1.0, 2, true).actions;
        for x in &mut a { x.t = x.t.min(len - 0.005); }
        Arc::new(a)
    }
    pub fn beat_changed(&mut self, tempo: bool) {
        if self.job != Job::Beat || !self.player.running() { return; }
        if tempo { let p = self.preview; self.stop(); self.beat_play(p); } else { let a = self.beat_actions(); *self.source.lock().unwrap() = a; }
    }
    pub fn beat_save(&mut self) {
        if self.beat.grid.iter().all(|r| !r.iter().any(|x| *x)) { self.tell("Click some boxes first", false); return; }
        let n = (32 * 4 / self.beat.grid.len()).max(1);
        let data = export::midi(&self.beat.events(&self.keys(), n), true, &TempoMap::new(vec![(0.0, 60.0 / self.beat.bpm as f64)]), 0.0, 4.0);
        if let Some(f) = self.store_made("My beat", &data, true) { self.tell(format!("Saved as {}", f.name), false); }
    }
    pub fn random(&mut self) -> f64 { self.seed ^= self.seed << 13; self.seed ^= self.seed >> 7; self.seed ^= self.seed << 17; (self.seed >> 11) as f64 / (1u64 << 53) as f64 }

    // -- note editor
    pub fn edit(&mut self) {
        let (Some(s), Some(raw)) = (self.song.clone(), self.raw.as_ref()) else { return };
        if self.events.is_empty() { return; }
        let (tempo, bar) = (raw.tempo.clone(), raw.bar);
        self.stop();
        let own = s.name.contains("(edited)").then(|| s.path.clone());
        self.editor = Some(Editor { picked: vec![false; self.events.len()], notes: self.events.clone(), drums: self.is_drums(), name: s.name, tempo, offset: self.offset, bar,
            undo: vec![], redo: vec![], changed: false, own });
    }
    pub fn edit_play(&mut self, from: f64, preview: bool) {
        if self.job == Job::Edit && self.player.running() { self.position = self.now(); let p = self.position; self.stop(); self.position = p; return; }
        let Some(e) = &self.editor else { return };
        let (drums, mut n) = (e.drums, e.notes.clone());
        n.sort_by(|a, b| a.start.total_cmp(&b.start));
        let a = Arc::new(self.plan(&n, 1.0, 2, drums).actions);
        self.stop();
        self.preview = preview;
        self.run(Job::Edit, a, from, drums, None);
    }
    pub fn edit_save(&mut self) {
        let Some(e) = &mut self.editor else { return };
        if e.notes.is_empty() { self.tell("There are no notes to save", false); return; }
        let mut n = e.notes.clone();
        n.sort_by(|a, b| a.start.total_cmp(&b.start));
        let data = export::midi(&n, e.drums, &e.tempo, e.offset, e.bar);
        e.changed = false;
        let (drums, own, name) = (e.drums, e.own.clone(), e.name.clone());
        let saved = match own {
            // Playlist folders hold a second name for the same file, so it is written in place
            Some(p) => std::fs::write(&p, &data).map(|_| self.find(&self.id(&p)).cloned()).unwrap_or(None),
            None => self.store_made(&format!("{} (edited)", name.trim_end_matches(" (edited)")), &data, drums),
        };
        let Some(f) = saved else { self.tell("Couldn't save it", false); return };
        if let Some(e) = &mut self.editor { e.own = Some(f.path.clone()); e.name = f.name.clone(); }
        self.library.infos.remove(&f.id);
        let s = &mut self.library.songs.entry(f.id.clone()).or_default().sound;
        s.difficulty = 2;
        self.tell(format!("Saved as {}", f.name), false);
        let editor = self.editor.take();
        self.select(f);
        self.editor = editor;
    }

    // -- export
    pub fn export(&self, kind: &str) -> Option<Vec<u8>> {
        let raw = self.raw.as_ref()?;
        if self.events.is_empty() { return None; }
        let speed = self.now_prefs().speed as f64 / 100.0;
        Some(match kind {
            "mid" => export::midi(&self.events, self.is_drums(), &raw.tempo, self.offset, raw.bar),
            "txt" => { let mut e = self.events.clone(); for x in &mut e { x.start /= speed; } export::sheet(&e).into_bytes() }
            _ => export::autohotkey(&self.actions).into_bytes(),
        })
    }

    // -- hotkeys and the regular update
    /// Runs many times a second, also while the window is minimized
    pub fn tick(&mut self) {
        let (finished, error) = { let mut l = self.player.live.lock().unwrap(); (std::mem::take(&mut l.finished), l.error.take()) };
        if finished {
            self.position = 0.0;
            if self.job == Job::Song {
                self.library.stats.songs += 1;
                self.save_soon();
                self.after += 1;
                let most = self.settings.opt("stopafter").round() as u32;
                if std::mem::take(&mut self.last_one) || most > 0 && self.after >= most { self.after = 0; self.tell("That was the last song", false); }
                else if self.settings.repeat { self.start() } else if self.settings.autoplay || !self.next.is_empty() {
                    self.step(1, false);
                    if self.settings.ask_first { self.resting = true; self.tell("Press Play when you're ready for this song", false); }
                    else { self.lead = self.settings.gap as f64; let c = std::mem::take(&mut self.settings.countdown); self.start(); self.settings.countdown = c; }
                }
            }
        }
        if self.sleep.is_some_and(|t| Instant::now() >= t) { self.sleep = None; if self.player.running() { self.stop(); self.tell("Time is up. The music stopped.", false); } }
        if let Some(e) = error { self.tell(format!("{e}."), false); }
        if let Some(r) = &self.keys_in {
            let ours = front() == Front::Ours;
            let v: Vec<NoteKey> = r.try_iter().collect();
            if !ours { for k in v { self.note_key(k, false); } } // our own window sends its keys itself
        }
        if self.job == Job::Loop && self.player.running() { self.loop_tick(); }
        if let (Job::Song, true, Some((a, b))) = (self.job, self.player.running(), self.part()) {
            if self.now() >= b - 0.004 {
                let goal = self.settings.opt("traingoal").round() as u32;
                let most = self.settings.opt("loops").round() as u32;
                self.rounds += 1;
                self.lead = self.settings.opt("loopgap") as f64;
                if most > 0 && self.rounds >= most { self.rounds = 0; self.lead = 0.0; self.clear_part(); self.tell("The loop is done, the song goes on", false); }
                else if self.settings.trainer && self.now_prefs().speed < goal {
                    let (step, lead) = (self.settings.opt("trainstep").round() as u32, self.lead);
                    self.player.stop();
                    self.position = 0.0;
                    self.tune(|p| p.speed = (p.speed + step).min(goal));
                    let s = self.now_prefs().speed;
                    self.tell(format!("Speed {s}%"), false);
                    if let Some((a, _)) = self.part() { self.position = a; }
                    self.lead = lead;
                    let c = std::mem::take(&mut self.settings.countdown);
                    self.start();
                    self.settings.countdown = c;
                }
                else { let c = std::mem::take(&mut self.settings.countdown); self.seek(a); self.settings.countdown = c; self.lead = 0.0; }
            }
        }
        let finished = if let Some(p) = &mut self.practice { let was = p.done; p.tick(); p.done && !was } else { false };
        if finished { self.practice_done(); }
        self.count();
        if self.dirty.is_some_and(|d| d.elapsed().as_millis() > 800) { self.dirty = None; self.save(); }
    }
    pub fn hotkey(&mut self, key: Hotkey, in_our_window: bool) {
        if let Some(c) = self.capturing.take() {
            if key.vk == 0x1b { return; } // Esc keeps the old key
            self.note = if key.types() { format!("{} also types or plays a note. Ctrl + {} would avoid that.", key.label(), key.name) } else { String::new() };
            let old = match c { Capture::Action(i) => self.settings.hot[i].clone(), Capture::List(i) => self.library.lists.get(i).and_then(|l| l.hotkey.clone()) };
            // Already used somewhere: the two swap
            let used = self.settings.hot.iter_mut().chain(self.library.lists.iter_mut().map(|l| &mut l.hotkey)).find(|h| h.as_ref().is_some_and(|h| h.same_keys(&key)));
            if let Some(h) = used { if !old.as_ref().is_some_and(|o| o.same_keys(&key)) { *h = old; self.note = format!("{} was already in use, so the two swapped.", key.label()); } }
            match c {
                Capture::Action(i) => self.settings.hot[i] = Some(key),
                Capture::List(i) => if let Some(l) = self.library.lists.get_mut(i) { let t = format!("{} now plays {}", key.label(), l.name); l.hotkey = Some(key); self.tell(t, false); }
            }
            self.save();
            return;
        }
        if in_our_window && key.types() { return; } // someone is writing in the search box
        if in_our_window && self.practice.is_some() && !key.ctrl && !key.alt && key.vk < 0x70 { return; }
        if key.types() && self.recording.is_some() && self.sound_of(key.vk.to_ascii_lowercase(), key.shift, self.is_drums()).is_some()
            && !self.settings.hot[9].as_ref().is_some_and(|h| h.same_keys(&key)) { return; } // it's a note
        let playing = self.player.running();
        let same = |h: &Option<Hotkey>| h.as_ref().is_some_and(|h| h.same_keys(&key));
        if let Some(i) = self.library.lists.iter().position(|l| same(&l.hotkey)) { self.preview = false; self.play_view(View::List(i)); return; }
        // F6 still works while running with Shift held, unless Shift + F6 is something else
        let hit = self.settings.hot.iter().position(same)
            .or_else(|| self.settings.hot.iter().position(|h| h.as_ref().is_some_and(|k| k.vk == key.vk && !k.types() && !(k.ctrl || k.alt || k.shift))));
        match hit {
            Some(0) => { let preview = playing && self.preview; self.toggle(preview) }
            Some(1) => self.stop(), Some(2) => self.step(-1, playing), Some(3) => self.step(1, playing),
            Some(4) => self.panic(),
            Some(n @ 5..=6) => { let step = self.settings.opt("hotstep").round() as i32; self.tune(|p| p.speed = (p.speed as i32 + if n == 5 { -step } else { step }).clamp(25, 200) as u32); let s = self.now_prefs().speed; self.tell(format!("Speed {s}%"), false); }
            Some(7) => if let Some(s) = self.song.clone() { self.toggle_favorite(&s.id) },
            Some(8) => self.set_instrument(if self.is_drums() { Mode::Piano } else { Mode::Drums }),
            Some(9) => if self.job == Job::Loop && playing { self.loop_record() } else { self.record() },
            Some(10) => self.mini = !self.mini,
            Some(11) => self.toggle(true),
            Some(12) => self.random_song(), Some(13) => self.set_part(false), Some(14) => self.set_part(true), Some(15) => { self.clear_part(); self.tell("Playing the whole song", false); }
            Some(16) => { let on = !self.settings.human.on; self.change(|s| s.human.on = on); self.tell(if on { "Humanoid mode is on" } else { "Humanoid mode is off" }, false); }
            Some(17) => self.start_in_sync(), Some(18) => self.mark(), Some(19) => self.next_mark(),
            _ => {}
        }
    }
}

/// Shortens pauses of more than two seconds to one
fn squeeze(events: &mut [Event]) {
    let (mut cut, mut end) = (0.0, 0.0f64);
    for e in events {
        if e.start - end > 2.0 { cut += e.start - end - 1.0; }
        end = end.max(e.end.max(e.start));
        e.start -= cut;
        e.end -= cut;
    }
}

/// Puts single syllables together to lines
fn lines(words: &[(f64, String)], offset: f64) -> Vec<(f64, f64, String)> {
    let mut out: Vec<(f64, f64, String)> = vec![];
    for (t, w) in words {
        let t = t - offset;
        let new = w.starts_with(['/', '\\', '\n', '\r']) || out.last().is_none_or(|l| t - l.1 > 3.0 || l.2.ends_with(['\n', '\r']) || l.2.chars().count() > 60);
        let w = w.trim_start_matches(['/', '\\', '\n', '\r']);
        if new { out.push((t, t, w.into())); } else { let l = out.last_mut().unwrap(); l.1 = t; l.2 += w; }
    }
    out.iter_mut().for_each(|l| l.2 = l.2.trim().into());
    out.retain(|l| !l.2.is_empty());
    out
}

/// Puts a pressed or released key into a recording. An end below zero means it is still held.
fn take(events: &mut Vec<Event>, open: &mut HashMap<u8, usize>, k: &NoteKey, sound: Option<u8>, at: f64) {
    if let Some(i) = open.remove(&k.key) { if let Some(e) = events.get_mut(i) { e.end = if at > e.start { at } else { e.start + 0.1 }; } }
    if let (true, Some(sound)) = (k.down, sound) {
        open.insert(k.key, events.len());
        events.push(Event { start: at, end: -1.0, key: k.key, shift: k.shift, sound, vel: 105 });
    }
}

pub fn open_folder(dir: &Path) {
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer").arg(dir).spawn();
    #[cfg(not(windows))]
    let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    if depth > 8 { return; }
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let Ok(kind) = e.file_type() else { continue };
        if kind.is_dir() { walk(&e.path(), out, depth + 1) } else if load::supported(&e.path()) && out.len() < 50_000 { out.push(e.path()) }
    }
}

fn stamp(p: &Path) -> Option<(u64, u64)> {
    let m = std::fs::metadata(p).ok()?;
    Some((m.len(), m.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_millis() as u64))
}

/// Length, speed and fingerprint of a file
pub fn examine(path: &Path) -> Info {
    let (size, changed) = stamp(path).unwrap_or_default();
    let mut i = Info { size, changed, ..Default::default() };
    let Ok(r) = load::load(path) else { i.broken = true; i.version = 3; return i };
    let mut t: Vec<f64> = r.notes.iter().map(|n| n.start).chain(r.hits.iter().map(|h| h.0)).chain(r.keys.iter().map(|k| k.start)).collect();
    t.sort_by(f64::total_cmp);
    let last = r.notes.iter().map(|n| n.end).chain(r.hits.iter().map(|h| h.0)).chain(r.keys.iter().map(|k| k.end)).fold(0.0, f64::max);
    i.length = last - t[0];
    i.version = 3;
    t.dedup_by(|b, a| *b - *a < 0.03);
    i.pace = t.len() as f64 / i.length.max(1.0);
    (i.notes, i.version) = ((r.notes.len() + r.hits.len() + r.keys.len()) as u32, 3);
    // Broken conversions: extremely long, or with one absurd tempo
    i.odd = i.length > 1500.0 || i.length < 2.0 || (r.tempo.0.len() <= 2 && r.tempo.0.last().is_some_and(|t| t.2 > 1.7 || t.2 < 0.15) && i.length > 600.0);
    (i.drums, i.pitched, i.keys) = (r.has_drums(), r.has_pitched(), !r.keys.is_empty());
    if let Ok(d) = std::fs::read(path) { i.print = d.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x0100_0000_01b3)); }
    i
}

/// Files that are surely songs, unlike .txt or .json
fn surely(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| ["mid", "midi", "kar", "smf", "rmi", "mus", "musicxml", "mxl", "abc", "chart", "osu", "sng"].contains(&e.to_lowercase().as_str()))
}

/// Watches the songs folder and Downloads, and learns about new files
fn day() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86400) }
/// What a file says about itself
fn inside(path: &Path) -> Vec<(usize, String)> {
    let Ok(raw) = crate::load::load(path) else { return vec![] };
    let plain = ["piano", "right", "left", "track", "untitled", "bass", "drums", "melody", "strings", "guitar", "midi", "staff", "instrument", "violin", "voice", "vocals", "lead", "synth", "organ", "choir", "flute", "tempo", "hand", "treble", "channel", "new", "grand", "acoustic", "electric"];
    let good: Vec<&String> = raw.tracks.iter().filter(|t| { let w = smart::tokens(t); let n = w.iter().filter(|x| x.len() > 1 && !plain.contains(&x.as_str()) && !x.chars().all(|c| c.is_ascii_digit())).count(); n > 0 && n * 2 >= w.len() && t.len() < 90 }).collect();
    let mut out: Vec<(usize, String)> = good.iter().enumerate().take(12).map(|(i, t)| (if i == 0 && raw.tracks.first() == Some(*t) { 6 } else { 7 }, t.to_string())).collect();
    let words: String = raw.words.iter().take(400).map(|w| w.1.as_str()).collect::<Vec<_>>().concat();
    if words.len() > 20 { out.push((8, words.chars().take(2500).collect())); }
    out
}
/// The smart sorter works in the background, so the app stays smooth
pub fn sorter(core: Arc<Mutex<Core>>, wake: impl Fn() + Sync, net: &(dyn Fn(&str, &str, Option<&str>) -> Result<String, String> + Sync)) {
    std::thread::scope(|all| {
    std::thread::sleep(Duration::from_millis(900));
    let root = core.lock().unwrap().root.clone();
    let big = root.join("knowledge.bin");
    let mut know = smart::Know::load(std::fs::read(&big).ok().as_deref());
    let mut texts: HashMap<(String, u64), Vec<(usize, String)>> = HashMap::new();
    let mut done = 0;
    let mut tried = false;
    let mut later: HashMap<String, Instant> = HashMap::new(); // songs to ask about again
    let mut rest = Instant::now();
    core.lock().unwrap().smart.facts = (know.len() - know.extra, know.extra);
    loop {
        let (want, songs, online) = {
            let mut c = core.lock().unwrap();
            for (n, cats) in std::mem::take(&mut c.smart.teach) { know.teach(&mut c.smart.learned, &n, cats); }
            let songs: Vec<(String, String, PathBuf, u64)> = c.files.iter().filter(|f| !f.id.starts_with("Playlists/")).map(|f| (f.id.clone(), f.name.clone(), f.path.clone(), c.library.infos.get(&f.id).map_or(0, |i| i.print))).collect();
            (c.smart.want, songs, c.settings.smart_online)
        };
        if want != done {
            done = want;
            // First everything that is known already
            let mut fresh: HashMap<String, smart::Verdict> = HashMap::new();
            for (n, (id, name, path, print)) in songs.iter().enumerate() {
                let text = texts.entry((id.clone(), *print)).or_insert_with(|| inside(path)).clone();
                let mut c = core.lock().unwrap();
                if c.smart.want != done { break; }
                let votes = c.smart.learned.online.get(&smart::plain(name)).map_or(vec![], |v| v.0.clone());
                let v = know.check(name, &text, &votes, &c.smart.learned, &[]);
                fresh.insert(id.clone(), v.clone());
                c.smart.verdicts.insert(id.clone(), v);
                c.smart.busy = Some((n + 1, songs.len(), name.clone()));
                if n % 8 == 7 { c.smart_cats(); }
                drop(c);
                if n % 4 == 3 { wake(); }
            }
            // Twins help each other: same music or linked
            let mut c = core.lock().unwrap();
            if c.smart.want == done {
                let links = c.library.links.clone();
                for (id, name, _, print) in &songs {
                    if fresh.get(id).is_none_or(|v| !v.hits.is_empty()) { continue; }
                    let twin: Vec<smart::Hit> = songs.iter().filter(|s| s.0 != *id && (*print != 0 && s.3 == *print || links.iter().any(|l| l.0 == *id && l.1 == s.0 || l.1 == *id && l.0 == s.0))).filter_map(|s| fresh.get(&s.0)).flat_map(|v| v.hits.clone()).take(3).collect();
                    if !twin.is_empty() { let v = know.check(name, &[], &[], &c.smart.learned, &twin); c.smart.verdicts.insert(id.clone(), v); }
                }
                c.smart.verdicts.retain(|k, _| songs.iter().any(|s| s.0 == *k));
            }
            c.smart.busy = None;
            c.smart_cats();
            save_smart(&c);
            drop(c);
            wake();
            continue;
        }
        // Then the internet, for songs that are still unclear
        if online && rest.elapsed().as_secs() < 100_000 && Instant::now() >= rest {
            let next = {
                let mut c = core.lock().unwrap();
                let again = c.smart.again;
                let todo: Vec<usize> = songs.iter().enumerate().filter(|(_, s)| later.get(&s.0).is_none_or(|t| *t < Instant::now())).filter(|(_, s)| c.smart.verdicts.get(&s.0).is_none_or(|v| again || v.hits.first().is_none_or(|h| h.kind == 5 || h.score < 72.0)) && !c.smart.learned.fixed.contains_key(&s.1)
                    && c.smart.learned.online.get(&smart::plain(&s.1)).is_none_or(|o| if again { o.1 != day() } else { day() > o.1 + if o.0.is_empty() { 14 } else { 180 } })).map(|x| x.0).collect();
                if todo.is_empty() { c.smart.again = false; if c.smart.busy.take().is_some() { save_smart(&c); } }
                todo.first().map(|i| (*i, todo.len()))
            };
            if let Some((i, n)) = next {
                let (id, name, _, print) = &songs[i];
                core.lock().unwrap().smart.busy = Some((songs.len().saturating_sub(n), songs.len(), format!("Searching for {name}")));
                wake();
                let start = Instant::now();
                match smart::search(&know, name, net) {
                    Ok((votes, sure)) => {
                        let text = texts.get(&(id.clone(), *print)).cloned().unwrap_or_default();
                        let mut c = core.lock().unwrap();
                        c.smart.offline = false;
                        if sure || !votes.is_empty() { c.smart.learned.online.insert(smart::plain(name), (votes.clone(), if sure { day() } else { day().saturating_sub(179) })); }
                        if !sure { later.insert(id.clone(), Instant::now() + Duration::from_secs(150)); }
                        let v = know.check(name, &text, &votes, &c.smart.learned, &[]);
                        c.smart.verdicts.insert(id.clone(), v);
                        c.smart_cats();
                        if n % 5 == 0 { save_smart(&c); }
                    }
                    Err(_) => { let mut c = core.lock().unwrap(); c.smart.offline = true; c.smart.busy = None; rest = Instant::now() + Duration::from_secs(120); }
                }
                wake();
                // The free services ask for slow visitors
                std::thread::sleep(Duration::from_millis(if cfg!(test) { 1 } else { 300 }).saturating_sub(start.elapsed()));
                continue;
            }
        }
        // At last the big download, about once in two months
        let asked = std::mem::take(&mut core.lock().unwrap().smart.fetch);
        let old = std::fs::metadata(&big).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_none_or(|e| e.as_secs() > 60 * 86400);
        if asked || online && old && !tried {
            tried = true;
            let (core, wake, big) = (&core, &wake, big.clone());
            all.spawn(move || download(core, wake, net, &big, asked));
        }
        if std::mem::take(&mut core.lock().unwrap().smart.fetched) {
            know = smart::Know::load(std::fs::read(&big).ok().as_deref());
            let mut c = core.lock().unwrap();
            c.smart.facts = (know.len() - know.extra, know.extra);
            c.smart.want += 1;
        }
        std::thread::sleep(Duration::from_millis(if cfg!(test) { 5 } else { 400 }));
    }
    });
}
/// Fetches characters, games, films and songs from Wikidata, piece by piece
fn download(core: &Mutex<Core>, wake: &impl Fn(), net: smart::Net, big: &Path, asked: bool) {
    let pause = |ms: u64| std::thread::sleep(Duration::from_millis(if cfg!(test) { 1 } else { ms }));
    let q = smart::questions();
    let (mut text, mut good) = (String::new(), 0);
    for (n, (kind, ask)) in q.iter().enumerate() {
        core.lock().unwrap().smart.fetching = Some((n, q.len()));
        wake();
        for _ in 0..2 {
            if let Ok(t) = net("query.wikidata.org", "/sparql", Some(&format!("query={}", smart::code(ask)))) { if smart::rows(kind, &t, &mut text) > 0 { good += 1; break; } }
            pause(9000);
        }
        // Without a connection there is no point in going on
        if n == 2 && good == 0 { break; }
    }
    // Never replace a good download with a half one
    let ok = good * 2 > q.len() && write_safely(big, &smart::squeeze(&text)).is_ok();
    let mut c = core.lock().unwrap();
    c.smart.fetching = None;
    c.smart.fetched = ok;
    if asked { c.tell(if ok { "The new knowledge is in" } else { "The download didn't work. Try again later." }, false); }
    drop(c);
    wake();
}
fn save_smart(c: &Core) { if let Ok(d) = serde_json::to_vec(&c.smart.learned) { let _ = write_safely(&c.root.join("smart.json"), &d); } }

fn watcher(core: Arc<Mutex<Core>>, wake: impl Fn() + Send + 'static) {
    let songs = core.lock().unwrap().songs();
    let print = |dir: &Path| {
        let mut f = vec![];
        walk(dir, &mut f, 0);
        let mut dirs: Vec<PathBuf> = std::fs::read_dir(dir.join(FOLDER)).into_iter().flatten().flatten().map(|d| d.path()).collect();
        dirs.append(&mut f);
        dirs.sort();
        dirs.iter().flat_map(|p| p.to_string_lossy().into_owned().into_bytes()).fold(7u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
    };
    let mut before = print(&songs);
    let mut sizes: HashMap<PathBuf, u64> = HashMap::new();
    loop {
        // Look at files we know nothing about yet
        let todo: Vec<(String, PathBuf, Option<(u64, u64)>)> = { let c = core.lock().unwrap(); c.files.iter().map(|f| (f.id.clone(), f.path.clone(), c.library.infos.get(&f.id).filter(|i| i.version == 3).map(|i| (i.size, i.changed)))).collect() };
        for (id, path, known) in todo {
            if known.is_some() && known == stamp(&path) { continue; }
            let i = examine(&path);
            let mut c = core.lock().unwrap();
            if c.find(&id).is_some() { c.library.infos.insert(id, i); c.save_soon(); }
            drop(c);
            wake();
        }
        std::thread::sleep(Duration::from_millis(1500));
        let now = print(&songs);
        if now != before { before = now; core.lock().unwrap().refresh(); wake(); }
        let Some(dir) = downloads() else { continue };
        let there: Vec<PathBuf> = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| surely(p)).collect();
        let name = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let mut c = core.lock().unwrap();
        let Some(seen) = c.library.seen.clone().filter(|_| c.settings.import) else { // from now on, only new files count
            let all: HashSet<String> = there.iter().map(|p| name(p)).collect();
            if c.library.seen.as_ref() != Some(&all) { c.library.seen = Some(all); c.save_soon(); }
            continue;
        };
        let mut ready = vec![];
        for p in there.iter().filter(|p| !seen.contains(&name(p))) {
            let size = stamp(p).map_or(0, |s| s.0);
            if size > 0 && sizes.insert(p.clone(), size) == Some(size) { ready.push(p.clone()); } // finished downloading
        }
        if ready.is_empty() { continue; }
        c.library.seen.as_mut().unwrap().extend(ready.iter().map(|p| name(p)));
        let view = std::mem::replace(&mut c.view, View::All); // never into the open playlist
        c.add(&ready);
        c.view = view;
        if let Some(t) = &mut c.toast { t.text = format!("From Downloads: {}", t.text); }
        before = print(&songs);
        drop(c);
        wake();
    }
}

pub fn background(core: Arc<Mutex<Core>>, keys: Receiver<Hotkey>, wake: impl Fn() + Send + Sync + Clone + 'static) {
    let (c, w) = (core.clone(), wake.clone());
    std::thread::spawn(move || sorter(c, w, &smart::fetch_gently));
    let (c, w) = (core.clone(), wake.clone());
    std::thread::spawn(move || watcher(c, w));
    let mut own = crate::input::OwnWindow::new();
    std::thread::spawn(move || loop {
        let key = keys.recv_timeout(Duration::from_millis(12));
        let ours = front() == Front::Ours;
        let direct = own.pressed(ours);
        let heard = !direct.is_empty();
        if let Ok(mut c) = core.lock() {
            c.tick();
            // Only one of the two sources counts at a time, so no press is handled twice
            if let (Ok(k), true) = (&key, !ours || cfg!(not(windows))) { c.hotkey(k.clone(), ours); }
            for k in direct { c.hotkey(k, true); }
        }
        if heard { wake(); }
        match key {
            Ok(_) => wake(),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => std::thread::sleep(Duration::from_millis(12)),
            _ => {}
        }
    });
}
