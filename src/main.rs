#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[cfg(test)]
mod acceptance;
mod bil;
mod brother;
mod emb;
mod emb_write;
mod formats;
mod industrial;
mod join;
mod machine;
mod model;
mod panels;
mod print;
mod rom;
mod stitch;
mod tajima;
mod windows;
mod workbench;
use panels::{install_style, primary, MUTED, NAVY, TEAL};
use stitch::{Plan, Review};
use workbench::{has_extension, Playback, OPEN_TYPES};

use eframe::egui::{
    self, Align2, Color32, FontId, Key, PointerButton, Pos2, Rect, Sense, Stroke, Vec2,
};
use model::{Document, Point, ReferenceImage, StitchCode};
use std::{fs, path::PathBuf};

const BLUE: Color32 = Color32::from_rgb(38, 92, 172);
const INK: Color32 = Color32::from_rgb(35, 48, 65);

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Select,
    Join,
    Line,
    Polyline,
    Rectangle,
    Circle,
    Ellipse,
    Arc,
    Spline,
    Stitch,
    Feed,
    Measure,
    Vertex,
}
impl Tool {
    fn label(self) -> &'static str {
        match self {
            Self::Select => "Chọn",
            Self::Join => "Nối 2 điểm",
            Self::Line => "Đoạn thẳng",
            Self::Polyline => "Gấp khúc",
            Self::Rectangle => "Chữ nhật",
            Self::Circle => "Tròn",
            Self::Ellipse => "Elip",
            Self::Arc => "Cung",
            Self::Spline => "Đường cong",
            Self::Stitch => "Mũi tay",
            Self::Feed => "Chạy không",
            Self::Measure => "Đo",
            Self::Vertex => "Sửa đỉnh",
        }
    }
    fn hint(self) -> &'static str {
        match self {
            Self::Select => "Bấm chọn đường hoặc mũi. Lăn chuột để phóng to, giữ nút giữa để kéo.",
            Self::Join => "Bấm lần lượt hai đầu mút để nối. Chuột phải để chọn lại, Esc để thoát.",
            Self::Vertex => "Chọn đường rồi kéo một đỉnh hoặc sửa tọa độ trong bảng bên phải.",
            Self::Polyline | Self::Spline | Self::Stitch | Self::Feed => {
                "Bấm để thêm điểm. Enter hoặc chuột phải để kết thúc. Esc để hủy."
            }
            Self::Arc => "Chọn điểm đầu, một điểm trên cung và điểm cuối.",
            Self::Circle => "Chọn tâm rồi chọn một điểm trên đường tròn.",
            Self::Measure => "Chọn hai điểm để đo khoảng cách.",
            _ => "Chọn hai điểm. Esc để hủy.",
        }
    }
}

#[derive(Clone, Copy)]
enum Action {
    New,
    Open,
    Merge,
    Drop,
    Dst,
    ExportEmb,
    ExportSew,
    WriteMedia,
    OpenRom,
    DesignInfo,
    PrintPreview,
    CloseDoc,
    Save,
    SaveAs,
    Dxf,
    Csv,
    Image,
    Undo,
    Redo,
    Quit,
    Demo,
}

struct Editor {
    doc: Document,
    saved: Document,
    path: Option<PathBuf>,
    undo: Vec<Document>,
    redo: Vec<Document>,
    selected: Option<u64>,
    selected_stitch: usize,
    scroll_to_stitch: bool,
    tool: Tool,
    join_from: Option<join::Endpoint>,
    draft: Vec<Point>,
    zoom: f32,
    center: Point,
    pan: Vec2,
    fit_pending: bool,
    grid: bool,
    snap: bool,
    grid_step: f64,
    show_stitches: bool,
    show_sequence: bool,
    plan: Plan,
    auto_stitch: bool,
    playback: Playback,
    checked: Option<Review>,
    replace: Option<bool>,
    dst_confirm: bool,
    offline_export: Option<Action>,
    inspector: Option<(String, industrial::Trace)>,
    sew_center: bool,
    frame_limits: [f64; 2],
    vertex: usize,
    drag_vertex: Option<usize>,
    dropped: Option<PathBuf>,
    relative: bool,
    show_outlines: bool,
    show_links: bool,
    input_open: bool,
    input_xy: [f64; 2],
    input_relative: bool,
    fit_frame: bool,
    clipboard: Option<model::Entity>,
    transform: [f64; 4],
    preserve_pitch: bool,
    generator: bool,
    gen_kind: usize,
    gen_size: [f64; 2],
    gen_count: usize,
    frame_dialog: bool,
    frame_area: [f64; 2],
    frame_machine: String,
    frame_center: Point,
    frame_max: usize,
    machine_catalog: machine::Catalog,
    machine_search: String,
    design_info: bool,
    print_preview: bool,
    print_setup: print::PageSetup,
    media_confirm: bool,
    rom_info: Option<rom::RomInfo>,
    about: bool,
    status: String,
    error: Option<String>,
    pending: Option<Action>,
    confirm: Option<Action>,
    action: Option<Action>,
    texture: Option<egui::TextureHandle>,
    image_reload: bool,
    code_kind: String,
    code_value: i32,
    stitch_xy: [f64; 2],
    screenshot: Option<PathBuf>,
    screenshot_requested: bool,
    frames: usize,
    allow_close: bool,
}

