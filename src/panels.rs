use super::*;
use egui::{Button, RichText, Shape, Ui};
pub(super) const NAVY: Color32 = Color32::from_rgb(22, 43, 63);
pub(super) const TEAL: Color32 = Color32::from_rgb(4, 112, 107);
pub(super) const MUTED: Color32 = Color32::from_rgb(81, 104, 124);
const PALE: Color32 = Color32::from_rgb(221, 243, 238);
const EDGE: Color32 = Color32::from_rgb(211, 222, 230);
const TOOL_ROWS: &[&[Tool]] = &[
    &[Tool::Select, Tool::Vertex],
    &[Tool::Join],
    &[Tool::Line, Tool::Polyline],
    &[Tool::Rectangle, Tool::Circle],
    &[Tool::Ellipse, Tool::Arc],
    &[Tool::Spline, Tool::Stitch],
    &[Tool::Feed, Tool::Measure],
];
pub(super) fn kind_label(kind: &str) -> &str {
    match kind {
        "Line" | "line" => "Đoạn thẳng",
        "Polyline" | "polyline" | "lwpolyline" => "Gấp khúc",
        "Rectangle" => "Chữ nhật",
        "Circle" | "circle" => "Hình tròn",
        "Ellipse" | "ellipse" => "Elip",
        "Arc" | "arc" => "Cung tròn",
        "Spline" => "Đường cong",
        "Stitch" => "Mũi thủ công",
        "Feed" => "Chạy không",
        "Polygon" => "Đa giác",
        "Petal" => "Cánh hoa",
        "point" => "Điểm",
        _ => kind,
    }
}
fn code_label(code: &str) -> &str {
    match code {
        "Stop" => "Dừng",
        "Trim" => "Cắt chỉ",
        "Color change" => "Đổi màu",
        "Speed" => "Tốc độ",
        "Tension" => "Sức căng",
        "Needle" => "Chọn kim",
        "Initial needle" => "Kim đầu",
        _ => code,
    }
}
pub(super) fn install_style(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let root = PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:/Windows".into()))
        .join("Fonts");
    if let Ok(data) =
        fs::read(root.join("segoeui.ttf")).or_else(|_| fs::read(root.join("arial.ttf")))
    {
        fonts
            .font_data
            .insert("studio".into(), egui::FontData::from_owned(data).into());
        fonts
            .families
            .get_mut(&egui::FontFamily::Proportional)
            .unwrap()
            .insert(0, "studio".into());
        fonts
            .families
            .get_mut(&egui::FontFamily::Monospace)
            .unwrap()
            .push("studio".into());
    }
    ctx.set_fonts(fonts);
    let mut s = (*ctx.style()).clone();
    s.visuals = egui::Visuals::light();
    s.visuals.panel_fill = Color32::from_rgb(249, 251, 253);
    s.visuals.window_fill = Color32::WHITE;
    s.visuals.extreme_bg_color = Color32::WHITE;
    s.visuals.selection.bg_fill = PALE;
    s.visuals.selection.stroke = Stroke::new(1.0_f32, TEAL);
    let w = &mut s.visuals.widgets;
    w.noninteractive.fg_stroke.color = INK;
    w.noninteractive.bg_stroke.color = EDGE;
    w.inactive.weak_bg_fill = Color32::from_rgb(236, 241, 246);
    w.inactive.bg_fill = Color32::from_rgb(236, 241, 246);
    w.inactive.fg_stroke.color = NAVY;
    w.inactive.bg_stroke = Stroke::new(1.0_f32, EDGE);
    w.hovered.weak_bg_fill = PALE;
    w.hovered.bg_fill = PALE;
    w.hovered.bg_stroke = Stroke::new(1.0_f32, TEAL);
    w.hovered.fg_stroke.color = TEAL;
    w.active.weak_bg_fill = Color32::from_rgb(190, 228, 220);
    w.active.bg_fill = PALE;
    w.active.fg_stroke.color = TEAL;
    s.spacing.item_spacing = Vec2::new(6., 5.);
    s.spacing.button_padding = Vec2::new(8., 4.);
    s.spacing.interact_size.y = 24.;
    s.spacing.text_edit_width = 168.;
    s.spacing.combo_width = 106.;
    s.spacing.slider_width = 94.;
    s.spacing.menu_margin = egui::Margin::same(7);
    for (kind, size) in [
        (egui::TextStyle::Body, 14.),
        (egui::TextStyle::Button, 13.5),
        (egui::TextStyle::Small, 12.),
        (egui::TextStyle::Heading, 19.),
    ] {
        s.text_styles.insert(kind, FontId::proportional(size));
    }
    ctx.set_theme(egui::Theme::Light);
    ctx.set_style(s);
}
pub(super) fn primary(ui: &mut Ui, text: &str, width: f32) -> egui::Response {
    ui.add_sized(
        [width, 29.],
        Button::new(RichText::new(text).color(Color32::WHITE).strong())
            .fill(TEAL)
            .corner_radius(5),
    )
}
fn tool_button(ui: &mut Ui, tool: Tool, active: bool, width: f32) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(width, 29.), Sense::click());
    let col = if active || resp.hovered() {
        TEAL
    } else {
        MUTED
    };
    let p = ui.painter();
    let c = r.left_center() + Vec2::new(14., 0.);
    if active || resp.hovered() {
        p.rect_filled(
            r,
            5.,
            if active {
                PALE
            } else {
                Color32::from_rgb(234, 241, 246)
            },
        );
    }
    if active {
        p.rect_stroke(
            r,
            5.,
            Stroke::new(1.0_f32, Color32::from_rgb(122, 191, 179)),
            egui::StrokeKind::Inside,
        );
    }
    let stroke = Stroke::new(1.4_f32, col);
    let pos = |x, y| c + Vec2::new(x, y);
    let line = |v: &[(f32, f32)]| {
        p.add(Shape::line(
            v.iter().map(|&(x, y)| pos(x, y)).collect(),
            stroke,
        ));
    };
    let dot = |x, y| {
        p.circle_filled(pos(x, y), 1.8, col);
    };
    match tool {
        Tool::Join => {
            line(&[(-8., 5.), (-5., 0.)]);
            line(&[(-2., 0.), (2., 0.)]);
            line(&[(5., 0.), (8., -5.)]);
            for x in [-4., 4.] {
                p.circle_stroke(pos(x, 0.), 2., stroke);
            }
            p.text(
                r.right_center() - Vec2::new(10., 0.),
                Align2::RIGHT_CENTER,
                "N",
                FontId::monospace(12.),
                col,
            );
        }
        Tool::Select => line(&[
            (-5., -7.),
            (6., 0.),
            (1., 1.),
            (4., 6.),
            (1., 7.),
            (-2., 2.),
            (-5., 5.),
            (-5., -7.),
        ]),
        Tool::Line => {
            line(&[(-6., 5.), (6., -5.)]);
            dot(-6., 5.);
            dot(6., -5.);
        }
        Tool::Polyline | Tool::Vertex => {
            line(&[(-7., 4.), (-2., -5.), (6., 3.)]);
            if tool == Tool::Vertex {
                for (x, y) in [(-7., 4.), (-2., -5.), (6., 3.)] {
                    p.rect_filled(Rect::from_center_size(pos(x, y), Vec2::splat(4.)), 0.5, col);
                }
            }
        }
        Tool::Rectangle => {
            p.rect_stroke(
                Rect::from_center_size(c, Vec2::new(14., 10.)),
                1.,
                stroke,
                egui::StrokeKind::Middle,
            );
        }
        Tool::Circle => {
            p.circle_stroke(c, 6., stroke);
        }
        Tool::Ellipse => {
            p.add(Shape::ellipse_stroke(c, Vec2::new(7., 4.5), stroke));
        }
        Tool::Arc => {
            p.add(Shape::line(
                (0..=16)
                    .map(|i| {
                        let a = std::f32::consts::PI * i as f32 / 16.;
                        pos(a.cos() * 7., 3. - a.sin() * 8.)
                    })
                    .collect(),
                stroke,
            ));
        }
        Tool::Spline => {
            p.add(Shape::line(
                (0..=24)
                    .map(|i| {
                        let a = i as f32 / 24.;
                        pos(a * 14. - 7., (a * std::f32::consts::TAU).sin() * 4.5)
                    })
                    .collect(),
                stroke,
            ));
        }
        Tool::Stitch => {
            line(&[(-6., 4.), (-2., -4.), (2., 4.), (6., -4.)]);
            for (x, y) in [(-6., 4.), (-2., -4.), (2., 4.), (6., -4.)] {
                dot(x, y);
            }
        }
        Tool::Feed => {
            line(&[(-7., 4.), (-4., 2.)]);
            line(&[(-2., 1.), (1., -1.)]);
            line(&[(3., -2.), (7., -5.), (7., 0.)]);
            line(&[(7., -5.), (2., -5.)]);
        }
        Tool::Measure => {
            line(&[(-7., -3.), (7., -3.), (7., 4.), (-7., 4.), (-7., -3.)]);
            for i in [-4., 0., 4.] {
                line(&[(i, -3.), (i, 0.)]);
            }
        }
    }
    p.text(
        r.left_center() + Vec2::new(27., 0.),
        Align2::LEFT_CENTER,
        tool.label(),
        FontId::proportional(12.5),
        if active { TEAL } else { INK },
    );
    resp.on_hover_text(tool.hint())
}
fn menu_actions(ui: &mut Ui, slot: &mut Option<Action>, items: &[(&str, Action)]) {
    for &(label, action) in items {
        if ui.button(label).clicked() {
            *slot = Some(action);
            ui.close_menu();
        }
    }
}
impl Editor {
    pub(super) fn menus(&mut self, ui: &mut Ui) {
        egui::menu::bar(ui, |ui| {
            ui.menu_button("Tệp", |ui| {
                menu_actions(
                    ui,
                    &mut self.action,
                    &[
                        ("Tạo mới   Ctrl+N", Action::New),
                        ("Mở mẫu…   Ctrl+O", Action::Open),
                        ("Ghép vào bản vẽ…", Action::Merge),
                        ("Lưu   Ctrl+S", Action::Save),
                        ("Lưu thành…   Ctrl+Shift+S", Action::SaveAs),
                        ("Đóng mẫu", Action::CloseDoc),
                        ("Thông tin mẫu…", Action::DesignInfo),
                        ("Xem trước khi in…", Action::PrintPreview),
                    ],
                );
                ui.separator();
                menu_actions(
                    ui,
                    &mut self.action,
                    &[
                        ("Xuất bản vẽ DXF…", Action::Dxf),
                        ("Xuất mũi DST…", Action::Dst),
                        ("Brother EMB · thử nghiệm…", Action::ExportEmb),
                        ("SEW công nghiệp · thử nghiệm…", Action::ExportSew),
                        ("Ghi ra phương tiện máy (thư mục)…", Action::WriteMedia),
                        ("Đọc thông tin ROM…", Action::OpenRom),
                        ("Xuất tọa độ CSV…", Action::Csv),
                    ],
                );
                ui.separator();
                menu_actions(ui, &mut self.action, &[("Đóng ứng dụng", Action::Quit)]);
            });
            ui.menu_button("Sửa", |ui| {
                menu_actions(
                    ui,
                    &mut self.action,
                    &[
                        ("Hoàn tác   Ctrl+Z", Action::Undo),
                        ("Làm lại   Ctrl+Y", Action::Redo),
                    ],
                );
                ui.separator();
                for (i, label) in [
                    "Cắt   Ctrl+X",
                    "Sao chép   Ctrl+C",
                    "Dán   Ctrl+V",
                    "Nhân đôi   Ctrl+D",
                    "Xóa   Del",
                ]
                .iter()
                .enumerate()
                {
                    if ui
                        .add_enabled(
                            if i == 2 {
                                self.clipboard.is_some()
                            } else {
                                self.selected.is_some()
                            },
                            Button::new(*label),
                        )
                        .clicked()
                    {
                        match i {
                            0 => self.copy_selected(true),
                            1 => self.copy_selected(false),
                            2 => self.paste(),
                            3 => self.duplicate(),
                            _ => self.delete(),
                        }
                        ui.close_menu();
                    }
                }
            });
            ui.menu_button("Hiển thị", |ui| {
                if ui.button("Vừa bản vẽ   F").clicked() {
                    self.fit_frame = false;
                    self.fit_pending = true;
                    ui.close_menu();
                }
                if ui.button("Vừa khung may").clicked() {
                    self.fit_frame = true;
                    self.fit_pending = true;
                    ui.close_menu();
                }
                ui.checkbox(&mut self.grid, "Lưới");
                ui.checkbox(&mut self.snap, "Bắt điểm lưới");
                ui.checkbox(&mut self.show_stitches, "Mũi kim");
                ui.checkbox(&mut self.show_outlines, "Đường vẽ");
                ui.checkbox(&mut self.show_links, "Đường nối giữa các đoạn");
                ui.checkbox(&mut self.show_sequence, "Bảng tọa độ");
            });
            ui.menu_button("Vẽ", |ui| {
                for &t in TOOL_ROWS.iter().copied().flatten() {
                    let title = if t == Tool::Join { "Nối 2 điểm   N" } else { t.label() };
                    if ui.selectable_label(self.tool == t, title).clicked() {
                        self.set_tool(t);
                        ui.close_menu();
                    }
                }
                ui.separator();
                if ui.button("Nhập tọa độ…   P").clicked() {
                    self.input_open = true;
                    ui.close_menu();
                }
            });
            ui.menu_button("Biến đổi", |ui| {
                for (i, text) in [
                    "Dịch chuyển",
                    "Đổi kích thước",
                    "Xoay",
                    "Lật trái phải",
                    "Lật trên dưới",
                ]
                .iter()
                .enumerate()
                {
                    if ui
                        .add_enabled(self.selected.is_some(), Button::new(*text))
                        .clicked()
                    {
                        self.transform_selected(i);
                        ui.close_menu();
                    }
                }
                if ui.button("Đảo đầu và cuối").clicked() {
                    self.reverse();
                    ui.close_menu();
                }
                ui.separator();
                if ui.add_enabled(self.selected.is_some(),Button::new("Căn đường chọn vào tâm khung")).clicked(){self.place_in_frame(true,false);ui.close_menu();}
                if ui.button("Căn các đường hiện vào tâm khung").clicked(){self.place_in_frame(false,false);ui.close_menu();}
                if ui.button("Thu nhỏ vừa khung, chừa lề 2 mm").on_hover_text("Giữ số điểm và tỉ lệ, không phóng lớn. Kiểm tra lại bước mũi sau khi đổi cỡ.").clicked(){self.place_in_frame(false,true);ui.close_menu();}
            });
            ui.menu_button("Mũi may", |ui| {
                if ui.button("Tạo mũi cho đường chọn").clicked() {
                    self.generate_stitches(false);
                    ui.close_menu();
                }
                if ui.button("Tạo mũi cho các đường hiện").clicked() {
                    self.generate_stitches(true);
                    ui.close_menu();
                }
                ui.separator();
                let can = self.selected_index().is_some_and(|i| {
                    let e = &self.doc.entities[i];
                    e.points.len() > 1 && !e.stitches.is_empty()
                });
                for (i, label) in ["Xóa mũi và mã, giữ đường vẽ", "Xóa đường vẽ, giữ mũi và mã"]
                    .iter()
                    .enumerate()
                {
                    if ui.add_enabled(can, Button::new(*label)).clicked() {
                        self.clear_layer(i == 1);
                        ui.close_menu();
                    }
                }
                ui.separator();
                if ui.button("Kiểm tra mẫu…").clicked() {
                    self.open_review();
                    ui.close_menu();
                }
                if ui.button("Chạy / dừng mô phỏng   Space").clicked() {
                    self.play();
                    ui.close_menu();
                }
            });
            ui.menu_button("Công cụ", |ui| {
                if ui.button("Đo khoảng cách").clicked() {
                    self.set_tool(Tool::Measure);
                    ui.close_menu();
                }
                if ui.button("Tạo hình theo kích thước…").clicked() {
                    self.generator = true;
                    ui.close_menu();
                }
                if ui.button("Khung và giới hạn mũi…   Ctrl+M").clicked() {
                    self.open_frame();
                    ui.close_menu();
                }
            });
            ui.menu_button("Ảnh", |ui| {
                menu_actions(
                    ui,
                    &mut self.action,
                    &[("Đặt ảnh PNG, JPG, BMP, GIF…", Action::Image)],
                );
                if ui
                    .add_enabled(
                        self.doc.reference_image.is_some(),
                        Button::new("Bỏ ảnh tham chiếu"),
                    )
                    .clicked()
                {
                    self.remember();
                    self.doc.reference_image = None;
                    self.texture = None;
                    self.fit_pending = true;
                    ui.close_menu();
                }
            });
            ui.menu_button("Trợ giúp", |ui| {
                if ui.button("Cách dùng và định dạng…").clicked() {
                    self.about = true;
                    ui.close_menu();
                }
                menu_actions(
                    ui,
                    &mut self.action,
                    &[("Mở mẫu hoa sáu cánh", Action::Demo)],
                );
            });
        });
    }
    pub(super) fn top(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("heading")
            .frame(
                egui::Frame::NONE
                    .fill(NAVY)
                    .inner_margin(egui::Margin::symmetric(14, 8)),
            )
            .show(ctx, |ui| {
                if self.blocked() {
                    ui.disable();
                }
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(29.), Sense::hover());
                    let p = ui.painter();
                    p.rect_filled(r, 7., Color32::from_rgb(40, 173, 152));
                    let loc = |x, y| r.left_top() + Vec2::new(x, y);
                    p.add(Shape::line(
                        vec![loc(5., 19.), loc(11., 9.), loc(17., 19.), loc(23., 9.)],
                        Stroke::new(1.9_f32, Color32::WHITE),
                    ));
                    for (x, y) in [(5., 19.), (11., 9.), (17., 19.), (23., 9.)] {
                        p.circle_filled(loc(x, y), 1.85, Color32::WHITE);
                    }
                    ui.add_space(2.);
                    ui.label(
                        RichText::new("Thiết kế mẫu may")
                            .strong()
                            .size(18.)
                            .color(Color32::WHITE),
                    );
                    ui.label(
                        RichText::new("Thế Anh TCE")
                            .size(12.)
                            .color(Color32::from_rgb(152, 193, 206)),
                    );
                    ui.add_space(10.);
                    ui.label(RichText::new("/").color(Color32::from_gray(148)));
                    ui.add_space(5.);
                    let width = (ui.available_width() - 445.).clamp(90., 535.);
                    ui.add_sized(
                        [width, 27.],
                        egui::Label::new(
                            RichText::new(format!(
                                "{}{}",
                                self.doc.name,
                                if self.dirty() { "  *" } else { "" }
                            ))
                            .color(Color32::WHITE)
                            .size(14.),
                        )
                        .truncate()
                        .halign(egui::Align::Min),
                    )
                    .on_hover_text(
                        self.path
                            .as_ref()
                            .map(|p| p.display().to_string())
                            .unwrap_or_else(|| self.doc.name.clone()),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.menu_button(RichText::new(" Xuất tệp ").strong().color(NAVY), |ui| {
                            menu_actions(
                                ui,
                                &mut self.action,
                                &[
                                    ("Bản vẽ DXF…", Action::Dxf),
                                    ("Mũi Tajima DST…", Action::Dst),
                                    ("Brother EMB · thử nghiệm…", Action::ExportEmb),
                                    ("SEW công nghiệp · thử nghiệm…", Action::ExportSew),
                                    ("Ghi ra phương tiện máy…", Action::WriteMedia),
                                    ("Đọc thông tin ROM…", Action::OpenRom),
                                    ("Tọa độ CSV…", Action::Csv),
                                ],
                            );
                        });
                        if primary(
                            ui,
                            if self.playback.playing {
                                "Tạm dừng"
                            } else {
                                "Mô phỏng"
                            },
                            94.,
                        )
                        .on_hover_text("Chạy chậm từng mũi (Space)")
                        .clicked()
                        {
                            self.play();
                        }
                        let header_button = |ui: &mut Ui, label: &str| {
                            ui.add(
                                Button::new(RichText::new(label).color(Color32::WHITE))
                                    .fill(Color32::from_rgb(43, 69, 92))
                                    .stroke(Stroke::NONE)
                                    .min_size(Vec2::new(56., 28.)),
                            )
                        };
                        if header_button(ui, "Kiểm tra").clicked() {
                            self.open_review();
                        }
                        ui.add_space(7.);
                        for (name, action) in [
                            ("Lưu", Action::Save),
                            ("Mở", Action::Open),
                            ("Mới", Action::New),
                        ] {
                            if header_button(ui, name).clicked() {
                                self.action = Some(action);
                            }
                        }
                    });
                });
            });
        egui::TopBottomPanel::top("menus")
            .frame(
                egui::Frame::NONE
                    .fill(Color32::WHITE)
                    .inner_margin(egui::Margin::symmetric(10, 3)),
            )
            .show(ctx, |ui| {
                if self.blocked() {
                    ui.disable();
                }
                self.menus(ui);
            });
        egui::TopBottomPanel::top("rail")
            .frame(
                egui::Frame::NONE
                    .fill(Color32::from_rgb(243, 247, 250))
                    .inner_margin(egui::Margin::symmetric(12, 5))
                    .stroke(Stroke::new(1.0_f32, EDGE)),
            )
            .show(ctx, |ui| {
                if self.blocked() {
                    ui.disable();
                }
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(!self.undo.is_empty(), Button::new("Hoàn tác"))
                        .on_hover_text("Ctrl+Z")
                        .clicked()
                    {
                        self.action = Some(Action::Undo);
                    }
                    if ui
                        .add_enabled(!self.redo.is_empty(), Button::new("Làm lại"))
                        .on_hover_text("Ctrl+Y")
                        .clicked()
                    {
                        self.action = Some(Action::Redo);
                    }
                    ui.separator();
                    if ui.button("Vừa mẫu").clicked() {
                        self.fit_frame = false;
                        self.fit_pending = true;
                    }
                    if ui.button("Vừa khung").clicked() {
                        self.fit_frame = true;
                        self.fit_pending = true;
                    }
                    ui.separator();
                    ui.checkbox(&mut self.grid, "Lưới");
                    ui.add(
                        egui::DragValue::new(&mut self.grid_step)
                            .speed(0.5)
                            .range(0.5..=50.)
                            .suffix(" mm"),
                    );
                    ui.checkbox(&mut self.snap, "Bắt điểm");
                    ui.separator();
                    ui.checkbox(&mut self.show_outlines, "Đường vẽ");
                    ui.checkbox(&mut self.show_stitches, "Mũi kim");
                    ui.checkbox(&mut self.show_sequence, "Tọa độ");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .button(format!(
                                "Khung {} × {} mm",
                                self.doc.area[0], self.doc.area[1]
                            ))
                            .clicked()
                        {
                            self.open_frame();
                        }
                    });
                });
            });
    }

    pub(super) fn status_panel(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status")
            .frame(
                egui::Frame::NONE
                    .fill(NAVY)
                    .inner_margin(egui::Margin::symmetric(12, 4)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [(ui.available_width() - 330.).max(100.), 19.],
                        egui::Label::new(
                            RichText::new(&self.status)
                                .size(12.)
                                .color(Color32::from_rgb(214, 232, 243)),
                        )
                        .truncate()
                        .halign(egui::Align::Min),
                    )
                    .on_hover_text(&self.status);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!(
                                "{} đường  ·  {} mũi đang hiện  ·  {:.0}%",
                                self.doc.entities.len(),
                                self.visible_count(),
                                self.zoom * 100. / 3.
                            ))
                            .size(12.5)
                            .color(Color32::WHITE),
                        );
                    });
                });
            });
        if self.playback.active {
            let n = self.visible_count();
            egui::TopBottomPanel::bottom("play")
                .frame(
                    egui::Frame::NONE
                        .fill(PALE)
                        .inner_margin(egui::Margin::symmetric(12, 6)),
                )
                .show(ctx, |ui| {
                    if self.blocked() {
                        ui.disable();
                    }
                    ui.horizontal(|ui| {
                        if primary(
                            ui,
                            if self.playback.playing {
                                "Tạm dừng"
                            } else {
                                "Tiếp tục"
                            },
                            85.,
                        )
                        .clicked()
                        {
                            self.play();
                        }
                        if ui.button("Về đầu").clicked() {
                            self.playback.pos = 0.;
                        }
                        ui.label(format!("Mũi {} / {n}", self.playback.pos as usize));
                        ui.spacing_mut().slider_width = (ui.available_width() - 270.).max(100.);
                        if ui
                            .add(
                                egui::Slider::new(&mut self.playback.pos, 0.0..=n as f64)
                                    .show_value(false)
                                    .step_by(1.),
                            )
                            .dragged()
                        {
                            self.playback.playing = false;
                        }
                        ui.add(
                            egui::DragValue::new(&mut self.playback.speed)
                                .range(1.0..=5000.)
                                .suffix(" mũi/giây"),
                        );
                        if ui.button("Kết thúc").clicked() {
                            self.playback.stop();
                        }
                    });
                });
        }
    }
    pub(super) fn left(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("tools")
            .exact_width(229.)
            .resizable(false)
            .frame(
                egui::Frame::NONE
                    .fill(Color32::from_rgb(249, 251, 253))
                    .inner_margin(egui::Margin::symmetric(10, 9))
                    .stroke(Stroke::new(1.0_f32, EDGE)),
            )
            .show(ctx, |ui| {
                if self.blocked() {
                    ui.disable();
                }
                egui::ScrollArea::vertical()
                    .id_salt("left_all")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        section(ui, "CÔNG CỤ VẼ");
                        ui.scope(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(3., 2.);
                            for &tools in TOOL_ROWS {
                                ui.horizontal(|ui| {
                                    let width = if tools.len() == 1 {
                                        ui.available_width()
                                    } else {
                                        (ui.available_width() - 3.) * 0.5
                                    };
                                    for &t in tools {
                                        if tool_button(ui, t, self.tool == t, width).clicked() {
                                            self.playback.stop();
                                            self.set_tool(t);
                                        }
                                    }
                                });
                            }
                        });
                        ui.horizontal(|ui| {
                            if ui.add_sized([98., 26.], Button::new("Tạo hình…")).clicked() {
                                self.generator = true;
                            }
                            if ui
                                .add_sized([99., 26.], Button::new("Tọa độ…  P"))
                                .clicked()
                            {
                                self.input_open = true;
                            }
                        });
                        ui.add_space(3.);
                        ui.separator();
                        ui.horizontal(|ui| {
                            section(ui, "THỨ TỰ MAY");
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .add_enabled(
                                            self.selected_index()
                                                .is_some_and(|i| i + 1 < self.doc.entities.len()),
                                            Button::new("Xuống").small(),
                                        )
                                        .clicked()
                                    {
                                        self.move_sequence(1);
                                    }
                                    if ui
                                        .add_enabled(
                                            self.selected_index().is_some_and(|i| i > 0),
                                            Button::new("Lên").small(),
                                        )
                                        .clicked()
                                    {
                                        self.move_sequence(-1);
                                    }
                                },
                            );
                        });
                        let mut choice = None;
                        let mut toggle = None;
                        let height = (ui.available_height() - 52.).max(45.);
                        let n = self.doc.entities.len();
                        if n == 0 {
                            ui.label(
                                RichText::new("Các đường sẽ hiện ở đây theo thứ tự bạn vẽ.")
                                    .small()
                                    .color(MUTED),
                            );
                        } else {
                            egui::ScrollArea::vertical()
                                .id_salt("objects")
                                .max_height(height)
                                .auto_shrink([false, true])
                                .show_rows(ui, 24., n, |ui, range| {
                                    for i in range {
                                        let e = &self.doc.entities[i];
                                        ui.push_id(e.id, |ui| {
                                            ui.horizontal(|ui| {
                                                let mut visible = e.visible;
                                                if ui
                                                    .checkbox(&mut visible, "")
                                                    .on_hover_text(
                                                        "Hiện trong mô phỏng và xuất DST, EMB, SEW",
                                                    )
                                                    .changed()
                                                {
                                                    toggle = Some((i, visible));
                                                }
                                                let (r, _) = ui.allocate_exact_size(
                                                    Vec2::new(9., 14.),
                                                    Sense::hover(),
                                                );
                                                ui.painter().circle_filled(
                                                    r.center(),
                                                    4.2,
                                                    Color32::from_rgb(
                                                        e.color[0], e.color[1], e.color[2],
                                                    ),
                                                );
                                                let text = format!("{:02}   {}", i + 1, e.name);
                                                let active = self.selected == Some(e.id);
                                                let width = ui.available_width() - 2.;
                                                let (r, resp) = ui.allocate_exact_size(
                                                    Vec2::new(width.max(30.), 24.),
                                                    Sense::click(),
                                                );
                                                if active || resp.hovered() {
                                                    ui.painter().rect_filled(
                                                        r,
                                                        4.,
                                                        if active {
                                                            PALE
                                                        } else {
                                                            Color32::from_rgb(232, 238, 244)
                                                        },
                                                    );
                                                }
                                                ui.painter_at(r).text(
                                                    r.left_center() + Vec2::new(5., 0.),
                                                    Align2::LEFT_CENTER,
                                                    text,
                                                    FontId::proportional(13.),
                                                    if active {
                                                        TEAL
                                                    } else if visible {
                                                        INK
                                                    } else {
                                                        MUTED
                                                    },
                                                );
                                                if resp
                                                    .on_hover_text(format!(
                                                        "{} · {} mũi",
                                                        e.name,
                                                        e.stitches.len()
                                                    ))
                                                    .clicked()
                                                {
                                                    choice = Some(e.id);
                                                }
                                            });
                                        });
                                    }
                                });
                        }
                        if let Some(id) = choice {
                            self.select(Some(id));
                        }
                        if let Some((i, v)) = toggle {
                            self.remember();
                            self.doc.entities[i].visible = v;
                        }
                        ui.separator();
                        ui.horizontal(|ui| {
                            if ui
                                .add_enabled(self.selected.is_some(), Button::new("Nhân đôi"))
                                .clicked()
                            {
                                self.duplicate();
                            }
                            if ui
                                .add_enabled(self.selected.is_some(), Button::new("Xóa"))
                                .clicked()
                            {
                                self.delete();
                            }
                            if ui.button("Bỏ chọn").clicked() {
                                self.select(None);
                            }
                        });
                    });
            });
    }
    pub(super) fn right(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("properties").exact_width(269.).resizable(false).frame(egui::Frame::NONE.fill(Color32::from_rgb(249,251,253)).inner_margin(egui::Margin::symmetric(12,10)).stroke(Stroke::new(1.0_f32,EDGE))).show(ctx,|ui|{
            if self.blocked(){ui.disable();}
            egui::ScrollArea::vertical().id_salt("properties_scroll").auto_shrink([false,false]).show(ui,|ui|{
                if let Some(i)=self.selected_index(){
                    ui.push_id(self.doc.entities[i].id,|ui|{
                        let e=&self.doc.entities[i];let count=e.stitches.len();let n=e.points.len();let feed=e.kind=="Feed";let manual=e.kind=="Stitch";let mut name=e.name.clone();let mut color=e.color;let mut closed=e.closed;
                        let pts=if n==0{&e.stitches}else{&e.points};let length=model::polyline_length(pts,e.closed);let bound=model::bounds(pts.iter().copied());
                        section(ui,"THUỘC TÍNH ĐƯỜNG");
                        let mut changed=false;ui.horizontal(|ui|{changed|=ui.add(egui::TextEdit::singleline(&mut name).desired_width(180.)).changed();changed|=ui.color_edit_button_srgb(&mut color).changed();});
                        ui.label(RichText::new(format!("{}  ·  {n} đỉnh  ·  {count} mũi",kind_label(&e.kind))).color(MUTED).size(12.5));
                        if n>=3 && !feed && !manual{changed|=ui.checkbox(&mut closed,"Khép kín đường").changed();}
                        if changed {
                            let mut next=self.doc.entities[i].clone();next.name=name;next.color=color;
                            if next.closed!=closed && !next.stitches.is_empty(){
                                if let Some(recipe)=next.plan.filter(|_|next.codes.is_empty()){match recipe.generate(&next.points,closed){Ok(v)=>next.stitches=v,Err(e)=>{self.error=Some(e);return;}}}
                                else {self.error=Some("Hãy xóa lớp mũi thủ công trước khi đổi trạng thái khép kín.".into());return;}
                            }
                            next.closed=closed;self.remember();self.doc.entities[i]=next;self.sync_stitch();
                        }
                        egui::Grid::new("metrics").num_columns(2).spacing([12.,3.]).show(ui,|ui|{
                            metric(ui,"Chiều dài",format!("{length:.2} mm"));if let Some((a,b))=bound{metric(ui,"Rộng × cao",format!("{:.2} × {:.2} mm",b.x-a.x,b.y-a.y));}
                        });
                        if self.tool==Tool::Vertex && n>0 && !manual {self.vertex_panel(ui,i);}
                        if !feed && !manual && n>=2 {ui.separator();self.plan_panel(ui,false);}
                        if manual{ui.label(RichText::new("Dùng bảng tọa độ để sửa từng mũi. Mũi thủ công được giữ khi tạo lại đường khác.").size(12.5).color(MUTED));}
                        ui.separator();section(ui,"BIẾN ĐỔI");
                        ui.horizontal(|ui|{ui.label("X");ui.add(egui::DragValue::new(&mut self.transform[0]).speed(0.25).range(-100000.0..=100000.).suffix(" mm"));ui.label("Y");ui.add(egui::DragValue::new(&mut self.transform[1]).speed(0.25).range(-100000.0..=100000.).suffix(" mm"));});
                        if ui.button("Dịch chuyển").clicked(){self.transform_selected(0);}
                        ui.horizontal(|ui|{ui.add(egui::DragValue::new(&mut self.transform[2]).range(0.1..=100000.).suffix(" %"));if ui.button("Đổi kích thước").clicked(){self.transform_selected(1);}});
                        if !feed && !manual{ui.checkbox(&mut self.preserve_pitch,"Giữ cách tạo mũi khi đổi cỡ");}
                        ui.horizontal(|ui|{ui.add(egui::DragValue::new(&mut self.transform[3]).range(-360.0..=360.).suffix("°"));if ui.button("Xoay").clicked(){self.transform_selected(2);}});
                        ui.horizontal(|ui|{if ui.button("Lật ngang").clicked(){self.transform_selected(3);}
if ui.button("Lật dọc").clicked(){self.transform_selected(4);}});
                        if ui.button("Đảo đầu và cuối").clicked(){self.reverse();}
                        if ui.button("Nối 2 điểm   N").on_hover_text(Tool::Join.hint()).clicked(){self.set_tool(Tool::Join);}
                        if ui.button("Nối với đường gần nhất").on_hover_text("Tự tìm cặp đầu mút gần nhất. Để tự chọn cả hai, nhấn N.").clicked(){self.connect_nearest();}
                        if ui.button("Khép đầu và cuối đường này").clicked(){self.close_self();}
                        if count>0{ui.separator();section(ui,"MÃ TẠI MŨI ĐANG CHỌN");
                            ui.horizontal(|ui|{egui::ComboBox::from_id_salt("code").selected_text(code_label(&self.code_kind)).show_ui(ui,|ui|{for kind in ["Stop","Trim","Color change","Tension","Speed"]{if ui.selectable_value(&mut self.code_kind,kind.into(),code_label(kind)).clicked(){self.code_value=0;}}});if matches!(self.code_kind.as_str(),"Tension"|"Speed"){ui.add(egui::DragValue::new(&mut self.code_value).range(0..=9999));}});
                            ui.horizontal(|ui|{if ui.button("Gắn mã").clicked(){let codes=&self.doc.entities[i].codes;
                                if self.code_kind=="Tension" && codes.iter().filter(|c|c.kind=="Tension" && c.index!=self.selected_stitch).count()>=99 {self.error=Some("Tối đa 99 mã sức căng trên một đường.".into());return;}
                                self.remember();let e=&mut self.doc.entities[i];e.codes.retain(|c|c.index!=self.selected_stitch || c.kind!=self.code_kind);e.codes.push(StitchCode{index:self.selected_stitch,kind:self.code_kind.clone(),value:self.code_value});}
                                if ui.button("Xóa mã tại mũi").clicked(){self.remember();self.doc.entities[i].codes.retain(|c|c.index!=self.selected_stitch);}});
                        }
                    });
                } else {
                    section(ui,"THIẾT KẾ");let mut name=self.doc.name.clone();if ui.add(egui::TextEdit::singleline(&mut name).desired_width(f32::INFINITY)).changed(){self.remember();self.doc.name=name;}
                    egui::Grid::new("doc_values").num_columns(2).show(ui,|ui|{metric(ui,"Máy",self.doc.machine.clone());metric(ui,"Khung may",format!("{} × {} mm",self.doc.area[0],self.doc.area[1]));metric(ui,"Điểm kim",self.visible_count().to_string());});
                    if ui.button("Sửa khung và giới hạn…").clicked(){self.open_frame();}
                    ui.add_space(2.);ui.separator();self.plan_panel(ui,true);
                    ui.separator();section(ui,"GHI CHÚ");let mut comment=self.doc.comment.clone();if ui.add(egui::TextEdit::multiline(&mut comment).desired_width(f32::INFINITY).desired_rows(if self.doc.reference_image.is_some(){5}else{2}).hint_text("Ghi chú cho mẫu may…")).changed(){self.remember();self.doc.comment=comment;}
                    if ui.button("Mở mẫu hoa sáu cánh").clicked(){self.action=Some(Action::Demo);}
                }
                if let Some(mut r)=self.doc.reference_image.as_ref().map(|r|(r.visible,r.opacity,r.width,r.origin)){
                    ui.separator();section(ui,"ẢNH THAM CHIẾU");let mut c=ui.checkbox(&mut r.0,"Hiện ảnh").changed();
                    c|=ui.add(egui::Slider::new(&mut r.1,0.0..=1.).text("Độ đậm")).changed();
                    ui.horizontal(|ui|{ui.label("Rộng");c|=ui.add(egui::DragValue::new(&mut r.2).speed(0.5).range(0.1..=10000.).suffix(" mm")).changed();});
                    ui.horizontal(|ui|{ui.label("X");c|=ui.add(egui::DragValue::new(&mut r.3.x).speed(0.2).range(-10000.0..=10000.)).changed();ui.label("Y");c|=ui.add(egui::DragValue::new(&mut r.3.y).speed(0.2).range(-10000.0..=10000.)).changed();});
                    if ui.button("Căn giữa ảnh").clicked(){if let Some(tex)=&self.texture{r.3=Point::new(-r.2/2.,r.2*tex.size()[1]as f64/(2.*tex.size()[0]as f64));c=true;}}
                    if c{self.remember();if let Some(img)=self.doc.reference_image.as_mut(){(img.visible,img.opacity,img.width,img.origin)=r;}}
                }
                ui.add_space(12.);
            });
        });
    }
    fn vertex_panel(&mut self, ui: &mut Ui, i: usize) {
        ui.separator();
        section(ui, "ĐỈNH ĐƯỜNG VẼ");
        let n = self.doc.entities[i].points.len();
        let mut k = self.vertex.min(n - 1) + 1;
        ui.horizontal(|ui| {
            ui.label("Đỉnh");
            ui.add(egui::DragValue::new(&mut k).range(1..=n));
            ui.label(format!("/ {n}"));
        });
        self.vertex = k - 1;
        let mut p = self.doc.entities[i].points[k - 1];
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.label("X");
            changed |= ui
                .add(
                    egui::DragValue::new(&mut p.x)
                        .speed(0.1)
                        .range(-100000.0..=100000.),
                )
                .changed();
            ui.label("Y");
            changed |= ui
                .add(
                    egui::DragValue::new(&mut p.y)
                        .speed(0.1)
                        .range(-100000.0..=100000.),
                )
                .changed();
        });
        if changed {
            self.change_vertex(k - 1, Some(p), false);
        }
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    k < n || self.doc.entities[i].closed,
                    Button::new("Chèn giữa"),
                )
                .clicked()
            {
                let q = self.doc.entities[i].points[k % n];
                self.change_vertex(
                    k - 1,
                    Some(Point::new((p.x + q.x) / 2., (p.y + q.y) / 2.)),
                    true,
                );
            }
            if ui.button("Xóa đỉnh").clicked() {
                self.change_vertex(k - 1, None, false);
            }
        });
    }

    pub(super) fn sequence(&mut self, ctx: &egui::Context) {
        if !self.show_sequence {
            return;
        }
        let selected = self.selected_index();
        let count = selected.map_or(0, |i| self.doc.entities[i].stitches.len());
        let compact = ctx.screen_rect().height() < 740.;
        let mut panel = egui::TopBottomPanel::bottom(if count > 0 {
            "sequence"
        } else {
            "sequence_closed"
        });
        if count > 0 {
            panel = panel
                .resizable(true)
                .default_height(if compact { 128. } else { 161. })
                .min_height(101.)
                .max_height((ctx.screen_rect().height() * 0.4).max(120.));
        } else {
            panel = panel.exact_height(39.);
        }
        panel.frame(egui::Frame::NONE.fill(Color32::WHITE).inner_margin(egui::Margin::symmetric(12,5)).stroke(Stroke::new(1.0_f32,EDGE))).show(ctx,|ui|{
            if self.blocked(){ui.disable();}
            if count==0 {ui.horizontal(|ui|{section(ui,"BẢNG MŨI KIM");ui.separator();ui.label(RichText::new(if selected.is_some(){"Đường này chưa có mũi. Chọn một đường may hoặc tạo mũi ở bảng bên phải."}else{"Chọn đường trên bản vẽ hoặc trong danh sách để xem tọa độ mũi kim."}).color(MUTED).size(13.));});return;}
            let i=selected.unwrap();let mut one=self.selected_stitch.min(count-1)+1;
            ui.horizontal(|ui|{
                section(ui,"MŨI KIM");
                if ui.add(egui::DragValue::new(&mut one).range(1..=count)).changed(){self.selected_stitch=one-1;self.sync_stitch();self.scroll_to_stitch=true;}
                ui.label(format!("/ {count}"));ui.separator();
                let before=if one>1 && self.relative {self.doc.entities[i].stitches[one-2]}else{Point::default()};
                let mut xy=[self.stitch_xy[0]-before.x,self.stitch_xy[1]-before.y];
                ui.label(if self.relative{"ΔX"}else{"X"});ui.add(egui::DragValue::new(&mut xy[0]).range(-100000.0..=100000.).speed(0.05).fixed_decimals(2).suffix(" mm"));
                ui.label(if self.relative{"ΔY"}else{"Y"});ui.add(egui::DragValue::new(&mut xy[1]).range(-100000.0..=100000.).speed(0.05).fixed_decimals(2).suffix(" mm"));
                self.stitch_xy=[xy[0]+before.x,xy[1]+before.y];let idx=one-1;
                let p=Point::new(self.stitch_xy[0],self.stitch_xy[1]);
                if ui.button("Cập nhật").clicked(){self.remember();let e=&mut self.doc.entities[i];e.stitches[idx]=p;e.plan=None;if idx==0{e.entry=None;}self.status="Đã sửa điểm kim. Đường bao giữ nguyên.".into();}
                if ui.button("Chèn sau").clicked(){self.remember();let e=&mut self.doc.entities[i];e.stitches.insert(idx+1,p);e.plan=None;for c in &mut e.codes{if c.index>idx{c.index+=1;}}self.selected_stitch=idx+1;self.sync_stitch();self.scroll_to_stitch=true;}
                if ui.add_enabled(count>1 || !self.doc.entities[i].points.is_empty(),Button::new("Xóa mũi")).clicked(){self.remember();let e=&mut self.doc.entities[i];e.stitches.remove(idx);e.plan=None;if idx==0{e.entry=None;}e.codes.retain(|c|c.index!=idx);for c in &mut e.codes{if c.index>idx{c.index-=1;}}self.sync_stitch();self.scroll_to_stitch=true;}
                ui.separator();ui.checkbox(&mut self.relative,"Tương đối").on_hover_text("So với mũi trước. Điểm đầu so với gốc tọa độ.");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{if ui.small_button("Ẩn bảng").clicked(){self.show_sequence=false;}});
            });
            let e=&self.doc.entities[i];let mut choice=None;let stride=22.;let offset=self.scroll_to_stitch.then_some((self.selected_stitch as f32*stride-22.).max(0.));self.scroll_to_stitch=false;
            let column=|ui:&Ui,r:Rect,k:usize,label:&str,color:Color32,mono:bool|{let x=[12.,105.,242.,378.,514.,670.][k];ui.painter_at(r).text(r.left_center()+Vec2::new(x,0.),Align2::LEFT_CENTER,label,if mono{FontId::monospace(12.)}else{FontId::proportional(12.5)},color);};
            let (head,_)=ui.allocate_exact_size(Vec2::new(ui.available_width(),20.),Sense::hover());ui.painter().rect_filled(head,3.,Color32::from_rgb(238,244,248));
            for (k,txt) in ["Thứ tự",if self.relative{"ΔX (mm)"}else{"X (mm)"},if self.relative{"ΔY (mm)"}else{"Y (mm)"},"Độ dài (mm)","Mã thao tác","Kiểm tra"].iter().enumerate(){column(ui,head,k,txt,MUTED,false);}
            let mut scroll=egui::ScrollArea::vertical().id_salt(("stitch_rows",e.id)).auto_shrink([false,false]);if let Some(off)=offset{scroll=scroll.vertical_scroll_offset(off);}
            ui.spacing_mut().item_spacing.y=0.;scroll.show_rows(ui,stride,e.stitches.len(),|ui,range|{
                for j in range {let p=e.stitches[j];let prev=if j>0{e.stitches[j-1]}else{Point::default()};let len=p.distance(prev);let is_bad=j>0&&(len+1e-8<self.doc.limits[0]||len>self.doc.limits[1]+1e-8);let outside=!self.doc.contains(p);
                    let (r,resp)=ui.allocate_exact_size(Vec2::new(ui.available_width(),stride),Sense::click());
                    let current=self.selected_stitch==j;let fg=if current{TEAL}else{INK};
                    if current || resp.hovered() || j%2==1{ui.painter().rect_filled(r,2.,if current{PALE}else if resp.hovered(){Color32::from_rgb(232,240,247)}else{Color32::from_rgb(248,250,252)});}
                    let delta=if self.relative{prev}else{Point::default()};
                    column(ui,r,0,&format!("{:05}",j+1),fg,true);column(ui,r,1,&format!("{:.3}",p.x-delta.x),fg,true);column(ui,r,2,&format!("{:.3}",p.y-delta.y),fg,true);
                    column(ui,r,3,&if j==0{"—".into()}else{format!("{len:.3}")},fg,true);
                    let codes=e.codes.iter().filter(|c|c.index==j).map(|c|if c.value!=0{format!("{} {}",code_label(&c.kind),c.value)}else{code_label(&c.kind).to_owned()}).collect::<Vec<_>>().join(", ");
                    if !codes.is_empty(){let mut cell=r;cell.max.x=cell.left()+664.;column(ui,cell,4,&codes,fg,false);}
                    if is_bad || outside{column(ui,r,5,if outside{"Ngoài khung"}else{"Độ dài ngoài giới hạn"},Color32::from_rgb(188,56,32),false);}
                    if resp.on_hover_text(if codes.is_empty(){format!("Mũi {}",j+1)}else{codes}).clicked(){choice=Some(j);}
                }
            });
            if let Some(j)=choice{self.selected_stitch=j;self.sync_stitch();}
        });
    }
}
