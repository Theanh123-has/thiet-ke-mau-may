//! Print layout: A4 page fitting plus an offscreen PNG renderer.
//! This writes image files only; it never talks to a printer or a machine.
use crate::model::{Document, Point};
use image::{ImageFormat, Rgb, RgbImage};
use std::io::Cursor;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageSetup {
    pub landscape: bool,
    pub actual_size: bool,
    pub show_frame: bool,
    pub show_outlines: bool,
    pub show_stitches: bool,
}

impl Default for PageSetup {
    fn default() -> Self {
        Self {
            landscape: false,
            actual_size: false,
            show_frame: true,
            show_outlines: true,
            show_stitches: true,
        }
    }
}

/// A4 dimensions in millimetres, swapped for landscape.
pub fn page_mm(setup: &PageSetup) -> (f64, f64) {
    if setup.landscape {
        (297.0, 210.0)
    } else {
        (210.0, 297.0)
    }
}

#[derive(Clone, Debug)]
pub struct Layout {
    pub width: u32,
    pub height: u32,
    /// Pixels per millimetre.
    pub scale: f64,
    pub lo: Point,
    pub hi: Point,
    origin_x: f64,
    origin_y: f64,
}

impl Layout {
    pub fn to_px(&self, p: Point) -> (f64, f64) {
        (
            self.origin_x + (p.x - self.lo.x) * self.scale,
            self.origin_y + (self.hi.y - p.y) * self.scale,
        )
    }
}

pub fn layout(doc: &Document, setup: &PageSetup, dpi: u32) -> Layout {
    let (pw, ph) = page_mm(setup);
    let width = (((pw * dpi as f64) / 25.4).round() as u32).max(1);
    let height = (((ph * dpi as f64) / 25.4).round() as u32).max(1);
    let margin = 10.0 * dpi as f64 / 25.4;
    let (mut lo, mut hi) = doc.frame_bounds();
    if let Some((blo, bhi)) = doc.bounds() {
        lo = Point::new(lo.x.min(blo.x), lo.y.min(blo.y));
        hi = Point::new(hi.x.max(bhi.x), hi.y.max(bhi.y));
    }
    let ew = (hi.x - lo.x).abs().max(0.001);
    let eh = (hi.y - lo.y).abs().max(0.001);
    let avail_w = (width as f64 - 2.0 * margin).max(1.0);
    let avail_h = (height as f64 - 2.0 * margin).max(1.0);
    let scale = if setup.actual_size {
        dpi as f64 / 25.4
    } else {
        (avail_w / ew).min(avail_h / eh).max(0.0001)
    };
    Layout {
        width,
        height,
        scale,
        lo,
        hi,
        origin_x: margin + (avail_w - ew * scale) / 2.0,
        origin_y: margin + (avail_h - eh * scale) / 2.0,
    }
}

fn plot(img: &mut RgbImage, x: i32, y: i32, color: Rgb<u8>, radius: i32) {
    for dy in -radius..=radius {
        for dx in -radius..=radius {
            let (px, py) = (x + dx, y + dy);
            if px >= 0 && py >= 0 && (px as u32) < img.width() && (py as u32) < img.height() {
                img.put_pixel(px as u32, py as u32, color);
            }
        }
    }
}

fn draw_line(img: &mut RgbImage, a: (f64, f64), b: (f64, f64), color: Rgb<u8>, radius: i32) {
    let steps = ((b.0 - a.0).abs().max((b.1 - a.1).abs())).ceil() as i32;
    if steps == 0 {
        plot(img, a.0.round() as i32, a.1.round() as i32, color, radius);
        return;
    }
    for i in 0..=steps {
        let t = i as f64 / steps as f64;
        plot(
            img,
            (a.0 + (b.0 - a.0) * t).round() as i32,
            (a.1 + (b.1 - a.1) * t).round() as i32,
            color,
            radius,
        );
    }
}

fn draw_rect(img: &mut RgbImage, a: (f64, f64), b: (f64, f64), color: Rgb<u8>) {
    draw_line(img, a, (b.0, a.1), color, 1);
    draw_line(img, (b.0, a.1), b, color, 1);
    draw_line(img, b, (a.0, b.1), color, 1);
    draw_line(img, (a.0, b.1), a, color, 1);
}

