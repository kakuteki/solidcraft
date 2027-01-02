//! Pictures of four windows that changes alter, to set the one before beside the one after. Not for a
//! pull request. Each test writes one picture to `target/window-pictures`, and calls only what main has
//! too, so the same file draws both.
//!
//! The view itself is drawn by the GPU, so bodies and sketch curves are missing here: the panels, the
//! arrows with their value boxes, and the drawing sheet are all egui's and are in the pictures.
#[allow(dead_code)]
#[path = "support/raster.rs"]
mod raster;

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui::{Event, Pos2, Rect, Vec2, pos2, vec2};
use serde_json::{Value, json};
use solidcraft_engine::Sel;
use solidcraft_ui_egui::dialogs::Kind;
use solidcraft_ui_egui::scenario::{self, Harness};
use solidcraft_ui_egui::sketch_modify_ui::Mod;
use solidcraft_ui_egui::{drawing_sheet_page, workspace};

/// About how wide a picture is, in pixels.
const WIDTH: f32 = 850.0;

fn file(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/window-pictures").join(format!("{name}.png"))
}

/// A fresh app, and no picture `name` left from another branch.
fn start(name: &str) -> Harness {
    // Every command family, before the first command lookup: this binary doesn't otherwise link
    // engine-app, so its load-time install (`test-support`) would not run.
    solidcraft_engine_app::install();
    let file = file(name);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    if file.exists() {
        std::fs::remove_file(&file).unwrap();
    }
    let mut h = Harness::new();
    h.app.home.open = false;
    h
}

fn run(h: &mut Harness, command: &str, params: Value) -> Value {
    h.app.run(command, params).unwrap_or_else(|why| panic!("{command}: {why}"))
}

/// The app as the test left it, painted in a fresh context so that every texture is uploaded here.
/// From here on only [`Shot::paint`] runs frames: the harness's own would drop their uploads.
struct Shot {
    h: Harness,
    textures: HashMap<egui::TextureId, egui::ColorImage>,
    size: Vec2,
    scale: f32,
}

impl Shot {
    fn new(mut h: Harness, size: Vec2) -> Shot {
        h.ctx = egui::Context::default();
        solidcraft_ui_egui::fonts::setup_fonts(&h.ctx);
        solidcraft_theme::apply(&h.ctx);
        Shot { h, textures: HashMap::new(), size, scale: 1.0 }
    }

    fn paint(&mut self, events: Vec<Event>) -> egui::FullOutput {
        self.h.app.status = None;
        let mut input = egui::RawInput {
            time: Some(self.h.ctx.cumulative_frame_nr() as f64 / 15.0),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            focused: true,
            events,
            ..Default::default()
        };
        input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(self.scale);
        let app = &mut self.h.app;
        let mut out = self.h.ctx.run_ui(input, |ui| {
            app.logic(ui.ctx());
            app.ui(ui);
        });
        raster::collect_textures(&mut self.textures, &mut out);
        out
    }

