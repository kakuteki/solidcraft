//! Not for a pull request: the Drawing workspace with the pointer on an edge in a detail of a flat
//! pattern view, as a picture. No window is opened: the CPU draws it.
#[allow(dead_code)]
#[path = "support/raster.rs"]
mod raster;

use serde_json::json;
use solidcraft_ui_egui::scenario::{Harness, rect_of};
use std::collections::HashMap;

#[test]
fn picture_of_an_edge_under_the_pointer_in_a_flats_detail() {
    let mut h = Harness::new();
    h.app.preferences.workspace_follows_view = false;
    h.app.home.open = false;
    let rule = json!({"name": "T2", "thickness": "2 mm", "k_factor": 0.5, "bend_radius": "1 mm", "gap": "0.5 mm", "active": true});
    for (command, params) in [
        ("sheet.manage_rules", rule),
        ("sketch.create", json!({"plane": "XY", "name": "Base"})),
        ("sketch.rectangle.two_point", json!({"p0": [0, 0], "p1": [100, 60]})),
        ("sketch.circle.center", json!({"center": [10, 48], "radius": 4})),
        ("sketch.finish", json!({})),
        ("sheet.flange", json!({"sketch": "Base", "body_name": "Plate"})),
        ("sheet.flange", json!({"edges": [[50, 0, 2]], "height": 20})),
    ] {
        h.app.run(command, params).unwrap();
    }
    solidcraft_ui_egui::workspace::enter(&mut h.app, "drawing").unwrap();
    h.app.run("drawing.create", json!({"first_sheet_paper": {"size": {"standard": "a3"}, "orientation": "landscape", "dpi": 300}})).unwrap();
    h.app.ui.tab = "DRAWING LAYOUT".into();
    let flat = h.app.run("drawing.view.flat", json!({"sheet": "Sheet 1", "scale": "1:1", "position_mm": [110, 190]})).unwrap()["view"].clone();
    let region = json!({"circle": {"centre": [10, 45], "radius": 14}});
    let place = json!({"at": [300, 190]});
    h.app.run("drawing.view.detail", json!({"parent": flat, "boundary": region, "scale": "4:1", "place": place})).unwrap();
    h.ctx = egui::Context::default();
    solidcraft_ui_egui::fonts::setup_fonts(&h.ctx);
    solidcraft_theme::apply(&h.ctx);
    let mut textures = HashMap::new();
    let size = egui::vec2(1280.0, 720.0);
    let start = std::time::Instant::now();
    loop {
        raster::paint_at(&mut h, &mut textures, vec![], size);
        let page = solidcraft_ui_egui::drawing_sheet_page::inspect(&h.app);
        assert!(page["error"].is_null(), "{page}");
        let drawn = page["views"].as_array().is_some_and(|views| views.len() == 2 && views.iter().all(|view| view["status"] == "drawn"));
        if drawn && page["working"] == false {
            break;
        }
        assert!(start.elapsed() < std::time::Duration::from_secs(120), "{page}");
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    h.app.start("drawing.dimension");
    for _ in 0..10 {
        raster::paint_at(&mut h, &mut textures, vec![], size);
    }
    // The left edge: 40 mm on paper left of the detail's middle.
    let paper = rect_of("sheet:paper").unwrap();
    let at = egui::pos2(paper.left() + paper.width() * 260.0 / 420.0, paper.bottom() - paper.height() * 185.0 / 297.0);
    for _ in 0..6 {
        raster::paint_at(&mut h, &mut textures, vec![egui::Event::PointerMoved(at)], size);
    }
    let out = raster::paint_at(&mut h, &mut textures, vec![], size);
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/flat-detail-picture");
    std::fs::create_dir_all(&dir).unwrap();
    raster::raster(&mut h, &textures, out).save(dir.join("sheet.png")).unwrap();
    println!("PICTURE paper {paper:?}, pointer {at:?}");
}
