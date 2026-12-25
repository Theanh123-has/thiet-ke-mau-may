//! TFD stitch interchange. Keep the drawing in mm, Y up. DST uses 0.1 mm.
use crate::model::{Document, Entity, Point, StitchCode};
const MAX_RECORDS: usize = 500_000;
const COLORS: [[u8; 3]; 6] = [
    [29, 90, 168],
    [16, 129, 118],
    [191, 94, 16],
    [130, 72, 162],
    [178, 46, 79],
    [39, 118, 72],
];
// Each balanced ternary digit occupies one positive and one negative bit.
const X: [(usize, u8, u8); 5] = [(0, 1, 2), (1, 1, 2), (0, 4, 8), (1, 4, 8), (2, 4, 8)];
const Y: [(usize, u8, u8); 5] = [
    (0, 128, 64),
    (1, 128, 64),
    (0, 32, 16),
    (1, 32, 16),
    (2, 32, 16),
];
fn axis(data: &[u8], bits: &[(usize, u8, u8)]) -> Result<i32, String> {
    let (mut value, mut w) = (0, 1);
    for &(k, a, b) in bits {
        let v = data[k] & (a | b);
        if v == (a | b) {
            return Err("DST có hai chiều ngược nhau trên cùng một bước.".into());
        }
        value += if v == a {
            w
        } else if v == b {
            -w
        } else {
            0
        };
        w *= 3;
    }
    Ok(value)
}
fn encode_axis(mut n: i32, record: &mut [u8; 3], bits: &[(usize, u8, u8)]) -> Result<(), String> {
    for &(k, a, b) in bits {
        let digit = (n + 1).rem_euclid(3) - 1;
        if digit > 0 {
            record[k] |= a;
        } else if digit < 0 {
            record[k] |= b;
        }
        n = (n - digit) / 3;
    }
    if n != 0 {
        return Err("DST chỉ chứa được tối đa 12,1 mm mỗi trục trong một mũi.".into());
    }
    Ok(())
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Op {
    Stitch,
    Jump,
    Code(&'static str, i32),
    End,
}
fn decode(r: &[u8], ext: &str) -> Result<(Op, i32, i32), String> {
    let (op, x, y) = match ext {
        "dst" => {
            if r[2] & 3 != 3 {
                return Err("Bản ghi DST bị lỗi.".into());
            }
            if r[2] & 0xf3 == 0xf3 {
                return Ok((Op::End, 0, 0));
            }
            let op = match r[2] & 0xc0 {
                0 => Op::Stitch,
                0x80 => Op::Jump,
                0xc0 => Op::Code("Color change", 0),
                _ => return Err("Chưa hỗ trợ DST có đính cườm.".into()),
            };
            (op, axis(r, &X)?, axis(r, &Y)?)
        }
        "dsb" | "dsz" => {
            let (c, x, y, xflag, yflag) = if ext == "dsb" {
                (r[0], r[2], r[1], 32, 64)
            } else {
                (r[2], r[1], r[0], 64, 32)
            };
            let op = match (ext, c) {
                (_, v) if v & 31 == 0 => Op::Stitch,
                (_, v) if v & 31 == 1 => Op::Jump,
                ("dsb", 0xf8) | ("dsz", 0xff) => Op::End,
                ("dsb", 0xe7) | ("dsz", 0x9b) => Op::Code("Trim", 0),
                ("dsb", 0xe8) | ("dsz", 0x82) => Op::Code("Stop", 0),
                ("dsb", 0xe9..=0xf7) => Op::Code("Needle", (c - 0xe8) as i32),
                ("dsz", 0x83..=0x9a) => Op::Code("Needle", ((c - 0x83) / 2) as i32),
                _ => return Err(format!("Mã {ext} {c:02X} chưa được hỗ trợ.")),
            };
            if matches!(op, Op::Stitch | Op::Jump) {
                (
                    op,
                    x as i32 * if c & xflag == 0 { 1 } else { -1 },
                    y as i32 * if c & yflag == 0 { 1 } else { -1 },
                )
            } else {
                (op, 0, 0)
            }
        }
        _ => return Err("Không nhận dạng được định dạng TFD.".into()),
    };
    Ok((op, x, y))
}
pub fn load(data: &[u8], ext: &str) -> Result<Document, String> {
    if data.len() < 515 || !data.starts_with(b"LA:") || data.len() > 512 + MAX_RECORDS * 3 + 1 {
        return Err("Thiếu đầu tệp TFD hoặc tệp vượt 500.000 lệnh.".into());
    }
    let name = String::from_utf8_lossy(&data[3..19])
        .split(['\r', '\n', '\0'])
        .next()
        .unwrap_or_default()
        .trim()
        .to_string();
    let mut d = Document::new(name);
    let (mut x, mut y) = (0i32, 0i32);
    let mut ended = false;
    let mut color = 0usize;
    let mut new_run = true;
    let mut needles = 0;
    let mut pending_needle = None;
    let records = &data[512..];
    for (i, record) in records.as_chunks::<3>().0.iter().enumerate() {
        let (op, dx, dy) = decode(record, ext).map_err(|e| format!("Lệnh {}. {e}", i + 1))?;
        if op == Op::End {
            if records[(i + 1) * 3..]
                .iter()
                .any(|v| !matches!(v, 0 | 0x1a | 32))
            {
                return Err("Có dữ liệu bất thường sau lệnh kết thúc TFD.".into());
            }
            ended = true;
            break;
        }
        if let Op::Code(kind, value) = op {
            if dx != 0 || dy != 0 {
                return Err("Chưa hỗ trợ lệnh đổi chỉ kèm chuyển động.".into());
            }
            if kind == "Needle" && needles == 0 {
                pending_needle = Some(value);
                color = value as usize;
                continue;
            }
            let e = d
                .entities
                .last_mut()
                .filter(|e| !e.stitches.is_empty())
                .ok_or("Không xác định được mũi gắn mã thao tác. Đã dừng để không mất lệnh.")?;
            e.codes.push(StitchCode {
                index: e.stitches.len() - 1,
                kind: kind.into(),
                value,
            });
            if kind == "Color change" {
                color += 1;
            } else if kind == "Needle" {
                color = value as usize;
            }
            new_run = true;
            continue;
        }
        let prev = Point::new(x as f64 / 10., y as f64 / 10.);
        x += dx;
        y += dy;
        let pos = Point::new(x as f64 / 10., y as f64 / 10.);
        let is_jump = op == Op::Jump;
        if new_run
            || d.entities
                .last()
                .is_none_or(|e| (e.kind == "Feed") != is_jump)
        {
            if d.entities.len() >= 50_000 {
                return Err("Quá nhiều đoạn rời trong tệp TFD.".into());
            }
            let id = d.next_id;
            d.next_id += 1;
            d.entities.push(Entity {
                id,
                kind: if is_jump { "Feed" } else { "Stitch" }.into(),
                entry: (!is_jump).then_some(prev),
                color: if is_jump {
                    [112, 128, 149]
                } else {
                    COLORS[color % COLORS.len()]
                },
                name: format!(
                    "{} {id}",
                    if is_jump {
                        "Chạy không"
                    } else {
                        "Đường kim"
                    }
                ),
                points: if is_jump { vec![prev] } else { vec![] },
                ..Default::default()
            });
        }
        let e = d.entities.last_mut().unwrap();
        if is_jump {
            e.points.push(pos);
        } else {
            if let Some(v) = pending_needle.take() {
                e.codes.push(StitchCode {
                    index: 0,
                    kind: "Initial needle".into(),
                    value: v,
                });
            }
            e.stitches.push(pos);
            needles += 1;
        }
        new_run = false;
    }
    if !ended && !(ext == "dsz" && records.len().is_multiple_of(3)) {
        return Err("Thiếu lệnh kết thúc TFD hoặc bản ghi bị cắt ngắn.".into());
    }
    if needles == 0 {
        return Err("Tệp không chứa mũi may.".into());
    }
    d.comment = format!(
        "Nhập từ {}. Màu hiển thị chỉ để phân biệt các lượt chỉ. Các bước nhảy được giữ riêng.",
        ext.to_uppercase()
    );
    d.validate()?;
    Ok(d)
}

#[derive(Default)]
struct Writer {
    bytes: Vec<u8>,
    x: i32,
    y: i32,
    min_x: i32,
    min_y: i32,
    max_x: i32,
    max_y: i32,
    changes: usize,
    needles: usize,
}
impl Writer {
    fn push(&mut self, r: [u8; 3]) -> Result<(), String> {
        if self.bytes.len() >= 3 * MAX_RECORDS {
            return Err("Quá 500.000 lệnh DST.".into());
        }
        self.bytes.extend(r);
        Ok(())
    }
    fn to(&mut self, p: Point, jump: bool, doc: &Document) -> Result<(), String> {
        let x = (10. * p.x).round() as i32;
        let y = (10. * p.y).round() as i32;
        if !p.is_finite()
            || x.unsigned_abs() > 99999
            || y.unsigned_abs() > 99999
            || !doc.contains(p)
            || !doc.contains(Point::new(x as f64 / 10., y as f64 / 10.))
        {
            return Err("Có điểm vượt khung may hoặc phạm vi của DST sau làm tròn.".into());
        }
        let (sx, sy) = (self.x, self.y);
        let (dx, dy) = (x - sx, y - sy);
        let steps = if jump {
            ((dx.abs().max(dy.abs()) + 120) / 121).max(1)
        } else {
            1
        };
        for i in 1..=steps {
            let nx = sx + (dx as f64 * i as f64 / steps as f64).round() as i32;
            let ny = sy + (dy as f64 * i as f64 / steps as f64).round() as i32;
            let mut r = [0, 0, if jump { 0x83 } else { 0x03 }];
            encode_axis(nx - self.x, &mut r, &X)?;
            encode_axis(ny - self.y, &mut r, &Y)?;
            self.push(r)?;
            self.x = nx;
            self.y = ny;
            self.min_x = self.min_x.min(nx);
            self.max_x = self.max_x.max(nx);
            self.min_y = self.min_y.min(ny);
            self.max_y = self.max_y.max(ny);
        }
        if !jump {
            self.needles += 1;
        }
        Ok(())
    }
}
pub fn export(doc: &Document) -> Result<Vec<u8>, String> {
    let mut w = Writer::default();
    for e in doc.entities.iter().filter(|e| e.visible) {
        if e.kind == "Feed" {
            if !e.stitches.is_empty() || !e.codes.is_empty() {
                return Err("Đường chạy không chứa dữ liệu mũi không rõ nghĩa.".into());
            }
            for (i, &p) in e.points.iter().enumerate() {
                if i == 0 && (p.x * 10.).round() == w.x as f64 && (p.y * 10.).round() == w.y as f64
                {
                    continue;
                }
                w.to(p, true, doc)?;
            }
            continue;
        }
        if e.stitches.is_empty() {
            return Err(format!(
                "Đường “{}” chưa tạo mũi. Hãy tạo mũi hoặc ẩn đường này.",
                e.name
            ));
        }
        let mut codes: Vec<_> = e.codes.iter().collect();
        codes.sort_by_key(|c| c.index);
        let mut codes = codes.into_iter().peekable();
        for (i, &p) in e.stitches.iter().enumerate() {
            let directly = i == 0
                && e.entry.is_some_and(|q| {
                    (q.x * 10.).round() == w.x as f64 && (q.y * 10.).round() == w.y as f64
                });
            if i == 0
                && !directly
                && ((p.x * 10.).round() != w.x as f64 || (p.y * 10.).round() != w.y as f64)
            {
                w.to(p, true, doc)?;
            }
            if i > 0
                || (directly
                    && ((p.x * 10.).round() != w.x as f64 || (p.y * 10.).round() != w.y as f64))
            {
                let length = (((p.x * 10.).round() - w.x as f64)
                    .hypot((p.y * 10.).round() - w.y as f64))
                    / 10.;
                if length + 1e-8 < doc.limits[0] || length > doc.limits[1] + 1e-8 {
                    return Err(format!(
                        "Đường “{}”, mũi {} dài {length:.2} mm sau làm tròn, ngoài giới hạn.",
                        e.name,
                        i + 1
                    ));
                }
            }
            w.to(p, false, doc)?;
            while let Some(c) = codes.next_if(|c| c.index == i) {
                if c.kind != "Color change" || c.value != 0 {
                    return Err(format!(
                        "Mã {} ({}) không thể ghi chính xác vào DST. Hãy lưu .psdesign để giữ mã.",
                        c.kind, c.value
                    ));
                }
                w.changes += 1;
                if w.changes > 999 {
                    return Err("Quá 999 lần đổi màu.".into());
                }
                w.push([0, 0, 0xc3])?;
            }
        }
        if codes.next().is_some() {
            return Err("Mã thao tác ngoài phạm vi mũi.".into());
        }
    }
    if w.needles == 0 {
        return Err("Không có mũi may đang hiện để xuất DST.".into());
    }
    doc.check_count(w.needles)?;
    w.push([0, 0, 0xf3])?;
    let label: String = doc
        .name
        .chars()
        .take(16)
        .map(|c| {
            if c.is_ascii_graphic() || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let signed = |x: i32| format!("{}{:5}", if x >= 0 { '+' } else { '-' }, x.abs());
    let header=format!("LA:{label:<16}\rST:{:7}\rCO:{:3}\r+X:{:5}\r-X:{:5}\r+Y:{:5}\r-Y:{:5}\rAX:{}\rAY:{}\rMX:+    0\rMY:+    0\rPD:******\r\x1a",w.bytes.len()/3,w.changes,w.max_x,-w.min_x,w.max_y,-w.min_y,signed(w.x),signed(w.y));
    let mut output = header.into_bytes();
    output.resize(512, b' ');
    output.extend(w.bytes);
    let parsed = load(&output, "dst")?;
    if parsed.stitch_count() != w.needles {
        return Err("Không khớp số mũi sau khi đọc lại DST.".into());
    }
    Ok(output)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(bytes: &[u8]) -> Vec<u8> {
        let mut v = b"LA:test".to_vec();
        v.resize(512, 32);
        v.extend(bytes);
        v
    }
    #[test]
    fn every_ternary_pair() {
        for dx in -121..=121 {
            for dy in -121..=121 {
                let mut r = [0, 0, 3];
                encode_axis(dx, &mut r, &X).unwrap();
                encode_axis(dy, &mut r, &Y).unwrap();
                assert_eq!(decode(&r, "dst").unwrap(), (Op::Stitch, dx, dy));
            }
        }
    }
    #[test]
    fn fixed_records_and_axes() {
        assert_eq!(decode(&[0x81, 0, 3], "dst").unwrap(), (Op::Stitch, 1, 1));
        assert_eq!(
            decode(&[0x20, 10, 20], "dsb").unwrap(),
            (Op::Stitch, -20, 10)
        );
        assert_eq!(decode(&[12, 20, 0x21], "dsz").unwrap(), (Op::Jump, 20, -12));
    }
    #[test]
    fn dst_positions_changes_and_long_travel() {
        let mut d = Document::new("mẫu");
        d.add_entity(vec![], false, "Stitch");
        let e = &mut d.entities[0];
        e.stitches = vec![
            Point::new(-102., 25.),
            Point::new(-98., 24.5),
            Point::new(-97., 26.),
        ];
        e.codes.push(StitchCode {
            index: 1,
            kind: "Color change".into(),
            value: 0,
        });
        let data = export(&d).unwrap();
        let read = load(&data, "dst").unwrap();
        assert_eq!(read.entities[0].kind, "Feed");
        assert_eq!(
            read.entities
                .iter()
                .flat_map(|e| e.stitches.iter().copied())
                .collect::<Vec<_>>(),
            d.entities[0].stitches
        );
        assert_eq!(read.entities[1].codes, d.entities[0].codes);
        assert_eq!(read.stitch_count(), 3);
    }
    #[test]
    fn no_inserted_jump_after_color_or_travel() {
        let stream = [
            1, 0, 3, 0, 0, 0xc3, 0x81, 0, 3, 1, 0, 0x83, 4, 0, 3, 0, 0, 0xf3,
        ];
        let d = load(&fixture(&stream), "dst").unwrap();
        let back = export(&d).unwrap();
        assert_eq!(&back[512..], &stream);
    }
    #[test]
    fn no_invented_movements() {
        assert!(load(&fixture(&[0, 0, 3]), "dst").is_err());
        assert!(load(&fixture(&[0, 0, 0x43, 0, 0, 0xf3]), "dst").is_err());
        let mut d = Document::new("large");
        d.add_entity(vec![], false, "Stitch");
        d.entities[0].stitches = vec![Point::default(), Point::new(12.2, 0.)];
        assert!(export(&d).is_err());
        d.entities[0].stitches[1] = Point::new(0.01, 0.);
        assert!(export(&d).is_err());
        d.entities[0].stitches[1] = Point::new(2., 0.);
        d.entities[0].codes.push(StitchCode {
            kind: "Trim".into(),
            value: 0,
            index: 1,
        });
        assert!(export(&d).is_err());
    }
}
