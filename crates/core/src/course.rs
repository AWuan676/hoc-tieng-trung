//! Quy trình học theo sách: mỗi bài gồm khởi động, từ mới, ba bài khóa, ngữ pháp, luyện tập, viết chữ, rồi bài tập về nhà.
use std::sync::OnceLock;

pub struct Line { pub who: char, pub zh: &'static str, pub py: &'static str, pub vi: &'static str }
pub struct Text { pub title: &'static str, pub lines: Vec<Line>, pub ask: &'static str, pub right: &'static str, pub wrong: [&'static str; 2] }
pub struct Point { pub title: &'static str, pub body: &'static str, pub examples: Vec<Line> }
pub struct Unit { pub goals: Vec<&'static str>, pub texts: Vec<Text>, pub points: Vec<Point> }

pub fn units() -> &'static [Unit] {
    static UNITS: OnceLock<Vec<Unit>> = OnceLock::new();
    UNITS.get_or_init(|| { let mut u = parse(include_str!("../course.txt")); u.extend(parse(include_str!("../grammar.txt"))); u })
}

fn parse(src: &'static str) -> Vec<Unit> {
    let mut units: Vec<Unit> = vec![];
    for l in src.lines().map(str::trim_end).filter(|l| !l.is_empty()) {
        let f: Vec<&'static str> = l.split('|').collect();
        let at = |i: usize| f.get(i).copied().unwrap_or("");
        let line = |who| Line { who, zh: at(1), py: at(2), vi: at(3) };
        if l.starts_with('#') {
            units.push(Unit { goals: f.get(3..).unwrap_or(&[]).to_vec(), texts: vec![], points: vec![] });
            continue;
        }
        let Some(u) = units.last_mut() else { continue };
        match f[0] {
            "T" => u.texts.push(Text { title: at(1), lines: vec![], ask: "", right: "", wrong: ["", ""] }),
            "A" | "B" => if let Some(t) = u.texts.last_mut() { t.lines.push(line(if f[0] == "A" { 'A' } else { 'B' })) },
            "Q" => if let Some(t) = u.texts.last_mut() { (t.ask, t.right, t.wrong) = (at(1), at(2), [at(3), at(4)]) },
            "G" => u.points.push(Point { title: at(1), body: at(2), examples: vec![] }),
            "E" => if let Some(p) = u.points.last_mut() { p.examples.push(line('A')) },
            _ => {}
        }
    }
    units
}

/// Tên file âm thanh của một câu do giọng `who` đọc (FNV-1a).
pub fn voice(who: char, zh: &str) -> String {
    let mut h = 0x811c9dc5u32;
    let mut buf = [0; 4];
    for b in who.encode_utf8(&mut buf).bytes().chain(zh.bytes()) { h = (h ^ b as u32).wrapping_mul(0x01000193); }
    format!("{h:08x}")
}

type Span = (u16, u16);

/// Chỗ của một bài trong sách giấy: số trang in, và số bài nghe.
pub struct Place { pub texts: Vec<Span>, pub warm: Span, pub drill: Span, pub workbook: Span, pub tracks: usize }

/// `quyển bài | đầu cuối | trang khởi động | trang từng bài khóa | trang luyện tập | đầu cuối sách bài tập | số bài nghe sách bài tập`
pub fn place(n: usize) -> &'static Place {
    static PLACES: OnceLock<Vec<Place>> = OnceLock::new();
    &PLACES.get_or_init(|| include_str!("../pages.txt").lines().filter(|l| !l.is_empty()).map(|l| {
        let v: Vec<Vec<u16>> = l.split('|').map(|f| f.split_whitespace().filter_map(|x| x.parse().ok()).collect()).collect();
        let (end, drill) = (v[1][1], v[4][0]);
        // Mỗi bài khóa kéo dài tới trang bài khóa sau bắt đầu (hai phần có thể chung một trang).
        let texts = v[3].iter().enumerate().map(|(i, s)| (*s, *v[3].get(i + 1).unwrap_or(&drill))).collect();
        Place { texts, warm: (v[1][0], v[3][0].max(v[1][0])), drill: (drill, end), workbook: (v[5][0], v[5][1]), tracks: v[6][0] as usize }
    }).collect())[n - 1]
}

