//! Practice: the notes fall, you play them, and get points.
use std::time::Instant;

pub struct Target { pub t: f64, pub key: u8, pub shift: bool, pub sound: u8, pub state: u8 } // 0 open, 1 hit, 2 missed
pub struct Practice {
    pub targets: Vec<Target>, pub length: f64, pub wait: bool, pub running: bool, pub at: f64, last: Instant,
    pub perfect: u32, pub good: u32, pub missed: u32, pub wrong: u32, pub combo: u32, pub best_combo: u32, pub points: u64, pub word: (&'static str, Instant), pub done: bool,
    pub window: f64, pub lives: u32, pub kind: bool, pub dead: bool,
}

impl Practice {
    pub fn new(notes: impl Iterator<Item = (f64, u8, bool, u8)>, length: f64, wait: bool) -> Self {
        let mut targets: Vec<Target> = notes.map(|(t, key, shift, sound)| Target { t, key, shift, sound, state: 0 }).collect();
        targets.sort_by(|a, b| a.t.total_cmp(&b.t));
        Practice { targets, length, wait, running: true, at: -2.5, last: Instant::now(), perfect: 0, good: 0, missed: 0, wrong: 0, combo: 0, best_combo: 0, points: 0, word: ("", Instant::now()), done: false, window: 0.15, lives: 0, kind: false, dead: false }
    }
    pub fn tick(&mut self) { let dt = self.last.elapsed().as_secs_f64().min(0.1); self.last = Instant::now(); if self.running && !self.done { self.advance(dt); } }
    pub fn advance(&mut self, dt: f64) {
        let mut to = self.at + dt;
        if self.wait { if let Some(t) = self.targets.iter().find(|t| t.state == 0) { to = to.min(t.t.max(self.at)); } } // hold on until it's played
        self.at = to;
        if !self.wait { for t in self.targets.iter_mut().filter(|t| t.state == 0 && t.t < to - self.window) { t.state = 2; self.missed += 1; self.combo = 0; self.word = ("Missed", Instant::now()); } }
        if self.lives > 0 && self.missed + if self.kind { 0 } else { self.wrong } >= self.lives { self.dead = true; self.done = true; }
        if to > self.length + 0.6 && self.targets.iter().all(|t| t.state != 0) { self.done = true; }
    }
    /// Returns true if the key was right
    pub fn press(&mut self, key: u8, shift: bool) -> bool {
        let (at, window) = (self.at, self.window);
        let hit = self.targets.iter_mut().filter(|t| t.state == 0 && t.key == key && t.shift == shift && (t.t - at).abs() <= window).min_by(|a, b| (a.t - at).abs().total_cmp(&(b.t - at).abs()));
        let Some(t) = hit else { self.wrong += 1; if !self.kind { self.combo = 0; } self.word = ("Wrong key", Instant::now()); return false };
        t.state = 1;
        let exact = (t.t - at).abs() < window * 0.37;
        if exact { self.perfect += 1 } else { self.good += 1 }
        self.combo += 1;
        self.best_combo = self.best_combo.max(self.combo);
        self.points += if exact { 100 } else { 60 } * (1 + self.combo as u64 / 10).min(4);
        self.word = (if exact { "Perfect" } else { "Good" }, Instant::now());
        true
    }
    pub fn accuracy(&self) -> f64 { let all = self.perfect + self.good + self.missed + self.wrong; if all == 0 { 0.0 } else { (self.perfect as f64 + self.good as f64 * 0.7) / all as f64 * 100.0 } }
}
