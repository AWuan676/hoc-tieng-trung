//! HTML của các trang.
use crate::{cloud::Sync, dom::*, pad, route::{self, Route}, state};
use hoc_core::{progress::TOP, words::{Word, book, fold}};

pub fn icon(name: &str) -> String {
    let d = match name {
        "sound" => "M4 9.5v5h3.5L12 18.5v-13L7.5 9.5zM15.5 9a4 4 0 0 1 0 6M18 6.5a7.8 7.8 0 0 1 0 11",
        "brush" => "M20 4 10.5 13.5M10.5 13.5c-2.6-.6-4.3.7-4.8 3-.3 1.4-1 2.3-2.2 3 3.8.9 8.200-.2 8.500-3.500.1-1-.5-2-1.500-2.500z",
        "close" => "M6 6l12 12M18 6 6 18",
        "back" => "M14.500 5.500 8 12l6.500 6.500",
        "next" => "M9.500 5.500 16 12l-6.500 6.500",
        "check" => "M5 12.500l4.500 4.500L19 7.500",
        "again" => "M5 12a7 7 0 1 0 2.300-5.200M5 4.500V8.500h4",
        "cards" => "M8 4.500h11.500V17H8zM4.500 8v11.500H16",
        "quiz" => "M4.500 6.500h2M4.500 12h2M4.500 17.500h2M10 6.500h9.500M10 12h9.500M10 17.500h9.500",
        _ => "",
    };
    format!(r#"<svg class="ico" viewBox="0 0 24 24" aria-hidden="true"><path d="{d}"/></svg>"#)
}
pub fn zh(t: &str) -> String {
    format!(r#"<span class="zh" lang="zh-CN">{t}</span>"#)
}
pub fn tile(n: usize) -> String {
    format!("assets/scroll-{n:02}.webp")
}
pub fn wide() -> bool {
    win().match_media("(min-width: 901px)").ok().flatten().is_some_and(|m| m.matches())
}

pub fn header() {
    let r = route::current();
    let here = match r { Route::Home => "home", Route::Lessons | Route::Lesson(_) => "lessons", Route::Review => "review", Route::Search => "search", _ => "" };
    each("[data-nav]", |_, el| {
        let _ = if el.get_attribute("data-nav").as_deref() == Some(here) { el.set_attribute("aria-current", "page") } else { el.remove_attribute("aria-current") };
    });
    let due = state::due().len();
    text("#due", &if due > 0 { due.to_string() } else { String::new() });
    let open = q("#account details[open]").is_some();
    html("#account", &match state::user() {
        None => r#"<button class="btn line" data-act="login">Đăng nhập Google</button>"#.to_string(),
        Some(u) => {
            let name = if u.name.is_empty() { "Tài khoản" } else { u.name.split_whitespace().last().unwrap_or("Tài khoản") };
            let (status, extra) = match state::sync_state() {
                Sync::Saving => ("Đang đồng bộ", ""),
                Sync::Offline => ("Chưa gửi được lên tài khoản. Tiến trình vẫn còn trên máy này và sẽ tự gửi lại.", ""),
                Sync::Expired => ("Phiên đăng nhập đã hết hạn.", r#"<button class="btn main" data-act="login">Đăng nhập lại</button>"#),
                _ => ("Tiến trình đã lưu vào tài khoản", ""),
            };
            format!(r#"<details {}><summary class="btn line">{}</summary><div class="menu"><p class="mail">{}</p><p>{status}</p>{extra}<button class="btn" data-act="logout">Đăng xuất</button></div></details>"#,
                if open { "open" } else { "" }, escape(name), escape(&u.email))
        }
    });
}

pub fn home() -> String {
    let b = book();
    let (total, next, due) = (state::total(), state::next_lesson(), state::due().len());
    let main = match next {
        Some(n) => format!(r##"<a class="btn gold" href="#/bai/{n}/the">{} bài {n}{}</a>"##, if total > 0 { "Học tiếp" } else { "Bắt đầu" }, icon("next")),
        None => r##"<a class="btn gold" href="#/on-tap">Ôn tập</a>"##.into(),
    };
    let second = if due > 0 && next.is_some() { format!(r##"<a class="btn line" href="#/on-tap/the">Ôn {due} từ đến hạn</a>"##) } else { r##"<a class="btn line" href="#/bai">Xem 15 bài</a>"##.into() };
    let tiles: String = (0..=b.lessons.len()).map(|i| {
        let lazy = if i > 1 { r#"loading="lazy""# } else { "" };
        let scroll = if i == 0 { String::new() } else {
            let l = &b.lessons[i - 1];
            let known = state::learned(i);
            format!(r##"<a class="hang{}{}" href="#/bai/{i}" draggable="false"><span class="rod"></span><span class="paper">{}<b>{}</b><small>Bài {i}, {known}/{} từ</small><i style="--f:{:.3}"></i></span><span class="rod"></span></a>"##,
                if Some(i) == next { " now" } else { "" }, if known == l.len { " full" } else { "" }, zh(l.key), l.name, l.len, known as f64 / l.len as f64)
        };
        format!(r#"<div class="tile"><img class="ink" src="assets/ink-{i:02}.webp" alt="" draggable="false" {lazy}><img class="colour" src="{}" alt="" draggable="false" {lazy}><span class="mist"></span>{scroll}</div>"#, tile(i))
    }).collect();
    let map: String = b.lessons.iter().enumerate().map(|(i, l)| format!(r#"<button data-act="jump" data-arg="{}" style="--i:{i}" aria-label="Đến bài {}: {}"><span>{} {}</span></button>"#, i + 1, i + 1, l.name, i + 1, l.name)).collect();
    format!(r##"<section class="home">
      <div class="strip" id="strip" tabindex="0" aria-label="Tranh cuộn 15 bài học">
        <div class="intro"><h1><span>Mỗi từ nhớ được,</span> <span>núi sông thêm</span> <span>một nét màu</span></h1>
          <p>15 bài HSK 1 trải dọc bức <em>Thiên Lý Giang Sơn</em>. Học tới đâu, tranh hiện màu tới đó.</p>
          <p class="tally"><b>{total}</b> / {} từ đã nhớ</p>
          <div class="row">{main}{second}</div></div>{tiles}
      </div>
      <nav class="map" aria-label="Bản đồ 15 bài">{map}<span id="lens"></span></nav></section>"##, b.words.len())
}

pub fn lessons() -> String {
    let b = book();
    let next = state::next_lesson();
    let rows: String = b.lessons.iter().enumerate().map(|(i, l)| {
        let (n, known) = (i + 1, state::learned(i + 1));
        let p = known as f64 / l.len as f64;
        format!(r##"<li><a class="band" href="#/bai/{n}" style="--p:{:.3}"><img class="ink" src="assets/ink-{n:02}.webp" alt="" loading="lazy"><img class="colour" src="{}" alt="" loading="lazy">
          <span class="band-key">{}</span><span class="band-text"><b>{}</b><small>Bài {n}, {known}/{} từ</small></span><i style="--f:{p:.3}"></i></a></li>"##,
            if Some(n) == next { p.max(0.6) } else { p }, tile(n), zh(l.key), l.name, l.len)
    }).collect();
    format!(r#"<div class="wrap page"><h1>15 bài học</h1><p class="lead">{} từ vựng HSK 1, xếp theo giáo trình. Bạn đã nhớ {}.</p><ol class="bands">{rows}</ol></div>"#, b.words.len(), state::total())
}

fn cell(w: &Word) -> String {
    let level = state::progress(|p| p.level(w.zh));
    format!(r#"<button class="cell" data-act="pick" data-arg="{}" data-level="{level}">{}<span class="py">{}</span><span class="vi">{}</span></button>"#, w.zh, zh(w.zh), w.py, w.vi)
}
pub fn cells<'a>(words: impl Iterator<Item = &'a Word>) -> String {
    words.map(cell).collect()
}
const SHEET: &str = r#"<aside class="sheet" id="sheet" aria-live="polite"></aside>"#;

pub fn lesson(n: usize) -> String {
    let b = book();
    let l = &b.lessons[n - 1];
    let side = |m: usize, ic: &str, word: &str| format!(r##"<a class="step" href="#/bai/{m}">{}<span><small>{word}</small>{}</span></a>"##, icon(ic), b.lessons[m - 1].name);
    format!(r##"<header class="hero"><img src="{}" alt=""><div class="wrap"><div class="hero-key">{}</div><div><h1>{}</h1><p>Bài {n}, {} từ, đã nhớ {}</p>
        <div class="row"><a class="btn gold" href="#/bai/{n}/the">{}Flashcard</a><a class="btn line" href="#/bai/{n}/viet">{}Tập viết</a><a class="btn line" href="#/bai/{n}/quiz">{}Quiz</a></div></div></div></header>
      <div class="wrap browse"><div class="cells">{}</div>{SHEET}</div>
      <nav class="wrap steps" aria-label="Bài khác">{}{}</nav>"##,
        tile(n), zh(l.key), l.name, l.len, state::learned(n), icon("cards"), icon("brush"), icon("quiz"), cells(b.of(n).iter()),
        if n > 1 { side(n - 1, "back", "Bài trước") } else { "<span></span>".into() },
        if n < b.lessons.len() { side(n + 1, "next", "Bài sau") } else { String::new() })
}

/// Mở phần chi tiết của một từ.
pub fn pick(word: &str) {
    let Some(w) = book().find(word) else { return };
    each(".cell", |_, el| { let _ = el.set_attribute("aria-pressed", if el.get_attribute("data-arg").as_deref() == Some(word) { "true" } else { "false" }); });
    let chars: Vec<char> = w.zh.chars().collect();
    let hv: Vec<&str> = w.hv.split(' ').collect();
    let glyphs: String = chars.iter().enumerate().map(|(i, c)| format!(r#"<figure><svg class="glyph" viewBox="0 0 1024 1024" data-char="{c}" role="img" aria-label="{c}"></svg><figcaption>{}</figcaption></figure>"#,
        if hv.len() == chars.len() { hv[i] } else { "" })).collect();
    let level = state::progress(|p| p.0.get(w.zh).map(|r| r.level));
    let memory = match level { None => "Chưa học".into(), Some(0) => "Cần học lại".into(), Some(l) => format!("Mức nhớ {l}/{TOP}") };
    html("#sheet", &format!(r##"<button class="btn icon shut" data-act="shut" aria-label="Đóng">{}</button>
      <div class="glyphs n{}">{glyphs}</div><h2>{}</h2><p class="read"><span>{}</span> {}</p>
      <div class="row"><button class="btn main" data-act="say" data-arg="{}">{}Nghe</button><a class="btn" href="#/bai/{}/viet/{}">{}Tập viết</a></div>
      <div class="eg"><p>{}<button class="btn icon" data-act="say" data-arg="{}" aria-label="Nghe câu ví dụ">{}</button></p><p>{}</p><p>{}</p></div><p class="memory" data-level="{}">{memory}</p>"##,
        icon("close"), chars.len(), w.vi, w.py, w.hv, w.zh, icon("sound"), w.lesson, encode(w.zh), icon("brush"),
        zh(w.ex), w.ex, icon("sound"), w.ex_py, w.ex_vi, level.unwrap_or(0)));
    class("#sheet", "open", true);
    pad::play_glyphs(".glyphs svg");
}

pub fn review() -> String {
    let b = book();
    let due = state::due();
    let count = |l: u8| state::progress(|p| b.words.iter().filter(|w| p.level(w.zh) == l).count());
    let max = (1..=TOP).map(count).max().unwrap_or(0).max(1);
    let ladder: String = ["1 ngày", "3 ngày", "7 ngày", "14 ngày", "30 ngày"].iter().enumerate().map(|(i, t)| {
        let c = count(i as u8 + 1);
        format!(r#"<li data-level="{}"><span>{t}</span><i style="--f:{:.3}"></i><b>{c}</b></li>"#, i + 1, c as f64 / max as f64)
    }).collect();
    let head = if due.is_empty() {
        let (title, body) = if state::total() == 0 { ("Chưa có từ nào cần ôn", "Học một bài trước, từ đến hạn sẽ tự xuất hiện ở đây.") } else { ("Hôm nay ôn đủ rồi", "Từ đã nhớ sẽ quay lại đúng lúc bạn sắp quên.") };
        let link = state::next_lesson().map(|n| format!(r##"<a class="btn main" href="#/bai/{n}/the">Học bài {n}{}</a>"##, icon("next"))).unwrap_or_default();
        format!("<h1>{title}</h1><p class=\"lead\">{body}</p><div class=\"row\">{link}</div>")
    } else {
        format!(r##"<h1>{} từ cần ôn</h1><p class="lead">Ôn đúng lúc sắp quên giúp nhớ lâu hơn học lại từ đầu.</p><div class="row"><a class="btn main" href="#/on-tap/the">Ôn ngay{}</a></div>"##, due.len(), icon("next"))
    };
    format!(r#"<div class="wrap page"><div class="split"><div>{head}</div><section class="ladder"><h2>Trí nhớ của bạn</h2><p>Số từ theo khoảng cách tới lần ôn kế tiếp.</p><ol>{ladder}</ol></section></div>
      {}</div>"#, if due.is_empty() { String::new() } else { format!(r#"<div class="browse"><div class="cells">{}</div>{SHEET}</div>"#, cells(due.into_iter())) })
}

pub fn search() -> String {
    format!(r#"<div class="wrap page"><h1>Tra từ</h1><label class="lead" for="q">Gõ chữ Hán, pinyin, âm Hán Việt hoặc nghĩa, không cần dấu.</label>
      <input id="q" type="search" autocomplete="off" placeholder="hoc sinh, xuesheng, 学生"><p id="found" role="status"></p><div class="browse"><div class="cells" id="hits"></div>{SHEET}</div></div>"#)
}
pub fn filter() {
    use wasm_bindgen::JsCast;
    thread_local!(static INDEX: Vec<String> = book().words.iter().map(|w| ["", w.zh, w.py, w.hv, w.vi].map(|s| fold(&nfd(s))).join("|")).collect());
    let Some(value) = qh("#q").and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok()).map(|e| fold(&nfd(&e.value()))) else { return };
    // Khớp đầu từ được xếp trước.
    let (mut head, mut rest) = (vec![], vec![]);
    INDEX.with(|ix| for (w, hay) in book().words.iter().zip(ix) {
        if hay.contains(&format!("|{value}")) { head.push(w) } else if hay.contains(&value) { rest.push(w) }
    });
    head.append(&mut rest);
    text("#found", &if head.is_empty() { "Không có từ này trong HSK 1. Thử gõ ngắn hơn.".into() } else { format!("{} từ", head.len()) });
    html("#hits", &cells(head.into_iter()));
}
