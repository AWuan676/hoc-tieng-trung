//! Địa chỉ trang và việc chuyển cảnh.
use crate::{admin, dom::*, hear, home, learn, pack, pad, plan, sage, study, teacher, view, wipe};
use hoc_core::words::book;
use std::cell::RefCell;
use wasm_bindgen::prelude::*;

#[derive(Clone, PartialEq, Debug)]
pub enum Route {
    Home,
    Roadmap,
    Lessons,
    Lesson(usize),
    Cards(Option<usize>),
    Write(usize, String),
    Quiz(usize),
    Step(usize, usize),
    Mock(usize),
    Plan,
    Books,
    Admin,
    Teacher,
    /// Đề lão ra theo lời xin; chuỗi là mã đề.
    Exam(String),
    Wipe,
    Review,
    Search(String),
}
thread_local!(static NOW: RefCell<Option<Route>> = const { RefCell::new(None) });

pub fn current() -> Route {
    NOW.with_borrow(|r| r.clone()).unwrap_or(Route::Home)
}
fn read() -> Route {
    let hash = win().location().hash().unwrap_or_default();
    let parts: Vec<String> = hash.trim_start_matches('#').trim_start_matches('/').split('/')
        .map(|p| js_sys::decode_uri_component(p).map(String::from).unwrap_or_default()).collect();
    let at = |i: usize| parts.get(i).map_or("", String::as_str);
    let n = at(1).parse().ok().filter(|n| (1..=book().lessons.len()).contains(n));
    match (at(0), n, at(2)) {
        ("bai", Some(n), "the") => Route::Cards(Some(n)),
        ("bai", Some(n), "viet") => Route::Write(n, at(3).to_string()),
        ("bai", Some(n), "quiz") => Route::Quiz(n),
        ("bai", Some(n), "buoc") => match at(3).parse::<usize>() { Ok(i) if (1..=hoc_core::course::steps(n).len()).contains(&i) => Route::Step(n, i - 1), _ => Route::Lesson(n) },
        ("thi", Some(v), _) if v <= 3 => Route::Mock(v),
        ("lo-trinh", _, _) => Route::Roadmap,
        ("lich", _, _) => Route::Plan,
        ("sach", _, _) => Route::Books,
        ("tien-trinh" | "xoa", _, _) => Route::Wipe,
        ("quan-ly", _, _) => Route::Admin,
        ("de", _, _) if !at(1).is_empty() => Route::Exam(at(1).to_string()),
        ("lao-ga-kho" | "lao-su", _, _) => Route::Teacher,
        ("bai", Some(n), _) => Route::Lesson(n),
        ("bai", None, _) => Route::Lessons,
        ("on-tap", _, _) if at(1) == "the" => Route::Cards(None),
        ("on-tap", _, _) => Route::Review,
        ("tra-tu", _, _) => Route::Search(at(1).to_string()),
        _ => Route::Home,
    }
}

