//! Flashcard (lật, vuốt) và quiz.
use crate::{dom::*, route::{self, Route}, state, view::{self, icon, tile, zh}};
use hoc_core::words::{Word, book, shuffle};
use std::cell::{Cell, RefCell};
use web_sys::PointerEvent;

type W = &'static Word;

#[derive(Default)]
struct Deck { queue: Vec<W>, all: Vec<W>, lesson: Option<usize>, /** Bộ thẻ do lão ra. */ given: bool, size: usize, back: bool, busy: bool }
#[derive(Default)]
struct Exam { words: Vec<W>, at: usize, wrong: Vec<W>, lesson: usize, answered: bool }

thread_local! {
    static D: RefCell<Deck> = RefCell::default();
    static E: RefCell<Exam> = RefCell::default();
    static SWIPE: Cell<Option<(f64, f64)>> = const { Cell::new(None) };
}

pub fn frame_html(lesson: Option<usize>, inner: &str) -> String {
    let back = lesson.map_or("#/on-tap".into(), |n| format!("#/bai/{n}"));
    format!(r##"<section class="focus"><img class="focus-bg" src="{}" alt=""><div class="bar"><a class="btn icon" href="{back}" aria-label="Thoát">{}</a><div class="track"><i id="fill"></i></div><span id="count"></span>{}</div><div id="stage">{inner}</div></section>"##,
        tile(lesson.map_or(5, view::tile_of)), icon("close"), crate::sound::button())
}
pub fn meter(done: usize, size: usize) {
    if let Some(el) = qh("#fill") { var(&el, "--f", if size == 0 { 1.0 } else { done as f64 / size as f64 }); }
    text("#count", &format!("{done}/{size}"));
}

