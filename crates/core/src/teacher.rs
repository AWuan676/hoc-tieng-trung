//! Lão Gà Khô: đọc tiến trình, tìm chỗ yếu, chọn bài giao, soạn lời nhắn. Không cần AI, nên luôn đúng và dùng được cả khi hết lượt hỏi.
use crate::{course::{DAY, Kind, Line, Plan, Task, next_step, order_of, single, steps}, progress::Progress, words::{Word, book, shuffle}};

/// Lỗi gần đây, lưu ở ghi chú `@loi`: `từ:số lần:lúc sai`, cách nhau bằng dấu cách, mới nhất đứng đầu.
pub const MISTAKES: &str = "@loi";
pub fn mistakes(p: &Progress) -> Vec<(&'static Word, u32, f64)> {
    p.note(MISTAKES).unwrap_or("").split(' ').filter_map(|x| {
        let mut f = x.split(':');
        Some((book().find(f.next()?)?, f.next()?.parse().ok()?, f.next()?.parse().ok()?))
    }).collect()
}
/// Ghi thêm lỗi (`ok` = false), hoặc bớt đi một lần khi làm đúng lại từ đó.
pub fn note_answer(p: &mut Progress, zh: &str, ok: bool, now: f64) {
    let mut all: Vec<(String, u32, f64)> = mistakes(p).into_iter().map(|(w, n, t)| (w.zh.to_string(), n, t)).collect();
    let old = all.iter().position(|m| m.0 == zh).map(|i| all.remove(i));
    if ok && old.is_none() { return; }
    if ok { if let Some((w, n, t)) = old { if n > 1 { all.push((w, n - 1, t)); } } }
    else { all.insert(0, (zh.to_string(), old.map_or(1, |o| (o.1 + 1).min(9)), now)); }
    all.truncate(40);
    p.set_note(MISTAKES, &all.iter().map(|(w, n, t)| format!("{w}:{n}:{t:.0}")).collect::<Vec<_>>().join(" "), now);
}

pub struct Report {
    pub volume: usize,
    pub lesson: Option<usize>,
    pub step: String,
    /// Hạn của bước đang làm, và số ngày đã trễ.
    pub due: Option<f64>,
    pub late: i64,
    pub known: usize,
    pub to_review: usize,
    pub weak: Vec<&'static Word>,
    pub scores: Vec<(usize, String)>,
    /// Số mục học, ôn, làm bài được ghi trong hôm nay; số ngày kể từ lần học gần nhất.
    pub today: usize,
    pub idle: Option<i64>,
    pub hour: u32,
}
/// 0 giờ địa phương của ngày chứa `t`; `zone` là độ lệch múi giờ tính bằng mili giây.
pub fn midnight(t: f64, zone: f64) -> f64 { ((t + zone) / DAY).floor() * DAY - zone }

pub fn report(p: &Progress, now: f64, zone: f64) -> Report {
    let b = book();
    let done = |n: usize| p.note(&format!("@s{n}")).and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
    let plan = |v: usize| p.note(&format!("@plan{v}")).and_then(Plan::decode).filter(|x| b.volume(v).contains(&x.first));
    // Quyển đang học: quyển có việc mới nhất, không tính ghi chú chung.
    let volume = (1..=3).max_by(|a, c| {
        let last = |v: usize| p.1.iter().filter(|(k, _)| **k == format!("@plan{v}") || k.strip_prefix("@s").and_then(|n| n.parse().ok()).is_some_and(|n: usize| b.volume(v).contains(&n))).map(|(_, n)| n.t).fold(if v == 1 { 1.0 } else { 0.0 }, f64::max);
        last(*a).total_cmp(&last(*c))
    }).unwrap_or(1);
    let lesson = b.volume(volume).find(|n| next_step(*n, done(*n)).is_some());
    let at = lesson.and_then(|n| next_step(n, done(n)).map(|i| (n, steps(n)[i])));
    let due = at.and_then(|(n, s)| plan(volume).map(|x| { let d = x.due(n); if s.is_homework() { d.1 } else { d.0 } }));
    let day = midnight(now, zone);
    let late = due.filter(|d| *d < now).map_or(0, |d| ((day - midnight(d, zone)) / DAY).round() as i64).max(0);
    // Bản nháp như lịch hay lần xin dời không phải là học.
    let stamps: Vec<f64> = p.0.values().map(|r| r.t).chain(p.1.iter().filter(|(k, _)| ["@s", "@h", "@v", "@w", "@c", "@g", "@m"].iter().any(|x| k.strip_prefix(x).is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit())))).map(|(_, n)| n.t)).collect();
    let last = stamps.iter().copied().fold(0.0, f64::max);
    let mut weak: Vec<&Word> = mistakes(p).iter().map(|m| m.0).collect();
    let mut low: Vec<&Word> = b.words.iter().filter(|w| p.0.get(w.zh).is_some_and(|r| r.level == 0)).collect();
    low.sort_by(|a, c| p.0[c.zh].t.total_cmp(&p.0[a.zh].t));
    for w in low { if !weak.iter().any(|x| x.zh == w.zh) { weak.push(w); } }
    let mut scores: Vec<(usize, f64, String)> = p.1.iter().filter_map(|(k, n)| Some((k.strip_prefix("@h")?.parse().ok()?, n.t, n.text.clone()))).collect();
    scores.sort_by(|a, c| c.1.total_cmp(&a.1));
    Report {
        volume, lesson, step: at.map_or(String::new(), |x| x.1.name()), due, late,
        known: p.0.values().filter(|r| r.level > 0).count(),
        to_review: p.0.values().filter(|r| r.due <= now).count(),
        weak, scores: scores.into_iter().take(3).map(|s| (s.0, s.2)).collect(),
        today: stamps.iter().filter(|t| **t >= day).count(),
        idle: (last > 0.0).then(|| ((day - midnight(last, zone)) / DAY).round() as i64),
        hour: plan(volume).map_or(20, |x| x.hour),
    }
}

