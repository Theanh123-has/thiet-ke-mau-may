use super::*;
use std::path::Path;

fn desktop_fixture(relative: &str) -> std::path::PathBuf {
    let desktop = std::env::var_os("PATTERN_FIXTURE_DIR")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").map(|p| Path::new(&p).join("Desktop")))
        .expect("Set PATTERN_FIXTURE_DIR to the directory with the local samples");
    desktop.join(relative)
}

#[test]
fn fit_center_and_undo() {
    let mut e = Editor::with_document(true, None);
    e.doc.area = [60., 52.];
    e.doc.frame_center = Point::new(-5., 3.);
    let before = e.doc.clone();
    e.place_in_frame(false, true);
    let (lo, hi) = e.doc.bounds().unwrap();
    assert_eq!(lo, Point::new(-29., -21.));
    assert_eq!(hi, Point::new(19., 27.));
    assert_eq!(e.doc.stitch_count(), 462);
    assert_eq!(Review::check(&e.doc).outside, 0);
    assert!(e.checked.is_some());
    e.execute(Action::Undo, &egui::Context::default());
    assert_eq!(e.doc, before);
}
#[test]
fn trial_files_never_replace_original() {
    let tmp = tempfile::tempdir().unwrap();
    let p = tmp.path().join("bản gốc.sew");
    formats::write_new(&p, b"first").unwrap();
    assert!(formats::write_new(&p, b"different").is_err());
    assert_eq!(fs::read(&p).unwrap(), b"first");
}
#[test]
fn mandatory_document_fields() {
    let tmp = tempfile::tempdir().unwrap();
    let p = tmp.path().join("a.psdesign");
    for bad in ["{}", "[]", r#"{"name":"abc"}"#, r#"{"entities":null}"#] {
        fs::write(&p, bad).unwrap();
        assert!(formats::load_document(&p).is_err());
    }
}
#[test]
fn loaded_saved_reloaded() {
    let mut e = Editor::with_document(true, None);
    assert!(!e.dirty());
    assert_eq!(e.visible_count(), 462);
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("Hoa sáu cánh.psdesign");
    e.path = Some(path.clone());
    e.duplicate();
    assert!(e.dirty());
    assert!(e.save(false));
    assert!(!e.dirty());
    let saved = e.doc.clone();
    e.reset(Document::default(), None);
    e.read_path(path.clone(), false);
    assert_eq!(e.error, None);
    assert_eq!(e.doc, saved);
    assert_eq!(e.path, Some(path));
}
#[test]
fn merge_has_distinct_ids_and_one_undo() {
    let mut e = Editor::with_document(true, None);
    let temp = tempfile::tempdir().unwrap();
    let p = temp.path().join("m.psdesign");
    formats::save_document(&e.doc, &p).unwrap();
    e.read_path(p, true);
    assert_eq!(e.error, None);
    assert_eq!(e.doc.entities.len(), 16);
    assert_eq!(e.undo.len(), 1);
    e.doc.validate().unwrap();
    let c = egui::Context::default();
    e.execute(Action::Undo, &c);
    assert_eq!(e.doc.entities.len(), 8);
    assert!(!e.dirty());
    e.execute(Action::Redo, &c);
    assert_eq!(e.doc.entities.len(), 16);
}
#[test]
fn unsaved_document_survives_failed_import() {
    let mut e = Editor::with_document(true, None);
    e.duplicate();
    let before = e.doc.clone();
    let temp = tempfile::tempdir().unwrap();
    let p = temp.path().join("m.emb");
    fs::write(&p, [0, 0, 1]).unwrap();
    e.read_path(p, false);
    assert!(e.error.is_some());
    assert_eq!(e.doc, before);
    assert!(e.dirty());
}
#[test]
fn frame_limit_is_applied_and_visible() {
    let mut d = sample_document();
    d.max_stitches = 2;
    assert_eq!(Review::check(&d).over_count, 460);
    assert!(tajima::export(&d).is_err());
    d.max_stitches = 462;
    assert!(tajima::export(&d).is_ok());
}
#[test]
#[ignore = "Requires installed PS-300B 2.66 and external interoperability fixtures"]
fn local_interchange() {
    let base = Path::new("../checks/interop");
    let cat = machine::Catalog::installed();
    println!("PRM: {} valid / {} skipped", cat.items.len(), cat.skipped);
    assert_eq!(cat.items.len(), 99);
    assert_eq!(cat.skipped, 0);
    for (m, a) in [
        ("KE430F", [40., 30.]),
        ("BAS326H", [220., 100.]),
        ("BAS342H", [300., 200.]),
        ("BAS365K", [800., 400.]),
    ] {
        assert_eq!(cat.find(m).unwrap().area, a);
    }
    let mut csv =
        "model,width_mm,height_mm,center_x,center_y,max_points,min_mm,max_mm\n".to_string();
    for p in &cat.items {
        let mut d = Document::default();
        p.apply(&mut d);
        d.validate().unwrap();
        csv.push_str(&format!(
            "{},{},{},{},{},{},{},{}\n",
            p.model,
            p.area[0],
            p.area[1],
            p.center.x,
            p.center.y,
            p.count,
            p.limits[0],
            p.limits[1]
        ));
    }
    fs::write(base.join("profiles.csv"), csv).unwrap();
    for (name, area) in [
        ("bartack", [39.25, 4.]),
        ("codesonly", [20., 0.]),
        ("QS Plus Tack", [11.75, 19.39]),
        ("standard-tack", [21.6, 2.6]),
        ("feedonly", [2., 0.]),
    ] {
        let bytes = fs::read(base.join(format!("{name}.emb"))).unwrap();
        let d = brother::load(&bytes).unwrap_or_else(|err| panic!("{name} {err}"));
        let (a, b) = d.bounds().unwrap();
        println!(
            "EMB {name}: {} points / {} paths, {} x {} mm",
            d.stitch_count(),
            d.entities.len(),
            b.x - a.x,
            b.y - a.y
        );
        assert!((b.x - a.x - area[0]).abs() < 1e-6 && (b.y - a.y - area[1]).abs() < 1e-6);
        for k in [0, 32, 200, 2048, bytes.len() - 1] {
            assert!(brother::load(&bytes[..k]).is_err());
        }
        if name == "codesonly" {
            assert_eq!(d.stitch_count(), 11);
            assert_eq!(d.entities[0].codes.len(), 7);
            assert!(tajima::export(&d).is_err());
        }
        if name == "feedonly" {
            assert_eq!(d.stitch_count(), 0);
        }
    }
    for name in [
        "ISMS0200", "ISMS0201", "ISMS0202", "ISMS0203", "ISMS0298", "ISMS0100",
    ] {
        let path = if name == "ISMS0100" {
            desktop_fixture("ISMS0100.SEW")
        } else {
            std::env::var_os("SEW_FIXTURE_DIR")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| Path::new("D:/Projects/SeamCraft/research").to_path_buf())
                .join(format!("{name}.SEW"))
        };
        let parsed = industrial::Trace::parse(&fs::read(path).unwrap());
        if name == "ISMS0298" {
            // Comparator has a zero check word. Independent sum of its payload is 0xA334.
            assert!(parsed.unwrap_err().contains("Tổng kiểm tra"));
            println!("SEW {name}: rejected as expected (invalid checksum)");
            continue;
        }
        let t = parsed.unwrap_or_else(|e| panic!("{name}: {e}"));
        if name == "ISMS0100" {
            let mut d = t.geometry(name, Some(Point::default()));
            d.validate().unwrap();
            assert_eq!(t.controls.len(), 7);
            assert_eq!(t.path.len(), 298);
            assert!(d.entities.iter().all(|e| e.codes.is_empty()));
            assert_eq!(Review::check(&d).outside, 0);
            assert_eq!(t.report().lines().count(), 8);
            formats::save_document(&d, base.join("ISMS0100-hinh-hoc.psdesign")).unwrap();
        }
        println!(
            "SEW {name}: {} motions / {} controls",
            t.path.len() - 1,
            t.controls.len()
        );
    }
    let demo = sample_document();
    formats::save_document(&demo, base.join("demo.psdesign")).unwrap();
    formats::write_dxf(&demo, base.join("demo.dxf")).unwrap();
    fs::write(base.join("demo.dst"), tajima::export(&demo).unwrap()).unwrap();
    fs::write(base.join("demo-offline.sew"), bil::export(&demo).unwrap()).unwrap();
    fs::write(
        base.join("demo-offline.emb"),
        emb_write::export(&demo).unwrap(),
    )
    .unwrap();
}
#[test]
#[ignore = "Requires the Untitled-1.dxf spline fixture on this machine"]
fn dxf_spline_fixture() {
    let path = desktop_fixture("New folder (10)/Untitled-1.dxf");
    let bytes = formats::read_bytes(&path).unwrap();
    let text = String::from_utf8_lossy(&bytes);
    let d = formats::import_dxf(&text).unwrap();
    assert_eq!(d.entities.len(), 89);
    assert!(d.entities.iter().all(|e| e.kind == "spline"));
    assert!(d.entities.iter().all(|e| e.points.len() >= 4));
    assert!(d.entities.iter().all(|e| e.closed));
    let total: usize = d.entities.iter().map(|e| e.points.len()).sum();
    assert!(total > 5000);
    let (a, b) = d.bounds().unwrap();
    assert!(b.x > a.x && b.y > a.y);
    println!(
        "SPLINE fixture: {} entities / {total} points / {:.2} x {:.2} mm",
        d.entities.len(),
        b.x - a.x,
        b.y - a.y
    );
}
