//! Plays one song on its own thread, so drawing never disturbs the timing.
use crate::{arrange::Action, output::{front, title, Front, Output}};
use std::{sync::{atomic::{AtomicBool, Ordering::*}, Arc, Mutex}, thread::JoinHandle, time::{Duration, Instant}};

pub struct Live {
    pub base: Instant,
    pub waiting: bool,
    pub target: Option<String>, // the window that gets the notes
    pub error: Option<String>,
    pub finished: bool,
    pub laps: u32, // how often a loop has started again
    pub held: Vec<(u8, u8)>, // key, sound
    pub hits: Vec<(u8, Instant)>,
}

/// The notes to play. A loop looks here again on every round, so it can change meanwhile.
pub type Source = Arc<Mutex<Arc<Vec<Action>>>>;

pub struct Player { thread: Option<JoinHandle<()>>, stop: Arc<AtomicBool>, pub live: Arc<Mutex<Live>> }

fn before(now: Instant, seconds: f64) -> Instant { if seconds < 0.0 { now + Duration::from_secs_f64(-seconds) } else { now.checked_sub(Duration::from_secs_f64(seconds)).unwrap_or(now) } }
/// Seconds since a moment, negative if it is still to come
pub fn since(t: Instant) -> f64 { let n = Instant::now(); if n >= t { (n - t).as_secs_f64() } else { -(t - n).as_secs_f64() } }

impl Player {
    pub fn new() -> Self {
        Player { thread: None, stop: Default::default(), live: Arc::new(Mutex::new(Live {
            base: Instant::now(), waiting: false, target: None, error: None, finished: false, laps: 0, held: vec![], hits: vec![] })) }
    }
    pub fn running(&self) -> bool { self.thread.as_ref().is_some_and(|t| !t.is_finished()) }
    pub fn position(&self) -> f64 { since(self.live.lock().unwrap().base) }
    pub fn stop(&mut self) {
        self.stop.store(true, Relaxed);
        if let Some(t) = self.thread.take() { let _ = t.join(); }
        let mut l = self.live.lock().unwrap();
        l.waiting = false;
        l.held.clear();
    }
    /// `lead`: seconds of silence first. `sync`: the exact moment at which the song begins.
    /// `cycle`: start again after this many seconds
    pub fn start(&mut self, source: Source, position: f64, output: Output, cycle: Option<f64>, lead: f64, sync: Option<Instant>) {
        self.stop();
        self.stop = Arc::new(AtomicBool::new(false));
        {
            let mut l = self.live.lock().unwrap();
            l.base = sync.unwrap_or_else(|| before(Instant::now(), position - lead));
            l.finished = false;
            l.laps = 0;
            l.target = None;
            l.error = None;
        }
        let (stop, live) = (self.stop.clone(), self.live.clone());
        self.thread = Some(std::thread::spawn(move || run(&source, position, &output, cycle, sync, &stop, &live)));
    }
}

fn run(source: &Source, position: f64, output: &Output, cycle: Option<f64>, sync: Option<Instant>, stop: &AtomicBool, live: &Mutex<Live>) {
    let let_go = || for (k, s) in std::mem::take(&mut live.lock().unwrap().held) { output.release(k, s) };
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Threading::*;
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
    }
    if let Err(e) = output.open() { live.lock().unwrap().error = Some(e); return; }
    let mut target: Option<isize> = None;
    let mut actions = source.lock().unwrap().clone();
    let mut i = actions.partition_point(|a| a.t < position - 0.001);
    while (i < actions.len() || cycle.is_some()) && !stop.load(Relaxed) {
        // Notes only ever go to one window: the first one in front after pressing Play.
        // While anything else is in front, the song waits, so nothing is typed elsewhere.
        if output.is_game() {
            let right = |f: Front, t: Option<isize>| matches!(f, Front::Window(w) if t.is_none_or(|t| t == w));
            if !right(front(), target) {
                let_go();
                let at = { let mut l = live.lock().unwrap(); l.waiting = true; since(l.base) };
                let (mut same, mut before_it) = (0, front());
                while same < 35 && !stop.load(Relaxed) { // it has to stay in front for a moment
                    let f = front();
                    same = if right(f, target) && f == before_it { same + 1 } else { 0 };
                    before_it = f;
                    live.lock().unwrap().base = before(Instant::now(), at);
                    std::thread::sleep(Duration::from_millis(15));
                }
                {
                    let mut l = live.lock().unwrap();
                    l.waiting = false;
                    if let Some(s) = sync { l.base = s; i = actions.partition_point(|a| a.t < since(s)); } // join where the others are
                }
                if stop.load(Relaxed) { break; }
            }
            if target.is_none() {
                if let Front::Window(w) = front() { target = Some(w); live.lock().unwrap().target = Some(title(w)); }
                continue;
            }
        }
        let wrap = cycle.filter(|c| i >= actions.len() || actions[i].t >= *c);
        let due = wrap.unwrap_or_else(|| actions[i].t);
        let left = due - since(live.lock().unwrap().base);
        if left > 0.0 {
            // sleep first, then wait exactly
            if left > 0.003 { std::thread::sleep(Duration::from_secs_f64((left - 0.002).min(0.02))) } else { std::hint::spin_loop() }
            continue;
        }
        if let Some(c) = wrap {
            let_go();
            let mut l = live.lock().unwrap();
            l.base += Duration::from_secs_f64(c);
            l.laps += 1;
            drop(l);
            actions = source.lock().unwrap().clone();
            i = 0;
            continue;
        }
        let a = &actions[i];
        let mut group = vec![];
        while i < actions.len() && actions[i].t == a.t && actions[i].kind == a.kind {
            let b = &actions[i];
            i += 1;
            if b.kind > 0 { group.push((b.key, b.sound, b.vel)); continue; }
            let held = { let mut l = live.lock().unwrap(); l.held.iter().position(|h| h.0 == b.key).map(|p| l.held.remove(p)) };
            if let Some((k, s)) = held { output.release(k, s); }
        }
        if !group.is_empty() {
            output.press(&group, a.kind == 2);
            let mut l = live.lock().unwrap();
            let now = Instant::now();
            for g in group { l.held.push((g.0, g.1)); if l.hits.len() < 500 { l.hits.push((g.1, now)); } }
        }
    }
    let_go();
    live.lock().unwrap().finished = !stop.load(Relaxed);
}
