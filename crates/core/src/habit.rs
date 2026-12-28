//! Cài đặt của người học với Lão Gà Khô, và chuỗi ngày học liên tiếp (streak).
use crate::{course::DAY, progress::Progress};

pub const SETTINGS: &str = "@cai";
pub const STREAK: &str = "@lua";

/// `task`: 0 không giao, 1 ít, 2 vừa, 3 nhiều. `size`: 0 ngắn, 1 vừa, 2 dài. `talk`: 0 im, 1 ít, 2 vừa, 3 nhiều.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Settings { pub task: u8, pub size: u8, pub talk: u8, pub streak: bool }
impl Default for Settings { fn default() -> Self { Settings { task: 2, size: 1, talk: 2, streak: true } } }
impl Settings {
    pub fn of(p: &Progress) -> Settings { p.note(SETTINGS).and_then(Settings::decode).unwrap_or_default() }
    pub fn encode(&self) -> String { format!("{},{},{},{}", self.task, self.size, self.talk, self.streak as u8) }
    pub fn decode(s: &str) -> Option<Settings> {
        let mut f = s.split(',').map(|x| x.trim().parse::<u8>().ok());
        let s = Settings { task: f.next()??, size: f.next()??, talk: f.next()??, streak: f.next()?? == 1 };
        (s.task <= 3 && s.size <= 2 && s.talk <= 3).then_some(s)
    }
    /// Khoảng chờ tới bài đột xuất kế tiếp, tính bằng giờ: (ngắn nhất, dài nhất).
    pub fn gap(&self) -> Option<(f64, f64)> { match self.task { 1 => Some((40.0, 80.0)), 2 => Some((10.0, 38.0)), 3 => Some((3.0, 9.0)), _ => None } }
    /// Số từ trong một bài giao; `roll` từ 0 tới 1.
    pub fn words(&self, roll: f64) -> usize { let (a, n) = match self.size { 0 => (4, 2), 2 => (9, 4), _ => (5, 4) }; a + ((roll * n as f64) as usize).min(n - 1) }
}

/// Chuỗi ngày học. `days` là lịch các ngày gần đây: bit 0 là ngày học cuối, bit 1 là hôm trước đó.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Streak { pub count: u32, pub last: i64, pub best: u32, pub days: u32 }
/// Tình trạng hôm nay của chuỗi.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fire { /** Chưa có, hoặc đã đứt. */ Out, /** Hôm nay chưa học, còn giữ được. */ Fading(u32), /** Hôm nay đã học. */ Lit(u32) }
pub fn day(t: f64, zone: f64) -> i64 { ((t + zone) / DAY).floor() as i64 }
/// Những việc được tính là có học; đặt lịch, đổi cài đặt hay xóa tiến trình thì không.
pub fn is_study(key: &str) -> bool { ["@s", "@h", "@v", "@w", "@c", "@g", "@m", "@k", "@q"].iter().any(|x| key.strip_prefix(x).is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()))) }
impl Streak {
    pub fn of(p: &Progress) -> Option<Streak> { Streak::decode(p.note(STREAK)?) }
    fn decode(s: &str) -> Option<Streak> {
        let mut f = s.split(',');
        Some(Streak { count: f.next()?.parse().ok()?, last: f.next()?.parse().ok()?, best: f.next()?.parse().ok()?, days: f.next()?.parse().ok()? })
    }
    fn encode(&self) -> String { format!("{},{},{},{}", self.count, self.last, self.best, self.days) }
    pub fn fire(&self, today: i64) -> Fire { match today - self.last { d if d <= 0 && self.count > 0 => Fire::Lit(self.count), 1 if self.count > 0 => Fire::Fading(self.count), _ => Fire::Out } }
    /// Ngày `today - ago` có học không.
    pub fn on(&self, today: i64, ago: i64) -> bool { let k = self.last - (today - ago); (0..32).contains(&k) && self.days & (1 << k) != 0 }
}
/// Gộp chuỗi của hai máy: ngày nào có học ở một trong hai máy đều được tính.
pub fn join(a: &str, b: &str) -> String {
    let (Some(x), Some(y)) = (Streak::decode(a), Streak::decode(b)) else { return a.max(b).to_string() };
    let (new, old) = if (x.last, x.count) >= (y.last, y.count) { (x, y) } else { (y, x) };
    let gap = new.last - old.last;
    let days = new.days | if gap < 32 { old.days << gap } else { 0 };
    let run = days.trailing_ones();
    // Chuỗi dài hơn 32 ngày thì lịch không đủ chỗ; nối con số cũ nếu các ngày ở giữa đều có học.
    let linked = if (run as i64) > gap { old.count + gap as u32 } else { 0 };
    let count = new.count.max(run).max(linked);
    Streak { count, last: new.last, best: x.best.max(y.best).max(count), days }.encode()
}
/// Lần đầu có streak: dựng lại từ dấu giờ của những gì đã học.
fn from_history(p: &Progress, zone: f64) -> Streak {
    let mut days: Vec<i64> = p.0.values().map(|r| r.t).chain(p.1.iter().filter(|(k, _)| is_study(k)).map(|(_, n)| n.t)).map(|t| day(t, zone)).collect();
    days.sort();
    days.dedup();
    let Some(last) = days.last().copied() else { return Streak::default() };
    let count = days.iter().rev().enumerate().take_while(|(i, d)| **d == last - *i as i64).count() as u32;
    Streak { count, last, best: count, days: days.iter().filter(|d| last - **d < 32).fold(0, |m, d| m | 1 << (last - d)) }
}
pub fn streak(p: &Progress, zone: f64) -> Streak { Streak::of(p).unwrap_or_else(|| from_history(p, zone)) }
/// Vừa học xong một việc. Trả về độ dài chuỗi nếu đây là việc đầu tiên trong ngày.
pub fn touch(p: &mut Progress, now: f64, zone: f64) -> Option<u32> {
    let today = day(now, zone);
    let noted = Streak::of(p);
    // Dấu giờ của chính việc vừa xong đã nằm trong tiến trình, nên lần đầu thì tính luôn từ lịch sử.
    let Some(mut s) = noted else {
        let s = from_history(p, zone);
        let s = if s.last == today { s } else { Streak { count: 1, last: today, best: s.best.max(1), days: 1 } };
        p.set_note(STREAK, &s.encode(), now);
        return Some(s.count);
    };
    if today <= s.last { return None; }
    let gap = today - s.last;
    s.count = if gap == 1 { s.count + 1 } else { 1 };
    s.days = if gap < 32 { s.days << gap } else { 0 } | 1;
    s.last = today;
    s.best = s.best.max(s.count);
    p.set_note(STREAK, &s.encode(), now);
    Some(s.count)
}

