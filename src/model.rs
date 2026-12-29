//! What every file format is turned into before it is arranged for an instrument.

pub const KICK: u8 = 0;
pub const SNARE: u8 = 1;
pub const HIHAT: u8 = 2;
pub const CRASH: u8 = 3;
pub const RIDE: u8 = 4;
pub const TOM1: u8 = 5;
pub const TOM2: u8 = 6;
pub const FLOOR: u8 = 7;
pub const DRUM_NAMES: [&str; 8] =
    ["Kick", "Snare", "Hi-hat", "Crash", "Ride", "High tom", "Middle tom", "Floor tom"];
/// General MIDI sound of each drum, used for listening on the PC
pub const DRUM_SOUND: [u8; 8] = [36, 38, 42, 49, 51, 48, 45, 41];

#[derive(Clone, Debug)]
pub struct RawNote {
    pub start: f64,
    pub end: f64,
    pub channel: u8,
    pub pitch: u8,
    pub vel: u8,
    pub beat: f64,
    pub track: usize,
}

/// A key press from a macro
#[derive(Clone, Debug)]
pub struct KeyPress {
    pub start: f64,
    pub end: f64,
    pub key: u8,
    pub shift: bool,
}

/// (beat, seconds at that beat, seconds per beat)
#[derive(Clone, Debug)]
pub struct TempoMap(pub Vec<(f64, f64, f64)>);

impl TempoMap {
    pub fn new(mut changes: Vec<(f64, f64)>) -> Self {
        changes.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut map = vec![(0.0, 0.0, 0.5)];
        for (beat, spb) in changes {
            if spb > 0.0 && spb.is_finite() {
                let (b, s, l) = *map.last().unwrap();
                map.push((beat, s + (beat - b) * l, spb));
            }
        }
        TempoMap(map)
    }
    pub fn at(&self, beat: f64) -> f64 {
        let i = self.0.partition_point(|m| m.0 <= beat).max(1) - 1;
        let (b, s, l) = self.0[i];
        s + (beat - b) * l
    }
    /// The other way round: which beat is at this second?
    pub fn beat(&self, seconds: f64) -> f64 {
        let i = self.0.partition_point(|m| m.1 <= seconds).max(1) - 1;
        let (b, s, l) = self.0[i];
        b + (seconds - s) / l
    }
}

#[derive(Clone, Debug)]
pub struct Raw {
    pub kind: &'static str,
    pub notes: Vec<RawNote>,
    /// Drum hits the file states directly: (seconds, drum, loudness)
    pub hits: Vec<(f64, u8, u8)>,
    pub keys: Vec<KeyPress>,
    pub tracks: Vec<String>,
    /// Words to sing: (seconds, text)
    pub words: Vec<(f64, String)>,
    /// General MIDI instrument of (track, channel)
    pub programs: std::collections::HashMap<(usize, u8), u8>,
    pub tempo: TempoMap,
    pub bar: f64,
    pub beats: u32,
}

impl Raw {
    pub fn new(kind: &'static str) -> Self {
        Raw { kind, notes: vec![], hits: vec![], keys: vec![], tracks: vec![], words: vec![], programs: Default::default(),
              tempo: TempoMap::new(vec![]), bar: 4.0, beats: 4 }
    }
    pub fn sort(&mut self) {
        self.notes.sort_by(|a, b| a.start.total_cmp(&b.start)
            .then(a.channel.cmp(&b.channel)).then(a.pitch.cmp(&b.pitch)));
        self.hits.sort_by(|a, b| a.0.total_cmp(&b.0));
        self.keys.sort_by(|a, b| a.start.total_cmp(&b.start));
    }
    pub fn has_pitched(&self) -> bool { self.notes.iter().any(|n| n.channel != 9) }
    pub fn has_drums(&self) -> bool {
        !self.hits.is_empty() || self.notes.iter().any(|n| n.channel == 9)
    }
}
