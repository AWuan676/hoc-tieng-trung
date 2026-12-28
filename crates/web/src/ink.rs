//! Lớp chữ nằm trên ảnh trang sách: bấm một từ thì ra thẻ, tô một đoạn thì hỏi được.
//! Dữ liệu là tài liệu `y{s|b}{trang}` trong kho sách. Dòng chữ: `y0 y1|x0 x1 x2 …|chữ` (phần vạn bề ngang, bề cao);
//! `@bài x0 y0 x1 y1` là chỗ có biểu tượng loa; `>bài giây giây x0 y0 x1 y1` là một dòng và khoảng được đọc trong băng.
use crate::{desk, dom::*, hanzii, hear, learn, pack, state, teacher, view::{self, icon, mixed, toned, zh}};
use hoc_core::words::{Word, book, cut, han, look};
use std::{cell::{Cell, RefCell}, collections::HashMap};
use wasm_bindgen::JsCast;
use web_sys::PointerEvent;

#[derive(Clone, Copy)]
struct Glyph { c: char, x0: f64, x1: f64, y0: f64, y1: f64, line: usize }
struct Say { track: String, from: f64, to: f64, page: String, x0: f64, y0: f64, x1: f64, y1: f64 }
thread_local! {
    static PAGES: RefCell<HashMap<String, Vec<Glyph>>> = RefCell::default();
    static SAYS: RefCell<Vec<Say>> = const { RefCell::new(vec![]) };
    /// Bài nghe → (trang, bề cao) của biểu tượng loa.
    static SPOTS: RefCell<HashMap<String, (String, f64)>> = RefCell::default();
    /// Dòng đang được đọc.
    static NOW: Cell<Option<usize>> = const { Cell::new(None) };
    /// Trang đang tô.
    static ON: RefCell<String> = const { RefCell::new(String::new()) };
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

/// Cắt cả trang thành từ. Dòng dưới chỉ được nối vào dòng trên khi là đoạn văn chảy tiếp, để hai ô cạnh nhau trong bảng không dính thành một từ.
fn segment(page: &[Glyph]) -> Vec<(usize, usize, Option<&'static Word>)> {
    let mut out = vec![];
    let mut from = 0;
    let mut row = 0;
    for i in 1..=page.len() {
        if i < page.len() && page[i].line == page[i - 1].line { continue; }
        let flows = page.get(i).is_some_and(|b| {
            let (a, z) = (page[row], page[i - 1]);
            let tall = a.y1 - a.y0;
            z.x1 - a.x0 > 3000.0 && b.x0 < a.x0 + 400.0 && b.x0 > a.x0 - 900.0 && b.y0 > a.y0 + tall * 0.6 && b.y0 < a.y1 + tall * 1.6 && ((b.y1 - b.y0) / tall - 1.0).abs() < 0.35
        });
        row = i;
        if flows { continue; }
        out.extend(cut(&page[from..i].iter().map(|g| g.c).collect::<Vec<_>>()).into_iter().map(|(at, k, w)| (from + at, k, w)));
        from = i;
    }
    out
}

/// Bỏ lớp chữ khi trải một dải khác.
pub fn clear() {
    PAGES.take();
    SAYS.take();
    SPOTS.take();
    NOW.set(None);
    MARKING.set(false);
}
/// Có lớp chữ và âm thanh cho trang này không.
pub fn ready(n: usize, side: char, no: u16) -> bool { pack::contains(n, &format!("y{side}{no}")) }
pub fn spot(track: &str) -> Option<(String, f64)> { SPOTS.with_borrow(|s| s.get(track).cloned()) }
/// Tải lớp chữ của trang `name` rồi đặt lên ảnh.
pub fn lay(n: usize, name: &str) {
    let key = format!("y{name}");
    if !pack::contains(n, &key) { return; }
    class("#mark", "hidden", false);
    let name = name.to_string();
    pack::with_text(n, &key, move |t| {
        let sel = format!("#p-{name} .ink");
        let (Some(t), Some(_)) = (t, q(&sel)) else { return };
        let page = parse(&t);
        let mut out = String::new();
        let nums = |s: &str| s.split(' ').skip(1).filter_map(|x| x.parse::<f64>().ok()).collect::<Vec<_>>();
        for l in t.lines() {
            let v = nums(l);
            let track = || l[1..].split(' ').next().unwrap_or("").to_string();
            if l.starts_with('>') && v.len() == 6 {
                let i = SAYS.with_borrow_mut(|a| { a.push(Say { track: track(), from: v[0], to: v[1], page: name.clone(), x0: v[2], y0: v[3], x1: v[4], y1: v[5] }); a.len() - 1 });
                out += &format!(r#"<button class="say" id="say-{i}" data-act="line" data-arg="{i}" aria-label="Nghe cả dòng" style="{}">{}</button>"#, frame_of(v[2] - 400.0, v[3] - 25.0, v[4] + 70.0, v[5] + 25.0), icon("sound"));
            } else if l.starts_with('@') && v.len() == 4 {
                SPOTS.with_borrow_mut(|s| s.insert(track(), (name.clone(), v[1])));
                out += &format!(r#"<button class="ear" data-act="ear" data-arg="{}" aria-label="Phát bài nghe này" style="left:{:.2}%;top:{:.2}%">{}</button>"#, track(), (v[0] + v[2]) / 200.0, (v[1] + v[3]) / 200.0, icon("sound"));
            }
        }
        // Nút từng từ nằm trên nút cả dòng: chạm vào chữ ra nghĩa của chữ, chạm loa đầu dòng thì nghe cả câu.
        for (at, len, w) in segment(&page) {
            let Some(w) = w else { continue };
            let said = SAYS.with_borrow(|s| s.iter().position(|s| { let (x, y) = ((page[at].x0 + page[at].x1) / 2.0, (page[at].y0 + page[at].y1) / 2.0); s.page == name && x > s.x0 - 40.0 && x < s.x1 + 40.0 && y > s.y0 && y < s.y1 })).map_or(String::new(), |i| format!("|{i}"));
            // Từ bị ngắt xuống dòng thì mỗi mảnh một nút.
            let mut i = at;
            while i < at + len {
                let mut j = i;
                // Chữ in nhỏ thì nới vùng bấm ra khoảng trống giữa hai dòng.
                let pad = (page[i].y1 - page[i].y0) * 0.22;
                while j + 1 < at + len && page[j + 1].line == page[i].line { j += 1; }
                out += &format!(r#"<button class="hit" data-act="word" data-arg="{0}{said}" aria-label="{0}: {1}" style="{2}"></button>"#, w.zh, escape(w.vi), frame_of(page[i].x0 - 6.0, page[i].y0 - pad, page[j].x1 + 6.0, page[i].y1 + pad));
                i = j + 1;
            }
        }
        PAGES.with_borrow_mut(|p| p.insert(name.clone(), page));
        html(&sel, &(out + r#"<div class="wash"></div>"#));
        learn::heard("laid");
        desk::laid();
    });
}
fn frame_of(x0: f64, y0: f64, x1: f64, y1: f64) -> String {
    format!("left:{:.2}%;top:{:.2}%;width:{:.2}%;height:{:.2}%", x0 / 100.0, y0 / 100.0, (x1 - x0) / 100.0, (y1 - y0) / 100.0)
}

// ---------- Nghe đúng dòng ----------
/// Chạm vào dòng nào thì băng gốc đọc đúng dòng đó.
pub fn line(i: usize) {
    let Some((track, a, b)) = SAYS.with_borrow(|s| s.get(i).map(|s| (s.track.clone(), s.from, s.to))) else { return };
    close();
    show_line(Some(i));
    learn::play_part(&track, a, b);
}
/// Băng đang ở giây `t`: sáng dòng tương ứng.
pub fn reading(track: &str, t: f64) {
    let i = SAYS.with_borrow(|s| s.iter().position(|s| s.track == track && t >= s.from && t < s.to));
    if i.is_some() && i != NOW.get() {
        show_line(i);
        if let Some((p, y)) = i.and_then(|i| SAYS.with_borrow(|s| s.get(i).map(|s| (s.page.clone(), (s.y0 + s.y1) / 2.0)))) { desk::follow(&p, y); }
    }
}
/// Khoảng của dòng đang sáng, để lặp lại.
pub fn current(track: &str) -> Option<(f64, f64)> { let i = NOW.get()?; SAYS.with_borrow(|s| s.get(i).filter(|s| s.track == track).map(|s| (s.from, s.to))) }
pub fn quiet() { show_line(None); }
fn show_line(i: Option<usize>) {
    if let Some(old) = NOW.replace(i) { class(&format!("#say-{old}"), "now", false); }
    let Some(i) = i else { return html("#caption", "") };
    class(&format!("#say-{i}"), "now", true);
    // Phụ đề: từng từ của dòng, bấm vào là ra thẻ.
    let words = SAYS.with_borrow(|s| {
        let s = &s[i];
        PAGES.with_borrow(|p| p.get(&s.page).map(|p| p.iter().filter(|g| g.y0 < (s.y0 + s.y1) / 2.0 && g.y1 > (s.y0 + s.y1) / 2.0 && g.x0 >= s.x0 - 40.0 && g.x1 <= s.x1 + 40.0).map(|g| g.c).collect::<Vec<char>>())).unwrap_or_default()
    });
    let words: Vec<char> = words.into_iter().filter(|c| han(*c)).collect();
    let chips: String = cut(&words).into_iter().map(|(at, _, w)| match w {
        Some(w) => format!(r#"<button data-act="word" data-arg="{}">{}<small>{}</small></button>"#, w.zh, toned(w), w.vi.split([',', ';']).next().unwrap_or(w.vi)),
        None => format!(r#"<button data-act="hanzii" data-arg="{0}">{1}<small>Tra Hanzii</small></button>"#, words[at], zh(&words[at].to_string())),
    }).collect();
    // Đọc theo đúng dòng vừa nghe.
    let mic = if words.is_empty() { String::new() } else { hear::mic(&words.iter().collect::<String>()) };
    html("#caption", &(chips + &mic));
}

// ---------- Bấm một từ: nghe ngay, thấy nghĩa ngay ----------
/// `arg` là từ, có thể kèm `|số dòng` khi từ nằm trong một câu có băng gốc.
pub fn word(arg: &str) {
    let (zh_, said) = arg.split_once('|').map_or((arg, None), |(w, i)| (w, Some(i)));
    let Some(w) = look(zh_) else { return };
    learn::say('A', w.zh);
    let sound = icon("sound");
    let whole = said.map_or(String::new(), |i| format!(r#"<button class="btn" data-act="line" data-arg="{i}">{sound}Nghe cả câu</button>"#));
    // Từ ngoài danh sách của khóa không vào lịch ôn, thay vào đó cho xem từng chữ.
    let (know, more) = if w.lesson > 0 {
        (format!(r#"<button class="btn nope" data-act="know" data-arg="0{0}">Chưa nhớ</button><button class="btn yes" data-act="know" data-arg="1{0}">Đã nhớ</button>"#, w.zh),
         format!(r#"<div class="eg"><p>{}<button class="btn icon" data-act="say" data-arg="A{}" aria-label="Nghe câu ví dụ">{sound}</button>{}</p><p>{}</p><p>{}</p></div>"#, zh(w.ex), w.ex, hear::mic(w.ex), w.ex_py, w.ex_vi))
    } else if w.zh.chars().count() > 1 {
        (String::new(), format!(r#"<ul class="gist">{}</ul>"#, w.zh.chars().filter_map(|c| look(&c.to_string())).map(|w| row(w)).collect::<String>()))
    } else { Default::default() };
    panel(&format!(r##"<div class="flash open"><div class="big n{}">{}</div><div><h2>{}</h2><p class="read"><span>{}</span> {}</p>{}</div></div>
        <div class="row"><button class="btn icon" data-act="say" data-arg="A{z}" aria-label="Nghe">{sound}</button>{}{whole}{know}{}</div>{more}"##,
        w.zh.chars().count(), toned(w), w.vi, w.py, w.hv, if w.note.is_empty() { String::new() } else { format!(r#"<p class="note">{}</p>"#, mixed(w.note)) }, hear::mic(w.zh), hanzii::button(w.zh, "Hanzii"), z = w.zh));
}
fn row(w: &Word) -> String { format!(r#"<li><button data-act="word" data-arg="{}">{}<span><b>{}</b> <span class="py">{}</span></span></button></li>"#, w.zh, toned(w), w.vi, w.py) }
/// Ghi nhận nhớ hay chưa, để từ quay lại đúng lúc ở mục Ôn tập.
pub fn know(arg: &str) {
    let mut c = arg.chars();
    let yes = c.next() == Some('1');
    state::mark(c.as_str(), yes);
    crate::sound::fx(if yes { "dung" } else { "lat" });
    toast(if yes { "Đã ghi là nhớ. Từ này sẽ quay lại đúng lúc sắp quên." } else { "Đã đưa vào mục Ôn tập." });
    view::header();
    close();
}

// ---------- Tô một đoạn để hỏi ----------
pub fn marking() -> bool { MARKING.get() }
pub fn toggle() { set_marking(!MARKING.get()); if MARKING.get() { toast("Kéo ngang qua đoạn chưa hiểu, như tô bút dạ quang."); } }
fn set_marking(on: bool) {
    MARKING.set(on);
    class("#desk", "marking", on);
    if let Some(b) = q("#mark") { let _ = b.set_attribute("aria-pressed", if on { "true" } else { "false" }); }
}
/// Chữ gần điểm chạm nhất trên trang đang tô; lệch dòng bị phạt nặng hơn lệch ngang.
fn nearest(e: &PointerEvent) -> Option<usize> {
    let name = ON.with_borrow(|n| n.clone());
    let r = q(&format!("#p-{name}"))?.get_bounding_client_rect();
    let (x, y) = ((e.client_x() as f64 - r.left()) / r.width() * 1e4, (e.client_y() as f64 - r.top()) / r.height() * 1e4);
    let gap = |a: f64, b: f64, v: f64| if v < a { a - v } else if v > b { v - b } else { 0.0 };
    PAGES.with_borrow(|p| p.get(&name)?.iter().enumerate().map(|(i, g)| (i, gap(g.x0, g.x1, x) + 4.0 * gap(g.y0, g.y1, y))).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0))
}
pub fn down(e: &PointerEvent) {
    if e.button() != 0 { return; }
    let Some(name) = e.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()).and_then(|t| t.closest(".panel").ok().flatten()).and_then(|p| p.get_attribute("data-arg")) else { return };
    ON.replace(name);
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
    let name = ON.with_borrow(|n| n.clone());
    PAGES.with_borrow(|p| {
        let Some(p) = p.get(&name) else { return };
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
    html(&format!("#p-{name} .wash"), &out);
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
    let chars: Vec<char> = t.chars().filter(|c| han(*c)).collect();
    let mut seen: Vec<&str> = vec![];
    let (mut rows, mut unknown) = (String::new(), String::new());
    for (at, _, w) in cut(&chars) {
        match w {
            Some(w) if !seen.contains(&w.zh) => { seen.push(w.zh); rows += &row(w); }
            None if !unknown.contains(chars[at]) => unknown.push(chars[at]),
            _ => {}
        }
    }
    // Đoạn trùng câu mẫu thì có luôn bản dịch.
    let bare = |s: &str| s.chars().filter(|c| han(*c)).collect::<String>();
    let whole: String = chars.iter().collect();
    let known = book().words.iter().find(|w| whole.chars().count() > 2 && bare(w.ex) == whole).map(|w| format!(r#"<p class="py">{}</p><p>{}</p>"#, w.ex_py, w.ex_vi)).unwrap_or_default();
    panel(&format!(r#"<p class="passage">{}<button class="btn icon" data-act="aloud" aria-label="Đọc đoạn này">{}</button></p>{known}<ul class="gist">{rows}</ul>{}
        <div class="question-box"><label for="wonder">Bạn chưa hiểu chỗ nào?</label><input id="wonder" autocomplete="off" placeholder="Để trống thì hỏi nghĩa và ngữ pháp cả đoạn"></div>
        <div class="row" id="ask-row">{}{}<button class="btn" data-act="ask-ai" data-arg="claude">Hỏi Claude</button><button class="btn" data-act="ask-ai" data-arg="chatgpt">Hỏi ChatGPT</button><button class="btn" data-act="ask-ai" data-arg="copy">Chép câu hỏi</button></div>"#,
        if chars.is_empty() { escape(&t) } else { zh(&escape(&t)) }, icon("sound"),
        if unknown.is_empty() { String::new() } else { format!(r#"<p class="hint">Chưa có nghĩa, tra thêm trên Hanzii: {}</p>"#, zh(&unknown.chars().map(String::from).collect::<Vec<_>>().join(" "))) },
        if teacher::here() { r#"<button class="btn main" data-act="ask-ai" data-arg="teacher">Hỏi Lão Gà Khô</button>"# } else { "" }, hanzii::button(&t, "Dịch trên Hanzii")));
}
pub fn aloud() { crate::speak_aloud(&PICKED.with_borrow(|t| t.clone())); }
/// Mở trợ lý ở tab mới với câu hỏi soạn sẵn; người học tự bấm gửi.
pub fn ask(who: &str) {
    let t = PICKED.with_borrow(|t| t.trim().to_string());
    let more = q("#wonder").and_then(|e| get_str(&e, "value")).map(|s| s.trim().to_string()).unwrap_or_default();
    if who == "teacher" {
        html("#ask-row", r#"<p class="hint" role="status">Lão đang nghĩ</p>"#);
        return teacher::ask(format!("Trong sách có đoạn: 「{t}」\n{}", if more.is_empty() { "Lão dịch và giải thích ngữ pháp giúp em." } else { &more }), |r| html("#ask-row", &r.map_or(r#"<p class="hint">Chưa hỏi được lão. Kiểm tra mạng rồi thử lại.</p>"#.into(), |r| teacher::answer_html(&r))));
    }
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
    each(".wash", |_, el| el.set_inner_html(""));
}
pub fn is_open() -> bool { q("#ask.open").is_some() }
