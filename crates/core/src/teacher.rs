//! Lão Gà Khô: đọc tiến trình, tìm chỗ yếu, chọn bài giao, soạn lời nhắn. Không cần AI, nên luôn đúng và dùng được cả khi hết lượt hỏi.
use crate::{course::{DAY, Plan, Task, next_step, steps}, habit::{self, Fire, Settings}, place, progress::Progress, words::{Word, book, shuffle}};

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
    pub set: Settings,
    /// Chuỗi ngày học, đã tính theo hôm nay.
    pub fire: Fire,
}
/// 0 giờ địa phương của ngày chứa `t`; `zone` là độ lệch múi giờ tính bằng mili giây.
pub fn midnight(t: f64, zone: f64) -> f64 { ((t + zone) / DAY).floor() * DAY - zone }

pub fn report(p: &Progress, now: f64, zone: f64) -> Report {
    let b = book();
    let done = |n: usize| p.note(&format!("@s{n}")).and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
    let plan = |v: usize| p.note(&format!("@plan{v}")).and_then(Plan::decode).filter(|x| b.volume(v).contains(&x.first));
    // Quyển đang học: quyển có việc mới nhất, không tính ghi chú chung.
    let volume = (1..=3).max_by(|a, c| {
        let last = |v: usize| p.1.iter().filter(|(k, x)| **k == format!("@plan{v}") || (**k == place::HERE && x.text == v.to_string()) || k.strip_prefix("@s").and_then(|n| n.parse().ok()).is_some_and(|n: usize| b.volume(v).contains(&n))).map(|(_, n)| n.t).fold(if v == 1 { 1.0 } else { 0.0 }, f64::max);
        last(*a).total_cmp(&last(*c))
    }).unwrap_or(1);
    let lesson = b.volume(volume).find(|n| next_step(*n, done(*n)).is_some());
    let at = lesson.and_then(|n| next_step(n, done(n)).map(|i| (n, steps(n)[i])));
    let due = at.and_then(|(n, s)| plan(volume).map(|x| { let d = x.due(n); if s.is_homework() { d.1 } else { d.0 } }));
    let day = midnight(now, zone);
    let late = due.filter(|d| *d < now).map_or(0, |d| ((day - midnight(d, zone)) / DAY).round() as i64).max(0);
    // Bản nháp như lịch hay lần xin dời không phải là học.
    let stamps: Vec<f64> = p.0.values().map(|r| r.t).chain(p.1.iter().filter(|(k, _)| ["@s", "@h", "@v", "@w", "@c", "@g", "@m", "@q"].iter().any(|x| k.strip_prefix(x).is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit())))).map(|(_, n)| n.t)).collect();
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
        set: Settings::of(p),
        fire: habit::streak(p, zone).fire(habit::day(now, zone)),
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

