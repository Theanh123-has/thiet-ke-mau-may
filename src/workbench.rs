use super::*;
use crate::stitch::{Mode, Review};
use std::path::Path;

pub(super) const OPEN_TYPES: &[&str] =
    &["psdesign", "dxf", "dst", "dsb", "dsz", "emb", "sew", "json"];
#[derive(Default)]
pub(super) struct Playback {
    pub active: bool,
    pub playing: bool,
    pub pos: f64,
    pub speed: f64,
}
impl Playback {
    pub fn stop(&mut self) {
        self.active = false;
        self.playing = false;
        self.pos = 0.;
    }
    pub fn toggle(&mut self, n: usize) {
        if n == 0 {
            self.stop();
            return;
        }
        if self.speed == 0. {
            self.speed = 40.;
        }
        if self.pos >= n as f64 {
            self.pos = 0.;
        }
        self.active = true;
        self.playing = !self.playing;
    }
    pub fn advance(&mut self, dt: f64, n: usize) {
        if n == 0 {
            self.stop();
            return;
        }
        if self.playing {
            self.pos += dt.clamp(0., 0.2) * self.speed;
        }
        if self.pos >= n as f64 {
            self.pos = n as f64;
            self.playing = false;
        }
    }
}

fn reverse_entity(e: &mut crate::model::Entity) {
    e.points.reverse();
    e.stitches.reverse();
    let n = e.stitches.len();
    for c in &mut e.codes {
        if c.index < n {
            c.index = n - 1 - c.index;
        }
    }
    e.entry = None;
    if let Some(plan) = &mut e.plan {
        std::mem::swap(&mut plan.start_lock, &mut plan.end_lock);
    }
}