impl Editor {
    fn new(cc: &eframe::CreationContext<'_>, screenshot: Option<PathBuf>, demo: bool) -> Self {
        install_style(&cc.egui_ctx);
        Self::with_document(demo, screenshot)
    }
    fn with_document(demo: bool, screenshot: Option<PathBuf>) -> Self {
        let doc = if demo {
            sample_document()
        } else {
            Document::new("Mẫu chưa đặt tên")
        };
        let mut app = Self {
            saved: doc.clone(),
            doc,
            path: None,
            undo: vec![],
            redo: vec![],
            selected: if demo { Some(2) } else { None },
            selected_stitch: 0,
            scroll_to_stitch: true,
            tool: Tool::Select,
            join_from: None,
            draft: vec![],
            zoom: 3.0,
            center: Point::new(0., 0.),
            pan: Vec2::ZERO,
            fit_pending: true,
            grid: true,
            snap: true,
            grid_step: 5.,
            show_stitches: true,
            show_sequence: true,
            plan: Plan::default(),
            auto_stitch: true,
            playback: Playback::default(),
            checked: None,
            replace: None,
            dst_confirm: false,
            offline_export: None,
            inspector: None,
            sew_center: true,
            frame_limits: [0.05, 12.7],
            vertex: 0,
            drag_vertex: None,
            dropped: None,
            relative: false,
            show_outlines: true,
            show_links: false,
            input_open: false,
            input_xy: [0., 0.],
            input_relative: false,
            fit_frame: false,
            clipboard: None,
            transform: [0., 0., 100., 0.],
            preserve_pitch: true,
            generator: false,
            gen_kind: 0,
            gen_size: [80., 60.],
            gen_count: 6,
            frame_dialog: false,
            frame_area: [300., 200.],
            frame_machine: "Tùy chỉnh".into(),
            frame_center: Point::default(),
            frame_max: 0,
            machine_catalog: machine::Catalog::installed(),
            machine_search: String::new(),
            design_info: false,
            print_preview: false,
            print_setup: print::PageSetup::default(),
            media_confirm: false,
            rom_info: None,
            about: false,
            status: "Sẵn sàng. Kéo tệp vào vùng vẽ để mở mẫu.".into(),
            error: None,
            pending: None,
            confirm: None,
            action: None,
            texture: None,
            image_reload: true,
            code_kind: "Stop".into(),
            code_value: 0,
            stitch_xy: [0., 0.],
            screenshot,
            screenshot_requested: false,
            frames: 0,
            allow_close: false,
        };
        app.sync_stitch();
        app
    }
    fn dirty(&self) -> bool {
        self.doc != self.saved
    }
    fn remember(&mut self) {
        self.join_from = None;
        self.playback.stop();
        self.undo.push(self.doc.clone());
        self.redo.clear();
        let mut bytes = 0usize;
        let mut keep = 0;
        for d in self.undo.iter().rev() {
            bytes = bytes.saturating_add(document_bytes(d));
            if keep > 0 && (keep >= 50 || bytes > 128 * 1024 * 1024) {
                break;
            }
            keep += 1;
        }
        if keep < self.undo.len() {
            self.undo.drain(0..self.undo.len() - keep);
        }
    }
    fn set_tool(&mut self, t: Tool) {
        if t == Tool::Join {
            self.playback.stop();
        }
        self.join_from = None;
        self.tool = t;
        self.drag_vertex = None;
        self.status = t.hint().to_owned();
        self.draft.clear();
    }
    fn select(&mut self, id: Option<u64>) {
        self.join_from = None;
        self.scroll_to_stitch = true;
        self.selected = id;
        self.vertex = 0;
        self.drag_vertex = None;
        if let Some(v) = self
            .selected_index()
            .and_then(|i| self.doc.entities[i].plan)
        {
            self.plan = v;
        }
        self.selected_stitch = 0;
        self.sync_stitch();
    }
    fn selected_index(&self) -> Option<usize> {
        self.selected
            .and_then(|id| self.doc.entities.iter().position(|e| e.id == id))
    }
    fn sync_stitch(&mut self) {
        let index = self.selected_index();
        let count = index
            .map(|i| self.doc.entities[i].stitches.len())
            .unwrap_or(0);
        self.selected_stitch = self.selected_stitch.min(count.saturating_sub(1));
        self.stitch_xy = index
            .and_then(|i| self.doc.entities[i].stitches.get(self.selected_stitch))
            .map(|p| [p.x, p.y])
            .unwrap_or([0., 0.]);
    }
    fn reset(&mut self, doc: Document, path: Option<PathBuf>) {
        self.playback.stop();
        self.tool = Tool::Select;
        self.fit_frame = false;
        self.plan = Plan::default();
        self.doc = doc;
        self.saved = self.doc.clone();
        self.path = path;
        self.undo.clear();
        self.redo.clear();
        self.select(None);
        self.draft.clear();
        self.fit_pending = true;
        self.image_reload = true;
        self.allow_close = false;
        self.status = "Bản vẽ đã sẵn sàng.".into();
    }
    fn save(&mut self, choose: bool) -> bool {
        let path = if choose || self.path.is_none() {
            rfd::FileDialog::new()
                .add_filter("Thiết kế mẫu may", &["psdesign"])
                .set_file_name("mau-may.psdesign")
                .save_file()
        } else {
            self.path.clone()
        };
        let Some(mut path) = path else { return false };
        if !path
            .extension()
            .and_then(|v| v.to_str())
            .map(|v| v.eq_ignore_ascii_case("psdesign"))
            .unwrap_or(false)
        {
            if path.extension().is_some() {
                self.error = Some("Để giữ dữ liệu gốc, hãy lưu với đuôi .psdesign.".into());
                return false;
            }
            path.set_extension("psdesign");
            if path.exists() {
                self.error = Some(
                    "Tệp đã có. Hãy chọn tên đầy đủ có đuôi .psdesign để xác nhận ghi đè.".into(),
                );
                return false;
            }
        }
        match formats::save_document(&self.doc, &path) {
            Ok(()) => {
                self.saved = self.doc.clone();
                self.path = Some(path);
                self.status = "Đã lưu thiết kế.".into();
                true
            }
            Err(e) => {
                self.error = Some(e);
                false
            }
        }
    }
    fn execute(&mut self, a: Action, ctx: &egui::Context) {
        match a {
            Action::New => self.reset(Document::new("Mẫu chưa đặt tên"), None),
            Action::Demo => self.reset(sample_document(), None),
            Action::Open | Action::Merge => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Mẫu may và bản vẽ", OPEN_TYPES)
                    .add_filter("Brother EMB và ảnh Wilcom EMB", &["emb"])
                    .add_filter("Thiết kế mẫu may", &["psdesign"])
                    .add_filter("Đường may", &["dst", "dsb", "dsz"])
                    .add_filter("Bản vẽ DXF", &["dxf"])
                    .add_filter("Xem SEW công nghiệp", &["sew"])
                    .add_filter("ROM máy", &["bin", "rom"])
                    .pick_file()
                {
                    self.read_path(path, matches!(a, Action::Merge));
                }
            }
            Action::Drop => {
                if let Some(path) = self.dropped.take() {
                    self.read_path(path, false);
                }
            }
            Action::Dst => {
                self.dst_confirm = true;
                self.playback.stop();
            }
            Action::ExportEmb | Action::ExportSew => {
                self.playback.stop();
                self.offline_export = Some(a);
            }
            Action::Save => {
                self.save(false);
            }
            Action::SaveAs => {
                self.save(true);
            }
            Action::Dxf => {
                if self.doc.entities.is_empty() {
                    self.error = Some("Hãy vẽ hoặc nhập dữ liệu trước khi xuất DXF.".into());
                } else if let Some(p) = rfd::FileDialog::new()
                    .add_filter("Bản vẽ DXF", &["dxf"])
                    .set_file_name("design.dxf")
                    .save_file()
                {
                    if !has_extension(&p, "dxf") {
                        self.error = Some("Hãy chọn tên có đuôi .dxf.".into());
                        return;
                    }
                    match formats::write_dxf(&self.doc, &p) {
                        Ok(()) => self.status = "Đã xuất DXF.".into(),
                        Err(e) => self.error = Some(e),
                    }
                }
            }
            Action::Csv => {
                if let Some(p) = rfd::FileDialog::new()
                    .add_filter("Tọa độ mũi", &["csv"])
                    .set_file_name("stitches.csv")
                    .save_file()
                {
                    if !has_extension(&p, "csv") {
                        self.error = Some("Hãy chọn tên có đuôi .csv.".into());
                        return;
                    }
                    let mut out = String::from("object,sequence,type,x_mm,y_mm,code,value\r\n");
                    for e in &self.doc.entities {
                        let pts = if e.kind == "Feed" {
                            &e.points
                        } else {
                            &e.stitches
                        };
                        let mut sorted: Vec<_> = e.codes.iter().collect();
                        sorted.sort_by_key(|v| v.index);
                        let mut codes = sorted.into_iter().peekable();
                        for (i, p) in pts.iter().enumerate() {
                            if codes.peek().is_none_or(|c| c.index != i) {
                                out.push_str(&format!(
                                    "{},{},{},{:.6},{:.6},,\r\n",
                                    e.id,
                                    i + 1,
                                    csv_cell(&e.kind),
                                    p.x,
                                    p.y
                                ));
                            } else {
                                while let Some(c) = codes.next_if(|c| c.index == i) {
                                    out.push_str(&format!(
                                        "{},{},{},{:.6},{:.6},{},{}\r\n",
                                        e.id,
                                        i + 1,
                                        csv_cell(&e.kind),
                                        p.x,
                                        p.y,
                                        csv_cell(&c.kind),
                                        c.value
                                    ));
                                }
                            }
                        }
                    }
                    if out.lines().count() <= 1 {
                        self.error = Some("Chưa có mũi hoặc bước chạy không để xuất bảng.".into());
                        return;
                    }
                    match formats::atomic_write(&p, out.as_bytes()) {
                        Ok(()) => self.status = "Đã xuất bảng tọa độ.".into(),
                        Err(e) => self.error = Some(e.to_string()),
                    }
                }
            }
            Action::Image => {
                if let Some(p) = rfd::FileDialog::new()
                    .add_filter("Ảnh tham chiếu", &["png", "jpg", "jpeg", "bmp", "gif"])
                    .pick_file()
                {
                    match fs::metadata(&p).and_then(|m| {
                        if m.len() > 64 * 1024 * 1024 {
                            Err(std::io::Error::other("Ảnh lớn hơn 64 MB."))
                        } else {
                            fs::read(&p)
                        }
                    }) {
                        Ok(bytes) => match decode_image(&bytes) {
                            Ok(img) => {
                                self.remember();
                                self.doc.reference_image = Some(ReferenceImage {
                                    bytes,
                                    origin: Point::new(
                                        -75.,
                                        75. * img.size[1] as f64 / img.size[0] as f64,
                                    ),
                                    width: 150.,
                                    opacity: 0.35,
                                    visible: true,
                                });
                                self.image_reload = true;
                                self.status = "Đã đặt ảnh tham chiếu.".into();
                            }
                            Err(e) => self.error = Some(e),
                        },
                        Err(e) => self.error = Some(e.to_string()),
                    }
                }
            }
            Action::CloseDoc => {
                self.reset(Document::new("Mẫu chưa đặt tên"), None);
            }
            Action::DesignInfo => {
                self.playback.stop();
                self.design_info = true;
            }
            Action::PrintPreview => {
                self.playback.stop();
                self.print_preview = true;
            }
            Action::WriteMedia => {
                self.playback.stop();
                self.media_confirm = true;
            }
            Action::OpenRom => {
                if let Some(p) = rfd::FileDialog::new()
                    .add_filter("ROM máy Brother", &["bin", "rom"])
                    .pick_file()
                {
                    match rom::load(&p) {
                        Ok(info) => {
                            self.rom_info = Some(info);
                            self.status = "Đã đọc thông tin ROM. Chỉ xem, không ghi đè lên bản vẽ.".into();
                        }
                        Err(e) => self.error = Some(e),
                    }
                }
            }
            Action::Undo => {
                self.join_from = None;
                self.playback.stop();
                self.draft.clear();
                if let Some(d) = self.undo.pop() {
                    self.redo.push(self.doc.clone());
                    self.doc = d;
                    self.select(None);
                    if self.tool == Tool::Join {
                        self.status = "Đã hoàn tác. Chọn hai đầu mút để nối, Esc để thoát.".into();
                    }
                    self.image_reload = true;
                }
            }
            Action::Redo => {
                self.join_from = None;
                self.playback.stop();
                self.draft.clear();
                if let Some(d) = self.redo.pop() {
                    self.undo.push(self.doc.clone());
                    self.doc = d;
                    self.select(None);
                    if self.tool == Tool::Join {
                        self.status = "Đã làm lại. Chọn hai đầu mút để nối, Esc để thoát.".into();
                    }
                    self.image_reload = true;
                }
            }
            Action::Quit => {
                self.allow_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
    fn request(&mut self, a: Action, ctx: &egui::Context) {
        if matches!(
            a,
            Action::New
            | Action::Open
            | Action::Drop
            | Action::Quit
            | Action::Demo
            | Action::CloseDoc
        ) && self.dirty()
        {
            self.confirm = Some(a);
        } else {
            self.execute(a, ctx);
        }
    }
    fn delete(&mut self) {
        if let Some(i) = self.selected_index() {
            self.remember();
            self.doc.entities.remove(i);
            self.select(None);
            self.status = "Đã xóa đường đã chọn.".into();
        }
    }
    fn duplicate(&mut self) {
        if let Some(i) = self.selected_index() {
            self.remember();
            let mut e = self.doc.entities[i].clone();
            e.entry = None;
            e.id = self.doc.allocate_entity_id();
            e.name = format!("{} (bản sao)", e.name);
            for p in e.points.iter_mut().chain(e.stitches.iter_mut()) {
                p.x += 5.;
                p.y -= 5.;
            }
            let id = e.id;
            self.doc.entities.insert(i + 1, e);
            self.select(Some(id));
        }
    }
    fn copy_selected(&mut self, cut: bool) {
        if let Some(i) = self.selected_index() {
            self.clipboard = Some(self.doc.entities[i].clone());
            if cut {
                self.delete();
            }
            self.status = "Đã sao chép đường trong ứng dụng.".into();
        }
    }
    fn paste(&mut self) {
        if let Some(mut e) = self.clipboard.clone() {
            e.entry = None;
            self.remember();
            e.id = self.doc.allocate_entity_id();
            let id = e.id;
            for p in e.points.iter_mut().chain(e.stitches.iter_mut()) {
                p.x += 5.;
                p.y -= 5.;
            }
            self.doc.entities.push(e);
            self.select(Some(id));
        }
    }

    fn reverse(&mut self) {
        if let Some(i) = self.selected_index() {
            self.remember();
            let e = &mut self.doc.entities[i];
            if e.closed && e.points.len() > 1 {
                e.points[1..].reverse();
            } else {
                e.points.reverse();
            }
            if let Some(plan) = &mut e.plan {
                std::mem::swap(&mut plan.start_lock, &mut plan.end_lock);
            }
            e.stitches.reverse();
            e.entry = None;
            let n = e.stitches.len();
            for c in &mut e.codes {
                if c.index < n {
                    c.index = n - 1 - c.index;
                }
            }
            self.sync_stitch();
        }
    }
    fn move_sequence(&mut self, delta: isize) {
        if let Some(i) = self.selected_index() {
            let j = (i as isize + delta).clamp(0, self.doc.entities.len() as isize - 1) as usize;
            if i != j {
                self.remember();
                self.doc.entities.swap(i, j);
            }
        }
    }
    fn transform_selected(&mut self, mode: usize) {
        if let Some(i) = self.selected_index() {
            let mut candidate = self.doc.entities[i].clone();
            let e = &mut candidate;
            e.entry = None;
            let Some((lo, hi)) = model::bounds(e.points.iter().chain(e.stitches.iter()).copied())
            else {
                return;
            };
            let center = Point::new((lo.x + hi.x) / 2., (lo.y + hi.y) / 2.);
            let angle = self.transform[3].to_radians();
            let scale = (self.transform[2] / 100.).clamp(0.001, 1000.);
            for p in e.points.iter_mut().chain(e.stitches.iter_mut()) {
                match mode {
                    0 => {
                        p.x += self.transform[0];
                        p.y += self.transform[1];
                    }
                    1 => {
                        p.x = center.x + (p.x - center.x) * scale;
                        p.y = center.y + (p.y - center.y) * scale;
                    }
                    2 => {
                        let x = p.x - center.x;
                        let y = p.y - center.y;
                        p.x = center.x + x * angle.cos() - y * angle.sin();
                        p.y = center.y + x * angle.sin() + y * angle.cos();
                    }
                    3 => p.x = 2. * center.x - p.x,
                    4 => p.y = 2. * center.y - p.y,
                    _ => {}
                }
            }
            if mode == 1
                && self.preserve_pitch
                && e.kind != "Feed"
                && e.kind != "Stitch"
                && !e.stitches.is_empty()
            {
                if !e.codes.is_empty() || e.plan.is_none() {
                    self.error=Some("Đường có mã hoặc mũi chỉnh tay. Bỏ chọn giữ bước mũi để đổi kích thước mà vẫn giữ điểm kim.".into());
                    return;
                }
                let plan = e.plan.unwrap();
                match plan.generate(&e.points, e.closed) {
                    Ok(v) => e.stitches = v,
                    Err(msg) => {
                        self.error = Some(msg);
                        return;
                    }
                }
            } else if mode == 1 && !e.stitches.is_empty() {
                e.plan = None;
            }
            if e.points
                .iter()
                .chain(&e.stitches)
                .any(|p| !p.is_finite() || p.x.abs() > 1e7 || p.y.abs() > 1e7)
            {
                self.error = Some("Tọa độ sau biến đổi quá lớn.".into());
                return;
            }
            self.remember();
            self.doc.entities[i] = candidate;
            self.sync_stitch();
        }
    }
    fn add_shape(&mut self, points: Vec<Point>, closed: bool, kind: &str) {
        if points.len() < 2
            || model::polyline_length(&points, closed) < 1e-8
            || (closed && points.len() < 3)
        {
            self.error = Some("Hãy chọn các điểm khác nhau để tạo đường vẽ.".into());
            return;
        }
        let manual = kind == "Stitch";
        let plan = (self.auto_stitch && !manual && kind != "Feed").then_some(self.plan);
        let stitches = if manual {
            points.clone()
        } else if let Some(plan) = plan {
            match plan.generate(&points, closed) {
                Ok(s) => s,
                Err(msg) => {
                    self.error = Some(msg);
                    return;
                }
            }
        } else {
            vec![]
        };
        self.remember();
        let id = self
            .doc
            .add_entity(if manual { vec![] } else { points }, closed, kind);
        let e = self.doc.entities.last_mut().unwrap();
        e.name = format!("{} {id}", panels::kind_label(kind));
        e.stitches = stitches;
        e.plan = plan;
        if kind == "Feed" {
            e.color = [105, 127, 149];
        }
        self.select(Some(id));
        self.status = format!("Đã thêm {}. {}", panels::kind_label(kind), self.tool.hint());
    }
    fn finish_draft(&mut self) {
        if !matches!(
            self.tool,
            Tool::Polyline | Tool::Spline | Tool::Stitch | Tool::Feed
        ) || self.draft.len() < 2
        {
            return;
        }
        let pts = std::mem::take(&mut self.draft);
        let points = if self.tool == Tool::Spline {
            spline(&pts)
        } else {
            pts
        };
        self.add_shape(
            points,
            false,
            match self.tool {
                Tool::Stitch => "Stitch",
                Tool::Feed => "Feed",
                Tool::Spline => "Spline",
                _ => "Polyline",
            },
        );
    }

    fn open_frame(&mut self) {
        self.frame_area = self.doc.area;
        self.frame_limits = self.doc.limits;
        self.frame_machine = self.doc.machine.clone();
        self.frame_center = self.doc.frame_center;
        self.frame_max = self.doc.max_stitches;
        self.machine_search.clear();
        self.frame_dialog = true;
    }

    fn world(&self, p: Pos2, rect: Rect) -> Point {
        Point::new(
            self.center.x + ((p.x - rect.center().x - self.pan.x) / self.zoom) as f64,
            self.center.y - ((p.y - rect.center().y - self.pan.y) / self.zoom) as f64,
        )
    }
    fn screen(&self, p: Point, rect: Rect) -> Pos2 {
        rect.center()
            + self.pan
            + Vec2::new(
                ((p.x - self.center.x) * self.zoom as f64) as f32,
                (-(p.y - self.center.y) * self.zoom as f64) as f32,
            )
    }
    fn snapped(&self, p: Point) -> Point {
        if self.snap {
            Point::new(
                (p.x / self.grid_step).round() * self.grid_step,
                (p.y / self.grid_step).round() * self.grid_step,
            )
        } else {
            p
        }
    }
    fn fit(&mut self, rect: Rect) {
        let reference = self
            .doc
            .reference_image
            .as_ref()
            .zip(self.texture.as_ref())
            .filter(|(r, _)| r.visible)
            .map(|(r, t)| {
                let h = r.width * t.size()[1] as f64 / t.size()[0] as f64;
                (
                    Point::new(r.origin.x, r.origin.y - h),
                    Point::new(r.origin.x + r.width, r.origin.y),
                )
            });
        let (a, b) = if self.fit_frame {
            None
        } else {
            self.doc.bounds().or(reference)
        }
        .unwrap_or_else(|| self.doc.frame_bounds());
        self.center = Point::new((a.x + b.x) / 2., (a.y + b.y) / 2.);
        self.pan = Vec2::ZERO;
        self.zoom = ((rect.width() - 100.).max(50.) / (b.x - a.x).max(30.) as f32)
            .min((rect.height() - 100.).max(50.) / (b.y - a.y).max(30.) as f32)
            .clamp(0.05, 80.);
        self.fit_pending = false;
    }
    fn canvas(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(Color32::from_rgb(232, 237, 244)))
            .show(ctx, |ui| {
                if self.blocked() {
                    ui.disable();
                }
                let (rect, response) =
                    ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
                if self.fit_pending {
                    self.fit(rect);
                }
                if response.hovered() {
                    let scroll = ctx.input(|i| i.smooth_scroll_delta.y);
                    if scroll != 0. {
                        let pointer = ctx
                            .input(|i| i.pointer.hover_pos())
                            .unwrap_or(rect.center());
                        let before = self.world(pointer, rect);
                        self.zoom = (self.zoom * (scroll * 0.002).exp()).clamp(0.05, 100.);
                        let after = self.screen(before, rect);
                        self.pan += pointer - after;
                    }
                    if ctx.input(|i| i.pointer.button_down(PointerButton::Middle)) {
                        self.pan += ctx.input(|i| i.pointer.delta());
                    }
                }
                let painter = ui.painter_at(rect);
                let (lo, hi) = self.doc.frame_bounds();
                let frame = Rect::from_two_pos(self.screen(lo, rect), self.screen(hi, rect));
                painter.rect_filled(frame, 0., Color32::WHITE);
                painter.rect_stroke(
                    frame,
                    0.,
                    Stroke::new(1.0_f32, Color32::from_rgb(182, 196, 214)),
                    egui::StrokeKind::Inside,
                );
                if let (Some(r), Some(texture)) = (&self.doc.reference_image, &self.texture) {
                    if r.visible {
                        let height = r.width * texture.size()[1] as f64 / texture.size()[0] as f64;
                        let image_rect = Rect::from_two_pos(
                            self.screen(r.origin, rect),
                            self.screen(
                                Point::new(r.origin.x + r.width, r.origin.y - height),
                                rect,
                            ),
                        );
                        painter.image(
                            texture.id(),
                            image_rect,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
                            Color32::WHITE.gamma_multiply(r.opacity),
                        );
                    }
                }
                if self.grid {
                    let lo = self.world(rect.left_bottom(), rect);
                    let hi = self.world(rect.right_top(), rect);
                    let mut step = self.grid_step;
                    while step * (self.zoom as f64) < 12.0 {
                        step *= 2.;
                    }
                    let nx = ((hi.x - lo.x) / step).ceil() as usize;
                    let ny = ((hi.y - lo.y) / step).ceil() as usize;
                    let color = Color32::from_rgb(226, 232, 240);
                    for i in 0..nx.min(300) + 1 {
                        let x = (lo.x / step).floor() * step + i as f64 * step;
                        let a = self.screen(Point::new(x, lo.y), rect);
                        let b = self.screen(Point::new(x, hi.y), rect);
                        painter.line_segment([a, b], Stroke::new(0.5_f32, color));
                    }
                    for i in 0..ny.min(300) + 1 {
                        let y = (lo.y / step).floor() * step + i as f64 * step;
                        painter.line_segment(
                            [
                                self.screen(Point::new(lo.x, y), rect),
                                self.screen(Point::new(hi.x, y), rect),
                            ],
                            Stroke::new(0.5_f32, color),
                        );
                    }
                }
                let origin = self.screen(Point::new(0., 0.), rect);
                painter.line_segment(
                    [
                        Pos2::new(origin.x - 7., origin.y),
                        Pos2::new(origin.x + 7., origin.y),
                    ],
                    Stroke::new(1.0_f32, Color32::from_gray(170)),
                );
                painter.line_segment(
                    [
                        Pos2::new(origin.x, origin.y - 7.),
                        Pos2::new(origin.x, origin.y + 7.),
                    ],
                    Stroke::new(1.0_f32, Color32::from_gray(170)),
                );
                let mut remaining = if self.playback.active {
                    self.playback.pos as usize
                } else {
                    usize::MAX
                };
                let mut last = None;
                let mut cursor = None;
                for e in self.doc.entities.iter().filter(|e| e.visible) {
                    let selected = self.selected == Some(e.id);
                    let color = Color32::from_rgb(e.color[0], e.color[1], e.color[2]);
                    let feed = e.kind == "Feed";
                    let shown = remaining.min(e.stitches.len());
                    remaining = remaining.saturating_sub(shown);
                    if self.show_outlines && !self.playback.active && !feed {
                        draw_path(
                            &painter,
                            &e.points,
                            e.closed,
                            if selected { 2.0 } else { 1.45 },
                            if e.stitches.is_empty() || !self.show_stitches {
                                color
                            } else {
                                color.gamma_multiply(0.63)
                            },
                            |p| self.screen(p, rect),
                        );
                    }
                    if feed && (!self.playback.active || remaining > 0) {
                        for pair in e.points.windows(2) {
                            dashes(
                                &painter,
                                self.screen(pair[0], rect),
                                self.screen(pair[1], rect),
                                MUTED,
                            );
                        }
                        last = e.points.last().copied();
                    }
                    if (self.show_stitches || self.playback.active) && shown > 0 {
                        let pts = &e.stitches[..shown];
                        if self.show_links {
                            if let Some(prev) = last {
                                dashes(
                                    &painter,
                                    self.screen(prev, rect),
                                    self.screen(pts[0], rect),
                                    Color32::from_rgb(191, 139, 84),
                                );
                            }
                        }
                        last = pts.last().copied();
                        cursor = last;
                        draw_path(
                            &painter,
                            pts,
                            false,
                            if selected || self.playback.active {
                                1.9
                            } else {
                                1.15
                            },
                            color,
                            |p| self.screen(p, rect),
                        );
                        for (i, p) in pts.iter().enumerate() {
                            let pos = self.screen(*p, rect);
                            let outside = !self.doc.contains(*p);
                            let bad = if i == 0 {
                                false
                            } else {
                                let len = p.distance(pts[i - 1]);
                                len + 1e-8 < self.doc.limits[0] || len > self.doc.limits[1] + 1e-8
                            };
                            if bad {
                                painter.line_segment(
                                    [self.screen(pts[i - 1], rect), pos],
                                    Stroke::new(2.3_f32, Color32::from_rgb(202, 55, 32)),
                                );
                            }
                            if (outside || bad || pts.len() < 20000) && rect.contains(pos) {
                                painter.circle_filled(
                                    pos,
                                    if selected { 2.15 } else { 1.7 },
                                    if outside || bad {
                                        Color32::from_rgb(202, 55, 32)
                                    } else {
                                        color
                                    },
                                );
                            }
                        }
                    }
                    if selected && !self.playback.active {
                        if self.tool == Tool::Vertex && self.show_outlines {
                            for (j, p) in e.points.iter().enumerate() {
                                let pos = self.screen(*p, rect);
                                if !rect.contains(pos) {
                                    continue;
                                }
                                let r = Rect::from_center_size(
                                    pos,
                                    Vec2::splat(if j == self.vertex { 8. } else { 5. }),
                                );
                                painter.rect_filled(
                                    r,
                                    1.,
                                    if j == self.vertex {
                                        BLUE
                                    } else {
                                        Color32::WHITE
                                    },
                                );
                                painter.rect_stroke(
                                    r,
                                    1.,
                                    Stroke::new(1.0_f32, BLUE),
                                    egui::StrokeKind::Inside,
                                );
                            }
                        }
                        if self.show_stitches && self.tool != Tool::Join {
                            if let Some(p) = e.stitches.get(self.selected_stitch) {
                                let pos = self.screen(*p, rect);
                                painter.circle_stroke(
                                    pos,
                                    6.,
                                    Stroke::new(2.0_f32, Color32::from_rgb(229, 125, 26)),
                                );
                            }
                        }
                    }
                }
                if self.playback.active {
                    if let Some(p) = cursor {
                        let pos = self.screen(p, rect);
                        painter.circle_filled(pos, 5., Color32::from_rgb(226, 115, 28));
                        painter.circle_stroke(pos, 8., Stroke::new(1.5_f32, NAVY));
                    }
                }
                if self.tool == Tool::Vertex && !self.blocked() {
                    if response.drag_started_by(PointerButton::Primary) {
                        if let Some(pos) = ctx.input(|i| i.pointer.press_origin()) {
                            self.drag_vertex = self.selected_index().and_then(|i| {
                                self.doc.entities[i]
                                    .points
                                    .iter()
                                    .enumerate()
                                    .map(|(j, &p)| (j, self.screen(p, rect).distance(pos)))
                                    .filter(|&(_, d)| d < 10.)
                                    .min_by(|a, b| a.1.total_cmp(&b.1))
                                    .map(|(j, _)| j)
                            });
                        }
                    }
                    if let Some(k) = self.drag_vertex {
                        if let Some(pos) = response.interact_pointer_pos() {
                            let p = self.snapped(self.world(pos, rect));
                            let pos = self.screen(p, rect);
                            painter.circle_filled(pos, 5., TEAL);
                            if response.drag_stopped_by(PointerButton::Primary) {
                                self.drag_vertex = None;
                                if rect.contains(pos) {
                                    self.change_vertex(k, Some(p), false);
                                }
                            }
                        }
                        if response.drag_stopped() {
                            self.drag_vertex = None;
                        }
                    }
                }
                let raw_pointer = response.hover_pos().map(|p| self.world(p, rect));
                let pointer = if self.tool == Tool::Join {
                    raw_pointer
                } else {
                    raw_pointer.map(|p| self.snapped(p))
                };
                if !self.draft.is_empty() {
                    let mut pts = self.draft.clone();
                    if let Some(p) = pointer {
                        pts.push(p);
                    }
                    let closed =
                        matches!(self.tool, Tool::Rectangle | Tool::Circle | Tool::Ellipse);
                    if pts.len() >= 2 {
                        pts = match self.tool {
                            Tool::Rectangle => model::rectangle(pts[0], *pts.last().unwrap()),
                            Tool::Circle => {
                                model::circle(pts[0], pts[0].distance(*pts.last().unwrap()), 100)
                            }
                            Tool::Ellipse => ellipse(pts[0], *pts.last().unwrap()),
                            Tool::Arc if pts.len() >= 3 => {
                                arc_through(pts[0], pts[1], pts[2]).unwrap_or(pts)
                            }
                            Tool::Spline => spline(&pts),
                            _ => pts,
                        };
                    }
                    draw_path(&painter, &pts, closed, 1.5, BLUE, |p| self.screen(p, rect));
                    for p in &self.draft {
                        painter.circle_filled(self.screen(*p, rect), 3.5, BLUE);
                    }
                }
                if self.doc.entities.is_empty()
                    && self.draft.is_empty()
                    && self.doc.reference_image.is_none()
                {
                    painter.text(
                        rect.center() - Vec2::new(0., 30.),
                        Align2::CENTER_CENTER,
                        "Tạo mẫu may mới",
                        FontId::proportional(23.),
                        INK,
                    );
                    painter.text(
                        rect.center() + Vec2::new(0., 3.),
                        Align2::CENTER_CENTER,
                        "Chọn công cụ vẽ hoặc kéo một tệp vào đây.",
                        FontId::proportional(13.),
                        Color32::from_gray(115),
                    );
                }
                if self.tool == Tool::Join {
                    self.draw_join(&painter, rect, response.hover_pos());
                } else {
                    painter.text(
                        rect.left_top() + Vec2::new(17., 15.),
                        Align2::LEFT_TOP,
                        format!(
                            "{}  ·  {}",
                            self.tool.label(),
                            if self.snap {
                                "Bắt điểm"
                            } else {
                                "Tự do"
                            }
                        ),
                        FontId::proportional(11.),
                        Color32::from_gray(100),
                    );
                }
                painter.text(
                    rect.right_bottom() - Vec2::new(15., 14.),
                    Align2::RIGHT_BOTTOM,
                    format!("Khung {} × {} mm", self.doc.area[0], self.doc.area[1]),
                    FontId::proportional(11.),
                    Color32::from_gray(110),
                );
                if let Some(p) = pointer {
                    painter.text(
                        rect.left_bottom() + Vec2::new(17., -14.),
                        Align2::LEFT_BOTTOM,
                        format!(
                            "X {:8.2}    Y {:8.2} mm     {:.0}%",
                            p.x,
                            p.y,
                            self.zoom / 3. * 100.
                        ),
                        FontId::monospace(11.),
                        Color32::from_gray(90),
                    );
                }
                if response.clicked_by(PointerButton::Primary) && !self.playback.active {
                    if let Some(p) = if matches!(self.tool, Tool::Select | Tool::Vertex) {
                        raw_pointer
                    } else {
                        pointer
                    } {
                        self.canvas_click(p, rect);
                    }
                }
                if response.clicked_by(PointerButton::Secondary) {
                    if self.tool == Tool::Join {
                        self.set_tool(Tool::Join);
                    } else {
                        self.finish_draft();
                    }
                }
            });
    }
    fn canvas_click(&mut self, p: Point, rect: Rect) {
        if self.tool == Tool::Join {
            self.join_click(self.screen(p, rect), rect);
            return;
        }
        if matches!(self.tool, Tool::Select | Tool::Vertex) {
            let pixel = self.screen(p, rect);
            let mut best = None;
            let mut distance = 10.0f32;
            for e in self.doc.entities.iter().filter(|e| e.visible) {
                if self.show_stitches && self.tool == Tool::Select {
                    for p in &e.stitches {
                        let d = pixel.distance(self.screen(*p, rect));
                        if d < distance {
                            distance = d;
                            best = Some(e.id);
                        }
                    }
                }
                if !self.show_stitches && e.points.is_empty() {
                    continue;
                }
                let points = if e.points.is_empty() || (!self.show_outlines && e.kind != "Feed") {
                    &e.stitches
                } else {
                    &e.points
                };
                for pair in points.windows(2) {
                    let d = distance_to_segment(
                        pixel,
                        self.screen(pair[0], rect),
                        self.screen(pair[1], rect),
                    );
                    if d < distance {
                        distance = d;
                        best = Some(e.id);
                    }
                }
                if e.closed && points.len() > 1 {
                    let d = distance_to_segment(
                        pixel,
                        self.screen(*points.last().unwrap(), rect),
                        self.screen(points[0], rect),
                    );
                    if d < distance {
                        distance = d;
                        best = Some(e.id);
                    }
                }
                if points.len() == 1 {
                    let d = pixel.distance(self.screen(points[0], rect));
                    if d < distance {
                        distance = d;
                        best = Some(e.id);
                    }
                }
            }
            self.select(best);
            if let Some(i) = self.selected_index() {
                let e = &self.doc.entities[i];
                let closest = |points: &[Point]| {
                    points
                        .iter()
                        .enumerate()
                        .map(|(k, &pt)| (k, self.screen(pt, rect).distance(pixel)))
                        .min_by(|a, b| a.1.total_cmp(&b.1))
                        .map(|(k, _)| k)
                        .unwrap_or(0)
                };
                (self.vertex, self.selected_stitch) = (closest(&e.points), closest(&e.stitches));
                self.sync_stitch();
                self.scroll_to_stitch = true;
            }
            return;
        }
        self.draft.push(p);
        if self.tool == Tool::Arc {
            if self.draft.len() == 3 {
                let pts = std::mem::take(&mut self.draft);
                match arc_through(pts[0], pts[1], pts[2]) {
                    Some(p) => self.add_shape(p, false, "Arc"),
                    None => {
                        self.error = Some("Hãy chọn ba điểm không thẳng hàng để vẽ cung.".into())
                    }
                }
            }
            return;
        }
        if matches!(
            self.tool,
            Tool::Polyline | Tool::Spline | Tool::Stitch | Tool::Feed
        ) {
            return;
        }
        if self.draft.len() == 2 {
            let a = self.draft[0];
            let b = self.draft[1];
            self.draft.clear();
            match self.tool {
                Tool::Measure => {
                    self.status = format!(
                        "Khoảng cách {:.3} mm  ·  ΔX {:.3}  ·  ΔY {:.3}",
                        a.distance(b),
                        b.x - a.x,
                        b.y - a.y
                    )
                }
                Tool::Rectangle => self.add_shape(model::rectangle(a, b), true, "Rectangle"),
                Tool::Circle => {
                    self.add_shape(model::circle(a, a.distance(b), 128), true, "Circle")
                }
                Tool::Ellipse => self.add_shape(ellipse(a, b), true, "Ellipse"),
                _ => self.add_shape(vec![a, b], false, "Line"),
            }
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input()
            || self.blocked()
            || self.input_open
            || self.generator
            || self.frame_dialog
            || self.about
        {
            return;
        }
        ctx.input(|i| {
            if i.modifiers.command {
                if i.key_pressed(Key::C) || i.events.iter().any(|e| matches!(e, egui::Event::Copy))
                {
                    self.copy_selected(false);
                }
                if i.key_pressed(Key::X) || i.events.iter().any(|e| matches!(e, egui::Event::Cut)) {
                    self.copy_selected(true);
                }
                if i.key_pressed(Key::V)
                    || i.events.iter().any(|e| matches!(e, egui::Event::Paste(_)))
                {
                    self.paste();
                }
                if i.key_pressed(Key::D) {
                    self.duplicate();
                }
                if i.key_pressed(Key::N) {
                    self.action = Some(Action::New);
                }
                if i.key_pressed(Key::O) {
                    self.action = Some(Action::Open);
                }
                if i.key_pressed(Key::S) {
                    self.action = Some(if i.modifiers.shift {
                        Action::SaveAs
                    } else {
                        Action::Save
                    });
                }
                if i.key_pressed(Key::Z) {
                    self.action = Some(if i.modifiers.shift {
                        Action::Redo
                    } else {
                        Action::Undo
                    });
                }
                if i.key_pressed(Key::Y) {
                    self.action = Some(Action::Redo);
                }
                if i.key_pressed(Key::M) {
                    self.open_frame();
                }
            } else {
                if i.key_pressed(Key::Space) {
                    self.play();
                }
                if i.key_pressed(Key::P) {
                    self.input_open = true;
                }
                if i.key_pressed(Key::N) && i.modifiers.is_none() {
                    self.set_tool(Tool::Join);
                }
                if i.key_pressed(Key::Escape) {
                    self.playback.stop();
                    self.set_tool(Tool::Select);
                }
                if i.key_pressed(Key::Enter) {
                    self.finish_draft();
                }
                if i.key_pressed(Key::Delete) {
                    self.delete();
                }
                if i.key_pressed(Key::F) {
                    self.fit_frame = false;
                    self.fit_pending = true;
                }
            }
        });
    }
}

impl eframe::App for Editor {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.frames += 1;
        if self.image_reload {
            self.texture = None;
            if let Some(r) = &self.doc.reference_image {
                match decode_image(&r.bytes) {
                    Ok(img) => {
                        self.texture =
                            Some(ctx.load_texture("reference", img, egui::TextureOptions::LINEAR))
                    }
                    Err(e) => self.error = Some(e),
                }
            }
            self.image_reload = false;
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close && self.dirty() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.confirm = Some(Action::Quit);
        }
        if !self.blocked() {
            if let Some(path) =
                ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()))
            {
                if has_extension(&path, "sew") {
                    self.read_path(path, false);
                } else {
                    self.dropped = Some(path);
                    self.action = Some(Action::Drop);
                }
            }
        }
        if self.playback.active {
            self.playback
                .advance(ctx.input(|i| i.stable_dt as f64), self.visible_count());
            if self.playback.playing {
                ctx.request_repaint_after(std::time::Duration::from_millis(16));
            }
        }
        self.shortcuts(ctx);
        self.top(ctx);
        self.status_panel(ctx);
        self.sequence(ctx);
        self.left(ctx);
        self.right(ctx);
        self.canvas(ctx);
        self.dialogs(ctx);
        if let Some(a) = self.action.take() {
            self.request(a, ctx);
        }
        if let Some(a) = self.pending.take() {
            self.execute(a, ctx);
        }
        let title = format!(
            "{}{} — Thiết kế mẫu may",
            self.doc.name,
            if self.dirty() { " *" } else { "" }
        );
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
        if self.screenshot.is_some() && !self.screenshot_requested && self.frames >= 3 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
            self.screenshot_requested = true;
        }
        let mut captured = None;
        ctx.input(|i| {
            for event in &i.events {
                if let egui::Event::Screenshot { image, .. } = event {
                    captured = Some(image.clone());
                }
            }
        });
        if let Some(image) = captured {
            if let Some(path) = self.screenshot.take() {
                let bytes: Vec<u8> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
                match image::save_buffer(
                    &path,
                    &bytes,
                    image.size[0] as u32,
                    image.size[1] as u32,
                    image::ColorType::Rgba8,
                ) {
                    Ok(()) => {
                        self.allow_close = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    Err(e) => {
                        self.error = Some(format!("Không thể lưu ảnh cửa sổ ({e})."));
                    }
                }
            }
        }
        if self.screenshot.is_some() {
            ctx.request_repaint();
        }
    }
}

