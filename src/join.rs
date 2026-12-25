//! Pick open ends by identity. A click near a line must never choose its far end.
use super::*;
use model::Entity;

#[cfg(test)]
mod tests;

const RADIUS: f32 = 12.;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Endpoint {
    pub id: u64,
    pub start: bool,
    pub point: Point,
    pub feed: bool,
}

pub(super) fn ends(e: &Entity) -> Option<[Endpoint; 2]> {
    let path = if e.points.len() >= 2 {
        &e.points
    } else {
        &e.stitches
    };
    if !e.visible || e.closed || path.len() < 2 {
        return None;
    }
    Some([true, false].map(|start| Endpoint {
        id: e.id,
        start,
        point: if start { path[0] } else { path[path.len() - 1] },
        feed: e.kind == "Feed",
    }))
}

// Return the position of the source's first point, even when the two
// endpoints coincide. Codes on both sides must survive at the shared needle.
fn append_path(dest: &mut Vec<Point>, src: &[Point]) -> usize {
    let shared = dest
        .last()
        .zip(src.first())
        .is_some_and(|(a, b)| a.distance(*b) < 1e-9);
    let skip = usize::from(shared);
    let offset = dest.len() - skip;
    dest.extend_from_slice(&src[skip..]);
    offset
}

/// The callers have oriented both open paths so the ends to join are last
/// and first. Never regenerate over hand-edited stitches or machine codes.
pub(super) fn merge(mut a: Entity, mut b: Entity) -> Result<Entity, String> {
    let recipe = match (a.plan, b.plan) {
        (Some(left), Some(right))
            if (Plan {
                start_lock: right.start_lock,
                end_lock: right.end_lock,
                ..left
            }) == right =>
        {
            Some(Plan {
                end_lock: right.end_lock,
                ..left
            })
        }
        (Some(plan), None) if b.stitches.is_empty() => Some(plan),
        (None, Some(plan)) if a.stitches.is_empty() => Some(plan),
        _ => None,
    }
    .filter(|_| a.codes.is_empty() && b.codes.is_empty());
    if recipe.is_none() && a.stitches.is_empty() != b.stitches.is_empty() {
        return Err("Một đường có mũi thủ công, đường kia chưa có mũi. Hãy tạo mũi cho đường còn lại trước khi nối.".into());
    }
    // A stitch-only path still supplies its full shape when appended to an
    // outline. Two stitch-only paths remain stitch-only.
    if a.points.is_empty() != b.points.is_empty() {
        if a.points.is_empty() {
            a.points.clone_from(&a.stitches);
        } else {
            b.points.clone_from(&b.stitches);
        }
    }
    append_path(&mut a.points, &b.points);
    if let Some(plan) = recipe {
        a.stitches = plan.generate(&a.points, false)?;
    } else {
        let offset = append_path(&mut a.stitches, &b.stitches);
        for mut code in b.codes {
            code.index += offset;
            a.codes.push(code);
        }
        if a.codes.iter().filter(|c| c.kind == "Tension").count() > 99 {
            return Err("Không thể nối vì mỗi đường chỉ hỗ trợ tối đa 99 mã sức căng.".into());
        }
    }
    if a.kind != "Feed" && !a.points.is_empty() {
        a.kind = "Polyline".into();
    }
    a.name = format!("{} + {}", a.name, b.name);
    a.plan = recipe;
    a.entry = None;
    Ok(a)
}

