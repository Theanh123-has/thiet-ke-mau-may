//! Open, save, and DXF interchange helpers. Native documents use JSON.
use crate::model::{Document, Point};
use std::{fs, path::Path};

const MAX_FILE_BYTES: u64 = 128 * 1024 * 1024;
type Group = (i32, String);

fn record_end(pairs: &[Group], start: usize) -> usize {
    let mut end = start;
    while end < pairs.len() && pairs[end].0 != 0 {
        end += 1;
    }
    end
}
fn number(data: &[Group], code: i32) -> Result<f64, String> {
    data.iter()
        .find(|p| p.0 == code)
        .and_then(|p| p.1.parse::<f64>().ok())
        .filter(|v| v.is_finite())
        .ok_or_else(|| format!("Thiếu tọa độ hoặc tọa độ DXF không hợp lệ ở nhóm {code}."))
}
fn flags(data: &[Group]) -> Result<i32, String> {
    match data.iter().find(|p| p.0 == 70) {
        Some(p) => {
            p.1.parse()
                .map_err(|_| "Cờ của đối tượng DXF không hợp lệ.".into())
        }
        None => Ok(0),
    }
}

// Maximum sagitta 0.01 mm in the usual sewing range. Keep a hard upper
// bound for pathological radii and a step <= 10 degrees on tiny arcs.
fn curve_steps(r: f64, sweep: f64) -> usize {
    let step =
        (2. * (1. - 0.01 / r).clamp(-1., 1.).acos()).clamp(0.0005, std::f64::consts::PI / 18.);
    ((sweep.abs() / step).ceil() as usize).clamp(2, 16384)
}
fn expand_bulges(points: &[Point], bulges: &[f64], closed: bool) -> Result<Vec<Point>, String> {
    if points.len() < 2 || points.len() != bulges.len() {
        return Err("Cung DXF thiếu đỉnh.".into());
    }
    let mut out = Vec::new();
    for (i, &a) in points.iter().enumerate() {
        out.push(a);
        let bulge = bulges[i];
        if bulge.abs() < 1e-10 || (!closed && i + 1 == points.len()) {
            continue;
        }
        let b = points[(i + 1) % points.len()];
        if a.distance(b) < 1e-9 || bulge.abs() > 1e6 {
            return Err("Đoạn cong DXF không hợp lệ.".into());
        }
        let k = (1. - bulge * bulge) / (4. * bulge);
        let c = Point::new(
            (a.x + b.x) * 0.5 - (b.y - a.y) * k,
            (a.y + b.y) * 0.5 + (b.x - a.x) * k,
        );
        let start = (a.y - c.y).atan2(a.x - c.x);
        let sweep = 4. * bulge.atan();
        let r = a.distance(c);
        let steps = curve_steps(r, sweep);
        if out.len() + steps > 2_000_000 {
            return Err("Có quá nhiều điểm sau khi chia cung DXF.".into());
        }
        for k in 1..steps {
            let t = start + sweep * k as f64 / steps as f64;
            out.push(Point::new(c.x + r * t.cos(), c.y + r * t.sin()));
        }
    }
    Ok(out)
}
fn xy_pairs(data: &[Group], xc: i32, yc: i32) -> Result<Vec<Point>, String> {
    let mut out = Vec::new();
    let mut x: Option<f64> = None;
    for (code, value) in data {
        if *code == xc {
            if x.is_some() {
                return Err("Điểm DXF thiếu tọa độ Y.".into());
            }
            x = Some(
                value
                    .parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite())
                    .ok_or("Tọa độ điểm DXF không hợp lệ.")?,
            );
        } else if *code == yc {
            let px = x.take().ok_or("Điểm DXF thiếu tọa độ X.")?;
            let py = value
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or("Tọa độ điểm DXF không hợp lệ.")?;
            out.push(Point::new(px, py));
        }
    }
    if x.is_some() {
        return Err("Điểm DXF thiếu tọa độ Y.".into());
    }
    Ok(out)
}

