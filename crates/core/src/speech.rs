//! So giọng đọc với câu mẫu. Máy nghe chỉ cho biết nó nghe ra chữ gì, nên so theo âm: chữ khác mà cùng âm cùng thanh vẫn là đọc đúng.
//! `sounds.txt`: mỗi dòng một âm kèm thanh (5 là thanh nhẹ) rồi tới các chữ đọc như vậy.
use std::{collections::HashMap, sync::OnceLock};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mark { Right, Tone, Wrong }
#[derive(Clone, PartialEq, Debug)]
pub struct Reading { /** Từng chữ của câu mẫu. */ pub marks: Vec<(char, Mark)>, /** Câu máy nghe ra, trong các cách nghe được thì lấy cách gần câu mẫu nhất. */ pub heard: String, /** Từ 0 tới 100. */ pub score: u32 }

fn sounds() -> &'static HashMap<char, Vec<(&'static str, char)>> {
    static MAP: OnceLock<HashMap<char, Vec<(&'static str, char)>>> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut m: HashMap<char, Vec<(&str, char)>> = HashMap::new();
        for l in include_str!("../sounds.txt").lines() {
            let Some(i) = l.find(|c: char| c.is_ascii_digit()) else { continue };
            let tone = l.as_bytes()[i] as char;
            for c in l[i + 1..].chars() { m.entry(c).or_default().push((&l[..i], tone)); }
        }
        m
    })
}
fn is_han(c: char) -> bool { ('\u{3400}'..='\u{9fff}').contains(&c) }
fn compare(a: char, b: char) -> Mark {
    if a == b { return Mark::Right; }
    let (Some(x), Some(y)) = (sounds().get(&a), sounds().get(&b)) else { return Mark::Wrong };
    if x.iter().any(|s| y.contains(s)) { return Mark::Right; }
    if x.iter().any(|s| y.iter().any(|t| t.0 == s.0)) { Mark::Tone } else { Mark::Wrong }
}
/// Máy nghe hay viết số bằng chữ số; đổi về chữ Hán. Từ năm chữ số trở lên thì đọc rời từng số.
fn numbers(s: &str) -> String {
    const D: [char; 10] = ['零', '一', '二', '三', '四', '五', '六', '七', '八', '九'];
    let mut out = String::new();
    let mut run = String::new();
    let flush = |run: &mut String, out: &mut String| {
        let d: Vec<usize> = run.bytes().map(|b| (b - b'0') as usize).collect();
        if d.len() > 4 || (d.len() > 1 && d[0] == 0) { out.extend(d.iter().map(|d| D[*d])); }
        else if d.len() == 1 { out.push(D[d[0]]); }
        else {
            let mut gap = false;
            for (i, x) in d.iter().enumerate() {
                let left = d.len() - 1 - i;
                if *x == 0 { gap = true; continue; }
                if gap { out.push('零'); gap = false; }
                if !(d.len() == 2 && i == 0 && *x == 1) { out.push(D[*x]); }
                if left > 0 { out.push(['十', '百', '千'][left - 1]); }
            }
        }
        run.clear();
    };
    for c in s.chars() { if c.is_ascii_digit() { run.push(c); } else { flush(&mut run, &mut out); out.push(c); } }
    flush(&mut run, &mut out);
    out
}

