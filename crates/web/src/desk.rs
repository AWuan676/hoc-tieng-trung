//! Mặt bàn: mấy trang của buổi học trải cạnh nhau, người học đưa ống kính trên đó.
//! Lăn chuột thì phóng to thu nhỏ quanh con trỏ, kéo thì di chuyển; mọi chuyển động nối liền nhau và chụp lại được giữa chừng.
use crate::{dom::*, ink, pack, view::icon};
use std::cell::{Cell, RefCell};
use web_sys::PointerEvent;

/// Bề ngang một trang trong tọa độ mặt bàn.
const PAGE: f64 = 1000.0;
/// Chiều cao tạm tính tới khi ảnh tải xong.
const TALL: f64 = 1416.0;
const GAP: f64 = 30.0;
const EDGE: f64 = 36.0;
/// Chỗ cho số trang ở chân dải.
const FOOT: f64 = 120.0;

struct Panel { name: String, x: f64, row: usize, h: f64, asked: bool, sharp: bool }
#[derive(Default)]
struct Desk { key: String, book: usize, panels: Vec<Panel> }
/// Ống kính: tâm (x, y) trên mặt bàn và ln(độ phóng). Mỗi trục là một lò xo tới hạn, giữ vận tốc khi đổi đích.
#[derive(Clone, Copy, Default)]
struct Lens { at: [f64; 3], speed: [f64; 3], goal: [f64; 3], pull: f64, /** Đang phóng quanh một điểm: (chỗ trên màn hình, chỗ trên mặt bàn), điểm đó đứng yên dưới con trỏ. */ pin: Option<[f64; 4]> }
#[derive(Clone, Copy)]
struct Finger { id: i32, x: f64, y: f64 }
#[derive(Default)]
struct Touch { fingers: Vec<Finger>, travel: f64, last: f64, speed: (f64, f64), tap: (f64, f64, f64) }

