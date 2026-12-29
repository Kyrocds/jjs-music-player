//! Everything you see.
use crate::{fx, more, arrange::{is_black, piano_key, Event as Note, HIGH, LOW}, core::*, human, input::NoteKey, library::clean_name, model::*, shape::{Sound, STYLES}};
use eframe::egui::{self, *};
use std::{path::PathBuf, sync::{mpsc, Arc, Mutex}, time::Instant};

/// Colors. The window is see-through, so most of them are light on top of whatever is behind.
pub struct Skin { panel: Color32, raised: Color32, hover: Color32, line: Color32, text: Color32, dim: Color32, alt: Color32, sunk: Color32, pop: Color32 }
const fn g(v: u8) -> Color32 { Color32::from_gray(v) }
const fn w(a: u8) -> Color32 { Color32::from_rgba_premultiplied(a, a, a, a) }
static GLASS: Skin = Skin { panel: w(13), raised: w(24), hover: w(42), line: w(20), text: g(245), dim: g(176), alt: w(12), sunk: Color32::from_black_alpha(80), pop: Color32::from_rgb(44, 45, 52) };
fn sk() -> &'static Skin { &GLASS }
const TINTS: [(&str, [u8; 3]); 5] = [("Smoke", [24, 25, 30]), ("Ocean", [14, 30, 48]), ("Forest", [16, 36, 32]), ("Plum", [38, 22, 44]), ("Coffee", [40, 30, 25])];
const WARN: Color32 = Color32::from_rgb(255, 170, 96);
const RED: Color32 = Color32::from_rgb(240, 84, 80);
const INK: Color32 = g(18);
const SOFT: Color32 = g(245);
const FAINT: Color32 = g(170);
/// name, accent
const THEMES: [Look; 6] = [("Orange", Color32::from_rgb(255, 173, 51)), ("Yellow", Color32::from_rgb(236, 217, 70)), ("Green", Color32::from_rgb(135, 205, 80)), ("Blue", Color32::from_rgb(108, 178, 238)), ("Pink", Color32::from_rgb(240, 130, 165)), ("White", g(238))];
type Look = (&'static str, Color32);
const LIST_COLORS: [Color32; 8] = [Color32::from_rgb(214, 80, 66), Color32::from_rgb(228, 146, 58), Color32::from_rgb(218, 198, 74), Color32::from_rgb(120, 178, 82), Color32::from_rgb(72, 168, 152), Color32::from_rgb(86, 144, 204), Color32::from_rgb(142, 114, 194), Color32::from_rgb(200, 106, 154)];
/// Drums from left to right on screen, as in the game. The kick is a bar across all lanes.
const LANES: [u8; 7] = [HIHAT, CRASH, SNARE, TOM1, TOM2, FLOOR, RIDE];
const DRUM_COLORS: [Color32; 8] = [Color32::from_rgb(222, 126, 58), Color32::from_rgb(206, 74, 70), Color32::from_rgb(218, 192, 82), Color32::from_rgb(116, 178, 92), Color32::from_rgb(96, 160, 200), Color32::from_rgb(148, 112, 188), Color32::from_rgb(98, 116, 192), Color32::from_rgb(76, 164, 150)];
const ORDER: [u8; 8] = [CRASH, RIDE, HIHAT, TOM1, TOM2, FLOOR, SNARE, KICK];
const PROGRAMS: [(&str, u8); 16] = [("Grand piano", 0), ("Bright piano", 1), ("Honky-tonk", 3), ("Electric piano", 4), ("Harpsichord", 6), ("Music box", 10), ("Vibraphone", 11), ("Marimba", 12), ("Organ", 19), ("Accordion", 21), ("Nylon guitar", 24), ("Steel guitar", 25), ("Strings", 48), ("Choir", 52), ("Trumpet", 56), ("Square lead", 80)];

#[derive(Clone, Copy)]
enum Icon { Play, Pause, Stop, Next, Previous, Gear, Speaker, Plus, Folder, Close, Search, Star(bool), Note, Lines, Clock, Bars, Bolt, Copies, Dot, Grid, Loop, Pencil, Waves, Export, Small, Big }

struct Spark { at: Pos2, speed: Vec2, born: Instant, life: f32, color: Color32 }
#[derive(Clone, Copy, PartialEq)]
enum Page { Songs, Beat, Loop, Edit, Stats, Settings, Smart, Effects, Tools }
enum AskFor { Smart(Vec<String>), NewList(Vec<String>), RenameList(usize), RenameSong(String), Game }
struct Ask { title: &'static str, text: String, what: AskFor, fresh: bool }
/// What the mouse is doing in the note editor
enum Hand { None, Move { from: Pos2, notes: Vec<Note>, moved: bool }, Stretch { from: Pos2, notes: Vec<Note> }, Box { from: Pos2, add: bool } }
#[derive(Clone, Copy)]
enum Pick { Songs, Restore }

pub struct App {
    core: Arc<Mutex<Core>>,
    search: String,
    page: Page,
    panel: bool, // sound settings
    all_cats: bool,
    find: String, // search on the effects, tools and options pages
    focus: bool,
    used: Vec<String>, // tools
    fx_drag: Option<(String, f32)>,
    chord: (String, Instant),
    rings: Vec<(Pos2, Color32, Instant)>,
    zoomed: f32,
    lists: bool, // collections and playlists
    tab: usize, // in the settings
    turned: Instant, // when the page or the list changed
    said: (String, bool), // last message, kept while it slides away
    only_stage: bool,
    sparks: Vec<Spark>,
    glow: Vec<(u8, Instant)>,
    overview: (u64, Vec<f32>),
    speed_drag: Option<f32>,
    seek_drag: Option<f64>,
    picked: mpsc::Receiver<(Pick, Vec<PathBuf>)>,
    pick: mpsc::Sender<(Pick, Vec<PathBuf>)>,
    scroll_to: Option<String>,
    seed: u32,
    on_top: Option<bool>,
    hears: bool,
    was_capturing: bool,
    chosen: Vec<String>, // marked songs
    anchor: Option<String>,
    drag: Option<Vec<String>>,
    ask: Option<Ask>,
    was_mini: bool,
    big: Vec2,
    paint: Option<bool>, // beat maker: switching boxes on or off while dragging
    hand: Hand,
    zoom: f64,
    left: f64, // first visible second in the note editor
    snap: usize,
    remote: Option<crate::remote::Remote>,
    qr: Option<(String, Vec<bool>, usize)>,
    taps: Vec<Instant>,
}

const fn w8(a: u8) -> Color32 { w(a) }
fn mix(a: Color32, b: Color32, t: f32) -> Color32 { a.lerp_to_gamma(b, t.clamp(0.0, 1.0)) }
fn fade(c: Color32, a: f32) -> Color32 { c.gamma_multiply(a.clamp(0.0, 1.0)) }
fn kind_color(k: u8) -> Color32 { [Color32::from_rgb(240, 110, 130), Color32::from_rgb(110, 175, 240), Color32::from_rgb(235, 180, 90), Color32::from_rgb(190, 150, 235), Color32::from_rgb(120, 205, 140), Color32::from_rgb(90, 200, 200)].get(k as usize).copied().unwrap_or(g(130)) }
fn smart_word(core: &Core, id: &str) -> &'static str { if core.smart.verdicts.contains_key(id) { crate::smart::OTHER } else { "" } }
fn clock(s: f64) -> String { if s < 0.0 { format!("-{:.0}", -s + 0.5) } else { format!("{}:{:02}", s as u64 / 60, s as u64 % 60) } }
fn font(size: f32) -> FontId { FontId::proportional(size) }
fn bold(size: f32) -> FontId { FontId::new(size, FontFamily::Name("bold".into())) }
fn edge(p: &Painter, r: Rect) { p.rect_stroke(r, 8.0, Stroke::new(1.0, sk().line), StrokeKind::Inside); }

/// Glides to a new value instead of jumping. The bigger the rate, the faster.
static ANIM: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(100);
fn flow(ctx: &Context, id: impl std::hash::Hash, to: f32, rate: f32) -> f32 {
    let id = Id::new(("flow", id));
    let now: f32 = ctx.data(|d| d.get_temp(id)).unwrap_or(to);
    let dt = ctx.input(|i| i.stable_dt).min(1.0 / 30.0);
    let speed = ANIM.load(std::sync::atomic::Ordering::Relaxed) as f32 / 100.0;
    let mut v = now + (to - now) * (1.0 - (-dt * rate * speed).exp());
    if (v - to).abs() < 0.003 { v = to; } else { ctx.request_repaint(); }
    ctx.data_mut(|d| d.insert_temp(id, v));
    v
}
fn on(b: bool) -> f32 { b as u8 as f32 }
fn on01(b: bool) -> f32 { on(b) }
/// 0 to 1, fast first and then gentle
fn ease(since: Instant, seconds: f32) -> f32 { let seconds = seconds * 100.0 / ANIM.load(std::sync::atomic::Ordering::Relaxed).max(1) as f32; 1.0 - (1.0 - (since.elapsed().as_secs_f32() / seconds).min(1.0)).powi(3) }

/// A button with an icon and maybe text. `fill` lights it up.
fn button_at(ui: &mut Ui, r: Rect, id: &str, icon: Option<Icon>, text: &str, fill: Option<Color32>, tip: &str) -> Response {
    let res = ui.interact(r, Id::new(id), Sense::click());
    res.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, if text.is_empty() { tip } else { text }));
    let c = ui.ctx().clone();
    let (over, down, lit) = (flow(&c, (id, 1), on(res.hovered()), 16.0), flow(&c, (id, 2), on(res.is_pointer_button_down_on()), 28.0), flow(&c, (id, 3), on(fill.is_some()), 14.0));
    let r = r.shrink(1.6 * down);
    let p = ui.painter();
    let glass = mix(sk().raised, sk().hover, over);
    let color = fill.unwrap_or(sk().hover);
    p.rect_filled(r, 9.0, mix(glass, mix(color, Color32::WHITE, 0.18 * over), lit));
    let ink = mix(sk().text, INK, if fill.is_some() { lit } else { 0.0 });
    let g = p.layout_no_wrap(text.into(), font(13.0), ink);
    let size = 7.0 + (r.height() - 30.0).clamp(0.0, 10.0) * 0.15;
    let wide = icon.map_or(0.0, |_| size * 2.0) + if text.is_empty() || icon.is_none() { 0.0 } else { 7.0 } + g.size().x;
    let mut x = r.center().x - wide / 2.0;
    if let Some(i) = icon { paint_icon(p, pos2(x + size, r.center().y), size, i, ink); x += size * 2.0 + 7.0; }
    p.galley(pos2(x, r.center().y - g.size().y / 2.0), g, ink);
    if !tip.is_empty() { res.clone().on_hover_text(tip); }
    res
}
/// Only an icon, with a round shine under the mouse
fn dot(ui: &mut Ui, at: Pos2, id: &str, icon: Icon, size: f32, color: Color32, tip: &str) -> Response {
    let r = Rect::from_center_size(at, Vec2::splat(size * 2.0 + 18.0));
    let res = ui.interact(r, Id::new(id), Sense::click());
    res.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, tip));
    let (over, down) = (flow(ui.ctx(), (id, 1), on(res.hovered()), 16.0), flow(ui.ctx(), (id, 2), on(res.is_pointer_button_down_on()), 28.0));
    let p = ui.painter();
    p.circle_filled(at, r.width() / 2.0 * (0.8 + 0.2 * over), fade(sk().hover, over));
    paint_icon(p, at, size * (1.0 - 0.12 * down), icon, color);
    if tip.is_empty() { res } else { res.on_hover_text(tip) }
}
fn button(ui: &mut Ui, r: Rect, id: &str, icon: Option<Icon>, text: &str, fill: Option<Color32>, tip: &str) -> bool { button_at(ui, r, id, icon, text, fill, tip).clicked() }

/// A switch. Returns clicked, and how wide it is.
fn toggle(ui: &mut Ui, pos: Pos2, id: &str, text: &str, yes: bool, color: Color32) -> (bool, f32) {
    let g = ui.painter().layout_no_wrap(text.into(), font(13.0), sk().text);
    let r = Rect::from_min_size(pos, vec2(41.0 + g.size().x, 24.0));
    let res = ui.interact(r, Id::new(id), Sense::click());
    res.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, yes, text));
    let (t, over) = (flow(ui.ctx(), (id, 1), on(yes), 18.0), flow(ui.ctx(), (id, 2), on(res.hovered()), 16.0));
    let b = Rect::from_min_size(pos + vec2(0.0, 3.0), vec2(32.0, 18.0));
    let p = ui.painter();
    p.rect_filled(b, 9.0, mix(mix(sk().raised, sk().hover, over), color, t));
    p.circle_filled(pos2(b.left() + 9.0 + 14.0 * t, b.center().y), 6.0 + 0.7 * over, mix(sk().dim, INK, t));
    p.galley(pos2(pos.x + 41.0, r.center().y - g.size().y / 2.0), g, sk().text);
    (res.clicked(), r.width())
}

/// A bar to drag. Returns the new value while dragging, and whether the drag just ended.
fn slider(ui: &mut Ui, r: Rect, id: &str, value: f32, low: f32, high: f32, color: Color32) -> (Option<f32>, bool) {
    let res = ui.interact(r, Id::new(id), Sense::click_and_drag()).on_hover_cursor(CursorIcon::ResizeHorizontal);
    res.widget_info(|| WidgetInfo::slider(true, value as f64, id));
    let over = flow(ui.ctx(), (id, 1), on(res.hovered() || res.dragged()), 16.0);
    let track = Rect::from_center_size(r.center(), vec2(r.width(), 5.0 + 2.0 * over));
    let part = flow(ui.ctx(), (id, 2), ((value - low) / (high - low)).clamp(0.0, 1.0), 26.0);
    let x = track.left() + track.width() * part;
    let p = ui.painter();
    p.rect_filled(track, 4.0, sk().raised);
    p.rect_filled(Rect::from_min_max(track.min, pos2(x.max(track.left() + 5.0), track.max.y)), 4.0, color);
    p.circle_filled(pos2(x.clamp(track.left() + 5.0, track.right() - 5.0), track.center().y), 6.0 + 1.5 * over, Color32::WHITE);
    let new = if res.dragged() || res.clicked() || res.is_pointer_button_down_on() {
        res.interact_pointer_pos().map(|m| low + (high - low) * ((m.x - track.left()) / track.width()).clamp(0.0, 1.0)) } else { None };
    (new, res.drag_stopped() || res.clicked())
}

/// Choices side by side. The light part glides to the chosen one.
fn segment(ui: &mut Ui, r: Rect, id: &str, names: &[&str], now: usize, theme: Look) -> Option<usize> {
    let mut out = None;
    let wide = r.width() / names.len() as f32;
    ui.painter().rect_filled(r, 9.0, sk().panel);
    if now < names.len() {
        let i = flow(ui.ctx(), (id, 0), now as f32, 18.0);
        ui.painter().rect_filled(Rect::from_min_size(r.min + vec2(wide * i, 0.0), vec2(wide, r.height())).shrink(2.0), 7.5, theme.1);
    }
    for (i, n) in names.iter().enumerate() {
        let b = Rect::from_min_size(r.min + vec2(wide * i as f32, 0.0), vec2(wide, r.height()));
        let res = ui.interact(b, Id::new((id, i)), Sense::click());
        res.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, *n));
        let (over, lit) = (flow(ui.ctx(), (id, i, 1), on(res.hovered() && i != now), 16.0), flow(ui.ctx(), (id, i, 2), on(i == now), 18.0));
        let p = ui.painter();
        p.rect_filled(b.shrink(2.0), 7.5, fade(sk().raised, over));
        let ink = mix(mix(sk().dim, sk().text, over), INK, lit);
        let g = cut(p, n, font(12.5), ink, wide - 6.0);
        p.galley(b.center() - g.size() / 2.0, g, ink);
        if res.clicked() && i != now { out = Some(i); }
    }
    out
}

fn cut(p: &Painter, text: &str, f: FontId, color: Color32, width: f32) -> Arc<Galley> {
    let mut job = text::LayoutJob::simple_singleline(text.into(), f, color);
    job.wrap = text::TextWrapping::truncate_at_width(width);
    p.layout_job(job)
}
/// Text that starts at x and sits in the middle of a row
fn say(p: &Painter, x: f32, r: Rect, text: &str, f: FontId, color: Color32, width: f32) -> f32 {
    let g = cut(p, text, f, color, width.max(8.0));
    let w = g.size().x;
    p.galley(pos2(x, r.center().y - g.size().y / 2.0), g, color);
    x + w
}

pub fn icon() -> IconData {
    // Three rounded bars, like notes on the stage
    let mut rgba = vec![0u8; 64 * 64 * 4];
    for (i, p) in rgba.chunks_exact_mut(4).enumerate() {
        let (x, y) = ((i % 64) as i32, (i / 64) as i32);
        let corner = |x0: i32, y0: i32, x1: i32, y1: i32, r: i32| {
            let (dx, dy) = ((x0 + r - x).max(x - (x1 - r)).max(0), (y0 + r - y).max(y - (y1 - r)).max(0));
            dx * dx + dy * dy <= r * r };
        let c = if corner(14, 14, 24, 40, 4) { [255, 94, 98] } else if corner(27, 26, 37, 52, 4) { [255, 176, 92] }
            else if corner(40, 10, 50, 32, 4) { [70, 222, 205] } else { [23, 25, 35] };
        if corner(1, 1, 62, 62, 14) { p.copy_from_slice(&[c[0], c[1], c[2], 255]); }
    }
    IconData { rgba, width: 64, height: 64 }
}

/// A rectangle whose color runs from top to bottom
fn gradient(p: &Painter, r: Rect, a: Color32, b: Color32, _: bool) {
    let mut m = Mesh::default();
    for (q, c) in [(r.left_top(), a), (r.right_top(), a), (r.right_bottom(), b), (r.left_bottom(), b)] { m.colored_vertex(q, c); }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(Shape::mesh(m));
}
fn paint_icon(p: &Painter, c: Pos2, s: f32, icon: Icon, color: Color32) {
    let tri = |pts: [(f32, f32); 3]| { p.add(Shape::convex_polygon(pts.iter().map(|(x, y)| c + vec2(*x, *y) * s).collect(), color, Stroke::new(s * 0.16, color))); };
    let bar = |x: f32, y: f32, w: f32, h: f32, r: f32| { p.rect_filled(Rect::from_center_size(c + vec2(x, y) * s, vec2(w, h) * s), r * s, color); };
    let line = Stroke::new((s * 0.2).max(1.5), color);
    match icon {
        Icon::Star(full) => {
            let pts: Vec<Pos2> = (0..10).map(|i| { let (a, r) = (i as f32 * 0.628_318_5 - 1.570_796_4, if i % 2 == 0 { 1.0 } else { 0.45 }); c + vec2(a.cos(), a.sin()) * r * s }).collect();
            if full {
                let mut m = Mesh::default();
                m.colored_vertex(c, color);
                for q in &pts { m.colored_vertex(*q, color); }
                for i in 0..10u32 { m.add_triangle(0, i + 1, (i + 1) % 10 + 1); }
                p.add(Shape::mesh(m));
            }
            p.add(Shape::closed_line(pts, Stroke::new(1.4_f32, color)));
        }
        Icon::Note => { p.circle_filled(c + vec2(-0.3, 0.55) * s, 0.36 * s, color); p.line_segment([c + vec2(0.0, 0.55) * s, c + vec2(0.0, -0.8) * s], line); p.line_segment([c + vec2(0.0, -0.8) * s, c + vec2(0.6, -0.45) * s], line); }
        Icon::Lines => for y in [-0.6, 0.0, 0.6] { p.line_segment([c + vec2(-0.7, y) * s, c + vec2(0.7, y) * s], line); },
        Icon::Clock => { p.circle_stroke(c, 0.8 * s, line); p.line_segment([c, c + vec2(0.0, -0.5) * s], line); p.line_segment([c, c + vec2(0.35, 0.15) * s], line); }
        Icon::Bars => for (x, h) in [(-0.55, 0.6), (0.0, 1.0), (0.55, 1.5)] { p.rect_filled(Rect::from_min_max(c + vec2(x - 0.17, 0.75 - h) * s, c + vec2(x + 0.17, 0.75) * s), 1.0, color); },
        Icon::Bolt => { for t in [[(0.25, -0.95), (-0.6, 0.15), (0.1, 0.15)], [(-0.25, 0.95), (0.6, -0.15), (-0.1, -0.15)]] { p.add(Shape::convex_polygon(t.iter().map(|(x, y)| c + vec2(*x, *y) * s).collect(), color, Stroke::NONE)); } }
        Icon::Copies => { p.rect_stroke(Rect::from_min_size(c + vec2(-0.75, -0.75) * s, vec2(1.05, 1.05) * s), 2.0, line, StrokeKind::Middle); p.rect_filled(Rect::from_min_size(c + vec2(-0.25, -0.25) * s, vec2(1.05, 1.05) * s), 2.0, color); }
        Icon::Dot => { p.circle_filled(c, 0.6 * s, color); }
        Icon::Grid => for x in [-0.5, 0.5] { for y in [-0.5, 0.5] { bar(x, y, 0.75, 0.75, 0.15); } },
        Icon::Loop => {
            for f in [0.0f32, std::f32::consts::PI] {
                let q: Vec<Pos2> = (0..=10).map(|i| { let a = f + 0.35 + i as f32 * 0.235; c + vec2(a.cos(), a.sin()) * 0.75 * s }).collect();
                let e = q[10];
                p.add(Shape::line(q, line));
                p.circle_filled(e, 0.26 * s, color);
            }
        }
        Icon::Pencil => { p.line_segment([c + vec2(-0.7, 0.7) * s, c + vec2(0.65, -0.65) * s], Stroke::new(s * 0.42, color)); p.line_segment([c + vec2(-0.85, 0.85) * s, c + vec2(-0.5, 0.75) * s], line); }
        Icon::Waves => for (x, h) in [(-0.75, 0.5), (-0.37, 1.2), (0.0, 0.8), (0.37, 1.5), (0.75, 0.6)] { bar(x, 0.0, 0.2, h, 0.1); },
        Icon::Export => { p.line_segment([c + vec2(0.0, -0.8) * s, c + vec2(0.0, 0.3) * s], line); p.line_segment([c + vec2(-0.4, -0.05) * s, c + vec2(0.0, 0.35) * s], line); p.line_segment([c + vec2(0.4, -0.05) * s, c + vec2(0.0, 0.35) * s], line); p.line_segment([c + vec2(-0.7, 0.8) * s, c + vec2(0.7, 0.8) * s], line); }
        Icon::Small => { p.rect_stroke(Rect::from_center_size(c, vec2(1.7, 1.4) * s), 2.0, line, StrokeKind::Middle); p.rect_filled(Rect::from_min_size(c + vec2(0.0, 0.0) * s, vec2(0.7, 0.55) * s), 1.0, color); }
        Icon::Big => { p.rect_stroke(Rect::from_center_size(c, vec2(1.5, 1.3) * s), 2.0, line, StrokeKind::Middle); }
        Icon::Play => tri([(-0.5, -0.72), (0.75, 0.0), (-0.5, 0.72)]),
        Icon::Pause => { bar(-0.4, 0.0, 0.42, 1.6, 0.12); bar(0.4, 0.0, 0.42, 1.6, 0.12) }
        Icon::Stop => bar(0.0, 0.0, 1.35, 1.35, 0.2),
        Icon::Next => { tri([(-0.7, -0.65), (0.35, 0.0), (-0.7, 0.65)]); bar(0.68, 0.0, 0.26, 1.5, 0.1) }
        Icon::Previous => { tri([(0.7, -0.65), (-0.35, 0.0), (0.7, 0.65)]); bar(-0.68, 0.0, 0.26, 1.5, 0.1) }
        Icon::Plus => { bar(0.0, 0.0, 1.5, 0.24, 0.1); bar(0.0, 0.0, 0.24, 1.5, 0.1) }
        Icon::Close => { p.line_segment([c + vec2(-0.55, -0.55) * s, c + vec2(0.55, 0.55) * s], line); p.line_segment([c + vec2(-0.55, 0.55) * s, c + vec2(0.55, -0.55) * s], line); }
        Icon::Search => { p.circle_stroke(c + vec2(-0.15, -0.15) * s, 0.55 * s, line); p.line_segment([c + vec2(0.28, 0.28) * s, c + vec2(0.8, 0.8) * s], line); }
        Icon::Folder => { bar(-0.35, -0.5, 0.8, 0.5, 0.12); bar(0.0, 0.12, 1.6, 1.1, 0.15) }
        Icon::Gear => { // sliders
            for (y, x) in [(-0.6, 0.3), (0.0, -0.35), (0.6, 0.15)] {
                p.line_segment([c + vec2(-0.85, y) * s, c + vec2(0.85, y) * s], Stroke::new((s * 0.14).max(1.2), color));
                p.circle_filled(c + vec2(x, y) * s, s * 0.24, color);
            }
        }
        Icon::Speaker => {
            p.add(Shape::convex_polygon([(-0.35, -0.3), (0.1, -0.7), (0.1, 0.7), (-0.35, 0.3)].iter().map(|(x, y)| c + vec2(*x, *y) * s).collect(), color, Stroke::NONE));
            bar(-0.55, 0.0, 0.5, 0.6, 0.05);
            for r in [0.45, 0.8] {
                let pts = (-4..=4).map(|i| { let a = i as f32 * 0.2; c + vec2(0.15 + r * a.cos(), r * a.sin()) * s }).collect();
                p.add(Shape::line(pts, Stroke::new((s * 0.14).max(1.3), color)));
            }
        }
    }
}

