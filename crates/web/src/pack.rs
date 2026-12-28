//! Sách và âm thanh của người dùng. Hai nguồn: file `.hskbook` họ chọn (giữ trong trình duyệt),
//! hoặc kho riêng trên Firestore chỉ mở cho những tài khoản được chủ kho ghi tên.
use crate::{cloud, dom::*, route::{self, Route}, state};
use std::{cell::RefCell, collections::HashMap};
use wasm_bindgen::{JsCast, JsValue, prelude::*};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{Blob, BlobPropertyBag, File, IdbDatabase, IdbOpenDbRequest, IdbRequest, IdbTransactionMode, Url};

struct Pack { file: Blob, index: HashMap<String, (f64, f64)>, start: f64 }
/// Tên từng trang, từng bài nghe trong kho, và số mảnh của nó.
type Shelf = HashMap<String, usize>;
thread_local! {
    static PACKS: RefCell<[Option<Pack>; 3]> = const { RefCell::new([None, None, None]) };
    static SHELVES: RefCell<[Option<Shelf>; 3]> = const { RefCell::new([None, None, None]) };
    /// Tài khoản đang đăng nhập có thuộc nhóm được mở kho không.
    static MEMBER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static URLS: RefCell<Vec<String>> = const { RefCell::new(vec![]) };
}
const STORE: &str = "files";
/// Trang và bài nghe đã lấy từ kho, để lần sau khỏi tải lại.
const CACHE: &str = "cache";
/// Mỗi tài liệu Firestore chứa tối đa 1 MiB.
const PIECE: usize = 900_000;

async fn wait(req: &IdbRequest) -> Result<JsValue, JsValue> {
    let r = req.clone();
    let promise = js_sys::Promise::new(&mut |ok, no| {
        let r2 = r.clone();
        r.set_onsuccess(Some(Closure::once_into_js(move || { let _ = ok.call1(&JsValue::NULL, &r2.result().unwrap_or(JsValue::NULL)); }).unchecked_ref()));
        r.set_onerror(Some(Closure::once_into_js(move || { let _ = no.call0(&JsValue::NULL); }).unchecked_ref()));
    });
    JsFuture::from(promise).await
}
async fn database() -> Result<IdbDatabase, JsValue> {
    let req: IdbOpenDbRequest = win().indexed_db()?.ok_or("không có IndexedDB")?.open_with_u32("hoc-sach", 2)?;
    let r = req.clone();
    req.set_onupgradeneeded(Some(Closure::once_into_js(move || { if let Ok(d) = r.result() { let d: IdbDatabase = d.unchecked_into(); for s in [STORE, CACHE] { let _ = d.create_object_store(s); } } }).unchecked_ref()));
    Ok(wait(&req).await?.unchecked_into())
}

async fn open(file: Blob) -> Option<(usize, Pack)> {
    let head = JsFuture::from(file.slice_with_i32_and_i32(0, 65536).ok()?.array_buffer()).await.ok()?;
    let bytes = js_sys::Uint8Array::new(&head).to_vec();
    let mut lines = bytes.splitn(3, |b| *b == b'\n');
    if lines.next()? != b"HSKBOOK1" { return None; }
    let size: &[u8] = lines.next()?;
    let len: usize = std::str::from_utf8(size).ok()?.parse().ok()?;
    let index: HashMap<String, (f64, f64)> = std::str::from_utf8(lines.next()?.get(..len)?).ok()?.lines().filter_map(|l| {
        let mut p = l.split(' ');
        Some((p.next()?.to_string(), (p.next()?.parse().ok()?, p.next()?.parse().ok()?)))
    }).collect();
    let book = if index.contains_key("t18-1") { 3 } else if index.contains_key("t1-8") { 2 } else { 1 };
    Some((book, Pack { file, index, start: (9 + size.len() + 1 + len) as f64 }))
}

