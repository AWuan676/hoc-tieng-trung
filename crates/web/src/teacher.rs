//! Lão Gà Khô: khung chat nhỏ ở góc màn hình, trang bài lão giao, và nối Zalo. Phần suy nghĩ nằm ở máy chủ `crates/teacher`.
use crate::{cloud, dom::*, learn, pack, route::{self, Route}, sage, state, view::{self, icon, mixed}};
use hoc_core::words::{Word, book};
use std::cell::{Cell, RefCell};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;

#[derive(Clone, Default)]
struct Msg { mine: bool, text: String, t: f64 }
#[derive(Clone, Default)]
struct Todo { id: u32, words: String, due: f64, kind: String }
#[derive(Clone, Default)]
struct Room { msgs: Vec<Msg>, task: Option<Todo>, zalo: bool, code: String, bot: String, ai: bool }
thread_local! {
    static ROOM: RefCell<Option<Room>> = const { RefCell::new(None) };
    static OPEN: Cell<bool> = const { Cell::new(false) };
    /// Bài được bấm làm từ trang khác, mở ngay khi tới trang bài.
    static START: Cell<Option<u32>> = const { Cell::new(None) };
    static TICKING: Cell<bool> = const { Cell::new(false) };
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
        if !TICKING.replace(true) { tick(); }
    });
}
/// Hai phút hỏi máy chủ một lần khi trang đang mở, để bài đột xuất và lời mắng tới ngay trên web.
fn tick() { after(120_000, || { if here() && doc().visibility_state() == web_sys::VisibilityState::Visible { push(); } sage::look(); tick(); }); }
pub fn here() -> bool { ROOM.with_borrow(|r| r.is_some()) }

fn read(v: &wasm_bindgen::JsValue) -> Room {
    let list = get(v, "msgs").map(|m| m.unchecked_into::<js_sys::Array>().iter().map(|m| Msg { mine: get_str(&m, "who").as_deref() == Some("s"), text: get_str(&m, "text").unwrap_or_default(), t: get(&m, "t").and_then(|t| t.as_f64()).unwrap_or(0.0) }).collect()).unwrap_or_default();
    let flag = |k: &str| get(v, k).and_then(|x| x.as_bool()).unwrap_or(false);
    Room { msgs: list, task: get(v, "task/id").and_then(|i| i.as_f64()).map(|i| Todo { id: i as u32, words: get_str(v, "task/words").unwrap_or_default(), due: get(v, "task/due").and_then(|d| d.as_f64()).unwrap_or(0.0), kind: get_str(v, "task/kind").unwrap_or_default() }), zalo: flag("zalo"), code: get_str(v, "code").unwrap_or_default(), bot: get_str(v, "bot").unwrap_or_default(), ai: flag("ai") }
}
fn keep(room: Room) {
    let before = ROOM.replace(Some(room));
    let last = |r: &Room| r.msgs.iter().rev().find(|m| !m.mine).map_or(0.0, |m| m.t);
    let (old, new) = (before.as_ref().map(last), ROOM.with_borrow(|r| r.as_ref().map_or(0.0, last)));
    sage::wake();
    sage::look();
    if old.is_some_and(|t| new > t) { crate::sound::fx(if overdue() { "gian" } else { "tin" }); }
    if OPEN.get() { seen(); paint(); }
    // Tin mới thì lão tự nói ra, khỏi phải mở khung chat.
    else if unread() > 0 && old.is_none_or(|t| new > t) { if let Some(t) = latest() { sage::play("nod", 1500); sage::say(&t, 20_000); } }
    badge();
    if route::current() == Route::Teacher && q("#bai-lao").is_some() { html("#app", &page()); }
}
fn unread() -> usize { let last: f64 = load(SEEN).and_then(|s| s.parse().ok()).unwrap_or(0.0); ROOM.with_borrow(|r| r.as_ref().map_or(0, |r| r.msgs.iter().filter(|m| !m.mine && m.t > last).count())) }
fn seen() { if let Some(t) = ROOM.with_borrow(|r| r.as_ref().and_then(|r| r.msgs.last().map(|m| m.t))) { save(SEEN, &t.to_string()); } }
fn badge() { let n = unread(); text("#lao-so", &if n > 0 { n.to_string() } else { String::new() }); }
fn latest() -> Option<String> { ROOM.with_borrow(|r| r.as_ref()?.msgs.iter().rev().find(|m| !m.mine).map(|m| plain(&m.text).replace('\n', " "))) }

