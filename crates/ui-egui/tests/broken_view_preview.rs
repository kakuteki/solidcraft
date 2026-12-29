//! Not for a pull request: the whole window after a Break of a frame member's line, as a picture.
//! No window is opened: the app draws into an egui context, which is drawn on the CPU, and so is the
//! 3D view.
#[allow(dead_code)]
#[path = "support/raster.rs"]
mod raster;

use egui::{Color32, ColorImage, Pos2, Rect, Shape, TextureId, vec2};
use serde_json::json;
use solidcraft_ui_egui::scenario::Harness;
use std::collections::HashMap;

/// The window's picture with the 3D view put in where the window has its backdrop.
fn picture(h: &mut Harness, textures: &mut HashMap<TextureId, ColorImage>, mut out: egui::FullOutput) -> image::RgbaImage {
    let rect = h.app.viewport.rect.expect("the 3D view");
    let png = solidcraft_ui_egui::control::view_png(&h.app, rect.width().round() as u32, rect.height().round() as u32).unwrap();
    let model = image::load_from_memory(&png).unwrap().to_rgba8();
    let id = TextureId::User(77);
    textures.insert(id, ColorImage::from_rgba_unmultiplied([model.width() as usize, model.height() as usize], model.as_raw()));
    let covers = |s: &egui::epaint::ClippedShape| {
        s.shape.visual_bounding_rect().expand(2.0).contains_rect(rect) && s.clip_rect.expand(2.0).contains_rect(rect)
    };
    let mesh = out.shapes.iter().position(|s| matches!(s.shape, Shape::Mesh(_)) && covers(s));
    let fill = out.shapes.iter().rposition(|s| matches!(s.shape, Shape::Rect(_)) && covers(s));
    println!("PICTURE view {rect:?}, backdrop mesh {mesh:?}, fill {fill:?}, {} shapes", out.shapes.len());
    let at = mesh.or(fill).map_or(0, |i| i + 1);
    let uv = Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0));
    out.shapes.insert(at, egui::epaint::ClippedShape::new(rect, Shape::image(id, rect, uv, Color32::WHITE)));
    raster::raster(h, textures, out)
}

#[test]
fn picture_of_the_window_after_a_break() {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/cut-picture");
    std::fs::create_dir_all(&dir).unwrap();
    solidcraft_ui_egui::gpu::install_cpu_picture_renderer();
    for (width, height) in [(1280, 720), (800, 600)] {
        let size = vec2(width as f32, height as f32);
        let mut h = Harness::new();
        h.app.home.open = false;
        h.call("ui.resize", json!({"width": width, "height": height}));
        let profile = json!({"kind": "channel", "width": 30, "height": 60, "web": 5, "flange": 6});
        for (command, params) in [
            ("sketch.create", json!({"plane": "XY", "name": "Uprights"})),
            ("sketch.line", json!({"points": [[0, 0], [0, 300]], "ids": ["p1"]})),
            ("sketch.line", json!({"points": [[200, 0], [200, 300]], "ids": ["p2"]})),
            ("sketch.finish", json!({})),
            ("frame.member", json!({"sketch": "Uprights", "profile": profile, "name": "Post frame", "body_name": "Post", "lines": ["p1", "p2"]})),
            ("sketch.edit", json!({"sketch": "Uprights"})),
        ] {
            h.app.run(command, params).unwrap();
        }
        h.call("ui.view", json!({"view": "top"}));
        h.app.fit_view();
        h.call("ui.start", json!({"command": "sketch.break"}));
        h.frames(5);
        // A fresh context hands all its textures, the fonts too, to the CPU's drawing.
        h.ctx = egui::Context::default();
        solidcraft_ui_egui::fonts::setup_fonts(&h.ctx);
        solidcraft_theme::apply(&h.ctx);
        let mut textures = HashMap::new();
        for _ in 0..20 {
            raster::paint_at(&mut h, &mut textures, vec![], size);
        }
        h.app.run("sketch.break", json!({"curve": "p2", "points": [[200, 200]]})).unwrap();
        for _ in 0..12 {
            raster::paint_at(&mut h, &mut textures, vec![], size);
        }
        let out = raster::paint_at(&mut h, &mut textures, vec![], size);
        let said = h.app.status.as_ref().map(|(said, ..)| said.clone());
        println!("PICTURE {width}x{height}: status {said:?}, Undo offered {}", h.app.status_undo);
        let which = if said.is_some_and(|s| s.contains("stands only on")) { "after" } else { "before" };
        let path = dir.join(format!("{which}-{width}x{height}.png"));
        picture(&mut h, &mut textures, out).save(&path).unwrap();
        println!("PICTURE written: {}", path.display());
    }
}
