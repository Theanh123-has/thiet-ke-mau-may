//! Display the embedded artwork of Wilcom OLE files as a reference only.
//! The preview never represents or reconstructs a sequence of needle points.
use crate::model::{Document, Point, ReferenceImage};
use std::io::{Cursor, Read};
const MAX: usize = 8 * 1024 * 1024;
const INFO: &str = "\u{5}WilcomDesignInformationDDD";
fn stream(c: &mut cfb::CompoundFile<Cursor<&[u8]>>, name: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let f = c.open_stream(name).ok()?;
    if f.len() > MAX as u64 {
        return None;
    }
    f.take((MAX + 1) as u64).read_to_end(&mut bytes).ok()?;
    (bytes.len() <= MAX).then_some(bytes)
}
fn le32(bytes: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?) as usize)
}
fn float(bytes: &[u8], at: usize) -> Option<f64> {
    Some(f64::from_le_bytes(bytes.get(at..at + 8)?.try_into().ok()?))
}
fn dimensions(bytes: &[u8]) -> Option<(f64, f64, usize, usize)> {
    if !bytes.starts_with(&[0xfe, 0xff]) {
        return None;
    }
    let offset = le32(bytes, 44)?;
    let length = le32(bytes, offset)?;
    let s = bytes.get(offset..offset + length)?;
    let n = le32(s, 4)?;
    if n > 1024 || 8 + 8 * n > s.len() {
        return None;
    }
    let (mut w, mut h, mut unit, mut count, mut colors) = (0., 0., 1. / 180., 0, 0);
    for i in 0..n {
        let id = le32(s, 8 + i * 8)?;
        let k = le32(s, 12 + i * 8)?;
        if k < 8 + 8 * n {
            return None;
        }
        match (id, le32(s, k)?) {
            (3, 3) => colors = le32(s, k + 4)?,
            (6, 3) => count = le32(s, k + 4)?,
            (16, 5) => h = float(s, k + 4)?,
            (17, 5) => w = float(s, k + 4)?,
            (16, 3) => h = le32(s, k + 4)? as f64,
            (17, 3) => w = le32(s, k + 4)? as f64,
            (20, 65) if le32(s, k + 4)? >= 8 => unit = float(s, k + 8)?,
            _ => {}
        }
    }
    let (w, h) = (w * unit, h * unit);
    if !(0.01..=10000.).contains(&w)
        || !(0.01..=10000.).contains(&h)
        || count > 10_000_000
        || colors > 65535
    {
        return None;
    }
    Some((w, h, count, colors))
}
fn preview(bytes: Vec<u8>) -> Option<Vec<u8>> {
    if image::guess_format(&bytes).is_ok() {
        return Some(bytes);
    }
    let len = le32(&bytes, 0)?;
    if !(1..=MAX).contains(&len) {
        return None;
    }
    let mut data = vec![];
    flate2::read::ZlibDecoder::new(&bytes[4..])
        .take(len as u64 + 1)
        .read_to_end(&mut data)
        .ok()?;
    (data.len() == len && image::guess_format(&data).is_ok()).then_some(data)
}
pub fn load(bytes: &[u8]) -> Result<Document, String> {
    if !bytes.starts_with(&[0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1]) {
        return crate::brother::load(bytes);
    }
    if bytes.len() > 20 * 1024 * 1024 {
        return Err("Tệp EMB vượt giới hạn xem trước 20 MB.".into());
    }
    let mut c=cfb::CompoundFile::open(Cursor::new(bytes)).map_err(|_|"Dạng EMB này chưa hỗ trợ. Hãy dùng DXF hoặc DST để mở đường may. Không thể ghi tệp EMB gốc của Brother.")?;
    let info = stream(&mut c, INFO).and_then(|b| dimensions(&b));
    if info.is_none()
        && !c.is_stream("DesignDocument")
        && !(c.is_stream("Contents") && c.is_stream("DESIGN_ICON"))
    {
        return Err("Không nhận diện được mẫu Wilcom EMB có ảnh đi kèm.".into());
    }
    let bytes = ["TRUEVIEW_ICON", "DESIGN_ICON"]
        .iter()
        .find_map(|k| stream(&mut c, k).and_then(preview))
        .ok_or(
            "Không tìm thấy ảnh xem trước đọc được trong tệp EMB. Hãy dùng DST để mở mũi kim.",
        )?;
    let size = crate::decode_image(&bytes)?.size;
    let mut doc = Document::new("Ảnh tham chiếu EMB");
    let width = info.map_or(120., |i| i.0);
    doc.comment=match info {
        Some((w,h,n,c))=>format!("Wilcom EMB · {w:.2} × {h:.2} mm · {n} mũi · {c} màu theo thông tin tệp. Chỉ có ảnh tham chiếu, chưa có tọa độ kim. Ảnh có thể có lề."),
        None=>"Wilcom EMB · Chỉ có ảnh tham chiếu, chưa có tọa độ kim. Chưa biết kích thước thật, ảnh đang đặt rộng 120 mm.".to_string(),
    };
    doc.reference_image = Some(ReferenceImage {
        bytes,
        origin: Point::new(-width * 0.5, width * 0.5 * size[1] as f64 / size[0] as f64),
        width,
        opacity: 0.92,
        visible: true,
    });
    doc.validate()?;
    Ok(doc)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_guessing_from_random_bytes() {
        assert!(load(b"EMB\0").is_err());
        assert!(preview(vec![255; 24]).is_none());
        assert!(dimensions(&[255; 120]).is_none());
    }
    #[test]
    fn compressed_preview_is_size_checked() {
        use std::io::Write;
        let bytes = b"\x89PNG\r\n\x1a\n";
        let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        enc.write_all(bytes).unwrap();
        let mut b = 8u32.to_le_bytes().to_vec();
        b.extend(enc.finish().unwrap());
        assert_eq!(preview(b.clone()).unwrap(), bytes);
        b[0] = 7;
        assert!(preview(b).is_none());
    }
}
