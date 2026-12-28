//! Âm thanh của trang: tiếng bấm, đúng sai, lật trang, và nhạc nền. File lấy từ Pixabay, xem `web/sound/NGUON.txt`.
//! Nhạc tự nhỏ đi khi đang nghe bài, đọc mẫu hay thu giọng.
use crate::{dom::*, pack, view::{icon, mixed}};
use std::{cell::{Cell, RefCell}, collections::HashMap};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{AudioBuffer, AudioContext, HtmlMediaElement, Response};

/// Tên tiếng và độ to; các file gốc to nhỏ rất khác nhau.
const FX: [(&str, f32); 9] = [("bam", 0.9), ("nhe", 0.35), ("lat", 0.45), ("dung", 0.2), ("sai", 0.22), ("xong", 0.7), ("tin", 0.4), ("kiem", 0.1), ("gian", 0.16)];
const TUNES: [(&str, &str); 5] = [("nhac1", "Khúc cổ truyền"), ("nhac2", "Tương tri"), ("nhac3", "Gợn sóng"), ("nhac4", "Sáo trúc và đàn tranh"), ("nhac5", "Trong rừng trúc")];
/// Video do chính kênh của ca sĩ, hãng đĩa hay đài đăng; phát bằng trình phát của YouTube.
const HOT: [(&str, &str, &str); 13] = [
    ("OanYq6hfzJ8", "一眼万年", "Lâm Tuấn Kiệt"), ("MISqtaNt1vg", "愿与愁", "Lâm Tuấn Kiệt"), ("nnKQvDRAQ7c", "慢性病", "Châu Thâm, Tiết Chi Khiêm"), ("ML_WXeWqoLM", "One Last Run", "Mã Gia Kỳ"),
    ("YacpC7sUXMM", "甲乙丙丁", "Lý Giai Vi"), ("MmYc8MOq1Lg", "天龙八部之宿敌", "Hứa Tung"), ("6XZ6ap8zrsg", "模特", "Lý Vinh Hạo"), ("U80QtTTLxRQ", "白日梦醒", "Trần Tiểu Xuân"), ("0MdNbLmuGsU", "谢谢一辈子", "Thành Long"),
    ("XaN3kUz4KSw", "演员", "Tiết Chi Khiêm"), ("goeaas36-Vw", "失心", "Trương Chân Nguyên"), ("2eqgpUM4OSQ", "百年好合", "Từ Giai Oánh"), ("DYptgVvkVLQ", "晴天", "Châu Kiệt Luân"),
];
const HOT_FROM: &str = "Có mặt trên bảng xếp hạng QQ Music và KKBOX ngày 27 và 28/12/2026.";
const CLASSIC: [(&str, &str, &str); 6] = [
    ("bu7nU9Mhpyo", "告白气球", "Châu Kiệt Luân"), ("Z8Mqw0b9ADs", "青花瓷", "Châu Kiệt Luân"), ("T4SimnaiktU", "光年之外", "Đặng Tử Kỳ"),
    ("2StwV7gdWpc", "在这座城市遗失了你", "Accusefive"), ("xoH29SM3e8I", "知否知否", "Úc Khả Duy, Hồ Hạ"), ("mz40F_p-2k8", "陈情令", "Nhạc phim Trần Tình Lệnh"),
];
#[derive(Clone)]
struct Taste { fx: bool, volume: f64, /** Rỗng là tắt; `nhac1`…, `rieng`, hoặc `yt:<mã video>`. */ tune: String }
thread_local! {
    static CTX: RefCell<Option<AudioContext>> = const { RefCell::new(None) };
    static BANK: RefCell<HashMap<&'static str, AudioBuffer>> = RefCell::default();
    static TASTE: RefCell<Option<Taste>> = const { RefCell::new(None) };
    static LAST: Cell<f64> = const { Cell::new(0.0) };
    static WATCH: Cell<bool> = const { Cell::new(false) };
    static MIC: Cell<bool> = const { Cell::new(false) };
    /// YouTube đang bị tạm dừng vì có tiếng bài học.
    static HUSHED: Cell<bool> = const { Cell::new(false) };
    /// Người học tự bấm dừng.
    static PAUSED: Cell<bool> = const { Cell::new(false) };
    static MINE: RefCell<Option<String>> = const { RefCell::new(None) };
}
const KEY: &str = "hoc:tieng";
fn taste() -> Taste {
    TASTE.with_borrow_mut(|t| t.get_or_insert_with(|| { let s = load(KEY).unwrap_or_default(); let mut f = s.splitn(3, '|'); let fx = f.next() != Some("0"); Taste { fx, volume: f.next().and_then(|v| v.parse().ok()).unwrap_or(0.4), tune: f.next().unwrap_or("").into() } }).clone())
}
fn set(change: impl FnOnce(&mut Taste)) { let mut t = taste(); change(&mut t); save(KEY, &format!("{}|{:.2}|{}", t.fx as u8, t.volume, t.tune)); TASTE.replace(Some(t)); }