fn spline_point(ctl: &[Point], knots: &[f64], degree: usize, t: f64) -> Point {
    let n = ctl.len() - 1;
    let mut span = degree.min(n);
    while span < n && t >= knots[span + 1] {
        span += 1;
    }
    while span > degree && t < knots[span] {
        span -= 1;
    }
    let mut d: Vec<Point> = (span - degree..=span).map(|i| ctl[i]).collect();
    for r in 1..=degree {
        for j in (r..=degree).rev() {
            let i = span - degree + j;
            let denom = knots[i + degree - r + 1] - knots[i];
            let alpha = if denom.abs() < 1e-12 {
                0.0
            } else {
                (t - knots[i]) / denom
            };
            let a = d[j - 1];
            let b = d[j];
            d[j] = Point::new(
                a.x * (1.0 - alpha) + b.x * alpha,
                a.y * (1.0 - alpha) + b.y * alpha,
            );
        }
    }
    d[degree]
}

fn sample_catmull(pts: &[Point], closed: bool, scale: f64) -> Vec<Point> {
    let get = |idx: isize| -> Point {
        if closed {
            pts[idx.rem_euclid(pts.len() as isize) as usize]
        } else {
            pts[idx.clamp(0, pts.len() as isize - 1) as usize]
        }
    };
    let segments = if closed {
        pts.len()
    } else {
        pts.len().saturating_sub(1)
    };
    let mut out = Vec::new();
    for s in 0..segments {
        let (p0, p1, p2, p3) = (
            get(s as isize - 1),
            get(s as isize),
            get(s as isize + 1),
            get(s as isize + 2),
        );
        let steps = (((p1.distance(p2) * scale) / 0.5).ceil() as usize).clamp(2, 32);
        for j in 0..steps {
            let t = j as f64 / steps as f64;
            let (t2, t3) = (t * t, t * t * t);
            out.push(Point::new(
                0.5 * ((2.0 * p1.x)
                    + (-p0.x + p2.x) * t
                    + (2.0 * p0.x - 5.0 * p1.x + 4.0 * p2.x - p3.x) * t2
                    + (-p0.x + 3.0 * p1.x - 3.0 * p2.x + p3.x) * t3),
                0.5 * ((2.0 * p1.y)
                    + (-p0.y + p2.y) * t
                    + (2.0 * p0.y - 5.0 * p1.y + 4.0 * p2.y - p3.y) * t2
                    + (-p0.y + 3.0 * p1.y - 3.0 * p2.y + p3.y) * t3),
            ));
        }
    }
    if !closed {
        out.push(*pts.last().unwrap());
    }
    out
}

