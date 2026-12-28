//! Lịch ôn giãn cách và việc gộp tiến trình giữa các máy.
use crate::habit;
use std::collections::BTreeMap;

const DAY: f64 = 86_400_000.0;
const DAYS: [f64; 5] = [1.0, 3.0, 7.0, 14.0, 30.0];
pub const TOP: u8 = DAYS.len() as u8;

/// Trí nhớ về một từ. `t` là lúc học gần nhất; khi hai máy khác nhau, bản mới hơn được giữ.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rec {
    pub level: u8,
    pub due: f64,
    pub t: f64,
}

/// Tiến trình: trí nhớ từng từ, và các ghi chú (khóa bắt đầu bằng `@`) như bước đã học, điểm bài tập, lịch hạn.
/// Phần thứ ba là những khóa đã bị xóa và lúc xóa, để máy khác không gộp bản cũ trở lại. Một khóa chỉ nằm ở một trong hai bên.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Progress(pub BTreeMap<String, Rec>, pub BTreeMap<String, Note>, pub BTreeMap<String, f64>);
/// Đầu của giá trị báo khóa đã bị xóa: `x,lúc xóa`.
const GONE: &str = "x,";

#[derive(Clone, PartialEq, Debug)]
pub struct Note {
    pub text: String,
    pub t: f64,
}

impl Note {
    pub fn encode(&self) -> String {
        format!("{}~{}", self.text, self.t)
    }
    pub fn decode(s: &str) -> Option<Note> {
        let (text, t) = s.rsplit_once('~')?;
        let t: f64 = t.parse().ok()?;
        t.is_finite().then(|| Note { text: text.to_string(), t })
    }
}

impl Rec {
    pub fn encode(&self) -> String {
        format!("{},{},{}", self.level, self.due, self.t)
    }
    pub fn decode(s: &str) -> Option<Rec> {
        let mut p = s.split(',');
        let rec = Rec { level: p.next()?.parse().ok()?, due: p.next()?.parse().ok()?, t: p.next()?.parse().ok()? };
        (rec.level <= TOP && rec.due.is_finite() && rec.t.is_finite()).then_some(rec)
    }
}

