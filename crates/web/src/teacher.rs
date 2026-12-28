//! Trang Lão Gà Khô: trò chuyện, bài lão giao, và nối Zalo. Phần suy nghĩ nằm ở máy chủ `crates/teacher`.
use crate::{cloud, dom::*, learn, pack, route::{self, Route}, state, view::{self, icon, mixed}};
use hoc_core::words::{Word, book};
use std::cell::{Cell, RefCell};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;

#[derive(Clone, Default)]
struct Msg { mine: bool, text: String, t: f64 }
#[derive(Clone, Default)]
struct Room { msgs: Vec<Msg>, task: Option<(u32, String)>, zalo: bool, code: String, bot: String, ai: bool }
thread_local! {
    static ROOM: RefCell<Option<Room>> = const { RefCell::new(None) };
    static WAIT: Cell<bool> = const { Cell::new(false) };
    /// Địa chỉ máy chủ, lấy từ tài liệu `library/teacher` trong kho riêng nên không nằm trong mã công khai.
    static BASE: RefCell<String> = const { RefCell::new(String::new()) };
    static SAYING: RefCell<Option<String>> = const { RefCell::new(None) };
}
const SEEN: &str = "hoc:laosu";

/// Địa chỉ máy chủ; ở máy phát triển có thể trỏ sang bản chạy thử.
pub fn base() -> String {
    if win().location().hostname().is_ok_and(|h| h == "localhost") { if let Some(u) = load("hoc:laosu-thu") { return u; } }
    BASE.with_borrow(|b| b.clone())
}
/// Gọi khi kho sách vừa mở.
pub fn find() {
    spawn_local(async {
        if let Some(u) = cloud::library_get("teacher").await.ok().and_then(|d| get_str(&d, "fields/d/stringValue")) { BASE.replace(u); }
        if route::current() == Route::Teacher && !here() { route::redraw(); }
        push();
    });
}
pub fn here() -> bool { ROOM.with_borrow(|r| r.is_some()) }

fn read(v: &wasm_bindgen::JsValue) -> Room {
    let list = get(v, "msgs").map(|m| m.unchecked_into::<js_sys::Array>().iter().map(|m| Msg { mine: get_str(&m, "who").as_deref() == Some("s"), text: get_str(&m, "text").unwrap_or_default(), t: get(&m, "t").and_then(|t| t.as_f64()).unwrap_or(0.0) }).collect()).unwrap_or_default();
    let flag = |k: &str| get(v, k).and_then(|x| x.as_bool()).unwrap_or(false);
    Room { msgs: list, task: get(v, "task/id").and_then(|i| i.as_f64()).map(|i| (i as u32, get_str(v, "task/words").unwrap_or_default())), zalo: flag("zalo"), code: get_str(v, "code").unwrap_or_default(), bot: get_str(v, "bot").unwrap_or_default(), ai: flag("ai") }
}
fn keep(room: Room) {
    let first = ROOM.replace(Some(room)).is_none();
    if route::current() == Route::Teacher { seen(); draw(); }
    badge();
    if first && route::current() == Route::Home && unread() > 0 { route::refresh(); }
}
fn unread() -> usize { let last: f64 = load(SEEN).and_then(|s| s.parse().ok()).unwrap_or(0.0); ROOM.with_borrow(|r| r.as_ref().map_or(0, |r| r.msgs.iter().filter(|m| !m.mine && m.t > last).count())) }
fn seen() { if let Some(t) = ROOM.with_borrow(|r| r.as_ref().and_then(|r| r.msgs.last().map(|m| m.t))) { save(SEEN, &t.to_string()); } }
fn badge() {
    class("[data-nav=teacher]", "hidden", !here());
    let n = unread();
    text("#words", &if n > 0 { n.to_string() } else { String::new() });
}
/// Tin mới nhất chưa đọc, để hiện ở trang chủ.
pub fn latest() -> Option<String> { if unread() == 0 { return None; } ROOM.with_borrow(|r| r.as_ref()?.msgs.iter().rev().find(|m| !m.mine).map(|m| plain(&m.text))) }