fn sample_spline(data: &[Group], scale: f64) -> Result<(Vec<Point>, bool), String> {
    let flag_bits = flags(data)?;
    let closed = flag_bits & 1 != 0;
    let periodic = flag_bits & 2 != 0;
    let degree = data
        .iter()
        .find(|g| g.0 == 71)
        .and_then(|g| g.1.parse::<usize>().ok())
        .unwrap_or(3)
        .clamp(1, 8);
    let ctl = xy_pairs(data, 10, 20)?;
    let fits = xy_pairs(data, 11, 21).unwrap_or_default();
    if ctl.len() < 2 {
        if fits.len() >= 2 {
            return Ok((sample_catmull(&fits, closed, scale), closed));
        }
        return Err("Spline DXF thiếu điểm điều khiển.".into());
    }
    if ctl.len() <= degree {
        return Ok((sample_catmull(&ctl, closed, scale), closed));
    }
    let knots_in: Vec<f64> = data
        .iter()
        .filter(|g| g.0 == 40)
        .map(|g| g.1.parse::<f64>())
        .collect::<Result<_, _>>()
        .map_err(|_| "Nút spline DXF không hợp lệ.")?;
    let valid = knots_in.len() == ctl.len() + degree + 1
        && knots_in.iter().all(|v| v.is_finite())
        && knots_in.windows(2).all(|w| w[1] >= w[0]);
    let (knots, ctl_owned): (Vec<f64>, Vec<Point>) = if valid {
        (knots_in, ctl.clone())
    } else if periodic {
        let mut ext = ctl.clone();
        let take = degree.min(ctl.len());
        ext.extend_from_slice(&ctl[..take]);
        let knots = (0..ext.len() + degree + 1).map(|i| i as f64).collect();
        (knots, ext)
    } else {
        let n = ctl.len() - 1;
        let mut knots = vec![0.0f64; degree + 1];
        for i in 0..=(n - degree) {
            knots.push(i as f64 / (n - degree) as f64);
        }
        knots.extend(vec![1.0f64; degree]);
        (knots, ctl.clone())
    };
    let ctl: &[Point] = &ctl_owned;
    let knots: &[f64] = &knots;
    let spans = ctl.len() - degree;
    let mut points = Vec::new();
    for s in 0..spans {
        let t0 = knots[degree + s];
        let t1 = knots[degree + s + 1];
        if t1 <= t0 {
            continue;
        }
        let approx = ctl[s].distance(ctl[s + 1]);
        let steps = (((approx * scale) / 0.5).ceil() as usize).clamp(2, 48);
        for j in 0..steps {
            let t = t0 + (t1 - t0) * (j as f64 / steps as f64);
            points.push(spline_point(ctl, knots, degree, t));
        }
    }
    if closed {
        if points.len() > 1
            && points
                .first()
                .unwrap()
                .distance(*points.last().unwrap())
                < 1e-9
        {
            points.pop();
        }
    } else {
        points.push(spline_point(ctl, knots, degree, knots[ctl.len()]));
    }
    if points.len() < 2 {
        return Err("Spline DXF không tạo được điểm.".into());
    }
    Ok((points, closed))
}

