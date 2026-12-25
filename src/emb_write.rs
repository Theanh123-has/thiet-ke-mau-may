//! Narrow experimental EMB interchange. Synthesize geometry only, never embed
//! sender paths, received object metadata, firmware data or machine controls.
use crate::model::{Document, Point};
const HEADER: usize = 0x91c;
const RECORD: usize = 64;
fn word(out: &mut [u8], at: usize, val: u16) {
    out[at..at + 2].copy_from_slice(&val.to_le_bytes());
}
fn long(out: &mut [u8], at: usize, val: usize) {
    out[at..at + 4].copy_from_slice(&(val as u32).to_le_bytes());
}
fn quantize(p: Point) -> Result<[i16; 2], String> {
    let pair = [(p.x * 400.).round(), (p.y * 400.).round()];
    if pair.iter().any(|v| !(-32768.0..=32767.).contains(v)) {
        return Err("Hình học EMB thử nghiệm chỉ nhận tọa độ từ −81,92 đến 81,9175 mm trên mỗi trục. Hãy dùng .psdesign nếu mẫu lớn hơn.".into());
    }
    Ok(pair.map(|v| v as i16))
}
fn pair(out: &mut [u8], at: usize, p: [i16; 2]) {
    word(out, at, p[0] as u16);
    word(out, at + 2, p[1] as u16);
}
pub fn export(d: &Document) -> Result<Vec<u8>, String> {
    let visible: Vec<_> = d.entities.iter().filter(|e| e.visible).collect();
    if visible.is_empty() || visible.len() > 4096 {
        return Err("EMB thử nghiệm chỉ chứa từ 1 đến 4.096 đường hiện.".into());
    }
    let start = HEADER + RECORD * visible.len();
    let mut out = vec![0u8; start];
    word(&mut out, 32, 230);
    word(&mut out, 82, 230);
    long(&mut out, 34, HEADER);
    long(&mut out, 38, start - HEADER);
    for at in [42, 50, 58] {
        long(&mut out, at, start);
    }
    if !d.machine.eq_ignore_ascii_case("custom")
        && d.machine.len() <= 10
        && d.machine
            .bytes()
            .all(|v| v.is_ascii_alphanumeric() || b"_()-".contains(&v))
    {
        out[220..220 + d.machine.len()].copy_from_slice(d.machine.as_bytes());
    }
    for at in [240, 242, 244, 246, 280, 282] {
        word(&mut out, at, 0x8000);
    }
    word(&mut out, 256, visible.len() as u16);
    word(&mut out, 258, visible.len() as u16);
    word(&mut out, 272, 1);
    word(&mut out, 278, 1);
    let mut lo = [i16::MAX; 2];
    let mut hi = [i16::MIN; 2];
    let mut total = 0;
    let mut previous = None;
    for (idx, e) in visible.iter().enumerate() {
        let feed = e.kind == "Feed";
        if !e.codes.is_empty() || (feed && !e.stitches.is_empty()) {
            return Err(format!(
                "Đường “{}” có mã hoặc dữ liệu chưa hỗ trợ. Hãy lưu .psdesign để giữ nguyên.",
                e.name
            ));
        }
        let pts = if feed { &e.points } else { &e.stitches };
        if !(2..=65534).contains(&pts.len()) {
            return Err(format!(
                "Cần 2 đến 65.534 điểm {} trên đường “{}”.",
                if feed { "chạy không" } else { "kim" },
                e.name
            ));
        }
        let count = pts.len();
        let first = quantize(pts[0])?;
        total += count - usize::from(previous == Some(first));
        if total > 495_000 {
            return Err("Mẫu vượt giới hạn điểm EMB thử nghiệm.".into());
        }
        let pos = HEADER + idx * RECORD;
        let begin = out.len();
        let len = 18 + 4 * count;
        word(&mut out, pos, 4);
        long(&mut out, pos + 2, RECORD);
        long(&mut out, pos + 6, begin - start);
        long(&mut out, pos + 10, len);
        word(&mut out, pos + 16, 2);
        long(&mut out, pos + 32, count - 1);
        long(&mut out, pos + if feed { 44 } else { 48 }, count - 1);
        out.extend([14, 2, 0, if feed { 16 } else { 32 }, 8, 0, 0, 0, 0, 0, 0, 8]);
        out.extend(((count + 1) as u32).to_le_bytes());
        out.extend(if feed { [0x66, 0x66] } else { [0xff, 0xff] });
        if idx == 0 {
            pair(&mut out, 274, first);
        }
        for (j, &p) in pts.iter().enumerate() {
            let q = quantize(p)?;
            if j > 0 && previous == Some(q) && p != pts[j - 1] {
                return Err(format!(
                    "Hai điểm liên tiếp trên “{}” trùng nhau khi làm tròn EMB.",
                    e.name
                ));
            }
            for k in 0..2 {
                lo[k] = lo[k].min(q[k]);
                hi[k] = hi[k].max(q[k]);
                out.extend(q[k].to_le_bytes());
            }
            previous = Some(q);
        }
    }
    let len = out.len() - start;
    long(&mut out, 54, len);
    long(&mut out, 260, total);
    pair(&mut out, 264, lo);
    pair(&mut out, 268, hi);
    let back = crate::brother::load(&out)?;
    if back.entities.len() != visible.len() {
        return Err("Số đường EMB đọc lại không khớp.".into());
    }
    for (a, b) in visible.iter().zip(back.entities.iter()) {
        let (pa, pb) = if a.kind == "Feed" {
            (&a.points, &b.points)
        } else {
            (&a.stitches, &b.stitches)
        };
        if pa.len() != pb.len() || pa.iter().zip(pb).any(|(p, q)| p.distance(*q) > 0.00177) {
            return Err("Tọa độ EMB đọc lại không khớp.".into());
        }
    }
    Ok(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_private_strings_and_matches() {
        let mut d = crate::sample_document();
        d.machine = "BAS342H".into();
        d.comment = "secret comment".into();
        d.add_entity(vec![Point::default(), Point::new(1., -5.)], false, "Feed");
        let b = export(&d).unwrap();
        let back = crate::brother::load(&b).unwrap();
        assert_eq!(back.machine, "BAS342H");
        assert_eq!(back.stitch_count(), 462);
        assert_eq!(back.entities.len(), 9);
        assert!(b[84..220].iter().all(|v| *v == 0));
        assert!(!String::from_utf8_lossy(&b).contains("secret comment"));
    }
    #[test]
    fn bounds_and_codes_rejected() {
        let mut d = crate::sample_document();
        d.entities[0].stitches[0].x = 90.;
        assert!(export(&d).is_err());
        d.entities[0].visible = false;
        assert!(export(&d).is_ok());
        d.entities[1].codes.push(crate::model::StitchCode {
            index: 1,
            kind: "Stop".into(),
            value: 0,
        });
        assert!(export(&d).is_err());
    }
    #[test]
    fn truncated_input_and_malformed_counts_rejected() {
        let b = export(&crate::sample_document()).unwrap();
        for i in 0..b.len() {
            assert!(crate::brother::load(&b[..i]).is_err());
        }
        for off in [
            32,
            34,
            38,
            42,
            50,
            54,
            82,
            258,
            264,
            268,
            HEADER + 2,
            HEADER + 6,
            HEADER + 10,
            HEADER + 8 * 64 + 12,
        ] {
            let mut t = b.clone();
            t[off] ^= 0x80;
            assert!(crate::brother::load(&t).is_err(), "offset {off}");
        }
    }
}