/// Gửi tiến trình cho Lão Gà Khô sau mỗi lần đồng bộ; gom các lần sát nhau làm một.
pub fn push() {
    if base().is_empty() || !pack::is_member() || WAIT.replace(true) { return; }
    after(if here() { 6000 } else { 200 }, || {
        WAIT.set(false);
        if state::user().is_none() { return; }
        spawn_local(async {
            let body = format!(r#"{{"progress":{}}}"#, cloud::quote(&state::progress(|p| p.encode())));
            if let Ok(v) = cloud::teacher(&base(), "sync", &body).await { keep(read(&v)); }
        });
    });
}
pub fn forget() { ROOM.take(); BASE.take(); badge(); }

fn words(list: &str) -> Vec<&'static Word> { list.split(' ').filter_map(|w| book().find(w)).collect() }
/// Đường dẫn làm bài chỉ cần cho Zalo; trên web đã có nút ngay bên cạnh.
fn plain(text: &str) -> String {
    let cut = text.find("https://").filter(|_| text.contains("#/lao-ga-kho")).map_or(text, |i| text[..i].trim_end_matches("Làm bài: ").trim_end_matches(" Làm ở "));
    cut.replace("**", "").trim().to_string()
}
fn bubble(text: &str) -> String { mixed(&escape(&plain(text))).replace('\n', "<br>") }
fn stamp(t: f64) -> String { let d = js_sys::Date::new(&t.into()); format!("{:02}:{:02}, {}/{}", d.get_hours(), d.get_minutes(), d.get_date(), d.get_month() + 1) }

fn thread(r: &Room) -> String {
    let mut out: String = r.msgs.iter().map(|m| format!(r#"<li class="{}"><p>{}</p><small>{}</small></li>"#, if m.mine { "me" } else { "sifu" }, bubble(&m.text), stamp(m.t))).collect();
    if let Some(s) = SAYING.with_borrow(|s| s.clone()) { out += &format!(r#"<li class="me"><p>{}</p></li><li class="sifu thinking"><p>Lão đang nghĩ<i></i><i></i><i></i></p></li>"#, bubble(&s)); }
    out
}
pub fn page() -> String {
    let Some(r) = ROOM.with_borrow(|r| r.clone()) else {
        return view::banner(15, &format!("<h1>Lão Gà Khô</h1><p class=\"lead\">{}</p>", if state::user().is_none() { "Đăng nhập để Lão Gà Khô biết bạn học tới đâu." } else if base().is_empty() { "Lão Gà Khô chưa tới lớp. Chủ trang cần bật máy chủ của Lão Gà Khô trước." } else { "Đang gọi Lão Gà Khô." }));
    };
    let task = match &r.task {
        Some((id, list)) => { let w = words(list); format!(r#"<section class="slip"><h2>Lão giao</h2><p>{} từ, khoảng {} phút</p><p class="run-on">{}</p><button class="btn main" data-act="do-task" data-arg="{id}">Làm bài{}</button></section>"#, w.len(), (w.len() / 2).max(2), w.iter().map(|w| view::toned(w)).collect::<Vec<_>>().join(" "), icon("next")) }
        None => r#"<section class="slip done"><h2>Hết bài lão giao</h2><p>Muốn luyện thêm thì nhắn “cho em bài tập”.</p></section>"#.into(),
    };
    let zalo = if r.zalo { r#"<section class="slip linked"><h2>Zalo</h2><p>Đã nối. Lão nhắn cho bạn cả khi không mở trang này. Gửi ảnh vở hoặc tin thoại, lão xem và sửa cho.</p></section>"#.to_string() }
        else { format!(r#"<section class="slip"><h2>Nối Zalo</h2><p>Mở bot {} trên Zalo rồi gửi mã này. Mã chỉ dùng được một lần.</p><p class="code">{}</p></section>"#, if r.bot.is_empty() { "của Lão Gà Khô".into() } else { format!("<b>{}</b>", escape(&r.bot)) }, r.code) };
    format!(r#"<div class="wrap page class-room"><section class="talk-room" aria-label="Trò chuyện với Lão Gà Khô"><h1>Lão Gà Khô</h1><ol class="thread" id="thread" tabindex="0" aria-live="polite">{}</ol>
        <div class="compose"><textarea id="ask-sifu" rows="1" maxlength="1500" placeholder="Hỏi lão" aria-label="Nhắn cho Lão Gà Khô"></textarea><button class="btn main" data-act="tell">Gửi</button></div>{}</section>
        <aside>{task}{zalo}</aside></div>"#, thread(&r), if r.ai { "" } else { r#"<p class="hint">Phần trò chuyện chưa bật. Lão vẫn nhắc hạn và giao bài.</p>"# })
}
pub fn mounted() { seen(); badge(); if let Some(t) = q("#thread") { t.set_scroll_top(t.scroll_height()); } if !here() { push(); } }
/// Vẽ lại mà giữ chữ đang gõ dở.
fn draw() {
    let typed = q("#ask-sifu").and_then(|e| get_str(&e, "value")).unwrap_or_default();
    html("#app", &page());
    if let Some(e) = q("#ask-sifu") { let _ = js_sys::Reflect::set(&e, &"value".into(), &typed.as_str().into()); }
    if let Some(t) = q("#thread") { t.set_scroll_top(t.scroll_height()); }
}
pub fn tell() {
    let Some(e) = q("#ask-sifu") else { return };
    let said = get_str(&e, "value").unwrap_or_default().trim().to_string();
    if said.is_empty() || SAYING.with_borrow(|s| s.is_some()) { return; }
    let _ = js_sys::Reflect::set(&e, &"value".into(), &"".into());
    SAYING.replace(Some(said.clone()));
    draw();
    focus("#ask-sifu");
    ask(said, |r| {
        SAYING.take();
        if route::current() == Route::Teacher { draw(); focus("#ask-sifu"); }
        if r.is_none() { toast("Chưa gửi được cho lão. Kiểm tra mạng rồi thử lại."); }
    });
}
/// Hỏi Lão Gà Khô từ bất kỳ đâu; `then` nhận câu trả lời.
pub fn ask(said: String, then: impl FnOnce(Option<String>) + 'static) {
    spawn_local(async move {
        let r = cloud::teacher(&base(), "chat", &format!(r#"{{"text":{}}}"#, cloud::quote(&said))).await;
        let Ok(v) = r else { return then(None) };
        let room = read(&v);
        let reply = room.msgs.iter().rev().find(|m| !m.mine).map(|m| m.text.clone());
        SAYING.take();
        keep(room);
        then(reply);
    });
}
pub fn answer_html(text: &str) -> String { format!(r#"<div class="told-by"><b>Lão Gà Khô</b><p>{}</p></div>"#, bubble(text)) }
pub fn do_task(arg: &str) {
    let list = ROOM.with_borrow(|r| r.as_ref().and_then(|r| r.task.clone())).filter(|t| t.0.to_string() == arg).map(|t| words(&t.1)).unwrap_or_default();
    if !list.is_empty() { learn::start_task(arg, &list); }
}
/// Nộp bài: ghi vào tiến trình, lần đồng bộ sau Lão Gà Khô sẽ thấy và nhận xét.
pub fn hand_in(id: &str, good: usize, size: usize, missed: &[String]) {
    state::set_note(&format!("@g{id}"), &format!("{good}/{size}|{}", missed.join(" ")));
    ROOM.with_borrow_mut(|r| if let Some(r) = r { r.task = None; });
}