/// Các bước của một bài, đúng thứ tự phải làm trong sách.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Step { Warm, Words, Text(usize), Grammar, Drill, Chars, Workbook, Notebook, Homework }

pub fn steps(n: usize) -> Vec<Step> {
    let mut s = vec![Step::Warm, Step::Words];
    s.extend((1..=place(n).texts.len()).map(Step::Text));
    s.extend([Step::Grammar, Step::Drill, Step::Chars, Step::Workbook, Step::Notebook, Step::Homework]);
    s
}
impl Step {
    pub fn name(self) -> String {
        match self {
            Step::Warm => "Khởi động".into(), Step::Words => "Từ mới".into(), Step::Text(k) => format!("Bài khóa {k}"), Step::Grammar => "Ngữ pháp".into(),
            Step::Drill => "Luyện tập tổng hợp".into(), Step::Chars => "Viết chữ Hán".into(), Step::Workbook => "Sách bài tập".into(), Step::Notebook => "Viết vở".into(), Step::Homework => "Bài tập chấm điểm".into(),
        }
    }
    /// Bước thuộc phần bài tập, tính theo hạn nộp bài.
    pub fn is_homework(self) -> bool { matches!(self, Step::Workbook | Step::Notebook | Step::Homework) }
}
/// Trang sách cần mở ở một bước: (mặt sách, trang đầu, trang cuối). Bước làm trên web thì không cần.
pub fn pages(n: usize, step: Step) -> Option<(char, u16, u16)> {
    let p = place(n);
    match step {
        Step::Warm | Step::Words => Some(('s', p.warm.0, p.warm.1)), Step::Text(k) => p.texts.get(k - 1).map(|t| ('s', t.0, t.1)),
        Step::Drill => Some(('s', p.drill.0, p.drill.1)), Step::Workbook => Some(('b', p.workbook.0, p.workbook.1)), _ => None,
    }
}
/// Một buổi học: vài bước liền nhau, học một lần là xong. Mỗi bài khóa một buổi; bài tập về nhà nằm ở hai buổi cuối.
pub fn sessions(n: usize) -> Vec<std::ops::Range<usize>> {
    let t = place(n).texts.len();
    let mut s = vec![0..2];
    s.extend((0..t).map(|k| 2 + k..3 + k));
    s.extend([2 + t..5 + t, 5 + t..6 + t, 6 + t..8 + t]);
    s
}
pub fn session_of(n: usize, step: usize) -> usize { sessions(n).iter().position(|s| s.contains(&step)).unwrap_or(0) }
/// Khối lượng của một bài, để người học biết trước phải làm bao nhiêu. Số phút là ước lượng cho người mới.
pub struct Load { /** Từng buổi: số phút, và việc phải làm của từng bước. */ pub sessions: Vec<(u32, Vec<String>)>, pub minutes: u32, pub words: usize, /** Lượt chép từ vào vở. */ pub copies: usize, /** Câu bài tập, chưa kể bài test. */ pub questions: usize, pub test: usize, pub pass: usize }
pub fn load(n: usize) -> Load {
    let (words, points, note, all) = (book().of(n).len(), &units()[n - 1].points, notebook(n, |_| false), steps(n));
    let copies = note.focus.iter().map(|f| f.1 as usize).sum::<usize>() + 2 * note.light.len();
    let book_q = sheet(n).len();
    let test = if is_review(n) { 30 } else { 20 };
    let pass = (test as f64 * PASS).ceil() as usize;
    let work = |s: Step| -> (f64, String) { match s {
        Step::Warm => (5.0, "Khởi động: đoán nghĩa vài từ".into()),
        Step::Words => (5.0 + 1.2 * words as f64, format!("Học {words} từ mới bằng flashcard")),
        Step::Text(k) => { let more = units()[n - 1].texts.get(k - 1).is_some(); (if more { 25.0 } else { 20.0 }, format!("Bài khóa {k}: nghe 2 lần, đọc to theo từng câu{}", if more { ", thêm 1 hội thoại" } else { "" })) }
        Step::Grammar => { let ex: usize = points.iter().map(|p| p.examples.len()).sum(); (6.0 * points.len() as f64 + 0.5 * ex as f64, format!("{} điểm ngữ pháp, đọc to {ex} câu ví dụ", points.len())) }
        Step::Drill => (20.0, "Phần luyện tập trong sách và 10 câu trên web".into()),
        Step::Chars => { let c = characters(n); (2.0 * c.len() as f64, format!("Tập viết {} chữ {}", c.len(), c.iter().collect::<String>())) }
        Step::Workbook => if book_q > 0 { (10.0 + 0.9 * book_q as f64, format!("Sách bài tập: {book_q} câu, {} bài nghe", place(n).tracks)) } else { (20.0, format!("Sách bài tập: luyện phát âm, {} bài nghe", place(n).tracks)) },
        Step::Notebook => (0.25 * copies as f64 + 1.5 * (note.copy.len() + note.hear.len()) as f64 + 2.0 * note.translate.len() as f64, format!("Vở: chép từ {copies} lượt, chép {} câu, nghe chép {} câu, dịch {} câu", note.copy.len(), note.hear.len(), note.translate.len())),
        Step::Homework => (0.75 * test as f64, format!("Bài test {test} câu{}, đúng {pass} câu là đạt", if test == 30 { " tổng kết ba bài" } else { "" })),
    } };
    let sessions: Vec<(u32, Vec<String>)> = sessions(n).into_iter().map(|r| { let w: Vec<_> = r.map(|i| work(all[i])).collect(); ((w.iter().map(|x| x.0).sum::<f64>() / 5.0).ceil() as u32 * 5, w.into_iter().map(|x| x.1).collect()) }).collect();
    Load { minutes: sessions.iter().map(|s| s.0).sum(), sessions, words, copies, questions: 10 + book_q, test, pass }
}
/// Chia dải trang dài thành các phần không quá ba trang, phần nào cũng đều nhau.
pub fn parts(a: u16, b: u16) -> Vec<(u16, u16)> {
    let len = b.max(a) - a + 1;
    let k = len.div_ceil(3);
    (0..k).map(|i| (a + i * len / k, a + (i + 1) * len / k - 1)).collect()
}
/// Bài chấm điểm đạt từ 60% trở lên, như điểm đỗ HSK.
pub const PASS: f64 = 0.6;

