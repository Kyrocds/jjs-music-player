use crate::{arrange, export, load, model::*, shape::{self, Sound}};
fn p(t: &str, ext: &str) -> Raw { load::parse(t.as_bytes(), ext).unwrap() }
fn keys(r: &Raw) -> String { r.keys.iter().map(|k| { let c = k.key as char; format!("{}@{:.2}", if k.shift { c.to_ascii_uppercase() } else { c }, k.start) }).collect::<Vec<_>>().join(" ") }
fn pitches(r: &Raw) -> Vec<(f64, u8)> { r.notes.iter().map(|n| ((n.beat * 1000.0).round() / 1000.0, n.pitch)).collect() }
const K: &[u8; 8] = b"cajhkwsd";

#[test] fn same_as_before() {
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read("/tmp/ref.json").unwrap()).unwrap();
    for (k, want) in v.as_object().unwrap() {
        let mut s = k.split('|');
        let (raw, mode, speed) = (load::load(s.next().unwrap().as_ref()).unwrap(), s.next().unwrap(), s.next().unwrap().parse().unwrap());
        let e = if mode == "drums" { arrange::drums(&raw, &Sound::default(), K).unwrap().events } else { arrange::piano(&raw, &Sound::default(), 0).unwrap().events };
        let plan = arrange::plan(&e, mode == "drums", speed, 1, 0.04);
        let mut got: Vec<_> = plan.actions.iter().map(|a| (a.t, a.kind as u64, (a.key as char).to_string(), a.sound as u64)).collect();
        got.sort_by(|a, b| a.0.total_cmp(&b.0));
        let want = want.as_array().unwrap();
        assert_eq!(got.len(), want.len(), "{k}");
        // same set of presses, times within 2 ms
        let mut w: Vec<_> = want.iter().map(|x| (x[0].as_f64().unwrap(), x[1].as_u64().unwrap(), x[2].as_str().unwrap().to_string(), x[3].as_u64().unwrap())).collect();
        let f = |v: &mut Vec<(f64, u64, String, u64)>| v.sort_by(|a, b| (&a.2, a.1, a.3).cmp(&(&b.2, b.1, b.3)).then(a.0.total_cmp(&b.0)));
        f(&mut got); f(&mut w);
        for (a, b) in got.iter().zip(&w) { assert!((a.0 - b.0).abs() < 0.002 && a.1 == b.1 && a.2 == b.2, "{k} {a:?} {b:?}"); }
    }
}
#[test] fn autohotkey() {
    let r = p("; hi\nF1::\nLoop 2 {\nSend {a down}\nSleep, 100\nSend {a up}\nSleep 50\n}\nSend, +b\nSend(\"cD\")\nSleep(200)\nSendInput {!}\nRun, notepad.exe\nreturn", "ahk");
    assert_eq!(keys(&r), "a@0.00 a@0.15 B@0.30 c@0.30 D@0.30 1@0.50".replace("1@", "1@"));
    assert!((r.keys[0].end - 0.1).abs() < 1e-6);
}
#[test] fn logitech() { assert_eq!(keys(&p("function OnEvent(event, arg)\n PressKey(\"a\") Sleep(100) ReleaseKey(\"a\")\n PressAndReleaseKey(\"lshift\", \"b\") -- x\nend", "lua")), "a@0.00 b@0.10"); }
#[test] fn tinytask() {
    let mut d = vec![];
    for (m, k, t) in [(0x100u32, 0x10u32, 1000u32), (0x100, 0x1e41, 1100), (0x200, 5, 1150), (0x101, 0x1e41, 1200), (0x101, 0x10, 1300), (0x100, 0x42, 1500), (0x101, 0x42, 1600)] { for v in [m, k, 1, t, 0] { d.extend(v.to_le_bytes()); } }
    assert_eq!(keys(&load::parse(&d, "rec").unwrap()), "A@0.10 b@0.50");
    assert!(load::parse(&[7; 40], "rec").is_err());
}
#[test] fn razer() { assert_eq!(keys(&p("<Macro><MacroEvents><MacroEvent><KeyEvent><Makecode>30</Makecode><State>0</State></KeyEvent></MacroEvent><MacroEvent><Delay>120</Delay></MacroEvent><MacroEvent><KeyEvent><Makecode>30</Makecode><State>1</State></KeyEvent></MacroEvent><MacroEvent><Delay>80</Delay><KeyEvent><Makecode>31</Makecode></KeyEvent></MacroEvent></MacroEvents></Macro>", "xml")), "a@0.00 s@0.20"); }
#[test] fn recordings() {
    assert_eq!(keys(&p(r#"{"events":[{"key":"a","time":0,"type":"keydown"},{"key":"a","time":90,"type":"keyup"},{"key":"KeyB","time":250,"type":"keydown"},{"key":"KeyB","time":300,"type":"keyup"}]}"#, "json")), "a@0.00 b@0.25");
    assert_eq!(keys(&p(r#"[{"key":"T","delay":0},{"key":"y","delay":150}]"#, "json")), "T@0.00 y@0.15");
    assert_eq!(keys(&p("time,key,state\n0.0,a,down\n0.2,a,up\n0.50,s,down\n0.6,s,up", "csv")), "a@0.00 s@0.50");
    let t = p(r#"{"header":{},"tracks":[{"channel":0,"notes":[{"midi":60,"time":0.5,"duration":0.2,"velocity":0.8}]},{"channel":9,"notes":[{"midi":36,"time":0.5}]}]}"#, "json");
    assert!(t.has_drums() && t.has_pitched());
}
#[test] fn abc_tune() {
    let r = p("X:1\nT:x\nM:4/4\nL:1/8\nQ:1/4=120\nK:G\n|:F2 ^A=F|1 c>d [CE]2:|2 (3cde z2-|G2- G2|]\nX:2\nK:C\nabc", "abc");
    assert_eq!(pitches(&r), vec![(0.0, 66), (1.0, 70), (1.5, 65), (2.0, 72), (2.75, 74), (3.0, 60), (3.0, 64), (4.0, 66), (5.0, 70), (5.5, 65), (6.0, 72), (6.333, 74), (6.667, 76), (8.0, 67)]);
    assert!((r.notes.last().unwrap().end - 5.0).abs() < 1e-6);
    assert_eq!(pitches(&p("X:1\nL:1/4\nK:Bb\nBEFc'|", "abc")), vec![(0.0, 70), (1.0, 63), (2.0, 65), (3.0, 84)]);
}
#[test] fn charts() {
    let c = p("[Song]\n{\n  Resolution = 192\n}\n[SyncTrack]\n{\n  0 = TS 4\n  0 = B 120000\n  192 = B 60000\n}\n[ExpertDrums]\n{\n  0 = N 0 0\n  0 = N 2 0\n  0 = N 66 0\n  192 = N 1 0\n  384 = N 3 0\n}\n", "chart");
    let mut h = c.hits.clone(); h.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    assert_eq!(h, vec![(0.0, KICK, 100), (0.0, HIHAT, 100), (0.5, SNARE, 100), (1.5, TOM2, 100)]);
    let o = p("osu file format v14\n\n[General]\nMode: 1\n[HitObjects]\n1,1,1000,1,0,0:0\n1,1,1500,1,8,0:0\n1,1,2000,1,4\n", "osu");
    assert_eq!(o.hits, vec![(1.0, KICK, 100), (1.5, SNARE, 100), (2.0, KICK, 100), (2.0, CRASH, 100)]);
}
#[test] fn sheet() {
    let r = p("[tY] a S|d", "txt");
    assert_eq!(r.keys.len(), 5); assert_eq!(r.keys[0].start, r.keys[1].start); assert!(r.keys[1].shift && r.keys[3].shift);
    assert_eq!(arrange::piano(&r, &Sound::default(), 0).unwrap().events.iter().map(|e| (e.key as char, e.shift)).collect::<Vec<_>>()[..2], [('t', false), ('y', true)]);
}
#[test] fn musicxml() {
    for f in ["/tmp/f/rag.musicxml", "/tmp/f/rag.mxl"] {
        let r = load::load(f.as_ref()).unwrap();
        println!("{f} {} notes, {:.1} beats, tempo {:?}", r.notes.len(), r.notes.last().unwrap().beat, r.tempo.0.len());
        let e = arrange::piano(&r, &Sound::default(), 0).unwrap().events; println!("{}", e.len());
    }
}
#[test] fn rock_band_and_mus() {
    let ev: Vec<u8> = [&[0u8, 0xff, 3, 10][..], b"PART DRUMS", &[0, 0x90, 96, 100, 0, 0x90, 98, 100, 60, 0x90, 96, 0, 0, 0x90, 98, 0, 0, 0x90, 110, 100, 0, 0x90, 98, 100, 60, 0x90, 98, 0, 0, 0x90, 110, 0]].concat();
    let d = [b"MThd\0\0\0\x06\0\x01\0\x01\0\x60MTrk", &(ev.len() as u32).to_be_bytes()[..], &ev].concat();
    let r = load::parse(&d, "mid").unwrap();
    let mut h: Vec<u8> = r.hits.iter().map(|h| h.1).collect(); h[..2].sort();
    assert_eq!(h, vec![KICK, HIHAT, TOM1]);
    let m = [&b"MUS\x1a"[..], &[0, 0, 16, 0, 0, 0, 0, 0, 0, 0, 0, 0], &[0x90, 60 | 128, 90, 70, 0x80, 60, 70, 0x1f, 36, 0x60]].concat();
    let r = load::parse(&m, "mus").unwrap();
    assert_eq!(r.notes.iter().map(|n| (n.start, n.channel, n.pitch)).collect::<Vec<_>>(), vec![(0.0, 0, 60), (1.0, 9, 36)]);
}
#[test] fn damaged_files_never_crash() {
    let mut seed = 5u32;
    let mut rnd = || { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; seed as usize };
    let mid = std::fs::read("/tmp/r.mid").unwrap();
    let xml = b"<score-partwise><part id='a'><measure><attributes><divisions>1</divisions></attributes><note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration></note></measure></part></score-partwise>".to_vec();
    let samples: Vec<(&str, Vec<u8>)> = vec![("mid", mid), ("abc", b"X:1\nL:1/8\nK:G\n|:F2 ^A=F|1 c>d [CE]2:|2 (3cde z2-|G2- G2|]".to_vec()), ("xml", xml),
        ("ahk", b"Loop 3 {\nSend {a down}\nSleep 10\n}\nLoop {\nSend, ^+a{\n}".to_vec()), ("chart", b"[Song]\n{\nResolution = 192\n}\n[ExpertDrums]\n{\n0 = N 0 0\n}".to_vec()),
        ("json", br#"[{"key":"a","time":0},{"key":"b","time":5}]"#.to_vec()), ("txt", "[as\u{e4} d|".as_bytes().to_vec()), ("lua", b"PressKey(\"a\") Sleep(5)".to_vec()), ("csv", b"0.1,a\n0.2,b".to_vec()),
        ("osu", b"osu file format v14\n[HitObjects]\n1,1,1000,1,0".to_vec()), ("mus", b"MUS\x1a\0\0\x10\0\0\0\0\0\0\0\0\0\x90\xbc\x5a\x46".to_vec()), ("rec", vec![0; 60])];
    for (ext, data) in samples { for _ in 0..4000 {
        let mut d = data.clone();
        for _ in 0..rnd() % 6 + 1 { let i = rnd() % d.len(); d[i] = rnd() as u8; }
        d.truncate(rnd() % d.len() + 1);
        let wild = Sound { difficulty: (rnd() % 3) as u8, part: (rnd() % 3) as u8, hand: (rnd() % 3) as u8, style: (rnd() % 5) as u8, fills: [0, 4, 8][rnd() % 3], fix: rnd() % 2 == 0, best_pitch: rnd() % 2 == 0, muted: rnd() as u8 & 0x11, ..Default::default() };
        if let Ok(r) = load::parse(&d, ext) {
            for drums in [true, false] {
                let e = if drums { arrange::drums(&r, &wild, K).map(|e| e.events) } else { arrange::piano(&r, &wild, 3).map(|e| e.events) };
                if let Ok(e) = e { arrange::plan(&e, drums, 1.0, 1, 0.04); }
            }
        }
    } }
}
use crate::{core::*, input::{Hotkey, NoteKey}, library::*, output::{LOG, TEST_FRONT}};
use std::{io::Write, sync::atomic::Ordering::*, time::Duration};
fn stuck() -> Vec<u16> { let mut d = vec![]; for (k, up) in LOG.lock().unwrap().iter() { if *up { d.retain(|x| x != k) } else { assert!(!d.contains(k)); d.push(*k) } } d }
fn wait(ms: u64) { std::thread::sleep(Duration::from_millis(ms)) }
#[test] fn keys_work_again_and_again() {
    let mut k = crate::input::Keys::new();
    for i in 0..5 { let t = i * 1000; assert!(k.event(0x75, true, t)); assert!(!k.event(0x75, true, t + 500)); assert!(!k.event(0x75, true, t + 530)); assert!(!k.event(0x75, false, t + 600)); assert!(!k.is_down(0x75)); }
    assert!(k.event(0x75, true, 9000)); assert!(k.event(0x75, true, 20000)); // lost release
}

