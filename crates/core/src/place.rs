//! Đặt chỗ đang học: người đã học trước ở nơi khác chọn bài và buổi, mọi thứ trước đó coi như xong.
use crate::{course::{DAY, Plan, sessions, steps}, progress::{Note, Progress, Rec}, words::book};

/// Ghi chú nói quyển nào đang học, để Lão Gà Khô không đoán theo việc cũ.
pub const HERE: &str = "@o";
/// Những gì sẽ đổi, để hỏi lại trước khi làm.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Change { /** Bài trước đó được đánh dấu xong. */ pub lessons: usize, /** Từ được coi là đã nhớ. */ pub words: usize, /** Bài phía sau trong cùng quyển bị bỏ dấu đã xong. */ pub undone: usize }

fn bits(p: &Progress, n: usize) -> u32 { p.note(&format!("@s{n}")).and_then(|s| s.parse().ok()).unwrap_or(0) }
fn all(n: usize) -> u32 { (1 << steps(n).len()) - 1 }
/// Bài và buổi (đếm từ 0) đang học trong một quyển; `None` khi đã xong cả quyển.
pub fn current(p: &Progress, v: usize) -> Option<(usize, usize)> {
    book().volume(v).find(|n| bits(p, *n) & all(*n) != all(*n)).map(|n| (n, sessions(n).iter().position(|r| r.clone().any(|i| bits(p, n) & (1 << i) == 0)).unwrap_or(0)))
}
/// Bài phía sau trong cùng quyển, đang có dấu đã học.
fn later(p: &Progress, n: usize) -> Vec<usize> { (n + 1..=*book().volume(book().lesson(n).book).end()).filter(|m| bits(p, *m) > 0).collect() }
/// Từ của các bài trước mà chưa nhớ.
fn unknown(p: &Progress, n: usize) -> Vec<&'static str> { let mut out: Vec<&str> = vec![]; for w in book().words.iter().filter(|w| w.lesson < n && !p.known(w.zh)) { if !out.contains(&w.zh) { out.push(w.zh); } } out }
pub fn preview(p: &Progress, n: usize, words: bool) -> Change {
    Change { lessons: (1..n).filter(|m| bits(p, *m) & all(*m) != all(*m)).count(), words: if words { unknown(p, n).len() } else { 0 }, undone: later(p, n).len() }
}
/// Đặt chỗ đang học ở bài `n`, buổi `session`. `today` là 0 giờ hôm nay ở nơi người học. Trả về các khóa đã đổi, để hoàn tác.
pub fn set(p: &mut Progress, n: usize, session: usize, words: bool, now: f64, today: f64) -> Vec<String> {
    let mut touched = vec![];
    // Ghi lùi một ngày, để việc đánh dấu không bị tính là “hôm nay đã học”.
    let time = |p: &Progress, k: &str| p.time(k).map_or(now - DAY, |t| (now - DAY).max(t + 1.0));
    let mut note = |p: &mut Progress, k: String, text: String| { let t = time(p, &k); p.2.remove(&k); p.1.insert(k.clone(), Note { text, t }); touched.push(k); };
    for m in 1..n { if bits(p, m) & all(m) != all(m) { note(p, format!("@s{m}"), all(m).to_string()); } }
    let start = sessions(n).get(session).map_or(0, |r| r.start);
    if bits(p, n) != (1 << start) - 1 { note(p, format!("@s{n}"), ((1u32 << start) - 1).to_string()); }
    let v = book().lesson(n).book;
    for m in later(p, n) { let k = format!("@s{m}"); p.remove(&k, now); touched.push(k); }
    if words {
        for (i, zh) in unknown(p, n).into_iter().enumerate() {
            let t = time(p, zh);
            // Rải lịch ôn ra hai tuần, để không dồn cả trăm từ vào một ngày.
            p.2.remove(zh);
            p.0.insert(zh.into(), Rec { level: 3, due: now + (2 + i % 13) as f64 * DAY, t });
            touched.push(zh.into());
        }
    }
    // Đã có lịch thì tính lại hạn từ hôm nay, bắt đầu ở bài này.
    let k = format!("@plan{v}");
    if let Some(plan) = p.note(&k).and_then(Plan::decode) {
        p.set_note(&k, &Plan { day0: today, first: n, ..plan }.encode(), now);
        touched.push(k);
        let k = format!("@xin{v}");
        if p.note(&k).is_some() { p.set_note(&k, "0,0,0", now); touched.push(k); }
    }
    p.set_note(HERE, &v.to_string(), now);
    touched.push(HERE.into());
    touched
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::teacher::report;
    const NOW: f64 = 1.8e12;
    #[test]
    fn jumping_ahead_marks_what_came_before() {
        let mut p = Progress::default();
        p.mark("你好", false, NOW - 5.0);
        p.set_note("@plan1", "0,1,3,20", NOW - 9.0 * DAY);
        p.set_note("@xin1", "2,4,1", NOW - DAY);
        p.set_note("@h1", "9/20", 7.0);
        let old = p.clone();
        assert_eq!(current(&p, 1), Some((1, 0)));
        let c = preview(&p, 5, true);
        assert_eq!((c.lessons, c.undone), (4, 0));
        let keys = set(&mut p, 5, 2, true, NOW, NOW - 1000.0);
        assert_eq!(current(&p, 1), Some((5, 2)));
        let before = book().words.iter().filter(|w| w.lesson < 5).count();
        assert!(book().words.iter().filter(|w| w.lesson < 5).all(|w| p.known(w.zh) && !p.due(w.zh, NOW)) && c.words <= before && c.words > 50);
        assert!(book().words.iter().filter(|w| w.lesson >= 5).all(|w| !p.known(w.zh) || w.lesson < 5));
        let plan = Plan::decode(p.note("@plan1").unwrap()).unwrap();
        assert_eq!((plan.first, plan.pace, plan.hour, plan.day0), (5, 3, 20, NOW - 1000.0));
        assert_eq!((p.note("@xin1"), p.note("@h1")), (Some("0,0,0"), Some("9/20")));
        let r = report(&p, NOW, 7.0 * 3_600_000.0);
        assert_eq!((r.volume, r.lesson, r.late), (1, Some(5), 0));
        // Không tính là vừa học cả trăm mục hôm nay (chỉ từ học thật lúc nãy và dấu xóa cũ).
        assert!(r.today <= 1, "{}", r.today);
        // Hoàn tác, kể cả khi máy khác đã nhận bản mới.
        let mut other = old.clone();
        other.merge(&p);
        p.restore(&keys, &old, NOW + 5.0);
        other.merge(&p);
        for q in [&p, &other] {
            assert_eq!(q.1.iter().map(|(k, n)| (k, &n.text)).collect::<Vec<_>>(), old.1.iter().map(|(k, n)| (k, &n.text)).collect::<Vec<_>>());
            assert_eq!(q.0.keys().collect::<Vec<_>>(), old.0.keys().collect::<Vec<_>>());
        }
    }
    #[test]
    fn other_volumes_and_going_back() {
        let mut p = Progress::default();
        p.set_note("@s1", "1", NOW - 3.0);
        let two = *book().volume(2).start();
        set(&mut p, two, 0, false, NOW, NOW);
        assert_eq!((current(&p, 1), current(&p, 2)), (None, Some((two, 0))));
        assert!(p.0.is_empty());
        assert_eq!(report(&p, NOW, 0.0).lesson, Some(two));
        set(&mut p, two + 4, 0, false, NOW + 1.0, NOW);
        assert_eq!(preview(&p, two + 1, true).undone, 2);
        // Lùi lại: bài sau mất dấu, quyển trước giữ nguyên.
        set(&mut p, two + 1, 1, false, NOW + 2.0, NOW);
        assert_eq!((current(&p, 1), current(&p, 2)), (None, Some((two + 1, 1))));
        for n in 1..=book().lessons.len() { for s in 0..sessions(n).len() { let mut q = Progress::default(); set(&mut q, n, s, false, NOW, NOW); assert_eq!(current(&q, book().lesson(n).book), Some((n, s))); } }
    }
}
