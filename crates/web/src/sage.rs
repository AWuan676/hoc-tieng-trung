//! Lão Gà Khô bằng xương bằng thịt: chibi tu tiên cưỡi phi kiếm bay quanh trang, nói bằng bong bóng, bấm vào thì mở khung chat.
use crate::{dom::*, route::{self, Route}, state, teacher};
use hoc_core::{habit::Fire, words::book};
use js_sys::Math::random;
use std::cell::{Cell, RefCell};
use web_sys::PointerEvent;

const FIGURE: &str = include_str!("sage.svg");
#[derive(Default, Clone, Copy)]
struct Grab { x: f64, y: f64, dx: f64, dy: f64, moved: bool }
thread_local! {
    static AT: Cell<(f64, f64)> = const { Cell::new((-1.0, 0.0)) };
    static HELD: Cell<Option<Grab>> = const { Cell::new(None) };
    static AWAKE: Cell<bool> = const { Cell::new(false) };
    /// Lần đi, lần nói gần nhất; việc hẹn giờ của lần cũ thì bỏ.
    static TRIP: Cell<u32> = const { Cell::new(0) };
    static WORD: Cell<u32> = const { Cell::new(0) };
    static WHOOSH: Cell<f64> = const { Cell::new(0.0) };
    static QUIP: Cell<f64> = const { Cell::new(0.0) };
    static MOOD: RefCell<String> = const { RefCell::new(String::new()) };
}
/// Chỉ phần đầu, làm ảnh đại diện trong khung chat.
pub fn portrait() -> String { FIGURE.replacen(r#"viewBox="0 0 190 206""#, r#"viewBox="38 -18 112 128""#, 1) }

fn screen() -> (f64, f64) { let w = win(); let f = |v: Result<wasm_bindgen::JsValue, _>| v.ok().and_then(|v| v.as_f64()).unwrap_or(0.0); (f(w.inner_width()), f(w.inner_height())) }
fn small() -> bool { screen().0 < 760.0 }
fn size() -> f64 { if small() { 74.0 } else { 116.0 } }
/// Đang làm việc cần nhìn kỹ thì lão nép một góc, không bay ngang mặt chữ.
fn studying() -> bool { !matches!(route::current(), Route::Home | Route::Roadmap | Route::Lessons | Route::Plan | Route::Books | Route::Admin | Route::Review | Route::Search(_) | Route::Teacher | Route::Wipe) || q(".ask-box").is_some() }
/// Khoảng cách với đáy màn hình, để không đứng lên thanh nút.
fn floor() -> f64 {
    if let Some(m) = qh(".map") { m.offset_height() as f64 + 6.0 } else if q(".dock").is_none() { 8.0 } else if small() { screen().1 * 0.44 + 66.0 } else { 74.0 }
}
fn home_spot() -> (f64, f64) {
    let (w, _) = screen();
    if teacher::is_open() { return if small() { (w - size() - 12.0, qh("#khung").map_or(0.0, |e| e.offset_height() as f64) - 6.0) } else { (w - 24.0 - 372.0 - size(), 8.0) }; }
    // Trong sách, góc dưới bên trái là chỗ ít chữ nhất.
    if studying() { return (if small() { -size() * 0.3 } else if q("#yt.on").is_some() { 270.0 } else { 10.0 }, floor()); }
    (w - size() - 28.0, floor())
}

pub fn wake() {
    if AWAKE.replace(true) { return; }
    html("#lao-hinh", FIGURE);
    class("#lao", "hidden", false);
    let (x, y) = home_spot();
    put(x, y);
    look();
    think();
}
pub fn sleep() { AWAKE.set(false); class("#lao", "hidden", true); hush(); }
fn put(x: f64, y: f64) {
    let Some(el) = qh("#lao") else { return };
    AT.set((x, y));
    var(&el, "--x", x);
    var(&el, "--y", -y);
    let (w, h) = screen();
    // Bong bóng luôn quay vào trong màn hình.
    class("#lao", "right", x + size() / 2.0 > w / 2.0);
    class("#lao", "high", y > h * 0.55);
}
/// Bay tới một chỗ; quãng xa thì lâu hơn, đang giận thì nhanh hơn.
pub fn fly(x: f64, y: f64) {
    if HELD.get().is_some_and(|g| g.moved) { return; }
    let (a, b) = AT.get();
    let far = (x - a).hypot(y - b);
    if far < 6.0 { return; }
    let Some(el) = qh("#lao") else { return };
    let speed = if MOOD.with_borrow(|m| m == "angry") { 330.0 } else { 170.0 };
    let time = if calm() { 0.0 } else { (far / speed).clamp(0.7, if teacher::is_open() { 0.9 } else { 5.5 }) };
    let _ = el.style().set_property("--time", &format!("{time:.2}s"));
    if far > 260.0 && !calm() && now() - WHOOSH.get() > 8000.0 { WHOOSH.set(now()); crate::sound::fx("kiem"); }
    class("#lao", "left", x < a);
    class("#lao", "fly", true);
    put(x, y);
    let id = TRIP.with(|t| { t.set(t.get() + 1); t.get() });
    after((time * 1000.0) as i32 + 60, move || if TRIP.get() == id { class("#lao", "fly", false); if AT.get().0 > screen().0 / 2.0 { class("#lao", "left", true) } else { class("#lao", "left", false) } });
}
/// Về đúng chỗ khi đổi trang, đổi cỡ màn hình, mở hay đóng khung chat.
pub fn settle() {
    if !AWAKE.get() { return; }
    class("#lao", "small", studying() && small());
    let (w, h) = screen();
    let (x, y) = AT.get();
    if teacher::is_open() || studying() || x > w - size() || y > h - size() * 1.2 || (y - floor()).abs() > 4.0 { let (x, y) = home_spot(); fly(x, y); }
}
fn think() {
    after(5000 + (random() * 8000.0) as i32, || {
        if !AWAKE.get() { return; }
        let hidden = doc().visibility_state() == web_sys::VisibilityState::Hidden;
        if !hidden && HELD.get().is_none() && !teacher::is_open() { act(); }
        think();
    });
}
fn act() {
    look();
    if q("#lao.says").is_none() && now() - QUIP.get() > [f64::MAX, 600_000.0, 240_000.0, 120_000.0][state::settings().talk.min(3) as usize] && !studying() { if QUIP.replace(now()) > 0.0 { return say(&quip(), 9000); } }
    // Đang nói thì đứng yên cho người ta đọc.
    if studying() || calm() || q("#lao.says").is_some() { return; }
    let (w, h) = screen();
    let roll = random();
    if roll < 0.62 { fly(random() * (w - size() - 40.0) + 20.0, floor() + random() * 26.0) }
    // Màn rộng có lề trống hai bên: thỉnh thoảng bay lên cao rồi lượn xuống.
    else if roll < 0.74 && w > 1500.0 { fly(if random() < 0.5 { 16.0 } else { w - size() - 30.0 }, h * (0.3 + 0.25 * random())) }
    else { play(["spin", "sweep", "nod"][(random() * 3.0) as usize % 3], 1500); }
}
/// Một cử chỉ ngắn rồi thôi.
pub fn play(name: &'static str, ms: i32) { class("#lao", name, true); after(ms, move || class("#lao", name, false)); }
/// Nét mặt theo tình hình: quá hạn thì giận, đêm khuya thì ngủ gật.
pub fn look() {
    let hour = js_sys::Date::new_0().get_hours();
    let mood = if teacher::thinking() { "muse" } else if teacher::overdue() { "angry" } else if !(6..23).contains(&hour) { "doze" } else { "" };
    let old = MOOD.replace(mood.into());
    if old == mood { return; }
    for m in ["muse", "angry", "doze"] { class("#lao", m, m == mood); class("#khung", m, m == mood); class("#phong", m, m == mood); }
}
fn quip() -> String {
    if teacher::overdue() { return ["Bài đâu? Lão đếm tới ba!", "Còn lướt nữa à? Bài quá hạn rồi kìa!", "Phất trần của lão ngứa rồi đấy."][(random() * 3.0) as usize % 3].into(); }
    if let Some(d) = teacher::due_text() { if random() < 0.5 { return format!("Nhớ bài lão giao, hạn {d}."); } }
    if let (true, (_, Fire::Fading(n), _)) = (state::settings().streak, state::streak()) { if n >= 2 && random() < 0.5 { return format!("Lửa {n} ngày của bạn hôm nay chưa thắp. Học một việc là giữ được."); } }
    let due = state::due().len();
    if due > 0 && random() < 0.5 { return format!("{due} từ tới hạn ôn rồi. Ôn đi kẻo tẩu hỏa nhập ma."); }
    // Đố một từ đã học.
    let known: Vec<_> = state::progress(|p| book().words.iter().filter(|w| p.0.contains_key(w.zh)).collect());
    match known.get((random() * known.len() as f64) as usize) { Some(w) => format!("Đố bạn: {} nghĩa là gì?", w.zh), None => "Tu tiên bắt đầu từ chữ 你好. Vào bài 1 đi.".into() }
}
/// Nói bằng bong bóng cạnh người; `ms` = 0 thì để tới khi bấm.
pub fn say(text: &str, ms: i32) {
    // Màn nhỏ đang làm bài thì chỉ hiện số tin, không che nút.
    if teacher::is_open() || text.is_empty() || (studying() && small()) { return; }
    let short: String = text.chars().take(130).collect();
    html("#lao-loi", &crate::view::mixed(&escape(&if text.chars().count() > 130 { format!("{}…", short.trim_end()) } else { short })));
    class("#lao", "says", true);
    let id = WORD.with(|w| { w.set(w.get() + 1); w.get() });
    if ms > 0 { after(ms, move || if WORD.get() == id { hush() }); }
}
pub fn hush() { class("#lao", "says", false); }

// ---------- Nhấc lão đi chỗ khác ----------
pub fn down(e: &PointerEvent) {
    let (x, y) = AT.get();
    HELD.set(Some(Grab { x: e.client_x() as f64, y: e.client_y() as f64, dx: x, dy: y, moved: false }));
}
pub fn moved(e: &PointerEvent) {
    let Some(mut g) = HELD.get() else { return };
    let (dx, dy) = (e.client_x() as f64 - g.x, e.client_y() as f64 - g.y);
    if !g.moved && dx.hypot(dy) < 7.0 { return; }
    if !g.moved { g.moved = true; class("#lao", "held", true); class("#lao", "fly", false); TRIP.with(|t| t.set(t.get() + 1)); }
    HELD.set(Some(g));
    let (w, h) = screen();
    put((g.dx + dx).clamp(0.0, (w - size()).max(0.0)), (g.dy - dy).clamp(0.0, (h - size() * 1.1).max(0.0)));
}
/// Thả tay; `true` nếu vừa kéo, để cú bấm đi kèm không mở khung chat.
pub fn up() -> bool {
    let Some(g) = HELD.take() else { return false };
    if !g.moved { return false; }
    class("#lao", "held", false);
    let (x, _) = AT.get();
    after(700, move || if HELD.get().is_none() { fly(x, floor()) });
    true
}
