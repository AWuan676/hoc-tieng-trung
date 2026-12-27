//! Từ vựng được nhúng thẳng vào chương trình từ `words.txt`.
use std::sync::OnceLock;

pub struct Word {
    pub lesson: usize,
    pub zh: &'static str,
    pub py: &'static str,
    pub hv: &'static str,
    pub vi: &'static str,
    pub ex: &'static str,
    pub ex_py: &'static str,
    pub ex_vi: &'static str,
    /// Đoạn giải thích ngắn: cách dùng, chỗ dễ nhầm. Nằm ở `notes.txt`, cùng thứ tự với `words.txt`.
    pub note: &'static str,
    /// Thanh của từng chữ, `0` là thanh nhẹ. Nằm ở `tones.txt`, cùng thứ tự.
    pub tone: &'static str,
    /// Tổng số nét của cả từ.
    pub strokes: u16,
}

pub struct Lesson {
    /// Quyển sách (cấp HSK) và số bài trong quyển.
    pub book: usize,
    pub no: usize,
    pub name: &'static str,
    /// Chữ Hán đại diện, viết trên bức trướng của bài.
    pub key: &'static str,
    pub first: usize,
    pub len: usize,
}

pub struct Book {
    pub words: Vec<Word>,
    pub lessons: Vec<Lesson>,
}

pub fn book() -> &'static Book {
    static BOOK: OnceLock<Book> = OnceLock::new();
    BOOK.get_or_init(|| parse(include_str!("../words.txt"), include_str!("../notes.txt"), include_str!("../tones.txt")))
}

fn parse(text: &'static str, notes: &'static str, tones: &'static str) -> Book {
    let mut tones = tones.lines().filter_map(|l| l.split_once('|'));
    let mut notes = notes.lines().filter_map(|l| l.split_once('|'));
    let mut book = Book { words: Vec::with_capacity(980), lessons: Vec::with_capacity(48) };
    let mut volume = 0;
    for line in text.lines().map(str::trim_end).filter(|l| !l.is_empty()) {
        let mut f = line.split('|');
        let mut next = || f.next().unwrap_or("");
        if let Some(v) = line.strip_prefix('@') {
            volume = v.parse().unwrap_or(0);
        } else if line.starts_with('#') {
            let no = next()[1..].parse().unwrap_or(0);
            let (name, key) = (next(), next());
            book.lessons.push(Lesson { book: volume, no, name, key, first: book.words.len(), len: 0 });
        } else {
            let lesson = book.lessons.len();
            let zh = next();
            // Lệch thứ tự thì bỏ trống, bài kiểm tra sẽ báo.
            let note = notes.next().filter(|n| n.0 == zh).map_or("", |n| n.1.trim());
            let (tone, strokes) = tones.next().filter(|t| t.0 == zh).and_then(|t| t.1.split_once('|')).map_or(("", 0), |(t, s)| (t, s.parse().unwrap_or(0)));
            book.words.push(Word { lesson, zh, py: next(), hv: next(), vi: next(), ex: next(), ex_py: next(), ex_vi: next(), note, tone, strokes });
            if let Some(l) = book.lessons.last_mut() {
                l.len += 1;
            }
        }
    }
    book
}

impl Book {
    /// Từ của bài `n`, đếm từ 1.
    pub fn of(&self, n: usize) -> &[Word] {
        let l = &self.lessons[n - 1];
        &self.words[l.first..l.first + l.len]
    }
    /// Các bài của một quyển, đánh số chung từ 1 đến 48.
    pub fn volume(&self, v: usize) -> std::ops::RangeInclusive<usize> {
        let first = self.lessons.iter().position(|l| l.book == v).unwrap_or(0) + 1;
        first..=first + self.lessons.iter().filter(|l| l.book == v).count() - 1
    }
    pub fn lesson(&self, n: usize) -> &Lesson {
        &self.lessons[n - 1]
    }
    pub fn find(&self, zh: &str) -> Option<&Word> {
        self.words.iter().find(|w| w.zh == zh)
    }
}

/// Bỏ dấu để tra từ. Nhận chuỗi đã tách dấu (NFD).
pub fn fold(nfd: &str) -> String {
    nfd.chars()
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c) && !matches!(c, ' ' | '\'' | '’'))
        .flat_map(char::to_lowercase)
        .map(|c| if c == 'đ' { 'd' } else { c })
        .collect()
}

/// Trộn ngẫu nhiên (Fisher-Yates); `rand` trả số trong [0, 1).
pub fn shuffle<T>(items: &mut [T], mut rand: impl FnMut() -> f64) {
    for i in (1..items.len()).rev() {
        items.swap(i, ((rand() * (i + 1) as f64) as usize).min(i));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn book_is_complete() {
        let b = book();
        assert_eq!((b.lessons.len(), b.words.len()), (48, 969));
        assert_eq!((b.volume(1), b.volume(2), b.volume(3)), (1..=15, 16..=30, 31..=48));
        assert!(b.lessons.iter().enumerate().all(|(i, l)| b.volume(l.book).start() + l.no == i + 2));
        assert_eq!(b.words.iter().map(|w| w.zh).collect::<HashSet<_>>().len(), 969);
        for w in &b.words {
            for f in [w.zh, w.py, w.hv, w.vi, w.ex, w.ex_py, w.ex_vi, w.note] {
                assert!(!f.is_empty(), "{} thiếu trường", w.zh);
            }
            assert_eq!(w.tone.len(), w.zh.chars().count(), "{} thiếu thanh", w.zh);
        }
        assert!(b.lessons.iter().all(|l| !l.key.is_empty()));
    }

    #[test]
    fn every_character_has_strokes() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/strokes");
        for c in book().words.iter().flat_map(|w| w.zh.chars()) {
            let text = std::fs::read_to_string(dir.join(format!("{:x}.txt", c as u32))).unwrap_or_default();
            assert!(!crate::stroke::parse(&text).is_empty(), "thiếu nét của {c}");
        }
    }

    #[test]
    fn folding_and_shuffle() {
        assert_eq!(fold("ho\u{323}c sinh"), "hocsinh");
        assert_eq!(fold("Đie\u{323}\u{302}n"), "dien");
        let mut v: Vec<_> = (0..50).collect();
        let mut x = 0.37;
        shuffle(&mut v, || { x = (x * 997.0_f64).fract(); x });
        assert_ne!(v, (0..50).collect::<Vec<_>>());
        v.sort();
        assert_eq!(v, (0..50).collect::<Vec<_>>());
    }
}
