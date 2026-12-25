//! Strict, read-only BIL motion preview. No connection to a machine or ROM.
//! This is the observed ISMS variant, distinct from Janome .sew.
use crate::model::{Document, Entity, Point};
#[derive(Debug)]
pub struct Trace {
    pub path: Vec<(Point, bool)>,
    pub controls: Vec<(usize, u8, u8)>,
    pub bounds: [i32; 4],
    pub raw_axes: usize,
    breaks: Vec<usize>,
}
fn u16be(bytes: &[u8]) -> u16 {
    u16::from_be_bytes([bytes[0], bytes[1]])
}
fn point(x: i32, y: i32) -> Point {
    Point::new(x as f64 / 20., -y as f64 / 20.)
}
impl Trace {
    /// Clone the grouped path as a geometry layer. Each sewn segment begins
    /// at its previous endpoint. Never translate a control code into a motion.
    pub fn geometry(&self, name: &str, center: Option<Point>) -> Document {
        let mut d = Document::new(name);
        let [a, b, c, f] = self.bounds;
        let transform = |p: Point| {
            if let Some(target) = center {
                Point::new(
                    p.x - (a + c) as f64 / 40. + target.x,
                    p.y + (b + f) as f64 / 40. + target.y,
                )
            } else {
                p
            }
        };
        for (i, segment) in self.path.windows(2).enumerate() {
            let (p, stitch) = segment[1];
            if self.breaks.binary_search(&i).is_ok()
                || d.entities
                    .last()
                    .is_none_or(|e| (e.kind == "Stitch") != stitch)
            {
                let id = d.next_id;
                d.next_id += 1;
                let mut e = Entity {
                    id,
                    kind: if stitch { "Stitch" } else { "Feed" }.into(),
                    name: format!(
                        "SEW · {} {id}",
                        if stitch {
                            "Đường kim"
                        } else {
                            "Chạy không"
                        }
                    ),
                    color: if stitch {
                        [17, 121, 134]
                    } else {
                        [159, 117, 66]
                    },
                    ..Default::default()
                };
                let start = transform(segment[0].0);
                if stitch {
                    e.stitches.push(start)
                } else {
                    e.points.push(start)
                }
                d.entities.push(e);
            }
            let e = d.entities.last_mut().unwrap();
            if stitch {
                e.stitches.push(transform(p))
            } else {
                e.points.push(transform(p))
            }
        }
        d.comment=format!("Hình học từ {name} · 0,05 mm/bước, đảo Y. Đã bỏ {} mã gốc. Có thêm điểm đầu cho mỗi đoạn may. {}. Cần kiểm tra lại đường chạy và mã trước khi xuất.",self.controls.len(),if center.is_some(){"Đã căn tâm khung"}else{"Giữ gốc của tệp"});
        d
    }
    pub fn report(&self) -> String {
        let mut out = String::from("record,code,argument,hex\r\n");
        for (i, c, v) in &self.controls {
            out.push_str(&format!("{},{c},{v},{c:02X} {v:02X}\r\n", i + 1));
        }
        out
    }
    pub fn parse(data: &[u8]) -> Result<Self, String> {
        if data.len() < 16
            || data[..10] != *b"BIL\x00\x23\x13\x00\xc8\x00\x00"
            || data[12..16] != [0; 4]
        {
            return Err("Chỉ xem được SEW công nghiệp có đầu tệp BIL đã nhận diện. SEW Janome là định dạng khác.".into());
        }
        let mut cursor = 16;
        let mut parts = Vec::new();
        for (id, len) in [(2, 8), (3, 18), (4, 0), (5, 64), (13, 12), (1, 0)] {
            let h = data.get(cursor..cursor + 12).ok_or("Thiếu đầu khối BIL.")?;
            let size = u16be(&h[4..6]) as usize;
            if h[..4] != [0xcd, 12, 0, 0]
                || h[8..] != [0; 4]
                || u16be(&h[6..8]) != id
                || (id != 4 && size != len)
            {
                return Err(format!("Khối BIL {id} không hợp lệ."));
            }
            cursor += 12;
            parts.push(
                data.get(cursor..cursor + size)
                    .ok_or("Khối BIL bị cắt ngắn.")?,
            );
            cursor += size;
        }
        if cursor != data.len()
            || !parts[0]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|x| u16be(x))
                .eq([500, 1000, 500, 1000])
        {
            return Err("Độ phân giải hoặc bố cục SEW chưa hỗ trợ.".into());
        }
        let info = parts[1]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|v| u16be(v) as i16 as i32)
            .collect::<Vec<_>>();
        let stream = parts[2];
        if info[3..5] != [111, -1]
            || stream.is_empty()
            || stream.len() % 2 != 0
            || !stream.ends_with(&[0xff, 0])
        {
            return Err("Thiếu lệnh kết thúc hoặc sai cấu trúc SEW.".into());
        }
        let check = stream
            .as_chunks::<2>()
            .0
            .iter()
            .map(|x| u16be(x))
            .fold(info[0] as u16, u16::wrapping_add);
        if check != 0 {
            return Err("Tổng kiểm tra khối lệnh SEW không khớp.".into());
        }
        let (mut x, mut y) = (info[1], info[2]);
        let mut bounds = [x, y, x, y];
        let mut path = vec![(point(x, y), false)];
        let mut controls = vec![];
        let mut breaks = vec![];
        let mut axes = 0;
        let mut prev: Option<(u8, bool)> = None;
        for (i, word) in stream.as_chunks::<2>().0.iter().enumerate() {
            let (cmd, arg) = (word[0], word[1]);
            if cmd >= 0xf0 {
                if prev.is_some_and(|(prior, _)| prior & 2 != 0) {
                    return Err("Lệnh chạy không thiếu byte thấp.".into());
                }
                if !matches!(cmd, 0xf0 | 0xf4 | 0xfb | 0xfc | 0xfd | 0xfe | 0xff)
                    || (cmd == 0xff && 2 * (i + 1) != stream.len())
                {
                    return Err(format!("Mã BIL {cmd:02X} chưa hỗ trợ ở bản ghi {}.", i + 1));
                }
                controls.push((i, cmd, arg));
                if matches!(cmd, 0xfd | 0xf0) {
                    breaks.push(path.len() - 1);
                }
                prev = None;
                continue;
            }
            let sewn = cmd & 64 != 0;
            if cmd & 0x91 != 0 || (sewn && cmd & 2 != 0) {
                return Err("Cờ trục SEW chưa hỗ trợ.".into());
            }
            let starts = cmd & 0x20 != 0;
            if !starts {
                let Some((prior, kind)) = prev else {
                    return Err("Thiếu điểm đầu nhóm SEW.".into());
                };
                let prev_y = prior & 8 != 0;
                let y_axis = cmd & 8 != 0;
                let same_axis_prefix =
                    !sewn && prior & 2 != 0 && cmd & 2 == 0 && prior & 4 == cmd & 4;
                if kind != sewn || (prev_y && !y_axis) || (prev_y == y_axis && !same_axis_prefix) {
                    return Err("Thứ tự trục SEW chưa hỗ trợ.".into());
                }
            }
            if prev.is_some_and(|(prior, _)| prior & 2 != 0 && (starts || prior & 8 != cmd & 8)) {
                return Err("Thiếu byte thấp của lệnh chạy không SEW.".into());
            }
            let step =
                arg as i32 * if cmd & 2 != 0 { 256 } else { 1 } * if cmd & 4 != 0 { -1 } else { 1 };
            if cmd & 8 == 0 {
                x += step
            } else {
                y += step
            }
            if i16::try_from(x).is_err() || i16::try_from(y).is_err() {
                return Err("Tọa độ SEW vượt phạm vi 16 bit.".into());
            }
            bounds = [
                bounds[0].min(x),
                bounds[1].min(y),
                bounds[2].max(x),
                bounds[3].max(y),
            ];
            if starts {
                path.push((point(x, y), sewn));
            } else {
                *path.last_mut().unwrap() = (point(x, y), sewn);
            }
            prev = Some((cmd, sewn));
            axes += 1;
        }
        if bounds != [info[6], info[8], info[5], info[7]] || path.len() < 2 {
            return Err("Đường chạy không khớp khung bao trong SEW.".into());
        }
        Ok(Self {
            path,
            controls,
            bounds,
            raw_axes: axes,
            breaks,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Vec<u8> {
        let mut bytes = b"BIL\0\x23\x13\0\xc8".to_vec();
        bytes.resize(16, 0);
        let recs = [0x600a_u16, 0x4c14, 0xff00];
        let k = 0u16.wrapping_sub(recs.into_iter().fold(0, u16::wrapping_add));
        for (id, words) in [
            (2u16, vec![500u16, 1000, 500, 1000]),
            (3, vec![k, 0, 0, 111, 65535, 10, 0, 0, 65516]),
            (4, recs.to_vec()),
            (5, vec![0; 32]),
            (13, vec![0; 6]),
            (1, vec![]),
        ] {
            bytes.extend([0xcd, 12, 0, 0]);
            bytes.extend(((words.len() * 2) as u16).to_be_bytes());
            bytes.extend(id.to_be_bytes());
            bytes.extend([0; 4]);
            for word in words {
                bytes.extend(word.to_be_bytes());
            }
        }
        bytes
    }
    #[test]
    fn grouped_xy_and_signed_axis() {
        let t = Trace::parse(&fixture()).unwrap();
        assert_eq!(
            t.path,
            [(Point::default(), false), (Point::new(0.5, 1.), true)]
        );
        assert_eq!(t.raw_axes, 2);
        assert_eq!(t.controls.len(), 1);
        assert_eq!(t.bounds, [0, -20, 10, 0]);
    }
    #[test]
    fn reject_truncated_corrupt_and_wrong_bounds() {
        let bytes = fixture();
        for n in 0..bytes.len() {
            assert!(Trace::parse(&bytes[..n]).is_err());
        }
        let mut copy = bytes.clone();
        copy[79] ^= 1;
        assert!(Trace::parse(&copy).is_err());
        let mut copy = bytes;
        copy[59] ^= 1;
        assert!(Trace::parse(&copy).is_err());
    }
}
