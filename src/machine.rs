//! Local machine parameter table and media export naming.
//! No vendor code is loaded. SEW media files are written as plain files
//! in a folder the person chooses; nothing here talks to a machine.
use crate::model::{Document, Point};
use std::{fs, path::Path};

pub const DEFAULT_FOLDER: &str = r"D:\ps300b\Machine";
#[derive(Clone, Debug)]
pub struct Profile {
    pub model: String,
    pub label: String,
    pub area: [f64; 2],
    pub center: Point,
    pub limits: [f64; 2],
    pub count: usize,
    pub template: Option<String>,
}
fn rounded(x: f64) -> f64 {
    (x * 1000.).round() / 1000.
}
impl Profile {
    pub fn parse(name: &str, data: &[u8]) -> Option<Self> {
        if !matches!(data.len(), 108 | 116 | 132 | 136 | 224) || data[10..12] != [200, 0] {
            return None;
        }
        let raw = data[..10].split(|b| *b == 0).next()?;
        if raw.is_empty() || !raw.iter().all(|v| v.is_ascii_graphic() || *v == b' ') {
            return None;
        }
        let model = std::str::from_utf8(raw).ok()?.trim().to_owned();
        if model.is_empty() {
            return None;
        }
        let i32at = |i: usize| i32::from_le_bytes(data[i..i + 4].try_into().unwrap());
        let float = |i| f32::from_bits(i32at(i) as u32) as f64;
        let (sx, sy) = (float(28), float(32));
        let (min, max) = (rounded(float(40).max(float(44))), rounded(float(36)));
        let count = i32at(20);
        if !(1..=1_000_000).contains(&count)
            || ![sx, sy].iter().all(|n| (0.001..=1.).contains(n))
            || !(0.05..=20.).contains(&min)
            || !(min..=20.).contains(&max)
        {
            return None;
        }
        let offset = |i, ref_i| f64::from(i32at(i)) - f64::from(i32at(ref_i));
        let (x0, x1) = (offset(56, 48) * sx, offset(64, 48) * sx);
        let (y0, y1) = (-offset(60, 52) * sy, -offset(68, 52) * sy);
        let area = [rounded((x1 - x0).abs()), rounded((y1 - y0).abs())];
        let center = Point::new(rounded((x1 + x0) * 0.5), rounded((y1 + y0) * 0.5));
        if !area.iter().all(|v| (1.0..=10000.).contains(v))
            || center.x.abs() > area[0] * 0.5 + 0.001
            || center.y.abs() > area[1] * 0.5 + 0.001
        {
            return None;
        }
        let template = std::str::from_utf8(data[74..].split(|b| *b == 0).next()?)
            .ok()
            .filter(|s| {
                s.is_ascii() && s.bytes().all(|b| b.is_ascii_graphic()) && s.ends_with(".SEW")
            })
            .map(|s| s.to_owned());
        Some(Self {
            model,
            label: name.to_string(),
            area,
            center,
            limits: [min, max],
            count: count as usize,
            template,
        })
    }
    pub fn apply(&self, d: &mut Document) {
        d.machine = self.model.clone();
        d.area = self.area;
        d.frame_center = self.center;
        d.limits = self.limits;
        d.max_stitches = self.count;
    }
}
#[derive(Default)]
pub struct Catalog {
    pub items: Vec<Profile>,
    pub skipped: usize,
}
impl Catalog {
    pub fn load(dir: &Path) -> Result<Self, String> {
        let mut list = Catalog::default();
        let files =
            fs::read_dir(dir).map_err(|e| format!("Không đọc được thư mục thông số máy ({e})."))?;
        for item in files.flatten().take(4096) {
            let path = item.path();
            if !path
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("prm"))
            {
                continue;
            }
            let read = || {
                if !item.file_type().ok()?.is_file() || item.metadata().ok()?.len() > 224 {
                    return None;
                }
                Profile::parse(path.file_stem()?.to_str()?, &fs::read(&path).ok()?)
            };
            if let Some(profile) = read() {
                list.items.push(profile)
            } else {
                list.skipped += 1;
            }
        }
        list.items.sort_by(|a, b| a.label.cmp(&b.label));
        if list.items.is_empty() {
            return Err("Không có tệp PRM phù hợp trong thư mục này.".into());
        }
        Ok(list)
    }
    pub fn installed() -> Self {
        Self::load(Path::new(DEFAULT_FOLDER)).unwrap_or_default()
    }
    pub fn find(&self, model: &str) -> Option<&Profile> {
        self.items
            .iter()
            .find(|p| p.model.eq_ignore_ascii_case(model) || p.label.eq_ignore_ascii_case(model))
    }
}