/// Nạp lại những quyển đã gắn từ lần trước.
pub fn restore(then: impl FnOnce() + 'static) {
    spawn_local(async move {
        let Ok(db) = database().await else { return };
        for n in 1..=3 {
            let Ok(store) = db.transaction_with_str(STORE).and_then(|t| t.object_store(STORE)) else { return };
            let Ok(req) = store.get(&JsValue::from(n as u32)) else { return };
            if let Ok(v) = wait(&req).await { if let Ok(blob) = v.dyn_into::<Blob>() {
                if let Some((n, p)) = open(blob).await { PACKS.with_borrow_mut(|a| a[n - 1] = Some(p)); }
            } }
        }
        if (1..=3).any(is_local) { then(); }
    });
}
pub fn attach(files: Vec<File>, then: impl FnOnce() + 'static) {
    spawn_local(async move {
        let (mut added, mut kept) = (vec![], true);
        for f in files {
            let blob: Blob = f.unchecked_into();
            if add_more(&blob).await { continue; }
            let Some((n, p)) = open(blob.clone()).await else { toast("File này không phải sách .hskbook. Hãy chọn file trong thư mục HSK web."); continue };
            PACKS.with_borrow_mut(|a| a[n - 1] = Some(p));
            added.push(n.to_string());
            let saved = async {
                let store = database().await?.transaction_with_str_and_mode(STORE, IdbTransactionMode::Readwrite)?.object_store(STORE)?;
                wait(&store.put_with_key(&blob, &JsValue::from(n as u32))?).await
            }.await;
            kept &= saved.is_ok();
        }
        if added.is_empty() { return; }
        toast(&if kept { format!("Đã gắn sách HSK {}.", added.join(", ")) } else { "Đã mở sách, nhưng trình duyệt không đủ chỗ để nhớ. Lần sau bạn cần chọn lại file.".to_string() });
        then();
    });
}
pub fn detach(n: usize) {
    PACKS.with_borrow_mut(|a| a[n - 1] = None);
    spawn_local(async move {
        let _ = async {
            let store = database().await?.transaction_with_str_and_mode(STORE, IdbTransactionMode::Readwrite)?.object_store(STORE)?;
            wait(&store.delete(&JsValue::from(n as u32))?).await
        }.await;
    });
}
/// Cất một file khác của người học, như bài nhạc, theo tên.
pub async fn keep(name: &str, file: &Blob) -> bool {
    async { let store = database().await?.transaction_with_str_and_mode(STORE, IdbTransactionMode::Readwrite)?.object_store(STORE)?; wait(&store.put_with_key(file, &name.into())?).await }.await.is_ok()
}
pub async fn kept(name: &str) -> Option<Blob> {
    async { let store = database().await?.transaction_with_str(STORE)?.object_store(STORE)?; wait(&store.get(&name.into())?).await }.await.ok()?.dyn_into().ok()
}
pub fn is_local(n: usize) -> bool { PACKS.with_borrow(|a| a[n - 1].is_some()) }
pub fn in_library(n: usize) -> bool { SHELVES.with_borrow(|a| a[n - 1].is_some()) }
pub fn is_member() -> bool { MEMBER.get() }
pub fn has(n: usize) -> bool { is_local(n) || in_library(n) }
pub fn contains(n: usize, name: &str) -> bool {
    PACKS.with_borrow(|a| a[n - 1].as_ref().is_some_and(|p| p.index.contains_key(name))) || SHELVES.with_borrow(|a| a[n - 1].as_ref().is_some_and(|s| s.contains_key(name)))
}

fn kind(name: &str) -> &'static str { if name.starts_with(['s', 'b', 'h']) { "image/webp" } else { "audio/mpeg" } }
fn local_blob(n: usize, name: &str) -> Option<Blob> {
    PACKS.with_borrow(|a| {
        let p = a[n - 1].as_ref()?;
        let (at, len) = p.index.get(name)?;
        p.file.slice_with_f64_and_f64_and_content_type(p.start + at, p.start + at + len, kind(name)).ok()
    })
}
async fn cached(key: &str) -> Option<Blob> {
    let store = database().await.ok()?.transaction_with_str(CACHE).ok()?.object_store(CACHE).ok()?;
    wait(&store.get(&key.into()).ok()?).await.ok()?.dyn_into().ok()
}
async fn library_blob(n: usize, name: &str) -> Option<Blob> {
    let key = format!("{n}-{name}");
    if let Some(b) = cached(&key).await { return Some(b); }
    let parts = SHELVES.with_borrow(|a| a[n - 1].as_ref()?.get(name).copied())?;
    let pieces = js_sys::Array::new();
    for i in 0..parts {
        let doc = cloud::library_get(&format!("{key}-{i}")).await.ok()?;
        // Trình duyệt giải mã base64 nhanh hơn nhiều so với tự làm.
        let data = format!("data:application/octet-stream;base64,{}", get_str(&doc, "fields/d/bytesValue")?);
        let res: web_sys::Response = JsFuture::from(win().fetch_with_str(&data)).await.ok()?.unchecked_into();
        pieces.push(&JsFuture::from(res.array_buffer().ok()?).await.ok()?);
    }
    let o = BlobPropertyBag::new();
    o.set_type(kind(name));
    let blob = Blob::new_with_buffer_source_sequence_and_options(&pieces, &o).ok()?;
    let _ = async {
        let store = database().await?.transaction_with_str_and_mode(CACHE, IdbTransactionMode::Readwrite)?.object_store(CACHE)?;
        wait(&store.put_with_key(&blob, &key.as_str().into())?).await
    }.await;
    Some(blob)
}