impl Progress {
    pub fn mark(&mut self, zh: &str, remembered: bool, now: f64) -> Rec {
        let old = self.0.get(zh).map_or(0, |r| r.level);
        let rec = if remembered {
            let level = (old + 1).min(TOP);
            Rec { level, due: now + DAYS[level as usize - 1] * DAY, t: now }
        } else {
            Rec { level: 0, due: now, t: now }
        };
        self.2.remove(zh);
        self.0.insert(zh.to_string(), rec);
        rec
    }
    pub fn note(&self, key: &str) -> Option<&str> {
        self.1.get(key).map(|n| n.text.as_str())
    }
    pub fn set_note(&mut self, key: &str, text: &str, now: f64) {
        self.2.remove(key);
        self.1.insert(key.to_string(), Note { text: text.replace(['\n', '~'], " "), t: now });
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty() && self.1.is_empty() && self.2.is_empty()
    }
    /// Mọi mục dưới dạng chuỗi, để lưu hoặc gửi đi.
    pub fn entries(&self) -> impl Iterator<Item = (&String, String)> {
        self.0.iter().map(|(k, r)| (k, r.encode())).chain(self.1.iter().map(|(k, n)| (k, n.encode()))).chain(self.2.iter().map(|(k, t)| (k, format!("{GONE}{t}"))))
    }
    pub fn insert(&mut self, key: &str, value: &str) {
        if let Some(t) = value.strip_prefix(GONE).and_then(|t| t.parse::<f64>().ok()).filter(|t| t.is_finite()) {
            self.2.insert(key.to_string(), t);
        } else if key.starts_with('@') {
            if let Some(n) = Note::decode(value) { self.1.insert(key.to_string(), n); }
        } else if let Some(r) = Rec::decode(value) {
            self.0.insert(key.to_string(), r);
        }
    }
    pub fn known(&self, zh: &str) -> bool {
        self.0.get(zh).is_some_and(|r| r.level > 0)
    }
    pub fn due(&self, zh: &str, now: f64) -> bool {
        self.0.get(zh).is_some_and(|r| r.due <= now)
    }
    pub fn level(&self, zh: &str) -> u8 {
        self.0.get(zh).map_or(0, |r| r.level)
    }
    /// Lúc khóa này được ghi hoặc xóa lần cuối.
    pub(crate) fn time(&self, key: &str) -> Option<f64> {
        self.0.get(key).map(|r| r.t).or_else(|| self.1.get(key).map(|n| n.t)).or_else(|| self.2.get(key).copied())
    }
    /// Xóa một khóa. Lúc xóa luôn muộn hơn lần ghi cuối, kể cả khi đồng hồ hai máy lệch nhau.
    pub fn remove(&mut self, key: &str, now: f64) {
        let Some(t) = self.0.remove(key).map(|r| r.t).or_else(|| self.1.remove(key).map(|n| n.t)) else { return };
        self.2.insert(key.to_string(), now.max(t + 1.0));
    }
    /// Trả những khóa vừa đổi hoặc xóa về như bản cũ.
    pub fn restore(&mut self, keys: &[String], old: &Progress, now: f64) {
        for k in keys {
            let t = self.time(k).map_or(now, |t| now.max(t + 1.0));
            if let Some(r) = old.0.get(k) { self.2.remove(k); self.0.insert(k.clone(), Rec { t, ..*r }); }
            if let Some(n) = old.1.get(k) { self.2.remove(k); self.1.insert(k.clone(), Note { text: n.text.clone(), t }); }
            // Khóa mới sinh ra sau bản cũ thì bỏ đi.
            if !old.0.contains_key(k) && !old.1.contains_key(k) { self.remove(k, now); }
        }
    }
    /// Những bản ghi ở đây mới hơn (hoặc chưa có) so với `other`.
    pub fn newer_than(&self, other: &Progress) -> Progress {
        Progress(
            self.0.iter().filter(|(k, r)| other.time(k).is_none_or(|t| r.t > t)).map(|(k, r)| (k.clone(), *r)).collect(),
            self.1.iter().filter(|(k, n)| other.time(k).is_none_or(|t| n.t > t)).map(|(k, n)| (k.clone(), n.clone())).collect(),
            self.2.iter().filter(|(k, x)| other.time(k).is_none_or(|t| **x > t)).map(|(k, x)| (k.clone(), *x)).collect(),
        )
    }
    pub fn merge(&mut self, other: &Progress) {
        // Chuỗi ngày học của hai máy thì cộng lại, không phải máy nào ghi sau thì thắng.
        let both = self.1.get(habit::STREAK).cloned().zip(other.1.get(habit::STREAK).cloned());
        let fresh = other.newer_than(self);
        for k in fresh.0.keys().chain(fresh.1.keys()) { self.2.remove(k); }
        for k in fresh.2.keys() { self.0.remove(k); self.1.remove(k); }
        self.0.extend(fresh.0);
        self.1.extend(fresh.1);
        self.2.extend(fresh.2);
        if let Some((a, b)) = both {
            let (text, t) = (habit::join(&a.text, &b.text), a.t.max(b.t));
            if let Some(n) = self.1.get_mut(habit::STREAK) { if n.text != text { *n = Note { text, t: t + 1.0 }; } }
        }
    }
    pub fn encode(&self) -> String {
        self.entries().map(|(k, v)| format!("{k}={v}\n")).collect()
    }
    pub fn decode(text: &str) -> Progress {
        let mut p = Progress::default();
        for (k, v) in text.lines().filter_map(|l| l.split_once('=')) { p.insert(k, v); }
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedule_grows_then_resets() {
        let mut p = Progress::default();
        let gaps: Vec<_> = (0..6).map(|_| p.mark("水", true, 0.0).due / DAY).collect();
        assert_eq!(gaps, [1.0, 3.0, 7.0, 14.0, 30.0, 30.0]);
        assert!(p.known("水") && !p.due("水", DAY) && p.due("水", 31.0 * DAY));
        p.mark("水", false, 5.0);
        assert!(!p.known("水") && p.due("水", 5.0));
    }

    #[test]
    fn newest_wins_both_ways() {
        let (mut a, mut b) = (Progress::default(), Progress::default());
        a.mark("我", true, 100.0);
        a.mark("你", true, 100.0);
        b.mark("我", false, 200.0);
        b.mark("茶", true, 50.0);
        let up = a.newer_than(&b);
        assert_eq!(up.0.keys().collect::<Vec<_>>(), ["你"]);
        let mut left = a.clone();
        left.merge(&b);
        b.merge(&a);
        assert_eq!(left, b);
        assert_eq!(left.level("我"), 0);
    }

    #[test]
    fn deleting_reaches_every_device() {
        let mut phone = Progress::default();
        phone.mark("我", true, 100.0);
        phone.mark("茶", true, 100.0);
        phone.set_note("@s1", "7", 100.0);
        let mut laptop = phone.clone();
        laptop.remove("我", 90.0); // đồng hồ chậm hơn
        laptop.remove("@s1", 200.0);
        laptop.remove("水", 200.0); // chưa từng có thì không để lại dấu
        assert_eq!(laptop.2.len(), 2);
        assert_eq!(Progress::decode(&laptop.encode()), laptop);
        // Máy kia còn bản cũ: gộp hai chiều vẫn là đã xóa.
        phone.merge(&laptop);
        let mut back = laptop.clone();
        back.merge(&phone);
        assert_eq!((&phone, &back), (&laptop, &laptop));
        assert!(phone.0.contains_key("茶") && !phone.0.contains_key("我") && phone.note("@s1").is_none());
        // Học lại sau khi xóa thì tính từ đầu, và bản mới thắng dấu xóa.
        phone.mark("我", true, 300.0);
        laptop.merge(&phone);
        assert_eq!((laptop.level("我"), laptop.2.contains_key("我")), (1, false));
    }

    #[test]
    fn storage_round_trip_ignores_garbage() {
        let mut p = Progress::default();
        p.mark("你好", true, 1_798_000_000_123.0);
        p.set_note("@w4", "ABCD-A=~\nx", 7.0);
        assert_eq!(Progress::decode(&p.encode()), p);
        assert_eq!(p.note("@w4"), Some("ABCD-A=  x"));
        let mut newer = Progress::default();
        newer.set_note("@w4", "B", 9.0);
        p.merge(&newer);
        assert_eq!(p.note("@w4"), Some("B"));
        assert_eq!(Progress::decode("x=9,1,1\nhỏng\n你=1,NaN,2\n"), Progress::default());
    }
}
