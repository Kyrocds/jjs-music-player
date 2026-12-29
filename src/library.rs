//! What the app remembers about songs, and playlists that are real folders.
use crate::{core::Mode, input::Hotkey, shape::Sound};
use serde::{Deserialize, Serialize};
use std::{collections::{HashMap, HashSet}, path::{Path, PathBuf}};

/// Settings of one song
#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct Prefs { pub speed: u32, pub pitch: i32, pub instrument: Option<Mode>, pub sound: Sound, pub plays: u32, pub last: u64,
    pub stars: u8, pub part: Option<(f64, f64)>, pub marks: Vec<f64>, pub record: u64, pub at: f64 }
impl Default for Prefs {
    fn default() -> Self { Prefs { speed: 100, pitch: 0, instrument: None, sound: Sound::default(), plays: 0, last: 0, stars: 0, part: None, marks: vec![], record: 0, at: 0.0 } }
}

/// Facts about a file, worked out once in the background
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Info { pub size: u64, pub changed: u64, pub length: f64, pub pace: f64, pub drums: bool, pub pitched: bool, pub keys: bool, pub print: u64, pub broken: bool, pub odd: bool, pub notes: u32, pub version: u8 }

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Stats { pub seconds: f64, pub notes: u64, pub songs: u32, pub days: std::collections::BTreeMap<u64, f64>, pub practice: u32, pub best_combo: u32, pub made: u32, pub human: f64, pub done: Vec<String> }

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Item { pub id: String, pub file: String }

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Playlist { pub name: String, pub color: usize, pub songs: Vec<Item>, pub hotkey: Option<Hotkey> }

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Library {
    pub songs: HashMap<String, Prefs>,
    pub infos: HashMap<String, Info>,
    pub favorites: Vec<String>,
    /// A drum file and a piano file that are the same song
    pub links: Vec<(String, String)>,
    pub lists: Vec<Playlist>,
    pub stats: Stats,
    /// Downloads that were already there or already imported
    pub seen: Option<HashSet<String>>,
}

pub const FOLDER: &str = "Playlists";
const FAR: [&str; 22] = ["con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9",
    "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9"];

/// A name Windows accepts for a file or folder
pub fn clean_name(name: &str, fallback: &str) -> String {
    let n: String = name.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '-' } else { c }).take(120).collect();
    let n = n.trim().trim_end_matches(['.', ' ']).to_string();
    if n.is_empty() { return fallback.into(); }
    if FAR.contains(&n.split('.').next().unwrap_or("").trim().to_lowercase().as_str()) { format!("{n}_") } else { n }
}

/// A path that isn't taken yet: "Song.mid", "Song 2.mid", ...
pub fn free(dir: &Path, file: &str) -> PathBuf {
    let p = Path::new(file);
    let (stem, ext) = (p.file_stem().unwrap_or_default().to_string_lossy(), p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default());
    (1..).map(|n| dir.join(if n == 1 { file.to_string() } else { format!("{stem} {n}{ext}") })).find(|p| p.symlink_metadata().is_err()).unwrap()
}

/// Both names point to the same data where possible, so playlists take no extra space
pub fn link(from: &Path, to: &Path) -> std::io::Result<()> { std::fs::hard_link(from, to).or_else(|_| std::fs::copy(from, to).map(|_| ())) }

/// Moves even between drives
pub fn shift(from: &Path, to: &Path) -> std::io::Result<()> {
    if let Some(d) = to.parent() { std::fs::create_dir_all(d)?; }
    std::fs::rename(from, to).or_else(|_| { std::fs::copy(from, to)?; std::fs::remove_file(from) })
}

/// Writes completely or not at all, so a crash can't leave half a file
pub fn write_safely(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let temp = path.with_extension("tmp");
    std::fs::write(&temp, data)?;
    if std::fs::rename(&temp, path).is_ok() { return Ok(()); }
    // Some folders allow writing but not replacing a file this way
    std::fs::write(path, data)?;
    let _ = std::fs::remove_file(&temp);
    Ok(())
}

impl Library {
    pub fn load(root: &Path) -> Option<Self> {
        let data = std::fs::read(root.join("library.json")).ok()?;
        match serde_json::from_slice(&data) {
            Ok(l) => Some(l),
            Err(_) => { let _ = std::fs::rename(root.join("library.json"), free(root, "library damaged.json")); None }
        }
    }
    pub fn save(&self, root: &Path) { if let Ok(d) = serde_json::to_vec(self) { let _ = write_safely(&root.join("library.json"), &d); } }