/// Next free media filename from a PRM output template such as
/// `...\ISMS0***.SEW`, where `***` is replaced by a zero-padded pattern
/// number. Brother numbering starts at 200; existing files are never reused.
pub fn media_name(template: Option<&str>, dir: &Path) -> Result<std::path::PathBuf, String> {
    let base = template
        .map(|t| t.rsplit(['\\', '/']).next().unwrap_or(t).to_owned())
        .unwrap_or_else(|| "ISMS0***.SEW".to_owned());
    let (prefix, suffix, width) = if let Some(at) = base.find('*') {
        let width = base[at..].chars().take_while(|c| *c == '*').count();
        (
            base[..at].to_owned(),
            base[at + width..].to_owned(),
            width,
        )
    } else {
        ("ISMS0".to_owned(), ".SEW".to_owned(), 3)
    };
    let valid_part = |s: &str| {
        s.bytes()
            .all(|b| b.is_ascii_graphic() && b != b'\\' && b != b'/')
    };
    if width == 0 || width > 6 || !valid_part(&prefix) || !valid_part(&suffix) {
        return Err("Mẫu tên phương tiện trong PRM không hợp lệ.".into());
    }
    let mut used: Vec<u32> = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if let Some(mid) = name
                .strip_prefix(&prefix)
                .and_then(|rest| rest.strip_suffix(&suffix))
            {
                if !mid.is_empty() && mid.bytes().all(|b| b.is_ascii_digit()) {
                    if let Ok(n) = mid.parse::<u32>() {
                        used.push(n);
                    }
                }
            }
        }
    }
    let sequence: Vec<u32> = if width == 3 {
        (200..=999).chain(0..200).collect()
    } else {
        (0..10u32.pow(width as u32)).collect()
    };
    for n in sequence {
        if !used.contains(&n) {
            return Ok(dir.join(format!("{prefix}{n:0width$}{suffix}")));
        }
    }
    Err("Thư mục phương tiện đã đầy số thứ tự theo mẫu tên.".into())
}

/// Export the document as industrial SEW into a media folder, named from
/// the machine profile template when available. Existing files are kept.
pub fn write_media(
    doc: &Document,
    template: Option<&str>,
    dir: &Path,
) -> Result<std::path::PathBuf, String> {
    let bytes = crate::bil::export(doc)?;
    fs::create_dir_all(dir)
        .map_err(|e| format!("Không tạo được thư mục phương tiện ({e})."))?;
    let path = media_name(template, dir)?;
    crate::formats::write_new(&path, &bytes)
        .map_err(|e| format!("Không ghi được {} ({e}).", path.display()))?;
    Ok(path)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn data() -> Vec<u8> {
        let mut b = vec![0; 132];
        b[..7].copy_from_slice(b"TEST123");
        b[10] = 200;
        b[20..24].copy_from_slice(&20000i32.to_le_bytes());
        for (i, v) in [0.05f32, 0.05, 12.7, 0.05, 0.05].into_iter().enumerate() {
            b[28 + i * 4..32 + i * 4].copy_from_slice(&v.to_le_bytes());
        }
        for (i, v) in [0i32, 0, -2400, -600, 2000, 600].into_iter().enumerate() {
            b[48 + i * 4..52 + i * 4].copy_from_slice(&v.to_le_bytes());
        }
        b
    }
    #[test]
    fn asymmetric_frame() {
        let p = Profile::parse("test", &data()).unwrap();
        let mut d = Document::default();
        p.apply(&mut d);
        assert_eq!(d.area, [220., 60.]);
        assert_eq!(d.frame_center, Point::new(-10., 0.));
        assert!(d.contains(Point::new(-120., 30.)));
        assert!(!d.contains(Point::new(100.01, 0.)));
        assert_eq!(d.max_stitches, 20000);
        d.validate().unwrap();
    }
    #[test]
    fn rejects_garbage() {
        let mut b = data();
        assert!(Profile::parse("x", &b[..50]).is_none());
        b[28..32].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(Profile::parse("x", &b).is_none());
    }
    #[test]
    fn media_names_are_sequential_and_never_overwrite() {
        let tmp = tempfile::tempdir().unwrap();
        let doc = crate::sample_document();
        let template = Some(r"D:\BROTHER\ISM\ISMDA00\ISMS0***.SEW");
        let first = write_media(&doc, template, tmp.path()).unwrap();
        assert_eq!(first.file_name().unwrap(), "ISMS0200.SEW");
        // A pre-existing unrelated file with the next number is skipped.
        fs::write(tmp.path().join("ISMS0201.SEW"), b"keep me").unwrap();
        let second = write_media(&doc, template, tmp.path()).unwrap();
        assert_eq!(second.file_name().unwrap(), "ISMS0202.SEW");
        assert_eq!(fs::read(tmp.path().join("ISMS0201.SEW")).unwrap(), b"keep me");
        // The written bytes are a parseable industrial SEW trace.
        let trace = crate::industrial::Trace::parse(&fs::read(&first).unwrap()).unwrap();
        assert!(trace.path.len() > 1);
        // Default template matches the same numbering when none is given.
        let third = write_media(&doc, None, tmp.path()).unwrap();
        assert_eq!(third.file_name().unwrap(), "ISMS0203.SEW");
    }
}
