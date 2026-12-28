//! Trang tiến trình: đặt chỗ đang học cho người đã học trước, và xóa tiến trình: chọn phạm vi, chọn phần, hỏi lại một lần, và hoàn tác được khi chưa tải lại trang.
use crate::{dom::*, plan, state, view::{self, icon}};
use hoc_core::{course::{sessions, steps}, place as spot, progress::Progress, wipe::{self, PARTS, Part, Scope}, words::book};
use std::cell::{Cell, RefCell};

thread_local! {
    static SCOPE: Cell<Scope> = const { Cell::new(Scope::Lesson(0)) };
    static PICKED: Cell<[bool; 4]> = const { Cell::new([false; 4]) };
    /// Bài và buổi đang chọn để đặt chỗ; `None` là đúng chỗ hiện tại.
    static SPOT: Cell<Option<(usize, usize)>> = const { Cell::new(None) };
    static KNOWN: Cell<bool> = const { Cell::new(true) };
    /// Bản trước khi đổi, những khóa đã đổi, lời kể lại, và quyển đang mở lúc đó.
    static UNDO: RefCell<Option<(Progress, Vec<String>, String, usize)>> = const { RefCell::new(None) };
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

// ---------- Đặt chỗ đang học ----------
fn here() -> (usize, usize) { let v = state::volume(); state::progress(|p| spot::current(p, v)).unwrap_or((*book().volume(v).end(), 0)) }
fn picked_spot() -> (usize, usize) { SPOT.get().unwrap_or_else(here) }
fn session_name(n: usize, k: usize) -> String { let all = steps(n); sessions(n)[k].clone().map(|i| all[i].name()).collect::<Vec<_>>().join(", ") }
fn spot_name((n, k): (usize, usize)) -> String { format!("{}, buổi {}", place(Scope::Lesson(n)), k + 1) }
/// Kể ra những gì sẽ đổi khi đặt chỗ.
fn change_text(at: (usize, usize)) -> String {
    let c = state::progress(|p| spot::preview(p, at.0, KNOWN.get()));
    let mut out = vec![];
    if c.lessons > 0 { out.push(format!("đánh dấu xong {} bài trước đó", c.lessons)); }
    if c.words > 0 { out.push(format!("coi như đã nhớ {} từ", c.words)); }
    if c.undone > 0 { out.push(format!("bỏ dấu đã học của {} bài phía sau", c.undone)); }
    if state::plan(book().lesson(at.0).book).is_some() { out.push("tính lại hạn từ hôm nay".into()); }
    out.join(", ")
}
fn spot_part() -> String {
    let (n, k) = picked_spot();
    let v = book().lesson(n).book;
    let opt = |value: usize, on: bool, name: String| format!(r#"<option value="{value}"{}>{name}</option>"#, if on { " selected" } else { "" });
    let books: String = (1..=3).map(|x| opt(x, x == v, format!("HSK {x}"))).collect();
    let lessons: String = book().volume(v).map(|m| { let l = book().lesson(m); opt(m, m == n, format!("Bài {}: {}", l.no, l.name)) }).collect();
    let rows: String = (0..sessions(n).len()).map(|x| opt(x, x == k, format!("Buổi {}: {}", x + 1, session_name(n, x)))).collect();
    let same = (n, k) == here() && v == state::volume();
    let will = change_text((n, k));
    format!(r##"<section class="cho-hoc"><h2>Đang học tới đâu</h2><p>Đã học trước ở chỗ khác rồi thì chọn đúng bài và buổi, khỏi học lại từ đầu. Hiện tại: <b>{}</b>.</p>
        <div class="cho-chon"><label>Quyển<select id="cho-quyen" class="btn">{books}</select></label><label>Bài<select id="cho-bai" class="btn">{lessons}</select></label><label>Buổi<select id="cho-buoi" class="btn">{rows}</select></label></div>
        <label class="cho-nho"><input type="checkbox" id="cho-tu"{}><span>Coi như đã nhớ từ của các bài trước. Từ sẽ quay lại ôn dần trong hai tuần tới.</span></label>
        <div class="row"><button class="btn main" data-act="spot-ask"{}>{}</button></div>{}</section>"##,
        spot_name(here()), if KNOWN.get() { " checked" } else { "" }, if same { " disabled" } else { "" }, if same { "Bạn đang ở đây".into() } else { format!("Học từ {}, buổi {}", book_lesson(n), k + 1) },
        if same || will.is_empty() { String::new() } else { format!(r#"<p class="hint">Sẽ {will}.</p>"#) })
}
fn book_lesson(n: usize) -> String { let l = book().lesson(n); format!("HSK {} bài {}", l.book, l.no) }
/// Đổi một trong các ô chọn chỗ.
pub fn spot_pick(id: &str, value: &str, on: bool) {
    let (n, k) = picked_spot();
    match (id, value.parse::<usize>()) {
        ("cho-quyen", Ok(v)) if (1..=3).contains(&v) => SPOT.set(Some(state::progress(|p| spot::current(p, v)).unwrap_or((*book().volume(v).start(), 0)))),
        ("cho-bai", Ok(m)) if (1..=book().lessons.len()).contains(&m) => SPOT.set(Some((m, 0))),
        ("cho-buoi", Ok(x)) if x < sessions(n).len() => SPOT.set(Some((n, x))),
        ("cho-tu", _) => { KNOWN.set(on); SPOT.set(Some((n, k))); }
        _ => return,
    }
    draw();
    focus(&format!("#{id}"));
}
pub fn spot_ask() {
    let at = picked_spot();
    let will = change_text(at);
    dialog(&format!(r#"<h2>Học từ {}, buổi {}?</h2><p>{}Bạn hoàn tác được cho tới khi đóng hoặc tải lại trang.</p><div class="row"><button class="btn main" data-act="spot-go">Đặt chỗ này</button><button class="btn" data-act="wipe-no">Để nguyên</button></div>"#, book_lesson(at.0), at.1 + 1, if will.is_empty() { String::new() } else { format!("Sẽ {will}. ") }));
    focus("#xoa-hoi [data-act=spot-go]");
}
pub fn spot_go() {
    let (n, k) = picked_spot();
    no();
    let (old, volume) = (state::progress(|p| p.clone()), state::volume());
    let keys = state::edit(|p| spot::set(p, n, k, KNOWN.get(), now(), plan::midnight(now())));
    state::set_volume(book().lesson(n).book);
    UNDO.replace(Some((old, keys, format!("Đã đặt chỗ học ở {}.", spot_name((n, k))), volume)));
    SPOT.set(None);
    draw();
    view::header();
    win().scroll_to_with_x_and_y(0.0, 0.0);
    focus("#di-hoc");
}
fn dialog(inner: &str) {
    html("#xoa-hoi", inner);
    if let Some(d) = q("#xoa-hoi") { if let Some(f) = method(&d, "showModal") { let _ = f.call0(&d); } }
}

// ---------- Xóa ----------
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
    let (n, k) = here();
    let undo = UNDO.with_borrow(|u| u.as_ref().map(|u| format!(r##"<div class="xoa-lai" role="status"><p>{}</p>{}<button class="btn" data-act="wipe-undo">{}Hoàn tác</button></div>"##, u.2,
        if u.2.starts_with("Đã đặt") { format!(r##"<a class="btn main" id="di-hoc" href="#/bai/{n}/buoc/{}">Học buổi {}{}</a>"##, sessions(n)[k].start + 1, k + 1, icon("next")) } else { String::new() }, icon("again")))).unwrap_or_default();
    let ready = chosen();
    format!(r##"<div class="wrap page xoa" id="xoa"><h1>Tiến trình</h1>{undo}{}
        <section class="xoa-phan"><h2>Xóa tiến trình</h2><p>Chọn chỗ cần xóa rồi chọn phần cần xóa. Những phần khác giữ nguyên.{}</p>
        <h3>Xóa ở đâu</h3><div class="row">{}{}{}{}<select id="xoa-bai" class="btn" aria-label="Chọn một bài"><option value="">Một bài</option>{one}</select></div>
        <h3>Xóa phần nào</h3><ul class="xoa-list">{rows}</ul>
        <div class="row"><button class="btn xoa-nut" data-act="wipe-ask"{}>{}</button></div></section>
        <dialog id="xoa-hoi"></dialog></div>"##, spot_part(),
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
    dialog(&format!(r#"<h2>Xóa ở {}?</h2><p>Sẽ xóa: <b>{}</b>. Bạn hoàn tác được cho tới khi đóng hoặc tải lại trang.</p><div class="row"><button class="btn xoa-nut" data-act="wipe-go">Xóa</button><button class="btn" data-act="wipe-no">Giữ lại</button></div>"#, place(s), list(s, &parts)));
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
    UNDO.replace(Some((old, keys, told, state::volume())));
    SPOT.set(None);
    PICKED.set([false; 4]);
    draw();
    focus("[data-act=wipe-undo]");
}
pub fn undo() {
    let Some((old, keys, _, volume)) = UNDO.take() else { return };
    state::edit(|p| p.restore(&keys, &old, now()));
    state::set_volume(volume);
    SPOT.set(None);
    draw();
    toast("Đã trả lại như trước.");
}
/// Đổi tài khoản thì không được hoàn tác bằng dữ liệu của người khác.
pub fn forget() { UNDO.take(); SPOT.set(None); SCOPE.set(Scope::Lesson(0)); PICKED.set([false; 4]); }