    /// Paint a dozen frames, which ends the opening animations, and on until `ready`. What is not ready
    /// after two minutes is taken as it is.
    fn rest(&mut self, name: &str, ready: &dyn Fn(&Harness) -> bool) -> egui::FullOutput {
        let began = Instant::now();
        let mut frames = 0;
        loop {
            let out = self.paint(Vec::new());
            frames += 1;
            let late = began.elapsed() > Duration::from_secs(120);
            if frames >= 12 && (late || ready(&self.h)) {
                if late {
                    println!("{name}: not ready after {frames} frames; the picture shows what there is");
                }
                return out;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Save the part of the window `area` gives, enlarged to about [`WIDTH`] pixels.
    fn save(mut self, name: &str, ready: &dyn Fn(&Harness) -> bool, area: &dyn Fn() -> Option<Rect>) {
        let window = Rect::from_min_size(Pos2::ZERO, self.size);
        let part = || {
            let area = area().unwrap_or_else(|| {
                let drawn: Vec<String> = scenario::rects("").into_iter().map(|(name, _)| name).collect();
                panic!("{name}: the window is not open. Drawn: {drawn:?}")
            });
            area.intersect(window)
        };
        self.rest(name, ready);
        self.scale = (WIDTH / part().width()).clamp(1.0, 3.0);
        let mut out = self.rest(name, ready);
        let crop = part();
        // Only the part that is kept is rasterised: that loop is slow without optimisation.
        for shape in &mut out.shapes {
            shape.clip_rect = shape.clip_rect.intersect(crop);
        }
        let scale = out.pixels_per_point;
        let full = raster::raster(&mut self.h, &self.textures, out);
        let px = |points: f32| (points * scale) as u32;
        let picture = image::imageops::crop_imm(&full, px(crop.left()), px(crop.top()), px(crop.width()), px(crop.height())).to_image();
        picture.save(file(name)).unwrap();
        println!("{name}: {} x {} pixels of {crop:?} at {scale}", picture.width(), picture.height());
    }
}

/// #46405: Render's editor of an area light in a design in inches, from the aim point to the height.
#[test]
fn light_editor_in_inches() {
    let name = "46405-light-editor";
    let mut h = start(name);
    run(&mut h, "solid.box", json!({"length": 50.8, "width": 25.4, "height": 25.4, "body_name": "Box"}));
    run(&mut h, "document.units", json!({"units": "in"}));
    let sun = json!({"direction": [0.6, 0, 0.8], "color": [1, 0.5, 0.25], "intensity": 3});
    let job = json!({"method": "cpu_raytrace", "options": {"lights": [sun]}});
    run(&mut h, "render.settings.set", json!({"name": "Studio", "set": {"job": job}}));
    h.app.preferences.workspace_follows_view = false;
    workspace::enter(&mut h.app, "render").unwrap();
    let id = run(&mut h, "render.lights.add", json!({"name": "Studio", "set": {"kind": "area"}}))["id"].clone();
    let set = json!({"position_mm": [10.123456, 25.4, 50.8], "width_mm": 25.4, "height_mm": 12.7});
    run(&mut h, "render.lights.set", json!({"name": "Studio", "id": id, "set": set}));
    h.frames(4);
    // Tall enough for the whole editor without scrolling.
    Shot::new(h, vec2(1440.0, 3000.0)).save(name, &|_| true, &|| {
        let editor = scenario::rect_of("render:editor:light")?;
        let top = scenario::rect_of("render:light:aim_at:0")?.top();
        let bottom = scenario::rect_of("render:light:height_mm")?.bottom();
        Some(Rect::from_x_y_ranges(editor.x_range(), top..=bottom).expand(8.0))
    });
}

/// A position frame of 0.254 mm with a projected zone, on the size dimension of a hole.
fn position_frame(h: &mut Harness) -> Result<Value, String> {
    let plane = h.app.run("annotation.plane.add", json!({"on": {"view": "top"}}))?["plane"].clone();
    h.app.run("annotation.datum.add", json!({"plane": plane, "controls": {"face": [5, 5, 0]}, "at": [0, -10]}))?;
    let rim = json!([{"edge": [24, 15, 30], "body": "Box"}]);
    h.app.run("sketch.dimension", json!({"sketch": plane, "entities": rim, "text_at": [30, 25]}))?;
    let constraints = &h.app.session.doc.annotations.planes[0].sketch.constraints;
    let size = constraints.iter().find(|c| c.kind.is_dimension()).map(|c| c.id.clone()).ok_or("the plane has no dimension")?;
    let frame = json!({"plane": plane, "controls": {"dimension": size}, "at": [45, 20], "characteristic": "position",
        "tolerance_mm": 0.254, "diameter": true, "projected_height_mm": 12.7, "datums": [{"letters": "A"}]});
    h.app.run("annotation.frame.add", frame)
}

/// #46383: a placed feature control frame of 0.254 mm, opened in a design in inches.
#[test]
fn tolerance_frame_in_inches() {
    let name = "46383-tolerance-frame";
    let mut h = start(name);
    h.app.ui.show_browser = true;
    h.call("ui.resize", json!({"width": 1280, "height": 900}));
    run(&mut h, "solid.box", json!({"length": 80, "width": 40, "height": 30, "body_name": "Box"}));
    run(&mut h, "solid.hole", json!({"position": [20, 15, 30], "diameter": "8 mm", "depth": "30 mm"}));
    run(&mut h, "document.units", json!({"units": "in"}));
    if let Err(why) = position_frame(&mut h) {
        // The Tolerance row is the same; Projected zone is then greyed out.
        println!("{name}: a flatness frame instead of a position: {why}");
        let plane = run(&mut h, "annotation.plane.add", json!({"on": {"view": "front"}}))["plane"].clone();
        let frame = json!({"plane": plane, "controls": {"face": [40, 0, 15]}, "at": [0, 20], "characteristic": "flatness", "tolerance_mm": 0.254});
        run(&mut h, "annotation.frame.add", frame);
    }
    h.frames(4);
    // A double-click on its row in the Browser opens it.
    let rows: Vec<String> = scenario::handles("row:").into_iter().map(|(row, _)| row).collect();
    let row = rows.iter().find(|row| row.starts_with("row:Position") || row.starts_with("row:Flatness"));
    let row = row.unwrap_or_else(|| panic!("the frame has no row: {rows:?}"));
    println!("{name}: {row}");
    h.step(&json!({"click": {"handle": row}, "double": true})).unwrap();
    h.frames(4);
    assert!(h.app.dialog.is_some(), "a double-click on {row} opens the frame");
    Shot::new(h, vec2(1280.0, 900.0)).save(name, &|_| true, &|| Some(scenario::rect_of("dialog:outer")?.expand(8.0)));
}

/// #46495: a line offset to both sides by `0.25` in a design in inches. Both arrows are drawn as long as
/// their box says, where the second one was drawn for 0.25 mm.
#[test]
fn offset_to_two_sides_in_inches() {
    let name = "46495-offset-two-sides";
    let mut h = start(name);
    h.call("ui.resize", json!({"width": 1100, "height": 700}));
    run(&mut h, "sketch.create", json!({"plane": "XY"}));
    run(&mut h, "sketch.line", json!({"points": [[0, 0], [40, 0]], "ids": ["edge"]}));
    run(&mut h, "document.units", json!({"units": "in"}));
    h.call("ui.view", json!({"view": "top"}));
    h.call("ui.view", json!({"view": "fit"}));
    h.settle();
    h.step(&json!({"start": "sketch.offset"})).unwrap();
    let dialog = h.app.dialog.as_mut().expect("the Offset window opens");
    dialog.inputs[0].items = vec![Sel::SketchCurve { id: "edge".into(), sketch: None }];
    let Kind::SketchModify(Mod::Offset { distance, distance2, mode, .. }) = &mut dialog.kind else { panic!("the Offset window") };
    (*mode, *distance, *distance2) = (1, "0.25".into(), "0.25".into());
    h.settle();
    // The line itself is the GPU's. Under the pointer it is lit, which egui draws.
    let on_line = h.at(&json!({"sketch": [6, 0]})).map(|[x, y]| pos2(x as f32, y as f32));
    if let (Ok([x, y]), Some(first), Some(second)) = (h.at(&json!({"sketch": [20, 0]})), scenario::handle_at("arrow"), scenario::handle_at("arrow2"))
    {
        let middle = pos2(x as f32, y as f32);
        println!("{name}: the arrows reach {:.1} and {:.1} points from the line", middle.distance(first), middle.distance(second));
    }
    let mut shot = Shot::new(h, vec2(1100.0, 700.0));
    shot.paint(on_line.into_iter().map(Event::PointerMoved).collect());
    shot.save(name, &|_| true, &|| {
        let tips = ["arrow", "arrow2", "canvas:Distance", "canvas:Distance 2"].into_iter().filter_map(scenario::handle_at);
        let arrows = tips.map(|at| Rect::from_center_size(at, vec2(200.0, 80.0))).reduce(|a, b| a.union(b))?;
        Some(arrows.union(scenario::rect_of("dialog:outer")?.expand(8.0)))
    });
}

/// #46934: Edit View of a view of the configuration Threaded while Blank, which has no thread, is the
/// active one, beside the view on its sheet.
#[test]
fn edit_view_of_another_configuration() {
    let name = "46934-edit-view";
    let mut h = start(name);
    run(&mut h, "solid.cylinder", json!({"radius": 4, "height": 20, "body_name": "Shaft"}));
    let thread = json!({"name": "T", "face": [4, 0, 10], "designation": "M8", "length": 10, "from": [4, 0, 20], "modeled": true});
    run(&mut h, "solid.thread", thread);
    run(&mut h, "config.configure", json!({"features": ["T"]}));
    for (row, blank) in [("Threaded", false), ("Blank", true)] {
        run(&mut h, "config.row", json!({"name": row, "values": {"suppress:T": blank}}));
    }
    run(&mut h, "config.activate", json!({"row": "Blank"}));
    h.app.preferences.workspace_follows_view = false;
    workspace::enter(&mut h.app, "drawing").unwrap();
    let paper = json!({"size": {"standard": "a3"}, "orientation": "landscape", "dpi": 300});
    run(&mut h, "drawing.create", json!({"first_sheet_paper": paper}));
    h.app.ui.tab = "DRAWING LAYOUT".into();
    // On the right of the A3 sheet (420 x 297 mm), beside the panel.
    let base = json!({"sheet": "Sheet 1", "view": "front", "scale": "8:1", "position_mm": [350, 165], "configuration": "Threaded"});
    let view = run(&mut h, "drawing.view.base", base)["view"].clone();
    let object = solidcraft_engine::doc::ids::decode(view.as_str().unwrap()).unwrap();
    // The one view selected shows Edit View in the right panel.
    h.app.session.selection = vec![Sel::Drawing { drawing: h.app.session.open_drawing.unwrap(), object }];
    let ready = |h: &Harness| {
        let page = drawing_sheet_page::inspect(&h.app);
        let drawn = page["views"]
            .as_array()
            .is_some_and(|views| views.iter().any(|v| v["view"] == view && v["status"] == "drawn" && v["out_of_date"] == false));
        drawn && page["working"] == false && scenario::rect_of("drawing:panel:body").is_some()
    };
    Shot::new(h, vec2(1280.0, 1100.0)).save(name, &ready, &|| {
        let (sheet, panel) = (scenario::rect_of("sheet:paper")?, scenario::rect_of("drawing:panel:body")?);
        // The panel with its title, and the sheet from a little left of the view.
        let left = sheet.left() + 0.72 * sheet.width();
        Some(Rect::from_min_max(pos2(left, sheet.top().min(panel.top() - 44.0)), pos2(panel.right() + 8.0, sheet.bottom().max(panel.bottom()) + 8.0)))
    });
}