fn csv_cell(value: &str) -> String {
    format!("\"{}\"", value.replace('\"', "\"\""))
}
fn section(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).size(11.5).strong().color(MUTED));
}
fn metric(ui: &mut egui::Ui, label: &str, value: String) {
    ui.label(egui::RichText::new(label).size(12.5).color(MUTED));
    ui.label(egui::RichText::new(value).size(12.5).color(INK));
    ui.end_row();
}
fn document_bytes(d: &Document) -> usize {
    d.entities
        .iter()
        .map(|e| (e.points.len() + e.stitches.len()) * 16 + e.codes.len() * 48 + e.name.len())
        .sum::<usize>()
        + d.reference_image
            .as_ref()
            .map(|r| r.bytes.len())
            .unwrap_or(0)
}
fn decode_image(bytes: &[u8]) -> Result<egui::ColorImage, String> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes));
    reader = reader
        .with_guessed_format()
        .map_err(|e| format!("Không nhận diện được ảnh ({e})."))?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(256 * 1024 * 1024);
    reader.limits(limits);
    let image = reader
        .decode()
        .map_err(|e| format!("Không đọc được ảnh ({e})."))?
        .to_rgba8();
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        [image.width() as usize, image.height() as usize],
        image.as_raw(),
    ))
}
fn dashes(painter: &egui::Painter, a: Pos2, b: Pos2, col: Color32) {
    let d = a.distance(b);
    if !d.is_finite() || d < 0.1 {
        return;
    }
    let stroke = Stroke::new(1.1_f32, col);
    if d > 4000.0 {
        painter.line_segment([a, b], stroke);
    } else {
        painter.extend(egui::Shape::dashed_line(&[a, b], stroke, 5., 4.));
    }
}
fn draw_path(
    painter: &egui::Painter,
    points: &[Point],
    closed: bool,
    width: f32,
    color: Color32,
    screen: impl Fn(Point) -> Pos2,
) {
    if points.len() == 1 {
        painter.circle_filled(screen(points[0]), 2., color);
    }
    for part in points.chunks(8192) {
        if part.len() > 1 {
            painter.add(egui::Shape::line(
                part.iter().copied().map(&screen).collect(),
                Stroke::new(width, color),
            ));
        }
    }
    for k in (8192..points.len()).step_by(8192) {
        painter.line_segment(
            [screen(points[k - 1]), screen(points[k])],
            Stroke::new(width, color),
        );
    }
    if closed && points.len() > 1 {
        painter.line_segment(
            [screen(*points.last().unwrap()), screen(points[0])],
            Stroke::new(width, color),
        );
    }
}
fn distance_to_segment(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let v = b - a;
    let t = if v.length_sq() > 0. {
        ((p - a).dot(v) / v.length_sq()).clamp(0., 1.)
    } else {
        0.
    };
    p.distance(a + v * t)
}
fn ellipse(a: Point, b: Point) -> Vec<Point> {
    let c = Point::new((a.x + b.x) / 2., (a.y + b.y) / 2.);
    (0..128)
        .map(|i| {
            let angle = std::f64::consts::TAU * i as f64 / 128.;
            Point::new(
                c.x + (b.x - a.x).abs() / 2. * angle.cos(),
                c.y + (b.y - a.y).abs() / 2. * angle.sin(),
            )
        })
        .collect()
}
fn arc_through(a: Point, b: Point, c: Point) -> Option<Vec<Point>> {
    let d = 2. * (a.x * (b.y - c.y) + b.x * (c.y - a.y) + c.x * (a.y - b.y));
    if d.abs() < 1e-9 {
        return None;
    }
    let aa = a.x * a.x + a.y * a.y;
    let bb = b.x * b.x + b.y * b.y;
    let cc = c.x * c.x + c.y * c.y;
    let center = Point::new(
        (aa * (b.y - c.y) + bb * (c.y - a.y) + cc * (a.y - b.y)) / d,
        (aa * (c.x - b.x) + bb * (a.x - c.x) + cc * (b.x - a.x)) / d,
    );
    let start = (a.y - center.y).atan2(a.x - center.x);
    let mid = ((b.y - center.y).atan2(b.x - center.x) - start).rem_euclid(std::f64::consts::TAU);
    let mut sweep =
        ((c.y - center.y).atan2(c.x - center.x) - start).rem_euclid(std::f64::consts::TAU);
    if mid > sweep {
        sweep -= std::f64::consts::TAU;
    }
    let radius = center.distance(a);
    Some(
        (0..=96)
            .map(|i| {
                let t = start + sweep * i as f64 / 96.;
                Point::new(center.x + radius * t.cos(), center.y + radius * t.sin())
            })
            .collect(),
    )
}
fn spline(points: &[Point]) -> Vec<Point> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let mut out = Vec::new();
    for i in 0..points.len() - 1 {
        let p0 = points[i.saturating_sub(1)];
        let p1 = points[i];
        let p2 = points[i + 1];
        let p3 = points[(i + 2).min(points.len() - 1)];
        for j in 0..20 {
            let t = j as f64 / 20.;
            let t2 = t * t;
            let t3 = t2 * t;
            let f = |a: f64, b: f64, c: f64, d: f64| {
                0.5 * ((2. * b)
                    + (-a + c) * t
                    + (2. * a - 5. * b + 4. * c - d) * t2
                    + (-a + 3. * b - 3. * c + d) * t3)
            };
            out.push(Point::new(
                f(p0.x, p1.x, p2.x, p3.x),
                f(p0.y, p1.y, p2.y, p3.y),
            ));
        }
    }
    out.push(*points.last().unwrap());
    out
}
fn sample_document() -> Document {
    let mut d = Document::new("Hoa sáu cánh");
    let outer = model::circle(Point::new(0., 0.), 55., 192);
    d.add_entity(outer, true, "Circle");
    for k in 0..6 {
        let angle = std::f64::consts::TAU * k as f64 / 6.;
        let points: Vec<_> = (0..128)
            .map(|i| {
                let t = std::f64::consts::TAU * i as f64 / 128.;
                let r = 23. + 17. * t.cos();
                let x = r * t.cos() + 12.;
                let y = r * t.sin() * 0.45;
                Point::new(
                    x * angle.cos() - y * angle.sin(),
                    x * angle.sin() + y * angle.cos(),
                )
            })
            .collect();
        d.add_entity(points, true, "Petal");
    }
    d.add_entity(model::circle(Point::new(0., 0.), 8., 64), true, "Circle");
    for (i, e) in d.entities.iter_mut().enumerate() {
        e.color = if i == 0 {
            [38, 92, 172]
        } else if i == 7 {
            [223, 144, 46]
        } else {
            [44, 142, 147]
        };
        let plan = Plan::default();
        e.plan = Some(plan);
        e.stitches = plan.generate(&e.points, true).unwrap_or_default();
        e.name = if i == 0 {
            "Viền ngoài".into()
        } else if i == 7 {
            "Nhụy hoa".into()
        } else {
            format!("Cánh hoa {i}")
        };
    }
    d
}

