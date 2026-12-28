//! Lịch học và deadline: tính hạn, thúc giục, nhắc trên trình duyệt, xuất lịch.
use crate::{dom::*, pack, route, state, view::icon};
use hoc_core::{course::{DAY, Plan, next_step, steps}, words::book};
use js_sys::Date;
use wasm_bindgen::{JsCast, JsValue, prelude::*};
use web_sys::{Notification, NotificationPermission};

fn date(t: f64) -> Date { Date::new(&JsValue::from_f64(t)) }
pub fn midnight(t: f64) -> f64 { let d = date(t); d.set_hours(0); d.set_minutes(0); d.set_seconds(0); d.set_milliseconds(0); d.get_time() }
pub fn day_name(t: f64) -> String {
    let d = date(t);
    let w = ["Chủ nhật", "Thứ hai", "Thứ ba", "Thứ tư", "Thứ năm", "Thứ sáu", "Thứ bảy"][d.get_day() as usize % 7];
    format!("{w}, {}/{}", d.get_date(), d.get_month() + 1)
}
/// Còn bao lâu tới hạn, hoặc trễ bao lâu.
pub fn left(due: f64) -> (String, bool) {
    let days = ((midnight(due) - midnight(now())) / DAY).round() as i64;
    if due < now() { return (format!("Trễ {} ngày", (-days).max(1)), true); }
    (match days { 0 => { let h = ((due - now()) / 3_600_000.0).floor(); if h >= 1.0 { format!("Hôm nay, còn {h} giờ") } else { "Hôm nay, còn chưa tới 1 giờ".into() } } 1 => "Ngày mai".into(), d => format!("Còn {d} ngày") }, false)
}

