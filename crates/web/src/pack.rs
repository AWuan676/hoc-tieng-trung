//! Sách và âm thanh của người dùng: file `.hskbook` họ chọn, giữ trong trình duyệt của họ, không gửi đi đâu.
use crate::dom::*;
use std::{cell::RefCell, collections::HashMap};
use wasm_bindgen::{JsCast, JsValue, prelude::*};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{Blob, BlobPropertyBag, File, IdbDatabase, IdbOpenDbRequest, IdbRequest, IdbTransactionMode, Url};

struct Pack { file: Blob, index: HashMap<String, (f64, f64)>, start: f64 }
thread_local! {
    static PACKS: RefCell<[Option<Pack>; 3]> = const { RefCell::new([None, None, None]) };
    static URLS: RefCell<Vec<String>> = const { RefCell::new(vec![]) };
}
const STORE: &str = "files";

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
    let req: IdbOpenDbRequest = win().indexed_db()?.ok_or("không có IndexedDB")?.open_with_u32("hoc-sach", 1)?;
    let r = req.clone();
    req.set_onupgradeneeded(Some(Closure::once_into_js(move || { if let Ok(d) = r.result() { let _ = d.unchecked_into::<IdbDatabase>().create_object_store(STORE); } }).unchecked_ref()));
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
        if (1..=3).any(has) { then(); }
    });
}
pub fn attach(files: Vec<File>, then: impl FnOnce() + 'static) {
    spawn_local(async move {
        let (mut added, mut kept) = (vec![], true);
        for f in files {
            let blob: Blob = f.unchecked_into();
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
pub fn has(n: usize) -> bool { PACKS.with_borrow(|a| a[n - 1].is_some()) }
pub fn contains(n: usize, name: &str) -> bool { PACKS.with_borrow(|a| a[n - 1].as_ref().is_some_and(|p| p.index.contains_key(name))) }

/// Địa chỉ tạm của một trang hay một bài nghe trong sách.
pub fn url(n: usize, name: &str) -> Option<String> {
    let blob = PACKS.with_borrow(|a| {
        let p = a[n - 1].as_ref()?;
        let (at, len) = p.index.get(name)?;
        p.file.slice_with_f64_and_f64_and_content_type(p.start + at, p.start + at + len, if name.starts_with(['s', 'b']) { "image/webp" } else { "audio/mpeg" }).ok()
    })?;
    let u = Url::create_object_url_with_blob(&blob).ok()?;
    URLS.with_borrow_mut(|v| v.push(u.clone()));
    Some(u)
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