fn real() -> Vec<std::path::PathBuf> {
    let mut v: Vec<_> = std::fs::read_dir("/mnt/user-data/uploads/Music Player/songs/piano").into_iter().flatten().flatten().map(|e| e.path()).collect();
    for d in ["drums", "piano"] { v.extend(std::fs::read_dir(format!("assets/songs/{d}")).unwrap().flatten().map(|e| e.path())); }
    v
}
/// No key may be pressed twice without letting go in between
fn check(p: &arrange::Plan, what: &str) {
    let mut down = std::collections::HashSet::new();
    for a in &p.actions { if a.kind == 0 { assert!(down.remove(&a.key), "{what} {a:?}"); } else { assert!(down.insert(a.key), "{what} {a:?}"); } }
    assert!(down.is_empty());
}
#[test] fn every_sound_option_on_real_songs() {
    for f in real() {
        let raw = load::load(&f).unwrap();
        let name = f.file_name().unwrap().to_string_lossy().into_owned();
        let d = Sound::default();
        let count = |s: &Sound, drums: bool| { let e = if drums { arrange::drums(&raw, s, K).map(|a| a.events) } else { arrange::piano(&raw, s, 0).map(|a| a.events) };
            match e { Ok(e) => { for sp in [0.5, 1.0, 2.0] { check(&arrange::plan(&e, drums, sp, s.difficulty, 0.04), &name); } arrange::plan(&e, drums, 1.0, s.difficulty, 0.04).bars.len() } Err(_) => 0 } };
        let (easy, normal, full) = (count(&Sound { difficulty: 0, ..d.clone() }, false), count(&d, false), count(&Sound { difficulty: 2, ..d.clone() }, false));
        let (mel, cho) = (count(&Sound { part: 1, ..d.clone() }, false), count(&Sound { part: 2, ..d.clone() }, false));
        let (l, r) = (count(&Sound { hand: 1, ..d.clone() }, false), count(&Sound { hand: 2, ..d.clone() }, false));
        let (fix, best) = (count(&Sound { fix: true, ..d.clone() }, false), count(&Sound { best_pitch: true, ..d.clone() }, false));
        let styles: Vec<usize> = (0..5).map(|s| count(&Sound { style: s, fills: 4, ..d.clone() }, true)).collect();
        let de = count(&Sound { difficulty: 0, ..d.clone() }, true);
        println!("{:42.42} piano easy {easy:5} normal {normal:5} full {full:5} | melody {mel:5} chords {cho:5} | left {l:5} right {r:5} | fixed {fix:5} best {best:5} | drums {styles:?} easy {de} | parts {}", name, shape::parts(&raw).len());
        assert!(easy <= normal && normal <= full);
        if normal > 0 { assert!(mel > 0 && fix * 10 > normal * 7 && best > 0); }
        assert!(styles.iter().all(|s| *s > 0));
    }
}
#[test] fn drum_switches() {
    let raw = load::load("assets/songs/drums/Arena Rock.mid".as_ref()).unwrap();
    let has = |s: &Sound, d: u8| arrange::drums(&raw, s, K).unwrap().events.iter().filter(|e| e.sound == DRUM_SOUND[d as usize]).count();
    let d = Sound::default();
    assert!(has(&d, HIHAT) > 0 && has(&Sound { muted: 1 << HIHAT, ..d.clone() }, HIHAT) == 0);
    let mut swap = d.swap; swap[HIHAT as usize] = RIDE;
    assert_eq!(has(&Sound { swap, ..d.clone() }, RIDE), has(&d, RIDE) + has(&d, HIHAT));
}
#[test] fn rhythm_is_straightened() {
    let mut r = Raw::new("t"); let mut seed = 9u32;
    let mut late = || { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; (seed % 40) as f64 / 1000.0 - 0.02 };
    for i in 0..64 { r.keys.push(KeyPress { start: 0.3 + i as f64 * 0.21 + late(), end: 0.0, key: b'a', shift: false }); }
    let worst = |r: &Raw| { let t: Vec<f64> = r.keys.iter().map(|k| k.start).collect(); let g: Vec<f64> = t.windows(2).map(|w| w[1] - w[0]).collect(); g.iter().map(|x| (x - 0.21).abs()).fold(0.0, f64::max) };
    let f = shape::prepare(&r, &Sound { fix: true, ..Default::default() });
    println!("before {:.3} after {:.3}", worst(&r), worst(&f)); assert!(worst(&f) < worst(&r) * 0.6);
}
#[test] fn exports_can_be_read_again() {
    for f in real() {
        let raw = load::load(&f).unwrap();
        for drums in [true, false] {
            let a = if drums { arrange::drums(&raw, &Sound::default(), K) } else { arrange::piano(&raw, &Sound::default(), 0) };
            let Ok(a) = a else { continue };
            let back = load::parse(&export::midi(&a.events, drums, &raw.tempo, a.offset, raw.bar), "mid").unwrap();
            assert_eq!(back.notes.len(), a.events.len(), "{f:?}");
            let zero = back.notes[0].start;
            let mut e = a.events.clone(); e.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.sound.cmp(&b.sound)));
            let mut n = back.notes.clone(); n.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.pitch.cmp(&b.pitch)));
            for (x, y) in e.iter().zip(&n) { assert!((x.start - (y.start - zero)).abs() < 0.006, "{f:?} {} {}", x.start, y.start - zero); }
            let plan = arrange::plan(&a.events, drums, 1.0, 1, 0.04);
            let ahk = load::parse(export::autohotkey(&plan.actions).as_bytes(), "ahk").unwrap();
            assert_eq!(ahk.keys.len(), plan.bars.len(), "{f:?}");
            if !drums {
                let s = load::parse(export::sheet(&a.events).as_bytes(), "txt").unwrap();
                assert_eq!(s.keys.iter().map(|k| (k.key, k.shift)).collect::<Vec<_>>().len(), a.events.len(), "{f:?}");
            }
        }
    }
}
fn sng(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mask: Vec<u8> = (0..16).map(|i| i * 13 + 7).collect();
    let mut meta = 2u64.to_le_bytes().to_vec();
    for (k, v) in [("name", "Test Song"), ("artist", "Some Band")] { meta.extend((k.len() as i32).to_le_bytes()); meta.extend(k.as_bytes()); meta.extend((v.len() as i32).to_le_bytes()); meta.extend(v.as_bytes()); }
    let mut out = [b"SNGPKG".to_vec(), 1u32.to_le_bytes().to_vec(), mask.clone(), ((meta.len() - 8) as u64).to_le_bytes().to_vec(), meta].concat();
    let table: usize = files.iter().map(|f| 17 + f.0.len()).sum();
    let mut at = out.len() + 16 + table + 8;
    out.extend(((table + 8) as u64).to_le_bytes()); out.extend((files.len() as u64).to_le_bytes());
    for (n, d) in files { out.push(n.len() as u8); out.extend(n.as_bytes()); out.extend((d.len() as u64).to_le_bytes()); out.extend((at as u64).to_le_bytes()); at += d.len(); }
    out.extend((files.iter().map(|f| f.1.len()).sum::<usize>() as u64).to_le_bytes());
    for (_, d) in files { out.extend(d.iter().enumerate().map(|(i, b)| b ^ mask[i % 16] ^ (i & 255) as u8)); }
    out
}
const CHART: &[u8] = b"[Song]\n{\n  Resolution = 192\n}\n[SyncTrack]\n{\n  0 = B 120000\n}\n[ExpertDrums]\n{\n  0 = N 0 0\n  192 = N 1 0\n  384 = N 0 0\n}\n";
#[test] fn sng_pack() {
    let d = sng(&[("song.opus", &[9; 700]), ("notes.chart", CHART)]);
    assert_eq!(crate::sng::open(&d).unwrap().title, "Some Band - Test Song");
    assert_eq!(load::parse(&d, "sng").unwrap().hits.len(), 3);
    for i in 0..d.len() { let _ = load::parse(&d[..i], "sng"); let mut x = d.clone(); x[i] = 255; let _ = load::parse(&x, "sng"); }
}

