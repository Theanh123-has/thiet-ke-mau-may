//! Read-only inspection of Brother master ROM images.
//!
//! `.bin` files are EPROM-sized images whose pattern table is only
//! summarised here; the stitch payload encoding inside the table is not
//! decoded and no EPROM image is written. `.ROM` descriptors (86 bytes in
//! the observed layout) can be parsed and generated.
use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub struct RomInfo {
    pub name: String,
    pub size: usize,
    pub descriptor: bool,
    pub part: Option<String>,
    pub table_values: Vec<u32>,
    pub table_groups: usize,
    pub first_data_offset: Option<u32>,
}

impl RomInfo {
    pub fn report(&self) -> String {
        let mut out = format!(
            "{}\nKích thước: {} byte{}\n",
            self.name,
            self.size,
            if self.descriptor {
                " (descriptor .ROM)"
            } else {
                " (ảnh .bin)"
            }
        );
        if let Some(part) = &self.part {
            out.push_str(&format!("Mã/mẫu: {part}\n"));
        }
        if !self.descriptor {
            out.push_str(&format!(
                "Bảng mẫu: {} giá trị trong {} nhóm\n",
                self.table_values.len(),
                self.table_groups
            ));
            if let Some(off) = self.first_data_offset {
                out.push_str(&format!("Offset dữ liệu nhỏ nhất trong bảng: 0x{off:08X}\n"));
            }
            out.push_str(
                "Chỉ đọc thông tin bề mặt: nội dung từng mẫu trong bảng chưa được giải mã, \
                 và ứng dụng không ghi ảnh EPROM.",
            );
        }
        out
    }
}

fn part_string(data: &[u8]) -> Option<String> {
    let raw = data.get(4..28)?;
    let end = raw
        .iter()
        .position(|b| !(b.is_ascii_graphic() || *b == b' '))
        .unwrap_or(raw.len());
    let text = std::str::from_utf8(&raw[..end]).ok()?.trim();
    if text.len() >= 8 {
        Some(text.to_owned())
    } else {
        None
    }
}

/// Summarise the big-endian u32 table that follows the 28-byte header in
/// the observed Master .bin images, skipping 0xFFFFFFFF separator runs.
pub fn parse_bin(name: &str, data: &[u8]) -> Result<RomInfo, String> {
    if data.len() < 16_384
        || data.len() > 4 * 1024 * 1024
        || !data.len().is_power_of_two()
    {
        return Err("Tệp .bin không có kích thước ảnh ROM hợp lệ (lũy thừa của hai).".into());
    }
    let mut values = Vec::new();
    let mut groups = 0usize;
    let mut in_separator = true;
    for chunk in data[28..0x800].chunks_exact(4) {
        let v = u32::from_be_bytes(chunk.try_into().unwrap());
        if v == u32::MAX {
            in_separator = true;
            continue;
        }
        if in_separator {
            groups += 1;
            in_separator = false;
        }
        values.push(v);
        if values.len() >= 4096 {
            break;
        }
    }
    if values.is_empty() {
        return Err("Không thấy bảng mẫu ở đầu ảnh ROM.".into());
    }
    let first_data_offset = values
        .iter()
        .copied()
        .filter(|v| *v > 0 && (*v as usize) < data.len())
        .min();
    Ok(RomInfo {
        name: name.to_owned(),
        size: data.len(),
        descriptor: false,
        part: part_string(data),
        table_values: values,
        table_groups: groups,
        first_data_offset,
    })
}

