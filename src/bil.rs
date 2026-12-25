//! Offline BIL interchange for geometry review. This module cannot address a device.
//! Only the observed 0.05 mm ISM layout is emitted. Unknown instructions fail closed.
use crate::{
    industrial::Trace,
    model::{Document, Point},
};
use std::time::{SystemTime, UNIX_EPOCH};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Pos(i32, i32);
impl Pos {
    fn from_point(p: Point, doc: &Document) -> Result<Self, String> {
        let value = Self((p.x * 20.).round() as i32, (-p.y * 20.).round() as i32);
        if !p.is_finite()
            || i16::try_from(value.0).is_err()
            || i16::try_from(value.1).is_err()
            || !doc.contains(p)
            || !doc.contains(value.point())
        {
            return Err("Có tọa độ ngoài khung hoặc vượt miền 16 bit của SEW.".into());
        }
        Ok(value)
    }
    fn point(self) -> Point {
        Point::new(self.0 as f64 / 20., -self.1 as f64 / 20.)
    }
}
struct Stream {
    words: Vec<u16>,
    bounds: [i32; 4],
    start: Pos,
    pos: Pos,
    expected: Vec<(Point, bool)>,
    controls: Vec<(usize, u8, u8)>,
}
impl Stream {
    fn new(p: Pos) -> Self {
        Self {
            words: vec![],
            bounds: [p.0, p.1, p.0, p.1],
            start: p,
            pos: p,
            expected: vec![(p.point(), false)],
            controls: vec![],
        }
    }
    fn control(&mut self, c: u8) {
        self.controls.push((self.words.len(), c, 0));
        self.words.push(u16::from_be_bytes([c, 0]));
    }
    fn step(&mut self, p: Pos, sewn: bool, limits: [f64; 2]) -> Result<(), String> {
        let (dx, dy) = (p.0 - self.pos.0, p.1 - self.pos.1);
        if dx == 0 && dy == 0 {
            return Err(
                "Có hai điểm trùng nhau sau làm tròn SEW. Hãy kiểm tra các mũi tại chỗ.".into(),
            );
        }
        if sewn {
            let length = (dx as f64).hypot(dy as f64) / 20.;
            if dx.abs() > 255
                || dy.abs() > 255
                || length + 1e-8 < limits[0]
                || length > limits[1] + 1e-8
            {
                return Err(format!("Mũi {length:.2} mm vượt giới hạn SEW sau khi làm tròn. Hãy điều chỉnh bước mũi."));
            }
        }
        let mut first = 0x20;
        for (axis, d) in [(0u8, dx), (8, dy)] {
            if d == 0 {
                continue;
            }
            let flags = axis | if d < 0 { 4 } else { 0 } | if sewn { 64 } else { 0 };
            let [hi, lo] = (d.unsigned_abs() as u16).to_be_bytes();
            if hi != 0 {
                self.words.push(u16::from_be_bytes([flags | first | 2, hi]));
                first = 0;
            }
            self.words.push(u16::from_be_bytes([flags | first, lo]));
            first = 0;
        }
        if self.words.len() > 32766 {
            return Err(
                "Khối lệnh SEW chỉ chứa được 65.534 byte. Hãy chia mẫu thành các phần nhỏ hơn."
                    .into(),
            );
        }
        self.bounds[0] = self.bounds[0].min(p.0);
        self.bounds[1] = self.bounds[1].min(p.1);
        self.bounds[2] = self.bounds[2].max(p.0);
        self.bounds[3] = self.bounds[3].max(p.1);
        self.pos = p;
        self.expected.push((p.point(), sewn));
        Ok(())
    }
    fn finish(mut self) -> Result<Vec<u8>, String> {
        self.control(0xff);
        if self.words.len() > 32767 {
            return Err("Khối lệnh SEW vượt 65.534 byte.".into());
        }
        let mut out = b"BIL\0\x23\x13\x00\xc8".to_vec();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        out.extend([0, 0]);
        out.extend((((now.as_millis() % 32767) + 1) as u16).to_be_bytes());
        out.resize(16, 0);
        let mut block = |id: u16, bytes: &[u8]| {
            out.extend([0xcd, 12, 0, 0]);
            out.extend((bytes.len() as u16).to_be_bytes());
            out.extend(id.to_be_bytes());
            out.extend([0; 4]);
            out.extend(bytes);
        };
        let pack = |a: &[u16]| a.iter().flat_map(|x| x.to_be_bytes()).collect::<Vec<u8>>();
        let k = self
            .words
            .iter()
            .fold(0u16, |v, &word| v.wrapping_sub(word));
        let [x0, y0, x1, y1] = self.bounds;
        block(2, &pack(&[500, 1000, 500, 1000]));
        block(
            3,
            &pack(&[
                k,
                self.start.0 as u16,
                self.start.1 as u16,
                111,
                65535,
                x1 as u16,
                x0 as u16,
                y1 as u16,
                y0 as u16,
            ]),
        );
        block(4, &pack(&self.words));
        let mut label = [0u8; 64];
        label[..16].copy_from_slice(b"Thiet ke mau may");
        block(5, &label);
        block(13, &pack(&timestamp(now.as_secs())));
        block(1, &[]);
        let t = Trace::parse(&out)?;
        if t.path != self.expected || t.controls != self.controls || self.bounds != t.bounds {
            return Err("Đọc lại SEW không khớp tọa độ, thứ tự lệnh hoặc khung bao.".into());
        }
        Ok(out)
    }
}
// UTC calendar fields stored as six big-endian words, as observed in ISM block 13.
fn timestamp(secs: u64) -> [u16; 6] {
    let mut days = (secs / 86400).min(3_000_000);
    let mut year = 1970u16;
    let leap = |y: u16| y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400));
    loop {
        let n = if leap(year) { 366 } else { 365 };
        if days < n {
            break;
        }
        days -= n;
        year += 1;
    }
    let mut month = 1;
    for n in [
        31,
        if leap(year) { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ] {
        if days < n {
            break;
        }
        days -= n;
        month += 1;
    }
    [
        year,
        month,
        days as u16 + 1,
        ((secs / 3600) % 24) as u16,
        ((secs / 60) % 60) as u16,
        (secs % 60) as u16,
    ]
}
/// Each path's first point is a position. Discontinuities get an explicit feed.
/// Deliberately reject codes we cannot represent, rather than silently removing them.
pub fn export(doc: &Document) -> Result<Vec<u8>, String> {
    let visible = || doc.entities.iter().filter(|e| e.visible);
    let n = visible().map(|e| e.stitches.len()).sum();
    doc.check_count(n)?;
    let mut stream = None;
    let mut was_sewing = false;
    let mut stitches = 0;
    for e in visible() {
        let feed = e.kind == "Feed";
        if !e.codes.is_empty() || (feed && !e.stitches.is_empty()) {
            return Err(format!(
                "Đường “{}” có mã hoặc dữ liệu chưa thể ghi vào SEW. Không tự bỏ mã.",
                e.name
            ));
        }
        let pts = if feed { &e.points } else { &e.stitches };
        if pts.len() < 2 {
            return Err(format!(
                "Đường “{}” cần ít nhất hai điểm {}.",
                e.name,
                if feed { "chạy không" } else { "kim" }
            ));
        }
        let first = Pos::from_point(pts[0], doc)?;
        let out = stream.get_or_insert_with(|| Stream::new(first));
        if (out.pos != first || feed) && was_sewing {
            out.control(0xfd);
            was_sewing = false;
        }
        if out.pos != first {
            out.step(first, false, doc.limits)?;
        }
        if !feed && !was_sewing && out.expected.len() > 1 {
            out.control(0xf4);
        }
        for (idx, &p) in pts.iter().enumerate().skip(1) {
            let target = Pos::from_point(p, doc)?;
            out.step(target, !feed, doc.limits)
                .map_err(|m| format!("{} · điểm {}. {m}", e.name, idx + 1))?;
            if !feed {
                stitches += 1;
            }
        }
        was_sewing = !feed;
    }
    if stitches == 0 {
        return Err("Mẫu SEW cần có chuyển động may.".into());
    }
    let mut out = stream.ok_or("Chưa có điểm để xuất.")?;
    if was_sewing {
        out.control(0xfd);
    }
    out.finish()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sample_roundtrip() {
        let d = crate::sample_document();
        let b = export(&d).unwrap();
        let t = Trace::parse(&b).unwrap();
        assert_eq!(t.path.iter().filter(|(_, s)| *s).count(), 454);
        assert_eq!(t.path.len(), 462);
        assert_eq!(t.controls.last().unwrap().1, 255);
        assert_eq!(t.bounds, [-1100, -1100, 1100, 1100]);
    }
    #[test]
    fn dates() {
        assert_eq!(timestamp(0), [1970, 1, 1, 0, 0, 0]);
        assert_eq!(timestamp(951782400), [2000, 2, 29, 0, 0, 0]);
    }
    #[test]
    fn mixed_signed_feeds() {
        let mut s = Stream::new(Pos(-12000, 2123));
        for target in [
            Pos(211, -342),
            Pos(-1790, 490),
            Pos(-1790, -534),
            Pos(-2046, -534),
        ] {
            s.step(target, false, [0.05, 12.7]).unwrap();
        }
        s.step(Pos(-2050, -531), true, [0.05, 12.7]).unwrap();
        let t = Trace::parse(&s.finish().unwrap()).unwrap();
        assert_eq!(t.path.len(), 6);
        assert_eq!(t.path.last(), Some(&(Point::new(-102.5, 26.55), true)));
    }
    #[test]
    fn never_truncate_or_drop_data() {
        let mut d = crate::sample_document();
        d.entities[0].codes.push(crate::model::StitchCode {
            index: 0,
            kind: "Stop".into(),
            value: 0,
        });
        assert!(export(&d).is_err());
        d.entities[0].codes.clear();
        d.entities[0].stitches[1] = d.entities[0].stitches[0];
        assert!(export(&d).is_err());
        d.entities[0].stitches[1] = Point::new(-45., 55.);
        assert!(export(&d).is_err());
        d.entities[0].stitches = vec![Point::default(), Point::new(1., 1.)]
            .into_iter()
            .cycle()
            .take(20000)
            .collect();
        assert!(export(&d).is_err());
    }
}
