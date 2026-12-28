//! Trang học tiếng Trung HSK 1, chạy bằng WebAssembly.
mod admin;
mod cloud;
mod config;
mod desk;
mod dom;
mod hanzii;
mod hear;
mod home;
mod ink;
mod learn;
mod pack;
mod pad;
mod plan;
mod route;
mod sage;
mod sound;
mod state;
mod study;
mod teacher;
mod view;
mod wipe;

use dom::*;
use route::Route;
use std::cell::Cell;
use wasm_bindgen::{JsCast, convert::FromWasmAbi, prelude::*};
use web_sys::{Element, Event, KeyboardEvent, MouseEvent, PointerEvent};

fn on<E: FromWasmAbi + 'static>(target: &web_sys::EventTarget, name: &str, capture: bool, f: impl FnMut(E) + 'static) {
    let c = Closure::<dyn FnMut(E)>::new(f);
    let _ = target.add_event_listener_with_callback_and_bool(name, c.as_ref().unchecked_ref(), capture);
    c.forget();
}
fn target(e: &Event) -> Option<Element> {
    e.target()?.dyn_into().ok()
}
fn inside(e: &Event, sel: &str) -> bool {
    target(e).is_some_and(|t| t.closest(sel).ok().flatten().is_some())
}

#[wasm_bindgen(start)]
fn start() {
    migrate();
    state::start();
    let (d, w) = (doc(), win());
    thread_local!(static DRAGGED: Cell<bool> = const { Cell::new(false) });

    on(&d, "click", true, |e: MouseEvent| {
        if DRAGGED.replace(false) && inside(&e, "#strip,#desk,#lao") { e.prevent_default(); return e.stop_propagation(); }
        sound::unlock();
        if !inside(&e, "#am-thanh,.nut-nhac,#yt,#thanh-nhac") { sound::close(); }
        if let Some(b) = target(&e).and_then(|t| t.closest("button,a,summary,label.btn").ok().flatten()) { sound::tap(&b); }
        if !inside(&e, "#account") { if let Some(m) = q("#account details[open]") { let _ = m.remove_attribute("open"); } }
        let Some(el) = target(&e).and_then(|t| t.closest("[data-act]").ok().flatten()) else { return };
        act(&el.get_attribute("data-act").unwrap_or_default(), &el.get_attribute("data-arg").unwrap_or_default());
    });
    on(&d, "input", false, |e: Event| {
        let Some(t) = target(&e) else { return };
        if inside(&e, "#am-luong") { if let Some(v) = get_str(&t, "value").and_then(|v| v.parse().ok()) { sound::volume(v); } return; }
        if inside(&e, ".seek") { if let Some(v) = get_str(&t, "value").and_then(|v| v.parse().ok()) { learn::seek(v); } }
    });
    on(&d, "change", false, |e: Event| {
        let Some(t) = target(&e) else { return };
        if inside(&e, ".write") { return learn::typed(&t); }
        if inside(&e, ".cho-hoc") { return wipe::spot_pick(&t.id(), &get_str(&t, "value").unwrap_or_default(), get(&t, "checked").and_then(|v| v.as_bool()).unwrap_or(false)); }
        if inside(&e, "#xoa-bai") { return wipe::at(&get_str(&t, "value").unwrap_or_default()); }
        if inside(&e, ".xoa-chon") { return wipe::pick(get_str(&t, "value").and_then(|v| v.parse().ok()).unwrap_or(9), get(&t, "checked").and_then(|v| v.as_bool()).unwrap_or(false)); }
        if inside(&e, ".anh-vo") { if let Some(f) = get(&t, "files/0").and_then(|f| f.dyn_into().ok()) { teacher::photo(f); } let _ = js_sys::Reflect::set(&t, &"value".into(), &"".into()); return; }
        if inside(&e, "#am-file") { if let Some(f) = get(&t, "files/0").and_then(|f| f.dyn_into().ok()) { sound::own(f); } return; }
        if inside(&e, ".pick-pack") {
            let Some(list) = get(&t, "files").and_then(|f| f.dyn_into::<web_sys::FileList>().ok()) else { return };
            pack::attach((0..list.length()).filter_map(|i| list.get(i)).collect(), route::redraw);
        }
    });
    for name in ["play", "pause", "timeupdate", "ended"] { on(&d, name, true, move |e: Event| if inside(&e, "#voice") { learn::heard(name) }); }
    on(&d, "ended", true, |e: Event| if inside(&e, "#nhac") { sound::ended() });
    on(&d, "scroll", true, |e: Event| if inside(&e, "#strip") { home::scrolled() });
    on(&d, "keydown", false, |e: KeyboardEvent| {
        if e.key() == "Enter" && !e.is_composing() && inside(&e, "#go-am") { e.prevent_default(); return learn::check_now(); }
        if e.key() == "Enter" && inside(&e, "#invite") { return admin::invite(); }
        if e.key() == "Enter" && !e.shift_key() && !e.is_composing() && inside(&e, "#ask-sifu") { e.prevent_default(); return teacher::tell(); }
        if e.key() == "Escape" && hanzii::is_open() { hanzii::close(); return e.prevent_default(); }
        if e.key() == "Enter" && inside(&e, "#yt-link") { return sound::paste(); }
        if e.key() == "Escape" && q("#am-thanh.open").is_some() { return sound::close(); }
        if e.key() == "Escape" && (q("#nghe.open").is_some() || teacher::is_open()) { if q("#nghe.open").is_some() { hear::close() } else { teacher::toggle() } return e.prevent_default(); }
        if e.ctrl_key() || e.meta_key() || e.alt_key() || inside(&e, "input,select,textarea") { return; }
        let k = e.key();
        if desk::key(&k) { return e.prevent_default(); }
        if k == "Escape" { if let Some(m) = q("#account details[open]") { let _ = m.remove_attribute("open"); } class("#sheet", "open", false); }
        // Phím cách và Enter trên nút để trình duyệt tự xử lý.
        if (k == " " || k == "Enter") && inside(&e, "a,button,summary") { return; }
        let used = match (route::current(), k.as_str()) {
            (Route::Home, "ArrowRight") => { home::step(1); true }
            (Route::Home, "ArrowLeft") => { home::step(-1); true }
            _ => learn::key(&k) || study::key(&k),
        };
        if used { e.prevent_default(); }
    });
    on(&d, "pointerdown", false, |e: PointerEvent| {
        DRAGGED.set(false);
        if inside(&e, "#lao-nguoi") { sage::down(&e) } else if inside(&e, "#pad") { e.prevent_default(); pad::down(&e) } else if inside(&e, "#card") { study::down(&e) } else if inside(&e, "#strip") { home::down(&e) } else if ink::marking() && inside(&e, ".panel") { e.prevent_default(); ink::down(&e) } else if inside(&e, "#desk") && !inside(&e, "#ask,.dock,#caption") { desk::down(&e) }
    });
    on(&d, "pointermove", false, |e: PointerEvent| { pad::draw(&e); study::swipe(&e); home::drag(&e); desk::moved(&e); ink::moved(&e); sage::moved(&e); });
    on(&d, "pointerup", false, |e: PointerEvent| { pad::up(); study::up(); ink::up(); if home::up() | desk::up(&e) | sage::up() { DRAGGED.set(true); } });
    on(&d, "pointercancel", false, |_: PointerEvent| { pad::cancel(); study::cancel(); home::up(); desk::cancel_if(); sage::up(); });
    // Phải chặn được phóng to của trình duyệt nên không nghe kiểu thụ động.
    let wheel = Closure::<dyn FnMut(MouseEvent)>::new(|e: MouseEvent| {
        if !inside(&e, "#desk") || inside(&e, "#ask,#caption") { return; }
        e.prevent_default();
        // Chuột Firefox báo theo dòng, không theo điểm ảnh.
        let by = if get(&e, "deltaMode").and_then(|v| v.as_f64()) == Some(1.0) { 28.0 } else { 1.0 };
        let d = |k: &str| get(&e, k).and_then(|v| v.as_f64()).unwrap_or(0.0) * by;
        desk::wheel((e.ctrl_key() || e.meta_key()) && d("deltaY").abs() < 50.0, d("deltaY"), e.client_x() as f64, e.client_y() as f64);
    });
    let active = web_sys::AddEventListenerOptions::new();
    active.set_passive(false);
    let _ = d.add_event_listener_with_callback_and_add_event_listener_options("wheel", wheel.as_ref().unchecked_ref(), &active);
    wheel.forget();
    on(&d, "visibilitychange", false, |_: Event| if doc().visibility_state() == web_sys::VisibilityState::Visible { cloud::refresh() } else if state::sync_state() != cloud::Sync::Expired { cloud::sync() });
    on(&w, "hashchange", false, |_: Event| route::go());
    on(&w, "resize", false, |_: Event| { home::scrolled(); desk::resized(); sage::settle(); });
    on(&d, "load", true, |e: Event| if inside(&e, "#world") { desk::loaded(&e) });
    on(&w, "message", false, |e: Event| sound::told(&e));
    on(&w, "online", false, |_: Event| cloud::sync());
    on(&w, "storage", false, |_: Event| { state::reload(); route::refresh(); });

    cloud::finish_login();
    route::go();
    pack::restore(|| if matches!(route::current(), Route::Step(..) | Route::Mock(_) | Route::Books | Route::Lesson(_)) { route::redraw() });
    pack::open_library();
    plan::watch();
    cloud::sync();
    if let Some(s) = get(&w, "navigator/storage") { if let Some(f) = method(&s, "persist") { let _ = f.call0(&s); } }
    if let Ok(s) = w.speech_synthesis() { let _ = s.get_voices(); }
}

