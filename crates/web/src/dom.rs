//! Vài hàm ngắn quanh DOM.
use js_sys::Reflect;
use wasm_bindgen::{JsCast, prelude::*};
use web_sys::{Document, Element, HtmlElement, Storage, Window};

pub fn win() -> Window {
    web_sys::window().unwrap_throw()
}
pub fn doc() -> Document {
    win().document().unwrap_throw()
}
pub fn q(sel: &str) -> Option<Element> {
    doc().query_selector(sel).ok().flatten()
}
pub fn qh(sel: &str) -> Option<HtmlElement> {
    q(sel)?.dyn_into().ok()
}
pub fn each(sel: &str, mut f: impl FnMut(usize, HtmlElement)) {
    let Ok(list) = doc().query_selector_all(sel) else { return };
    for i in 0..list.length() {
        if let Some(el) = list.get(i).and_then(|n| n.dyn_into().ok()) {
            f(i as usize, el);
        }
    }
}
pub fn html(sel: &str, content: &str) {
    if let Some(el) = q(sel) {
        el.set_inner_html(content);
    }
}
pub fn text(sel: &str, content: &str) {
    if let Some(el) = q(sel) {
        el.set_text_content(Some(content));
    }
}
pub fn var(el: &HtmlElement, name: &str, value: f64) {
    let _ = el.style().set_property(name, &format!("{value:.4}"));
}
pub fn class(sel: &str, name: &str, on: bool) {
    if let Some(el) = q(sel) {
        let old = el.class_name();
        let mut list: Vec<&str> = old.split_whitespace().filter(|c| *c != name).collect();
        if on {
            list.push(name);
        }
        el.set_class_name(&list.join(" "));
    }
}
pub fn focus(sel: &str) {
    if let Some(el) = qh(sel) {
        let o = js_sys::Object::new();
        let _ = Reflect::set(&o, &"preventScroll".into(), &true.into());
        if let Some(f) = method(&el, "focus") {
            let _ = f.call1(&el, &o);
        }
    }
}
pub fn method(on: &JsValue, name: &str) -> Option<js_sys::Function> {
    Reflect::get(on, &name.into()).ok()?.dyn_into().ok()
}
pub fn get(on: &JsValue, path: &str) -> Option<JsValue> {
    path.split('/').try_fold(on.clone(), |v, k| Reflect::get(&v, &k.into()).ok().filter(|x| !x.is_undefined() && !x.is_null()))
}
pub fn get_str(on: &JsValue, path: &str) -> Option<String> {
    get(on, path)?.as_string()
}
pub fn now() -> f64 {
    js_sys::Date::now()
}
pub fn after(ms: i32, f: impl FnOnce() + 'static) {
    let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(Closure::once_into_js(f).unchecked_ref(), ms);
}
pub fn frame(f: impl FnOnce(f64) + 'static) {
    let _ = win().request_animation_frame(Closure::once_into_js(f).unchecked_ref());
}
pub fn local() -> Option<Storage> {
    win().local_storage().ok().flatten()
}
pub fn load(key: &str) -> Option<String> {
    local()?.get_item(key).ok().flatten()
}
pub fn save(key: &str, value: &str) -> bool {
    local().is_some_and(|s| s.set_item(key, value).is_ok())
}
pub fn forget(key: &str) {
    if let Some(s) = local() {
        let _ = s.remove_item(key);
    }
}
pub fn calm() -> bool {
    win().match_media("(prefers-reduced-motion: reduce)").ok().flatten().is_some_and(|m| m.matches())
}
pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
pub fn nfd(s: &str) -> String {
    js_sys::JsString::from(s).normalize("NFD").into()
}
pub fn encode(s: &str) -> String {
    js_sys::encode_uri_component(s).into()
}
/// Dòng báo nhỏ ở cuối màn hình.
pub fn toast(message: &str) {
    text("#toast", message);
    class("#toast", "on", true);
    thread_local!(static N: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
    let id = N.with(|n| { n.set(n.get() + 1); n.get() });
    after(5200, move || if N.with(|n| n.get()) == id { class("#toast", "on", false) });
}
