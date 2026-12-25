//! A join leaves a piece that only touches the rest along an edge as a body of its own. What is set for
//! it goes when the join is deleted, and stays while the design still has it, as for the second body of
//! a cut.

use super::*;

/// The feature that gives the bar its second body.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Second {
    /// A block 8 x 10 x 10 joined along an edge: `Body1 (1)`.
    Join,
    /// A slot across the bar: `Body1 (1)` is one of its ends.
    Cut,
    /// The same slot, keeping the material it removes: `Body2`.
    Kept,
}

const ALL: [Second; 3] = [Second::Join, Second::Cut, Second::Kept];

impl Second {
    fn body(self) -> &'static str {
        if self == Second::Kept { "Body2" } else { "Body1 (1)" }
    }

    fn make(self, s: &mut Session) {
        let params = match self {
            Second::Join => {
                json!({"length": 8, "width": 10, "height": 10, "corner": [20, 10, 0], "operation": "join", "targets": ["Body1"], "name": "Second"})
            }
            _ => {
                let keep = self == Second::Kept;
                json!({"length": 5, "width": 30, "height": 30, "corner": [6, -10, -10], "operation": "cut", "targets": ["Body1"], "name": "Second", "keep_removed": keep})
            }
        };
        run(s, "solid.box", params);
    }

    fn design(self) -> Session {
        let mut s = Session::default();
        bar(&mut s, "Body1");
        self.make(&mut s);
        assert!(s.model.state().body(self.body()).is_some(), "{self:?}");
        s
    }
}

fn bar(s: &mut Session, name: &str) {
    run(s, "solid.box", json!({"length": 20, "width": 10, "height": 10, "corner": [0, 0, 0], "body_name": name, "name": "Bar"}));
}

fn small(s: &mut Session, name: &str, corner: [f64; 3]) {
    let params = json!({"length": 2, "width": 2, "height": 2, "corner": corner, "operation": "new", "body_name": name, "name": "Small"});
    run(s, "solid.box", params);
}

/// Everything a body can be given: Steel, a colour, hidden, see-through, out of the mass, a collision shape.
fn set_all(s: &mut Session, body: &str) {
    for (command, params) in [
        ("material.assign", json!({"bodies": [body], "material": "Steel"})),
        ("appearance.assign", json!({"bodies": [body], "color": "#ff0000"})),
        ("browser.visibility", json!({"items": [body], "visible": false})),
        ("browser.opacity", json!({"bodies": [body], "percent": 40})),
        ("body.mass", json!({"body": body, "include": false})),
        ("body.collision", json!({"body": body, "shape": "box"})),
    ] {
        run(s, command, params);
    }
}

/// Where the design holds something under the name `body`, outside its features.
fn set_for(s: &Session, body: &str) -> Vec<&'static str> {
    let d = &s.doc;
    let shown = serde_json::to_string(&s.visibility).unwrap();
    let columns = serde_json::to_string(&d.configs.columns).unwrap();
    let quoted = format!("\"{body}\"");
    [
        ("material", d.materials.contains_key(body)),
        ("colour", d.appearances.bodies.contains_key(body)),
        ("display", shown.contains(&quoted)),
        ("mass", d.massless_bodies.contains(body)),
        ("collision", d.collision_shapes.contains_key(body)),
        ("columns", columns.contains(&quoted)),
    ]
    .into_iter()
    .filter_map(|(what, set)| set.then_some(what))
    .collect()
}

const SET: [&str; 5] = ["material", "colour", "display", "mass", "collision"];

/// Deleted from the timeline, as a selection or with its component, renamed or not. Undo brings all of it
/// back, and the same feature made again starts with nothing set.
#[test]
fn what_is_set_for_a_piece_goes_with_the_join_that_split_it_off() {
    for second in ALL {
        for renamed in [false, true] {
            for (command, params) in [
                ("timeline.delete", json!({"feature": "Second"})),
                ("timeline.delete", json!({"features": ["Second", "Bar"]})),
                ("selection.delete", json!({"items": [{"type": "feature", "id": 2}]})),
            ] {
                let what = format!("{second:?}, renamed: {renamed}, {command} {params}");
                let mut s = second.design();
                let body = if renamed { "Lug" } else { second.body() };
                if renamed {
                    run(&mut s, "body.rename", json!({"body": second.body(), "name": "Lug"}));
                }
                set_all(&mut s, body);
                run(&mut s, "config.configure", json!({"materials": [body], "appearances": [body]}));
                let all: Vec<&str> = SET.into_iter().chain(["columns"]).collect();
                assert_eq!(set_for(&s, body), all, "{what}");
                run(&mut s, command, params.clone());
                assert_eq!(set_for(&s, body), [""; 0], "{what}");
                run(&mut s, "edit.undo", json!({}));
                assert_eq!(set_for(&s, body), all, "{what}, undone");
            }
        }
        // A numbered name (`Body2`) is not given out twice.
        if second == Second::Kept {
            continue;
        }
        let mut s = second.design();
        set_all(&mut s, second.body());
        run(&mut s, "timeline.delete", json!({"feature": "Second"}));
        second.make(&mut s);
        assert_eq!((s.model.state().body(second.body()).is_some(), set_for(&s, second.body())), (true, Vec::new()), "{second:?}, made again");
    }
}