fn glyph(ch: char) -> [&'static str; 7] {
    match ch {
        'A' => ["01110", "10001", "10001", "11111", "10001", "10001", "10001"],
        'B' => ["11110", "10001", "10001", "11110", "10001", "10001", "11110"],
        'C' => ["01110", "10001", "10000", "10000", "10000", "10001", "01110"],
        'D' => ["11100", "10010", "10001", "10001", "10001", "10010", "11100"],
        'E' => ["11111", "10000", "10000", "11110", "10000", "10000", "11111"],
        'F' => ["11111", "10000", "10000", "11110", "10000", "10000", "10000"],
        'G' => ["01110", "10001", "10000", "10111", "10001", "10001", "01111"],
        'H' => ["10001", "10001", "10001", "11111", "10001", "10001", "10001"],
        'I' => ["01110", "00100", "00100", "00100", "00100", "00100", "01110"],
        'J' => ["00111", "00010", "00010", "00010", "00010", "10010", "01100"],
        'K' => ["10001", "10010", "10100", "11000", "10100", "10010", "10001"],
        'L' => ["10000", "10000", "10000", "10000", "10000", "10000", "11111"],
        'M' => ["10001", "11011", "10101", "10101", "10001", "10001", "10001"],
        'N' => ["10001", "11001", "10101", "10011", "10001", "10001", "10001"],
        'O' => ["01110", "10001", "10001", "10001", "10001", "10001", "01110"],
        'P' => ["11110", "10001", "10001", "11110", "10000", "10000", "10000"],
        'Q' => ["01110", "10001", "10001", "10001", "10101", "10010", "01101"],
        'R' => ["11110", "10001", "10001", "11110", "10100", "10010", "10001"],
        'S' => ["01111", "10000", "10000", "01110", "00001", "00001", "11110"],
        'T' => ["11111", "00100", "00100", "00100", "00100", "00100", "00100"],
        'U' => ["10001", "10001", "10001", "10001", "10001", "10001", "01110"],
        'V' => ["10001", "10001", "10001", "10001", "10001", "01010", "00100"],
        'W' => ["10001", "10001", "10001", "10101", "10101", "11011", "10001"],
        'X' => ["10001", "01010", "00100", "00100", "00100", "01010", "10001"],
        'Y' => ["10001", "10001", "01010", "00100", "00100", "00100", "00100"],
        'Z' => ["11111", "00001", "00010", "00100", "01000", "10000", "11111"],
        '0' => ["01110", "10001", "10011", "10101", "11001", "10001", "01110"],
        '1' => ["00100", "01100", "00100", "00100", "00100", "00100", "01110"],
        '2' => ["01110", "10001", "00001", "00110", "01000", "10000", "11111"],
        '3' => ["11111", "00010", "00100", "00010", "00001", "10001", "01110"],
        '4' => ["00010", "00110", "01010", "10010", "11111", "00010", "00010"],
        '5' => ["11111", "10000", "11110", "00001", "00001", "10001", "01110"],
        '6' => ["00110", "01000", "10000", "11110", "10001", "10001", "01110"],
        '7' => ["11111", "00001", "00010", "00100", "01000", "01000", "01000"],
        '8' => ["01110", "10001", "10001", "01110", "10001", "10001", "01110"],
        '9' => ["01110", "10001", "10001", "01111", "00001", "00010", "01100"],
        '-' => ["00000", "00000", "00000", "11111", "00000", "00000", "00000"],
        '.' => ["00000", "00000", "00000", "00000", "00000", "00000", "00100"],
        '/' => ["00001", "00010", "00010", "00100", "01000", "01000", "10000"],
        ':' => ["00000", "00100", "00000", "00000", "00000", "00100", "00000"],
        '_' => ["00000", "00000", "00000", "00000", "00000", "00000", "11111"],
        _ => ["01110", "10001", "00001", "00110", "00100", "00000", "00100"],
    }
}

fn sanitize(text: &str) -> String {
    text.chars()
        .map(|c| {
            let u = c.to_ascii_uppercase();
            if u.is_ascii_alphanumeric() || " -_./:".contains(u) {
                u
            } else {
                '?'
            }
        })
        .collect()
}