/// Rổ từ để ra bài đột xuất: từ yếu, từ tới hạn, từ đã học, xáo lên mỗi lần một khác. Không vượt quá bài đang học.
pub fn pool(p: &Progress, r: &Report, now: f64, count: usize, mut rand: impl FnMut() -> f64) -> Vec<&'static Word> {
    let b = book();
    let mut out = pick(p, r, now, count / 2);
    let mut rest: Vec<&Word> = b.words.iter().filter(|w| p.0.contains_key(w.zh) && !out.iter().any(|x| x.zh == w.zh)).collect();
    shuffle(&mut rest, &mut rand);
    out.extend(rest);
    if out.len() < 4 { for w in b.of(r.lesson.unwrap_or(1)) { if !out.iter().any(|x| x.zh == w.zh) { out.push(w); } } }
    out.truncate(count);
    shuffle(&mut out, &mut rand);
    out
}
/// Dạng bài giao; chuỗi rỗng là trộn đủ dạng.
pub const STYLES: [(&str, &str); 6] = [("", "đủ dạng"), ("nghe", "toàn câu nghe"), ("nghia", "toàn câu hỏi nghĩa"), ("cau", "điền từ và xếp câu"), ("viet", "chép chữ ra giấy"), ("nho", "viết từ trí nhớ ra giấy")];
/// Bài viết tay: làm trên giấy, chụp ảnh gửi lão chấm.
pub fn is_written(kind: &str) -> bool { matches!(kind, "viet" | "nho") }
/// Số lần chép một từ: chữ càng nhiều nét càng phải chép nhiều.
pub fn copies(w: &Word) -> u32 { match w.strokes as usize / w.zh.chars().count().max(1) { 0..=5 => 3, 6..=9 => 5, _ => 8 } }
/// Đề viết tay dưới dạng chữ, cho Zalo. Viết từ trí nhớ thì tuyệt đối không để lộ chữ Hán.
pub fn written_sheet(words: &[&Word], kind: &str) -> String {
    words.iter().enumerate().map(|(i, w)| if kind == "nho" { format!("{}. {} ({})", i + 1, w.vi, w.py) } else { format!("{}. {} ({}, {}): {} lần", i + 1, w.zh, w.py, w.vi, copies(w)) }).collect::<Vec<_>>().join("\n")
}
/// Đọc kết quả chấm ảnh: `[[CHAM: 护照=1; 丢=0]]`. `None` khi ảnh không đọc được hoặc không phải bài viết.
pub fn marks(text: &str, words: &[&'static Word]) -> (String, Option<Vec<(&'static Word, bool)>>) {
    let (rest, m) = tag(text, "CHAM");
    let got: Vec<(String, bool)> = m.unwrap_or_default().split([';', ',', '，', '；']).filter_map(|x| x.split_once('=')).map(|(w, v)| (w.trim().to_string(), v.trim().starts_with('1'))).collect();
    if !got.iter().any(|g| words.iter().any(|w| w.zh == g.0)) { return (rest, None); }
    // Từ không thấy trong ảnh thì tính là chưa viết.
    (rest, Some(words.iter().map(|w| (*w, got.iter().any(|g| g.0 == w.zh && g.1))).collect()))
}
/// Có đang xin bài viết tay không, và là chép hay viết từ trí nhớ.
pub fn asks_for_writing(text: &str) -> Option<&'static str> {
    let t = format!(" {} ", crate::exam::flat(text).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" "));
    let has = |k: &[&str]| k.iter().any(|k| t.contains(k));
    if has(&[" the nao ", " lam sao ", " cach viet ", " nghia la ", " la gi ", " dung giao ", " khong muon ", " cho hoi ", " viet the nao "]) { return None; }
    let what = has(&[" viet ra giay ", " ra giay ", " chep chu ", " tap viet ", " luyen viet ", " bai viet ", " viet tay ", " chep tay ", " viet chu ", " bai chep ", " nho mat chu ", " nghe viet ra "]);
    let verb = has(&[" cho ", " giao ", " xin ", " tao ", " muon ", " ra ", " lam ", " luyen ", " tap ", " them "]);
    (what && verb).then(|| if has(&[" tri nho ", " mat chu ", " khong nhin ", " tu nho ", " hoc thuoc "]) { "nho" } else { "viet" })
}
pub fn style_name(kind: &str) -> &'static str { STYLES.iter().find(|s| s.0 == kind).map_or("đủ dạng", |s| s.1) }