impl App {
    pub fn new(cc: &eframe::CreationContext, core: Arc<Mutex<Core>>, hears: bool) -> Self {
        let mut fonts = FontDefinitions::default();
        fonts.font_data.insert("main".into(), Arc::new(FontData::from_static(include_bytes!("../assets/fonts/Inter-Medium.otf"))));
        fonts.font_data.insert("strong".into(), Arc::new(FontData::from_static(include_bytes!("../assets/fonts/Inter-Bold.otf"))));
        // The fonts of Windows itself, also for names in other scripts
        let windows = std::env::var_os("WINDIR").map(|w| PathBuf::from(w).join("Fonts"));
        for (n, f) in [("main", "segoeui.ttf"), ("strong", "seguisb.ttf"), ("jp", "YuGothM.ttc"), ("zh", "msyh.ttc"), ("ko", "malgun.ttf")] {
            if let Some(d) = windows.as_ref().and_then(|w| std::fs::read(w.join(f)).ok()) { fonts.font_data.insert(n.into(), Arc::new(FontData::from_owned(d))); }
        }
        let extra: Vec<String> = ["jp", "zh", "ko"].iter().filter(|n| fonts.font_data.contains_key(**n)).map(|n| n.to_string()).collect();
        let family = fonts.families.get_mut(&FontFamily::Proportional).unwrap();
        family.insert(0, "main".into());
        family.extend(extra);
        let mut b = family.clone();
        b[0] = "strong".into();
        fonts.families.insert(FontFamily::Name("bold".into()), b);
        cc.egui_ctx.set_fonts(fonts);
        cc.egui_ctx.set_theme(Theme::Dark);
        let (pick, picked) = mpsc::channel();
        let page = match std::env::var("SHOW_PAGE").as_deref() { Ok("smart") => Page::Smart, Ok("effects") => Page::Effects, Ok("tools") => Page::Tools, Ok("beat") => Page::Beat, Ok("loop") => Page::Loop, Ok("stats") => Page::Stats, Ok("settings") => Page::Settings, _ => Page::Songs };
        App { core, search: String::new(), page, panel: false, all_cats: false, find: String::new(), focus: false, used: vec![], fx_drag: None, chord: (String::new(), Instant::now()), rings: vec![], zoomed: 0.0, lists: true, tab: 0, turned: Instant::now(), said: (String::new(), false), only_stage: false, sparks: vec![], glow: vec![], overview: (u64::MAX, vec![]), speed_drag: None,
            seek_drag: None, picked, pick, scroll_to: None, seed: 7, on_top: None, hears, was_capturing: false, chosen: vec![], anchor: None, drag: None, ask: None, was_mini: false,
            big: vec2(1360.0, 820.0), paint: None, hand: Hand::None, zoom: 120.0, left: 0.0, snap: 3, remote: None, qr: None, taps: vec![] }
    }
    fn style(&self, ctx: &Context, theme: Look) {
        ctx.all_styles_mut(|s| {
            let k = sk();
            let v = &mut s.visuals;
            v.panel_fill = Color32::TRANSPARENT;
            v.window_fill = k.pop;
            v.window_stroke = Stroke::new(1.0, g(66));
            v.window_shadow = epaint::Shadow::NONE;
            v.popup_shadow = epaint::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(110) };
            v.menu_corner_radius = CornerRadius::same(10);
            v.window_corner_radius = CornerRadius::same(10);
            v.override_text_color = Some(k.text);
            v.extreme_bg_color = k.sunk;
            v.text_cursor.stroke = Stroke::new(1.0, k.text);
            v.selection.bg_fill = mix(theme.1, k.pop, 0.45);
            v.selection.stroke = Stroke::new(1.0, k.text);
            for (w, c) in [(&mut v.widgets.inactive, k.raised), (&mut v.widgets.hovered, k.hover), (&mut v.widgets.active, k.hover), (&mut v.widgets.open, k.hover)] {
                w.weak_bg_fill = c; w.bg_fill = c; w.bg_stroke = Stroke::NONE; w.corner_radius = CornerRadius::same(7); w.expansion = 0.0;
            }
            s.text_styles.insert(TextStyle::Body, font(12.5));
            s.text_styles.insert(TextStyle::Button, font(12.5));
            s.spacing.button_padding = vec2(10.0, 5.0);
            s.spacing.interact_size.y = 24.0;
            s.spacing.menu_margin = Margin::same(6);
            s.interaction.selectable_labels = false;
            s.interaction.tooltip_delay = 0.6;
            s.animation_time = 0.2;
            s.spacing.scroll = style::ScrollStyle::floating();
        });
    }
    fn random(&mut self) -> f32 {
        self.seed ^= self.seed << 13; self.seed ^= self.seed >> 17; self.seed ^= self.seed << 5;
        (self.seed % 1000) as f32 / 1000.0
    }
    fn browse(&self, ctx: &Context, what: Pick) {
        let (send, ctx) = (self.pick.clone(), ctx.clone());
        std::thread::spawn(move || {
            let mut types = crate::load::EXTENSIONS.to_vec();
            types.push("zip");
            let d = rfd::FileDialog::new();
            let f = match what { Pick::Songs => d.add_filter("Songs and macros", &types).add_filter("All files", &["*"]).pick_files(), Pick::Restore => d.add_filter("Backup", &["zip"]).pick_file().map(|f| vec![f]) };
            if let Some(f) = f { let _ = send.send((what, f)); ctx.request_repaint(); }
        });
    }
    /// Asks where to save, without stopping the window
    fn save_as(&self, name: String, kind: &'static str, write: impl FnOnce(&std::path::Path) -> Result<(), String> + Send + 'static) {
        let shared = self.core.clone();
        std::thread::spawn(move || {
            let Some(p) = rfd::FileDialog::new().set_file_name(&name).add_filter(kind, &[kind]).save_file() else { return };
            let text = match write(&p) { Ok(()) => format!("Saved {}", p.file_name().unwrap_or_default().to_string_lossy()), Err(e) => format!("Couldn't save it: {e}") };
            shared.lock().unwrap().tell(text, false);
        });
    }
    fn export(&self, core: &mut Core, kind: &'static str) {
        let Some(data) = core.export(kind) else { core.tell("There is nothing to export", false); return };
        self.save_as(format!("{}.{kind}", clean_name(core.song.as_ref().map_or("Song", |s| &s.name), "Song")), kind, move |p| std::fs::write(p, data).map_err(|e| e.to_string()));
    }
    fn follow(&mut self, core: &Core) { self.scroll_to = core.song.as_ref().map(|s| s.id.clone()); }
    fn go(&mut self, page: Page, core: &mut Core) {
        if page == self.page { return; }
        if page == Page::Edit && !core.editor.as_ref().is_some_and(|e| e.changed) { core.edit(); self.left = 0.0; if core.editor.is_none() { core.tell("Choose a song first", false); return; } }
        if self.page == Page::Edit { if core.editor.as_ref().is_some_and(|e| e.changed) { core.tell("Your changes are kept. Open Notes to go on or save.", false); } else { core.editor = None; } }
        if matches!(core.job, Job::Beat | Job::Loop | Job::Edit) { core.stop(); core.job = Job::Song; }
        if page != Page::Songs && core.practice.is_some() { core.stop(); }
        if page != Page::Settings { self.find.clear(); }
        self.page = page;
        self.turned = Instant::now();
    }
}

impl eframe::App for App {
    fn clear_color(&self, _: &Visuals) -> [f32; 4] { [0.0; 4] }

    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        let shared = self.core.clone();
        let mut core = shared.lock().unwrap();
        let core = &mut *core;
        let theme = THEMES[core.settings.color.min(5)];
        self.style(ctx, theme);
        ANIM.store(if core.settings.on("still") { 100_000 } else { core.settings.opt("motion") as u32 }, std::sync::atomic::Ordering::Relaxed);
        let zoom = core.settings.opt("scale") / 100.0;
        if zoom != self.zoomed && !ctx.input(|i| i.pointer.any_down()) { self.zoomed = zoom; ctx.set_zoom_factor(zoom); }
        self.outbox(ctx, core);
        let mut incoming: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        while let Ok((what, f)) = self.picked.try_recv() { match what { Pick::Songs => incoming.extend(f), Pick::Restore => if let Some(f) = f.first() { core.restore(f) } } }
        if !incoming.is_empty() { self.search.clear(); core.add(&incoming); self.follow(core); }
        let writing = ctx.memory(|m| m.focused().is_some());
        self.keys(ctx, core, writing);
        if core.mini != self.was_mini { self.resize(ctx, core); }
        let top = core.settings.on_top || core.mini;
        if self.on_top != Some(top) {
            self.on_top = Some(top);
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if top { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal }));
        }
        #[cfg(windows)]
        crate::output::keep_game_in_front(core.mini);
        if core.editor.is_none() && self.page == Page::Edit { self.page = Page::Songs; }

        #[cfg(windows)]
        crate::output::glass(core.settings.glass > 0);
        CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
            let all = ui.max_rect();
            let t = TINTS[core.settings.skin.min(4)].1;
            ui.painter().rect_filled(all, 0.0, Color32::from_rgba_unmultiplied(t[0], t[1], t[2], 255 - (core.settings.glass.min(100) * 2) as u8));
            if core.mini { self.mini(ui, all, core, theme); return; }
            // Everything glides to its place
            let full = self.only_stage && self.page == Page::Songs;
            let away = flow(ctx, "full", on(full), 11.0);
            let songs = flow(ctx, "songs", on(self.page == Page::Songs), 13.0);
            const G: f32 = 10.0;
            const BAR: f32 = 132.0;
            const NAV: f32 = 196.0;
            let dock = Rect::from_min_size(pos2(all.left() + G, all.bottom() - G - BAR + away * 160.0), vec2(all.width() - 2.0 * G, BAR));
            let out = flow(ctx, "lists", on(self.lists || self.drag.is_some()), 14.0);
            let nav = Rect::from_min_max(pos2(all.left() + G - (1.0 - out) * (NAV + G) - away * 560.0, all.top() + G), pos2(0.0, dock.top() - G)).with_max_x(all.left() + G - (1.0 - out) * (NAV + G) - away * 560.0 + NAV);
            let side = Rect::from_min_size(pos2(nav.right() + G, nav.top()), vec2(290.0, nav.height()));
            let mid = Rect::from_min_max(pos2((side.right() + G).max(all.left() + G), all.top() + G), pos2(all.right() - G, dock.top() - G));
            let open = flow(ctx, "panel", on(self.panel && !full), 13.0) * songs;
            let turn = ease(self.turned, 0.3);
            if turn < 1.0 { ctx.request_repaint(); }
            if self.page == Page::Songs {
                let r = Rect::from_min_max(mid.min, pos2(mid.right() - open * (280.0 + G), mid.bottom()));
                ui.scope(|ui| {
                    ui.multiply_opacity(turn);
                    self.stage(ui, r, core, theme);
                    self.words(ui, r, core);
                    self.extras(ui, r, core, theme);
                    self.practice_bar(ui, r, core, theme);
                });
            } else {
                let r = mid.translate(vec2(0.0, 26.0 * (1.0 - turn)));
                ui.scope(|ui| {
                    ui.multiply_opacity(turn);
                    ui.painter().rect_filled(r, 14.0, sk().panel);
                    let page = r.shrink2(vec2(20.0, 16.0));
                    if dot(ui, page.right_top() + vec2(-10.0, 10.0), "back", Icon::Close, 6.0, sk().text, "Back to your songs").clicked() { self.go(Page::Songs, core); return; }
                    match self.page {
                        Page::Beat => self.beat_page(ui, page, core, theme),
                        Page::Loop => self.loop_page(ui, page, core, theme),
                        Page::Edit => self.edit_page(ui, page, core, theme),
                        Page::Stats => self.stats(ui, page, core, theme),
                        Page::Settings => self.settings(ui, page, core, theme),
                        Page::Smart => self.smart_page(ui, page, core, theme),
                        Page::Effects => self.effects_page(ui, page, core, theme),
                        Page::Tools => self.tools_page(ui, page, core, theme),
                        Page::Songs => {}
                    }
                });
            }
            if open > 0.01 { let x = all.right() - open * (280.0 + G); ui.scope(|ui| { ui.multiply_opacity(open); self.sound(ui, Rect::from_min_size(pos2(x, mid.top()), vec2(280.0, mid.height())), core, theme); }); }
            if away < 0.99 {
                if out > 0.01 { ui.scope(|ui| { ui.multiply_opacity(out); ui.painter().rect_filled(nav, 14.0, sk().panel); self.nav(ui, nav, core, theme); }); }
                self.table(ui, side, core, theme);
                self.dock(ui, dock, core, theme);
            }
            self.said(ui, pos2(mid.center().x, mid.top() + 62.0), core, theme);
            self.dragging(ui, core);
        });
        self.asking(ctx, core, theme);
        self.drop_hint(ctx, theme.1);
        if core.toast.as_ref().is_some_and(|t| t.at.elapsed().as_secs_f32() > if t.undo { 15.0 } else { 6.0 }) && core.capturing.is_none() { core.toast = None; }

        // Full speed while you're looking, little work while the game is in front
        let moving = core.player.running() || !self.sparks.is_empty() || !self.glow.is_empty() || core.recording.is_some() || core.practice.as_ref().is_some_and(|p| !p.done);
        let (focused, small) = ctx.input(|i| (i.focused, i.viewport().minimized == Some(true)));
        let pause = if small { 300 } else if !moving { 80 } else if focused { 0 } else { 25 };
        if pause == 0 { ctx.request_repaint() } else { ctx.request_repaint_after(std::time::Duration::from_millis(pause)) }
        #[cfg(not(windows))]
        ctx.input(|i| for e in &i.events { if let Event::Key { key, pressed: true, repeat: false, modifiers: m, .. } = e {
            let n = key.name();
            let vk = if n.len() == 1 { n.as_bytes()[0] } else if let Some(f) = n.strip_prefix('F').and_then(|f| f.parse::<u8>().ok()) { 0x6f + f } else if n == "Escape" { 0x1b } else { continue };
            if let Some(s) = &*crate::input::TEST_KEYS.lock().unwrap() { let _ = s.send(crate::input::Hotkey { vk, ctrl: m.ctrl, alt: m.alt, shift: m.shift, name: n.into() }); }
        } });
    }
}