    /// A file got a new place: keep its settings, star and playlists
    pub fn rekey(&mut self, old: &str, new: &str) {
        if let Some(p) = self.songs.remove(old) { self.songs.insert(new.into(), p); }
        if let Some(p) = self.infos.remove(old) { self.infos.insert(new.into(), p); }
        self.favorites.iter_mut().filter(|f| *f == old).for_each(|f| *f = new.into());
        for l in &mut self.links { if l.0 == old { l.0 = new.into(); } if l.1 == old { l.1 = new.into(); } }
        for i in self.lists.iter_mut().flat_map(|l| &mut l.songs) { if i.id == old { i.id = new.into(); } }
    }
    pub fn free_list_name(&self, songs: &Path, name: &str, except: Option<usize>) -> String {
        let base = clean_name(name, "Playlist");
        (1..).map(|n| if n == 1 { base.clone() } else { format!("{base} {n}") }).find(|n| {
            !self.lists.iter().enumerate().any(|(i, l)| Some(i) != except && l.name.eq_ignore_ascii_case(n))
                && (except.is_some_and(|e| self.lists[e].name.eq_ignore_ascii_case(n)) || !songs.join(FOLDER).join(n).exists())
        }).unwrap()
    }

    /// Makes playlists and their folders agree. Returns the ids of songs that live only in a playlist folder.
    /// `found`: every song file, as ids. Returns None if a playlist folder could not be read.
    pub fn sync(&mut self, songs: &Path, found: &[String]) -> Vec<String> {
        let base = songs.join(FOLDER);
        let _ = std::fs::create_dir_all(&base);
        let Ok(dirs) = std::fs::read_dir(&base) else { return vec![] };
        let names: Vec<String> = dirs.flatten().filter(|d| d.file_type().is_ok_and(|t| t.is_dir())).map(|d| d.file_name().to_string_lossy().into_owned()).collect();
        self.lists.retain(|l| names.iter().any(|n| n.eq_ignore_ascii_case(&l.name)));
        let mut new: Vec<&String> = names.iter().filter(|n| !self.lists.iter().any(|l| l.name.eq_ignore_ascii_case(n))).collect();
        new.sort();
        for n in new { self.lists.push(Playlist { name: n.clone(), color: self.lists.len() % 8, ..Default::default() }); }
        for l in &mut self.lists { if let Some(n) = names.iter().find(|n| n.eq_ignore_ascii_case(&l.name)) { l.name = n.clone(); } }

        let prefix = format!("{FOLDER}/");
        let mut known: HashSet<String> = found.iter().filter(|f| !f.starts_with(&prefix)).cloned().collect();
        let mut by_name: HashMap<String, Vec<String>> = HashMap::new();
        for k in &known { by_name.entry(k.rsplit('/').next().unwrap_or(k).to_lowercase()).or_default().push(k.clone()); }
        let mut inside: HashMap<String, Vec<String>> = HashMap::new();
        for f in found.iter().filter_map(|f| f.strip_prefix(&prefix)) {
            if let Some((dir, file)) = f.split_once('/') { inside.entry(dir.to_lowercase()).or_default().push(file.to_string()); }
        }
        let mut only = vec![];
        for l in &mut self.lists {
            let files = inside.remove(&l.name.to_lowercase()).unwrap_or_default();
            l.songs.retain(|i| files.iter().any(|f| *f == i.file));
            for file in files {
                let own = format!("{prefix}{}/{file}", l.name);
                let at = l.songs.iter().position(|i| i.file == file);
                if at.is_some_and(|a| known.contains(&l.songs[a].id)) { continue; }
                // Is it the same file as one in the library?
                let name = file.rsplit('/').next().unwrap_or(&file).to_lowercase();
                let path = songs.join(&own);
                let size = std::fs::metadata(&path).map(|m| m.len()).ok();
                let twin = by_name.get(&name).into_iter().flatten().find(|k| {
                    let other = songs.join(k);
                    std::fs::metadata(&other).map(|m| m.len()).ok() == size && std::fs::read(&other).ok() == std::fs::read(&path).ok()
                }).cloned();
                let id = twin.unwrap_or_else(|| {
                    known.insert(own.clone());
                    by_name.entry(name).or_default().push(own.clone());
                    only.push(own.clone());
                    own
                });
                match at { Some(a) => l.songs[a].id = id, None => if !l.songs.iter().any(|i| i.id == id) { l.songs.push(Item { id, file }) } }
            }
        }
        only
    }
}
