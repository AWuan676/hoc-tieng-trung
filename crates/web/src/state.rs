//! Tiến trình đang dùng và chủ của nó (khách, hoặc tài khoản Google).
use crate::{cloud::{self, Sync, User}, dom::*, route, view};
use hoc_core::{course::{self, Plan}, habit::{self, Fire, Settings, Streak}, progress::Progress, words::{Word, book}};
use std::cell::RefCell;

struct State {
    progress: Progress,
    user: Option<User>,
    sync: Sync,
}
thread_local!(static S: RefCell<State> = RefCell::new(State { progress: Progress::default(), user: None, sync: Sync::Idle }));

fn key(user: &Option<User>) -> String {
    format!("hoc:progress:{}", user.as_ref().map_or("guest", |u| &u.uid))
}
fn read(user: &Option<User>) -> Progress {
    load(&key(user)).map(|t| Progress::decode(&t)).unwrap_or_default()
}
fn store(s: &State) -> bool {
    save(&key(&s.user), &s.progress.encode())
}

pub fn start() {
    let user = cloud::enabled().then(cloud::restore).flatten();
    S.with_borrow_mut(|s| { s.progress = read(&user); s.user = user; });
}
pub fn reload() {
    S.with_borrow_mut(|s| s.progress = read(&s.user));
}
pub fn progress<R>(f: impl FnOnce(&Progress) -> R) -> R {
    S.with_borrow(|s| f(&s.progress))
}
pub fn user() -> Option<User> {
    S.with_borrow(|s| s.user.clone())
}
pub fn sync_state() -> Sync {
    S.with_borrow(|s| s.sync)
}
pub fn set_sync(sync: Sync) {
    S.with_borrow_mut(|s| s.sync = sync);
    view::header();
}
fn change(f: impl FnOnce(&mut Progress)) {
    let stored = S.with_borrow_mut(|s| { f(&mut s.progress); store(s) });
    if !stored { toast("Trình duyệt không cho lưu dữ liệu, tiến trình sẽ mất khi đóng trang."); }
    view::header();
    if user().is_some() { cloud::sync_soon(); }
}
/// Gộp những gì Lão Gà Khô vừa đổi giúp: lịch, cài đặt, chỗ đang học, điểm chấm ảnh. `true` nếu có đổi thật.
pub fn take_patch(text: &str) -> bool {
    let patch = Progress::decode(text);
    if patch.is_empty() || progress(|p| patch.newer_than(p).is_empty()) { return false; }
    change(|p| p.merge(&patch));
    // Lão đặt chỗ ở quyển khác thì trang mở theo quyển đó.
    if let Some(v) = patch.note(hoc_core::place::HERE).and_then(|v| v.parse().ok()).filter(|v| (1..=3).contains(v)) { set_volume(v); }
    true
}
/// Sửa nhiều mục một lúc rồi lưu và đồng bộ.
pub fn edit<R>(f: impl FnOnce(&mut Progress) -> R) -> R {
    let mut out = None;
    change(|p| out = Some(f(p)));
    out.expect("change luôn gọi hàm")
}
/// Múi giờ của máy, tính bằng mili giây.
pub fn zone() -> f64 { -js_sys::Date::new_0().get_timezone_offset() * 60_000.0 }
/// Vừa học xong một việc: giữ lửa cho hôm nay. Mốc đẹp thì ăn mừng.
fn study(f: impl FnOnce(&mut Progress)) {
    let mut lit = None;
    change(|p| { f(p); lit = habit::touch(p, now(), zone()); });
    if let Some(n) = lit { if settings().streak { crate::teacher::kindled(n); } }
}
pub fn settings() -> Settings { progress(Settings::of) }
pub fn set_settings(s: Settings) { set_note(habit::SETTINGS, &s.encode()); }
pub fn streak() -> (Streak, Fire, i64) { let today = habit::day(now(), zone()); let s = progress(|p| habit::streak(p, zone())); (s, s.fire(today), today) }
pub fn mark(zh: &str, remembered: bool) {
    study(|p| { p.mark(zh, remembered, now()); });
}
/// Ghi nhận câu làm đúng hay sai của từ `zh`, để Lão Gà Khô biết chỗ hay nhầm.
pub fn answered(zh: &str, ok: bool) {
    if !zh.is_empty() && (!ok || progress(|p| hoc_core::teacher::mistakes(p).iter().any(|m| m.0.zh == zh))) { change(|p| hoc_core::teacher::note_answer(p, zh, ok, now())); }
}
pub fn note(key: &str) -> Option<String> {
    progress(|p| p.note(key).map(str::to_string))
}
pub fn set_note(key: &str, text: &str) {
    if note(key).as_deref() == Some(text) { return; }
    if habit::is_study(key) { study(|p| p.set_note(key, text, now())) } else { change(|p| p.set_note(key, text, now())) }
}