impl App {
    fn practise(&mut self, core: &mut Core) {
        if core.practice.is_some() { core.stop(); core.tune(|_| {}); } else { self.go(Page::Songs, core); core.practise(false); }
    }
    // ---- the bar at the bottom
    fn dock(&mut self, ui: &mut Ui, r: Rect, core: &mut Core, theme: Look) {
        ui.painter().rect_filled(r, 14.0, sk().panel);
        self.progress(ui, Rect::from_min_max(r.min + vec2(18.0, 6.0), pos2(r.right() - 18.0, r.top() + 34.0)), core, theme);
        let key = |i: usize| core.settings.hot[i].as_ref().map_or(String::new(), |h| format!(" ({})", h.label()));
        let tips: Vec<String> = (0..ACTIONS.len()).map(key).collect();
        let running = core.player.running() && core.job == Job::Song;
        let (busy, hear) = (running && !core.preview, running && core.preview);
        let c = pos2(r.center().x, r.top() + 58.0);
        let taking = core.recording.is_some();
        if button(ui, Rect::from_min_size(c - vec2(222.0, 16.0), vec2(92.0, 32.0)), "listen", Some(Icon::Speaker), "Listen", hear.then_some(theme.1), &format!("Hear it on this PC, no keys are pressed{}", tips[11])) { self.go(Page::Songs, core); core.toggle(true); }
        if dot(ui, c - vec2(100.0, 0.0), "stop", Icon::Stop, 8.0, sk().text, &format!("Stop{}", tips[1])).clicked() { core.stop(); }
        if dot(ui, c - vec2(52.0, 0.0), "previous", Icon::Previous, 9.0, sk().text, &format!("Previous song{}", tips[2])).clicked() { core.step(-1, running); self.follow(core); }
        if dot(ui, c + vec2(52.0, 0.0), "next", Icon::Next, 9.0, sk().text, &format!("Next song{}", tips[3])).clicked() { core.step(1, running); self.follow(core); }
        if button(ui, Rect::from_min_size(c + vec2(84.0, -16.0), vec2(92.0, 32.0)), "record", Some(Icon::Dot), if taking { "Finish" } else { "Record" }, taking.then_some(RED), &format!("Record what you play{}", tips[9])) { self.go(Page::Songs, core); core.record(); self.follow(core); }
        let q = Rect::from_center_size(c, Vec2::splat(48.0));
        let res = ui.interact(q, Id::new("play"), Sense::click());
        res.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, "Play"));
        let (over, down, live) = (flow(ui.ctx(), "play1", on(res.hovered()), 14.0), flow(ui.ctx(), "play2", on(res.is_pointer_button_down_on()), 28.0), flow(ui.ctx(), "play3", on(busy), 12.0));
        ui.painter().circle_filled(c, 22.0 + 2.0 * over - 2.5 * down, theme.1);
        // Play turns into pause
        let k = |a: Pos2, b: Pos2| a.lerp(b, live);
        let s = |x: f32, y: f32| c + vec2(x, y);
        for v in [vec![k(s(-5.5, -8.5), s(-6.5, -8.0)), k(s(1.8, -4.25), s(-2.0, -8.0)), k(s(1.8, 4.25), s(-2.0, 8.0)), k(s(-5.5, 8.5), s(-6.5, 8.0))], vec![k(s(1.6, -4.4), s(2.0, -8.0)), k(s(9.0, -0.1), s(6.5, -8.0)), k(s(9.0, 0.1), s(6.5, 8.0)), k(s(1.6, 4.4), s(2.0, 8.0))]] { ui.painter().add(Shape::convex_polygon(v, INK, Stroke::NONE)); }
        if res.on_hover_text(format!("{} in the game{}", if busy { "Pause" } else { "Play" }, tips[0])).clicked() { self.go(Page::Songs, core); core.toggle(false); }

        let name = core.song.as_ref().map_or("No song".to_string(), |s| s.name.clone());
        if let Some(s) = core.song.clone() { let full = core.library.favorites.contains(&s.id); if dot(ui, pos2(r.left() + 28.0, c.y), "fav", Icon::Star(full), 8.0, if full { theme.1 } else { sk().dim }, &format!("Favorite{}", tips[7])).clicked() { core.toggle_favorite(&s.id); } }
        let left = r.left() + 52.0;
        let wide = c.x - 238.0 - left;
        let (text, color) = self.status(core, theme);
        let line = |y: f32| Rect::from_min_size(pos2(left, r.top() + y), vec2(wide, 20.0));
        say(ui.painter(), left, line(38.0), &name, bold(14.5), sk().text, wide);
        say(ui.painter(), left, line(58.0), &text, font(12.0), color, wide);

        let y = r.top() + 42.0;
        let mut e = r.right() - 14.0;
        let mut slot = |w: f32| { e -= w; let q = Rect::from_min_size(pos2(e, y), vec2(w, 32.0)); e -= 7.0; q };
        let more = button_at(ui, slot(36.0), "more", Some(Icon::Lines), "", None, "Everything else");
        if button(ui, slot(62.0), "sound", None, "Sound", (self.panel && self.page == Page::Songs).then_some(theme.1), "How the song is played: Humanoid, hands, drums, swing and more") { if self.page != Page::Songs { self.go(Page::Songs, core); self.panel = true; } else { self.panel = !self.panel; } }
        let human = core.settings.human.on;
        if button(ui, slot(82.0), "human", None, "Humanoid", human.then_some(theme.1), "Plays like a person: small timing differences, loose chords") { core.change(|s| s.human.on = !human); }
        let n = core.now_prefs().sound.fx.len();
        if button(ui, slot(if n > 0 { 82.0 } else { 66.0 }), "effects", None, &if n > 0 { format!("Effects {n}") } else { "Effects".into() }, (n > 0).then_some(theme.1), "92 ways to change how the song sounds (Ctrl + E)") { if self.page == Page::Effects { self.go(Page::Songs, core); } else { self.go(Page::Effects, core); } }
        if button(ui, slot(74.0), "practice", None, "Practice", core.practice.is_some().then_some(theme.1), "Play the song yourself and get points") { self.practise(core); }

        // Second row: everything you change while playing
        let y = r.top() + 91.0;
        ui.painter().hline(Rangef::new(r.left() + 16.0, r.right() - 16.0), y - 6.0, Stroke::new(1.0, sk().line));
        let prefs = core.now_prefs();
        let mut x = r.left() + 18.0;
        let row = |x: f32, w: f32| Rect::from_min_size(pos2(x, y), vec2(w, 30.0));
        let value = self.speed_drag.filter(|_| self.page != Page::Beat).unwrap_or(prefs.speed as f32);
        say(ui.painter(), x, row(x, 40.0), "Speed", font(12.5), sk().dim, 44.0);
        let (new, done) = slider(ui, row(x + 46.0, 92.0), "Bar speed", value, 25.0, 200.0, theme.1);
        if let Some(v) = new { let v = (v / 5.0).round() * 5.0; self.speed_drag = Some(if (v - 100.0).abs() < 6.0 { 100.0 } else { v }); }
        if done { if let Some(v) = self.speed_drag.take() { if v as u32 != prefs.speed { core.tune(|p| p.speed = v as u32); } } }
        say(ui.painter(), x + 146.0, row(x, 40.0), &format!("{value:.0}%"), bold(12.5), sk().text, 44.0);
        x += 188.0;
        if let Some(i) = segment(ui, row(x, 168.0), "bar-difficulty", &["Easy", "Normal", "Full"], prefs.sound.difficulty.min(2) as usize, theme) { core.tune(|p| p.sound.difficulty = i as u8); }
        x += 176.0;
        if core.settings.mode == Mode::Hybrid && core.song.is_some() { if let Some(i) = segment(ui, row(x, 116.0), "bar-instrument", &["Drums", "Piano"], !core.is_drums() as usize, theme) { core.set_instrument(if i == 0 { Mode::Drums } else { Mode::Piano }); self.glow.clear(); } x += 124.0; }
        let mut e = r.right() - 14.0;
        let mut slot = |w: f32| { e -= w; let q = row(e, w); e -= 5.0; q };
        if button(ui, slot(34.0), "full", Some(Icon::Big), "", None, "Full screen (F11)") { self.go(Page::Songs, core); self.only_stage = true; ui.ctx().send_viewport_cmd(ViewportCommand::Fullscreen(true)); }
        if button(ui, slot(34.0), "mini", Some(Icon::Small), "", None, &format!("Mini player{}", tips[10])) { core.mini = true; }
        if button(ui, slot(46.0), "bar-mark", None, "Mark", None, &format!("Sets a mark here, or removes it{}", tips[18])) { core.mark(); }
        let looped = core.part().is_some();
        if button(ui, slot(54.0), "bar-b", None, "Loop B", looped.then_some(theme.1), &format!("The loop ends here{}", tips[14])) { core.set_part(true); }
        if button(ui, slot(54.0), "bar-a", None, "Loop A", looped.then_some(theme.1), &format!("The loop starts here{}", tips[13])) { core.set_part(false); }
        let off = slot(46.0); // its place stays free, so nothing jumps
        if looped && button(ui, off, "bar-whole", None, "Whole", None, &format!("Play the whole song again{}", tips[15])) { core.clear_part(); }
        // What happens at the end, in the space between
        let c = &core.settings;
        let set = [("Repeat", c.repeat, "Play this song again and again"), ("Autoplay", c.autoplay, "Go on with the next song"), ("Shuffle", c.shuffle, "The next song is random")];
        let mut x = x.max((x + e - 208.0) / 2.0);
        for (i, (name, yes, tip)) in set.into_iter().enumerate() {
            if x + 66.0 > e { break; }
            if button(ui, row(x, 66.0), name, None, name, yes.then_some(theme.1), tip) { let s = &mut core.settings; match i { 0 => s.repeat = !yes, 1 => s.autoplay = !yes, _ => s.shuffle = !yes } core.save_soon(); }
            x += 71.0;
        }
        let (mut go, mut kind) = (None, None);
        Popup::menu(&more).show(|ui| {
            ui.set_min_width(190.0);
            let mut b = |ui: &mut Ui, t: &str| { let c = ui.button(t).clicked(); if c { ui.close(); } c };
            if b(ui, "All tools (Ctrl + K)") { go = Some(Page::Tools); }
            ui.separator();
            if b(ui, "Start in sync with friends") { core.start_in_sync(); }
            if b(ui, "Jump to next mark") { core.next_mark(); }
            if b(ui, "Let go of all keys") { core.stop(); core.tell("All keys are released", false); }
            ui.separator();
            for (t, p) in [("Edit the notes", Page::Edit), ("Beat maker", Page::Beat), ("Loop station", Page::Loop), ("Statistics", Page::Stats)] { if b(ui, t) { go = Some(p); } }
            ui.menu_button("Export", |ui| for (t, k) in [("MIDI file", "mid"), ("Piano sheet", "txt"), ("AutoHotkey macro", "ahk")] { if (k != "txt" || !core.is_drums()) && b(ui, t) { kind = Some(k); } });
            ui.separator();
            if b(ui, "Mini player") { core.mini = true; }
            if b(ui, "Full screen (F11)") { self.go(Page::Songs, core); self.only_stage = true; ui.ctx().send_viewport_cmd(ViewportCommand::Fullscreen(true)); }
            if b(ui, "Settings") { go = Some(Page::Settings); }
        });
        match go { Some(Page::Songs) => { self.go(Page::Songs, core); core.practise(false); } Some(p) => self.go(p, core), None => {} }
        if let Some(k) = kind { self.export(core, k); }
    }

    // ---- where we are in the song
    fn progress(&mut self, ui: &mut Ui, r: Rect, core: &mut Core, theme: Look) {
        let w = r.shrink2(vec2(46.0, 0.0));
        let res = ui.interact(w, Id::new("seek"), Sense::click_and_drag());
        res.widget_info(|| WidgetInfo::slider(true, core.now(), "Position in the song"));
        let len = core.length.max(0.01);
        let at = |x: f32| ((x - w.left()) / w.width()).clamp(0.0, 1.0) as f64 * core.length;
        if res.dragged() || res.is_pointer_button_down_on() { self.seek_drag = res.interact_pointer_pos().map(|m| at(m.x)); }
        let release = (res.drag_stopped() || res.clicked()).then(|| self.seek_drag.take()).flatten();
        let now = release.or(self.seek_drag).unwrap_or(core.now()).max(0.0);
        let over = flow(ui.ctx(), "seek", on(res.hovered() || res.dragged()), 14.0);
        let x_of = |t: f64| w.left() + w.width() * (t / len).clamp(0.0, 1.0) as f32;
        let p = ui.painter().clone();
        let y = w.center().y;
        let bar = |a: f32, b: f32, c: Color32| { let h = 2.5 + 1.5 * over; p.rect_filled(Rect::from_min_max(pos2(a, y - h), pos2(b.max(a), y + h)), 4.0, c); };
        bar(w.left(), w.right(), sk().raised);
        if let Some((a, b)) = core.part() { bar(x_of(a), x_of(b), fade(theme.1, 0.35)); for t in [a, b] { p.vline(x_of(t), Rangef::new(y - 8.0, y + 8.0), Stroke::new(2.0, theme.1)); } }
        bar(w.left(), x_of(now), theme.1);
        let prefs = core.now_prefs();
        for m in &prefs.marks { p.circle_filled(pos2(x_of(m * 100.0 / prefs.speed.max(25) as f64), y - 10.0), 2.5, SOFT); }
        p.circle_filled(pos2(x_of(now), y), 7.0 * over, Color32::WHITE);
        p.text(r.left_center(), Align2::LEFT_CENTER, clock(now), font(12.0), sk().dim);
        p.text(r.right_center(), Align2::RIGHT_CENTER, clock(core.length), font(12.0), sk().dim);
        if let (Some(m), None) = (res.hover_pos(), self.seek_drag) { p.text(pos2(m.x, y - 15.0), Align2::CENTER_CENTER, clock(at(m.x)), font(11.0), fade(sk().text, over)); }
        res.context_menu(|ui| {
            if ui.button("Loop from here").clicked() { core.set_part(false); ui.close(); }
            if ui.button("Loop to here").clicked() { core.set_part(true); ui.close(); }
            if ui.button("Play the whole song").clicked() { core.clear_part(); ui.close(); }
            if ui.button("Set or remove a mark").clicked() { core.mark(); ui.close(); }
        });
        if let Some(t) = release { if core.practice.is_none() { core.seek(t); } }
    }

    /// Short messages float up and away again
    fn said(&mut self, ui: &mut Ui, at: Pos2, core: &mut Core, theme: Look) {
        if let Some(t) = &core.toast { self.said = (t.text.clone(), t.undo); }
        let t = flow(ui.ctx(), "said", on(core.toast.is_some()), 12.0);
        if t < 0.01 { return; }
        let undo = if self.said.1 { 70.0 } else { 0.0 };
        let (text, more) = (self.said.0.clone(), core.toast.is_some());
        Area::new(Id::new("said")).order(Order::Foreground).fixed_pos(at).constrain(false).fade_in(false).show(ui.ctx(), |ui| {
            ui.multiply_opacity(t);
            let g = cut(ui.painter(), &text, font(13.0), sk().text, 480.0);
            let r = Rect::from_center_size(at + vec2(0.0, -24.0 * (1.0 - t)), vec2(g.size().x + 34.0 + undo, 40.0));
            ui.painter().rect_filled(r, 12.0, sk().pop);
            ui.painter().galley(pos2(r.left() + 17.0, r.center().y - g.size().y / 2.0), g, sk().text);
            if undo > 0.0 && button(ui, Rect::from_min_size(pos2(r.right() - 70.0, r.top() + 6.0), vec2(62.0, 28.0)), "undo-toast", None, "Undo", Some(theme.1), "") && more { core.undo(); }
        });
    }
    fn status(&self, core: &Core, theme: Look) -> (String, Color32) {
        let hot = theme.1;
        if let Some(r) = &core.recording {
            return match r.start { None => ("Recording. Play your first note, here or in the game.".into(), WARN), Some(s) => (format!("Recording {}, {} notes", clock(s.elapsed().as_secs_f64()), r.events.len()), RED) };
        }
        if let Some(p) = &core.practice { return (if p.done { "Finished".into() } else if p.wait { "Practice: the song waits for you".into() } else { "Practice: play along with your keyboard".into() }, hot); }
        if core.resting { return ("Press Play when you're ready for this song".into(), hot); }
        let (waiting, target) = { let l = core.player.live.lock().unwrap(); (l.waiting, l.target.clone()) };
        if waiting { (match &target { Some(t) => format!("Waiting for you to go back to {t}"), None => "Now click into the game. It starts by itself.".into() }, WARN) }
        else if core.trouble && core.job == Job::Song { (core.message.clone(), WARN) }
        else if core.player.running() { if core.now() < 0.0 { (format!("Starts in {:.0}", (-core.now()).ceil()), hot) } else { (if core.preview { "Listening on this PC. No keys are pressed.".to_string() } else { format!("Playing in {}", target.as_deref().unwrap_or("the game")) }, hot) } }
        else if core.paused { ("Paused".to_string(), sk().dim) } else { (core.message.clone(), sk().dim) }
    }

    // ---- left: collections and playlists
    fn nav_row(&self, ui: &mut Ui, r: Rect, id: Id, name: &str, icon: Icon, color: Option<Color32>, on: bool, count: usize) -> Response {
        let res = ui.interact(r, id, Sense::click());
        res.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, name));
        let p = ui.painter();
        let over = flow(ui.ctx(), (id, 1), if on { 1.0 } else if res.hovered() { 0.5 } else { 0.0 }, 16.0);
        p.rect_filled(r, 8.0, fade(sk().hover, over));
        match color { Some(c) => { p.circle_filled(r.left_center() + vec2(16.0, 0.0), 4.5, c); } None => paint_icon(p, r.left_center() + vec2(16.0, 0.0), 5.0, icon, if on { sk().text } else { sk().dim }) }
        if count > 0 { p.text(r.right_center() - vec2(10.0, 0.0), Align2::RIGHT_CENTER, count, font(11.5), sk().dim); }
        say(p, r.left() + 30.0, r, name, if on { bold(12.5) } else { font(12.5) }, sk().text, r.width() - 66.0);
        res
    }
    fn nav(&mut self, ui: &mut Ui, r: Rect, core: &mut Core, theme: Look) {
        let list = Rect::from_min_max(r.min + vec2(6.0, 8.0), r.max - vec2(6.0, 271.0));
        const H: f32 = 28.0;
        let (doubles, odd) = (core.list(View::Doubles).len(), core.list(View::Odd).len());
        let mut views = vec![(View::All, Icon::Note, "All songs"), (View::Favorites, Icon::Star(true), "Favorites"), (View::Best, Icon::Star(false), "Best rated"), (View::Queue, Icon::Lines, "Up next"), (View::Recent, Icon::Clock, "Recently played"),
            (View::Most, Icon::Bars, "Most played"), (View::Never, Icon::Dot, "Never played"), (View::Fast, Icon::Bolt, "Fast songs"), (View::Short, Icon::Waves, "Short songs")];
        if doubles > 0 { views.push((View::Doubles, Icon::Copies, "Duplicates")); }
        if odd > 0 { views.push((View::Odd, Icon::Close, "Problem files")); }
        enum Do { PlaySmart(usize), KeepSmart(usize), Play(usize), Color(usize, usize), Copy(usize), Merge(usize, usize), Delete(usize), Folder(usize), Key(usize), NoKey(usize), Rename(usize), Zip(usize), New, Mix(f64) }
        let (mut go, mut todo) = (None, None);
        ui.scope_builder(UiBuilder::new().max_rect(list), |ui| {
            ui.set_clip_rect(list);
            ui.spacing_mut().item_spacing.y = 0.0;
            ScrollArea::vertical().id_salt("nav").auto_shrink([false, false]).show(ui, |ui| {
                for (v, icon, name) in views {
                    let count = match v { View::Queue => core.next.len(), View::Doubles => doubles, View::Odd => odd, _ => 0 };
                    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), H), Sense::hover());
                    let res = self.nav_row(ui, row, Id::new(("view", name)), name, icon, None, core.view == v, count);
                    if res.clicked() { go = Some(v); }
                    if let (Some(ids), true, true) = (&self.drag, res.contains_pointer(), ui.input(|i| i.pointer.any_released())) {
                        if v == View::Favorites { for id in ids.clone() { if !core.library.favorites.contains(&id) { core.toggle_favorite(&id); } } core.tell("Added to favorites", false); }
                        if v == View::Queue { core.play_next(&ids.clone(), false); }
                    }
                }
                let cats: Vec<(String, u8, usize)> = core.smart.cats.iter().map(|c| (c.name.clone(), c.kind, c.songs.len())).collect();
                if !cats.is_empty() || core.smart.busy.is_some() {
                    let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
                    ui.painter().hline(head.x_range(), head.top() + 6.0, Stroke::new(1.0, sk().line));
                    ui.painter().text(head.left_center() + vec2(10.0, 5.0), Align2::LEFT_CENTER, "Smart categories", bold(12.5), sk().text);
                    let more = cats.len() > 9;
                    if let Some((a, b, _)) = &core.smart.busy { let t = Rect::from_min_size(pos2(head.right() - 46.0, head.center().y + 3.0), vec2(36.0, 4.0)); ui.painter().rect_filled(t, 2.0, sk().raised); let w = flow(ui.ctx(), "smartbar", *a as f32 / (*b).max(1) as f32, 10.0); ui.painter().rect_filled(Rect::from_min_size(t.min, vec2(36.0 * w, 4.0)), 2.0, theme.1); }
                    let show = if self.all_cats { cats.len() } else { cats.len().min(9) };
                    let open = flow(ui.ctx(), "allcats", show as f32, 12.0).round() as usize;
                    for (i, (name, kind, n)) in cats.iter().enumerate().take(open.max(1)) {
                        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), H), Sense::hover());
                        let res = self.nav_row(ui, row, Id::new(("smart", name)), name, Icon::Dot, Some(kind_color(*kind)), core.view == View::Smart(i), *n);
                        if res.clicked() { go = Some(View::Smart(i)); }
                        if res.double_clicked() { todo = Some(Do::PlaySmart(i)); }
                        if let (Some(ids), true) = (&self.drag, res.contains_pointer()) { if *kind != 9 {
                            ui.painter().rect_stroke(row, 8.0, Stroke::new(2.0, theme.1), StrokeKind::Inside);
                            if ui.input(|i| i.pointer.any_released()) && core.view != View::Smart(i) { let ids = ids.clone(); core.smart_move(&ids, Some(vec![name.clone()])); core.tell(format!("Moved to {name}. Similar songs will follow."), false); }
                        } }
                        res.context_menu(|ui| { if ui.button("Play").clicked() { todo = Some(Do::PlaySmart(i)); ui.close(); } if ui.button("Save as playlist").clicked() { todo = Some(Do::KeepSmart(i)); ui.close(); } });
                    }
                    if more { let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover()); let t = if self.all_cats { "Show less".to_string() } else { format!("Show all {}", cats.len()) }; if self.nav_row(ui, row, Id::new("morecats"), &t, if self.all_cats { Icon::Close } else { Icon::Plus }, None, false, 0).clicked() { self.all_cats = !self.all_cats; } }
                }
                let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
                ui.painter().hline(head.x_range(), head.top() + 6.0, Stroke::new(1.0, sk().line));
                ui.painter().text(head.left_center() + vec2(10.0, 5.0), Align2::LEFT_CENTER, "Playlists", bold(12.5), sk().text);
                let plus = button_at(ui, Rect::from_min_size(pos2(head.right() - 30.0, head.top() + 12.0), vec2(20.0, 19.0)), "new-list", Some(Icon::Plus), "", None, "New playlist");
                Popup::menu(&plus).show(|ui| {
                    if ui.button("New playlist").clicked() { todo = Some(Do::New); ui.close(); }
                    for (t, m) in [("Random mix, 15 minutes", 15.0), ("Random mix, 30 minutes", 30.0), ("Random mix, 1 hour", 60.0)] { if ui.button(t).clicked() { todo = Some(Do::Mix(m)); ui.close(); } }
                });
                let info: Vec<(String, usize, usize, Option<String>)> = core.library.lists.iter().map(|l| (l.name.clone(), l.color % 8, l.songs.len(), l.hotkey.as_ref().map(|h| h.label()))).collect();
                for (i, (name, color, count, key)) in info.iter().enumerate() {
                    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), H), Sense::hover());
                    let res = self.nav_row(ui, row, Id::new(("list", i)), name, Icon::Dot, Some(LIST_COLORS[*color]), core.view == View::List(i), *count);
                    if res.clicked() { go = Some(View::List(i)); }
                    if res.double_clicked() { todo = Some(Do::Play(i)); }
                    if let (Some(ids), true) = (&self.drag, res.contains_pointer()) {
                        ui.painter().rect_stroke(row, 8.0, Stroke::new(2.0, theme.1), StrokeKind::Inside);
                        if ui.input(|i| i.pointer.any_released()) && core.view != View::List(i) {
                            core.add_to_list(i, &ids.clone(), None);
                            core.tell(format!("Added {} to {name}", if ids.len() == 1 { "1 song".into() } else { format!("{} songs", ids.len()) }), false);
                        }
                    }
                    let res = if let Some(k) = key { res.on_hover_text(format!("{k} plays this playlist")) } else { res };
                    res.context_menu(|ui| {
                        ui.set_min_width(150.0);
                        let mut b = |ui: &mut Ui, t: &str, d: Do| if t.is_empty() || ui.button(t).clicked() { todo = Some(d); ui.close(); };
                        b(ui, "Play", Do::Play(i));
                        b(ui, "Rename", Do::Rename(i));
                        b(ui, "Duplicate", Do::Copy(i));
                        if info.len() > 1 { ui.menu_button("Copy songs into", |ui| for (j, o) in info.iter().enumerate() { if j != i { b(ui, &o.0, Do::Merge(i, j)); } }); }
                        b(ui, "Open folder", Do::Folder(i));
                        b(ui, "Save as zip for a friend", Do::Zip(i));
                        b(ui, if key.is_some() { "Change hotkey" } else { "Set hotkey" }, Do::Key(i));
                        if key.is_some() { b(ui, "Remove hotkey", Do::NoKey(i)); }
                        let mut hue = None;
                        ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 3.0; for (n, c) in LIST_COLORS.iter().enumerate() {
                            let (r, res) = ui.allocate_exact_size(vec2(16.0, 18.0), Sense::click());
                            ui.painter().circle_filled(r.center(), 6.5, *c);
                            if n == *color { ui.painter().circle_stroke(r.center(), 7.5, Stroke::new(1.5, sk().text)); }
                            if res.clicked() { hue = Some(n); }
                        } });
                        if let Some(n) = hue { b(ui, "", Do::Color(i, n)); }
                        ui.separator();
                        b(ui, "Delete playlist", Do::Delete(i));
                    });
                }
                if info.is_empty() { ui.horizontal(|ui| { ui.add_space(10.0); ui.label(RichText::new("Make one with +, then\ndrag songs onto it.").color(sk().dim)); }); }
            });
        });
        match todo {
            Some(Do::New) => self.ask = Some(Ask { title: "New playlist", text: core.library.free_list_name(&core.songs(), "Playlist", None), what: AskFor::NewList(vec![]), fresh: true }),
            Some(Do::Mix(m)) => { core.mix(m); self.go(Page::Songs, core); }
            Some(Do::KeepSmart(i)) => core.smart_keep(Some(i)),
            Some(Do::PlaySmart(i)) => { core.preview = false; self.go(Page::Songs, core); core.play_view(View::Smart(i)); self.follow(core); }
            Some(Do::Play(i)) => { core.preview = false; self.go(Page::Songs, core); core.play_view(View::List(i)); self.follow(core); }
            Some(Do::Color(i, n)) => { core.library.lists[i].color = n; core.save_soon(); }
            Some(Do::Copy(i)) => core.copy_list(i),
            Some(Do::Merge(a, b)) => core.merge_list(a, b),
            Some(Do::Delete(i)) => core.delete_list(i),
            Some(Do::Folder(i)) => core.open_list_folder(i),
            Some(Do::Zip(i)) => {
                let name = core.library.lists[i].name.clone();
                let files: Vec<(String, PathBuf)> = core.list(View::List(i)).into_iter().map(|f| (format!("{name}/{}", f.path.file_name().unwrap_or_default().to_string_lossy()), f.path)).collect();
                self.save_as(format!("{name}.zip"), "zip", move |p| crate::load::pack(&files, p));
            }
            Some(Do::Key(i)) => { core.capturing = Some(Capture::List(i)); core.tell("Press the key that should play this playlist. Esc cancels.", false); }
            Some(Do::NoKey(i)) => { core.library.lists[i].hotkey = None; core.save_soon(); }
            Some(Do::Rename(i)) => self.ask = Some(Ask { title: "Rename playlist", text: core.library.lists[i].name.clone(), what: AskFor::RenameList(i), fresh: true }),
            None => {}
        }
        if let Some(v) = go { core.view = v; self.search.clear(); self.chosen.clear(); self.go(Page::Songs, core); }
        ui.painter().hline(Rangef::new(r.left() + 12.0, r.right() - 12.0), r.bottom() - 265.0, Stroke::new(1.0, sk().line));
        for (i, (name, icon, page)) in [("Smart sorter", Icon::Bolt, Some(Page::Smart)), ("Effects", Icon::Waves, Some(Page::Effects)), ("Tools", Icon::Lines, Some(Page::Tools)), ("Practice", Icon::Play, None), ("Edit notes", Icon::Pencil, Some(Page::Edit)), ("Beat maker", Icon::Grid, Some(Page::Beat)), ("Loop station", Icon::Loop, Some(Page::Loop)), ("Statistics", Icon::Bars, Some(Page::Stats)), ("Settings", Icon::Gear, Some(Page::Settings))].into_iter().enumerate() {
            let q = Rect::from_min_size(pos2(r.left() + 6.0, r.bottom() - 260.0 + 24.0 * i as f32), vec2(r.width() - 12.0, 24.0));
            let lit = match page { Some(p) => self.page == p, None => core.practice.is_some() };
            if self.nav_row(ui, q, Id::new(("tool", name)), name, icon, None, lit, 0).clicked() {
                match page { Some(p) if self.page == p => self.go(Page::Songs, core), Some(p) => self.go(p, core), None => self.practise(core) }
            }
        }
        let y = r.bottom() - 38.0;
        if button(ui, Rect::from_min_size(pos2(r.left() + 8.0, y), vec2(r.width() - 52.0, 30.0)), "add", None, "Add songs", None, "MIDI, sheet music, rhythm game charts, macros, folders and zips") { self.browse(ui.ctx(), Pick::Songs); }
        if button(ui, Rect::from_min_size(pos2(r.right() - 38.0, y), vec2(30.0, 30.0)), "folder", Some(Icon::Folder), "", None, "Open the folder") { if let View::List(l) = core.view { core.open_list_folder(l); } else { open_folder(&core.songs()); } }
    }

    // ---- middle: the song table
    fn table(&mut self, ui: &mut Ui, r: Rect, core: &mut Core, theme: Look) {
        ui.painter().rect_filled(r, 14.0, sk().panel);
        let now = match core.settings.mode { Mode::Drums => 0, Mode::Piano => 1, Mode::Hybrid => 2 };
        if let Some(i) = segment(ui, Rect::from_min_size(r.min + vec2(10.0, 10.0), vec2(r.width() - 20.0, 32.0)), "mode", &["Drums", "Piano", "Both"], now, theme) {
            core.set_mode([Mode::Drums, Mode::Piano, Mode::Hybrid][i]);
            self.search.clear(); self.glow.clear(); self.chosen.clear();
            self.turned = Instant::now();
            self.follow(core);
        }
        // The name of the list opens all lists
        let title = match core.view { View::All => "All songs".into(), View::Favorites => "Favorites".into(), View::Queue => "Up next".into(), View::Recent => "Recently played".into(), View::Most => "Most played".into(), View::Fast => "Fast songs".into(), View::Short => "Short songs".into(),
            View::Doubles => "Duplicates".into(), View::Best => "Best rated".into(), View::Never => "Never played".into(), View::Odd => "Problem files".into(), View::Smart(i) => core.smart.cats.get(i).map_or(String::new(), |c| c.name.clone()), View::List(i) => core.library.lists.get(i).map_or(String::new(), |l| l.name.clone()) };
        let bar = Rect::from_min_size(r.min + vec2(10.0, 50.0), vec2(r.width() - 20.0, 34.0));
        let head = Rect::from_min_size(bar.min, vec2(bar.width() - 74.0, 34.0));
        let res = ui.interact(head, Id::new("open-lists"), Sense::click());
        res.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, "Playlists"));
        ui.painter().rect_filled(head, 9.0, fade(sk().raised, flow(ui.ctx(), "open1", on(res.hovered() || self.lists), 16.0)));
        let x = say(ui.painter(), head.left() + 8.0, head, &title, bold(17.0), sk().text, head.width() - 34.0);
        let a = flow(ui.ctx(), "open2", on(self.lists), 14.0) * -std::f32::consts::FRAC_PI_2;
        let c = pos2(x + 14.0, head.center().y + 1.0);
        ui.painter().add(Shape::line([vec2(-4.0, -2.0), vec2(0.0, 2.0), vec2(4.0, -2.0)].iter().map(|v| c + emath::Rot2::from_angle(a) * *v).collect(), Stroke::new(1.8, sk().dim)));
        if res.on_hover_text("Show or hide the sidebar").clicked() { self.lists = !self.lists; }
        let sort = dot(ui, pos2(bar.right() - 50.0, bar.center().y), "sort", Icon::Bars, 6.0, sk().dim, "Sort");
        Popup::menu(&sort).show(|ui| for (i, name) in COLUMNS.iter().enumerate().skip(1) {
            let (by, down) = core.settings.sort;
            if ui.selectable_label(by as usize == i, *name).clicked() { core.settings.sort = if by as usize == i { (by, !down) } else { (i as u8, i > 1 && i < 6) }; core.save_soon(); }
        });
        if dot(ui, pos2(bar.right() - 16.0, bar.center().y), "add-top", Icon::Plus, 6.5, sk().text, "Add songs, or just drop files here").clicked() { self.browse(ui.ctx(), Pick::Songs); }
        let field = Rect::from_min_size(bar.left_bottom() + vec2(0.0, 6.0), vec2(bar.width(), 32.0));
        ui.painter().rect_filled(field, 9.0, sk().sunk);
        paint_icon(ui.painter(), field.left_center() + vec2(16.0, 0.0), 6.0, Icon::Search, sk().dim);
        ui.put(Rect::from_min_max(field.min + vec2(32.0, 7.0), field.max - vec2(8.0, 6.0)), TextEdit::singleline(&mut self.search).id(Id::new("search")).frame(false).font(font(13.0)).margin(Margin::ZERO).hint_text(RichText::new("Search").color(sk().dim)).desired_width(220.0));
        let want = self.search.to_lowercase();
        let view = core.view;
        let shown: Vec<Entry> = core.list(view).into_iter().filter(|f| want.is_empty() || f.name.to_lowercase().contains(&want)).collect();
        self.chosen.retain(|c| shown.iter().any(|f| f.id == *c));
        let mut list = Rect::from_min_max(pos2(r.left() + 6.0, field.bottom() + 8.0), r.max - vec2(6.0, 8.0));
        let count = if self.chosen.len() > 1 { format!("{} marked", self.chosen.len()) } else { let t: f64 = shown.iter().map(|f| core.seconds(&f.id)).sum(); let t = t.abs(); format!("{} {}, {}", shown.len(), if shown.len() == 1 { "song" } else { "songs" }, if t >= 3600.0 { format!("{:.1} h", t / 3600.0) } else { format!("{:.0} min", t / 60.0) }) };
        let line = Rect::from_min_size(list.min + vec2(4.0, 0.0), vec2(list.width() - 8.0, 30.0));
        say(ui.painter(), line.left() + 6.0, line, &count, font(12.0), sk().dim, line.width() - 160.0);
        if !shown.is_empty() {
            let all = Rect::from_min_max(pos2(line.right() - 80.0, line.top()), line.max);
            if view == View::Doubles { if button(ui, all.with_min_x(line.right() - 108.0), "strip", None, "Delete copies", None, "") { core.delete_copies(); } }
            else {
                if button(ui, all, "strip", Some(Icon::Play), "Play all", None, "") { core.preview = false; self.go(Page::Songs, core); if view == View::Queue { core.step(1, true); } else { core.play_view(view); } self.follow(core); }
                if button(ui, Rect::from_min_size(all.min - vec2(66.0, 0.0), vec2(61.0, 30.0)), "random", None, "Random", None, "Play any song") { self.go(Page::Songs, core); core.random_song(); self.follow(core); }
            }
        }
        list.min.y += 36.0;
        #[allow(non_snake_case)]
        let ROW = core.settings.opt("rows");
        let (details, showcat, numbers, oneclick) = (ROW >= 38.0, core.settings.on("showcat"), core.settings.on("numbers"), core.settings.on("oneclick"));
        let turn = ease(self.turned, 0.3);
        let current = core.song.as_ref().map(|s| s.id.clone());
        let playing = core.player.running() && core.job == Job::Song;
        enum Do { Star(String), Rate(Vec<String>, u8), Pick(usize, bool), Menu(Act) }
        enum Act { Cat(Vec<String>, Option<Vec<String>>), NewCat(Vec<String>), Next(Vec<String>, bool), List(usize, Vec<String>), NewList(Vec<String>), Leave(Vec<String>), Rename(String), Delete(Vec<String>), Link(String, String), Unlink(String), Show(PathBuf), Star(Vec<String>), Fresh(Vec<String>) }
        let mut todo = None;
        let mut drop_at = None;
        ui.scope_builder(UiBuilder::new().max_rect(list), |ui| {
            ui.set_clip_rect(list);
            ui.spacing_mut().item_spacing.y = 0.0;
            let mut area = ScrollArea::vertical().id_salt(("songs", format!("{view:?}"))).auto_shrink([false, false]);
            if let Some(i) = self.scroll_to.take().and_then(|p| shown.iter().position(|f| f.id == p)) { area = area.vertical_scroll_offset((i as f32 * ROW - list.height() / 2.0).max(0.0)); }
            ui.multiply_opacity(turn);
            area.show_rows(ui, ROW, shown.len(), |ui, rows| {
            // The light behind the current song glides along
            if let Some(i) = current.as_ref().and_then(|c| shown.iter().position(|f| f.id == *c)) {
                let i = flow(ui.ctx(), "current", i as f32, 15.0);
                let q = Rect::from_min_size(ui.max_rect().min + vec2(0.0, (i - rows.start as f32) * ROW), vec2(ui.available_width(), ROW));
                ui.painter().rect_filled(q.shrink2(vec2(2.0, 1.0)), 10.0, fade(theme.1, 0.92));
            }
            for i in rows {
                let f = &shown[i];
                let (r, res) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click_and_drag());
                res.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &f.name));
                let id = Id::new(("song", &f.id));
                let (on, marked) = (current.as_ref() == Some(&f.id), self.chosen.contains(&f.id));
                let p = ui.painter().clone();
                let lit = flow(ui.ctx(), (id, 1), on01(on), 15.0);
                let over = flow(ui.ctx(), (id, 2), on01(marked) + 0.5 * on01(res.hovered() && self.drag.is_none() && !on), 16.0);
                let (ink, soft) = (mix(sk().text, INK, lit), mix(sk().dim, INK, lit));
                p.rect_filled(r.shrink2(vec2(2.0, 1.0)), 10.0, fade(sk().hover, over * (1.0 - lit)));
                let mut x = r.left() + 14.0;
                if core.settings.mode == Mode::Hybrid {
                    let c = pos2(x + 5.0, r.center().y);
                    if core.instrument_of(&f.id) == Mode::Drums { p.circle_stroke(c, 5.0, Stroke::new(1.5, soft)); p.circle_filled(c, 1.6, soft); } else { for k in 0..3 { p.rect_filled(Rect::from_min_size(c + vec2(-5.5 + k as f32 * 4.0, -5.0), vec2(3.0, 10.0)), 1.0, soft); } }
                    x += 21.0;
                }
                let e = r.right() - 14.0;
                let info = core.library.infos.get(&f.id);
                let bad = info.is_some_and(|n| n.broken || n.odd);
                // While it plays, the length makes room for a small dancing meter
                if on && playing { for k in 0..3 { let h = 4.0 + 5.0 * ((core.now() * (7.0 + k as f64 * 1.7)).sin().abs() as f32); p.rect_filled(Rect::from_min_max(pos2(e - 14.0 + k as f32 * 5.0, r.center().y + 5.0 - h), pos2(e - 11.0 + k as f32 * 5.0, r.center().y + 5.0)), 1.0, INK); } }
                else if let Some(n) = info { p.text(pos2(e, r.center().y), Align2::RIGHT_CENTER, if n.broken { "broken".into() } else { clock(core.seconds(&f.id)) }, font(12.0), if bad && !on { WARN } else { soft }); }
                let full = core.library.favorites.contains(&f.id);
                let sr = Rect::from_center_size(pos2(e - 50.0, r.center().y), vec2(24.0, ROW));
                let s = ui.interact(sr, id.with("star"), Sense::click());
                s.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, full, "Favorite"));
                let show = flow(ui.ctx(), (id, 3), on01(full || res.hovered() || s.hovered()), 16.0);
                if show > 0.0 { paint_icon(&p, sr.center(), 6.0 + flow(ui.ctx(), (id, 4), on01(s.hovered()), 16.0), Icon::Star(full), fade(if full && !on { theme.1 } else { soft }, show)); }
                if s.clicked() { todo = Some(Do::Star(f.id.clone())); }
                let up = |a: f32, b: f32| Rect::from_min_max(pos2(r.left(), r.top() + a), pos2(r.right(), r.top() + b));
                if numbers { x = say(&p, x, r, &format!("{}", i + 1), font(11.5), soft, 30.0) + 8.0; }
                let mid = (ROW - 44.0) / 2.0;
                say(&p, x, if details { up(5.0 + mid, 25.0 + mid) } else { r }, &f.name, if on { bold(13.0) } else { font(13.0) }, ink, sr.left() - x - 2.0);
                let q = core.library.songs.get(&f.id);
                if details {
                let mut more = if showcat { core.smart.verdicts.get(&f.id).and_then(|v| v.hits.first()).map_or(f.kind.clone(), |h| h.cat.clone()) } else { f.kind.clone() };
                if let Some(n) = info { more += &format!(", {} notes", n.notes); }
                if let Some(n) = q.map(|q| q.plays).filter(|n| *n > 0) { more += &format!(", {n} {}", if n == 1 { "play" } else { "plays" }); }
                let e = say(&p, x, up(23.0 + mid, 39.0 + mid), &more, font(11.0), soft, sr.left() - x - 2.0);
                for k in 0..q.map_or(0, |q| q.stars) { let c = pos2(e + 10.0 + k as f32 * 9.0, r.top() + 31.0 + mid); if c.x < sr.left() { paint_icon(&p, c, 4.0, Icon::Star(true), soft); } }
                }

                // Mark with Ctrl or Shift, drag, right-click
                let m = ui.input(|i| i.modifiers);
                if res.clicked() {
                    if m.ctrl { if marked { self.chosen.retain(|c| *c != f.id); } else { self.chosen.push(f.id.clone()); } self.anchor = Some(f.id.clone()); }
                    else if m.shift {
                        let a = self.anchor.as_ref().or(current.as_ref()).and_then(|a| shown.iter().position(|f| f.id == *a)).unwrap_or(i);
                        self.chosen = shown[a.min(i)..=a.max(i)].iter().map(|f| f.id.clone()).collect();
                    } else { self.chosen.clear(); self.anchor = Some(f.id.clone()); todo = Some(Do::Pick(i, oneclick)); }
                }
                if res.double_clicked() && !m.ctrl && !m.shift { todo = Some(Do::Pick(i, true)); }
                if res.drag_started() { self.drag = Some(if marked { shown.iter().filter(|f| self.chosen.contains(&f.id)).map(|f| f.id.clone()).collect() } else { vec![f.id.clone()] }); }
                if let (Some(_), true, Some(at)) = (&self.drag, matches!(view, View::List(_) | View::Queue) && want.is_empty(), ui.input(|i| i.pointer.hover_pos())) {
                    if r.contains(at) && list.contains(at) {
                        let below = at.y > r.center().y;
                        drop_at = Some(i + below as usize);
                        ui.painter().hline(r.x_range(), if below { r.bottom() } else { r.top() }, Stroke::new(2.0, sk().text));
                    }
                }
                let ids = if marked { self.chosen.clone() } else { vec![f.id.clone()] };
                res.context_menu(|ui| {
                    ui.set_min_width(160.0);
                    let mut b = |ui: &mut Ui, t: &str, d: Act| if ui.button(t).clicked() { todo = Some(Do::Menu(d)); ui.close(); };
                    if ids.len() > 1 { ui.label(RichText::new(format!("{} songs", ids.len())).color(sk().dim)); }
                    b(ui, "Play next", Act::Next(ids.clone(), true));
                    b(ui, "Add to queue", Act::Next(ids.clone(), false));
                    ui.menu_button("Add to playlist", |ui| {
                        for (n, l) in core.library.lists.iter().enumerate() { b(ui, &l.name, Act::List(n, ids.clone())); }
                        b(ui, "New playlist", Act::NewList(ids.clone()));
                    });
                    if let View::List(_) = view { b(ui, "Remove from playlist", Act::Leave(ids.clone())); }
                    b(ui, if full { "Remove star" } else { "Add star" }, Act::Star(ids.clone()));
                    let cats: Vec<&String> = core.smart.cats.iter().filter(|c| c.kind != 9 && c.name != "Other artists").map(|c| &c.name).collect();
                    ui.menu_button("Category", |ui| {
                        if let Some(h) = core.smart.verdicts.get(&f.id).and_then(|v| v.hits.first()) { ui.label(RichText::new(format!("{}: {}", h.cat, h.why)).color(sk().dim).size(11.5)); ui.separator(); }
                        b(ui, "New category", Act::NewCat(ids.clone()));
                        ScrollArea::vertical().max_height(300.0).show(ui, |ui| for c in cats { b(ui, c, Act::Cat(ids.clone(), Some(vec![c.clone()]))); });
                        ui.separator();
                        b(ui, "No category", Act::Cat(ids.clone(), Some(vec![])));
                        b(ui, "Let the app decide", Act::Cat(ids.clone(), None));
                    });
                    let mut rate = None;
                    ui.menu_button("Rate", |ui| for n in (0..=5u8).rev() { if ui.selectable_label(core.prefs(&f.id).stars == n, if n == 0 { "No stars".into() } else { format!("{n} {}", if n == 1 { "star" } else { "stars" }) }).clicked() { rate = Some(n); ui.close(); } });
                    ui.separator();
                    if core.linked(&f.id) { b(ui, "Separate drums and piano file", Act::Unlink(f.id.clone())); }
                    else if let [x, y] = &ids[..] { b(ui, "Link as one song", Act::Link(x.clone(), y.clone())); }
                    b(ui, "Reset song settings", Act::Fresh(ids.clone()));
                    if ids.len() == 1 { b(ui, "Rename", Act::Rename(f.id.clone())); b(ui, "Show in folder", Act::Show(f.path.clone())); }
                    b(ui, "Delete", Act::Delete(ids.clone()));
                    if let Some(n) = rate { todo = Some(Do::Rate(ids.clone(), n)); }
                });
            } });
        });
        if shown.is_empty() {
            let text = if !want.is_empty() { "No song has this name." } else { match view {
                View::Favorites => "No favorites yet. Click the star next to a song.", View::List(_) => "This playlist is empty. Drag songs onto it, or put files into its folder.", View::Best => "Right-click a song to rate it.",
                View::Queue => "Nothing is queued. Right-click a song and choose Play next.", View::Recent | View::Most => "Play something first.", View::All => "No songs yet. Drop files here to add them.", View::Smart(_) => "Nothing here in this mode. Try Both at the top.", _ => "Nothing fits here." } };
            let g = ui.painter().layout(text.into(), font(13.0), sk().dim, list.width() - 50.0); ui.painter().galley(list.center() - g.size() / 2.0, g, sk().dim);
        }
        if let (Some(ids), Some(at), true) = (self.drag.clone(), drop_at, ui.input(|i| i.pointer.any_released())) {
            match view {
                View::List(l) => core.add_to_list(l, &ids, Some(at)),
                View::Queue => { let before = core.next[..at.min(core.next.len())].iter().filter(|n| !ids.contains(n)).count(); core.next.retain(|n| !ids.contains(n)); core.next.splice(before..before, ids); }
                _ => {}
            }
        }
        match todo {
            Some(Do::Star(id)) => core.toggle_favorite(&id),
            Some(Do::Rate(ids, n)) => { for id in ids { core.library.songs.entry(id).or_default().stars = n; } core.save_soon(); }
            Some(Do::Pick(i, play)) => {
                let f = shown[i].clone();
                if current.as_ref() != Some(&f.id) || core.job != Job::Song { core.select(f); }
                // Choosing another song while one plays carries on with the new one
                if self.page != Page::Songs { self.go(Page::Songs, core); }
                if (play || playing) && !core.player.running() { if !playing { core.preview = false; } core.start(); }
            }
            Some(Do::Menu(a)) => match a {
                Act::Cat(ids, c) => core.smart_move(&ids, c),
                Act::NewCat(ids) => self.ask = Some(Ask { title: "New category", text: String::new(), what: AskFor::Smart(ids), fresh: true }),
                Act::Next(ids, first) => core.play_next(&ids, first),
                Act::List(l, ids) => { core.add_to_list(l, &ids, None); let n = core.library.lists[l].name.clone(); core.tell(format!("Added to {n}"), false); }
                Act::NewList(ids) => self.ask = Some(Ask { title: "New playlist", text: core.library.free_list_name(&core.songs(), "Playlist", None), what: AskFor::NewList(ids), fresh: true }),
                Act::Leave(ids) => if let View::List(l) = view { core.remove_from_list(l, &ids); },
                Act::Rename(id) => { let n = shown.iter().find(|f| f.id == id).map_or(String::new(), |f| f.name.clone()); self.ask = Some(Ask { title: "Rename song", text: n, what: AskFor::RenameSong(id), fresh: true }); }
                Act::Delete(ids) => { self.chosen.clear(); core.delete_songs(&ids); }
                Act::Link(a, b) => { core.link_songs(&a, &b); self.chosen.clear(); }
                Act::Unlink(id) => core.unlink(&id),
                Act::Show(p) => show_file(&p),
                Act::Star(ids) => { let on = ids.first().is_some_and(|i| core.library.favorites.contains(i)); for i in ids { if core.library.favorites.contains(&i) == on { core.toggle_favorite(&i); } } }
                Act::Fresh(ids) => { for i in &ids { if let Some(p) = core.library.songs.get_mut(i) { p.speed = 100; p.pitch = 0; p.sound = Sound::default(); p.part = None; p.marks.clear(); } } core.tune(|_| {}); core.tell("Back to normal", false); }
            },
            None => {}
        }
    }
    fn dragging(&mut self, ui: &Ui, core: &Core) {
        let Some(ids) = &self.drag else { return };
        if !ui.input(|i| i.pointer.any_down()) { self.drag = None; return; }
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        let Some(at) = ui.input(|i| i.pointer.hover_pos()) else { return };
        let p = ui.ctx().layer_painter(LayerId::new(Order::Tooltip, Id::new("ghost")));
        let text = if ids.len() == 1 { core.find(&ids[0]).map_or(String::new(), |f| f.name.clone()) } else { format!("{} songs", ids.len()) };
        let g = cut(&p, &text, font(12.5), sk().text, 220.0);
        let r = Rect::from_min_size(at + vec2(14.0, 6.0), g.size() + vec2(14.0, 8.0));
        p.rect_filled(r, 9.0, Color32::from_gray(92));
        p.galley(r.min + vec2(7.0, 4.0), g, sk().text);
    }

    // ---- right: how the song is played
    fn sound(&mut self, ui: &mut Ui, r: Rect, core: &mut Core, theme: Look) {
        ui.painter().rect_filled(r, 14.0, sk().panel);
        let prefs = core.now_prefs();
        let mut s: Sound = prefs.sound.clone();
        let mut h = core.settings.human.clone();
        let (s0, h0) = (s.clone(), h.clone());
        let drums = core.is_drums();
        let inner = r.shrink2(vec2(0.0, 8.0));
        ui.scope_builder(UiBuilder::new().max_rect(inner), |ui| {
            ui.set_clip_rect(inner);
            ui.spacing_mut().item_spacing.y = 8.0;
            ScrollArea::vertical().id_salt("sound").auto_shrink([false, false]).show(ui, |ui| {
                let wide = ui.available_width();
                let row = |ui: &mut Ui, h: f32| { let (q, _) = ui.allocate_exact_size(vec2(wide, h), Sense::hover()); q.shrink2(vec2(14.0, 0.0)) };
                let bar = |ui: &mut Ui, name: &str, v: &mut u32| {
                    let q = row(ui, 24.0);
                    ui.painter().text(q.left_center(), Align2::LEFT_CENTER, name, font(13.0), sk().text);
                    if let (Some(n), _) = slider(ui, Rect::from_min_max(pos2(q.left() + 78.0, q.top()), pos2(q.right() - 34.0, q.bottom())), name, *v as f32, 0.0, 100.0, theme.1) { *v = n.round() as u32; }
                    ui.painter().text(q.right_center(), Align2::RIGHT_CENTER, *v, font(12.0), sk().dim);
                };
                // A part that opens and closes softly
                fn fold(ui: &mut Ui, id: &str, name: &str, wide: f32, body: impl FnOnce(&mut Ui)) {
                    let mut state = collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), Id::new(("fold", id)), matches!(id, "human" | "drums" | "piano" | "fx"));
                    let (q, res) = ui.allocate_exact_size(vec2(wide, 30.0), Sense::click());
                    res.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, name));
                    if res.clicked() { state.toggle(ui); }
                    let t = state.openness(ui.ctx());
                    let p = ui.painter();
                    p.rect_filled(q.shrink2(vec2(6.0, 0.0)), 9.0, fade(sk().raised, flow(ui.ctx(), ("fold", id), on(res.hovered()), 16.0)));
                    p.text(q.left_center() + vec2(14.0, 0.0), Align2::LEFT_CENTER, name, bold(13.5), sk().text);
                    let c = q.right_center() - vec2(20.0, 0.0);
                    p.add(Shape::line([vec2(-2.0, -4.0), vec2(2.0, 0.0), vec2(-2.0, 4.0)].iter().map(|v| c + emath::Rot2::from_angle(t * std::f32::consts::FRAC_PI_2) * *v).collect(), Stroke::new(1.8, sk().dim)));
                    state.show_body_unindented(ui, |ui| { ui.multiply_opacity(t); body(ui); ui.add_space(4.0); });
                }

                if !drums {
                    let q = row(ui, 28.0);
                    ui.painter().text(q.left_center(), Align2::LEFT_CENTER, "Pitch", font(13.0), sk().text);
                    if button(ui, Rect::from_min_size(q.min + vec2(78.0, 0.0), vec2(40.0, 28.0)), "lower", None, "-", None, "One step lower") { core.tune(|p| p.pitch -= 1); }
                    if button(ui, Rect::from_min_size(pos2(q.right() - 40.0, q.top()), vec2(40.0, 28.0)), "higher", None, "+", None, "One step higher") { core.tune(|p| p.pitch += 1); }
                    ui.painter().text(pos2(q.left() + 78.0 + (q.width() - 78.0) / 2.0, q.center().y), Align2::CENTER_CENTER, if prefs.pitch == 0 { "0".into() } else { format!("{:+}", prefs.pitch) }, bold(13.0), sk().text);
                }
                fold(ui, "human", "Humanoid", wide, |ui| {
                    let q = row(ui, 24.0);
                    if toggle(ui, q.min, "human-on", "Play like a person", h.on, theme.1).0 { h.on = !h.on; }
                    let q = row(ui, 30.0);
                    let now = human::PLAYERS.iter().position(|p| p.1 == [h.timing, h.drift, h.roll, h.touch, h.mistakes]).unwrap_or(9);
                    if let Some(i) = segment(ui, q, "player", &["Pro", "Live", "Relaxed", "Beginner"], now, theme) { let v = human::PLAYERS[i].1; h = human::Human { on: true, timing: v[0], drift: v[1], roll: v[2], touch: v[3], mistakes: v[4] }; }
                    bar(ui, "Timing", &mut h.timing);
                    bar(ui, "Tempo", &mut h.drift);
                    if !drums { bar(ui, "Chords", &mut h.roll); }
                    bar(ui, "Touch", &mut h.touch);
                    bar(ui, "Mistakes", &mut h.mistakes);
                });
                if drums { fold(ui, "drums", "Drums", wide, |ui| {
                    let made = core.raw.as_ref().is_some_and(|r| !r.has_drums());
                    let names: Vec<&str> = STYLES.iter().enumerate().map(|(i, n)| if i == 0 && made { "Made from the melody" } else { n }).collect();
                    ui.horizontal(|ui| { ui.add_space(14.0); ComboBox::from_id_salt("style").width(wide - 28.0).selected_text(names[s.style.min(4) as usize]).show_ui(ui, |ui| for (i, n) in names.iter().enumerate() { ui.selectable_value(&mut s.style, i as u8, *n); }); });
                    let q = row(ui, 30.0);
                    if let Some(i) = segment(ui, q, "fills", &["No fills", "Every 8", "Every 4"], match s.fills { 0 => 0, 8 => 1, _ => 2 }, theme) { s.fills = [0, 8, 4][i]; }
                    for d in [KICK, SNARE, HIHAT, CRASH, RIDE, TOM1, TOM2, FLOOR] {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            let (q, _) = ui.allocate_exact_size(vec2(142.0, 24.0), Sense::hover());
                            if toggle(ui, q.min + vec2(14.0, 0.0), &format!("mute{d}"), DRUM_NAMES[d as usize], s.muted >> d & 1 == 0, DRUM_COLORS[d as usize]).0 { s.muted ^= 1 << d; }
                            let to = &mut s.swap[d as usize];
                            ComboBox::from_id_salt(("swap", d)).width(wide - 156.0).selected_text(if *to == d { "stays".into() } else { format!("to {}", DRUM_NAMES[*to as usize % 8]) }).show_ui(ui, |ui| for o in 0..8u8 { ui.selectable_value(to, o, if o == d { "stays" } else { DRUM_NAMES[o as usize] }); });
                        });
                    }
                }); } else { fold(ui, "piano", "Piano", wide, |ui| {
                    let q = row(ui, 30.0);
                    if let Some(i) = segment(ui, q, "part", &["All", "Melody", "Chords"], s.part.min(2) as usize, theme) { s.part = i as u8; }
                    let q = row(ui, 30.0);
                    if let Some(i) = segment(ui, q, "hand", &["Both hands", "Left", "Right"], s.hand.min(2) as usize, theme) { s.hand = i as u8; }
                    let q = row(ui, 30.0);
                    if let Some(i) = segment(ui, q, "double", &["Plain", "Low octave", "High octave"], s.double.min(2) as usize, theme) { s.double = i as u8; }
                    for (id, name, v) in [("arp", "Break up chords", &mut s.arp), ("best", "Best pitch for this piano", &mut s.best_pitch), ("mirror", "Upside down", &mut s.mirror)] { let q = row(ui, 24.0); if toggle(ui, q.min, id, name, *v, theme.1).0 { *v = !*v; } }
                }); }
                if !s.fx.is_empty() { fold(ui, "fx", "Effects", wide, |ui| {
                    let mut gone = None;
                    for (id, v) in s.fx.iter_mut() {
                        let Some(f) = fx::find(id) else { continue };
                        let q = row(ui, 24.0);
                        say(ui.painter(), q.left(), q, f.name, font(13.0), sk().text, 104.0);
                        let k = self.fx_drag.as_ref().filter(|d| d.0 == *id).map_or(*v as f32, |d| d.1);
                        let (new, done) = slider(ui, Rect::from_min_max(pos2(q.left() + 110.0, q.top()), pos2(q.right() - 28.0, q.bottom())), &format!("fxp-{id}"), k, 1.0, 100.0, theme.1);
                        if let Some(n) = new { self.fx_drag = Some((id.clone(), n)); }
                        if done { if let Some(d) = self.fx_drag.take() { *v = d.1.round().clamp(1.0, 100.0) as u8; } }
                        if dot(ui, q.right_center() - vec2(6.0, 0.0), &format!("fxx-{id}"), Icon::Close, 4.0, sk().dim, "Remove").clicked() { gone = Some(id.clone()); }
                    }
                    if let Some(g) = gone { s.fx.remove(&g); }
                }); }
                fold(ui, "rhythm", "Rhythm", wide, |ui| {
                    let q = row(ui, 24.0);
                    if toggle(ui, q.min, "fix", "Straighten the rhythm", s.fix, theme.1).0 { s.fix = !s.fix; }
                    let mut swing = s.swing as u32;
                    bar(ui, "Swing", &mut swing);
                    s.swing = swing as u8;
                });
                fold(ui, "loop", "Loop and marks", wide, |ui| {
                    let mut three = |ui: &mut Ui, names: [(&str, &str); 3]| { let q = row(ui, 30.0); let w = (q.width() - 12.0) / 3.0; let mut hit = None; for (i, (n, tip)) in names.iter().enumerate() { if button(ui, Rect::from_min_size(q.min + vec2((w + 6.0) * i as f32, 0.0), vec2(w, 30.0)), n, None, n, None, tip) { hit = Some(i); } } hit };
                    match three(ui, [("From here", ""), ("To here", ""), ("Whole", "Play the whole song again")]) { Some(0) => core.set_part(false), Some(1) => core.set_part(true), Some(_) => core.clear_part(), None => {} }
                    match three(ui, [("Mark", "Sets a mark here, or removes it"), ("Next mark", ""), ("In sync", "For bands: everyone who presses this starts at the same moment, by the clock of the PC")]) { Some(0) => core.mark(), Some(1) => core.next_mark(), Some(_) => core.start_in_sync(), None => {} }
                    let q = row(ui, 24.0);
                    let t = core.settings.trainer;
                    if toggle(ui, q.min, "trainer", "Loop gets faster up to 100%", t, theme.1).0 { core.settings.trainer = !t; core.save_soon(); }
                });
                let parts: Vec<_> = core.parts.iter().filter(|p| drums || p.id.1 != 9).cloned().collect();
                if parts.len() > 1 { fold(ui, "parts", "Instruments", wide, |ui| for t in &parts {
                    let on = !s.off.contains(&t.id);
                    let q = row(ui, 24.0);
                    let mut name: String = t.name.chars().take(23).collect();
                    if name.len() < t.name.len() { name += "..."; }
                    let id = format!("track{:?}", t.id);
                    if toggle(ui, q.min, &id, &name, on, theme.1).0 { if on { s.off.push(t.id) } else { s.off.retain(|o| *o != t.id) } }
                    if ui.interact(q, Id::new((id, "solo")), Sense::hover()).contains_pointer() && ui.input(|i| i.pointer.secondary_clicked()) {
                        let solo: Vec<_> = parts.iter().map(|p| p.id).filter(|p| *p != t.id).collect();
                        s.off = if s.off.len() == solo.len() && on { vec![] } else { solo };
                    }
                }); }
                let q = row(ui, 32.0);
                if button(ui, q, "sound-reset", None, "Reset this song", None, "") { s = Sound { difficulty: s.difficulty, ..Default::default() }; }
            });
        });
        if s != s0 { core.tune(|p| p.sound = s); }
        if h != h0 { core.change(|x| x.human = h); }
    }

    // ---- on top of the stage
    fn words(&self, ui: &Ui, r: Rect, core: &Core) {
        if core.words.is_empty() || core.practice.is_some() || core.settings.squeeze { return; }
        let t = core.now() * core.now_prefs().speed as f64 / 100.0;
        let i = core.words.partition_point(|w| w.0 <= t + 0.3);
        let p = ui.painter().with_clip_rect(r);
        for (n, off, f, c) in [(i.checked_sub(1), 24.0, bold(20.0), Color32::WHITE), (Some(i), 50.0, font(14.0), FAINT)] {
            let Some(w) = n.and_then(|n| core.words.get(n)) else { continue };
            if n < Some(i) && t > w.1 + 6.0 { continue; }
            let g = cut(&p, &w.2, f, c, r.width() - 40.0);
            let q = Rect::from_center_size(pos2(r.center().x, r.top() + off), g.size() + vec2(16.0, 4.0));
            p.rect_filled(q, 8.0, Color32::from_black_alpha(120));
            p.galley(q.min + vec2(8.0, 2.0), g, c);
        }
    }
    fn practice_bar(&mut self, ui: &mut Ui, r: Rect, core: &mut Core, theme: Look) {
        let record = core.now_prefs().record;
        let Some(q) = &mut core.practice else { return };
        let p = ui.painter().with_clip_rect(r);
        let t = Rect::from_min_size(r.min, vec2(r.width(), 34.0));
        p.rect_filled(t, 10.0, Color32::from_black_alpha(130));
        let mut x = say(&p, t.left() + 10.0, t, &format!("{} points", q.points), bold(16.0), SOFT, 200.0) + 18.0;
        for s in [format!("{} in a row", q.combo), format!("{:.0}% right", q.accuracy()), format!("Record {record}")] { x = say(&p, x, t, &s, font(13.0), FAINT, 160.0) + 16.0; }
        let (wait, running, done) = (q.wait, q.running, q.done);
        let word = q.word;
        let mut again = None;
        let b = |i: f32, w: f32| Rect::from_min_size(pos2(r.right() - i, r.top() + 6.0), vec2(w, 22.0));
        if button(ui, b(58.0, 50.0), "pr-end", None, "End", None, "") { let v = core.now_prefs().speed; core.stop(); core.tune(|x| x.speed = v); return; }
        if button(ui, b(118.0, 56.0), "pr-again", None, "Again", None, "") { again = Some(wait); }
        if button(ui, b(182.0, 60.0), "pr-pause", None, if running { "Pause" } else { "Go on" }, None, "") { if let Some(q) = &mut core.practice { q.running = !running; } }
        if button(ui, b(278.0, 92.0), "pr-wait", None, "Wait for me", wait.then_some(theme.1), "The song stops until you hit the right key") { again = Some(!wait); }
        if word.1.elapsed().as_secs_f32() < 0.6 && !word.0.is_empty() && !done {
            let c = match word.0 { "Perfect" => theme.1, "Good" => SOFT, _ => WARN };
            p.text(pos2(r.center().x, r.top() + 70.0), Align2::CENTER_CENTER, word.0, bold(24.0), fade(c, 1.0 - word.1.elapsed().as_secs_f32() / 0.6));
        }
        if let (true, Some(q)) = (done, &core.practice) {
            let c = Rect::from_center_size(r.center(), vec2(300.0, 128.0));
            p.rect_filled(c, 14.0, sk().pop);
            let grade = match q.accuracy() as u32 { 97.. => "S", 90..=96 => "A", 78..=89 => "B", 60..=77 => "C", _ => "D" };
            p.text(c.left_center() + vec2(52.0, 0.0), Align2::CENTER_CENTER, grade, bold(64.0), sk().text);
            for (i, s) in [format!("{} points", q.points), format!("{} perfect, {} good", q.perfect, q.good), format!("{} missed, {} wrong", q.missed, q.wrong), format!("Best row: {}", q.best_combo)].iter().enumerate() { p.text(c.left_top() + vec2(108.0, 26.0 + 25.0 * i as f32), Align2::LEFT_CENTER, s, if i == 0 { bold(15.0) } else { font(13.0) }, sk().text); }
        }
        if let Some(w) = again { core.practise(w); }
    }

    // ---- the smart sorter
    fn smart_page(&mut self, ui: &mut Ui, r: Rect, core: &mut Core, theme: Look) {
        let known = core.smart.facts.0 + core.smart.facts.1;
        let dots = |n: usize| { let s = n.to_string(); s.bytes().rev().collect::<Vec<_>>().chunks(3).map(|c| c.iter().map(|b| *b as char).collect::<String>()).collect::<Vec<_>>().join(",").chars().rev().collect::<String>() };
        let text = match (&core.smart.fetching, &core.smart.busy) {
            (_, Some((a, b, n))) => format!("{a} of {b}: {n}"),
            (Some((a, b)), _) => format!("Downloading knowledge from Wikidata, part {} of {b}", a + 1),
            _ if known == 0 => "Getting ready".into(),
            _ => format!("{} songs, 100 checks each, {} facts known", core.smart.verdicts.len(), dots(known)) };
        self.page_head(ui, r, "Smart sorter", &text, core);
        let bar = Rect::from_min_size(r.min + vec2(0.0, 38.0), vec2(r.width(), 5.0));
        let part = match (&core.smart.busy, &core.smart.fetching) { (Some((a, b, _)), _) => *a as f32 / (*b).max(1) as f32, (_, Some((a, b))) => *a as f32 / *b as f32, _ => 1.0 };
        ui.painter().rect_filled(bar, 3.0, sk().raised);
        let w = flow(ui.ctx(), "smartpage", part, 8.0);
        ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * w, 5.0)), 3.0, theme.1);
        let y = r.top() + 56.0;
        let mut x = r.left();
        let mut slot = |w: f32| { let q = Rect::from_min_size(pos2(x, y), vec2(w, 32.0)); x += w + 7.0; q };
        if button(ui, slot(104.0), "smart-again", None, "Sort again", None, "Also searches the internet again") { core.smart.again = true; core.smart.want += 1; }
        if button(ui, slot(150.0), "smart-know", None, if core.smart.fetching.is_some() { "Downloading" } else { "Update knowledge" }, None, "Downloads characters, games, films and songs from Wikidata. Takes about 15 minutes in the background.") && core.smart.fetching.is_none() { core.smart.fetch = true; }
        if button(ui, slot(124.0), "smart-keep", None, "Make playlists", None, "Turns every category with two or more songs into a real playlist") { core.smart_keep(None); }
        let q = slot(10.0);
        let on = core.settings.smart_online;
        if toggle(ui, pos2(q.left() + 6.0, y + 4.0), "smart-online", "Search online", on, theme.1).0 { core.settings.smart_online = !on; core.save_soon(); }
        if core.smart.offline && on { say(ui.painter(), q.left() + 150.0, Rect::from_min_size(q.min, vec2(10.0, 32.0)), "No connection, trying again soon", font(12.0), WARN, 220.0); }
        let list = Rect::from_min_max(pos2(r.left(), y + 44.0), r.max);
        let rows: Vec<(String, String)> = core.smart.cats.iter().flat_map(|c| c.songs.iter()).scan(std::collections::HashSet::new(), |s, i| Some(s.insert(i.clone()).then(|| i.clone()))).flatten().filter_map(|i| core.find(&i).map(|f| (f.id.clone(), f.name.clone()))).collect();
        let mut pick = None;
        ui.scope_builder(UiBuilder::new().max_rect(list), |ui| {
            ui.set_clip_rect(list);
            ui.spacing_mut().item_spacing.y = 0.0;
            ScrollArea::vertical().id_salt("smart").auto_shrink([false, false]).show_rows(ui, 46.0, rows.len(), |ui, range| for (id, name) in &rows[range] {
                let (q, res) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::click());
                let over = flow(ui.ctx(), ("sm", id), on01(res.hovered()), 16.0);
                let p = ui.painter().clone();
                p.rect_filled(q.shrink2(vec2(0.0, 1.0)), 10.0, fade(sk().raised, over));
                let v = core.smart.verdicts.get(id).cloned().unwrap_or_default();
                let col = q.left() + q.width() * 0.4;
                let line = |a: f32| Rect::from_min_size(pos2(q.left(), q.top() + a), vec2(q.width(), 20.0));
                say(&p, q.left() + 10.0, line(5.0), name, bold(13.0), sk().text, q.width() * 0.4 - 20.0);
                say(&p, q.left() + 10.0, line(23.0), &format!("{} of 100 checks found something{}", v.found, if v.online { ", searched online" } else { "" }), font(11.0), sk().dim, q.width() * 0.4 - 20.0);
                let mut x = col;
                if v.hits.is_empty() { say(&p, x, line(5.0), smart_word(core, id), font(13.0), sk().dim, 200.0); }
                for h in &v.hits { p.circle_filled(pos2(x + 5.0, q.top() + 15.0), 4.5, kind_color(h.kind)); x = say(&p, x + 15.0, line(5.0), &h.cat, bold(13.0), sk().text, q.right() - x - 90.0) + 16.0; }
                if let Some(h) = v.hits.first() {
                    say(&p, col, line(23.0), &h.why, font(11.0), sk().dim, q.right() - col - 80.0);
                    let t = flow(ui.ctx(), ("sure", id), v.sure(), 9.0);
                    p.text(pos2(q.right() - 10.0, q.top() + 15.0), Align2::RIGHT_CENTER, format!("{:.0}%", t * 100.0), bold(12.5), sk().text);
                    let b = Rect::from_min_size(pos2(q.right() - 64.0, q.top() + 30.0), vec2(54.0, 4.0));
                    p.rect_filled(b, 2.0, sk().raised);
                    p.rect_filled(Rect::from_min_size(b.min, vec2(54.0 * t, 4.0)), 2.0, theme.1);
                }
                if res.clicked() { pick = Some(id.clone()); }
            });
        });
        if let Some(f) = pick.and_then(|i| core.find(&i).cloned()) { core.select(f); self.follow(core); }
    }

    // ---- statistics
    fn stats(&mut self, ui: &mut Ui, r: Rect, core: &mut Core, theme: Look) {
        let s = core.library.stats.clone();
        let p = ui.painter().clone();
        let hours = |t: f64| if t >= 3600.0 { format!("{:.1} h", t / 3600.0) } else { format!("{:.0} min", t / 60.0) };
        let mut x = r.left();
        let r = Rect::from_min_max(r.min + vec2(0.0, 38.0), r.max);
        p.text(r.min - vec2(0.0, 38.0), Align2::LEFT_TOP, "Statistics", bold(20.0), sk().text);
        for (v, n) in [(hours(s.seconds), "played"), (s.songs.to_string(), "songs finished"), (s.notes.to_string(), "notes"), (s.days.len().to_string(), "days"), (s.practice.to_string(), "practice rounds"), (s.best_combo.to_string(), "best row")] {
            p.text(pos2(x, r.top()), Align2::LEFT_TOP, v, bold(22.0), sk().text);
            p.text(pos2(x, r.top() + 29.0), Align2::LEFT_TOP, n, font(12.0), sk().dim);
            x += (r.width() / 6.0).min(170.0);
        }
        // The last 30 days
        let chart = Rect::from_min_size(r.min + vec2(0.0, 66.0), vec2(r.width(), 130.0));
        p.rect_filled(chart, 12.0, sk().sunk);
        let day = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86400);
        let v: Vec<f64> = (0..30).map(|i| *s.days.get(&(day - 29 + i)).unwrap_or(&0.0) / 60.0).collect();
        let top = v.iter().copied().fold(10.0, f64::max);
        let inner = chart.shrink2(vec2(10.0, 0.0));
        let w = inner.width() / 30.0;
        for (i, m) in v.iter().enumerate() {
            let q = Rect::from_min_max(pos2(inner.left() + w * i as f32 + 2.0, chart.bottom() - 20.0 - (chart.height() - 44.0) * (m / top) as f32), pos2(inner.left() + w * (i + 1) as f32 - 2.0, chart.bottom() - 20.0));
            if *m > 0.0 { p.rect_filled(q, 3.0, theme.1); }
            if ui.interact(Rect::from_x_y_ranges(q.x_range(), chart.y_range()), Id::new(("day", i)), Sense::hover()).hovered() { p.text(pos2(q.center().x, q.top() - 9.0), Align2::CENTER_CENTER, format!("{m:.0} min"), font(11.0), sk().text); }
        }
        p.text(chart.left_bottom() + vec2(10.0, -10.0), Align2::LEFT_CENTER, "30 days ago", font(11.0), sk().dim);
        p.text(chart.right_bottom() + vec2(-10.0, -10.0), Align2::RIGHT_CENTER, "today", font(11.0), sk().dim);
        p.text(chart.left_top() + vec2(10.0, 11.0), Align2::LEFT_CENTER, format!("Minutes per day, up to {top:.0}"), font(11.0), sk().dim);
        let y = chart.bottom() + 16.0;
        let half = r.width() * 0.5 - 10.0;
        p.text(pos2(r.left(), y), Align2::LEFT_TOP, "Goals", bold(14.0), sk().text);
        for (i, (name, text)) in Core::GOALS.iter().enumerate() {
            let q = Rect::from_min_size(pos2(r.left(), y + 24.0 + 21.0 * i as f32), vec2(half, 20.0));
            if q.bottom() > r.bottom() { break; }
            let ok = s.done.iter().any(|d| d == name);
            let b = Rect::from_min_size(q.min + vec2(0.0, 4.0), vec2(12.0, 12.0));
            p.circle_filled(b.center(), 5.0, if ok { theme.1 } else { sk().raised });
            say(&p, q.left() + 20.0, q, name, if ok { bold(12.5) } else { font(12.5) }, if ok { sk().text } else { sk().dim }, 120.0);
            say(&p, q.left() + 140.0, q, text, font(12.5), sk().dim, half - 140.0);
        }
        let x = r.left() + half + 20.0;
        p.text(pos2(x, y), Align2::LEFT_TOP, "Most played", bold(14.0), sk().text);
        for (i, f) in core.list(View::Most).iter().take(14).enumerate() {
            let q = Rect::from_min_size(pos2(x, y + 24.0 + 21.0 * i as f32), vec2(half, 20.0));
            if q.bottom() > r.bottom() { break; }
            say(&p, x, q, &core.prefs(&f.id).plays.to_string(), bold(12.5), sk().text, 30.0);
            say(&p, x + 34.0, q, &f.name, font(12.5), sk().text, half - 40.0);
        }
    }

    // ---- settings
    fn settings(&mut self, ui: &mut Ui, r: Rect, core: &mut Core, theme: Look) {
        self.was_capturing = core.capturing.is_some();
        ui.painter().text(r.min, Align2::LEFT_TOP, "Settings", bold(20.0), sk().text);
        if let Some(i) = segment(ui, Rect::from_min_size(r.min + vec2(0.0, 40.0), vec2(r.width().min(640.0), 34.0)), "tab", &["Keys", "Game", "Playing", "Look", "Phone and files", "Options"], self.tab, theme) { self.tab = i; self.turned = Instant::now(); }
        let r = Rect::from_min_max(r.min + vec2(0.0, 80.0), r.max);
        ui.scope_builder(UiBuilder::new().max_rect(r), |ui| {
            ui.set_clip_rect(r.expand(4.0));
            ui.spacing_mut().item_spacing.y = 9.0;
            ScrollArea::vertical().id_salt(("settings", self.tab)).auto_shrink([false, false]).show(ui, |ui| {
                let wide = (ui.available_width() - 8.0).min(900.0);
                let head = |ui: &mut Ui, t: &str, hint: &str| { ui.add_space(6.0); let (q, _) = ui.allocate_exact_size(vec2(wide, 32.0), Sense::hover()); let x = say(ui.painter(), q.left(), q, t, bold(15.0), sk().text, 300.0); say(ui.painter(), x + 12.0, q, hint, font(12.5), sk().dim, wide - 200.0); };
                let row = |ui: &mut Ui, h: f32| ui.allocate_exact_size(vec2(wide, h), Sense::hover()).0;
                let hint = if !self.hears { "Windows didn't let the app listen for hotkeys. Restarting it may help.".to_string() } else if core.capturing.is_some() { "Press any key, or a combination like Ctrl + P. Esc cancels.".into() }
                    else if core.note.is_empty() { "Click one, then press any key. Right-click removes it.".into() } else { core.note.clone() };
                let number = |ui: &mut Ui, name: &str, help: &str, v: f32, lo: f32, hi: f32, show: String| {
                    let q = row(ui, 26.0);
                    say(ui.painter(), q.left(), q, name, font(12.5), sk().text, 150.0);
                    let out = slider(ui, Rect::from_min_size(q.min + vec2(150.0, 0.0), vec2(190.0, 26.0)), name, v, lo, hi, theme.1);
                    say(ui.painter(), q.left() + 350.0, q, &show, bold(12.5), sk().text, 80.0);
                    say(ui.painter(), q.left() + 432.0, q, help, font(12.0), sk().dim, wide - 440.0);
                    out
                };
                let note_name = |n: u8| format!("{}{}", ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"][n as usize % 12], n as i32 / 12 - 1);
                let s = core.settings.clone();
                if self.tab == 5 { self.options(ui, wide, core, theme); }
                if self.tab == 0 {
                head(ui, "Hotkeys", &hint);
                let w = wide / 4.0;
                for line in 0..ACTIONS.len().div_ceil(4) {
                    let q = row(ui, 32.0);
                    for k in 0..4 {
                        let i = line * 4 + k;
                        let Some(name) = ACTIONS.get(i) else { break };
                        let b = Rect::from_min_size(q.min + vec2(w * k as f32, 0.0), vec2(w - 6.0, 32.0));
                        let on = core.capturing == Some(Capture::Action(i));
                        let res = ui.interact(b, Id::new(("hotkey", i)), Sense::click());
                        res.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, *name));
                        let p = ui.painter();
                        p.rect_filled(b, 9.0, mix(mix(sk().raised, sk().hover, flow(ui.ctx(), (res.id, 1), on01(res.hovered()), 16.0)), theme.1, flow(ui.ctx(), (res.id, 2), on01(on), 16.0)));
                        let ink = if on { INK } else { sk().text };
                        let label = if on { "press a key".into() } else { core.settings.hot[i].as_ref().map_or(String::new(), |h| h.label()) };
                        let g = cut(p, &label, bold(12.0), ink, 110.0);
                        let gw = g.size().x;
                        p.galley(pos2(b.right() - 8.0 - gw, b.center().y - g.size().y / 2.0), g, ink);
                        say(p, b.left() + 8.0, b, name, font(12.0), ink, b.width() - gw - 22.0);
                        if res.clicked() { core.capturing = if on { None } else { Some(Capture::Action(i)) }; core.note.clear(); }
                        if res.secondary_clicked() { core.settings.hot[i] = None; core.capturing = None; core.save_soon(); }
                    }
                }
                head(ui, "Drum keys", "Click one, then type a letter or number.");
                let q = row(ui, 32.0);
                let w = wide / 8.0;
                for i in 0..8 {
                    let b = Rect::from_min_size(q.min + vec2(w * i as f32, 0.0), vec2(w - 6.0, 32.0));
                    let res = ui.interact(b, Id::new(("drum", i)), Sense::click());
                    res.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, DRUM_NAMES[i]));
                    if res.clicked() { res.request_focus(); core.capturing = None; }
                    let on = res.has_focus();
                    let p = ui.painter();
                    p.rect_filled(b, 9.0, mix(mix(sk().raised, sk().hover, flow(ui.ctx(), (res.id, 1), on01(res.hovered()), 16.0)), theme.1, flow(ui.ctx(), (res.id, 2), on01(on), 16.0)));
                    let ink = if on { INK } else { sk().text };
                    say(p, b.left() + 7.0, b, if b.width() < 82.0 { DRUM_NAMES[i].trim_end_matches(" tom") } else { DRUM_NAMES[i] }, font(12.0), ink, b.width() - 26.0);
                    p.text(b.right_center() - vec2(7.0, 0.0), Align2::RIGHT_CENTER, core.settings.drum_keys[i].to_ascii_uppercase(), bold(13.0), ink);
                    if on {
                        let typed = ui.input(|i| i.events.iter().find_map(|e| match e { Event::Text(t) => t.chars().next().filter(|c| c.is_ascii_alphanumeric()), _ => None }));
                        if let Some(c) = typed {
                            let c = c.to_ascii_lowercase();
                            core.change(|s| { if let Some(o) = s.drum_keys.iter().position(|k| *k == c) { s.drum_keys[o] = s.drum_keys[i]; } s.drum_keys[i] = c; });
                            res.surrender_focus();
                        }
                    }
                }
                }
                if self.tab == 1 {
                head(ui, "The game", "Different games can have different keys and pianos. Save each as a setup.");
                let q = row(ui, 32.0);
                let mut x = q.left();
                let games: Vec<String> = core.settings.games.iter().map(|g| g.name.clone()).collect();
                for (i, name) in games.iter().enumerate() {
                    let w = ui.painter().layout_no_wrap(name.clone(), font(12.5), INK).size().x + 24.0;
                    if x + w > q.right() - 120.0 { break; }
                    let b = button_at(ui, Rect::from_min_size(pos2(x, q.top()), vec2(w, 32.0)), &format!("game{i}"), None, name, None, "Click to use it, right-click to delete it");
                    if b.clicked() { core.load_game(i); }
                    if b.secondary_clicked() { core.settings.games.remove(i); core.save_soon(); break; }
                    x += w + 5.0;
                }
                if button(ui, Rect::from_min_size(pos2(x, q.top()), vec2(112.0, 32.0)), "game-new", Some(Icon::Plus), "Save setup", None, "") { self.ask = Some(Ask { title: "Name of the game", text: String::new(), what: AskFor::Game, fresh: true }); }
                let (v, done) = number(ui, "Lowest piano key", "Notes outside the piano move into it", s.low as f32, LOW as f32, (HIGH - 12) as f32, note_name(s.low));
                if let Some(v) = v { core.settings.low = v.round() as u8; core.settings.high = core.settings.high.max(core.settings.low + 12); }
                if done { core.change(|_| {}); }
                let (v, done) = number(ui, "Highest piano key", "", s.high as f32, (LOW + 12) as f32, HIGH as f32, note_name(s.high));
                if let Some(v) = v { core.settings.high = v.round() as u8; core.settings.low = core.settings.low.min(core.settings.high - 12); }
                if done { core.change(|_| {}); }
                let (v, done) = number(ui, "Key press length", "Raise it if the game misses notes", s.hold_ms as f32, 20.0, 100.0, format!("{} ms", s.hold_ms));
                if let Some(v) = v { core.settings.hold_ms = v.round() as u32; }
                if done { core.change(|_| {}); }
                let (v, done) = number(ui, "Shift delay", "Raise it if black piano keys sound wrong", s.shift_ms as f32, 0.0, 20.0, format!("{} ms", s.shift_ms));
                if let Some(v) = v { core.settings.shift_ms = v.round() as u32; }
                if done { core.save_soon(); }
                let q = row(ui, 26.0);
                if toggle(ui, q.min, "swap", "Swap Y and Z", s.swap_yz, theme.1).0 { core.settings.swap_yz = !s.swap_yz; core.save_soon(); }

                }
                if self.tab == 2 {
                head(ui, "Playing", "");
                let (v, done) = number(ui, "Countdown", "Before a song starts in the game", s.countdown as f32, 0.0, 10.0, format!("{} s", s.countdown));
                if let Some(v) = v { core.settings.countdown = v.round() as u32; }
                if done { core.save_soon(); }
                let (v, done) = number(ui, "Pause between songs", "With Autoplay", s.gap as f32, 0.0, 15.0, format!("{} s", s.gap));
                if let Some(v) = v { core.settings.gap = v.round() as u32; }
                if done { core.save_soon(); }
                let q = row(ui, 26.0);
                let mut x = q.left();
                let (c, w) = toggle(ui, pos2(x, q.top()), "squeeze", "Shorten long silences", s.squeeze, theme.1); x += w + 24.0;
                if c { core.change(|s| s.squeeze = !s.squeeze); }
                let (c, _) = toggle(ui, pos2(x, q.top()), "ask-first", "Wait for Play before every song", s.ask_first, theme.1);
                if c { core.settings.ask_first = !s.ask_first; core.save_soon(); }

                head(ui, "Listening on this PC", "");
                let (v, done) = number(ui, "Volume", "", s.volume as f32, 0.0, 127.0, format!("{:.0}%", s.volume as f32 / 1.27));
                if let Some(v) = v { core.settings.volume = v.round() as u8; }
                if done { core.dress(); core.save_soon(); }
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(vec2(142.0, 22.0), Layout::left_to_right(Align::Center), |ui| { ui.label("Instrument"); ui.add_space(ui.available_width()); });
                    let mut n = s.program;
                    ComboBox::from_id_salt("program").width(190.0).height(360.0).selected_text(PROGRAMS.iter().find(|p| p.1 == n).map_or("Other", |p| p.0)).show_ui(ui, |ui| for (name, v) in PROGRAMS { ui.selectable_value(&mut n, v, name); });
                    if n != s.program { core.settings.program = n; core.dress(); core.save_soon(); }
                });

                }
                if self.tab == 3 {
                head(ui, "Look", "");
                let q = row(ui, 32.0);
                let names: Vec<&str> = TINTS.iter().map(|s| s.0).collect();
                if let Some(i) = segment(ui, Rect::from_min_size(q.min, vec2(wide.min(440.0), 32.0)), "skin", &names, s.skin.min(4), theme) { core.settings.skin = i; core.save_soon(); }
                let q = row(ui, 34.0);
                for (i, (name, c)) in THEMES.iter().enumerate() {
                    let at = pos2(q.left() + 16.0 + 38.0 * i as f32, q.center().y);
                    let res = ui.interact(Rect::from_center_size(at, vec2(34.0, 34.0)), Id::new(name), Sense::click());
                    res.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, *name));
                    let (sel, over) = (flow(ui.ctx(), (name, 1), on(s.color == i), 16.0), flow(ui.ctx(), (name, 2), on(res.hovered()), 16.0));
                    ui.painter().circle_filled(at, 10.0 + 1.5 * over, *c);
                    ui.painter().circle_stroke(at, 11.0 + 3.5 * sel, Stroke::new(2.0, fade(sk().text, sel)));
                    if res.on_hover_text(*name).clicked() { core.settings.color = i; core.save_soon(); }
                }
                let (v, done) = number(ui, "Glass", "How much of the desktop shines through", s.glass as f32, 0.0, 100.0, format!("{}%", s.glass));
                if let Some(v) = v { core.settings.glass = v.round() as u32; }
                if done { core.save_soon(); }
                let q = row(ui, 26.0);
                let mut x = q.left();
                for (id, name, v) in [("deep", "3D stage", s.deep), ("effects", "Sparks", s.effects), ("top", "Always on top", s.on_top)] {
                    let (c, w) = toggle(ui, pos2(x, q.top()), id, name, v, theme.1);
                    if c { match id { "deep" => core.settings.deep = !v, "effects" => core.settings.effects = !v, _ => core.settings.on_top = !v } core.save_soon(); }
                    x += w + 24.0;
                }

                }
                if self.tab == 4 {
                head(ui, "Phone remote", "Control the app from your phone in the same Wi-Fi.");
                let q = row(ui, 32.0);
                let on = self.remote.is_some();
                if button(ui, Rect::from_min_size(q.min, vec2(100.0, 32.0)), "remote", None, if on { "Switch off" } else { "Switch on" }, on.then_some(theme.1), "") {
                    if on { self.remote = None; } else {
                        let ctx = ui.ctx().clone();
                        match crate::remote::start(self.core.clone(), core.settings.secret.clone(), move || ctx.request_repaint()) { Ok(r) => self.remote = Some(r), Err(e) => core.tell(e, false) }
                    }
                }
                if let Some(m) = &self.remote {
                    say(ui.painter(), q.left() + 112.0, q, "Scan this with your phone. Windows may ask for permission first. Only share the address with people who may control your music.", font(12.0), sk().dim, wide - 120.0);
                    if self.qr.as_ref().is_none_or(|q| q.0 != m.url) { if let Ok(c) = qrcode::QrCode::new(m.url.as_bytes()) { let w = c.width(); self.qr = Some((m.url.clone(), c.to_colors().into_iter().map(|c| c == qrcode::Color::Dark).collect(), w)); } }
                    if let Some((url, dots, n)) = &self.qr {
                        let q = row(ui, 190.0);
                        let b = Rect::from_min_size(q.min, vec2(190.0, 190.0));
                        ui.painter().rect_filled(b, 10.0, Color32::WHITE);
                        let d = 174.0 / *n as f32;
                        for (i, on) in dots.iter().enumerate() { if *on { ui.painter().rect_filled(Rect::from_min_size(b.min + vec2(8.0 + (i % n) as f32 * d, 8.0 + (i / n) as f32 * d), vec2(d + 0.3, d + 0.3)), 0.0, Color32::BLACK); } }
                        ui.painter().text(q.min + vec2(206.0, 10.0), Align2::LEFT_CENTER, url, font(12.5), sk().text);
                    }
                }

                head(ui, "Files", "");
                let q = row(ui, 32.0);
                if button(ui, Rect::from_min_size(q.min, vec2(110.0, 32.0)), "backup", None, "Save backup", None, "All songs, playlists and settings in one zip") { core.save(); let f = core.backup_files(); self.save_as("Music Player backup.zip".into(), "zip", move |p| crate::load::pack(&f, p)); }
                if button(ui, Rect::from_min_size(q.min + vec2(115.0, 0.0), vec2(110.0, 32.0)), "restore", None, "Restore", None, "Adds what is missing. Nothing you have is replaced.") { self.browse(ui.ctx(), Pick::Restore); }
                if toggle(ui, q.min + vec2(245.0, 2.0), "import", "Add new songs from Downloads", s.import, theme.1).0 { core.settings.import = !s.import; core.save_soon(); }
                }
                ui.add_space(20.0);
            });
        });
    }
}

