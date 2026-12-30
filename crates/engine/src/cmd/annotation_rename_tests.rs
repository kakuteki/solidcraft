//! Annotations on a body that gets another name: by a rename, and by Break Link, which gives a body the name it has in the
//! assembly (#RENAME).

use std::collections::BTreeSet;

use serde_json::Value;
use solidcraft_derive::json;
use solidcraft_doc::annotations::{ModelControls, PlaneSource};

use crate::Session;

#[track_caller]
fn run(s: &mut Session, cmd: &str, p: Value) -> Value {
    s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"))
}

/// A plate `Plate`, 60 x 40 x 8 mm, in a component. On a front plane: datum A below it, a flatness frame on its top with a
/// saved check, and, with `dimensions`, its height. On a plane on its top, with `dimensions`: its width. The id
/// of the frame.
fn annotated(s: &mut Session, dimensions: bool) -> u64 {
    let part = run(s, "component.create", json!({"name": "Bracket"}))["component"].as_u64().unwrap();
    run(s, "solid.box", json!({"length": 60, "width": 40, "height": 8, "body_name": "Plate", "operation": "new"}));
    run(s, "component.activate", json!({"component": 0}));
    let plane = |s: &mut Session, name: &str, on: Value| {
        run(s, "annotation.plane.add", json!({"component": part, "name": name, "on": on}))["plane"].as_u64().unwrap()
    };
    let front = plane(s, "Front", json!({"view": "front"}));
    let top = plane(s, "Top", json!({"face": [30, 20, 8]}));
    run(s, "annotation.datum.add", json!({"plane": front, "controls": {"edge": {"edge": [30, 0, 0]}}, "at": [30, -10], "letters": "A"}));
    let p = json!({"plane": front, "controls": {"face": [30, 20, 8]}, "at": [30, 20], "characteristic": "flatness", "tolerance_mm": 0.05});
    let frame = run(s, "annotation.frame.add", p)["id"].as_u64().unwrap();
    let points: Vec<[i32; 3]> = [5, 30, 55].into_iter().flat_map(|x| [5, 20, 35].map(|y| [x, y, 8])).collect();
    assert_eq!(run(s, "annotation.zone.save_check", json!({"frame": frame, "points": points}))["verdict"], "fits");
    if dimensions {
        for (plane, kind, to) in [(front, "vertical", [0, 0, 0]), (top, "aligned", [0, 40, 8])] {
            let corners = json!([{"vertex": [0, 0, 8], "body": "Plate"}, {"vertex": to, "body": "Plate"}]);
            run(s, "sketch.dimension", json!({"sketch": plane, "entities": corners, "type": kind, "text_at": [-20, 4]}));
        }
    }
    frame
}

/// The status of each annotation and annotation plane, and the text of each dimension.
fn read(s: &mut Session) -> (BTreeSet<String>, Vec<String>) {
    let (list, planes) = (run(s, "annotation.list", json!({})), run(s, "annotation.plane.list", json!({})));
    let items = list["items"].as_array().unwrap();
    let status = items.iter().chain(planes["planes"].as_array().unwrap()).map(|row| row["status"].as_str().unwrap().to_string()).collect();
    let texts = items.iter().filter(|i| i["kind"] == "dimension").map(|i| i["text"].as_str().unwrap().to_string()).collect();
    (status, texts)
}

/// The bodies that all annotations of the design name.
fn named(s: &Session) -> BTreeSet<String> {
    let mut bodies = BTreeSet::new();
    for plane in &s.doc.annotations.planes {
        if let PlaneSource::Face { face, .. } = &plane.on {
            bodies.insert(face.body.clone());
        }
        let on = plane.datums.iter().map(|d| &d.controls).chain(plane.frames.iter().map(|f| &f.controls));
        bodies.extend(on.filter_map(ModelControls::reference).map(|reference| reference.body().to_string()));
        bodies.extend(plane.frames.iter().flat_map(|f| &f.checks).map(|check| check.face.body.clone()));
        bodies.extend(plane.sketch.linked_bodies().into_iter().map(str::to_string));
    }
    bodies
}

fn ok(texts: &[&str]) -> (BTreeSet<String>, Vec<String>) {
    (["ok".to_string()].into(), texts.iter().map(|text| text.to_string()).collect())
}

/// What is on a body follows it to its new name, a saved flatness check with its frame. A body that has the old name
/// afterwards is another one. Undo gives the old name back.
#[test]
fn annotations_follow_a_body_to_its_new_name() {
    let mut s = Session::default();
    let frame = annotated(&mut s, true);
    let checks = |s: &mut Session| run(s, "annotation.frame.inspect", json!({"frame": frame}))["inspection"]["checks"].clone();
    let before = s.doc.annotations.clone();
    assert_eq!((read(&mut s), checks(&mut s)), (ok(&["8", "40"]), json!(["matches_requirement"])));

    run(&mut s, "body.rename", json!({"body": "Plate", "name": "Base"}));
    assert_eq!(named(&s), ["Base".to_string()].into());
    run(&mut s, "solid.box", json!({"length": 60, "width": 40, "height": 30, "corner": [0, 300, 0], "body_name": "Plate", "operation": "new"}));
    assert_eq!((read(&mut s), checks(&mut s)), (ok(&["8", "40"]), json!(["matches_requirement"])));

    run(&mut s, "edit.undo", json!({}));
    run(&mut s, "edit.undo", json!({}));
    assert_eq!(s.doc.annotations, before);
    assert_eq!(read(&mut s), ok(&["8", "40"]));
}

/// A body of a linked design was renamed in the assembly. Break Link builds it under its own name and then gives it the
/// one it has there: the annotations that come in with the part are on it.
#[test]
fn break_link_keeps_the_annotations_on_a_body_renamed_in_the_assembly() {
    let dir = crate::tests::Folder::new("annotation-rename");
    let path = dir.path("bracket.sc");
    let mut part = Session::default();
    annotated(&mut part, false);
    run(&mut part, "file.save", json!({"path": path}));
    for name in ["Plate", "Base"] {
        let mut s = Session::default();
        let linked = run(&mut s, "component.insert_design", json!({"path": path, "name": "Linked"}))["component"].as_u64().unwrap();
        run(&mut s, "body.rename", json!({"body": "Plate", "name": name}));
        let reply = run(&mut s, "component.break_link", json!({"component": linked}));
        assert_eq!(reply["history"], true, "{name}: {reply}");
        assert_eq!(s.doc.annotations.planes.len(), 2, "{name}: {reply}");
        assert_eq!((read(&mut s), named(&s)), (ok(&[]), [name.to_string()].into()), "{name}: {reply}");
    }
}
