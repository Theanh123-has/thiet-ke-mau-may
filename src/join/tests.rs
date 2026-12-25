use super::*;
use egui::{Context, Event, Modifiers, RawInput};

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn editor() -> Editor {
    let mut ed = Editor::with_document(false, None);
    ed.set_tool(Tool::Join);
    ed.zoom = 5.;
    ed
}

fn area() -> Rect {
    Rect::from_min_size(Pos2::ZERO, Vec2::new(1040., 680.))
}

fn frame(ed: &mut Editor, ctx: &Context, events: Vec<Event>) -> (Rect, egui::FullOutput) {
    let input = RawInput {
        screen_rect: Some(area()),
        events,
        ..RawInput::default()
    };
    let mut canvas = Rect::NOTHING;
    let output = ctx.run(input, |ctx| {
        ed.shortcuts(ctx);
        ed.top(ctx);
        ed.status_panel(ctx);
        ed.sequence(ctx);
        ed.left(ctx);
        ed.right(ctx);
        canvas = ctx.available_rect();
        ed.canvas(ctx);
        if let Some(a) = ed.action.take() {
            ed.execute(a, ctx);
        }
    });
    (canvas, output)
}

fn label_position(output: &egui::FullOutput, text: &str) -> Pos2 {
    output
        .shapes
        .iter()
        .find_map(|item| match &item.shape {
            egui::Shape::Text(label) if label.galley.text() == text => {
                Some(label.pos + label.galley.size() * 0.5)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("Missing label: {text}"))
}

fn click(ed: &mut Editor, ctx: &Context, pos: Pos2, button: PointerButton) {
    for pressed in [true, false] {
        frame(
            ed,
            ctx,
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
    }
}

fn key(ed: &mut Editor, ctx: &Context, key: Key) {
    for pressed in [true, false] {
        frame(
            ed,
            ctx,
            vec![Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
        );
    }
}

#[test]
fn pocket_two_clicks_use_the_top_gap_not_the_closest_ends() {
    let ctx = Context::default();
    install_style(&ctx);
    let mut ed = Editor::with_document(false, None);
    let a = p(-14., 32.);
    let b = p(14., 32.);
    ed.add_shape(
        vec![p(-4., -40.), p(-54., -16.), p(-60., 32.), a],
        false,
        "Polyline",
    );
    ed.add_shape(
        vec![b, p(60., 32.), p(54., -16.), p(4., -40.)],
        false,
        "Polyline",
    );
    ed.select(None);
    ed.undo.clear();
    let before = ed.doc.clone();
    frame(&mut ed, &ctx, vec![]);
    let (canvas, output) = frame(&mut ed, &ctx, vec![]);
    // A coarse grid must not move either pick. Click slightly off the dots.
    ed.grid_step = 30.;
    let left = ed.screen(a, canvas) + Vec2::new(-5., 2.);
    let right = ed.screen(b, canvas) + Vec2::new(3., -4.);
    click(
        &mut ed,
        &ctx,
        label_position(&output, "Nối 2 điểm"),
        PointerButton::Primary,
    );
    assert!(ed.tool == Tool::Join);
    click(&mut ed, &ctx, left, PointerButton::Primary);
    assert_eq!(ed.join_from.unwrap().point, a);
    assert_eq!(ed.doc, before);
    assert!(ed.undo.is_empty());
    assert_eq!(ed.selected, None);
    click(&mut ed, &ctx, right, PointerButton::Secondary);
    assert_eq!(ed.join_from, None);
    assert_eq!(ed.doc, before);
    click(&mut ed, &ctx, left, PointerButton::Primary);
    key(&mut ed, &ctx, Key::Escape);
    assert!(ed.tool == Tool::Select && ed.join_from.is_none());
    assert_eq!(ed.doc, before);
    key(&mut ed, &ctx, Key::N);
    click(&mut ed, &ctx, left, PointerButton::Primary);
    let (_, preview) = frame(&mut ed, &ctx, vec![Event::PointerMoved(right)]);
    assert!(canvas.contains(label_position(
        &preview,
        "2/2   Nối hai đường   ·   28.00 mm"
    )));
    assert_eq!(ed.join_target(right, canvas).unwrap().point, b);
    assert_eq!(ed.doc, before);
    click(&mut ed, &ctx, right, PointerButton::Primary);
    assert_eq!(ed.doc.entities.len(), 1);
    assert!(ed.join_from.is_none() && ed.tool == Tool::Join);
    let path = &ed.doc.entities[0];
    assert_eq!(&path.points[3..5], &[a, b]);
    assert_eq!(path.points.first(), Some(&p(-4., -40.)));
    assert_eq!(path.points.last(), Some(&p(4., -40.)));
    assert!(!path.closed);
    assert!(path
        .stitches
        .windows(2)
        .all(|pair| pair[0].distance(pair[1]) <= 2.5 + 1e-8));
    assert!(ed.status.contains("28.00 mm"));
    assert_eq!(ed.undo.len(), 1);
    let after = ed.doc.clone();
    ed.execute(Action::Undo, &ctx);
    assert_eq!(ed.doc, before);
    ed.execute(Action::Redo, &ctx);
    assert_eq!(ed.doc, after);
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("miệng túi.psdesign");
    formats::save_document(&ed.doc, &file).unwrap();
    assert_eq!(formats::load_document(&file).unwrap(), after);
}

#[test]
fn all_orientations_keep_first_id_when_second_precedes_it() {
    for a in [0, 1] {
        for b in [0, 1] {
            let mut ed = editor();
            let x = [p(-30., 0.), p(-10., 0.)];
            let y = [p(10., 0.), p(30., 0.)];
            ed.doc.add_entity(y.to_vec(), false, "Line");
            let id = ed.doc.add_entity(x.to_vec(), false, "Line");
            ed.doc
                .add_entity(vec![p(-10., 1.), p(-9., 1.)], false, "Line");
            let untouched = ed.doc.entities[2].clone();
            ed.canvas_click(x[a], area());
            ed.canvas_click(y[b], area());
            assert_eq!(ed.selected, Some(id));
            assert_eq!(ed.doc.entities[0].points, [x[1 - a], x[a], y[b], y[1 - b]]);
            assert_eq!(ed.doc.entities[1], untouched);
            assert_eq!(ed.undo.len(), 1);
        }
    }
}

#[test]
fn misses_closed_hidden_feed_and_repeated_clicks_never_change_the_design() {
    let mut ed = editor();
    ed.doc
        .add_entity(vec![p(0., 0.), p(10., 0.), p(20., 0.)], false, "Polyline");
    ed.doc
        .add_entity(vec![p(30., 0.), p(40., 0.)], false, "Feed");
    ed.doc
        .add_entity(vec![p(50., 0.), p(60., 0.), p(60., 5.)], true, "Polyline");
    ed.doc
        .add_entity(vec![p(70., 0.), p(80., 0.)], false, "Line");
    ed.doc.entities[3].visible = false;
    let before = ed.doc.clone();
    for x in [10., 50., 70., 96.] {
        ed.canvas_click(p(x, 0.), area());
        assert_eq!(ed.join_from, None);
    }
    ed.canvas_click(p(0., 0.), area());
    let first = ed.join_from.unwrap();
    for x in [10., 0., 30., 50., 70.] {
        ed.canvas_click(p(x, 0.), area());
        assert_eq!(ed.join_from, Some(first));
    }
    assert!(ed.undo.is_empty());
    assert_eq!(ed.doc, before);
    ed.set_tool(Tool::Line);
    assert!(ed.join_from.is_none());
    ed.set_tool(Tool::Join);
    ed.show_outlines = false;
    ed.canvas_click(p(0., 0.), area());
    assert!(ed.join_from.is_none());
}

#[test]
fn same_outline_closes_once_and_undo_restores_open_endpoints() {
    let mut ed = editor();
    let a = p(0., 0.);
    let b = p(0., 15.);
    ed.add_shape(vec![a, p(15., 0.), b], false, "Polyline");
    ed.undo.clear();
    let before = ed.doc.clone();
    ed.canvas_click(b, area());
    ed.canvas_click(a, area());
    assert!(ed.doc.entities[0].closed);
    assert_eq!(ed.doc.entities[0].stitches.last(), Some(&a));
    assert!(ed.visible_ends().next().is_none());
    assert!(ed.no_ends_hint().contains("Khép kín đường"));
    assert_eq!(ed.undo.len(), 1);
    ed.execute(Action::Undo, &Context::default());
    assert_eq!(ed.doc, before);
    assert_eq!(ed.visible_ends().count(), 2);
}

#[test]
fn shared_manual_needle_keeps_both_codes_and_next_index_when_reversed() {
    let mut ed = editor();
    let shared = p(0., 0.);
    for (other, kind) in [(p(-10., 0.), "Trim"), (p(10., 0.), "Stop")] {
        ed.add_shape(vec![other, shared], false, "Stitch");
        let path = ed.doc.entities.last_mut().unwrap();
        path.codes.push(StitchCode {
            index: 1,
            kind: kind.into(),
            value: 0,
        });
    }
    ed.doc.entities[1].codes.push(StitchCode {
        index: 0,
        kind: "Speed".into(),
        value: 600,
    });
    ed.select(None);
    ed.canvas_click(shared, area());
    ed.canvas_click(shared, area());
    assert_eq!(ed.doc.entities.len(), 1);
    let path = &ed.doc.entities[0];
    assert!(path.points.is_empty());
    assert_eq!(path.stitches, [p(-10., 0.), shared, p(10., 0.)]);
    assert_eq!(
        path.codes
            .iter()
            .map(|c| (c.kind.as_str(), c.index, c.value))
            .collect::<Vec<_>>(),
        [("Trim", 1, 0), ("Stop", 1, 0), ("Speed", 2, 600)]
    );
    ed.doc.validate().unwrap();
}

#[test]
fn manual_long_step_is_visible_and_machine_codes_are_not_regenerated_away() {
    let mut ed = editor();
    ed.add_shape(vec![p(-20., 0.), p(-10., 0.)], false, "Line");
    ed.add_shape(vec![p(10., 0.), p(15., 0.)], false, "Stitch");
    ed.doc.entities[1].codes.push(StitchCode {
        index: 0,
        kind: "Stop".into(),
        value: 0,
    });
    ed.canvas_click(p(-10., 0.), area());
    ed.canvas_click(p(10., 0.), area());
    let path = &ed.doc.entities[0];
    assert!(path.plan.is_none());
    assert_eq!(path.stitches[path.codes[0].index], p(10., 0.));
    assert_eq!(path.points.last(), Some(&p(15., 0.)));
    assert_eq!(Review::check(&ed.doc).longest, 20.);
    assert!(ed.status.contains("Kiểm tra"));
}

#[test]
fn incompatible_mix_fails_without_partial_merge_or_losing_history() {
    let mut ed = editor();
    ed.doc
        .add_entity(vec![p(-20., 0.), p(-10., 0.)], false, "Line");
    ed.add_shape(vec![p(10., 0.), p(15., 0.)], false, "Stitch");
    let before = ed.doc.clone();
    let undo_len = ed.undo.len();
    ed.canvas_click(p(-10., 0.), area());
    ed.canvas_click(p(10., 0.), area());
    assert!(ed.error.is_some());
    assert_eq!(ed.doc, before);
    assert_eq!(ed.undo.len(), undo_len);
}

#[test]
fn feed_stays_feed_and_closes_with_an_explicit_return_step() {
    let mut ed = editor();
    let a = p(0., 0.);
    let b = p(10., 0.);
    let c = p(20., 5.);
    let d = p(10., 20.);
    ed.add_shape(vec![a, b], false, "Feed");
    ed.add_shape(vec![d, c], false, "Feed");
    ed.canvas_click(b, area());
    ed.canvas_click(c, area());
    assert_eq!(ed.doc.entities[0].points, [a, b, c, d]);
    ed.canvas_click(a, area());
    ed.canvas_click(d, area());
    let feed = &ed.doc.entities[0];
    assert_eq!(feed.kind, "Feed");
    assert!(feed.closed && feed.stitches.is_empty());
    assert_eq!(feed.points, [a, b, c, d, a]);
}

#[test]
fn pending_pick_cannot_survive_edit_or_document_replacement() {
    let mut ed = editor();
    let a = p(0., 0.);
    ed.add_shape(vec![a, p(20., 0.)], false, "Line");
    ed.canvas_click(a, area());
    ed.reverse();
    assert_eq!(ed.join_from, None);
    ed.canvas_click(a, area());
    ed.reset(Document::default(), None);
    assert!(ed.join_from.is_none() && ed.tool == Tool::Select);
}

#[test]
fn refused_tension_overflow_has_no_side_effects() {
    let mut ed = editor();
    for i in [0., 12.] {
        ed.add_shape(vec![p(i, 0.), p(i + 8., 0.)], false, "Stitch");
        let e = ed.doc.entities.last_mut().unwrap();
        e.codes = vec![
            StitchCode {
                index: 0,
                kind: "Tension".into(),
                value: 5
            };
            50
        ];
    }
    let before = ed.doc.clone();
    ed.undo.clear();
    ed.canvas_click(p(8., 0.), area());
    ed.canvas_click(p(12., 0.), area());
    assert!(ed
        .error
        .as_deref()
        .is_some_and(|message| message.contains("99")));
    assert_eq!(ed.doc, before);
    assert!(ed.undo.is_empty());
}