impl App {
    fn keys(&mut self, ctx: &Context, core: &mut Core, writing: bool) {
        if ctx.input(|i| i.key_pressed(Key::F11)) { self.only_stage = !self.only_stage; ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.only_stage)); }
        if self.only_stage && ctx.input(|i| i.key_pressed(Key::Escape)) { self.only_stage = false; ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false)); }
        // The modifiers of the key press itself: a quick tap can start and end between two frames
        let tap = |k: Key| ctx.input(|i| i.events.iter().any(|e| matches!(e, Event::Key { key, pressed: true, modifiers, .. } if *key == k && modifiers.ctrl)));
        if self.ask.is_none() && core.capturing.is_none() {
            if tap(Key::K) { self.go(Page::Tools, core); self.focus = true; return; }
            if tap(Key::E) { self.go(Page::Effects, core); return; }
        }
        if writing || self.ask.is_some() || core.capturing.is_some() { return; }
        let hearing = core.practice.is_some() || core.recording.is_some() || (core.job == Job::Loop && core.player.running());
        if hearing {
            let now = Instant::now();
            let pressed: Vec<NoteKey> = ctx.input(|i| i.events.iter().filter_map(|e| match e {
                Event::Key { key, physical_key, pressed, repeat: false, modifiers } if !modifiers.ctrl && !modifiers.alt => {
                    let n = physical_key.unwrap_or(*key).name();
                    (n.len() == 1 && n.as_bytes()[0].is_ascii_alphanumeric()).then(|| NoteKey { key: n.as_bytes()[0].to_ascii_lowercase(), shift: modifiers.shift, down: *pressed, at: now })
                }
                _ => None }).collect());
            for k in pressed { core.note_key(k, true); }
        }
        let press = |k: Key| ctx.input(|i| i.key_pressed(k));
        let ctrl = ctx.input(|i| i.modifiers.ctrl);
        match self.page {
            Page::Songs if press(Key::Space) && core.practice.is_none() => { let p = core.preview && core.player.running(); core.toggle(p); }
            Page::Beat if press(Key::Space) => core.beat_play(true),
            Page::Beat if tap(Key::Z) => if let Some(g) = core.beat.undo.pop() { core.beat.grid = g; core.beat_changed(false); },
            Page::Edit => {
                if press(Key::Space) { let at = core.position; core.edit_play(at, true); }
                let Some(e) = &mut core.editor else { return };
                if tap(Key::Z) { e.back(false); }
                if tap(Key::Y) { e.back(true); }
                if tap(Key::A) { e.picked.iter_mut().for_each(|p| *p = true); }
                if press(Key::Delete) || press(Key::Backspace) { remove_picked(e); }
                let name = ctx.input(|i| if i.events.iter().any(|e| matches!(e, Event::Copy)) { "Copy" } else if i.events.iter().any(|e| matches!(e, Event::Paste(_))) || ctrl && i.key_pressed(Key::B) { "Paste at the line" } else if ctrl && i.key_pressed(Key::D) { "Double" } else if i.key_pressed(Key::ArrowUp) { if ctrl { "Up an octave" } else { "Up one key" } } else if i.key_pressed(Key::ArrowDown) { if ctrl { "Down an octave" } else { "Down one key" } } else { "" });
                if let Some(i) = more::EDITS.iter().position(|x| x.name == name) { if e.picked.iter().any(|p| *p) || name.starts_with("Paste") { let (line, keys) = (core.position, core.settings.drum_keys.map(|c| c as u8)); more::edit(e, i, &mut core.clip, line, keys); } }
            }
            _ => {}
        }
        if self.page == Page::Songs && core.practice.is_none() && core.recording.is_none() { let t = core.now(); if press(Key::ArrowLeft) { core.seek(t - 5.0); } if press(Key::ArrowRight) { core.seek(t + 5.0); } }
        if !matches!(self.page, Page::Songs | Page::Edit) && press(Key::Escape) { self.go(Page::Songs, core); }
        if self.page == Page::Songs && press(Key::Delete) && !self.chosen.is_empty() { self.delete(core); }
        if ctrl && press(Key::F) { ctx.memory_mut(|m| m.request_focus(Id::new("search"))); }
        if ctrl && press(Key::Z) && self.page == Page::Songs && core.toast.as_ref().is_some_and(|t| t.undo) { core.undo(); }
    }
    fn delete(&mut self, core: &mut Core) {
        let ids = std::mem::take(&mut self.chosen);
        // In a playlist, songs only leave the playlist
        if let View::List(l) = core.view { core.remove_from_list(l, &ids); core.tell(format!("Removed {} from the playlist", if ids.len() == 1 { "1 song".into() } else { format!("{} songs", ids.len()) }), false); }
        else if core.view == View::Queue { core.next.retain(|n| !ids.contains(n)); }
        else { core.delete_songs(&ids); }
    }

    // ---- mini player
    fn resize(&mut self, ctx: &Context, core: &Core) {
        self.was_mini = core.mini;
        if core.mini {
            if let Some(r) = ctx.input(|i| i.viewport().inner_rect) { self.big = r.size(); }
            ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
            ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(vec2(380.0, 104.0)));
            ctx.send_viewport_cmd(ViewportCommand::Decorations(false));
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(380.0, 104.0)));
        } else {
            ctx.send_viewport_cmd(ViewportCommand::Decorations(true));
            ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(vec2(1120.0, 660.0)));
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(self.big.max(vec2(1120.0, 660.0))));
        }
        
        self.ask = None;
    }
    fn mini(&mut self, ui: &mut Ui, r: Rect, core: &mut Core, theme: Look) {
        let back = ui.interact(r, Id::new("mini-back"), Sense::click_and_drag());
        if back.drag_started() { ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag); }
        if back.double_clicked() { core.mini = false; }
        let p = ui.painter().clone();
        
        let part = if core.length > 0.0 { (core.now() / core.length) as f32 } else { 0.0 };
        p.rect_filled(Rect::from_min_size(r.min, vec2(r.width() * part, 4.0)), 0.0, theme.1);
        let name = core.song.as_ref().map_or(String::new(), |s| s.name.clone());
        p.galley(r.min + vec2(16.0, 14.0), cut(&p, &name, bold(15.0), sk().text, r.width() - 112.0), sk().text);
        let (t, c) = self.status(core, theme);
        p.galley(r.min + vec2(16.0, 36.0), cut(&p, &t, font(12.0), c, r.width() - 112.0), c);
        if button(ui, Rect::from_min_size(pos2(r.right() - 46.0, r.top() + 13.0), vec2(34.0, 34.0)), "mini-big", Some(Icon::Big), "", None, "Big window") { core.mini = false; }
        if let Some(s) = core.song.clone() {
            let full = core.library.favorites.contains(&s.id);
            if button(ui, Rect::from_min_size(pos2(r.right() - 86.0, r.top() + 13.0), vec2(34.0, 34.0)), "mini-star", Some(Icon::Star(full)), "", None, "Favorite") { core.toggle_favorite(&s.id); }
        }
        self.transport(ui, pos2(r.left() + 16.0, r.bottom() - 40.0), core, theme);
        p.text(pos2(r.right() - 16.0, r.bottom() - 26.0), Align2::RIGHT_CENTER, clock(core.now()), font(12.5), sk().dim);
    }
    /// The same buttons as at the top, for the mini player
    fn transport(&mut self, ui: &mut Ui, at: Pos2, core: &mut Core, theme: Look) {
        let running = core.player.running() && core.job == Job::Song;
        let busy = running && !core.preview;
        let b = |i: f32, w: f32| Rect::from_min_size(at + vec2(i, 0.0), vec2(w, 28.0));
        if button(ui, b(0.0, 34.0), "previous", Some(Icon::Previous), "", None, "") { core.step(-1, running); }
        if button(ui, b(39.0, 56.0), "play", Some(if busy { Icon::Pause } else { Icon::Play }), "", busy.then_some(theme.1), "") { core.toggle(false); }
        if button(ui, b(100.0, 34.0), "stop", Some(Icon::Stop), "", None, "") { core.stop(); }
        if button(ui, b(139.0, 34.0), "next", Some(Icon::Next), "", None, "") { core.step(1, running); }
        let human = core.settings.human.on;
        if button(ui, b(182.0, 82.0), "mini-human", None, "Humanoid", human.then_some(theme.1), "") { core.change(|s| s.human.on = !human); }
    }
}