fn draw_text(img: &mut RgbImage, mut x: i32, y: i32, text: &str, s: i32, color: Rgb<u8>) {
    for ch in text.chars() {
        for (row, pattern) in glyph(ch).iter().enumerate() {
            for (col, bit) in pattern.chars().enumerate() {
                if bit == '1' {
                    for dy in 0..s {
                        for dx in 0..s {
                            plot(
                                img,
                                x + col as i32 * s + dx,
                                y + row as i32 * s + dy,
                                color,
                                0,
                            );
                        }
                    }
                }
            }
        }
        x += 6 * s;
    }
}

pub fn render_png(doc: &Document, setup: &PageSetup, dpi: u32) -> Result<Vec<u8>, String> {
    if !(1..=600).contains(&dpi) {
        return Err("Độ phân giải in phải từ 1 đến 600 dpi.".into());
    }
    let lay = layout(doc, setup, dpi);
    let mut img = RgbImage::from_pixel(lay.width, lay.height, Rgb([255, 255, 255]));
    let ink = Rgb([35, 48, 65]);
    let teal = Rgb([4, 112, 107]);
    let orange = Rgb([217, 119, 6]);
    let margin = (10.0 * dpi as f64 / 25.4).round();
    draw_rect(
        &mut img,
        (margin, margin),
        (lay.width as f64 - 1.0 - margin, lay.height as f64 - 1.0 - margin),
        Rgb([120, 130, 145]),
    );

    // Header inside the top margin, truncated to the printable width.
    let s: i32 = if dpi >= 200 { 3 } else if dpi >= 120 { 2 } else { 1 };
    let mut header = sanitize(&format!("{}  {}", doc.name, doc.machine));
    let max_chars = (((lay.width as f64 - 2.0 * margin) / (6.0 * s as f64)) as usize).max(1);
    header.truncate(max_chars);
    if !header.trim().is_empty() {
        draw_text(&mut img, margin as i32, 8, &header, s, ink);
    }

    if setup.show_frame {
        let (flo, fhi) = doc.frame_bounds();
        draw_rect(&mut img, lay.to_px(flo), lay.to_px(fhi), teal);
    }
    for e in doc.entities.iter().filter(|e| e.visible) {
        if setup.show_outlines && e.points.len() > 1 {
            let pts: Vec<(f64, f64)> = e.points.iter().map(|p| lay.to_px(*p)).collect();
            for w in pts.windows(2) {
                draw_line(&mut img, w[0], w[1], Rgb([140, 155, 175]), 0);
            }
            if e.closed && pts.len() > 2 {
                draw_line(&mut img, *pts.last().unwrap(), pts[0], Rgb([140, 155, 175]), 0);
            }
        }
        if setup.show_stitches {
            let feed = e.kind == "Feed";
            let pts: Vec<Point> = if feed {
                e.points.clone()
            } else {
                e.stitches.clone()
            };
            let color = if feed { orange } else { teal };
            for (i, w) in pts.windows(2).enumerate() {
                if feed && i % 2 == 1 {
                    continue;
                }
                draw_line(&mut img, lay.to_px(w[0]), lay.to_px(w[1]), color, 1);
            }
            if e.closed && pts.len() > 2 {
                draw_line(
                    &mut img,
                    lay.to_px(*pts.last().unwrap()),
                    lay.to_px(pts[0]),
                    color,
                    1,
                );
            }
        }
    }

    let mut out = Vec::new();
    img.write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
        .map_err(|e| format!("Không mã hóa được PNG ({e})."))?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_dimensions_swap() {
        assert_eq!(page_mm(&PageSetup::default()), (210.0, 297.0));
        let land = PageSetup {
            landscape: true,
            ..PageSetup::default()
        };
        assert_eq!(page_mm(&land), (297.0, 210.0));
    }

    #[test]
    fn png_is_a4_at_72dpi_and_actual_scale_is_exact() {
        let doc = crate::sample_document();
        let setup = PageSetup::default();
        let lay = layout(&doc, &setup, 72);
        assert_eq!((lay.width, lay.height), (595, 842));
        let extent_w = (lay.hi.x - lay.lo.x) * lay.scale;
        let extent_h = (lay.hi.y - lay.lo.y) * lay.scale;
        assert!(extent_w <= lay.width as f64 && extent_h <= lay.height as f64);
        let png = render_png(&doc, &setup, 72).unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let actual = PageSetup {
            actual_size: true,
            ..PageSetup::default()
        };
        let lay = layout(&doc, &actual, 254);
        assert!((lay.scale - 10.0).abs() < 1e-6);
    }
}
