//! Lớp chữ nằm trên ảnh trang sách: bấm một từ thì ra thẻ, tô một đoạn thì hỏi được.
//! Dữ liệu là tài liệu `x{s|b}{trang}` trong kho sách, mỗi dòng: `y0 y1|chữ|x0 x1 x2 …` (phần vạn bề ngang, bề cao).
use crate::{dom::*, learn, pack, state, view::{self, icon, mixed, toned, zh}};
use hoc_core::words::{Word, book};
use std::cell::{Cell, RefCell};
use web_sys::PointerEvent;

#[derive(Clone, Copy)]
struct Glyph { c: char, x0: f64, x1: f64, y0: f64, y1: f64, line: usize }
thread_local! {
    static PAGE: RefCell<Vec<Glyph>> = const { RefCell::new(vec![]) };
    /// Trang của lớp chữ đang hiện.
    static SHOWN: RefCell<String> = const { RefCell::new(String::new()) };
    static MARKING: Cell<bool> = const { Cell::new(false) };
    static FROM: Cell<Option<usize>> = const { Cell::new(None) };
    static PICKED: RefCell<String> = const { RefCell::new(String::new()) };
}

fn parse(text: &str) -> Vec<Glyph> {
    let mut out = vec![];
    for (line, l) in text.lines().enumerate() {
        let mut f = l.splitn(3, '|');
        let (Some(ys), Some(xs), Some(chars)) = (f.next(), f.next(), f.next()) else { continue };
        let num = |s: &str| s.split(' ').filter_map(|n| n.parse::<f64>().ok()).collect::<Vec<_>>();
        let (y, x) = (num(ys), num(xs));
        if y.len() < 2 { continue; }
        for (i, c) in chars.chars().enumerate() {
            let (Some(x0), Some(x1)) = (x.get(i), x.get(i + 1)) else { break };
            out.push(Glyph { c, x0: *x0, x1: *x1, y0: y[0], y1: y[1], line });
        }
    }
    out
}

/// Cắt một dãy chữ thành từ, ưu tiên từ dài nhất có trong sách. Trả về (vị trí, số chữ, từ).
fn segment(chars: &[char]) -> Vec<(usize, usize, Option<&'static Word>)> {
    let mut out = vec![];
    let mut i = 0;
    while i < chars.len() {
        let hit = (1..=4.min(chars.len() - i)).rev().find_map(|k| { let s: String = chars[i..i + k].iter().collect(); book().find(&s).map(|w| (k, w)) });
        match hit { Some((k, w)) => { out.push((i, k, Some(w))); i += k; } None => { out.push((i, 1, None)); i += 1; } }
    }
    out
}

