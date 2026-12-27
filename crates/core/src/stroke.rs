//! Dữ liệu nét chữ và cách chấm nét người dùng viết.
//! Cách chấm dựa theo Hanzi Writer (MIT): vị trí đầu cuối, hướng, độ dài và hình dáng nét.

pub type P = (f64, f64);

pub struct Stroke {
    /// Đường viền SVG của nét.
    pub outline: String,
    /// Đường giữa, theo đúng chiều viết.
    pub median: Vec<P>,
}

/// Mỗi dòng một nét: `<path SVG>|x,y x,y ...`, trục y hướng lên như dữ liệu gốc.
pub fn parse(text: &str) -> Vec<Stroke> {
    text.lines()
        .filter_map(|l| {
            let (outline, pts) = l.split_once('|')?;
            let median: Vec<P> = pts.split(' ').filter_map(|p| { let (x, y) = p.split_once(',')?; Some((x.parse().ok()?, y.parse().ok()?)) }).collect();
            (median.len() > 1).then(|| Stroke { outline: outline.to_string(), median })
        })
        .collect()
}

fn dist(a: P, b: P) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

pub fn length(pts: &[P]) -> f64 {
    pts.windows(2).map(|w| dist(w[0], w[1])).sum()
}

/// Chia lại đường thành `n` điểm cách đều.
fn resample(pts: &[P], n: usize) -> Vec<P> {
    let step = length(pts) / (n - 1) as f64;
    let mut out = vec![pts[0]];
    let mut walked = 0.0;
    for w in pts.windows(2) {
        let d = dist(w[0], w[1]);
        while out.len() < n - 1 && d > 0.0 && walked + d >= step * out.len() as f64 {
            let k = (step * out.len() as f64 - walked) / d;
            out.push((w[0].0 + (w[1].0 - w[0].0) * k, w[0].1 + (w[1].1 - w[0].1) * k));
        }
        walked += d;
    }
    while out.len() < n {
        out.push(pts[pts.len() - 1]);
    }
    out
}

fn normalize(pts: &[P]) -> Vec<P> {
    let pts = resample(pts, 24);
    let n = pts.len() as f64;
    let c = pts.iter().fold((0.0, 0.0), |a, p| (a.0 + p.0 / n, a.1 + p.1 / n));
    let size = (pts.iter().map(|p| dist(*p, c).powi(2)).sum::<f64>() / n).sqrt().max(1e-6);
    pts.iter().map(|p| ((p.0 - c.0) / size, (p.1 - c.1) / size)).collect()
}

/// Khoảng cách Fréchet rời rạc giữa hai đường đã chuẩn hóa.
fn frechet(a: &[P], b: &[P]) -> f64 {
    let mut prev: Vec<f64> = vec![];
    for (i, p) in a.iter().enumerate() {
        let mut row: Vec<f64> = Vec::with_capacity(b.len());
        for (j, q) in b.iter().enumerate() {
            let d = dist(*p, *q);
            let reach = match (i, j) {
                (0, 0) => d,
                (0, _) => row[j - 1],
                (_, 0) => prev[0],
                _ => prev[j].min(prev[j - 1]).min(row[j - 1]),
            };
            row.push(reach.max(d));
        }
        prev = row;
    }
    prev[b.len() - 1]
}

fn average_gap(user: &[P], median: &[P]) -> f64 {
    let line = resample(median, 40);
    user.iter().map(|p| line.iter().map(|q| dist(*p, *q)).fold(f64::MAX, f64::min)).sum::<f64>() / user.len() as f64
}

fn fits(user: &[P], median: &[P]) -> bool {
    let (us, ue) = (user[0], user[user.len() - 1]);
    let (ms, me) = (median[0], median[median.len() - 1]);
    let ends = dist(us, ms) <= 260.0 && dist(ue, me) <= 260.0;
    let long_enough = (length(user) + 25.0) / (length(median) + 25.0) >= 0.35;
    let (a, b) = (resample(user, 24), resample(median, 24));
    let direction = a.windows(2).zip(b.windows(2)).map(|(u, m)| {
        let (du, dm) = ((u[1].0 - u[0].0, u[1].1 - u[0].1), (m[1].0 - m[0].0, m[1].1 - m[0].1));
        (du.0 * dm.0 + du.1 * dm.1) / (dist(u[0], u[1]) * dist(m[0], m[1])).max(1e-6)
    }).sum::<f64>() > 0.0;
    ends && long_enough && direction && average_gap(user, median) <= 220.0 && frechet(&normalize(user), &normalize(median)) <= 1.0
}

/// Nét người dùng viết có đúng là nét thứ `at` không (và không giống một nét sau hơn).
pub fn matches(user: &[P], strokes: &[Stroke], at: usize) -> bool {
    if user.len() < 2 || length(user) < 12.0 || !fits(user, &strokes[at].median) {
        return false;
    }
    let gap = average_gap(user, &strokes[at].median);
    !strokes[at + 1..].iter().any(|s| fits(user, &s.median) && average_gap(user, &s.median) < gap * 0.6)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(c: char) -> Vec<Stroke> {
        let path = format!("{}/../../web/strokes/{:x}.txt", env!("CARGO_MANIFEST_DIR"), c as u32);
        parse(&std::fs::read_to_string(path).unwrap())
    }
    fn wobble(m: &[P]) -> Vec<P> {
        resample(m, 30).iter().enumerate().map(|(i, p)| (p.0 + (i as f64 * 1.7).sin() * 22.0 + 20.0, p.1 + (i as f64 * 2.3).cos() * 22.0 - 15.0)).collect()
    }

    #[test]
    fn accepts_every_stroke_in_the_book_with_a_shaky_hand() {
        let mut chars: Vec<char> = crate::words::book().words.iter().flat_map(|w| w.zh.chars()).collect();
        chars.sort();
        chars.dedup();
        let (mut total, mut bad) = (0, vec![]);
        for c in chars {
            let s = load(c);
            for i in 0..s.len() {
                total += 1;
                if !matches(&wobble(&s[i].median), &s, i) { bad.push((c, i + 1)); }
            }
        }
        assert!(bad.len() * 100 <= total, "{} trong {total} nét bị từ chối: {bad:?}", bad.len());
    }

    #[test]
    fn rejects_backwards_wrong_and_tiny_strokes() {
        let s = load('大');
        let back: Vec<P> = s[0].median.iter().rev().copied().collect();
        assert!(!matches(&back, &s, 0));
        assert!(!matches(&s[1].median, &s, 0));
        assert!(!matches(&[s[0].median[0], (s[0].median[0].0 + 5.0, s[0].median[0].1)], &s, 0));
        assert!(!matches(&[], &s, 0));
    }
}
