//! Học một bài theo đúng trình tự trong sách, rồi làm sách bài tập và bài chấm điểm.
use crate::{desk::{self, Aim}, dom::*, hear, ink, pack, sound, plan, route::{self, Route}, state, study, view::{self, cells, icon, mixed, tile_of, zh}};
use hoc_core::{exam::Exam, course::{self, Kind, Step, Task, characters, homework, next_step, place, practice, share, sheet, steps, units, voice}, words::{Word, book}};
use js_sys::Math::random;
use std::cell::{Cell, RefCell};
use wasm_bindgen::JsCast;
use web_sys::HtmlMediaElement;

/// Nút nghe câu mẫu và nút đọc lại cho máy chấm.
fn say_button(who: char, text: &str) -> String {
    format!(r#"<div class="say-pair"><button class="btn icon" data-act="say" data-arg="{who}{text}" aria-label="Nghe">{}</button>{}</div>"#, icon("sound"), hear::mic(text))
}

// ---------- Trang bài: các bước theo thứ tự ----------
pub fn lesson(n: usize) -> String {
    let b = book();
    // Sang bài khác thì băng của bài trước không được ở lại trong máy nghe.
    if AT.get().0 != n { stop(); H.take(); AT.set((n, usize::MAX)); }
    let l = b.lesson(n);
    let done = state::done(n);
    let all = steps(n);
    let next = next_step(n, done);
    let open = state::unlocked(n);
    let score = state::note(&format!("@h{n}"));
    let rows: Vec<String> = all.iter().enumerate().map(|(i, s)| {
        let finished = done & (1 << i) != 0;
        let (class, state_text) = if finished { ("done", "Đã xong") } else if open && Some(i) == next { ("now", "Làm bước này") } else { ("lock", "Chưa mở") };
        let note = match s {
            Step::Warm => format!("Sách trang {}", place(n).warm.0),
            Step::Words => format!("{} từ", l.len),
            Step::Text(k) => { let p = place(n).texts[k - 1]; if p.0 == p.1 { format!("Sách trang {}", p.0) } else { format!("Sách trang {} tới {}", p.0, p.1) } }
            Step::Grammar => format!("{} điểm ngữ pháp", units()[n - 1].points.len()),
            Step::Drill => format!("Sách trang {}, thêm 10 câu trên web", place(n).drill.0),
            Step::Chars => characters(n).iter().map(|c| c.to_string()).collect::<Vec<_>>().join(" "),
            Step::Workbook => format!("Sách bài tập trang {} tới {}", place(n).workbook.0, place(n).workbook.1),
            Step::Notebook => "Chép từ, nghe chép, dịch câu, viết bằng bút".into(),
            Step::Homework => match &score { Some(s) => format!("Điểm cao nhất {s}"), None if course::is_review(n) => "30 câu, tổng kết ba bài, cần đúng 60%".into(), None => "20 câu, cần đúng 60%".into() },
        };
        let inner = format!(r#"<span class="num">{}</span><span class="what"><b>{}</b><small>{note}</small></span><span class="state">{state_text}</span>"#, if finished { icon("check") } else { (i + 1).to_string() }, s.name());
        if class == "lock" { format!(r#"<li class="lock" aria-disabled="true"><div>{inner}</div></li>"#) } else { format!(r##"<li class="{class}"><a href="#/bai/{n}/buoc/{}">{inner}</a></li>"##, i + 1) }
    }).collect();
    // Mỗi buổi một khung: số buổi, trang cần mở, rồi các bước của buổi đó.
    let load = course::load(n);
    let block = |home: bool| -> String { course::sessions(n).iter().enumerate().filter(|(_, r)| all[r.start].is_homework() == home).map(|(k, r)| {
        let full = r.clone().all(|i| done & (1 << i) != 0);
        let now = open && next.is_some_and(|i| r.contains(&i));
        format!(r#"<li class="buoi {}"><h3>Buổi {}<small>{}</small></h3><ol class="steps-list">{}</ol></li>"#, if now { "now" } else if full { "done" } else { "" }, k + 1, if full { "Đã xong".into() } else { format!("Khoảng {}. {}", view::long(load.sessions[k].0), page_words(n, r.clone())) }, rows[r.clone()].concat())
    }).collect() };
    let (study_list, home_list) = (block(false), block(true));
    let main = match next {
        _ if !open => format!(r##"<a class="btn gold" href="#/bai/{}">Học xong bài {} trước{}</a>"##, n - 1, l.no - 1, icon("next")),
        Some(i) => format!(r##"<a class="btn gold" href="#/bai/{n}/buoc/{}">{}: {}{}</a>"##, i + 1, format!("{} buổi {}", if done == 0 { "Bắt đầu" } else { "Học tiếp" }, course::session_of(n, i) + 1), all[i].name(), icon("next")),
        None if b.volume(l.book).contains(&(n + 1)) => format!(r##"<a class="btn gold" href="#/bai/{}">Sang bài {}{}</a>"##, n + 1, l.no + 1, icon("next")),
        None => format!(r##"<a class="btn gold" href="#/thi/{}">Làm đề thi thử{}</a>"##, l.book, icon("next")),
    };
    if pack::has(l.book) {
        let left = next.filter(|_| open).map(|i| book_side(n, all[i])).unwrap_or_default();
        return shell("#/bai", l.name, &format!("HSK {}, bài {}. Đã xong {} trên {} bước", l.book, l.no, done.count_ones(), all.len()), "", &left, &format!(r##"<div class="lesson-head">{}<div><h1>{}</h1><p>{} từ. {}</p></div></div><div class="row">{main}{}</div>{}<h2>Học theo sách</h2>{}<ol class="cac-buoi">{study_list}</ol><h2>Bài tập về nhà</h2>{}<ol class="cac-buoi">{home_list}</ol><p class="free">Muốn xem lại từ? <a href="#/bai/{n}/the">Flashcard</a>, <a href="#/bai/{n}/viet">tập viết</a> hoặc <a href="#/bai/{n}/quiz">quiz nhanh</a>.</p>"##,
            zh(l.key), l.name, l.len, plan::chip(n), plan::delay_button("btn"), plan::banner(), dates(n, false), dates(n, true)));
    }
    format!(r##"<header class="hero"><img src="{}" alt=""><div class="wrap"><div class="hero-key">{}</div><div><h1>{}</h1><p>HSK {}, bài {}. {} từ. Đã xong {} trên {} bước.</p>
        <div class="row">{main}{}</div></div></div></header>
      <div class="wrap page path">{}<div class="path-cols"><section><h2>Học theo sách</h2>{}<ol class="cac-buoi">{study_list}</ol></section>
        <section><h2>Bài tập về nhà</h2>{}<ol class="cac-buoi">{home_list}</ol>
        <p class="free">Muốn xem lại từ? <a href="#/bai/{n}/the">Flashcard</a>, <a href="#/bai/{n}/viet">tập viết</a> hoặc <a href="#/bai/{n}/quiz">quiz nhanh</a>.</p></section></div></div>"##,
        view::tile(tile_of(n)), zh(l.key), l.name, l.book, l.no, l.len, done.count_ones(), all.len(), plan::chip(n), plan::banner(),
        dates(n, false), dates(n, true))
}
/// Trang cần mở trong một buổi, nói bằng lời.
pub fn page_words(n: usize, r: std::ops::Range<usize>) -> String {
    let all = steps(n);
    match r.clone().find_map(|i| course::pages(n, all[i])) {
        Some((side, a, b)) => format!("{} {}", if side == 's' { "Sách trang" } else { "Sách bài tập trang" }, if a == b { a.to_string() } else { format!("{a} tới {b}") }),
        None => "Làm trên web và vở".into(),
    }
}
fn dates(n: usize, home: bool) -> String {
    match state::due_dates(n) {
        Some((a, b)) => format!("<p class=\"when\">Hạn: hết {}</p>", plan::day_name(if home { b } else { a })),
        None => r##"<p class="when">Chưa có hạn. <a href="#/lo-trinh">Đặt lịch học</a></p>"##.into(),
    }
}

// ---------- Sách giấy: xem trang và nghe ----------
#[derive(Default)]
struct Player { book: usize, track: String, heard: std::collections::HashMap<String, u32> }
thread_local! {
    static P: RefCell<Player> = RefCell::default();
    /// Đoạn băng đang nghe riêng; hết đoạn thì dừng, hoặc lặp lại.
    static PART: Cell<Option<(f64, f64)>> = const { Cell::new(None) };
    static START: Cell<f64> = const { Cell::new(0.0) };
    static SHADOW: Cell<bool> = const { Cell::new(false) };
    static LOOP: Cell<bool> = const { Cell::new(false) };
    static AIM: RefCell<Option<Aim>> = const { RefCell::new(None) };
    /// Dải trang đang mở và phần đang xem của nó.
    static LEAF: RefCell<(String, usize)> = const { RefCell::new((String::new(), 0)) };
    static AT: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
}

/// Trải các trang của một bài lên bàn; chưa có sách thì chỉ cách gắn.
fn spread(book: usize, key: &str, rows: desk::Rows, pager: &str, aim: Aim) -> String {
    if !pack::has(book) {
        AIM.take();
        let (side, a, b) = match &aim { Aim::Page(s, n) | Aim::Track(_, s, n) => (*s, *n, rows[0].2) };
        return format!(r##"<div class="no-book"><h2>Chưa gắn sách HSK {book}</h2><p>Chọn file <b>HSK {book}.hskbook</b> trong thư mục <b>HSK web</b> để xem đúng trang và nghe đúng bài. File chỉ nằm trên máy bạn, không gửi lên mạng.</p><label class="btn main">Chọn file sách<input type="file" class="pick-pack" accept=".hskbook" multiple></label><p>Được chủ trang chia sẻ sách? Chỉ cần đăng nhập đúng tài khoản Google của bạn.</p><p>Đang học bằng sách giấy? Mở {} trang {a}{}.</p></div>"##,
            if side == 's' { "sách học" } else { "sách bài tập" }, if b > a { format!(" tới {b}") } else { String::new() });
    }
    AIM.replace(Some(aim));
    desk::html_of(book, key, rows, pager)
}
/// Chỉ trải mấy trang của bước này. Dải dài, như sách bài tập, thì chia phần và lật từng phần.
fn book_side(n: usize, step: Step) -> String {
    let Some((side, a, b)) = course::pages(n, step) else { return String::new() };
    let l = book().lesson(n);
    let parts = course::parts(a, b);
    let id = format!("{n}-{side}{a}-{b}");
    let k = LEAF.with_borrow_mut(|x| { if x.0 != id { *x = (id.clone(), 0); } x.1.min(parts.len() - 1) });
    let (from, to) = parts[k];
    let pager = if parts.len() < 2 { String::new() } else {
        format!(r#"<div class="pager"><button class="btn icon" data-act="part" data-arg="-1" aria-label="Phần trước" {}>{}</button><span>Trang {from} tới {to}<small>phần {} trên {}</small></span><button class="btn icon" data-act="part" data-arg="1" aria-label="Phần sau" {}>{}</button></div>"#,
            if k == 0 { "disabled" } else { "" }, icon("back"), k + 1, parts.len(), if k + 1 == parts.len() { "disabled" } else { "" }, icon("next"))
    };
    let track = match step { Step::Words => Some(format!("t{}-2", l.no)), Step::Text(k) => Some(format!("t{}-{}", l.no, 2 * k - 1)), Step::Workbook if k == 0 => Some(format!("w{}-1", l.no)), _ => None };
    spread(l.book, &format!("{id}-{k}"), &[(side, from, to)], &pager, match track { Some(t) => Aim::Track(t, side, from), None => Aim::Page(side, from) })
}
/// Lật sang phần trước hoặc phần sau của dải trang; mảnh việc phải làm giữ nguyên.
pub fn turn(by: &str) {
    let route = route::current();
    let step = match route { Route::Step(n, i) => Some((n, steps(n)[i])), Route::Lesson(n) => next_step(n, state::done(n)).map(|i| (n, steps(n)[i])), _ => None };
    let Some((n, step)) = step else { return };
    LEAF.with_borrow_mut(|x| x.1 = x.1.saturating_add_signed(by.parse().unwrap_or(0)));
    let page = book_side(n, step);
    html(".book", &page);
    if let Some(aim) = AIM.take() { desk::mounted(aim); }
    class("#desk", if by.starts_with('-') { "lat-lui" } else { "lat-toi" }, true);
    class("#deck", "hidden", audio().is_none_or(|a| a.paused()));
}
/// Có thể bấm nghe thẳng trên trang này không.
fn on_page(book: usize, side: char, no: u16) -> bool { ink::ready(book, side, no) }
fn listen_button(track: &str, label: &str, main: bool) -> String {
    format!(r#"<button class="btn {}" data-act="listen" data-arg="{track}">{}{label}</button>"#, if main { "main" } else { "" }, icon("sound"))
}
/// Đưa mắt tới biểu tượng loa trên trang rồi phát.
pub fn listen(track: &str) { desk::point(track); ear(track); }
/// Biểu tượng loa: phát cả bài, bấm lại thì dừng.
pub fn ear(track: &str) {
    let Some(a) = audio() else { return };
    let same = loaded(track);
    if same && PART.take().is_some() { a.set_current_time(0.0); let _ = a.play(); return; }
    PART.set(None);
    play(track);
}
/// Nghe riêng một dòng trong băng.
pub fn play_part(track: &str, from: f64, to: f64) {
    let Some(a) = audio() else { return };
    let same = loaded(track);
    PART.set(Some((from, to)));
    if same { a.set_current_time(from); let _ = a.play(); } else { START.set(from); play(track); }
}
pub fn toggle_play() {
    let Some(a) = audio().filter(|a| a.has_attribute("src")) else { return };
    if !a.paused() { let _ = a.pause(); return; }
    if let Some((from, to)) = PART.get() { if a.current_time() >= to - 0.05 { a.set_current_time(from); } }
    let _ = a.play();
}
pub fn repeat() {
    let on = !LOOP.get();
    LOOP.set(on);
    if let Some(b) = q("#loop") { let _ = b.set_attribute("aria-pressed", if on { "true" } else { "false" }); }
    if on && PART.get().is_none() { PART.set(P.with_borrow(|p| ink::current(&p.track))); }
    if !on { PART.set(None); }
}
/// Theo sát băng từng khung hình: sáng đúng dòng, dừng đúng cuối câu.
fn shadow(_: f64) {
    if !keep_place() { SHADOW.set(false); return; }
    frame(shadow);
}
fn keep_place() -> bool {
    let Some(a) = audio() else { return false };
    if a.paused() { return false; }
    let t = a.current_time();
    if let Some((from, to)) = PART.get() {
        if t >= to { if LOOP.get() { a.set_current_time(from); } else { let _ = a.pause(); } }
    }
    let track = P.with_borrow(|p| p.track.clone());
    ink::reading(&track, t);
    true
}

fn player(book: usize, track: &str, label: &str, twice: bool) -> String {
    if !pack::contains(book, track) { return String::new(); }
    format!(r#"<div class="player" data-track="{track}"><button class="btn icon main" data-act="play" data-arg="{track}" aria-label="Phát {label}">{}</button><div class="mid"><b>{label}</b><input type="range" min="0" max="1000" value="0" class="seek" aria-label="Vị trí nghe"><small class="clock">{}</small></div><button class="btn speed" data-act="speed">1×</button></div>"#,
        icon("play"), if twice { "Sách yêu cầu nghe hai lần" } else { "Bấm để nghe" })
}
pub fn audio() -> Option<HtmlMediaElement> { q("#voice")?.dyn_into().ok() }
/// Quyển của bài đang mở. Ba quyển đặt tên băng giống nhau, nên phải so cả quyển.
fn volume_here() -> usize { book().lessons.get(AT.get().0.wrapping_sub(1)).map_or(state::volume(), |l| l.book) }
fn loaded(track: &str) -> bool { let b = volume_here(); P.with_borrow(|p| p.track == track && p.book == b) && audio().is_some_and(|a| a.has_attribute("src")) }
/// Gỡ băng khỏi máy nghe, để không nút nào phát lại được băng cũ.
fn eject(a: &HtmlMediaElement) {
    let _ = a.pause();
    if a.has_attribute("src") { let _ = a.remove_attribute("src"); a.load(); }
}
pub fn play(track: &str) {
    let Some(a) = audio() else { return };
    let b = volume_here();
    let same = P.with_borrow(|p| p.track == track && p.book == b);
    if same { if !a.has_attribute("src") { return; } if a.paused() { let _ = a.play(); } else { let _ = a.pause(); } return; }
    eject(&a);
    ink::quiet();
    P.with_borrow_mut(|p| { p.book = b; p.track = track.into(); });
    if let Some(d) = q("#deck") { let _ = d.set_attribute("data-track", track); class("#deck", "hidden", false); text("#deck .clock", "Đang tải"); }
    let track = track.to_string();
    pack::with_url(b, &track.clone(), move |u| {
        if P.with_borrow(|p| p.track != track || p.book != b) { return; }
        let (Some(u), Some(a)) = (u, audio()) else { P.with_borrow_mut(|p| p.track.clear()); class("#deck", "hidden", true); return toast("Chưa tải được bài nghe. Kiểm tra mạng rồi bấm lại.") };
        let rate = a.playback_rate();
        a.set_src(&u);
        a.set_playback_rate(rate);
        a.set_current_time(START.replace(0.0));
        let _ = a.play();
    });
}
pub fn speed() {
    let Some(a) = audio() else { return };
    let r = if a.playback_rate() > 0.9 { 0.75 } else { 1.0 };
    a.set_default_playback_rate(r);
    a.set_playback_rate(r);
    each(".speed", |_, el| el.set_text_content(Some(if r < 1.0 { "0,75×" } else { "1×" })));
}
pub fn seek(value: f64) {
    if let Some(a) = audio() { if a.duration().is_finite() { a.set_current_time(value / 1000.0 * a.duration()); } }
}
pub fn stop() {
    if let Some(a) = audio() { eject(&a); }
    P.take();
    PART.set(None);
    START.set(0.0);
    class("#deck", "hidden", true);
    ink::quiet();
    LOOP.set(false);
}
/// Cập nhật máy nghe theo sự kiện của thẻ audio.
pub fn heard(event: &str) {
    let Some(a) = audio() else { return };
    let track = P.with_borrow(|p| p.track.clone());
    if event == "play" && !SHADOW.replace(true) { frame(shadow); }
    each(".ear", |_, el| {
        let on = el.get_attribute("data-arg").as_deref() == Some(&track);
        let _ = el.class_list().toggle_with_force("on", on && !a.paused());
        if on && !a.paused() { let _ = el.class_list().remove_1("next"); }
    });
    each(".player", |_, el| {
        let on = el.get_attribute("data-track").as_deref() == Some(&track);
        if let Some(btn) = el.query_selector(".btn.main").ok().flatten() { btn.set_inner_html(&icon(if on && !a.paused() { "pause" } else { "play" })); }
        if !on { return; }
        let (t, d) = (a.current_time(), a.duration());
        if d.is_finite() {
            if let Some(s) = el.query_selector(".seek").ok().flatten() { let _ = js_sys::Reflect::set(&s, &"value".into(), &(t / d * 1000.0).into()); }
            if let Some(c) = el.query_selector(".clock").ok().flatten() { let m = |x: f64| format!("{}:{:02}", x as u32 / 60, x as u32 % 60); c.set_text_content(Some(&format!("{} / {}", m(t), m(d)))); }
        }
    });
    // Tab chạy ngầm thì khung hình ngừng, vẫn phải dừng đúng cuối câu.
    if event == "timeupdate" { keep_place(); }
    if event == "ended" { ink::quiet(); }
    if event == "ended" && PART.get().is_none() {
        P.with_borrow_mut(|p| *p.heard.entry(track).or_default() += 1);
        ready();
    }
}

// ---------- Một bước ----------
#[derive(Default)]
struct Here { matched: usize, pair: Option<(bool, String)>, warm: Vec<&'static Word>, answered: bool, paper: bool }
thread_local!(static H: RefCell<Here> = RefCell::default());

fn needs_listening(n: usize, step: Step) -> Option<String> {
    let l = book().lesson(n);
    match step { Step::Text(k) => Some(format!("t{}-{}", l.no, 2 * k - 1)).filter(|t| pack::contains(l.book, t)), _ => None }
}
/// Bước hiện tại đã đủ điều kiện bấm “Xong” chưa, và còn thiếu gì.
fn check(n: usize, i: usize) -> Result<(), String> {
    let step = steps(n)[i];
    if state::done(n) & (1 << i) != 0 { return Ok(()); }
    H.with_borrow(|h| match step {
        Step::Warm if h.matched < h.warm.len() => Err(format!("Ghép nốt {} cặp", h.warm.len() - h.matched)),
        Step::Words => { let left = state::progress(|p| book().of(n).iter().filter(|w| !p.0.contains_key(w.zh)).count()); if left > 0 { Err(format!("Còn {left} từ chưa học")) } else { Ok(()) } }
        Step::Text(k) => {
            if let Some(track) = needs_listening(n, step) {
                let times = P.with_borrow(|p| p.heard.get(&track).copied().unwrap_or(0));
                if times < 2 { return Err(format!("Nghe trọn bài {}/2 lần", times)); }
            } else if !h.paper && !pack::has(book().lesson(n).book) { return Err("Gắn sách, hoặc xác nhận học bằng sách giấy".into()); }
            if units()[n - 1].texts.get(k - 1).is_some() && !h.answered { return Err("Trả lời câu hỏi của hội thoại luyện thêm".into()); }
            Ok(())
        }
        Step::Chars => { let left = characters(n).iter().filter(|c| !written(n).contains(**c)).count(); if left > 0 { Err(format!("Còn {left} chữ chưa viết")) } else { Ok(()) } }
        Step::Workbook => {
            let need = sheet(n).len();
            let got = answers(n).split('|').filter(|a| !a.is_empty()).count();
            if got * 10 < need * 8 { Err(format!("Mới trả lời {got}/{need} câu")) } else { Ok(()) }
        }
        Step::Notebook => { let left = tasks(n).iter().filter(|t| !matches!(jotted(n, t), Some('1' | '2'))).count(); if left > 0 { Err(format!("Còn {left} việc chưa viết")) } else { Ok(()) } }
        _ => Ok(()),
    })
}
/// Vẽ lại nút “Xong” theo điều kiện hiện tại.
pub fn ready() {
    let (n, i) = AT.get();
    if n == 0 || q("#finish").is_none() { return; }
    let r = check(n, i);
    if let Some(b) = q("#finish") { let _ = if r.is_ok() { b.remove_attribute("disabled") } else { b.set_attribute("disabled", "") }; }
    text("#todo", &r.err().unwrap_or_default());
}

pub fn step(n: usize, i: usize) -> String {
    let all = steps(n);
    let l = book().lesson(n);
    if !state::unlocked(n) || (state::done(n) & (1 << i) == 0 && next_step(n, state::done(n)) != Some(i)) {
        return format!(r##"<div class="wrap page"><h1>Bước này chưa mở</h1><p class="lead">Học đúng thứ tự trong sách: xong bước trước mới sang bước sau.</p><div class="row"><a class="btn main" href="#/bai/{n}">Về bài {}</a></div></div>"##, l.no);
    }
    if AT.get() != (n, i) { stop(); H.take(); AT.set((n, i)); }
    let s = all[i];
    let left = book_side(n, s);
    let right = match s {
        Step::Warm => warm(n), Step::Words => words(n), Step::Text(k) => text_step(n, k), Step::Grammar => grammar(n), Step::Drill => drill(n),
        Step::Chars => chars(n), Step::Workbook => workbook(n), Step::Notebook => notebook(n), Step::Homework => homework_intro(n),
    };
    let (here, all_sessions) = (course::session_of(n, i), course::sessions(n));
    let dots: String = all_sessions.iter().enumerate().map(|(j, r)| format!(r#"<i class="{}"></i>"#, if j == here { "here" } else if r.clone().all(|i| state::done(n) & (1 << i) != 0) { "done" } else { "" })).collect();
    let finish = match s {
        Step::Homework | Step::Drill => String::new(),
        _ => format!(r#"<div class="finish"><button class="btn main" id="finish" data-act="finish">Xong bước này{}</button><span id="todo"></span></div>"#, icon("next")),
    };
    shell(&format!("#/bai/{n}"), &format!("Buổi {}: {}", here + 1, s.name()), &format!("HSK {}, bài {}: {}. {}", l.book, l.no, l.name, course::pages(n, s).map_or(String::new(), |_| page_words(n, i..i + 1))), &format!(r#"<div class="dots" aria-label="Buổi {} trên {}">{dots}</div>"#, here + 1, all_sessions.len()), &left, &format!("{right}{finish}"))
}
/// Khung chung của bàn học: thanh mảnh trên cùng, mặt bàn, và mảnh giấy ghi việc phải làm (gập lại được).
fn shell(back: &str, title: &str, small: &str, extra: &str, left: &str, right: &str) -> String {
    let bar = format!(r#"<div class="learn-bar"><a class="btn icon" href="{back}" aria-label="Quay lại">{}</a><div><b>{title}</b><small>{small}</small></div>{extra}{}</div>"#, icon("back"), sound::button());
    if left.is_empty() { return format!(r#"<section class="learn"><div class="learn-bar-wrap">{bar}</div><div class="learn-main one"><div class="side">{right}</div></div></section>"#); }
    format!(r#"<section class="learn table {}" id="table">{bar}<div class="book">{left}</div><div class="side" id="side"><button class="tuck" data-act="tuck" aria-expanded="true"><span></span>Việc phải làm</button>{right}</div></section>"#, if load("hoc:gap").as_deref() == Some("1") { "solo" } else { "" })
}
/// Gập hoặc mở mảnh giấy việc phải làm, nhường chỗ cho sách.
pub fn tuck() {
    let solo = q("#table.solo").is_none();
    class("#table", "solo", solo);
    save("hoc:gap", if solo { "1" } else { "0" });
    if let Some(b) = q(".tuck") { let _ = b.set_attribute("aria-expanded", if solo { "false" } else { "true" }); }
    desk::resized();
}
pub fn mounted() { if let Some(aim) = AIM.take() { desk::mounted(aim); } ready(); }
pub fn finish_step() {
    let (n, i) = AT.get();
    if let Err(why) = check(n, i) { return toast(&why); }
    state::finish(n, i);
    advance(n);
}
/// Sang bước kế; hết bài thì về trang bài.
fn advance(n: usize) {
    stop();
    let next = next_step(n, state::done(n));
    // Hết buổi thì về trang bài để nghỉ hoặc sang buổi sau; còn trong buổi thì đi tiếp.
    let (was, to) = (course::session_of(n, AT.get().1), next.map(|i| course::session_of(n, i)));
    let hash = match next { Some(i) if to == Some(was) => format!("#/bai/{n}/buoc/{}", i + 1), _ => format!("#/bai/{n}") };
    if let Some(to) = to.filter(|t| *t != was) { sound::fx("xong"); toast(&format!("Xong buổi {}. Nghỉ được rồi, hoặc học tiếp buổi {}.", was + 1, to + 1)); }
    if next_step(n, state::done(n)).is_none() { toast("Xong cả bài! Bức tranh vừa thêm một đoạn màu."); }
    let _ = win().location().set_hash(&hash);
}
pub fn paper() { H.with_borrow_mut(|h| h.paper = true); each("[data-act=paper]", |_, el| { let _ = el.set_attribute("aria-pressed", "true"); }); ready(); }

fn warm(n: usize) -> String {
    let u = &units()[n - 1];
    let goals = if u.goals.is_empty() { u.points.iter().map(|p| format!("<li>{}</li>", p.title)).collect::<String>() } else { u.goals.iter().map(|g| format!("<li>{g}</li>")).collect() };
    let w = H.with_borrow_mut(|h| { if h.warm.is_empty() { h.warm = course::warm_up(n, random); } h.warm.clone() });
    let mut right = w.clone();
    hoc_core::words::shuffle(&mut right, random);
    let col = |list: &[&Word], han: bool| list.iter().map(|w| format!(r#"<button class="tilelet" data-act="pair" data-arg="{}{}">{}</button>"#, if han { 'z' } else { 'v' }, w.zh, if han { zh(w.zh) } else { w.vi.to_string() })).collect::<String>();
    format!("<h1>Khởi động</h1><h2>Mục tiêu bài này</h2><ul class=\"goals\">{goals}</ul><h2>Ghép từ với nghĩa</h2><p>Đoán thử, chưa biết cũng không sao.</p><div class=\"pairs\"><div>{}</div><div>{}</div></div>", col(&w, true), col(&right, false))
}
pub fn pair(arg: &str) {
    let han = arg.starts_with('z');
    let word = arg[1..].to_string();
    let first = H.with_borrow_mut(|h| match h.pair.take() { Some((side, w)) if side != han => Some(w), _ => { h.pair = Some((han, word.clone())); None } });
    each(".tilelet", |_, el| { let c = el.class_name().replace(" on", "").replace(" miss", ""); el.set_class_name(&c); });
    let mark = |w: &str, c: &str| each(".tilelet", |_, el| if el.get_attribute("data-arg").is_some_and(|a| a[1..] == *w) { el.set_class_name(&format!("tilelet {c}")); if c == "ok" { let _ = el.set_attribute("disabled", ""); } });
    match first {
        None => each(".tilelet", |_, el| if el.get_attribute("data-arg").as_deref() == Some(arg) { el.set_class_name("tilelet on") }),
        Some(w) if w == word => { sound::fx("dung"); mark(&word, "ok"); H.with_borrow_mut(|h| h.matched += 1); if han { say('A', &word) } else { say('A', &w) } ready(); }
        Some(w) => { sound::fx("sai"); let (a, b) = if han { (format!("z{word}"), format!("v{w}")) } else { (format!("z{w}"), format!("v{word}")) }; each(".tilelet", |_, el| if el.get_attribute("data-arg").is_some_and(|x| x == a || x == b) { el.set_class_name("tilelet miss") }); }
    }
}

fn words(n: usize) -> String {
    let l = book().lesson(n);
    let tracks: String = (1..=place(n).texts.len()).map(|k| if on_page(l.book, 's', place(n).texts[k - 1].0) { listen_button(&format!("t{}-{}", l.no, 2 * k), &format!("Từ mới bài khóa {k}"), false) } else { player(l.book, &format!("t{}-{}", l.no, 2 * k), &format!("Từ mới bài khóa {k}"), false) }).collect();
    format!(r##"<h1>{} từ mới</h1><p class="lead">Nghe từ trong sách, rồi học bằng flashcard tới khi không còn từ nào chưa học.</p><div class="row"><a class="btn gold" href="#/bai/{n}/the">{}Học flashcard</a></div>{}<div class="cells">{}</div>"##,
        l.len, icon("cards"), if tracks.is_empty() { String::new() } else { format!(r#"<div class="tracks">{tracks}</div>"#) }, cells(book().of(n).iter()))
}

fn text_step(n: usize, k: usize) -> String {
    let l = book().lesson(n);
    let mut out = format!("<h1>Bài khóa {k}</h1>");
    if pack::has(l.book) {
        let (main, new) = (format!("t{}-{}", l.no, 2 * k - 1), format!("t{}-{}", l.no, 2 * k));
        out += &if on_page(l.book, 's', place(n).texts[k - 1].0) {
            format!(r#"<div class="row">{}{}</div><ol class="todo-list"><li>Nghe trọn bài <b>hai lần</b>. Dòng đang đọc sẽ sáng lên trên trang.</li><li>Chạm vào chữ nào cũng ra nghĩa và tiếng của chữ đó. Muốn nghe lại cả câu thì chạm loa nhỏ ở đầu câu, rồi bấm micro dưới trang, đọc to theo và xem chữ nào chưa đúng.</li><li>Che lời một nhân vật, tự nói phần của người đó.</li></ol>"#, listen_button(&main, "Nghe bài khóa", true), if pack::contains(l.book, &new) { listen_button(&new, "Nghe từ mới", false) } else { String::new() })
        } else {
            format!(r#"<ol class="todo-list"><li>Đọc câu hỏi trong sách, rồi nghe trọn bài <b>hai lần</b> và chọn đáp án.</li><li>Nghe lại, đọc to theo từng câu.</li><li>Phân vai: che lời một nhân vật và tự nói phần đó.</li><li>Đọc phần giải thích của Tiểu Ngữ (小语讲堂) ngay sau bài.</li></ol>{}{}"#,
            player(l.book, &format!("t{}-{}", l.no, 2 * k - 1), "Bài khóa", true), player(l.book, &format!("t{}-{}", l.no, 2 * k), "Từ mới của bài này", false))
        };
    } else {
        out += r#"<p>Mở sách giấy và nghe đĩa hoặc mã QR trong sách: nghe hai lần, chọn đáp án, đọc theo, phân vai.</p><button class="btn" data-act="paper">Tôi đã học phần này bằng sách giấy</button>"#;
    }
    if let Some(t) = units()[n - 1].texts.get(k - 1) {
        let lines: String = t.lines.iter().map(|x| format!(r#"<li class="{}">{}<div><p>{}</p><p class="py">{}</p><p class="vi">{}</p></div></li>"#, if x.who == 'A' { "a" } else { "b" }, say_button(x.who, x.zh), zh(x.zh), x.py, x.vi)).collect();
        let mut opts = vec![t.right, t.wrong[0], t.wrong[1]];
        hoc_core::words::shuffle(&mut opts, random);
        let opts: String = opts.iter().map(|o| format!(r#"<button class="btn" data-act="reply" data-arg="{}{o}">{}</button>"#, if *o == t.right { '1' } else { '0' }, zh(o))).collect();
        out += &format!(r#"<section class="extra"><h2>Hội thoại luyện thêm: {}</h2><p>Nghe trước khi xem chữ.</p><div class="row"><button class="btn main" data-act="talk" data-arg="{n}.{k}">{}Nghe cả đoạn</button></div><p class="ask"><b>{}</b></p><div class="row" id="replies">{opts}</div><ol class="talk hidden" id="talk">{lines}</ol></section>"#, t.title, icon("sound"), t.ask);
    }
    out
}
pub fn reply(arg: &str) {
    let ok = arg.starts_with('1');
    sound::fx(if ok { "dung" } else { "sai" });
    each("#replies .btn", |_, el| { let a = el.get_attribute("data-arg").unwrap_or_default(); if a == arg || (ok && a.starts_with('1')) { el.set_class_name(if a.starts_with('1') { "btn yes" } else { "btn nope" }); } });
    if ok { H.with_borrow_mut(|h| h.answered = true); class("#talk", "hidden", false); ready(); } else { toast("Chưa đúng, nghe lại một lần nữa nhé."); }
}
/// Đọc lần lượt cả đoạn hội thoại.
pub fn talk(arg: &str) {
    let mut p = arg.split('.').filter_map(|x| x.parse::<usize>().ok());
    let (Some(n), Some(k)) = (p.next(), p.next()) else { return };
    let lines: Vec<(char, String)> = units()[n - 1].texts[k - 1].lines.iter().map(|l| (l.who, l.zh.to_string())).collect();
    chain(lines);
}

fn grammar(n: usize) -> String {
    let body: String = units()[n - 1].points.iter().map(|p| {
        let ex: String = p.examples.iter().map(|e| format!(r#"<li>{}<div><p>{}</p><p class="py">{}</p><p class="vi">{}</p></div></li>"#, say_button('A', e.zh), zh(e.zh), e.py, e.vi)).collect();
        format!(r#"<article><h2>{}</h2><p>{}</p><ol class="talk">{ex}</ol></article>"#, p.title, p.body)
    }).collect();
    format!(r#"<h1>Ngữ pháp</h1><p class="lead">Bấm loa để nghe, bấm micro để đọc theo từng câu ví dụ, rồi tự đặt một câu của mình với mỗi điểm.</p><div class="points">{body}</div>"#)
}

pub fn written(n: usize) -> String { state::note(&format!("@v{n}")).unwrap_or_default() }
/// Bảng viết báo vừa viết xong một chữ.
pub fn char_written(c: char) {
    let Route::Write(n, _) = route::current() else { return };
    let mut w = written(n);
    if !characters(n).contains(&c) || w.contains(c) { return; }
    w.push(c);
    state::set_note(&format!("@v{n}"), &w);
    let left = characters(n).iter().filter(|c| !w.contains(**c)).count();
    toast(&if left == 0 { "Đủ chữ của bài này rồi. Quay lại bài học để sang bước sau.".to_string() } else { format!("Đã viết xong {c}. Còn {left} chữ.") });
}
fn chars(n: usize) -> String {
    let w = written(n);
    let list: String = characters(n).iter().map(|c| format!(r##"<a class="bigchar {}" href="#/bai/{n}/viet/{}">{}<small>{}</small></a>"##, if w.contains(*c) { "ok" } else { "" }, encode(&c.to_string()), zh(&c.to_string()), if w.contains(*c) { "Đã viết" } else { "Viết chữ này" })).collect();
    format!(r#"<h1>Viết chữ Hán</h1><p class="lead">Xem thứ tự nét, rồi tự viết trọn từng chữ. Nên viết thêm mỗi chữ một dòng vào vở tập viết.</p><div class="bigchars">{list}</div>"#)
}

// ---------- Viết vở ----------
// Trạng thái từng việc lưu ở `@c{bài}` dạng `mã=1`: 1 là đã viết đúng, 2 là viết sai và đã chép lại, 3 là sai chưa chép lại.
fn weak(zh: &str) -> bool { state::progress(|p| p.0.get(zh).is_some_and(|r| r.level == 0)) }
fn jots(n: usize) -> std::collections::BTreeMap<String, char> {
    state::note(&format!("@c{n}")).unwrap_or_default().split(' ').filter_map(|x| { let (k, v) = x.split_once(':')?; Some((k.to_string(), v.chars().next()?)) }).collect()
}
fn jotted(n: usize, id: &str) -> Option<char> { jots(n).get(id).copied() }
/// Danh sách từ trọng tâm chốt ở lần mở đầu, để không đổi giữa chừng khi mức nhớ đổi.
fn plan_of(n: usize) -> course::Notebook {
    let key = format!("@k{n}");
    let fixed = state::note(&key).unwrap_or_else(|| { let s = book().of(n).iter().filter(|w| weak(w.zh)).map(|w| w.zh).collect::<Vec<_>>().join(" "); state::set_note(&key, &format!("-{s}")); format!("-{s}") });
    let list: Vec<&str> = fixed.trim_start_matches('-').split(' ').collect();
    course::notebook(n, |zh| list.contains(&zh))
}
fn tasks(n: usize) -> Vec<String> {
    let b = plan_of(n);
    let mut t: Vec<String> = (0..b.focus.len()).map(|i| format!("a{i}")).collect();
    if !b.light.is_empty() { t.push("b0".into()); }
    for (k, len) in [('c', b.copy.len()), ('d', b.hear.len()), ('e', b.translate.len())] { t.extend((0..len).map(|i| format!("{k}{i}"))); }
    t
}
fn tick_box(n: usize, id: &str, label: &str) -> String {
    let on = jotted(n, id) == Some('1');
    format!(r#"<button class="btn did" data-act="jot" data-arg="{id}.{}" aria-pressed="{on}">{}{}</button>"#, if on { '0' } else { '1' }, if on { icon("check") } else { String::new() }, if on { "Đã viết" } else { label })
}
/// Câu viết trước, xem đáp án sau, rồi tự chấm. Viết sai thì phải chép lại ba lần.
fn blind(n: usize, id: &str, ask: &str, w: &Word) -> String {
    let answer = format!(r#"<div class="key"><p class="line-zh">{}{}</p><p class="py">{}</p><p>{}</p></div>"#, zh(w.ex), say_button('A', w.ex), w.ex_py, w.ex_vi);
    let tail = match jotted(n, id) {
        None => return format!(r#"<li>{ask}<details class="peek"><summary class="btn">Viết xong, xem đáp án</summary>{answer}<div class="row"><button class="btn yes" data-act="jot" data-arg="{id}.1">Tôi viết đúng</button><button class="btn nope" data-act="jot" data-arg="{id}.3">Tôi viết sai</button></div></details></li>"#),
        Some('3') => format!(r#"<div class="row"><b class="redo">Chép lại câu này 3 lần vào vở.</b><button class="btn main" data-act="jot" data-arg="{id}.2">Chép lại xong</button></div>"#),
        Some('2') => r#"<p class="ok">Sai lần đầu, đã chép lại 3 lần</p>"#.into(),
        _ => r#"<p class="ok">Viết đúng</p>"#.into(),
    };
    format!(r#"<li class="told">{answer}{tail}</li>"#)
}
fn notebook(n: usize) -> String {
    let b = plan_of(n);
    let total: u16 = b.focus.iter().map(|f| f.1).sum();
    let focus: String = b.focus.iter().enumerate().map(|(i, (w, t))| format!(r#"<li class="copy">{}<span class="gloss"><b>{}</b><span class="py">{}</span></span><strong>{t} lần</strong>{}</li>"#, view::toned(w), w.vi, w.py, tick_box(n, &format!("a{i}"), "Viết xong"))).collect();
    let light = if b.light.is_empty() { String::new() } else { format!(r#"<div class="rest"><p>Các từ còn lại, mỗi từ <b>2 lần</b>:</p><p class="run-on">{}</p>{}</div>"#, b.light.iter().map(|w| view::toned(w)).collect::<Vec<_>>().join(" "), tick_box(n, "b0", "Viết xong")) };
    let copy: String = b.copy.iter().enumerate().map(|(i, w)| format!(r#"<li><p class="line-zh">{}{}</p><p class="py">{}</p><p>{}</p>{}</li>"#, zh(w.ex), say_button('A', w.ex), w.ex_py, w.ex_vi, tick_box(n, &format!("c{i}"), "Chép xong 2 lần"))).collect();
    let hear: String = b.hear.iter().enumerate().map(|(i, w)| blind(n, &format!("d{i}"), &format!(r#"<p class="dictate">{}<span>Nghe rồi viết ra vở, nghe lại bao nhiêu lần cũng được</span></p>"#, say_button('A', w.ex)), w)).collect();
    let tran: String = b.translate.iter().enumerate().map(|(i, w)| blind(n, &format!("e{i}"), &format!(r#"<p class="ask">{}</p>"#, w.ex_vi), w)).collect();
    // Phiếu in: mỗi chữ một hàng, chữ mẫu, ba chữ mờ để đồ, rồi ô trống.
    let mut cs: Vec<char> = vec![];
    for c in b.focus.iter().flat_map(|f| f.0.zh.chars()) { if !cs.contains(&c) { cs.push(c); } }
    let grid: String = cs.iter().map(|c| format!(r#"<div class="grid-row"><i>{c}</i>{}{}</div>"#, format!(r#"<i class="faint">{c}</i>"#).repeat(3), "<i></i>".repeat(8))).collect();
    format!(r#"<div class="notebook"><h1>Viết vở</h1><p class="lead">Lấy vở và bút ra. Viết tay thật mới nhớ được mặt chữ. Làm xong việc nào thì bấm việc đó.</p>
      <section><h2>Chép từ</h2><p>Vừa viết vừa đọc to. {} từ trọng tâm, tổng cộng {total} lượt.</p><ul class="copies">{focus}</ul>{light}<button class="btn" data-act="print">In phiếu ô chữ để tập viết</button></section>
      <section><h2>Chép câu mẫu</h2><p>Mỗi câu 2 lần. Lần hai thử che câu mẫu lại.</p><ol class="lines">{copy}</ol></section>
      <section><h2>Nghe chép chính tả</h2><ol class="lines">{hear}</ol></section>
      <section><h2>Dịch sang tiếng Trung</h2><p>Viết ra vở trước rồi mới xem bài mẫu.</p><ol class="lines">{tran}</ol></section></div>
      <div class="print-sheet" aria-hidden="true"><h1>Tập viết: HSK {}, bài {}. {}</h1><div lang="zh-CN">{grid}</div></div>"#, b.focus.len(), book().lesson(n).book, book().lesson(n).no, book().lesson(n).name)
}
pub fn jot(arg: &str) {
    let (n, i) = AT.get();
    let Some((id, v)) = arg.split_once('.') else { return };
    if n == 0 || steps(n)[i] != Step::Notebook { return; }
    let mut all = jots(n);
    if v == "0" { all.remove(id); } else { all.insert(id.into(), v.chars().next().unwrap_or('1')); }
    state::set_note(&format!("@c{n}"), &all.iter().map(|(k, v)| format!("{k}:{v}")).collect::<Vec<_>>().join(" "));
    // Chỉ vẽ lại phần này để không bị nhảy trang.
    let at = win().scroll_y().unwrap_or(0.0);
    if let Some(el) = q(".notebook") { let t = notebook(n); let _ = el.set_outer_html(t.split("<div class=\"print-sheet\"").next().unwrap_or(&t)); }
    win().scroll_to_with_x_and_y(0.0, at);
    ready();
}

// ---------- Sách bài tập ----------
fn answers(n: usize) -> String { state::note(&format!("@w{n}")).unwrap_or_default() }
fn answer_sheet(kinds: &[u8], saved: &str) -> String {
    let saved: Vec<&str> = saved.split('|').collect();
    kinds.iter().enumerate().map(|(i, k)| {
        let mine = saved.get(i).copied().unwrap_or("");
        let input = if *k == 0 { format!(r#"<input class="write" data-q="{i}" value="{}" aria-label="Câu {}" placeholder="Viết câu trả lời">"#, escape(mine), i + 1) }
            else { ('A'..).take(*k as usize).map(|c| format!(r#"<button class="{}" data-act="tick" data-arg="{i}.{c}">{c}</button>"#, if mine == c.to_string() { "on" } else { "" })).collect() };
        format!(r#"<li><span>{}</span>{input}</li>"#, i + 1)
    }).collect()
}
fn workbook(n: usize) -> String {
    let l = book().lesson(n);
    let tracks: String = (1..=place(n).tracks).map(|k| if on_page(l.book, 'b', place(n).workbook.0) { listen_button(&format!("w{}-{k}", l.no), &if place(n).tracks > 1 { format!("Bài nghe {k}") } else { "Nghe bài tập".into() }, k == 1) } else { player(l.book, &format!("w{}-{k}", l.no), &format!("Bài nghe {k}"), false) }).collect();
    let kinds = sheet(n);
    let body = if kinds.is_empty() { "<p>Bài này trong sách bài tập là phần luyện phát âm và nhận mặt chữ. Nghe, đọc to theo, điền vào sách rồi bấm xong.</p>".to_string() }
        else { format!(r#"<p>Làm trong sách, rồi điền đáp án vào phiếu. Phiếu tự lưu.</p><ol class="sheet-list" id="answers" data-key="@w{n}">{}</ol><p class="hint">Sách bài tập của bạn không in kèm đáp án, nên phiếu này để lưu bài và đối chiếu với đáp án của thầy cô. Điểm tính ở bước sau.</p>"#, answer_sheet(&kinds, &answers(n))) };
    format!(r#"<h1>Sách bài tập</h1><p class="lead">Trang {} tới {}.</p><div class="tracks">{tracks}</div>{body}"#, place(n).workbook.0, place(n).workbook.1)
}
fn put_answer(i: usize, value: &str) {
    let Some(key) = q("#answers").and_then(|e| e.get_attribute("data-key")) else { return };
    let size = doc().query_selector_all("#answers li").map_or(0, |l| l.length() as usize);
    let old = state::note(&key).unwrap_or_default();
    let mut a: Vec<String> = old.split('|').map(str::to_string).collect();
    a.resize(size, String::new());
    if let Some(x) = a.get_mut(i) { *x = value.replace('|', " "); }
    state::set_note(&key, &a.join("|"));
    ready();
}
pub fn tick(arg: &str) {
    let Some((i, c)) = arg.split_once('.') else { return };
    each("[data-act=tick]", |_, el| { let a = el.get_attribute("data-arg").unwrap_or_default(); if a.split_once('.').is_some_and(|x| x.0 == i) { el.set_class_name(if a == arg { "on" } else { "" }); } });
    put_answer(i.parse().unwrap_or(0), c);
}
pub fn typed(el: &web_sys::Element) {
    if let (Some(i), Some(v)) = (el.get_attribute("data-q").and_then(|i| i.parse().ok()), get_str(el, "value")) { put_answer(i, v.trim()); }
}

/// Đề thi thử ở cuối sách bài tập.
pub fn mock(v: usize) -> String {
    let (from, to, runs, minutes): (u16, u16, &[(u8, usize)], u32) = match v {
        1 => (121, 131, &[(3, 10), (6, 5), (3, 5), (6, 15), (3, 5)], 40),
        2 => (151, 167, &[(3, 5), (6, 5), (5, 5), (3, 10), (6, 15), (5, 5), (3, 5), (6, 5), (0, 5)], 60),
        _ => (167, 181, &[(6, 10), (3, 20), (6, 20), (3, 10), (0, 10)], 85),
    };
    AT.set((*book().volume(v).start(), usize::MAX));
    stop();
    let kinds: Vec<u8> = runs.iter().flat_map(|(k, c)| std::iter::repeat_n(*k, *c)).collect();
    let key = format!("@m{v}");
    let left = spread(v, &format!("thi-{v}"), &[('b', from, to)], "", Aim::Page('b', from));
    shell("#/bai", &format!("Đề thi thử HSK {v}"), &format!("Sách bài tập trang {from} tới {to}, làm trong {minutes} phút"), "", &left,
        &format!(r#"<h1>Thi thử</h1><p class="lead">Tắt điện thoại, bấm nghe một lần từ đầu tới cuối như thi thật.</p><div class="tracks">{}</div><ol class="sheet-list" id="answers" data-key="{key}">{}</ol>"#, if on_page(v, 'b', from) { listen_button("mock", "Nghe cả đề", true) } else { player(v, "mock", "Bài nghe cả đề", false) }, answer_sheet(&kinds, &state::note(&key).unwrap_or_default())))
}

// ---------- Bài luyện và bài chấm điểm ----------
#[derive(Default)]
struct Run { exam: Option<Exam>, /** Đang làm lại riêng những câu sai. */ retry: bool, task: Option<String>, lesson: usize, graded: bool, tasks: Vec<Task>, at: usize, wrong: Vec<usize>, picked: Vec<usize>, shown: Vec<usize>, /** Ghép cặp: tiếng đang chọn, những cặp đã xong, số lần ghép sai. */ left: Option<usize>, joined: Vec<usize>, slips: usize, typed: String, answered: bool }
thread_local!(static R: RefCell<Run> = RefCell::default());

fn drill(n: usize) -> String {
    let done = state::progress(|_| state::done(n) & (1 << steps(n).iter().position(|s| *s == Step::Drill).unwrap_or(0)) != 0);
    format!(r#"<h1>Luyện tập tổng hợp</h1><ol class="todo-list"><li>Làm phần 综合练习 trong sách: điền từ, tả tranh.</li><li>Đọc phần 课堂活动 và tự nói một mình, hoặc rủ bạn cùng làm.</li><li>Làm 10 câu dưới đây để sang bước sau.</li></ol><div class="row"><button class="btn gold" data-act="run" data-arg="{n}.0">{}{}</button></div>"#, icon("quiz"), if done { "Làm lại 10 câu" } else { "Làm 10 câu luyện tập" })
}
fn homework_intro(n: usize) -> String {
    let count = if course::is_review(n) { 30 } else { 20 };
    let best = state::note(&format!("@h{n}")).map(|s| format!("<p>Điểm cao nhất của bạn: <b>{s}</b></p>")).unwrap_or_default();
    format!(r#"<h1>Bài tập chấm điểm</h1><p class="lead">{count} câu theo dạng đề HSK: nghe chọn nghĩa, nghe câu, điền từ, chọn câu đáp, xếp câu.{}</p><p>Đúng từ {} câu trở lên là đạt và mở bài tiếp theo. Chưa đạt thì làm lại, mỗi lần đề khác nhau.</p>{best}<div class="row"><button class="btn gold" data-act="run" data-arg="{n}.1">{}Làm bài</button></div>"#,
        if course::is_review(n) { " Bài này tổng kết cả ba bài vừa học." } else { "" }, (count as f64 * course::PASS).ceil(), icon("quiz"))
}
/// Bài Lão Gà Khô giao.
pub fn start_task(id: &str, words: &[&'static Word], style: &str) {
    stop();
    R.with_borrow_mut(|r| *r = Run { task: Some(id.into()), tasks: hoc_core::teacher::exercise(words, style, random), ..Default::default() });
    open_run(None);
}
pub fn start(arg: &str) {
    let Some((n, graded)) = arg.split_once('.').and_then(|(a, b)| Some((a.parse::<usize>().ok()?, b == "1"))) else { return };
    stop();
    let tasks = if graded { homework(n, random) } else { practice(n, random) };
    R.with_borrow_mut(|r| *r = Run { lesson: n, graded, tasks, ..Default::default() });
    open_run(Some(n));
}
fn open_run(n: Option<usize>) {
    if let Some(b) = doc().body() { let _ = b.set_attribute("data-mode", "focus"); }
    html("#app", &study::frame_html(n, ""));
    // Nút thoát quay về đúng bước đang làm.
    if let Some(a) = q(".focus .bar a") { let _ = a.set_attribute("data-act", "leave"); let _ = a.remove_attribute("href"); let _ = a.set_attribute("role", "button"); let _ = a.set_attribute("tabindex", "0"); }
    ask();
}
fn ask() {
    R.with_borrow_mut(|r| {
        r.answered = false;
        r.picked.clear();
        r.joined.clear();
        r.typed.clear();
        (r.left, r.slips) = (None, 0);
        r.shown = (0..r.tasks.get(r.at).map_or(0, |t| t.options.len())).collect();
        if r.tasks.get(r.at).is_some_and(|t| t.kind.is_order() || t.kind == Kind::Pair) {
            // Trộn cho tới khi khác thứ tự đúng.
            while r.shown.windows(2).all(|w| r.tasks[r.at].options[w[0]] <= r.tasks[r.at].options[w[1]] && w[0] < w[1]) || r.shown.iter().enumerate().all(|(i, x)| i == *x) { hoc_core::words::shuffle(&mut r.shown, random); }
        }
    });
    let over = R.with_borrow(|r| { study::meter(r.at, r.tasks.len()); r.at >= r.tasks.len() });
    if over { return result(); }
    let (page, sound, typing) = R.with_borrow(|r| {
        let t = &r.tasks[r.at];
        let (lead, han) = match t.kind { Kind::HearWord => ("Nghe từ, chọn nghĩa đúng", false), Kind::HearSentence => ("Nghe câu, chọn nghĩa đúng", false), Kind::Meaning => ("Chọn chữ Hán đúng", true), Kind::Blank => ("Điền từ vào chỗ trống", true), Kind::Order => ("Xếp thành câu đúng", true), Kind::Reply => ("Chọn câu đáp phù hợp", true), Kind::Gloss => ("Chọn nghĩa đúng", false), Kind::Sound => ("Chọn cách đọc đúng", false), Kind::TrueFalse => ("Đúng hay sai?", false), Kind::Point => ("Đây là điểm ngữ pháp nào?", false), Kind::Read => ("Đọc rồi trả lời", true),
            Kind::HearHan => ("Nghe tiếng, đoán xem là từ nào", true), Kind::HearSound => ("Nghe tiếng, chọn cách đọc đúng", false), Kind::HearBlank => ("Nghe câu, điền từ còn thiếu", true), Kind::HearOrder => ("Nghe câu rồi xếp lại cho đúng", true), Kind::HearReply => ("Nghe câu hỏi, chọn câu đáp", true),
            Kind::PickSound => ("Tiếng nào đọc đúng từ này?", true), Kind::Type => ("Nghe rồi gõ phiên âm", false), Kind::Pair => ("Nghe từng tiếng, ghép với chữ", true) };
        let ear = format!(r#"<div class="tai"><button class="listen" data-act="again" aria-label="Nghe lại">{}</button><button class="btn line cham" data-act="again-slow">Nghe chậm</button></div>"#, icon("sound"));
        let head = match t.kind {
            Kind::HearWord | Kind::HearSentence | Kind::HearHan | Kind::HearSound | Kind::HearOrder | Kind::HearReply | Kind::Type => ear,
            Kind::HearBlank => format!(r#"{ear}<div class="line">{}</div>"#, zh(&t.prompt)),
            Kind::Pair => String::new(),
            Kind::Meaning | Kind::PickSound => format!("<h1{}>{}</h1>", if t.prompt.chars().count() > 28 { " class=\"small\"" } else { "" }, t.prompt),
            Kind::Point if !t.prompt.chars().any(hoc_core::words::han) || t.prompt.contains('＿') => format!("<p class=\"mota\">{}</p>", mixed(&t.prompt)),
            Kind::Read => { let (talk, q) = t.prompt.rsplit_once('\n').unwrap_or(("", &t.prompt)); format!(r#"<div class="doan">{}</div><h1 class="small">{q}</h1>"#, talk.lines().map(|l| format!("<p>{}</p>", zh(l))).collect::<String>()) }
            Kind::TrueFalse => { let (what, claim) = t.prompt.split_once('\n').unwrap_or(("", &t.prompt)); format!(r#"{}<p class="phan">{}</p>"#, if t.sound.is_some() { ear } else { format!(r#"<div class="line">{}</div>"#, zh(what)) }, mixed(claim)) }
            Kind::Order => format!("<h1 class=\"small\">{}</h1>", t.note),
            _ => format!(r#"<div class="line">{}</div>{}"#, zh(&t.prompt), if t.kind == Kind::Blank { format!("<p>{}</p>", t.note) } else { String::new() }),
        };
        let body = if t.kind == Kind::Type {
            r#"<div class="go-am"><input id="go-am" autocomplete="off" autocapitalize="off" autocorrect="off" spellcheck="false" enterkeyhint="done" aria-label="Phiên âm nghe được" placeholder="Ví dụ: ni hao"><p>Không cần gõ dấu thanh</p><div class="row controls"><button class="btn line" data-act="dont-know">Không biết</button><button class="btn gold" id="check" data-act="check">Kiểm tra</button></div></div>"#.to_string()
        } else if t.kind == Kind::Pair {
            let left: String = (0..t.options.len()).map(|i| format!(r#"<button class="opt tieng" data-act="pair-ear" data-arg="{i}" aria-label="Tiếng {}">{}<b>{}</b></button>"#, i + 1, icon("sound"), i + 1)).collect();
            let right: String = r.shown.iter().map(|i| format!(r#"<button class="opt chu" data-act="pair-han" data-arg="{i}">{}</button>"#, zh(&t.options[*i]))).collect();
            format!(r#"<div class="cap"><div>{left}</div><div>{right}</div></div>"#)
        } else if t.kind == Kind::PickSound {
            format!(r#"<div class="opts three">{}</div><div class="row controls"><button class="btn gold" id="check" data-act="check" disabled>Chọn tiếng này</button></div>"#, (0..t.options.len()).map(|i| format!(r#"<button class="opt tieng" data-act="hear-opt" data-arg="{i}">{}<b>Tiếng {}</b></button>"#, icon("sound"), i + 1)).collect::<String>())
        } else if t.kind.is_order() {
            format!(r#"<div class="tray" id="tray"></div><div class="chips" id="chips">{}</div><div class="row controls"><button class="btn gold" id="check" data-act="check" disabled>Kiểm tra</button></div>"#, r.shown.iter().map(|i| format!(r#"<button class="chip-btn" data-act="chip" data-arg="{i}">{}</button>"#, zh(&t.options[*i]))).collect::<String>())
        } else {
            format!(r#"<div class="opts {}">{}</div>"#, match t.options.len() { 3 => "three", 2 => "two", _ => "" }, t.options.iter().enumerate().map(|(i, o)| format!(r#"<button class="opt" data-act="mark" data-arg="{i}"><kbd>{}</kbd>{}</button>"#, i + 1, if han { zh(o) } else { format!("<span>{}</span>", mixed(o)) })).collect::<String>())
        };
        (format!(r#"<div class="ask-box"><div class="question"><p>{lead}</p>{head}</div>{body}<div class="verdict" id="verdict" role="status"></div></div>"#), t.sound.clone().filter(|_| t.kind.is_heard() || t.kind == Kind::TrueFalse), t.kind == Kind::Type)
    });
    html("#stage", &page);
    if let Some((who, s)) = sound { after(350, move || say(who, &s)); }
    if typing { focus("#go-am"); }
}
/// Nghe lại chậm hơn, cho câu dài hay chưa quen tai.
pub fn again_slow() {
    let clip = || q("#clip").and_then(|e| e.dyn_into::<HtmlMediaElement>().ok());
    if let Some(a) = clip() { a.set_default_playback_rate(0.65); }
    again();
    if let Some(a) = clip() { a.set_default_playback_rate(1.0); }
}
/// Bấm nghe một trong các tiếng để chọn.
pub fn hear_opt(arg: &str) {
    let Ok(i) = arg.parse::<usize>() else { return };
    let Some((word, done)) = R.with_borrow_mut(|r| { let w = r.tasks.get(r.at)?.options.get(i)?.clone(); if !r.answered { r.picked = vec![i]; } Some((w, r.answered)) }) else { return };
    say('A', &word);
    if done { return; }
    each(".opt", |k, el| { let _ = el.set_attribute("aria-pressed", if k == i { "true" } else { "false" }); });
    if let Some(c) = q("#check") { let _ = c.remove_attribute("disabled"); }
}
/// Ghép cặp: chọn một tiếng, rồi chọn chữ.
pub fn pair_ear(arg: &str) {
    let Ok(i) = arg.parse::<usize>() else { return };
    let Some(word) = R.with_borrow_mut(|r| { let w = r.tasks.get(r.at)?.options.get(i)?.clone(); if !r.joined.contains(&i) { r.left = Some(i); } Some(w) }) else { return };
    say('A', &word);
    each(".opt.tieng", |k, el| { let _ = el.set_attribute("aria-pressed", if k == i { "true" } else { "false" }); });
}
pub fn pair_han(arg: &str) {
    let Ok(i) = arg.parse::<usize>() else { return };
    let Some((left, ok, all)) = R.with_borrow_mut(|r| {
        if r.answered || r.joined.contains(&i) { return None; }
        let Some(left) = r.left else { return Some((None, false, false)) };
        let ok = left == i;
        if ok { r.joined.push(i); r.left = None; } else { r.slips += 1; }
        Some((Some(left), ok, r.joined.len() == r.tasks[r.at].options.len()))
    }) else { return };
    let Some(left) = left else { return toast("Bấm nghe một tiếng trước đã.") };
    let sel = |side: &str, k: usize| format!(r#".opt.{side}[data-arg="{k}"]"#);
    if ok {
        for x in [sel("tieng", left), sel("chu", i)] { class(&x, "right", true); if let Some(e) = q(&x) { let _ = e.set_attribute("aria-pressed", "false"); } }
        if all { mark(None) } else { sound::fx("lat"); }
    } else {
        let x = sel("chu", i);
        class(&x, "wrong", true);
        sound::fx("sai");
        after(600, move || class(&x, "wrong", false));
    }
}
pub fn skip() { R.with_borrow_mut(|r| r.typed = "-".into()); mark(None); }
/// Bấm Kiểm tra, hoặc Enter trong ô gõ.
pub fn check_now() {
    if let Some(e) = q("#go-am") {
        let t = get_str(&e, "value").unwrap_or_default().trim().to_string();
        if t.is_empty() { return toast("Gõ thử đi, sai cũng không sao."); }
        R.with_borrow_mut(|r| if !r.answered { r.typed = t });
    }
    mark(None);
}
pub fn again() {
    if let Some((who, s)) = R.with_borrow(|r| r.tasks.get(r.at).and_then(|t| t.sound.clone())) { say(who, &s); }
}
pub fn chip(arg: &str) {
    let Ok(i) = arg.parse::<usize>() else { return };
    let ready = R.with_borrow_mut(|r| {
        if r.answered { return None; }
        if let Some(at) = r.picked.iter().position(|x| *x == i) { r.picked.remove(at); } else { r.picked.push(i); }
        Some((r.picked.clone(), r.shown.clone(), r.tasks[r.at].options.clone()))
    });
    let Some((picked, shown, options)) = ready else { return };
    let b = |i: &usize| format!(r#"<button class="chip-btn" data-act="chip" data-arg="{i}">{}</button>"#, zh(&options[*i]));
    html("#tray", &picked.iter().map(b).collect::<String>());
    html("#chips", &shown.iter().filter(|i| !picked.contains(i)).map(b).collect::<String>());
    if let Some(c) = q("#check") { let _ = if picked.len() == options.len() { c.remove_attribute("disabled") } else { c.set_attribute("disabled", "") }; }
}
/// Chấm câu hiện tại; `pick` là lựa chọn, hoặc `None` với bài xếp câu.
pub fn mark(pick: Option<usize>) {
    let Some((ok, right, note, sound, kind)) = R.with_borrow_mut(|r| {
        if r.answered || r.at >= r.tasks.len() { return None; }
        let t = &r.tasks[r.at];
        let whole = || t.options.concat() + &t.prompt;
        let (ok, right) = match pick {
            Some(p) => (p == t.answer, t.options.get(t.answer)?.clone()),
            None if t.kind == Kind::Type => { if r.typed.is_empty() { return None; } (hoc_core::exam::typed_right(t, &r.typed), t.options[0].clone()) }
            None if t.kind == Kind::Pair => (r.slips == 0, String::new()),
            None if t.kind == Kind::PickSound => { let p = *r.picked.first()?; (p == t.answer, t.options.get(t.answer)?.clone()) }
            None if t.kind.is_order() && r.picked.len() == t.options.len() => (r.picked.iter().map(|i| t.options[*i].as_str()).collect::<String>() == t.options.concat(), whole()),
            None => return None,
        };
        let out = (ok, right, t.note.clone(), t.sound.clone(), t.kind);
        r.answered = true;
        let word = t.word;
        after(0, move || state::answered(word, ok));
        if !ok { let at = r.at; r.wrong.push(at); }
        keep_exam(r);
        Some(out)
    }) else { return };
    sound::fx(if ok { "dung" } else { "sai" });
    let (answer, chosen, words) = R.with_borrow(|r| (r.tasks[r.at].answer, r.picked.first().copied(), r.tasks[r.at].options.clone()));
    if kind == Kind::PickSound {
        // Lộ chữ của từng tiếng, vẫn bấm nghe lại được để so.
        each(".opt", |i, el| { el.set_class_name(if i == answer { "opt tieng right" } else if Some(i) == chosen { "opt tieng wrong" } else { "opt tieng" }); el.set_inner_html(&format!("{}{}", icon("sound"), zh(&words[i]))); });
        class("#check", "hidden", true);
    } else if kind == Kind::Type {
        class(".go-am", if ok { "good" } else { "poor" }, true);
        each(".go-am input,.go-am button", |_, el| { let _ = el.set_attribute("disabled", ""); });
    } else if kind != Kind::Pair { each(".opt", |i, el| { el.set_class_name(if i == answer { "opt right" } else if Some(i) == pick { "opt wrong" } else { "opt dim" }); let _ = el.set_attribute("disabled", ""); }); }
    if kind.is_order() { class("#tray", if ok { "good" } else { "poor" }, true); if let (true, Some((w, s))) = (ok, sound.clone()) { say(w, &s); } }
    let at = R.with_borrow(|r| { study::meter(r.at + 1, r.tasks.len()); r.at });
    if ok && !matches!(kind, Kind::HearSentence | Kind::Reply | Kind::Read | Kind::HearReply | Kind::HearBlank | Kind::Pair) {
        html("#verdict", &format!("<p>Đúng. {}</p>", if kind.is_order() { zh(&right) } else { mixed(&note) }));
        after(if kind.is_order() { 1900 } else if kind.is_heard() || kind == Kind::PickSound { 1600 } else { 1000 }, move || if q(".ask-box").is_some() && R.with_borrow(|r| r.at == at && r.answered) { next(); });
    } else {
        html("#verdict", &format!(r#"<p>{} {}<br>{}</p><button class="btn gold" id="next" data-act="onward">Tiếp{}</button>"#, if ok { "Đúng." } else if kind == Kind::Pair { "Có cặp ghép nhầm. Nhớ lại nhé:" } else { "Đáp án đúng:" }, if matches!(kind, Kind::HearWord | Kind::HearSentence | Kind::Gloss | Kind::Sound | Kind::TrueFalse | Kind::Point | Kind::HearSound | Kind::Type | Kind::Pair) { mixed(&right) } else { zh(&right) }, mixed(&note), icon("next")));
        focus("#next");
    }
}
pub fn next() {
    if R.with_borrow_mut(|r| { if r.answered { r.at += 1; } r.answered }) { ask(); }
}
fn result() {
    if let Some(id) = R.with_borrow(|r| r.task.clone()) { return handed_in(&id); }
    if let Some(e) = R.with_borrow(|r| r.exam.clone()) { return exam_over(&e); }
    let (n, graded, size, good, wrong) = R.with_borrow(|r| {
        let w: String = r.wrong.iter().map(|i| { let t = &r.tasks[*i]; let (main, small) = review(t); format!("<li><div>{main}<small>{}</small></div></li>", mixed(&small)) }).collect();
        (r.lesson, r.graded, r.tasks.len(), r.tasks.len() - r.wrong.len(), w)
    });
    let pass = !graded || good as f64 >= size as f64 * course::PASS;
    let key = format!("@h{n}");
    if graded {
        let best = state::note(&key).and_then(|s| s.split_once('/').map(|(a, b)| a.parse::<f64>().unwrap_or(0.0) / b.parse::<f64>().unwrap_or(1.0))).unwrap_or(0.0);
        if good as f64 / size as f64 > best { state::set_note(&key, &format!("{good}/{size}")); }
    }
    if pass { let at = steps(n).iter().position(|s| *s == if graded { Step::Homework } else { Step::Drill }).unwrap_or(0); state::finish(n, at); }
    sound::fx(if pass { "xong" } else { "gian" });
    let title = if !graded { format!("Đúng {good} trên {size} câu") } else if pass { format!("Đạt! {good} trên {size} câu") } else { format!("Chưa đạt: {good} trên {size} câu") };
    let line = if graded && !pass { format!("Cần đúng ít nhất {} câu. Xem lại những câu sai rồi làm lại nhé.", (size as f64 * course::PASS).ceil()) } else if graded { "Bài tiếp theo đã mở.".into() } else { "Sang bước kế tiếp được rồi.".into() };
    let again = format!(r#"<button class="btn {}" data-act="run" data-arg="{n}.{}">{}Làm lại</button>"#, if pass { "line" } else { "gold" }, graded as u8, icon("again"));
    html("#stage", &format!(r#"<div class="end"><h1>{title}</h1><p>{line}</p>{}<div class="row">{}{again}</div></div>"#,
        if wrong.is_empty() { String::new() } else { format!(r#"<ul class="missed wide">{wrong}</ul>"#) }, if pass { format!(r#"<button class="btn gold" data-act="advance">Tiếp tục{}</button>"#, icon("next")) } else { String::new() }));
}
fn handed_in(id: &str) {
    let (size, wrong) = R.with_borrow(|r| (r.tasks.len(), r.wrong.iter().map(|i| r.tasks[*i].word.to_string()).collect::<Vec<_>>()));
    let good = size - wrong.len();
    let mut missed = wrong;
    missed.sort();
    missed.dedup();
    sound::fx("xong");
    crate::teacher::hand_in(id, good, size, &missed);
    let list: String = missed.iter().filter_map(|w| book().find(w)).map(|w| format!("<li><div>{}<small>{} {}</small></div></li>", zh(w.zh), w.py, w.vi)).collect();
    html("#stage", &format!(r##"<div class="end"><h1>Đúng {good} trên {size} câu</h1><p>{}</p>{}<div class="row"><a class="btn gold" href="#/lao-ga-kho" data-act="leave">Về chỗ Lão Gà Khô{}</a></div></div>"##,
        if missed.is_empty() { "Không sai câu nào. Đã nộp cho lão." } else { "Đã nộp cho lão. Những từ cần xem lại:" }, if list.is_empty() { String::new() } else { format!(r#"<ul class="missed wide">{list}</ul>"#) }, icon("next")));
}
// ---------- Đề lão ra theo lời xin ----------
fn exam_key(e: &Exam) -> String { format!("hoc:de2:{}", e.encode()) }
/// Làm dở thì nhớ lại chỗ đang làm; đề dựng từ mã nên chỉ cần nhớ số thứ tự.
fn keep_exam(r: &Run) {
    if let (Some(e), false) = (&r.exam, r.retry) { save(&exam_key(e), &format!("{}|{}", r.at + 1, r.wrong.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(","))); }
}
fn kept_exam(e: &Exam) -> (usize, Vec<usize>) {
    let s = load(&exam_key(e)).unwrap_or_default();
    let (at, wrong) = s.split_once('|').unwrap_or(("0", ""));
    (at.parse().unwrap_or(0), wrong.split(',').filter_map(|x| x.parse().ok()).filter(|i| *i < e.count).collect())
}
/// Dòng tình trạng trên thẻ đề trong khung chat.
pub fn exam_state(e: &Exam) -> String {
    let at = kept_exam(e).0;
    if at > 0 && at < e.count { return format!("Làm tiếp từ câu {}", at + 1); }
    match state::note(&format!("@q{}", e.seed)) { Some(s) => format!("Đã làm, đúng {s}"), None if e.is_cards() => "Mở bộ thẻ".into(), None => "Làm bài".into() }
}
pub fn exam(code: &str) {
    let Some(e) = Exam::decode(code) else { return html("#app", r##"<div class="wrap page"><h1>Mã đề không đúng</h1><p class="lead">Đường dẫn bị thiếu hoặc sai. Nhắn lão ra đề khác nhé.</p><div class="row"><a class="btn main" href="#/lao-ga-kho">Về chỗ Lão Gà Khô</a></div></div>"##) };
    stop();
    if e.is_cards() { return study::pack_of(e.cards()); }
    let (tasks, own) = e.compose();
    let (at, wrong) = kept_exam(&e);
    let at = if at < tasks.len() { at } else { 0 };
    if at > 0 { toast(&format!("Làm tiếp từ câu {}.", at + 1)); } else if own < tasks.len() { toast(&format!("{} chỉ đủ {own} câu không trùng, phần còn lại lấy từ bài gần đó.", e.about())); }
    R.with_borrow_mut(|r| *r = Run { exam: Some(e), tasks, at, wrong: if at > 0 { wrong } else { vec![] }, ..Default::default() });
    open_run(None);
    study::home_is("#/lao-ga-kho");
}
/// Một câu sai, viết lại thành đáp án và lời nhắc để xem lại.
fn review(t: &Task) -> (String, String) {
    match t.kind {
        Kind::Order | Kind::HearOrder => (zh(&(t.options.concat() + &t.prompt)), t.note.clone()),
        Kind::TrueFalse => (mixed(&t.note), format!("Câu này {}", if t.answer == 0 { "đúng" } else { "sai" })),
        Kind::Blank | Kind::HearBlank => (zh(&t.prompt.replace("____", &t.options[t.answer])), t.note.clone()),
        Kind::Gloss | Kind::HearWord | Kind::HearSentence => (mixed(&t.note), t.options[t.answer].clone()),
        Kind::Sound | Kind::HearSound | Kind::Type | Kind::HearHan | Kind::PickSound | Kind::Pair => (mixed(&t.note), String::new()),
        Kind::Read => (zh(&t.options[t.answer]), t.prompt.lines().last().unwrap_or("").to_string()),
        _ => (mixed(&t.options[t.answer]), if t.kind == Kind::Point { t.prompt.clone() } else { t.note.clone() }),
    }
}
fn exam_over(e: &Exam) {
    let (size, wrong, retry) = R.with_borrow(|r| (r.tasks.len(), r.wrong.clone(), r.retry));
    let good = size - wrong.len();
    if !retry {
        forget(&exam_key(e));
        state::set_note(&format!("@q{}", e.seed), &format!("{good}/{size}"));
    }
    sound::fx("xong");
    let list: String = R.with_borrow(|r| wrong.iter().map(|i| {
        let t = &r.tasks[*i];
        let (main, small) = review(t);
        format!("<li><div>{main}<small>{}</small></div></li>", mixed(&small))
    }).collect());
    let say = match good * 100 / size.max(1) { 100 => "Không sai câu nào. Lão không còn gì để chê.", 80.. => "Chắc tay rồi đấy.", 60.. => "Tạm được. Xem lại mấy câu dưới đây.", _ => "Phần này còn hổng. Làm lại câu sai một lượt là khá lên ngay." };
    html("#stage", &format!(r##"<div class="end"><h1>Đúng {good} trên {size} câu</h1><p>{say}</p><div class="row">{}<button class="btn line" data-act="exam-again" data-arg="all">{}Làm lại từ đầu</button><a class="btn {}" href="#/lao-ga-kho">Về chỗ Lão Gà Khô</a></div>{}</div>"##,
        if wrong.is_empty() { String::new() } else { format!(r#"<button class="btn gold" data-act="exam-again" data-arg="wrong">Làm lại {} câu sai</button>"#, wrong.len()) }, icon("again"), if wrong.is_empty() { "gold" } else { "line" },
        if list.is_empty() { String::new() } else { format!(r#"<ul class="missed wide">{list}</ul>"#) }));
}
/// Làm lại: chỉ những câu vừa sai, hoặc cả đề.
pub fn exam_again(which: &str) {
    if which == "all" { if let Some(e) = R.with_borrow(|r| r.exam.clone()) { forget(&exam_key(&e)); exam(&e.encode()); } return; }
    R.with_borrow_mut(|r| {
        let wrong = std::mem::take(&mut r.wrong);
        let mut i = 0;
        r.tasks.retain(|_| { i += 1; wrong.contains(&(i - 1)) });
        (r.at, r.retry) = (0, true);
    });
    ask();
}
/// Rời bài đang làm, về trang của bước.
pub fn leave() { route::redraw(); }
pub fn go_on() {
    let n = R.with_borrow(|r| r.lesson);
    let before = win().location().hash().unwrap_or_default();
    advance(n);
    if win().location().hash().unwrap_or_default() == before { route::redraw(); }
}
pub fn key(k: &str) -> bool {
    if q(".ask-box").is_none() || !matches!(route::current(), Route::Step(..) | Route::Teacher | Route::Exam(_)) { return false; }
    match k.parse::<usize>() { Ok(i) if i >= 1 && R.with_borrow(|r| r.tasks.get(r.at).is_some_and(|t| !t.kind.is_order() && !matches!(t.kind, Kind::Type | Kind::Pair) && i <= t.options.len())) => { if R.with_borrow(|r| r.tasks[r.at].kind == Kind::PickSound) { hear_opt(&(i - 1).to_string()); } else { mark(Some(i - 1)); } true } _ => false }
}

// ---------- Giọng đọc ----------
thread_local!(static TURN: Cell<u32> = const { Cell::new(0) });
/// Đọc một câu: dùng file âm thanh của trang, không có thì nhờ giọng của trình duyệt.
pub fn say(who: char, text: &str) { chain(vec![(who, text.to_string())]); }
/// Tắt mọi tiếng đang phát.
pub fn silence() {
    TURN.with(|t| t.set(t.get() + 1));
    if let Some(a) = audio() { let _ = a.pause(); }
    if let Some(a) = q("#clip").and_then(|e| e.dyn_into::<HtmlMediaElement>().ok()) { let _ = a.pause(); }
    if let Ok(s) = win().speech_synthesis() { s.cancel(); }
}
fn chain(mut lines: Vec<(char, String)>) {
    let id = TURN.with(|t| { t.set(t.get() + 1); t.get() });
    if let Some(a) = audio() { let _ = a.pause(); }
    fn go(id: u32, mut lines: Vec<(char, String)>) {
        if TURN.get() != id || lines.is_empty() { return; }
        let (who, text) = lines.remove(0);
        let Some(a) = q("#clip").and_then(|e| e.dyn_into::<HtmlMediaElement>().ok()) else { return };
        a.set_src(&format!("audio/{}.mp3", voice(who, &text)));
        let rest = lines;
        let done = wasm_bindgen::prelude::Closure::once_into_js(move || after(350, move || go(id, rest)));
        a.set_onended(Some(done.unchecked_ref()));
        let fail = wasm_bindgen::prelude::Closure::once_into_js(move || if TURN.get() == id { crate::speak_aloud(&text) });
        a.set_onerror(Some(fail.unchecked_ref()));
        let _ = a.play();
    }
    go(id, std::mem::take(&mut lines));
}
pub fn percent(n: usize) -> f64 { share(n, state::done(n)) }
