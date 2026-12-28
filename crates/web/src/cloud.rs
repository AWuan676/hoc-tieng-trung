//! Đăng nhập Google và đồng bộ tiến trình, gọi thẳng REST của Firebase (không tải SDK).
use crate::{config::*, dom::*, state, teacher};
use hoc_core::progress::Progress;
use js_sys::{JSON, Object, Reflect, Uint8Array};
use std::cell::{Cell, RefCell};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{RequestInit, Response};

const SESSION: &str = "hoc:session";
const FLOW: &str = "hoc:flow";

#[derive(Clone, Default)]
pub struct User {
    pub uid: String,
    pub email: String,
    pub name: String,
    refresh: String,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Sync {
    Idle,
    Saving,
    Saved,
    Offline,
    Expired,
}

thread_local! {
    static TOKEN: RefCell<(String, f64)> = const { RefCell::new((String::new(), 0.0)) };
    static BUSY: Cell<bool> = const { Cell::new(false) };
    static AGAIN: Cell<bool> = const { Cell::new(false) };
    static LAST: Cell<f64> = const { Cell::new(0.0) };
}

pub fn enabled() -> bool {
    !API_KEY.is_empty() && !CLIENT_ID.is_empty()
}

pub fn restore() -> Option<User> {
    let saved = load(SESSION)?;
    let mut l = saved.lines().map(str::to_string);
    let u = User { uid: l.next()?, email: l.next()?, name: l.next()?, refresh: l.next()? };
    (!u.uid.is_empty() && !u.refresh.is_empty()).then_some(u)
}

struct Fail(u16, String);

async fn request(method: &str, url: &str, kind: &str, body: Option<&str>, bearer: Option<&str>) -> Result<JsValue, Fail> {
    let lost = |_| Fail(0, "mất kết nối".into());
    let headers = Object::new();
    let set = |k: &str, v: &str| { let _ = Reflect::set(&headers, &k.into(), &v.into()); };
    if body.is_some() { set("Content-Type", kind); }
    if let Some(t) = bearer { set("Authorization", &format!("Bearer {t}")); }
    let init = RequestInit::new();
    init.set_method(method);
    init.set_headers(&headers);
    if let Some(b) = body { init.set_body(&b.into()); }
    let res: Response = JsFuture::from(win().fetch_with_str_and_init(url, &init)).await.map_err(lost)?.unchecked_into();
    let data = JsFuture::from(res.json().map_err(lost)?).await.unwrap_or(JsValue::NULL);
    if res.ok() { Ok(data) } else { Err(Fail(res.status(), get_str(&data, "error/message").unwrap_or_default())) }
}

pub fn quote(s: &str) -> String {
    JSON::stringify(&s.into()).map(String::from).unwrap_or_else(|_| "\"\"".into())
}
fn home_url() -> String {
    let l = win().location();
    format!("{}{}", l.origin().unwrap_or_default(), l.pathname().unwrap_or_default().trim_end_matches("index.html"))
}
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn random() -> Option<String> {
    let bytes = Uint8Array::new_with_length(16);
    let crypto = get(&win(), "crypto")?;
    method(&crypto, "getRandomValues")?.call1(&crypto, &bytes).ok()?;
    Some(hex(&bytes.to_vec()))
}
async fn sha256(s: &str) -> Option<String> {
    let subtle = get(&win(), "crypto/subtle")?;
    let promise = method(&subtle, "digest")?.call2(&subtle, &"SHA-256".into(), &Uint8Array::from(s.as_bytes())).ok()?;
    let buf = JsFuture::from(promise.unchecked_into::<js_sys::Promise>()).await.ok()?;
    Some(hex(&Uint8Array::new(&buf).to_vec()))
}

/// Chuyển sang trang đăng nhập của Google; Google đưa về lại đây kèm id_token trên `#`.
pub fn login() {
    if !enabled() {
        return toast("Đăng nhập Google chưa được bật. Tiến trình vẫn lưu trên trình duyệt này.");
    }
    spawn_local(async {
        let (Some(state), Some(nonce)) = (random(), random()) else { return };
        let Some(hashed) = sha256(&nonce).await else { return toast("Trình duyệt này không hỗ trợ đăng nhập an toàn.") };
        let back = win().location().hash().unwrap_or_default();
        if !save(FLOW, &format!("{state}\n{nonce}\n{back}")) {
            return toast("Trình duyệt đang chặn lưu dữ liệu nên chưa đăng nhập được.");
        }
        let url = format!(
            "https://accounts.google.com/o/oauth2/v2/auth?client_id={}&redirect_uri={}&response_type=id_token&scope={}&state={state}&nonce={hashed}&prompt=select_account",
            encode(CLIENT_ID), encode(&home_url()), encode("openid email profile"));
        let _ = win().location().assign(&url);
    });
}

/// Nếu vừa quay về từ Google thì hoàn tất đăng nhập. Trả `true` khi địa chỉ trang là của bước này.
pub fn finish_login() -> bool {
    let hash = win().location().hash().unwrap_or_default();
    let param = |name: &str| hash.trim_start_matches('#').split('&').find_map(|p| p.strip_prefix(name)?.strip_prefix('=')).map(str::to_string);
    let (token, error) = (param("id_token"), param("error"));
    if token.is_none() && error.is_none() { return false; }
    let flow = load(FLOW).unwrap_or_default();
    forget(FLOW);
    let mut f = flow.split('\n').map(str::to_string);
    let (state, nonce, back) = (f.next().unwrap_or_default(), f.next().unwrap_or_default(), f.next().unwrap_or_default());
    let back = if back.starts_with("#/") { back } else { "#/".into() };
    if let Ok(h) = win().history() { let _ = h.replace_state_with_url(&JsValue::NULL, "", Some(&back)); }
    let Some(token) = token.filter(|_| !state.is_empty() && param("state").as_deref() == Some(&state)) else {
        if error.as_deref() != Some("access_denied") { toast("Đăng nhập chưa thành công. Hãy thử lại."); }
        return true;
    };
    spawn_local(async move {
        let body = format!(
            r#"{{"postBody":{},"requestUri":{},"returnSecureToken":true,"returnIdpCredential":false}}"#,
            quote(&format!("id_token={token}&providerId=google.com&nonce={nonce}")), quote(&home_url()));
        let url = format!("https://identitytoolkit.googleapis.com/v1/accounts:signInWithIdp?key={API_KEY}");
        match request("POST", &url, "application/json", Some(&body), None).await {
            Ok(d) => {
                let s = |k: &str| get_str(&d, k).unwrap_or_default().replace(['\n', '\r'], " ");
                let u = User { uid: s("localId"), email: s("email"), name: s("displayName"), refresh: s("refreshToken") };
                if u.uid.is_empty() || u.refresh.is_empty() { return toast("Đăng nhập chưa thành công. Hãy thử lại."); }
                TOKEN.with(|t| *t.borrow_mut() = (s("idToken"), now() + 3_000_000.0));
                save(SESSION, &[&*u.uid, &u.email, &u.name, &u.refresh].join("\n"));
                state::signed_in(u);
            }
            Err(Fail(0, _)) => toast("Mất kết nối khi đăng nhập. Kiểm tra mạng rồi thử lại."),
            Err(Fail(code, m)) => { web_sys_warn(&format!("signInWithIdp {code} {m}")); toast("Đăng nhập chưa thành công. Hãy thử lại."); }
        }
    });
    true
}

fn web_sys_warn(m: &str) {
    if let Some(c) = get(&win(), "console") { if let Some(f) = method(&c, "warn") { let _ = f.call1(&c, &m.into()); } }
}

pub fn logout() {
    forget(SESSION);
    TOKEN.with(|t| *t.borrow_mut() = Default::default());
    crate::pack::leave_library();
    state::signed_out();
}

async fn bearer(user: &User) -> Result<String, Fail> {
    let cached = TOKEN.with(|t| t.borrow().clone());
    if !cached.0.is_empty() && cached.1 > now() { return Ok(cached.0); }
    let d = request("POST", &format!("https://securetoken.googleapis.com/v1/token?key={API_KEY}"), "application/x-www-form-urlencoded",
        Some(&format!("grant_type=refresh_token&refresh_token={}", encode(&user.refresh))), None).await
        .map_err(|e| if e.0 == 400 { Fail(401, e.1) } else { e })?;
    let token = get_str(&d, "id_token").unwrap_or_default();
    TOKEN.with(|t| *t.borrow_mut() = (token.clone(), now() + 3_000_000.0));
    Ok(token)
}

fn documents() -> String {
    format!("projects/{PROJECT}/databases/(default)/documents")
}

/// Đọc một tài liệu trong kho sách riêng. `Err(403)`: tài khoản không thuộc nhóm; `Err(404)`: chưa có.
pub async fn library_get(id: &str) -> Result<JsValue, u16> {
    let user = state::user().ok_or(401u16)?;
    let token = bearer(&user).await.map_err(|e| e.0)?;
    request("GET", &format!("https://firestore.googleapis.com/v1/{}/library/{id}", documents()), "", None, Some(&token)).await.map_err(|e| e.0)
}
/// Danh sách người được mở kho. Chỉ chủ kho đọc và ghi được; người khác nhận 403.
pub async fn members() -> Result<(String, Vec<String>), u16> {
    let user = state::user().ok_or(401u16)?;
    let token = bearer(&user).await.map_err(|e| e.0)?;
    let d = request("GET", &format!("https://firestore.googleapis.com/v1/{}/config/members", documents()), "", None, Some(&token)).await.map_err(|e| e.0)?;
    let list = get(&d, "fields/emails/arrayValue/values").map(|v| v.unchecked_into::<js_sys::Array>().iter().filter_map(|e| get_str(&e, "stringValue")).collect()).unwrap_or_default();
    Ok((get_str(&d, "fields/owner/stringValue").unwrap_or_default(), list))
}
pub async fn set_members(emails: &[String]) -> Result<(), u16> {
    let user = state::user().ok_or(401u16)?;
    let token = bearer(&user).await.map_err(|e| e.0)?;
    let values: Vec<String> = emails.iter().map(|e| format!(r#"{{"stringValue":{}}}"#, quote(e))).collect();
    let body = format!(r#"{{"writes":[{{"update":{{"name":{},"fields":{{"emails":{{"arrayValue":{{"values":[{}]}}}}}}}},"updateMask":{{"fieldPaths":["emails"]}}}}]}}"#, quote(&format!("{}/config/members", documents())), values.join(","));
    request("POST", &format!("https://firestore.googleapis.com/v1/{}:commit", documents()), "application/json", Some(&body), Some(&token)).await.map(|_| ()).map_err(|e| { web_sys_warn(&format!("thành viên {} {}", e.0, e.1)); e.0 })
}

/// Gọi máy chủ của Lão Gà Khô bằng phiên đăng nhập hiện tại.
pub async fn teacher(base: &str, path: &str, body: &str) -> Result<JsValue, u16> {
    let user = state::user().ok_or(401u16)?;
    let token = bearer(&user).await.map_err(|e| e.0)?;
    request("POST", &format!("{base}/{path}"), "application/json", Some(body), Some(&token)).await.map_err(|e| { web_sys_warn(&format!("Lão Gà Khô {} {}", e.0, e.1)); e.0 })
}
/// Ghi nhiều tài liệu vào kho; mỗi mục là (tên, các trường dạng JSON của Firestore).
pub async fn library_put(items: &[(String, String)]) -> Result<(), u16> {
    let user = state::user().ok_or(401u16)?;
    let token = bearer(&user).await.map_err(|e| e.0)?;
    let writes: Vec<String> = items.iter().map(|(id, fields)| format!(r#"{{"update":{{"name":{},"fields":{fields}}}}}"#, quote(&format!("{}/library/{id}", documents())))).collect();
    let body = format!(r#"{{"writes":[{}]}}"#, writes.join(","));
    request("POST", &format!("https://firestore.googleapis.com/v1/{}:commit", documents()), "application/json", Some(&body), Some(&token)).await.map(|_| ()).map_err(|e| { web_sys_warn(&format!("kho sách {} {}", e.0, e.1)); e.0 })
}

/// Lấy tiến trình trên mây, gộp với máy này, rồi gửi lên những gì mây còn thiếu.
async fn exchange(user: &User) -> Result<(), Fail> {
    let token = bearer(user).await?;
    let url = format!("https://firestore.googleapis.com/v1/{}/progress/{}", documents(), user.uid);
    let remote = match request("GET", &url, "", None, Some(&token)).await {
        Ok(d) => {
            let mut p = Progress::default();
            if let Some(map) = get(&d, "fields/words/mapValue/fields") {
                for e in Object::entries(map.unchecked_ref()).iter() {
                    if let (Some(k), Some(v)) = (get_str(&e, "0"), get_str(&e, "1/stringValue")) { p.insert(&k, &v); }
                }
            }
            p
        }
        Err(Fail(404, _)) => Progress::default(),
        Err(e) => return Err(e),
    };
    let missing = state::absorb(&user.uid, &remote);
    if missing.is_empty() { return Ok(()); }
    let fields: Vec<String> = missing.entries().map(|(k, v)| format!("{}:{{\"stringValue\":{}}}", quote(k), quote(&v))).collect();
    let paths: Vec<String> = missing.entries().map(|(k, _)| quote(&format!("words.`{k}`"))).collect();
    let body = format!(
        r#"{{"writes":[{{"update":{{"name":{},"fields":{{"words":{{"mapValue":{{"fields":{{{}}}}}}}}}}},"updateMask":{{"fieldPaths":[{}]}}}}]}}"#,
        quote(&format!("{}/progress/{}", documents(), user.uid)), fields.join(","), paths.join(","));
    request("POST", &format!("https://firestore.googleapis.com/v1/{}:commit", documents()), "application/json", Some(&body), Some(&token)).await?;
    Ok(())
}

/// Đồng bộ ngay; nếu đang chạy thì chạy thêm một lượt sau đó.
pub fn sync() {
    let Some(user) = state::user() else { return };
    if BUSY.replace(true) { return AGAIN.set(true); }
    LAST.set(now());
    state::set_sync(Sync::Saving);
    spawn_local(async move {
        let result = exchange(&user).await;
        BUSY.set(false);
        if state::user().is_none_or(|u| u.uid != user.uid) { AGAIN.set(false); return sync(); }
        state::set_sync(match &result { Ok(()) => Sync::Saved, Err(Fail(401, _)) => Sync::Expired, Err(_) => Sync::Offline });
        if let Err(Fail(code, m)) = &result { web_sys_warn(&format!("đồng bộ {code} {m}")); }
        if result.is_ok() { teacher::push(); }
        if AGAIN.replace(false) && result.is_ok() { sync(); }
    });
}
/// Gom các thay đổi liền nhau thành một lần gửi.
pub fn sync_soon() {
    thread_local!(static WAIT: Cell<bool> = const { Cell::new(false) });
    if !WAIT.replace(true) { after(1500, || { WAIT.set(false); sync(); }); }
}
/// Quay lại trang sau một lúc thì lấy bản mới từ máy khác.
pub fn refresh() {
    if now() - LAST.get() > 30_000.0 { sync(); }
}