/// With the whole component the piece is in.
#[test]
fn what_is_set_for_a_piece_goes_with_its_component() {
    for second in ALL {
        let mut s = Session::default();
        run(&mut s, "component.create", json!({"name": "Part", "grounded": false}));
        bar(&mut s, "Body1");
        second.make(&mut s);
        set_all(&mut s, second.body());
        run(&mut s, "config.configure", json!({"materials": [second.body()], "appearances": [second.body()]}));
        run(&mut s, "component.activate", json!({"component": 0}));
        run(&mut s, "component.delete", json!({"component": "Part"}));
        assert_eq!(set_for(&s, second.body()), [""; 0], "{second:?}");
    }
}

/// A used-up body had the name the piece has now. Deleting that body leaves the piece what it was given.
#[test]
fn a_piece_keeps_what_is_set_for_it_when_a_body_that_had_its_name_is_deleted() {
    for second in ALL {
        let mut s = Session::default();
        bar(&mut s, "Body1");
        small(&mut s, "Stopper", [15.0, 4.0, 8.0]);
        run(&mut s, "solid.combine", json!({"target": "Body1", "tools": ["Stopper"], "operation": "cut", "name": "Notch"}));
        let before = s.model.state().bodies.len();
        second.make(&mut s);
        let state = s.model.state();
        let piece =
            state.bodies.iter().skip(before).map(|b| b.name.clone()).find(|name| name.starts_with("Body1 (") || second == Second::Kept).unwrap();
        run(&mut s, "body.rename", json!({"body": piece, "name": "Stopper"}));
        set_all(&mut s, "Stopper");
        run(&mut s, "timeline.delete", json!({"features": ["Notch", "Small"]}));
        assert_eq!((s.model.state().body("Stopper").is_some(), set_for(&s, "Stopper")), (true, SET.to_vec()), "{second:?}");
    }
}

/// A body made while the piece had its name is `Body2`, and a Move names it so. The design still opens
/// and moves it when the two are in separate configurations.
#[test]
fn a_feature_on_a_body_that_shares_its_asked_name_with_a_piece_still_finds_it() {
    let mut s = Second::Join.design();
    run(&mut s, "body.rename", json!({"body": "Body1 (1)", "name": "Lug"}));
    small(&mut s, "Lug", [60.0, 0.0, 0.0]);
    run(&mut s, "solid.move", json!({"bodies": ["Body2"], "translate": [0, 0, 50], "name": "Lift"}));
    run(&mut s, "config.configure", json!({"features": ["Second", "Small"]}));
    for (name, second, other) in [("Piece", "false", "true"), ("Other", "true", "false")] {
        run(&mut s, "config.row", json!({"name": name, "values": {"suppress:Second": second, "suppress:Small": other}}));
    }
    run(&mut s, "config.row", json!({"name": "Default", "delete": true}));
    run(&mut s, "config.activate", json!({"row": "Other"}));
    let check = |s: &Session, what: &str| {
        let failed = s.model.results.iter().find_map(|r| r.error.clone());
        assert!(failed.is_none(), "{what}: {failed:?}");
        let z = s.model.state().body("Body2").map(|b| b.measure().unwrap().centroid.z);
        assert!(z.is_some_and(|z| (z - 51.0).abs() < 1e-6), "{what}: {z:?}");
    };
    check(&s, "made");
    let path = std::env::temp_dir().join(format!("solidcraft-piece-name-{}.sc", std::process::id()));
    run(&mut s, "file.save", json!({"path": path}));
    let mut opened = Session::default();
    run(&mut opened, "doc.open", json!({"path": path}));
    check(&opened, "opened");
    let _ = std::fs::remove_file(&path);
}

/// A linked design, or a STEP file, loses a body of the name this design's suppressed piece has.
#[test]
fn a_suppressed_piece_keeps_what_is_set_for_it_when_a_link_loses_a_body_of_its_name() {
    let dir = std::env::temp_dir().join(format!("solidcraft-piece-settings-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for second in ALL {
        for step in [false, true] {
            let what = format!("{second:?}, step: {step}");
            let path = dir.join(format!("{second:?}.{}", if step { "step" } else { "sc" }));
            let mut part = Session::default();
            bar(&mut part, "Plate");
            small(&mut part, "Lug", [60.0, 0.0, 0.0]);
            let write = |part: &mut Session| run(part, if step { "file.export_step" } else { "file.save" }, json!({"path": path}));
            write(&mut part);
            let mut s = second.design();
            run(&mut s, "body.rename", json!({"body": second.body(), "name": "Lug"}));
            set_all(&mut s, "Lug");
            run(&mut s, "timeline.suppress", json!({"features": ["Second"], "suppressed": true}));
            run(&mut s, if step { "file.insert_step" } else { "component.insert_design" }, json!({"path": path, "name": "Part"}));
            assert!(s.model.state().body("Lug").is_some(), "{what}");
            run(&mut part, "timeline.delete", json!({"feature": "Small"}));
            write(&mut part);
            run(&mut s, "component.update_links", json!({}));
            assert!(s.model.state().body("Lug").is_none(), "{what}");
            run(&mut s, "timeline.suppress", json!({"features": ["Second"], "suppressed": false}));
            assert!(s.model.state().body("Lug").is_some(), "{what}");
            assert_eq!(set_for(&s, "Lug"), SET, "{what}");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}