pub fn import_dxf(input: &str) -> Result<Document, String> {
    let mut lines = input.trim_start_matches('\u{feff}').lines();
    let mut pairs = Vec::<Group>::new();
    while let Some(code) = lines.next() {
        let Some(value) = lines.next() else {
            return Err("Nhóm cuối của tệp DXF chưa đầy đủ.".into());
        };
        let code = code
            .trim()
            .parse::<i32>()
            .map_err(|_| format!("Mã nhóm DXF không hợp lệ ({code})."))?;
        if pairs.len() >= 2_500_000 {
            return Err("Tệp DXF có quá nhiều nhóm dữ liệu.".into());
        }
        pairs.push((code, value.trim().to_string()));
    }
    if pairs.is_empty() {
        return Err("Tệp DXF trống hoặc thiếu dữ liệu.".into());
    }
    let mut doc = Document::new("Bản vẽ DXF");
    let units = pairs
        .windows(2)
        .find(|w| w[0].0 == 9 && w[0].1.eq_ignore_ascii_case("$INSUNITS") && w[1].0 == 70)
        .map(|w| {
            w[1].1
                .parse::<u16>()
                .map_err(|_| "Đơn vị DXF không hợp lệ.")
        })
        .transpose()?
        .unwrap_or(0);
    let scale = match units {
        0 | 4 => 1.,
        1 => 25.4,
        2 => 304.8,
        5 => 10.,
        6 => 1000.,
        8 => 0.0000254,
        9 => 0.0254,
        10 => 914.4,
        13 => 0.001,
        14 => 100.,
        _ => {
            return Err(format!(
                "Đơn vị DXF {units} chưa hỗ trợ. Hãy đổi sang mm trước khi nhập."
            ))
        }
    };
    let mut skipped = std::collections::BTreeSet::<String>::new();
    let mut total = 0usize;
    let mut i = 0;
    // Also accept an ENTITIES fragment without SECTION markers.
    let mut active = !pairs
        .iter()
        .any(|p| p.0 == 0 && p.1.eq_ignore_ascii_case("SECTION"));
    while i < pairs.len() {
        if pairs[i].0 != 0 {
            i += 1;
            continue;
        }
        let kind = pairs[i].1.to_ascii_uppercase();
        let start = i + 1;
        let end = record_end(&pairs, start);
        let data = &pairs[start..end];
        i = end;
        if kind == "SECTION" {
            active = data
                .iter()
                .any(|p| p.0 == 2 && p.1.eq_ignore_ascii_case("ENTITIES"));
            continue;
        }
        if kind == "ENDSEC" {
            active = false;
            continue;
        }
        if kind == "EOF" {
            break;
        }
        if !active {
            continue;
        }
        let mut points = Vec::new();
        let mut closed = false;
        let mut bulges = Vec::<f64>::new();
        for (code, v) in data.iter().filter(|g| matches!(g.0, 210 | 220 | 230)) {
            let normal = v
                .parse::<f64>()
                .map_err(|_| "Trục chiếu DXF không hợp lệ.")?;
            let expected = if *code == 230 { 1. } else { 0. };
            if !normal.is_finite() || (normal - expected).abs() > 1e-8 {
                return Err(
                    "DXF có mặt phẳng nghiêng hoặc trục đảo. Hãy chuyển bản vẽ về mặt phẳng XY."
                        .into(),
                );
            }
        }
        match kind.as_str() {
            "LINE" => {
                points = vec![
                    Point::new(number(data, 10)?, number(data, 20)?),
                    Point::new(number(data, 11)?, number(data, 21)?),
                ];
            }
            "POINT" => points.push(Point::new(number(data, 10)?, number(data, 20)?)),
            "LWPOLYLINE" => {
                closed = flags(data)? & 1 != 0;
                let mut x = None;
                for (code, value) in data {
                    match *code {
                        10 => {
                            if x.is_some() {
                                return Err("Đỉnh DXF thiếu tọa độ Y.".into());
                            }
                            x = Some(
                                value
                                    .parse::<f64>()
                                    .ok()
                                    .filter(|v| v.is_finite())
                                    .ok_or("Tọa độ X của đường DXF không hợp lệ.")?,
                            );
                        }
                        20 => {
                            let px = x.take().ok_or("Đỉnh DXF thiếu tọa độ X.")?;
                            let py = value
                                .parse::<f64>()
                                .ok()
                                .filter(|v| v.is_finite())
                                .ok_or("Tọa độ Y của đường DXF không hợp lệ.")?;
                            points.push(Point::new(px, py));
                            bulges.push(0.);
                        }
                        42 => {
                            let bulge = value
                                .parse::<f64>()
                                .ok()
                                .filter(|v| v.is_finite())
                                .ok_or("Độ cong đoạn DXF không hợp lệ.")?;
                            *bulges
                                .last_mut()
                                .ok_or("DXF có độ cong trước tọa độ đỉnh.")? = bulge;
                        }
                        _ => {}
                    }
                }
                if x.is_some() {
                    return Err("Đỉnh DXF thiếu tọa độ Y.".into());
                }
                if let Some(count) = data.iter().find(|g| g.0 == 90) {
                    if count.1.parse::<usize>().ok() != Some(points.len()) {
                        return Err("Số đỉnh DXF không khớp dữ liệu.".into());
                    }
                }
            }
            "POLYLINE" => {
                let poly_flags = flags(data)?;
                if poly_flags & (16 | 64) != 0 {
                    return Err("Chưa hỗ trợ lưới đa giác DXF.".into());
                }
                closed = poly_flags & 1 != 0;
                // The POLYLINE header contains an origin, not an outline vertex.
                while i < pairs.len()
                    && pairs[i].0 == 0
                    && pairs[i].1.eq_ignore_ascii_case("VERTEX")
                {
                    let vertex_start = i + 1;
                    i = record_end(&pairs, vertex_start);
                    let vertex = &pairs[vertex_start..i];
                    bulges.push(0.);
                    if let Some(bulge) = vertex.iter().find(|p| p.0 == 42) {
                        let bulge = bulge
                            .1
                            .parse::<f64>()
                            .ok()
                            .filter(|v| v.is_finite())
                            .ok_or("Độ cong đoạn DXF không hợp lệ.")?;
                        *bulges.last_mut().unwrap() = bulge;
                    }
                    points.push(Point::new(number(vertex, 10)?, number(vertex, 20)?));
                }
                if i < pairs.len() && pairs[i].0 == 0 && pairs[i].1.eq_ignore_ascii_case("SEQEND") {
                    i = record_end(&pairs, i + 1);
                }
            }
            "ELLIPSE" => {
                let c = Point::new(number(data, 10)?, number(data, 20)?);
                let v = Point::new(number(data, 11)?, number(data, 21)?);
                let ratio = number(data, 40)?;
                if !(0.0..=1.0).contains(&ratio)
                    || ratio == 0.
                    || v.distance(Point::default()) < 1e-9
                {
                    return Err("Trục elip DXF không hợp lệ.".into());
                }
                let start = number(data, 41)?;
                let end = number(data, 42)?;
                let mut sweep = (end - start).rem_euclid(std::f64::consts::TAU);
                if sweep < 1e-8 || (sweep - std::f64::consts::TAU).abs() < 1e-8 {
                    closed = true;
                    sweep = std::f64::consts::TAU;
                }
                let steps = curve_steps(v.distance(Point::default()) * scale, sweep);
                for j in 0..steps + usize::from(!closed) {
                    let a = start + sweep * j as f64 / steps as f64;
                    points.push(Point::new(
                        c.x + v.x * a.cos() - ratio * v.y * a.sin(),
                        c.y + v.y * a.cos() + ratio * v.x * a.sin(),
                    ));
                }
            }
            "SPLINE" => {
                let (pts, cl) = sample_spline(data, scale)?;
                points = pts;
                closed = cl;
            }
            "CIRCLE" | "ARC" => {
                let center = Point::new(number(data, 10)?, number(data, 20)?);
                let radius = number(data, 40)?;
                if radius <= 0.0 {
                    return Err("Đường tròn hoặc cung DXF có bán kính không hợp lệ.".into());
                }
                if kind == "CIRCLE" {
                    points = crate::model::circle(
                        center,
                        radius,
                        curve_steps(radius * scale, std::f64::consts::TAU),
                    );
                    closed = true;
                } else {
                    let begin = number(data, 50)?.rem_euclid(360.0);
                    let finish = number(data, 51)?.rem_euclid(360.0);
                    let mut sweep = (finish - begin).rem_euclid(360.0);
                    if sweep <= f64::EPSILON {
                        sweep = 360.0;
                    }
                    let steps = curve_steps(radius * scale, sweep.to_radians());
                    points = (0..=steps)
                        .map(|j| {
                            let angle = (begin + sweep * j as f64 / steps as f64).to_radians();
                            Point::new(
                                center.x + radius * angle.cos(),
                                center.y + radius * angle.sin(),
                            )
                        })
                        .collect();
                }
            }
            _ => {
                if skipped.len() < 16 {
                    skipped.insert(kind.chars().take(32).collect());
                }
                continue;
            }
        }
        for p in &mut points {
            p.x *= scale;
            p.y *= scale;
        }
        if bulges.iter().any(|b| b.abs() > 1e-10) {
            points = expand_bulges(&points, &bulges, closed)?;
        }
        total += points.len();
        if total > 2_000_000 || doc.entities.len() >= 100_000 {
            return Err("Bản vẽ DXF vượt giới hạn điểm hoặc số đường.".into());
        }
        if points.is_empty() {
            return Err(format!("Đối tượng DXF {kind} không có đỉnh."));
        }
        let layer = data
            .iter()
            .find(|p| p.0 == 8)
            .map(|p| p.1.clone())
            .unwrap_or_else(|| "Imported".into());
        let id = doc.next_id;
        doc.next_id += 1;
        doc.entities.push(crate::model::Entity {
            id,
            name: layer,
            points,
            closed,
            kind: kind.to_ascii_lowercase(),
            ..Default::default()
        });
    }
    if doc.entities.is_empty() {
        return Err(if skipped.is_empty() {
            "Không tìm thấy đối tượng được hỗ trợ trong bản vẽ DXF.".into()
        } else {
            format!(
                "Không tìm thấy đối tượng được hỗ trợ trong bản vẽ DXF. Các loại chưa hỗ trợ: {}.",
                skipped.iter().cloned().collect::<Vec<_>>().join(", ")
            )
        });
    }
    doc.comment = match units {
        0 => "DXF không ghi đơn vị. Tạm coi một đơn vị là 1 mm. Hãy đo lại bản vẽ.".into(),
        4 => String::new(),
        _ => format!("Đã đổi tọa độ DXF sang mm (hệ số {scale})."),
    };
    if !skipped.is_empty() {
        doc.comment.push_str(&format!(
            " Đã bỏ qua các loại chưa hỗ trợ: {}.",
            skipped.into_iter().collect::<Vec<_>>().join(", ")
        ));
    }
    doc.validate()?;
    Ok(doc)
}