static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
fn fresh(name: &str) -> (std::path::PathBuf, Core) {
    let home = std::path::PathBuf::from(format!("/tmp/core-{name}")); let _ = std::fs::remove_dir_all(&home); std::fs::create_dir_all(&home).unwrap();
    TEST_FRONT.store(7, Relaxed); LOG.lock().unwrap().clear();
    let mut c = Core::new(home.clone()); assert!(c.settings.mode == Mode::Piano); c.settings.mode = Mode::Hybrid; know(&mut c); (home, c)
}
fn know(c: &mut Core) { for f in c.files.clone() { c.library.infos.entry(f.id.clone()).or_insert_with(|| examine(&f.path)); } }
fn ids(c: &Core, v: View) -> Vec<String> { c.list(v).into_iter().map(|f| f.name).collect() }
fn by(c: &Core, n: &str) -> String { c.files.iter().find(|f| f.name.starts_with(n)).unwrap_or_else(|| panic!("{n}")).id.clone() }

#[test] fn playlists_are_folders() {
    let _g = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let (home, mut c) = fresh("lists");
    let dir = |n: &str| home.join("songs/Playlists").join(n);
    let files = |n: &str| { let mut v: Vec<String> = std::fs::read_dir(dir(n)).map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default(); v.sort(); v };
    let (a, b, m) = (by(&c, "Arena"), by(&c, "Boom"), by(&c, "Maple"));
    let l = c.new_list("Best: of?"); assert_eq!(c.library.lists[l].name, "Best- of-"); assert!(dir("Best- of-").is_dir());
    c.add_to_list(l, &[a.clone(), b.clone(), m.clone()], None);
    assert_eq!(files("Best- of-"), ["Arena Rock.mid", "Boom Bap.mid", "Maple Leaf Rag - Joplin.mid"]);
    c.add_to_list(l, &[m.clone()], Some(0)); assert_eq!(ids(&c, View::List(l))[0], "Maple Leaf Rag - Joplin"); // reordering
    c.refresh(); assert_eq!(ids(&c, View::List(l)).len(), 3); assert_eq!(c.list(View::All).len(), 15); // copies don't show up twice
    // files put into or taken out of the folder by hand
    std::fs::copy("assets/songs/piano/Canon in D - Pachelbel.mid", dir("Best- of-").join("My own tune.mid")).unwrap();
    std::fs::remove_file(dir("Best- of-").join("Boom Bap.mid")).unwrap();
    c.refresh(); assert_eq!(ids(&c, View::List(l)), ["Maple Leaf Rag - Joplin", "Arena Rock", "My own tune"]); assert_eq!(c.list(View::All).len(), 16);
    // a new folder is a new playlist
    std::fs::create_dir(dir("By hand")).unwrap(); std::fs::copy(c.path(&a), dir("By hand").join("Arena Rock.mid")).unwrap();
    c.refresh(); assert_eq!(c.library.lists[1].name, "By hand"); assert_eq!(c.library.lists[1].songs[0].id, a);
    // renaming keeps songs, stars and settings
    let own = by(&c, "My own"); c.toggle_favorite(&own); c.library.songs.entry(own.clone()).or_default().speed = 70;
    c.rename_list(l, "Party"); assert!(dir("Party").is_dir() && !dir("Best- of-").exists()); assert_eq!(ids(&c, View::List(l)).len(), 3);
    let own = by(&c, "My own"); assert_eq!(own, "Playlists/Party/My own tune.mid"); assert_eq!(c.prefs(&own).speed, 70); assert_eq!(ids(&c, View::Favorites), ["My own tune"]);
    c.rename_song(&a, "Arena/Rock 2"); let a = by(&c, "Arena"); assert_eq!(a, "drums/Arena-Rock 2.mid"); assert!(files("Party").contains(&"Arena-Rock 2.mid".into()) && files("By hand") == ["Arena-Rock 2.mid"]);
    c.copy_list(l); assert_eq!(c.library.lists[2].name, "Party copy"); assert_eq!(ids(&c, View::List(2)).len(), 3);
    c.merge_list(l, 1); assert_eq!(ids(&c, View::List(1)).len(), 3);
    c.delete_list(2); c.delete_list(1); assert_eq!(c.library.lists.len(), 1); c.undo(); assert_eq!(ids(&c, View::List(1)).len(), 3); assert_eq!(files("By hand").len(), 3);
    // deleting a playlist never loses a song, and undo brings everything back
    c.delete_list(l); assert!(!dir("Party").exists()); assert!(c.files.iter().any(|f| f.name == "My own tune")); let own = by(&c, "My own"); assert_eq!(c.prefs(&own).speed, 70);
    c.undo(); assert!(files("Party").contains(&"My own tune.mid".into())); assert_eq!(c.list(View::All).len(), 16);
    // deleting songs, with undo
    let l = c.library.lists.iter().position(|l| l.name == "Party").unwrap(); let n = files("Party").len();
    c.delete_songs(&[m.clone(), a.clone()]); assert_eq!(c.list(View::All).len(), 14); assert_eq!(files("Party").len(), n - 2); assert!(home.join("Deleted").read_dir().unwrap().count() >= 2);
    c.undo(); assert_eq!(c.list(View::All).len(), 16); assert_eq!(files("Party").len(), n); assert_eq!(ids(&c, View::List(l)).len(), 3);
    let own = by(&c, "My own"); for l in 0..c.library.lists.len() { c.remove_from_list(l, &[own.clone()]); } assert!(c.files.iter().any(|f| f.name == "My own tune")); // the only copy moves to the library
    c.save(); let (n, v) = (c.library.lists.len(), ids(&c, View::List(l))); let again = Core::new(home); assert_eq!(again.library.lists.len(), n); assert_eq!(ids(&again, View::List(l)), v);
}
#[test] fn hybrid_and_queue() {
    let _g = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let (_, mut c) = fresh("hybrid");
    assert_eq!(c.list(View::All).len(), 15);
    let (d, p) = (by(&c, "In the Hall of the Mountain King"), "piano/In the Hall of the Mountain King - Grieg.mid".to_string()); assert!(d.starts_with("drums"));
    c.link_songs(&p, &d); assert_eq!(c.list(View::All).len(), 14); // one entry now
    let e = c.find(&d).unwrap().clone(); c.select(e); assert!(c.is_drums() && !c.message.contains("made")); let n = c.events.len();
    c.set_instrument(Mode::Piano); assert!(!c.is_drums()); assert_eq!(c.events.len(), arrange::piano(&load::load(&c.path(&p)).unwrap(), &Sound::default(), 0).unwrap().events.len()); assert_ne!(c.events.len(), n);
    c.step(1, false); c.step(-1, false); assert!(!c.is_drums(), "the choice is remembered"); c.unlink(&d); assert_eq!(c.list(View::All).len(), 15);
    let m = by(&c, "Maple"); let e = c.find(&m).unwrap().clone(); c.select(e); c.set_instrument(Mode::Drums); assert!(c.message.contains("made this drum part"));
    c.tune(|p| { p.speed = 150; p.sound.style = 1; }); let len = c.length; let a = by(&c, "Arena"); let e = c.find(&a).unwrap().clone(); c.select(e); assert_eq!(c.now_prefs().speed, 100);
    let e = c.find(&m).unwrap().clone(); c.select(e); assert_eq!((c.now_prefs().speed, c.length), (150, len)); // speed belongs to the song
    let (x, y) = (by(&c, "Funk"), by(&c, "Metal")); c.play_next(&[x.clone()], false); c.play_next(&[y.clone()], true); assert_eq!(c.next, [y.clone(), x.clone()]);
    c.step(1, false); assert_eq!(c.song.as_ref().unwrap().id, y); c.step(1, false); assert_eq!(c.song.as_ref().unwrap().id, x); assert!(c.next.is_empty());
    c.set_mode(Mode::Drums); assert_eq!(c.list(View::All).len(), 8); c.set_mode(Mode::Piano); assert_eq!(c.list(View::All).len(), 7);
    std::fs::copy(c.path(&m), c.songs().join("Other name.mid")).unwrap(); c.refresh(); know(&mut c); assert_eq!(c.list(View::Doubles).len(), 2); c.delete_copies(); assert_eq!(c.list(View::Doubles).len(), 0);
    println!("fast {:?} short {:?}", ids(&c, View::Fast), ids(&c, View::Short));
}
#[test] fn playing_and_hotkeys() {
    let _g = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let (home, mut c) = fresh("play"); let _ = &home;
    let a = by(&c, "Arena"); let e = c.find(&a).unwrap().clone(); c.select(e);
    TEST_FRONT.store(0, Relaxed); c.toggle(false); wait(300); assert!(LOG.lock().unwrap().is_empty() && c.player.live.lock().unwrap().waiting);
    TEST_FRONT.store(7, Relaxed); wait(2500); assert!(LOG.lock().unwrap().len() > 10);
    c.toggle(false); let at = c.position; assert!(at > 1.0 && c.paused && stuck().is_empty()); c.toggle(false); wait(200); assert!(c.now() > at);
    c.tune(|s| s.speed = 50); assert!(c.player.running() && c.now() > at * 1.9); wait(100);
    c.hotkey(Hotkey::plain(0x76), false); assert!(c.player.running() && c.song.as_ref().unwrap().id != a);
    c.hotkey(Hotkey::plain(0x77), false); assert!(!c.player.running() && stuck().is_empty());
    let l = c.new_list("Mix"); c.add_to_list(l, &[a.clone()], None); c.capturing = Some(Capture::List(l)); c.hotkey(Hotkey { ctrl: true, ..Hotkey::plain(b'1') }, true);
    c.hotkey(Hotkey { ctrl: true, ..Hotkey::plain(b'1') }, false); assert!(c.player.running() && c.view == View::List(l)); wait(900);
    c.capturing = Some(Capture::Action(4)); c.hotkey(Hotkey::plain(0x23), true); c.hotkey(Hotkey::plain(0x23), false); assert!(!c.player.running() && stuck().is_empty()); // panic key
    c.capturing = Some(Capture::Action(1)); c.hotkey(Hotkey::plain(0x23), true); assert_eq!((c.settings.hot[1].as_ref().unwrap().label(), c.settings.hot[4].as_ref().unwrap().label()), ("End".into(), "F8".into()));
    assert_eq!(c.prefs(&a).plays, 2);
}
fn press(c: &mut Core, k: u8, down: bool, ours: bool) { c.note_key(NoteKey { key: k, shift: false, down, at: std::time::Instant::now() }, ours); }
#[test] fn recorder_loop_and_beat() {
    let _g = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let (_, mut c) = fresh("make");
    let m = by(&c, "Maple"); let e = c.find(&m).unwrap().clone(); c.select(e);
    c.record(); for k in b"tyu" { press(&mut c, *k, true, false); wait(100); press(&mut c, *k, false, false); wait(50); }
    TEST_FRONT.store(9, Relaxed); press(&mut c, b'q', true, false); TEST_FRONT.store(7, Relaxed); // typed somewhere else: ignored
    c.record(); let s = c.song.clone().unwrap(); assert_eq!(s.name, "Piano recording"); assert_eq!(c.events.iter().map(|e| e.key).collect::<Vec<_>>(), b"tyu");
    assert!((c.events[1].start - 0.15).abs() < 0.03 && (c.events[0].end - 0.1).abs() < 0.03);
    assert!(crate::input::NOTES.lock().unwrap().is_none(), "nothing is listened to after recording");
    // loop station: two bars at 200 bpm is 2.4 seconds
    c.looper.bpm = 200; c.loop_play(true); wait(300); c.tick(); c.loop_record(); assert!(c.looper.armed);
    let end = std::time::Instant::now() + Duration::from_millis(5400); let mut hit = 0;
    while std::time::Instant::now() < end { c.tick(); let now = c.now(); if c.looper.taking && ((hit == 0 && now > 0.61) || (hit == 1 && now > 1.18)) { press(&mut c, b't', true, true); wait(60); press(&mut c, b't', false, true); hit += 1; } wait(5); }
    assert_eq!(c.looper.layers.len(), 1); let l = &c.looper.layers[0].0; println!("{:?}", l.iter().map(|e| e.start).collect::<Vec<_>>());
    assert!(l.len() == 2 && (l[0].start - 0.6).abs() < 0.001 && (l[1].start - 1.2).abs() < 0.001); // moved onto the beat
    assert!(c.player.running()); c.loop_save(); c.stop(); assert!(c.files.iter().any(|f| f.name == "My loop"));
    // beat maker, changed while it plays
    c.beat.bpm = 200; c.beat.grid[0][0] = true; c.beat_play(false); wait(700); c.beat.grid[8][1] = true; c.beat_changed(false); LOG.lock().unwrap().clear(); wait(2600);
    let log = LOG.lock().unwrap().clone(); assert!(log.contains(&(30, false)) && log.contains(&(46, false))); c.stop(); wait(60);
    c.beat_save(); let b = by(&c, "My beat"); let r = load::load(&c.path(&b)).unwrap(); assert_eq!(r.notes.len(), 16);
}
#[test] fn editor() {
    let _g = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let (_, mut c) = fresh("edit");
    let m = by(&c, "Prelude"); let e = c.find(&m).unwrap().clone(); c.select(e); let before = std::fs::read(c.path(&m)).unwrap();
    c.edit(); let e = c.editor.as_mut().unwrap(); let n = e.notes.len(); e.remember(); e.notes.pop(); e.picked.pop(); e.back(false); assert_eq!(e.notes.len(), n); e.back(true); assert_eq!(e.notes.len(), n - 1);
    c.edit_save(); assert_eq!(std::fs::read(c.path(&m)).unwrap(), before); let s = c.song.clone().unwrap(); assert_eq!(s.name, "Prelude in C - Bach (edited)"); assert_eq!(c.events.len(), n - 1);
    let e = c.editor.as_mut().unwrap(); e.remember(); e.notes.pop(); e.picked.pop(); c.edit_save(); assert_eq!(c.song.as_ref().unwrap().id, s.id); assert_eq!(c.events.len(), n - 2); // saves into the same copy
}
#[test] fn adding_and_moving_over() {
    let _g = ONE.lock().unwrap_or_else(|e| e.into_inner());
    // settings of version 1.2, like on the PC
    let home = std::path::PathBuf::from("/tmp/core-old"); let _ = std::fs::remove_dir_all(&home); std::fs::create_dir_all(home.join("songs/piano")).unwrap();
    std::fs::copy("assets/songs/piano/Fur Elise - Beethoven.mid", home.join("songs/piano/Elise.mid.mid")).unwrap();
    std::fs::write(home.join("settings.json"), r#"{"mode":"piano","speed":100,"clean":true,"color":3,"keys":[{"vk":56,"ctrl":false,"alt":false,"shift":false,"name":"8"},{"vk":119,"name":"F8"},{"vk":116,"name":"F5"},{"vk":118,"name":"F7"}],"drum_keys":["c","a","j","h","k","w","s","d"],"favorites":["piano/Elise.mid.mid"],"playlists":[{"name":"stfu","songs":["piano/Elise.mid.mid"]}]}"#).unwrap();
    let mut c = Core::new(home.clone());
    assert_eq!((c.settings.hot[0].as_ref().unwrap().label(), c.settings.color, c.settings.mode), ("8".into(), 3, Mode::Piano)); assert_eq!(ids(&c, View::List(0)), ["Elise"]); assert_eq!(ids(&c, View::Favorites), ["Elise"]); assert!(home.join("songs/Playlists/stfu/Elise.mid.mid").exists());
    c.save(); let c2 = Core::new(home.clone()); assert_eq!(c2.library.lists.len(), 1); assert_eq!(c2.settings.hot[0].as_ref().unwrap().label(), "8");
    // packs
    let zip = home.join("Cool Pack.zip"); let mut z = zip::ZipWriter::new(std::fs::File::create(&zip).unwrap()); let o = zip::write::SimpleFileOptions::default();
    for (n, d) in [("Band - Song/notes.chart", CHART), ("a/tune.abc", b"X:1\nK:C\nCDEF"), ("../../evil.txt", b"asdf"), ("bad.mid", b"nope")] { z.start_file(n, o).unwrap(); z.write_all(d).unwrap(); } z.finish().unwrap();
    std::fs::write(home.join("x.sng"), sng(&[("notes.chart", CHART)])).unwrap();
    c.add(&[zip, home.join("x.sng")]); println!("{} {:?}", c.toast.as_ref().unwrap().text, c.files.iter().map(|f| &f.id).collect::<Vec<_>>());
    for f in ["drums/Band - Song.chart", "piano/tune.abc", "drums/Some Band - Test Song.chart"] { assert!(home.join("songs").join(f).exists(), "{f}"); } assert!(!std::path::Path::new("/tmp/evil.txt").exists());
}
use crate::{human, practice::Practice};
#[test] fn humanoid() {
    for f in real() {
        let raw = load::load(&f).unwrap();
        for drums in [true, false] {
            let Ok(a) = (if drums { arrange::drums(&raw, &Sound::default(), K) } else { arrange::piano(&raw, &Sound::default(), 0) }) else { continue };
            let off = human::play(&a.events, &human::Human::default(), drums, 5); assert_eq!(off, a.events);
            for (name, v) in human::PLAYERS {
                let h = human::Human { on: true, timing: v[0], drift: v[1], roll: v[2], touch: v[3], mistakes: v[4] };
                let e = human::play(&a.events, &h, drums, 5);
                check(&arrange::plan(&e, drums, 1.0, 1, 0.04), name);
                assert!(e.windows(2).all(|w| w[0].start <= w[1].start) && e.iter().all(|x| x.start >= 0.0 && x.end >= x.start && x.sound <= 108));
                assert_ne!(e, human::play(&a.events, &h, drums, 99)); // never the same twice
                if v[4] == 0 { assert_eq!(e.len(), a.events.len()); let end = |v: &[arrange::Event]| v.last().unwrap().start; assert!((end(&e) - end(&a.events)).abs() < 0.25, "{f:?} stays in time"); }
                else { assert!((e.len() as f64 / a.events.len() as f64 - 1.0).abs() < 0.05); }
            }
        }
    }
}
#[test] fn practice_round() {
    let notes = || (0..20).map(|i| (i as f64 * 0.5, b'a', false, 38u8));
    let mut p = Practice::new(notes(), 9.6, false); let mut n = 0;
    while !p.done { p.advance(0.01); if n < 15 && p.at >= n as f64 * 0.5 + 0.01 { assert!(p.press(b'a', false)); n += 1; } }
    assert_eq!((p.perfect, p.missed, p.best_combo), (15, 5, 15)); assert!(!p.press(b'x', false)); assert_eq!(p.combo, 0);
    let mut p = Practice::new(notes(), 9.6, true); for _ in 0..2000 { p.advance(0.01); } assert!(p.at.abs() < 0.001, "it waits"); for _ in 0..20 { while !p.press(b'a', false) { p.advance(0.02); } } for _ in 0..200 { p.advance(0.02); } assert!(p.done && p.missed == 0);
}
#[test] fn parts_marks_stats_backup() {
    let _g = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let (home, mut c) = fresh("more");
    let a = by(&c, "Arena"); let e = c.find(&a).unwrap().clone(); c.select(e);
    c.library.songs.entry(a.clone()).or_default().part = Some((2.0, 3.0)); c.start(); assert!((c.position - 2.0).abs() < 0.01);
    let mut back = 0; let mut last = 0.0; let end = std::time::Instant::now() + Duration::from_millis(3300);
    while std::time::Instant::now() < end { c.tick(); let n = c.now(); if n < last { back += 1; } last = n; assert!(n < 3.05); wait(4); } assert!(back >= 2, "{back}"); assert!(c.library.stats.seconds > 1.0 && c.library.stats.notes > 5); c.stop(); assert!(stuck().is_empty());
    c.clear_part(); c.seek(5.0); c.mark(); c.seek(9.0); c.mark(); c.seek(0.0); c.next_mark(); assert_eq!(c.position, 5.0); c.next_mark(); assert_eq!(c.position, 9.0); c.mark(); assert_eq!(c.now_prefs().marks, [5.0]);
    // countdown: nothing is pressed for the first second
    c.stop(); c.settings.countdown = 1; LOG.lock().unwrap().clear(); c.start(); wait(700); assert!(LOG.lock().unwrap().is_empty() && c.now() < 0.0); wait(700); assert!(!LOG.lock().unwrap().is_empty()); c.stop(); c.settings.countdown = 0;
    // humanoid mode plays differently every time
    c.settings.human.on = true; c.start(); let x: Vec<f64> = c.actions.iter().map(|a| a.t).collect(); c.stop(); c.start(); assert_ne!(x, c.actions.iter().map(|a| a.t).collect::<Vec<_>>()); c.stop(); c.settings.human.on = false;
    // setups for games
    c.save_game("One"); c.change(|s| { s.drum_keys[0] = 'x'; s.low = 48; s.high = 84; }); c.save_game("Two"); c.load_game(0); assert_eq!((c.settings.drum_keys[0], c.settings.low), ('c', 36)); c.load_game(1); assert_eq!(c.settings.high, 84);
    let m = by(&c, "Maple"); let e = c.find(&m).unwrap().clone(); c.select(e); assert!(c.events.iter().all(|e| (48..=84).contains(&e.sound))); c.load_game(0);
    c.mix(10.0); let l = c.library.lists.len() - 1; let t: f64 = c.list(View::List(l)).iter().map(|f| c.seconds(&f.id)).sum(); assert!(t > 500.0, "{t}");
    c.library.songs.entry(a.clone()).or_default().stars = 4; assert_eq!(ids(&c, View::Best), ["Arena Rock"]);
    c.settings.sort = (2, true); c.view = View::All; let v = c.list(View::All); assert!(c.seconds(&v[0].id) >= c.seconds(&v[5].id));
    c.save(); let zip = home.join("b.zip"); load::pack(&c.backup_files(), &zip).unwrap();
    let (_, mut d) = fresh("restored"); let gone: Vec<String> = d.files.iter().map(|f| f.id.clone()).collect(); d.delete_songs(&gone); assert!(d.files.is_empty()); d.restore(&zip); assert_eq!(d.list(View::All).len(), 15); assert_eq!(d.prefs(&a).stars, 4); assert_eq!(d.library.lists[0].name, "Random mix"); assert!(!ids(&d, View::List(0)).is_empty());
    assert!(load::restore("src/main.rs".as_ref(), &home).is_err());
}
#[test] fn sound_extras() {
    let raw = load::load("assets/songs/piano/Fur Elise - Beethoven.mid".as_ref()).unwrap(); let d = Sound::default();
    let n = |s: Sound| arrange::piano(&raw, &s, 0).unwrap().events; let base = n(d.clone());
    assert_ne!(n(Sound { mirror: true, ..d.clone() }), base); assert_ne!(n(Sound { swing: 60, ..d.clone() }), base); assert!(n(Sound { double: 1, ..d.clone() }).len() > base.len());
    let rag = load::load("assets/songs/piano/Maple Leaf Rag - Joplin.mid".as_ref()).unwrap(); let together = |s: Sound| { let e = arrange::piano(&rag, &s, 0).unwrap().events; e.windows(2).filter(|w| w[1].start - w[0].start < 0.01).count() };
    assert!(together(Sound { arp: true, ..d.clone() }) * 3 < together(d.clone()));
}
#[test] fn karaoke() {
    let ev: Vec<u8> = [&[0u8, 0xff, 5, 3][..], b"Hel", &[48, 0xff, 5, 3], b"lo ", &[48, 0xff, 5, 5], b"world", &[0x83, 0x60, 0xff, 5, 4], b"/New", &[48, 0xff, 5, 5], b" line", &[0, 0x90, 60, 90, 48, 0x90, 60, 0]].concat();
    let d = [b"MThd\0\0\0\x06\0\x01\0\x01\0\x60MTrk", &(ev.len() as u32).to_be_bytes()[..], &ev].concat();
    let r = load::parse(&d, "mid").unwrap(); assert_eq!(r.words.len(), 5);
    let _g = ONE.lock().unwrap_or_else(|e| e.into_inner()); let (home, mut c) = fresh("words"); let f = home.join("k.mid"); std::fs::write(&f, d).unwrap(); c.add(&[f]); println!("{:?}", c.words); assert_eq!(c.words.iter().map(|w| w.2.clone()).collect::<Vec<_>>(), ["Hello world", "New line"]);
}
#[test] fn phone_remote() {
    let _g = ONE.lock().unwrap_or_else(|e| e.into_inner()); use std::io::Read;
    let (_, c) = fresh("remote"); let core = std::sync::Arc::new(std::sync::Mutex::new(c));
    let r = crate::remote::start(core.clone(), "abc123".into(), || {}).unwrap(); let port: u16 = r.url.split(':').nth(2).unwrap().split('/').next().unwrap().parse().unwrap();
    let ask = |m: &str, p: &str| { let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap(); write!(s, "{m} {p} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap(); let mut o = String::new(); let _ = s.read_to_string(&mut o); o };
    assert!(ask("GET", "/").starts_with("HTTP/1.1 404") && ask("GET", "/wrong/state").contains("404") && ask("POST", "/abc12/play").contains("404")); assert!(!core.lock().unwrap().player.running());
    assert!(ask("GET", "/abc123/").contains("<title>")); assert!(ask("GET", "/abc123/state").contains("Arena Rock"));
    assert!(ask("POST", "/abc123/song/1").contains("\"playing\":true")); assert!(core.lock().unwrap().player.running()); ask("GET", "/abc123/stop"); assert!(core.lock().unwrap().player.running(), "links can't press buttons"); ask("POST", "/abc123/stop"); assert!(!core.lock().unwrap().player.running());
    ask("BAD", ""); drop(r); wait(300); assert!(std::net::TcpStream::connect(("127.0.0.1", port)).is_err());
}
fn brain() -> crate::smart::Know { crate::smart::Know::load(std::env::var("KNOW").ok().and_then(|p| std::fs::read(p).ok()).as_deref()) }
#[test] fn smart_names() {
    let k = brain(); println!("{} facts, {} cats", k.len(), k.cats.len());
    let l = crate::smart::Learned::default(); let mut bad = 0;
    for (n, want) in [("(WIP) Il Vento D'oro (Giorno's Theme) JJBA Golden Wind", "JoJo"), ("37848 Jojo-Sono-Chi-no-Sadame.mid", "JoJo"), ("Coda - Bloody Stream (JJBA Part 2 OP)", "JoJo"), ("Fighting Gold – ????", "JoJo"), ("JJBA - Great Days - ( OS v. by Kei )", "JoJo"), ("SPIN - Kroi  (W.I.P)", "JoJo"), ("giornos theme", "JoJo"), ("jotaro theme piano", "JoJo"), ("figthing gold", "JoJo"), ("BloodyStream", "JoJo"),
        ("Cyberpunk 2077 OST - Let's Eat Grandma - I Really Want To Stay At Your House", "Cyberpunk"), ("I really want to stay at your house", "Cyberpunk"), ("ASGORE", "Undertale"), ("Kaneki", "Tokyo Ghoul"), ("My Love", ""), ("The End", ""), ("Usagi Tsukino", "Sailor"), ("Inuyasha affections touching across time", "Inuyasha"), ("megalovania", "Undertale"), ("BIG SHOT - Toby Fox", "Deltarune"), ("It's TV Time (Side B)", "Deltarune"), ("Bad Apple", "Touhou"), ("It's Going Down Now (Persona 3 Reload)", "Persona"), ("Memories of You - Persona 3 Reload", "Persona"), ("Persona 5 - Last Surprise", "Persona"),
        ("Plants Vs. Zombies (PvZ) - Brainiac Maniac", "Plants"), ("Megalobrainiac (Megalovania + Brainiac Maniac)", "Undertale"), ("Doors OST - Dawn Of The Doors", "Doors"), ("My Ordinary Life   [ The Living Tombstone ]", "The Living Tombstone"), ("Fur Elise - Beethoven", "Classical"), ("Sonata Facile - Mozart", "Classical"), ("Ballade No. 1", "Classical"), ("Rush E", "Memes"), ("Gangstas paradise", "Coolio"), ("JVKE - golden hour", "JVKE"),
        ("unravel", "Tokyo Ghoul"), ("Gurenge LiSA", "Demon Slayer"), ("Seishun Complex", "Bocchi"), ("Interstellar Main Theme", "Film"), ("Rick Astley - Never Gonna Give You Up", "Memes"), ("sweden c418", "Minecraft"), ("Rayquaza battle", "Pok"), ("pupsies -  misery   full song", "pupsies"), ("Untitled 4", ""), ("my song", ""), ("piano practice monday", ""), ("loose canon - puzzle", ""), ("lofi study beat", ""), ("fixupboy - tesla (electro mix)", "")] {
        let v = k.check(n, &[], &[], &l, &[]); let got = v.hits.iter().map(|h| format!("{} {:.0} [{}]", h.cat, h.score, h.why)).collect::<Vec<_>>().join(" | ");
        let ok = if want.is_empty() { v.hits.is_empty() } else { v.hits.iter().any(|h| h.cat.contains(want)) }; if !ok { bad += 1; } println!("{} {n}  =>  {got}", if ok { "  " } else { "XX" });
    }
    println!("bad {bad}"); assert_eq!(bad, 0);
}

