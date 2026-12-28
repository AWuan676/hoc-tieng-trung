//! Những việc Lão Gà Khô được phép làm thay người học: lịch, cài đặt, chỗ đang học, xóa, mở trang.
//! Mỗi lệnh là một dòng ngắn như `nhip 2`. AI chỉ dịch câu nói thành lệnh; kiểm tra và làm thật nằm ở đây.
use crate::{course::{DAY, Plan, next_step, sessions, steps}, exam::flat, habit::{SETTINGS, Settings}, place, progress::Progress, teacher::{self, midnight}, wipe::{self, PARTS, Part, Scope}, words::book};

#[derive(Clone, PartialEq, Debug)]
pub enum Cmd {
    /// Số ngày cho một bài; đặt lại hạn từ hôm nay.
    Pace(u32), /** Giờ nhắc học. */ Hour(u32), /** Lùi cả lịch, tính bằng ngày; số âm là kéo sớm lại. */ Shift(i32), Unshift, DropPlan,
    /** Mức giao bài, độ dài, mức nhắn tin, streak: chữ cái và mức. */ Level(char, u8),
    /** Bài chung 1 tới 48, và buổi đếm từ 0. */ Place(usize, usize), Wipe(Scope, Vec<Part>), Know(&'static str, bool),
    /** Bài lão giao: dời hạn, hoặc bỏ. */ DelayTask, DropTask, Undo,
    /** Việc của trang web: mở trang, nhạc nền, đổi quyển. */ Web(Web),
}
#[derive(Clone, PartialEq, Debug)]
pub enum Web { Open(String), Music(String), Volume(usize) }

const PAGES: [(&str, &str, &str); 9] = [("trangchu", "#/", "Trang chủ"), ("lotrinh", "#/lo-trinh", "Lộ trình"), ("bai", "#/bai", "Bài học"), ("ontap", "#/on-tap", "Ôn tập"), ("flashcard", "#/on-tap/the", "Flashcard ôn tập"), ("tratu", "#/tra-tu", "Tra từ"), ("sach", "#/sach", "Sách"), ("tientrinh", "#/tien-trinh", "Tiến trình"), ("lao", "#/lao-ga-kho", "Phòng chat của lão")];
impl Web {
    pub fn label(&self) -> String {
        match self {
            Web::Open(p) => PAGES.iter().find(|x| x.1 == p).map(|x| x.2.to_string()).or_else(|| Some(lesson_name(p.strip_prefix("#/bai/")?.parse().ok()?))).unwrap_or_default(),
            Web::Music(k) => match k.as_str() { "bat" => "Bật nhạc nền", "tat" => "Tắt nhạc nền", _ => "Đổi bài nhạc" }.into(),
            Web::Volume(v) => format!("Mở HSK {v}"),
        }
    }
    /// Đường dẫn trên trang, để gửi qua Zalo. Nhạc thì chỉ web làm được.
    pub fn path(&self) -> Option<String> { match self { Web::Open(p) => Some(p.clone()), Web::Volume(_) => Some("#/lo-trinh".into()), _ => None } }
}
pub fn lesson_name(n: usize) -> String { let l = book().lesson(n.clamp(1, book().lessons.len())); format!("HSK {} bài {}", l.book, l.no) }
/// `hsk1.5` thành số bài chung.
fn lesson_at(s: &str) -> Option<usize> { let (v, no) = s.strip_prefix("hsk")?.split_once('.')?; let (v, no) = (v.parse().ok().filter(|v| (1..=3).contains(v))?, no.parse::<usize>().ok()?); book().volume(v).find(|n| book().lesson(*n).no == no) }

impl Cmd {
    pub fn code(&self) -> String {
        let at = |n: usize| { let l = book().lesson(n); format!("hsk{}.{}", l.book, l.no) };
        match self {
            Cmd::Pace(n) => format!("nhip {n}"), Cmd::Hour(h) => format!("gio {h}"), Cmd::Shift(d) => format!("doi_lich {d}"), Cmd::Unshift => "rut_doi".into(), Cmd::DropPlan => "bo_lich".into(),
            Cmd::Level(k, v) => format!("{} {v}", match k { 't' => "giao", 'z' => "dodai", 'k' => "nhan", _ => "streak" }),
            Cmd::Place(n, k) => format!("hoc {} {}", at(*n), k + 1),
            Cmd::Wipe(s, p) => format!("xoa {} {}", match s { Scope::All => "tat_ca".into(), Scope::Book(v) => format!("hsk{v}"), Scope::Lesson(n) => at(*n) }, p.iter().map(|x| match x { Part::Words => "tu", Part::Steps => "buoc", Part::Work => "diem", Part::Plan => "lich" }).collect::<Vec<_>>().join(",")),
            Cmd::Know(w, y) => format!("{} {w}", if *y { "nho" } else { "quen" }),
            Cmd::DelayTask => "doi_bai".into(), Cmd::DropTask => "huy_bai".into(), Cmd::Undo => "hoantac".into(),
            Cmd::Web(Web::Open(p)) => p.strip_prefix("#/bai/").and_then(|n| n.parse().ok()).map(|n| format!("mo {}", at(n))).unwrap_or_else(|| format!("mo {}", PAGES.iter().find(|x| x.1 == p).map_or("trangchu", |x| x.0))),
            Cmd::Web(Web::Music(k)) => format!("nhac {k}"), Cmd::Web(Web::Volume(v)) => format!("quyen {v}"),
        }
    }
    fn read(line: &str) -> Option<Cmd> {
        let f: Vec<&str> = line.split_whitespace().collect();
        let a = f.get(1).copied().unwrap_or("");
        let num = |max: u32| a.parse::<u32>().ok().filter(|n| *n <= max);
        Some(match *f.first()? {
            "nhip" => Cmd::Pace(num(14).filter(|n| *n > 0)?), "gio" => Cmd::Hour(num(23).filter(|h| *h >= 5)?),
            "doi_lich" => Cmd::Shift(a.parse::<i32>().ok().filter(|d| *d != 0 && (-14..=60).contains(d))?), "rut_doi" => Cmd::Unshift, "bo_lich" => Cmd::DropPlan,
            "giao" => Cmd::Level('t', num(3)? as u8), "dodai" => Cmd::Level('z', num(2)? as u8), "nhan" => Cmd::Level('k', num(3)? as u8), "streak" => Cmd::Level('s', num(1)? as u8),
            "hoc" => { let n = lesson_at(a)?; Cmd::Place(n, f.get(2).and_then(|k| k.parse::<usize>().ok()).map_or(0, |k| k.clamp(1, sessions(n).len()) - 1)) }
            "xoa" => {
                let s = if a == "tat_ca" { Scope::All } else if let Some(n) = lesson_at(a) { Scope::Lesson(n) } else { Scope::Book(a.strip_prefix("hsk")?.parse().ok().filter(|v| (1..=3).contains(v))?) };
                let which = f.get(2).copied().unwrap_or("tat_ca");
                let parts: Vec<Part> = PARTS.into_iter().zip(["tu", "buoc", "diem", "lich"]).filter(|(_, k)| which == "tat_ca" || which.split(',').any(|x| x == *k)).map(|x| x.0).collect();
                if parts.is_empty() { return None; }
                Cmd::Wipe(s, parts)
            }
            "nho" | "quen" => Cmd::Know(book().find(a)?.zh, f[0] == "nho"),
            "doi_bai" => Cmd::DelayTask, "huy_bai" => Cmd::DropTask, "hoantac" => Cmd::Undo,
            "mo" => Cmd::Web(Web::Open(lesson_at(a).map(|n| format!("#/bai/{n}")).or_else(|| PAGES.iter().find(|p| p.0 == a).map(|p| p.1.to_string()))?)),
            "nhac" => Cmd::Web(Web::Music(["bat", "tat", "doi"].iter().find(|x| **x == a)?.to_string())),
            "quyen" => Cmd::Web(Web::Volume(num(3).filter(|v| *v > 0)? as usize)),
            _ => return None,
        })
    }
    /// Việc khó lấy lại, hoặc đổi nhiều thứ một lúc: phải hỏi lại người học trước.
    pub fn is_risky(&self) -> bool { matches!(self, Cmd::Place(..) | Cmd::Wipe(..) | Cmd::DropPlan) }
}
/// Đọc các lệnh cách nhau bằng `;`; dòng nào sai thì bỏ dòng đó.
pub fn parse(s: &str) -> Vec<Cmd> { let mut out: Vec<Cmd> = vec![]; for c in s.split([';', '\n']).filter_map(|x| Cmd::read(x.trim())) { if out.len() < 6 && !out.contains(&c) { out.push(c); } } out }
pub fn encode(c: &[Cmd]) -> String { c.iter().map(Cmd::code).collect::<Vec<_>>().join("; ") }

// ---------- Thẻ gắn trong tin của lão ----------
const ASK: &str = "[[HOI:";
const WEB: &str = "[[WEB:";
pub fn ask_tag(c: &[Cmd]) -> String { format!("{ASK}{}]]", encode(c)) }
pub fn web_tag(w: &Web) -> String { format!("{WEB}{}]]", Cmd::Web(w.clone()).code()) }
/// Tách thẻ khỏi tin: phần chữ, việc đang chờ đồng ý, và việc của trang web.
pub fn split(text: &str) -> (String, Vec<Cmd>, Vec<Web>) {
    let (mut rest, mut asks, mut webs) = (text.to_string(), vec![], vec![]);
    for (tag, web) in [(ASK, false), (WEB, true)] {
        while let Some(a) = rest.find(tag) {
            let end = rest[a..].find("]]").map_or(rest.len(), |e| a + e);
            let inner = parse(&rest[a + tag.len()..end]);
            if web { webs.extend(inner.into_iter().filter_map(|c| match c { Cmd::Web(w) => Some(w), _ => None })); } else { asks.extend(inner); }
            rest = format!("{}{}", &rest[..a], rest.get(end + 2..).unwrap_or(""));
        }
    }
    (rest.trim_end().to_string(), asks, webs)
}

// ---------- Ngày tháng ----------
/// “thứ Ba 29/12”.
pub fn day_text(t: f64, zone: f64) -> String {
    let days = ((t + zone) / DAY).floor() as i64;
    let week = ["thứ Năm", "thứ Sáu", "thứ Bảy", "Chủ nhật", "thứ Hai", "thứ Ba", "thứ Tư"][days.rem_euclid(7) as usize];
    // Từ số ngày ra ngày tháng dương lịch, năm bắt đầu từ tháng Ba cho gọn phần nhuận.
    let z = days + 719_468;
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{week} {d}/{m}")
}

// ---------- Lịch ----------
fn done(p: &Progress, n: usize) -> u32 { p.note(&format!("@s{n}")).and_then(|s| s.parse().ok()).unwrap_or(0) }
fn current(p: &Progress, v: usize) -> Option<usize> { book().volume(v).find(|n| next_step(*n, done(p, *n)).is_some()) }
fn plan(p: &Progress, v: usize) -> Option<Plan> { p.note(&format!("@plan{v}")).and_then(Plan::decode).filter(|x| book().volume(v).contains(&x.first)) }
/// Hạn của việc đang làm trong quyển `v`.
pub fn due(p: &Progress, v: usize) -> Option<f64> { let n = current(p, v)?; let (study, home) = plan(p, v)?.due(n); Some(if steps(n)[next_step(n, done(p, n))?].is_homework() { home } else { study }) }
/// Lịch sử xin dời: số lần, tổng số ngày, số ngày của lần cuối.
pub fn shifts(p: &Progress, v: usize) -> (u32, f64, f64) {
    let s = p.note(&format!("@xin{v}")).unwrap_or("").to_string();
    let mut f = s.split(',').map(|x| x.parse::<f64>().unwrap_or(0.0));
    (f.next().unwrap_or(0.0) as u32, f.next().unwrap_or(0.0), f.next().unwrap_or(0.0))
}
/// Đặt lịch cho quyển `v`: bài đang học thành bài đầu, tính từ hôm nay.
pub fn set_plan(p: &mut Progress, v: usize, pace: u32, hour: u32, now: f64, zone: f64) -> Result<Vec<String>, String> {
    let Some(first) = current(p, v) else { return Err(format!("HSK {v} học xong cả rồi, còn gì mà đặt lịch.")) };
    let (k, x) = (format!("@plan{v}"), format!("@xin{v}"));
    p.set_note(&k, &Plan { day0: midnight(now, zone), first, pace, hour }.encode(), now);
    let mut keys = vec![k];
    if shifts(p, v).0 > 0 { p.set_note(&x, "0,0,0", now); keys.push(x); }
    Ok(keys)
}
pub fn shift(p: &mut Progress, v: usize, days: i32, now: f64, zone: f64) -> Result<Vec<String>, String> {
    let (Some(old), Some(due)) = (plan(p, v), due(p, v)) else { return Err("Chưa có lịch thì lấy gì mà dời. Nói lão đặt lịch trước, ví dụ “3 ngày một bài, nhắc 8 giờ tối”.".into()) };
    let by = if days > 0 { Plan::shift(due, midnight(now, zone), days as u32) } else { days as f64 };
    let (times, total, _) = shifts(p, v);
    let (k, x) = (format!("@plan{v}"), format!("@xin{v}"));
    p.set_note(&k, &Plan { day0: old.day0 + by * DAY, ..old }.encode(), now);
    p.set_note(&x, &format!("{},{},{by}", times + u32::from(days > 0), total + by.max(0.0)), now);
    Ok(vec![k, x])
}
pub fn unshift(p: &mut Progress, v: usize, now: f64) -> Result<Vec<String>, String> {
    let (times, total, last) = shifts(p, v);
    let Some(old) = plan(p, v).filter(|_| last != 0.0) else { return Err("Không có lần dời nào gần đây để rút lại.".into()) };
    let (k, x) = (format!("@plan{v}"), format!("@xin{v}"));
    p.set_note(&k, &Plan { day0: old.day0 - last * DAY, ..old }.encode(), now);
    p.set_note(&x, &format!("{},{},0", times.saturating_sub(1), (total - last).max(0.0)), now);
    Ok(vec![k, x])
}
/// Tình hình lịch và cài đặt, để AI dựa vào mà dịch câu nói thành lệnh, và để trả lời khi được hỏi.
pub fn summary(p: &Progress, now: f64, zone: f64) -> String {
    let r = teacher::report(p, now, zone);
    let v = r.volume;
    let mut s = format!("Hôm nay là {}.\n", day_text(now, zone));
    s += &match r.lesson { Some(n) => format!("Đang học {}, việc tiếp theo: {}.\n", lesson_name(n), r.step), None => format!("Đã học xong HSK {v}.\n") };
    s += &match (plan(p, v), due(p, v)) {
        (Some(x), Some(d)) => { let last = *book().volume(v).end(); let (times, total, _) = shifts(p, v); format!("Lịch HSK {v}: {} ngày một bài, nhắc lúc {} giờ. Việc đang làm hạn hết {}{}. Cả quyển xong vào {}.{}\n", x.pace, x.hour, day_text(d, zone), if d < now { ", ĐANG TRỄ" } else { "" }, day_text(x.due(last).1, zone), if times > 0 { format!(" Đã xin dời {times} lần, tổng {total} ngày.") } else { String::new() }) }
        _ => format!("Chưa đặt lịch cho HSK {v}.\n"),
    };
    let z = r.set;
    s + &format!("Cài đặt: lão giao bài mức {}, độ dài bài {}, lão nhắn tin mức {}, streak {}.\n", LEVELS[z.task as usize], SIZES[z.size as usize], TALKS[z.talk as usize], if z.streak { "bật" } else { "tắt" })
}
const LEVELS: [&str; 4] = ["không giao", "ít", "vừa", "nhiều"];
const SIZES: [&str; 3] = ["ngắn", "vừa", "dài"];
const TALKS: [&str; 4] = ["im lặng", "ít", "vừa", "nhiều"];

// ---------- Làm ----------
/// Kể trước điều sẽ xảy ra, cho những lệnh phải hỏi lại.
pub fn preview(c: &Cmd, p: &Progress) -> String {
    match c {
        Cmd::Place(n, k) => {
            let x = place::preview(p, *n, true);
            let mut out = vec![];
            if x.lessons > 0 { out.push(format!("đánh dấu xong {} bài trước đó", x.lessons)); }
            if x.words > 0 { out.push(format!("coi như đã nhớ {} từ", x.words)); }
            if x.undone > 0 { out.push(format!("bỏ dấu đã học của {} bài phía sau", x.undone)); }
            format!("đặt chỗ học ở {}, buổi {}{}", lesson_name(*n), k + 1, if out.is_empty() { String::new() } else { format!(" ({})", out.join(", ")) })
        }
        Cmd::Wipe(s, parts) => {
            let list: Vec<String> = parts.iter().map(|x| (x, wipe::count(p, *s, *x))).filter(|x| x.1 > 0).map(|(x, n)| match x { Part::Words => format!("{n} từ đã học"), Part::Steps => format!("{n} bước đã xong"), Part::Work => format!("{n} mục bài tập và điểm"), Part::Plan => "lịch học".into() }).collect();
            if list.is_empty() { return String::new(); }
            format!("xóa {} ở {}", list.join(", "), match s { Scope::All => "cả ba quyển".into(), Scope::Book(v) => format!("HSK {v}"), Scope::Lesson(n) => lesson_name(*n) })
        }
        Cmd::DropPlan => "bỏ hẳn lịch học, không còn hạn và giờ nhắc".into(),
        _ => String::new(),
    }
}
/// Làm một lệnh trên tiến trình. Trả về câu kể lại và những khóa đã đụng tới, để hoàn tác được.
pub fn apply(c: &Cmd, p: &mut Progress, now: f64, zone: f64) -> Result<(String, Vec<String>), String> {
    let v = teacher::report(p, now, zone).volume;
    let until = |p: &Progress| due(p, v).map_or(String::new(), |d| format!(" Việc đang làm hạn hết {}.", day_text(d, zone)));
    Ok(match c {
        Cmd::Pace(n) => { let hour = plan(p, v).map_or(20, |x| x.hour); let k = set_plan(p, v, *n, hour, now, zone)?; (format!("Lịch mới: {} một bài, nhắc lúc {hour} giờ, tính từ hôm nay.{}", if *n == 1 { "mỗi ngày".into() } else { format!("{n} ngày") }, until(p)), k) }
        Cmd::Hour(h) => match plan(p, v) {
            Some(x) => { let k = format!("@plan{v}"); p.set_note(&k, &Plan { hour: *h, ..x }.encode(), now); (format!("Từ giờ lão nhắc lúc {h} giờ."), vec![k]) }
            None => { let k = set_plan(p, v, 3, *h, now, zone)?; (format!("Lão đặt luôn lịch 3 ngày một bài, nhắc lúc {h} giờ.{}", until(p)), k) }
        },
        Cmd::Shift(d) => { let k = shift(p, v, *d, now, zone)?; (format!("{}{} Các bài sau đi theo.", if *d > 0 { "Đã dời lịch." } else { "Đã kéo lịch sớm lại." }, until(p)), k) }
        Cmd::Unshift => { let k = unshift(p, v, now)?; (format!("Đã trả lịch về như trước lần dời.{}", until(p)), k) }
        Cmd::DropPlan => { let k = vec![format!("@plan{v}"), format!("@xin{v}")]; for x in &k { p.remove(x, now); } (format!("Đã bỏ lịch HSK {v}."), k) }
        Cmd::Level(kind, x) => {
            let mut s = Settings::of(p);
            let said = match kind { 't' => { s.task = *x; format!("Lão giao bài: {}.", LEVELS[*x as usize]) } 'z' => { s.size = *x; format!("Độ dài mỗi bài: {}.", SIZES[*x as usize]) } 'k' => { s.talk = *x; format!("Lão nhắn tin: {}.", TALKS[*x as usize]) } _ => { s.streak = *x == 1; if s.streak { "Đã bật streak.".into() } else { "Đã tắt streak.".into() } } };
            p.set_note(SETTINGS, &s.encode(), now);
            (said, vec![SETTINGS.into()])
        }
        Cmd::Place(n, k) => { let keys = place::set(p, *n, *k, true, now, midnight(now, zone)); (format!("Đã đặt chỗ học ở {}, buổi {}.", lesson_name(*n), k + 1), keys) }
        Cmd::Wipe(s, parts) => { let what = preview(c, p); if what.is_empty() { return Err("Chỗ đó trống trơn, có gì đâu mà xóa.".into()); } let keys = wipe::wipe(p, *s, parts, now); (format!("Đã {what}."), keys) }
        Cmd::Know(w, yes) => { p.mark(w, *yes, now); (if *yes { format!("Đã ghi là nhớ {w}.") } else { format!("Đã đưa {w} vào mục Ôn tập.") }, vec![w.to_string()]) }
        Cmd::DelayTask | Cmd::DropTask | Cmd::Undo | Cmd::Web(_) => return Err(String::new()),
    })
}

// ---------- Hiểu câu nói ----------
fn line(text: &str) -> String { format!(" {} ", flat(text).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")) }
/// Câu này có thể là một lời sai bảo không. Chỉ khi có thì mới tốn một lượt hỏi AI để dịch ra lệnh.
pub fn may_be_command(text: &str) -> bool {
    let t = line(text);
    [" lich ", " lo trinh ", " nhip ", " han ", " deadline ", " doi ", " hoan ", " lui ", " khat ", " nhac ", " gio hoc ", " bao thuc ", " streak ", " chuoi ", " giao bai ", " giao it ", " giao nhieu ", " bot giao ", " it bai ", " nhieu bai ", " nhan it ", " nhan tin ", " nhan nhieu ", " im di ", " im lang ", " dung nhan ", " dung giao ", " dung mang ", " cai dat ", " xoa ", " reset ", " lam lai tu dau ", " hoc lai ", " hoc toi ", " hoc den ", " hoc xong ", " chuyen ", " nhay ", " mo ", " bat ", " tat ", " huy ", " bo bai ", " bo cai ", " bo bot ", " dang giao ", " bai giao ", " ngung ", " dung lai ", " thay doi ", " dieu chinh ", " chinh lai ", " tang ", " giam ", " bo lich ", " hoan tac ", " tra lai ", " nhu cu ", " danh dau ", " da nho ", " quen roi ", " ngay mot bai ", " tuan mot bai ", " cham lai ", " nhanh len ", " gap qua ", " ban qua ", " dat lich ", " qua trang ", " vao trang ", " quyen "].iter().any(|k| t.contains(k))
}
/// Vài câu quen thuộc hiểu được ngay, để hết lượt AI vẫn sai được.
pub fn quick(text: &str) -> Vec<Cmd> {
    let t = line(text);
    let w: Vec<&str> = t.split_whitespace().collect();
    let num = |x: &str| x.parse::<u32>().ok().or_else(|| ["mot", "hai", "ba", "bon", "nam", "sau", "bay"].iter().position(|y| *y == x).map(|i| i as u32 + 1));
    let has = |k: &str| t.contains(k);
    let mut out = vec![];
    if w.len() <= 5 && [" hoan tac ", " tra lai nhu cu ", " nhu cu di "].iter().any(|k| has(k)) { return vec![Cmd::Undo]; }
    if has(" moi ngay mot bai ") || has(" moi ngay 1 bai ") || has(" ngay nao cung mot bai ") { out.push(Cmd::Pace(1)); }
    if has(" moi tuan mot bai ") || has(" moi tuan 1 bai ") || has(" tuan mot bai ") { out.push(Cmd::Pace(7)); }
    for x in w.windows(4) { if let (Some(n), "ngay", "mot" | "1", "bai") = (num(x[0]), x[1], x[2], x[3]) { if (1..=14).contains(&n) && out.is_empty() { out.push(Cmd::Pace(n)); } } }
    if has(" nhac ") && !has(" nhac nen ") {
        for (i, x) in w.iter().enumerate() {
            let next = w.get(i + 1).copied().unwrap_or("");
            // “21h” dính liền thì tách số ra.
            let (n, unit) = match x.strip_suffix('h').and_then(num) { Some(n) => (Some(n), true), None => (num(x), ["gio", "h"].contains(&next)) };
            if let (Some(n), true) = (n, unit) { let n = if n < 12 && (has(" toi ") || has(" chieu ")) { n + 12 } else { n }; if (5..=23).contains(&n) { out.push(Cmd::Hour(n)); } break; }
        }
    }
    if has(" tat streak ") { out.push(Cmd::Level('s', 0)); }
    if has(" bat streak ") { out.push(Cmd::Level('s', 1)); }
    out
}
/// Trả lời cho câu hỏi lại: `Some(true)` là đồng ý.
pub fn verdict(text: &str) -> Option<bool> {
    let t = line(text);
    let w: Vec<&str> = t.split_whitespace().collect();
    if w.is_empty() || w.len() > 5 { return None; }
    let first = w[0];
    if ["khong", "thoi", "khoi", "dung", "ko", "k", "no", "huy"].contains(&first) && !text.to_lowercase().starts_with("đúng") { return Some(false); }
    if ["u", "uh", "um", "uhm", "ok", "oke", "okay", "okie", "duoc", "dc", "co", "yes", "chac", "roi"].contains(&first) || text.to_lowercase().starts_with("đúng") || [" dong y ", " lam di ", " xac nhan ", " xoa di ", " chuyen di ", " chot "].iter().any(|k| t.contains(k)) { return Some(true); }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    const Z: f64 = 7.0 * 3_600_000.0;
    /// 28/12/2026, 20 giờ ở Việt Nam, là thứ Hai.
    const NOW: f64 = 1_798_462_800_000.0;
    #[test]
    fn codes_round_trip_and_reject_nonsense() {
        for s in ["nhip 2", "gio 21", "doi_lich 3", "doi_lich -2", "rut_doi", "bo_lich", "giao 0", "dodai 2", "nhan 3", "streak 0", "hoc hsk2.3 2", "xoa hsk1.5 tu,buoc", "xoa tat_ca tu,buoc,diem,lich", "xoa hsk3 lich", "nho 你好", "quen 你好", "doi_bai", "huy_bai", "hoantac", "mo ontap", "mo hsk1.5", "nhac tat", "quyen 2"] { let c = parse(s); assert_eq!(c.len(), 1, "{s}"); assert_eq!(c[0].code(), s); }
        for s in ["", "nhip 0", "nhip 99", "gio 3", "gio 30", "doi_lich 0", "doi_lich 999", "giao 9", "hoc hsk1.99", "hoc hsk4.1", "xoa", "xoa hsk9 tu", "xoa hsk1 bay", "nho abc", "mo javascript:alert(1)", "nhac to", "quyen 4", "rm -rf"] { assert!(parse(s).is_empty(), "{s}: {:?}", parse(s)); }
        assert_eq!(parse("nhip 2; gio 21; nhip 2; bậy").len(), 2);
        let (t, a, w) = split(&format!("Xem nhé.\n\n{}\n{}", ask_tag(&parse("bo_lich")), web_tag(&Web::Open("#/bai/5".into()))));
        assert_eq!((t.as_str(), a, w), ("Xem nhé.", vec![Cmd::DropPlan], vec![Web::Open("#/bai/5".into())]));
        assert_eq!(Web::Open("#/bai/16".into()).label(), "HSK 2 bài 1");
    }
    #[test]
    fn dates() {
        assert_eq!(day_text(NOW, Z), "thứ Hai 28/12");
        assert_eq!(day_text(NOW + 4.0 * DAY, Z), "thứ Sáu 1/1");
        assert_eq!(day_text(1_709_200_000_000.0, 0.0), "thứ Năm 29/2");
    }
    #[test]
    fn schedule_by_voice() {
        let mut p = Progress::default();
        assert!(apply(&Cmd::Shift(2), &mut p, NOW, Z).unwrap_err().contains("Chưa có lịch"));
        let (said, k) = apply(&Cmd::Pace(3), &mut p, NOW, Z).unwrap();
        assert_eq!((said.as_str(), k.len()), ("Lịch mới: 3 ngày một bài, nhắc lúc 20 giờ, tính từ hôm nay. Việc đang làm hạn hết thứ Ba 29/12.", 1));
        let before = p.clone();
        let (said, keys) = apply(&Cmd::Shift(2), &mut p, NOW + 1.0, Z).unwrap();
        assert!(said.contains("thứ Năm 31/12"), "{said}");
        assert_eq!(shifts(&p, 1), (1, 2.0, 2.0));
        let mut q = p.clone();
        q.restore(&keys, &before, NOW + 2.0);
        assert_eq!((due(&q, 1), q.note("@xin1")), (due(&before, 1), None));
        apply(&Cmd::Unshift, &mut p, NOW + 3.0, Z).unwrap();
        assert_eq!(due(&p, 1), due(&before, 1));
        assert!(apply(&Cmd::Unshift, &mut p, NOW, Z).is_err());
        apply(&Cmd::Hour(7), &mut p, NOW, Z).unwrap();
        assert!(summary(&p, NOW, Z).contains("3 ngày một bài, nhắc lúc 7 giờ"));
        apply(&Cmd::Level('k', 0), &mut p, NOW, Z).unwrap();
        assert_eq!(Settings::of(&p).talk, 0);
        assert!(!preview(&Cmd::Place(3, 0), &p).is_empty());
        apply(&Cmd::Place(3, 1), &mut p, NOW + 9.0, Z).unwrap();
        assert_eq!(current(&p, 1), Some(3));
        assert!(apply(&parse("xoa hsk3 diem")[0], &mut p, NOW, Z).is_err());
        apply(&Cmd::DropPlan, &mut p, NOW + 20.0, Z).unwrap();
        assert!(due(&p, 1).is_none());
    }
    #[test]
    fn plain_words() {
        for (s, want) in [("đổi sang 2 ngày một bài, nhắc lúc 9 giờ tối", "nhip 2; gio 21"), ("mỗi ngày một bài đi lão", "nhip 1"), ("nhắc tao lúc 21h", "gio 21"), ("hoàn tác", "hoantac"), ("tắt streak đi", "streak 0"), ("ba ngày một bài", "nhip 3"), ("bật nhạc nền", ""), ("alo", "")] { assert_eq!(encode(&quick(s)), want, "{s}"); }
        for s in ["dời lịch 2 ngày", "tao học tới bài 5 rồi", "đừng giao bài nữa", "mở bài 3", "xóa hết tiến trình", "tắt nhạc", "bỏ cái bài đang giao đi, mai tao bận"] { assert!(may_be_command(s), "{s}"); }
        for s in ["alo", "hôm nay mệt quá", "吗 và 呢 khác gì", "tối nay ăn gì"] { assert!(!may_be_command(s), "{s}"); }
        for s in ["ừ", "ok lão", "đồng ý", "đúng rồi", "được"] { assert_eq!(verdict(s), Some(true), "{s}"); }
        for s in ["không", "thôi", "đừng"] { assert_eq!(verdict(s), Some(false), "{s}"); }
        assert_eq!(verdict("bài 3 nói về gì vậy lão ơi"), None);
    }
}
