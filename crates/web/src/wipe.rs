//! Trang xóa tiến trình: chọn phạm vi, chọn phần, hỏi lại một lần, và hoàn tác được khi chưa tải lại trang.
use crate::{dom::*, state, view::icon};
use hoc_core::{progress::Progress, wipe::{self, PARTS, Part, Scope}, words::book};
use std::cell::{Cell, RefCell};

thread_local! {
    static SCOPE: Cell<Scope> = const { Cell::new(Scope::Lesson(0)) };
    static PICKED: Cell<[bool; 4]> = const { Cell::new([false; 4]) };
    /// Bản trước khi xóa, những khóa đã xóa, và lời kể lại.
    static UNDO: RefCell<Option<(Progress, Vec<String>, String)>> = const { RefCell::new(None) };
}
fn label(part: Part) -> (&'static str, &'static str, &'static str) {
    match part {
        Part::Words => ("Từ đã học", "Mức nhớ, lịch ôn và sổ từ hay sai", "từ"),
        Part::Steps => ("Bước đã xong", "Các bước, các buổi và chữ đã tập viết. Bài sau có thể khóa lại", "bước"),
        Part::Work => ("Bài tập và điểm", "Đáp án sách bài tập, vở, điểm test và điểm thi thử", "mục"),
        Part::Plan => ("Lịch học", "Lịch hạn và những lần xin dời hạn của cả quyển", "lịch"),
    }
}
fn place(s: Scope) -> String {
    match s { Scope::All => "cả ba quyển".into(), Scope::Book(v) => format!("HSK {v}"), Scope::Lesson(n) => { let l = book().lesson(n); format!("HSK {} bài {}: {}", l.book, l.no, l.name) } }
}
/// Bài nào còn gì để xóa.
fn lessons() -> Vec<usize> { state::progress(|p| (1..=book().lessons.len()).filter(|n| PARTS.iter().any(|x| wipe::count(p, Scope::Lesson(*n), *x) > 0)).collect()) }
fn scope() -> Scope { match SCOPE.get() { Scope::Lesson(0) => Scope::Book(state::volume()), s => s } }
fn counts(s: Scope) -> [usize; 4] { state::progress(|p| PARTS.map(|x| wipe::count(p, s, x))) }
fn chosen() -> Vec<usize> { let (c, p) = (counts(scope()), PICKED.get()); (0..4).filter(|i| p[*i] && c[*i] > 0).collect() }
/// Kể ra những gì sắp xóa: “12 từ đã học, 2 bước đã xong”.
fn list(s: Scope, parts: &[usize]) -> String { let c = counts(s); parts.iter().map(|i| match PARTS[*i] { Part::Words => format!("{} từ đã học", c[*i]), Part::Steps => format!("{} bước đã xong", c[*i]), Part::Work => format!("{} mục bài tập và điểm", c[*i]), Part::Plan => "lịch học".into() }).collect::<Vec<_>>().join(", ") }