pub fn thinking() -> bool { SAYING.with_borrow(|s| s.is_some()) }
fn due() -> Option<f64> { ROOM.with_borrow(|r| r.as_ref()?.task.as_ref().map(|t| t.due)).filter(|d| *d > 0.0) }
pub fn overdue() -> bool { due().is_some_and(|d| d < now()) }
pub fn due_text() -> Option<String> { due().map(|d| hoc_core::teacher::clock(d, now(), ZONE)) }
const ZONE: f64 = 7.0 * 3_600_000.0;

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
pub fn forget() { ROOM.take(); BASE.take(); badge(); if OPEN.get() { toggle(); } sage::sleep(); }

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
fn when(t: &Todo) -> String {
    if t.due <= 0.0 { return String::new(); }
    let left = (t.due - now()) / 60_000.0;
    let text = if left < 0.0 { format!("Quá hạn {}", span(-left)) } else { format!("Hạn {}, còn {}", hoc_core::teacher::clock(t.due, now(), ZONE), span(left)) };
    format!(r#"<p class="han{}">{text}</p>"#, if left < 0.0 { " bad" } else { "" })
}
fn span(minutes: f64) -> String { if minutes < 60.0 { format!("{} phút", minutes.ceil().max(1.0)) } else if minutes < 2880.0 { format!("{} giờ", (minutes / 60.0).round()) } else { format!("{} ngày", (minutes / 1440.0).round()) } }
fn link_zalo(r: &Room) -> String { format!("Gửi mã <b class=\"ma\">{}</b> cho {} trên Zalo để lão nhắn cả khi bạn không mở web.", r.code, if r.bot.is_empty() { "bot của lão".into() } else { format!("<b>{}</b>", escape(&r.bot)) }) }

// ---------- Khung chat ----------
pub fn is_open() -> bool { OPEN.get() }
pub fn toggle() {
    if !here() && !OPEN.get() { return; }
    let on = !OPEN.get();
    OPEN.set(on);
    if on {
        html("#khung", &format!(r##"<header><span class="mat">{}</span><div><b>Lão Gà Khô</b><small id="khung-tinh"></small></div><button class="btn icon" data-act="lao" aria-label="Thu khung chat">{}</button></header><div id="khung-bai"></div>
            <ol class="thread" id="thread" tabindex="0" aria-live="polite"></ol>
            <div class="compose"><textarea id="ask-sifu" rows="1" maxlength="1500" placeholder="Nhắn cho lão" aria-label="Nhắn cho Lão Gà Khô"></textarea><button class="btn icon mic" data-act="dictate" data-arg="vi" aria-pressed="false" aria-label="Nói tiếng Việt">{}<i>Việt</i></button><button class="btn icon mic" data-act="dictate" data-arg="zh" aria-pressed="false" aria-label="Nói tiếng Trung">{}<i lang="zh-CN">中</i></button><button class="btn main icon" data-act="tell" aria-label="Gửi">{}</button></div>"##,
            sage::portrait(), icon("minus"), icon("mic"), icon("mic"), icon("next")));
        sage::hush();
        seen();
        paint();
        push();
    }
    class("#khung", "open", on);
    sage::settle();
    badge();
    focus(if on { "#ask-sifu" } else { "#lao-nguoi" });
}
fn paint() {
    let Some(r) = ROOM.with_borrow(|r| r.clone()) else { return };
    text("#khung-tinh", if thinking() { "đang bấm đốt ngón tay" } else if overdue() { "đang giận" } else if r.ai { "đang trông bạn học" } else { "chỉ nhắc bài, chưa trò chuyện được" });
    let task = r.task.as_ref().map(|t| format!(r#"<div class="nhac"><div><b>{} từ, {}</b>{}</div><button class="btn main" data-act="do-task" data-arg="{}">Làm bài</button></div>"#, words(&t.words).len(), hoc_core::teacher::style_name(&t.kind), when(t), t.id)).unwrap_or_default();
    let zalo = if r.zalo { String::new() } else { format!(r#"<p class="noi">{}</p>"#, link_zalo(&r)) };
    html("#khung-bai", &(task + &zalo));
    html("#thread", &thread(&r));
    if let Some(t) = q("#thread") { t.set_scroll_top(t.scroll_height()); }
}

// ---------- Trang bài lão giao ----------
pub fn page() -> String {
    let Some(r) = ROOM.with_borrow(|r| r.clone()) else {
        return view::banner(15, &format!("<h1>Lão Gà Khô</h1><p class=\"lead\">{}</p>", if state::user().is_none() { "Đăng nhập để Lão Gà Khô biết bạn học tới đâu." } else if base().is_empty() { "Lão Gà Khô chưa tới lớp. Chủ trang cần bật máy chủ của Lão Gà Khô trước." } else { "Đang gọi Lão Gà Khô." }));
    };
    let task = match &r.task {
        Some(t) => { let w = words(&t.words); format!(r#"<section class="slip"><h2>{} từ, {}</h2>{}<p class="run-on">{}</p><button class="btn main" data-act="do-task" data-arg="{}">Làm bài{}</button></section>"#, w.len(), hoc_core::teacher::style_name(&t.kind), when(t), w.iter().map(|w| view::toned(w)).collect::<Vec<_>>().join(" "), t.id, icon("next")) }
        None => r#"<section class="slip done"><h2>Hết bài rồi</h2><p>Lão sẽ giao đột xuất lúc nào không báo trước. Muốn luyện thêm ngay thì nhắn lão “cho em bài tập”.</p></section>"#.into(),
    };
    let zalo = if r.zalo { r#"<section class="slip"><h2>Zalo</h2><p>Đã nối. Lão nhắn cho bạn cả khi không mở trang này. Gửi ảnh vở hoặc tin thoại, lão xem và sửa cho.</p></section>"#.to_string() } else { format!(r#"<section class="slip"><h2>Nối Zalo</h2><p>{}</p></section>"#, link_zalo(&r)) };
    format!(r#"<div class="wrap page" id="bai-lao"><h1>Bài lão giao</h1><div class="lao-cols">{task}{zalo}</div><div class="row"><button class="btn" data-act="lao">Nhắn cho lão</button></div></div>"#)
}
pub fn mounted() {
    if let Some(id) = START.take() { return do_task(&id.to_string()); }
    if !here() { push(); }
}
pub fn tell() {
    let Some(e) = q("#ask-sifu") else { return };
    let said = get_str(&e, "value").unwrap_or_default().trim().to_string();
    if said.is_empty() || thinking() { return; }
    crate::hear::stop();
    let _ = js_sys::Reflect::set(&e, &"value".into(), &"".into());
    SAYING.replace(Some(said.clone()));
    paint();
    sage::look();
    ask(said, |r| {
        SAYING.take();
        sage::look();
        if OPEN.get() { paint(); }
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
    let Some(t) = ROOM.with_borrow(|r| r.as_ref().and_then(|r| r.task.clone())).filter(|t| t.id.to_string() == arg) else { return };
    if OPEN.get() { toggle(); }
    if route::current() != Route::Teacher { START.set(Some(t.id)); let _ = win().location().set_hash("#/lao-ga-kho"); return; }
    let list = words(&t.words);
    if !list.is_empty() { learn::start_task(arg, &list, &t.kind); sage::settle(); }
}
/// Nộp bài: ghi vào tiến trình, lần đồng bộ sau Lão Gà Khô sẽ thấy và nhận xét.
pub fn hand_in(id: &str, good: usize, size: usize, missed: &[String]) {
    state::set_note(&format!("@g{id}"), &format!("{good}/{size}|{}", missed.join(" ")));
    ROOM.with_borrow_mut(|r| if let Some(r) = r { r.task = None; });
    sage::look();
    sage::play(if good * 5 >= size * 3 { "glad" } else { "nod" }, 2400);
}