const HOUR: f64 = 3_600_000.0;
/// Hạn nộp sau `hours` giờ. Không để hạn rơi vào lúc ngủ: kéo về 22 giờ, hoặc nếu quá gấp thì dời sang 9 giờ sáng.
pub fn deadline(now: f64, hours: f64, zone: f64) -> f64 {
    let t = ((now + hours.clamp(2.0, 30.0) * HOUR) / 300_000.0).floor() * 300_000.0;
    let day = midnight(t, zone);
    let h = (t - day) / HOUR;
    let night = if h > 22.0 { day + 22.0 * HOUR } else if h < 8.0 { day - 2.0 * HOUR } else { return t };
    if night - now >= 1.5 * HOUR { night } else { night + 11.0 * HOUR }
}
/// Giờ phút, kèm ngày nếu không phải hôm nay: `21:30 hôm nay`, `9:00 ngày mai`, `9:00 ngày 3/1`.
pub fn clock(t: f64, now: f64, zone: f64) -> String {
    let day = midnight(t, zone);
    let m = ((t - day) / 60_000.0) as u32;
    let gap = ((day - midnight(now, zone)) / DAY).round() as i64;
    let when = match gap { 0 => "hôm nay".to_string(), 1 => "ngày mai".into(), -1 => "hôm qua".into(), g if g < 0 => format!("{} ngày trước", -g), g => format!("{g} ngày nữa") };
    format!("{}:{:02} {when}", m / 60, m % 60)
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Nag { Warn, Scold(u32) }
/// Có cần giục hay mắng về bài đang chờ không. `stage` là số lần đã giục; trả về mốc mới. Mắng tăng dần rồi thôi, không nhắn đêm.
pub fn nag(stage: u32, made: f64, due: f64, now: f64, hour: u32, talk: u8) -> Option<(u32, Nag)> {
    // Chọn im lặng thì không giục; chọn ít thì chỉ mắng đúng một lần khi vừa trễ.
    if talk == 0 || (talk == 1 && (now < due || stage >= 2)) || due <= 0.0 || !(7..=22).contains(&hour) { return None; }
    if now < due { return (stage == 0 && due - now <= 1.3 * HOUR && now - made >= 0.9 * HOUR).then_some((1, Nag::Warn)); }
    let over = (now - due) / HOUR;
    match stage {
        0 | 1 => Some((2, Nag::Scold(1))),
        2 if over >= 3.0 => Some((3, Nag::Scold(2))),
        3..=6 if over >= 14.0 + (stage - 3) as f64 * 24.0 => Some((stage + 1, Nag::Scold(3))),
        _ => None,
    }
}
/// Lúc sẽ giao bài đột xuất kế tiếp; bỏ học lâu thì thưa đi.
pub fn next_surprise(now: f64, idle: i64, roll: f64, set: Settings) -> Option<f64> { let (a, b) = set.gap()?; let gap = if idle > 5 { 60.0 + 36.0 * roll } else { a + (b - a) * roll }; Some(now + gap * HOUR) }
/// Lời mắng soạn sẵn, dùng khi hết lượt AI.
pub fn scolding(level: Nag, task: &str, due: &str, roll: f64) -> String {
    let pick = |list: [&str; 3]| list[((roll * 3.0) as usize).min(2)].to_string();
    match level {
        Nag::Warn => format!("Sắp hết hạn rồi đấy. Bài {task}, hạn {due}. Lão đang nhìn đồng hồ."),
        Nag::Scold(1) => format!("{}\nBài {task}, hạn {due}. Làm ngay cho lão.", pick(["Hết giờ! Bài đâu? Lão giao có mấy từ mà để trôi mất hạn.", "Trễ hạn rồi! Lão gáy khản cả cổ mà chẳng thấy ai nộp bài.", "Ơ hay, hẹn với lão mà để lão ngồi ngóng à? Lười có hạng!"])),
        Nag::Scold(2) => format!("{}\nBài {task}, trễ từ {due}.", pick(["Vẫn chưa làm? Điện thoại thì lướt được mà mấy từ thì kêu bận! Đứng dậy, mở bài ra.", "Mấy tiếng rồi! Lười thế này thì con gà khô như lão còn học nhanh hơn. Làm liền đi.", "Lão bực rồi đấy! Nói học mà tay không nhúc nhích. Hai phút thôi cũng không bỏ ra được à?"])),
        Nag::Scold(_) => format!("{}\nBài {task}, trễ từ {due}.", pick(["Trễ tới mức lão mọc lại lông rồi đấy! Không bàn cãi, làm xong bài này rồi muốn đi đâu thì đi.", "Hứa cho lắm rồi để đó! Bài nằm mốc meo, chữ cũng khô như lão. Làm ngay hôm nay!", "Lão mắng khô cả mỏ mà bài vẫn trắng tinh! Lười kiểu này thì bao giờ đọc nổi cái thực đơn?"])),
    }
}

/// Đề của bài giao: mỗi từ hai câu, khác dạng nhau; câu dạng nghe đi trước như đề thật.
pub fn exercise(words: &[&'static Word], style: &str, mut rand: impl FnMut() -> f64) -> Vec<Task> { crate::exam::drill(words, style, &mut rand) }

fn lesson_name(n: usize) -> String { let l = book().lesson(n); format!("HSK {} bài {} ({})", l.book, l.no, l.name) }
fn list(words: &[&Word]) -> String { words.iter().map(|w| format!("{} ({}, {})", w.zh, w.py, w.vi)).collect::<Vec<_>>().join("; ") }

/// Trình độ, để AI chọn từ cho vừa sức; không kèm tiến độ hay hạn.
pub fn level(r: &Report) -> String { format!("Người học đang ở {}. Chỉ dùng để chọn từ ngữ cho vừa sức, đừng nhắc tới.\n", r.lesson.map_or(format!("cuối HSK {}", r.volume), lesson_name)) }
/// Có đang xin bài tập không: phải có lời xin đi liền với “bài”, và không phải lời từ chối.
pub fn asks_for_task(text: &str) -> bool {
    let t = format!(" {} ", text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" "));
    if [" đừng ", " khỏi ", " không cần ", " không muốn ", " thôi giao ", " ngừng ", " bớt ", " sao ", " tại sao ", " hồi nãy ", " lúc nãy ", " đã giao "].iter().any(|k| t.contains(k)) { return false; }
    let me = ["em", "tôi", "mình", "tớ", "tao", "t", "anh", "chị", "con"];
    let give = |tail: &str| t.contains(&format!(" cho {tail}")) || me.iter().any(|m| t.contains(&format!(" cho {m} {tail}")) || t.contains(&format!(" cho {m} xin {tail}")) || t.contains(&format!(" cho {m} thêm {tail}")) || t.contains(&format!(" cho {m} vài {tail}")) || t.contains(&format!(" cho {m} một {tail}")));
    // “cho em bài 3” là hỏi bài trong sách, còn “cho em bài”, “cho em bài tập”, “cho em bài ngắn” là xin.
    let numbered = t.split(" bài ").skip(1).any(|x| x.starts_with(|c: char| c.is_ascii_digit()) || ["khóa", "hát", "học"].iter().any(|k| x.starts_with(k)));
    [" giao bài ", " giao thêm bài ", " ra bài ", " ra đề ", " xin bài ", " xin thêm bài ", " thêm bài tập ", " làm bài tập đi "].iter().any(|k| t.contains(k)) || t.contains(" giao em bài ") || t.contains(" giao cho em bài ") || give("bài tập ") || (give("bài ") && !numbered)
}
/// Có đang xin dời hạn bài giao không.
pub fn asks_for_delay(text: &str) -> bool {
    let low = text.to_lowercase();
    let line = |s: &str| format!(" {} ", s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" "));
    let (real, t) = (line(&low), line(&crate::exam::flat(&low)));
    if [" đừng dời ", " khỏi dời ", " không cần dời ", " đừng lùi "].iter().any(|k| real.contains(k)) { return false; }
    if [" dời ", " hoãn ", " lùi ", " khất "].iter().any(|k| real.contains(k)) { return true; }
    if [" doi han ", " lui han ", " gia han ", " doi deadline ", " doi lich nop ", " lui deadline ", " keo dai han ", " them gio ", " them thoi gian ", " khat bai ", " khat han ", " nop muon ", " nop tre ", " nop sau ", " lam sau ", " de mai ", " de toi mai "].iter().any(|k| t.contains(k)) { return true; }
    // “mai em làm”, “mai nộp được không”, “cho sang ngày mai”.
    let who = ["", "em ", "toi ", "minh ", "tao ", "t ", "to ", "con "];
    ["lam", "nop", "tra bai"].iter().any(|v| who.iter().any(|w| t.contains(&format!(" mai {w}{v} ")))) || real.contains(" sang mai ") || real.contains(" sang ngày mai ") || t.contains(" sang ngay mai ") || t.contains(" qua ngay mai ")
}
/// Mỗi bài được dời tối đa chừng này lần.
pub const DELAYS: u32 = 2;
/// Hạn mới theo lời xin: “thêm 3 tiếng”, “chiều mai”, “9h tối mai”; không nói rõ thì 21 giờ mai. Không quá hai ngày.
/// `None` khi hạn đang có đã bằng hoặc xa hơn chỗ được xin, để khỏi tốn một lượt dời vô ích.
pub fn delayed(text: &str, due: f64, now: f64, zone: f64) -> Option<f64> {
    let low = text.to_lowercase();
    let flat = crate::exam::flat(&low);
    let mut c: Vec<String> = vec![];
    let mut kind = 0;
    for ch in flat.chars() { let k = if ch.is_ascii_digit() { 1 } else if ch.is_alphabetic() { 2 } else { 0 }; if k == 0 { kind = 0; continue; } if k == kind { if let Some(l) = c.last_mut() { l.push(ch); } } else { c.push(ch.to_string()); } kind = k; }
    let has = |w: &str| c.iter().any(|x| x == w);
    let next = |i: usize, list: &[&str]| c.get(i + 1).is_some_and(|x| list.contains(&x.as_str()));
    let word = |w: &str| ["mot", "hai", "ba", "bon", "nam", "sau"].iter().position(|x| *x == w).map(|i| i + 1);
    let base = due.max(now);
    let most = now + 2.0 * DAY;
    let settle = |t: f64| { let t = (t.min(most.max(due)) / 300_000.0).floor() * 300_000.0; let day = midnight(t, zone); let h = (t - day) / HOUR; if h > 23.5 { day + 23.5 * HOUR } else if h < 7.0 { day + 9.0 * HOUR } else { t } };
    let tomorrow = has("mai");
    let (mut at, mut extra) = (None, None);
    for i in 0..c.len() {
        let Some(n) = c[i].parse::<usize>().ok().or_else(|| word(&c[i])).filter(|n| *n > 0 && *n < 60) else { continue };
        let digits = c[i].starts_with(|x: char| x.is_ascii_digit());
        if next(i, &["tieng"]) || (next(i, &["gio", "h"]) && !tomorrow && (has("them") || has("nua"))) { extra = Some(n as f64 * HOUR); }
        else if next(i, &["phut"]) { extra = Some(n as f64 * 60_000.0); }
        else if next(i, &["ngay", "hom"]) && !c.get(i + 2).is_some_and(|x| x == "mai") { extra = Some(n as f64 * DAY); }
        else if digits && n < 24 && next(i, &["gio", "h", "g"]) { at = Some(n as f64); }
    }
    if let Some(x) = extra { return Some(settle(base + x)); }
    let evening = has("toi") && (low.contains("tối"));
    let part = if flat.contains("het ngay") { 23.5 } else if low.contains("sáng") && !low.contains("buổi sáng nay") { 11.0 } else if has("trua") { 13.0 } else if has("chieu") { 17.0 } else { 21.0 };
    let hour = at.map_or(part, |h| if h < 12.0 && (evening || has("chieu") || (h < 7.0)) { h + 12.0 } else { h });
    let days = if low.contains("ngày kia") || low.contains("mốt") || flat.contains("ngay kia") { 2.0 } else if tomorrow || !(low.contains("tối nay") || flat.contains("hom nay") || flat.contains("toi nay") || at.is_some()) { 1.0 } else { 0.0 };
    let mut t = midnight(now, zone) + days * DAY + hour * HOUR;
    // Nói rõ ngày mà hạn đã ở đó rồi thì thôi; nói chung chung thì đẩy sang hôm sau.
    if (tomorrow || days > 1.0) && t < due + 0.4 * HOUR && due > now { return None; }
    while t < base + 0.5 * HOUR { t += DAY; }
    Some(settle(t))
}
/// Có hỏi tới việc học của mình không, để đưa hồ sơ cho AI.
pub fn asks_about_study(text: &str) -> bool {
    let t = text.to_lowercase();
    ["tiến độ", "tiến trình", "học tới đâu", "học đến đâu", "bài lão giao", "bài tập", "deadline", "hạn", "trễ", "từ nào", "hay sai", "ôn gì", "học gì", "nên học", "mấy từ", "bao nhiêu từ", "điểm", "lịch", "lộ trình", "nhịp", "cài đặt"].iter().any(|k| t.contains(k))
}
/// Sự thật về người học, để AI dựa vào mà nói, không bịa.
pub fn brief(r: &Report) -> String {
    let mut s = match r.lesson { Some(n) => format!("Đang học: {}, bước tiếp theo: {}.\n", lesson_name(n), r.step), None => format!("Đã học xong toàn bộ HSK {}.\n", r.volume) };
    s += &match (r.due, r.late) { (None, _) => "Chưa đặt lịch học nên chưa có hạn.\n".to_string(), (_, l) if l > 0 => format!("Trễ hạn {l} ngày.\n"), (Some(_), _) => "Đang kịp hạn.\n".into() };
    s += &match r.idle { None => "Chưa học buổi nào.\n".to_string(), Some(0) => format!("Hôm nay có học ({} mục).\n", r.today), Some(d) => format!("Đã {d} ngày không học.\n") };
    s += &format!("Đã nhớ {} từ, {} từ tới hạn ôn.\n", r.known, r.to_review);
    if r.set.streak { s += &match r.fire { Fire::Lit(n) => format!("Chuỗi ngày học: {n} ngày, hôm nay đã giữ được.\n"), Fire::Fading(n) => format!("Chuỗi ngày học: {n} ngày, hôm nay CHƯA học nên sắp đứt.\n"), Fire::Out => "Chưa có chuỗi ngày học.\n".into() }; }
    if !r.weak.is_empty() { s += &format!("Từ hay sai hoặc chưa nhớ: {}.\n", list(&r.weak[..r.weak.len().min(10)])); }
    for (n, x) in &r.scores { s += &format!("Điểm {}: {x}.\n", lesson_name(*n)); }
    s
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Moment { Morning, Noon, Evening, /** Hỏi han ngẫu nhiên, chỉ khi người học chọn nhắn nhiều. */ Hello, /** Tối rồi mà chuỗi ngày học sắp đứt. */ Streak }
/// Giờ này có nên nhắn không. Bỏ học lâu thì thưa dần, để nhắc chứ không làm phiền.
pub fn moment(r: &Report, hour: u32) -> Option<Moment> {
    let (idle, talk) = (r.idle.unwrap_or(0), r.set.talk);
    if talk == 0 || (idle > 5 && idle % 3 != 0) { return None; }
    if hour == r.hour { return Some(Moment::Evening); }
    if idle > 5 { return None; }
    // Nhắc giữ chuỗi: muộn hơn giờ học hai tiếng, nhưng không quá 22 giờ.
    if r.set.streak && matches!(r.fire, Fire::Fading(n) if n >= 2) && hour == (r.hour + 2).clamp(20, 22) { return Some(Moment::Streak); }
    if talk == 1 { return None; }
    if talk == 3 && matches!(hour, 11 | 16 | 18) { return Some(Moment::Hello); }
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
        Moment::Hello => "Lão đang ngồi uống trà, nhớ ra bạn nên ghé hỏi một câu. Hôm nay thế nào?".into(),
        Moment::Streak => { let n = match r.fire { Fire::Lit(n) | Fire::Fading(n) => n, Fire::Out => 0 }; format!("Lửa {n} ngày sắp tắt! Ôn vài từ thôi cũng giữ được, còn kịp trước nửa đêm.") }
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
    let (rest, order) = tag(text, "GIAO");
    let mut words: Vec<&Word> = vec![];
    for w in order.unwrap_or_default().split([',', '，', '、', ';', ' ']).filter_map(|x| book().find(x.trim())) { if words.len() < 12 && !words.iter().any(|x| x.zh == w.zh) { words.push(w); } }
    (rest, words)
}
/// Lời xin đề mà AI hiểu ra và viết lại cho rõ: `[[XIN: tạo 20 câu trắc nghiệm bài 6]]`. Chỉ tin khi câu gốc có dính tới việc luyện tập.
pub fn restated(said: &str, reply: &str) -> (String, Option<crate::exam::Want>) {
    let (rest, order) = tag(reply, "XIN");
    let t = format!(" {} ", crate::exam::flat(said).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" "));
    let near = [" luyen ", " on ", " on tap ", " test ", " quiz ", " cau hoi ", " bai ", " kiem tra ", " trac nghiem ", " dung sai ", " flashcard ", " cau ", " do ", " de "].iter().any(|k| t.contains(k)) && !asks_about_nothing(&t);
    (rest, order.filter(|_| near).and_then(|o| crate::exam::wants(&o)))
}
fn asks_about_nothing(t: &str) -> bool { [" dung giao ", " dung tao ", " khong muon ", " khong can ", " khoi can ", " nghia la gi ", " la gi "].iter().any(|k| t.contains(k)) }
/// Từ mà AI chọn theo chủ đề: `[[TU: 词, 词]]`.
pub fn topic_words(text: &str) -> Vec<&'static Word> {
    let mut words: Vec<&Word> = vec![];
    for w in tag(text, "TU").1.unwrap_or_default().split([',', '，', '、', ';', ' ']).filter_map(|x| book().find(x.trim())) { if words.len() < 60 && !words.iter().any(|x| x.zh == w.zh) { words.push(w); } }
    words
}
/// Tách hạn làm mà AI viết: `[[HAN: 6]]`, tính bằng giờ.
pub fn hours(text: &str) -> (String, Option<f64>) { let (rest, h) = tag(text, "HAN"); (rest, h.and_then(|h| h.split_whitespace().next()?.parse().ok()).filter(|h: &f64| h.is_finite())) }
fn tag(text: &str, name: &str) -> (String, Option<String>) {
    let open = format!("[[{name}");
    let Some(a) = text.find(&open) else { return (text.trim().into(), None) };
    let end = text[a..].find("]]").map_or(text.len(), |e| a + e);
    (format!("{}{}", &text[..a], text.get(end + 2..).unwrap_or("")).trim().into(), Some(text[a + open.len()..end].trim_start_matches([':', ' ']).to_string()))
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
            let t = exercise(&words, "", &mut rand);
            assert!(t.len() >= words.len(), "bài {n}: {}", t.len());
            for t in t { assert!(t.is_sound(), "{:?} {}", t.kind, t.note); }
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

    #[test]
    fn surprise_tasks() {
        let day = midnight(1.8e12, ZONE);
        let at = |h: f64| day + h * HOUR;
        assert_eq!(deadline(at(10.0), 4.0, ZONE), at(14.0));
        assert_eq!(deadline(at(18.0), 8.0, ZONE), at(22.0));
        assert_eq!(deadline(at(21.0), 3.0, ZONE), at(33.0));
        assert_eq!(clock(at(33.0), at(21.0), ZONE), "9:00 ngày mai");
        assert_eq!(clock(at(14.5), at(10.0), ZONE), "14:30 hôm nay");
        assert_eq!(nag(0, at(10.0), at(14.0), at(11.0), 11, 2), None);
        assert_eq!(nag(0, at(10.0), at(14.0), at(13.0), 13, 2), Some((1, Nag::Warn)));
        assert_eq!(nag(1, at(10.0), at(14.0), at(14.1), 14, 2), Some((2, Nag::Scold(1))));
        assert_eq!(nag(2, at(10.0), at(14.0), at(15.0), 15, 2), None);
        assert_eq!(nag(2, at(10.0), at(14.0), at(17.0), 17, 2), Some((3, Nag::Scold(2))));
        assert_eq!(nag(2, at(10.0), at(14.0), at(23.5), 23, 2), None);
        assert_eq!(nag(7, at(10.0), at(14.0), at(990.0), 9, 2), None);
        let (rest, words) = orders("Nào! [[GIAO: 你好, 你好, 谢谢]]\n[[HAN: 5 giờ]]");
        assert_eq!((words.len(), hours(&rest)), (2, ("Nào!".to_string(), Some(5.0))));
        let mut seed = 0.3;
        let mut rand = move || { seed = (seed * 7.13 + 0.17) % 1.0; seed };
        let r = report(&Progress::default(), at(9.0), ZONE);
        let set = pool(&Progress::default(), &r, at(9.0), 14, &mut rand);
        assert!(set.len() >= 4 && set.iter().all(|w| w.lesson == 1));
        for (kind, _) in STYLES.into_iter().filter(|s| !is_written(s.0)) { let t = exercise(&set[..4], kind, &mut rand); assert!(t.len() >= 6, "{kind}: {}", t.len()); assert!(kind != "nghe" || t.iter().all(|t| t.sound.is_some() && t.kind != crate::course::Kind::Sound)); }
    }

    #[test]
    fn homework_only_when_asked() {
        for t in ["Cho em bài tập", "Lão ơi cho em bài ngắn thôi", "hôm nay em lười quá, cho em bài ngắn thôi", "giao bài đi lão", "cho tao thêm bài tập", "Em muốn xin thêm bài", "ra đề cho em làm", "cho mình vài bài tập nhé!", "cho em một bài đi"] { assert!(asks_for_task(t), "{t}"); }
        for t in ["吗 và 呢 khác gì", "bài này khó quá", "xin lỗi lão, bài hôm qua em quên", "đừng giao bài nữa", "bài 3 nói về gì", "cho em hỏi bài 3", "cho em bài 3 với", "cho em bài hát tiếng Trung", "sao lão cứ giao bài hoài", "em không muốn giao bài", "alo", "tối nay ăn gì", "em làm xong bài rồi", "giải thích bài khóa 2", "em khỏi cần giao bài", "lão đã giao bài gì"] { assert!(!asks_for_task(t), "{t}"); }
        assert!(asks_about_study("em học tới đâu rồi") && asks_about_study("lão đã giao bài tập gì") && !asks_about_study("hôm nay mệt quá"));
    }

    #[test]
    fn handwriting() {
        let w: Vec<_> = ["护照", "人"].iter().map(|z| book().find(z).unwrap()).collect();
        assert!(copies(w[0]) >= copies(w[1]));
        assert!(written_sheet(&w, "viet").contains("护照") && !written_sheet(&w, "nho").contains("护照") && written_sheet(&w, "nho").contains("hộ chiếu"));
        let (said, m) = marks("Chữ 照 thiếu bốn chấm.\n[[CHAM: 护照=0; 人=1]]", &w);
        assert_eq!((said.as_str(), m.unwrap().iter().map(|x| x.1).collect::<Vec<_>>()), ("Chữ 照 thiếu bốn chấm.", vec![false, true]));
        assert_eq!(marks("[[CHAM: 人=1]]", &w).1.unwrap().iter().filter(|x| x.1).count(), 1);
        assert!(marks("Ảnh mờ quá.\n[[CHAM: ?]]", &w).1.is_none() && marks("Đẹp.", &w).1.is_none());
        for (t, want) in [("cho tao bài viết ra giấy", Some("viet")), ("giao bài tập viết đi lão", Some("viet")), ("cho em luyện viết từ trí nhớ", Some("nho")), ("bài viết để nhớ mặt chữ, giao đi", Some("nho")), ("chữ 我 viết thế nào", None), ("cho em bài tập", None), ("alo", None)] { assert_eq!(asks_for_writing(t), want, "{t}"); }
    }

    #[test]
    fn vague_requests_are_restated() {
        let (rest, w) = restated("cho xin cái gì đó để luyện phần bài 6", "Đợi lão chút.\n[[XIN: tạo 20 câu trắc nghiệm bài 6]]");
        assert_eq!((rest.as_str(), w.unwrap().lessons), ("Đợi lão chút.", vec![6]));
        for t in ["hôm nay mệt quá", "đừng giao bài nữa", "trắc nghiệm là gì"] { assert!(restated(t, "Ừ. [[XIN: tạo 20 câu trắc nghiệm bài 6]]").1.is_none(), "{t}"); }
        assert_eq!(restated("alo", "Lão đây."), ("Lão đây.".into(), None));
    }

    #[test]
    fn delays() {
        for t in ["xin cho lùi hạn dc kh lão", "cho xin sang ngày mai đi hnay tôi bận", "dời hạn đi lão", "doi han giup em", "mai em làm nha", "cho em thêm 3 tiếng, xin gia hạn", "khất tới tối mai", "nộp trễ chút được không", "hoãn bài tập được không lão"] { assert!(asks_for_delay(t), "{t}"); }
        for t in ["sáng mai ăn gì", "mai trời mưa không", "đổi bài khác đi", "em hoàn thành rồi", "cho em bài tập", "alo", "đừng dời hạn nha", "ngày mai nói tiếng Trung thế nào"] { assert!(!asks_for_delay(t), "{t}"); }
        let day = midnight(1.8e12, ZONE);
        let (now, due) = (day + 19.0 * HOUR, day + 22.0 * HOUR);
        let at = |s: &str| clock(delayed(s, due, now, ZONE).unwrap(), now, ZONE);
        for (s, want) in [("dời hạn đi lão", "21:00 ngày mai"), ("cho xin sang ngày mai đi hnay tôi bận", "21:00 ngày mai"), ("khất tới sáng mai", "11:00 ngày mai"), ("lùi tới 9h tối mai", "21:00 ngày mai"), ("chiều mai em nộp", "17:00 ngày mai"), ("dời tới ngày kia", "19:00 2 ngày nữa"), ("dời 5 ngày", "19:00 2 ngày nữa"), ("dời thêm 1 ngày", "22:00 ngày mai"), ("dời tới tối nay", "21:00 ngày mai"), ("mai 10h em nộp", "10:00 ngày mai")] { assert_eq!(at(s), want, "{s}"); }
        assert_eq!(clock(delayed("thêm 2 tiếng", day + 12.0 * HOUR, now, ZONE).unwrap(), now, ZONE), "21:00 hôm nay");
        // Hạn đã là 21 giờ mai mà xin “sang ngày mai” thì không trừ lượt; xin tới hết ngày mai thì có dời thật.
        let later = day + 45.0 * HOUR;
        assert_eq!(delayed("gia hạn cho sang ngày mai đc kh", later, now, ZONE), None);
        assert_eq!(clock(delayed("xin dời dl sang hết ngày mai nha", later, now, ZONE).unwrap(), now, ZONE), "23:30 ngày mai");
        assert_eq!(clock(delayed("thêm 3 tiếng nữa", due, now, ZONE).unwrap(), now, ZONE), "9:00 ngày mai");
    }

    #[test]
    fn settings_change_how_often_he_writes() {
        let day = midnight(1.8e12, ZONE);
        let mut p = Progress::default();
        for d in 1..=4 { p.mark(["你好", "谢谢", "再见", "老师"][d - 1], true, day - d as f64 * DAY + 3.6e7); }
        p.set_note("@plan1", "0,1,3,19", day - 9.0 * DAY);
        let hours = |set: &str, p: &Progress| { let mut p = p.clone(); if !set.is_empty() { p.set_note(habit::SETTINGS, set, 1.0); } let r = report(&p, day + 8.0 * HOUR, ZONE); (0..24).filter_map(|h| moment(&r, h).map(|m| (h, m))).collect::<Vec<_>>() };
        assert_eq!(hours("2,1,0,1", &p), []);
        assert_eq!(hours("2,1,1,0", &p), [(19, Moment::Evening)]);
        assert_eq!(hours("2,1,1,1", &p), [(19, Moment::Evening), (21, Moment::Streak)]);
        assert_eq!(hours("", &p), hours("2,1,2,1", &p));
        assert_eq!(hours("2,1,2,0", &p).iter().filter(|m| m.1 == Moment::Streak || m.1 == Moment::Hello).count(), 0);
        assert_eq!(hours("2,1,3,1", &p).iter().filter(|m| m.1 == Moment::Hello).count(), 3);
        // Hôm nay đã học thì không dọa đứt chuỗi.
        p.mark("您", true, day + HOUR);
        habit::touch(&mut p, day + HOUR, ZONE);
        assert!(hours("2,1,2,1", &p).iter().all(|m| m.1 != Moment::Streak));
        assert!(brief(&report(&p, day + 8.0 * HOUR, ZONE)).contains("Chuỗi ngày học: 5 ngày"));
        let set = |t: u8| Settings { task: t, ..Settings::default() };
        assert_eq!(next_surprise(0.0, 0, 0.5, set(0)), None);
        assert!(next_surprise(0.0, 0, 1.0, set(3)).unwrap() < next_surprise(0.0, 0, 0.0, set(2)).unwrap() && next_surprise(0.0, 0, 1.0, set(2)).unwrap() < next_surprise(0.0, 0, 0.0, set(1)).unwrap());
        // Mức nhắn tin cũng quyết định việc giục và mắng.
        let (made, due) = (day + 8.0 * HOUR, day + 12.0 * HOUR);
        assert_eq!([0, 1, 2].map(|k| nag(0, made, due, due - 1000.0, 11, k).is_some()), [false, false, true]);
        assert_eq!([0, 1, 2].map(|k| nag(0, made, due, due + 1000.0, 12, k).is_some()), [false, true, true]);
        assert_eq!([0, 1, 2].map(|k| nag(2, made, due, due + 4.0 * HOUR, 16, k).is_some()), [false, false, true]);
    }
}