pub fn page() -> String {
    let (s, c, picked) = (scope(), counts(scope()), PICKED.get());
    let at = |x: Scope, name: &str, arg: String| format!(r#"<button class="btn" data-act="wipe-at" data-arg="{arg}" aria-pressed="{}">{name}</button>"#, s == x);
    let one: String = lessons().into_iter().map(|n| format!(r#"<option value="{n}"{}>{}</option>"#, if s == Scope::Lesson(n) { " selected" } else { "" }, place(Scope::Lesson(n)))).collect();
    let rows: String = PARTS.iter().enumerate().map(|(i, x)| {
        let (name, what, unit) = label(*x);
        let whole = *x == Part::Plan && matches!(s, Scope::Lesson(_));
        format!(r#"<li><label class="xoa-muc{}"><input type="checkbox" class="xoa-chon" value="{i}"{}{}><span><b>{name}</b><small>{}</small></span><em>{}</em></label></li>"#,
            if c[i] == 0 { " trong" } else { "" }, if picked[i] && c[i] > 0 { " checked" } else { "" }, if c[i] == 0 { " disabled" } else { "" }, if whole { "Lịch đặt cho cả quyển, chọn cả quyển để xóa" } else { what }, if c[i] == 0 { "Không có".into() } else { format!("{} {unit}", c[i]) })
    }).collect();
    let undo = UNDO.with_borrow(|u| u.as_ref().map(|u| format!(r#"<div class="xoa-lai" role="status"><p>{}</p><button class="btn" data-act="wipe-undo">{}Hoàn tác</button></div>"#, u.2, icon("again")))).unwrap_or_default();
    let ready = chosen();
    format!(r##"<div class="wrap page xoa" id="xoa"><h1>Xóa tiến trình</h1><p class="lead">Chọn chỗ cần xóa rồi chọn phần cần xóa. Những phần khác giữ nguyên.{}</p>{undo}
        <h2>Xóa ở đâu</h2><div class="row">{}{}{}{}<select id="xoa-bai" class="btn" aria-label="Chọn một bài"><option value="">Một bài</option>{one}</select></div>
        <h2>Xóa phần nào</h2><ul class="xoa-list">{rows}</ul>
        <div class="row"><button class="btn xoa-nut" data-act="wipe-ask"{}>{}</button></div>
        <dialog id="xoa-hoi"></dialog></div>"##,
        if state::user().is_some() { " Xóa ở đây thì các máy khác dùng tài khoản này cũng xóa theo." } else { "" },
        at(Scope::Book(1), "HSK 1", "b1".into()), at(Scope::Book(2), "HSK 2", "b2".into()), at(Scope::Book(3), "HSK 3", "b3".into()), at(Scope::All, "Tất cả", "all".into()),
        if ready.is_empty() { " disabled" } else { "" }, if ready.is_empty() { "Chọn phần cần xóa".into() } else { format!("Xóa {}", list(s, &ready)) })
}
fn draw() { if q("#xoa").is_some() { html("#app", &page()); } }
pub fn at(arg: &str) {
    let s = match arg { "all" => Scope::All, _ => match (arg.strip_prefix('b').and_then(|v| v.parse().ok()), arg.parse()) { (Some(v), _) => Scope::Book(v), (_, Ok(n)) => Scope::Lesson(n), _ => return } };
    SCOPE.set(s);
    PICKED.set([false; 4]);
    draw();
}
pub fn pick(i: usize, on: bool) { let mut p = PICKED.get(); if let Some(x) = p.get_mut(i) { *x = on; } PICKED.set(p); draw(); focus(&format!(".xoa-chon[value='{i}']")); }
pub fn ask() {
    let (s, parts) = (scope(), chosen());
    if parts.is_empty() { return; }
    html("#xoa-hoi", &format!(r#"<h2>Xóa ở {}?</h2><p>Sẽ xóa: <b>{}</b>. Bạn hoàn tác được cho tới khi đóng hoặc tải lại trang.</p><div class="row"><button class="btn xoa-nut" data-act="wipe-go">Xóa</button><button class="btn" data-act="wipe-no">Giữ lại</button></div>"#, place(s), list(s, &parts)));
    if let Some(d) = q("#xoa-hoi") { if let Some(f) = method(&d, "showModal") { let _ = f.call0(&d); } }
    focus("#xoa-hoi [data-act=wipe-no]");
}
pub fn no() { if let Some(d) = q("#xoa-hoi") { if let Some(f) = method(&d, "close") { let _ = f.call0(&d); } } }
pub fn go() {
    let (s, picks) = (scope(), chosen());
    no();
    if picks.is_empty() { return; }
    let told = format!("Đã xóa {} ở {}.", list(s, &picks), place(s));
    let parts: Vec<Part> = picks.iter().map(|i| PARTS[*i]).collect();
    let old = state::progress(|p| p.clone());
    let keys = state::edit(|p| wipe::wipe(p, s, &parts, now()));
    UNDO.replace(Some((old, keys, told)));
    PICKED.set([false; 4]);
    draw();
    focus("[data-act=wipe-undo]");
}
pub fn undo() {
    let Some((old, keys, _)) = UNDO.take() else { return };
    state::edit(|p| p.restore(&keys, &old, now()));
    draw();
    toast("Đã lấy lại phần vừa xóa.");
}
/// Đổi tài khoản thì không được hoàn tác bằng dữ liệu của người khác.
pub fn forget() { UNDO.take(); SCOPE.set(Scope::Lesson(0)); PICKED.set([false; 4]); }
