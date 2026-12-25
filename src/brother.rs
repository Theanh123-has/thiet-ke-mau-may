//! PS-300B (header tag 230) data exchange. No vendor DLL, executable, path or bitmap is required.
//! Strictly bound the object directory and the point count of every record. A
//! coordinate pair may itself contain a magic sequence, so never scan for tags.
use crate::model::{Document, Entity, Point, StitchCode};
const DIRECTORY: usize = 0x91c;
const BAD: &str = "Bố cục tệp Brother EMB không hợp lệ hoặc chưa được hỗ trợ.";
const MAX: usize = 500_000;
fn u16at(b: &[u8], i: usize) -> Result<u16, String> {
    Ok(u16::from_le_bytes(
        b.get(i..i + 2).ok_or(BAD)?.try_into().unwrap(),
    ))
}
fn size(b: &[u8], i: usize) -> Result<usize, String> {
    Ok(u32::from_le_bytes(b.get(i..i + 4).ok_or(BAD)?.try_into().unwrap()) as usize)
}
fn point(b: &[u8], i: usize) -> Result<Point, String> {
    Ok(Point::new(
        u16at(b, i)? as i16 as f64 / 400.,
        u16at(b, i + 2)? as i16 as f64 / 400.,
    ))
}
fn require(ok: bool) -> Result<(), String> {
    if !ok {
        return Err(BAD.into());
    }
    Ok(())
}
fn new_run(d: &mut Document, feed: bool) -> Result<&mut Entity, String> {
    require(d.entities.len() < 50_000)?;
    let id = d.next_id;
    d.next_id += 1;
    d.entities.push(Entity {
        id,
        kind: if feed { "Feed" } else { "Stitch" }.into(),
        name: format!(
            "{} {id}",
            if feed {
                "Chạy không"
            } else {
                "Đường kim"
            }
        ),
        color: if feed {
            [122, 128, 148]
        } else {
            [22, 117, 144]
        },
        ..Default::default()
    });
    Ok(d.entities.last_mut().unwrap())
}
#[derive(Default)]
struct Stats {
    controls: usize,
    points: usize,
    segments: usize,
    markers: usize,
    outlines: usize,
}
fn read_object(bytes: &[u8], d: &mut Document, stats: &mut Stats) -> Result<(), String> {
    let mut pos = 0;
    let mut last = None;
    let mut start = true;
    let mut pending = Vec::<StitchCode>::new();
    while pos < bytes.len() {
        let data = &bytes[pos..];
        require(data.len() >= 18 && data[..3] == [14, 2, 0])?;
        let ty = data[3];
        let n = u16at(data, 12)? as usize;
        stats.segments += 1;
        require(stats.segments <= MAX)?;
        match ty {
            0x10 | 0x20 => {
                let feed = ty == 0x10;
                require(
                    n >= 2
                        && u16at(data, 14)? == 0
                        && data[4] == 8
                        && data[11] == 8
                        && u16at(data, 16)? == if feed { 0x6666 } else { 0xffff },
                )?;
                let count = n - 1;
                let len = 18 + count * 4;
                require(len <= data.len() && stats.points + count <= MAX)?;
                let first = point(data, 18)?;
                let end = point(data, len - 4)?;
                // A single 0x10 coordinate marks an endpoint, not a new needle.
                if feed && count == 1 && last == Some(first) {
                    stats.markers += 1;
                    start = true;
                    pos += len;
                    continue;
                }
                let merge = !start
                    && last == Some(first)
                    && d.entities
                        .last()
                        .is_some_and(|e| (e.kind == "Feed") == feed);
                let e = if merge {
                    d.entities.last_mut().unwrap()
                } else {
                    new_run(d, feed)?
                };
                let pts = if feed { &mut e.points } else { &mut e.stitches };
                let initial = pts.len().saturating_sub(1);
                for i in usize::from(merge)..count {
                    pts.push(point(data, 18 + i * 4)?);
                }
                if !feed {
                    for mut c in pending.drain(..) {
                        c.index = initial;
                        e.codes.push(c);
                    }
                    if data[5..11].iter().any(|x| *x != 0) {
                        e.codes.push(StitchCode {
                            index: initial,
                            kind: format!("EMB 20 {}", hex(&data[5..11])),
                            value: 0,
                        });
                        stats.controls += 1;
                    }
                }
                stats.points += count;
                last = Some(end);
                start = false;
                pos += len;
            }
            0x01 | 0x03 | 0x0f => {
                require(n == 1 && last == Some(point(data, 14)?))?;
                let mut code = StitchCode {
                    index: 0,
                    kind: format!("EMB {ty:02X} {}", hex(&data[4..12])),
                    value: 0,
                };
                if let Some(e) = d
                    .entities
                    .last_mut()
                    .filter(|e| !e.stitches.is_empty() && !start)
                {
                    code.index = e.stitches.len() - 1;
                    e.codes.push(code);
                } else {
                    pending.push(code);
                }
                stats.controls += 1;
                pos += 18;
            }
            _ => {
                return Err(format!(
                    "Chưa đọc được bản ghi Brother EMB loại {ty:02X}. Mẫu đang mở được giữ nguyên."
                ))
            }
        }
    }
    require(pending.is_empty())
}
fn hex(b: &[u8]) -> String {
    b.iter()
        .map(|n| format!("{n:02X}"))
        .collect::<Vec<_>>()
        .join("")
}
pub fn load(data: &[u8]) -> Result<Document, String> {
    if data.len() < DIRECTORY + 64
        || data.len() > 20 * 1024 * 1024
        || data[..32] != [0; 32]
        || u16at(data, 32)? != 230
        || u16at(data, 82)? != 230
    {
        return Err("Không nhận diện được EMB. Hiện chỉ đọc một phần Brother EMB (mã 230) và ảnh xem trước Wilcom.".into());
    }
    let dir = size(data, 34)?;
    let len = size(data, 38)?;
    let start = size(data, 50)?;
    let size_data = size(data, 54)?;
    require(
        dir == DIRECTORY
            && dir + len == start
            && size(data, 42)? == start
            && size(data, 46)? == 0
            && size(data, 62)? == 0
            && start + size_data == data.len(),
    )?;
    let count = u16at(data, 258)? as usize;
    require(count > 0 && count <= 50_000 && size_data > 0)?;
    let mut d = Document::new("Brother EMB");
    let model = data[220..230].split(|v| *v == 0).next().unwrap_or_default();
    if model
        .iter()
        .all(|c| c.is_ascii_alphanumeric() || b"-_() ".contains(c))
        && !model.is_empty()
    {
        d.machine = String::from_utf8_lossy(model).trim().into();
    }
    let mut cursor = dir;
    let mut consumed = 0;
    let mut stats = Stats::default();
    for _ in 0..count {
        require(cursor + 14 <= start)?;
        let typ = u16at(data, cursor)?;
        let n = size(data, cursor + 2)?;
        let offset = size(data, cursor + 6)?;
        let bytes = size(data, cursor + 10)?;
        require(
            matches!(typ, 1 | 4)
                && n >= 64
                && cursor + n <= start
                && offset == consumed
                && offset + bytes <= size_data,
        )?;
        if typ == 1 {
            stats.outlines += 1;
        }
        if bytes > 0 {
            read_object(
                &data[start + offset..start + offset + bytes],
                &mut d,
                &mut stats,
            )?;
        }
        consumed += bytes;
        cursor += n;
    }
    require(cursor == start && consumed == size_data)?;
    let (lo, hi) = d
        .bounds()
        .ok_or("EMB không có đường kim hoặc đường chạy không đọc được.")?;
    require(lo == point(data, 264)? && hi == point(data, 268)?)?;
    d.comment=format!("Brother EMB (mã 230) · {} điểm kim · {} mã tham chiếu · {} dấu cuối · {} đối tượng có đường bao gốc. Chỉ lấy hình học theo các đoạn may và chạy không. Chưa khôi phục đường bao tham số hoặc chức năng điều khiển. Lưu bản sửa thành .psdesign.",d.stitch_count(),stats.controls,stats.markers,stats.outlines);
    d.validate()?;
    Ok(d)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_invalid_directories() {
        for b in [vec![0u8; 6000], vec![255; 512], vec![0; 32]] {
            assert!(load(&b).is_err());
        }
    }
    #[test]
    fn no_marker_scan() {
        let mut b = vec![14, 2, 0, 32, 8, 0, 0, 0, 0, 0, 0, 8, 3, 0, 0, 0, 255, 255];
        b.extend([14, 2, 0, 32, 12, 33, 45, 3]);
        let mut d = Document::default();
        read_object(&b, &mut d, &mut Stats::default()).unwrap();
        assert_eq!(d.stitch_count(), 2);
        b[12] = 55;
        assert!(read_object(&b, &mut d, &mut Stats::default()).is_err());
    }
}