impl Editor {
    pub(super) fn visible_count(&self) -> usize {
        self.doc
            .entities
            .iter()
            .filter(|e| e.visible)
            .map(|e| e.stitches.len())
            .sum()
    }
    pub(super) fn play(&mut self) {
        let n = self.visible_count();
        if n == 0 {
            self.status = "Chưa có mũi để mô phỏng. Hãy tạo mũi trước.".into();
            return;
        }
        self.set_tool(Tool::Select);
        self.playback.toggle(n);
    }
    pub(super) fn read_path(&mut self, path: PathBuf, merge: bool) {
        let ext = path
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        if ext == "bin" || ext == "rom" {
            match rom::load(&path) {
                Ok(info) => {
                    self.rom_info = Some(info);
                    self.status =
                        "Đã đọc thông tin ROM. Bản vẽ hiện tại được giữ nguyên.".into();
                }
                Err(e) => self.error = Some(e),
            }
            return;
        }
        if ext == "sew" {
            match formats::read_bytes(&path).and_then(|data| industrial::Trace::parse(&data)) {
                Ok(trace) => {
                    self.inspector = Some((
                        path.file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned(),
                        trace,
                    ));
                    self.status =
                        "SEW mở ở chế độ chỉ đọc. Bản vẽ hiện tại được giữ nguyên.".into();
                }
                Err(e) => self.error = Some(e),
            }
            return;
        }
        match formats::load_document(&path) {
            Ok(mut d) => {
                let brother_emb = ext == "emb" && d.reference_image.is_none();
                if brother_emb && !merge {
                    if let Some(profile) = self.machine_catalog.find(&d.machine) {
                        profile.apply(&mut d);
                    } else {
                        d.comment
                            .push_str(" Chưa khớp được thông số máy. Hãy chọn khung bằng Ctrl+M.");
                    }
                }
                if let Some(img) = &d.reference_image {
                    if let Err(e) = decode_image(&img.bytes) {
                        self.error = Some(e);
                        return;
                    }
                }
                if merge {
                    self.merge_document(d);
                } else {
                    let native = ext == "psdesign";
                    self.reset(d, native.then_some(path));
                    self.status=match ext.as_str(){"emb" if brother_emb=>"EMB Brother · Chỉ lấy hình học. Kiểm tra lại mã và khung máy.","emb"=>"Ảnh Wilcom EMB để tham chiếu. Chưa có tọa độ kim.","dst"|"dsb"|"dsz"=>"Đã nạp mũi. Màu chỉ mang tính minh họa. Lưu bản sửa dưới dạng .psdesign.","dxf"=>"Đã nhập đường DXF. Hãy kiểm tra tỉ lệ và tạo mũi.",_=>"Đã mở thiết kế."}.into();
                }
            }
            Err(e) => self.error = Some(e),
        }
    }
    pub(super) fn merge_document(&mut self, mut d: Document) -> bool {
        if d.reference_image.is_some() && self.doc.reference_image.is_some() {
            self.error =
                Some("Bản vẽ đã có ảnh nền. Hãy bỏ ảnh nền trước khi ghép thêm ảnh.".into());
            return false;
        }
        let mut combined = self.doc.clone();
        let start = combined.entities.len();
        if let Some(img) = d.reference_image.take() {
            combined.reference_image = Some(img);
        }
        let mut ids: std::collections::HashSet<_> =
            combined.entities.iter().map(|e| e.id).collect();
        let mut id = combined.next_id.max(1);
        for mut e in d.entities {
            while ids.contains(&id) {
                id = id.checked_add(1).unwrap_or(1);
            }
            e.id = id;
            ids.insert(id);
            combined.entities.push(e);
        }
        if let Err(e) = combined.validate() {
            self.error = Some(e);
            return false;
        }
        self.remember();
        self.doc = combined;
        self.image_reload = true;
        self.fit_pending = true;
        self.select(self.doc.entities.get(start).map(|e| e.id));
        self.status = "Đã ghép dữ liệu tại tọa độ gốc. Có thể hoàn tác.".into();

        true
    }
    pub(super) fn connect_nearest(&mut self) {
        let Some(i) = self.selected_index() else {
            self.status = "Hãy chọn một đường trước khi nối điểm.".into();
            return;
        };
        let Some(pair) = join::ends(&self.doc.entities[i]) else {
            self.status = "Chọn một đường hở đang hiện để nối hai đầu mút.".into();
            return;
        };
        let best = self
            .doc
            .entities
            .iter()
            .filter_map(join::ends)
            .flatten()
            .filter(|end| end.id != pair[0].id && end.feed == pair[0].feed)
            .flat_map(|b| pair.map(|a| (a, b, a.point.distance(b.point))))
            .min_by(|a, b| a.2.total_cmp(&b.2));
        if let Some((a, b, _)) = best {
            self.join_paths(a, b);
        } else {
            self.status =
                "Không có đường hở cùng loại để nối. Hãy kiểm tra các đường đang hiện.".into();
        }
    }