/// Bỏ lớp chữ của trang cũ khi lật trang.
pub fn clear() {
    PAGE.take();
    SHOWN.take();
    html("#ink", "");
    close();
}
/// Tải lớp chữ của trang `name` rồi đặt lên ảnh.
pub fn lay(n: usize, name: &str) {
    let key = format!("x{name}");
    let ready = pack::contains(n, &key);
    class("#mark", "hidden", !ready);
    if !ready { return; }
    let id = format!("{n}-{key}");
    SHOWN.replace(id.clone());
    pack::with_text(n, &key, move |t| {
        if SHOWN.with_borrow(|s| *s != id) { return; }
        let Some(t) = t else { return };
        let page = parse(&t);
        let chars: Vec<char> = page.iter().map(|g| g.c).collect();
        let mut out = String::new();
        for (at, len, w) in segment(&chars) {
            let Some(w) = w else { continue };
            let (a, b) = (page[at], page[at + len - 1]);
            // Từ bị ngắt xuống dòng thì bỏ qua.
            if a.line != b.line { continue; }
            out += &format!(r#"<button class="hit" data-act="word" data-arg="{0}" aria-label="{0}: {1}" style="left:{2:.2}%;top:{3:.2}%;width:{4:.2}%;height:{5:.2}%"></button>"#, w.zh, w.vi, a.x0 / 100.0, a.y0 / 100.0, (b.x1 - a.x0) / 100.0, (a.y1 - a.y0) / 100.0);
        }
        PAGE.replace(page);
        html("#ink", &(out + r#"<div id="wash"></div>"#));
    });
}

// ---------- Bấm một từ: thẻ ghi nhớ ngay trên trang ----------
pub fn word(arg: &str) {
    let Some(w) = book().find(arg) else { return };
    learn::say('A', w.zh);
    panel(&format!(r#"<div class="flash"><div class="big n{}">{}</div><button class="btn main" data-act="reveal" data-arg="{}">Xem nghĩa</button></div>"#, w.zh.chars().count(), zh(w.zh), w.zh));
    focus("#ask .btn.main");
}
pub fn reveal(arg: &str) {
    let Some(w) = book().find(arg) else { return };
    panel(&format!(r##"<div class="flash open"><div class="big n{}">{}</div><div><h2>{}</h2><p class="read"><span>{}</span> {}</p><p class="note">{}</p></div></div>
        <div class="row"><button class="btn icon" data-act="say" data-arg="A{z}" aria-label="Nghe">{sound}</button><button class="btn nope" data-act="know" data-arg="0{z}">Chưa nhớ</button><button class="btn yes" data-act="know" data-arg="1{z}">Đã nhớ</button></div>
        <div class="eg"><p>{ex}<button class="btn icon" data-act="say" data-arg="A{exs}" aria-label="Nghe câu ví dụ">{sound}</button></p><p>{expy}</p><p>{exvi}</p></div>"##,
        w.zh.chars().count(), toned(w), w.vi, w.py, w.hv, mixed(w.note), z = w.zh, sound = icon("sound"), ex = zh(w.ex), exs = w.ex, expy = w.ex_py, exvi = w.ex_vi));
}
/// Ghi nhận nhớ hay chưa, để từ quay lại đúng lúc ở mục Ôn tập.
pub fn know(arg: &str) {
    let mut c = arg.chars();
    let yes = c.next() == Some('1');
    state::mark(c.as_str(), yes);
    toast(if yes { "Đã ghi là nhớ. Từ này sẽ quay lại đúng lúc sắp quên." } else { "Đã đưa vào mục Ôn tập." });
    view::header();
    close();
}

// ---------- Tô một đoạn để hỏi ----------
pub fn marking() -> bool { MARKING.get() }
pub fn toggle() { set_marking(!MARKING.get()); if MARKING.get() { toast("Kéo ngang qua đoạn chưa hiểu, như tô bút dạ quang."); } }
fn set_marking(on: bool) {
    MARKING.set(on);
    class("#folio", "marking", on);
    if let Some(b) = q("#mark") { let _ = b.set_attribute("aria-pressed", if on { "true" } else { "false" }); }
}
/// Chữ gần điểm chạm nhất; lệch dòng bị phạt nặng hơn lệch ngang.
fn nearest(e: &PointerEvent) -> Option<usize> {
    let r = q("#ink")?.get_bounding_client_rect();
    let (x, y) = ((e.client_x() as f64 - r.left()) / r.width() * 1e4, (e.client_y() as f64 - r.top()) / r.height() * 1e4);
    let gap = |a: f64, b: f64, v: f64| if v < a { a - v } else if v > b { v - b } else { 0.0 };
    PAGE.with_borrow(|p| p.iter().enumerate().map(|(i, g)| (i, gap(g.x0, g.x1, x) + 4.0 * gap(g.y0, g.y1, y))).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0))
}
pub fn down(e: &PointerEvent) {
    if e.button() != 0 { return; }
    let at = nearest(e);
    FROM.set(at);
    if let Some(i) = at { paint(i, i); }
}
pub fn moved(e: &PointerEvent) {
    let (Some(a), Some(b)) = (FROM.get(), if FROM.get().is_some() { nearest(e) } else { None }) else { return };
    paint(a.min(b), a.max(b));
}
fn paint(a: usize, b: usize) {
    let (mut out, mut text) = (String::new(), String::new());
    PAGE.with_borrow(|p| {
        let mut i = a;
        while i <= b.min(p.len().saturating_sub(1)) {
            let mut j = i;
            while j < b && j + 1 < p.len() && p[j + 1].line == p[i].line { j += 1; }
            out += &format!(r#"<i style="left:{:.2}%;top:{:.2}%;width:{:.2}%;height:{:.2}%"></i>"#, p[i].x0 / 100.0, p[i].y0 / 100.0, (p[j].x1 - p[i].x0) / 100.0, (p[i].y1 - p[i].y0) / 100.0);
            text.extend(p[i..=j].iter().map(|g| g.c));
            i = j + 1;
        }
    });
    PICKED.replace(text);
    html("#wash", &out);
}
pub fn up() {
    if FROM.take().is_none() { return; }
    set_marking(false);
    explain();
}
/// Giải thích sẵn từng từ trong đoạn đã tô, rồi cho hỏi thêm.
fn explain() {
    let t = PICKED.with_borrow(|t| t.trim().to_string());
    if t.is_empty() { return; }
    let chars: Vec<char> = t.chars().filter(|c| ('\u{3400}'..='\u{9fff}').contains(c)).collect();
    let mut seen: Vec<&str> = vec![];
    let (mut rows, mut unknown) = (String::new(), String::new());
    for (at, _, w) in segment(&chars) {
        match w {
            Some(w) if !seen.contains(&w.zh) => { seen.push(w.zh); rows += &format!(r#"<li><button data-act="word" data-arg="{}">{}<span><b>{}</b> <span class="py">{}</span></span></button></li>"#, w.zh, toned(w), w.vi, w.py); }
            None if !unknown.contains(chars[at]) => unknown.push(chars[at]),
            _ => {}
        }
    }
    // Đoạn trùng câu mẫu thì có luôn bản dịch.
    let bare = |s: &str| s.chars().filter(|c| ('\u{3400}'..='\u{9fff}').contains(c)).collect::<String>();
    let whole: String = chars.iter().collect();
    let known = book().words.iter().find(|w| whole.chars().count() > 2 && bare(w.ex) == whole).map(|w| format!(r#"<p class="py">{}</p><p>{}</p>"#, w.ex_py, w.ex_vi)).unwrap_or_default();
    panel(&format!(r#"<p class="passage">{}<button class="btn icon" data-act="aloud" aria-label="Đọc đoạn này">{}</button></p>{known}<ul class="gist">{rows}</ul>{}
        <div class="question-box"><label for="wonder">Bạn chưa hiểu chỗ nào?</label><input id="wonder" autocomplete="off" placeholder="Để trống thì hỏi nghĩa và ngữ pháp cả đoạn"></div>
        <div class="row"><button class="btn main" data-act="ask-ai" data-arg="claude">Hỏi Claude</button><button class="btn" data-act="ask-ai" data-arg="chatgpt">Hỏi ChatGPT</button><button class="btn" data-act="ask-ai" data-arg="copy">Chép câu hỏi</button></div>"#,
        if chars.is_empty() { escape(&t) } else { zh(&escape(&t)) }, icon("sound"),
        if unknown.is_empty() { String::new() } else { format!(r#"<p class="hint">Chưa có trong từ vựng HSK 1 tới 3: {}</p>"#, zh(&unknown.chars().map(String::from).collect::<Vec<_>>().join(" "))) }));
}
pub fn aloud() { crate::speak_aloud(&PICKED.with_borrow(|t| t.clone())); }
/// Mở trợ lý ở tab mới với câu hỏi soạn sẵn; người học tự bấm gửi.
pub fn ask(who: &str) {
    let t = PICKED.with_borrow(|t| t.trim().to_string());
    let more = q("#wonder").and_then(|e| get_str(&e, "value")).map(|s| s.trim().to_string()).unwrap_or_default();
    let mut said = format!("Mình là người Việt đang học tiếng Trung HSK {}. Trong sách có đoạn này:\n\n「{t}」\n\n", state::volume());
    said += if more.is_empty() { "Hãy dịch sang tiếng Việt, ghi pinyin, giải thích từng từ và ngữ pháp thật dễ hiểu, rồi cho mình 2 câu ví dụ tương tự." } else { &more };
    let base = match who { "claude" => "https://claude.ai/new?q=", "chatgpt" => "https://chatgpt.com/?q=", _ => {
        if let Some(f) = get(&win(), "navigator/clipboard").and_then(|c| Some((method(&c, "writeText")?, c))) { let _ = f.0.call1(&f.1, &said.as_str().into()); }
        return toast("Đã chép câu hỏi. Dán vào chỗ nào bạn muốn hỏi.");
    } };
    let _ = win().open_with_url_and_target_and_features(&format!("{base}{}", js_sys::encode_uri_component(&said)), "_blank", "noopener");
}

fn panel(inner: &str) {
    html("#ask", &format!(r#"<button class="btn icon ask-close" data-act="ask-close" aria-label="Đóng">{}</button>{inner}"#, icon("close")));
    class("#ask", "open", true);
}
pub fn close() {
    class("#ask", "open", false);
    html("#wash", "");
}
pub fn is_open() -> bool { q("#ask.open").is_some() }