// ---------- Tiếng ngắn ----------
/// Trình duyệt chỉ cho phát tiếng sau khi người dùng chạm vào trang.
pub fn unlock() {
    if CTX.with_borrow(|c| c.is_some()) { return; }
    let Ok(ctx) = AudioContext::new() else { return };
    CTX.replace(Some(ctx.clone()));
    for (name, _) in FX {
        let ctx = ctx.clone();
        spawn_local(async move {
            let _ = async {
                let r: Response = JsFuture::from(win().fetch_with_str(&format!("sound/{name}.mp3"))).await?.unchecked_into();
                let data: js_sys::ArrayBuffer = JsFuture::from(r.array_buffer()?).await?.unchecked_into();
                let b: AudioBuffer = JsFuture::from(ctx.decode_audio_data(&data)?).await?.unchecked_into();
                BANK.with_borrow_mut(|m| m.insert(name, b));
                Ok::<(), JsValue>(())
            }.await;
        });
    }
    // Nhạc đã chọn lần trước thì phát tiếp; YouTube thì đợi bấm.
    let t = taste().tune;
    if !t.is_empty() && !t.starts_with("yt:") { tune(&t); }
}
pub fn fx(name: &str) {
    if !taste().fx || MIC.get() { return; }
    // Hai tiếng dính liền nhau nghe rất gắt; tiếng bấm nhường cho tiếng có nghĩa.
    let t = now();
    if matches!(name, "bam" | "nhe") && t - LAST.get() < 70.0 { return; }
    LAST.set(t);
    let (Some(ctx), Some(b)) = (CTX.with_borrow(|c| c.clone()), BANK.with_borrow(|m| m.get(name).cloned())) else { return };
    let _ = ctx.resume();
    let _ = (|| {
        let (s, g) = (ctx.create_buffer_source()?, ctx.create_gain()?);
        s.set_buffer(Some(&b));
        // Lệch cao độ chút xíu để bấm liên tục không nghe như máy.
        s.playback_rate().set_value(if matches!(name, "bam" | "nhe" | "lat" | "kiem") { 0.95 + 0.1 * js_sys::Math::random() as f32 } else { 1.0 });
        g.gain().set_value(FX.iter().find(|f| f.0 == name).map_or(0.3, |f| f.1));
        s.connect_with_audio_node(&g)?;
        g.connect_with_audio_node(&ctx.destination())?;
        s.start()
    })();
}
/// Tiếng ứng với thứ vừa bấm; nút phát âm thanh hay chấm bài đã có tiếng riêng.
pub fn tap(el: &web_sys::Element) {
    let act = el.get_attribute("data-act").unwrap_or_default();
    match act.as_str() {
        "say" | "listen" | "ear" | "line" | "toggle-play" | "read" | "mean" | "dictate" | "play" | "talk" | "again" | "aloud" | "word" | "mark" | "choose" | "check" | "pair" | "reply" | "run" | "yes" | "no" | "know" | "hear-done" => {}
        "part" | "flip" | "reveal" => fx("lat"),
        _ if el.tag_name() == "A" => fx("nhe"),
        _ => fx("bam"),
    }
}
pub fn mic(on: bool) { MIC.set(on); mix(); }

