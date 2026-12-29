//! Humanoid mode: plays like a person instead of a machine.
use crate::arrange::{piano_key, Event, HIGH, LOW};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Human { pub on: bool, pub timing: u32, pub drift: u32, pub roll: u32, pub touch: u32, pub mistakes: u32 } // each 0 to 100
impl Default for Human { fn default() -> Self { Human { on: false, timing: 35, drift: 35, roll: 40, touch: 50, mistakes: 0 } } }
pub const PLAYERS: [(&str, [u32; 5]); 4] = [("Pro", [18, 15, 25, 35, 0]), ("Live", [35, 35, 40, 50, 4]), ("Relaxed", [60, 70, 65, 70, 10]), ("Beginner", [90, 95, 80, 90, 45])];

pub struct Dice(pub u64);
impl Dice {
    pub fn flat(&mut self) -> f64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 >> 11) as f64 / (1u64 << 53) as f64 }
    /// Mostly small values, rarely big ones, never beyond 2.5
    fn bell(&mut self) -> f64 { ((0..6).map(|_| self.flat()).sum::<f64>() - 3.0) * 1.41 }
}

pub fn play(events: &[Event], h: &Human, drums: bool, seed: u64) -> Vec<Event> {
    if !h.on { return events.to_vec(); }
    let mut d = Dice(seed | 1);
    let part = |x: u32| x.min(100) as f64 / 100.0;
    let (timing, drift, roll, touch, slips) = (part(h.timing) * 0.022, part(h.drift) * 0.07, part(h.roll) * 0.035, part(h.touch), part(h.mistakes) * 0.09);
    // The tempo breathes: slow waves that always come back
    let waves: Vec<(f64, f64, f64)> = (0..3).map(|i| (0.5 + i as f64 * 0.33 + d.flat() * 0.2, d.flat() * 6.28, 1.0 / (i + 1) as f64)).collect();
    let breath = |t: f64| drift * waves.iter().map(|w| (t * w.0 + w.1).sin() * w.2).sum::<f64>() / 1.8;
    let mut out = vec![];
    let mut i = 0;
    while i < events.len() {
        let n = events[i..].iter().take_while(|e| e.start - events[i].start < 0.012).count();
        let shift = breath(events[i].start) + d.bell() * timing;
        for (k, e) in events[i..i + n].iter().enumerate() {
            let mut e = e.clone();
            let long = e.end - e.start;
            let spread = if n > 2 && !drums { roll * k as f64 / (n - 1) as f64 } else { 0.0 };
            e.start = (e.start + shift + spread + d.bell() * timing * 0.35).max(0.0);
            e.end = e.start + long * (1.0 - touch * (0.05 + 0.3 * d.flat()));
            if d.flat() < slips {
                match (d.flat() * 4.0) as u32 {
                    0 => continue, // missed it
                    1 => e.start += 0.05 + d.flat() * 0.06, // too late
                    2 if !drums => { // next key
                        let p = (e.sound as i32 + if d.flat() < 0.5 { -1 } else { 1 }).clamp(LOW as i32, HIGH as i32) as u8;
                        (e.key, e.shift) = piano_key(p);
                        e.sound = p;
                    }
                    _ => { let mut again = e.clone(); again.start += 0.11; again.end = again.end.max(again.start + 0.05); out.push(again); } // hit twice
                }
                e.end = e.end.max(e.start);
            }
            out.push(e);
        }
        i += n;
    }
    out.sort_by(|a, b| a.start.total_cmp(&b.start));
    out
}