pub fn export_dxf(doc: &Document) -> String {
    let mut out = String::from(
        "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1021\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n",
    );
    for e in &doc.entities {
        let points = if e.points.is_empty() {
            &e.stitches
        } else {
            &e.points
        };
        if points.is_empty() {
            continue;
        }
        if points.len() == 1 {
            let p = points[0];
            out.push_str(&format!(
                "0\nPOINT\n100\nAcDbEntity\n8\n{}\n100\nAcDbPoint\n10\n{:.6}\n20\n{:.6}\n",
                sanitize_layer(&e.name),
                p.x,
                p.y
            ));
        } else {
            out.push_str(&format!(
                "0\nLWPOLYLINE\n100\nAcDbEntity\n8\n{}\n100\nAcDbPolyline\n90\n{}\n70\n{}\n",
                sanitize_layer(&e.name),
                points.len(),
                if e.closed { 1 } else { 0 }
            ));
            for p in points {
                out.push_str(&format!("10\n{:.6}\n20\n{:.6}\n", p.x, p.y));
            }
        }
    }
    out.push_str("0\nENDSEC\n0\nEOF\n");
    out
}
fn sanitize_layer(s: &str) -> String {
    let s = s
        .chars()
        .take(255)
        .map(|c| {
            if c.is_control() || "<>/\\\":;?*|=,".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect::<String>();
    if s.trim().is_empty() {
        "OUTLINE".into()
    } else {
        s
    }
}
pub fn read_bytes(path: &Path) -> Result<Vec<u8>, String> {
    let metadata = fs::metadata(path).map_err(|e| format!("Không thể mở tệp ({e})."))?;
    if metadata.len() > MAX_FILE_BYTES {
        return Err("Tệp vượt giới hạn 128 MiB.".into());
    }
    let bytes = fs::read(path).map_err(|e| format!("Không thể mở tệp ({e})."))?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err("Tệp vượt giới hạn 128 MiB.".into());
    }
    Ok(bytes)
}

pub fn load_document(path: impl AsRef<Path>) -> Result<Document, String> {
    let path = path.as_ref();
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let bytes = read_bytes(path)?;
    if matches!(ext.as_str(), "dst" | "dsb" | "dsz" | "dxf" | "emb") {
        let mut d = match ext.as_str() {
            "dxf" => import_dxf(
                std::str::from_utf8(&bytes).map_err(|_| "DXF phải là tệp văn bản UTF-8.")?,
            )?,
            "emb" => crate::emb::load(&bytes)?,
            _ => crate::tajima::load(&bytes, &ext)?,
        };
        d.name = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        return Ok(d);
    }
    if ext != "psdesign" && ext != "json" {
        return Err("Tệp này chưa được hỗ trợ.".into());
    }
    // Check that this is a design before applying defaults. Avoid building a
    // second tree of serde_json::Value for every image byte and coordinate.
    #[derive(serde::Deserialize)]
    struct Envelope {
        #[serde(rename = "entities")]
        _entities: serde::de::IgnoredAny,
    }
    serde_json::from_slice::<Envelope>(&bytes)
        .map_err(|e| format!("Thiếu danh sách đường vẽ hoặc tệp không hợp lệ ({e})."))?;
    let mut doc: Document = serde_json::from_slice(&bytes)
        .map_err(|e| format!("Tệp thiết kế chưa được hỗ trợ ({e})."))?;
    doc.validate()?;
    Ok(doc)
}
pub fn save_document(doc: &Document, path: impl AsRef<Path>) -> Result<(), String> {
    let path = path.as_ref();
    let mut copy = doc.clone();
    copy.validate()?;
    let bytes = if path
        .extension()
        .and_then(|x| x.to_str())
        .is_some_and(|x| x.eq_ignore_ascii_case("dxf"))
    {
        export_dxf(&copy).into_bytes()
    } else {
        serde_json::to_vec(&copy).map_err(|e| format!("Không thể ghi dữ liệu thiết kế ({e})."))?
    };
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err("Thiết kế vượt giới hạn 128 MiB.".into());
    }
    atomic_write(path, &bytes)
}
/// Commit only after a complete, flushed write in the destination directory.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    commit(path, bytes, false)
}
pub fn write_new(path: &Path, bytes: &[u8]) -> Result<(), String> {
    commit(path, bytes, true)
}
fn commit(path: &Path, bytes: &[u8], new_only: bool) -> Result<(), String> {
    use std::io::Write;
    let folder = path
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut tmp = tempfile::NamedTempFile::new_in(folder)
        .map_err(|e| format!("Không tạo được tệp tạm ({e})."))?;
    tmp.write_all(bytes)
        .and_then(|_| tmp.as_file().sync_all())
        .map_err(|e| format!("Ghi tệp bị gián đoạn ({e})."))?;
    if new_only {
        tmp.persist_noclobber(path).map_err(|e| {
            if e.error.kind() == std::io::ErrorKind::AlreadyExists {
                "Tệp đã tồn tại. Hãy chọn tên mới cho bản thử.".to_owned()
            } else {
                format!("Không thể lưu bản thử ({e}).")
            }
        })?;
    } else {
        tmp.persist(path)
            .map_err(|e| format!("Không thể lưu tệp ({e})."))?;
    }
    Ok(())
}
pub fn write_dxf(doc: &Document, path: impl AsRef<Path>) -> Result<(), String> {
    let mut copy = doc.clone();
    copy.validate()?;
    let text = export_dxf(&copy);
    if text.len() as u64 > MAX_FILE_BYTES {
        return Err("Thiết kế vượt giới hạn 128 MiB.".into());
    }
    atomic_write(path.as_ref(), text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn curves_units_and_ellipse() {
        let d=import_dxf("9\n$INSUNITS\n70\n1\n0\nLWPOLYLINE\n90\n2\n10\n0\n20\n0\n42\n1\n10\n2\n20\n0\n0\nEOF\n").unwrap();
        let pts = &d.entities[0].points;
        assert!(pts.len() > 10);
        assert_eq!(pts.last().unwrap().x, 50.8);
        assert!(pts.iter().any(|p| (p.y + 25.4).abs() < 0.011));
        assert!(pts.iter().all(|p| p.y <= 1e-8));
        let ellipse = import_dxf(
            "0\nELLIPSE\n10\n1\n20\n2\n11\n0\n21\n4\n40\n0.5\n41\n0\n42\n6.283185307179586\n",
        )
        .unwrap();
        assert!(ellipse.entities[0].closed);
        assert_eq!(ellipse.entities[0].points[0], Point::new(1., 6.));
        let (a, b) = ellipse.bounds().unwrap();
        assert!((b.x - a.x - 4.).abs() < 0.022);
        assert!((b.y - a.y - 8.).abs() < 0.022);
    }
    #[test]
    fn legacy_negative_bulge_and_invalid_length() {
        let d = import_dxf(
            "0\nPOLYLINE\n0\nVERTEX\n10\n0\n20\n0\n42\n-1\n0\nVERTEX\n10\n10\n20\n0\n0\nSEQEND\n",
        )
        .unwrap();
        assert!(d.entities[0].points.iter().any(|p| p.y > 4.98));
        assert!(import_dxf("0\nLWPOLYLINE\n90\n2\n10\n1\n20\n2\n").is_err());
    }
    #[test]
    fn dxf_roundtrip_across_sections() {
        let mut doc = Document::new("x");
        doc.add_entity(
            vec![Point::new(1., 2.), Point::new(3., 4.)],
            true,
            "outline",
        );
        doc.add_entity(vec![Point::new(-1., 0.)], false, "point");
        let parsed = import_dxf(&export_dxf(&doc)).unwrap();
        assert_eq!(parsed.entities.len(), 2);
        assert_eq!(parsed.entities[0].points, doc.entities[0].points);
        assert!(parsed.entities[0].closed);
        assert_eq!(parsed.entities[1].points, doc.entities[1].points);
    }
    #[test]
    fn legacy_polyline_does_not_include_header_origin() {
        let doc = import_dxf("0\nPOLYLINE\n10\n0\n20\n0\n70\n1\n0\nVERTEX\n10\n5\n20\n6\n0\nVERTEX\n10\n7\n20\n8\n0\nSEQEND\n0\nEOF\n").unwrap();
        assert_eq!(
            doc.entities[0].points,
            vec![Point::new(5., 6.), Point::new(7., 8.)]
        );
        assert!(doc.entities[0].closed);
    }
    #[test]
    fn spline_open_clamped_and_closed_periodic() {
        let open = import_dxf(
            "0\nSPLINE\n70\n0\n71\n3\n72\n8\n73\n4\n40\n0\n40\n0\n40\n0\n40\n0\n40\n1\n40\n1\n40\n1\n40\n1\n10\n0\n20\n0\n10\n0\n20\n10\n10\n10\n20\n10\n10\n10\n20\n0\n0\nEOF\n",
        )
        .unwrap();
        let e = &open.entities[0];
        assert_eq!(e.kind, "spline");
        assert!(!e.closed);
        assert_eq!(e.points.first().unwrap(), &Point::new(0., 0.));
        assert_eq!(e.points.last().unwrap(), &Point::new(10., 0.));
        assert!(e.points.len() > 8);
        assert!(e
            .points
            .iter()
            .all(|p| p.x >= -1e-9 && p.x <= 10. + 1e-9 && p.y >= -1e-9 && p.y <= 10. + 1e-9));

        let mut text = String::from("0\nSPLINE\n70\n3\n71\n3\n72\n8\n73\n4\n");
        for i in 0..8 {
            text.push_str(&format!("40\n{i}\n"));
        }
        for (x, y) in [(0., 0.), (10., 0.), (10., 10.), (0., 10.)] {
            text.push_str(&format!("10\n{x}\n20\n{y}\n"));
        }
        text.push_str("0\nEOF\n");
        let closed_doc = import_dxf(&text).unwrap();
        assert!(closed_doc.entities[0].closed);
        assert_eq!(closed_doc.entities[0].kind, "spline");
        assert!(closed_doc.entities[0].points.len() >= 8);
        assert!(closed_doc.entities[0].points.iter().all(|p| p.is_finite()));
    }
    #[test]
    fn truncated_and_nonfinite_data_fail() {
        assert!(import_dxf("0\nPOINT\n10\n1\n20\n2\n0").is_err());
        assert!(import_dxf("0\nLINE\n10\nNaN\n20\n0\n11\n1\n21\n1\n").is_err());
        assert!(import_dxf("0\nARC\n10\n0\n20\n0\n40\n5\n").is_err());
    }
}
