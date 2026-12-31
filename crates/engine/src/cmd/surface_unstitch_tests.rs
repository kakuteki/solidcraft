//! The faces an Unstitch takes out, found again by their names after a change before it (#45349). It
//! had only the points picked, and took the face nearest each.
//!
//! The block is W (40) long in x, D (30) deep in y and 10 high. Its side at x = W is D x 10 whatever
//! W is. Picked at its middle and left behind by more than 5, the point is nearer to the top.

use serde_json::Value;
use solidcraft_derive::json;
use solidcraft_doc::Document;

use crate::Session;

fn run(s: &mut Session, id: &str, p: Value) -> Value {
    match s.execute(id, &p) {
        Ok(v) => v,
        Err(e) => panic!("{id} {p}: {e}"),
    }
}

fn set(s: &mut Session, name: &str, value: &str) {
    let r = run(s, "parameters.change", json!({"name": name, "expression": value}));
    assert_eq!(r["errors"], json!([]), "{name} = {value}: {r}");
}

/// Why feature `name` fails now, empty when it builds.
fn failure(s: &mut Session, name: &str) -> String {
    let r = run(s, "timeline.inspect", json!({"feature": name}));
    r["error"].as_str().unwrap_or_default().to_string()
}

fn area(s: &Session, name: &str) -> f64 {
    solidcraft_kernel::measure(&s.model.state().body(name).unwrap_or_else(|| panic!("no body {name}")).body).unwrap().area
}

fn assert_area(s: &Session, name: &str, want: f64) {
    let got = area(s, name);
    assert!((got - want).abs() < 1e-6, "{name}: {got} mm2, not {want}");
}

/// The areas of the bodies other than `B`, in the model's order: the faces taken out, as picked.
fn taken(s: &Session) -> Vec<f64> {
    let names: Vec<String> = s.model.state().bodies.iter().map(|b| b.name.clone()).filter(|name| name != "B").collect();
    names.iter().map(|name| (area(s, name) * 1e3).round() / 1e3).collect()
}

fn picked_names(s: &Session, feature: &str) -> Vec<String> {
    s.doc.find_feature(feature).unwrap().face_names.clone()
}

fn block(s: &mut Session) {
    for (name, value) in [("W", "40 mm"), ("D", "30 mm")] {
        run(s, "parameters.add", json!({"name": name, "expression": value}));
    }
    run(s, "solid.box", json!({"corner": [0, 0, 0], "length": "W", "width": "D", "height": 10, "body_name": "B", "name": "Block"}));
}

/// The block with `faces` taken out of it by the feature `Take`.
fn unstitched(faces: Value) -> Session {
    let mut s = Session::default();
    block(&mut s);
    run(&mut s, "surface.unstitch", json!({"body": "B", "faces": faces, "body_name": "Side", "name": "Take"}));
    s
}

/// The design of #45349: the side, 30 x 10, thickened by 2 to a plate of 600. At 46 the feature took
/// the top, 46 x 30, and at 60 the plate was 3600. A pick 1 mm off the side takes the side and follows
/// it as well.
#[test]
fn the_side_taken_out_stays_the_side_when_the_block_grows() {
    for x in [40, 41] {
        let mut s = unstitched(json!([[x, 15, 5]]));
        run(&mut s, "surface.thicken", json!({"bodies": ["Side"], "thickness": "2", "body_name": "Plate"}));
        for w in [40.0, 44.0, 46.0, 60.0, 20.0, 40.0] {
            set(&mut s, "W", &format!("{w} mm"));
            assert_area(&s, "Side", 300.0);
            // The block without its side: 2 x (30w + 10w) + 300.
            assert_area(&s, "B", 80.0 * w + 300.0);
            let plate = solidcraft_kernel::measure(&s.model.state().body("Plate").unwrap().body).unwrap();
            assert!((plate.volume - 600.0).abs() < 1e-6 && plate.bbox.min.x > w - 2.1, "at {w}: {plate:?}");
        }
    }
}

/// Later features stand on the names of the faces taken out: they are the ones the feature gives when
/// it has only its points, as designs saved before have.
#[test]
fn the_faces_taken_out_have_the_names_they_had() {
    let s = unstitched(json!([[40, 15, 5], [20, 15, 10]]));
    let mut saved: Value = serde_json::from_str(&s.doc.to_json()).unwrap();
    let take = saved["features"].as_array_mut().unwrap().last_mut().unwrap().as_object_mut().unwrap();
    assert_eq!(take.remove("face_names").and_then(|names| names.as_array().map(Vec::len)), Some(2));
    let points = Session::new(Document::from_json(&saved.to_string()).unwrap());
    let names = |s: &Session| {
        let state = s.model.state();
        state.bodies.iter().map(|b| (b.name.clone(), solidcraft_doc::naming::face_names(b).to_vec())).collect::<Vec<_>>()
    };
    let now = names(&s);
    assert!(now.len() == 3 && now.iter().flat_map(|(_, faces)| faces).all(|name| !name.is_empty()), "{now:?}");
    assert_eq!(now, names(&points));
}

