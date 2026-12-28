//! Nghe người học đọc bằng bộ nhận diện giọng nói có sẵn của trình duyệt: tiếng Trung để chấm phát âm, tiếng Việt để nói nghĩa hay nhắn cho lão.
use crate::{dom::*, learn, sage, view::{icon, zh}};
use hoc_core::{speech::{self, Mark}, words::book};
use std::cell::{Cell, RefCell};
use wasm_bindgen::{JsCast, JsValue, prelude::Closure};

thread_local! {
    static LIVE: RefCell<Option<JsValue>> = const { RefCell::new(None) };
    static TURN: Cell<u32> = const { Cell::new(0) };
}
fn engine() -> Option<js_sys::Function> { let w: JsValue = win().into(); ["SpeechRecognition", "webkitSpeechRecognition"].iter().find_map(|n| get(&w, n)?.dyn_into().ok()) }

/// Nút micro cho một câu tiếng Trung; đặt cạnh nút loa ở mọi chỗ cần đọc to.
pub fn mic(text: &str) -> String { format!(r#"<button class="btn icon mic" data-act="read" data-arg="{text}" aria-label="Đọc và chấm phát âm">{}</button>"#, icon("mic")) }

/// Nghe một câu. `live` nhận chữ đang nghe dở; `done` nhận các cách nghe được, hoặc lý do hỏng.
fn listen(lang: &str, live: impl Fn(&str) + 'static, done: impl FnOnce(Result<Vec<String>, String>) + 'static) {
    stop();
    let Some(make) = engine() else { return done(Err("Trình duyệt này không có bộ nhận diện giọng nói. Hãy mở trang bằng Chrome, Edge hoặc Safari.".into())) };
    let Ok(rec) = js_sys::Reflect::construct(&make, &js_sys::Array::new()) else { return done(Err("Chưa mở được micro.".into())) };
    // Tắt loa trước, kẻo micro nghe luôn giọng mẫu.
    learn::silence();
    crate::sound::mic(true);
    let set = |k: &str, v: JsValue| { let _ = js_sys::Reflect::set(&rec, &k.into(), &v); };
    set("lang", lang.into());
    set("interimResults", true.into());
    set("maxAlternatives", 5.into());
    set("continuous", false.into());
    let id = TURN.with(|t| { t.set(t.get() + 1); t.get() });
    let got: std::rc::Rc<RefCell<Vec<String>>> = Default::default();
    let bad: std::rc::Rc<RefCell<Option<String>>> = Default::default();
    let hold = got.clone();
    let on_result = Closure::<dyn FnMut(JsValue)>::new(move |e: JsValue| {
        if TURN.get() != id { return; }
        let Some(list) = get(&e, "results") else { return };
        let count = get(&list, "length").and_then(|n| n.as_f64()).unwrap_or(0.0) as usize;
        let part = |i: usize, j: usize| get_str(&list, &format!("{i}/{j}/transcript"));
        let whole: String = (0..count).filter_map(|i| part(i, 0)).collect();
        live(&whole);
        let mut all = vec![whole];
        if count == 1 { all.extend((1..5).filter_map(|j| part(0, j))); }
        hold.replace(all);
    });
    let why = bad.clone();
    let on_error = Closure::<dyn FnMut(JsValue)>::new(move |e: JsValue| {
        why.replace(Some(match get_str(&e, "error").as_deref() {
            Some("not-allowed" | "service-not-allowed") => "Trang chưa được dùng micro. Bấm biểu tượng ổ khóa cạnh địa chỉ trang, cho phép Micro rồi thử lại.",
            Some("audio-capture") => "Không tìm thấy micro trên máy này.",
            Some("network") => "Bộ nhận diện cần mạng. Kiểm tra mạng rồi thử lại.",
            Some("language-not-supported") => "Trình duyệt này chưa nhận diện được thứ tiếng này. Hãy thử Chrome hoặc Edge.",
            _ => "Chưa nghe thấy gì. Lại gần micro và đọc to hơn nhé.",
        }.into()));
    });
    let end = RefCell::new(Some(done));
    // Giữ hai hàm trên sống tới khi nghe xong.
    let keep = RefCell::new(Some((on_result, on_error)));
    let on_end = Closure::<dyn FnMut()>::new({ let keep_ref = keep.borrow().as_ref().map(|k| (k.0.as_ref().clone(), k.1.as_ref().clone())); set("onresult", keep_ref.as_ref().map_or(JsValue::NULL, |k| k.0.clone())); set("onerror", keep_ref.map_or(JsValue::NULL, |k| k.1)); move || {
        let _alive = keep.take();
        if TURN.get() != id { return; }
        LIVE.take();
        crate::sound::mic(false);
        let Some(done) = end.take() else { return };
        let heard = got.take();
        done(if heard.iter().any(|h| !h.trim().is_empty()) { Ok(heard) } else { Err(bad.take().unwrap_or_else(|| "Chưa nghe thấy gì. Lại gần micro và đọc to hơn nhé.".into())) });
    } });
    set("onend", on_end.as_ref().clone());
    on_end.forget();
    if let Some(f) = method(&rec, "start") { let _ = f.call0(&rec); }
    LIVE.replace(Some(rec));
    after(15_000, move || if TURN.get() == id { finish() });
}
/// Thôi nghe và chấm phần đã nghe.
pub fn finish() { LIVE.with_borrow(|l| if let Some(r) = l { if let Some(f) = method(r, "stop") { let _ = f.call0(r); } }); }
/// Bỏ hẳn lần nghe này.
pub fn stop() {
    TURN.with(|t| t.set(t.get() + 1));
    if let Some(r) = LIVE.take() { crate::sound::mic(false); if let Some(f) = method(&r, "abort") { let _ = f.call0(&r); } }
}
pub fn close() { stop(); class("#nghe", "open", false); dictating(false); }

fn show(inner: &str) {
    html("#nghe", &format!(r#"<button class="btn icon nghe-close" data-act="hear-close" aria-label="Đóng">{}</button>{inner}"#, icon("close")));
    class("#nghe", "open", true);
}
fn waiting(head: &str, hint: &str) {
    show(&format!(r#"<div class="nghe-cau">{head}</div><p class="nghe-song" aria-hidden="true"><i></i><i></i><i></i><i></i><i></i></p><p id="nghe-live" role="status">{hint}</p><div class="row"><button class="btn main" data-act="hear-done">Đọc xong</button></div>"#));
}
fn failed(why: &str, act: &str, arg: &str) { show(&format!(r#"<p class="nghe-bad">{why}</p><div class="row"><button class="btn main" data-act="{act}" data-arg="{arg}">{}Thử lại</button></div>"#, icon("mic"))); }

/// Đọc câu tiếng Trung và chấm từng chữ.
pub fn read(text: &str) {
    let text = text.to_string();
    let t = text.clone();
    listen("zh-CN", |s| crate::dom::text("#nghe-live", s), move |r| {
        let heard = match r { Ok(h) => h, Err(why) => return failed(&why, "read", &t) };
        let Some(r) = speech::reading(&t, &heard) else { return failed("Máy không nghe ra chữ Hán nào. Đọc chậm và rõ từng tiếng nhé.", "read", &t) };
        let chars: String = r.marks.iter().map(|(c, m)| format!(r#"<span class="{}">{c}</span>"#, match m { Mark::Right => "ok", Mark::Tone => "tone", Mark::Wrong => "off" })).collect();
        let (tone, off) = (r.marks.iter().filter(|m| m.1 == Mark::Tone).count(), r.marks.iter().filter(|m| m.1 == Mark::Wrong).count());
        let word = match r.score { 95.. => "Chuẩn!", 75..95 => "Khá lắm, còn chút nữa", 50..75 => "Tạm nghe ra", _ => "Chưa ra câu này" };
        let mut notes = String::new();
        if tone > 0 { notes += r#"<li class="tone">Vàng: đúng âm, sai thanh điệu</li>"#; }
        if off > 0 { notes += r#"<li class="off">Đỏ: máy nghe thành chữ khác hoặc không nghe thấy</li>"#; }
        let sound = book().find(&t).map(|w| w.py.to_string()).or_else(|| book().words.iter().find(|w| w.ex == t).map(|w| w.ex_py.to_string())).map(|p| format!(r#"<p class="py">{p}</p>"#)).unwrap_or_default();
        show(&format!(r#"<div class="nghe-head"><b class="nghe-diem {}">{}</b><div><h2>{word}</h2><p>Máy nghe thành: {}</p></div></div><div class="nghe-cau">{}</div>{sound}<ul class="nghe-notes">{notes}</ul>
            <div class="row"><button class="btn main" data-act="read" data-arg="{t}">{}Đọc lại</button><button class="btn" data-act="say" data-arg="A{t}">{}Nghe mẫu</button></div>"#,
            if r.score >= 75 { "ok" } else if r.score >= 50 { "tone" } else { "off" }, r.score, zh(&escape(&r.heard)), zh(&chars), icon("mic"), icon("sound")));
        crate::sound::fx(if r.score >= 75 { "dung" } else { "sai" });
        sage::play(if r.score >= 75 { "glad" } else { "nod" }, 1600);
    });
    if LIVE.with_borrow(|l| l.is_some()) { waiting(&zh(&escape(&text)), "Đọc to câu trên. Máy đang nghe tiếng Trung."); }
}
/// Nói nghĩa tiếng Việt của một từ.
pub fn meaning(word: &str) {
    let Some(w) = book().find(word) else { return };
    listen("vi-VN", |s| crate::dom::text("#nghe-live", s), move |r| {
        let heard = match r { Ok(h) => h, Err(why) => return failed(&why, "mean", w.zh) };
        let ok = speech::meaning(w.vi, &heard);
        show(&format!(r#"<div class="nghe-head"><b class="nghe-diem {}">{}</b><div><h2>{}</h2><p>Máy nghe: {}</p></div></div><p class="nghe-nghia">{} <b>{}</b></p><div class="row"><button class="btn main" data-act="mean" data-arg="{}">{}Nói lại</button></div>"#,
            if ok { "ok" } else { "tone" }, icon(if ok { "check" } else { "again" }), if ok { "Đúng nghĩa" } else { "Chưa khớp nghĩa trong sách" }, escape(&heard[0]), zh(w.zh), w.vi, w.zh, icon("mic")));
        crate::sound::fx(if ok { "dung" } else { "sai" });
        sage::play(if ok { "glad" } else { "nod" }, 1600);
    });
    if LIVE.with_borrow(|l| l.is_some()) { waiting(&zh(w.zh), "Nói nghĩa bằng tiếng Việt."); }
}
fn dictating(on: bool) { each(".compose .mic", |_, el| { let _ = el.set_attribute("aria-pressed", if on { "true" } else { "false" }); }); }
/// Nói thay cho gõ trong khung chat. `lang` là `vi` hay `zh`.
pub fn dictate(lang: &str) {
    if LIVE.with_borrow(|l| l.is_some()) { return finish(); }
    let before = q("#ask-sifu").and_then(|e| get_str(&e, "value")).unwrap_or_default();
    let put = move |s: &str| if let Some(e) = q("#ask-sifu") { let gap = if before.is_empty() || before.ends_with(' ') { "" } else { " " }; let _ = js_sys::Reflect::set(&e, &"value".into(), &format!("{before}{gap}{s}").into()); };
    let last = put.clone();
    listen(if lang == "zh" { "zh-CN" } else { "vi-VN" }, move |s| put(s), move |r| { dictating(false); match r { Ok(h) => { last(&h[0]); focus("#ask-sifu"); } Err(why) => toast(&why) } });
    each(".compose .mic", |_, el| { let me = el.get_attribute("data-arg").as_deref() == Some(lang) && LIVE.with_borrow(|l| l.is_some()); let _ = el.set_attribute("aria-pressed", if me { "true" } else { "false" }); });
}