// ---------- Nhạc nền ----------
fn player() -> Option<HtmlMediaElement> { q("#nhac")?.dyn_into().ok() }
fn busy() -> bool {
    let on = |s: &str| q(s).and_then(|e| e.dyn_into::<HtmlMediaElement>().ok()).is_some_and(|a| !a.paused() && !a.ended());
    MIC.get() || on("#voice") || on("#clip") || win().speech_synthesis().is_ok_and(|s| s.speaking())
}
/// Chỉnh độ to theo việc đang làm, đổi từ từ cho êm.
fn mix() {
    let quiet = busy();
    if let Some(a) = player() { let (goal, at) = (if quiet { 0.0 } else { taste().volume }, a.volume()); let _ = a.set_volume((at + (goal - at) * if quiet { 0.6 } else { 0.18 }).clamp(0.0, 1.0)); }
    if PAUSED.get() { return; }
    if q("#yt iframe").is_some() && quiet != HUSHED.get() { HUSHED.set(quiet); youtube(if quiet { "pauseVideo" } else { "playVideo" }); }
}
fn youtube(act: &str) { youtube_raw(&format!(r#"{{"event":"command","func":"{act}","args":""}}"#)); }
fn youtube_raw(said: &str) {
    let Some(w) = q("#yt iframe").and_then(|f| get(&f, "contentWindow")) else { return };
    if let Some(f) = method(&w, "postMessage") { let _ = f.call2(&w, &said.into(), &"https://www.youtube-nocookie.com".into()); }
}
fn watch() {
    if WATCH.replace(true) { return; }
    fn go() { after(180, || { if taste().tune.is_empty() { WATCH.set(false); return; } mix(); go(); }); }
    go();
}
/// Chọn nhạc: tên bài, `rieng` là file của người học, rỗng là tắt.
pub fn tune(name: &str) {
    let name = name.to_string();
    if let Some(a) = player() { let _ = a.pause(); }
    html("#yt", "");
    class("#yt", "on", false);
    HUSHED.set(false);
    PAUSED.set(false);
    set(|t| t.tune = name.clone());
    bar();
    draw();
    if let Some(id) = name.strip_prefix("yt:") {
        let list = id.starts_with("PL") || id.starts_with("OL") || id.starts_with("RD");
        html("#yt", &format!(r#"<iframe src="https://www.youtube-nocookie.com/embed/{}autoplay=1&enablejsapi=1&playsinline=1&rel=0" title="Nhạc trên YouTube" allow="autoplay; encrypted-media; picture-in-picture" referrerpolicy="strict-origin-when-cross-origin" allowfullscreen></iframe><button class="btn icon" data-act="tune" data-arg="" aria-label="Tắt nhạc">{}</button>"#, if list { format!("videoseries?list={id}&") } else { format!("{id}?") }, icon("close")));
        class("#yt", "on", true);
        // Xin YouTube báo khi hết bài hay khi video không phát được.
        for ms in [1200, 3000] { after(ms, || { youtube_raw(r#"{"event":"listening","id":1}"#); youtube_raw(r#"{"event":"command","func":"addEventListener","args":["onError"]}"#); youtube_volume(); }); }
        watch();
    } else if name == "rieng" {
        spawn_local(async { let Some(file) = pack::kept("nhac").await else { toast("Chưa có file nhạc nào của bạn."); return tune(""); }; if let Ok(u) = web_sys::Url::create_object_url_with_blob(&file) { if let Some(old) = MINE.replace(Some(u.clone())) { let _ = web_sys::Url::revoke_object_url(&old); } start(&u); } });
    } else if !name.is_empty() { start(&format!("sound/{name}.mp3")); }
    crate::sage::settle();
}
fn start(src: &str) {
    let Some(a) = player() else { return };
    a.set_src(src);
    a.set_loop(taste().tune == "rieng");
    bar();
    let _ = a.set_volume(0.0);
    if let Ok(p) = a.play() { spawn_local(async move { let _ = JsFuture::from(p).await; }); }
    watch();
}
/// Hết bài thì sang bài kế.
pub fn ended() { skip(1); }
/// Chuyển bài trong danh sách đang nghe; file riêng hay đường dẫn tự dán thì chuyển sang danh sách đang nổi.
pub fn skip(by: isize) {
    let now = taste().tune;
    let go = |i: usize, n: usize| (i as isize + by).rem_euclid(n as isize) as usize;
    if let Some(i) = TUNES.iter().position(|t| t.0 == now) { return tune(TUNES[go(i, TUNES.len())].0); }
    let id = now.strip_prefix("yt:").unwrap_or("");
    for list in [&HOT[..], &CLASSIC[..]] { if let Some(i) = list.iter().position(|h| h.0 == id) { return tune(&format!("yt:{}", list[go(i, list.len())].0)); } }
    tune(&format!("yt:{}", HOT[0].0));
}
pub fn pause() {
    let on = !PAUSED.get();
    PAUSED.set(on);
    if let Some(a) = player() { if taste().tune.starts_with("yt:") {} else if on { let _ = a.pause(); } else { let _ = a.play(); } }
    youtube(if on { "pauseVideo" } else { "playVideo" });
    bar();
}
/// Tin nhắn từ khung YouTube: 0 là hết bài; mã lỗi là video không cho phát ở đây.
pub fn told(e: &web_sys::Event) {
    if get_str(e, "origin").is_none_or(|o| !o.starts_with("https://www.youtube")) { return; }
    let Some(v) = get_str(e, "data").and_then(|d| js_sys::JSON::parse(&d).ok()) else { return };
    let kind = get_str(&v, "event").unwrap_or_default();
    if kind == "infoDelivery" && get(&v, "info/playerState").and_then(|x| x.as_f64()) == Some(0.0) { skip(1); }
    if kind == "onError" { toast("YouTube không cho phát bài này ở đây, chuyển bài khác."); skip(1); }
}
/// Thanh nhỏ trên đầu trang khi có nhạc: tên bài, lùi, dừng, chuyển, tắt.
fn bar() {
    let t = taste().tune;
    let name = if let Some(x) = TUNES.iter().find(|x| x.0 == t) { x.1.to_string() } else if t == "rieng" { "Nhạc của bạn".into() }
        else if let Some(id) = t.strip_prefix("yt:") { HOT.iter().chain(&CLASSIC).find(|h| h.0 == id).map_or("Nhạc từ YouTube".into(), |h| format!("{}<small>{}</small>", mixed(h.1), h.2)) } else { String::new() };
    let on = !name.is_empty() && (player().is_some_and(|a| get_str(&a, "src").is_some_and(|s| !s.is_empty())) || t.starts_with("yt:") || WATCH.get());
    if on {
        let b = |act: &str, arg: &str, i: &str, label: &str| format!(r#"<button class="btn icon" data-act="{act}" data-arg="{arg}" aria-label="{label}">{}</button>"#, icon(i));
        html("#thanh-nhac", &format!(r#"<p role="status">{name}</p>{}{}{}<button class="btn" data-act="tune" data-arg="">Tắt nhạc</button>"#, b("skip", "-1", "prev", "Bài trước"), if PAUSED.get() { b("hold", "", "play", "Phát tiếp") } else { b("hold", "", "pause", "Tạm dừng") }, b("skip", "1", "skip", "Bài sau")));
    } else { html("#thanh-nhac", ""); }
    if let Some(d) = doc().body() { let had = d.class_list().contains("co-nhac"); let _ = d.class_list().toggle_with_force("co-nhac", on); if had != on { crate::desk::resized(); } }
}
pub fn volume(v: f64) { set(|t| t.volume = (v / 100.0).clamp(0.0, 1.0)); if let (Some(a), false) = (player(), busy()) { let _ = a.set_volume(taste().volume); } youtube_volume(); }
fn youtube_volume() { youtube_raw(&format!(r#"{{"event":"command","func":"setVolume","args":[{}]}}"#, (taste().volume * 100.0) as u32)); }
/// Người học thêm file nhạc của mình; file chỉ nằm trên máy này.
pub fn own(file: web_sys::File) {
    spawn_local(async move { if pack::keep("nhac", &file).await { tune("rieng"); } else { toast("Chưa lưu được file nhạc này. Có thể máy đã hết chỗ."); } });
}
/// Dán đường dẫn YouTube: video hoặc danh sách phát.
pub fn paste() {
    let s = q("#yt-link").and_then(|e| get_str(&e, "value")).unwrap_or_default();
    let clean = |t: &str| t.chars().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')).collect::<String>();
    let video = ["v=", "youtu.be/", "/shorts/", "/embed/", "/live/"].iter().find_map(|k| s.split_once(k).map(|x| clean(x.1))).filter(|v| v.len() == 11);
    let list = s.split_once("list=").map(|x| clean(x.1)).filter(|v| v.len() > 11 && (v.starts_with("PL") || v.starts_with("OL")));
    match video.or(list) { Some(id) => tune(&format!("yt:{id}")), None => toast("Đường dẫn này không phải của YouTube. Chép đường dẫn của video rồi dán lại nhé.") }
}

// ---------- Bảng chọn ----------
pub fn button() -> String { format!(r#"<button class="btn icon nut-nhac" data-act="music" aria-label="Âm thanh và nhạc nền">{}</button>"#, icon("note")) }
pub fn toggle() { let on = q("#am-thanh.open").is_none(); if on { draw(); } class("#am-thanh", "open", on); }
pub fn close() { class("#am-thanh", "open", false); }
pub fn flip() { set(|t| t.fx = !t.fx); draw(); fx("dung"); }
fn draw() {
    each(".nut-nhac", |_, el| { let _ = el.class_list().toggle_with_force("dang", !taste().tune.is_empty()); });
    let t = taste();
    let pick = |id: &str, label: &str| format!(r#"<button class="btn" data-act="tune" data-arg="{id}" aria-pressed="{}">{label}</button>"#, t.tune == id);
    let tunes: String = TUNES.iter().map(|x| pick(x.0, &mixed(x.1))).collect();
    let hits = |list: &[(&str, &str, &str)]| -> String { list.iter().map(|h| format!(r#"<li><button data-act="tune" data-arg="yt:{}" aria-pressed="{}">{}<small>{}</small></button></li>"#, h.0, t.tune.strip_prefix("yt:") == Some(h.0), mixed(h.1), h.2)).collect() };
    html("#am-thanh", &format!(r##"<div class="am-dau"><h2>Âm thanh</h2><button class="btn icon" data-act="music" aria-label="Đóng">{}</button></div>
        <button class="gat" data-act="fx" role="switch" aria-checked="{}"><span>Tiếng khi bấm, đúng sai, lật trang</span><i></i></button>
        <label class="am-to">Độ to của nhạc<input type="range" id="am-luong" min="0" max="100" value="{:.0}"></label>
        <h3>Nhạc nền</h3><div class="am-bai">{}{tunes}{}<label class="btn">Chọn file của bạn<input type="file" id="am-file" accept="audio/*"></label></div>
        <h3>Đang nổi nhất</h3><p class="hint">{HOT_FROM}</p><ul class="am-hit">{}</ul><h3>Nghe mãi không chán</h3><ul class="am-hit">{}</ul>
        <div class="am-dan"><input id="yt-link" placeholder="Dán đường dẫn YouTube" aria-label="Đường dẫn YouTube" autocomplete="off"><button class="btn main" data-act="yt">Phát</button></div>
        <p class="hint">Nhạc tự im khi bạn nghe bài hoặc thu giọng.</p>"##, icon("close"), t.fx, t.volume * 100.0, pick("", "Tắt nhạc"), if MINE.with_borrow(|m| m.is_some()) || t.tune == "rieng" { pick("rieng", "Nhạc của bạn") } else { String::new() }, hits(&HOT), hits(&CLASSIC)));
}