/// Two faces, side and back, each found again: D x 10 and W x 10, in the order picked, also when the
/// design is saved and opened and the body has another name.
#[test]
fn several_faces_are_each_found_again() {
    let s = unstitched(json!([[40, 15, 5], [20, 30, 5]]));
    assert_eq!(taken(&s), [300.0, 400.0]);
    let mut s = Session::new(Document::from_json(&s.doc.to_json()).unwrap());
    for (w, d) in [(60.0, 30.0), (60.0, 50.0), (20.0, 50.0)] {
        set(&mut s, "W", &format!("{w} mm"));
        set(&mut s, "D", &format!("{d} mm"));
        assert_eq!(taken(&s), [d * 10.0, w * 10.0], "{w} by {d}");
    }
    run(&mut s, "body.rename", json!({"body": "B", "name": "Case"}));
    set(&mut s, "W", "70 mm");
    assert_area(&s, "Case", 2.0 * 70.0 * 50.0 + 700.0 + 500.0);
    assert_area(&s, "Side", 500.0);
}

/// A slot L long in the top: at 20 the top is one face, 1200 - 10 x 15 = 1050, and at 40 the slot
/// divides it in two, of which the point says one. The floor of the slot is gone with the slot. In both
/// the feature asks for another pick, as Offset Surface does, and takes no other face; it builds again
/// when the face is back.
#[test]
fn a_face_that_was_divided_or_is_gone_is_asked_for_again() {
    for (at, want, divided) in [([5, 20, 10], 1050.0, true), ([20, 5, 8], 150.0, false)] {
        let mut s = Session::default();
        block(&mut s);
        run(&mut s, "parameters.add", json!({"name": "L", "expression": "20 mm"}));
        let slot = json!({"corner": [15, -5, 8], "length": 10, "width": "L", "height": 5, "operation": "cut", "name": "Slot"});
        run(&mut s, "solid.box", slot);
        run(&mut s, "surface.unstitch", json!({"body": "B", "faces": [at], "body_name": "Side", "name": "Take"}));
        assert_area(&s, "Side", want);
        if divided {
            run(&mut s, "parameters.change", json!({"name": "L", "expression": "40 mm"}));
        } else {
            run(&mut s, "timeline.suppress", json!({"feature": "Slot", "suppressed": true}));
        }
        let said = failure(&mut s, "Take");
        assert!(said.contains("reselect it"), "{at:?}: {said:?}");
        assert!(s.model.state().body("Side").is_none(), "{at:?}");
        if divided {
            set(&mut s, "L", "20 mm");
        } else {
            run(&mut s, "timeline.suppress", json!({"feature": "Slot", "suppressed": false}));
        }
        assert_eq!(failure(&mut s, "Take"), "", "{at:?}");
        assert_area(&s, "Side", want);
    }
}

/// A body sewn from five sheets, the walls and the top of the block: the sheet taken out is the side.
#[test]
fn a_sheet_of_a_stitched_body_is_found_again() {
    let mut s = Session::default();
    block(&mut s);
    run(&mut s, "surface.unstitch", json!({"body": "B"}));
    let sheets: Vec<String> = s.model.state().bodies.iter().filter(|b| b.body.outline_bounds().max.z > 1.0).map(|b| b.name.clone()).collect();
    assert_eq!(sheets.len(), 5);
    run(&mut s, "surface.stitch", json!({"bodies": sheets, "body_name": "Lid", "allow_open": true}));
    run(&mut s, "surface.unstitch", json!({"body": "Lid", "faces": [[40, 15, 5]], "body_name": "Side"}));
    for w in [40.0, 60.0] {
        set(&mut s, "W", &format!("{w} mm"));
        assert_area(&s, "Side", 300.0);
        assert_area(&s, "Lid", 30.0 * w + 20.0 * w + 300.0);
    }
}

/// In a part shown 50 higher, and placed twice, picked from the assembly or from the part.
#[test]
fn a_face_in_a_moved_part_is_found_again() {
    for (active, twice) in [("root", false), ("Part", false), ("root", true), ("Part", true)] {
        let mut s = Session::default();
        run(&mut s, "component.create", json!({"name": "Part", "grounded": false}));
        block(&mut s);
        run(&mut s, "component.activate", json!({"component": "root"}));
        run(&mut s, "occurrence.move", json!({"occurrence": "Part:1", "space": "world", "translate": [0, 0, 50]}));
        if twice {
            run(&mut s, "occurrence.copy", json!({"component": "Part", "translate": [200, 0, 0]}));
        }
        run(&mut s, "component.activate", json!({"component": active}));
        run(&mut s, "surface.unstitch", json!({"body": "B", "faces": [[40, 15, 55]], "body_name": "Side", "name": "Take"}));
        assert!(picked_names(&s, "Take").iter().all(|name| !name.is_empty()), "{active} {twice}");
        set(&mut s, "W", "60 mm");
        assert_area(&s, "Side", 300.0);
        let on = s.model.state().body("Side").unwrap().body.outline_bounds();
        assert!((on.min.x - 60.0).abs() < 1e-6 && (on.max.z - 10.0).abs() < 1e-6, "{active} {twice}: {on:?}");
    }
}

