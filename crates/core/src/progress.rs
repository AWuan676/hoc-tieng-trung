//! Lịch ôn giãn cách và việc gộp tiến trình giữa các máy.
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

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Progress(pub BTreeMap<String, Rec>);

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
        self.0.insert(zh.to_string(), rec);
        rec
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
    /// Những bản ghi ở đây mới hơn (hoặc chưa có) so với `other`.
    pub fn newer_than(&self, other: &Progress) -> Progress {
        Progress(self.0.iter().filter(|(k, r)| other.0.get(*k).is_none_or(|o| r.t > o.t)).map(|(k, r)| (k.clone(), *r)).collect())
    }
    pub fn merge(&mut self, other: &Progress) {
        let fresh = other.newer_than(self);
        self.0.extend(fresh.0);
    }
    pub fn encode(&self) -> String {
        self.0.iter().map(|(k, r)| format!("{k}={}\n", r.encode())).collect()
    }
    pub fn decode(text: &str) -> Progress {
        Progress(text.lines().filter_map(|l| l.split_once('=')).filter_map(|(k, v)| Some((k.to_string(), Rec::decode(v)?))).collect())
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
    fn storage_round_trip_ignores_garbage() {
        let mut p = Progress::default();
        p.mark("你好", true, 1_798_000_000_123.0);
        assert_eq!(Progress::decode(&p.encode()), p);
        assert_eq!(Progress::decode("x=9,1,1\nhỏng\n你=1,NaN,2\n"), Progress::default());
    }
}