fn act(name: &str, arg: &str) {
    match name {
        "say" => { let mut c = arg.chars(); if let Some(who) = c.next() { learn::say(who, c.as_str()); } }
        "book" => { state::set_volume(arg.parse().unwrap_or(1)); route::redraw(); }
        "cam" => desk::camera(arg),
        "panel" => desk::panel(arg),
        "part" => learn::turn(arg),
        "tuck" => learn::tuck(),
        "ear" => learn::ear(arg),
        "line" => ink::line(arg.parse().unwrap_or(usize::MAX)),
        "listen" => learn::listen(arg),
        "toggle-play" => learn::toggle_play(),
        "loop" => learn::repeat(),
        "word" => ink::word(arg),
        "know" => ink::know(arg),
        "mark-on" => ink::toggle(),
        "aloud" => ink::aloud(),
        "ask-ai" => ink::ask(arg),
        "ask-close" => ink::close(),
        "play" => learn::play(arg),
        "speed" => learn::speed(),
        "finish" => learn::finish_step(),
        "paper" => learn::paper(),
        "pair" => learn::pair(arg),
        "reply" => learn::reply(arg),
        "talk" => learn::talk(arg),
        "tick" => learn::tick(arg),
        "jot" => learn::jot(arg),
        "print" => { let _ = win().print(); }
        "run" => learn::start(arg),
        "again" => learn::again(),
        "chip" => learn::chip(arg),
        "mark" => learn::mark(arg.parse().ok()),
        "check" => learn::check_now(),
        "dont-know" => learn::skip(),
        "again-slow" => learn::again_slow(),
        "hear-opt" => learn::hear_opt(arg),
        "pair-ear" => learn::pair_ear(arg),
        "pair-han" => learn::pair_han(arg),
        "onward" => learn::next(),
        "advance" => learn::go_on(),
        "leave" => learn::leave(),
        "exam-again" => learn::exam_again(arg),
        "goi" => teacher::suggest(arg),
        "nho-lao" => teacher::ask_him(arg),
        "lao-noi" => teacher::quick_say(arg),
        "upload" => pack::upload(),
        "tell" => teacher::tell(),
        "hanzii" => hanzii::open(arg),
        "hanzii-close" => hanzii::close(),
        "spot-ask" => wipe::spot_ask(),
        "spot-go" => wipe::spot_go(),
        "wipe-at" => wipe::at(arg),
        "wipe-ask" => wipe::ask(),
        "wipe-go" => wipe::go(),
        "wipe-no" => wipe::no(),
        "wipe-undo" => wipe::undo(),
        "lao" => teacher::toggle(),
        "lao-tune" => teacher::tune(),
        "lao-set" => teacher::set(arg),
        "music" => sound::toggle(),
        "fx" => sound::flip(),
        "tune" => sound::tune(arg),
        "yt" => sound::paste(),
        "skip" => sound::skip(arg.parse().unwrap_or(1)),
        "hold" => sound::pause(),
        "read" => hear::read(arg),
        "mean" => hear::meaning(arg),
        "dictate" => hear::dictate(arg),
        "hear-done" => hear::finish(),
        "hear-close" => hear::close(),
        "do-task" => teacher::do_task(arg),
        "invite" => admin::invite(),
        "kick" => admin::kick(arg),
        "detach" => { pack::detach(arg.parse().unwrap_or(1)); route::redraw(); }
        "plan" => plan::save_plan(),
        "delay" => plan::delay(arg.parse().unwrap_or(1)),
        "undelay" => plan::undelay(),
        "ics" => plan::calendar(),
        "notify" => plan::ask(),
        "pick" => view::pick(arg),
        "shut" => class("#sheet", "open", false),
        "jump" => home::jump(arg.parse().unwrap_or(0)),
        "flip" => study::flip(),
        "yes" => study::answer(true),
        "no" => study::answer(false),
        "redeal" => study::redeal(),
        "choose" => study::choose(arg),
        "next" => study::next(),
        "requiz" => study::requiz(),
        "char" => pad::character(arg),
        "pad" => pad::mode(arg),
        "login" => cloud::login(),
        "logout" => cloud::logout(),
        _ => {}
    }
}