pub struct Task { pub lesson: usize, pub step: usize, pub due: Option<f64> }
/// Việc phải làm tiếp theo trong quyển đang học.
pub fn today() -> Option<Task> {
    let n = state::next_lesson()?;
    let step = next_step(n, state::done(n))?;
    let due = state::due_dates(n).map(|(study, home)| if steps(n)[step].is_homework() { home } else { study });
    Some(Task { lesson: n, step, due })
}
/// Số bài đã quá hạn nộp mà chưa xong.
pub fn late() -> usize {
    book().volume(state::volume()).filter(|n| !state::complete(*n) && state::due_dates(*n).is_some_and(|d| d.1 < now())).count()
}
pub fn chip(n: usize) -> String {
    if state::complete(n) { return r#"<span class="chip ok">Đã xong</span>"#.into(); }
    let Some((study, home)) = state::due_dates(n) else { return String::new() };
    let study_done = next_step(n, state::done(n)).is_some_and(|i| steps(n)[i].is_homework());
    let (text, bad) = left(if study_done { home } else { study });
    format!(r#"<span class="chip {}">{} {}</span>"#, if bad { "bad" } else { "" }, if study_done { "Hạn bài tập:" } else { "Hạn học:" }, text)
}
/// Dải thúc giục khi trễ hạn hoặc hạn là hôm nay.
pub fn banner() -> String {
    let Some(t) = today() else { return String::new() };
    let Some(due) = t.due else { return String::new() };
    let (text, bad) = left(due);
    if !bad && midnight(due) != midnight(now()) { return String::new(); }
    let l = book().lesson(t.lesson);
    let n = late();
    format!(r##"<div class="urge {}" role="status"><p><b>{text}.</b> Bài {}: {} chưa xong bước {}.{}</p><a class="btn" href="#/bai/{}/buoc/{}">Làm ngay{}</a>{}</div>"##,
        if bad { "bad" } else { "" }, l.no, l.name, steps(t.lesson)[t.step].name(), if n > 1 { format!(" Có {n} bài đang trễ.") } else { String::new() }, t.lesson, t.step + 1, icon("next"),
        delay_button("btn"))
}

/// Lịch sử xin dời của quyển `v`: số lần, tổng số ngày, số ngày của lần cuối (0 là không rút lại được nữa).
fn delays(v: usize) -> (u32, f64, f64) {
    let s = state::note(&format!("@xin{v}")).unwrap_or_default();
    let mut p = s.split(',').map(|x| x.parse::<f64>().unwrap_or(0.0));
    (p.next().unwrap_or(0.0) as u32, p.next().unwrap_or(0.0), p.next().unwrap_or(0.0))
}
/// Nút xin dời hạn: mở ra vài lựa chọn, mỗi lựa chọn ghi luôn hạn mới.
pub fn delay_button(style: &str) -> String {
    let Some(due) = today().and_then(|t| t.due) else { return String::new() };
    let picks: String = [(1, "1 ngày"), (2, "2 ngày"), (3, "3 ngày"), (7, "1 tuần")].iter().map(|(d, name)|
        format!(r#"<button type="button" class="btn" data-act="delay" data-arg="{d}"><b>{name}</b><small>tới {}</small></button>"#, day_name(due + Plan::shift(due, midnight(now()), *d) * DAY))).collect();
    format!(r#"<details class="delay"><summary class="{style}">Xin dời hạn</summary><div class="days">{picks}</div></details>"#)
}
pub fn delay(days: u32) {
    let v = state::volume();
    let (Some(p), Some(due)) = (state::plan(v), today().and_then(|t| t.due)) else { return };
    let by = Plan::shift(due, midnight(now()), days);
    let (times, total, _) = delays(v);
    state::set_note(&format!("@plan{v}"), &Plan { day0: p.day0 + by * DAY, ..p }.encode());
    state::set_note(&format!("@xin{v}"), &format!("{},{},{by}", times + 1, total + by));
    route::redraw();
    toast(&format!("Đã dời. Hạn mới: hết {}. Các bài sau dời theo.", day_name(due + by * DAY)));
}
/// Rút lại lần dời vừa rồi, phòng khi bấm nhầm.
pub fn undelay() {
    let v = state::volume();
    let (times, total, last) = delays(v);
    let Some(p) = state::plan(v).filter(|_| last > 0.0) else { return };
    state::set_note(&format!("@plan{v}"), &Plan { day0: p.day0 - last * DAY, ..p }.encode());
    state::set_note(&format!("@xin{v}"), &format!("{},{},0", times.saturating_sub(1), total - last));
    route::redraw();
    toast("Đã trả hạn về như trước.");
}

pub fn page() -> String {
    let v = state::volume();
    let plan = state::plan(v);
    let vol = book().volume(v);
    let (pace, hour) = plan.map_or((3, 20), |p| (p.pace, p.hour));
    let next = state::next_lesson();
    let left_count = next.map_or(0, |n| vol.end() - n + 1);
    let paces: String = [(1, "Mỗi ngày một bài", "Rất gấp, khoảng 2 giờ mỗi ngày"), (2, "2 ngày một bài", "Một ngày học, một ngày bài tập"), (3, "3 ngày một bài", "Vừa sức với người đi học, đi làm"), (4, "4 ngày một bài", "Thong thả"), (7, "Mỗi tuần một bài", "Theo nhịp lớp học")].iter().map(|(d, a, b)|
        format!(r#"<label class="pace"><input type="radio" name="pace" value="{d}" {}><span><b>{a}</b><small>{b}. Xong {left_count} bài trong {} ngày</small></span></label>"#, if *d == pace { "checked" } else { "" }, left_count * *d as usize)).collect();
    let hours: String = (6..=23).map(|h| format!(r#"<option value="{h}" {}>{h} giờ</option>"#, if h == hour { "selected" } else { "" })).collect();
    let rows: String = vol.map(|n| {
        let l = book().lesson(n);
        let when = state::due_dates(n).map_or(String::new(), |(a, b)| format!("<span>Học xong: {}</span><span>Nộp bài tập: {}</span>", day_name(a), day_name(b)));
        format!(r#"<li class="{}"><b>Bài {}</b><span>{}</span>{when}{}</li>"#, if Some(n) == next { "now" } else { "" }, l.no, l.name, chip(n))
    }).collect();
    let (times, total, last) = delays(v);
    let asked = if plan.is_none() { String::new() } else {
        format!(r#"<section class="asked"><h2>Bận quá thì xin dời</h2><p>{}</p><div class="row">{}{}</div></section>"#,
            if times == 0 { "Hạn đang học và mọi bài sau cùng lùi lại. Chưa xin lần nào.".to_string() } else { format!("Đã xin {times} lần, tổng cộng {total} ngày.") },
            delay_button("btn gold"), if last > 0.0 { r#"<button type="button" class="btn" data-act="undelay">Rút lại lần vừa rồi</button>"# } else { "" })
    };
    let granted = Notification::permission() == NotificationPermission::Granted;
    let head = crate::view::banner(3, &format!(r#"<h1>Lịch học HSK {v}</h1><p class="lead">Mỗi bài có hai hạn: học xong bài trong sách, rồi làm xong sách bài tập và bài chấm điểm. Bài sau chỉ mở khi bài trước đạt.</p>"#));
    format!(r##"{head}<div class="wrap page">
      <form class="plan" id="plan"><fieldset><legend>Nhịp học</legend>{paces}</fieldset>
        <label class="hour" for="hour">Giờ nhắc mỗi ngày <select id="hour">{hours}</select></label>
        <div class="row"><button type="button" class="btn main" data-act="plan">{}</button>{}</div></form>
      {asked}{}</div>"##,
        if plan.is_some() { "Tính lại hạn từ hôm nay" } else { "Bắt đầu từ hôm nay" },
        if plan.is_some() { format!(r#"<button type="button" class="btn" data-act="ics">Tải lịch nhắc cho điện thoại</button>{}"#, if granted { r#"<span class="ok">Đã bật nhắc trên trình duyệt</span>"# } else { r#"<button type="button" class="btn" data-act="notify">Bật nhắc trên trình duyệt</button>"# }) } else { String::new() },
        if plan.is_some() { format!(r#"<ol class="dates">{rows}</ol>"#) } else { String::new() })
}

/// Đặt hoặc dời lịch: bài đang học trở thành bài đầu, tính từ hôm nay.
pub fn save_plan() {
    let v = state::volume();
    let Some(first) = state::next_lesson() else { return toast("Bạn đã học xong quyển này.") };
    let pace = q("input[name=pace]:checked").and_then(|e| get_str(&e, "value")).and_then(|s| s.parse().ok()).unwrap_or(3);
    let hour = q("#hour").and_then(|e| get_str(&e, "value")).and_then(|s| s.parse().ok()).unwrap_or(20);
    state::set_note(&format!("@plan{v}"), &Plan { day0: midnight(now()), first, pace, hour }.encode());
    if delays(v).0 > 0 { state::set_note(&format!("@xin{v}"), "0,0,0"); }
    toast("Đã đặt hạn cho từng bài. Bắt đầu thôi!");
    html("#app", &page());
}

pub fn calendar() {
    let v = state::volume();
    let Some(p) = state::plan(v) else { return };
    let stamp = |t: f64, h: u32| { let d = date(t); format!("{:04}{:02}{:02}T{:02}0000", d.get_full_year(), d.get_month() + 1, d.get_date(), h) };
    let mut out = String::from("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//hoc-tieng-trung//VI\r\n");
    for n in book().volume(v).filter(|n| *n >= p.first && !state::complete(*n)) {
        let (l, (study, home)) = (book().lesson(n), p.due(n));
        for (kind, t, what) in [("hoc", study, "Hạn học xong"), ("bt", home, "Hạn nộp bài tập")] {
            out += &format!("BEGIN:VEVENT\r\nUID:hsk{v}-{n}-{kind}@hoc-tieng-trung\r\nDTSTAMP:{0}\r\nDTSTART:{0}\r\nDURATION:PT1H\r\nSUMMARY:{what}: HSK {v} bài {1}\\, {2}\r\nURL:https://awuan676.github.io/hoc-tieng-trung/#/bai/{n}\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nDESCRIPTION:{what} HSK {v} bài {1}\r\nTRIGGER:PT0M\r\nEND:VALARM\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nDESCRIPTION:Còn một ngày: HSK {v} bài {1}\r\nTRIGGER:-P1D\r\nEND:VALARM\r\nEND:VEVENT\r\n", stamp(t, p.hour), l.no, l.name.replace(',', "\\,"));
        }
    }
    pack::download(&format!("lich-hsk-{v}.ics"), "text/calendar", &(out + "END:VCALENDAR\r\n"));
    toast("Mở file vừa tải trên điện thoại hoặc Google Calendar để nhận nhắc.");
}
pub fn ask() {
    let Ok(p) = Notification::request_permission() else { return toast("Trình duyệt này không hỗ trợ nhắc.") };
    wasm_bindgen_futures::spawn_local(async move {
        let ok = wasm_bindgen_futures::JsFuture::from(p).await.is_ok_and(|v| v.as_string().as_deref() == Some("granted"));
        toast(if ok { "Đã bật. Trang sẽ nhắc bạn mỗi ngày khi trình duyệt đang mở." } else { "Trình duyệt chưa cho phép nhắc. Bạn có thể tải lịch nhắc cho điện thoại." });
        if route::current() == route::Route::Plan { html("#app", &page()); }
    });
}
/// Mỗi phút xem đã tới giờ nhắc chưa; mỗi ngày nhắc một lần, trễ hạn thì nhắc ngay.
pub fn watch() {
    let tick = Closure::<dyn FnMut()>::new(|| {
        let (Some(p), Some(t)) = (state::plan(state::volume()), today()) else { return };
        let Some(due) = t.due else { return };
        let today = midnight(now()).to_string();
        if Notification::permission() != NotificationPermission::Granted || load("hoc:nhac").as_deref() == Some(&today) { return; }
        let (text, bad) = left(due);
        if !bad && date(now()).get_hours() < p.hour { return; }
        let l = book().lesson(t.lesson);
        if Notification::new(&format!("{text}: HSK {} bài {}, {}. Làm bước {} nhé!", l.book, l.no, l.name, steps(t.lesson)[t.step].name())).is_ok() { save("hoc:nhac", &today); }
    });
    let _ = win().set_interval_with_callback_and_timeout_and_arguments_0(tick.as_ref().unchecked_ref(), 60_000);
    tick.forget();
}
