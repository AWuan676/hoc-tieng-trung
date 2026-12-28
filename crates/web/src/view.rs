//! HTML của các trang.
use crate::{cloud::Sync, dom::*, learn, pack, pad, plan, route::{self, Route}, state};
use hoc_core::{course::{self, Step, next_step, steps}, progress::TOP, words::{Word, book, fold}};

pub fn icon(name: &str) -> String {
    let d = match name {
        "sound" => "M4 9.5v5h3.5L12 18.5v-13L7.5 9.5zM15.5 9a4 4 0 0 1 0 6M18 6.5a7.8 7.8 0 0 1 0 11",
        "brush" => "M20 4 10.5 13.5M10.5 13.5c-2.6-.6-4.3.7-4.8 3-.3 1.4-1 2.3-2.2 3 3.8.9 8.200-.2 8.500-3.500.1-1-.5-2-1.500-2.500z",
        "close" => "M6 6l12 12M18 6 6 18",
        "back" => "M14.500 5.500 8 12l6.500 6.500",
        "plus" => "M12 5v14M5 12h14",
        "minus" => "M5 12h14",
        "next" => "M9.500 5.500 16 12l-6.500 6.500",
        "play" => "M8 5.500v13l11-6.500z",
        "pause" => "M8.500 6v12M15.500 6v12",
        "check" => "M5 12.500l4.500 4.500L19 7.500",
        "again" => "M5 12a7 7 0 1 0 2.300-5.200M5 4.500V8.500h4",
        "out" => "M10 5.500H5.500v13h13V14M13.500 5h5.500v5.500M19 5l-8 8",
        "note" => "M9 18V6l10-2v11.500M9 18a2.500 2.500 0 1 1-5 0 2.500 2.500 0 0 1 5 0zM19 15.500a2.500 2.500 0 1 1-5 0 2.500 2.500 0 0 1 5 0z",
        "prev" => "M18 6v12l-9-6zM6.500 6v12",
        "skip" => "M6 6v12l9-6zM17.500 6v12",
        "mic" => "M12 4a2.500 2.500 0 0 1 2.500 2.500v5a2.500 2.500 0 0 1-5 0v-5A2.500 2.500 0 0 1 12 4zM6.500 11.500a5.500 5.500 0 0 0 11 0M12 17v3M9 20h6",
        "cards" => "M8 4.500h11.500V17H8zM4.500 8v11.500H16",
        "quiz" => "M4.500 6.500h2M4.500 12h2M4.500 17.500h2M10 6.500h9.500M10 12h9.500M10 17.500h9.500",
        _ => "",
    };
    format!(r#"<svg class="ico" viewBox="0 0 24 24" aria-hidden="true"><path d="{d}"/></svg>"#)
}
pub fn zh(t: &str) -> String {
    format!(r#"<span class="zh" lang="zh-CN">{t}</span>"#)
}
/// Từ có màu theo thanh điệu: mỗi thanh một màu, giống nhau ở mọi trang.
pub fn toned(w: &Word) -> String {
    let inner: String = w.zh.chars().zip(w.tone.chars()).map(|(c, t)| format!(r#"<span class="t{t}">{c}</span>"#)).collect();
    zh(&inner)
}
const TONES: &str = r#"<p class="tones" aria-label="Màu theo thanh điệu"><span class="t1">Thanh 1</span><span class="t2">Thanh 2</span><span class="t3">Thanh 3</span><span class="t4">Thanh 4</span><span class="t0">Thanh nhẹ</span></p>"#;
/// Sắc khoáng của bài `n`: năm màu thay nhau, bài nào giữ màu bài đó ở mọi nơi.
pub fn pigment(n: usize) -> usize { (book().lesson(n).no - 1) % 5 }
/// Đầu trang: một khúc tranh thật nhuộm sắc của trang.
pub fn banner(t: usize, inner: &str) -> String {
    format!(r#"<header class="banner"><img src="{}" alt=""><div class="wrap">{inner}</div></header>"#, tile(t))
}
/// Bọc các cụm chữ Hán trong câu tiếng Việt để hiện đúng phông.
pub fn mixed(t: &str) -> String {
    let han = |c: char| ('\u{3400}'..='\u{9fff}').contains(&c);
    let (mut out, mut run) = (String::new(), String::new());
    for c in t.chars() {
        // Dấu ba chấm giữa hai chữ Hán thuộc về mẫu câu.
        if han(c) || (c == '…' && !run.is_empty()) { run.push(c); continue; }
        if !run.is_empty() { out += &zh(&std::mem::take(&mut run)); }
        out.push(c);
    }
    if !run.is_empty() { out += &zh(&run); }
    out
}
pub fn tile(n: usize) -> String {
    format!("assets/scroll-{n:02}.webp")
}
/// Tấm tranh ứng với bài `n`.
pub fn tile_of(n: usize) -> usize {
    let (l, vol) = (book().lesson(n), book().volume(book().lesson(n).book));
    ((l.no as f64 - 0.76) * 15.0 / vol.count() as f64) as usize % 15 + 1
}
pub fn wide() -> bool {
    win().match_media("(min-width: 901px)").ok().flatten().is_some_and(|m| m.matches())
}

pub fn header() {
    let r = route::current();
    let here = match r { Route::Home => "home", Route::Roadmap => "roadmap", Route::Lessons | Route::Lesson(_) | Route::Step(..) | Route::Mock(_) => "lessons", Route::Plan => "plan", Route::Books => "books", Route::Admin => "admin", Route::Review => "review", Route::Search => "search", _ => "" };
    each("[data-nav]", |_, el| {
        let _ = if el.get_attribute("data-nav").as_deref() == Some(here) { el.set_attribute("aria-current", "page") } else { el.remove_attribute("aria-current") };
    });
    let due = state::due().len();
    text("#due", &if due > 0 { due.to_string() } else { String::new() });
    let late = plan::late();
    text("#late", &if late > 0 { format!("trễ {late}") } else { String::new() });
    let open = q("#account details[open]").is_some();
    html("#account", &match state::user() {
        None => r#"<button class="btn line" data-act="login">Đăng nhập Google</button>"#.to_string(),
        Some(u) => {
            let name = if u.name.is_empty() { "Tài khoản" } else { u.name.split_whitespace().last().unwrap_or("Tài khoản") };
            let (status, extra) = match state::sync_state() {
                Sync::Saving => ("Đang đồng bộ", ""),
                Sync::Offline => ("Chưa gửi được lên tài khoản. Tiến trình vẫn còn trên máy này và sẽ tự gửi lại.", ""),
                Sync::Expired => ("Phiên đăng nhập đã hết hạn.", r#"<button class="btn main" data-act="login">Đăng nhập lại</button>"#),
                _ => ("Tiến trình đã lưu vào tài khoản", ""),
            };
            format!(r##"<details {}><summary class="btn line">{}</summary><div class="menu"><p class="mail">{}</p><p>{status}</p>{extra}<a class="btn" href="#/tien-trinh">Chọn hoặc xóa tiến trình</a><button class="btn" data-act="logout">Đăng xuất</button></div></details>"##,
                if open { "open" } else { "" }, escape(name), escape(&u.email))
        }
    });
}

fn volumes(here: usize) -> String {
    (1..=3).map(|v| format!(r#"<button class="{}" data-act="book" data-arg="{v}" aria-pressed="{}">HSK {v}</button>"#, if v == here { "on" } else { "" }, v == here)).collect()
}
pub fn home() -> String {
    let b = book();
    let v = state::volume();
    let vol = b.volume(v);
    let count = vol.clone().count();
    let next = state::next_lesson();
    let done = vol.clone().filter(|n| state::complete(*n)).count();
    let due = state::due().len();
    let review = if due > 0 { format!(r##"<a class="btn line" href="#/on-tap/the">Ôn {due} từ đến hạn</a>"##) } else { r##"<a class="btn line" href="#/bai">Xem các bài</a>"##.to_string() };
    let intro = match plan::today() {
        None => format!("<h1><span>Xong trọn HSK {v}!</span></h1><p>Cả bức tranh đã lên màu. Làm đề thi thử để biết mình đứng ở đâu.</p><div class=\"row\"><a class=\"btn gold\" href=\"#/thi/{v}\">Thi thử HSK {v}{}</a>{review}</div>", icon("next")),
        Some(t) => {
            let l = b.lesson(t.lesson);
            let step = steps(t.lesson)[t.step].name();
            let go = format!(r##"<a class="btn gold" href="#/bai/{}/buoc/{}">{} {}</a>"##, t.lesson, t.step + 1, if state::done(t.lesson) == 0 && l.no == 1 { "Bắt đầu học" } else { "Học tiếp" }, icon("next"));
            match t.due {
                Some(d) => { let (text, bad) = plan::left(d); format!(r##"<h1><span>Bài {}:</span> <span>{step}</span></h1><p>{}. Làm xong bước này để kịp hạn.</p><p class="deadline {}"><b>{text}</b><span>{}: hết {}</span></p><div class="row">{go}{}</div>"##, l.no, l.name, if bad { "bad" } else { "" }, if steps(t.lesson)[t.step].is_homework() { "Hạn nộp bài tập" } else { "Hạn học xong bài" }, plan::day_name(d), plan::delay_button("btn line") + if bad { "" } else { &review }) }
                None => format!(r##"<h1><span>Học theo sách,</span> <span>mỗi bài thêm</span> <span>một đoạn màu</span></h1><p>Nghe, đọc, ngữ pháp, viết chữ, rồi làm bài tập. Đạt bài tập mới mở bài sau, tranh <em>Thiên Lý Giang Sơn</em> hiện màu tới đó.</p><div class="row"><a class="btn gold" href="#/lich">Đặt lịch học{}</a>{go2}</div>"##, icon("next"), go2 = go.replace("btn gold", "btn line")),
            }
        }
    };
    // Mỗi bức trướng treo trên tấm tranh ứng với vị trí của bài.
    let mut hangs: Vec<String> = vec![String::new(); 16];
    for n in vol.clone() {
        let l = b.lesson(n);
        let at = (l.no - 1) as f64 * 15.0 / count as f64 + 0.24;
        let p = learn::percent(n);
        hangs[at as usize + 1] += &format!(r##"<a class="hang{}{}" data-pig="{}" style="left:{:.1}%" href="#/bai/{n}" draggable="false"><span class="rod"></span><span class="paper">{}<b>{}</b><small>Bài {}{}</small><i style="--f:{p:.3}"></i></span><span class="rod"></span></a>"##,
            if Some(n) == next { " now" } else { "" }, if p >= 1.0 { " full" } else { "" }, pigment(n), at.fract() * 100.0, zh(l.key), l.name, l.no, if state::unlocked(n) { format!(", {:.0}%", p * 100.0) } else { ", chưa mở".into() });
    }
    let tiles: String = hangs.iter().enumerate().map(|(i, h)| {
        let lazy = if i > 1 { r#"loading="lazy""# } else { "" };
        format!(r#"<div class="tile"><img class="ink" src="assets/ink-{i:02}.webp" alt="" draggable="false" {lazy}><img class="colour" src="{}" alt="" draggable="false" {lazy}><span class="mist"></span>{h}</div>"#, tile(i))
    }).collect();
    let map: String = vol.map(|n| { let l = b.lesson(n); format!(r#"<button data-act="jump" data-arg="{}" style="--i:{};--n:{count}" aria-label="Đến bài {}: {}"><span>{} {}</span></button>"#, l.no, l.no - 1, l.no, l.name, l.no, l.name) }).collect();
    format!(r##"<section class="home">
      <div class="strip" id="strip" tabindex="0" aria-label="Tranh cuộn {count} bài học HSK {v}">
        <div class="intro"><div class="volumes" role="group" aria-label="Chọn quyển">{}</div>{intro}<p class="tally"><b>{done}</b> / {count} bài đã xong, <b>{}</b> từ đã nhớ. <a href="#/lo-trinh">Xem lộ trình chi tiết</a>{}</p></div>{tiles}
      </div>
      <nav class="map" aria-label="Bản đồ các bài">{map}<span id="lens"></span></nav></section>"##, volumes(v), state::total(), if done == 0 { r##"<br>Đã học trước rồi? <a href="#/tien-trinh">Chọn chỗ đang học</a>"## } else { "" })
}

/// Thời lượng nói gọn: `35 phút`, `2 giờ`, `3,5 giờ`.
pub fn long(minutes: u32) -> String {
    if minutes < 60 { return format!("{minutes} phút"); }
    let half = (minutes as f64 / 30.0).round() as u32;
    if half % 2 == 0 { format!("{} giờ", half / 2) } else { format!("{},5 giờ", half / 2) }
}
/// Lộ trình chi tiết: mỗi bài gồm mấy buổi, bao lâu, bao nhiêu từ, chép bao nhiêu, làm bao nhiêu câu, test ra sao.
pub fn roadmap_page() -> String {
    let v = state::volume();
    let b = book();
    let next = state::next_lesson();
    let loads: Vec<(usize, course::Load)> = b.volume(v).map(|n| (n, course::load(n))).collect();
    let sum = |f: fn(&course::Load) -> usize| loads.iter().map(|l| f(&l.1)).sum::<usize>();
    let minutes = sum(|l| l.minutes as usize) as u32;
    let rows: String = loads.iter().map(|(n, load)| {
        let (n, l, done) = (*n, b.lesson(*n), state::done(*n));
        let open = state::unlocked(n);
        let all = steps(n);
        let at = next_step(n, done).filter(|_| open);
        let parts: Vec<_> = course::sessions(n).into_iter().enumerate().map(|(k, r)| {
            let full = r.clone().all(|i| done & (1 << i) != 0);
            let kind = match all[r.start] { Step::Warm | Step::Text(_) => "sach", Step::Grammar => "nghi", Step::Workbook => "bai", _ => "vo" };
            (k, r.clone(), full, at.is_some_and(|i| r.contains(&i)), kind)
        }).collect();
        let bar: String = parts.iter().map(|(k, _, full, now, kind)| format!(r#"<i class="{kind}{}{}" style="flex-grow:{}">{}</i>"#, if *full { " full" } else { "" }, if *now { " now" } else { "" }, load.sessions[*k].0, if *full { icon("check") } else { (k + 1).to_string() })).collect();
        let list: String = parts.iter().map(|(k, r, full, now, kind)| {
            let work: String = load.sessions[*k].1.iter().zip(r.clone()).map(|(w, i)| format!("<li{}>{}</li>", if done & (1 << i) != 0 { r#" class="done""# } else { "" }, mixed(w))).collect();
            let go = if *now { format!(r##"<a class="btn main" href="#/bai/{n}/buoc/{}">Học buổi này</a>"##, at.unwrap_or(r.start) + 1) } else if *full { r#"<span class="chip ok">Đã xong</span>"#.into() } else { String::new() };
            format!(r#"<li class="{kind}{}"><div><b>Buổi {}</b><small>Khoảng {}</small><small>{}</small></div><ul>{work}</ul>{go}</li>"#, if *now { " now" } else { "" }, k + 1, long(load.sessions[*k].0), learn::page_words(n, r.clone()))
        }).collect();
        let fact = |x: String, unit: &str| format!("<span><b>{x}</b>{unit}</span>");
        let facts = [fact(load.sessions.len().to_string(), "buổi"), fact(long(load.minutes).replace(" giờ", ""), "giờ học"), fact(load.words.to_string(), "từ mới"), fact(load.copies.to_string(), "lượt chép"), fact(load.questions.to_string(), "câu bài tập"), fact(format!("{}/{}", load.pass, load.test), "để đạt test")].concat();
        format!(r##"<li class="chang{}"><details {}><summary><span class="chang-chu">{}</span><span class="chang-ten"><b>{}</b><small>Bài {}{}</small>{}</span><span class="chang-so">{facts}</span><span class="chang-vach" aria-hidden="true">{bar}</span></summary><ol class="chang-buoi">{list}</ol><p class="chang-them"><a class="btn" href="#/bai/{n}">Mở bài {}</a></p></details></li>"##,
            if Some(n) == next { " now" } else { "" }, if Some(n) == next { "open" } else { "" }, zh(l.key), l.name, l.no, if open { "" } else { ", mở khi xong bài trước" }, plan::chip(n), l.no)
    }).collect();
    let pace = match state::plan(v) {
        Some(p) => format!("Theo lịch của bạn, {} ngày một bài, mỗi ngày học khoảng <b>{}</b>.", p.pace, long(((minutes / loads.len() as u32 / p.pace) as f64 / 5.0).ceil() as u32 * 5)),
        None => r##"Bạn chưa đặt lịch. <a href="#/lich">Đặt lịch học</a> để biết mỗi ngày cần bao lâu."##.into(),
    };
    let head = banner(9, &format!(r#"<div class="volumes" role="group" aria-label="Chọn quyển">{}</div><h1>Lộ trình HSK {v}</h1>"#, volumes(v)));
    format!(r##"{head}<section class="lo-trinh"><div class="wrap">
        <p class="lead">Cả quyển có {} bài, chia thành <b>{} buổi</b>, khoảng <b>{}</b>. Bạn sẽ học {} từ mới, chép {} lượt vào vở, làm {} câu bài tập và {} bài test. {pace}</p>
        <p class="chu-giai"><span class="sach">Học theo sách</span><span class="nghi">Ngữ pháp, viết chữ</span><span class="bai">Sách bài tập</span><span class="vo">Viết vở và test</span></p>
        <ol class="cac-chang">{rows}</ol><p class="hint">Số giờ là ước lượng cho người mới học, bạn có thể nhanh hoặc chậm hơn.</p></div></section>"##,
        loads.len(), sum(|l| l.sessions.len()), long(minutes / 60 * 60), sum(|l| l.words), sum(|l| l.copies), sum(|l| l.questions), loads.len())
}

pub fn lessons() -> String {
    let b = book();
    let v = state::volume();
    let next = state::next_lesson();
    let rows: String = b.volume(v).map(|n| {
        let (l, p) = (b.lesson(n), learn::percent(n));
        let t = tile_of(n);
        format!(r##"<li><a class="band {}" data-pig="{}" href="#/bai/{n}" style="--p:{:.3}"><img class="ink" src="assets/ink-{t:02}.webp" alt="" loading="lazy"><img class="colour" src="{}" alt="" loading="lazy">
          <span class="band-key">{}</span><span class="band-text"><b>{}</b><small>Bài {}, {} từ</small>{}</span><i style="--f:{p:.3}"></i></a></li>"##,
            if state::unlocked(n) { "" } else { "locked" }, pigment(n), if Some(n) == next { p.max(0.6) } else { p }, tile(t), zh(l.key), l.name, l.no, l.len, plan::chip(n))
    }).collect();
    let head = banner(5, &format!(r#"<div class="volumes" role="group" aria-label="Chọn quyển">{}</div><h1>HSK {v}</h1><p class="lead">{} bài theo sách New HSK Course {v}. Học xong rồi làm bài tập, đạt mới mở bài sau.</p>"#, volumes(v), b.volume(v).count()));
    format!(r##"{head}<div class="wrap page">{}<ol class="bands">{rows}</ol>
      <div class="row after"><a class="btn main" href="#/thi/{v}">Đề thi thử HSK {v}</a><a class="btn" href="#/lich">Lịch học</a><a class="btn" href="#/sach">Sách của tôi</a></div></div>"##, plan::banner())
}

pub fn books() -> String {
    let rows: String = (1..=3).map(|v| format!(r#"<li><b>HSK {v}</b><span>{}</span>{}</li>"#, if pack::is_local(v) { "Có sẵn trên máy này" } else if pack::in_library(v) { "Có trong kho riêng, mở là dùng" } else { "Chưa có" }, if pack::is_local(v) { format!(r#"<button class="btn" data-act="detach" data-arg="{v}">Gỡ</button>"#) } else { String::new() })).collect();
    let head = banner(12, r#"<h1>Sách của tôi</h1><p class="lead">Có sách thì mỗi bước tự mở đúng trang và đúng bài nghe. Sách không công khai: chỉ mở được từ file trên máy, hoặc từ kho riêng khi đăng nhập tài khoản được mời.</p>"#);
    format!(r#"{head}<div class="wrap page">
      <ul class="mybooks">{rows}</ul><div class="row"><label class="btn main">Chọn file .hskbook<input type="file" class="pick-pack" accept=".hskbook" multiple></label>{}</div>
      <p class="hint" id="upload" role="status">{}</p></div>"#,
        if pack::is_member() && (1..=3).any(|v| pack::is_local(v) && !pack::in_library(v)) { r#"<button class="btn gold" data-act="upload">Đưa sách vào kho riêng</button>"# } else { "" },
        if state::user().is_none() { "Được mời dùng chung sách? Đăng nhập Google, sách sẽ tự hiện ở đây." } else if pack::is_member() { "Tài khoản này được mở kho riêng." } else { "" })
}

fn cell(w: &Word) -> String {
    let level = state::progress(|p| p.level(w.zh));
    format!(r#"<button class="cell" data-act="pick" data-arg="{}" data-level="{level}">{}<span class="py">{}</span><span class="vi">{}</span></button>"#, w.zh, toned(w), w.py, w.vi)
}
pub fn cells<'a>(words: impl Iterator<Item = &'a Word>) -> String {
    words.map(cell).collect()
}
/// Kết quả tra: mỗi từ một dòng, có đoạn giải thích ngay bên dưới.
fn entry(w: &Word) -> String {
    format!(r#"<button class="cell entry" data-act="pick" data-arg="{0}" data-level="{1}" aria-pressed="false">{2}<span class="gloss"><b>{3}</b> <span class="py">{4}</span></span><span class="note">{5}</span></button>"#,
        w.zh, state::progress(|p| p.level(w.zh)), toned(w), w.vi, w.py, mixed(w.note))
}
const SHEET: &str = r#"<aside class="sheet" id="sheet" aria-live="polite"></aside>"#;

/// Mở phần chi tiết của một từ.
pub fn pick(word: &str) {
    let Some(w) = book().find(word) else { return };
    each(".cell", |_, el| { let _ = el.set_attribute("aria-pressed", if el.get_attribute("data-arg").as_deref() == Some(word) { "true" } else { "false" }); });
    let chars: Vec<char> = w.zh.chars().collect();
    let hv: Vec<&str> = w.hv.split(' ').collect();
    let glyphs: String = chars.iter().enumerate().map(|(i, c)| format!(r#"<figure><svg class="glyph" viewBox="0 0 1024 1024" data-char="{c}" role="img" aria-label="{c}"></svg><figcaption>{}</figcaption></figure>"#,
        if hv.len() == chars.len() { hv[i] } else { "" })).collect();
    let level = state::progress(|p| p.0.get(w.zh).map(|r| r.level));
    let memory = match level { None => "Chưa học".into(), Some(0) => "Cần học lại".into(), Some(l) => format!("Mức nhớ {l}/{TOP}") };
    html("#sheet", &format!(r##"<button class="btn icon shut" data-act="shut" aria-label="Đóng">{}</button>
      <div class="glyphs n{}">{glyphs}</div><h2>{}</h2><p class="read"><span>{}</span> {}</p><p class="note">{}</p>
      <div class="row"><button class="btn main" data-act="say" data-arg="A{}">{}Nghe</button><a class="btn" href="#/bai/{}/viet/{}">{}Tập viết</a>{}</div>
      <div class="eg"><p>{}<button class="btn icon" data-act="say" data-arg="A{}" aria-label="Nghe câu ví dụ">{}</button></p><p>{}</p><p>{}</p></div><p class="memory" data-level="{}">{memory}</p>"##,
        icon("close"), chars.len(), w.vi, w.py, w.hv, mixed(w.note), w.zh, icon("sound"), w.lesson, encode(w.zh), icon("brush"), crate::hanzii::button(w.zh, "Hanzii"),
        zh(w.ex), w.ex, icon("sound"), w.ex_py, w.ex_vi, level.unwrap_or(0)));
    class("#sheet", "open", true);
    pad::play_glyphs(".glyphs svg");
}

pub fn review() -> String {
    let b = book();
    let due = state::due();
    let count = |l: u8| state::progress(|p| b.words.iter().filter(|w| p.level(w.zh) == l).count());
    let max = (1..=TOP).map(count).max().unwrap_or(0).max(1);
    let ladder: String = ["1 ngày", "3 ngày", "7 ngày", "14 ngày", "30 ngày"].iter().enumerate().map(|(i, t)| {
        let c = count(i as u8 + 1);
        format!(r#"<li data-level="{}"><span>{t}</span><i style="--f:{:.3}"></i><b>{c}</b></li>"#, i + 1, c as f64 / max as f64)
    }).collect();
    let head = if due.is_empty() {
        let (title, body) = if state::total() == 0 { ("Chưa có từ nào cần ôn", "Học một bài trước, từ đến hạn sẽ tự xuất hiện ở đây.") } else { ("Hôm nay ôn đủ rồi", "Từ đã nhớ sẽ quay lại đúng lúc bạn sắp quên.") };
        let link = state::next_lesson().map(|n| format!(r##"<a class="btn main" href="#/bai/{n}">Học tiếp bài {}{}</a>"##, book().lesson(n).no, icon("next"))).unwrap_or_default();
        format!("<h1>{title}</h1><p class=\"lead\">{body}</p><div class=\"row\">{link}</div>")
    } else {
        format!(r##"<h1>{} từ cần ôn</h1><p class="lead">Ôn đúng lúc sắp quên giúp nhớ lâu hơn học lại từ đầu.</p><div class="row"><a class="btn main" href="#/on-tap/the">Ôn ngay{}</a></div>"##, due.len(), icon("next"))
    };
    format!(r#"{}<div class="wrap page"><section class="ladder"><div><h2>Trí nhớ của bạn</h2><p>Số từ theo khoảng cách tới lần ôn kế tiếp.</p></div><ol>{ladder}</ol></section>
      {}</div>"#, banner(9, &head), if due.is_empty() { String::new() } else { format!(r#"<div class="browse"><div class="cells">{}</div>{SHEET}</div>"#, cells(due.into_iter())) })
}

pub fn search() -> String {
    format!(r#"<header class="banner"><img src="assets/scroll-07.webp" alt=""><div class="wrap"><h1>Tra từ</h1><label class="lead" for="q">Gõ chữ Hán, pinyin, âm Hán Việt hoặc nghĩa, không cần dấu.</label>
      <input id="q" type="search" autocomplete="off" placeholder="hoc sinh, xuesheng, 学生">
      <div class="row"><button class="btn gold" id="hz-tra" data-act="hanzii-q">Tra trên Hanzii</button><button class="btn line" data-act="hanzii" data-arg="">Dịch câu</button></div></div></header><div class="wrap page"><div class="found"><p id="found" role="status"></p>{TONES}</div><div class="browse"><div class="cells" id="hits"></div>{SHEET}</div></div>"#)
}
pub fn filter() {
    use wasm_bindgen::JsCast;
    thread_local!(static INDEX: Vec<String> = book().words.iter().map(|w| ["", w.zh, w.py, w.hv, w.vi].map(|s| fold(&nfd(s))).join("|")).collect());
    let Some(value) = qh("#q").and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok()).map(|e| fold(&nfd(&e.value()))) else { return };
    // Khớp đầu từ được xếp trước.
    let (mut head, mut rest) = (vec![], vec![]);
    INDEX.with(|ix| for (w, hay) in book().words.iter().zip(ix) {
        if hay.contains(&format!("|{value}")) { head.push(w) } else if hay.contains(&value) { rest.push(w) }
    });
    head.append(&mut rest);
    text("#found", &if head.is_empty() { "Không có từ này trong HSK 1 tới 3. Bấm Tra trên Hanzii để tìm trong từ điển lớn.".into() } else { format!("{} từ", head.len()) });
    // Chưa gõ gì thì bày các từ như kệ sách; gõ rồi thì hiện kèm giải thích.
    class("#hits", "list", !value.is_empty());
    let shown = head.into_iter().take(if value.is_empty() { 120 } else { 40 });
    html("#hits", &if value.is_empty() { cells(shown) } else { shown.map(entry).collect() });
}
