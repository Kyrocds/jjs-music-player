//! Finds out what a file is, mostly by looking inside, and hands it to the right reader.
use crate::{macros, midi, model::Raw, scores};
use std::{io::Read, path::Path};

pub const EXTENSIONS: &[&str] = &["mid", "midi", "kar", "smf", "rmi", "sty", "mus", "musicxml", "mxl", "xml", "abc", "chart", "osu",
    "sng", "txt", "ahk", "lua", "rec", "json", "csv"];
const MAX: u64 = 64 * 1024 * 1024;
/// Clone Hero packs hold the sound recording too, so they are much bigger
const MAX_SNG: u64 = 400 * 1024 * 1024;

pub fn supported(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| EXTENSIONS.contains(&e.to_lowercase().as_str()))
}

pub fn load(path: &Path) -> Result<Raw, String> {
    let size = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    if size > MAX && !(size < MAX_SNG && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("sng"))) { return Err("this file is too big to be a song".into()); }
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    parse(&data, &ext)
}

pub fn parse(data: &[u8], ext: &str) -> Result<Raw, String> {
    let mut raw = read(data, ext)?;
    // Damaged files can hold absurd times; nothing longer than six hours is a song
    let fine = |t: f64| t.is_finite() && (-60.0..21_600.0).contains(&t);
    raw.notes.retain(|n| fine(n.start) && fine(n.end) && n.beat.is_finite() && n.pitch < 128);
    raw.hits.retain(|h| fine(h.0));
    // Some files never end their last notes, which would leave minutes of silence
    let last = raw.notes.iter().map(|n| n.start).fold(0.0, f64::max);
    for n in &mut raw.notes { n.end = n.end.min(last + 5.0).max(n.start); }
    raw.keys.retain(|k| fine(k.start) && fine(k.end));
    if raw.notes.is_empty() && raw.hits.is_empty() && raw.keys.is_empty() { return Err("there are no notes in this file".into()); }
    Ok(raw)
}

fn decode(data: &[u8]) -> String {
    match data {
        [0xff, 0xfe, r @ ..] => String::from_utf16_lossy(&r.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()),
        [0xfe, 0xff, r @ ..] => String::from_utf16_lossy(&r.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>()),
        [0xef, 0xbb, 0xbf, r @ ..] => String::from_utf8_lossy(r).into_owned(),
        d => String::from_utf8(d.to_vec()).unwrap_or_else(|_| d.iter().map(|b| *b as char).collect()),
    }
}

fn read(data: &[u8], ext: &str) -> Result<Raw, String> {
    if data.is_empty() { return Err("the file is empty, download it again".into()); }
    let head = &data[..data.len().min(4096)];
    if let Some(at) = head.windows(4).position(|w| w == b"MThd") { return midi::read(data, at); }
    if data.starts_with(b"MUS\x1a") { return midi::read_mus(data); }
    if data.starts_with(b"SNGPKG") { let s = crate::sng::open(data)?; return read(&s.notes, s.ext); }
    if data.starts_with(b"PK") { return zipped_score(data); }
    if data.starts_with(b"ID3") || (data[0] == 0xff && data.get(1).is_some_and(|b| b & 0xe0 == 0xe0 && *b != 0xfe)) || data.starts_with(b"OggS") || data.starts_with(b"fLaC") {
        return Err("this is a sound recording, not a song file with notes".into());
    }
    if ext == "rec" { return macros::tinytask(data); }
    let text = decode(data);
    let start = text.trim_start();
    let low = start.get(..start.char_indices().nth(300).map_or(start.len(), |c| c.0)).unwrap_or("").to_lowercase();
    if start.starts_with('<') {
        if low.contains("<html") || low.contains("<!doctype html") {
            return Err("this is a web page, not a song. Use the site's own Download button".into());
        }
        let options = roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
        let doc = roxmltree::Document::parse_with_options(start, options).map_err(|e| format!("this XML file is damaged ({e})"))?;
        return if doc.root_element().tag_name().name().starts_with("score") { scores::musicxml(&doc) } else { Ok(macros::razer(&doc)) };
    }
    if low.starts_with("osu file format") { return scores::osu(&text); }
    if start.starts_with("[Song]") { return scores::chart(&text); }
    if ext != "ahk" && (start.starts_with('{') || (start.starts_with('[') && ext == "json")) { return macros::json(start); }
    if ext == "lua" || text.contains("PressKey(") || text.contains("PressAndReleaseKey(") { return Ok(macros::logitech(&text)); }
    let send = text.lines().any(|l| { let l = l.trim().to_lowercase(); l.starts_with("send") || l.contains("::send") });
    if ext == "ahk" || (send && low.contains("sleep")) { return Ok(macros::autohotkey(&text)); }
    if ext == "abc" || (text.lines().any(|l| l.starts_with("X:")) && text.lines().any(|l| l.starts_with("K:"))) { return scores::abc(&text); }
    if ext == "csv" { return macros::csv(&text); }
    if ext == "txt" { return scores::piano_sheet(&text); }
    Err("I don't know this kind of file".into())
}