/// Bỏ thẻ ID3 (có ảnh bìa) ở đầu băng, vì trình duyệt tính nó vào độ dài nên tua sai chỗ.
async fn bare(b: Blob) -> Blob {
    let head = async { Some(js_sys::Uint8Array::new(&JsFuture::from(b.slice_with_f64_and_f64(0.0, 2e6).ok()?.array_buffer()).await.ok()?).to_vec()) }.await.unwrap_or_default();
    match audio_start(&head) { 0 => b, at => b.slice_with_f64_and_f64_and_content_type(at as f64, b.size(), "audio/mpeg").unwrap_or(b) }
}
/// Độ dài ghi ở đầu thẻ có khi bằng 0, nên đi qua từng mục rồi tìm khung âm thanh đầu tiên.
fn audio_start(x: &[u8]) -> usize {
    if x.len() < 20 || &x[..3] != b"ID3" { return 0; }
    let size = |b: &[u8]| b.iter().fold(0usize, |n, v| n << 7 | (*v & 0x7f) as usize);
    let mut at = 10;
    while at + 10 < x.len() && x[at..at + 4].iter().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) { at += 10 + size(&x[at + 4..at + 8]); }
    (at..x.len().saturating_sub(1)).find(|i| x[*i] == 0xff && x[*i + 1] & 0xe0 == 0xe0).unwrap_or(0)
}
/// Lấy địa chỉ tạm của một trang hay bài nghe, từ file trên máy hoặc từ kho, rồi gọi `then`.
pub fn with_url(n: usize, name: &str, then: impl FnOnce(Option<String>) + 'static) {
    let link = |b: Blob| { let u = Url::create_object_url_with_blob(&b).ok()?; URLS.with_borrow_mut(|v| v.push(u.clone())); Some(u) };
    let (blob, name) = (local_blob(n, name), name.to_string());
    let sound = kind(&name) == "audio/mpeg";
    if !sound { if let Some(b) = blob { return then(link(b)); } }
    spawn_local(async move {
        let blob = match blob { Some(b) => Some(b), None => library_blob(n, &name).await };
        then(match blob { Some(b) => link(if sound { bare(b).await } else { b }), None => None });
    });
}
/// Như `with_url`, nhưng trả về nội dung chữ.
pub fn with_text(n: usize, name: &str, then: impl FnOnce(Option<String>) + 'static) {
    let (blob, name) = (local_blob(n, name), name.to_string());
    spawn_local(async move {
        let blob = match blob { Some(b) => Some(b), None => library_blob(n, &name).await };
        let Some(b) = blob else { return then(None) };
        then(JsFuture::from(b.text()).await.ok().and_then(|t| t.as_string()));
    });
}