/// Observed descriptor layout: 00 00, model name, flag word at 0x0E.
pub fn parse_descriptor(name: &str, data: &[u8]) -> Result<RomInfo, String> {
    if data.len() < 16 || data.len() > 4096 || data[0] != 0 || data[1] != 0 {
        return Err("Tệp .ROM không khớp bố cục descriptor 86 byte đã quan sát.".into());
    }
    let raw = &data[2..0x0E];
    let end = raw
        .iter()
        .position(|b| *b == 0 || !(b.is_ascii_graphic() || *b == b' '))
        .unwrap_or(raw.len());
    let model = std::str::from_utf8(&raw[..end])
        .map_err(|_| "Tên model trong .ROM không phải ASCII.".to_string())?
        .trim()
        .to_owned();
    if model.is_empty() {
        return Err("Descriptor .ROM không có tên model.".into());
    }
    let flag = u16::from_be_bytes([data[0x0E], data[0x0F]]);
    Ok(RomInfo {
        name: name.to_owned(),
        size: data.len(),
        descriptor: true,
        part: Some(model),
        table_values: vec![flag as u32],
        table_groups: 0,
        first_data_offset: None,
    })
}

/// Generate an 86-byte descriptor matching the observed layout.
/// Kept for the descriptor side of a future ROM export; the .bin pattern
/// table payload is not yet decoded well enough to write EPROM images.
#[allow(dead_code)]
pub fn write_descriptor(model: &str, flag: u16) -> Result<Vec<u8>, String> {
    if model.is_empty() || !model.bytes().all(|b| b.is_ascii_graphic() || b == b' ') {
        return Err("Tên model phải là ASCII không dấu.".into());
    }
    let mut out = vec![0u8; 86];
    let take = model.len().min(0x0E - 2);
    out[2..2 + take].copy_from_slice(&model.as_bytes()[..take]);
    out[0x0E..0x10].copy_from_slice(&flag.to_be_bytes());
    Ok(out)
}

pub fn load(path: &Path) -> Result<RomInfo, String> {
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let ext = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    let data = crate::formats::read_bytes(path)?;
    match ext.as_str() {
        "bin" => {
            let info = parse_bin(&name, &data)?;
            Ok(info)
        }
        "rom" => parse_descriptor(&name, &data),
        _ => Err("Chỉ đọc được tệp .bin hoặc .ROM.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic_bin() -> Vec<u8> {
        let mut b = vec![0xFFu8; 64 * 1024];
        b[4..28].copy_from_slice(b"118800-99999 MN.G8.00   ");
        let mut at = 28;
        for v in [0x0000_4fe0_u32, 0x0000_5000, 0x0000_501e] {
            b[at..at + 4].copy_from_slice(&v.to_be_bytes());
            at += 4;
        }
        b[at..at + 4].copy_from_slice(&u32::MAX.to_be_bytes());
        at += 8;
        b[at..at + 4].copy_from_slice(&0x0000_6000u32.to_be_bytes());
        b
    }

    #[test]
    fn bin_summary_reads_part_and_table() {
        let info = parse_bin("Master_X.bin", &synthetic_bin()).unwrap();
        assert_eq!(info.size, 65536);
        assert_eq!(info.part.as_deref(), Some("118800-99999 MN.G8.00"));
        assert_eq!(info.table_values, vec![0x0000_4fe0, 0x0000_5000, 0x0000_501e, 0x0000_6000]);
        assert_eq!(info.table_groups, 2);
        assert_eq!(info.first_data_offset, Some(0x0000_4fe0));
        assert!(info.report().contains("chưa được giải mã"));
    }

    #[test]
    fn bin_rejects_bad_sizes() {
        assert!(parse_bin("x.bin", &vec![0u8; 1000]).is_err());
        assert!(parse_bin("x.bin", &vec![0u8; 65_537]).is_err());
    }

    #[test]
    fn descriptor_roundtrip() {
        let bytes = write_descriptor("KE430HS-05", 0x0012).unwrap();
        assert_eq!(bytes.len(), 86);
        let info = parse_descriptor("KE430HS.ROM", &bytes).unwrap();
        assert!(info.descriptor);
        assert_eq!(info.part.as_deref(), Some("KE430HS-05"));
        assert_eq!(info.table_values, vec![0x12]);
        assert!(parse_descriptor("x.ROM", &[0u8; 86]).is_err());
    }
}