fn zipped_score(data: &[u8]) -> Result<Raw, String> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(data)).map_err(|_| "this compressed file is damaged")?;
    let name = zip.file_names().filter(|n| !n.starts_with("META-INF"))
        .find(|n| n.ends_with(".xml") || n.ends_with(".musicxml")).map(|n| n.to_string()).ok_or("there is no score in this file")?;
    let mut inner = vec![];
    zip.by_name(&name).map_err(|e| e.to_string())?.take(MAX).read_to_end(&mut inner).map_err(|e| e.to_string())?;
    if inner.starts_with(b"PK") { return Err("there is no score in this file".into()); }
    read(&inner, "xml")
}

/// Songs inside a .zip: (file name, contents)
pub fn unzip(path: &Path) -> Result<Vec<(String, Vec<u8>)>, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|_| "this zip file is damaged")?;
    let mut out = vec![];
    let mut total = 0u64;
    for i in 0..zip.len().min(20_000) {
        let Ok(f) = zip.by_index(i) else { continue };
        // Only the plain file name is used, so nothing can land outside the songs folder
        let Some(inside) = f.enclosed_name() else { continue };
        let Some(mut name) = inside.file_name().map(|n| n.to_string_lossy().into_owned()) else { continue };
        // Clone Hero songs are all called "notes": the folder or the zip has the real name
        if name.to_lowercase().starts_with("notes.") {
            let folder = inside.parent().and_then(|p| p.file_name()).or(path.file_stem()).map(|n| n.to_string_lossy().into_owned());
            if let Some(folder) = folder { name = format!("{folder}.{}", &name[6..]); }
        }
        if f.is_dir() || name.starts_with('.') || !supported(Path::new(&name)) { continue; }
        let mut data = vec![];
        if f.take(MAX).read_to_end(&mut data).is_err() { continue; }
        total += data.len() as u64;
        if total > 512 * 1024 * 1024 { break; }
        out.push((name, data));
    }
    Ok(out)
}

/// Packs files into a zip: (name inside, path)
pub fn pack(files: &[(String, std::path::PathBuf)], to: &Path) -> Result<(), String> {
    use std::io::Write;
    let e = |e: String| e;
    let mut z = zip::ZipWriter::new(std::fs::File::create(to).map_err(|x| e(x.to_string()))?);
    let o = zip::write::SimpleFileOptions::default();
    for (name, path) in files {
        let Ok(data) = std::fs::read(path) else { continue };
        z.start_file(name.as_str(), o).map_err(|x| e(x.to_string()))?;
        z.write_all(&data).map_err(|x| e(x.to_string()))?;
    }
    z.finish().map_err(|x| e(x.to_string()))?;
    Ok(())
}
/// Brings back songs from a backup, without replacing anything that is there
pub fn restore(from: &Path, root: &Path) -> Result<(usize, Option<Vec<u8>>), String> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(from).map_err(|e| e.to_string())?).map_err(|_| "this zip file is damaged")?;
    let (mut n, mut library, mut ours) = (0, None, false);
    for i in 0..zip.len().min(60_000) {
        let Ok(f) = zip.by_index(i) else { continue };
        let Some(inside) = f.enclosed_name() else { continue };
        if f.is_dir() { continue; }
        let mut data = vec![];
        if inside == Path::new("library.json") { f.take(MAX).read_to_end(&mut data).map_err(|e| e.to_string())?; library = Some(data); ours = true; continue; }
        if !inside.starts_with("songs") || !supported(&inside) { continue; }
        ours = true;
        let to = root.join(&inside);
        if to.exists() { continue; }
        if f.take(MAX).read_to_end(&mut data).is_err() { continue; }
        if let Some(d) = to.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; }
        std::fs::write(&to, data).map_err(|e| e.to_string())?;
        n += 1;
    }
    if ours { Ok((n, library)) } else { Err("this isn't a Music Player backup".into()) }
}