impl Editor {
    fn visible_ends(&self) -> impl Iterator<Item = Endpoint> + '_ {
        self.doc
            .entities
            .iter()
            .filter(|e| {
                e.kind == "Feed"
                    || (self.show_outlines && e.points.len() >= 2)
                    || (self.show_stitches && e.stitches.len() >= 2)
            })
            .filter_map(ends)
            .flatten()
    }

    fn join_target(&self, pos: Pos2, rect: Rect) -> Option<Endpoint> {
        // Use display units at any zoom. Resolve coincident ends in favor of
        // the other path on click two, without skipping the nearest marker.
        self.visible_ends()
            .filter_map(|end| {
                let at = self.screen(end.point, rect);
                let d = at.distance(pos);
                (rect.contains(at) && d <= RADIUS).then_some((end, d))
            })
            .min_by(|(a, da), (b, db)| {
                let priority = |e: &Endpoint| {
                    if let Some(first) = self.join_from {
                        (e.feed != first.feed, e.id == first.id, *e == first)
                    } else {
                        (false, Some(e.id) != self.selected, false)
                    }
                };
                da.total_cmp(db).then_with(|| priority(a).cmp(&priority(b)))
            })
            .map(|(end, _)| end)
    }

    pub(super) fn join_click(&mut self, pos: Pos2, rect: Rect) {
        let Some(target) = self.join_target(pos, rect) else {
            self.status = if self.visible_ends().next().is_none() {
                self.no_ends_hint().into()
            } else {
                "Bấm vào chấm tròn ở đầu đường. Lăn chuột để phóng to nếu các điểm nằm sát nhau."
                    .into()
            };
            return;
        };
        let Some(first) = self.join_from else {
            // Don't change the selection here. Opening the stitch table would
            // resize the canvas between the two clicks.
            self.join_from = Some(target);
            self.status =
                "Đã chọn điểm 1. Bấm đầu mút thứ hai để nối, chuột phải để chọn lại.".into();
            return;
        };
        if first == target {
            self.status = "Đây là điểm 1. Bấm đầu mút khác hoặc chuột phải để chọn lại.".into();
            return;
        }
        if first.feed != target.feed {
            self.status =
                "Chọn hai đầu đường may hoặc hai đầu đường chạy không. Điểm 1 vẫn được giữ.".into();
            return;
        }
        if first.id == target.id {
            self.select(Some(first.id));
            self.close_self();
        } else {
            self.join_paths(first, target);
        }
    }

    fn no_ends_hint(&self) -> &'static str {
        if self.doc.entities.iter().any(|e| ends(e).is_some()) {
            "Bật Đường vẽ hoặc Mũi kim để thấy đầu mút."
        } else if self.doc.entities.iter().any(|e| e.visible && e.closed) {
            "Đường đã kín. Dùng Chọn rồi bỏ dấu Khép kín đường."
        } else {
            "Vẽ hoặc hiện một đường hở để chọn đầu mút."
        }
    }

    pub(super) fn draw_join(&mut self, painter: &egui::Painter, rect: Rect, mouse: Option<Pos2>) {
        if self
            .join_from
            .is_some_and(|first| !self.visible_ends().any(|e| e == first))
        {
            self.set_tool(Tool::Join);
        }
        let first = self.join_from;
        let hover = mouse.and_then(|p| self.join_target(p, rect));
        let invalid = matches!((first, hover), (Some(a), Some(b)) if a.feed != b.feed);
        if mouse.is_some() {
            painter.ctx().set_cursor_icon(if invalid {
                egui::CursorIcon::NotAllowed
            } else if hover.is_some() {
                egui::CursorIcon::PointingHand
            } else {
                egui::CursorIcon::Crosshair
            });
        }
        let screen = |end: Endpoint| self.screen(end.point, rect);
        let mut any = false;
        for end in self.visible_ends() {
            any = true;
            let at = screen(end);
            if !rect.contains(at) {
                continue;
            }
            let compatible = first.is_none_or(|a| a.feed == end.feed);
            let col = if compatible {
                TEAL
            } else {
                Color32::from_gray(168)
            };
            painter.circle(at, 4., Color32::WHITE, Stroke::new(1.6_f32, col));
        }
        let mut hint = if !any {
            self.no_ends_hint().to_owned()
        } else if first.is_some() {
            "2/2   Chọn đầu mút thứ hai".to_owned()
        } else {
            "1/2   Chọn đầu mút thứ nhất".to_owned()
        };
        if let (Some(a), Some(pos)) = (first, mouse) {
            match hover {
                Some(_) if invalid => hint = "Không nối đường may với đường chạy không".into(),
                Some(b) if a != b => {
                    let action = if a.id == b.id {
                        "Khép đường"
                    } else {
                        "Nối hai đường"
                    };
                    hint = format!("2/2   {action}   ·   {:.2} mm", a.point.distance(b.point));
                    painter
                        .line_segment([screen(a), screen(b)], Stroke::new(4_f32, Color32::WHITE));
                    painter.line_segment([screen(a), screen(b)], Stroke::new(2.2_f32, TEAL));
                }
                _ => dashes(painter, screen(a), pos, BLUE),
            }
        }
        let marker = |at: Pos2, num: &str, color| {
            painter.circle(at, 9., color, Stroke::new(1.8_f32, Color32::WHITE));
            painter.text(
                at,
                Align2::CENTER_CENTER,
                num,
                FontId::proportional(12.),
                Color32::WHITE,
            );
        };
        if let Some(a) = first {
            marker(screen(a), "1", BLUE);
        }
        if let Some(b) = hover.filter(|b| Some(*b) != first && !invalid) {
            marker(screen(b), if first.is_some() { "2" } else { "1" }, TEAL);
        }
        let galley = painter.layout_no_wrap(hint, FontId::proportional(13.), Color32::WHITE);
        let mut badge = Rect::from_min_size(
            rect.min + Vec2::splat(12.),
            galley.size() + Vec2::new(20., 10.),
        );
        if mouse.is_some_and(|p| badge.expand(14.).contains(p))
            || first.is_some_and(|a| badge.expand(12.).contains(screen(a)))
        {
            badge = badge.translate(Vec2::new(0., rect.height() - badge.height() - 56.));
        }
        painter.rect_filled(badge, 6., NAVY);
        painter.galley(badge.min + Vec2::new(10., 5.), galley, Color32::WHITE);
    }
}