/// Nhờ giọng đọc của trình duyệt khi trang không có file âm thanh.
pub fn speak_aloud(text: &str) {
    let Ok(synth) = win().speech_synthesis() else { return toast("Trình duyệt này không hỗ trợ đọc thành tiếng.") };
    let mut voices: Vec<web_sys::SpeechSynthesisVoice> = synth.get_voices().iter().map(JsCast::unchecked_into).collect();
    // Giọng phổ thông đại lục trước, rồi tới Đài Loan; bỏ tiếng Quảng và tiếng địa phương.
    let rank = |v: &web_sys::SpeechSynthesisVoice| match v.lang().replace('_', "-").as_str() {
        "zh-CN" | "zh-Hans-CN" | "cmn-Hans-CN" => Some(if v.local_service() { 0 } else { 1 }),
        "zh-TW" | "zh" | "cmn" | "cmn-Hant-TW" => Some(2),
        _ => None,
    };
    voices.retain(|v| rank(v).is_some());
    voices.sort_by_key(|v| rank(v));
    if voices.is_empty() {
        return toast("Trình duyệt này chưa có giọng đọc tiếng Trung. Hãy thử Microsoft Edge.");
    }
    synth.cancel();
    speak(text.to_string(), voices);
}

/// Đọc bằng giọng đầu danh sách; giọng nào hỏng thì chuyển sang giọng kế.
fn speak(text: String, mut voices: Vec<web_sys::SpeechSynthesisVoice>) {
    if voices.is_empty() {
        return toast("Các giọng đọc tiếng Trung trên trình duyệt này đang lỗi. Hãy thử mở trang bằng Microsoft Edge.");
    }
    let voice = voices.remove(0);
    let (Ok(synth), Ok(u)) = (win().speech_synthesis(), web_sys::SpeechSynthesisUtterance::new_with_text(&text)) else { return };
    u.set_voice(Some(&voice));
    u.set_lang(&voice.lang());
    u.set_rate(0.8);
    let failed = Closure::once_into_js(move |e: JsValue| {
        // "interrupted" và "canceled" là do người dùng bấm nghe từ khác.
        if !matches!(get_str(&e, "error").as_deref(), Some("interrupted" | "canceled")) { speak(text, voices); }
    });
    u.set_onerror(Some(failed.unchecked_ref()));
    synth.speak(&u);
}

/// Chuyển tiến trình của bản JavaScript trước đây sang định dạng mới, một lần.
fn migrate() {
    const OLD: &str = "hoc-tieng-trung:guest";
    let Some(map) = load(OLD).and_then(|t| js_sys::JSON::parse(&t).ok()) else { return };
    let mut p = load("hoc:progress:guest").map(|t| hoc_core::progress::Progress::decode(&t)).unwrap_or_default();
    let mut old = hoc_core::progress::Progress::default();
    for e in js_sys::Object::entries(map.unchecked_ref()).iter() {
        let num = |k: &str| get(&e, k).and_then(|v| v.as_f64()).map(|v| v.to_string()).unwrap_or_default();
        if let (Some(zh), Some(r)) = (get_str(&e, "0"), hoc_core::progress::Rec::decode(&format!("{},{},{}", num("1/level"), num("1/due"), num("1/t")))) { old.0.insert(zh, r); }
    }
    p.merge(&old);
    if save("hoc:progress:guest", &p.encode()) { forget(OLD); }
}
