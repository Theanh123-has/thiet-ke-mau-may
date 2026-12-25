use super::*;
use egui::{Id, Modal, RichText};
impl Editor {
    pub(super) fn blocked(&self) -> bool {
        self.confirm.is_some()
            || self.error.is_some()
            || self.replace.is_some()
            || self.dst_confirm
            || self.media_confirm
            || self.design_info
            || self.print_preview
            || self.rom_info.is_some()
            || self.offline_export.is_some()
            || self.checked.is_some()
            || self.inspector.is_some()
    }
    pub(super) fn save_print_png(&mut self) {
        let setup = self.print_setup;
        let bytes = match print::render_png(&self.doc, &setup, 150) {
            Ok(v) => v,
            Err(msg) => {
                self.error = Some(msg);
                return;
            }
        };
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Ảnh trang in PNG", &["png"])
            .set_file_name("ban-in.png")
            .save_file()
        {
            if !has_extension(&path, "png") {
                self.error = Some("Hãy chọn tên có đuôi .png.".into());
                return;
            }
            match formats::atomic_write(&path, &bytes) {
                Ok(()) => self.status = "Đã xuất ảnh trang in PNG (150 dpi).".into(),
                Err(e) => self.error = Some(e),
            }
        }
    }
    pub(super) fn dialogs(&mut self, ctx: &egui::Context) {
        if self.error.is_some() {
            let response = Modal::new(Id::new("error")).show(ctx, |ui| {
                ui.set_width(397.);
                ui.heading("Không thể hoàn tất");
                ui.label(self.error.as_deref().unwrap_or_default());
                ui.add_space(6.);
                if primary(ui, "Đóng", 92.).clicked() {
                    self.error = None;
                }
            });
            if response.should_close() {
                self.error = None;
            }
            return;
        }
        if let Some(action) = self.confirm {
            let response = Modal::new(Id::new("unsaved")).show(ctx, |ui| {
                ui.set_width(390.);
                ui.heading("Lưu thay đổi trước khi tiếp tục?");
                ui.label(format!("Mẫu “{}” có thay đổi chưa lưu.", self.doc.name));
                ui.horizontal(|ui| {
                    if primary(ui, "Lưu thay đổi", 120.).clicked() && self.save(false) {
                        self.confirm = None;
                        self.pending = Some(action);
                    }
                    if ui.button("Bỏ thay đổi").clicked() {
                        self.confirm = None;
                        self.pending = Some(action);
                    }
                    if ui.button("Hủy").clicked() {
                        self.confirm = None;
                        self.dropped = None;
                    }
                });
            });
            if response.should_close() {
                self.confirm = None;
                self.dropped = None;
            }
            return;
        }
        if let Some(all) = self.replace {
            let response=Modal::new(Id::new("replace")).show(ctx,|ui|{ui.set_width(403.);ui.heading("Tạo lại mũi từ đường vẽ?");ui.label(if all{"Mũi chỉnh tay và mã trên các đường vẽ đang hiện sẽ bị thay thế. Đường kim rời và chạy không được giữ nguyên."}else{"Mũi đã chỉnh và mã thao tác trên đường đang chọn sẽ bị thay thế."});ui.label("Bạn có thể hoàn tác bằng Ctrl+Z.");
                ui.horizontal(|ui|{if primary(ui,"Tạo lại mũi",135.).clicked(){self.replace=None;self.apply_plan(all);}
if ui.button("Hủy").clicked(){self.replace=None;}});
            });
            if response.should_close() {
                self.replace = None;
            }
            return;
        }
        if let Some(action) = self.offline_export {
            let sew = matches!(action, Action::ExportSew);
            let mut save = false;
            let response=Modal::new(Id::new("exchange")).show(ctx,|ui|{
                ui.set_width(466.);
                ui.heading(if sew {"Xuất SEW công nghiệp (BIL)"}else{"Xuất hình học Brother EMB"});
                ui.colored_label(Color32::from_rgb(171,78,24),"Thử nghiệm · chỉ dùng để đối chiếu trên máy tính");
                ui.label(format!("{} đường đang hiện  ·  {} điểm kim  ·  {}",self.doc.entities.iter().filter(|e| e.visible).count(), self.visible_count(),self.doc.machine));
                ui.separator();
                if sew {
                    ui.label("Một màu, bước tọa độ 0,05 mm, đảo trục Y. Điểm đầu mỗi đường xác định vị trí. Thêm chạy không khi chuyển đường và mã F4/FD khi cần. Không tự co mẫu hay tự bỏ mũi trùng.");
                    ui.label("Chỉ xuất biến thể BIL đã thử trên máy tính. Chưa kiểm chứng với bộ điều khiển Brother hoặc Supreme. Không dùng trực tiếp để vận hành máy.");
                }else{
                    ui.label("Chỉ lưu các đoạn kim và chạy không đang hiện, làm tròn đến 0,0025 mm. Không giữ đường bao tham số, ảnh, màu, ghi chú hoặc mã điều khiển. Không dùng cho Wilcom.");
                    ui.label("Chưa xác nhận PS-300B 2.66 mở được tệp này. Giữ bản .psdesign để tiếp tục chỉnh sửa.");
                }
                ui.label("Ứng dụng kiểm tra lại dữ liệu trước khi lưu. Chọn tên tệp mới để giữ nguyên bản gốc.");
                ui.horizontal(|ui|{
                    if primary(ui,"Lưu bản thử…",138.).clicked(){save=true;}
                    if ui.button("Hủy").clicked(){self.offline_export=None;}
                });
            });
            if response.should_close() {
                self.offline_export = None;
            }
            if save {
                self.offline_export = None;
                self.save_exchange(sew);
            }
            return;
        }
        if self.dst_confirm {
            let response=Modal::new(Id::new("dst_confirm")).show(ctx,|ui|{ui.set_width(440.);ui.heading("Xuất mũi Tajima DST");ui.label(format!("{} mũi đang hiện. Các đường ẩn sẽ không được xuất.",self.visible_count()));
                ui.label("Tọa độ làm tròn đến 0,1 mm. Khi các đường cách nhau, ứng dụng thêm bước nhảy tới đầu đường. Đổi màu cần gắn mã ngay tại mũi. Màu hiển thị, đường bao và ảnh nền không nằm trong DST.");
                ui.label("Chỉ dùng để trao đổi dữ liệu. Hãy kiểm tra tỉ lệ, trục, khung và đường chạy trên bộ điều khiển trước khi may. Chưa thử trên máy thật.");
                ui.horizontal(|ui|{if primary(ui,"Chọn nơi lưu…",142.).clicked(){self.dst_confirm=false;self.save_dst();}
if ui.button("Hủy").clicked(){self.dst_confirm=false;}});
            });
            if response.should_close() {
                self.dst_confirm = false;
            }
            return;
        }
        if let Some(r) = self.checked {
            let response=Modal::new(Id::new("review")).show(ctx,|ui|{
                ui.set_width(417.);ui.heading("Kiểm tra mẫu may");
                let n=self.visible_count();let issues=r.issues();ui.colored_label(if issues==0 && n>0{TEAL}else{Color32::from_rgb(179,76,32)},if n==0{"Chưa có mũi may đang hiện.".to_string()}else if issues==0{"Không phát hiện điểm vượt giới hạn đang đặt.".to_string()}else{format!("Có {issues} cảnh báo cần kiểm tra.")});
                ui.separator();egui::Grid::new("review_values").num_columns(2).spacing([25.,5.]).show(ui,|ui|{
                    for (name,val) in [("Máy / khung",self.doc.machine.clone()),("Khung may",format!("{} × {} mm",self.doc.area[0],self.doc.area[1])),("Giới hạn mũi",format!("{:.2} – {:.2} mm",self.doc.limits[0],self.doc.limits[1])),("Điểm kim đang hiện",if self.doc.max_stitches>0{format!("{n} / {}",self.doc.max_stitches)}else{n.to_string()}),("Mũi vượt số lượng",r.over_count.to_string()),("Dài đường kim",format!("{:.2} mm",r.length)),("Mũi dài nhất",format!("{:.2} mm",r.longest)),("Điểm chạy không",r.feeds.to_string()),("Mã thao tác",r.codes.to_string()),("Điểm ngoài khung",r.outside.to_string()),("Mũi ngắn / dài",format!("{} / {}",r.short,r.long)),("Đường chưa có mũi",r.empty.to_string())]{ui.label(name);ui.strong(val);ui.end_row();}
                });ui.separator();ui.label("Chỉ xét các đường đang hiện. Phép kiểm tra hình học này chưa xác nhận an toàn thiết bị hoặc khả năng đọc tệp của máy.");ui.add_space(4.);
                ui.horizontal(|ui|{if let Some((id,k))=r.first {if primary(ui,"Tới cảnh báo đầu tiên",170.).clicked(){self.checked=None;self.select(Some(id));self.selected_stitch=k;self.sync_stitch();self.show_sequence=true;self.scroll_to_stitch=true;self.fit_frame=false;self.fit_pending=true;}}
                    if ui.button("Sửa giới hạn…").clicked(){self.checked=None;self.open_frame();}
if ui.button("Đóng").clicked(){self.checked=None;}});
            });
            if response.should_close() {
                self.checked = None;
            }
            return;
        }
        if let Some((name, t)) = &self.inspector {
            let mut close = false;
            let mut take_copy = false;
            let mut save_codes = false;
            let r=Modal::new(Id::new("sew")).show(ctx,|ui|{
                ui.set_width(630_f32.min(ctx.screen_rect().width()-100.));
                ui.horizontal(|ui|{ui.heading("SEW công nghiệp");ui.label(RichText::new("CHỈ ĐỌC").strong().color(TEAL));ui.separator();ui.label(name);});
                ui.label(format!("{} nhóm dịch chuyển   /   {} bản ghi trục   /   {} mã điều khiển",t.path.len()-1,t.raw_axes,t.controls.len()));
                let (rect,_)=ui.allocate_exact_size(Vec2::new(ui.available_width(),(ctx.screen_rect().height()-350.).clamp(140.,390.)),Sense::hover());
                let p=ui.painter_at(rect);p.rect_filled(rect,5.,Color32::from_rgb(242,247,250));
                let [x0,y0,x1,y1]=t.bounds;let w=(x1-x0)as f64/20.;let h=(y1-y0)as f64/20.;let scale=((rect.width()-46.)/w.max(0.1)as f32).min((rect.height()-46.)/h.max(0.1)as f32);
                let screen=|q:Point|rect.center()+Vec2::new((q.x-(x0+x1)as f64/40.)as f32,(-q.y-(y0+y1)as f64/40.)as f32)*scale;
                for pair in t.path.windows(2){let (pt,sew)=pair[1];p.line_segment([screen(pair[0].0),screen(pt)],if sew{Stroke::new(1.45_f32,TEAL)}else{Stroke::new(0.85_f32,Color32::from_rgb(210,125,40))});}
                p.circle_filled(screen(t.path[0].0),3.5,NAVY);
                ui.horizontal(|ui|{ui.colored_label(TEAL,"Đường may");ui.colored_label(Color32::from_rgb(170,91,18),"Chạy không");ui.label(format!("Khung bao  {w:.2} × {h:.2} mm"));});
                ui.label("Khung bao và tổng kiểm tra khớp. Tạm dùng 0,05 mm/bước. Nhóm dịch chuyển chưa xác nhận là số mũi kim trên máy.");
                let codes=t.controls.iter().map(|(_,c,a)|format!("{c:02X} {a:02X}")).collect::<std::collections::BTreeSet<_>>().into_iter().collect::<Vec<_>>().join(" · ");
                ui.add(egui::Label::new(RichText::new(format!("Mã gốc   {codes}")).size(12.5).color(MUTED)).truncate()).on_hover_text(codes);
                ui.separator();
                ui.label("Chép hình vào bản vẽ sẽ bỏ mã điều khiển và thêm điểm đầu mỗi đoạn. Tệp gốc được giữ nguyên.");
                ui.horizontal(|ui|{
                    ui.checkbox(&mut self.sew_center,"Căn tâm khung");
                    if primary(ui,"Chép hình vào bản vẽ",164.).clicked(){take_copy=true;}
                    if ui.button("Lưu bảng mã CSV…").clicked(){save_codes=true;}
                    if ui.button("Đóng").clicked(){close=true;}
                });
            });
            if save_codes {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("CSV", &["csv"])
                    .set_file_name("ma-sew.csv")
                    .save_file()
                {
                    if !has_extension(&path, "csv") {
                        self.error = Some("Hãy chọn tệp .csv.".into());
                    } else if let Err(e) = formats::atomic_write(&path, t.report().as_bytes()) {
                        self.error = Some(e);
                    } else {
                        self.status = "Đã lưu các mã SEW theo thứ tự bản ghi gốc.".into();
                    }
                }
            }
            if take_copy {
                let copy = t.geometry(name, self.sew_center.then_some(self.doc.frame_center));
                let note = copy.comment.clone();
                if self.merge_document(copy) {
                    if !self.doc.comment.is_empty() {
                        self.doc.comment.push('\n');
                    }
                    self.doc.comment.push_str(&note);
                    self.status = "Đã chép hình học SEW, bỏ mã máy. Ctrl+Z để hoàn tác.".into();
                    close = true;
                }
            }
            if r.should_close() || close {
                self.inspector = None;
            }
            return;
        }
        if self.media_confirm {
            let template = self
                .machine_catalog
                .find(&self.doc.machine)
                .and_then(|p| p.template.clone());
            let mut write = false;
            let response = Modal::new(Id::new("media")).show(ctx, |ui| {
                ui.set_width(466.);
                ui.heading("Ghi ra phương tiện máy");
                ui.colored_label(Color32::from_rgb(171, 78, 24), "Thử nghiệm · xuất tệp .SEW vào thư mục, chưa xác nhận trên máy thật");
                ui.label(format!(
                    "Máy: {}   ·   Mẫu tên: {}",
                    self.doc.machine,
                    template.as_deref().unwrap_or("ISMS0***.SEW (mặc định)")
                ));
                ui.label("Tệp được đặt số thứ tự trống tiếp theo trong thư mục bạn chọn (USB, thẻ nhớ, ổ đĩa) và không bao giờ ghi đè tệp cũ. Ứng dụng không tự truyền qua cổng máy và không ghi EPROM.");
                ui.horizontal(|ui| {
                    if primary(ui, "Chọn thư mục và ghi…", 196.).clicked() {
                        write = true;
                    }
                    if ui.button("Hủy").clicked() {
                        self.media_confirm = false;
                    }
                });
            });
            if response.should_close() {
                self.media_confirm = false;
            }
            if write {
                self.media_confirm = false;
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    match machine::write_media(&self.doc, template.as_deref(), &dir) {
                        Ok(p) => {
                            self.status = format!(
                                "Đã ghi {} vào phương tiện. Hãy đọc lại trên máy và kiểm tra trước khi may.",
                                p.display()
                            );
                        }
                        Err(e) => self.error = Some(e),
                    }
                }
            }
            return;
        }
        if self.design_info {
            let needle: usize = self
                .doc
                .entities
                .iter()
                .filter(|e| e.kind != "Feed")
                .map(|e| e.stitches.len())
                .sum();
            let feeds: usize = self
                .doc
                .entities
                .iter()
                .filter(|e| e.kind == "Feed")
                .map(|e| e.points.len())
                .sum();
            let codes: usize = self.doc.entities.iter().map(|e| e.codes.len()).sum();
            let bounds = match self.doc.bounds() {
                Some((a, b)) => format!(
                    "{:.2} × {:.2} mm  (X {:.2} … {:.2}, Y {:.2} … {:.2})",
                    b.x - a.x,
                    b.y - a.y,
                    a.x,
                    b.x,
                    a.y,
                    b.y
                ),
                None => "Chưa có hình học".to_string(),
            };
            let response = Modal::new(Id::new("design_info")).show(ctx, |ui| {
                ui.set_width(460.);
                ui.heading("Thông tin mẫu");
                ui.separator();
                egui::Grid::new("design_info_values")
                    .num_columns(2)
                    .spacing([25., 5.])
                    .show(ui, |ui| {
                        for (name, val) in [
                            ("Tên mẫu".to_string(), self.doc.name.clone()),
                            ("Máy".to_string(), self.doc.machine.clone()),
                            (
                                "Khung may".to_string(),
                                format!("{} × {} mm", self.doc.area[0], self.doc.area[1]),
                            ),
                            (
                                "Tâm khung".to_string(),
                                format!("{:.2}, {:.2}", self.doc.frame_center.x, self.doc.frame_center.y),
                            ),
                            (
                                "Giới hạn mũi".to_string(),
                                format!("{:.2} – {:.2} mm", self.doc.limits[0], self.doc.limits[1]),
                            ),
                            (
                                "Tối đa".to_string(),
                                if self.doc.max_stitches > 0 {
                                    format!("{} mũi", self.doc.max_stitches)
                                } else {
                                    "Không giới hạn".to_string()
                                },
                            ),
                            ("Số đường".to_string(), self.doc.entities.len().to_string()),
                            ("Điểm kim".to_string(), needle.to_string()),
                            ("Điểm chạy không".to_string(), feeds.to_string()),
                            ("Mã thao tác".to_string(), codes.to_string()),
                            ("Khung bao".to_string(), bounds.clone()),
                        ] {
                            ui.label(name);
                            ui.strong(val);
                            ui.end_row();
                        }
                    });
                if !self.doc.comment.trim().is_empty() {
                    ui.separator();
                    ui.label("Ghi chú");
                    ui.label(&self.doc.comment);
                }
                ui.separator();
                ui.label("Thông tin chỉ đọc từ bản vẽ hiện tại.");
                if ui.button("Đóng").clicked() {
                    self.design_info = false;
                }
            });
            if response.should_close() {
                self.design_info = false;
            }
            return;
        }
        if self.print_preview {
            let mut close = false;
            let mut export = false;
            let response = Modal::new(Id::new("print_preview")).show(ctx, |ui| {
                ui.set_width(640_f32.min(ctx.screen_rect().width() - 80.));
                ui.heading("Xem trước khi in");
                let (pw, ph) = print::page_mm(&self.print_setup);
                ui.label(format!(
                    "Trang A4 {pw:.0} × {ph:.0} mm{}",
                    if self.print_setup.actual_size {
                        " · tỉ lệ thật 1:1"
                    } else {
                        " · vừa trang"
                    }
                ));
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.print_setup.landscape, "Ngang");
                    ui.checkbox(&mut self.print_setup.actual_size, "Tỉ lệ thật");
                    ui.checkbox(&mut self.print_setup.show_frame, "Khung may");
                    ui.checkbox(&mut self.print_setup.show_outlines, "Đường vẽ");
                    ui.checkbox(&mut self.print_setup.show_stitches, "Mũi kim");
                });
                let height = (ctx.screen_rect().height() - 380.).clamp(170., 400.);
                let (rect, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
                let lay = print::layout(&self.doc, &self.print_setup, 96);
                let page_w = rect.width().min(height * pw as f32 / ph as f32);
                let page_h = page_w * ph as f32 / pw as f32;
                let page = Rect::from_center_size(rect.center(), Vec2::new(page_w, page_h));
                let p = ui.painter_at(rect);
                p.rect_filled(page, 3., Color32::WHITE);
                let sx = page_w / lay.width as f32;
                let sy = page_h / lay.height as f32;
                let map = |pt: Point| {
                    let (x, y) = lay.to_px(pt);
                    Pos2::new(page.left() + x as f32 * sx, page.top() + y as f32 * sy)
                };
                let border = |p: &egui::Painter, a: Pos2, b: Pos2, color: Color32| {
                    p.line_segment([a, Pos2::new(b.x, a.y)], Stroke::new(1.2_f32, color));
                    p.line_segment(
                        [Pos2::new(b.x, a.y), b],
                        Stroke::new(1.2_f32, color),
                    );
                    p.line_segment([b, Pos2::new(a.x, b.y)], Stroke::new(1.2_f32, color));
                    p.line_segment(
                        [Pos2::new(a.x, b.y), a],
                        Stroke::new(1.2_f32, color),
                    );
                };
                border(&p, page.min, page.max, Color32::from_gray(120));
                if self.print_setup.show_frame {
                    let (flo, fhi) = self.doc.frame_bounds();
                    border(&p, map(fhi), map(flo), TEAL);
                }
                for e in self.doc.entities.iter().filter(|e| e.visible) {
                    if self.print_setup.show_outlines && e.points.len() > 1 {
                        for w in e.points.windows(2) {
                            p.line_segment(
                                [map(w[0]), map(w[1])],
                                Stroke::new(0.8_f32, Color32::from_gray(150)),
                            );
                        }
                        if e.closed && e.points.len() > 2 {
                            p.line_segment(
                                [map(*e.points.last().unwrap()), map(e.points[0])],
                                Stroke::new(0.8_f32, Color32::from_gray(150)),
                            );
                        }
                    }
                    if self.print_setup.show_stitches {
                        let feed = e.kind == "Feed";
                        let pts: &[Point] = if feed { &e.points } else { &e.stitches };
                        let color = if feed {
                            Color32::from_rgb(217, 119, 6)
                        } else {
                            TEAL
                        };
                        for (i, w) in pts.windows(2).enumerate() {
                            if feed && i % 2 == 1 {
                                continue;
                            }
                            p.line_segment(
                                [map(w[0]), map(w[1])],
                                Stroke::new(1.1_f32, color),
                            );
                        }
                    }
                }
                ui.horizontal(|ui| {
                    if primary(ui, "Xuất PNG…", 120.).clicked() {
                        export = true;
                    }
                    if ui.button("Đóng").clicked() {
                        close = true;
                    }
                });
            });
            if response.should_close() || close {
                self.print_preview = false;
            }
            if export {
                self.print_preview = false;
                self.save_print_png();
            }
            return;
        }
        if let Some(report) = self.rom_info.as_ref().map(|info| info.report()) {
            let response = Modal::new(Id::new("rom_info")).show(ctx, |ui| {
                ui.set_width(520.);
                ui.heading("Thông tin ROM");
                ui.label(report);
                if ui.button("Đóng").clicked() {
                    self.rom_info = None;
                }
            });
            if response.should_close() {
                self.rom_info = None;
            }
            return;
        }
        if self.input_open {
            let mut open = true;
            let mut add = false;
            let mut finish = false;
            egui::Window::new("Nhập tọa độ điểm")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label(format!("Công cụ hiện tại  ·  {}", self.tool.label()));
                    ui.checkbox(&mut self.input_relative, "Tính từ điểm vừa nhập");
                    ui.horizontal(|ui| {
                        ui.label("X");
                        ui.add(
                            egui::DragValue::new(&mut self.input_xy[0])
                                .range(-1e5..=1e5)
                                .speed(0.1)
                                .suffix(" mm"),
                        );
                        ui.label("Y");
                        ui.add(
                            egui::DragValue::new(&mut self.input_xy[1])
                                .range(-1e5..=1e5)
                                .speed(0.1)
                                .suffix(" mm"),
                        );
                    });
                    ui.horizontal(|ui| {
                        if primary(ui, "Thêm điểm", 107.).clicked() {
                            add = true;
                        }
                        if ui.button("Kết thúc đường").clicked() {
                            finish = true;
                        }
                    });
                });
            self.input_open = open;
            if add {
                if matches!(self.tool, Tool::Select | Tool::Vertex | Tool::Join) {
                    self.set_tool(Tool::Polyline);
                }
                let p = if self.input_relative {
                    self.draft.last().copied().unwrap_or_default()
                } else {
                    Point::default()
                };
                self.canvas_click(
                    Point::new(p.x + self.input_xy[0], p.y + self.input_xy[1]),
                    ctx.screen_rect(),
                );
                if self.draft.is_empty() {
                    self.input_open = false;
                }
            }
            if finish {
                self.finish_draft();
                self.input_open = false;
            }
        }
        if self.generator {
            self.pattern_dialog(ctx);
        }
        if self.frame_dialog {
            self.machine_dialog(ctx);
        }
        if self.about {
            egui::Window::new("Sử dụng Thiết kế mẫu may").open(&mut self.about).default_width(470.).collapsible(false).show(ctx,|ui|{
            ui.heading(concat!("Thiết kế mẫu may  ·  ", env!("CARGO_PKG_VERSION")));ui.label("Trình soạn mẫu may độc lập, dùng đơn vị mm và chiều Y dương hướng lên.");ui.label("Tác giả: Thế Anh TCE");ui.separator();
            ui.label("Nhấn N hoặc chọn Nối 2 điểm. Bấm hai đầu mút của hai đường để ghép, hoặc hai đầu của cùng một đường để khép. Chuột phải để chọn lại, Esc để thoát.");
            ui.label("Chọn công cụ rồi bấm trên lưới hoặc bấm P để nhập tọa độ. Enter hay chuột phải để xong đường. Esc để hủy. Lăn chuột để phóng to, giữ nút giữa để kéo. Bấm F để vừa mẫu, Space để chạy chậm.");
            ui.label("Ctrl+N, O, S để tạo, mở và lưu. Ctrl+Z, Y để hoàn tác và làm lại. Ctrl+C, X, V để sao chép, cắt và dán trong ứng dụng. Ctrl+M để đặt khung.");ui.separator();
            ui.label("Lưu .psdesign để giữ đường, mũi, mã và ảnh. Mở DXF, DST, DSB, DSZ. Xem ảnh tham chiếu Wilcom EMB. Xem và chép hình học SEW công nghiệp hoặc một số mẫu Brother EMB. Đọc thông tin tệp ROM .bin/.rom.");
            ui.label("Xuất DXF, DST, CSV, Brother EMB và SEW thử nghiệm; ghi SEW ra thư mục phương tiện theo mẫu tên PRM; xem trước và xuất PNG trang in A4. Chưa xác nhận tương thích máy thật. Không truyền qua cổng máy, không ghi EPROM/ROM.");
        });
        }
    }
    fn machine_dialog(&mut self, ctx: &egui::Context) {
        let mut open = true;
        let mut apply = false;
        egui::Window::new("Khung may và giới hạn mũi")
          .open(&mut open).default_width(525.).collapsible(false).resizable(false).show(ctx,|ui|{
            ui.horizontal(|ui|{
                ui.strong(format!("{} cấu hình máy",self.machine_catalog.items.len()));
                if self.machine_catalog.skipped>0 {ui.label(format!("({} tệp bỏ qua)", self.machine_catalog.skipped));}
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                    if ui.button("Chọn thư mục PRM…").clicked(){
                        if let Some(folder)=rfd::FileDialog::new().pick_folder(){match machine::Catalog::load(&folder){
                            Ok(list)=>{self.machine_catalog=list; self.machine_search.clear();}, Err(e)=>self.error=Some(e),
                        }}
                    }
                });
            });
            if !self.machine_catalog.items.is_empty(){
                ui.add(egui::TextEdit::singleline(&mut self.machine_search).desired_width(f32::INFINITY).hint_text("Tìm model, ví dụ BAS-342H hoặc KE430…"));
                let key=|s:&str|s.chars().filter(char::is_ascii_alphanumeric).flat_map(char::to_uppercase).collect::<String>();
                let search=key(&self.machine_search);
                egui::ScrollArea::vertical().id_salt("prm-list").max_height(126.).min_scrolled_height(80.).auto_shrink([false,false]).show(ui,|ui|{
                    let mut n=0;
                    for p in &self.machine_catalog.items{
                        if !key(&p.label).contains(&search)&&!key(&p.model).contains(&search){continue;}
                        n+=1;
                        ui.horizontal(|ui|{
                            let selected=self.frame_machine==p.model && self.frame_area==p.area && self.frame_center==p.center;
                            if ui.add_sized([205.,21.],egui::Button::new(&p.label).selected(selected)).clicked(){
                                self.frame_area=p.area;self.frame_machine=p.model.clone();self.frame_center=p.center;self.frame_max=p.count;self.frame_limits=p.limits;
                            }
                            ui.add_sized([153.,21.],egui::Label::new(format!("{} × {} mm",p.area[0],p.area[1])));
                            ui.label(format!("{} mũi", p.count));
                        });
                    }
                    if n==0{ui.label("Không tìm thấy model trùng khớp.");}
                });
            }
            ui.separator();
            ui.horizontal(|ui|{
                ui.label("Tên");ui.add(egui::TextEdit::singleline(&mut self.frame_machine).desired_width(133.));
                for (w,h) in [(100,60),(200,100),(300,200),(600,400)]{if ui.button(format!("{w} × {h}")).clicked(){
                    self.frame_area=[w as f64,h as f64];self.frame_machine=format!("Khung {w} × {h}"); self.frame_center=Point::default();self.frame_max=0;self.frame_limits=[0.05,12.7];
                }}
            });
            egui::Grid::new("bounds").num_columns(4).spacing([12.,6.]).show(ui,|ui|{
                for k in 0..2{ui.label(["Rộng","Cao"][k]);ui.add(egui::DragValue::new(&mut self.frame_area[k]).speed(0.1).range(1.0..=10000.).max_decimals(3).suffix(" mm"));}ui.end_row();
                for (label,x) in [("Tâm X",&mut self.frame_center.x),("Tâm Y",&mut self.frame_center.y)]{ui.label(label);ui.add(egui::DragValue::new(x).range(-10000.0..=10000.).speed(0.05).max_decimals(3).suffix(" mm"));}ui.end_row();
                for k in 0..2{ui.label(["Mũi ngắn nhất","Mũi dài nhất"][k]);ui.add(egui::DragValue::new(&mut self.frame_limits[k]).speed(0.05).range(0.05..=20.).fixed_decimals(2).suffix(" mm"));}ui.end_row();
                ui.label("Tối đa");ui.add(egui::DragValue::new(&mut self.frame_max).range(0..=5_000_000).suffix(" mũi"));ui.label("0 = không giới hạn");ui.end_row();
            });
            if let Some(prm)=self.machine_catalog.find(&self.frame_machine){
                if self.frame_area!=prm.area || self.frame_center!=prm.center || self.frame_limits!=prm.limits || self.frame_max!=prm.count{ui.colored_label(Color32::from_rgb(175,80,30),"Đã chỉnh khác thông số PRM.");}
                else if let Some(pattern)=&prm.template {ui.label(RichText::new(format!("Tên tệp tham khảo   {pattern}")).size(12.5).color(MUTED));}
            }
            ui.label("Thông số PRM chỉ để đối chiếu. Kiểm tra lại vùng kẹp, gốc tọa độ và giới hạn trên máy. Bản vẽ giữ nguyên kích thước.");
            ui.horizontal(|ui|{if primary(ui,"Áp dụng",120.).clicked(){apply=true;}
                if ui.button("Đưa tâm về 0, 0").clicked(){self.frame_center=Point::default();}});
        });
        self.frame_dialog = open;
        if apply {
            if self.frame_limits[0] > self.frame_limits[1] {
                self.error = Some("Độ dài tối thiểu đang lớn hơn tối đa.".into());
                return;
            }
            self.remember();
            self.doc.area = self.frame_area;
            self.doc.machine = self.frame_machine.clone();
            self.doc.frame_center = self.frame_center;
            self.doc.limits = self.frame_limits;
            self.doc.max_stitches = self.frame_max;
            self.frame_dialog = false;
            self.fit_frame = true;
            self.fit_pending = true;
            let report = Review::check(&self.doc);
            self.status = format!(
                "Đã chọn {}. Có {} cảnh báo trên các đường đang hiện.",
                self.doc.machine,
                report.issues()
            );
        }
    }
    fn pattern_dialog(&mut self, ctx: &egui::Context) {
        let mut open = true;
        let mut create = false;
        egui::Window::new("Tạo hình theo kích thước")
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                const LABELS: [&str; 5] = [
                    "Hình chữ nhật",
                    "Hình elip",
                    "Đa giác đều",
                    "Vòng tròn đồng tâm",
                    "Đính bọ zigzag",
                ];
                egui::ComboBox::from_id_salt("preset")
                    .selected_text(LABELS[self.gen_kind])
                    .width(218.)
                    .show_ui(ui, |ui| {
                        for (k, label) in LABELS.iter().enumerate() {
                            if ui.selectable_value(&mut self.gen_kind, k, *label).clicked() {
                                self.gen_size = if k == 4 { [20., 3.] } else { [80., 60.] };
                            }
                        }
                    });
                egui::Grid::new("shape-size").show(ui, |ui| {
                    ui.label(if self.gen_kind == 2 || self.gen_kind == 3 {
                        "Đường kính"
                    } else {
                        "Chiều rộng"
                    });
                    ui.add(
                        egui::DragValue::new(&mut self.gen_size[0])
                            .range(1.0..=10000.)
                            .speed(0.1)
                            .suffix(" mm"),
                    );
                    ui.end_row();
                    if !matches!(self.gen_kind, 2 | 3) {
                        ui.label("Chiều cao");
                        ui.add(
                            egui::DragValue::new(&mut self.gen_size[1])
                                .range(0.1..=if self.gen_kind == 4 { 50. } else { 10000. })
                                .speed(0.1)
                                .suffix(" mm"),
                        );
                        ui.end_row();
                    }
                    if matches!(self.gen_kind, 2 | 3) {
                        ui.label(if self.gen_kind == 2 {
                            "Số cạnh"
                        } else {
                            "Số vòng"
                        });
                        ui.add(egui::DragValue::new(&mut self.gen_count).range(3..=100));
                        ui.end_row();
                    }
                });
                ui.label("Hình mới đặt tại tâm khung may.");
                if primary(ui, "Tạo hình", 135.).clicked() {
                    create = true;
                }
            });
        self.generator = open;
        if !create {
            return;
        }
        let [w, h] = self.gen_size;
        let origin = self.doc.frame_center;
        let a = Point::new(origin.x - w / 2., origin.y - h / 2.);
        let b = Point::new(origin.x + w / 2., origin.y + h / 2.);
        match self.gen_kind {
            0 => self.add_shape(model::rectangle(a, b), true, "Rectangle"),
            1 => self.add_shape(ellipse(a, b), true, "Ellipse"),
            2 => self.add_shape(
                (0..self.gen_count)
                    .map(|i| {
                        let t = std::f64::consts::TAU * i as f64 / self.gen_count as f64;
                        Point::new(origin.x + w / 2. * t.cos(), origin.y + w / 2. * t.sin())
                    })
                    .collect(),
                true,
                "Polygon",
            ),
            3 => {
                let mut d = self.doc.clone();
                let mut count = d.stitch_count();
                for k in 1..=self.gen_count {
                    let points =
                        model::circle(origin, w / 2. * k as f64 / self.gen_count as f64, 128);
                    let id = d.add_entity(points, true, "Circle");
                    let e = d.entities.last_mut().unwrap();
                    e.name = format!("Vòng {id}");
                    if self.auto_stitch {
                        match self.plan.generate(&e.points, true) {
                            Ok(v) => {
                                count += v.len();
                                if count > 5_000_000 {
                                    self.error = Some("Quá nhiều điểm kim.".into());
                                    return;
                                }
                                e.stitches = v;
                                e.plan = Some(self.plan);
                            }
                            Err(msg) => {
                                self.error = Some(msg);
                                return;
                            }
                        }
                    }
                }
                if let Err(e) = d.validate() {
                    self.error = Some(e);
                    return;
                }
                self.remember();
                self.doc = d;
                self.select(self.doc.entities.last().map(|e| e.id));
            }
            _ => {
                let old = self.auto_stitch;
                self.auto_stitch = true;
                self.plan = Plan {
                    mode: stitch::Mode::Zigzag,
                    pitch: 0.6,
                    width: h,
                    start_lock: true,
                    end_lock: true,
                    ..Default::default()
                };
                self.add_shape(
                    vec![
                        Point::new(origin.x - w / 2., origin.y),
                        Point::new(origin.x + w / 2., origin.y),
                    ],
                    false,
                    "Line",
                );
                self.auto_stitch = old;
            }
        }
        if self.error.is_none() {
            self.fit_frame = false;
            self.fit_pending = true;
            self.generator = false;
        }
    }
}