#[test] fn smart_more_names() {
    let k = brain(); let l = crate::smart::Learned::default(); let (mut bad, mut n) = (0, 0);
    for (n0, want) in [("Tank! - Cowboy Bebop OP", "Bebop"), ("sans theme", "Undertale"), ("SPAMTON NEO battle", "Deltarune"), ("Itachi vs Sasuke", "Naruto"), ("aot season 4 the rumbling", "Attack"), ("Gojo theme hard version", "Jujutsu"), ("jjk op 2 vivid vice", "Jujutsu"), ("Kaguya sama love is war op 1", "Kaguya"), ("Idol YOASOBI (Piano)", "Oshi"), ("Zenzenzense", "Your Name"), ("Merry go round of life", "Ghibli"),
        ("SnK - Vogel im Kafig", "Attack"), ("lost ones weeping", "Vocaloid"), ("Mario Kart Wii - Coconut Mall", "Mario"), ("lavender town creepy", "Pok"), ("One Winged Angel", "Final Fantasy"), ("nier automata weight of the world", "NieR"), ("wii shop channel music", "Memes"), ("River flows in you yiruma", ""), ("chopin nocturne op 9 no 2", "Classical"), ("Pirates of the Caribbean - He's a Pirate", "Disney"), ("golden wind", "JoJo"), ("Diavolo King Crimson theme", "JoJo"),
        ("Rebel Path cyberpunk", "Cyberpunk"), ("never fade away", "Cyberpunk"), ("hollow knight - city of tears", "Hollow Knight"), ("moonlight sonata 3rd movement", "Classical"), ("FNAF 1 song", "Freddy"), ("tetris theme", "Tetris"), ("Blinding Lights - The Weeknd", "The Weeknd"), ("Adele - Someone Like You", "Adele"), ("Bohemian Rhapsody Queen", "Queen"), ("Numb linkin park midi", "Linkin Park"), ("stand proud", "JoJo"), ("one piece - overtaken", "One Piece"), ("my heart will go on", "Film"),
        ("ピアノ 残酷な天使のテーゼ", "Evangelion"), ("Lucy Heartfilia theme", ""), ("Frieren OST - Zoltraak", "Frieren"), ("Solo Leveling OP - LEveL", "Solo Leveling"), ("Dandadan Otonoke", "DAN DA DAN"), ("hazbin loser baby", "Hazbin"), ("pigstep", "Minecraft"), ("Rush B", "Memes"), ("k-pop demon hunters golden", "KPop"), ("Dragon Ball Z - Cha-La Head-Cha-La", "Dragon Ball"), ("geometry dash stereo madness", "Geometry"), ("Fukashigi no Carte", "Bunny"), ("Test", ""), ("aaaa", ""), ("New Recording 12", ""), ("Song for my mom", ""), ("Beat 3", ""), ("untitled piano piece", "")] {
        let v = k.check(n0, &[], &[], &l, &[]); n += 1; let got = v.hits.iter().map(|h| format!("{} {:.0} [{}]", h.cat, h.score, h.why)).collect::<Vec<_>>().join(" | ");
        let ok = if want.is_empty() { true } else { v.hits.iter().any(|h| h.cat.contains(want)) }; if !ok { bad += 1; } if !ok || want.is_empty() { println!("{} {n0}  =>  {got}", if ok { "?" } else { "XX" }); }
    }
    println!("bad {bad} of {n}"); assert!(bad <= 1);
}
#[test] fn smart_search_and_learning() {
    use crate::smart::*;
    let k = Know::load(None); let mut l = Learned::default();
    let net = |host: &str, path: &str, _: Option<&str>| -> Result<String, String> { Ok(match host {
        "itunes.apple.com" if path.contains("moonfall") => r#"{"results":[{"trackName":"Moonfall Waltz","artistName":"Nobody","collectionName":"Starlit Knights 3 (Original Game Soundtrack)","primaryGenreName":"Video Game"},{"trackName":"Other","artistName":"X","collectionName":"Naruto","primaryGenreName":"Anime"}]}"#,
        "itunes.apple.com" if path.contains("goldrush") => r#"{"results":[{"trackName":"Goldrush Parade","artistName":"Zed","collectionName":"JoJo's Bizarre Adventure: Part 9 O.S.T","primaryGenreName":"Anime"}]}"#,
        "itunes.apple.com" if path.contains("ordinary") => r#"{"results":[{"trackName":"My Ordinary Life","artistName":"The Living Tombstone","collectionName":"My Ordinary Life - Single","primaryGenreName":"Electronic"}]}"#,
        "en.wikipedia.org" if path.contains("skyline") => r#"{"query":{"pages":{"1":{"title":"Skyline Hearts","index":1,"extract":"\"Skyline Hearts\" is a song by Somebody. It is the opening theme of the anime series Ocean Riders of Mars, which aired in 2029."}}}}"#,
        "www.wikidata.org" if path.contains("wbsearch") && path.contains("zorblax") => r#"{"search":[{"id":"Q1","label":"Zorblax","match":{"text":"Zorblax"}}]}"#,
        "www.wikidata.org" if path.contains("claims") => r#"{"entities":{"Q1":{"claims":{"P1441":[{"mainsnak":{"datavalue":{"value":{"id":"Q2"}}}}]}}}}"#,
        "www.wikidata.org" if path.contains("labels") => r#"{"entities":{"Q2":{"labels":{"mul":{"value":"Galaxy Chefs"}},"descriptions":{"en":{"value":"cooking television series"}}}}}"#, _ => "{}" }.into()) };
    let first = |n: &str, l: &Learned| { let (v, sure) = search(&k, n, &net).unwrap(); assert!(sure); let c = k.check(n, &[], &v, l, &[]); println!("{n}: {v:?} -> {:?}", c.hits); c.hits.first().map(|h| h.cat.clone()).unwrap_or_default() };
    assert_eq!(first("Moonfall Waltz (piano)", &l), "Starlit Knights 3"); assert_eq!(first("goldrush parade", &l), "JoJo's Bizarre Adventure"); assert_eq!(first("Skyline Hearts", &l), "Ocean Riders of Mars"); assert_eq!(first("Zorblax theme", &l), "Galaxy Chefs"); assert_eq!(first("qwertz uiopa", &l), ""); assert_eq!(first("My Ordinary Life   [ The Living Tombstone ]", &l), "The Living Tombstone");
    assert!(search(&k, "abc def", &|_, _, _| Err("x".into())).is_err());
    k.teach(&mut l, "loose canon - puzzle", vec!["Indie".into()]); let c = |n: &str| k.check(n, &[], &[], &l, &[]).hits.first().map(|h| h.cat.clone()).unwrap_or_default(); assert_eq!(c("loose canon - puzzle"), "Indie"); assert_eq!(c("loose canon - another one"), "Indie"); assert_ne!(c("puzzle"), "");
    let mut o = String::new(); assert_eq!(rows("ca", "?a\t?b\n\"Zorgon the Brave\"@en\t\"Naruto the Movie: Blood\"@en\n\"Q12\"\t\"x\"@en\n\"Mira Volkova\"@en\t\"Hyperline Saga\"@en\n", &mut o), 2);
    let k = Know::load(Some(&squeeze(&o))); let c = |n: &str| k.check(n, &[], &[], &l, &[]).hits.first().map(|h| h.cat.clone()).unwrap_or_default(); assert_eq!(c("zorgon the brave theme"), "Naruto"); assert_eq!(c("Mira Volkova"), "Hyperline Saga"); assert_eq!(questions().len(), 28);
}
#[test] fn smart_in_app() {
    let _g = ONE.lock().unwrap_or_else(|e| e.into_inner()); let (home, c) = fresh("smart");
    for n in ["Fighting Gold", "Giornos Theme", "Rebel Path", "zz qq unknown"] { std::fs::copy(home.join("songs/piano/Fur Elise - Beethoven.mid"), home.join(format!("songs/piano/{n}.mid"))).unwrap(); }
    let core = std::sync::Arc::new(std::sync::Mutex::new(c)); { let mut c = core.lock().unwrap(); c.refresh(); c.settings.smart_online = false; }
    let c2 = core.clone(); std::thread::spawn(move || crate::core::sorter(c2, || {}, &|_, _, _| Err("off".into())));
    let until = |f: &dyn Fn(&crate::core::Core) -> bool| { for _ in 0..2500 { if f(&core.lock().unwrap()) { return true; } wait(10); } false };
    assert!(until(&|c| c.smart.busy.is_none() && c.smart.verdicts.len() == c.files.len() && !c.smart.cats.is_empty()));
    { let mut c = core.lock().unwrap(); println!("{:?}", c.smart.cats.iter().map(|c| (c.name.clone(), c.songs.len())).collect::<Vec<_>>()); let i = c.smart.cats.iter().position(|c| c.name.starts_with("JoJo")).unwrap(); assert_eq!(ids(&c, View::Smart(i)), ["Fighting Gold", "Giornos Theme"]);
      let z = by(&c, "zz"); c.view = View::Smart(i); c.smart_move(&[z], Some(vec!["Mine".into()])); assert!(c.smart.cats.iter().any(|c| c.name == "Mine")); c.smart_keep(Some(i)); let l = c.library.lists.last().unwrap(); assert_eq!((l.name.as_str(), l.songs.len()), ("JoJo's Bizarre Adventure", 2)); }
    wait(500); assert!(until(&|c| c.smart.busy.is_none())); assert!(core.lock().unwrap().smart.cats.iter().any(|c| c.name == "Mine")); assert!(home.join("smart.json").exists());
}
#[test] fn smart_waits_politely() {
    // One service says "too many": the song is not given up, and what others said still counts
    let k = crate::smart::Know::load(None);
    let (v, sure) = crate::smart::search(&k, "zorblax parade", &|h, _, _| if h.contains("wiki") { Err("answered 429".into()) } else { Ok("{}".into()) }).unwrap(); assert!(v.is_empty() && !sure);
}
#[test] fn smart_download() {
    let _g = ONE.lock().unwrap_or_else(|e| e.into_inner()); let (home, c) = fresh("smartload");
    std::fs::copy(home.join("songs/piano/Fur Elise - Beethoven.mid"), home.join("songs/piano/Zorgon the Brave theme.mid")).unwrap();
    let core = std::sync::Arc::new(std::sync::Mutex::new(c)); { let mut c = core.lock().unwrap(); c.refresh(); c.settings.smart_online = false; c.smart.fetch = true; }
    let c2 = core.clone(); std::thread::spawn(move || crate::core::sorter(c2, || {}, &|h, _, _| if h.contains("query") { Ok("?a\t?b\n\"Zorgon the Brave\"@en\t\"Hyperline Saga\"@mul\n".into()) } else { Err("x".into()) }));
    for _ in 0..3000 { if core.lock().unwrap().smart.cats.iter().any(|c| c.name == "Hyperline Saga") { assert!(home.join("knowledge.bin").exists()); return; } wait(10); } panic!("not sorted");
}
#[test] fn smart_big() {
    if std::env::var("KNOW").is_err() { return; } let k = brain(); println!("{} facts", k.len()); let l = Default::default();
    for n in ["Lucy Heartfilia theme", "Zuko vs Azula", "Tracer theme overwatch", "Lara Croft theme", "Megumin explosion", "Usagi Tsukino", "Phoenix Wright objection", "Kratos vs Baldur", "Geralt", "Ellie guitar the last of us", "Shrek anthem", "Homura Akemi", "Walter White theme", "Inuyasha affections touching across time", "Halo theme", "minecraft but sad", "Sailor Moon theme", "My Love", "Hello", "Home", "Angel", "Alone", "Dream piano", "The Fight", "Red", "love story taylor swift", "Bloody Mary", "Vampire", "Spider dance", "Rain", "Cry for me", "summer", "Kaneki", "Victory", "The End", "Heroes", "Alice", "Marie", "sad song for piano", "practice 1", "Oliver", "Tokyo", "hotel california",
        "37848 Jojo-Sono-Chi-no-Sadame.mid", "It's TV Time (Side B)", "Jane! The Long Faces", "Metal Storm", "JVKE - golden hour", "Gangstas paradise", "loose canon - puzzle", "Memories of You - Persona 3 Reload"] {
        println!("{n} => {}", k.check(n, &[], &[], &l, &[]).hits.iter().map(|h| format!("{} {:.0} [{}]", h.cat, h.score, h.why)).collect::<Vec<_>>().join(" | ")); }
    let t = std::time::Instant::now(); for _ in 0..200 { k.check("Cyberpunk 2077 OST - Let's Eat Grandma - I Really Want To Stay At Your House", &[], &[], &l, &[]); } println!("{} us each", t.elapsed().as_micros() / 200);
    let t = std::time::Instant::now(); brain(); println!("loads in {:?}", t.elapsed());
}
use crate::{fx, more};
#[test] fn write_features() {
    let mut t = String::from("# Every new tool in version 4\n\n"); let mut head = |t: &mut String, h: &str, n: usize| *t += &format!("## {h} ({n})\n");
    head(&mut t, "Effects", fx::ALL.len()); for g in fx::GROUPS { t += &format!("\n**{g}**\n\n"); for f in fx::ALL.iter().filter(|f| f.group == g) { t += &format!("- {}: {} ({})\n", f.name, f.about, ["", "drums", "piano", "drums and piano"][f.on as usize]); } } t += "\n";
    head(&mut t, "Tools", more::TOOLS.len()); for g in more::TOOL_GROUPS { t += &format!("\n**{g}**\n\n"); for f in more::TOOLS.iter().filter(|f| f.group == g) { t += &if f.about.is_empty() { format!("- {}\n", f.name) } else { format!("- {}: {}\n", f.name, f.about) }; } } t += "\n";
    head(&mut t, "Options", more::OPTS.len()); for g in more::OPT_GROUPS { t += &format!("\n**{g}**\n\n"); for f in more::OPTS.iter().filter(|f| f.group == g) { t += &if f.about.is_empty() { format!("- {}\n", f.name) } else { format!("- {}: {}\n", f.name, f.about) }; } } t += "\n";
    head(&mut t, "Note editor", more::EDITS.len()); t += "\n"; for f in more::EDITS.iter() { t += &if f.about.is_empty() { format!("- {}\n", f.name) } else { format!("- {}: {}\n", f.name, f.about) }; }
    if let Ok(p) = std::env::var("FEATURES") { std::fs::write(p, t).unwrap(); }
}
#[test] fn every_effect() {
    let mut idle = vec![];
    for x in fx::ALL.iter() {
        assert_eq!(fx::ALL.iter().filter(|y| y.id == x.id).count(), 1); assert!(fx::GROUPS.contains(&x.group) && x.start > 0);
        let mut changed = 0;
        for f in ["assets/songs/piano/Fur Elise - Beethoven.mid", "assets/songs/piano/Maple Leaf Rag - Joplin.mid", "assets/songs/drums/Arena Rock.mid", "assets/songs/drums/Boom Bap.mid"] {
            let drums = f.contains("drums"); if x.on & if drums { 1 } else { 2 } == 0 { continue; }
            let raw = load::load(f.as_ref()).unwrap(); let d = Sound::default();
            let a = if drums { arrange::drums(&raw, &d, K) } else { arrange::piano(&raw, &d, 0) }.unwrap();
            for v in [1u8, 50, 100] {
                let mut e = a.events.clone(); let list = [(x.id.to_string(), v)].into();
                fx::apply(&mut e, &list, &fx::Ctx { drums, keys: *K, low: 36, high: 96, tempo: &raw.tempo, offset: a.offset, bar: raw.bar });
                assert!(e.windows(2).all(|w| w[0].start <= w[1].start), "{} order", x.id); assert!(e.iter().all(|n| n.start >= 0.0 && n.end >= n.start && n.end < 4000.0), "{} times", x.id);
                for n in &e { if drums { assert!(DRUM_SOUND.iter().zip(K).any(|(s, k)| *s == n.sound && *k == n.key), "{}", x.id); } else { assert!((36..=96).contains(&n.sound) && arrange::piano_key(n.sound) == (n.key, n.shift), "{} key", x.id); } }
                check(&arrange::plan(&e, drums, 1.0, 1, 0.04), x.id); if v > 1 && e != a.events { changed += 1; }
                if v > 1 { assert!(!e.is_empty(), "{} removed everything", x.id); }
            }
        }
        if changed == 0 { idle.push(x.id); }
    }
    assert!(idle.is_empty(), "do nothing: {idle:?}");
}
#[test] fn every_tool() {
    let _g = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let (home, mut c) = fresh("tools"); let id = by(&c, "Maple"); let ids3: Vec<String> = c.files.iter().take(3).map(|f| f.id.clone()).collect();
    for t in more::TOOLS.iter() {
        assert_eq!(more::TOOLS.iter().filter(|x| x.name == t.name).count(), 1, "{}", t.name); assert!(more::TOOL_GROUPS.contains(&t.group));
        let e = c.find(&id).cloned().unwrap_or_else(|| c.files[0].clone()); c.select(e); if c.library.lists.is_empty() { let l = c.new_list("L"); c.add_to_list(l, &ids3, None); } c.view = View::List(0); c.next = ids3.clone();
        let old = (c.toast.take().map(|t| t.text), c.version, c.next.clone()); (t.run)(&mut c, &ids3); c.stop(); let _ = old; c.tick();
    }
    assert!(stuck().is_empty()); assert!(c.files.len() >= 14); c.save(); let again = Core::new(home); assert_eq!(again.files.len(), c.files.len());
    // Some by hand
    let (_, mut c) = fresh("tools2"); let run = |c: &mut Core, n: &str, i: &[String]| (more::TOOLS.iter().find(|t| t.name == n).unwrap().run)(c, i); let id = by(&c, "Maple"); let e = c.find(&id).unwrap().clone(); c.select(e);
    run(&mut c, "Fit into two minutes", &[]); assert!((c.length - 120.0).abs() < 4.0, "{}", c.length); run(&mut c, "Copy the settings", &[]); let o = by(&c, "Canon"); let e = c.find(&o).unwrap().clone(); c.select(e); run(&mut c, "Paste the settings", &[]); assert_eq!(c.now_prefs().speed, c.prefs(&id).speed);
    run(&mut c, "Loop the hardest part", &[]); let p = c.part().unwrap(); assert!((p.1 - p.0 - 8.0).abs() < 0.1); run(&mut c, "Loop half as long", &[]); let q = c.part().unwrap(); assert!((q.1 - q.0 - 4.0).abs() < 0.1); run(&mut c, "Next piece", &[]); assert!((c.part().unwrap().0 - q.1).abs() < 0.1);
    run(&mut c, "Fewest black keys", &[]); assert!(c.events.iter().filter(|e| e.shift).count() * 5 < c.events.len()); run(&mut c, "Which key?", &[]); assert!(c.toast.as_ref().unwrap().text.contains("major"), "{}", c.toast.as_ref().unwrap().text);
    run(&mut c, "Save the library as a table", &[]); assert!(matches!(&c.out, Some(more::Out::Save(_, "csv", d)) if d.len() > 300)); assert_eq!(more::tidy("37848 Jojo-Sono-Chi.mid (WIP)"), "Jojo-Sono-Chi"); assert_eq!(more::tidy("99 Luftballons"), "99 Luftballons");
    run(&mut c, "Short songs", &[]); assert!(matches!(c.view, View::List(_))); assert!(fx::chord(&[60, 64, 67]).as_deref() == Some("C") && fx::chord(&[57, 60, 64]).as_deref() == Some("Am") && fx::chord(&[64, 67, 72]).as_deref() == Some("C/E"));
}
#[test] fn every_option_and_edit() {
    let _g = ONE.lock().unwrap_or_else(|e| e.into_inner()); let ui = include_str!("ui.rs"); let core = include_str!("core.rs");
    for o in more::OPTS.iter() { assert_eq!(more::OPTS.iter().filter(|x| x.id == o.id).count(), 1); assert!(more::OPT_GROUPS.contains(&o.group)); let q = format!("\"{}\")", o.id); if !(ui.contains(&q) || core.contains(&q)) { println!("UNUSED {}", o.id); } }
    let (_, mut c) = fresh("opts"); let id = by(&c, "Maple"); let e = c.find(&id).unwrap().clone(); c.select(e.clone()); let full = c.actions.len();
    c.change(|s| s.set("maxkeys", 2.0)); assert!(c.actions.len() < full); let b = c.bars.clone(); assert!(b.iter().all(|x| b.iter().filter(|y| (y.0 - x.0).abs() < 0.004).count() <= 2));
    c.change(|s| { s.set("maxkeys", 0.0); s.set("maxnps", 5.0) }); let b = c.bars.clone(); assert!((0..60).all(|t| b.iter().filter(|x| x.0 >= t as f64 && x.0 < t as f64 + 1.0).count() <= 6)); c.change(|s| s.set("maxnps", 0.0)); assert_eq!(c.actions.len(), full); assert!(c.settings.opts.is_empty());
    c.settings.set("newspeed", 80.0); let o = by(&c, "Canon"); let f = c.find(&o).unwrap().clone(); c.select(f); assert_eq!(c.now_prefs().speed, 80); c.settings.set("resume", 1.0); c.seek(20.0); c.select(e.clone()); assert_eq!(c.position, 0.0); let f = c.find(&o).unwrap().clone(); c.select(f); assert!((c.position - 20.0).abs() < 0.1); c.settings.opts.clear();
    c.settings.set("lives", 2.0); c.settings.set("leadin", 1.0); c.practise(false); let p = c.practice.as_mut().unwrap(); assert!(p.at == -1.0 && p.lives == 2); for _ in 0..3000 { p.advance(0.01); if p.done { break; } } assert!(p.dead); c.stop();
    // loops: two rounds, then on with the song
    c.settings.set("loops", 2.0); c.library.songs.get_mut(&o).unwrap().part = Some((1.0, 1.6)); c.seek(0.0); c.start(); let end = std::time::Instant::now() + Duration::from_millis(4500); while std::time::Instant::now() < end { c.tick(); wait(4); } assert!(c.part().is_none() && c.now() > 1.8, "{}", c.now()); c.stop();
    for i in 0..more::EDITS.len() { c.select(e.clone()); c.edit(); let d = c.editor.as_mut().unwrap(); for k in 0..40 { d.picked[k] = true; } let (n, first) = (d.notes.len(), d.notes.clone()); let mut clip = first[..5].to_vec(); more::edit(d, i, &mut clip, 10.0, *K); assert_eq!(d.notes.len(), d.picked.len(), "{}", more::EDITS[i].name); assert!(d.notes.iter().all(|x| x.start >= -0.001 && (36..=96).contains(&x.sound)), "{}", more::EDITS[i].name);
        match more::EDITS[i].name { "Up one key" => assert_eq!(d.notes[0].sound, first[0].sound + 1), "Double" => assert_eq!(d.notes.len(), n + 40), "Paste at the line" => assert_eq!(d.notes.len(), n + 5), _ => {} } if d.notes != first { d.back(false); assert_eq!(d.notes, first, "{}", more::EDITS[i].name); } c.editor = None; }
    assert!(stuck().is_empty()); println!("{} features", fx::ALL.len() + more::TOOLS.len() + more::OPTS.len() + more::EDITS.len());
}
#[test] fn first_start_after_the_installer() {
    let _g = ONE.lock().unwrap_or_else(|e| e.into_inner()); let home = std::env::temp_dir().join("mp-first"); let _ = std::fs::remove_dir_all(&home); std::fs::create_dir_all(home.join("songs")).unwrap();
    let c = Core::new(home.clone()); assert_eq!(c.files.len(), 15); assert!(c.song.is_some() && !c.is_drums()); drop(c);
    std::fs::remove_dir_all(home.join("songs")).unwrap(); std::fs::create_dir_all(home.join("songs")).unwrap(); assert_eq!(Core::new(home).files.len(), 0); // emptied on purpose later: stays empty
}