/// Sau khi đăng nhập: xem tài khoản có trong nhóm không, và kho đang có quyển nào.
pub fn open_library() {
    if state::user().is_none() { return; }
    spawn_local(async move {
        for n in 1..=3 {
            match cloud::library_get(&format!("{n}-index")).await {
                Ok(d) => {
                    MEMBER.set(true);
                    let shelf: Shelf = get_str(&d, "fields/d/stringValue").unwrap_or_default().lines().filter_map(|l| { let (k, v) = l.split_once(' ')?; Some((k.to_string(), v.parse().ok()?)) }).collect();
                    if !shelf.is_empty() { SHELVES.with_borrow_mut(|a| a[n - 1] = Some(shelf)); }
                }
                Err(404) => MEMBER.set(true),
                Err(_) => return,
            }
        }
        if matches!(route::current(), Route::Step(..) | Route::Mock(_) | Route::Books | Route::Lesson(_)) { route::redraw(); }
        crate::admin::check();
        crate::teacher::find();
    });
}
/// Đăng xuất thì đóng kho và xóa phần đã tải về từ kho.
pub fn leave_library() {
    MEMBER.set(false);
    crate::admin::forget();
    crate::teacher::forget();
    SHELVES.with_borrow_mut(|a| *a = [None, None, None]);
    spawn_local(async move {
        let _ = async {
            let store = database().await?.transaction_with_str_and_mode(CACHE, IdbTransactionMode::Readwrite)?.object_store(CACHE)?;
            wait(&store.clear()?).await
        }.await;
    });
}

fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let v = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 { out.push(if i <= c.len() { T[(v >> (18 - 6 * i) & 63) as usize] as char } else { '=' }); }
    }
    out
}
/// Gói bổ sung `HSKADD1` (lớp chữ, ảnh nét): thêm vào kho cho những quyển đã có, không đụng tới phần cũ.
/// Mục lục mỗi dòng `quyển-tên vị-trí độ-dài`, giống gói sách. Trả về `false` nếu file không phải loại này.
async fn add_more(file: &Blob) -> bool {
    if file.size() > 2e7 { return false; }
    let Ok(buf) = JsFuture::from(file.array_buffer()).await else { return false };
    let bytes = js_sys::Uint8Array::new(&buf).to_vec();
    let parsed = (|| {
        let mut l = bytes.splitn(3, |b| *b == b'\n');
        if l.next()? != b"HSKADD1" { return None; }
        let len: usize = std::str::from_utf8(l.next()?).ok()?.parse().ok()?;
        let rest = l.next()?;
        let (index, data) = (std::str::from_utf8(rest.get(..len)?).ok()?, rest.get(len..)?);
        Some(index.lines().filter_map(|l| {
            let mut f = l.split(' ');
            let (n, name) = f.next()?.split_once('-')?;
            let (at, size): (usize, usize) = (f.next()?.parse().ok()?, f.next()?.parse().ok()?);
            Some((n.parse::<usize>().ok().filter(|n| (1..=3).contains(n))?, name.to_string(), data.get(at..at + size)?))
        }).collect::<Vec<_>>())
    })();
    let Some(mut items) = parsed else { return false };
    if !is_member() { toast("Hãy đăng nhập tài khoản chính chủ trước khi thêm vào kho."); return true; }
    items.retain(|i| in_library(i.0));
    let total = items.len();
    let (mut batch, mut size, mut done) = (vec![], 0, 0);
    for (k, (n, name, data)) in items.iter().enumerate() {
        batch.push((format!("{n}-{name}-0"), format!(r#"{{"d":{{"bytesValue":"{}"}}}}"#, base64(data))));
        size += data.len();
        done += 1;
        if size > 4_000_000 || batch.len() >= 200 || k + 1 == total {
            if let Err(e) = send(&batch).await { toast(&format!("Chưa thêm được vào kho (mã {e}). Hãy thử lại.")); return true; }
            text("#upload", &format!("Đang thêm vào kho: {done}/{total} trang."));
            (batch, size) = (vec![], 0);
        }
    }
    let mut index = vec![];
    for n in 1..=3 {
        if !items.iter().any(|p| p.0 == n) { continue; }
        let mut shelf = SHELVES.with_borrow(|a| a[n - 1].clone()).unwrap_or_default();
        for p in items.iter().filter(|p| p.0 == n) { shelf.insert(p.1.clone(), 1); }
        // Lớp chữ kiểu cũ không còn dùng.
        shelf.retain(|k, _| !k.starts_with('x'));
        let list: String = shelf.iter().map(|(k, v)| format!("{k} {v}\\n")).collect();
        index.push((n, shelf, format!(r#"{{"d":{{"stringValue":"{list}"}}}}"#)));
    }
    match send(&index.iter().map(|i| (format!("{}-index", i.0), i.2.clone())).collect::<Vec<_>>()).await {
        Ok(()) => { SHELVES.with_borrow_mut(|a| for (n, shelf, _) in index { a[n - 1] = Some(shelf); }); text("#upload", &format!("Đã thêm {total} trang vào kho.")); }
        Err(e) => toast(&format!("Chưa ghi được mục lục (mã {e}). Hãy thử lại.")),
    }
    true
}
/// Đưa các quyển đang gắn trên máy vào kho riêng. Chỉ chủ kho ghi được.
pub fn upload() {
    thread_local!(static BUSY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
    if BUSY.replace(true) { return; }
    spawn_local(async move {
        let mut problem = None;
        'books: for n in (1..=3).filter(|n| is_local(*n) && !in_library(*n)) {
            let mut names: Vec<(String, f64)> = PACKS.with_borrow(|a| a[n - 1].as_ref().map(|p| p.index.iter().map(|(k, v)| (k.clone(), v.1)).collect()).unwrap_or_default());
            names.sort_by(|a, b| a.0.cmp(&b.0));
            let total: f64 = names.iter().map(|x| x.1).sum();
            let (mut sent, mut batch, mut size, mut shelf) = (0.0, vec![], 0, String::new());
            for (name, _) in &names {
                let Some(blob) = local_blob(n, name) else { continue };
                let Ok(buf) = JsFuture::from(blob.array_buffer()).await else { problem = Some(0); break 'books };
                let bytes = js_sys::Uint8Array::new(&buf).to_vec();
                shelf += &format!("{name} {}\n", bytes.len().div_ceil(PIECE));
                for (i, piece) in bytes.chunks(PIECE).enumerate() {
                    batch.push((format!("{n}-{name}-{i}"), format!(r#"{{"d":{{"bytesValue":"{}"}}}}"#, base64(piece))));
                    size += piece.len();
                    if size > 4_000_000 {
                        if let Err(e) = send(&batch).await { problem = Some(e); break 'books; }
                        sent += size as f64;
                        (batch, size) = (vec![], 0);
                        text("#upload", &format!("Đang đưa HSK {n} vào kho: {:.0}%. Đừng đóng trang này.", sent / total * 100.0));
                    }
                }
            }
            // Mục lục ghi sau cùng, nên quyển chưa đủ thì chưa hiện ra.
            batch.push((format!("{n}-index"), format!(r#"{{"d":{{"stringValue":"{}"}}}}"#, shelf.replace('\n', "\\n"))));
            if let Err(e) = send(&batch).await { problem = Some(e); break; }
        }
        BUSY.set(false);
        match problem {
            None => { text("#upload", "Xong. Người trong danh sách đăng nhập là có sách."); open_library(); }
            Some(403) => text("#upload", "Tài khoản này không phải chủ kho nên không đưa sách lên được."),
            Some(e) => text("#upload", &format!("Bị ngắt giữa chừng (mã {e}). Bấm lại để tiếp tục.")),
        }
    });
}
async fn send(batch: &[(String, String)]) -> Result<(), u16> {
    let mut last = 0;
    for wait_ms in [0, 2000, 6000] {
        if wait_ms > 0 { let _ = JsFuture::from(js_sys::Promise::new(&mut |ok, _| after(wait_ms, move || { let _ = ok.call0(&JsValue::NULL); }))).await; }
        match cloud::library_put(batch).await { Ok(()) => return Ok(()), Err(403) => return Err(403), Err(e) => last = e }
    }
    Err(last)
}

/// Trả lại bộ nhớ của các trang đã xem.
pub fn release() {
    for u in URLS.take() { let _ = Url::revoke_object_url(&u); }
}
/// Lưu một file chữ về máy người dùng.
pub fn download(name: &str, kind: &str, text: &str) {
    let o = BlobPropertyBag::new();
    o.set_type(kind);
    let Ok(blob) = Blob::new_with_str_sequence_and_options(&js_sys::Array::of1(&text.into()), &o) else { return };
    let (Ok(u), Ok(a)) = (Url::create_object_url_with_blob(&blob), doc().create_element("a")) else { return };
    let a: web_sys::HtmlAnchorElement = a.unchecked_into();
    a.set_href(&u);
    a.set_download(name);
    a.click();
    after(4000, move || { let _ = Url::revoke_object_url(&u); });
}
