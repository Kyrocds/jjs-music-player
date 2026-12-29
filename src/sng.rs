//! Clone Hero .sng packs: one file with the chart, the recording and the song's name.

pub struct Song { pub notes: Vec<u8>, pub ext: &'static str, pub title: String }

pub fn open(data: &[u8]) -> Result<Song, String> {
    let bad = || "this .sng file is damaged".to_string();
    let get = |at: usize, n: usize| data.get(at..at.checked_add(n)?);
    let u64_at = |at: usize| get(at, 8).map(|b| u64::from_le_bytes(b.try_into().unwrap()) as usize);
    let u32_at = |at: usize| get(at, 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize);
    let mask = get(10, 16).ok_or_else(bad)?;
    let read = || -> Option<Song> {
        let (mut title, mut artist) = (String::new(), String::new());
        let count = u64_at(34)?;
        let mut at = 42;
        for _ in 0..count.min(10_000) {
            let k = u32_at(at)?; let key = get(at + 4, k)?; at += 4 + k;
            let v = u32_at(at)?; let value = String::from_utf8_lossy(get(at + 4, v)?).trim().to_string(); at += 4 + v;
            match key { b"name" => title = value, b"artist" => artist = value, _ => {} }
        }
        let files = u64_at(at + 8)?;
        at += 16;
        let mut found: Option<(usize, usize, &'static str)> = None;
        for _ in 0..files.min(10_000) {
            let n = *data.get(at)? as usize;
            let name = String::from_utf8_lossy(get(at + 1, n)?).to_lowercase();
            let (size, start) = (u64_at(at + 1 + n)?, u64_at(at + 9 + n)?);
            at += 17 + n;
            if name == "notes.chart" { found = Some((start, size, "chart")); }
            if name == "notes.mid" && found.is_none() { found = Some((start, size, "mid")); }
        }
        let (start, size, ext) = found?;
        let notes = get(start, size)?.iter().enumerate().map(|(i, b)| b ^ mask[i % 16] ^ i as u8).collect();
        let title = if artist.is_empty() || title.is_empty() { title } else { format!("{artist} - {title}") };
        Some(Song { notes, ext, title })
    };
    read().ok_or_else(bad)
}