impl App {
    fn page_head(&mut self, ui: &mut Ui, r: Rect, title: &str, text: &str, _: &mut Core) {
        let p = ui.painter();
        let g = p.text(r.min, Align2::LEFT_TOP, title, bold(20.0), sk().text);
        say(p, g.right() + 14.0, g, text, font(12.5), sk().dim, r.right() - g.right() - 20.0);
    }
    /// Play in the game, or listen here
    fn two_plays(&self, ui: &mut Ui, at: Pos2, core: &Core, job: Job, theme: Look) -> Option<bool> {
        let on = core.job == job && core.player.running();
        let mut out = None;
        let (a, b) = (on && core.preview, on && !core.preview);
        if button(ui, Rect::from_min_size(at, vec2(136.0, 44.0)), "tool-listen", Some(if a { Icon::Stop } else { Icon::Speaker }), if a { "Stop" } else { "Listen" }, Some(theme.1), "") { out = Some(true); }
        if button(ui, Rect::from_min_size(at + vec2(146.0, 0.0), vec2(136.0, 44.0)), "tool-play", Some(if b { Icon::Stop } else { Icon::Play }), if b { "Stop" } else { "In the game" }, None, "") { out = Some(false); }
        out
    }

    // ---- beat maker
    fn beat_page(&mut self, ui: &mut Ui, r: Rect, core: &mut Core, theme: Look) {
        let waiting = core.player.live.lock().unwrap().waiting;
        self.page_head(ui, r, "Beat maker", if waiting { "Now click into the game. It starts by itself." } else { "Click or drag over the boxes. You can change the beat while it plays." }, core);
        let steps = core.beat.grid.len();
        let top = r.top() + 72.0;
        let bottom = r.bottom() - 126.0;
        let area = Rect::from_min_max(pos2(r.left(), top), pos2(r.right(), bottom));
        ui.painter().rect_filled(area, 12.0, sk().panel);
        let grid = Rect::from_min_max(area.min + vec2(104.0, 26.0), area.max - vec2(14.0, 14.0));
        let (w, h) = (grid.width() / steps as f32, grid.height() / 8.0);
        let playing = core.job == Job::Beat && core.player.running() && !waiting;
        let now = if playing { (core.now() / core.beat.length() * steps as f64) as usize } else { usize::MAX };
        let res = ui.interact(grid, Id::new("beat"), Sense::click_and_drag());
        res.widget_info(|| WidgetInfo::labeled(WidgetType::Other, true, "Beat grid"));
        let p = ui.painter();
        for (y, d) in ORDER.iter().enumerate() {
            let c = DRUM_COLORS[*d as usize];
            let mid = grid.top() + h * (y as f32 + 0.5);
            p.circle_filled(pos2(area.left() + 18.0, mid), 4.0, c);
            p.text(pos2(area.left() + 30.0, mid), Align2::LEFT_CENTER, DRUM_NAMES[*d as usize], font(12.5), sk().text);
            for s in 0..steps {
                let b = Rect::from_min_size(grid.min + vec2(w * s as f32, h * y as f32), vec2(w, h)).shrink2(vec2((w * 0.09).min(3.0), 3.0));
                let on = core.beat.grid[s][*d as usize];
                let base = if s / 4 % 2 == 0 { sk().raised } else { sk().alt };
                let mut fill = if on { c } else { base };
                if s == now { fill = mix(fill, Color32::WHITE, if on { 0.5 } else { 0.14 }); }
                if res.hover_pos().is_some_and(|m| b.contains(m)) { fill = mix(fill, Color32::WHITE, 0.15); }
                p.rect_filled(b, 6.0, fill);
            }
        }
        for s in (0..steps).step_by(4) { p.text(pos2(grid.left() + w * s as f32 + 3.0, area.top() + 15.0), Align2::LEFT_CENTER, format!("{}.{}", s / 16 + 1, s / 4 % 4 + 1), font(11.0), sk().dim); }
        // A very quick click goes down and up within one picture
        let quick = res.clicked() && self.paint.is_none();
        if let (true, Some(m)) = (res.is_pointer_button_down_on() || quick, res.interact_pointer_pos()) {
            if grid.contains(m) {
                let (s, d) = (((m.x - grid.left()) / w) as usize, ORDER[(((m.y - grid.top()) / h) as usize).min(7)] as usize);
                let s = s.min(steps - 1);
                if self.paint.is_none() { let g = core.beat.grid.clone(); core.beat.undo.push(g); self.paint = Some(!core.beat.grid[s][d]); }
                let v = self.paint.unwrap();
                if core.beat.grid[s][d] != v { core.beat.grid[s][d] = v; core.beat_changed(false); }
            }
        }
        if !res.is_pointer_button_down_on() { self.paint = None; }

        let y = bottom + 14.0;
        if let Some(p) = self.two_plays(ui, pos2(r.left(), y), core, Job::Beat, theme) { core.beat_play(p); }
        if button(ui, Rect::from_min_size(pos2(r.right() - 130.0, y), vec2(130.0, 44.0)), "beat-save", Some(Icon::Plus), "Save as song", None, "") { core.beat_save(); }
        let mut x = r.left() + 300.0;
        let mut set = None;
        for (n, name) in ["Rock", "Funk", "Trap", "Random", "Clear"].iter().enumerate() {
            let w = 60.0 + if n == 3 { 14.0 } else { 0.0 };
            if x + w < r.right() - 138.0 && button(ui, Rect::from_min_size(pos2(x, y + 5.0), vec2(w, 34.0)), name, None, name, None, "") { set = Some(n); }
            x += w + 6.0;
        }
        if let Some(n) = set {
            let old = core.beat.grid.clone();
            core.beat.undo.push(old);
            const P: [[&[u8; 16]; 3]; 3] = [[b"x-x-x-x-x-x-x-x-", b"----x-------x---", b"x-------x-x-----"], [b"x-xxx-x-x-xxx-x-", b"----x--x----x---", b"x-x---x---x--x--"], [b"x-x-x-xxx-x-xxx-", b"--------x-------", b"x--x--x---x-----"]];
            for s in 0..steps {
                core.beat.grid[s] = [false; 8];
                if n < 3 { for (i, d) in [HIHAT, SNARE, KICK].iter().enumerate() { core.beat.grid[s][*d as usize] = P[n][i][s % 16] == b'x'; } if s == 0 && steps > 16 { core.beat.grid[0][CRASH as usize] = true; core.beat.grid[0][HIHAT as usize] = false; } }
                if n == 3 {
                    let g = [core.random(), core.random(), core.random(), core.random()];
                    let b = s % 16;
                    let row = &mut core.beat.grid[s];
                    row[KICK as usize] = b == 0 || g[0] < if b % 2 == 0 { 0.3 } else { 0.08 };
                    row[SNARE as usize] = b == 4 || b == 12 || g[1] < 0.06;
                    row[HIHAT as usize] = b % 2 == 0 || g[2] < 0.15;
                    if b >= 12 && s + 16 >= steps && g[3] < 0.5 { row[[TOM1, TOM2, FLOOR][(g[0] * 3.0) as usize % 3] as usize] = true; row[HIHAT as usize] = false; }
                }
            }
            core.beat_changed(false);
        }
        let y = y + 62.0;
        let p = ui.painter().clone();
        p.text(pos2(r.left(), y + 15.0), Align2::LEFT_CENTER, "Tempo", font(13.0), sk().dim);
        let shown = self.speed_drag.filter(|_| self.page == Page::Beat).unwrap_or(core.beat.bpm as f32);
        let (new, done) = slider(ui, Rect::from_min_size(pos2(r.left() + 48.0, y), vec2(150.0, 30.0)), "Tempo", shown, 60.0, 200.0, theme.1);
        if new.is_some() { self.speed_drag = new; }
        if done { if let Some(v) = self.speed_drag.take() { core.beat.bpm = v.round() as u32; core.beat_changed(true); } }
        p.text(pos2(r.left() + 204.0, y + 15.0), Align2::LEFT_CENTER, format!("{shown:.0}"), bold(13.0), sk().text);
        p.text(pos2(r.left() + 250.0, y + 15.0), Align2::LEFT_CENTER, "Swing", font(13.0), sk().dim);
        let (new, _) = slider(ui, Rect::from_min_size(pos2(r.left() + 294.0, y), vec2(100.0, 30.0)), "Swing", core.beat.swing as f32, 0.0, 60.0, theme.1);
        if let Some(v) = new { if v.round() as u32 != core.beat.swing { core.beat.swing = v.round() as u32; core.beat_changed(false); } }
        let bars = steps / 16;
        if let Some(i) = segment(ui, Rect::from_min_size(pos2(r.left() + 414.0, y), vec2(210.0, 30.0)), "bars", &["1 bar", "2 bars", "4 bars"], match bars { 1 => 0, 2 => 1, _ => 2 }, theme) {
            let n = [16, 32, 64][i];
            let old = core.beat.grid.clone();
            core.beat.grid = (0..n).map(|s| old[s % old.len()]).collect(); // longer beats start as a repetition
            core.beat.undo.clear();
            core.beat_changed(true);
        }
    }