/// Pasted with its block, the copy takes out the side of the copied block.
#[test]
fn a_pasted_unstitch_takes_the_side_of_its_own_block() {
    let mut s = unstitched(json!([[40, 15, 5]]));
    run(&mut s, "timeline.copy", json!({"features": ["Block", "Take"]}));
    let reply = run(&mut s, "timeline.paste", json!({"translate": [0, 100, 0]}));
    assert_eq!(reply["errors"], json!([]));
    let names: Vec<_> = s.doc.features.iter().filter(|f| !f.face_names.is_empty()).map(|f| f.face_names.clone()).collect();
    assert!(names.len() == 2 && names[0] != names[1], "{names:?}");
    // Whichever parameter drives the copy's length: every block is made longer.
    let lengths: Vec<String> = s.doc.params.iter().map(|p| p.name.clone()).filter(|name| name.starts_with('W')).collect();
    for name in lengths {
        set(&mut s, &name, "60 mm");
    }
    let sides: Vec<_> = s.model.state().bodies.iter().map(|b| b.body.outline_bounds()).filter(|b| b.max.x - b.min.x < 1e-6).collect();
    assert_eq!(sides.len(), 2, "{sides:?}");
    assert!(sides.iter().all(|b| (b.min.x - 60.0).abs() < 1e-6), "{sides:?}");
}

/// With the block grown to 60, an edit that adds the back (60 x 10) sends the side's saved point again,
/// which by now is inside the block: it still means the side. A point on the side as it is now means it
/// as well, and one on the top the top (60 x 30).
#[test]
fn a_saved_point_sent_again_keeps_its_face() {
    let mut s = unstitched(json!([[40, 15, 5]]));
    let side = picked_names(&s, "Take");
    set(&mut s, "W", "60 mm");
    run(&mut s, "timeline.edit", json!({"feature": "Take", "set": {"faces": [[40, 15, 5], [30, 30, 5]]}}));
    assert_eq!(taken(&s), [300.0, 600.0]);
    assert_eq!(picked_names(&s, "Take")[..1], side[..]);
    run(&mut s, "timeline.edit", json!({"feature": "Take", "set": {"faces": [[60, 15, 5]]}}));
    assert_eq!((taken(&s), picked_names(&s, "Take")), (vec![300.0], side.clone()));
    run(&mut s, "timeline.edit", json!({"feature": "Take", "set": {"faces": [[40, 15, 10]]}}));
    assert_eq!(taken(&s), [1800.0]);
    assert_ne!(picked_names(&s, "Take"), side);
}

/// Edited to another body with the point as it was, it takes the face of that body there. `C` stands
/// against the side of the block and is 20 deep.
#[test]
fn an_unstitch_edited_to_another_body_takes_the_face_there() {
    let mut s = Session::default();
    block(&mut s);
    run(&mut s, "solid.box", json!({"corner": [40, 0, 0], "length": 20, "width": 20, "height": 10, "operation": "new", "body_name": "C"}));
    run(&mut s, "surface.unstitch", json!({"body": "B", "faces": [[40, 15, 5]], "body_name": "Side", "name": "Take"}));
    let was = picked_names(&s, "Take");
    run(&mut s, "timeline.edit", json!({"feature": "Take", "set": {"body": "C"}}));
    assert_eq!(failure(&mut s, "Take"), "");
    assert_area(&s, "Side", 200.0);
    let now = picked_names(&s, "Take");
    assert!(now.len() == 1 && !now[0].is_empty() && now != was, "{was:?}, then {now:?}");
}

/// The design of #45349 saved by SolidCraft 0.78.0, which has the point and no name. It opens and
/// builds as it did, the top at 60 included, until the side is picked again.
#[test]
fn a_design_saved_by_0_78_0_builds_as_it_did_until_the_face_is_picked_again() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/tests/fixtures/unstitch-side-0.78.0.sc");
    let mut s = Session { open_stale: Some(Box::new(|_| panic!("nothing view-only is shown"))), ..Session::default() };
    run(&mut s, "doc.open", json!({"path": path}));
    let recheck = s.settle_recheck(true).join(" ");
    assert!(!recheck.contains("differently"), "{recheck}");
    assert!(picked_names(&s, "Take").is_empty());
    assert_area(&s, "Side", 300.0);
    set(&mut s, "W", "60 mm");
    assert_area(&s, "Side", 1800.0);
    assert!(picked_names(&s, "Take").is_empty());
    run(&mut s, "timeline.edit", json!({"feature": "Take", "set": {"faces": [[60, 15, 5]]}}));
    for w in ["60 mm", "80 mm", "40 mm"] {
        set(&mut s, "W", w);
        assert_area(&s, "Side", 300.0);
    }
}
