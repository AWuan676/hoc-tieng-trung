//! Tiến trình đang dùng và chủ của nó (khách, hoặc tài khoản Google).
use crate::{cloud::{self, Sync, User}, dom::*, route, view};
use hoc_core::{progress::Progress, words::{Word, book}};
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
pub fn mark(zh: &str, remembered: bool) {
    let stored = S.with_borrow_mut(|s| { s.progress.mark(zh, remembered, now()); store(s) });
    if !stored { toast("Trình duyệt không cho lưu dữ liệu, tiến trình sẽ mất khi đóng trang."); }
    view::header();
    if user().is_some() { cloud::sync_soon(); }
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
}
pub fn signed_out() {
    S.with_borrow_mut(|s| { s.user = None; s.sync = Sync::Idle; s.progress = read(&None); });
    route::refresh();
}

pub fn learned(n: usize) -> usize {
    progress(|p| book().of(n).iter().filter(|w| p.known(w.zh)).count())
}
pub fn total() -> usize {
    progress(|p| book().words.iter().filter(|w| p.known(w.zh)).count())
}
pub fn due() -> Vec<&'static Word> {
    let t = now();
    progress(|p| book().words.iter().filter(|w| p.due(w.zh, t)).collect())
}
/// Bài đầu tiên còn từ chưa nhớ.
pub fn next_lesson() -> Option<usize> {
    (1..=book().lessons.len()).find(|n| learned(*n) < book().lessons[n - 1].len)
}