    // ---- loop station
    fn loop_page(&mut self, ui: &mut Ui, r: Rect, core: &mut Core, theme: Look) {
        let on = core.job == Job::Loop && core.player.running();
        let waiting = core.player.live.lock().unwrap().waiting;
        let text = if waiting { "Now click into the game. The loop starts by itself." } else if core.looper.taking { "Recording this round. Play now." } else if core.looper.armed { "Get ready, recording starts with the next round." }
            else if on { "Press Record layer, then play along with your drum or piano keys." } else { "Record a short part, then play more layers on top of it." };
        self.page_head(ui, r, "Loop station", text, core);
        let card = Rect::from_min_max(r.min + vec2(0.0, 72.0), pos2(r.right(), r.top() + 272.0));
        let p = ui.painter().clone();
        p.rect_filled(card, 12.0, sk().panel);
        let red = Color32::from_rgb(255, 80, 90);
        let part = if on && !waiting { (core.now() / core.looper.length()).fract() as f32 } else { 0.0 };
        let track = Rect::from_min_max(card.min + vec2(20.0, 24.0), pos2(card.right() - 20.0, card.top() + 74.0));
        
        let beats = core.looper.bars * 4;
        for b in 0..beats {
            let x = track.left() + track.width() * b as f32 / beats as f32;
            let lit = on && !waiting && (part * beats as f32) as usize == b;
            let c = Rect::from_min_size(pos2(x, track.top()), vec2(track.width() / beats as f32, track.height())).shrink(3.0);
            p.rect_filled(c, 7.0, if lit { if core.looper.taking { red } else { theme.1 } } else if b % 4 == 0 { sk().hover } else { sk().raised });
        }
        p.rect_filled(Rect::from_center_size(pos2(track.left() + track.width() * part, track.center().y), vec2(3.0, track.height() + 8.0)), 1.5, Color32::WHITE);
        let y = track.bottom() + 18.0;
        if let Some(pv) = self.two_plays(ui, pos2(track.left(), y), core, Job::Loop, theme) { core.loop_play(pv); }
        let rec = Rect::from_min_size(pos2(track.left() + 296.0, y), vec2(150.0, 44.0));
        let armed = core.looper.armed;
        if button(ui, rec, "layer", Some(Icon::Dot), if armed { "Cancel" } else { "Record layer" }, None, "") { if !on { core.loop_play(true); } core.loop_record(); }
        if armed { p.rect_stroke(rec, 9.0, Stroke::new(2.0, red), StrokeKind::Inside); }
        let save = Rect::from_min_size(pos2(track.right() - 130.0, y), vec2(130.0, 44.0));
        if save.left() > rec.right() + 6.0 && button(ui, save, "loop-save", Some(Icon::Plus), "Save as song", None, "") { core.loop_save(); }
        // Tempo and length only change while there are no layers, since the notes have fixed times
        let y = y + 58.0;
        let free = core.looper.layers.is_empty();
        ui.add_enabled_ui(free, |ui| {
            p.text(pos2(track.left(), y + 15.0), Align2::LEFT_CENTER, "Tempo", font(13.0), sk().dim);
            let (new, done) = slider(ui, Rect::from_min_size(pos2(track.left() + 48.0, y), vec2(120.0, 30.0)), "Loop tempo", core.looper.bpm as f32, 60.0, 200.0, theme.1);
            if let Some(v) = new { core.looper.bpm = v.round() as u32; }
            if done && on { let pv = core.preview; core.stop(); core.loop_play(pv); }
            p.text(pos2(track.left() + 174.0, y + 15.0), Align2::LEFT_CENTER, core.looper.bpm, bold(13.0), sk().text);
            if let Some(i) = segment(ui, Rect::from_min_size(pos2(track.left() + 212.0, y), vec2(168.0, 30.0)), "loop-bars", &["1", "2", "4", "8"], match core.looper.bars { 1 => 0, 2 => 1, 4 => 2, _ => 3 }, theme) {
                core.looper.bars = [1, 2, 4, 8][i];
                if on { let pv = core.preview; core.stop(); core.loop_play(pv); }
            }
        });
        let (c, w) = toggle(ui, pos2(track.left() + 398.0, y + 2.0), "loop-snap", "On the beat", core.looper.snap, theme.1);
        if c { core.looper.snap = !core.looper.snap; }
        if toggle(ui, pos2(track.left() + 414.0 + w, y + 2.0), "loop-click", "Click", core.looper.click, theme.1).0 { core.looper.click = !core.looper.click; core.loop_changed(); }

        // Layers
        let mut y = card.bottom() + 16.0;
        let p = ui.painter().clone();
        p.text(pos2(r.left(), y + 10.0), Align2::LEFT_CENTER, "Layers", bold(15.0), sk().text);
        if core.settings.mode == Mode::Hybrid && free {
            if let Some(i) = segment(ui, Rect::from_min_size(pos2(r.right() - 150.0, y - 4.0), vec2(150.0, 30.0)), "loop-instrument", &["Drums", "Piano"], !core.is_drums() as usize, theme) { core.stop(); core.instrument = [Mode::Drums, Mode::Piano][i]; }
        }
        y += 34.0;
        let mut gone = None;
        let len = core.looper.length();
        for i in 0..core.looper.layers.len() {
            let row = Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), 48.0));
            if row.bottom() > r.bottom() { break; }
            p.rect_filled(row, 12.0, sk().panel);
            let c = LIST_COLORS[i % 8];
            let on = core.looper.layers[i].1;
            if toggle(ui, row.min + vec2(14.0, 11.0), &format!("layer{i}"), &format!("Layer {}", i + 1), on, c).0 { core.looper.layers[i].1 = !on; core.loop_changed(); }
            let line = Rect::from_min_max(row.min + vec2(150.0, 10.0), row.max - vec2(56.0, 10.0));
            p.rect_filled(line, 6.0, sk().sunk);
            let (lo, hi) = core.looper.layers[i].0.iter().fold((127, 0), |a, e| (a.0.min(e.sound), a.1.max(e.sound)));
            for e in &core.looper.layers[i].0 {
                let x = line.left() + line.width() * (e.start / len) as f32;
                let w = (line.width() * ((e.end - e.start) / len) as f32).max(3.0);
                let yy = line.bottom() - 5.0 - (line.height() - 10.0) * (e.sound - lo) as f32 / (hi - lo).max(1) as f32;
                p.rect_filled(Rect::from_min_size(pos2(x, yy - 2.0), vec2(w.min(line.right() - x), 4.0)), 2.0, fade(c, if on { 1.0 } else { 0.3 }));
            }
            if button(ui, Rect::from_min_size(pos2(row.right() - 44.0, y + 7.0), vec2(34.0, 34.0)), &format!("gone{i}"), Some(Icon::Close), "", None, "Delete this layer") { gone = Some(i); }
            y += 56.0;
        }
        if core.looper.layers.is_empty() { p.text(pos2(r.left(), y + 6.0), Align2::LEFT_TOP, "Nothing recorded yet. Tempo and length are fixed after the first layer.", font(13.0), sk().dim); }
        if let Some(i) = gone { core.looper.layers.remove(i); core.loop_changed(); }
    }

    // ---- note editor
    fn edit_page(&mut self, ui: &mut Ui, r: Rect, core: &mut Core, theme: Look) {
        let Some(name) = core.editor.as_ref().map(|e| format!("{}{}", e.name, if e.changed { ", not saved yet" } else { "" })) else { return };
        self.page_head(ui, r, "Note editor", &name, core);
        if core.editor.is_none() { return; }
        let playing = core.job == Job::Edit && core.player.running();
        let head = if playing { core.now() } else { core.position };
        let keys = core.keys();
        let area = Rect::from_min_max(r.min + vec2(0.0, 62.0), pos2(r.right(), r.bottom() - 102.0));
        let grid = Rect::from_min_max(area.min + vec2(86.0, 24.0), area.max);
        let e = core.editor.as_mut().unwrap();
        let drums = e.drums;
        let rows = if drums { 8 } else { (HIGH - LOW + 1) as usize };
        let h = grid.height() / rows as f32;
        let row_of = |s: u8| if drums { ORDER.iter().position(|d| DRUM_SOUND[*d as usize] == s).unwrap_or(7) } else { (HIGH - s.clamp(LOW, HIGH)) as usize };
        let sound_at = |y: f32| { let i = (((y - grid.top()) / h) as i32).clamp(0, rows as i32 - 1) as usize; if drums { DRUM_SOUND[ORDER[i] as usize] } else { HIGH - i as u8 } };
        let end = e.notes.iter().map(|n| n.end).fold(0.0, f64::max);

        // Wheel moves, Ctrl + wheel zooms
        let res = ui.interact(area, Id::new("editor"), Sense::click_and_drag());
        res.widget_info(|| WidgetInfo::labeled(WidgetType::Other, true, "Note grid"));
        if res.hovered() {
            let (wheel, zoom) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta() as f64));
            if zoom != 1.0 { if let Some(m) = res.hover_pos() { let t = self.left + (m.x - grid.left()) as f64 / self.zoom; self.zoom = (self.zoom * zoom).clamp(15.0, 900.0); self.left = t - (m.x - grid.left()) as f64 / self.zoom; } }
            else { self.left -= (wheel.x + wheel.y) as f64 / self.zoom; }
        }
        if playing { let x = (head - self.left) * self.zoom; if x > grid.width() as f64 * 0.85 || x < 0.0 { self.left = head - 0.5; } }
        self.left = self.left.clamp(-0.2, end + 4.0);
        let (left, zoom) = (self.left, self.zoom);
        let x_of = |t: f64| grid.left() + ((t - left) * zoom) as f32;
        let t_of = |x: f32| left + (x - grid.left()) as f64 / zoom;
        let step = [0.0, 1.0, 0.5, 0.25, 0.125][self.snap];
        let (tempo, offset) = (e.tempo.clone(), e.offset);
        let snap = |t: f64| if step == 0.0 { t.max(0.0) } else { (tempo.at((tempo.beat(t + offset) / step).round() * step) - offset).max(0.0) };
        let one = |t: f64| if step == 0.0 { 0.2 } else { let b = tempo.beat(t + offset); tempo.at(b + step) - tempo.at(b) };

        let p = ui.painter().with_clip_rect(area);
        p.rect_filled(area, 12.0, sk().sunk);
        for i in 0..rows {
            let y = grid.top() + h * i as f32;
            let line = Rect::from_min_size(pos2(grid.left(), y), vec2(grid.width(), h));
            if drums {
                if i % 2 == 0 { p.rect_filled(line, 0.0, w8(8)); }
                p.circle_filled(pos2(area.left() + 12.0, line.center().y), 4.0, DRUM_COLORS[ORDER[i] as usize]);
                p.text(pos2(area.left() + 21.0, line.center().y), Align2::LEFT_CENTER, DRUM_NAMES[ORDER[i] as usize], font(11.0), FAINT);
            } else {
                let n = HIGH - i as u8;
                p.rect_filled(Rect::from_min_size(pos2(grid.left() - 30.0, y), vec2(29.0, h - 0.5)), 1.0, if is_black(n) { g(40) } else { g(225) });
                if is_black(n) { p.rect_filled(line, 0.0, w8(8)); }
                if n % 12 == 0 { p.text(pos2(grid.left() - 36.0, line.center().y), Align2::RIGHT_CENTER, format!("C{}", n as i32 / 12 - 1), font(11.0), FAINT); p.hline(grid.x_range(), line.bottom(), Stroke::new(1.0, w8(26))); }
            }
        }
        let gp = p.with_clip_rect(grid.intersect(area));
        let (b0, b1) = (tempo.beat((left + offset).max(0.0)).floor().max(0.0), tempo.beat(t_of(grid.right()) + offset));
        let every = if (one_beat(&tempo, b0) * zoom) < 9.0 { e.bar.max(1.0) } else { 1.0 };
        let mut b = (b0 / every).floor() * every;
        while b <= b1 {
            let x = x_of(tempo.at(b) - offset);
            let bar = (b / e.bar - (b / e.bar).round()).abs() < 1e-6;
            gp.vline(x, grid.y_range(), Stroke::new(1.0, if bar { w8(40) } else { w8(14) }));
            if bar && x > grid.left() { p.text(pos2(x + 4.0, area.top() + 12.0), Align2::LEFT_CENTER, format!("{}", (b / e.bar).round() as i64 + 1), font(11.0), FAINT); }
            b += every;
        }
        let place = |n: &Note| { let y = grid.top() + h * row_of(n.sound) as f32; Rect::from_min_max(pos2(x_of(n.start), y + 0.5), pos2(if drums { x_of(n.start) + 9.0 } else { x_of(n.end).max(x_of(n.start) + 4.0) }, y + h - 0.5)) };
        for (i, n) in e.notes.iter().enumerate() {
            let q = place(n);
            if q.right() < grid.left() || q.left() > grid.right() { continue; }
            let c = if drums { DRUM_COLORS[DRUM_SOUND.iter().position(|d| *d == n.sound).unwrap_or(0)] } else { mix(Color32::from_rgb(92, 150, 208), theme.1, (n.sound.saturating_sub(LOW)) as f32 / 60.0) };
            let lit = playing && n.start <= head && head < n.end.max(n.start + 0.12);
            gp.rect_filled(if drums { q.shrink2(vec2(0.0, h * 0.2)) } else { q }, 3.0, if e.picked[i] { Color32::WHITE } else if lit { mix(c, Color32::WHITE, 0.5) } else { c });
        }
        let hx = x_of(head);
        gp.vline(hx, grid.y_range(), Stroke::new(2.0, Color32::WHITE));

        // Mouse
        let under = |m: Pos2, e: &Editor| e.notes.iter().rposition(|n| place(n).expand2(vec2(2.0, 0.0)).contains(m));
        let (down, up, m, ctrl) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_released(), i.pointer.latest_pos(), i.modifiers.ctrl));
        let mut head_to = None;
        if let Some(m) = m {
            let ruler = Rect::from_min_max(pos2(grid.left(), area.top()), pos2(area.right(), grid.top()));
            if res.contains_pointer() && ruler.contains(m) && ui.input(|i| i.pointer.primary_down()) { head_to = Some(t_of(m.x).max(0.0)); }
            if down && res.contains_pointer() && grid.contains(m) {
                match under(m, e) {
                    Some(i) => {
                        if ctrl { e.picked[i] = !e.picked[i]; } else if !e.picked[i] { e.picked = vec![false; e.notes.len()]; e.picked[i] = true; }
                        let edge = !drums && place(&e.notes[i]).right() - m.x < 6.0 && place(&e.notes[i]).width() > 10.0;
                        self.hand = if edge { Hand::Stretch { from: m, notes: e.notes.clone() } } else { Hand::Move { from: m, notes: e.notes.clone(), moved: false } };
                    }
                    None => self.hand = Hand::Box { from: m, add: !ctrl },
                }
            }
            match &mut self.hand {
                Hand::Move { from, notes, moved } => if *moved || from.distance(m) > 4.0 {
                    *moved = true;
                    let first = e.picked.iter().position(|p| *p).unwrap_or(0);
                    let dt = (m.x - from.x) as f64 / zoom;
                    let dt = snap(notes[first].start + dt) - notes[first].start;
                    let dr = ((m.y - grid.top()) / h).floor() as i32 - ((from.y - grid.top()) / h).floor() as i32;
                    for i in 0..e.notes.len() { if e.picked[i] {
                        let o = &notes[i];
                        let row = (row_of(o.sound) as i32 + dr).clamp(0, rows as i32 - 1) as usize;
                        let s = if drums { DRUM_SOUND[ORDER[row] as usize] } else { HIGH - row as u8 };
                        let start = (o.start + dt).max(0.0);
                        e.notes[i] = note(start, start + (o.end - o.start), s, drums, &keys, o.vel);
                    } }
                },
                Hand::Stretch { from, notes } => { let dt = (m.x - from.x) as f64 / zoom; for i in 0..e.notes.len() { if e.picked[i] { e.notes[i].end = snap(notes[i].end + dt).max(notes[i].start + 0.04); } } }
                Hand::Box { from, .. } => if from.distance(m) > 4.0 {
                    let q = Rect::from_two_pos(*from, m);
                    gp.rect(q, 3.0, Color32::from_white_alpha(18), Stroke::new(1.0, Color32::from_white_alpha(120)), StrokeKind::Inside);
                    let picked: Vec<bool> = e.notes.iter().enumerate().map(|(i, n)| place(n).intersects(q) || (ctrl && e.picked[i])).collect();
                    e.picked = picked;
                },
                Hand::None => {}
            }
            if up {
                match std::mem::replace(&mut self.hand, Hand::None) {
                    Hand::Move { notes, moved: true, .. } | Hand::Stretch { notes, .. } => if notes != e.notes { let now = std::mem::replace(&mut e.notes, notes); e.remember(); e.notes = now; },
                    Hand::Box { from, add } => if from.distance(m) <= 4.0 {
                        if add && e.picked.iter().any(|p| *p) { e.picked.iter_mut().for_each(|p| *p = false); }
                        else if add {
                            e.remember();
                            let beat = step.max(0.0001);
                            let t = if step == 0.0 { t_of(from.x) } else { tempo.at((tempo.beat(t_of(from.x) + offset) / beat + 0.02).floor() * beat) - offset };
                            let t = t.max(0.0);
                            let n = note(t, if drums { t } else { t + one(t) }, sound_at(from.y), drums, &keys, 100);
                            e.notes.push(n);
                            e.picked.push(false);
                        }
                    },
                    _ => {}
                }
            }
            if res.secondary_clicked() { if let Some(i) = under(m, e) { e.remember(); e.notes.remove(i); e.picked.remove(i); } }
            if res.contains_pointer() && !drums && under(m, e).is_some_and(|i| place(&e.notes[i]).right() - m.x < 6.0) { ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal); }
        }
        let changed = e.changed;
        let (can_undo, can_redo, picked) = (!e.undo.is_empty(), !e.redo.is_empty(), e.picked.iter().filter(|p| **p).count());
        if let Some(t) = head_to { if playing { core.stop(); core.position = t; core.edit_play(t, core.preview); } else { core.position = t; } }

        let y = area.bottom() + 12.0;
        if let Some(pv) = self.two_plays(ui, pos2(r.left(), y), core, Job::Edit, theme) { let at = if core.position >= end { 0.0 } else { core.position }; core.edit_play(at, pv); }
        let mut x = r.left() + 298.0;
        for (id, text, w, on) in [("undo", "Undo", 60.0, can_undo), ("redo", "Redo", 60.0, can_redo), ("del", "Delete", 66.0, picked > 0)] {
            ui.add_enabled_ui(on, |ui| if button(ui, Rect::from_min_size(pos2(x, y + 4.0), vec2(w, 36.0)), id, None, text, None, "") && on {
                let e = core.editor.as_mut().unwrap();
                match id { "undo" => e.back(false), "redo" => e.back(true), _ => remove_picked(e) }
            });
            x += w + 6.0;
        }
        let menu = button_at(ui, Rect::from_min_size(pos2(x, y + 4.0), vec2(70.0, 36.0)), "edit-tools", None, "Tools", None, "Works on the marked notes, or on all");
        let mut run = None;
        Popup::menu(&menu).width(430.0).show(|ui| { ui.label(RichText::new(if picked > 0 { format!("{picked} marked notes") } else { "Nothing is marked, so this changes all notes".into() }).color(sk().dim).size(11.5)); Grid::new("edits").num_columns(3).spacing(vec2(4.0, 2.0)).show(ui, |ui| for (i, x) in more::EDITS.iter().enumerate() { let b = ui.add_sized(vec2(140.0, 24.0), Button::new(RichText::new(x.name).size(12.0)).truncate()); let b = if x.about.is_empty() { b } else { b.on_hover_text(x.about) }; if b.clicked() { run = Some(i); ui.close(); } if i % 3 == 2 { ui.end_row(); } }); });
        if let Some(i) = run { let line = core.position; let mut clip = std::mem::take(&mut core.clip); if let Some(e) = &mut core.editor { more::edit(e, i, &mut clip, line, keys); } core.clip = clip; }
        if button(ui, Rect::from_min_size(pos2(r.right() - 96.0, y), vec2(96.0, 44.0)), "edit-save", Some(Icon::Export), "Save", None, "Saves a copy. The original song stays as it is.") { core.edit_save(); }
        let y = y + 54.0;
        ui.painter().text(pos2(r.left(), y + 14.0), Align2::LEFT_CENTER, "Snap", font(13.0), sk().dim);
        if let Some(i) = segment(ui, Rect::from_min_size(pos2(r.left() + 42.0, y), vec2(230.0, 28.0)), "snap", &["Off", "1/4", "1/8", "1/16", "1/32"], self.snap, theme) { self.snap = i; }
        if changed && button(ui, Rect::from_min_size(pos2(r.right() - 80.0, y - 2.0), vec2(80.0, 32.0)), "drop", None, "Discard", None, "Forget all changes") { core.stop(); core.job = Job::Song; core.editor = None; self.page = Page::Songs; return; }
        let hint = "Click adds a note, drag moves it, right-click deletes. Ctrl + wheel zooms.";
        let g = cut(ui.painter(), hint, font(12.0), sk().dim, r.right() - r.left() - 292.0 - if changed { 90.0 } else { 0.0 });
        ui.painter().galley(pos2(r.left() + 290.0, y + 7.0), g, sk().dim);
    }

    fn asking(&mut self, ctx: &Context, core: &mut Core, theme: Look) {
        let Some(a) = &mut self.ask else { return };
        let screen = ctx.content_rect();
        let (mut done, mut close) = (ctx.input(|i| i.key_pressed(Key::Enter)), ctx.input(|i| i.key_pressed(Key::Escape)));
        Area::new(Id::new("ask")).order(Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
            let back = ui.interact(screen, Id::new("ask-back"), Sense::click());
            ui.painter().rect_filled(screen, 0.0, Color32::from_black_alpha(150));
            let card = Rect::from_center_size(screen.center() - vec2(0.0, 40.0), vec2(400.0, 172.0));
            ui.interact(card, Id::new("ask-card"), Sense::click());
            ui.painter().rect_filled(card, 14.0, sk().pop);
            let r = card.shrink(22.0);
            ui.painter().text(r.min, Align2::LEFT_TOP, a.title, bold(17.0), sk().text);
            let f = Rect::from_min_size(r.min + vec2(0.0, 36.0), vec2(r.width(), 40.0));
            ui.painter().rect_filled(f, 9.0, sk().sunk);
            let mut out = TextEdit::singleline(&mut a.text).id(Id::new("ask-text")).frame(false).font(font(14.5)).desired_width(f.width() - 24.0).char_limit(100);
            if a.fresh { out = out.cursor_at_end(true); }
            let res = ui.put(f.shrink2(vec2(12.0, 9.0)), out);
            if a.fresh {
                a.fresh = false;
                res.request_focus();
                let mut s = text_edit::TextEditState::load(ctx, res.id).unwrap_or_default(); // everything marked, ready to type over
                s.cursor.set_char_range(Some(text::CCursorRange::two(text::CCursor::new(0), text::CCursor::new(a.text.chars().count()))));
                s.store(ctx, res.id);
            }
            let ok = Rect::from_min_size(pos2(r.right() - 100.0, r.bottom() - 38.0), vec2(100.0, 40.0));
            if button(ui, ok, "ask-ok", None, "OK", Some(theme.1), "") { done = true; }
            if button(ui, ok.translate(vec2(-108.0, 0.0)), "ask-no", None, "Cancel", None, "") || back.clicked() { close = true; }
        });
        if close { self.ask = None; return; }
        if done && !a.text.trim().is_empty() {
            let a = self.ask.take().unwrap();
            match a.what {
                AskFor::NewList(ids) => { let n = core.new_list(&a.text); core.add_to_list(n, &ids, None); if ids.is_empty() { core.view = View::List(n); } else { core.tell(format!("Added to {}", core.library.lists[n].name.clone()), false); } }
                AskFor::RenameList(i) => core.rename_list(i, &a.text),
                AskFor::RenameSong(id) => core.rename_song(&id, &a.text),
                AskFor::Game => core.save_game(&a.text),
                AskFor::Smart(ids) => { core.smart_move(&ids, Some(vec![a.text.trim().to_string()])); core.tell("Got it. Similar songs will follow.", false); }
            }
        }
    }


    /// The notes come towards you from far away
    fn deep(&self, p: &Painter, r: Rect, core: &Core, now: f64, hits: &[(u8, Instant)], bars: &[(f64, f64, u8)]) {
        let drums = core.is_drums();
        let near = r.bottom() - 58.0;
        let far = r.top() + r.height() * 0.1;
        let size = |d: f32| 1.0 / (1.0 + 3.2 * d); // smaller with distance
        let last = size(1.0);
        let at = |x: f32, d: f32| { let s = size(d.clamp(-0.05, 1.0)); pos2(r.center().x + x * r.width() * 0.94 * s, far + (near - far) * (s - last) / (1.0 - last)) };
        let quad = |x0: f32, x1: f32, d0: f32, d1: f32, c: Color32| { p.add(Shape::convex_polygon(vec![at(x0, d0), at(x1, d0), at(x1, d1), at(x0, d1)], c, Stroke::NONE)); };
        let lanes: Vec<(u8, f32, f32, Color32)> = if drums { LANES.iter().enumerate().map(|(i, d)| (DRUM_SOUND[*d as usize], i as f32 / 7.0 - 0.5, (i + 1) as f32 / 7.0 - 0.5, DRUM_COLORS[*d as usize])).collect() }
            else { (LOW..=HIGH).map(|n| { let w = 1.0 / 61.0; let i = (n - LOW) as f32; (n, i * w - 0.5, (i + 1.0) * w - 0.5, mix(Color32::from_rgb(92, 150, 208), THEMES[core.settings.color.min(5)].1, i / 60.0)) }).collect() };
        quad(-0.5, 0.5, 0.0, 1.0, w8(10));
        let lit = |s: u8| hits.iter().any(|h| h.0 == s) || self.glow.iter().any(|g| g.0 == s && g.1.elapsed().as_secs_f32() < 0.16);
        for (i, l) in lanes.iter().enumerate() {
            if lit(l.0) { quad(l.1, l.2, 0.0, 0.7, fade(l.3, 0.22)); }
            if drums || i % 12 == 0 { p.line_segment([at(l.1, 0.0), at(l.1, 1.0)], Stroke::new(1.0, w8(24))); }
        }
        let depth = |t: f64| ((t - now) / core.settings.opt("view") as f64) as f32;
        for b in bars.iter().rev() {
            if drums && b.2 == DRUM_SOUND[KICK as usize] && b.0 >= now - 0.03 { quad(-0.5, 0.5, depth(b.0), depth(b.0) + 0.012, DRUM_COLORS[KICK as usize]); }
        }
        for b in bars.iter().rev() {
            let Some(l) = lanes.iter().find(|l| l.0 == b.2) else { continue };
            if drums { if b.0 >= now - 0.03 { let m = (l.2 - l.1) * 0.12; quad(l.1 + m, l.2 - m, depth(b.0), depth(b.0) + 0.035, l.3); } }
            else if b.1 > now { quad(l.1 + 0.001, l.2 - 0.001, depth(b.0).max(0.0), depth(b.1 - 0.015).max(depth(b.0) + 0.02).min(1.0), l.3); }
        }
        for l in &lanes {
            let q = Rect::from_min_max(at(l.1, 0.0) + vec2(1.0, 4.0), pos2(at(l.2, 0.0).x - 1.0, r.bottom() - 10.0));
            let on = lit(l.0);
            p.rect_filled(q, 0.0, if on { l.3 } else if !drums && is_black(l.0) { g(16) } else if drums { g(52) } else { g(205) });
            let text = if drums { let d = DRUM_SOUND.iter().position(|d| *d == l.0).unwrap_or(0); core.settings.drum_keys[d].to_ascii_uppercase().to_string() } else if q.width() > 11.0 && !is_black(l.0) { (piano_key(l.0).0 as char).to_string() } else { continue };
            p.text(q.center(), Align2::CENTER_CENTER, text, bold(if drums { 18.0 } else { 11.0 }), if drums && !on { SOFT } else { INK });
        }
        if drums { p.text(pos2(r.center().x, r.bottom() - 5.0), Align2::CENTER_CENTER, format!("{} kick", core.settings.drum_keys[0].to_ascii_uppercase()), font(10.5), if lit(DRUM_SOUND[0]) { DRUM_COLORS[0] } else { FAINT }); }
    }
    fn stage(&mut self, ui: &mut Ui, r: Rect, core: &Core, theme: Look) {
        let p = ui.painter().with_clip_rect(r);
        let o = &core.settings;
        let view = o.opt("view") as f64;
        let song = core.job == Job::Song && core.raw.is_some();
        let k = core.now_prefs().speed.max(25) as f64 / 100.0;
        let now = core.now();
        // The beat that belongs to a moment on the stage, and back
        let beat = |t: f64| core.raw.as_ref().map_or(0.0, |x| x.tempo.beat(t * k + core.offset));
        let back = |b: f64| core.raw.as_ref().map_or(0.0, |x| (x.tempo.at(b) - core.offset) / k);
        let live = core.player.running();
        let pulse = if o.on("pulse") && live && song { (1.0 - beat(now).rem_euclid(1.0) as f32).powi(3) } else { 0.0 };
        p.rect_filled(r, 14.0, Color32::from_black_alpha((o.opt("dark") * 2.55) as u8));
        if pulse > 0.0 { p.rect_filled(r, 14.0, fade(theme.1, 0.13 * pulse)); }
        if o.on("dust") { let t = ui.input(|i| i.time) as f32; for i in 0..46 { let (a, b) = ((i as f32 * 0.618).fract(), (i as f32 * 0.377).fract()); let y = (b - t * (0.008 + a * 0.02)).rem_euclid(1.0); p.circle_filled(pos2(r.left() + r.width() * (a + 0.01 * (t * 0.4 + i as f32).sin()), r.top() + r.height() * y), 1.0 + b * 1.6, w8((24.0 + 40.0 * a) as u8)); } ui.ctx().request_repaint(); }
        let hard = if o.on("shake") { self.glow.iter().filter(|g| g.0 < 41 || core.is_drums() && g.0 == DRUM_SOUND[CRASH as usize]).map(|g| (1.0 - g.1.elapsed().as_secs_f32() / 0.18).max(0.0)).fold(0.0, f32::max) } else { 0.0 };
        let r = r.translate(vec2((now as f32 * 91.0).sin(), (now as f32 * 77.0).cos()) * 4.0 * hard);
        let (mirror, nokeys, sudden, hidden, letters, border) = (o.on("mirror"), o.on("nokeys"), o.on("sudden"), o.on("hidden"), o.on("letters"), o.on("border"));
        let (wide, round, glow) = (o.opt("width") / 100.0, o.opt("round"), o.opt("glow") / 100.0);
        // Notes can come late or leave early: 0 at the top, 1 at the line
        let seen = |x: f32| (if sudden { ((x - 0.45) * 6.0).clamp(0.0, 1.0) } else { 1.0 }) * (if hidden { ((0.8 - x) * 5.0).clamp(0.0, 1.0) } else { 1.0 });
        let lines = |y: &dyn Fn(f64) -> f32, x0: f32, x1: f32| if song && (o.on("beatlines") || o.on("barnumbers")) {
            let bar = core.raw.as_ref().map_or(4.0, |x| x.bar.max(1.0));
            let mut b = beat(now).ceil();
            while b <= beat(now + view) && b < beat(now) + 200.0 {
                let first = (b / bar - (b / bar).round()).abs() < 1e-6;
                let yy = y(back(b));
                if o.on("beatlines") { p.hline(Rangef::new(x0, x1), yy, Stroke::new(1.0, w8(if first { 50 } else { 20 }))); }
                if first && o.on("barnumbers") { p.text(pos2(x0 + 4.0, yy - 8.0), Align2::LEFT_CENTER, format!("{}", (b / bar).round() as i64 + 1), font(11.0), FAINT); }
                b += 1.0;
            }
        };
        let (hits, held) = {
            let mut l = core.player.live.lock().unwrap();
            (std::mem::take(&mut l.hits), l.held.clone())
        };
        self.glow.retain(|g| g.1.elapsed().as_secs_f32() < 0.35);
        let held = |s: u8| held.iter().any(|h| h.1 == s);
        let bars = if core.job == Job::Song { core.bars.clone() } else { Default::default() };
        let first = bars.partition_point(|b| b.0 < now - 12.0);
        let last = bars.partition_point(|b| b.0 < now + view);
        let lit = |glow: &[(u8, Instant)], s: u8| glow.iter().filter(|g| g.0 == s).map(|g| 1.0 - g.1.elapsed().as_secs_f32() / 0.35).fold(0.0, f32::max);

        if core.settings.deep { self.deep(&p, r, core, now, &hits, &bars[first..last]); for (s, at) in hits { self.glow.push((s, at)); } return; }
        if core.is_drums() {
            let lane_w = (r.width() - 32.0) / 7.0;
            let pad_y = r.bottom() - if nokeys { 8.0 } else { 52.0 };
            let x = |lane: usize| { let x = r.left() + 16.0 + lane_w * (lane as f32 + 0.5); if mirror { r.left() + r.right() - x } else { x } };
            let y = |t: f64| pad_y - ((t - now) / view) as f32 * (pad_y - r.top());
            for (i, d) in LANES.iter().enumerate() {
                let lane = Rect::from_center_size(pos2(x(i), r.center().y), vec2(lane_w - 6.0, r.height()));
                gradient(&p, lane, fade(DRUM_COLORS[*d as usize], 0.0), fade(DRUM_COLORS[*d as usize], 0.06 + 0.16 * lit(&self.glow, DRUM_SOUND[*d as usize])), true);
            }
            lines(&y, r.left() + 18.0, r.right() - 18.0);
            let kick = DRUM_COLORS[KICK as usize];
            for b in bars[first..last].iter().filter(|b| b.0 >= now - 0.02) {
                let yy = y(b.0);
                let a = ((yy - r.top()) / 60.0).clamp(0.0, 1.0) * seen((yy - r.top()) / (pad_y - r.top()));
                if b.2 == DRUM_SOUND[KICK as usize] {
                    p.rect_filled(Rect::from_center_size(pos2(r.center().x, yy), vec2(r.width() - 38.0, 7.0)), 3.5, fade(kick, a * 0.85));
                }
            }
            for b in bars[first..last].iter().filter(|b| b.0 >= now - 0.02) {
                let Some(lane) = LANES.iter().position(|d| DRUM_SOUND[*d as usize] == b.2) else { continue };
                let (d, yy) = (LANES[lane], y(b.0));
                let a = ((yy - r.top()) / 60.0).clamp(0.0, 1.0) * seen((yy - r.top()) / (pad_y - r.top()));
                let c = fade(DRUM_COLORS[d as usize], a);
                if matches!(d, HIHAT | CRASH | RIDE) {
                    p.add(Shape::ellipse_filled(pos2(x(lane), yy), vec2(lane_w * 0.3 * wide, 9.0), c));
                    p.circle_filled(pos2(x(lane), yy), 3.0, fade(Color32::WHITE, a * 0.8));
                } else {
                    let n = Rect::from_center_size(pos2(x(lane), yy), vec2(lane_w * 0.68 * wide, 18.0));
                    p.rect_filled(n, round * 1.2, c);
                    p.rect_filled(Rect::from_center_size(n.center() - vec2(0.0, 4.0), vec2(n.width() - 14.0, 3.0)), 1.5, fade(Color32::WHITE, a * 0.45));
                }
                if border { p.rect_stroke(Rect::from_center_size(pos2(x(lane), yy), vec2(lane_w * 0.7 * wide, 20.0)), 8.0, Stroke::new(1.0, fade(SOFT, a * 0.6)), StrokeKind::Outside); }
                if letters { p.text(pos2(x(lane), yy), Align2::CENTER_CENTER, core.settings.drum_keys[d as usize].to_ascii_uppercase(), bold(12.0), fade(INK, a)); }
            }
            // Pads
            let k = lit(&self.glow, DRUM_SOUND[0]);
            p.rect_filled(Rect::from_center_size(pos2(r.center().x, pad_y), vec2(r.width() - 38.0, 5.0 + 5.0 * k)), 5.0, mix(fade(kick, 0.4), kick, k));
            for (i, d) in LANES.iter().enumerate().filter(|_| !nokeys) {
                let (c, l) = (DRUM_COLORS[*d as usize], lit(&self.glow, DRUM_SOUND[*d as usize]));
                let at = pos2(x(i), pad_y);
                let size = 27.0 + 5.0 * l;
                p.circle_filled(at, size + 14.0 * l, fade(c, (glow * 1.1).min(1.0) * l));
                p.circle_filled(at, size, mix(Color32::from_rgb(28, 30, 42), c, l));
                p.circle_stroke(at, size, Stroke::new(3.0, c));
                p.text(at, Align2::CENTER_CENTER, core.settings.drum_keys[*d as usize].to_ascii_uppercase(), bold(18.0), mix(SOFT, Color32::from_rgb(20, 20, 28), l));
            }
            let tag = Rect::from_center_size(pos2(r.center().x, r.bottom() - 13.0), vec2(62.0, 18.0));
            if !nokeys { p.rect_filled(tag, 9.0, mix(Color32::from_rgb(40, 32, 30), kick, k));
            p.text(tag.center(), Align2::CENTER_CENTER, format!("{} kick", core.settings.drum_keys[0].to_ascii_uppercase()), bold(11.0), mix(kick, Color32::from_rgb(20, 20, 28), k)); }
            for (s, at) in hits {
                self.glow.push((s, at));
                if let Some(i) = LANES.iter().position(|d| DRUM_SOUND[*d as usize] == s) { self.burst(pos2(x(i), pad_y), DRUM_COLORS[LANES[i] as usize], 9, core.settings.effects); if o.on("ring") { self.rings.push((pos2(x(i), pad_y), DRUM_COLORS[LANES[i] as usize], Instant::now())); } }
            }
        } else {
            let white = (r.width() - 24.0) / 36.0;
            let key_h = (white * 5.2).min(r.height() * 0.36) * o.opt("keyheight") / 100.0;
            let top = if nokeys { r.bottom() - 10.0 } else { r.bottom() - key_h - 12.0 };
            let whites = |n: u8| (LOW..n).filter(|n| !is_black(*n)).count() as f32;
            let x = |n: u8| { let x = r.left() + 12.0 + whites(n) * white + if is_black(n) { 0.0 } else { white / 2.0 }; if mirror { r.left() + r.right() - x } else { x } };
            let y = |t: f64| top - ((t - now) / view) as f32 * (top - r.top());
            let color = |n: u8| { // low notes in the first color, high notes in the second
                let cool = Color32::from_rgb(104, 160, 235);
                let hue = |h: f32| Color32::from(ecolor::Hsva::new(h, 0.58, 0.95, 1.0));
                let c = match o.opt("colors") as u8 { 1 => hue((n % 12) as f32 / 12.0), 2 => theme.1, 3 => if n < 60 { cool } else { theme.1 }, 4 => hue(((n - LOW) / 12) as f32 / 6.0), 5 => if is_black(n) { cool } else { g(225) }, _ => mix(cool, theme.1, (n - LOW) as f32 / (HIGH - LOW) as f32) };
                if is_black(n) { mix(c, Color32::BLACK, 0.25) } else { c } };
            for n in (LOW..=HIGH).filter(|n| n % 12 == 0) {
                let xx = x(n) - white / 2.0;
                p.line_segment([pos2(xx, r.top()), pos2(xx, top)], Stroke::new(1.0, w8(10)));
            }
            lines(&y, r.left() + 12.0, r.right() - 12.0);
            for black in [false, true] {
                for b in bars[first..last].iter().filter(|b| b.1 > now && is_black(b.2) == black) {
                    let w = if black { white * 0.6 } else { white * 0.82 } * wide;
                    let down = y(b.0).min(top);
                    let up = y((b.1 - 0.015).max(b.0 + 0.05)).min(down - 5.0);
                    let n = Rect::from_min_max(pos2(x(b.2) - w / 2.0, up), pos2(x(b.2) + w / 2.0, down));
                    let c = fade(color(b.2), ((down - r.top()) / 90.0).min(1.0) * if b.0 <= now { 1.0 } else { seen((down - r.top()) / (top - r.top())) });
                    let active = b.0 <= now;
                    if active { p.rect_filled(n.expand(4.0), 8.0, fade(c, glow)); }
                    p.rect_filled(n, (w / 2.5).min(round), if active { mix(c, Color32::WHITE, 0.25) } else { c });
                    if border { p.rect_stroke(n, (w / 2.5).min(round), Stroke::new(1.0, fade(SOFT, 0.55)), StrokeKind::Inside); }
                    if letters && n.height() > 9.0 { let (k, _) = piano_key(b.2); p.text(pos2(n.center().x, n.bottom() - 7.0), Align2::CENTER_CENTER, (k as char).to_ascii_uppercase(), bold((w * 0.75).clamp(7.0, 13.0)), INK); }
                    if black && o.on("shifted") { p.circle_filled(pos2(n.center().x, n.top() + 4.0), 2.2, SOFT); }
                }
            }
            for black in [false, true] {
                for n in (LOW..=HIGH).filter(|n| is_black(*n) == black && !nokeys) {
                    let (key, _) = piano_key(n);
                    let l = if held(n) { 1.0 } else { lit(&self.glow, n) };
                    let (w, h) = if black { (white * 0.62, key_h * 0.61) } else { (white - 1.5, key_h) };
                    let k = Rect::from_min_size(pos2(x(n) - w / 2.0, top), vec2(w, h));
                    let base = if black { Color32::from_rgb(26, 28, 38) } else { Color32::from_rgb(236, 238, 245) };
                    p.rect_filled(k, CornerRadius { nw: 0, ne: 0, sw: 4, se: 4 }, mix(base, color(n), l));
                    if !black && white > 13.0 && o.on("keyletters") {
                        p.text(k.center_bottom() - vec2(0.0, 11.0), Align2::CENTER_CENTER, key as char, font((white * 0.5).min(12.5)), mix(Color32::from_rgb(110, 114, 134), Color32::BLACK, l));
                    }
                }
            }
            p.rect_filled(Rect::from_min_size(pos2(r.left() + 12.0, top - 3.0), vec2(r.width() - 24.0, 3.0)), 1.5, theme.1);
            for (s, at) in hits { if (LOW..=HIGH).contains(&s) { self.glow.push((s, at)); self.burst(pos2(x(s), top), color(s), 6, core.settings.effects); if o.on("ring") { self.rings.push((pos2(x(s), top), color(s), Instant::now())); } } }
        }
        self.rings.retain(|r| r.2.elapsed().as_secs_f32() < 0.45);
        for q in &self.rings { let t = q.2.elapsed().as_secs_f32() / 0.45; p.circle_stroke(q.0, 8.0 + 46.0 * t, Stroke::new(3.0 * (1.0 - t), fade(q.1, 1.0 - t))); }
        // Sparks
        self.sparks.retain(|s| s.born.elapsed().as_secs_f32() < s.life);
        for s in &self.sparks {
            let t = s.born.elapsed().as_secs_f32();
            p.circle_filled(s.at + s.speed * t + vec2(0.0, 260.0 * t * t), 2.6 * (1.0 - t / s.life) + 0.6, fade(s.color, 1.0 - t / s.life));
        }
        if bars.is_empty() {
            let c = r.center() - vec2(0.0, 40.0);
            p.text(c, Align2::CENTER_CENTER, if core.trouble { "This one can't be played" } else { "Drop songs or macros here" }, bold(19.0), FAINT);
        }
    }

    fn burst(&mut self, at: Pos2, color: Color32, n: usize, on: bool) {
        if self.sparks.len() > 350 || !on { return; }
        for _ in 0..n {
            let speed = vec2((self.random() - 0.5) * 190.0, -60.0 - self.random() * 170.0);
            let life = 0.3 + self.random() * 0.35;
            let color = mix(color, Color32::WHITE, self.random() * 0.5);
            self.sparks.push(Spark { at, speed, born: Instant::now(), life, color });
        }
    }

    fn drop_hint(&self, ctx: &Context, color: Color32) {
        if ctx.input(|i| i.raw.hovered_files.is_empty()) { return; }
        let p = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::new("drop")));
        let r = ctx.content_rect();
        p.rect_filled(r, 0.0, Color32::from_black_alpha(190));
        p.rect_stroke(r.shrink(24.0), 24.0, Stroke::new(3.0, color), StrokeKind::Inside);
        p.text(r.center(), Align2::CENTER_CENTER, "Drop to add", bold(30.0), sk().text);
        p.text(r.center() + vec2(0.0, 36.0), Align2::CENTER_CENTER, "Files, folders and zips all work", font(15.0), sk().dim);
    }
}