/// Bước kế tiếp phải làm; `None` khi đã xong cả bài.
pub fn next_step(n: usize, done: u32) -> Option<usize> {
    (0..steps(n).len()).find(|i| done & (1 << i) == 0)
}
pub fn share(n: usize, done: u32) -> f64 {
    let all = steps(n).len();
    (0..all).filter(|i| done & (1 << i) != 0).count() as f64 / all as f64
}

/// Số lựa chọn của từng câu trong sách bài tập: 3 là A B C, 0 là tự viết.
pub fn sheet(n: usize) -> Vec<u8> {
    let l = book().lesson(n);
    let runs: &[(u8, usize)] = match (l.book, l.no) {
        (1, 1..=3) => &[],
        (1, _) => &[(3, 5), (4, 3), (3, 2), (4, 6), (3, 4)],
        (2, _) => &[(3, 3), (4, 3), (3, 4), (4, 3), (5, 8), (3, 3), (4, 3), (0, 3)],
        _ => &[(4, 3), (3, 7), (6, 10), (3, 4), (0, 6)],
    };
    runs.iter().flat_map(|(k, c)| std::iter::repeat_n(*k, *c)).collect()
}

pub const DAY: f64 = 86_400_000.0;

/// Lịch học. `day0` là 0 giờ (giờ địa phương) của ngày bắt đầu `first`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Plan { pub day0: f64, pub first: usize, pub pace: u32, pub hour: u32 }

