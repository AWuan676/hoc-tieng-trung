//! Tranh cuộn trang chủ: cuộn có quán tính, kéo bằng chuột, bản đồ thu nhỏ, màu loang.
use crate::{dom::*, state};
use std::cell::{Cell, RefCell};
use wasm_bindgen::{JsCast, prelude::*};
use web_sys::{AddEventListenerOptions, HtmlElement, PointerEvent, WheelEvent};

#[derive(Clone, Copy, Default)]
struct Motion { at: f64, to: f64, last: f64, running: bool }
#[derive(Clone, Copy)]
struct Drag { x: f64, from: f64, moved: bool }

thread_local! {
    static M: Cell<Motion> = const { Cell::new(Motion { at: 0.0, to: 0.0, last: 0.0, running: false }) };
    static DRAG: Cell<Option<Drag>> = const { Cell::new(None) };
    static SHOWN: RefCell<Vec<f64>> = RefCell::new(vec![0.0; 16]);
    static WHEEL: Closure<dyn FnMut(WheelEvent)> = Closure::new(wheel);
}

fn strip() -> Option<HtmlElement> { qh("#strip") }
fn position(el: &HtmlElement) -> f64 {
    get(el, "scrollLeft").and_then(|v| v.as_f64()).unwrap_or(0.0)
}
fn limit(el: &HtmlElement) -> f64 { (el.scroll_width() - el.client_width()) as f64 }

fn glide(change: impl FnOnce(f64) -> f64) {
    let Some(el) = strip() else { return };
    let mut m = M.get();
    if !m.running { m.at = position(&el); m.to = m.at; m.last = 0.0; }
    m.to = change(m.to).clamp(0.0, limit(&el));
    let start = !m.running;
    m.running = true;
    M.set(m);
    if start { frame(tick); }
}
fn tick(t: f64) {
    let mut m = M.get();
    let Some(el) = strip() else { m.running = false; return M.set(m) };
    let dt = if m.last == 0.0 { 16.0 } else { (t - m.last).min(50.0) };
    m.last = t;
    let pull = if DRAG.get().is_some() { 38.0 } else { 120.0 };
    m.at += (m.to - m.at) * if calm() { 1.0 } else { 1.0 - (-dt / pull).exp() };
    if (m.to - m.at).abs() < 0.4 { m.at = m.to; m.running = false; }
    let _ = js_sys::Reflect::set(&el, &"scrollLeft".into(), &m.at.into());
    M.set(m);
    if m.running { frame(tick); }
}
fn wheel(e: WheelEvent) {
    if e.ctrl_key() || e.delta_x().abs() > e.delta_y().abs() { return; }
    e.prevent_default();
    let d = e.delta_y() * if e.delta_mode() == 1 { 34.0 } else { 1.0 };
    glide(|to| to + d * 1.35);
}

pub fn jump(n: usize) {
    let mut at = None;
    each(".tile", |i, el| if i == n { at = Some((el.offset_left() as f64, el.client_width() as f64)) });
    let (Some((left, w)), Some(el)) = (at, strip()) else { return };
    glide(|_| if n == 0 { 0.0 } else { left + w * 0.24 - el.client_width() as f64 / 2.0 });
}
/// Bài đang ở giữa màn hình.
pub fn centre() -> usize {
    let Some(el) = strip() else { return 0 };
    let mid = position(&el) + el.client_width() as f64 / 2.0;
    let mut n = 0;
    each(".tile", |i, t| if t.offset_left() as f64 + t.client_width() as f64 * 0.24 <= mid + 4.0 { n = i });
    if position(&el) < 4.0 { 0 } else { n }
}

/// Khung kính trên bản đồ đi theo phần tranh đang xem.
pub fn scrolled() {
    let (Some(el), Some(lens)) = (strip(), qh("#lens")) else { return };
    let mut first = 0.0;
    each(".tile", |i, t| if i == 1 { first = t.offset_left() as f64 });
    let span = el.scroll_width() as f64 - first;
    let left = ((position(&el) - first) / span).clamp(0.0, 1.0);
    let right = ((position(&el) + el.client_width() as f64 - first) / span).clamp(0.0, 1.0);
    var(&lens, "--a", left);
    var(&lens, "--b", right - left);
}

fn colours() -> Vec<f64> {
    let next = state::next_lesson();
    let b = hoc_core::words::book();
    (0..=b.lessons.len()).map(|i| match i {
        0 => 1.0,
        _ => (state::learned(i) as f64 / b.lessons[i - 1].len as f64).max(if Some(i) == next { 0.55 } else { 0.0 }),
    }).collect()
}
fn paint(c: &[f64]) {
    each(".tile", |i, el| {
        let edge = |j: Option<&f64>| if c[i] > 0.0 { j.copied().unwrap_or(c[i]).min(c[i]) / c[i] } else { 0.0 };
        var(&el, "--p", c[i]);
        var(&el, "--l", edge(i.checked_sub(1).and_then(|j| c.get(j))));
        var(&el, "--r", edge(c.get(i + 1)));
    });
}

pub fn mount(from_study: bool) {
    let Some(el) = strip() else { return };
    M.set(Motion::default());
    DRAG.set(None);
    let o = AddEventListenerOptions::new();
    o.set_passive(false);
    WHEEL.with(|w| { let _ = el.add_event_listener_with_callback_and_add_event_listener_options("wheel", w.as_ref().unchecked_ref(), &o); });
    let next = colours();
    SHOWN.with_borrow(|old| paint(old));
    SHOWN.with_borrow_mut(|old| *old = next.clone());
    // Vẽ mức màu cũ trước, khung hình sau mới đổi để màu loang ra.
    frame(move |_| frame(move |_| paint(&next)));
    scrolled();
    if from_study { if let Some(n) = state::next_lesson() { after(250, move || jump(n)); } }
}

pub fn down(e: &PointerEvent) {
    if e.pointer_type() != "mouse" || e.button() != 0 { return; }
    if let Some(el) = strip() { DRAG.set(Some(Drag { x: e.client_x() as f64, from: position(&el), moved: false })); }
}
pub fn drag(e: &PointerEvent) {
    let Some(mut d) = DRAG.get() else { return };
    let dx = e.client_x() as f64 - d.x;
    if !d.moved && dx.abs() < 6.0 { return; }
    if !d.moved { d.moved = true; class("#strip", "drag", true); }
    DRAG.set(Some(d));
    glide(|_| d.from - dx * 1.25);
}
/// Trả `true` nếu vừa kéo, để không tính là bấm vào liên kết.
pub fn up() -> bool {
    let moved = DRAG.take().is_some_and(|d| d.moved);
    if moved { class("#strip", "drag", false); }
    moved
}