impl App {
    fn search_field(ui: &mut Ui, r: Rect, id: &str, text: &mut String, hint: &str) -> Response {
        ui.painter().rect_filled(r, 9.0, sk().sunk);
        paint_icon(ui.painter(), r.left_center() + vec2(16.0, 0.0), 6.0, Icon::Search, sk().dim);
        ui.put(Rect::from_min_max(r.min + vec2(32.0, 7.0), r.max - vec2(8.0, 6.0)), TextEdit::singleline(text).id(Id::new(id)).frame(false).font(font(13.0)).margin(Margin::ZERO).hint_text(RichText::new(hint).color(sk().dim)).desired_width(r.width() - 44.0))
    }
    /// What tools want from the window: copied text, files to save
    fn outbox(&mut self, ctx: &Context, core: &mut Core) {
        match core.out.take() { Some(more::Out::Copy(t)) => ctx.copy_text(t), Some(more::Out::Save(n, k, d)) => self.save_as(n, k, move |p| std::fs::write(p, d).map_err(|e| e.to_string())), None => {} }
    }

    // ---- all effects
    fn effects_page(&mut self, ui: &mut Ui, r: Rect, core: &mut Core, theme: Look) {
        let mut s = core.now_prefs().sound;
        let old = s.fx.clone();
        let mine = if core.is_drums() { 1 } else { 2 };
        let text = match (&core.song, s.fx.len()) { (None, _) => "Choose a song first".to_string(), (Some(f), 0) => f.name.clone(), (Some(f), n) => format!("{}, {n} on", f.name) };
        self.page_head(ui, r, "Effects", &text, core);
        let y = r.top() + 40.0;
        Self::search_field(ui, Rect::from_min_size(pos2(r.left(), y), vec2(230.0, 32.0)), "fx-search", &mut self.find, "Search effects");
        if button(ui, Rect::from_min_size(pos2(r.left() + 238.0, y), vec2(106.0, 32.0)), "fx-random", None, "Surprise me", None, "Three effects by chance") { self.run_tool("Surprise me", core); return; }
        if button(ui, Rect::from_min_size(pos2(r.left() + 351.0, y), vec2(84.0, 32.0)), "fx-clear", None, "All off", None, "") { s.fx.clear(); }
        let hear = core.player.running() && core.preview;
        if button(ui, Rect::from_min_size(pos2(r.left() + 442.0, y), vec2(92.0, 32.0)), "fx-listen", Some(Icon::Speaker), "Listen", hear.then_some(theme.1), "Keep it on and try things out") { core.toggle(true); }
        let want = self.find.to_lowercase();
        let area = Rect::from_min_max(pos2(r.left(), y + 42.0), r.max);
        ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
            ui.set_clip_rect(area);
            ui.spacing_mut().item_spacing.y = 6.0;
            ScrollArea::vertical().id_salt("fx").auto_shrink([false, false]).show(ui, |ui| {
                let wide = ui.available_width() - 10.0;
                let cols = (wide / 300.0).floor().max(1.0) as usize;
                let w = (wide - 8.0 * (cols - 1) as f32) / cols as f32;
                for group in fx::GROUPS {
                    let v: Vec<&fx::Fx> = fx::ALL.iter().filter(|f| f.group == group && f.on & mine != 0 && (want.is_empty() || f.name.to_lowercase().contains(&want) || f.about.to_lowercase().contains(&want))).collect();
                    if v.is_empty() { continue; }
                    let (q, _) = ui.allocate_exact_size(vec2(wide, 26.0), Sense::hover());
                    ui.painter().text(q.left_center() + vec2(2.0, 3.0), Align2::LEFT_CENTER, group, bold(14.0), sk().text);
                    for line in v.chunks(cols) {
                        let (q, _) = ui.allocate_exact_size(vec2(wide, 64.0), Sense::hover());
                        for (i, f) in line.iter().enumerate() {
                            let c = Rect::from_min_size(q.min + vec2((w + 8.0) * i as f32, 0.0), vec2(w, 64.0));
                            let yes = s.fx.contains_key(f.id);
                            let lit = flow(ui.ctx(), ("fxl", f.id), on(yes), 16.0);
                            ui.painter().rect_filled(c, 10.0, mix(sk().panel, sk().raised, lit));
                            let (hit, _) = toggle(ui, c.min + vec2(10.0, 7.0), &format!("fx-{}", f.id), f.name, yes, theme.1);
                            if hit { if yes { s.fx.remove(f.id); } else { s.fx.insert(f.id.into(), f.start); } }
                            let low = Rect::from_min_max(c.min + vec2(12.0, 34.0), c.max - vec2(10.0, 8.0));
                            if let Some(v) = s.fx.get_mut(f.id) {
                                let k = self.fx_drag.as_ref().filter(|d| d.0 == f.id).map_or(*v as f32, |d| d.1);
                                let (new, done) = slider(ui, Rect::from_min_max(low.min, pos2(low.right() - 38.0, low.bottom())), &format!("fxs-{}", f.id), k, 1.0, 100.0, theme.1);
                                if let Some(n) = new { self.fx_drag = Some((f.id.into(), n)); }
                                if done { if let Some(d) = self.fx_drag.take() { *v = d.1.round().clamp(1.0, 100.0) as u8; } }
                                ui.painter().text(low.right_center(), Align2::RIGHT_CENTER, format!("{k:.0}%"), font(12.0), sk().text);
                            } else { say(ui.painter(), low.left(), low, f.about, font(11.5), sk().dim, low.width()); }
                        }
                    }
                }
                ui.add_space(12.0);
            });
        });
        if s.fx != old { core.tune(|p| p.sound.fx = s.fx); }
    }

    fn run_tool(&mut self, name: &str, core: &mut Core) {
        let Some(t) = more::TOOLS.iter().find(|t| t.name == name) else { return };
        let ids = self.chosen.clone();
        (t.run)(core, &ids);
        self.used.retain(|u| u != name);
        self.used.insert(0, name.into());
        self.used.truncate(6);
    }
    // ---- every tool, with search
    fn tools_page(&mut self, ui: &mut Ui, r: Rect, core: &mut Core, theme: Look) {
        let marked = if self.chosen.is_empty() { String::new() } else { format!(", {} songs marked", self.chosen.len()) };
        self.page_head(ui, r, "Tools", &format!("Ctrl + K opens this page{marked}"), core);
        let field = Rect::from_min_size(r.min + vec2(0.0, 40.0), vec2(r.width().min(420.0), 34.0));
        let res = Self::search_field(ui, field, "tool-search", &mut self.find, "Search tools, effects and options");
        if std::mem::take(&mut self.focus) { res.request_focus(); }
        let enter = res.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        let want = self.find.to_lowercase();
        let fits = |n: &str, a: &str| want.split(' ').all(|w| n.to_lowercase().contains(w) || a.to_lowercase().contains(w));
        #[derive(Clone)]
        enum Do { Tool(&'static str), Fx(&'static str), Opt(&'static str) }
        let mut todo = None;
        let area = Rect::from_min_max(pos2(r.left(), field.bottom() + 8.0), r.max);
        ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
            ui.set_clip_rect(area);
            ui.spacing_mut().item_spacing.y = 5.0;
            ScrollArea::vertical().id_salt(("tools", want.is_empty())).auto_shrink([false, false]).show(ui, |ui| {
                let wide = ui.available_width() - 10.0;
                let cols = (wide / 250.0).floor().max(1.0) as usize;
                let w = (wide - 7.0 * (cols - 1) as f32) / cols as f32;
                let mut groups: Vec<(&str, Vec<(&'static str, &'static str, Do)>)> = vec![];
                if want.is_empty() && !self.used.is_empty() { groups.push(("Used just now", self.used.iter().filter_map(|u| more::TOOLS.iter().find(|t| t.name == u)).map(|t| (t.name, t.about, Do::Tool(t.name))).collect())); }
                for g in more::TOOL_GROUPS { groups.push((g, more::TOOLS.iter().filter(|t| t.group == g && (fits(t.name, t.about) || fits(g, ""))).map(|t| (t.name, t.about, Do::Tool(t.name))).collect())); }
                if !want.is_empty() {
                    let mine = if core.is_drums() { 1 } else { 2 };
                    groups.push(("Effects", fx::ALL.iter().filter(|f| f.on & mine != 0 && fits(f.name, f.about)).map(|f| (f.name, f.about, Do::Fx(f.id))).collect()));
                    groups.push(("Options", more::OPTS.iter().filter(|o| fits(o.name, o.about)).map(|o| (o.name, o.about, Do::Opt(o.name))).collect()));
                }
                if enter { todo = groups.iter().flat_map(|g| &g.1).next().map(|x| x.2.clone()); }
                let mut any = false;
                for (g, v) in groups {
                    if v.is_empty() { continue; }
                    any = true;
                    let (q, _) = ui.allocate_exact_size(vec2(wide, 24.0), Sense::hover());
                    ui.painter().text(q.left_center() + vec2(2.0, 3.0), Align2::LEFT_CENTER, g, bold(14.0), sk().text);
                    for line in v.chunks(cols) {
                        let tall = if line.iter().any(|x| !x.1.is_empty()) { 48.0 } else { 34.0 };
                        let (q, _) = ui.allocate_exact_size(vec2(wide, tall), Sense::hover());
                        for (i, (name, about, what)) in line.iter().enumerate() {
                            let c = Rect::from_min_size(q.min + vec2((w + 7.0) * i as f32, 0.0), vec2(w, tall));
                            let id = Id::new(("tool-card", g, *name));
                            let res = ui.interact(c, id, Sense::click());
                            res.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, *name));
                            let (over, down) = (flow(ui.ctx(), (id, 1), on(res.hovered()), 16.0), flow(ui.ctx(), (id, 2), on(res.is_pointer_button_down_on()), 28.0));
                            let p = ui.painter();
                            let c = c.shrink(1.5 * down);
                            let live = match what { Do::Fx(f) => core.now_prefs().sound.fx.contains_key(*f), _ => false };
                            p.rect_filled(c, 9.0, if live { fade(theme.1, 0.35) } else { mix(sk().panel, sk().hover, over) });
                            if about.is_empty() { say(p, c.left() + 11.0, c, name, font(13.0), sk().text, w - 20.0); }
                            else {
                                say(p, c.left() + 11.0, Rect::from_min_size(c.min + vec2(0.0, 5.0), vec2(w, 20.0)), name, font(13.0), sk().text, w - 20.0);
                                say(p, c.left() + 11.0, Rect::from_min_size(c.min + vec2(0.0, 24.0), vec2(w, 18.0)), about, font(11.0), sk().dim, w - 20.0);
                            }
                            let res = if about.chars().count() > 38 { res.on_hover_text(*about) } else { res };
                            if res.clicked() { todo = Some(what.clone()); }
                        }
                    }
                }
                if !any { ui.add_space(20.0); ui.label(RichText::new("Nothing has this name.").color(sk().dim)); }
                ui.add_space(12.0);
            });
        });
        match todo {
            Some(Do::Tool(n)) => self.run_tool(n, core),
            Some(Do::Fx(f)) => { let start = fx::find(f).map_or(50, |f| f.start); core.tune(|p| if p.sound.fx.remove(f).is_none() { p.sound.fx.insert(f.into(), start); }); }
            Some(Do::Opt(n)) => { self.find = n.into(); self.tab = 5; self.go(Page::Settings, core); }
            None => {}
        }
    }
    // ---- options, built from the table
    fn options(&mut self, ui: &mut Ui, wide: f32, core: &mut Core, theme: Look) {
        let (q, _) = ui.allocate_exact_size(vec2(wide, 34.0), Sense::hover());
        Self::search_field(ui, Rect::from_min_size(q.min, vec2(260.0, 32.0)), "opt-search", &mut self.find, "Search options");
        if button(ui, Rect::from_min_size(q.min + vec2(268.0, 0.0), vec2(120.0, 32.0)), "opt-reset", None, "Reset all", None, "") { core.settings.opts.clear(); core.change(|_| {}); }
        let want = self.find.to_lowercase();
        for g in more::OPT_GROUPS {
            let v: Vec<&more::Opt> = more::OPTS.iter().filter(|o| o.group == g && (want.is_empty() || o.name.to_lowercase().contains(&want) || o.about.to_lowercase().contains(&want))).collect();
            if v.is_empty() { continue; }
            ui.add_space(6.0);
            let (q, _) = ui.allocate_exact_size(vec2(wide, 24.0), Sense::hover());
            ui.painter().text(q.left_center(), Align2::LEFT_CENTER, g, bold(15.0), sk().text);
            for o in v {
                let (q, _) = ui.allocate_exact_size(vec2(wide, 28.0), Sense::hover());
                let now = core.settings.opt(o.id);
                let tail = q.left() + 470.0;
                match o.kind {
                    more::Kind::Switch => { if toggle(ui, q.min + vec2(0.0, 2.0), &format!("opt-{}", o.id), o.name, now >= 0.5, theme.1).0 { core.settings.set(o.id, if now >= 0.5 { 0.0 } else { 1.0 }); core.save_soon(); } }
                    more::Kind::Slide(lo, hi, unit) => {
                        say(ui.painter(), q.left(), q, o.name, font(13.0), sk().text, 180.0);
                        let (new, done) = slider(ui, Rect::from_min_size(q.min + vec2(190.0, 0.0), vec2(190.0, 28.0)), &format!("opt-{}", o.id), now, lo, hi, theme.1);
                        let round = |v: f32| if hi <= 6.5 && unit == " s" { (v * 10.0).round() / 10.0 } else { v.round() };
                        if let Some(n) = new { core.settings.set(o.id, round(n)); }
                        if done { if ["maxkeys", "maxnps"].contains(&o.id) { core.change(|_| {}); } else { core.save_soon(); } }
                        let v = round(now);
                        say(ui.painter(), q.left() + 392.0, q, &format!("{v}{unit}"), bold(12.5), sk().text, 76.0);
                    }
                    more::Kind::Pick(names) => {
                        say(ui.painter(), q.left(), q, o.name, font(13.0), sk().text, 180.0);
                        let w = (names.len() as f32 * 92.0).min(wide - 190.0);
                        if let Some(i) = segment(ui, Rect::from_min_size(q.min + vec2(190.0, 0.0), vec2(w, 28.0)), &format!("opt-{}", o.id), names, now as usize, theme) { core.settings.set(o.id, i as f32); core.save_soon(); }
                        continue;
                    }
                }
                say(ui.painter(), tail, q, o.about, font(12.0), sk().dim, wide - 474.0);
            }
        }
    }

    // ---- small things on top of the stage
    fn extras(&mut self, ui: &Ui, r: Rect, core: &Core, theme: Look) {
        let o = &core.settings;
        let p = ui.painter().with_clip_rect(r);
        let now = core.now();
        let running = core.player.running() && core.job == Job::Song;
        let busy = core.practice.is_some();
        let text = |at: Pos2, a: Align2, s: String, f: FontId, c: Color32| { p.text(at + vec2(0.0, 1.0), a, &s, f.clone(), Color32::from_black_alpha(150)); p.text(at, a, s, f, c); };
        let top = r.top() + if busy { 44.0 } else { 10.0 };
        if o.on("map") && core.length > 1.0 && !busy {
            let m = Rect::from_min_size(r.min + vec2(12.0, 8.0), vec2(r.width() - 24.0, 26.0));
            p.rect_filled(m, 6.0, Color32::from_black_alpha(90));
            if self.overview.0 != core.version {
                let mut v = vec![0.0f32; 200];
                for b in core.bars.iter() { let i = (b.0 / core.length * 200.0) as usize; v[i.min(199)] += 1.0; }
                let t = v.iter().copied().fold(1.0, f32::max);
                v.iter_mut().for_each(|x| *x = (*x / t).sqrt());
                self.overview = (core.version, v);
            }
            let w = m.width() / 200.0;
            for (i, v) in self.overview.1.iter().enumerate() { if *v > 0.0 { let x = m.left() + w * i as f32; p.rect_filled(Rect::from_min_max(pos2(x, m.bottom() - 2.0 - 22.0 * v), pos2(x + w * 0.7, m.bottom() - 2.0)), 0.0, if (i as f64) < now / core.length * 200.0 { theme.1 } else { w8(60) }); } }
        }
        let top = if o.on("map") && !busy { top + 30.0 } else { top };
        // Left corner: numbers
        let mut y = top + 6.0;
        let done = core.bars.partition_point(|b| b.0 < now);
        let mut line = |s: String| { text(pos2(r.left() + 16.0, y), Align2::LEFT_TOP, s, bold(13.0), SOFT); y += 19.0; };
        if o.on("counter") { line(format!("{done} of {} notes", core.bars.len())); }
        if o.on("nps") { line(format!("{} per second", done - core.bars.partition_point(|b| b.0 < now - 1.0))); }
        if o.on("left") { line(format!("{} left", clock((core.length - now).max(0.0)))); }
        if o.on("clock") { line(crate::output::time_of_day()); }
        if core.last_one { line("Last song".into()); }
        if let Some(t) = core.sleep { line(format!("Stops in {}", clock(t.saturating_duration_since(Instant::now()).as_secs_f64()))); }
        // Right corner: chord and keys
        let live: Vec<u8> = { let i = core.bars.partition_point(|b| b.0 <= now); core.bars[i.saturating_sub(40)..i].iter().filter(|b| b.1.max(b.0 + 0.12) > now).map(|b| b.2).collect() };
        if o.on("chords") && !core.is_drums() && running { if let Some(c) = fx::chord(&live) { self.chord = (c, Instant::now()); } }
        if o.on("chords") { let t = self.chord.1.elapsed().as_secs_f32(); if t < 1.5 && !self.chord.0.is_empty() { text(pos2(r.right() - 18.0, top + 4.0), Align2::RIGHT_TOP, self.chord.0.clone(), bold(26.0), fade(SOFT, 1.5 - t)); } }
        if o.on("nowkeys") && !live.is_empty() && running {
            let mut k: Vec<char> = live.iter().map(|s| if core.is_drums() { DRUM_SOUND.iter().position(|d| d == s).map_or('?', |i| core.settings.drum_keys[i]) } else { let (k, sh) = piano_key((*s).clamp(LOW, HIGH)); if sh { (k as char).to_ascii_uppercase() } else { k as char } }).collect();
            k.dedup();
            text(pos2(r.right() - 18.0, top + 38.0), Align2::RIGHT_TOP, k.iter().map(|c| c.to_string()).collect::<Vec<_>>().join(" "), bold(17.0), theme.1);
        }
        if o.on("bigcount") && running && now < 0.0 { let n = -now; let part = (n.fract()) as f32; text(r.center() - vec2(0.0, 40.0), Align2::CENTER_CENTER, format!("{}", n.ceil()), bold(70.0 + 40.0 * part), fade(SOFT, 0.35 + 0.65 * part)); }
        if o.on("titlecard") && running && (0.0..3.2).contains(&now) && core.length > 12.0 && core.words.is_empty() { if let Some(s) = &core.song { let a = ((now as f32) * 2.5).min((3.2 - now as f32) * 1.6).clamp(0.0, 1.0); let g = cut(&p, &s.name, bold(24.0), fade(SOFT, a), r.width() - 60.0); let at = pos2(r.center().x - g.size().x / 2.0, r.top() + r.height() * 0.28 - 14.0 * (1.0 - a)); p.galley(at, g, SOFT); } }
        if o.on("nextsong") && running && !o.repeat && core.length - now < 15.0 && core.length > 40.0 && core.part().is_none() {
            let name = core.next.first().and_then(|n| core.find(n)).map(|f| f.name.clone()).or_else(|| (o.autoplay && !o.shuffle).then(|| { let v = core.list(core.view); let i = core.song.as_ref().and_then(|s| v.iter().position(|f| f.id == s.id))?; v.get((i + 1) % v.len()).map(|f| f.name.clone()) }).flatten());
            if let Some(n) = name { let g = cut(&p, &format!("Next: {n}"), font(13.0), SOFT, 260.0); let q = Rect::from_min_size(pos2(r.right() - g.size().x - 34.0, r.top() + r.height() * 0.42), g.size() + vec2(20.0, 12.0)); p.rect_filled(q, 9.0, Color32::from_black_alpha(140)); p.galley(q.min + vec2(10.0, 6.0), g, SOFT); }
        }
        if let (Some(q), true) = (&core.practice, o.on("hint")) { if !q.done { if let Some(t) = q.targets.iter().find(|t| t.state == 0) { if t.t - q.at < 3.0 {
            let k: Vec<String> = q.targets.iter().filter(|x| x.state == 0 && (x.t - t.t).abs() < 0.02).map(|x| { let c = (x.key as char).to_ascii_uppercase(); if x.shift { format!("Shift {c}") } else { c.to_string() } }).collect();
            text(pos2(r.center().x, r.top() + r.height() * 0.36), Align2::CENTER_CENTER, k.join("  "), bold(38.0), fade(SOFT, 0.85));
        } } } }
    }
}

fn one_beat(t: &TempoMap, b: f64) -> f64 { t.at(b + 1.0) - t.at(b) }
fn note(start: f64, end: f64, sound: u8, drums: bool, keys: &[u8; 8], vel: u8) -> Note {
    let (key, shift) = if drums { (keys[DRUM_SOUND.iter().position(|d| *d == sound).unwrap_or(0)], false) } else { piano_key(sound) };
    Note { start, end: if drums { start } else { end }, key, shift, sound, vel }
}
fn remove_picked(e: &mut Editor) {
    if !e.picked.iter().any(|p| *p) { return; }
    e.remember();
    let picked = std::mem::take(&mut e.picked);
    let mut i = 0;
    e.notes.retain(|_| { i += 1; !picked[i - 1] });
    e.picked = vec![false; e.notes.len()];
}
fn show_file(p: &std::path::Path) {
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; let _ = std::process::Command::new("explorer").raw_arg(format!("/select,\"{}\"", p.display())).spawn(); }
    #[cfg(not(windows))]
    open_folder(p.parent().unwrap_or(p));
}