/// So câu mẫu với các cách máy nghe được. `None` nếu máy không nghe ra chữ Hán nào.
pub fn reading(target: &str, heard: &[String]) -> Option<Reading> {
    let want: Vec<char> = numbers(target).chars().filter(|c| is_han(*c)).collect();
    if want.is_empty() { return None; }
    heard.iter().filter_map(|h| {
        let got: Vec<char> = numbers(h).chars().filter(|c| is_han(*c)).collect();
        if got.is_empty() { return None; }
        let (marks, extra) = align(&want, &got);
        let points: f64 = marks.iter().map(|m| match m.1 { Mark::Right => 1.0, Mark::Tone => 0.5, Mark::Wrong => 0.0 }).sum();
        // Đọc thừa cũng trừ điểm, nhẹ hơn đọc sai.
        let score = (100.0 * (points - 0.25 * extra as f64).max(0.0) / want.len() as f64).round() as u32;
        Some(Reading { marks, heard: got.iter().collect(), score })
    }).fold(None, |best: Option<Reading>, r| if best.as_ref().is_none_or(|b| r.score > b.score) { Some(r) } else { best })
}
/// Xếp hai dãy chữ khớp nhau với ít sai lệch nhất; trả về dấu của từng chữ mẫu và số chữ đọc thừa.
fn align(a: &[char], b: &[char]) -> (Vec<(char, Mark)>, usize) {
    let cost = |x, y| match compare(x, y) { Mark::Right => 0u32, Mark::Tone => 5, Mark::Wrong => 11 };
    let w = b.len() + 1;
    let mut t = vec![0u32; (a.len() + 1) * w];
    for i in 0..=a.len() { for j in 0..w {
        t[i * w + j] = match (i, j) { (0, _) => j as u32 * 10, (_, 0) => i as u32 * 10, _ => (t[(i - 1) * w + j - 1] + cost(a[i - 1], b[j - 1])).min(t[(i - 1) * w + j] + 10).min(t[i * w + j - 1] + 10) };
    } }
    let (mut i, mut j, mut out, mut extra) = (a.len(), b.len(), vec![], 0);
    while i > 0 || j > 0 {
        if i > 0 && j > 0 && t[i * w + j] == t[(i - 1) * w + j - 1] + cost(a[i - 1], b[j - 1]) { out.push((a[i - 1], compare(a[i - 1], b[j - 1]))); i -= 1; j -= 1; }
        else if i > 0 && t[i * w + j] == t[(i - 1) * w + j] + 10 { out.push((a[i - 1], Mark::Wrong)); i -= 1; }
        else { extra += 1; j -= 1; }
    }
    out.reverse();
    (out, extra)
}
/// Người học nói nghĩa tiếng Việt: đúng khi trùng một trong các nghĩa, không kể dấu câu và phần trong ngoặc.
pub fn meaning(vi: &str, heard: &[String]) -> bool {
    let clean = |s: &str| {
        let mut depth = 0;
        let s: String = s.to_lowercase().chars().filter(|c| { if *c == '(' { depth += 1; } let keep = depth == 0; if *c == ')' { depth -= 1; } keep }).map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
        format!(" {} ", s.split_whitespace().collect::<Vec<_>>().join(" "))
    };
    vi.split([',', ';', '/']).map(clean).filter(|m| m.trim().len() > 1).any(|m| heard.iter().any(|h| { let h = clean(h); h.contains(&m) || (h.trim().chars().count() > 3 && m.contains(&h)) }))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn read(a: &str, b: &[&str]) -> Reading { reading(a, &b.iter().map(|s| s.to_string()).collect::<Vec<_>>()).unwrap() }
    #[test]
    fn marks_sounds_not_letters() {
        assert_eq!(read("他是老师。", &["她是老师"]).score, 100);
        assert_eq!(read("老师，你好！", &["老师你好"]).score, 100);
        let r = read("我想买书", &["我想卖书"]);
        assert_eq!(r.marks[2], ('买', Mark::Tone));
        assert!(r.score > 80 && r.score < 100);
        let r = read("我喝茶", &["我喝水"]);
        assert_eq!(r.marks[2], ('茶', Mark::Wrong));
        assert_eq!(read("我喝茶", &["我喝"]).marks[2].1, Mark::Wrong);
        assert!(read("你好", &["你好你好"]).score < 100);
        assert_eq!(read("我喝茶", &["我喝水", "我喝茶"]).score, 100);
        assert!(reading("你好", &["hello".into()]).is_none());
    }
    #[test]
    fn digits() {
        for (a, b) in [("3", "三"), ("10", "十"), ("15", "十五"), ("20", "二十"), ("105", "一百零五"), ("2026", "二千零二十六"), ("13800", "一三八零零")] { assert_eq!(numbers(a), b); }
        assert_eq!(read("现在三点。", &["现在3点"]).score, 100);
    }
    #[test]
    fn every_course_character_has_a_sound() {
        let missing: String = crate::words::book().words.iter().flat_map(|w| w.zh.chars().chain(w.ex.chars())).filter(|c| is_han(*c) && !sounds().contains_key(c)).collect();
        assert_eq!(missing, "");
    }
    #[test]
    fn vietnamese_meaning() {
        let h = |s: &str| [s.to_string()];
        assert!(meaning("ngài, ông, bà (lịch sự)", &h("Ông")));
        assert!(meaning("xin chào", &h("nghĩa là xin chào.")));
        assert!(!meaning("xin chào", &h("tạm biệt")));
        assert!(!meaning("ăn", &h("văn phòng")));
    }
}
