//! Options, tools and editor tools. Each is one line in a table, the pages build themselves from it.
use crate::{arrange::{self, is_black, piano_key, Event}, core::*, fx, human::PLAYERS, library::Prefs, model::*};
use std::collections::{BTreeMap, HashSet};
use std::time::{Duration, Instant};

// ---------------------------------------------------------------- options
pub enum Kind { Switch, Slide(f32, f32, &'static str), Pick(&'static [&'static str]) }
pub struct Opt { pub id: &'static str, pub group: &'static str, pub name: &'static str, pub about: &'static str, pub kind: Kind, pub base: f32 }
const fn o(id: &'static str, group: &'static str, name: &'static str, kind: Kind, base: f32, about: &'static str) -> Opt { Opt { id, group, name, about, kind, base } }
use Kind::*;
pub const OPT_GROUPS: [&str; 5] = ["Falling notes", "On the stage", "Playing", "Practice", "Song list and window"];
pub static OPTS: [Opt; 68] = [
    o("view", "Falling notes", "Look ahead", Slide(0.8, 6.0, " s"), 2.4, "How early you see the notes"),
    o("width", "Falling notes", "Note width", Slide(50.0, 120.0, "%"), 100.0, ""),
    o("round", "Falling notes", "Round corners", Slide(0.0, 10.0, ""), 6.0, ""),
    o("glow", "Falling notes", "Glow", Slide(0.0, 100.0, "%"), 22.0, "Light around notes that are playing"),
    o("colors", "Falling notes", "Colors", Pick(&["Two tones", "Rainbow", "One color", "Two hands", "Octaves", "Black and white"]), 0.0, "For the piano"),
    o("border", "Falling notes", "Outlines", Switch, 0.0, "A thin line around each note"),
    o("letters", "Falling notes", "Letters on the notes", Switch, 0.0, "Shows the key to press on each note"),
    o("shifted", "Falling notes", "Mark Shift notes", Switch, 0.0, "A dot on notes that need Shift"),
    o("sudden", "Falling notes", "Appear late", Switch, 0.0, "Notes only show in the lower half"),
    o("hidden", "Falling notes", "Disappear early", Switch, 0.0, "Notes fade out before they arrive"),
    o("mirror", "Falling notes", "Mirror", Switch, 0.0, "Swaps left and right"),
    o("ring", "Falling notes", "Rings", Switch, 0.0, "A ring spreads from every hit"),
    o("beatlines", "On the stage", "Beat lines", Switch, 0.0, "A line for each beat"),
    o("barnumbers", "On the stage", "Bar numbers", Switch, 0.0, ""),
    o("nokeys", "On the stage", "Hide the keyboard", Switch, 0.0, "More room for the notes"),
    o("keyheight", "On the stage", "Keyboard height", Slide(50.0, 150.0, "%"), 100.0, ""),
    o("keyletters", "On the stage", "Letters on the keyboard", Switch, 1.0, ""),
    o("chords", "On the stage", "Chord names", Switch, 0.0, "Shows which chord is playing"),
    o("nowkeys", "On the stage", "Pressed keys", Switch, 0.0, "Shows the keys that go down right now"),
    o("counter", "On the stage", "Note counter", Switch, 0.0, "How many notes were played so far"),
    o("nps", "On the stage", "Notes per second", Switch, 0.0, ""),
    o("left", "On the stage", "Time left", Switch, 0.0, ""),
    o("clock", "On the stage", "Clock", Switch, 0.0, "The time of day"),
    o("nextsong", "On the stage", "Next song", Switch, 1.0, "Shows what comes next in the last 15 seconds"),
    o("bigcount", "On the stage", "Big countdown", Switch, 1.0, ""),
    o("titlecard", "On the stage", "Title card", Switch, 1.0, "The name of the song when it starts"),
    o("map", "On the stage", "Song map", Switch, 0.0, "The whole song at a glance, on top of the stage"),
    o("pulse", "On the stage", "Pulse", Switch, 0.0, "The background glows on every beat"),
    o("dust", "On the stage", "Dust", Switch, 0.0, "Slow dots in the background"),
    o("shake", "On the stage", "Shake", Switch, 0.0, "The stage shakes on kicks and deep notes"),
    o("dark", "On the stage", "Darkness", Slide(0.0, 100.0, "%"), 18.0, "Behind the notes"),
    o("restart", "Playing", "Previous starts over", Switch, 0.0, "Only jumps back a song in the first three seconds"),
    o("resume", "Playing", "Remember the place", Switch, 0.0, "Songs go on where you left them"),
    o("autostar", "Playing", "Favorite by itself", Slide(0.0, 30.0, " plays"), 0.0, "After this many plays. 0 is off."),
    o("skipodd", "Playing", "Skip problem files", Switch, 1.0, "Next song leaves out broken files"),
    o("skiplong", "Playing", "Skip long songs", Slide(0.0, 20.0, " min"), 0.0, "Next song leaves out anything longer. 0 is off."),
    o("skiptoday", "Playing", "Nothing twice a day", Switch, 0.0, "Next song leaves out what you played today"),
    o("fair", "Playing", "Fair shuffle", Switch, 0.0, "Shuffle prefers songs you rarely play"),
    o("samecat", "Playing", "Stay in the mood", Switch, 0.0, "Shuffle stays in the same smart category"),
    o("stopafter", "Playing", "Stop after some songs", Slide(0.0, 50.0, " songs"), 0.0, "0 is off"),
    o("automini", "Playing", "Mini player by itself", Switch, 0.0, "Switches over when a song starts in the game"),
    o("newspeed", "Playing", "Speed of new songs", Slide(50.0, 150.0, "%"), 100.0, "For songs you never changed"),
    o("newlevel", "Playing", "Level of new songs", Pick(&["Easy", "Normal", "Full"]), 1.0, "For songs you never changed"),
    o("loopgap", "Playing", "Rest between loops", Slide(0.0, 5.0, " s"), 0.0, ""),
    o("loops", "Playing", "Loop rounds", Slide(0.0, 50.0, ""), 0.0, "Goes on with the song after this many. 0 is endless."),
    o("trainstep", "Playing", "Trainer step", Slide(1.0, 20.0, "%"), 5.0, "How much faster each round gets"),
    o("traingoal", "Playing", "Trainer goal", Slide(50.0, 200.0, "%"), 100.0, "Stops getting faster here"),
    o("hotstep", "Playing", "Hotkey speed step", Slide(1.0, 25.0, "%"), 5.0, "For Slower and Faster"),
    o("maxkeys", "Playing", "Keys at once", Slide(0.0, 10.0, ""), 0.0, "For games that miss big chords. 0 is off."),
    o("maxnps", "Playing", "Notes per second at most", Slide(0.0, 40.0, ""), 0.0, "For games that can't keep up. 0 is off."),
    o("newplayer", "Playing", "Another player each time", Switch, 0.0, "Humanoid mode picks a new personality for each song"),
    o("announce", "Playing", "Announce songs", Switch, 0.0, "A message with the name when the song changes"),
    o("strict", "Practice", "How exact", Slide(50.0, 300.0, " ms"), 150.0, "How far off a note may be"),
    o("lives", "Practice", "Lives", Slide(0.0, 50.0, ""), 0.0, "The round ends after this many misses. 0 is off."),
    o("practspeed", "Practice", "Practice speed", Slide(25.0, 100.0, "%"), 100.0, "Slower than the song itself"),
    o("speedup", "Practice", "Reward", Switch, 0.0, "95% right makes the next round 5% faster"),
    o("kind", "Practice", "Forgive wrong keys", Switch, 0.0, "They don't end your row"),
    o("hint", "Practice", "Next key", Switch, 1.0, "Shows the next key in big letters"),
    o("prepart", "Practice", "Only the loop", Switch, 0.0, "Practises only the part between A and B"),
    o("leadin", "Practice", "Time to get ready", Slide(1.0, 6.0, " s"), 2.5, ""),
    o("ownkeys", "Practice", "Stage follows your keys", Switch, 1.0, "The keyboard lights up when you press"),
    o("rows", "Song list and window", "Row height", Slide(26.0, 64.0, ""), 44.0, "Small rows hide the details"),
    o("showcat", "Song list and window", "Show the category", Switch, 0.0, "In each row, instead of the file type"),
    o("numbers", "Song list and window", "Numbers", Switch, 0.0, "Counts the songs in the list"),
    o("oneclick", "Song list and window", "One click plays", Switch, 0.0, ""),
    o("scale", "Song list and window", "Size of everything", Slide(80.0, 140.0, "%"), 100.0, ""),
    o("motion", "Song list and window", "Animation speed", Slide(40.0, 300.0, "%"), 100.0, ""),
    o("still", "Song list and window", "No animations", Switch, 0.0, "Everything changes at once"),
];
pub fn base(id: &str) -> f32 { OPTS.iter().find(|o| o.id == id).map_or(0.0, |o| o.base) }

// ---------------------------------------------------------------- tools
pub enum Out { Copy(String), Save(String, &'static str, Vec<u8>) }
pub struct Tool { pub name: &'static str, pub group: &'static str, pub about: &'static str, pub run: fn(&mut Core, &[String]) }
const fn t(group: &'static str, name: &'static str, about: &'static str, run: fn(&mut Core, &[String])) -> Tool { Tool { name, group, about, run } }
pub const TOOL_GROUPS: [&str; 7] = ["This song", "Jump and loop", "Make playlists", "Current playlist", "Queue", "Library", "App"];

fn cur(c: &Core) -> Option<Entry> { c.song.clone() }
fn list(c: &mut Core) -> Option<usize> { if let View::List(i) = c.view { if i < c.library.lists.len() { return Some(i); } } c.tell("Open a playlist first", false); None }
fn make(c: &mut Core, name: &str, ids: Vec<String>) { if ids.is_empty() { c.tell("No song fits", false); return; } let n = ids.len(); let l = c.new_list(name); c.add_to_list(l, &ids, None); c.view = View::List(l); c.tell(format!("{name}: {n} songs"), false); }
fn speed(c: &mut Core, v: u32) { c.tune(|p| p.speed = v); let s = c.now_prefs().speed; c.tell(format!("Speed {s}%"), false); }
fn all(c: &Core) -> Vec<Entry> { c.list(View::All) }
fn by(c: &Core, keep: impl Fn(&Entry, &crate::library::Info, &Prefs) -> bool) -> Vec<String> { all(c).into_iter().filter(|f| c.library.infos.get(&f.id).is_some_and(|i| !i.broken && keep(f, i, &c.prefs(&f.id)))).map(|f| f.id).collect() }
fn pace(c: &Core, id: &str) -> f64 { c.library.infos.get(id).map_or(0.0, |i| i.pace) }
fn order(c: &mut Core, f: impl Fn(&Core, &mut Vec<crate::library::Item>)) { if let Some(i) = list(c) { let mut v = c.library.lists[i].songs.clone(); f(c, &mut v); c.library.lists[i].songs = v; c.save_soon(); c.tell("Done", false); } }
fn mixed<T>(c: &mut Core, v: &mut [T]) { for i in (1..v.len()).rev() { let j = (c.random() * (i + 1) as f64) as usize; v.swap(i, j.min(i)); } }
/// Loudest or quietest 8 seconds: (start, notes)
fn spot(c: &Core, most: bool) -> Option<f64> {
    let b = &c.bars;
    if b.is_empty() { return None; }
    let n = |t: f64| b.partition_point(|x| x.0 < t + 8.0) - b.partition_point(|x| x.0 < t);
    let v: Vec<(usize, f64)> = (0..((c.length - 8.0).max(1.0)) as usize).map(|t| (n(t as f64), t as f64)).filter(|x| most || x.0 > 0).collect();
    if most { v.iter().max_by_key(|x| (x.0, std::cmp::Reverse(x.1 as u64))) } else { v.iter().min_by_key(|x| x.0) }.map(|x| x.1)
}
fn beat_len(c: &Core) -> f64 { c.raw.as_ref().map_or(0.5, |r| { let b = r.tempo.beat(c.now() * c.now_prefs().speed as f64 / 100.0 + c.offset); r.tempo.at(b + 1.0) - r.tempo.at(b) }) * 100.0 / c.now_prefs().speed.max(25) as f64 }
fn bar_len(c: &Core) -> f64 { (beat_len(c) * c.raw.as_ref().map_or(4.0, |r| r.bar)).max(0.2) }
fn loop_at(c: &mut Core, a: f64, b: f64) { let k = c.now_prefs().speed as f64 / 100.0; let len = c.length; let (a, b) = (a.max(0.0), b.min(len)); if b - a < 0.3 { return; } if let Some(s) = cur(c) { c.library.songs.entry(s.id).or_default().part = Some((a * k, b * k)); c.save_soon(); } c.seek(a); c.tell(format!("Loop of {:.0} seconds", b - a), false); }
fn marks(c: &mut Core, m: Vec<f64>) { let k = c.now_prefs().speed as f64 / 100.0; let n = m.len(); if let Some(s) = cur(c) { c.library.songs.entry(s.id).or_default().marks = m.into_iter().map(|x| x * k).collect(); c.save_soon(); } c.tell(format!("{n} marks"), false); }
fn fit(c: &mut Core, secs: f64) { let full = c.length * c.now_prefs().speed as f64 / 100.0; if full > 0.0 { speed(c, (full / secs * 100.0).round().clamp(25.0, 200.0) as u32); } }
fn rename_all(c: &mut Core, ids: &[String], f: fn(&str) -> String) {
    let v: Vec<Entry> = if ids.is_empty() { cur(c).into_iter().collect() } else { ids.iter().filter_map(|i| c.find(i).cloned()).collect() };
    let mut n = 0;
    for e in v { let new = f(&e.name); if !new.trim().is_empty() && new != e.name { c.rename_song(&e.id, new.trim()); n += 1; } }
    c.tell(if n == 0 { "The names are fine already".into() } else { format!("Renamed {n}") }, false);
}
pub fn tidy(n: &str) -> String {
    let mut s = n.replace('_', " ");
    for j in [".mid", ".midi", "(WIP)", "(W.I.P)", "(wip)", "[WIP]", "(1)", "(2)", "(3)", " - Copy", " - Kopie", "????"] { s = s.replace(j, " "); }
    let w: Vec<&str> = s.split_whitespace().collect();
    // "37848 Song" starts with the number of an upload
    let w = if w.len() > 1 && w[0].len() >= 4 && w[0].chars().all(|c| c.is_ascii_digit()) { &w[1..] } else { &w[..] };
    w.join(" ").trim_matches(|c: char| c == '-' || c == '–' || c == ' ').to_string()
}
fn title(n: &str) -> String { n.split(' ').map(|w| { let mut c = w.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str()) }).collect::<Vec<_>>().join(" ") }
fn unbracket(n: &str) -> String { let (mut o, mut d) = (String::new(), 0); for c in n.chars() { match c { '(' | '[' => d += 1, ')' | ']' => d = (d - 1).max(0), c if d == 0 => o.push(c), _ => {} } } o.split_whitespace().collect::<Vec<_>>().join(" ") }
fn swap_dash(n: &str) -> String { n.split_once(" - ").map_or(n.to_string(), |(a, b)| format!("{} - {}", b.trim(), a.trim())) }
fn timer(c: &mut Core, m: u64) { c.sleep = Some(Instant::now() + Duration::from_secs(m * 60)); c.tell(format!("The music stops in {m} minutes"), false); }
fn hard(c: &Core) -> (f64, &'static str) {
    if c.bars.is_empty() { return (0.0, "empty"); }
    let most = spot(c, true).map_or(0, |t| c.bars.partition_point(|x| x.0 < t + 8.0) - c.bars.partition_point(|x| x.0 < t)) as f64 / 8.0;
    let v = most * 0.7 + c.bars.len() as f64 / c.length.max(1.0) * 0.6;
    (v, match v as u32 { 0..=3 => "very easy", 4..=6 => "easy", 7..=10 => "medium", 11..=15 => "hard", 16..=24 => "very hard", _ => "not for humans" })
}
fn week(c: &Core) -> f64 { let d = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86400); c.library.stats.days.iter().filter(|x| *x.0 + 7 > d).map(|x| x.1).sum() }

pub static TOOLS: [Tool; 110] = [
    t("This song", "Half speed", "", |c, _| speed(c, 50)),
    t("This song", "Three quarter speed", "", |c, _| speed(c, 75)),
    t("This song", "Normal speed", "", |c, _| speed(c, 100)),
    t("This song", "Faster by a quarter", "", |c, _| speed(c, 125)),
    t("This song", "Double speed", "", |c, _| speed(c, 200)),
    t("This song", "Fit into one minute", "Changes the speed so it lasts a minute", |c, _| fit(c, 60.0)),
    t("This song", "Fit into two minutes", "", |c, _| fit(c, 120.0)),
    t("This song", "Fit into three minutes", "", |c, _| fit(c, 180.0)),
    t("This song", "Fewest black keys", "Finds the pitch that needs Shift the least", |c, _| { if c.is_drums() || c.events.is_empty() { c.tell("This is for piano songs", false); return; } let now = c.now_prefs().pitch; let best = (-6..=6).min_by_key(|d: &i32| (c.events.iter().filter(|e| is_black((e.sound as i32 + d).rem_euclid(12) as u8)).count(), d.abs())).unwrap_or(0); c.tune(|p| { p.sound.best_pitch = false; p.pitch = now + best }); let n = c.events.iter().filter(|e| e.shift).count() * 100 / c.events.len().max(1); c.tell(format!("Pitch {:+}, {n}% black keys", now + best), false); }),
    t("This song", "Normal pitch", "", |c, _| { c.tune(|p| p.pitch = 0); c.tell("Pitch 0", false); }),
    t("This song", "Octave up", "", |c, _| c.tune(|p| p.pitch += 12)),
    t("This song", "Octave down", "", |c, _| c.tune(|p| p.pitch -= 12)),
    t("This song", "Surprise me", "Three random effects", |c, _| { let mine = if c.is_drums() { 1 } else { 2 }; let v: Vec<&str> = fx::ALL.iter().filter(|f| f.on & mine != 0 && !["second", "strong", "weak", "reverse"].contains(&f.id)).map(|f| f.id).collect(); let mut m = BTreeMap::new(); for _ in 0..3 { let i = (c.random() * v.len() as f64) as usize; let s = 30 + (c.random() * 70.0) as u8; m.insert(v[i.min(v.len() - 1)].to_string(), s); } let names: Vec<&str> = m.keys().filter_map(|k| fx::find(k)).map(|f| f.name).collect(); let text = names.join(", "); c.tune(|p| p.sound.fx = m); c.tell(text, false); }),
    t("This song", "Remove all effects", "", |c, _| { c.tune(|p| p.sound.fx.clear()); c.tell("All effects are off", false); }),
    t("This song", "Mix up the drums", "Every drum gets another place", |c, _| { let mut v = [0u8, 1, 2, 3, 4, 5, 6, 7]; mixed(c, &mut v); c.tune(|p| p.sound.swap = v); c.tell("The drums have changed places", false); }),
    t("This song", "Which key?", "Tells the musical key", |c, _| { if c.is_drums() || c.events.is_empty() { c.tell("Drums have no key", false); return; } let (k, m) = fx::key_of(&c.events); c.tell(format!("{} {}", fx::NOTES[k as usize], if m { "minor" } else { "major" }), false); }),
    t("This song", "Which tempo?", "Beats per minute at this place", |c, _| { let b = 60.0 / beat_len(c).max(0.01); c.tell(format!("{b:.0} beats per minute"), false); }),
    t("This song", "How hard is it?", "", |c, _| { let (v, w) = hard(c); let at = spot(c, true).unwrap_or(0.0) as u64; c.tell(format!("{} of 30, {w}. The hardest part is at {}:{:02}.", v.min(30.0) as u32, at / 60, at % 60), false); }),
    t("This song", "Which keys?", "The range, and how often Shift is needed", |c, _| { if c.is_drums() || c.events.is_empty() { c.tell("This is for piano songs", false); return; } let n = |p: u8| format!("{}{}", fx::NOTES[p as usize % 12], p as i32 / 12 - 1); let (a, b) = (c.events.iter().map(|e| e.sound).min().unwrap(), c.events.iter().map(|e| e.sound).max().unwrap()); let s = c.events.iter().filter(|e| e.shift).count() * 100 / c.events.len(); c.tell(format!("From {} to {}, {s}% with Shift", n(a), n(b)), false); }),
    t("This song", "Most used key", "", |c, _| { let mut m: BTreeMap<(u8, bool), usize> = BTreeMap::new(); for e in &c.events { *m.entry((e.key, e.shift)).or_default() += 1; } if let Some((k, n)) = m.into_iter().max_by_key(|x| x.1) { c.tell(format!("{}{}, {n} times", if k.1 { "Shift + " } else { "" }, (k.0 as char).to_ascii_uppercase()), false); } }),
    t("This song", "Copy the settings", "Speed, pitch, sound and effects of this song", |c, _| { c.copied = Some(c.now_prefs()); c.tell("Copied. Open another song and paste them.", false); }),
    t("This song", "Paste the settings", "", |c, _| { let Some(o) = c.copied.clone() else { c.tell("Copy the settings of a song first", false); return }; c.tune(|p| { p.speed = o.speed; p.pitch = o.pitch; p.sound = Sound0(&o); }); c.tell("Pasted", false); }),
    t("This song", "Paste the settings into marked songs", "Mark songs with Ctrl or Shift first", |c, ids| { let Some(o) = c.copied.clone() else { c.tell("Copy the settings of a song first", false); return }; for i in ids { let p = c.library.songs.entry(i.clone()).or_default(); p.speed = o.speed; p.pitch = o.pitch; p.sound = Sound0(&o); } c.tune(|_| {}); c.tell(format!("Pasted into {} songs", ids.len()), false); }),
    t("This song", "Back to the original", "Resets everything you changed about it", |c, _| { c.tune(|p| { p.speed = 100; p.pitch = 0; p.sound = Default::default(); p.part = None; p.marks.clear(); }); c.tell("Back to normal", false); }),
    t("This song", "Copy the name", "", |c, _| if let Some(s) = cur(c) { c.out = Some(Out::Copy(s.name)); c.tell("Copied", false); }),
    t("This song", "Copy the piano sheet", "The letters to type, ready to paste", |c, _| { let x = (!c.is_drums()).then(|| c.export("txt")).flatten(); match x { Some(d) => { c.out = Some(Out::Copy(String::from_utf8_lossy(&d).into_owned())); c.tell("The sheet is copied", false); } None => c.tell("This is for piano songs", false) } }),
    t("This song", "Tidy up the name", "Removes numbers, (WIP), underscores and the like. Works on marked songs too.", |c, i| rename_all(c, i, tidy)),
    t("This song", "Capital letters", "Every word starts with one. Works on marked songs too.", |c, i| rename_all(c, i, title)),
    t("This song", "Name without brackets", "Works on marked songs too.", |c, i| rename_all(c, i, unbracket)),
    t("This song", "Swap artist and title", "\"A - B\" becomes \"B - A\". Works on marked songs too.", |c, i| rename_all(c, i, swap_dash)),
    t("This song", "Try the keys in the game", "Presses each drum, or a scale, so you can check the keys", |c, _| { c.stop(); let v: Vec<Event> = if c.is_drums() { c.keys().iter().enumerate().map(|(i, k)| Event { start: i as f64 * 0.6, end: i as f64 * 0.6, key: *k, shift: false, sound: DRUM_SOUND[i], vel: 110 }).collect() } else { (c.settings.low..=c.settings.high).enumerate().map(|(i, p)| { let (key, shift) = piano_key(p); Event { start: i as f64 * 0.15, end: i as f64 * 0.15 + 0.12, key, shift, sound: p, vel: 100 } }).collect() }; c.play_events(v); c.tell("Click into the game to hear every key", false); }),

    t("Jump and loop", "Five seconds back", "", |c, _| { let t = c.now(); c.seek(t - 5.0) }),
    t("Jump and loop", "Five seconds ahead", "", |c, _| { let t = c.now(); c.seek(t + 5.0) }),
    t("Jump and loop", "One bar back", "", |c, _| { let (t, b) = (c.now(), bar_len(c)); c.seek(t - b) }),
    t("Jump and loop", "One bar ahead", "", |c, _| { let (t, b) = (c.now(), bar_len(c)); c.seek(t + b) }),
    t("Jump and loop", "To the start", "", |c, _| c.seek(0.0)),
    t("Jump and loop", "To the middle", "", |c, _| { let l = c.length; c.seek(l / 2.0) }),
    t("Jump and loop", "To the busiest part", "", |c, _| if let Some(t) = spot(c, true) { c.seek(t) }),
    t("Jump and loop", "To the calmest part", "", |c, _| if let Some(t) = spot(c, false) { c.seek(t) }),
    t("Jump and loop", "Somewhere", "A random place", |c, _| { let l = c.length * c.random(); c.seek(l) }),
    t("Jump and loop", "Last mark", "Jumps back to the mark before this place", |c, _| { let k = c.now_prefs().speed as f64 / 100.0; let n = c.now(); if let Some(m) = c.now_prefs().marks.iter().map(|m| m / k).rfind(|m| *m < n - 1.0) { c.seek(m) } else { c.seek(0.0) } }),
    t("Jump and loop", "Loop the hardest part", "", |c, _| if let Some(t) = spot(c, true) { loop_at(c, t, t + 8.0) }),
    t("Jump and loop", "Loop this bar", "", |c, _| { let (t, b) = (c.now(), bar_len(c)); let a = (t / b).floor() * b; loop_at(c, a, a + b) }),
    t("Jump and loop", "Loop four bars from here", "", |c, _| { let (t, b) = (c.now(), bar_len(c)); let a = (t / b).floor() * b; loop_at(c, a, a + b * 4.0) }),
    t("Jump and loop", "Loop eight bars from here", "", |c, _| { let (t, b) = (c.now(), bar_len(c)); let a = (t / b).floor() * b; loop_at(c, a, a + b * 8.0) }),
    t("Jump and loop", "Next piece", "Moves the loop on by its own length", |c, _| if let Some((a, b)) = c.part() { loop_at(c, b, b + b - a) } else { c.tell("There is no loop yet", false) }),
    t("Jump and loop", "Piece before", "Moves the loop back by its own length", |c, _| if let Some((a, b)) = c.part() { loop_at(c, (a - (b - a)).max(0.0), a) } else { c.tell("There is no loop yet", false) }),
    t("Jump and loop", "Loop twice as long", "", |c, _| if let Some((a, b)) = c.part() { loop_at(c, a, b + b - a) } else { c.tell("There is no loop yet", false) }),
    t("Jump and loop", "Loop half as long", "", |c, _| if let Some((a, b)) = c.part() { loop_at(c, a, a + (b - a) / 2.0) } else { c.tell("There is no loop yet", false) }),
    t("Jump and loop", "Marks every eight bars", "", |c, _| { let b = bar_len(c) * 8.0; let l = c.length; marks(c, (1..200).map(|i| i as f64 * b).take_while(|t| *t < l).collect()) }),
    t("Jump and loop", "Marks after pauses", "Where the music starts again", |c, _| { let mut end = 0.0f64; let mut m = vec![]; for b in c.bars.iter() { if b.0 - end > 0.8 { m.push(b.0); } end = end.max(b.1); } m.truncate(40); marks(c, m) }),
    t("Jump and loop", "Remove all marks", "", |c, _| marks(c, vec![])),

    t("Make playlists", "Short songs", "Under two minutes", |c, _| { let v = by(c, |_, i, _| i.length > 0.0 && i.length < 120.0); make(c, "Short songs", v) }),
    t("Make playlists", "Long songs", "Over four minutes", |c, _| { let v = by(c, |_, i, _| i.length > 240.0); make(c, "Long songs", v) }),
    t("Make playlists", "Calm songs", "Few notes per second", |c, _| { let v = by(c, |_, i, _| i.pace > 0.0 && i.pace < 5.0); make(c, "Calm", v) }),
    t("Make playlists", "Wild songs", "Many notes per second", |c, _| { let v = by(c, |_, i, _| i.pace > 9.0); make(c, "Wild", v) }),
    t("Make playlists", "Five stars", "", |c, _| { let v = by(c, |_, _, p| p.stars == 5); make(c, "Five stars", v) }),
    t("Make playlists", "Favorites as a playlist", "", |c, _| { let v = c.library.favorites.clone(); make(c, "Favorites", v) }),
    t("Make playlists", "Forgotten songs", "Not played for a month, or never", |c, _| { let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()); let v = by(c, |_, _, p| p.last + 30 * 86400 < now); make(c, "Forgotten", v) }),
    t("Make playlists", "New songs", "Added in the last seven days", |c, _| { let now = std::time::SystemTime::now(); let v = by(c, |f, _, _| std::fs::metadata(&f.path).and_then(|m| m.created().or(m.modified())).ok().and_then(|t| now.duration_since(t).ok()).is_some_and(|d| d.as_secs() < 7 * 86400)); make(c, "New", v) }),
    t("Make playlists", "Top 20", "The songs you play the most", |c, _| { let v = c.list(View::Most).into_iter().take(20).map(|f| f.id).collect(); make(c, "Top 20", v) }),
    t("Make playlists", "Warm up", "From calm to wild", |c, _| { let mut v = by(c, |_, i, _| i.length > 20.0 && i.length < 600.0); mixed(c, &mut v); v.truncate(12); v.sort_by(|a, b| pace(c, a).total_cmp(&pace(c, b))); make(c, "Warm up", v) }),
    t("Make playlists", "Cool down", "From wild to calm", |c, _| { let mut v = by(c, |_, i, _| i.length > 20.0 && i.length < 600.0); mixed(c, &mut v); v.truncate(12); v.sort_by(|a, b| pace(c, b).total_cmp(&pace(c, a))); make(c, "Cool down", v) }),
    t("Make playlists", "Ten at random", "", |c, _| { let mut v = by(c, |_, _, _| true); mixed(c, &mut v); v.truncate(10); make(c, "Ten at random", v) }),
    t("Make playlists", "Similar songs", "Same category or a similar pace as the current song", |c, _| { let Some(s) = cur(c) else { return }; let p = pace(c, &s.id); let cats: HashSet<String> = c.smart.verdicts.get(&s.id).map_or(HashSet::new(), |v| v.hits.iter().map(|h| h.cat.clone()).collect()); let mut v = by(c, |f, i, _| f.id != s.id && ((i.pace - p).abs() < 0.8 || c.smart.verdicts.get(&f.id).is_some_and(|v| v.hits.iter().any(|h| cats.contains(&h.cat))))); v.truncate(25); make(c, &format!("Like {}", s.name.chars().take(30).collect::<String>()), v) }),
    t("Make playlists", "Marked songs", "", |c, ids| make(c, "Marked", ids.to_vec())),
    t("Make playlists", "One from each category", "", |c, _| { let v: Vec<Vec<String>> = c.smart.cats.iter().filter(|x| x.kind != 9).map(|x| x.songs.clone()).collect(); let mut o = vec![]; for s in v { let i = (c.random() * s.len() as f64) as usize; if let Some(x) = s.get(i) { if !o.contains(x) { o.push(x.clone()); } } } make(c, "A bit of everything", o) }),
    t("Make playlists", "Song of the day", "The same one all day", |c, _| { let v = all(c); if v.is_empty() { return; } let d = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86400); let s = v[(d.wrapping_mul(2654435761) % v.len() as u64) as usize].clone(); c.tell(format!("Today: {}", s.name), false); c.select(s); }),

    t("Current playlist", "Sort by name", "", |c, _| order(c, |c, v| v.sort_by_key(|s| c.find(&s.id).map(|f| f.name.to_lowercase())))),
    t("Current playlist", "Sort by length", "", |c, _| order(c, |c, v| v.sort_by(|a, b| c.seconds(&a.id).total_cmp(&c.seconds(&b.id))))),
    t("Current playlist", "Sort by pace", "Calm first", |c, _| order(c, |c, v| v.sort_by(|a, b| pace(c, &a.id).total_cmp(&pace(c, &b.id))))),
    t("Current playlist", "Sort by stars", "", |c, _| order(c, |c, v| v.sort_by_key(|s| std::cmp::Reverse(c.prefs(&s.id).stars)))),
    t("Current playlist", "Sort by plays", "", |c, _| order(c, |c, v| v.sort_by_key(|s| std::cmp::Reverse(c.prefs(&s.id).plays)))),
    t("Current playlist", "Shuffle the order", "", |c, _| if let Some(i) = list(c) { let mut v = c.library.lists[i].songs.clone(); mixed(c, &mut v); c.library.lists[i].songs = v; c.save_soon(); }),
    t("Current playlist", "Turn around", "Last song first", |c, _| order(c, |_, v| v.reverse())),
    t("Current playlist", "Remove broken files", "Only from the playlist", |c, _| if let Some(i) = list(c) { let v: Vec<String> = c.library.lists[i].songs.iter().filter(|s| c.library.infos.get(&s.id).is_some_and(|x| x.broken || x.odd)).map(|s| s.id.clone()).collect(); c.remove_from_list(i, &v); c.tell(format!("Removed {}", v.len()), false); }),
    t("Current playlist", "Add to the queue", "", |c, _| if let Some(i) = list(c) { let v: Vec<String> = c.library.lists[i].songs.iter().map(|s| s.id.clone()).collect(); c.play_next(&v, false); }),
    t("Current playlist", "Copy as text", "The names, one per line", |c, _| if let Some(i) = list(c) { let v: Vec<String> = c.library.lists[i].songs.iter().filter_map(|s| c.find(&s.id)).map(|f| f.name.clone()).collect(); c.out = Some(Out::Copy(v.join("\r\n"))); c.tell(format!("Copied {} names", v.len()), false); }),
    t("Current playlist", "Save as M3U", "A playlist file other programs can read", |c, _| if let Some(i) = list(c) { let mut o = String::from("#EXTM3U\r\n"); for s in &c.library.lists[i].songs { if let Some(f) = c.find(&s.id) { o += &format!("#EXTINF:{:.0},{}\r\n{}\r\n", c.seconds(&f.id), f.name, f.path.display()); } } let n = c.library.lists[i].name.clone(); c.out = Some(Out::Save(format!("{n}.m3u8"), "m3u8", o.into_bytes())); }),
    t("Current playlist", "Star all songs", "", |c, _| if let Some(i) = list(c) { for s in c.library.lists[i].songs.clone() { if !c.library.favorites.contains(&s.id) { c.library.favorites.push(s.id); } } c.save_soon(); c.tell("All are favorites now", false); }),

    t("Queue", "Clear the queue", "", |c, _| { c.next.clear(); c.tell("The queue is empty", false); }),
    t("Queue", "Shuffle the queue", "", |c, _| { let mut v = std::mem::take(&mut c.next); mixed(c, &mut v); c.next = v; c.tell("Shuffled", false); }),
    t("Queue", "Turn the queue around", "", |c, _| c.next.reverse()),
    t("Queue", "Nothing twice in the queue", "", |c, _| { let mut s = HashSet::new(); c.next.retain(|n| s.insert(n.clone())); }),
    t("Queue", "Save the queue as a playlist", "", |c, _| { let v = c.next.clone(); make(c, "Queue", v) }),
    t("Queue", "Queue five surprises", "", |c, _| { let mut v = by(c, |_, i, _| !i.odd); mixed(c, &mut v); v.truncate(5); c.play_next(&v, false); }),
    t("Queue", "Queue this song three times", "", |c, _| if let Some(s) = cur(c) { for _ in 0..3 { c.next.insert(0, s.id.clone()); } c.tell("Three more times", false); }),
    t("Queue", "Queue all favorites", "", |c, _| { let v = c.library.favorites.clone(); c.play_next(&v, false); }),

    t("Library", "Save the library as a table", "Name, length, notes, stars and plays for Excel", |c, _| { let mut o = String::from("\u{feff}Name;Type;Seconds;Notes;Notes per second;Stars;Plays;Category\r\n"); for f in all(c) { let i = c.library.infos.get(&f.id).cloned().unwrap_or_default(); let p = c.prefs(&f.id); let k = c.smart.verdicts.get(&f.id).and_then(|v| v.hits.first()).map_or(String::new(), |h| h.cat.clone()); o += &format!("\"{}\";{};{:.0};{};{:.1};{};{};\"{}\"\r\n", f.name.trim_start_matches(['=', '+', '-', '@']).replace('"', "\"\""), f.kind, i.length, i.notes, i.pace, p.stars, p.plays, k.replace('"', "\"\"")); } c.out = Some(Out::Save("My songs.csv".into(), "csv", o.into_bytes())); }),
    t("Library", "Copy all song names", "", |c, _| { let v: Vec<String> = all(c).into_iter().map(|f| f.name).collect(); let n = v.len(); c.out = Some(Out::Copy(v.join("\r\n"))); c.tell(format!("Copied {n} names"), false); }),
    t("Library", "Tidy up all names", "Removes numbers, (WIP) and underscores everywhere", |c, _| { let v: Vec<String> = c.files.iter().filter(|f| !f.id.starts_with("Playlists/")).map(|f| f.id.clone()).collect(); rename_all(c, &v, tidy) }),
    t("Library", "Move broken files away", "You can undo it", |c, _| { let v: Vec<String> = c.files.iter().filter(|f| c.library.infos.get(&f.id).is_some_and(|i| i.broken)).map(|f| f.id.clone()).collect(); if v.is_empty() { c.tell("No file is broken", false) } else { c.delete_songs(&v) } }),
    t("Library", "Remove empty playlists", "", |c, _| { let mut n = 0; for i in (0..c.library.lists.len()).rev() { if c.library.lists[i].songs.is_empty() { c.delete_list(i); n += 1; } } c.tell(format!("Removed {n}"), false); }),
    t("Library", "Rainbow playlists", "Gives them colors in order", |c, _| { for (i, l) in c.library.lists.iter_mut().enumerate() { l.color = i % 8; } c.save_soon(); }),
    t("Library", "Sort playlists by name", "", |c, _| { c.view = View::All; c.library.lists.sort_by_key(|l| l.name.to_lowercase()); c.save_soon(); }),
    t("Library", "Star my ten most played", "", |c, _| { for f in c.list(View::Most).into_iter().take(10) { if !c.library.favorites.contains(&f.id) { c.library.favorites.push(f.id); } } c.save_soon(); c.tell("Your top ten are favorites", false); }),
    t("Library", "All songs on Easy", "", |c, _| level(c, 0)),
    t("Library", "All songs on Normal", "", |c, _| level(c, 1)),
    t("Library", "All songs on Full", "", |c, _| level(c, 2)),
    t("Library", "Remove effects everywhere", "From every song", |c, _| { for p in c.library.songs.values_mut() { p.sound.fx.clear(); } c.tune(|_| {}); c.tell("All songs are without effects", false); }),
    t("Library", "What do I have?", "Numbers about your collection", |c, _| { let v = all(c); let s: f64 = v.iter().map(|f| c.seconds(&f.id)).sum(); let n: u64 = v.iter().filter_map(|f| c.library.infos.get(&f.id)).map(|i| i.notes as u64).sum(); c.tell(format!("{} songs, {:.1} hours, {n} notes, {} categories", v.len(), s / 3600.0, c.smart.cats.len()), false); }),

    t("App", "Stop after this song", "", |c, _| { c.last_one = !c.last_one; let on = c.last_one; c.tell(if on { "Stops after this song" } else { "Goes on after this song" }, false); }),
    t("App", "Stop in 15 minutes", "", |c, _| timer(c, 15)),
    t("App", "Stop in 30 minutes", "", |c, _| timer(c, 30)),
    t("App", "Stop in an hour", "", |c, _| timer(c, 60)),
    t("App", "Switch the timer off", "", |c, _| { c.sleep = None; c.tell("No timer", false); }),
    t("App", "My week", "How long you played in the last seven days", |c, _| { let w = week(c); c.tell(format!("{:.0} minutes in the last seven days", w / 60.0), false); }),
    t("App", "New look", "Random colors", |c, _| { c.settings.skin = (c.random() * 5.0) as usize; c.settings.color = (c.random() * 6.0) as usize; c.save_soon(); }),
    t("App", "Normal look and options", "Resets everything on the Options tab", |c, _| { c.settings.opts.clear(); c.change(|_| {}); c.tell("All options are back to normal", false); }),
    t("App", "Copy my hotkeys", "As a list", |c, _| { let v: Vec<String> = ACTIONS.iter().zip(&c.settings.hot).filter_map(|(a, h)| h.as_ref().map(|h| format!("{a}: {}", h.label()))).collect(); c.out = Some(Out::Copy(v.join("\r\n"))); c.tell("Copied", false); }),
];
#[allow(non_snake_case)]
fn Sound0(p: &Prefs) -> crate::shape::Sound { crate::shape::Sound { off: vec![], ..p.sound.clone() } } // tracks differ from song to song
fn level(c: &mut Core, l: u8) { for f in all(c) { c.library.songs.entry(f.id).or_default().sound.difficulty = l; } c.tune(|_| {}); c.tell(["Everything is easy now", "Everything is on Normal", "Every note counts now"][l as usize], false); }

// ---------------------------------------------------------------- note editor
pub struct Edit { pub name: &'static str, pub about: &'static str, pub run: fn(&mut Editor, &mut Vec<Event>, f64, [u8; 8]) }
const fn e(name: &'static str, about: &'static str, run: fn(&mut Editor, &mut Vec<Event>, f64, [u8; 8])) -> Edit { Edit { name, about, run } }
/// The marked notes, or all if none is marked
fn some(d: &Editor) -> Vec<usize> { let v: Vec<usize> = (0..d.notes.len()).filter(|i| d.picked[*i]).collect(); if v.is_empty() { (0..d.notes.len()).collect() } else { v } }
fn span(d: &Editor, v: &[usize]) -> (f64, f64) { (v.iter().map(|i| d.notes[*i].start).fold(f64::MAX, f64::min), v.iter().map(|i| d.notes[*i].end.max(d.notes[*i].start)).fold(0.0, f64::max)) }
fn pitch(n: &mut Event, p: i32) { let p = p.clamp(arrange::LOW as i32, arrange::HIGH as i32) as u8; (n.key, n.shift) = piano_key(p); n.sound = p; }
fn up(d: &mut Editor, by: i32) { if d.drums { return; } for i in some(d) { let p = d.notes[i].sound as i32 + by; pitch(&mut d.notes[i], p); } }
fn put(d: &mut Editor, more: Vec<Event>) { d.picked = vec![false; d.notes.len()]; d.picked.extend(vec![true; more.len()]); d.notes.extend(more); }
fn keep(d: &mut Editor, f: impl Fn(&Event) -> bool) { let k: Vec<bool> = d.notes.iter().map(f).collect(); let (mut a, mut b) = (0, 0); d.notes.retain(|_| { a += 1; k[a - 1] }); d.picked.retain(|_| { b += 1; k[b - 1] }); }
fn choose(d: &mut Editor, f: impl Fn(&Event) -> bool) { d.picked = d.notes.iter().map(f).collect(); }
fn grid(d: &mut Editor, g: f64) { let (t, o) = (d.tempo.clone(), d.offset); for i in some(d) { let n = &mut d.notes[i]; let s = (t.at((t.beat(n.start + o) * g).round() / g) - o).max(0.0); n.end += s - n.start; n.start = s; } }
pub static EDITS: [Edit; 36] = [
    e("Up one key", "", |d, _, _, _| up(d, 1)), e("Down one key", "", |d, _, _, _| up(d, -1)),
    e("Up an octave", "", |d, _, _, _| up(d, 12)), e("Down an octave", "", |d, _, _, _| up(d, -12)),
    e("Copy", "", |d, c, _, _| *c = some(d).into_iter().map(|i| d.notes[i].clone()).collect()),
    e("Paste at the line", "", |d, c, t, _| { let a = c.iter().map(|n| n.start).fold(f64::MAX, f64::min); let m = c.iter().map(|n| Event { start: n.start - a + t, end: n.end - a + t, ..n.clone() }).collect(); put(d, m) }),
    e("Double", "Puts a copy right behind", |d, _, _, _| { let v = some(d); let (a, b) = span(d, &v); let s = b - a; let m = v.iter().map(|i| { let n = &d.notes[*i]; Event { start: n.start + s, end: n.end + s, ..n.clone() } }).collect(); put(d, m) }),
    e("Repeat four times", "", |d, _, _, _| { let v = some(d); let (a, b) = span(d, &v); let m = (1..4).flat_map(|k| v.iter().map(move |i| (k, *i))).map(|(k, i)| { let (n, s) = (&d.notes[i], (b - a) * k as f64); Event { start: n.start + s, end: n.end + s, ..n.clone() } }).collect(); put(d, m) }),
    e("Twice as fast", "", |d, _, _, _| { let v = some(d); let (a, _) = span(d, &v); for i in v { let n = &mut d.notes[i]; n.start = a + (n.start - a) / 2.0; n.end = a + (n.end - a) / 2.0; } }),
    e("Half as fast", "", |d, _, _, _| { let v = some(d); let (a, _) = span(d, &v); for i in v { let n = &mut d.notes[i]; n.start = a + (n.start - a) * 2.0; n.end = a + (n.end - a) * 2.0; } }),
    e("Backwards", "", |d, _, _, _| { let v = some(d); let (a, b) = span(d, &v); for i in v { let n = &mut d.notes[i]; let (s, x) = (a + b - n.end.max(n.start), a + b - n.start); n.start = s; n.end = x; } }),
    e("Upside down", "", |d, _, _, _| { if d.drums { return; } let v = some(d); let (a, b) = (v.iter().map(|i| d.notes[*i].sound).min().unwrap_or(60) as i32, v.iter().map(|i| d.notes[*i].sound).max().unwrap_or(60) as i32); for i in v { let p = a + b - d.notes[i].sound as i32; pitch(&mut d.notes[i], p); } }),
    e("Snap to eighths", "", |d, _, _, _| grid(d, 2.0)), e("Snap to sixteenths", "", |d, _, _, _| grid(d, 4.0)), e("Snap to triplets", "", |d, _, _, _| grid(d, 3.0)),
    e("Loosen", "Small random shifts, less like a machine", |d, _, _, _| { let mut r = crate::human::Dice(0xABCDEF); for i in some(d) { let s = (r.flat() - 0.5) * 0.04; let n = &mut d.notes[i]; let s = s.max(-n.start); n.start += s; n.end += s; } }),
    e("Short notes", "", |d, _, _, _| for i in some(d) { let n = &mut d.notes[i]; n.end = n.start + (n.end - n.start) * 0.4; }),
    e("Connect notes", "Holds each note until the next", |d, _, _, _| { let mut s: Vec<f64> = d.notes.iter().map(|n| n.start).collect(); s.sort_by(f64::total_cmp); for i in some(d) { let n = &mut d.notes[i]; if let Some(x) = s.iter().find(|x| **x > n.start + 0.03) { n.end = *x; } } }),
    e("Add the octave above", "", |d, _, _, _| { if d.drums { return; } let m = some(d).into_iter().filter(|i| d.notes[*i].sound < 85).map(|i| { let mut n = d.notes[i].clone(); let p = n.sound as i32 + 12; pitch(&mut n, p); n }).collect(); put(d, m) }),
    e("Add the octave below", "", |d, _, _, _| { if d.drums { return; } let m = some(d).into_iter().filter(|i| d.notes[*i].sound >= 48).map(|i| { let mut n = d.notes[i].clone(); let p = n.sound as i32 - 12; pitch(&mut n, p); n }).collect(); put(d, m) }),
    e("Break up chords", "", |d, _, _, _| { let mut v = some(d); v.sort_by(|a, b| d.notes[*a].start.total_cmp(&d.notes[*b].start).then(d.notes[*a].sound.cmp(&d.notes[*b].sound))); let (mut at, mut k) = (-9.0, 0); for i in v { let n = &mut d.notes[i]; if n.start - at < 0.02 { k += 1; } else { at = n.start; k = 0; } n.start += k as f64 * 0.06; n.end = n.end.max(n.start + 0.05); } }),
    e("Remove doubles", "Notes on top of each other", |d, _, _, _| { let mut s = HashSet::new(); let k: Vec<bool> = d.notes.iter().map(|n| s.insert((n.sound, (n.start * 50.0).round() as i64))).collect(); let mut i = 0; let p = std::mem::take(&mut d.picked); d.notes.retain(|_| { i += 1; k[i - 1] }); d.picked = p.into_iter().zip(k).filter(|x| x.1).map(|x| x.0).collect(); }),
    e("Remove tiny notes", "Shorter than a blink", |d, _, _, _| if !d.drums { keep(d, |n| n.end - n.start > 0.045) }),
    e("Cut everything before the line", "", |d, _, t, _| { keep(d, |n| n.start >= t - 0.01); for n in &mut d.notes { n.start = (n.start - t).max(0.0); n.end -= t; } }),
    e("Cut everything after the line", "", |d, _, t, _| keep(d, |n| n.start < t)),
    e("Insert a bar of silence", "At the line", |d, _, t, _| { let l = d.tempo.at(d.bar) - d.tempo.at(0.0); for n in &mut d.notes { if n.start >= t - 0.01 { n.start += l; n.end += l; } } }),
    e("Move to the start", "Removes the silence at the beginning", |d, _, _, _| { let a = d.notes.iter().map(|n| n.start).fold(f64::MAX, f64::min); for n in &mut d.notes { n.start -= a; n.end -= a; } }),
    e("Mark after the line", "", |d, _, t, _| choose(d, |n| n.start >= t - 0.01)), e("Mark before the line", "", |d, _, t, _| choose(d, |n| n.start < t)),
    e("Mark the others", "", |d, _, _, _| d.picked.iter_mut().for_each(|p| *p = !*p)),
    e("Mark the same keys", "Every note on the marked keys", |d, _, _, _| { let s: HashSet<u8> = d.notes.iter().zip(&d.picked).filter(|x| *x.1).map(|x| x.0.sound).collect(); choose(d, |n| s.contains(&n.sound)) }),
    e("Mark the melody", "The highest note of every moment", |d, _, _, _| { let v = d.notes.clone(); choose(d, |n| !v.iter().any(|o| (o.start - n.start).abs() < 0.03 && o.sound > n.sound)) }),
    e("Mark the bass", "The lowest note of every moment", |d, _, _, _| { let v = d.notes.clone(); choose(d, |n| !v.iter().any(|o| (o.start - n.start).abs() < 0.03 && o.sound < n.sound)) }),
    e("Mark high notes", "Right of the middle", |d, _, _, _| choose(d, |n| n.sound >= 66)), e("Mark low notes", "Left of the middle", |d, _, _, _| choose(d, |n| n.sound < 66)),
    e("Mark black keys", "", |d, _, _, _| choose(d, |n| n.shift)),
];
pub fn edit(d: &mut Editor, i: usize, clip: &mut Vec<Event>, line: f64, keys: [u8; 8]) {
    let Some(x) = EDITS.get(i) else { return };
    let (old, picked) = (d.notes.clone(), d.picked.clone());
    (x.run)(d, clip, line, keys);
    if d.notes != old { let new = std::mem::replace(&mut d.notes, old); let p = std::mem::replace(&mut d.picked, picked); d.remember(); d.notes = new; d.picked = p; }
    d.picked.resize(d.notes.len(), false);
}