impl Plan {
    pub fn encode(&self) -> String { format!("{},{},{},{}", self.day0, self.first, self.pace, self.hour) }
    pub fn decode(s: &str) -> Option<Plan> {
        let mut p = s.split(',');
        let plan = Plan { day0: p.next()?.parse().ok()?, first: p.next()?.parse().ok()?, pace: p.next()?.parse().ok()?, hour: p.next()?.parse().ok()? };
        (plan.day0.is_finite() && plan.first > 0 && (1..=14).contains(&plan.pace) && plan.hour < 24).then_some(plan)
    }
    /// Hạn học xong và hạn nộp bài tập của bài `n`, là cuối ngày. Nhịp từ 2 ngày trở lên thì ngày cuối dành cho bài tập.
    pub fn due(&self, n: usize) -> (f64, f64) {
        let end = self.day0 + (n.max(self.first) - self.first + 1) as f64 * self.pace as f64 * DAY - 1.0;
        (if self.pace > 1 { end - DAY } else { end }, end)
    }
    /// Số ngày phải lùi cả lịch để hạn `due` thành cuối ngày thứ `days` kể từ hạn cũ, hoặc từ hôm nay nếu đã trễ.
    pub fn shift(due: f64, today: f64, days: u32) -> f64 {
        ((today + DAY - 1.0 - due) / DAY).round().max(0.0) + days as f64
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    HearWord, HearSentence, Meaning, Blank, Order, Reply,
    /** Chữ hay câu tiếng Trung, chọn nghĩa. */ Gloss, /** Chọn phiên âm. */ Sound, /** Hai dòng: chữ, rồi lời khẳng định để phán đúng sai. */ TrueFalse, /** Chọn điểm ngữ pháp. */ Point, /** Đọc hội thoại, dòng cuối là câu hỏi. */ Read,
    /** Nghe từ, chọn chữ Hán. */ HearHan, /** Nghe từ, chọn phiên âm. */ HearSound, /** Nghe câu, chọn từ còn thiếu. */ HearBlank, /** Nghe câu rồi xếp lại đúng như đã nghe. */ HearOrder, /** Nghe câu hỏi, chọn câu đáp. */ HearReply,
    /** Có nghĩa, bấm nghe từng tiếng rồi chọn; `options` là các từ để đọc. */ PickSound, /** Nghe rồi gõ phiên âm; `options` chỉ có đáp án. */ Type, /** Ghép tiếng với chữ; `options` là các từ. */ Pair,
}
impl Kind {
    /// Dạng xếp mảnh: `options` là các mảnh theo thứ tự đúng.
    pub fn is_order(self) -> bool { matches!(self, Kind::Order | Kind::HearOrder) }
    /// Dạng phải nghe mới làm được, nên vào câu là tự phát tiếng.
    pub fn is_heard(self) -> bool { matches!(self, Kind::HearWord | Kind::HearSentence | Kind::HearHan | Kind::HearSound | Kind::HearBlank | Kind::HearOrder | Kind::HearReply | Kind::Type) }
}

/// Một câu hỏi: `prompt` để đọc, `sound` để nghe, `answer` là vị trí đúng trong `options`.
pub struct Task { pub kind: Kind, pub prompt: String, pub note: String, pub sound: Option<(char, String)>, pub options: Vec<String>, pub answer: usize, /** Từ mà câu này kiểm tra. */ pub word: &'static str }
impl Task {
    /// Đề đủ và chỉ có một đáp án đúng.
    pub fn is_sound(&self) -> bool {
        let mut o = self.options.clone();
        o.sort();
        o.dedup();
        let least = match self.kind { Kind::TrueFalse => 2, Kind::Type => 1, _ => 3 };
        self.answer < self.options.len() && self.options.len() >= least && self.options.iter().all(|x| !x.is_empty()) && (self.kind.is_order() || o.len() == self.options.len()) && (self.sound.is_some() || !self.kind.is_heard())
    }
}

use crate::words::{Word, book, shuffle};

/// Bài sắp xếp câu: các mảnh theo thứ tự đúng nằm trong `options`; người học phải xếp lại.
pub fn order_of(l: &Line) -> Option<Task> { order(l) }
fn order(l: &Line) -> Option<Task> {
    let mut parts = pieces(l.zh, l.py)?;
    if !(3..=8).contains(&parts.len()) { return None; }
    let tail = l.zh.chars().last().filter(|c| "。！？".contains(*c)).map(String::from).unwrap_or_default();
    parts.retain(|p| !p.is_empty());
    Some(Task { kind: Kind::Order, prompt: tail, note: l.vi.into(), sound: Some((l.who, l.zh.into())), options: parts, answer: 0, word: "" })
}

/// Cắt câu chữ Hán theo ranh giới từ của phiên âm. `None` nếu câu có dấu ngắt giữa hoặc số âm tiết không khớp.
fn pieces(zh: &str, py: &str) -> Option<Vec<String>> {
    let body = zh.trim_end_matches(['。', '！', '？']);
    if body.contains(['，', '。', '！', '？', '、', '：']) { return None; }
    let mut chars = body.chars().peekable();
    let mut out = vec![];
    for word in py.trim_end_matches(['.', '!', '?']).split(' ') {
        let n = syllables(word)?;
        let mut piece: String = chars.by_ref().take(n).collect();
        // Vần cuộn lưỡi: 哪儿 là một âm tiết nhưng hai chữ.
        if word.ends_with('r') && word != "er" && chars.peek() == Some(&'儿') { piece.push(chars.next()?); }
        if piece.chars().count() < n { return None; }
        out.push(piece);
    }
    chars.next().is_none().then_some(out)
}
/// Đếm âm tiết: mỗi cụm nguyên âm là một, trừ nơi có dấu cách âm hoặc hai nguyên âm mang dấu thanh.
fn syllables(word: &str) -> Option<usize> {
    let plain = |c: char| match c { 'ā' | 'á' | 'ǎ' | 'à' => 'a', 'ē' | 'é' | 'ě' | 'è' => 'e', 'ī' | 'í' | 'ǐ' | 'ì' => 'i', 'ō' | 'ó' | 'ǒ' | 'ò' => 'o', 'ū' | 'ú' | 'ǔ' | 'ù' => 'u', 'ǖ' | 'ǘ' | 'ǚ' | 'ǜ' => 'ü', _ => c };
    let (mut n, mut inside) = (0, false);
    for c in word.to_lowercase().chars() {
        let v = "aeiouü".contains(plain(c));
        if v && !inside { n += 1; }
        inside = v;
    }
    (n > 0).then_some(n)
}

/// Khởi động: ghép từ với nghĩa.
pub fn warm_up(n: usize, mut rand: impl FnMut() -> f64) -> Vec<&'static Word> {
    let mut w: Vec<_> = book().of(n).iter().collect();
    shuffle(&mut w, &mut rand);
    w.truncate(6);
    w
}

/// Luyện tập tổng hợp: nghe trước, đọc sau.
pub fn practice(n: usize, mut rand: impl FnMut() -> f64) -> Vec<Task> {
    crate::exam::paper(&[n], 4, 6, &mut rand)
}
/// Sách có phần tổng kết sau mỗi ba bài.
pub fn is_review(n: usize) -> bool { book().lesson(n).no.is_multiple_of(3) }
/// Bài tập về nhà: nghe rồi đọc, như đề HSK. Cứ ba bài thì là bài tổng kết ba bài đó.
pub fn homework(n: usize, mut rand: impl FnMut() -> f64) -> Vec<Task> {
    if is_review(n) { crate::exam::paper(&[n - 2, n - 1, n], 15, 15, &mut rand) } else { crate::exam::paper(&[n], 10, 10, &mut rand) }
}

/// Bốn chữ cần tập viết của bài, ưu tiên chữ chưa gặp ở bài trước.
pub fn characters(n: usize) -> Vec<char> {
    let seen: Vec<char> = book().words.iter().filter(|w| w.lesson < n).flat_map(|w| w.zh.chars()).collect();
    let mut out = vec![];
    for c in book().of(n).iter().flat_map(|w| w.zh.chars()) {
        if out.len() < 4 && !seen.contains(&c) && !out.contains(&c) { out.push(c); }
    }
    // Bài ít chữ mới thì ôn thêm chữ khác trong bài.
    for c in book().of(n).iter().flat_map(|w| w.zh.chars()) {
        if out.len() < 4 && !out.contains(&c) { out.push(c); }
    }
    out
}

/// Bài viết vở của một bài: làm bằng bút trên giấy, web chỉ giao, đọc cho chép và đưa bài mẫu.
pub struct Notebook {
    /// Từ trọng tâm và số lần chép.
    pub focus: Vec<(&'static Word, u16)>,
    /// Từ còn lại, mỗi từ chép hai lần.
    pub light: Vec<&'static Word>,
    /// Câu mẫu để chép, câu để nghe chép, câu để tự dịch.
    pub copy: Vec<&'static Word>,
    pub hear: Vec<&'static Word>,
    pub translate: Vec<&'static Word>,
}
/// Chữ càng nhiều nét càng phải chép nhiều; từ hay quên (`weak`) thêm năm lần.
pub fn notebook(n: usize, weak: impl Fn(&str) -> bool) -> Notebook {
    let words = book().of(n);
    let seen: Vec<char> = book().words.iter().filter(|w| w.lesson < n).flat_map(|w| w.zh.chars()).collect();
    let mut order: Vec<&Word> = words.iter().collect();
    // Có chữ chưa gặp ở bài trước thì ưu tiên, rồi tới chữ nhiều nét.
    order.sort_by_key(|w| (!weak(w.zh), !w.zh.chars().any(|c| !seen.contains(&c)), std::cmp::Reverse(w.strokes)));
    let cut = order.len().min(8);
    let times = |w: &Word| match w.strokes as usize / w.zh.chars().count() { 0..=5 => 5, 6..=9 => 8, _ => 10 } + if weak(w.zh) { 5 } else { 0 };
    let focus = order[..cut].iter().map(|w| (*w, times(w))).collect();
    // Câu ví dụ chia đều cho ba phần, không trùng câu nào.
    let mut lines: Vec<&Word> = vec![];
    for w in words { if w.ex.chars().count() >= 5 && !lines.iter().any(|x| x.ex == w.ex) { lines.push(w); } }
    let part = (lines.len() / 3).clamp(1, 4);
    let take = |k: usize| lines.iter().skip(k).step_by(3).take(part).copied().collect();
    Notebook { focus, light: order[cut..].to_vec(), copy: take(0), hear: take(1), translate: take(2) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dice(seed: f64) -> impl FnMut() -> f64 { let mut x = seed; move || { x = (x * 997.13 + 0.071).fract(); x } }

    #[test]
    fn course_follows_the_book() {
        let (u, b) = (units(), book());
        assert_eq!(u.len(), 48);
        let mut last = (0, 0, 0);
        for (i, u) in u.iter().enumerate() {
            let (n, l, p) = (i + 1, &b.lessons[i], place(i + 1));
            assert!(!u.points.is_empty() && u.points.iter().all(|p| !p.examples.is_empty()), "ngữ pháp bài {n}");
            assert_eq!(p.texts.len(), if l.book == 1 { 3 } else { 4 });
            if last.0 != l.book { last = (l.book, 0, 0); }
            assert_eq!((p.warm.0, p.workbook.0), (last.1 + 1, last.2 + 1), "trang phải liền nhau, bài {n}");
            assert!(p.texts.windows(2).all(|w| w[0].0 <= w[1].0 && w[0].1 == w[1].0) && p.texts[0].0 >= p.warm.0 && p.drill.0 >= p.texts[p.texts.len() - 1].0 && p.drill.1 >= p.drill.0, "bài {n}");
            last = (l.book, p.drill.1, p.workbook.1);
            assert_eq!(characters(n).len(), 4, "bài {n}");
            assert_eq!(sheet(n).len(), match (l.book, l.no) { (1, 1..=3) => 0, (1, _) => 20, _ => 30 });
            if l.book > 1 { continue; }
            assert_eq!(u.texts.len(), 3);
            assert!(!u.goals.is_empty());
            for t in &u.texts {
                assert!(t.lines.len() >= 3 && !t.right.is_empty() && !t.wrong.contains(&"") && !t.wrong.contains(&t.right));
                assert!(t.lines.iter().all(|l| !l.vi.is_empty() && !l.py.is_empty()));
            }
        }
    }

    #[test]
    fn every_exercise_is_complete_and_answerable() {
        for n in 1..=48 {
            for seed in 1..25 {
                let mut r = dice(seed as f64 / 26.0);
                let (p, h) = (practice(n, &mut r), homework(n, &mut r));
                assert_eq!((p.len(), h.len()), (10, if is_review(n) { 30 } else { 20 }), "bài {n}");
                for t in p.iter().chain(&h) { assert!(t.is_sound(), "bài {n} {:?} {}", t.kind, t.note); }
            }
        }
    }

    #[test]
    fn sentences_split_on_word_boundaries() {
        assert_eq!(pieces("你去哪儿？", "Nǐ qù nǎr?").unwrap(), ["你", "去", "哪儿"]);
        assert_eq!(pieces("明天我请你吃晚饭。", "Míngtiān wǒ qǐng nǐ chī wǎnfàn.").unwrap(), ["明天", "我", "请", "你", "吃", "晚饭"]);
        assert!(pieces("老师，您好！", "Lǎoshī, nín hǎo!").is_none());
    }

    #[test]
    fn notebook_is_doable() {
        for n in 1..=48 {
            let b = notebook(n, |_| false);
            assert_eq!(b.focus.len() + b.light.len(), book().of(n).len());
            assert!(b.focus.iter().all(|f| (5..=10).contains(&f.1)));
            assert!(!b.copy.is_empty() && !b.hear.is_empty() && !b.translate.is_empty(), "bài {n} thiếu câu");
            assert!(b.hear.iter().all(|h| !b.copy.iter().chain(&b.translate).any(|c| c.ex == h.ex)));
        }
        let w = book().of(1)[0].zh;
        assert!(notebook(1, |x| x == w).focus[0].0.zh == w);
    }

    #[test]
    fn deadlines_and_locks() {
        let p = Plan { day0: 0.0, first: 1, pace: 3, hour: 20 };
        assert_eq!(p.due(1), (2.0 * DAY - 1.0, 3.0 * DAY - 1.0));
        assert_eq!(p.due(2).1, 6.0 * DAY - 1.0);
        assert_eq!(Plan { pace: 1, ..p }.due(1), (DAY - 1.0, DAY - 1.0));
        // Dời lịch từ bài 4: bài 4 là bài đầu của lịch mới.
        assert_eq!(Plan { first: 4, ..p }.due(4).1, 3.0 * DAY - 1.0);
        // Xin dời: chưa trễ thì cộng vào hạn cũ, đã trễ thì tính từ hôm nay.
        assert_eq!(Plan::shift(p.due(1).0, 0.0, 2), 2.0);
        assert_eq!(Plan::shift(p.due(1).0, 6.0 * DAY, 1), 6.0);
        assert_eq!(Plan { day0: 6.0 * DAY, ..p }.due(1).0, 8.0 * DAY - 1.0);
        assert_eq!(Plan::decode(&p.encode()), Some(p));
        assert_eq!(Plan::decode("1,1,0,5"), None);
        assert_eq!((next_step(1, 0), next_step(1, 0b1), next_step(1, 0b101), next_step(1, 0x3ff)), (Some(0), Some(1), Some(1), Some(10)));
        assert_eq!((steps(1).len(), steps(16).len()), (11, 12));
    }

    #[test]
    fn sessions_cover_every_step_with_few_pages() {
        for n in 1..=book().lessons.len() {
            let all = sessions(n);
            assert_eq!(all.iter().flat_map(|s| s.clone()).collect::<Vec<_>>(), (0..steps(n).len()).collect::<Vec<_>>());
            // Mỗi buổi thuộc trọn một phần: học theo sách, hoặc bài tập về nhà.
            for s in &all { let home = steps(n)[s.start].is_homework(); assert!(s.clone().all(|i| steps(n)[i].is_homework() == home)); }
            for st in steps(n) { if let Some((_, a, b)) = pages(n, st) { assert!(a <= b, "bài {n}"); let p = parts(a, b); assert!(p.iter().all(|x| x.0 <= x.1 && x.1 - x.0 < 3)); assert_eq!((p[0].0, p[p.len() - 1].1), (a, b)); assert!(p.windows(2).all(|w| w[1].0 == w[0].1 + 1)); } }
        }
        for n in 1..=book().lessons.len() {
            let l = load(n);
            assert_eq!((l.sessions.len(), l.words), (sessions(n).len(), book().of(n).len()));
            assert_eq!((l.test, l.pass), (homework(n, dice(0.3)).len(), if is_review(n) { 18 } else { 12 }), "bài {n}");
            assert!(l.sessions.iter().all(|s| (10..=90).contains(&s.0)), "bài {n}: {:?}", l.sessions.iter().map(|s| s.0).collect::<Vec<_>>());
        }
        assert_eq!(practice(5, dice(0.2)).len(), 10);
        assert_eq!(parts(13, 21), [(13, 15), (16, 18), (19, 21)]);
        assert_eq!(parts(1, 4), [(1, 2), (3, 4)]);
    }
}
