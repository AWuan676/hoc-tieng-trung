//! Chọn phần tiến trình cần xóa: theo quyển hoặc bài, và theo loại.
use crate::{course::steps, progress::Progress, teacher, words::book};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Part { Words, Steps, Work, Plan }
pub const PARTS: [Part; 4] = [Part::Words, Part::Steps, Part::Work, Part::Plan];
/// Phạm vi: tất cả, một quyển, hoặc một bài.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Scope { All, Book(usize), Lesson(usize) }

impl Scope {
    fn covers(self, n: usize) -> bool { match self { Scope::All => true, Scope::Book(v) => book().volume(v).contains(&n), Scope::Lesson(x) => x == n } }
    fn covers_book(self, v: usize) -> bool { match self { Scope::All => true, Scope::Book(x) => x == v, Scope::Lesson(_) => false } }
}
/// Các khóa thuộc phần này trong phạm vi này, chỉ tính khóa đang có.
pub fn keys(p: &Progress, scope: Scope, part: Part) -> Vec<String> {
    if part == Part::Words {
        // Từ không còn trong sách chỉ bị xóa khi xóa tất cả.
        return p.0.keys().filter(|k| book().words.iter().find(|w| w.zh == **k).map_or(scope == Scope::All, |w| scope.covers(w.lesson))).cloned().collect();
    }
    p.1.keys().filter(|k| {
        let kind = k.trim_end_matches(|c: char| c.is_ascii_digit());
        let n: usize = k[kind.len()..].parse().unwrap_or(0);
        match (part, kind) {
            (Part::Steps, "@s" | "@v" | "@k") | (Part::Work, "@w" | "@h" | "@c") => scope.covers(n),
            (Part::Work, "@m") | (Part::Plan, "@plan" | "@xin") => scope.covers_book(n),
            (Part::Work, "@g" | "@q") | (Part::Steps, "@o" | "@lua") => scope == Scope::All,
            _ => false,
        }
    }).cloned().collect()
}
/// Số lượng để hiện cho người học, và đơn vị của nó.
pub fn count(p: &Progress, scope: Scope, part: Part) -> usize {
    let k = keys(p, scope, part);
    match part {
        Part::Steps => k.iter().filter_map(|k| Some((k.strip_prefix("@s")?.parse::<usize>().ok()?, p.note(k)?.parse::<u32>().ok()?))).map(|(n, d)| (0..steps(n).len()).filter(|i| d & (1 << i) != 0).count()).sum::<usize>().max(usize::from(!k.is_empty())),
        Part::Plan => k.iter().filter(|k| k.starts_with("@plan")).count(),
        _ => k.len(),
    }
}
/// Xóa các phần đã chọn; trả về những khóa bị đụng tới, để hoàn tác.
pub fn wipe(p: &mut Progress, scope: Scope, parts: &[Part], now: f64) -> Vec<String> {
    let mut gone: Vec<String> = parts.iter().flat_map(|x| keys(p, scope, *x)).collect();
    if parts.contains(&Part::Words) && p.note(teacher::MISTAKES).is_some() {
        // Sổ từ hay sai gộp mọi bài trong một ghi chú: chỉ bỏ những từ thuộc phạm vi.
        let left: Vec<String> = teacher::mistakes(p).iter().filter(|m| !scope.covers(m.0.lesson)).map(|(w, n, t)| format!("{}:{n}:{t:.0}", w.zh)).collect();
        if left.len() < teacher::mistakes(p).len() || scope == Scope::All {
            if !left.is_empty() { p.set_note(teacher::MISTAKES, &left.join(" "), now); }
            gone.push(teacher::MISTAKES.into());
            if !left.is_empty() { for k in &gone { if k != teacher::MISTAKES { p.remove(k, now); } } return gone; }
        }
    }
    for k in &gone { p.remove(k, now); }
    gone
}

#[cfg(test)]
mod tests {
    use super::*;
    fn learner() -> Progress {
        let mut p = Progress::default();
        let b = book();
        let two = b.of(2)[0].zh;
        let far = b.of(*b.volume(2).start())[0].zh;
        for w in ["你好", two, far] { p.mark(w, true, 10.0); }
        for (k, v) in [("@s1", "7"), ("@s2", "3"), ("@s16", "1"), ("@w1", "A"), ("@h1", "15/20"), ("@v1", "你"), ("@c2", "a:1"), ("@m1", "50"), ("@plan1", "0,1,3,20"), ("@xin1", "1,2,0"), ("@g7", "4/8|")] { p.set_note(k, v, 10.0); }
        teacher::note_answer(&mut p, "你好", false, 10.0);
        teacher::note_answer(&mut p, two, false, 11.0);
        p
    }
    #[test]
    fn only_what_was_chosen_goes() {
        let start = learner();
        let mut p = start.clone();
        wipe(&mut p, Scope::Lesson(1), &[Part::Words, Part::Steps], 100.0);
        assert!(!p.0.contains_key("你好") && p.0.len() == 2 && p.note("@s1").is_none() && p.note("@v1").is_none());
        assert_eq!((p.note("@s2"), p.note("@w1"), p.note("@h1"), p.note("@plan1")), (Some("3"), Some("A"), Some("15/20"), Some("0,1,3,20")));
        assert_eq!(teacher::mistakes(&p).len(), 1);
        let mut p = start.clone();
        wipe(&mut p, Scope::Book(1), &[Part::Work, Part::Plan], 100.0);
        assert!(["@w1", "@h1", "@c2", "@m1", "@plan1", "@xin1"].iter().all(|k| p.note(k).is_none()) && p.0 == start.0 && p.note("@s16").is_some() && p.note("@g7").is_some());
        let mut p = start.clone();
        wipe(&mut p, Scope::Book(2), &PARTS, 100.0);
        assert!(p.note("@s16").is_none() && p.0.len() == 2 && p.note("@s1").is_some());
        let mut p = start.clone();
        wipe(&mut p, Scope::All, &PARTS, 100.0);
        assert!(p.0.is_empty() && p.1.is_empty());
    }
    #[test]
    fn undo_and_counts() {
        let start = learner();
        assert_eq!([count(&start, Scope::All, Part::Words), count(&start, Scope::Book(1), Part::Steps), count(&start, Scope::Lesson(1), Part::Work), count(&start, Scope::All, Part::Plan)], [3, 5, 2, 1]);
        for (scope, parts) in [(Scope::All, &PARTS[..]), (Scope::Lesson(1), &[Part::Words][..])] {
            let mut p = start.clone();
            let gone = wipe(&mut p, scope, parts, 100.0);
            // Máy khác đã nhận lệnh xóa rồi mới hoàn tác.
            let mut other = start.clone();
            other.merge(&p);
            p.restore(&gone, &start, 100.0);
            other.merge(&p);
            for q in [&p, &other] {
                assert_eq!(q.0.iter().map(|(k, r)| (k, r.level, r.due)).collect::<Vec<_>>(), start.0.iter().map(|(k, r)| (k, r.level, r.due)).collect::<Vec<_>>());
                assert_eq!(q.1.iter().map(|(k, n)| (k, &n.text)).collect::<Vec<_>>(), start.1.iter().map(|(k, n)| (k, &n.text)).collect::<Vec<_>>());
            }
        }
    }
}
