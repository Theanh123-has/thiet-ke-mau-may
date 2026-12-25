//! Geometry-only stitch generation. Coordinates are millimetres, positive Y up.
use crate::model::{Document, Point};
use serde::{Deserialize, Serialize};

const LIMIT: usize = 500_000;
const EPS: f64 = 1.0e-8;
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Mode {
    #[default]
    Running,
    ByCount,
    Zigzag,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Plan {
    pub mode: Mode,
    pub pitch: f64,
    pub width: f64,
    pub count: usize,
    pub corners: bool,
    pub start_lock: bool,
    pub end_lock: bool,
}
impl Default for Plan {
    fn default() -> Self {
        Self {
            mode: Mode::Running,
            pitch: 2.5,
            width: 3.0,
            count: 40,
            corners: true,
            start_lock: false,
            end_lock: false,
        }
    }
}
impl Plan {
    pub fn validate(self) -> Result<(), String> {
        if !(0.05..=50.).contains(&self.pitch)
            || !(0.1..=50.).contains(&self.width)
            || !(2..=LIMIT).contains(&self.count)
        {
            return Err("Thông số tạo mũi không hợp lệ.".into());
        }
        Ok(())
    }
    pub fn generate(self, points: &[Point], closed: bool) -> Result<Vec<Point>, String> {
        self.validate()?;
        if points.len() > 1_000_000 || !points.iter().all(|p| p.is_finite()) {
            return Err("Đường vẽ quá dài hoặc có tọa độ lỗi.".into());
        }
        let mut path = points.to_vec();
        path.dedup_by(|a, b| a.distance(*b) < EPS);
        if path.len() < 2 {
            return Err("Cần hai điểm khác nhau để tạo mũi.".into());
        }
        if closed && path[0].distance(*path.last().unwrap()) > EPS {
            path.push(path[0]);
        }
        if closed && path.len() < 4 {
            return Err("Đường kín cần ít nhất ba đỉnh khác nhau.".into());
        }
        let mut distances = Vec::with_capacity(path.len());
        distances.push(0.0);
        for pair in path.windows(2) {
            distances.push(*distances.last().unwrap() + pair[0].distance(pair[1]));
        }
        let length = *distances.last().unwrap();
        if !length.is_finite() || length < EPS {
            return Err("Chiều dài đường vẽ không hợp lệ.".into());
        }
        // With corner preservation disabled the original fixed-pitch option
        // samples continuously, retaining the short final segment.
        if self.mode == Mode::Running && !self.corners {
            if length / self.pitch > (LIMIT - 1) as f64 {
                return Err("Quá 500.000 điểm kim. Hãy tăng bước mũi.".into());
            }
            let samples = crate::model::resample_by_pitch(&path, false, self.pitch);
            return self.finish(samples);
        }
        let mut sections = vec![0];
        if self.corners && self.mode != Mode::ByCount {
            // Split at turns >= 30 degrees. Smooth samples keep their shared pitch.
            for (k, w) in path.windows(3).enumerate() {
                let dot =
                    (w[1].x - w[0].x) * (w[2].x - w[1].x) + (w[1].y - w[0].y) * (w[2].y - w[1].y);
                if dot < 30f64.to_radians().cos() * w[0].distance(w[1]) * w[1].distance(w[2]) {
                    sections.push(k + 1);
                }
            }
        }
        sections.push(path.len() - 1);
        let mut result = vec![path[0]];
        let mut cursor = 1;
        for w in sections.windows(2) {
            let start = distances[w[0]];
            let span = distances[w[1]] - start;
            let n = if self.mode == Mode::ByCount {
                if closed && self.count < 4 {
                    return Err("Đường kín cần từ 4 điểm kim, kể cả điểm khép kín.".into());
                }
                self.count - 1
            } else {
                let min = if closed && sections.len() == 2 {
                    3
                } else if self.mode == Mode::Zigzag {
                    2
                } else {
                    1
                };
                ((span / self.pitch).ceil() as usize).max(min)
            };
            if n > LIMIT - result.len() {
                return Err("Quá 500.000 điểm kim trên một đường. Hãy tăng bước mũi.".into());
            }
            for j in 1..=n {
                if j == n {
                    result.push(path[w[1]]);
                    continue;
                }
                let s = start + span * j as f64 / n as f64;
                while cursor < w[1] && distances[cursor] < s {
                    cursor += 1;
                }
                let t = ((s - distances[cursor - 1]) / (distances[cursor] - distances[cursor - 1]))
                    .clamp(0., 1.);
                let (a, b) = (path[cursor - 1], path[cursor]);
                let (x, y) = (b.x - a.x, b.y - a.y);
                let offset = if self.mode == Mode::Zigzag {
                    (if result.len() % 2 == 1 { 1. } else { -1. }) * self.width * 0.5
                        / a.distance(b)
                } else {
                    0.
                };
                result.push(Point::new(
                    a.x + x * t - y * offset,
                    a.y + y * t + x * offset,
                ));
            }
        }
        self.finish(result)
    }
    fn finish(self, mut result: Vec<Point>) -> Result<Vec<Point>, String> {
        if result.len() < 2 {
            return Err("Không đủ điểm để tạo mũi. Hãy giảm bước mũi.".into());
        }
        if self.start_lock {
            let (a, b) = (result[0], result[1]);
            result.splice(1..1, [b, a]);
        }
        if self.end_lock {
            let n = result.len();
            result.extend([result[n - 2], result[n - 1]]);
        }
        if result.len() > LIMIT || !result.iter().all(|p| p.is_finite()) {
            return Err("Số mũi hoặc tọa độ vượt giới hạn.".into());
        }
        Ok(result)
    }
}

#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct Review {
    pub over_count: usize,
    pub outside: usize,
    pub short: usize,
    pub long: usize,
    pub empty: usize,
    pub feeds: usize,
    pub codes: usize,
    pub length: f64,
    pub longest: f64,
    pub first: Option<(u64, usize)>,
}
impl Review {
    pub fn issues(&self) -> usize {
        self.outside + self.short + self.long + self.empty + usize::from(self.over_count > 0)
    }
    pub fn check(doc: &Document) -> Self {
        let mut r = Self::default();
        let mut total = 0;
        for e in &doc.entities {
            if !e.visible {
                continue;
            }
            let is_feed = e.kind == "Feed";
            total += e.stitches.len();
            if doc.max_stitches > 0 && total > doc.max_stitches {
                r.over_count = total - doc.max_stitches;
                r.first
                    .get_or_insert((e.id, e.stitches.len().saturating_sub(r.over_count)));
            }
            if !is_feed && e.stitches.is_empty() {
                r.empty += 1;
                r.first.get_or_insert((e.id, 0));
            }
            if is_feed {
                r.feeds += e.points.len();
            }
            r.codes += e.codes.len();
            let pts = if is_feed || e.stitches.is_empty() {
                &e.points
            } else {
                &e.stitches
            };
            for (i, p) in pts.iter().enumerate() {
                if !doc.contains(*p) {
                    r.outside += 1;
                    r.first.get_or_insert((e.id, i));
                }
                if i == 0 || is_feed || e.stitches.is_empty() {
                    continue;
                }
                let length = p.distance(pts[i - 1]);
                r.length += length;
                r.longest = r.longest.max(length);
                if length + EPS < doc.limits[0] {
                    r.short += 1;
                    r.first.get_or_insert((e.id, i));
                }
                if length > doc.limits[1] + EPS {
                    r.long += 1;
                    r.first.get_or_insert((e.id, i));
                }
            }
        }
        r
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn line() -> [Point; 2] {
        [Point::default(), Point::new(10., 0.)]
    }
    #[test]
    fn closed_corner_path() {
        let p = crate::model::rectangle(Point::default(), Point::new(3., 4.));
        let result = Plan::default().generate(&p, true).unwrap();
        assert_eq!(result.len(), 9);
        assert_eq!(result[2], p[1]);
        assert_eq!(result[4], p[2]);
        assert_eq!(result[8], p[0]);
        assert!(result.windows(2).all(|w| w[0].distance(w[1]) <= 2.5));
    }
    #[test]
    fn fixed_count_and_locks() {
        let plan = Plan {
            mode: Mode::ByCount,
            count: 6,
            ..Plan::default()
        };
        let result = plan.generate(&line(), false).unwrap();
        assert_eq!(result.len(), 6);
        assert_eq!(result[3], Point::new(6., 0.));
        let locked = Plan {
            start_lock: true,
            end_lock: true,
            ..plan
        }
        .generate(&line(), false)
        .unwrap();
        assert_eq!(locked.len(), 10);
        assert_eq!(&locked[2..8], result);
        assert_eq!(locked.first(), result.first());
        assert_eq!(locked.last(), result.last());
    }
    #[test]
    fn zigzag_preserves_endpoints() {
        let plan = Plan {
            mode: Mode::Zigzag,
            width: 2.,
            ..Plan::default()
        };
        let result = plan.generate(&line(), false).unwrap();
        assert_eq!(result[1], Point::new(2.5, 1.));
        assert_eq!(result[2], Point::new(5., -1.));
        assert_eq!(result.last(), Some(&line()[1]));
    }
    #[test]
    fn malformed_path_is_bounded() {
        let plan = Plan::default();
        assert!(plan.generate(&[Point::default(); 2], false).is_err());
        assert!(plan
            .generate(&[Point::default(), Point::new(1.0e9, 1.)], false)
            .is_err());
        assert!(Plan {
            pitch: f64::NAN,
            ..plan
        }
        .generate(&line(), false)
        .is_err());
    }
    #[test]
    fn detects_out_of_frame_and_lengths() {
        let mut d = Document::new("test");
        let id = d.add_entity(line().to_vec(), false, "Line");
        d.entities[0].stitches = vec![Point::default(), Point::default(), Point::new(160., 0.)];
        let r = Review::check(&d);
        assert_eq!(
            (r.short, r.long, r.outside, r.first),
            (1, 1, 1, Some((id, 1)))
        );
        d.entities[0].visible = false;
        assert_eq!(Review::check(&d).issues(), 0);
    }
}