/// Từ để giao bài: từ hay sai, từ chưa nhớ, từ tới hạn ôn, rồi mới tới từ của bài đang học.
pub fn pick(p: &Progress, r: &Report, now: f64, count: usize) -> Vec<&'static Word> {
    let b = book();
    let mut out: Vec<&Word> = r.weak.clone();
    let mut due: Vec<&Word> = b.words.iter().filter(|w| p.due(w.zh, now)).collect();
    due.sort_by(|a, c| p.0[a.zh].due.total_cmp(&p.0[c.zh].due));
    out.extend(due);
    // Chỉ lấy từ đã học; người mới bắt đầu thì chưa có gì để giao.
    if let Some(n) = r.lesson { out.extend(b.of(n).iter().chain(if n > *b.volume(r.volume).start() { b.of(n - 1) } else { &[] }).filter(|w| p.0.contains_key(w.zh))); }
    let mut seen = vec![];
    out.retain(|w| { let new = !seen.contains(&w.zh); seen.push(w.zh); new });
    out.truncate(count);
    out
}

/// Đề của bài giao: mỗi từ hai câu, khác dạng nhau; câu dạng nghe đi trước như đề thật.
pub fn exercise(words: &[&'static Word], mut rand: impl FnMut() -> f64) -> Vec<Task> {
    let b = book();
    let mut pool: Vec<&'static Word> = words.to_vec();
    for w in words { for x in b.of(w.lesson) { if !pool.iter().any(|y| y.zh == x.zh) { pool.push(x); } } }
    let (mut hear, mut read) = (vec![], vec![]);
    for (i, w) in words.iter().enumerate() {
        let first = if i % 2 == 0 { Kind::HearWord } else { Kind::Meaning };
        if let Some(t) = single(first, w, &pool, &mut rand) { if first == Kind::HearWord { hear.push(t) } else { read.push(t) } }
        let sentence = Line { who: 'A', zh: w.ex, py: w.ex_py, vi: w.ex_vi };
        let second = if i % 3 == 1 { order_of(&sentence) } else { None };
        if let Some(mut t) = second.or_else(|| single(Kind::Blank, w, &pool, &mut rand)).or_else(|| single(Kind::HearSentence, w, &pool, &mut rand)) { t.word = w.zh; read.push(t); }
    }
    shuffle(&mut hear, &mut rand);
    shuffle(&mut read, &mut rand);
    hear.extend(read);
    hear
}

fn lesson_name(n: usize) -> String { let l = book().lesson(n); format!("HSK {} bài {} ({})", l.book, l.no, l.name) }
fn list(words: &[&Word]) -> String { words.iter().map(|w| format!("{} ({}, {})", w.zh, w.py, w.vi)).collect::<Vec<_>>().join("; ") }

/// Sự thật về người học, để AI dựa vào mà nói, không bịa.
pub fn brief(r: &Report) -> String {
    let mut s = match r.lesson { Some(n) => format!("Đang học: {}, bước tiếp theo: {}.\n", lesson_name(n), r.step), None => format!("Đã học xong toàn bộ HSK {}.\n", r.volume) };
    s += &match (r.due, r.late) { (None, _) => "Chưa đặt lịch học nên chưa có hạn.\n".to_string(), (_, l) if l > 0 => format!("Trễ hạn {l} ngày.\n"), (Some(_), _) => "Đang kịp hạn.\n".into() };
    s += &match r.idle { None => "Chưa học buổi nào.\n".to_string(), Some(0) => format!("Hôm nay có học ({} mục).\n", r.today), Some(d) => format!("Đã {d} ngày không học.\n") };
    s += &format!("Đã nhớ {} từ, {} từ tới hạn ôn.\n", r.known, r.to_review);
    if !r.weak.is_empty() { s += &format!("Từ hay sai hoặc chưa nhớ: {}.\n", list(&r.weak[..r.weak.len().min(10)])); }
    for (n, x) in &r.scores { s += &format!("Điểm {}: {x}.\n", lesson_name(*n)); }
    s
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Moment { Morning, Noon, Evening }
/// Giờ này có nên nhắn không. Bỏ học lâu thì thưa dần, để nhắc chứ không làm phiền.
pub fn moment(r: &Report, hour: u32) -> Option<Moment> {
    let idle = r.idle.unwrap_or(0);
    if idle > 5 && idle % 3 != 0 { return None; }
    if hour == r.hour { return Some(Moment::Evening); }
    if idle > 5 { return None; }
    match hour { 8 if r.hour > 10 => Some(Moment::Morning), 13 if r.late > 0 && r.today == 0 && r.hour > 15 => Some(Moment::Noon), _ => None }
}
/// Lời nhắn soạn sẵn, dùng khi hết lượt AI. `task` là bài đang chờ làm.
pub fn message(r: &Report, m: Moment, task: Option<&str>) -> String {
    let what = r.lesson.map_or_else(|| format!("đề thi thử HSK {}", r.volume), |n| format!("{}, bước {}", lesson_name(n), r.step));
    let extra = task.map(|t| format!("\nBài lão giao đang chờ: {t}.")).unwrap_or_default();
    let weak = if r.weak.is_empty() { String::new() } else { format!("\nHôm nay để ý mấy từ này: {}.", list(&r.weak[..r.weak.len().min(3)])) };
    match m {
        Moment::Morning if r.idle.is_none() => format!("你好！Hôm nay mình bắt đầu nhé: {what}. Học bước đầu chỉ mất khoảng 10 phút."),
        Moment::Morning => format!("早上好！Việc hôm nay: {what}.{}{weak}{extra}", if r.late > 0 { format!(" Đang trễ {} ngày, cố gỡ một bước nhé.", r.late) } else { String::new() }),
        Moment::Noon => format!("Bạn đang trễ {} ngày ở {what}. Tranh thủ 15 phút làm một bước thôi cũng được. Bận quá thì vào Lịch xin dời hạn.{extra}", r.late),
        Moment::Evening if r.today > 0 => format!("Hôm nay bạn học được {} mục, 很好！{}{extra}", r.today, if r.to_review > 0 { format!(" Còn {} từ tới hạn ôn, làm nốt trước khi ngủ thì nhớ lâu hơn.", r.to_review) } else { " Mai mình học tiếp.".into() }),
        Moment::Evening => format!("Tới giờ học rồi. {} Việc cần làm: {what}.{weak}{extra}", match r.idle { Some(d) if d > 1 => format!("Đã {d} ngày bạn chưa mở sách."), _ => "Hôm nay bạn chưa học gì.".into() }),
    }
}
/// Nhận xét khi nộp bài giao.
pub fn verdict(good: usize, size: usize, missed: &[&Word]) -> String {
    let head = if good == size { "Đúng hết! 太棒了！".to_string() } else if good * 5 >= size * 4 { format!("Đúng {good}/{size}, 很好！") } else if good * 5 >= size * 3 { format!("Đúng {good}/{size}, đạt.") } else { format!("Đúng {good}/{size}, chưa đạt. Không sao, mình làm lại.") };
    if missed.is_empty() { head } else { format!("{head} Chép vào vở mỗi từ 5 lần: {}.", list(missed)) }
}
/// Tách lệnh giao bài mà AI viết ở cuối tin: `[[GIAO: 词, 词]]`. Chỉ nhận từ có trong sách.
pub fn orders(text: &str) -> (String, Vec<&'static Word>) {
    let Some(a) = text.find("[[GIAO") else { return (text.trim().into(), vec![]) };
    let end = text[a..].find("]]").map_or(text.len(), |e| a + e);
    let words = text[a..end].split([':', ',', '，', '、', ';', ' ', '[']).filter_map(|x| book().find(x.trim())).take(12).collect();
    (format!("{}{}", &text[..a], text.get(end + 2..).unwrap_or("")).trim().into(), words)
}

#[cfg(test)]
mod tests {
    use super::*;
    const ZONE: f64 = 7.0 * 3_600_000.0;
    fn now() -> f64 { midnight(1_798_400_000_000.0, ZONE) + 20.5 * 3_600_000.0 }

    #[test]
    fn beginner_then_late_then_active() {
        let mut p = Progress::default();
        let r = report(&p, now(), ZONE);
        assert_eq!((r.volume, r.lesson, r.idle, r.late), (1, Some(1), None, 0));
        assert!(pick(&p, &r, now(), 8).is_empty());
        assert!(message(&r, Moment::Morning, None).contains("bắt đầu"));
        let day0 = midnight(now(), ZONE) - 6.0 * DAY;
        p.set_note("@plan1", &Plan { day0, first: 1, pace: 3, hour: 21 }.encode(), now() - 6.0 * DAY);
        p.mark("你好", false, now() - 4.0 * DAY);
        let r = report(&p, now(), ZONE);
        // Hạn học là hết ngày thứ hai của lịch, tức cách đây năm ngày.
        assert_eq!((r.late, r.idle, r.today, r.hour), (5, Some(4), 0, 21));
        assert_eq!((moment(&r, 21), moment(&r, 13), moment(&r, 9)), (Some(Moment::Evening), Some(Moment::Noon), None));
        p.set_note("@s1", "1", now());
        let r = report(&p, now(), ZONE);
        assert_eq!((r.idle, r.today), (Some(0), 1));
        assert_eq!(r.step, "Từ mới");
    }
    #[test]
    fn picks_mistakes_first() {
        let mut p = Progress::default();
        for w in ["你好", "谢谢", "再见"] { p.mark(w, true, now() - 9.0 * DAY); }
        note_answer(&mut p, "再见", false, now());
        note_answer(&mut p, "再见", false, now());
        note_answer(&mut p, "谢谢", false, now());
        note_answer(&mut p, "谢谢", true, now());
        assert_eq!(mistakes(&p).iter().map(|m| (m.0.zh, m.1)).collect::<Vec<_>>(), [("再见", 2)]);
        let p = Progress::decode(&p.encode());
        let r = report(&p, now(), ZONE);
        assert_eq!(pick(&p, &r, now(), 8)[0].zh, "再见");
        assert!(brief(&r).contains("再见"));
    }
    #[test]
    fn exercises_are_answerable() {
        let mut x = 0.31;
        let mut rand = || { x = (x * 997.0_f64 + 0.123).fract(); x };
        for n in 1..=48 {
            let words: Vec<_> = book().of(n).iter().take(8).collect();
            let t = exercise(&words, &mut rand);
            assert!(t.len() >= words.len(), "bài {n}: {}", t.len());
            for t in t { if t.kind != Kind::Order { assert!(t.options.len() >= 2 && t.answer < t.options.len()); let r = &t.options[t.answer]; assert_eq!(t.options.iter().filter(|o| *o == r).count(), 1); } }
        }
    }
    #[test]
    fn quiet_when_gone_long() {
        let mut p = Progress::default();
        p.mark("你好", true, now() - 7.0 * DAY);
        assert_eq!(moment(&report(&p, now(), ZONE), 20), None);
        let mut p = Progress::default();
        p.mark("你好", true, now() - 9.0 * DAY);
        assert_eq!(moment(&report(&p, now(), ZONE), 20), Some(Moment::Evening));
    }
    #[test]
    fn orders_only_book_words() {
        let (t, w) = orders("Làm bài này nhé.\n[[GIAO: 你好, 谢谢, 龘]]");
        assert_eq!((t.as_str(), w.len()), ("Làm bài này nhé.", 2));
        assert_eq!(orders("Chào bạn").1.len(), 0);
    }
}