/// Các bước đã xong của bài `n`, mỗi bit một bước.
pub fn done(n: usize) -> u32 {
    note(&format!("@s{n}")).and_then(|s| s.parse().ok()).unwrap_or(0)
}
pub fn finish(n: usize, step: usize) {
    set_note(&format!("@s{n}"), &(done(n) | 1 << step).to_string());
}
pub fn complete(n: usize) -> bool {
    course::next_step(n, done(n)).is_none()
}
/// Bài mở khi bài liền trước trong cùng quyển đã xong cả bài tập.
pub fn unlocked(n: usize) -> bool {
    *book().volume(book().lesson(n).book).start() == n || complete(n - 1)
}
/// Tên gọi bài đang học, để soạn sẵn câu xin đề: “HSK 1 bài 5”.
pub fn here_name() -> String { next_lesson().map_or(format!("HSK {}", volume()), |n| { let l = book().lesson(n); format!("HSK {} bài {}", l.book, l.no) }) }
/// Quyển đang học.
pub fn volume() -> usize {
    load("hoc:book").and_then(|b| b.parse().ok()).filter(|b| (1..=3).contains(b)).unwrap_or(1)
}
pub fn set_volume(v: usize) { save("hoc:book", &v.to_string()); }
/// Bài đang học trong quyển hiện tại; `None` khi xong cả quyển.
pub fn next_lesson() -> Option<usize> {
    book().volume(volume()).find(|n| !complete(*n))
}
pub fn plan(v: usize) -> Option<Plan> {
    note(&format!("@plan{v}")).and_then(|s| Plan::decode(&s)).filter(|p| book().volume(v).contains(&p.first))
}
/// Hạn học xong và hạn nộp bài tập của bài `n`.
pub fn due_dates(n: usize) -> Option<(f64, f64)> {
    plan(book().lesson(n).book).map(|p| p.due(n))
}
/// Gộp bản trên mây vào máy, trả về phần mây còn thiếu.
pub fn absorb(uid: &str, remote: &Progress) -> Progress {
    let (changed, missing) = S.with_borrow_mut(|s| {
        if s.user.as_ref().is_none_or(|u| u.uid != uid) { return (false, Progress::default()); }
        let before = s.progress.clone();
        s.progress.merge(remote);
        store(s);
        (before != s.progress, s.progress.newer_than(remote))
    });
    if changed { route::refresh(); }
    missing
}
pub fn signed_in(user: User) {
    crate::wipe::forget();
    S.with_borrow_mut(|s| {
        // Phần đã học trước khi đăng nhập được gộp vào tài khoản.
        let guest = read(&None);
        s.user = Some(user);
        s.progress = read(&s.user);
        s.progress.merge(&guest);
        if store(s) { forget(&key(&None)); }
    });
    route::refresh();
    cloud::sync();
    crate::pack::open_library();
}
pub fn signed_out() {
    crate::wipe::forget();
    S.with_borrow_mut(|s| { s.user = None; s.sync = Sync::Idle; s.progress = read(&None); });
    route::refresh();
}

pub fn total() -> usize {
    progress(|p| book().words.iter().filter(|w| p.known(w.zh)).count())
}
pub fn due() -> Vec<&'static Word> {
    let t = now();
    progress(|p| book().words.iter().filter(|w| p.due(w.zh, t)).collect())
}
