//! Trang quản lý của chủ kho sách: thêm, bớt người được học cùng.
use crate::{cloud, dom::*, pack, route::{self, Route}, view::icon};
use std::cell::RefCell;
use wasm_bindgen_futures::spawn_local;

/// Kho sách là vòng riêng, không phải nơi phát hành; `firestore.rules` cũng chặn ở số này.
const LIMIT: usize = 5;

#[derive(Clone, Default)]
struct Circle { owner: String, emails: Vec<String> }
thread_local!(static C: RefCell<Option<Circle>> = const { RefCell::new(None) });

/// Chỉ chủ kho đọc được danh sách, nên đọc được nghĩa là chủ kho.
pub fn check() {
    spawn_local(async {
        let Ok((owner, emails)) = cloud::members().await else { return };
        C.with_borrow_mut(|c| *c = Some(Circle { owner, emails }));
        class("[data-nav=admin]", "hidden", false);
        if route::current() == Route::Admin { route::redraw(); }
    });
}
pub fn forget() {
    C.take();
    class("[data-nav=admin]", "hidden", true);
}

pub fn page() -> String {
    let Some(c) = C.with_borrow(|c| c.clone()) else {
        return r#"<div class="wrap page"><h1>Quản lý</h1><p class="lead">Trang này chỉ dành cho tài khoản chính chủ. Hãy đăng nhập đúng tài khoản.</p></div>"#.into();
    };
    let rows: String = c.emails.iter().map(|e| {
        let e2 = escape(e);
        if *e == c.owner { format!(r#"<li><b>{e2}</b><span>Chính chủ</span></li>"#) } else { format!(r#"<li><b>{e2}</b><span>Được học cùng</span><button class="btn" data-act="kick" data-arg="{e2}">Bớt</button></li>"#) }
    }).collect();
    let full = c.emails.len() >= LIMIT;
    let missing: Vec<String> = (1..=3).filter(|n| !pack::in_library(*n)).map(|n| n.to_string()).collect();
    let stock = if missing.is_empty() { "<p>Kho đang có đủ ba quyển, người trong danh sách đăng nhập là thấy.</p>".to_string() }
        else { format!(r#"<p>Kho còn thiếu HSK {}.</p>{}"#, missing.join(", "), if (1..=3).any(|v| pack::is_local(v) && !pack::in_library(v)) { r#"<button class="btn gold" data-act="upload">Đưa sách vào kho</button>"#.to_string() } else { r#"<label class="btn main">Chọn file .hskbook<input type="file" class="pick-pack" accept=".hskbook" multiple></label>"#.to_string() }) };
    format!(r#"<div class="wrap page"><h1>Quản lý</h1><p class="lead">Người có tên ở đây đăng nhập Google là học được, có sách sẵn. Tiến trình và deadline của mỗi người riêng nhau.</p>
      <ul class="mybooks">{rows}</ul>
      <label class="hour" for="invite">Thêm người học</label><div class="row invite"><input id="invite" type="email" autocomplete="off" placeholder="ten@gmail.com" {0}><button class="btn main" data-act="invite" {0}>Thêm{1}</button></div>
      <p class="hint" id="told" role="status">{2}</p><section class="stock"><h2>Kho sách</h2>{stock}<p class="hint" id="upload" role="status"></p></section></div>"#,
        if full { "disabled" } else { "" }, icon("next"), if full { format!("Đã đủ {LIMIT} người. Bớt một người để thêm người khác.") } else { format!("Tối đa {LIMIT} người, tính cả bạn.") })
}

fn save(emails: Vec<String>, done: String) {
    text("#told", "Đang lưu");
    spawn_local(async move {
        match cloud::set_members(&emails).await {
            Ok(()) => { C.with_borrow_mut(|c| if let Some(c) = c { c.emails = emails; }); route::redraw(); text("#told", &done); }
            Err(403) => text("#told", "Firebase từ chối. Chỉ tài khoản chính chủ sửa được danh sách này."),
            Err(_) => text("#told", "Chưa lưu được. Kiểm tra mạng rồi thử lại."),
        }
    });
}
pub fn invite() {
    let Some(raw) = q("#invite").and_then(|e| get_str(&e, "value")) else { return };
    let email = raw.trim().to_lowercase();
    let valid = email.split_once('@').is_some_and(|(a, b)| !a.is_empty() && b.contains('.') && !b.starts_with('.') && !b.ends_with('.')) && !email.contains(char::is_whitespace) && email.matches('@').count() == 1;
    if !valid { return text("#told", "Địa chỉ chưa đúng. Ví dụ: ten@gmail.com"); }
    let Some(mut list) = C.with_borrow(|c| c.as_ref().map(|c| c.emails.clone())) else { return };
    if list.contains(&email) { return text("#told", "Người này đã có trong danh sách."); }
    if list.len() >= LIMIT { return; }
    list.push(email.clone());
    save(list, format!("Đã thêm {email}. Gửi họ địa chỉ trang và nhắc đăng nhập đúng Gmail này."));
}
pub fn kick(email: &str) {
    let Some(c) = C.with_borrow(|c| c.clone()) else { return };
    if email == c.owner { return; }
    save(c.emails.into_iter().filter(|e| e != email).collect(), format!("Đã bớt {email}. Họ không mở được sách trong kho nữa, tiến trình của họ vẫn còn."));
}
