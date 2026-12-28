//! Đề do người học xin: hiểu câu xin (dạng, số câu, bài nào, phần nào), rồi dựng câu hỏi từ dữ liệu của sách.
//! Cả đề nằm gọn trong một mã ngắn kèm hạt ngẫu nhiên, nên máy nào mở mã đó cũng ra đúng một đề.
use crate::{course::{self, Kind, Line, Point, Task, units}, words::{Word, book, han, shuffle}};

pub const MOST: usize = 200;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Form { Choice, TrueFalse, Cards, Blank, Order, Listen, Mix, Type, Pair }
const FORMS: [(Form, char, &str); 9] = [(Form::Choice, 'c', "trắc nghiệm"), (Form::TrueFalse, 't', "đúng sai"), (Form::Cards, 'f', "flashcard"), (Form::Blank, 'b', "điền từ"), (Form::Order, 'o', "xếp câu"), (Form::Listen, 'l', "nghe"), (Form::Mix, 'm', "đủ dạng"), (Form::Type, 'd', "nghe rồi gõ phiên âm"), (Form::Pair, 'p', "ghép cặp")];
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Part { All, Words, Grammar, Text, Sound }
const PARTS: [(Part, char, &str); 5] = [(Part::All, 'a', ""), (Part::Words, 'w', "từ vựng"), (Part::Grammar, 'g', "ngữ pháp"), (Part::Text, 't', "câu và hội thoại"), (Part::Sound, 's', "phiên âm")];
#[derive(Clone, PartialEq, Debug)]
pub enum Scope { /** Số bài chung, 1 tới 48. */ Lessons(Vec<usize>), /** Vị trí từ trong sách. */ Words(Vec<usize>), /** Một chữ hay mẫu câu, như 了. */ Token(String) }
#[derive(Clone, PartialEq, Debug)]
pub struct Exam { pub forms: Vec<Form>, pub count: usize, pub scope: Scope, pub part: Part, pub seed: u32 }