    /// Both the manual and automatic tools use the same atomic edit. Work on
    /// copies until geometry, needle positions and control codes agree.
    pub(super) fn join_paths(&mut self, first: join::Endpoint, second: join::Endpoint) {
        let locate = |end: join::Endpoint| {
            self.doc.entities.iter().position(|e| {
                e.id == end.id && join::ends(e).is_some_and(|pair| pair.contains(&end))
            })
        };
        let (Some(i), Some(j)) = (locate(first), locate(second)) else {
            self.join_from = None;
            self.status = "Đường đã thay đổi. Hãy chọn lại hai điểm.".into();
            return;
        };
        if i == j || first.feed != second.feed {
            return;
        }
        let mut left = self.doc.entities[i].clone();
        let mut right = self.doc.entities[j].clone();
        if first.start {
            reverse_entity(&mut left);
        }
        if !second.start {
            reverse_entity(&mut right);
        }
        let gap = left
            .stitches
            .last()
            .zip(right.stitches.first())
            .map(|(a, b)| a.distance(*b));
        let merged = match join::merge(left, right) {
            Ok(e) => e,
            Err(message) => {
                self.error = Some(message);
                return;
            }
        };
        let remaining: usize = self
            .doc
            .entities
            .iter()
            .filter(|e| e.id != first.id && e.id != second.id)
            .map(|e| e.points.len() + e.stitches.len())
            .sum();
        if remaining + merged.points.len() + merged.stitches.len() > 5_000_000 {
            self.error = Some("Bản vẽ sau khi nối vượt giới hạn 5 triệu điểm.".into());
            return;
        }
        let long_step = gap.filter(|gap| merged.plan.is_none() && *gap > self.doc.limits[1] + 1e-8);
        self.remember();
        self.doc.entities[i] = merged;
        self.doc.entities.remove(j);
        self.select(Some(first.id));
        let dist = first.point.distance(second.point);
        self.status = if let Some(step) = long_step {
            format!("Đã nối. Bước mũi {step:.2} mm vượt giới hạn. Bấm Kiểm tra hoặc Ctrl+Z để hoàn tác.")
        } else if dist < 1e-9 {
            "Đã nối hai điểm trùng nhau thành một đường. Ctrl+Z để hoàn tác.".into()
        } else {
            format!("Đã nối hai điểm cách {dist:.2} mm thành một đường. Ctrl+Z để hoàn tác.")
        };
    }
    /// Close the selected path by joining its first and last points.
    /// With a stitch plan (and no codes) stitches are regenerated around
    /// the closed outline; manual stitches get an explicit closing point.
    pub(super) fn close_self(&mut self) {
        let Some(i) = self.selected_index() else {
            self.status = "Hãy chọn một đường trước khi khép kín.".into();
            return;
        };
        let cur = self.doc.entities[i].clone();
        if cur.closed {
            self.status = "Đường này đã khép kín đầu và cuối.".into();
            return;
        }
        if cur.points.len() < 2 && cur.stitches.len() < 2 {
            self.status = "Đường cần ít nhất hai điểm để khép kín.".into();
            return;
        }
        let regenerated = if let Some(plan) = cur.plan.filter(|_| cur.codes.is_empty()) {
            match plan.generate(&cur.points, true) {
                Ok(v) => Some(v),
                Err(e) => {
                    self.error = Some(e);
                    return;
                }
            }
        } else {
            None
        };
        self.remember();
        let e = &mut self.doc.entities[i];
        e.closed = true;
        e.entry = None;
        if e.kind == "Feed"
            && e.points.len() >= 2
            && e.points[0].distance(*e.points.last().unwrap()) > 1e-9
        {
            // Feed moves are drawn and exported as explicit steps.
            e.points.push(e.points[0]);
        }
        let mut long_step = None;
        if let Some(v) = regenerated {
            e.stitches = v;
        } else if !e.stitches.is_empty() {
            let first = e.stitches[0];
            let gap = e.stitches.last().unwrap().distance(first);
            if gap > self.doc.limits[1] + 1e-8 {
                long_step = Some(gap);
            }
            if gap > 1e-9 {
                e.stitches.push(first);
            }
        }
        self.sync_stitch();
        self.status = if let Some(step) = long_step {
            format!("Đã khép đường. Bước mũi {step:.2} mm vượt giới hạn. Bấm Kiểm tra hoặc Ctrl+Z để hoàn tác.")
        } else {
            "Đã nối điểm đầu và điểm cuối thành đường khép kín. Ctrl+Z để hoàn tác.".into()
        };
    }
    pub(super) fn place_in_frame(&mut self, selected_only: bool, shrink: bool) {
        let selected = self.selected;
        let chosen = |e: &model::Entity| e.visible && (!selected_only || Some(e.id) == selected);
        let Some((a, b)) = model::bounds(
            self.doc
                .entities
                .iter()
                .filter(|e| chosen(e))
                .flat_map(|e| e.points.iter().chain(&e.stitches))
                .copied(),
        ) else {
            self.status = "Chọn đường đang hiện trước khi căn mẫu.".into();
            return;
        };
        let center = self.doc.frame_center;
        let from = Point::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5);
        let mut scale = 1.0_f64;
        if shrink {
            if self.doc.area.iter().any(|q| *q <= 4.) {
                self.error = Some("Khung quá nhỏ để chừa lề 2 mm ở mỗi bên.".into());
                return;
            }
            scale = scale
                .min((self.doc.area[0] - 4.) / (b.x - a.x).max(1e-12))
                .min((self.doc.area[1] - 4.) / (b.y - a.y).max(1e-12));
        }
        if from.distance(center) < 1e-8 && (1. - scale).abs() < 1e-10 {
            self.status = "Mẫu đã ở tâm khung và giữ nguyên tỉ lệ.".into();
            return;
        }
        let mut next = self.doc.clone();
        for e in next.entities.iter_mut().filter(|e| chosen(e)) {
            e.entry = None;
            for p in e.points.iter_mut().chain(&mut e.stitches) {
                p.x = (p.x - from.x) * scale + center.x;
                p.y = (p.y - from.y) * scale + center.y;
            }
            if scale < 1. && !e.stitches.is_empty() {
                e.plan = None;
            }
        }
        if let Err(msg) = next.validate() {
            self.error = Some(msg);
            return;
        }
        self.remember();
        self.doc = next;
        self.fit_frame = true;
        self.fit_pending = true;
        self.sync_stitch();
        let r = Review::check(&self.doc);
        self.status = format!(
            "Đã căn tâm · {:.2}% · {} cảnh báo. Ctrl+Z để hoàn tác.",
            scale * 100.,
            r.issues()
        );
        if shrink && scale < 1. {
            self.checked = Some(r);
        }
    }
    pub(super) fn apply_plan(&mut self, all: bool) {
        let mut changes = Vec::new();
        let mut total = self
            .doc
            .entities
            .iter()
            .map(|e| e.points.len() + e.stitches.len())
            .sum::<usize>();
        for (idx, e) in self.doc.entities.iter().enumerate() {
            if !e.visible
                || e.kind == "Feed"
                || e.kind == "Stitch"
                || e.points.len() < 2
                || (!all && Some(e.id) != self.selected)
            {
                continue;
            }
            match self.plan.generate(&e.points, e.closed) {
                Ok(v) => {
                    total = total - e.stitches.len() + v.len();
                    if total > 5_000_000 {
                        self.error =
                            Some("Quá 5 triệu điểm. Tăng bước mũi hoặc chọn ít đường hơn.".into());
                        return;
                    }
                    changes.push((idx, v));
                }
                Err(msg) => {
                    self.error = Some(format!("{} — {msg}", e.name));
                    return;
                }
            }
        }
        if changes.is_empty() {
            self.status="Chọn đường vẽ có ít nhất hai đỉnh. Đường kim thủ công và chạy không được giữ nguyên.".into();
            return;
        }
        let count = changes.len();
        self.remember();
        for (idx, stitches) in changes {
            let e = &mut self.doc.entities[idx];
            e.stitches = stitches;
            e.plan = Some(self.plan);
            e.codes.clear();
        }
        self.selected_stitch = 0;
        self.sync_stitch();
        self.status = format!(
            "Đã tạo mũi cho {count} đường. Tổng cộng {} mũi đang hiện.",
            self.visible_count()
        );
    }
    pub(super) fn generate_stitches(&mut self, all: bool) {
        let replace = self.doc.entities.iter().any(|e| {
            e.visible
                && e.kind != "Feed"
                && e.kind != "Stitch"
                && e.points.len() >= 2
                && (all || Some(e.id) == self.selected)
                && !e.stitches.is_empty()
        });
        if replace {
            self.replace = Some(all);
        } else {
            self.apply_plan(all);
        }
    }
    pub(super) fn clear_layer(&mut self, outline: bool) {
        let Some(i) = self.selected_index() else {
            return;
        };
        let e = &self.doc.entities[i];
        if e.kind == "Feed" || e.stitches.is_empty() || e.points.len() < 2 {
            return;
        }
        self.remember();
        let e = &mut self.doc.entities[i];
        e.plan = None;
        if outline {
            e.points.clear();
            e.closed = false;
            e.kind = "Stitch".into();
        } else {
            e.stitches.clear();
            e.codes.clear();
        }
        self.sync_stitch();
        self.status = "Đã cập nhật đường. Ctrl+Z để hoàn tác.".into();
    }
    pub(super) fn change_vertex(&mut self, index: usize, p: Option<Point>, insert: bool) {
        let Some(i) = self.selected_index() else {
            return;
        };
        let e = &self.doc.entities[i];
        if index >= e.points.len() || e.kind == "Stitch" {
            return;
        }
        if !e.codes.is_empty() || (e.plan.is_none() && !e.stitches.is_empty()) {
            self.error=Some("Đường này có mũi chỉnh tay hoặc mã. Hãy giữ một bản sao và xóa lớp mũi trước khi sửa đường bao.".into());
            return;
        }
        let mut points = e.points.clone();
        match p {
            Some(p) if insert => points.insert(index + 1, p),
            Some(p) => points[index] = p,
            None => {
                points.remove(index);
            }
        };
        if points.len() < (if e.closed { 3 } else { 2 })
            || points.windows(2).any(|w| w[0].distance(w[1]) < 1e-8)
        {
            self.error = Some("Số đỉnh không đủ hoặc có hai đỉnh trùng nhau.".into());
            return;
        }
        let new_stitches = if let Some(plan) = e.plan {
            match plan.generate(&points, e.closed) {
                Ok(v) => v,
                Err(e) => {
                    self.error = Some(e);
                    return;
                }
            }
        } else {
            Vec::new()
        };
        self.remember();
        let e = &mut self.doc.entities[i];
        e.points = points;
        e.stitches = new_stitches;
        self.vertex = (index + usize::from(insert)).min(e.points.len() - 1);
        self.sync_stitch();
        self.status = "Đã sửa đỉnh đường vẽ.".into();
    }
    pub(super) fn save_exchange(&mut self, sew: bool) {
        let (ext, label, bytes) = if sew {
            ("sew", "SEW công nghiệp thử nghiệm", bil::export(&self.doc))
        } else {
            (
                "emb",
                "Brother EMB thử nghiệm",
                emb_write::export(&self.doc),
            )
        };
        let bytes = match bytes {
            Ok(v) => v,
            Err(msg) => {
                self.error = Some(msg);
                return;
            }
        };
        let Some(p) = rfd::FileDialog::new()
            .add_filter(label, &[ext])
            .set_file_name(format!("ban-thu.{ext}"))
            .save_file()
        else {
            return;
        };
        if !has_extension(&p, ext) {
            self.error = Some(format!("Hãy lưu đúng đuôi .{ext}."));
            return;
        }
        match formats::write_new(&p, &bytes) {
            Ok(()) => self.status = format!("Đã lưu {label}. Chỉ dùng để kiểm tra trên máy tính."),
            Err(e) => self.error = Some(e),
        }
    }
    pub(super) fn save_dst(&mut self) {
        let bytes = match tajima::export(&self.doc) {
            Ok(v) => v,
            Err(msg) => {
                self.error = Some(msg);
                return;
            }
        };
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Tajima DST", &["dst"])
            .set_file_name("mau-may.dst")
            .save_file()
        {
            if !has_extension(&path, "dst") {
                self.error = Some("Hãy lưu đúng đuôi .dst.".into());
                return;
            }
            match formats::atomic_write(&path, &bytes) {
                Ok(()) => {
                    self.status = format!(
                        "Đã đọc lại và lưu {} mũi DST. Kiểm tra mô phỏng trước khi sử dụng.",
                        self.visible_count()
                    )
                }
                Err(msg) => self.error = Some(msg),
            }
        }
    }
    pub(super) fn open_review(&mut self) {
        self.checked = Some(Review::check(&self.doc));
        self.playback.stop();
    }
    pub(super) fn plan_panel(&mut self, ui: &mut egui::Ui, all: bool) {
        section(ui, "TẠO MŨI");
        ui.horizontal(|ui| {
            for (mode, text) in [
                (Mode::Running, "Mũi thẳng"),
                (Mode::Zigzag, "Zigzag"),
                (Mode::ByCount, "Số điểm"),
            ] {
                ui.selectable_value(&mut self.plan.mode, mode, text);
            }
        });
        egui::Grid::new("plan-values")
            .num_columns(2)
            .spacing([12., 6.])
            .show(ui, |ui| {
                if self.plan.mode == Mode::ByCount {
                    ui.label("Số điểm kim");
                    ui.add(egui::DragValue::new(&mut self.plan.count).range(2..=500_000));
                    ui.end_row();
                } else {
                    ui.label("Bước mũi");
                    ui.add(
                        egui::DragValue::new(&mut self.plan.pitch)
                            .speed(0.05)
                            .range(0.05..=50.0)
                            .suffix(" mm"),
                    );
                    ui.end_row();
                }
                if self.plan.mode == Mode::Zigzag {
                    ui.label("Bề rộng");
                    ui.add(
                        egui::DragValue::new(&mut self.plan.width)
                            .speed(0.1)
                            .range(0.1..=50.)
                            .suffix(" mm"),
                    );
                    ui.end_row();
                }
            });
        if self.plan.mode != Mode::ByCount {
            ui.checkbox(&mut self.plan.corners, "Giữ góc gấp từ 30°");
        }
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.plan.start_lock, "Lại mũi đầu");
            ui.checkbox(&mut self.plan.end_lock, "Lại mũi cuối");
        });
        if primary(
            ui,
            if all {
                "Tạo mũi cho các đường hiện"
            } else {
                "Tạo mũi cho đường này"
            },
            ui.available_width(),
        )
        .clicked()
        {
            self.generate_stitches(all);
        }
        ui.checkbox(&mut self.auto_stitch, "Tự tạo mũi khi vẽ");
    }
}
pub(super) fn has_extension(path: &Path, ext: &str) -> bool {
    path.extension()
        .is_some_and(|v| v.eq_ignore_ascii_case(ext))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn playback_stops_exactly_at_last_point() {
        let mut playback = Playback::default();
        playback.toggle(5);
        playback.advance(0.2, 5);
        assert_eq!(playback.pos, 5.);
        assert!(!playback.playing);
        playback.toggle(5);
        assert_eq!(playback.pos, 0.);
        playback.advance(0.1, 0);
        assert!(!playback.active);
    }
    #[test]
    fn old_documents_default_to_safe_limits() {
        let d: Document = serde_json::from_str(r#"{"name":"old","entities":[]}"#).unwrap();
        assert_eq!(d.limits, [0.05, 12.7]);
    }
    #[test]
    fn connect_nearest_merges_reversed_paths_and_codes() {
        let mut ed = Editor::with_document(false, None);
        let mut d = Document::default();
        let id1 = d.add_entity(
            vec![Point::new(0., 0.), Point::new(10., 0.)],
            false,
            "Running",
        );
        d.entities[0].stitches = vec![Point::new(0., 0.), Point::new(10., 0.)];
        let id2 = d.add_entity(
            vec![Point::new(20., 5.), Point::new(10., 1.)],
            false,
            "Running",
        );
        d.entities[1].stitches = vec![Point::new(20., 5.), Point::new(10., 1.)];
        d.entities[1].codes.push(StitchCode {
            index: 0,
            kind: "Trim".into(),
            value: 0,
        });
        d.entities[1].codes.push(StitchCode {
            index: 1,
            kind: "Stop".into(),
            value: 0,
        });
        ed.doc = d;
        ed.select(Some(id1));
        ed.connect_nearest();
        assert_eq!(ed.doc.entities.len(), 1);
        let e = &ed.doc.entities[0];
        assert_eq!(e.id, id1);
        assert_ne!(e.id, id2);
        let expected = vec![
            Point::new(0., 0.),
            Point::new(10., 0.),
            Point::new(10., 1.),
            Point::new(20., 5.),
        ];
        assert_eq!(e.points, expected);
        assert_eq!(e.stitches, expected);
        assert!(e.codes.iter().any(|c| c.kind == "Stop" && c.index == 2));
        assert!(e.codes.iter().any(|c| c.kind == "Trim" && c.index == 3));
        assert_eq!(ed.undo.len(), 1);
    }
    #[test]
    fn close_self_appends_first_stitch() {
        let mut ed = Editor::with_document(false, None);
        let mut d = Document::default();
        let id = d.add_entity(
            vec![Point::new(0., 0.), Point::new(10., 0.), Point::new(10., 10.)],
            false,
            "Running",
        );
        d.entities[0].stitches = vec![
            Point::new(0., 0.),
            Point::new(10., 0.),
            Point::new(10., 10.),
        ];
        ed.doc = d;
        ed.select(Some(id));
        ed.close_self();
        let e = &ed.doc.entities[0];
        assert!(e.closed);
        assert_eq!(e.stitches.len(), 4);
        assert_eq!(e.stitches.last(), e.stitches.first());
    }
}