pub fn go() {
    let next = read();
    let first = NOW.with_borrow(|r| r.is_none());
    if NOW.with_borrow(|r| r.as_ref() == Some(&next)) { return; }
    let from_study = !matches!(current(), Route::Home) && !first;
    if !matches!(next, Route::Step(..) | Route::Mock(_) | Route::Lesson(_)) { learn::stop(); pack::release(); }
    // Trong cùng một bài, sách nằm yên và ống kính bay tới; hai lớp hình chồng nhau chỉ làm rối.
    let desk = |r: &Route| match r { Route::Lesson(n) | Route::Step(n, _) if pack::has(book().lesson(*n).book) => Some(*n), _ => None };
    let stays = desk(&next).is_some() && desk(&next) == desk(&current());
    NOW.with_borrow_mut(|r| *r = Some(next));
    hear::close();
    crate::hanzii::drop_now();
    // Menu đang mở làm ảnh chụp thanh đầu cao thêm, chuyển cảnh sẽ kéo giãn nó.
    if let Some(m) = q("#account details[open]") { let _ = m.remove_attribute("open"); }
    let draw = move || {
        show(from_study);
        after(80, sage::settle);
        win().scroll_to_with_x_and_y(0.0, 0.0);
        if !first { focus("#app"); }
    };
    let d = doc();
    match method(&d, "startViewTransition") {
        Some(f) if !first && !stays && !calm() => { let _ = f.call1(&d, &Closure::once_into_js(draw)); }
        _ => draw(),
    }
}
/// Vẽ lại khi dữ liệu đổi; không cắt ngang lúc đang học.
pub fn refresh() {
    if matches!(current(), Route::Home | Route::Roadmap | Route::Lessons | Route::Lesson(_) | Route::Review | Route::Plan | Route::Wipe) { show(false); }
    view::header();
}
pub fn redraw() {
    show(false);
    win().scroll_to_with_x_and_y(0.0, 0.0);
}
fn show(from_study: bool) {
    let r = current();
    // Mở bài của quyển nào thì quyển đó thành quyển đang học.
    if let Route::Lesson(n) | Route::Step(n, _) = r { crate::state::set_volume(book().lesson(n).book); }
    let mode = match r { Route::Search(_) => "hanzii", Route::Home => "home", Route::Teacher if teacher::here() => "lao", Route::Cards(_) | Route::Quiz(_) | Route::Exam(_) => "focus", Route::Write(..) => "desk", Route::Step(..) | Route::Mock(_) => "learn", Route::Lesson(n) if pack::has(book().lesson(n).book) => "learn", _ => "page" };
    if let Some(b) = doc().body() { let _ = b.set_attribute("data-mode", mode);
        // Mỗi trang một sắc; trang của bài thì theo sắc của bài.
        let pig = match r { Route::Lesson(n) | Route::Step(n, _) | Route::Write(n, _) | Route::Quiz(n) | Route::Cards(Some(n)) => view::pigment(n), Route::Lessons => 0, Route::Plan | Route::Mock(_) => 2, Route::Review | Route::Cards(None) => 3, Route::Books | Route::Teacher => 4, _ => 1 };
        let _ = b.set_attribute("data-pig", &pig.to_string());
    }
    let b = book();
    let title = match &r {
        Route::Home => "Trang chủ".to_string(),
        Route::Roadmap => "Lộ trình chi tiết".into(),
        Route::Lessons => "Bài học".into(),
        Route::Review | Route::Cards(None) => "Ôn tập".into(),
        Route::Search(_) => "Tra từ".into(),
        Route::Plan => "Lịch học".into(),
        Route::Books => "Sách của tôi".into(),
        Route::Admin => "Quản lý".into(),
        Route::Wipe => "Tiến trình".into(),
        Route::Teacher => "Lão Gà Khô".into(),
        Route::Exam(_) => "Đề của lão".into(),
        Route::Mock(v) => format!("Thi thử HSK {v}"),
        Route::Lesson(n) | Route::Cards(Some(n)) | Route::Write(n, _) | Route::Quiz(n) | Route::Step(n, _) => { let l = b.lesson(*n); format!("HSK {} bài {}: {}", l.book, l.no, l.name) }
    };
    doc().set_title(&format!("{title} - Học tiếng Tung Quổ Rẩn HSK"));
    match &r {
        Route::Home => { html("#app", &view::home()); home::mount(from_study); }
        Route::Roadmap => html("#app", &view::roadmap_page()),
        Route::Lessons => html("#app", &view::lessons()),
        Route::Lesson(n) => { html("#app", &learn::lesson(*n)); learn::mounted(); }
        Route::Step(n, i) => { html("#app", &learn::step(*n, *i)); learn::mounted(); }
        Route::Mock(v) => { html("#app", &learn::mock(*v)); learn::mounted(); }
        Route::Plan => html("#app", &plan::page()),
        Route::Books => html("#app", &view::books()),
        Route::Admin => html("#app", &admin::page()),
        Route::Wipe => html("#app", &wipe::page()),
        Route::Teacher => { html("#app", &teacher::page()); teacher::mounted(); }
        Route::Exam(code) => learn::exam(code),
        Route::Review => html("#app", &view::review()),
        Route::Search(w) => html("#app", &crate::hanzii::page(w)),
        Route::Cards(n) => study::cards(*n),
        Route::Quiz(n) => study::quiz(*n),
        Route::Write(n, zh) => pad::open(*n, zh),
    }
    view::header();
}