const APP_ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");

fn app_icon() -> Option<egui::IconData> {
    let img = image::load_from_memory(APP_ICON_PNG).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let screenshot = args
        .iter()
        .position(|a| a == "--screenshot")
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from);
    let demo = args.iter().any(|a| a == "--demo");
    let path = args
        .get(1)
        .filter(|s| !s.starts_with("--"))
        .map(PathBuf::from);
    let compact = args.iter().any(|a| a == "--compact");
    let machine_view = args.iter().any(|a| a == "--machine");
    let review = args.iter().any(|a| a == "--review");
    let preview = args.iter().any(|a| a == "--play");
    let join = args.iter().any(|a| a == "--join");
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size(if compact {
            [1040., 680.]
        } else {
            [1360., 860.]
        })
        .with_min_inner_size([960., 610.]);
    if let Some(icon) = app_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "Thiết kế mẫu may",
        options,
        Box::new(move |cc| {
            let mut app = Editor::new(cc, screenshot, demo);
            if let Some(p) = path {
                app.read_path(p, false);
            }
            if !app.blocked() {
                if machine_view {
                    app.open_frame();
                } else if review {
                    app.open_review();
                } else if preview {
                    app.play();
                } else if join {
                    app.set_tool(Tool::Join);
                }
            }
            Ok(Box::new(app))
        }),
    )
}
