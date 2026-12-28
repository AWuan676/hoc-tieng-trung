//! Bảng tập viết: nét chữ chạy theo thứ tự và chấm nét người dùng viết.
use crate::{dom::*, view::{icon, zh}};
use hoc_core::{stroke::{P, Stroke, length, matches, parse}, words::{Word, book}};
use std::{cell::RefCell, collections::HashMap, fmt::Write, rc::Rc};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{Element, PointerEvent, Response};

#[derive(Clone, Copy, PartialEq, Default)]
enum Mode { #[default] Demo, Trace, Recall }

#[derive(Default)]
struct Pad { word: Option<&'static Word>, glyph: char, strokes: Rc<Vec<Stroke>>, at: usize, misses: u32, total: u32, line: Option<Vec<P>>, mode: Mode, run: u32 }

thread_local! {
    static S: RefCell<Pad> = RefCell::default();
    static CACHE: RefCell<HashMap<char, Rc<Vec<Stroke>>>> = RefCell::default();
}

async fn strokes(c: char) -> Option<Rc<Vec<Stroke>>> {
    if let Some(s) = CACHE.with_borrow(|m| m.get(&c).cloned()) { return Some(s); }
    let res: Response = JsFuture::from(win().fetch_with_str(&format!("strokes/{:x}.txt", c as u32))).await.ok()?.unchecked_into();
    if !res.ok() { return None; }
    let s = Rc::new(parse(&JsFuture::from(res.text().ok()?).await.ok()?.as_string()?));
    CACHE.with_borrow_mut(|m| m.insert(c, s.clone()));
    Some(s)
}

const FLIP: &str = r#"transform="translate(0 900) scale(1 -1)""#;

fn line(points: &[P]) -> String {
    let mut d = String::new();
    for (i, p) in points.iter().enumerate() { let _ = write!(d, "{}{:.0} {:.0}", if i == 0 { 'M' } else { 'L' }, p.0, p.1); }
    d
}
/// Các nét lần lượt chạy bằng CSS: đường giữa rất dày, được cắt theo viền nét.
fn running(s: &[Stroke], mut delay: f64, class: &str) -> String {
    thread_local!(static ID: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
    let mut out = format!("<g {FLIP}>");
    for k in s {
        let id = ID.with(|i| { i.set(i.get() + 1); i.get() });
        let len = length(&k.median) + 220.0;
        let time = 0.18 + len / 1900.0;
        let _ = write!(out, r#"<clipPath id="k{id}"><path d="{}"/></clipPath><path class="{class}" clip-path="url(#k{id})" d="{}" style="--len:{len:.0};animation-duration:{time:.2}s;animation-delay:{delay:.2}s"/>"#, k.outline, line(&k.median));
        delay += time + 0.12;
    }
    out + "</g>"
}
fn solid(s: &[Stroke], class: &str) -> String {
    format!(r#"<g {FLIP} class="{class}">{}</g>"#, s.iter().map(|k| format!(r#"<path d="{}"/>"#, k.outline)).collect::<String>())
}

/// Cho mọi khung chữ khớp bộ chọn tự viết ra, chữ sau nối chữ trước.
pub fn play_glyphs(sel: &'static str) {
    let mut frames: Vec<(Element, char)> = vec![];
    let Ok(list) = doc().query_selector_all(sel) else { return };
    for el in (0..list.length()).filter_map(|i| list.get(i)?.dyn_into::<Element>().ok()) {
        if let Some(c) = el.get_attribute("data-char").and_then(|c| c.chars().next()) { frames.push((el, c)); }
    }
    spawn_local(async move {
        let mut delay = 0.15;
        for (el, c) in frames {
            match strokes(c).await {
                Some(s) => {
                    el.set_inner_html(&(solid(&s, "ghost") + &running(&s, delay, "run")));
                    delay += s.iter().map(|k| 0.3 + (length(&k.median) + 220.0) / 1900.0).sum::<f64>();
                }
                None => el.set_inner_html(&format!(r#"<text x="512" y="860" text-anchor="middle" font-size="900">{c}</text>"#)),
            }
        }
    });
}

pub fn open(lesson: usize, pick: &str) {
    let words = book().of(lesson);
    // `pick` là một từ, hoặc một chữ cần tập nằm trong từ nào đó của bài.
    let w = words.iter().find(|w| w.zh == pick).or_else(|| words.iter().find(|w| !pick.is_empty() && w.zh.contains(pick))).unwrap_or(&words[0]);
    let rail: String = words.iter().map(|x| format!(r##"<a href="#/bai/{lesson}/viet/{}" {}>{}<small>{}</small></a>"##, encode(x.zh), if x.zh == w.zh { r#"aria-current="true""# } else { "" }, zh(x.zh), x.vi)).collect();
    let mut chars: Vec<char> = vec![];
    for c in w.zh.chars() { if !chars.contains(&c) { chars.push(c); } }
    let tabs: String = if chars.len() > 1 { chars.iter().map(|c| format!(r#"<button class="btn" data-act="char" data-arg="{c}">{}</button>"#, zh(&c.to_string()))).collect() } else { String::new() };
    html("#app", &format!(r##"<section class="desk"><div class="bar"><a class="btn icon" href="#/bai/{lesson}" aria-label="Về bài học">{}</a><span>Tập viết</span><button class="btn icon nut-nhac" data-act="music" aria-label="Âm thanh và nhạc nền"><svg class="ico" viewBox="0 0 24 24" aria-hidden="true"><path d="M9 18V6l10-2v11.500M9 18a2.500 2.500 0 1 1-5 0 2.500 2.500 0 0 1 5 0zM19 15.500a2.500 2.500 0 1 1-5 0 2.500 2.500 0 0 1 5 0z"/></svg></button></div>
      <div class="desk-main"><div class="desk-info"><h1>{}</h1><p class="read"><span>{}</span> {}</p><div class="row chars">{tabs}</div><p id="hint" role="status"></p>
        <div class="row"><button class="btn" data-act="pad" data-arg="demo">{}Xem nét</button><button class="btn" data-act="pad" data-arg="trace">{}Tô theo</button><button class="btn" data-act="pad" data-arg="recall">Tự nhớ</button><button class="btn icon" data-act="say" data-arg="A{}" aria-label="Nghe">{}</button></div></div>
        <svg id="pad" viewBox="0 0 1024 1024" aria-label="Ô tập viết"><path class="grid" d="M512 0V1024M0 512H1024M0 0 1024 1024M1024 0 0 1024"/><g id="under"></g><g id="done"></g><g id="over"></g><path id="wet"/></svg></div>
      <nav class="rail" aria-label="Từ trong bài">{rail}</nav></section>"##, icon("back"), w.vi, w.py, w.hv, icon("again"), icon("brush"), w.zh, icon("sound")));
    S.with_borrow_mut(|s| s.word = Some(w));
    if let Some(el) = q(".rail [aria-current]") {
        let o = js_sys::Object::new();
        for (k, v) in [("inline", "center"), ("block", "nearest")] { let _ = js_sys::Reflect::set(&o, &k.into(), &v.into()); }
        if let Some(f) = method(&el, "scrollIntoView") { let _ = f.call1(&el, &o); }
    }
    character(&chars.iter().find(|c| pick == c.to_string()).unwrap_or(&chars[0]).to_string());
}

pub fn character(c: &str) {
    let Some(c) = c.chars().next() else { return };
    let run = S.with_borrow_mut(|s| { s.glyph = c; s.run += 1; s.strokes = Rc::default(); s.run });
    each("[data-act=char]", |_, el| { let _ = el.set_attribute("aria-pressed", if el.get_attribute("data-arg").as_deref() == Some(c.encode_utf8(&mut [0; 4])) { "true" } else { "false" }); });
    spawn_local(async move {
        let got = strokes(c).await;
        if S.with_borrow(|s| s.run) != run { return; }
        match got {
            Some(k) => { S.with_borrow_mut(|s| s.strokes = k); mode("demo"); }
            None => text("#hint", "Không tải được nét chữ. Kiểm tra mạng rồi bấm lại."),
        }
    });
}

pub fn mode(name: &str) {
    let m = match name { "trace" => Mode::Trace, "recall" => Mode::Recall, _ => Mode::Demo };
    let (k, c) = S.with_borrow_mut(|s| { s.mode = m; s.at = 0; s.misses = 0; s.total = 0; s.line = None; (s.strokes.clone(), s.glyph) });
    if k.is_empty() { return character(&c.to_string()); }
    each("[data-act=pad]", |_, el| { let _ = el.set_attribute("aria-pressed", if el.get_attribute("data-arg").as_deref() == Some(name) { "true" } else { "false" }); });
    html("#done", "");
    html("#under", &if m == Mode::Recall { String::new() } else { solid(&k, "ghost") });
    html("#over", &if m == Mode::Demo { running(&k, 0.2, "run") } else { String::new() });
    if let Some(w) = q("#wet") { let _ = w.set_attribute("d", ""); }
    text("#hint", &match m {
        Mode::Demo => format!("{} nét. Xem thứ tự, rồi bấm Tô theo.", k.len()),
        Mode::Trace => "Tô từng nét lên chữ mờ, đúng thứ tự.".into(),
        Mode::Recall => "Viết lại cả chữ từ trí nhớ. Sai hai lần sẽ có gợi ý.".into(),
    });
}

fn point(e: &PointerEvent) -> Option<P> {
    let r = q("#pad")?.get_bounding_client_rect();
    Some(((e.client_x() as f64 - r.left()) * 1024.0 / r.width(), 900.0 - (e.client_y() as f64 - r.top()) * 1024.0 / r.height()))
}
fn wet(points: &[P]) {
    if let Some(w) = q("#wet") {
        let _ = w.set_attribute("d", &line(&points.iter().map(|p| (p.0, 900.0 - p.1)).collect::<Vec<_>>()));
        let _ = w.set_attribute("class", "");
    }
}
pub fn down(e: &PointerEvent) {
    let Some(p) = point(e) else { return };
    if S.with_borrow(|s| s.strokes.is_empty()) { return; }
    // Đang xem mẫu hoặc đã viết xong mà đặt bút thì bắt đầu lượt mới.
    let (m, ended) = S.with_borrow(|s| (s.mode, s.at >= s.strokes.len()));
    if m == Mode::Demo { mode("trace") } else if ended { mode(if m == Mode::Recall { "recall" } else { "trace" }) }
    if let Some(el) = q("#pad") { let _ = el.set_pointer_capture(e.pointer_id()); }
    S.with_borrow_mut(|s| s.line = Some(vec![p]));
}
pub fn draw(e: &PointerEvent) {
    let Some(p) = point(e) else { return };
    let pts = S.with_borrow_mut(|s| {
        let l = s.line.as_mut()?;
        let last = l[l.len() - 1];
        if (p.0 - last.0).hypot(p.1 - last.1) < 5.0 { return None; }
        l.push(p);
        Some(l.clone())
    });
    if let Some(pts) = pts { wet(&pts); }
}
pub fn up() {
    let Some((ok, i, k, misses, total)) = S.with_borrow_mut(|s| {
        let l = s.line.take()?;
        let i = s.at;
        let ok = matches(&l, &s.strokes, i);
        if ok { s.at += 1; s.misses = 0; } else { s.misses += 1; s.total += 1; }
        Some((ok, i, s.strokes.clone(), s.misses, s.total))
    }) else { return };
    if let Some(w) = q("#wet") { let _ = w.set_attribute("class", if ok { "dry" } else { "bad" }); }
    if ok {
        html("#over", "");
        if let Some(d) = q("#done") { let _ = d.insert_adjacent_html("beforeend", &solid(&k[i..=i], "set")); }
        let left = k.len() - i - 1;
        text("#hint", &if left > 0 { format!("Đúng rồi, còn {left} nét.") } else if total == 0 { "Viết xong, không sai nét nào!".into() } else { format!("Viết xong, sai {total} lần. Đặt bút để viết lại.") });
        if left == 0 { let c = S.with_borrow(|s| s.glyph); crate::learn::char_written(c); class("#pad", "won", true); after(900, || class("#pad", "won", false)); }
    } else {
        text("#hint", if misses >= 2 { "Nét này đi như hình gợi ý." } else { "Chưa đúng nét này, thử lại nhé." });
        if misses >= 2 { html("#over", &running(&k[i..=i], 0.0, "run hint")); }
    }
}
pub fn cancel() {
    S.with_borrow_mut(|s| s.line = None);
    if let Some(w) = q("#wet") { let _ = w.set_attribute("d", ""); }
}