thread_local! {
    static D: RefCell<Desk> = RefCell::default();
    static L: Cell<Lens> = Cell::new(Lens::default());
    static T: RefCell<Touch> = RefCell::default();
    static RUN: Cell<bool> = const { Cell::new(false) };
    static CLOCK: Cell<f64> = const { Cell::new(0.0) };
    static SEEN: Cell<f64> = const { Cell::new(0.0) };
    /// Lần cuối người học tự đưa ống kính; đang tự đưa thì không kéo theo lời đọc.
    static HANDS: Cell<f64> = const { Cell::new(0.0) };
    /// Dải đang trải, giữ nguyên khi đổi bước mà vẫn mấy trang đó.
    static KEPT: RefCell<Option<web_sys::Element>> = const { RefCell::new(None) };
    /// Bài nghe cần chỉ tới, khi lớp chữ của trang đó tải xong.
    static WANT: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Dải trang cần trải: (mặt sách, trang đầu, trang cuối), mỗi dải một hàng.
pub type Rows<'a> = &'a [(char, u16, u16)];
/// Nơi ống kính bay tới khi mở.
pub enum Aim { Page(char, u16), Track(String, char, u16) }

pub fn html_of(book: usize, key: &str, rows: Rows, pager: &str) -> String {
    if D.with_borrow(|d| d.key == key && d.book == book) {
        if let Some(old) = q("#desk") {
            KEPT.replace(Some(old));
            return r#"<div id="desk-slot"></div>"#.into();
        }
    }
    pack::release();
    let mut panels = vec![];
    for (row, (side, a, b)) in rows.iter().enumerate() {
        for (i, no) in (*a..=*b).enumerate() { panels.push(Panel { name: format!("{side}{no}"), x: i as f64 * PAGE, row, h: TALL, asked: false, sharp: false }); }
    }
    let leaves: String = panels.iter().enumerate().map(|(i, p)| format!(r#"<div class="panel {}" id="p-{1}" data-act="panel" data-arg="{1}" style="left:{2}px;top:{3}px"><img alt="Trang {4}" draggable="false"><i class="fold"></i><div class="ink"></div><b class="folio-no">{4}</b></div>"#, if i % 2 == 0 { "" } else { "odd" }, p.name, p.x, top(p.row), &p.name[1..])).collect();
    D.with_borrow_mut(|d| { *d = Desk { key: key.into(), book, panels }; });
    L.set(Lens { pull: -1.0, ..Lens::default() });
    ink::clear();
    format!(r##"<div class="desk-top" id="desk" tabindex="0" role="application" aria-label="Sách của bài, lăn chuột hoặc chụm tay để phóng, kéo để di chuyển"><div id="world">{leaves}</div>
        <aside id="ask" aria-live="polite"></aside><div id="caption"></div>
        <div class="dock">{pager}<button class="btn" id="all" data-act="cam" data-arg="all">Vừa khung</button><button class="btn icon" data-act="cam" data-arg="out" aria-label="Nhỏ lại">{}</button><button class="btn icon" data-act="cam" data-arg="in" aria-label="To ra">{}</button>
          <div class="player hidden" id="deck" data-track=""><button class="btn icon main" data-act="toggle-play" aria-label="Phát hoặc dừng">{}</button><input type="range" min="0" max="1000" value="0" class="seek" aria-label="Vị trí nghe"><small class="clock"></small><button class="btn speed" data-act="speed">1×</button><button class="btn" id="loop" data-act="loop" aria-pressed="false">Lặp câu</button></div>
          <button class="btn hidden" id="mark" data-act="mark-on" aria-pressed="false">Tô để hỏi</button></div></div>"##,
        icon("minus"), icon("plus"), icon("play"))
}
fn top(row: usize) -> f64 { row as f64 * (TALL + 2.0 * GAP) }

/// Kho mở xong sau khi sách đã trải: thêm lớp chữ, nút nghe cho những trang còn thiếu.
fn refill() {
    let (book, asked) = D.with_borrow(|d| (d.book, d.panels.iter().filter(|p| p.asked).map(|p| p.name.clone()).collect::<Vec<_>>()));
    for name in asked { if q(&format!("#p-{name} .ink")).is_some_and(|i| i.child_element_count() == 0) { ink::lay(book, &name); } }
}
pub fn is_open() -> bool { q("#desk").is_some() }
fn room() -> (f64, f64) { q("#desk").map_or((1.0, 1.0), |d| (d.client_width().max(1) as f64, (d.client_height() as f64 - 72.0).max(1.0))) }
fn extent() -> (f64, f64) {
    D.with_borrow(|d| (d.panels.iter().map(|p| p.x + PAGE).fold(PAGE, f64::max), d.panels.iter().map(|p| top(p.row) + p.h).fold(TALL, f64::max)))
}
/// Độ phóng vừa bề ngang một trang.
fn fit() -> f64 { let (w, _) = room(); ((w - 28.0) / PAGE).min(1.25) }
fn whole() -> f64 { let ((w, h), (x, y)) = (room(), extent()); (w / (x + 2.0 * EDGE)).min(h / (y + GAP + FOOT)) }
/// Từ độ phóng này trở lên thì đọc được chữ, bấm được từ.
fn legible() -> f64 { (fit() * 0.45).min(0.36) }

/// Giữ đích trong mặt bàn; phần nào nhỏ hơn khung thì canh giữa. Càng phóng to càng cho lấn ra mép, để chỗ con trỏ chỉ không bị trượt đi.
fn bound(mut g: [f64; 3]) -> [f64; 3] {
    let ((w, h), (x, y)) = (room(), extent());
    g[2] = g[2].clamp(whole().ln(), 3.4f64.ln());
    let z = g[2].exp();
    let slack = 0.75 * ((z / whole() - 1.0) / 0.4).clamp(0.0, 1.0);
    let hold = |v: f64, lo: f64, hi: f64, half: f64| { let (a, b) = (lo + half * (1.0 - slack), hi - half * (1.0 - slack)); if a >= b { (lo + hi) / 2.0 } else { v.clamp(a, b) } };
    g[0] = hold(g[0], -EDGE, x + EDGE, w / 2.0 / z);
    g[1] = hold(g[1], -GAP, y + FOOT, h / 2.0 / z);
    g
}
fn fly(goal: [f64; 3], pull: f64) {
    let mut l = L.get();
    l.goal = bound(goal);
    l.pull = pull;
    l.pin = None;
    if calm() { l.at = l.goal; l.speed = [0.0; 3]; }
    L.set(l);
    run();
}
/// Lò xo của ống kính: nhanh khi bấm nút, chậm hơn khi bay đường dài.
const QUICK: f64 = 13.0;
const LONG: f64 = 6.2;

fn run() { if !RUN.replace(true) { CLOCK.set(0.0); frame(tick); } }
fn tick(now: f64) {
    if !is_open() { RUN.set(false); return; }
    let dt = if CLOCK.get() > 0.0 { ((now - CLOCK.get()) / 1000.0).clamp(0.001, 0.2) } else { 0.016 };
    CLOCK.set(now);
    let mut l = L.get();
    let held = T.with_borrow(|t| !t.fingers.is_empty());
    let mut moving = held;
    if !held {
        let w = if l.pull > 0.0 { l.pull } else { QUICK };
        // Nghiệm đúng của lò xo tới hạn, nên không rung dù khung hình bị trễ.
        for i in 0..3 {
            let (x, v) = (l.at[i] - l.goal[i], l.speed[i]);
            let (c, e) = (v + w * x, (-w * dt).exp());
            l.at[i] = l.goal[i] + (x + c * dt) * e;
            l.speed[i] = (v - c * w * dt) * e;
        }
        if let Some([px, py, wx, wy]) = l.pin {
            let z = l.at[2].exp();
            l.at = bound([wx - px / z, wy - py / z, l.at[2]]);
            (l.goal[0], l.goal[1], l.speed[0], l.speed[1]) = (l.at[0], l.at[1], 0.0, 0.0);
        }
        let z = l.at[2].exp();
        moving = (0..2).any(|i| ((l.at[i] - l.goal[i]) * z).abs() > 0.25 || (l.speed[i] * z).abs() > 4.0) || (l.at[2] - l.goal[2]).abs() > 0.0006;
        if !moving { l.at = l.goal; l.speed = [0.0; 3]; }
        L.set(l);
    }
    paint();
    if now - SEEN.get() > 140.0 || !moving { SEEN.set(now); see(); }
    if moving { frame(tick); } else { RUN.set(false); }
}
fn paint() {
    let (Some(world), (w, h), l) = (qh("#world"), room(), L.get()) else { return };
    let z = l.at[2].exp();
    let _ = world.style().set_property("transform", &format!("translate({:.2}px,{:.2}px) scale({:.5})", w / 2.0 - l.at[0] * z, h / 2.0 - l.at[1] * z, z));
}
/// Tải những trang trong tầm nhìn; nhìn gần mới cần lớp chữ và ảnh nét.
fn see() {
    let ((w, h), l) = (room(), L.get());
    let z = l.at[2].exp();
    let (rx, ry) = (w / 2.0 / z + 300.0, h / 2.0 / z + 200.0);
    let near = z > legible();
    class("#desk", "far", !near);
    let dense = z * PAGE * win().device_pixel_ratio() > 1350.0;
    let mut todo = vec![];
    let book = D.with_borrow_mut(|d| {
        for p in &mut d.panels {
            let y = top(p.row);
            if p.x + PAGE < l.at[0] - rx || p.x > l.at[0] + rx || y + p.h < l.at[1] - ry || y > l.at[1] + ry { continue; }
            if !p.asked { p.asked = true; todo.push((p.name.clone(), false)); }
            if dense && !p.sharp && pack::contains(d.book, &format!("h{}", p.name)) { p.sharp = true; todo.push((p.name.clone(), true)); }
        }
        d.book
    });
    for (name, sharp) in todo { if sharp { sharpen(book, name); } else { load(book, name); } }
}
fn load(book: usize, name: String) {
    let key = D.with_borrow(|d| d.key.clone());
    ink::lay(book, &name);
    pack::with_url(book, &name.clone(), move |u| {
        if D.with_borrow(|d| d.key != key) { return; }
        let (Some(u), Some(img)) = (u, q(&format!("#p-{name} img"))) else {
            D.with_borrow_mut(|d| if let Some(p) = d.panels.iter_mut().find(|p| p.name == name) { p.asked = false; });
            return toast("Chưa tải được trang này. Kiểm tra mạng rồi thử lại.");
        };
        // Bản nét có thể đã tới trước.
        if img.get_attribute("src").is_none() { let _ = img.set_attribute("src", &u); }
    });
}
fn sharpen(book: usize, name: String) {
    pack::with_url(book, &format!("h{name}"), move |u| if let (Some(u), Some(img)) = (u, q(&format!("#p-{name} img"))) { let _ = img.set_attribute("src", &u); });
}
/// Ảnh vừa tải xong: lấy chiều cao thật của trang.
pub fn loaded(e: &web_sys::Event) {
    let Some(img) = e.target().and_then(|t| wasm_bindgen::JsCast::dyn_into::<web_sys::HtmlElement>(t).ok()) else { return };
    let Some(name) = img.parent_element().and_then(|p| p.get_attribute("data-arg")) else { return };
    let h = img.offset_height() as f64;
    if h > 100.0 { D.with_borrow_mut(|d| if let Some(p) = d.panels.iter_mut().find(|p| p.name == name) { p.h = h; }); }
    if let Some(p) = img.parent_element() { let _ = p.class_list().add_1("in"); }
}

// ---------- Đưa ống kính tới một chỗ ----------
fn place(name: &str) -> Option<(f64, f64, f64)> { D.with_borrow(|d| d.panels.iter().find(|p| p.name == name).map(|p| (p.x, top(p.row), p.h))) }
fn page_goal(name: &str, y: f64, share: f64) -> Option<[f64; 3]> {
    let (x, t, h) = place(name)?;
    let z = fit();
    let half = room().1 / 2.0 / z;
    // Chỗ cần nhìn ở cuối trang thì dừng ở chân trang, không để hở mặt bàn.
    let cy = (t + y * h + half * (1.0 - 2.0 * share)).min((t + h + EDGE - half).max(t + half * 0.96));
    Some([x + PAGE / 2.0, cy, z.ln()])
}
pub fn mounted(aim: Aim) {
    if let Some(old) = KEPT.take() {
        if let Some(slot) = q("#desk-slot") { let _ = slot.replace_with_with_node_1(&old); }
        ink::close();
        ink::quiet();
        class("#deck", "hidden", true);
        refill();
    }
    let fresh = L.get().pull < 0.0;
    let (x, y) = extent();
    let all = bound([x / 2.0, y / 2.0, whole().ln()]);
    if fresh { L.set(Lens { at: all, goal: all, pull: QUICK, ..Lens::default() }); }
    // Đổi bước mà vẫn mấy trang đó thì để yên chỗ đang xem. Màn hẹp thì mở vừa bề ngang trang đầu cho đọc được.
    let narrow = room().0 < 700.0;
    WANT.take();
    match aim {
        Aim::Page(s, n) => if fresh && narrow { if let Some(g) = page_goal(&format!("{s}{n}"), 0.0, 0.02) { fly(g, LONG); } },
        Aim::Track(t, s, n) => { if fresh && narrow { if let Some(g) = page_goal(&format!("{s}{n}"), 0.0, 0.02) { fly(g, LONG); } } WANT.replace(t); }
    }
    paint();
    see();
    // Lớp chữ có sẵn từ trước thì chỉ luôn.
    let want = WANT.with_borrow(|w| w.clone());
    if !want.is_empty() { mark(&want); }
}
/// Cho biểu tượng loa của bài nghe nháy lên.
fn mark(track: &str) -> bool {
    if ink::spot(track).is_none() { return false; }
    each(".ear.next", |_, el| { let _ = el.class_list().remove_1("next"); });
    each(".ear", |_, el| if el.get_attribute("data-arg").as_deref() == Some(track) { let _ = el.class_list().add_1("next"); });
    true
}
/// Bay tới đúng biểu tượng loa của bài nghe và cho nó nháy.
pub fn point(track: &str) -> bool {
    let Some((name, y)) = ink::spot(track) else { return false };
    mark(track);
    if L.get().goal[2].exp() < legible() || room().0 < 700.0 { if let Some(g) = page_goal(&name, y / 1e4, 0.2) { fly(g, LONG); } } else { follow(&name, y); }
    true
}
/// Lớp chữ của một trang vừa sẵn sàng.
pub fn laid() {
    let want = WANT.with_borrow(|w| w.clone());
    if !want.is_empty() && mark(&want) { WANT.take(); }
}
/// Đang đọc tới dòng này: nếu dòng ra khỏi tầm mắt thì đưa ống kính theo.
pub fn follow(name: &str, y: f64) {
    if now() - HANDS.get() < 4000.0 { return; }
    let (Some((x, t, tall)), l, (w, h)) = (place(name), L.get(), room()) else { return };
    let z = l.goal[2].exp();
    if z < legible() { return; }
    let (cy, half) = (t + y / 1e4 * tall, h / 2.0 / z);
    let off = x + PAGE < l.goal[0] - w / 4.0 / z || x > l.goal[0] + w / 4.0 / z;
    if off || cy < l.goal[1] - half * 0.8 || cy > l.goal[1] + half * 0.6 { fly([if off { x + PAGE / 2.0 } else { l.goal[0] }, cy + half * 0.3, l.goal[2]], LONG); }
}
pub fn camera(what: &str) {
    HANDS.set(now());
    let l = L.get();
    let (x, y) = extent();
    match what {
        "all" => fly([x / 2.0, y / 2.0, whole().ln()], LONG),
        "in" => fly([l.goal[0], l.goal[1], l.goal[2] + 1.4f64.ln()], QUICK),
        "out" => fly([l.goal[0], l.goal[1], l.goal[2] - 1.4f64.ln()], QUICK),
        _ => {}
    }
}
fn nearest() -> String {
    let l = L.get();
    D.with_borrow(|d| d.panels.iter().min_by(|a, b| { let k = |p: &Panel| (p.x + PAGE / 2.0 - l.goal[0]).abs() + (top(p.row) + p.h / 2.0 - l.goal[1]).abs(); k(a).total_cmp(&k(b)) }).map(|p| p.name.clone()).unwrap_or_default())
}
/// Bấm một trang khi đang nhìn từ xa thì chúi vào trang đó.
pub fn panel(name: &str) {
    if L.get().goal[2].exp() < legible() { HANDS.set(now()); if let Some(g) = page_goal(name, 0.0, 0.02) { fly(g, LONG); } }
}
fn step_page(by: isize) {
    let here = nearest();
    let next = D.with_borrow(|d| { let i = d.panels.iter().position(|p| p.name == here)? as isize + by; d.panels.get(usize::try_from(i).ok()?).map(|p| p.name.clone()) });
    if let Some(g) = next.and_then(|n| page_goal(&n, 0.0, 0.02)) { HANDS.set(now()); fly(g, QUICK); }
}
pub fn key(k: &str) -> bool {
    if !is_open() { return false; }
    if k == "Escape" && ink::is_open() { ink::close(); return true; }
    let l = L.get();
    let leap = room().1 * 0.35 / l.goal[2].exp();
    match k {
        "+" | "=" => camera("in"), "-" => camera("out"), "0" | "Escape" => camera("all"),
        "ArrowLeft" => step_page(-1), "ArrowRight" => step_page(1),
        "ArrowDown" | "PageDown" => { HANDS.set(now()); fly([l.goal[0], l.goal[1] + leap, l.goal[2]], QUICK) }
        "ArrowUp" | "PageUp" => { HANDS.set(now()); fly([l.goal[0], l.goal[1] - leap, l.goal[2]], QUICK) }
        _ => return false,
    }
    true
}
pub fn resized() { if is_open() { let g = L.get().goal; fly(g, QUICK); paint(); } }

// ---------- Tay người ----------
fn local(x: f64, y: f64) -> (f64, f64) {
    let r = q("#desk").map(|d| d.get_bounding_client_rect());
    let (w, h) = room();
    r.map_or((0.0, 0.0), |r| (x - r.left() - w / 2.0, y - r.top() - h / 2.0))
}
/// Kéo quá mép thì nặng tay dần, buông ra lò xo đưa về.
fn shove(l: &mut Lens, dx: f64, dy: f64) {
    let z = l.at[2].exp();
    let b = bound(l.at);
    for (i, d) in [(0, -dx / z), (1, -dy / z)] {
        let over = l.at[i] - b[i];
        l.at[i] += if over * d > 0.0 { d * 0.32 } else { d };
    }
}
fn squeeze(l: &mut Lens, k: f64, x: f64, y: f64) {
    let z = l.at[2].exp();
    let lo = (whole() * 0.75).ln();
    let next = (l.at[2] + k.ln()).clamp(lo, 3.8f64.ln());
    let (wx, wy) = (l.at[0] + x / z, l.at[1] + y / z);
    l.at[2] = next;
    let z2 = next.exp();
    l.at[0] = wx - x / z2;
    l.at[1] = wy - y / z2;
}
pub fn down(e: &PointerEvent) {
    if e.pointer_type() == "mouse" && e.button() != 0 { return; }
    let t0 = now();
    T.with_borrow_mut(|t| {
        t.fingers.retain(|f| f.id != e.pointer_id());
        if t.fingers.is_empty() { t.travel = 0.0; t.speed = (0.0, 0.0); }
        t.fingers.push(Finger { id: e.pointer_id(), x: e.client_x() as f64, y: e.client_y() as f64 });
        t.last = t0;
    });
    // Chụp lại ngay cả khi đang trôi.
    let mut l = L.get();
    l.speed = [0.0; 3];
    l.goal = l.at;
    l.pin = None;
    L.set(l);
}
pub fn moved(e: &PointerEvent) {
    let mut l = L.get();
    let hit = T.with_borrow_mut(|t| {
        let Some(i) = t.fingers.iter().position(|f| f.id == e.pointer_id()) else { return false };
        let (x, y) = (e.client_x() as f64, e.client_y() as f64);
        let old = t.fingers[i];
        let (dx, dy) = (x - old.x, y - old.y);
        t.travel += dx.abs() + dy.abs();
        let stamp = now();
        let dt = (stamp - t.last).max(1.0) / 1000.0;
        t.last = stamp;
        if t.fingers.len() == 1 {
            // Run tay dưới 6 điểm ảnh vẫn là bấm.
            if t.travel >= 6.0 { shove(&mut l, dx, dy); let k = 0.35; t.speed = (t.speed.0 * (1.0 - k) + dx / dt * k, t.speed.1 * (1.0 - k) + dy / dt * k); }
        } else if i < 2 {
            let o = t.fingers[1 - i];
            let span = |a: (f64, f64), b: (f64, f64)| ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt().max(24.0);
            let mid = local((x + o.x) / 2.0, (y + o.y) / 2.0);
            squeeze(&mut l, span((x, y), (o.x, o.y)) / span((old.x, old.y), (o.x, o.y)), mid.0, mid.1);
            shove(&mut l, dx / 2.0, dy / 2.0);
            t.speed = (0.0, 0.0);
        }
        t.fingers[i].x = x;
        t.fingers[i].y = y;
        true
    });
    if !hit { return; }
    HANDS.set(now());
    l.goal = l.at;
    L.set(l);
    run();
}
/// Trả về `true` nếu vừa kéo, để cú bấm theo sau bị bỏ qua.
pub fn up(e: &PointerEvent) -> bool {
    let (left, travel, speed, idle, double) = T.with_borrow_mut(|t| {
        let had = t.fingers.len();
        t.fingers.retain(|f| f.id != e.pointer_id());
        if had == t.fingers.len() { return (9, 0.0, (0.0, 0.0), 0.0, false); }
        let stamp = now();
        let (x, y) = (e.client_x() as f64, e.client_y() as f64);
        let mut double = false;
        if t.fingers.is_empty() && t.travel < 6.0 {
            double = stamp - t.tap.2 < 320.0 && (x - t.tap.0).abs() + (y - t.tap.1).abs() < 40.0;
            t.tap = if double { (0.0, 0.0, 0.0) } else { (x, y, stamp) };
        }
        (t.fingers.len(), t.travel, t.speed, stamp - t.last, double)
    });
    if left != 0 { return false; }
    let l = L.get();
    if double { return dive(e.client_x() as f64, e.client_y() as f64); }
    if travel < 6.0 { fly(l.goal, QUICK); return false; }
    // Quăng: đích là chỗ mặt bàn sẽ trôi tới, lò xo nhận đúng vận tốc của tay.
    let z = l.at[2].exp();
    let v = if idle > 90.0 { (0.0, 0.0) } else { speed };
    let mut l = l;
    l.speed = [-v.0 / z, -v.1 / z, 0.0];
    L.set(l);
    fly([l.at[0] - v.0 / z * 0.3, l.at[1] - v.1 / z * 0.3, l.at[2]], if v.0.abs() + v.1.abs() > 60.0 { LONG } else { QUICK });
    true
}
pub fn cancel_if() { if T.with_borrow(|t| !t.fingers.is_empty()) { cancel(); } }
fn cancel() { T.with_borrow_mut(|t| t.fingers.clear()); let g = L.get().at; fly(g, QUICK); }
/// Bấm đúp: chúi vào đúng chỗ đó; đang ở gần rồi thì lùi về vừa trang.
fn dive(x: f64, y: f64) -> bool {
    HANDS.set(now());
    let l = L.get();
    let (z, f) = (l.at[2].exp(), fit());
    let p = local(x, y);
    let (wx, wy) = (l.at[0] + p.0 / z, l.at[1] + p.1 / z);
    let to = if z < f * 0.8 { f } else if z < f * 1.5 { f * 2.1 } else { f };
    fly(if to == f { let n = wx.div_euclid(PAGE) * PAGE + PAGE / 2.0; [n, wy, to.ln()] } else { [wx, wy, to.ln()] }, 9.0);
    true
}
/// Lăn lên thì phóng to, lăn xuống thì thu nhỏ, quanh đúng chỗ con trỏ chỉ. `fine` là chụm trên bàn di, bước rất nhỏ.
pub fn wheel(fine: bool, dy: f64, x: f64, y: f64) {
    HANDS.set(now());
    let mut l = L.get();
    let k = if fine { -dy.clamp(-80.0, 80.0) * 0.0085 } else { -dy.clamp(-240.0, 240.0) * 0.0021 };
    l.goal[2] = (l.goal[2] + k).clamp(whole().ln(), 3.4f64.ln());
    let (p, z) = (local(x, y), l.at[2].exp());
    // Con trỏ đứng yên thì giữ điểm cũ, để nhiều nấc lăn liền nhau không trôi dần.
    let same = l.pin.is_some_and(|q| (q[0] - p.0).abs() + (q[1] - p.1).abs() < 3.0);
    if !same { l.pin = Some([p.0, p.1, l.at[0] + p.0 / z, l.at[1] + p.1 / z]); }
    l.pull = 18.0;
    if calm() { l.at[2] = l.goal[2]; }
    L.set(l);
    run();
}