const TAG: &str = "[[DE:";
/// Tách đề gắn ở cuối tin của lão.
pub fn split(text: &str) -> (String, Option<Exam>) {
    let Some(a) = text.find(TAG) else { return (text.to_string(), None) };
    let end = text[a..].find("]]").map_or(text.len(), |e| a + e);
    (text[..a].trim_end().to_string(), Exam::decode(&text[a + TAG.len()..end]))
}
impl Exam {
    pub fn tag(&self) -> String { format!("{TAG}{}]]", self.encode()) }
    pub fn encode(&self) -> String {
        let join = |v: &[usize]| v.iter().map(|n| n.to_string()).collect::<Vec<_>>().join("_");
        let scope = match &self.scope { Scope::Lessons(v) => format!("L{}", join(v)), Scope::Words(v) => format!("W{}", join(v)), Scope::Token(s) => format!("T{}", s.chars().map(|c| format!("{:x}", c as u32)).collect::<Vec<_>>().join("_")) };
        format!("{}.{}.{scope}.{}.{}", self.forms.iter().filter_map(|f| FORMS.iter().find(|x| x.0 == *f)).map(|x| x.1).collect::<String>(), self.count, PARTS.iter().find(|p| p.0 == self.part).map_or('a', |p| p.1), self.seed)
    }
    /// Mã đi qua đường dẫn nên phải coi như chữ lạ: sai chỗ nào là bỏ.
    pub fn decode(s: &str) -> Option<Exam> {
        let f: Vec<&str> = s.trim().split('.').collect();
        let [forms, count, scope, part, seed] = f[..] else { return None };
        let forms: Vec<Form> = forms.chars().map(|c| FORMS.iter().find(|x| x.1 == c).map(|x| x.0)).collect::<Option<_>>()?;
        let list = |s: &str, max: usize| s.split('_').map(|n| n.parse::<usize>().ok().filter(|n| *n < max)).collect::<Option<Vec<_>>>();
        let scope = match (scope.get(..1)?, scope.get(1..)?) {
            ("L", v) => Scope::Lessons(list(v, book().lessons.len() + 1)?.into_iter().filter(|n| *n > 0).collect()),
            ("W", v) => Scope::Words(list(v, book().words.len())?),
            ("T", v) => Scope::Token(v.split('_').map(|h| u32::from_str_radix(h, 16).ok().and_then(char::from_u32).filter(|c| han(*c))).collect::<Option<String>>()?),
            _ => return None,
        };
        if forms.is_empty() || matches!(&scope, Scope::Lessons(v) if v.is_empty()) { return None; }
        Some(Exam { forms, count: count.parse::<usize>().ok()?.clamp(1, MOST), scope, part: PARTS.iter().find(|p| part.starts_with(p.1))?.0, seed: seed.parse().ok()? })
    }
    pub fn is_cards(&self) -> bool { self.forms.contains(&Form::Cards) }
    pub fn title(&self) -> String { if self.is_cards() { format!("{} flashcard", self.count) } else { format!("{} câu {}", self.count, self.forms.iter().filter_map(|f| FORMS.iter().find(|x| x.0 == *f)).map(|x| x.2).collect::<Vec<_>>().join(" và ")) } }
    pub fn about(&self) -> String {
        let part = PARTS.iter().find(|p| p.0 == self.part).map_or("", |p| p.2);
        let place = match &self.scope { Scope::Lessons(v) => lessons_name(v), Scope::Words(v) => { let w: Vec<&str> = v.iter().take(5).map(|i| book().words[*i].zh).collect(); format!("{} từ: {}{}", v.len(), w.join(" "), if v.len() > 5 { "…" } else { "" }) } Scope::Token(s) => format!("cách dùng {s}") };
        if part.is_empty() || matches!(self.scope, Scope::Token(_)) { place } else { format!("{place}, {part}") }
    }
    /// Từ cho bộ flashcard. Phạm vi không đủ từ thì lấy thêm từ các bài trước, rồi bài sau, cùng quyển.
    pub fn cards(&self) -> Vec<&'static Word> {
        let mut r = dice(self.seed);
        let mut own = Stuff::of(self).words;
        shuffle(&mut own, &mut r);
        let last = own.iter().map(|w| w.lesson).max().unwrap_or(1);
        let v = book().lesson(last).book;
        let mut more: Vec<&Word> = book().words.iter().filter(|w| book().lesson(w.lesson).book == v && !own.iter().any(|x| x.zh == w.zh)).collect();
        more.sort_by_key(|w| if w.lesson <= last { last - w.lesson } else { 100 + w.lesson });
        own.extend(more);
        own.truncate(self.count);
        own
    }
    /// Số từ thật sự nằm trong phạm vi được xin.
    pub fn own_words(&self) -> usize { match &self.scope { Scope::Lessons(v) => v.iter().map(|n| book().lesson(*n).len).sum(), Scope::Words(v) => v.len(), Scope::Token(s) => book().words.iter().filter(|w| w.zh == s || (s.chars().count() == 1 && w.zh.contains(s.as_str()))).count() } }
    pub fn build(&self) -> Vec<Task> { self.compose().0 }
    /// Dựng đề, kèm số câu lấy đúng trong phạm vi được xin. Phạm vi hết câu không trùng thì mượn dần từ bài gần nhất cùng quyển.
    pub fn compose(&self) -> (Vec<Task>, usize) {
        let mut r = dice(self.seed);
        let mut gens: Vec<Gen> = vec![];
        for f in &self.forms { for g in gens_of(*f, self.part) { if !gens.contains(&g) { gens.push(g); } } }
        let (mut out, mut seen): (Vec<Task>, std::collections::HashSet<String>) = (vec![], Default::default());
        let stuff = Stuff::of(self);
        for _ in 0..4 { self.draw(&stuff, &gens, &mut out, &mut seen, false, &mut r); }
        let own = out.len();
        if own < self.count {
            let mine = match &self.scope { Scope::Lessons(v) => v.clone(), _ => { let mut v: Vec<usize> = stuff.words.iter().map(|w| w.lesson).collect(); v.sort(); v.dedup(); if v.is_empty() { v.push(1); } v } };
            let last = mine.iter().copied().max().unwrap_or(1);
            let mut near: Vec<usize> = book().volume(book().lesson(last).book).filter(|n| !matches!(self.scope, Scope::Lessons(_)) || !mine.contains(n)).collect();
            near.sort_by_key(|n| if *n <= last { last - n } else { 100 + n });
            for n in near {
                if out.len() >= self.count { break; }
                let more = Stuff::of(&Exam { scope: Scope::Lessons(vec![n]), ..self.clone() });
                for _ in 0..2 { self.draw(&more, &gens, &mut out, &mut seen, false, &mut r); }
            }
        }
        // Mượn cả quyển vẫn thiếu thì mới hỏi lại, với đáp án nhiễu khác.
        for _ in 0..40 { if out.len() >= self.count { break; } self.draw(&stuff, &gens, &mut out, &mut seen, true, &mut r); }
        (out, own)
    }
    /// Một lượt qua kho: mỗi dạng một hàng đợi riêng, lần lượt lấy mỗi hàng một câu cho đều tay.
    fn draw(&self, stuff: &Stuff, gens: &[Gen], out: &mut Vec<Task>, seen: &mut std::collections::HashSet<String>, again: bool, r: &mut impl FnMut() -> f64) {
        let mut lanes: Vec<(Gen, Vec<usize>)> = gens.iter().map(|g| { let mut items: Vec<usize> = (0..stuff.size(*g)).collect(); shuffle(&mut items, &mut *r); (*g, items) }).collect();
        while out.len() < self.count && lanes.iter().any(|l| !l.1.is_empty()) {
            for (g, items) in lanes.iter_mut() {
                // Gặp món không ra được câu thì thử món kế, để dạng đó không bị mất lượt.
                while let Some(i) = items.pop() {
                    let Some(t) = stuff.make(*g, i, r) else { continue };
                    let key = format!("{:?}|{}|{}|{}", t.kind, t.prompt, t.options[t.answer], t.sound.as_ref().map_or("", |s| &s.1));
                    if !seen.insert(key) && !again { continue; }
                    out.push(t);
                    break;
                }
                if out.len() >= self.count { return; }
            }
        }
    }
}
/// Bài tập và bài luyện theo sách: phần nghe trước, phần đọc sau, mỗi phần lần lượt đủ dạng.
pub fn paper(lessons: &[usize], heard: usize, read: usize, r: &mut impl FnMut() -> f64) -> Vec<Task> {
    let e = Exam { forms: vec![Form::Mix], count: heard, scope: Scope::Lessons(lessons.to_vec()), part: Part::All, seed: (r() * 1e6) as u32 };
    let stuff = Stuff::of(&e);
    let (mut out, mut seen) = (vec![], Default::default());
    let mut ears = gens_of(Form::Listen, Part::All);
    let mut eyes = vec![Gen::Blank, Gen::Order, Gen::Meaning, Gen::Reply, Gen::LineGloss, Gen::Token, Gen::TfLine, Gen::Order, Gen::Sound, Gen::LinePick, Gen::Blank, Gen::Read];
    shuffle(&mut ears, &mut *r);
    shuffle(&mut eyes, &mut *r);
    for round in 0..6 { e.draw(&stuff, &ears, &mut out, &mut seen, round > 3, r); }
    let e = Exam { count: heard + read, ..e };
    for round in 0..6 { e.draw(&stuff, &eyes, &mut out, &mut seen, round > 3, r); }
    out
}
/// Bài lão giao: mỗi từ hai câu khác dạng, câu nghe đi trước như đề thật.
pub fn drill(words: &[&'static Word], style: &str, r: &mut impl FnMut() -> f64) -> Vec<Task> {
    let e = Exam { forms: vec![Form::Mix], count: words.len() * 2, scope: Scope::Words(places(words)), part: Part::Words, seed: 1 };
    let stuff = Stuff::of(&e);
    use Gen::*;
    let (one, two): (Vec<Gen>, Vec<Gen>) = match style {
        "nghe" => (vec![HearHan, PickSound, HearSound, Type, HearWord], vec![HearBlank, HearLine, HearOrder, HearTf]),
        "nghia" => (vec![Meaning, Gloss, TfWord, HearWord], vec![LineGloss, TfLine, Blank]),
        "cau" => (vec![Blank, HearBlank], vec![Order, HearOrder, LinePick]),
        _ => (vec![HearHan, Meaning, PickSound, Gloss, HearSound, Type, Sound], vec![Blank, Order, HearBlank, LineGloss, HearOrder, HearTf]),
    };
    let (mut hear, mut read) = (vec![], vec![]);
    let turn = pick(12, r);
    for i in 0..stuff.words.len() {
        for set in [&one, &two] {
            // Dạng tới lượt mà từ này không hợp thì thử dạng kế.
            let t = (0..set.len()).find_map(|k| { let g = set[(turn + i + k) % set.len()]; let at = if stuff.size(g) == stuff.words.len() && !matches!(g, LineGloss | HearLine | LinePick | TfLine | HearTf | Order | HearOrder) { Some(i) } else { stuff.rows.iter().position(|x| x.word == stuff.words[i].zh) }; stuff.make(g, at?, r) });
            if let Some(t) = t { if t.sound.is_some() && (t.kind.is_heard() || matches!(t.kind, Kind::PickSound | Kind::TrueFalse)) { hear.push(t) } else { read.push(t) } }
        }
    }
    shuffle(&mut hear, &mut *r);
    shuffle(&mut read, &mut *r);
    hear.extend(read);
    hear
}
fn dice(seed: u32) -> impl FnMut() -> f64 {
    let mut x = seed.wrapping_mul(2_654_435_761) ^ 0x9e37_79b9;
    if x == 0 { x = 1; }
    move || { x ^= x << 13; x ^= x >> 17; x ^= x << 5; x as f64 / 4_294_967_296.0 }
}
pub fn lessons_name(v: &[usize]) -> String {
    let b = book();
    let mut out: Vec<String> = vec![];
    for vol in 1..=3 {
        let mut nos: Vec<usize> = v.iter().filter(|n| b.lesson(**n).book == vol).map(|n| b.lesson(*n).no).collect();
        nos.sort();
        nos.dedup();
        if nos.is_empty() { continue; }
        let all = b.volume(vol).count();
        let run = nos.windows(2).all(|w| w[1] == w[0] + 1);
        out.push(if nos.len() == all { format!("cả quyển HSK {vol}") } else if nos.len() > 2 && run { format!("HSK {vol} bài {} tới {}", nos[0], nos[nos.len() - 1]) } else { format!("HSK {vol} bài {}", nos.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(", ")) });
    }
    out.join("; ")
}

// ---------- Kho câu của một phạm vi ----------
#[derive(Clone, Copy, PartialEq, Debug)]
enum Gen { Meaning, Gloss, HearWord, Sound, Blank, HearLine, LineGloss, LinePick, Order, Reply, Read, Body, Title, Token, TfWord, TfSound, TfLine, TfHear, TfTitle, HearHan, HearSound, HearBlank, HearOrder, HearReply, HearTf, PickSound, Type, Pair }
fn gens_of(f: Form, p: Part) -> Vec<Gen> {
    use Gen::*;
    match (f, p) {
        (Form::Choice, Part::All) => vec![Gloss, HearHan, Meaning, Blank, HearBlank, LineGloss, PickSound, HearWord, Token, Sound, HearLine, LinePick, HearSound, Reply, HearReply, Title, Body],
        (Form::Choice, Part::Words) => vec![Gloss, HearHan, Meaning, Sound, HearWord, Blank, PickSound, HearSound, HearBlank, LineGloss],
        (Form::Choice, Part::Grammar) => vec![Token, Title, LineGloss, Body, LinePick],
        (Form::Choice, Part::Text) => vec![Read, LineGloss, HearReply, LinePick, HearLine, Reply],
        (Form::Choice, Part::Sound) => vec![Sound, HearSound, PickSound, HearHan],
        (Form::TrueFalse, Part::All) => vec![TfWord, TfHear, TfLine, TfSound, HearTf, TfTitle],
        (Form::TrueFalse, Part::Words) => vec![TfWord, TfHear, TfSound, HearTf, TfLine],
        (Form::TrueFalse, Part::Grammar) => vec![TfLine, TfTitle, HearTf],
        (Form::TrueFalse, Part::Text) => vec![TfLine, HearTf],
        (Form::TrueFalse, Part::Sound) => vec![TfSound],
        (Form::Blank, Part::Grammar) => vec![Token],
        (Form::Blank, _) => vec![Blank, Token],
        (Form::Order, _) => vec![Order],
        (Form::Listen, Part::Text | Part::Grammar) => vec![HearLine, HearOrder, HearReply, HearTf],
        (Form::Listen, Part::Sound) => vec![HearSound, Type, PickSound, HearHan],
        (Form::Listen, _) => vec![HearHan, HearLine, PickSound, HearBlank, HearSound, HearTf, Pair, HearWord, HearOrder, Type, HearReply, TfHear],
        (Form::Type, _) => vec![Type],
        (Form::Pair, _) => vec![Pair],
        (Form::Mix | Form::Cards, p) => { let mut v = gens_of(Form::Choice, p); v.insert(2.min(v.len()), Order); if matches!(p, Part::All | Part::Words | Part::Sound) { v.extend([Type, Pair]); } if p != Part::Sound { v.insert(5.min(v.len()), HearOrder); } let at = 5.min(v.len()); v.splice(at..at, gens_of(Form::TrueFalse, p)); if p == Part::Sound { v.retain(|g| *g != Order); } v }
    }
}
#[derive(Clone, Copy)]
struct Row { who: char, zh: &'static str, py: &'static str, vi: &'static str, word: &'static str, point: Option<&'static Point> }
struct Stuff { words: Vec<&'static Word>, wide: Vec<&'static Word>, rows: Vec<Row>, far: Vec<Row>, points: Vec<&'static Point>, every: Vec<&'static Point>, replies: Vec<(&'static Line, &'static Line)>, texts: Vec<&'static course::Text>, tokens: Vec<String> }

/// Các cụm chữ Hán trong tên điểm ngữ pháp: “因为 ... 所以” ra hai cụm.
fn tokens(title: &str) -> Vec<String> { title.split(|c: char| !han(c)).filter(|x| !x.is_empty()).map(String::from).collect() }
fn row_of(w: &'static Word) -> Row { Row { who: 'A', zh: w.ex, py: w.ex_py, vi: w.ex_vi, word: w.zh, point: None } }
fn row(l: &'static Line, point: Option<&'static Point>) -> Row { Row { who: l.who, zh: l.zh, py: l.py, vi: l.vi, word: "", point } }
/// Nghĩa tách thành từng ý, bỏ phần chú trong ngoặc.
fn senses(vi: &str) -> Vec<String> {
    let mut depth = 0;
    let s: String = vi.to_lowercase().chars().filter(|c| { if *c == '(' { depth += 1; } let keep = depth == 0; if *c == ')' { depth -= 1; } keep }).collect();
    s.split([',', ';', '/']).map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
}
/// Hai từ gần nghĩa tới mức đứng chung một câu hỏi thì có hai đáp án đúng.
fn alike(a: &Word, b: &Word) -> bool {
    if a.zh == b.zh || a.vi == b.vi { return true; }
    let (x, y) = (senses(a.vi), senses(b.vi));
    x.is_empty() || y.is_empty() || x.iter().any(|p| y.iter().any(|q| p == q || (p.chars().count() > 3 && q.contains(p.as_str())) || (q.chars().count() > 3 && p.contains(q.as_str()))))
}
/// Phiên âm bỏ thanh, bỏ dấu cách: để so âm, và để chấm phần gõ. `ü` gõ thành `u` hay `v` đều được.
pub fn bare(py: &str) -> String {
    py.to_lowercase().chars().filter_map(|c| Some(match c { 'ā' | 'á' | 'ǎ' | 'à' => 'a', 'ē' | 'é' | 'ě' | 'è' => 'e', 'ī' | 'í' | 'ǐ' | 'ì' => 'i', 'ō' | 'ó' | 'ǒ' | 'ò' => 'o', 'ū' | 'ú' | 'ǔ' | 'ù' | 'ü' | 'ǖ' | 'ǘ' | 'ǚ' | 'ǜ' | 'v' => 'u', c if c.is_ascii_alphabetic() || han(c) => c, _ => return None })).collect()
}
/// Gõ đúng chưa: phiên âm có dấu hay không đều nhận, gõ thẳng chữ Hán cũng nhận.
pub fn typed_right(t: &Task, typed: &str) -> bool { let x = bare(typed); !x.is_empty() && (x == bare(&t.options[0]) || x == t.word) }
/// Số chỗ phải sửa để chuỗi này thành chuỗi kia.
fn far_apart(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() { let mut last = row[0]; row[0] = i + 1; for j in 0..b.len() { let keep = row[j + 1]; row[j + 1] = (last + (x != b[j]) as usize).min(row[j] + 1).min(keep + 1); last = keep; } }
    row[b.len()]
}
/// Đổi thanh của một âm trong phiên âm: đọc sai kiểu người Việt hay sai nhất.
fn wrong_tone(py: &str, r: &mut impl FnMut() -> f64) -> Option<String> {
    const MARKS: [&str; 6] = ["āáǎà", "ēéěè", "īíǐì", "ōóǒò", "ūúǔù", "ǖǘǚǜ"];
    let at: Vec<usize> = py.chars().enumerate().filter(|(_, c)| MARKS.iter().any(|m| m.contains(*c))).map(|x| x.0).collect();
    if at.is_empty() { return None; }
    let i = at[pick(at.len(), r)];
    Some(py.chars().enumerate().map(|(k, c)| if k != i { c } else {
        let row: Vec<char> = MARKS.iter().find(|m| m.contains(c)).map(|m| m.chars().collect()).unwrap_or_default();
        let now = row.iter().position(|x| *x == c).unwrap_or(0);
        row[(now + 1 + pick(3, r)) % 4]
    }).collect())
}
fn pick(n: usize, r: &mut impl FnMut() -> f64) -> usize { ((r() * n as f64) as usize).min(n.saturating_sub(1)) }

impl Stuff {
    fn of(e: &Exam) -> Stuff {
        let b = book();
        let lines_of = |n: usize| units()[n - 1].texts.iter().flat_map(|t| t.lines.iter()).map(|l| row(l, None));
        let points_of = |n: usize| units()[n - 1].points.iter();
        let every: Vec<&'static Point> = units().iter().flat_map(|u| u.points.iter()).collect();
        let mut rows: Vec<Row> = vec![];
        let (words, lessons, points): (Vec<&'static Word>, Vec<usize>, Vec<&'static Point>) = match &e.scope {
            Scope::Lessons(v) => (v.iter().flat_map(|n| b.of(*n)).collect(), v.clone(), v.iter().flat_map(|n| points_of(*n)).collect()),
            Scope::Words(v) => { let w: Vec<&Word> = v.iter().map(|i| &b.words[*i]).collect(); let mut l: Vec<usize> = w.iter().map(|w| w.lesson).collect(); l.sort(); l.dedup(); (w, l, vec![]) }
            Scope::Token(s) => {
                let points: Vec<_> = every.iter().copied().filter(|p| tokens(p.title).iter().any(|t| t == s)).collect();
                let w: Vec<&Word> = b.words.iter().filter(|w| w.zh == s || (s.chars().count() == 1 && w.zh.contains(s.as_str()))).collect();
                rows.extend(b.words.iter().filter(|w| w.ex.contains(s.as_str())).map(row_of));
                rows.extend((1..=48).flat_map(lines_of).filter(|l| l.zh.contains(s.as_str())));
                rows.extend(every.iter().flat_map(|p| p.examples.iter().map(|l| row(l, Some(*p)))).filter(|l| l.zh.contains(s.as_str())));
                (w, vec![], points)
            }
        };
        let mut toks: Vec<String> = points.iter().flat_map(|p| tokens(p.title)).collect();
        if let Scope::Token(s) = &e.scope { toks = vec![s.clone()]; }
        let last = lessons.iter().copied().max().unwrap_or(48);
        if !matches!(e.scope, Scope::Token(_)) {
            let own = |rows: &mut Vec<Row>| rows.extend(points.iter().flat_map(|p| p.examples.iter().map(|l| row(l, Some(*p)))));
            match e.part {
                Part::Grammar => {
                    own(&mut rows);
                    // Mỗi điểm ngữ pháp chỉ có một hai câu mẫu, nên mượn thêm câu trong sách có đúng mẫu đó.
                    let mut more: Vec<Row> = b.words.iter().filter(|w| w.lesson <= last && toks.iter().any(|t| w.ex.contains(t.as_str()))).map(row_of).collect();
                    shuffle(&mut more, dice(e.seed ^ 77));
                    more.truncate(90);
                    rows.extend(more);
                }
                Part::Text => { rows.extend(lessons.iter().flat_map(|n| lines_of(*n))); rows.extend(words.iter().map(|w| row_of(w))); }
                _ => { rows.extend(words.iter().map(|w| row_of(w))); if matches!(e.scope, Scope::Lessons(_)) { rows.extend(lessons.iter().flat_map(|n| lines_of(*n))); own(&mut rows); } }
            }
        }
        let mut seen: Vec<&str> = vec![];
        rows.retain(|l| { let new = !seen.contains(&l.zh); seen.push(l.zh); new });
        // Đáp án nhiễu lấy từ những bài gần đó, để không lộ vì khó hơn hẳn.
        let v = b.lesson(last).book;
        let mut wide = words.clone();
        for w in b.words.iter().rev().filter(|w| w.lesson <= last || (last < 3 && w.lesson <= 3)).take(140) { if !wide.iter().any(|x| x.zh == w.zh) { wide.push(w); } }
        if wide.len() < 30 { wide.extend(b.words.iter().filter(|w| b.lesson(w.lesson).book == v).take(60)); }
        let mut far: Vec<Row> = wide.iter().map(|w| row_of(w)).collect();
        far.extend(rows.iter().copied());
        let texts: Vec<_> = if matches!(e.scope, Scope::Lessons(_)) { lessons.iter().flat_map(|n| units()[*n - 1].texts.iter()).collect() } else { vec![] };
        let replies = texts.iter().flat_map(|t| t.lines.windows(2)).filter(|w| w[0].zh.ends_with('？')).map(|w| (&w[0], &w[1])).collect();
        Stuff { words, wide, rows, far, points, every, replies, texts, tokens: toks }
    }
    fn size(&self, g: Gen) -> usize {
        match g {
            Gen::Meaning | Gen::Gloss | Gen::HearWord | Gen::Sound | Gen::Blank | Gen::TfWord | Gen::TfSound | Gen::TfHear | Gen::HearHan | Gen::HearSound | Gen::HearBlank | Gen::PickSound | Gen::Type | Gen::Pair => self.words.len(),
            Gen::Reply | Gen::HearReply => self.replies.len(), Gen::Read => self.texts.len(), Gen::Body => self.points.len(),
            _ => self.rows.len(),
        }
    }
    /// Những từ nghe na ná từ này nhất, khác âm hẳn hoi; lấy trong các bài gần đó.
    fn echoes(&self, w: &Word) -> Vec<&'static Word> {
        let me = bare(w.py);
        let mut v: Vec<(usize, &'static Word)> = self.wide.iter().copied().filter(|x| x.py.to_lowercase() != w.py.to_lowercase() && x.zh != w.zh).map(|x| (far_apart(&me, &bare(x.py)) * 2 + x.zh.chars().count().abs_diff(w.zh.chars().count()) * 3, x)).collect();
        v.sort_by_key(|x| x.0);
        v.into_iter().take(7).map(|x| x.1).collect()
    }
    /// Đáp án đúng cùng vài đáp án nhiễu, đã xáo. Thiếu nhiễu thì thôi câu đó.
    fn opts(right: String, mut pool: Vec<String>, n: usize, r: &mut impl FnMut() -> f64) -> Option<(Vec<String>, usize)> {
        shuffle(&mut pool, &mut *r);
        let mut out = vec![right.clone()];
        for p in pool { if out.len() < n && !out.contains(&p) { out.push(p); } }
        if out.len() < 3 { return None; }
        shuffle(&mut out, &mut *r);
        let at = out.iter().position(|o| *o == right)?;
        Some((out, at))
    }
    fn judge(prompt: String, note: String, sound: Option<(char, String)>, truth: bool, word: &'static str) -> Option<Task> {
        Some(Task { kind: Kind::TrueFalse, prompt, note, sound, options: vec!["Đúng".into(), "Sai".into()], answer: !truth as usize, word })
    }
    fn make(&self, g: Gen, i: usize, r: &mut impl FnMut() -> f64) -> Option<Task> {
        let fact = |w: &Word| format!("{} ({}): {}", w.zh, w.py, w.vi);
        match g {
            Gen::Blank | Gen::HearBlank => {
                let w = self.words[i];
                let hear = g == Gen::HearBlank;
                let cut = w.ex.find(w.zh)?;
                if w.ex.chars().count() < w.zh.chars().count() + 2 { return None; }
                // Không cho đáp án nhiễu nằm sẵn trong câu, hoặc chứa nhau với đáp án đúng. Câu nghe thì nhiễu là từ nghe na ná.
                let fits = |x: &&&Word| !w.ex.contains(x.zh) && !x.zh.contains(w.zh) && x.py != w.py;
                let pool: Vec<String> = if hear { self.echoes(w).iter().filter(fits).map(|x| x.zh.into()).collect() } else { self.wide.iter().filter(fits).map(|x| x.zh.into()).collect() };
                let (options, answer) = Self::opts(w.zh.into(), pool, 4, r)?;
                Some(Task { kind: if hear { Kind::HearBlank } else { Kind::Blank }, prompt: format!("{}____{}", &w.ex[..cut], &w.ex[cut + w.zh.len()..]), note: w.ex_vi.into(), sound: hear.then(|| ('A', w.ex.into())), options, answer, word: w.zh })
            }
            Gen::HearHan | Gen::HearSound | Gen::PickSound | Gen::Type => {
                let w = self.words[i];
                let near = self.echoes(w);
                let sound = Some(('A', w.zh.to_string()));
                match g {
                    Gen::HearHan => { let (options, answer) = Self::opts(w.zh.into(), near.iter().map(|x| x.zh.into()).collect(), 4, r)?; Some(Task { kind: Kind::HearHan, prompt: String::new(), note: fact(w), sound, options, answer, word: w.zh }) }
                    Gen::HearSound => {
                        // Nửa sai thanh, nửa là âm của từ khác nghe na ná.
                        let mut pool: Vec<String> = (0..4).filter_map(|_| wrong_tone(w.py, r)).filter(|p| p != w.py).take(2).collect();
                        pool.extend(near.iter().take(3).map(|x| x.py.to_string()));
                        let (options, answer) = Self::opts(w.py.into(), pool, 4, r)?;
                        Some(Task { kind: Kind::HearSound, prompt: String::new(), note: fact(w), sound, options, answer, word: w.zh })
                    }
                    Gen::PickSound => { let (options, answer) = Self::opts(w.zh.into(), near.iter().filter(|x| !alike(x, w)).map(|x| x.zh.into()).collect(), 3, r)?; Some(Task { kind: Kind::PickSound, prompt: w.vi.into(), note: fact(w), sound, options, answer, word: w.zh }) }
                    _ => Some(Task { kind: Kind::Type, prompt: String::new(), note: fact(w), sound, options: vec![w.py.into()], answer: 0, word: w.zh }),
                }
            }
            Gen::Pair => {
                let w = self.words[i];
                let mut pool: Vec<&Word> = self.words.iter().chain(&self.wide).copied().filter(|x| x.zh != w.zh).take(40).collect();
                shuffle(&mut pool, &mut *r);
                let mut set = vec![w];
                for x in pool { if set.len() < 4 && set.iter().all(|y| !alike(x, y) && bare(x.py) != bare(y.py)) { set.push(x); } }
                (set.len() == 4).then(|| Task { kind: Kind::Pair, prompt: String::new(), note: set.iter().map(|x| fact(x)).collect::<Vec<_>>().join("; "), sound: None, options: set.iter().map(|x| x.zh.to_string()).collect(), answer: 0, word: w.zh })
            }
            Gen::Meaning | Gen::Gloss | Gen::HearWord | Gen::Sound | Gen::TfWord | Gen::TfSound | Gen::TfHear => {
                let w = self.words[i];
                let others: Vec<&Word> = self.wide.iter().copied().filter(|x| !alike(x, w)).collect();
                let truth = r() < 0.5;
                match g {
                    Gen::Meaning => { let (options, answer) = Self::opts(w.zh.into(), others.iter().map(|x| x.zh.into()).collect(), 4, r)?; Some(Task { kind: Kind::Meaning, prompt: w.vi.into(), note: format!("{} ({})", w.zh, w.py), sound: None, options, answer, word: w.zh }) }
                    Gen::Gloss => { let (options, answer) = Self::opts(w.vi.into(), others.iter().map(|x| x.vi.into()).collect(), 4, r)?; Some(Task { kind: Kind::Gloss, prompt: w.zh.into(), note: format!("{} ({}, {})", w.zh, w.py, w.hv), sound: None, options, answer, word: w.zh }) }
                    // Nghe thì từ cùng âm (他, 她) cũng là hai đáp án đúng.
                    Gen::HearWord => { let (options, answer) = Self::opts(w.vi.into(), others.iter().filter(|x| x.py != w.py).map(|x| x.vi.into()).collect(), 4, r)?; Some(Task { kind: Kind::HearWord, prompt: String::new(), note: format!("{} ({})", w.zh, w.py), sound: Some(('A', w.zh.into())), options, answer, word: w.zh }) }
                    Gen::Sound => {
                        let mut pool: Vec<String> = (0..6).filter_map(|_| wrong_tone(w.py, r)).filter(|p| p != w.py).collect();
                        if pool.is_empty() { pool = others.iter().filter(|x| x.zh.chars().count() == w.zh.chars().count() && x.py != w.py).map(|x| x.py.into()).collect(); }
                        let (options, answer) = Self::opts(w.py.into(), pool, 4, r)?;
                        Some(Task { kind: Kind::Sound, prompt: w.zh.into(), note: fact(w), sound: Some(('A', w.zh.into())), options, answer, word: w.zh })
                    }
                    Gen::TfSound => { let said = if truth { w.py.to_string() } else { wrong_tone(w.py, r)? }; Self::judge(format!("{}\nđọc là {said}", w.zh), fact(w), None, truth, w.zh) }
                    _ => {
                        let hear = g == Gen::TfHear;
                        let said = if truth { w } else { let o: Vec<_> = others.iter().filter(|x| x.py != w.py).collect(); if o.is_empty() { return None; } o[pick(o.len(), r)] };
                        Self::judge(format!("{}\nnghĩa là “{}”", if hear { "" } else { w.zh }, said.vi), fact(w), hear.then(|| ('A', w.zh.into())), truth, w.zh)
                    }
                }
            }
            Gen::Reply | Gen::HearReply => {
                let (q, a) = self.replies[i];
                let pool = self.texts.iter().flat_map(|t| &t.lines).map(|l| l.zh).filter(|z| !z.ends_with('？') && *z != q.zh && !self.replies.iter().any(|(q2, a2)| q2.zh == q.zh && a2.zh == *z)).map(String::from).collect();
                let (options, answer) = Self::opts(a.zh.into(), pool, 4, r)?;
                Some(Task { kind: if g == Gen::Reply { Kind::Reply } else { Kind::HearReply }, prompt: q.zh.into(), note: format!("{} {}", q.vi, a.vi), sound: Some((q.who, q.zh.into())), options, answer, word: "" })
            }
            Gen::Read => {
                let t = self.texts[i];
                if t.ask.is_empty() { return None; }
                let (options, answer) = Self::opts(t.right.into(), t.wrong.iter().map(|x| x.to_string()).collect(), 3, r)?;
                Some(Task { kind: Kind::Read, prompt: format!("{}\n{}", t.lines.iter().map(|l| format!("{}：{}", l.who, l.zh)).collect::<Vec<_>>().join("\n"), t.ask), note: t.lines.iter().map(|l| l.vi).collect::<Vec<_>>().join(" "), sound: None, options, answer, word: "" })
            }
            Gen::Body => {
                let p = self.points[i];
                let mut body = p.body.to_string();
                for t in tokens(p.title) { body = body.replace(&t, "＿"); }
                let (options, answer) = Self::opts(p.title.into(), self.every.iter().filter(|x| x.title != p.title).map(|x| x.title.into()).collect(), 4, r)?;
                Some(Task { kind: Kind::Point, prompt: body, note: p.examples.first().map(|l| format!("{} {}", l.zh, l.vi)).unwrap_or_default(), sound: None, options, answer, word: "" })
            }
            _ => {
                let l = self.rows[i];
                let whole = || format!("{} {} {}", l.zh, l.py, l.vi);
                let truth = r() < 0.5;
                // Câu nhiễu phải giống câu đúng: ưu tiên câu chung nhiều chữ nhất, khỏi nhìn lướt là đoán ra.
                let near = || { let mut v: Vec<(usize, &Row)> = self.far.iter().filter(|x| x.zh != l.zh && x.vi != l.vi).map(|x| (l.zh.chars().filter(|c| han(*c) && x.zh.contains(*c)).count(), x)).collect(); v.sort_by_key(|x| std::cmp::Reverse(x.0)); v.truncate(12); v.into_iter().map(|x| x.1).collect::<Vec<_>>() };
                match g {
                    Gen::HearLine | Gen::LineGloss => {
                        let (options, answer) = Self::opts(l.vi.into(), near().iter().map(|x| x.vi.into()).collect(), if g == Gen::HearLine { 3 } else { 4 }, r)?;
                        Some(Task { kind: if g == Gen::HearLine { Kind::HearSentence } else { Kind::Gloss }, prompt: if g == Gen::HearLine { String::new() } else { l.zh.into() }, note: format!("{} {}", l.zh, l.py), sound: Some((l.who, l.zh.into())), options, answer, word: l.word })
                    }
                    Gen::LinePick => { let (options, answer) = Self::opts(l.zh.into(), near().iter().map(|x| x.zh.into()).collect(), 4, r)?; Some(Task { kind: Kind::Meaning, prompt: l.vi.into(), note: l.py.into(), sound: None, options, answer, word: l.word }) }
                    Gen::Order | Gen::HearOrder => { let mut t = course::order_of(&Line { who: l.who, zh: l.zh, py: l.py, vi: l.vi })?; t.word = l.word; if g == Gen::HearOrder { t.kind = Kind::HearOrder; } Some(t) }
                    Gen::Token => {
                        let t = self.tokens.iter().filter(|t| l.zh.matches(t.as_str()).count() == 1).max_by_key(|t| t.len())?;
                        let common = ["了", "的", "吗", "吧", "呢", "过", "着", "得", "就", "才", "还", "都"];
                        let mut pool: Vec<String> = self.every.iter().flat_map(|p| tokens(p.title)).filter(|x| x.chars().count().abs_diff(t.chars().count()) < 2 && x.chars().count() < 4).collect();
                        pool.extend(common.iter().map(|c| c.to_string()));
                        pool.retain(|x| !l.zh.contains(x.as_str()) && !x.contains(t.as_str()) && !t.contains(x.as_str()));
                        let (options, answer) = Self::opts(t.clone(), pool, 4, r)?;
                        Some(Task { kind: Kind::Blank, prompt: l.zh.replacen(t.as_str(), "____", 1), note: l.vi.into(), sound: None, options, answer, word: l.word })
                    }
                    Gen::Title | Gen::TfTitle => {
                        let p = l.point?;
                        // Chỉ dùng những điểm mà câu này chắc chắn không có.
                        let not: Vec<&str> = self.every.iter().filter(|x| { let t = tokens(x.title); x.title != p.title && !t.is_empty() && !t.iter().any(|t| l.zh.contains(t.as_str())) }).map(|x| x.title).collect();
                        if g == Gen::TfTitle {
                            let said = if truth { p.title } else { not.get(pick(not.len(), r))? };
                            return Self::judge(format!("{}\ndùng mẫu “{said}”", l.zh), format!("{}: {} {}", p.title, l.zh, l.vi), None, truth, "");
                        }
                        let (options, answer) = Self::opts(p.title.into(), not.iter().map(|x| x.to_string()).collect(), 4, r)?;
                        Some(Task { kind: Kind::Point, prompt: l.zh.into(), note: l.vi.into(), sound: None, options, answer, word: "" })
                    }
                    _ => { let said = if truth { l.vi } else { let o = near(); o.get(pick(o.len(), r))?.vi }; let hear = g == Gen::HearTf; Self::judge(format!("{}\nnghĩa là “{said}”", if hear { "" } else { l.zh }), whole(), hear.then(|| (l.who, l.zh.into())), truth, l.word) }
                }
            }
        }
    }
}

// ---------- Hiểu câu xin ----------
/// Những gì đọc được từ câu xin; chỗ nào không nói thì để trống.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Want { pub forms: Vec<Form>, pub count: Option<usize>, pub lessons: Vec<usize>, pub volume: Option<usize>, pub part: Option<Part>, pub token: Option<String>, pub topic: Option<String>, pub weak: bool, pub known: bool, pub current: bool }

/// Bỏ dấu tiếng Việt, để gõ có dấu hay không đều hiểu.
pub fn flat(s: &str) -> String {
    s.to_lowercase().chars().map(|c| match c {
        'à' | 'á' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ằ' | 'ắ' | 'ẳ' | 'ẵ' | 'ặ' | 'â' | 'ầ' | 'ấ' | 'ẩ' | 'ẫ' | 'ậ' => 'a', 'è' | 'é' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ề' | 'ế' | 'ể' | 'ễ' | 'ệ' => 'e',
        'ì' | 'í' | 'ỉ' | 'ĩ' | 'ị' => 'i', 'ò' | 'ó' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ồ' | 'ố' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ờ' | 'ớ' | 'ở' | 'ỡ' | 'ợ' => 'o',
        'ù' | 'ú' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ừ' | 'ứ' | 'ử' | 'ữ' | 'ự' => 'u', 'ỳ' | 'ý' | 'ỷ' | 'ỹ' | 'ỵ' => 'y', 'đ' => 'd', c => c,
    }).collect()
}
/// Tách thành từ, tách cả chỗ số dính chữ (`hsk1`, `100câu`); dấu phẩy và gạch nối là từ riêng.
fn cells(s: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut kind = 0;
    for c in s.chars() {
        let k = if c.is_ascii_digit() { 1 } else if c.is_alphabetic() && !han(c) { 2 } else if c == ',' || c == '-' { 3 } else { 0 };
        if k == 0 { kind = 0; continue; }
        if k == kind && k != 3 { if let Some(l) = out.last_mut() { l.push(c); } } else { out.push(c.to_string()); }
        kind = k;
    }
    out
}
fn digit(w: &str) -> Option<usize> { ["mot", "hai", "ba", "bon", "nam", "sau", "bay", "tam", "chin"].iter().position(|x| *x == w).map(|i| i + 1) }
const UNITS: [&str; 9] = ["cau", "the", "tu", "chu", "flashcard", "flash", "trac", "quiz", "question"];
/// Có đang xin ra đề không; `None` là không phải.
pub fn wants(text: &str) -> Option<Want> {
    let plain = flat(text);
    let c = cells(&plain);
    let t = format!(" {} ", c.iter().filter(|x| *x != "," && *x != "-").cloned().collect::<Vec<_>>().join(" "));
    let real = format!(" {} ", cells(&text.to_lowercase()).join(" "));
    let has = |k: &[&str]| k.iter().any(|k| t.contains(&format!(" {k} ")));
    let said = |k: &[&str]| k.iter().any(|k| real.contains(&format!(" {k} ")));
    let bare = plain == text.to_lowercase();
    if said(&["đừng", "khỏi", "thôi đừng", "không cần", "không muốn", "ngừng", "sao lão"]) || has(&["dung co tao", "dung giao", "khong can", "khong muon", "cho hoi", "cho em hoi", "cho toi hoi", "cho minh hoi", "cho tao hoi"]) { return None; }

    let mut w = Want::default();
    for (f, keys) in [(Form::TrueFalse, &["dung sai", "dung hay sai", "dung hoac sai", "dung va sai", "true false"][..]), (Form::Choice, &["trac nghiem", "chon dap an", "abcd", "a b c d", "quiz", "multiple choice"]), (Form::Cards, &["flashcard", "flashcards", "flash card", "flash cards", "flash", "the ghi nho", "the tu", "the hoc", "the nho"]), (Form::Blank, &["dien tu", "dien vao", "dien cho trong", "dien khuyet"]), (Form::Order, &["xep cau", "sap xep", "ghep cau", "xep chu"]), (Form::Listen, &["cau nghe", "bai nghe", "luyen nghe", "de nghe", "nghe hieu", "phan nghe", "nghe tieng", "nghe doan", "nghe tu", "doan tu", "nghe roi"]), (Form::Type, &["nghe viet", "nghe chep", "chinh ta", "go pinyin", "go phien am", "nghe go", "nghe roi go"]), (Form::Pair, &["ghep cap", "noi tu", "ghep tu", "noi cap"]), (Form::Mix, &["du dang", "tron", "tong hop", "du loai"])] { if has(keys) { w.forms.push(f); } }
    if said(&["thẻ"]) && !w.forms.contains(&Form::Cards) { w.forms.push(Form::Cards); }
    // “Nghe rồi gõ” là một dạng, đừng tính thêm dạng nghe chung.
    if w.forms.contains(&Form::Type) { w.forms.retain(|f| *f != Form::Listen); }
    // Flashcard là một màn riêng, không trộn chung với câu hỏi.
    if w.forms.contains(&Form::Cards) { w.forms = vec![Form::Cards]; }

    // Bài nào, quyển nào. Số đã thuộc về bài thì không còn là số câu.
    let num = |i: usize| c.get(i).and_then(|x| x.parse::<usize>().ok()).filter(|n| *n < 10_000);
    let unit = |i: usize| c.get(i).is_some_and(|x| UNITS.contains(&x.as_str()));
    let mut used = vec![false; c.len()];
    let mut i = 0;
    while i < c.len() {
        if (c[i] == "hsk" || c[i] == "quyen") && num(i + 1).is_some() { w.volume = num(i + 1); used[i + 1] = true; i += 2; continue; }
        if (c[i] == "bai" || c[i] == "lesson") && num(i + 1).is_some() {
            let mut last = num(i + 1)?;
            w.lessons.push(last);
            used[i + 1] = true;
            i += 2;
            loop {
                let mut k = i;
                let range = c.get(k).is_some_and(|x| ["toi", "den", "-"].contains(&x.as_str()));
                if range { k += 1; } else { while c.get(k).is_some_and(|x| [",", "va", "voi"].contains(&x.as_str())) { k += 1; } if k == i { break; } }
                if c.get(k).is_some_and(|x| x == "bai") { k += 1; }
                let Some(n) = num(k).filter(|_| !unit(k + 1)) else { break };
                if range { w.lessons.extend((last + 1)..=n.min(last + 30)); } else { w.lessons.push(n); }
                used[k] = true;
                last = n;
                i = k + 1;
            }
            continue;
        }
        i += 1;
    }
    for i in 0..c.len() {
        if used[i] || w.count.is_some() { continue; }
        // “một trăm câu”, “năm chục câu”, “trăm câu”.
        let (n, len) = match (num(i), digit(&c[i]), c.get(i + 1).map(String::as_str)) {
            (Some(n), ..) => (n, 1), (_, Some(d), Some("tram")) => (d * 100, 2), (_, Some(d), Some("chuc" | "muoi")) => (d * 10, 2), (_, Some(d), _) => (d, 1),
            _ if c[i] == "tram" => (100, 1), _ if c[i] == "chuc" || c[i] == "muoi" => (10, 1), _ => continue,
        };
        if n > 0 && unit(i + len) { w.count = Some(n); }
    }
    w.part = match (has(&["ngu phap", "mau cau", "cau truc"]), has(&["tu vung", "tu moi", "tu ngu"])) { (true, false) => Some(Part::Grammar), (false, true) => Some(Part::Words), (true, true) => Some(Part::All), _ if has(&["bai khoa", "hoi thoai", "doc hieu", "doan van"]) => Some(Part::Text), _ if has(&["pinyin", "phien am", "thanh dieu", "phat am"]) => Some(Part::Sound), _ => None };
    w.token = text.split(|c: char| !han(c)).find(|x| !x.is_empty() && x.chars().count() < 5).map(String::from);
    w.weak = has(&["hay sai", "hay quen", "chua nho", "con yeu", "sai nhieu", "hay nham"]);
    w.known = has(&["da hoc", "hoc roi", "da nho"]);
    w.current = has(&["bai nay", "dang hoc", "bai hien tai", "bai hom nay"]);
    let placed = !w.lessons.is_empty() || w.volume.is_some() || w.part.is_some() || w.token.is_some() || w.weak || w.known || w.current;
    if !placed { w.topic = ["chủ đề", "liên quan tới", "liên quan đến", "liên quan", "về", "chu de", "ve"].iter().find_map(|k| real.split_once(&format!(" {k} ")).map(|x| x.1)).map(|x| x.split([',']).next().unwrap_or("").split(' ').filter(|x| !["đi", "nha", "nhé", "lão", "ạ", "với", "chủ", "đề", "phần", "các", "những"].contains(x)).filter(|x| !x.is_empty()).take(6).collect::<Vec<_>>().join(" ")).filter(|x| x.chars().count() > 1); }

    let make = said(&["tạo", "soạn", "ra đề", "ra bài"]) || (bare && has(&["tao", "soan", "ra de", "ra bai"]));
    let verb = make || said(&["đố"]) || has(&["cho", "giao", "xin", "lam", "luyen", "on", "muon", "test", "kiem tra", "thi", "them", "dua", "lay", "choi", "ra", "can", "on tap"]);
    let talk = has(&["la gi", "nghia la", "nghia gi", "giai thich", "tai sao", "vi sao", "khac gi", "khac nhau", "cau nay", "cau tren", "cau do", "hoi nay", "lam xong", "da lam", "the nao", "vay", "lam sao", "cach luyen", "cach on", "sao cho", "bang cach"]);
    let study = said(&["đề", "bài tập", "đố"]) || has(&["ra de", "tao de", "bai tap", "kiem tra", "cau hoi", "on tap", "de thi", "test", "luyen", "luyen tap"]);
    let form = !w.forms.is_empty();
    let yes = if form { (make || !talk) && (verb || w.count.is_some() || c.len() <= 8) }
        else if w.count.is_some() { verb && w.count >= Some(3) && !talk && !has(&["vi du", "dat cau", "dat", "dich", "lam sai", "bi sai", "sai mat", "duoc", "con", "moi hoc", "viet", "chep"]) && has(&["cau", "the"]) }
        else { verb && study && placed && !talk };
    yes.then_some(w)
}

/// Tình hình của người xin, để điền vào những chỗ câu xin bỏ trống.
pub struct Now<'a> { pub lesson: Option<usize>, pub volume: usize, pub known: Vec<&'static Word>, pub weak: Vec<&'static Word>, /** Từ hợp chủ đề, nếu có hỏi chủ đề. */ pub topic: Vec<&'static Word>, /** Đề gần nhất trong cuộc trò chuyện. */ pub last: Option<&'a Exam>, pub seed: u32 }
fn places(w: &[&'static Word]) -> Vec<usize> { w.iter().filter_map(|x| book().words.iter().position(|y| y.zh == x.zh)).collect() }
/// Từ câu xin ra đề thật. `Err` là lời giải thích vì sao không ra được.
pub fn settle(w: &Want, n: &Now) -> Result<Exam, String> {
    let b = book();
    if let Some(v) = w.volume.filter(|v| !(1..=3).contains(v)) { return Err(format!("Lão chỉ giữ sách HSK 1, 2, 3 thôi, HSK {v} thì chịu. Chọn một trong ba quyển đó đi.")); }
    let placed = !w.lessons.is_empty() || w.volume.is_some() || w.token.is_some() || w.weak || w.known || w.current || w.topic.is_some();
    let here = n.lesson.unwrap_or_else(|| *b.volume(n.volume).end());
    let scope = if let Some(t) = &w.token {
        if !b.words.iter().any(|x| x.ex.contains(t.as_str())) && !units().iter().flat_map(|u| &u.texts).flat_map(|t| &t.lines).any(|l| l.zh.contains(t.as_str())) { return Err(format!("Lão lật cả ba quyển mà không thấy câu nào có {t}. Thử chữ khác xem.")); }
        Scope::Token(t.clone())
    } else if !w.lessons.is_empty() {
        let v = w.volume.unwrap_or(n.volume);
        let mut l: Vec<usize> = w.lessons.iter().filter_map(|no| b.volume(v).find(|g| b.lesson(*g).no == *no)).collect();
        l.sort();
        l.dedup();
        if l.is_empty() { return Err(format!("HSK {v} chỉ có {} bài, làm gì có bài {}. Coi lại số bài giúp lão.", b.volume(v).count(), w.lessons[0])); }
        Scope::Lessons(l)
    } else if w.weak && !n.weak.is_empty() { Scope::Words(places(&n.weak)) }
    else if w.known && !n.known.is_empty() { Scope::Words(places(&n.known)) }
    else if let Some(v) = w.volume { Scope::Lessons(b.volume(v).collect()) }
    else if n.topic.len() > 3 { Scope::Words(places(&n.topic)) }
    else if let (false, Some(l)) = (placed, n.last) { l.scope.clone() }
    else { Scope::Lessons(vec![here]) };
    let last = n.last.filter(|_| !placed);
    let forms = if !w.forms.is_empty() { w.forms.clone() } else { last.map_or(vec![Form::Mix], |l| l.forms.clone()) };
    let part = w.part.or(last.map(|l| l.part)).unwrap_or(Part::All);
    let mut e = Exam { forms, count: 20, scope, part, seed: n.seed };
    let usual = if e.is_cards() { e.own_words().max(5) } else { last.filter(|l| !l.is_cards()).map_or(20, |l| l.count) };
    e.count = w.count.unwrap_or(usual).clamp(1, MOST);
    Ok(e)
}
/// Lời đưa đề của lão. Không nhờ AI, để hết lượt vẫn ra đề được và không nói sai số câu.
pub fn handing(w: &Want, e: &Exam, roll: f64) -> String {
    let lines = ["Có ngay. {} đây, làm tới đâu lão chấm tới đó.", "Lão vừa mài mực xong: {}. Bí câu nào thì bỏ qua, cuối đề có phần làm lại câu sai.", "{}, nóng hổi. Làm dở cũng không mất, mở lại là làm tiếp.", "Xin là có. {}, ngồi thẳng lưng lên rồi làm."];
    let title = e.title();
    let mut s = lines[((roll * 4.0) as usize).min(3)].replace("{}", &format!("{title} {}", match &e.scope { Scope::Words(_) if w.topic.is_some() => format!("về {}", w.topic.as_deref().unwrap_or("")), Scope::Token(t) => format!("về {t}"), _ => e.about() }));
    if w.count.is_some_and(|c| c > MOST) { s += &format!(" Một đề lão ra tối đa {MOST} câu, xong thì xin đề nữa."); }
    if w.topic.is_some() && !matches!(e.scope, Scope::Words(_)) { s += " Chủ đề bạn nói lão không thấy đủ từ trong ba quyển, nên lão lấy tạm bài đang học."; }
    if (w.weak || w.known) && !matches!(e.scope, Scope::Words(_)) { s += " Sổ của bạn chưa có từ nào như vậy, nên lão lấy bài đang học."; }
    if e.is_cards() && e.own_words() < e.count { s += &format!(" Phần này chỉ có {} từ, lão lấy thêm từ các bài gần đó cho đủ.", e.own_words()); }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    fn e(f: Form, count: usize, scope: Scope, part: Part, seed: u32) -> Exam { Exam { forms: vec![f], count, scope, part, seed } }
    fn check(x: &Exam) -> usize {
        let t = x.build();
        assert_eq!(t.len(), x.count, "{} thiếu câu", x.encode());
        let mut keys = std::collections::HashSet::new();
        for q in &t {
            assert!(q.is_sound(), "{:?} {} {:?}", q.kind, q.prompt, q.options);
            if q.kind == Kind::TrueFalse { assert_eq!(q.prompt.lines().count(), 2, "{}", q.prompt); }
            keys.insert(format!("{:?}{}{}{:?}", q.kind, q.prompt, q.options[q.answer], q.sound));
        }
        t.len() - keys.len()
    }
    #[test]
    fn a_hundred_questions_anywhere() {
        for n in [1, 9, 16, 31, 48] {
            for (f, _, _) in FORMS.iter().filter(|f| f.0 != Form::Cards) { for (p, _, _) in PARTS { check(&e(*f, 100, Scope::Lessons(vec![n]), p, n as u32 * 7 + 1)); } }
            // Xin chung chung cả bài thì không câu nào hỏi lại.
            assert_eq!(check(&e(Form::Mix, 100, Scope::Lessons(vec![n]), Part::All, 5)), 0, "bài {n}");
        }
        assert_eq!(check(&e(Form::Choice, 200, Scope::Lessons((1..=15).collect()), Part::Grammar, 9)), 0);
        for s in ["了", "把", "因为", "吧"] { check(&e(Form::Mix, 100, Scope::Token(s.into()), Part::All, 3)); }
        check(&e(Form::Choice, 100, Scope::Words((0..5).collect()), Part::All, 3));
    }
    #[test]
    fn answers_are_not_ambiguous() {
        for seed in 1..5 {
            for t in e(Form::Mix, 200, Scope::Lessons((1..=48).collect()), Part::All, seed).build() {
                if let (Kind::Gloss | Kind::HearWord, Some(w)) = (t.kind, book().find(if t.kind == Kind::HearWord { &t.sound.as_ref().unwrap().1 } else { &t.prompt })) {
                    for (i, o) in t.options.iter().enumerate() { if i != t.answer { assert!(!book().words.iter().any(|x| x.vi == o && alike(x, w)), "{} / {o}", w.zh); } }
                }
            }
        }
        let f = |z| book().find(z).unwrap();
        assert!(!alike(f("你好"), f("老师")));
        assert_ne!(wrong_tone("lǎoshī", &mut dice(4)).unwrap(), "lǎoshī");
        let t = e(Form::TrueFalse, 100, Scope::Lessons(vec![5]), Part::All, 8).build();
        let yes = t.iter().filter(|t| t.answer == 0).count();
        assert!((30..=70).contains(&yes), "{yes} câu đúng");
    }
    #[test]
    fn code_is_stable_and_strict() {
        let x = Exam { forms: vec![Form::Choice, Form::TrueFalse], count: 100, scope: Scope::Lessons(vec![16, 17, 18]), part: Part::Grammar, seed: 77 };
        assert_eq!(x.encode(), "ct.100.L16_17_18.g.77");
        assert_eq!(Exam::decode(&x.encode()), Some(x.clone()));
        assert_eq!((x.title().as_str(), x.about().as_str()), ("100 câu trắc nghiệm và đúng sai", "HSK 2 bài 1 tới 3, ngữ pháp"));
        for s in [Scope::Token("因为".into()), Scope::Words(vec![0, 968])] { let y = Exam { scope: s, ..x.clone() }; assert_eq!(Exam::decode(&y.encode()), Some(y)); }
        for bad in ["", "c", "z.1.L1.a.1", "c.10.L0.a.1", "c.10.L99.a.1", "c.10.W9999.a.1", "c.10.T61.a.1", "c.10.L1.q.1", "c.10.L1.a.-1", "ộ.1.ộ.a.1"] { assert_eq!(Exam::decode(bad), None, "{bad}"); }
        assert_eq!(Exam::decode("c.99999.L1.a.1").unwrap().count, MOST);
        assert_eq!(x.build().iter().map(|t| t.prompt.clone()).collect::<Vec<_>>(), x.build().iter().map(|t| t.prompt.clone()).collect::<Vec<_>>());
        assert_eq!(split(&format!("Đây.\n\n{}", x.tag())), ("Đây.".into(), Some(x)));
        let c = Exam { forms: vec![Form::Cards], count: 60, scope: Scope::Lessons(vec![3]), part: Part::All, seed: 1 };
        assert_eq!((c.cards().len(), c.own_words()), (60, 22));
        assert!(c.cards()[..22].iter().all(|w| w.lesson == 3));
    }
    #[test]
    fn understands_requests() {
        let w = |s: &str| wants(s).unwrap_or_else(|| panic!("không hiểu: {s}"));
        let x = w("tạo cho tao 100 câu trắc nghiệm bài 5");
        assert_eq!((x.forms, x.count, x.lessons), (vec![Form::Choice], Some(100), vec![5]));
        let x = w("Tạo 50 câu đúng sai HSK 2 bài 3 tới 6 phần ngữ pháp");
        assert_eq!((x.forms, x.count, x.lessons, x.volume, x.part), (vec![Form::TrueFalse], Some(50), vec![3, 4, 5, 6], Some(2), Some(Part::Grammar)));
        let x = w("cho em flashcard từ vựng hsk1");
        assert_eq!((x.forms, x.count, x.volume, x.part), (vec![Form::Cards], None, Some(1), Some(Part::Words)));
        let x = w("một trăm câu trắc nghiệm với đúng sai bài 1, 2 và 3 đi lão");
        assert_eq!((x.count, x.lessons, x.forms.len()), (Some(100), vec![1, 2, 3], 2));
        let x = w("tao 30 cau trac nghiem bai 4");
        assert_eq!((x.count, x.lessons), (Some(30), vec![4]));
        assert_eq!(w("ra cho tôi 100 câu").count, Some(100));
        assert_eq!(w("bài 5, 20 câu điền từ").lessons, [5]);
        assert_eq!(w("tạo 40 câu về đồ ăn").topic.as_deref(), Some("đồ ăn"));
        assert_eq!(w("cho 20 câu về chữ 了").token.as_deref(), Some("了"));
        assert!(w("cho em 20 câu mấy từ hay sai").weak);
        assert_eq!(w("kiểm tra em bài 3 đi").lessons, [3]);
        assert_eq!(w("đổi sang đúng sai").forms, [Form::TrueFalse]);
        for t in ["ra 40 câu đúng sai chủ đề du lịch", "lão ơi ra đề 30 câu nghe hsk 2 bài 4", "làm cho tao cái bài test 50 câu bài 1 tới bài 3", "cho đề trắc nghiệm hsk 1", "t muốn làm 100 câu đúng sai", "tạo quiz bài 7", "luyện nghe bài 2 đi lão", "cho thêm 20 câu nữa", "ôn tập hsk 2 bài 5", "cho tao 100 flashcard", "100 câu trắc nghiệm bài 5", "tạo đề thi thử 40 câu hsk 3", "cho em ít câu trắc nghiệm về ngữ pháp bài 8", "soạn giúp mình 25 câu xếp câu bài 10", "tạo cho tôi 100 câu hỏi về từ vựng bài 3", "cho xin cái gì đó để luyện phần bài 6", "đố tao vài câu bài 3 coi", "đố lão chứ đố tao từ vựng bài 2 đi"] { assert!(wants(t).is_some(), "không hiểu: {t}"); }
        for t in ["câu này đúng hay sai vậy lão", "cho em 3 câu ví dụ với 了", "đặt 5 câu với 把", "dịch 4 câu này giúp em", "cho em hỏi bài 3", "bài 3 nói về gì", "trắc nghiệm là gì", "tao làm sai 5 câu rồi", "em làm được 80 câu", "đừng tạo đề nữa", "alo", "cho em bài tập", "hôm nay ăn gì", "tao mệt quá", "吗 và 呢 khác gì", "xin dời hạn sang mai", "em không muốn làm trắc nghiệm", "cho em bài ngắn thôi", "giải thích ngữ pháp bài 5", "làm sao luyện thanh điệu", "cách luyện phát âm bài 1", "đố lão biết"] { assert!(wants(t).is_none(), "{t}: {:?}", wants(t)); }
    }
    #[test]
    fn requests_become_exams() {
        fn now(last: Option<&Exam>) -> Now<'_> { Now { lesson: Some(20), volume: 2, known: vec![], weak: vec![], topic: vec![], last, seed: 5 } }
        let go = |t: &str, last: Option<&Exam>| settle(&wants(t).unwrap(), &now(last)).map(|e| e.encode());
        assert_eq!(go("tạo 100 câu trắc nghiệm bài 5", None).unwrap(), "c.100.L20.a.5");
        assert_eq!(go("tạo 100 câu trắc nghiệm hsk 1 bài 5 ngữ pháp", None).unwrap(), "c.100.L5.g.5");
        assert_eq!(go("cho tao 30 câu đúng sai", None).unwrap(), "t.30.L20.a.5");
        let last = Exam::decode("c.100.L5.g.9").unwrap();
        assert_eq!(go("đổi sang đúng sai", Some(&last)).unwrap(), "t.100.L5.g.5");
        assert_eq!(go("tạo flashcard hsk 1 bài 1", Some(&last)).unwrap(), "f.12.L1.a.5");
        assert!(go("tạo 10 câu trắc nghiệm hsk 5", None).unwrap_err().contains("HSK 5"));
        assert!(go("tạo 10 câu trắc nghiệm hsk 1 bài 40", None).unwrap_err().contains("15 bài"));
        assert_eq!(go("tạo 999 câu trắc nghiệm bài 5", None).unwrap(), "c.200.L20.a.5");
        let w = wants("tạo 100 câu trắc nghiệm bài 5").unwrap();
        for r in [0.0, 0.3, 0.6, 0.99] { assert!(handing(&w, &settle(&w, &now(None)).unwrap(), r).contains("100 câu trắc nghiệm HSK 2 bài 5")); }
    }
    #[test]
    fn listening_is_varied_and_fair() {
        let kinds = |t: &[Task]| t.iter().map(|t| format!("{:?}", t.kind)).collect::<std::collections::HashSet<_>>().len();
        for n in [1, 5, 20, 40] {
            let t = e(Form::Listen, 100, Scope::Lessons(vec![n]), Part::All, 2).build();
            assert!(kinds(&t) >= 8, "bài {n}: {}", kinds(&t));
            for q in &t { if q.kind == Kind::HearHan { let py = |z: &str| book().find(z).unwrap().py.to_lowercase(); assert_eq!(q.options.iter().filter(|o| py(o) == py(q.word)).count(), 1, "{:?}", q.options); } }
            let mut r = dice(n as u32);
            assert!(kinds(&course::homework(n, &mut r)) >= 9, "bài {n}");
            let w: Vec<_> = book().of(n).iter().take(8).collect();
            for s in ["", "nghe", "nghia", "cau"] { let t = drill(&w, s, &mut r); assert_eq!(t.len(), 16, "bài {n} {s}"); assert!(t.iter().all(Task::is_sound)); for x in &w { assert!(t.iter().any(|t| t.word == x.zh), "{s}: thiếu {}", x.zh); } }
        }
        let t = Task { kind: Kind::Type, prompt: String::new(), note: String::new(), sound: None, options: vec!["nǚ'ér".into()], answer: 0, word: "女儿" };
        for ok in ["nǚ'ér", "nv er", "nuer", "NU ER", "nu3 er2", "女儿"] { assert!(typed_right(&t, ok), "{ok}"); }
        for no in ["", "nan er", " ", "儿"] { assert!(!typed_right(&t, no), "{no}"); }
        assert_eq!((far_apart("mai", "mai"), far_apart("mai", "nai"), far_apart("", "abc")), (0, 1, 3));
        assert_eq!(wants("tạo 20 câu nghe tiếng đoán từ bài 5").unwrap().forms, [Form::Listen]);
        assert_eq!(wants("cho 20 câu nghe rồi gõ pinyin bài 5").unwrap().forms, [Form::Type]);
        assert_eq!(wants("tạo 10 câu ghép cặp bài 2").unwrap().forms, [Form::Pair]);
    }
}
