//! Independent geometry for the rebuilt editor. Original behavior is unverified.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
    pub fn distance(self, other: Self) -> f64 {
        (self.x - other.x).hypot(self.y - other.y)
    }
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct StitchCode {
    pub index: usize,
    pub kind: String,
    pub value: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Entity {
    pub id: u64,
    pub plan: Option<crate::stitch::Plan>,
    /// Anchor before the first *relative* TFD stitch. It is not a needle.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entry: Option<Point>,
    pub name: String,
    pub points: Vec<Point>,
    pub closed: bool,
    pub stitches: Vec<Point>,
    pub codes: Vec<StitchCode>,
    pub kind: String,
    pub color: [u8; 3],
    pub visible: bool,
}

impl Default for Entity {
    fn default() -> Self {
        Self {
            id: 0,
            plan: None,
            entry: None,
            name: String::new(),
            points: Vec::new(),
            closed: false,
            stitches: Vec::new(),
            codes: Vec::new(),
            kind: String::new(),
            color: [35, 81, 180],
            visible: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ReferenceImage {
    pub bytes: Vec<u8>,
    pub origin: Point,
    pub width: f64,
    pub opacity: f32,
    pub visible: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Document {
    pub name: String,
    pub entities: Vec<Entity>,
    pub next_id: u64,
    pub comment: String,
    pub machine: String,
    pub area: [f64; 2],
    pub frame_center: Point,
    /// Zero leaves the count unlimited for older / custom profiles.
    pub max_stitches: usize,
    pub limits: [f64; 2],
    pub reference_image: Option<ReferenceImage>,
}

impl Default for Document {
    fn default() -> Self {
        Self {
            name: String::new(),
            entities: Vec::new(),
            next_id: 1,
            comment: String::new(),
            machine: "Tùy chỉnh".into(),
            area: [300.0, 200.0],
            frame_center: Point::default(),
            max_stitches: 0,
            limits: [0.05, 12.7],
            reference_image: None,
        }
    }
}

impl Document {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }
    fn available_entity_id(&self) -> u64 {
        let used: std::collections::HashSet<u64> = self.entities.iter().map(|e| e.id).collect();
        let highest = used.iter().copied().max().unwrap_or(0);
        let mut id = self.next_id.max(1);
        if let Some(after_highest) = highest.checked_add(1) {
            id = id.max(after_highest);
        }
        // Even at u64::MAX a validated document has at most 100,000 occupied IDs,
        // so searching from 1 always finds a free positive ID.
        while used.contains(&id) {
            id = id.checked_add(1).unwrap_or(1);
        }
        id
    }
    /// Allocate an unused, positive outline ID. Insert its entity before allocating again.
    pub fn allocate_entity_id(&mut self) -> u64 {
        let id = self.available_entity_id();
        self.next_id = id.checked_add(1).unwrap_or(1);
        id
    }
    pub fn add_entity(&mut self, points: Vec<Point>, closed: bool, kind: impl Into<String>) -> u64 {
        let id = self.allocate_entity_id();
        let kind = kind.into();
        self.entities.push(Entity {
            id,
            plan: None,
            entry: None,
            name: format!("{} {}", kind, id),
            points,
            closed,
            stitches: Vec::new(),
            codes: Vec::new(),
            kind,
            color: [35, 81, 180],
            visible: true,
        });
        id
    }
    pub fn bounds(&self) -> Option<(Point, Point)> {
        bounds(
            self.entities
                .iter()
                .flat_map(|e| e.points.iter().chain(e.stitches.iter()))
                .copied(),
        )
    }
    pub fn stitch_count(&self) -> usize {
        self.entities.iter().map(|e| e.stitches.len()).sum()
    }
    pub fn frame_bounds(&self) -> (Point, Point) {
        let p = self.frame_center;
        let [w, h] = self.area.map(|v| v * 0.5);
        (Point::new(p.x - w, p.y - h), Point::new(p.x + w, p.y + h))
    }
    pub fn contains(&self, p: Point) -> bool {
        (p.x - self.frame_center.x).abs() <= self.area[0] * 0.5 + 1e-8
            && (p.y - self.frame_center.y).abs() <= self.area[1] * 0.5 + 1e-8
    }
    pub fn check_count(&self, n: usize) -> Result<(), String> {
        if self.max_stitches != 0 && n > self.max_stitches {
            return Err(format!(
                "Có {n} điểm kim, vượt giới hạn {} đang đặt cho {}.",
                self.max_stitches, self.machine
            ));
        }
        Ok(())
    }
    pub fn validate(&mut self) -> Result<(), String> {
        if self.entities.len() > 100_000 {
            return Err("Thiết kế có quá nhiều đường.".into());
        }
        let mut count = 0usize;
        let mut ids = std::collections::HashSet::with_capacity(self.entities.len());
        for entity in &self.entities {
            if let Some(plan) = entity.plan {
                plan.validate()?;
            }
            if entity
                .entry
                .is_some_and(|p| !p.is_finite() || p.x.abs() > 1e7 || p.y.abs() > 1e7)
            {
                return Err("Điểm đầu đường kim không hợp lệ.".into());
            }
            if entity
                .codes
                .iter()
                .any(|c| c.index >= entity.stitches.len())
            {
                return Err(format!(
                    "Mã thao tác trên đường {} không trỏ đến mũi hợp lệ.",
                    entity.id
                ));
            }
            if entity.codes.iter().filter(|c| c.kind == "Tension").count() > 99 {
                return Err("Một đường chỉ hỗ trợ tối đa 99 mã sức căng.".into());
            }
            if entity.id == 0 {
                return Err("Đường có ID 0. Mỗi đường cần một ID dương riêng.".into());
            }
            if !ids.insert(entity.id) {
                return Err(format!(
                    "ID {} bị trùng. Mỗi đường cần một ID riêng.",
                    entity.id
                ));
            }
            count = count
                .saturating_add(entity.points.len())
                .saturating_add(entity.stitches.len());
            if count > 5_000_000 {
                return Err("Thiết kế có quá nhiều điểm.".into());
            }
            if !entity
                .points
                .iter()
                .chain(entity.stitches.iter())
                .all(|p| p.is_finite() && p.x.abs() <= 1.0e7 && p.y.abs() <= 1.0e7)
            {
                return Err("Tọa độ điểm không hợp lệ.".into());
            }
        }
        if !self.frame_center.is_finite()
            || self.frame_center.x.abs() > 1e6
            || self.frame_center.y.abs() > 1e6
            || self.max_stitches > 5_000_000
        {
            return Err("Tâm khung hoặc số mũi tối đa không hợp lệ.".into());
        }
        if !self.limits.iter().all(|n| (0.05..=20.).contains(n)) || self.limits[0] > self.limits[1]
        {
            return Err("Giới hạn độ dài mũi cần nằm trong khoảng 0,05–20 mm.".into());
        }
        if !self
            .area
            .iter()
            .all(|n| n.is_finite() && *n > 0.0 && *n <= 1.0e6)
        {
            return Err("Kích thước khung may phải là số dương hữu hạn.".into());
        }
        if let Some(image) = &mut self.reference_image {
            if image.bytes.len() > 64 * 1024 * 1024 {
                return Err("Ảnh nền vượt giới hạn 64 MiB.".into());
            }
            if !image.origin.is_finite()
                || !image.width.is_finite()
                || image.width <= 0.0
                || !image.opacity.is_finite()
            {
                return Err("Kích thước, vị trí hoặc độ mờ ảnh nền không hợp lệ.".into());
            }
            image.opacity = image.opacity.clamp(0.0, 1.0);
        }
        self.next_id = self.available_entity_id();
        Ok(())
    }
}

pub fn bounds(points: impl IntoIterator<Item = Point>) -> Option<(Point, Point)> {
    let mut result: Option<(Point, Point)> = None;
    for p in points.into_iter().filter(|p| p.is_finite()) {
        result = Some(match result {
            None => (p, p),
            Some((lo, hi)) => (
                Point::new(lo.x.min(p.x), lo.y.min(p.y)),
                Point::new(hi.x.max(p.x), hi.y.max(p.y)),
            ),
        });
    }
    result
}

pub fn polyline_length(points: &[Point], closed: bool) -> f64 {
    if points.iter().any(|p| !p.is_finite()) {
        return 0.0;
    }
    let mut length: f64 = points.windows(2).map(|p| p[0].distance(p[1])).sum();
    if closed && points.len() > 1 {
        length += points[points.len() - 1].distance(points[0]);
    }
    length
}

/// Sample at a fixed distance along the outline. The final endpoint is retained.
/// Closed outlines end at their first point; this includes the closing stitch.
pub fn resample_by_pitch(points: &[Point], closed: bool, pitch: f64) -> Vec<Point> {
    if points.is_empty() || points.iter().any(|p| !p.is_finite()) {
        return Vec::new();
    }
    if !pitch.is_finite() || pitch <= 0.0 || points.len() < 2 {
        return points.to_vec();
    }
    let mut path = points.to_vec();
    if closed && path.last() != path.first() {
        path.push(path[0]);
    }
    let total = polyline_length(&path, false);
    if !total.is_finite() {
        return Vec::new();
    }
    if total <= f64::EPSILON {
        return vec![path[0]];
    }
    // A malformed tiny pitch must not exhaust memory.
    let step = pitch.max(total / 1_000_000.0);
    let mut result = vec![path[0]];
    let mut next = step;
    let mut traversed = 0.0;
    for pair in path.windows(2) {
        let length = pair[0].distance(pair[1]);
        if length <= f64::EPSILON {
            continue;
        }
        while next < total && next <= traversed + length {
            let t = ((next - traversed) / length).clamp(0.0, 1.0);
            result.push(Point::new(
                pair[0].x + t * (pair[1].x - pair[0].x),
                pair[0].y + t * (pair[1].y - pair[0].y),
            ));
            next += step;
        }
        traversed += length;
    }
    let last = *path.last().unwrap();
    if result
        .last()
        .map(|p| p.distance(last) > 1e-9)
        .unwrap_or(true)
    {
        result.push(last);
    }
    result
}

pub fn circle(center: Point, radius: f64, segments: usize) -> Vec<Point> {
    if !center.is_finite() || !radius.is_finite() || radius <= 0.0 {
        return Vec::new();
    }
    let n = segments.clamp(8, 100_000);
    (0..n)
        .map(|i| {
            let a = std::f64::consts::TAU * i as f64 / n as f64;
            Point::new(center.x + radius * a.cos(), center.y + radius * a.sin())
        })
        .collect()
}

pub fn rectangle(a: Point, b: Point) -> Vec<Point> {
    vec![a, Point::new(b.x, a.y), b, Point::new(a.x, b.y)]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sampling_preserves_end_and_walks_corner() {
        let p = resample_by_pitch(
            &[Point::new(0., 0.), Point::new(3., 0.), Point::new(3., 4.)],
            false,
            2.,
        );
        assert_eq!(
            p,
            vec![
                Point::new(0., 0.),
                Point::new(2., 0.),
                Point::new(3., 1.),
                Point::new(3., 3.),
                Point::new(3., 4.)
            ]
        );
    }
    #[test]
    fn closed_outline_includes_return() {
        let p = rectangle(Point::new(0., 0.), Point::new(2., 2.));
        assert_eq!(polyline_length(&p, true), 8.);
        let s = resample_by_pitch(&p, true, 2.);
        assert_eq!(s.len(), 5);
        assert_eq!(s.first(), s.last());
    }
    #[test]
    fn older_native_files_receive_safe_defaults() {
        let mut d: Document = serde_json::from_str(
            r#"{"name":"old","entities":[{"id":7,"points":[{"x":2,"y":3}]}]}"#,
        )
        .unwrap();
        d.validate().unwrap();
        assert!(d.entities[0].visible);
        assert!(d.entities[0].codes.is_empty());
        assert!(d.reference_image.is_none());
        assert_eq!(d.area, [300., 200.]);
        assert_eq!(d.add_entity(vec![Point::new(4., 5.)], false, "line"), 8);
    }
    #[test]
    fn loaded_documents_reject_ambiguous_outline_ids() {
        let mut zero: Document = serde_json::from_str(r#"{"entities":[{"id":0}]}"#).unwrap();
        assert!(zero.validate().unwrap_err().contains("ID 0"));
        let mut duplicate: Document =
            serde_json::from_str(r#"{"entities":[{"id":7},{"id":7}]}"#).unwrap();
        assert!(duplicate.validate().unwrap_err().contains("ID 7 bị trùng"));
        duplicate.entities[1].id = 8;
        duplicate.validate().unwrap();
        assert_eq!(duplicate.next_id, 9);
    }
    #[test]
    fn entity_id_allocation_wraps_safely_and_skips_existing_ids() {
        let mut d: Document =
            serde_json::from_str(r#"{"next_id":18446744073709551615,"entities":[{"id":1}]}"#)
                .unwrap();
        assert_eq!(d.add_entity(vec![], false, "line"), u64::MAX);
        assert_eq!(d.next_id, 1);
        assert_eq!(d.add_entity(vec![], false, "line"), 2);
        d.next_id = u64::MAX;
        d.validate().unwrap();
        assert_eq!(d.next_id, 3);
        // The same allocator is used when the UI duplicates an existing outline.
        let id = d.allocate_entity_id();
        let mut duplicate = d.entities[0].clone();
        duplicate.id = id;
        d.entities.push(duplicate);
        d.validate().unwrap();
        assert_eq!(id, 3);
        assert_eq!(d.next_id, 4);
    }
    #[test]
    fn native_metadata_roundtrips() {
        let mut d = Document::new("metadata");
        d.add_entity(vec![Point::new(1., 2.)], false, "stitch");
        d.entities[0].stitches = vec![Point::new(1., 2.)];
        d.entities[0].codes.push(StitchCode {
            index: 0,
            kind: "Trim".into(),
            value: 1,
        });
        d.reference_image = Some(ReferenceImage {
            bytes: vec![1, 2, 3],
            origin: Point::new(-2., 3.),
            width: 40.,
            opacity: 0.6,
            visible: true,
        });
        let mut decoded: Document =
            serde_json::from_slice(&serde_json::to_vec(&d).unwrap()).unwrap();
        decoded.validate().unwrap();
        assert_eq!(decoded, d);
    }
    #[test]
    fn reference_image_rejects_invalid_geometry() {
        let mut d = Document::new("image");
        d.reference_image = Some(ReferenceImage {
            bytes: vec![],
            origin: Point::new(0., 0.),
            width: -1.,
            opacity: 0.5,
            visible: true,
        });
        assert!(d.validate().is_err());
        let image = d.reference_image.as_mut().unwrap();
        image.width = 20.;
        image.opacity = f32::NAN;
        assert!(d.validate().is_err());
        d.reference_image.as_mut().unwrap().opacity = 2.;
        d.validate().unwrap();
        assert_eq!(d.reference_image.unwrap().opacity, 1.);
    }
    #[test]
    fn sampling_rejects_overflowing_path_length() {
        assert!(resample_by_pitch(
            &[Point::new(-f64::MAX, 0.), Point::new(f64::MAX, 0.)],
            false,
            1.
        )
        .is_empty());
    }
    #[test]
    fn ids_and_bounds_survive_missing_counter() {
        let mut d = Document::new("test");
        assert_eq!(d.add_entity(vec![Point::new(-2., 4.)], false, "stitch"), 1);
        d.next_id = 0;
        assert_eq!(d.add_entity(vec![Point::new(5., -3.)], false, "stitch"), 2);
        assert_eq!(d.bounds(), Some((Point::new(-2., -3.), Point::new(5., 4.))));
    }
}