#[cfg(test)]
mod tests {
    use super::*;
    const Z: f64 = 7.0 * 3_600_000.0;
    fn at(d: f64) -> f64 { 20_000.0 * DAY - Z + d * DAY }
    #[test]
    fn settings_round_trip() {
        let s = Settings { task: 3, size: 0, talk: 1, streak: false };
        assert_eq!(Settings::decode(&s.encode()), Some(s));
        assert_eq!((Settings::decode("9,1,1,1"), Settings::decode("1,1"), Settings::of(&Progress::default())), (None, None, Settings::default()));
        for size in 0..3 { let s = Settings { size, ..s }; for r in [0.0, 0.5, 0.999] { assert!((4..=12).contains(&s.words(r))); } }
        assert!(Settings { task: 0, ..s }.gap().is_none());
    }
    #[test]
    fn streak_grows_fades_and_breaks() {
        let mut p = Progress::default();
        assert_eq!(streak(&p, Z).fire(20_000), Fire::Out);
        p.mark("你好", true, at(0.1));
        assert_eq!((touch(&mut p, at(0.1), Z), touch(&mut p, at(0.9), Z)), (Some(1), None));
        // Sát nửa đêm giờ Việt Nam vẫn tính đúng ngày.
        assert_eq!((touch(&mut p, at(0.9999), Z), touch(&mut p, at(1.0001), Z)), (None, Some(2)));
        assert_eq!(touch(&mut p, at(2.5), Z), Some(3));
        let s = Streak::of(&p).unwrap();
        assert_eq!((s.fire(20_002), s.fire(20_003), s.fire(20_004)), (Fire::Lit(3), Fire::Fading(3), Fire::Out));
        assert_eq!(touch(&mut p, at(5.0), Z), Some(1));
        let s = Streak::of(&p).unwrap();
        assert_eq!((s.count, s.best), (1, 3));
        assert_eq!((0..7).map(|k| s.on(20_006, k)).collect::<Vec<_>>(), [false, true, false, false, true, true, true]);
    }
    #[test]
    fn two_devices_share_one_streak() {
        let mut phone = Progress::default();
        for d in 0..40 { phone.mark("你好", true, at(d as f64 + 0.3)); touch(&mut phone, at(d as f64 + 0.3), Z); }
        let mut laptop = phone.clone();
        // Hôm sau học trên điện thoại; hôm sau nữa mở máy tính, chưa kịp đồng bộ.
        phone.mark("老师", true, at(40.5));
        assert_eq!(touch(&mut phone, at(40.5), Z), Some(41));
        laptop.mark("谢谢", true, at(41.5));
        assert_eq!(touch(&mut laptop, at(41.5), Z), Some(1));
        let mut back = phone.clone();
        laptop.merge(&phone);
        back.merge(&laptop);
        for p in [&laptop, &back] { let s = Streak::of(p).unwrap(); assert_eq!((s.count, s.best, s.fire(20_041)), (42, 42, Fire::Lit(42))); }
        // Gộp thêm lần nữa thì không đổi gì, nên không đồng bộ vòng vòng.
        let same = laptop.clone();
        laptop.merge(&back);
        assert_eq!(laptop, same);
        assert!(laptop.newer_than(&back).is_empty());
        // Nghỉ thật một ngày thì vẫn đứt.
        let (mut a, mut b) = (Progress::default(), Progress::default());
        a.mark("我", true, at(1.0)); touch(&mut a, at(1.0), Z);
        b.mark("我", true, at(3.0)); touch(&mut b, at(3.0), Z);
        b.merge(&a);
        assert_eq!(Streak::of(&b).unwrap().count, 1);
    }
    #[test]
    fn first_streak_comes_from_history() {
        let mut p = Progress::default();
        p.mark("你好", true, at(0.5));
        p.set_note("@s1", "1", at(1.5));
        p.set_note("@plan1", "0,1,3,20", at(3.5)); // đặt lịch không phải là học
        p.mark("老师", true, at(2.5));
        assert_eq!(streak(&p, Z).fire(20_003), Fire::Fading(3));
        p.mark("谢谢", true, at(3.6));
        assert_eq!(touch(&mut p, at(3.6), Z), Some(4));
        assert_eq!(Streak::of(&p).unwrap().best, 4);
    }
}