// ---------- Flashcard ----------
pub fn cards(lesson: Option<usize>) {
    let t = now();
    let all: Vec<W> = match lesson {
        Some(n) => book().of(n).iter().collect(),
        None => state::progress(|p| book().words.iter().filter(|w| p.0.contains_key(w.zh)).collect()),
    };
    let queue = state::progress(|p| all.iter().copied().filter(|w| p.due(w.zh, t) || (lesson.is_some() && !p.0.contains_key(w.zh))).collect());
    html("#app", &frame_html(lesson, ""));
    deal(queue, all, lesson, false);
}
/// Bộ thẻ lão ra theo lời xin: đủ mọi thẻ, không lọc theo lịch ôn.
pub fn pack_of(all: Vec<W>) {
    html("#app", &frame_html(None, ""));
    home_is("#/lao-ga-kho");
    deal(all.clone(), all, None, true);
}
/// Nút thoát trên thanh đầu dẫn về đâu.
pub fn home_is(to: &str) { if let Some(a) = q(".focus .bar a") { let _ = a.set_attribute("href", to); let _ = a.remove_attribute("data-act"); let _ = a.remove_attribute("role"); } }
fn on_cards() -> bool { matches!(route::current(), Route::Cards(_) | Route::Exam(_)) && q("#card").is_some() }
fn deal(mut queue: Vec<W>, all: Vec<W>, lesson: Option<usize>, given: bool) {
    shuffle(&mut queue, js_sys::Math::random);
    D.with_borrow_mut(|d| *d = Deck { size: queue.len(), queue, all, lesson, given, back: false, busy: false });
    card();
}
fn card() {
    let (w, left, size, lesson, any) = D.with_borrow_mut(|d| { d.back = false; d.busy = false; (d.queue.first().copied(), d.queue.len(), d.size, d.lesson, !d.all.is_empty()) });
    meter(size - left, size);
    let Some(w) = w else {
        let next = if D.with_borrow(|d| d.given) { format!(r##"<a class="btn gold" href="#/lao-ga-kho">Về chỗ Lão Gà Khô{}</a>"##, icon("next")) } else { match lesson { Some(n) => format!(r##"<a class="btn gold" href="#/bai/{n}">Về bài học{}</a>"##, icon("next")), None => r##"<a class="btn gold" href="#/">Về lộ trình</a>"##.into() } };
        return html("#stage", &format!(r##"<div class="end"><h1>{}</h1><p>{}</p><div class="row">{next}<a class="btn line" href="#/">Xem tranh</a>{}</div></div>"##,
            if any { "Xong lượt này" } else { "Chưa có từ nào cần ôn" },
            if any { "Từ đã nhớ sẽ quay lại sau 1, 3, 7, 14 rồi 30 ngày." } else { "Học một bài trước, từ đến hạn sẽ xuất hiện ở đây." },
            if any { format!(r#"<button class="btn line" data-act="redeal">{}Ôn lại từ đầu</button>"#, icon("again")) } else { String::new() }));
    };
    html("#stage", &format!(r##"<div class="deck{}"><div class="card" id="card"><div class="face front">{}<p>Từ này nghĩa là gì?</p></div>
        <div class="face rear">{}<p class="read"><span>{}</span> {}</p><h2>{}</h2><div class="eg"><p>{}</p><p>{}</p><p>{}</p></div></div>
        <span class="stamp yes">Đã nhớ</span><span class="stamp no">Chưa nhớ</span></div></div>
      <div class="row controls"><button class="btn icon line" data-act="say" data-arg="A{}" aria-label="Nghe">{}</button>{}<button class="btn line ask mean" data-act="mean" data-arg="{}">{}<i>Việt</i><span>Nói nghĩa</span></button>
        <button class="btn gold ask" id="flip" data-act="flip">Xem nghĩa</button>
        <button class="btn line answer" data-act="no">{}Chưa nhớ</button><button class="btn gold answer" id="yes" data-act="yes">{}Đã nhớ</button></div>
      <p class="keys">Phím cách để lật, mũi tên trái hoặc phải để trả lời</p>"##,
        if left > 1 { " more" } else { "" }, big(w), format!(r#"<div class="big n{}">{}</div>"#, w.zh.chars().count(), view::toned(w)), w.py, w.hv, w.vi, zh(w.ex), w.ex_py, w.ex_vi, w.zh, icon("sound"), crate::hear::mic(w.zh).replace("btn icon", "btn icon line").replace("</button>", r#"<i lang="zh-CN">中</i></button>"#), w.zh, icon("mic"), icon("again"), icon("check")));
    focus("#flip");
}
fn big(w: &Word) -> String {
    format!(r#"<div class="big n{}">{}</div>"#, w.zh.chars().count(), zh(w.zh))
}
pub fn flip() {
    if !on_cards() { return; }
    let back = D.with_borrow_mut(|d| { if !d.busy { d.back = !d.back; } d.back });
    class(".focus", "is-back", back);
    focus(if back { "#yes" } else { "#flip" });
}
pub fn answer(ok: bool) {
    if !on_cards() { return; }
    let w = D.with_borrow_mut(|d| {
        if d.busy || !d.back || d.queue.is_empty() { return None; }
        d.busy = true;
        let w = d.queue.remove(0);
        if !ok { d.queue.push(w); }
        Some(w)
    });
    let Some(w) = w else { return };
    state::mark(w.zh, ok);
    crate::sound::fx(if ok { "dung" } else { "lat" });
    class("#card", if ok { "gone-right" } else { "gone-left" }, true);
    after(if calm() { 0 } else { 260 }, || if on_cards() { class(".focus", "is-back", false); card(); });
}
pub fn redeal() {
    let (all, lesson, given) = D.with_borrow(|d| (d.all.clone(), d.lesson, d.given));
    deal(all.clone(), all, lesson, given);
}
pub fn down(e: &PointerEvent) {
    if e.button() == 0 { SWIPE.set(Some((e.client_x() as f64, 0.0))); }
}
pub fn swipe(e: &PointerEvent) {
    let (Some((x, _)), Some(el)) = (SWIPE.get(), qh("#card")) else { return };
    let dx = e.client_x() as f64 - x;
    SWIPE.set(Some((x, dx)));
    if D.with_borrow(|d| d.back && !d.busy) && dx.abs() > 4.0 {
        class("#card", "held", true);
        var(&el, "--dx", dx);
        var(&el, "--pull", (dx / 120.0).clamp(-1.0, 1.0));
    }
}
pub fn up() {
    let Some((_, dx)) = SWIPE.take() else { return };
    let back = D.with_borrow(|d| d.back);
    class("#card", "held", false);
    if back && dx.abs() > 110.0 { return answer(dx > 0.0); }
    if let Some(el) = qh("#card") { var(&el, "--dx", 0.0); var(&el, "--pull", 0.0); }
    if dx.abs() < 5.0 { flip(); }
}
/// Trình duyệt giành cử chỉ (ví dụ để cuộn trang): đưa thẻ về chỗ cũ.
pub fn cancel() {
    SWIPE.set(None);
    class("#card", "held", false);
    if let Some(el) = qh("#card") { var(&el, "--dx", 0.0); var(&el, "--pull", 0.0); }
}

// ---------- Quiz ----------
pub fn quiz(lesson: usize) {
    let mut words: Vec<W> = book().of(lesson).iter().collect();
    shuffle(&mut words, js_sys::Math::random);
    words.truncate(10);
    E.with_borrow_mut(|e| *e = Exam { words, lesson, ..Default::default() });
    html("#app", &frame_html(Some(lesson), ""));
    ask();
}
fn ask() {
    let (w, at, size, lesson) = E.with_borrow_mut(|e| { e.answered = false; (e.words.get(e.at).copied(), e.at, e.words.len(), e.lesson) });
    meter(at, size);
    let Some(w) = w else { return result() };
    // Xen kẽ: Trung sang Việt, rồi Việt sang Trung.
    let to_zh = at % 2 == 1;
    let mut others: Vec<W> = book().of(lesson).iter().filter(|x| x.vi != w.vi).collect();
    shuffle(&mut others, js_sys::Math::random);
    others.truncate(3);
    others.push(w);
    shuffle(&mut others, js_sys::Math::random);
    let options: String = others.iter().enumerate().map(|(i, o)| format!(r#"<button class="opt" data-act="choose" data-arg="{}"><kbd>{}</kbd>{}</button>"#, o.zh, i + 1, if to_zh { zh(o.zh) } else { format!("<span>{}</span>", o.vi) })).collect();
    let head = if to_zh { format!("<h1>{}</h1><p>Chọn chữ Hán đúng</p>", w.vi) } else { format!("{}<p>{}</p>", big(w), w.py) };
    html("#stage", &format!(r#"<div class="ask-box"><div class="question">{head}</div><div class="opts">{options}</div><div class="verdict" id="verdict" role="status"></div></div>"#));
}
pub fn choose(pick: &str) {
    let Some((w, last)) = E.with_borrow_mut(|e| {
        if e.answered { return None; }
        let w = *e.words.get(e.at)?;
        e.answered = true;
        if w.zh != pick { e.wrong.push(w); }
        Some((w, e.at + 1 == e.words.len()))
    }) else { return };
    let ok = w.zh == pick;
    crate::sound::fx(if ok { "dung" } else { "sai" });
    each(".opt", |_, el| {
        let arg = el.get_attribute("data-arg").unwrap_or_default();
        let c = if arg == w.zh { "opt right" } else if arg == pick { "opt wrong" } else { "opt dim" };
        el.set_class_name(c);
        let _ = el.set_attribute("disabled", "");
    });
    let at = E.with_borrow(|e| e.at);
    meter(at + 1, E.with_borrow(|e| e.words.len()));
    if ok {
        html("#verdict", &format!("<p>{} {} ({})</p>", zh(w.zh), w.py, w.hv));
        after(950, move || if E.with_borrow(|e| e.at == at && e.answered) && matches!(route::current(), Route::Quiz(_)) { next(); });
    } else {
        html("#verdict", &format!(r#"<p>{} {} ({}) là <b>{}</b></p><button class="btn gold" id="next" data-act="next">{}{}</button>"#, zh(w.zh), w.py, w.hv, w.vi, if last { "Xem kết quả" } else { "Câu tiếp" }, icon("next")));
        focus("#next");
    }
}
pub fn next() {
    if E.with_borrow_mut(|e| { if e.answered { e.at += 1; } e.answered }) { ask(); }
}
fn result() {
    let (wrong, size, lesson) = E.with_borrow(|e| (e.wrong.clone(), e.words.len(), e.lesson));
    html("#stage", &format!(r##"<div class="end"><h1>Đúng {} trên {size} câu</h1><p>{}</p>{}<div class="row"><button class="btn gold" data-act="requiz">{}Làm lượt khác</button><a class="btn line" href="#/bai/{lesson}/the">Flashcard</a></div></div>"##,
        size - wrong.len(), if wrong.is_empty() { "Bạn nhớ rất chắc bài này." } else { "Những từ nên xem lại:" },
        if wrong.is_empty() { String::new() } else { format!(r#"<ul class="missed">{}</ul>"#, wrong.iter().map(|w| format!(r#"<li>{}<span>{}</span><span>{}</span><button class="btn icon line" data-act="say" data-arg="A{}" aria-label="Nghe">{}</button></li>"#, zh(w.zh), w.py, w.vi, w.zh, icon("sound"))).collect::<String>()) }, icon("again")));
}
pub fn requiz() {
    if let Route::Quiz(n) = route::current() { quiz(n); }
}
pub fn key(k: &str) -> bool {
    if matches!(route::current(), Route::Exam(_)) { if !on_cards() { return false; } match k { "ArrowLeft" => answer(false), "ArrowRight" => answer(true), " " | "ArrowUp" | "ArrowDown" => flip(), _ => return false } return true; }
    match (route::current(), k) {
        (Route::Cards(_), "ArrowLeft") => answer(false),
        (Route::Cards(_), "ArrowRight") => answer(true),
        (Route::Cards(_), " " | "ArrowUp" | "ArrowDown") => flip(),
        (Route::Quiz(_), "1" | "2" | "3" | "4") => {
            let mut arg = None;
            let i = k.parse::<usize>().unwrap_or(1) - 1;
            each(".opt", |j, el| if i == j { arg = el.get_attribute("data-arg") });
            if let Some(a) = arg { choose(&a); }
        }
        _ => return false,
    }
    let _ = view::wide;
    true
}
