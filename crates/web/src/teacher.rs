//! Lão Gà Khô: khung chat nhỏ ở góc màn hình, phòng chat toàn trang, và nối Zalo. Phần suy nghĩ nằm ở máy chủ `crates/teacher`.
use crate::{cloud, dom::*, learn, pack, route::{self, Route}, sage, state, view::{self, icon, mixed}};
use hoc_core::{command::{self, Web}, exam, habit::{Fire, Settings}, words::{Word, book}};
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
    /// Khung đang ở trang cài đặt thay cho trò chuyện.
    static TUNING: Cell<bool> = const { Cell::new(false) };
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
    // Lão vừa đổi gì trong tiến trình thì máy này nhận luôn, trang đang mở vẽ lại theo.
    if get_str(v, "patch").is_some_and(|p| state::take_patch(&p)) { route::refresh(); if full() { html("#khung-dat", &tuning()); } show_streak(); }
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
    if live() { seen(); paint(); }
    // Tin mới thì lão tự nói ra, khỏi phải mở khung chat.
    else if unread() > 0 && old.is_none_or(|t| new > t) { if let Some(t) = latest() { sage::play("nod", 1500); sage::say(&t, 20_000); } }
    badge();
    // Mở thẳng trang chat thì trang vẽ trước khi lão tới; tới rồi thì vẽ lại.
    if before.is_none() && route::current() == Route::Teacher { route::redraw(); }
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
pub fn forget() { ROOM.take(); BASE.take(); badge(); if OPEN.get() { toggle(); } sage::sleep(); if full() { route::redraw(); } }

fn words(list: &str) -> Vec<&'static Word> { list.split(' ').filter_map(|w| book().find(w)).collect() }
/// Đường dẫn làm bài chỉ cần cho Zalo; trên web đã có nút ngay bên cạnh.
fn plain(text: &str) -> String {
    let text = command::split(&exam::split(text).0).0;
    let text = text.as_str();
    let cut = text.find("https://").filter(|_| text.contains("#/lao-ga-kho")).map_or(text, |i| text[..i].trim_end_matches("Làm bài: ").trim_end_matches(" Làm ở "));
    cut.replace("**", "").trim().to_string()
}
fn bubble(text: &str) -> String { mixed(&escape(&plain(text))).replace('\n', "<br>") }
/// Việc lão xin phép làm thì có nút đồng ý; trang lão mở giúp thì có nút mở lại.
fn doings(text: &str, last: bool) -> String {
    let (_, asks, webs) = command::split(text);
    let links: String = webs.iter().filter_map(|w| Some(format!(r##"<a class="btn" href="{}">{}{}</a>"##, w.path()?, w.label(), icon("next")))).collect();
    let yes = if last && !asks.is_empty() { r#"<button class="btn main" data-act="lao-noi" data-arg="Ừ, làm đi">Đồng ý</button><button class="btn" data-act="lao-noi" data-arg="Thôi, để nguyên">Thôi</button>"# } else { "" };
    if links.is_empty() && yes.is_empty() { String::new() } else { format!(r#"<div class="row viec">{yes}{links}</div>"#) }
}
/// Lão làm giúp việc của trang: mở trang, nhạc, đổi quyển. Chỉ làm khi vừa được sai, không làm lại khi mở tin cũ.
fn carry_out(text: &str) {
    for w in command::split(text).2 {
        match w {
            Web::Open(p) => after(700, move || { let _ = win().location().set_hash(&p); }),
            Web::Music(k) => crate::sound::told_to(&k),
            Web::Volume(v) => { state::set_volume(v); after(700, || if route::current() == Route::Roadmap { route::redraw() } else { let _ = win().location().set_hash("#/lo-trinh"); }); }
        }
    }
}
/// Mở khung chat với câu soạn sẵn, để sửa rồi gửi.
pub fn ask_him(text: &str) { if !live() { toggle(); } suggest(text); }
/// Đề gắn trong tin của lão hiện thành thẻ bấm vào là làm.
fn sheet(text: &str) -> String {
    let Some(e) = exam::split(text).1 else { return String::new() };
    format!(r##"<a class="the-de" href="#/de/{}"><b>{}</b><span>{}</span><i>{}{}</i></a>"##, encode(&e.encode()), e.title(), mixed(&e.about()), learn::exam_state(&e), icon("next"))
}
/// Câu xin soạn sẵn: điền vào ô nhắn để sửa số câu, số bài rồi gửi.
pub fn suggest(text: &str) {
    if let Some(e) = q("#ask-sifu") { let _ = js_sys::Reflect::set(&e, &"value".into(), &text.into()); }
    focus("#ask-sifu");
}
/// Nút chụp hoặc chọn ảnh gửi lão; trên điện thoại sẽ hỏi chụp mới hay lấy trong máy.
fn photo_input(style: &str, inner: &str) -> String { format!(r#"<label class="{style} gui-anh">{inner}<input type="file" accept="image/*" class="an anh-vo" aria-label="Gửi ảnh bài viết cho lão"></label>"#) }
fn hints() -> String {
    let place = state::here_name();
    [("Trắc nghiệm", format!("Tạo 100 câu trắc nghiệm {place}")), ("Nghe đoán từ", format!("Tạo 30 câu nghe tiếng đoán từ {place}")), ("Đúng sai", format!("Tạo 50 câu đúng sai {place}")), ("Flashcard", format!("Tạo flashcard {place}")), ("Ngữ pháp", format!("Tạo 30 câu trắc nghiệm ngữ pháp {place}")), ("Từ hay sai", "Tạo 20 câu đủ dạng từ tôi hay sai".into()), ("Theo chủ đề", "Tạo 30 câu trắc nghiệm về đồ ăn".into()), ("Viết ra giấy", "Cho bài viết ra giấy từ trí nhớ".into()), ("Đổi lịch", "Đổi lịch thành 2 ngày một bài, nhắc 9 giờ tối".into()), ("Dời hạn", "Dời hạn bài tới tối mai".into())].iter().map(|(n, t)| format!(r#"<button data-act="goi" data-arg="{t}">{n}</button>"#)).collect()
}
fn stamp(t: f64) -> String { let d = js_sys::Date::new(&t.into()); format!("{:02}:{:02}, {}/{}", d.get_hours(), d.get_minutes(), d.get_date(), d.get_month() + 1) }

fn thread(r: &Room) -> String {
    let last = r.msgs.len();
    let mut out: String = r.msgs.iter().enumerate().map(|(i, m)| format!(r#"<li class="{}"><p>{}</p>{}<small>{}</small></li>"#, if m.mine { "me" } else { "sifu" }, bubble(&m.text), if m.mine { String::new() } else { sheet(&m.text) + &doings(&m.text, i + 1 == last && !thinking()) }, stamp(m.t))).collect();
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
/// Đang ở phòng chat toàn trang.
fn full() -> bool { q("#phong").is_some() }
fn live() -> bool { OPEN.get() || full() }
/// Màn đủ rộng thì phần cài đặt nằm sẵn bên cạnh trò chuyện.
fn wide() -> bool { win().match_media("(min-width:1000px)").ok().flatten().is_some_and(|m| m.matches()) }
pub fn is_open() -> bool { live() }
/// Ruột của khung chat, dùng chung cho khung nhỏ và phòng toàn trang; mỗi lúc chỉ có một nơi giữ nó.
fn inside(ends: &str) -> String {
    format!(r##"<header><span class="mat">{}</span><div><b>Lão Gà Khô</b><small id="khung-tinh"></small></div><button class="btn khung-lua" id="khung-lua" data-act="lao-tune"></button><button class="btn icon" id="khung-cai" data-act="lao-tune" aria-pressed="false" aria-label="Cài đặt của lão">{}</button>{ends}</header>
            <div id="khung-bai"></div><ol class="thread" id="thread" tabindex="0" aria-live="polite"></ol>
            <div class="goi" aria-label="Câu xin soạn sẵn">{}</div><div class="compose"><textarea id="ask-sifu" rows="1" maxlength="1500" placeholder="Nhắn cho lão" aria-label="Nhắn cho Lão Gà Khô"></textarea>{}<button class="btn icon mic" data-act="dictate" data-arg="vi" aria-pressed="false" aria-label="Nói tiếng Việt">{}<i>Việt</i></button><button class="btn icon mic" data-act="dictate" data-arg="zh" aria-pressed="false" aria-label="Nói tiếng Trung">{}<i lang="zh-CN">中</i></button><button class="btn main icon" data-act="tell" aria-label="Gửi">{}</button></div>
            <div id="khung-dat"></div>"##, sage::portrait(), icon("gear"), hints(), photo_input("btn icon mic", &format!("{}<i>Ảnh</i>", icon("camera"))), icon("mic"), icon("mic"), icon("send"))
}
pub fn toggle() {
    if full() { return focus("#ask-sifu"); }
    if !here() && !OPEN.get() { return; }
    let on = !OPEN.get();
    OPEN.set(on);
    if on {
        TUNING.set(false);
        html("#khung", &inside(&format!(r##"<a class="btn icon" href="#/lao-ga-kho" aria-label="Mở khung chat toàn trang">{}</a><button class="btn icon" data-act="lao" aria-label="Thu khung chat">{}</button>"##, icon("grow"), icon("minus"))));
        class("#khung", "dat", false);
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
    show_streak();
    text("#khung-tinh", if TUNING.get() { "cài đặt" } else if thinking() { "đang bấm đốt ngón tay" } else if overdue() { "đang giận" } else if r.ai { "đang trông bạn" } else { "chỉ nhắc bài, chưa trò chuyện được" });
    let task = r.task.as_ref().map(|t| format!(r#"<div class="nhac"><div><b>{} từ, {}</b>{}{}</div><button class="btn main" data-act="do-task" data-arg="{}">{}</button></div>"#, words(&t.words).len(), hoc_core::teacher::style_name(&t.kind), when(t), if full() && t.kind != "nho" { format!(r#"<p class="nhac-chu">{}</p>"#, words(&t.words).iter().map(|w| view::toned(w)).collect::<Vec<_>>().join(" ")) } else { String::new() }, t.id, if hoc_core::teacher::is_written(&t.kind) { "Xem đề" } else { "Làm bài" })).unwrap_or_default();
    let zalo = if r.zalo { String::new() } else { format!(r#"<p class="noi">{}</p>"#, link_zalo(&r)) };
    html("#khung-bai", &(task + &zalo));
    // Đang kéo lên đọc tin cũ thì đừng giật về cuối.
    let old = q("#thread").filter(|t| !thinking() && t.scroll_height() - t.scroll_top() - t.client_height() > 90).map(|t| t.scroll_top());
    html("#thread", &thread(&r));
    if let Some(t) = q("#thread") { t.set_scroll_top(old.unwrap_or(t.scroll_height())); }
}

// ---------- Cài đặt và streak ----------
const FLAME: &str = r#"<svg class="lua" viewBox="0 0 24 28" aria-hidden="true"><path class="lua-ngoai" d="M12.500 1c.8 4-1.700 6.200-3.700 8.600C6.300 7.900 6.600 5.800 6.600 5.800 3.700 8.300 1.500 12 1.500 16.300 1.500 22.600 6.200 27 12 27s10.500-4.400 10.500-10.400C22.500 9.700 16.500 7.500 12.500 1z"/><path class="lua-trong" d="M12.300 12.500c.3 2.400-1.300 3.300-2.500 4.800-.9 1.100-1.500 2.200-1.500 3.700 0 2.300 1.700 4 3.900 4s4-1.700 4-4.100c0-3.700-3-4.900-3.900-8.400z"/></svg>"#;
/// Ngọn lửa kèm số ngày: cháy khi hôm nay đã học, xám khi chưa.
fn flame() -> String {
    let (_, fire, _) = state::streak();
    let (n, kind, say) = match fire { Fire::Lit(n) => (n, "chay", "hôm nay đã học"), Fire::Fading(n) => (n, "tan", "hôm nay chưa học"), Fire::Out => (0, "tat", "chưa có chuỗi") };
    format!(r#"<span class="chuoi {kind}">{FLAME}<b>{n}</b></span><span class="an">Chuỗi {n} ngày học, {say}</span>"#)
}
/// Vẽ lại ngọn lửa ở đầu trang và trong khung chat.
pub fn show_streak() {
    let on = state::settings().streak;
    let inner = if on { flame() } else { String::new() };
    each("#lua-dau,#khung-lua", |_, el| { el.set_inner_html(&inner); let _ = el.class_list().toggle_with_force("hidden", !on); });
}
/// Việc đầu tiên trong ngày vừa xong: lửa cháy lên.
pub fn kindled(n: u32) {
    show_streak();
    each("#lua-dau,#khung-lua", |_, el| { let _ = el.class_list().add_1("bung"); });
    after(1400, || each("#lua-dau,#khung-lua", |_, el| { let _ = el.class_list().remove_1("bung"); }));
    if n < 2 { return; }
    let word = match n { 7 => "Một tuần liền! Lão phải nhìn bạn bằng con mắt khác.".into(), 30 => "30 ngày! Trúc cơ thành công rồi đấy.".into(), 100 => "100 ngày! Lão xin gọi bạn một tiếng đạo hữu.".into(), _ => format!("Lửa {n} ngày rồi, giữ cho chắc.") };
    if here() { sage::play("glad", 2000); }
    if here() && !live() { sage::say(&word, 9000); } else { toast(&word); }
}
fn week() -> String {
    let (s, _, today) = state::streak();
    // Bảy ngày của tuần này, thứ Hai đứng đầu; ngày 0 của lịch máy tính là thứ Năm.
    let monday = today - (today + 3).rem_euclid(7);
    ["T2", "T3", "T4", "T5", "T6", "T7", "CN"].iter().enumerate().map(|(i, d)| { let ago = today - (monday + i as i64); let on = ago >= 0 && s.on(today, ago); format!(r#"<li class="{}{}"><span>{}</span>{d}</li>"#, if on { "co" } else if ago < 0 { "sau" } else { "" }, if ago == 0 { " nay" } else { "" }, if on { FLAME } else { "" }) }).collect()
}
/// Một hàng chọn mức: tên, các mức, và lời giải thích của mức đang chọn.
fn level(name: &str, key: &str, now: u8, items: &[(&str, &str)]) -> String {
    let opts: String = items.iter().enumerate().map(|(i, x)| format!(r#"<button data-act="lao-set" data-arg="{key}{i}" aria-pressed="{}">{}</button>"#, i as u8 == now, x.0)).collect();
    format!(r#"<div class="muc"><h3>{name}</h3><div class="muc-chon" role="group" aria-label="{name}">{opts}</div><p>{}</p></div>"#, items[now as usize].1)
}
fn tuning() -> String {
    let s = state::settings();
    let (k, fire, _) = state::streak();
    let head = if !s.streak { String::new() } else {
        let (big, say) = match fire { Fire::Lit(n) => (n, "Hôm nay đã giữ lửa."), Fire::Fading(n) => (n, "Hôm nay chưa học. Học một việc trước nửa đêm là giữ được."), Fire::Out => (0, "Học một việc hôm nay để thắp lửa.") };
        format!(r#"<div class="the-lua {}"><div class="the-so">{FLAME}<b>{big}</b><span>ngày liền</span></div><p>{say}</p><ol class="tuan">{}</ol><p class="hint">Dài nhất: {} ngày. Ôn từ, học bước mới hay nộp bài đều được tính.</p></div>"#, match fire { Fire::Lit(_) => "chay", Fire::Fading(_) => "tan", Fire::Out => "tat" }, week(), k.best)
    };
    let zalo = if full() && ROOM.with_borrow(|r| r.as_ref().is_some_and(|r| r.zalo)) { r#"<p class="hint">Đã nối Zalo. Lão nhắn cho bạn cả khi không mở web; gửi ảnh vở hoặc tin thoại qua đó thì lão xem và sửa cho.</p>"# } else { "" };
    format!(r#"{head}<button class="gat" data-act="lao-set" data-arg="s" role="switch" aria-checked="{}"><span>Streak: đếm ngày học liền nhau</span><i></i></button>{}{}{}{zalo}"#, s.streak,
        level("Lão giao bài", "t", s.task, &[("Không", "Lão không tự giao bài. Bạn xin thì vẫn có."), ("Ít", "Khoảng 2 tới 3 ngày một bài."), ("Vừa", "Khoảng mỗi ngày một bài, giờ giấc ngẫu nhiên."), ("Nhiều", "Có ngày 2 tới 3 bài, nộp xong là có thể có bài mới.")]),
        level("Độ dài mỗi bài", "z", s.size, &[("Ngắn", "4 tới 5 từ, vài phút là xong."), ("Vừa", "5 tới 8 từ."), ("Dài", "9 tới 12 từ.")]),
        level("Lão nhắn tin", "k", s.talk, &[("Im lặng", "Chỉ trả lời khi bạn nhắn. Không nhắc, không mắng khi trễ bài."), ("Ít", "Nhắc lúc tới giờ học, và mắng một lần khi trễ bài."), ("Vừa", "Nhắc buổi sáng và giờ học, thêm buổi trưa nếu trễ hạn. Trễ bài thì mắng dần dần."), ("Nhiều", "Như mức vừa, thêm vài lần ghé hỏi han trong ngày.")]))
}
/// Mở hoặc đóng trang cài đặt trong khung chat.
pub fn tune() {
    if !here() { let (_, fire, _) = state::streak(); return toast(&match fire { Fire::Lit(n) => format!("Chuỗi {n} ngày, hôm nay đã giữ lửa."), Fire::Fading(n) => format!("Chuỗi {n} ngày, hôm nay chưa học."), Fire::Out => "Học một việc hôm nay để thắp lửa.".into() }); }
    if full() && wide() { return focus("#khung-dat button"); }
    if !live() { toggle(); if !live() { return; } TUNING.set(false); }
    let on = !TUNING.get();
    TUNING.set(on);
    if on { html("#khung-dat", &tuning()); }
    class(if full() { "#phong" } else { "#khung" }, "dat", on);
    if let Some(b) = q("#khung-cai") { let _ = b.set_attribute("aria-pressed", if on { "true" } else { "false" }); }
    if !on { paint(); }
}
/// Đổi một cài đặt; `arg` là chữ cái của mục rồi tới mức.
pub fn set(arg: &str) {
    let mut s: Settings = state::settings();
    let v = arg.get(1..).and_then(|v| v.parse::<u8>().ok()).unwrap_or(0);
    match arg.chars().next() { Some('t') => s.task = v.min(3), Some('z') => s.size = v.min(2), Some('k') => s.talk = v.min(3), Some('s') => s.streak = !s.streak, _ => return }
    state::set_settings(s);
    show_streak();
    let top = q("#khung-dat").map_or(0, |e| e.scroll_top());
    html("#khung-dat", &tuning());
    if let Some(e) = q("#khung-dat") { e.set_scroll_top(top); }
    focus(&format!(r#"#khung-dat [data-arg="{arg}"]"#));
}

// ---------- Phòng chat toàn trang ----------
pub fn page() -> String {
    if !here() {
        return view::banner(15, &format!("<h1>Lão Gà Khô</h1><p class=\"lead\">{}</p>", if state::user().is_none() { "Đăng nhập để Lão Gà Khô biết bạn học tới đâu." } else if base().is_empty() { "Lão Gà Khô chưa tới lớp. Chủ trang cần bật máy chủ của Lão Gà Khô trước." } else { "Đang gọi Lão Gà Khô." }));
    }
    format!(r#"<section class="phong" id="phong" aria-label="Trò chuyện với Lão Gà Khô"><h1 class="an">Lão Gà Khô</h1>{}</section>"#, inside(""))
}
pub fn mounted() {
    show_streak();
    if let Some(id) = START.take() { return do_task(&id.to_string()); }
    if !here() { return push(); }
    // Khung nhỏ nhường chỗ, để không có hai ô nhắn cùng tên.
    OPEN.set(false);
    TUNING.set(false);
    class("#khung", "open", false);
    html("#khung", "");
    sage::hush();
    sage::look();
    show_streak();
    html("#khung-dat", &tuning());
    seen();
    paint();
    badge();
    push();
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
    ask(said, answered);
}
fn answered(r: Option<String>) {
    SAYING.take();
    sage::look();
    if live() { paint(); }
    match r { Some(t) => carry_out(&t), None => toast("Chưa gửi được cho lão. Kiểm tra mạng rồi thử lại.") }
}
/// Trả lời lão bằng một nút, như “Đồng ý”.
pub fn quick_say(text: &str) {
    if thinking() || !live() { return; }
    SAYING.replace(Some(text.into()));
    paint();
    ask(text.into(), answered);
}
/// Thu nhỏ ảnh ngay trên máy rồi gửi lão xem. Ảnh không được lưu lại ở đâu cả.
pub fn photo(file: web_sys::File) {
    if thinking() { return toast("Đợi lão xem xong ảnh trước đã."); }
    if !file.type_().starts_with("image/") { return toast("Đây không phải file ảnh."); }
    let on_sheet = q("#giay").is_some();
    SAYING.replace(Some("(gửi ảnh bài viết)".into()));
    if on_sheet { html("#giay-kq", r#"<p class="hint">Lão đang soi từng chữ, chờ vài giây</p>"#); } else if live() { paint(); }
    spawn_local(async move {
        let shrink = js_sys::Function::new_with_args("f", "return (async()=>{const b=await createImageBitmap(f,{imageOrientation:'from-image'}),k=Math.min(1,1600/Math.max(b.width,b.height)),c=document.createElement('canvas');c.width=Math.round(b.width*k);c.height=Math.round(b.height*k);const x=c.getContext('2d');x.fillStyle='#fff';x.fillRect(0,0,c.width,c.height);x.drawImage(b,0,0,c.width,c.height);return c.toDataURL('image/jpeg',.86).split(',')[1]})()");
        let data = match shrink.call1(&wasm_bindgen::JsValue::NULL, &file) { Ok(p) => wasm_bindgen_futures::JsFuture::from(js_sys::Promise::from(p)).await.ok().and_then(|x| x.as_string()), Err(_) => None };
        let Some(data) = data else { SAYING.take(); if on_sheet { html("#giay-kq", ""); } else if live() { paint(); } return toast("Trình duyệt không đọc được ảnh này. Thử ảnh JPG hoặc PNG.") };
        let r = cloud::teacher(&base(), "anh", &format!(r#"{{"image":"{data}","progress":{}}}"#, cloud::quote(&state::progress(|p| p.encode())))).await;
        SAYING.take();
        let Ok(v) = r else { if on_sheet { html("#giay-kq", r#"<p class="hint">Chưa gửi được ảnh. Kiểm tra mạng rồi thử lại.</p>"#); } else if live() { paint(); } return toast("Chưa gửi được ảnh cho lão.") };
        let room = read(&v);
        let (said, left) = (room.msgs.iter().rev().find(|m| !m.mine).map(|m| m.text.clone()).unwrap_or_default(), room.task.is_some());
        keep(room);
        if q("#giay").is_some() {
            seen();
            badge();
            sage::hush();
            html("#giay-kq", &format!(r##"{}<div class="row"><a class="btn main" href="#/lao-ga-kho" data-act="leave">Về chỗ lão</a></div>"##, answer_html(&said)));
            // Chấm xong thì mở đáp án của những chữ phải nhớ.
            if !left { class("#giay", "xong", true); crate::sound::fx("xong"); }
        } else if live() { paint(); }
    });
}
/// Đề viết tay: danh sách từ để chép, hoặc chỉ có nghĩa để viết từ trí nhớ.
fn paper(t: &Todo) -> String {
    let blind = t.kind == "nho";
    let rows: String = words(&t.words).iter().map(|w| {
        let say = format!(r#"<button class="btn icon" data-act="say" data-arg="A{}" aria-label="Nghe">{}</button>"#, w.zh, icon("sound"));
        if blind { format!(r#"<li><div><b>{}</b><span>{}</span></div>{say}<details><summary class="btn">Hé xem chữ</summary><span class="giay-chu">{}</span></details></li>"#, w.vi, w.py, view::toned(w)) }
        else { format!(r#"<li><span class="giay-chu">{}</span><div><b>{} lần</b><span>{}, {}</span></div>{say}</li>"#, view::toned(w), hoc_core::teacher::copies(w), w.py, w.vi) }
    }).collect();
    format!(r##"<div class="wrap page giay" id="giay"><h1>{}</h1>{}<p class="lead">{}</p><ol class="giay-ds">{rows}</ol><div class="row">{}<a class="btn" href="#/lao-ga-kho" data-act="leave">Về chỗ lão</a></div><div id="giay-kq" role="status"></div><p class="hint">Ảnh được gửi cho AI Gemini của Google để chấm, trang này không lưu ảnh. Gửi qua Zalo cho lão cũng được.</p></div>"##,
        if blind { "Viết từ trí nhớ" } else { "Chép chữ ra giấy" }, when(t), if blind { "Nhìn nghĩa, viết chữ Hán ra giấy. Bí quá mới hé xem, xem rồi thì che lại mà viết." } else { "Vừa viết vừa đọc to. Viết thưa ra một chút để lão nhìn rõ từng chữ." }, photo_input("btn main", &format!("{}Chụp bài gửi lão", icon("camera"))))
}
/// Hỏi Lão Gà Khô từ bất kỳ đâu; `then` nhận câu trả lời.
pub fn ask(said: String, then: impl FnOnce(Option<String>) + 'static) {
    spawn_local(async move {
        let r = cloud::teacher(&base(), "chat", &format!(r#"{{"text":{},"progress":{}}}"#, cloud::quote(&said), cloud::quote(&state::progress(|p| p.encode())))).await;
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
    if hoc_core::teacher::is_written(&t.kind) { if let Some(b) = doc().body() { let _ = b.set_attribute("data-mode", "page"); } html("#app", &paper(&t)); sage::settle(); win().scroll_to_with_x_and_y(0.0, 0.0); return; }
    if !list.is_empty() { learn::start_task(arg, &list, &t.kind); sage::settle(); }
}
/// Nộp bài: ghi vào tiến trình, lần đồng bộ sau Lão Gà Khô sẽ thấy và nhận xét.
pub fn hand_in(id: &str, good: usize, size: usize, missed: &[String]) {
    state::set_note(&format!("@g{id}"), &format!("{good}/{size}|{}", missed.join(" ")));
    ROOM.with_borrow_mut(|r| if let Some(r) = r { r.task = None; });
    sage::look();
    sage::play(if good * 5 >= size * 3 { "glad" } else { "nod" }, 2400);
}
