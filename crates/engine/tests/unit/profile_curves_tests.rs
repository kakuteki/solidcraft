//! Profiles picked by the curves around them stay the same region when a parameter moves the
//! sketch, where a pick by point can land in another region.

use cad_geom::det::DetMath;
use serde_json::Value;
use solidcraft_derive::json;
use solidcraft_geom::MeshGeom;

use crate::Session;
use solidcraft_doc::{FeatureKind, ProfileSel};

fn run(s: &mut Session, id: &str, p: Value) -> Value {
    match s.execute(id, &p) {
        Ok(v) => v,
        Err(e) => panic!("{id} {p}: {e}"),
    }
}

fn volumes(s: &Session) -> Vec<f64> {
    s.model.state().bodies.iter().map(|b| b.body.mesh(&solidcraft_kernel::MeshTolerance::chord(1e-2)).unwrap().measure().volume).collect()
}

fn last_error(s: &Session) -> Option<String> {
    let id = s.doc.features.last().unwrap().id;
    s.model.result(id).and_then(|r| r.error.clone())
}

/// A 60 × 20 tray split in two by a divider `split` mm from its left side: the left bay is
/// bounded by the left side, the divider and the pieces of the bottom and top the divider cuts.
fn tray() -> Session {
    let mut s = crate::session();
    run(&mut s, "parameters.change", json!({"name": "split", "expression": "30 mm"}));
    run(&mut s, "sketch.create", json!({"plane": "XY", "name": "Tray"}));
    run(&mut s, "sketch.line", json!({"points": [[0, 0], [60, 0], [60, 20], [0, 20]], "closed": true, "ids": ["bottom", "right", "top", "left"]}));
    run(&mut s, "sketch.constraint.fix", json!({"entities": ["bottom", "right", "top", "left"]}));
    run(&mut s, "sketch.line", json!({"points": [[30, 0], [30, 20]], "ids": ["div"]}));
    run(&mut s, "sketch.constraint.coincident", json!({"a": "div.start", "b": "bottom"}));
    run(&mut s, "sketch.constraint.coincident", json!({"a": "div.end", "b": "top"}));
    run(&mut s, "sketch.constraint.horizontal_vertical", json!({"line": "div"}));
    run(&mut s, "sketch.dimension", json!({"entities": ["left", "div"], "value": "split"}));
    run(&mut s, "sketch.finish", json!({}));
    s
}

fn extrude_kind(s: &Session) -> ProfileSel {
    match &s.doc.features.last().unwrap().kind {
        FeatureKind::Extrude { profiles, .. } => profiles.clone(),
        k => panic!("{k:?}"),
    }
}

/// The user's case: the left bay picked by its curves keeps extruding the left bay when
/// `split` moves the divider past the old pick point; a pick by that point (as a design saved
/// before picks were stored by curves holds it) silently extrudes the right bay instead.
#[test]
fn a_profile_picked_by_curves_follows_a_parameter_change() {
    let mut s = tray();
    run(&mut s, "solid.extrude", json!({"sketch": "Tray", "profiles": [{"curves": ["left", "bottom", "div", "top"]}], "distance": 10}));
    let v = volumes(&s);
    assert_eq!(v.len(), 1);
    assert!((v[0] - 30.0 * 20.0 * 10.0).abs() < 1.0, "{v:?}");
    run(&mut s, "parameters.change", json!({"name": "split", "expression": "20 mm"}));
    assert_eq!(last_error(&s), None);
    let v = volumes(&s);
    assert!((v[0] - 20.0 * 20.0 * 10.0).abs() < 1.0, "still the left bay, now 20 wide: {v:?}");

    // The same bay picked by a point (25, 10), stored as a point.
    let mut s = tray();
    run(&mut s, "solid.extrude", json!({"sketch": "Tray", "profiles": [{"point": [25, 10]}], "distance": 10}));
    let id = s.doc.features.last().unwrap().id;
    if let Some(f) = s.doc_mut().feature_mut(id)
        && let FeatureKind::Extrude { profiles, .. } = &mut f.kind
    {
        *profiles = ProfileSel::Points { points: vec![solidcraft_kernel::api::record::Vec2::new(25.0, 10.0)] };
    }
    s.refresh();
    assert!((volumes(&s)[0] - 6000.0).abs() < 1.0);
    run(&mut s, "parameters.change", json!({"name": "split", "expression": "20 mm"}));
    let v = volumes(&s);
    assert!((v[0] - 40.0 * 20.0 * 10.0).abs() < 1.0, "the point now sits in the right bay: {v:?}");
}

/// A pick by point is stored by the curves around the picked profile, so it follows too.
#[test]
fn a_point_pick_is_stored_by_curves() {
    let mut s = tray();
    run(&mut s, "solid.extrude", json!({"sketch": "Tray", "profiles": [{"point": [25, 10]}], "distance": 10}));
    let ProfileSel::Curves { loops, .. } = extrude_kind(&s) else { panic!("{:?}", extrude_kind(&s)) };
    let mut ids = loops[0].clone();
    ids.sort();
    assert_eq!(ids, ["bottom", "div", "left", "top"]);
    run(&mut s, "parameters.change", json!({"name": "split", "expression": "20 mm"}));
    assert_eq!(last_error(&s), None);
    assert!((volumes(&s)[0] - 4000.0).abs() < 1.0, "{:?}", volumes(&s));
}

/// The parabola y = x² as a conic (rho 0.5 between (-6, 36) and (6, 36) with its tangents
/// meeting at (0, -36)), fixed, and a chord across it `h` above its vertex: the region between
/// them has the area 4/3 h^(3/2), and the chord uses a part of the conic only.
fn parabola_and_chord() -> Session {
    let mut s = crate::session();
    run(&mut s, "parameters.change", json!({"name": "h", "expression": "4 mm"}));
    run(&mut s, "sketch.create", json!({"plane": "XY", "name": "Bowl"}));
    run(&mut s, "sketch.conic", json!({"start": [-6, 36], "end": [6, 36], "apex": [0, -36], "rho": 0.5, "connect": false}));
    run(&mut s, "sketch.constraint.fix", json!({"entities": ["n1.start", "n1.end", "n1.apex"]}));
    run(&mut s, "sketch.line", json!({"points": [[-2, 4], [2, 4]], "ids": ["chord"]}));
    run(&mut s, "sketch.constraint.horizontal_vertical", json!({"line": "chord", "mode": "horizontal"}));
    run(&mut s, "sketch.constraint.coincident", json!({"a": "chord.start", "b": "n1"}));
    run(&mut s, "sketch.constraint.coincident", json!({"a": "chord.end", "b": "n1"}));
    run(&mut s, "sketch.dimension", json!({"entities": ["origin", "chord.start"], "type": "vertical", "value": "h"}));
    s
}

/// The loop the last feature saved.
fn saved_loop(s: &Session) -> Vec<String> {
    let ProfileSel::Curves { loops, .. } = extrude_kind(s) else { panic!("{:?}", extrude_kind(s)) };
    loops[0].clone()
}

/// How many spans of curve `id` lie on the outer loop of each profile of the first sketch.
fn spans(s: &Session, id: &str) -> Vec<usize> {
    s.model.state().sketches[0].profiles.iter().map(|p| p.outer_curves.iter().filter(|c| *c == id).count()).collect()
}

/// The bodies' exact volumes: a region bounded by a conic or a spline is off by the chord error
/// in [`volumes`].
fn exact_volumes(s: &Session) -> Vec<f64> {
    s.model.state().bodies.iter().map(|b| solidcraft_kernel::measure(&b.body).unwrap().volume).collect()
}

/// A vertical line `id` at x = 1 from the parabola up to the chord, in the sketch being edited.
fn line_at_x1(s: &mut Session, id: &str) {
    run(s, "sketch.line", json!({"points": [[1, 1], [1, 4]], "ids": [id]}));
    run(s, "sketch.constraint.horizontal_vertical", json!({"line": id, "mode": "vertical"}));
    run(s, "sketch.constraint.coincident", json!({"a": format!("{id}.start"), "b": "n1"}));
    run(s, "sketch.constraint.coincident", json!({"a": format!("{id}.end"), "b": "chord"}));
    run(s, "sketch.dimension", json!({"entities": ["origin", format!("{id}.start")], "type": "horizontal", "value": "1 mm"}));
}

/// The parabola and chord, with a wall from the parabola at x = 1 up to the chord: both sides
/// of it are bounded by the conic, the chord and the wall, the left side by more of the conic.
fn parabola_chord_and_wall() -> Session {
    let mut s = parabola_and_chord();
    line_at_x1(&mut s, "wall");
    run(&mut s, "sketch.finish", json!({}));
    s
}

/// A point pick of the region a part of a conic and a chord bound is saved as those two curves,
/// once each, although the loop has the conic once per span it is flattened into. A parameter
/// that moves the chord changes how many spans lie on the loop, and the feature still extrudes
/// that region (saved span by span, it failed with "no profile of Bowl is bounded by exactly").
#[test]
fn a_point_pick_bounded_by_part_of_a_conic_follows_a_parameter_change() {
    let mut s = parabola_and_chord();
    run(&mut s, "sketch.finish", json!({}));
    let before = spans(&s, "n1");
    assert!(before.iter().all(|n| *n > 1), "the conic must be in several spans to show the case: {before:?}");
    run(&mut s, "solid.extrude", json!({"sketch": "Bowl", "profiles": [{"point": [0, 3]}], "distance": 3}));
    let mut saved = saved_loop(&s);
    saved.sort();
    assert_eq!(saved, ["chord", "n1"]);
    let v = exact_volumes(&s);
    assert!((v[0] - 4.0 / 3.0 * 8.0 * 3.0).abs() < 1e-3, "4/3 x 4^1.5 x 3 = 32: {v:?}");
    run(&mut s, "parameters.change", json!({"name": "h", "expression": "25 mm"}));
    assert_ne!(spans(&s, "n1"), before, "the change must move the number of spans on the loop");
    assert_eq!(last_error(&s), None);
    let v = exact_volumes(&s);
    assert!((v[0] - 4.0 / 3.0 * 125.0 * 3.0).abs() < 1e-3, "4/3 x 25^1.5 x 3 = 500: {v:?}");
}

/// A pick of the conic and chord region saved by those curves once each falls back as a loop of
/// lines, arcs and circles does: a line drawn across the region from the conic to the chord cuts
/// it in two, and the feature extrudes both halves, the region that was picked.
#[test]
fn a_point_pick_bounded_by_part_of_a_conic_falls_back_when_a_line_cuts_it() {
    let mut s = parabola_and_chord();
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "solid.extrude", json!({"sketch": "Bowl", "profiles": [{"point": [0, 3]}], "distance": 3}));
    run(&mut s, "sketch.edit", json!({"sketch": "Bowl"}));
    line_at_x1(&mut s, "split");
    run(&mut s, "sketch.finish", json!({}));
    assert_eq!(s.model.state().sketches[0].profiles.len(), 2, "the line cuts the region in two");
    assert_eq!(last_error(&s), None);
    let v: f64 = exact_volumes(&s).iter().sum();
    assert!((v - 32.0).abs() < 1e-3, "both halves, 4/3 x 4^1.5 x 3 = 32: {v}");
}

/// The same for a part of a spline: a fixed spline through five points of y = x² and a chord
/// with its ends on it, `h` above its vertex. After the chord moves, the feature extrudes the
/// region a fresh pick by point finds.
#[test]
fn a_point_pick_bounded_by_part_of_a_spline_follows_a_parameter_change() {
    let mut s = crate::session();
    run(&mut s, "parameters.change", json!({"name": "h", "expression": "4 mm"}));
    run(&mut s, "sketch.create", json!({"plane": "XY", "name": "Bowl"}));
    run(&mut s, "sketch.spline.fit_point", json!({"points": [[-6, 36], [-3, 9], [0, 0], [3, 9], [6, 36]]}));
    run(&mut s, "sketch.constraint.fix", json!({"entities": ["s1"]}));
    run(&mut s, "sketch.line", json!({"points": [[-2, 4], [2, 4]], "ids": ["chord"]}));
    run(&mut s, "sketch.constraint.horizontal_vertical", json!({"line": "chord", "mode": "horizontal"}));
    run(&mut s, "sketch.constraint.coincident", json!({"a": "chord.start", "b": "s1"}));
    run(&mut s, "sketch.constraint.coincident", json!({"a": "chord.end", "b": "s1"}));
    run(&mut s, "sketch.dimension", json!({"entities": ["origin", "chord.start"], "type": "vertical", "value": "h"}));
    run(&mut s, "sketch.finish", json!({}));
    let at = |s: &Session| spans(s, "s1").into_iter().max().unwrap_or(0);
    let before = at(&s);
    assert!(before > 1, "the spline must be in several spans to show the case: {before}");
    run(&mut s, "solid.extrude", json!({"sketch": "Bowl", "profiles": [{"point": [0, 3]}], "distance": 3}));
    let mut saved = saved_loop(&s);
    saved.sort();
    assert_eq!(saved, ["chord", "s1"]);
    run(&mut s, "parameters.change", json!({"name": "h", "expression": "25 mm"}));
    assert_ne!(at(&s), before, "the change must move the number of spans on the loop");
    assert_eq!(last_error(&s), None);
    run(&mut s, "solid.extrude", json!({"sketch": "Bowl", "profiles": [{"point": [0, 3]}], "distance": 3, "operation": "new"}));
    let v = exact_volumes(&s);
    assert_eq!(v.len(), 2, "{v:?}");
    assert!(v[0] > 100.0 && (v[0] - v[1]).abs() < 1e-9 * v[1], "the region below the moved chord: {v:?}");
}

/// A design saved with the conic span by span, as picks were saved before: after the same change
/// no region has those spans, and the pick is the error it was, not a guess.
#[test]
fn a_pick_saved_span_by_span_keeps_its_exact_meaning() {
    let mut s = parabola_and_chord();
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "solid.extrude", json!({"sketch": "Bowl", "profiles": [{"point": [0, 3]}], "distance": 3}));
    let spans_saved = s.model.state().sketches[0].profiles[0].outer_curves.clone();
    assert!(spans_saved.iter().filter(|id| *id == "n1").count() > 1, "{spans_saved:?}");
    let id = s.doc.features.last().unwrap().id;
    if let Some(f) = s.doc_mut().feature_mut(id)
        && let FeatureKind::Extrude { profiles, .. } = &mut f.kind
    {
        *profiles = ProfileSel::Curves { loops: vec![spans_saved], sides: Vec::new(), holes: Vec::new() };
    }
    s.refresh();
    assert_eq!(last_error(&s), None, "as saved, the spans still name the region");
    run(&mut s, "parameters.change", json!({"name": "h", "expression": "25 mm"}));
    let error = last_error(&s).expect("no region has the saved spans");
    assert!(error.contains("no profile of Bowl is bounded by exactly"), "{error}");
}

/// A quarter disc closed by a spline `s1`, and a spline `s2` that ends at the arc's corner,
/// tangent to it from outside. Before #20246 the loop ran through a hairline span of `s2` there,
/// and a pick saved span by span named it once (#25597). The profile search no longer takes that
/// detour, so the saved spans less `s2` are the region: the pick falls back to it, with a note.
/// A curve the sketch does not have is no such span, and stays an error.
#[test]
fn a_span_pick_saved_with_a_hairline_spline_span_falls_back_without_it() {
    let mut s = crate::session();
    run(&mut s, "sketch.create", json!({"plane": "XY", "name": "Quarter"}));
    run(&mut s, "sketch.arc.center_point", json!({"center": [0, 0], "start": [10, 0], "end": [0, 10]}));
    run(&mut s, "sketch.line", json!({"points": [[0, 0], [10, 0]]}));
    run(&mut s, "sketch.spline.control_point", json!({"points": [[0, 10], [-1, 6], [-1, 4], [0, 0]], "connect": false}));
    let tangent = [[7.075556, 8.034845], [8.964569, 5.783607], [10.0, 2.938783], [10.0, 0.0]];
    run(&mut s, "sketch.spline.control_point", json!({"points": tangent, "connect": false}));
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "solid.extrude", json!({"sketch": "Quarter", "profiles": [{"point": [3, 3]}], "distance": 2}));
    let built = exact_volumes(&s);
    let profiles = &s.model.state().sketches[0].profiles;
    assert_eq!(profiles.len(), 1, "no hairline region beside the corner");
    let now = profiles[0].outer_curves.clone();
    assert!(!now.contains(&"s2".to_string()) && now.iter().filter(|id| *id == "s1").count() > 1, "{now:?}");
    let id = s.doc.features.last().unwrap().id;
    let pick = |s: &mut Session, extra: &str| {
        let mut saved = now.clone();
        saved.push(extra.into());
        if let Some(f) = s.doc_mut().feature_mut(id)
            && let FeatureKind::Extrude { profiles, .. } = &mut f.kind
        {
            *profiles = ProfileSel::Curves { loops: vec![saved], sides: Vec::new(), holes: Vec::new() };
        }
        s.refresh();
    };
    pick(&mut s, "s2");
    assert_eq!(last_error(&s), None);
    let warning = s.model.result(id).and_then(|r| r.warning.clone()).unwrap_or_default();
    assert!(warning.contains("`s2`"), "{warning}");
    let v = exact_volumes(&s);
    assert!(v.len() == 1 && (v[0] - built[0]).abs() < 1e-9 * built[0], "{v:?} vs {built:?}");
    pick(&mut s, "s3");
    let error = last_error(&s).expect("a curve the sketch lacks is no dropped span");
    assert!(error.contains("no profile of Quarter is bounded by exactly"), "{error}");
}

/// A loop of lines and arcs that lists a curve twice (a circle's two arcs on a band across it)
/// keeps its saved form: an analytic loop is read as its curves whatever the pieces already.
#[test]
fn an_analytic_pick_is_saved_piece_by_piece_as_before() {
    let mut s = crate::session();
    run(&mut s, "sketch.create", json!({"plane": "XY", "name": "Band"}));
    run(&mut s, "sketch.circle.center", json!({"center": [0, 0], "radius": 10}));
    run(&mut s, "sketch.line", json!({"points": [[-20, -3], [20, -3]], "ids": ["low"]}));
    run(&mut s, "sketch.line", json!({"points": [[-20, 3], [20, 3]], "ids": ["high"]}));
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "solid.extrude", json!({"sketch": "Band", "profiles": [{"point": [0, 0]}], "distance": 10}));
    let saved = saved_loop(&s);
    let circle: Vec<&String> = saved.iter().filter(|id| !["low", "high"].contains(&id.as_str())).collect();
    assert!(circle.len() == 2 && circle[0] == circle[1], "the circle once for each of its arcs: {saved:?}");
    assert_eq!(last_error(&s), None);
}

/// A loop with the output of a free-form offset keeps its spans as saved: a spline arch, its
/// offset 1 mm inside, and two lines across both bound a strip, picked by a point in it.
#[test]
fn a_pick_with_an_offset_output_is_saved_span_by_span_as_before() {
    let mut s = crate::session();
    run(&mut s, "sketch.create", json!({"plane": "XY", "name": "Arch"}));
    run(&mut s, "sketch.spline.fit_point", json!({"points": [[-10, 0], [-5, 8], [0, 10], [5, 8], [10, 0]]}));
    run(&mut s, "sketch.constraint.fix", json!({"entities": ["s1"]}));
    run(&mut s, "sketch.offset", json!({"curves": ["s1"], "distance": 1, "side": [0, 0], "chain": false}));
    run(&mut s, "sketch.line", json!({"points": [[-3, 0], [-3, 15]], "ids": ["west"]}));
    run(&mut s, "sketch.line", json!({"points": [[3, 0], [3, 15]], "ids": ["east"]}));
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "solid.extrude", json!({"sketch": "Arch", "profiles": [{"point": [0, 9.5]}], "distance": 2}));
    let saved = saved_loop(&s);
    let repeated = saved.iter().any(|id| saved.iter().filter(|other| *other == id).count() > 1);
    assert!(repeated, "saved span by span: {saved:?}");
    assert!(saved.iter().any(|id| !["s1", "west", "east"].contains(&id.as_str())), "with the offset output: {saved:?}");
}

/// The same with the output of an analytic offset: a spline arch, a line across it and the line's
/// offset 1 mm above bound a strip, picked by a point in it; the arch stays span by span.
#[test]
fn a_pick_with_an_analytic_offset_output_is_saved_span_by_span_as_before() {
    let mut s = crate::session();
    run(&mut s, "sketch.create", json!({"plane": "XY", "name": "Arch"}));
    run(&mut s, "sketch.spline.fit_point", json!({"points": [[-10, 0], [-5, 8], [0, 10], [5, 8], [10, 0]]}));
    run(&mut s, "sketch.constraint.fix", json!({"entities": ["s1"]}));
    run(&mut s, "sketch.line", json!({"points": [[-12, 5], [12, 5]], "ids": ["base"]}));
    run(&mut s, "sketch.constraint.fix", json!({"entities": ["base"]}));
    run(&mut s, "sketch.offset", json!({"curves": ["base"], "distance": 1, "side": [0, 7], "chain": false}));
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "solid.extrude", json!({"sketch": "Arch", "profiles": [{"point": [0, 5.5]}], "distance": 2}));
    let saved = saved_loop(&s);
    assert!(saved.iter().filter(|id| *id == "s1").count() > 1, "the arch saved span by span: {saved:?}");
    assert!(saved.iter().any(|id| !["s1", "base"].contains(&id.as_str())), "with the offset output: {saved:?}");
}

/// Two regions bounded by the same curves are told apart by their span counts, so the pick keeps
/// them. When the counts move, the order of the curves round each region still tells them apart:
/// the left side runs conic, wall, chord and the right side conic, chord, wall. The pick follows
/// the left side, no guess.
#[test]
fn a_span_pick_between_two_regions_of_the_same_curves_follows_their_order() {
    let mut s = parabola_chord_and_wall();
    run(&mut s, "solid.extrude", json!({"sketch": "Bowl", "profiles": [{"point": [-1, 3]}], "distance": 3}));
    let saved = saved_loop(&s);
    assert!(saved.iter().filter(|id| *id == "n1").count() > 1, "saved span by span: {saved:?}");
    // Left of the wall: the integral of 4 - x² from -2 to 1 is 9.
    let v = exact_volumes(&s);
    assert!((v[0] - 27.0).abs() < 1e-3, "{v:?}");
    run(&mut s, "parameters.change", json!({"name": "h", "expression": "25 mm"}));
    let now = spans(&s, "n1");
    assert!(!now.contains(&saved.iter().filter(|id| *id == "n1").count()), "no region has the saved spans: {now:?}");
    assert_eq!(last_error(&s), None, "the left side is the one region with the saved order");
    // The integral of 25 - x² from -5 to 1 is 108.
    let v = exact_volumes(&s);
    assert!((v[0] - 324.0).abs() < 1e-3, "{v:?}");
}

/// Of two regions bounded by the same curves, the one picked is cut by a new line: the other is
/// now the one region those curves bound, and it is not taken for the one picked. The pick was
/// saved span by span, and no region has those spans now: an error, not the other region.
#[test]
fn a_span_pick_is_not_taken_for_its_twin_when_a_line_cuts_it() {
    let mut s = parabola_chord_and_wall();
    // Right of the wall: the integral of 4 - x² from 1 to 2 is 5/3.
    run(&mut s, "solid.extrude", json!({"sketch": "Bowl", "profiles": [{"point": [1.5, 3]}], "distance": 3}));
    let v = exact_volumes(&s);
    assert!((v[0] - 5.0).abs() < 1e-3, "{v:?}");
    let saved = saved_loop(&s);
    assert!(saved.iter().filter(|id| *id == "n1").count() > 1, "saved span by span: {saved:?}");
    run(&mut s, "sketch.edit", json!({"sketch": "Bowl"}));
    run(&mut s, "sketch.line", json!({"points": [[1.6, 2], [1.6, 4]], "ids": ["cut"]}));
    run(&mut s, "sketch.constraint.horizontal_vertical", json!({"line": "cut", "mode": "vertical"}));
    run(&mut s, "sketch.constraint.coincident", json!({"a": "cut.start", "b": "n1"}));
    run(&mut s, "sketch.constraint.coincident", json!({"a": "cut.end", "b": "chord"}));
    run(&mut s, "sketch.finish", json!({}));
    let error = last_error(&s).unwrap_or_else(|| panic!("the left region was taken: {:?}", exact_volumes(&s)));
    assert!(error.contains("no profile of Bowl is bounded by exactly"), "{error}");
}

/// New explicit API lists are sets even when reordered or repeated. Their saved
/// form must not accidentally become a legacy graph-span multiset.
#[test]
fn explicit_curve_pick_normalizes_repeats_before_save_and_parameter_edit() {
    let mut s = tray();
    run(&mut s, "solid.extrude", json!({"sketch":"Tray","profiles":[{"curves":["top","bottom","div","left","bottom","top"]}],"distance":10}));
    let ProfileSel::Curves { loops, .. } = extrude_kind(&s) else { panic!("{:?}", extrude_kind(&s)) };
    assert_eq!(loops, vec![vec!["top", "bottom", "div", "left"]]);
    let mut reopened = crate::session_new(solidcraft_doc::format::read(&s.doc.to_json()).unwrap());
    run(&mut reopened, "parameters.change", json!({"name":"split","expression":"20 mm"}));
    assert_eq!(last_error(&reopened), None);
    assert!((volumes(&reopened)[0] - 4000.0).abs() < 1.0);
}

#[test]
fn repeated_explicit_curve_ids_do_not_count_split_graph_spans() {
    let mut s = crate::session();
    run(&mut s, "sketch.create", json!({"plane":"XY","name":"S"}));
    run(&mut s, "sketch.line", json!({"points":[[0,0],[10,0],[10,10],[0,10]],"closed":true,"ids":["a","b","c","d"]}));
    run(&mut s, "sketch.line", json!({"points":[[5,-5],[5,0]],"ids":["stub"]}));
    run(&mut s, "sketch.finish", json!({}));
    assert_eq!(s.model.state().sketches[0].profiles[0].outer_curves.iter().filter(|id| *id == "a").count(), 2);
    run(&mut s, "solid.extrude", json!({"sketch":"S","profiles":[{"curves":["d","a","a","a","c","b"]}],"distance":2}));
    let ProfileSel::Curves { loops, .. } = extrude_kind(&s) else { panic!("{:?}", extrude_kind(&s)) };
    assert_eq!(loops, vec![vec!["d", "a", "c", "b"]]);
    let reopened = crate::session_new(solidcraft_doc::format::read(&s.doc.to_json()).unwrap());
    assert_eq!(last_error(&reopened), None);
    assert!((volumes(&reopened)[0] - 200.0).abs() < 1e-3);
}

/// Curves cut into several pieces of one loop still name it: a line ending on the square's
/// bottom from outside cuts the bottom in two, both pieces on the square's loop.
#[test]
fn a_curve_cut_into_pieces_still_names_its_profile() {
    let mut s = crate::session();
    run(&mut s, "sketch.create", json!({"plane": "XY", "name": "S"}));
    run(&mut s, "sketch.line", json!({"points": [[0, 0], [10, 0], [10, 10], [0, 10]], "closed": true, "ids": ["a", "b", "c", "d"]}));
    run(&mut s, "sketch.line", json!({"points": [[5, -5], [5, 0]], "ids": ["stub"]}));
    run(&mut s, "sketch.finish", json!({}));
    let ps = &s.model.state().sketches[0].profiles;
    assert_eq!(ps.len(), 1);
    assert_eq!(ps[0].outer_curves.iter().filter(|c| *c == "a").count(), 2, "the bottom is in two pieces: {:?}", ps[0].outer_curves);
    run(&mut s, "solid.extrude", json!({"sketch": "S", "profiles": [{"curves": ["a", "b", "c", "d"]}], "distance": 2}));
    assert_eq!(last_error(&s), None);
    assert!((volumes(&s)[0] - 200.0).abs() < 1e-3, "{:?}", volumes(&s));
}

/// Both halves of a circle cut by a line are bounded by the same two curves: an error, not one
/// of them. A list no profile matches is an error too.
#[test]
fn ambiguous_and_missing_curve_picks_are_errors() {
    let mut s = crate::session();
    run(&mut s, "sketch.create", json!({"plane": "XY", "name": "S"}));
    run(&mut s, "sketch.circle.center", json!({"center": [0, 0], "radius": 10, "id": "ring"}));
    run(&mut s, "sketch.line", json!({"points": [[-20, 0], [20, 0]], "ids": ["cut"]}));
    run(&mut s, "sketch.circle.center", json!({"center": [40, 0], "radius": 3, "id": "dot"}));
    run(&mut s, "sketch.finish", json!({}));
    let e = s.execute("solid.extrude", &json!({"sketch": "S", "profiles": [{"curves": ["ring", "cut"]}], "distance": 2})).unwrap_err().to_string();
    assert!(e.contains("2 profiles"), "{e}");
    assert!(s.model.state().bodies.is_empty());
    let e = s.execute("solid.extrude", &json!({"sketch": "S", "profiles": [{"curves": ["ring"]}], "distance": 2})).unwrap_err().to_string();
    assert!(e.contains("no profile"), "{e}");
    let e = s.execute("solid.extrude", &json!({"sketch": "S", "profiles": [{"curves": ["dot", "cut"]}], "distance": 2})).unwrap_err().to_string();
    assert!(e.contains("no profile"), "{e}");
    // A closed curve alone.
    run(&mut s, "solid.extrude", json!({"sketch": "S", "profiles": [{"curves": ["dot"]}], "distance": 2}));
    assert!((volumes(&s)[0] - std::f64::consts::PI * 9.0 * 2.0).abs() < 0.5, "{:?}", volumes(&s));
}

/// An island inside the picked outline is its hole, as with a pick by point; the island is a
/// profile of its own, picked by its curve.
#[test]
fn a_curve_pick_keeps_islands_as_holes() {
    let mut s = crate::session();
    run(&mut s, "sketch.create", json!({"plane": "XY", "name": "S"}));
    run(&mut s, "sketch.line", json!({"points": [[0, 0], [20, 0], [20, 20], [0, 20]], "closed": true, "ids": ["a", "b", "c", "d"]}));
    run(&mut s, "sketch.circle.center", json!({"center": [10, 10], "radius": 5, "id": "hole"}));
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "solid.extrude", json!({"sketch": "S", "profiles": [{"curves": ["a", "b", "c", "d"]}], "distance": 1}));
    let disc = std::f64::consts::PI * 25.0;
    assert!((volumes(&s)[0] - (400.0 - disc)).abs() < 0.5, "{:?}", volumes(&s));
    run(&mut s, "solid.extrude", json!({"sketch": "S", "profiles": [{"curves": ["hole"]}], "distance": 1, "operation": "new"}));
    assert!((volumes(&s)[1] - disc).abs() < 0.5, "{:?}", volumes(&s));
}

/// Curve picks are saved in the design file and read back; timeline.edit takes the command's
/// `profiles` form.
#[test]
fn curve_picks_save_load_and_edit() {
    let mut s = tray();
    run(
        &mut s,
        "solid.extrude",
        json!({"sketch": "Tray", "profiles": [{"curves": ["left", "bottom", "div", "top"]}], "distance": 10, "name": "Bay"}),
    );
    let text = serde_json::to_string(&*s.doc).unwrap();
    let doc = solidcraft_doc::format::read(&text).unwrap();
    let mut t = crate::session_new(doc);
    assert_eq!(extrude_kind(&t), extrude_kind(&s));
    run(&mut t, "parameters.change", json!({"name": "split", "expression": "20 mm"}));
    assert!((volumes(&t)[0] - 4000.0).abs() < 1.0, "{:?}", volumes(&t));
    // Switch to the right bay through timeline.edit.
    run(&mut t, "timeline.edit", json!({"feature": "Bay", "set": {"profiles": [{"curves": ["div", "bottom", "right", "top"]}]}}));
    assert!((volumes(&t)[0] - 8000.0).abs() < 1.0, "{:?}", volumes(&t));
    run(&mut t, "timeline.edit", json!({"feature": "Bay", "set": {"profiles": [{"point": [5, 5]}]}}));
    assert!(matches!(extrude_kind(&t), ProfileSel::Curves { .. }), "{:?}", extrude_kind(&t));
    assert!((volumes(&t)[0] - 4000.0).abs() < 1.0, "{:?}", volumes(&t));
    // An old design's point pick still loads and evaluates.
    let saved = serde_json::to_string(&extrude_kind(&s)).unwrap();
    let old = text.replace(&saved, r#"{"type":"points","points":[[25.0,10.0]]}"#);
    assert_ne!(old, text);
    let t = crate::session_new(solidcraft_doc::format::read(&old).unwrap());
    assert!((volumes(&t)[0] - 6000.0).abs() < 1.0, "{:?}", volumes(&t));
}

/// Two separate 10 x 10 squares, the first at x 0..10 and the second at x 20..30, each named by
/// its four lines.
fn two_squares() -> Session {
    let mut s = Session::default();
    run(&mut s, "sketch.create", json!({"plane": "XY", "name": "Pair"}));
    run(&mut s, "sketch.line", json!({"points": [[0, 0], [10, 0], [10, 10], [0, 10]], "closed": true, "ids": ["a1", "a2", "a3", "a4"]}));
    run(&mut s, "sketch.line", json!({"points": [[20, 0], [30, 0], [30, 10], [20, 10]], "closed": true, "ids": ["b1", "b2", "b3", "b4"]}));
    run(&mut s, "sketch.finish", json!({}));
    s
}

/// A `profiles` list that mixes `{curves}` and `{point}` picks is one extrude of every region
/// picked, the same as the all-curves list.
#[test]
fn a_profiles_list_can_mix_curve_and_point_picks() {
    let mut s = two_squares();
    run(&mut s, "solid.extrude", json!({"sketch": "Pair", "profiles": [{"curves": ["a1", "a2", "a3", "a4"]}, {"point": [25, 5]}], "distance": 5}));
    assert_eq!(last_error(&s), None);
    let mixed = volumes(&s);
    // The squares do not touch, so each is a body of its own: 2 x 10 x 10 x 5 mm^3 in all.
    assert_eq!(mixed.len(), 2, "{mixed:?}");
    assert!((mixed.iter().sum::<f64>() - 1000.0).abs() < 1e-3, "{mixed:?}");
    // Each entry is saved as that entry is saved alone in a list.
    let ProfileSel::Mixed { picks } = extrude_kind(&s) else { panic!("{:?}", extrude_kind(&s)) };
    assert!(matches!(picks.as_slice(), [ProfileSel::Curves { loops: a, .. }, ProfileSel::Curves { loops: b, .. }] if a.len() == 1 && b.len() == 1));

    let mut t = two_squares();
    run(
        &mut t,
        "solid.extrude",
        json!({"sketch": "Pair", "profiles": [{"curves": ["a1", "a2", "a3", "a4"]}, {"curves": ["b1", "b2", "b3", "b4"]}], "distance": 5}),
    );
    assert_eq!(volumes(&t).len(), mixed.len());
    assert!((volumes(&t).iter().sum::<f64>() - 1000.0).abs() < 1e-3, "{:?}", volumes(&t));
}

/// `profiles` as timeline.inspect shows it, copied without its `type` (`{"loops": [...], "sides":
/// [...]}`), goes back through timeline.edit as the stored form does; so do new loops of curve
/// ids, or of curves with their sides, in that form. Anything else is still refused, naming the
/// stored form.
#[test]
fn timeline_edit_takes_the_stored_curve_pick_without_its_type() {
    let total = |s: &Session| volumes(s).iter().sum::<f64>();
    let mut s = two_squares();
    run(&mut s, "solid.extrude", json!({"sketch": "Pair", "profiles": [{"curves": ["a1", "a2", "a3", "a4"]}], "distance": 5, "name": "Pad"}));
    let picked = extrude_kind(&s);
    assert!((total(&s) - 500.0).abs() < 1e-3, "{:?}", volumes(&s));
    let stored = run(&mut s, "timeline.inspect", json!({"feature": "Pad"}))["definition"]["profiles"].clone();
    assert_eq!(stored["type"], "curves", "{stored}");
    let mut copied = stored.clone();
    copied.as_object_mut().unwrap().remove("type");

    // The value read, sent back as it is: the same pick and the same body.
    run(&mut s, "timeline.edit", json!({"feature": "Pad", "set": {"profiles": copied}}));
    assert_eq!(extrude_kind(&s), picked);
    assert_eq!(last_error(&s), None);
    assert!((total(&s) - 500.0).abs() < 1e-3, "{:?}", volumes(&s));

    // New loops in that form: both squares.
    run(&mut s, "timeline.edit", json!({"feature": "Pad", "set": {"profiles": {"loops": [["a1", "a2", "a3", "a4"], ["b1", "b2", "b3", "b4"]]}}}));
    assert!(matches!(extrude_kind(&s), ProfileSel::Curves { loops, .. } if loops.len() == 2), "{:?}", extrude_kind(&s));
    assert!((total(&s) - 1000.0).abs() < 1e-3, "{:?}", volumes(&s));

    // Loops of curves with their sides: the second square alone (drawn anticlockwise, so it lies
    // left of each of its lines).
    let sided: Vec<Value> = ["b1", "b2", "b3", "b4"].iter().map(|c| json!({"curve": c, "side": "left"})).collect();
    run(&mut s, "timeline.edit", json!({"feature": "Pad", "set": {"profiles": {"loops": [sided]}}}));
    assert!(matches!(extrude_kind(&s), ProfileSel::SidedCurves { .. }), "{:?}", extrude_kind(&s));
    assert_eq!(last_error(&s), None);
    assert!((total(&s) - 500.0).abs() < 1e-3, "{:?}", volumes(&s));

    // The stored form with its `type` still passes.
    run(&mut s, "timeline.edit", json!({"feature": "Pad", "set": {"profiles": stored}}));
    assert_eq!(extrude_kind(&s), picked);
    assert!((total(&s) - 500.0).abs() < 1e-3, "{:?}", volumes(&s));

    // An object of another shape is refused as before, and the message gives the stored form.
    for profiles in [
        json!({"loops": [["a1", "a2", "a3", "a4"]], "curves": ["a1"]}),
        json!({"loops": ["a1", "a2"]}),
        json!({}),
        json!({"loops": [[{}]]}),
        json!({"loops": [[{"curve": "a1"}]]}),
        json!({"loops": [["a1", "a2", "a3", "a4"]], "sides": 5}),
    ] {
        let e = s.execute("timeline.edit", &json!({"feature": "Pad", "set": {"profiles": profiles}})).unwrap_err().to_string();
        assert!(e.contains(r#"curve-id picks such as `[{"curves": ["c1"]}]`"#), "{profiles}: {e}");
        assert!(e.contains(r#"`{"type": "curves", "loops": [["c1"]]}`"#), "{profiles}: {e}");
    }
    assert_eq!(extrude_kind(&s), picked);
}

/// An index may sit beside a point pick too; the points of the list can come first.
#[test]
fn a_profiles_list_can_mix_an_index_with_curves_and_points() {
    let mut s = two_squares();
    run(&mut s, "solid.extrude", json!({"sketch": "Pair", "profiles": [{"point": [5, 5]}, ["b1", "b2", "b3", "b4"]], "distance": 5}));
    assert!((volumes(&s).iter().sum::<f64>() - 1000.0).abs() < 1e-3, "{:?}", volumes(&s));
    let mut s = two_squares();
    let first = solidcraft_doc::profile_selection_indices(
        s.model.state().sketch(s.doc.features.last().map(|f| f.id).unwrap_or(0)).unwrap(),
        &ProfileSel::Curves { loops: vec![vec!["a1".into(), "a2".into(), "a3".into(), "a4".into()]], sides: Vec::new(), holes: Vec::new() },
    )
    .unwrap()[0];
    run(&mut s, "solid.extrude", json!({"sketch": "Pair", "profiles": [first, {"point": [25, 5]}], "distance": 5}));
    assert!((volumes(&s).iter().sum::<f64>() - 1000.0).abs() < 1e-3, "{:?}", volumes(&s));
}

/// A point in no region is refused with an error, also beside curve picks.
#[test]
fn a_mixed_profiles_list_with_a_point_outside_every_region_is_refused() {
    let mut s = two_squares();
    let err = s
        .execute("solid.extrude", &json!({"sketch": "Pair", "profiles": [{"curves": ["a1", "a2", "a3", "a4"]}, {"point": [15, 5]}], "distance": 5}))
        .unwrap_err();
    assert!(err.to_string().contains("contains the point"), "{err}");
    assert!(volumes(&s).is_empty());
}

/// A mixed list builds what the list of the same regions in one form builds, and each of its
/// entries is saved as that entry is saved alone in a list of its form.
#[test]
fn a_mixed_profiles_list_is_saved_as_the_list_of_one_form() {
    let alone = |profiles: Value| {
        let mut s = two_squares();
        run(&mut s, "solid.extrude", json!({"sketch": "Pair", "profiles": profiles, "distance": 5}));
        extrude_kind(&s)
    };
    let mut t = two_squares();
    run(&mut t, "solid.extrude", json!({"sketch": "Pair", "profiles": [["b4", "b1", "b2", "b3"], {"point": [5, 5]}], "distance": 5}));
    let expected = ProfileSel::Mixed { picks: vec![alone(json!([["b4", "b1", "b2", "b3"]])), alone(json!([{"point": [5, 5]}]))] };
    assert_eq!(extrude_kind(&t), expected);
    let mut s = two_squares();
    run(&mut s, "solid.extrude", json!({"sketch": "Pair", "profiles": [{"point": [25, 5]}, {"point": [5, 5]}], "distance": 5}));
    assert!((volumes(&s).iter().sum::<f64>() - volumes(&t).iter().sum::<f64>()).abs() < 1e-3);
}

/// One region picked twice, once by its curves and once by a point, is refused, as a list of
/// indices or of points refuses a repeat; so is a curve pick that bounds no profile.
#[test]
fn a_mixed_profiles_list_that_names_a_region_twice_is_refused() {
    let mut s = two_squares();
    let err = s
        .execute("solid.extrude", &json!({"sketch": "Pair", "profiles": [{"curves": ["a1", "a2", "a3", "a4"]}, {"point": [5, 5]}], "distance": 5}))
        .unwrap_err();
    assert!(err.to_string().contains("same profile"), "{err}");
    let err =
        s.execute("solid.extrude", &json!({"sketch": "Pair", "profiles": [{"curves": ["a1", "b2"]}, {"point": [5, 5]}], "distance": 5})).unwrap_err();
    assert!(err.to_string().contains("no profile of Pair is bounded by exactly the curves"), "{err}");
    let err =
        s.execute("solid.extrude", &json!({"sketch": "Pair", "profiles": [{"curves": ["a1", "a2", "a3", "a4"]}, 99], "distance": 5})).unwrap_err();
    assert!(err.to_string().contains("no profile 99"), "{err}");
    assert!(volumes(&s).is_empty());
}

/// The other commands that take `profiles` with a sketch read a mixed list too (a surface
/// extrude here), and so does a redefine of the feature.
#[test]
fn a_mixed_profiles_list_works_for_surfaces_and_in_a_redefine() {
    let mut s = two_squares();
    run(&mut s, "surface.extrude", json!({"sketch": "Pair", "profiles": [{"curves": ["a1", "a2", "a3", "a4"]}, {"point": [25, 5]}], "distance": 5}));
    assert!(s.doc.features.last().is_some_and(|f| s.model.result(f.id).is_some_and(|r| r.error.is_none())));

    let mut t = two_squares();
    run(&mut t, "solid.extrude", json!({"sketch": "Pair", "profiles": [{"point": [5, 5]}], "distance": 5, "name": "Bay"}));
    assert!((volumes(&t).iter().sum::<f64>() - 500.0).abs() < 1e-3, "{:?}", volumes(&t));
    run(&mut t, "timeline.edit", json!({"feature": "Bay", "set": {"profiles": [{"curves": ["a1", "a2", "a3", "a4"]}, {"point": [25, 5]}]}}));
    assert_eq!(last_error(&t), None);
    assert!((volumes(&t).iter().sum::<f64>() - 1000.0).abs() < 1e-3, "{:?}", volumes(&t));
}

/// A malformed point inside a mixed list gets the error a list of points gives.
#[test]
fn a_mixed_profiles_list_with_a_malformed_point_says_so() {
    let mut s = two_squares();
    for profiles in [json!([0, {"point": "x"}]), json!([0, {"point": [1]}]), json!([{"curves": ["a1", "a2", "a3", "a4"]}, {"point": [1, "y"]}])] {
        let err = s.execute("solid.extrude", &json!({"sketch": "Pair", "profiles": profiles, "distance": 5})).unwrap_err();
        assert!(err.to_string().contains("profile point must be [x, y]"), "{profiles}: {err}");
    }
    let err = s.execute("solid.extrude", &json!({"sketch": "Pair", "profiles": [{"point": "x"}, {"point": [1, 2]}], "distance": 5})).unwrap_err();
    assert!(err.to_string().contains("profile point must be [x, y]"), "{err}");
    assert!(volumes(&s).is_empty());
}

/// Two circles of radius `r` 0.6 mm apart and a fixed line through both centres, drawn on from
/// below and ending just above the lower circle: on r = 3.04 mm the line cuts the lens and the
/// lower crescent into mirror twins, which the curves around them can't tell apart.
fn twin_sketch(r: &str) -> Session {
    let mut s = Session::default();
    run(&mut s, "parameters.add", json!({"name": "r", "expression": r}));
    run(&mut s, "sketch.create", json!({"plane": "XY", "name": "s"}));
    run(&mut s, "sketch.circle.center", json!({"center": [0, 19.4], "radius": 3.04}));
    run(&mut s, "sketch.dimension", json!({"entities": ["c1"], "type": "diameter", "value": "2*r"}));
    run(&mut s, "sketch.circle.center", json!({"center": [0, 20], "radius": 3.04}));
    run(&mut s, "sketch.dimension", json!({"entities": ["c2"], "type": "diameter", "value": "2*r"}));
    run(&mut s, "sketch.constraint.fix", json!({"entity": "c1.center", "fixed": true}));
    run(&mut s, "sketch.constraint.fix", json!({"entity": "c2.center", "fixed": true}));
    run(&mut s, "sketch.line", json!({"points": [[0, 1.75], [0, 22.5]]}));
    run(&mut s, "sketch.constraint.fix", json!({"entity": "l1", "fixed": true}));
    // A region bounded by an ellipse, which no side of a curve can name: a pick list with it is
    // not saved by sides.
    run(&mut s, "sketch.ellipse", json!({"center": [30, 10], "major": [34, 10], "minor_radius": 3}));
    run(&mut s, "sketch.finish", json!({}));
    s
}

/// The region inside the ellipse of [`twin_sketch`].
const ELLIPSE_PICK: [f64; 2] = [30.0, 10.0];

/// Halves of the lens (the first two) and of the lower crescent (the last two) of [`twin_sketch`].
const TWIN_PICKS: [[f64; 2]; 4] = [[-1.26, 19.7], [1.26, 19.7], [-0.5, 16.5], [0.5, 16.5]];

/// Mirror twins picked by a mixed list (an index beside points) are still the regions under
/// those picks after a parameter change renumbers the regions: the points are kept as a list of
/// points keeps them (#22390, by the sides of their curves since #35324), not turned into region
/// numbers that name other regions.
#[test]
fn twin_regions_picked_by_a_mixed_list_follow_a_change_of_the_regions() {
    let mixed = |r: &str| {
        let mut s = twin_sketch(r);
        let id = s.doc.find_feature("s").unwrap().id;
        let first = {
            let st = s.model.state();
            let profiles = &st.sketch(id).unwrap().profiles;
            solidcraft_sketch::profile_at_point(profiles, solidcraft_kernel::api::record::Vec2::new(TWIN_PICKS[0][0], TWIN_PICKS[0][1])).unwrap()
        };
        let profiles = json!([first, {"point": TWIN_PICKS[1]}, {"point": TWIN_PICKS[2]}, {"point": TWIN_PICKS[3]}, {"point": ELLIPSE_PICK}]);
        run(&mut s, "solid.extrude", json!({"sketch": "s", "profiles": profiles, "distance": 2, "name": "E"}));
        s
    };
    let by_points = |r: &str, picks: &[[f64; 2]]| {
        let mut s = twin_sketch(r);
        let mut profiles: Vec<Value> = picks.iter().map(|p| json!({"point": p})).collect();
        profiles.push(json!({"point": ELLIPSE_PICK}));
        run(&mut s, "solid.extrude", json!({"sketch": "s", "profiles": profiles, "distance": 2, "name": "E"}));
        s
    };
    let total = |s: &Session| volumes(s).iter().sum::<f64>();
    let mut s = mixed("3.04 mm");
    assert_eq!(last_error(&s), None);
    let ProfileSel::Mixed { picks } = extrude_kind(&s) else { panic!("{:?}", extrude_kind(&s)) };
    assert_eq!(picks.len(), 5);
    // Each point is kept as it is alone in a list, by the sides of the curves its twin region lies
    // on (#35324); the ellipse's region is saved by its boundary.
    assert!(matches!(&picks[1..4], [ProfileSel::SidedCurves { .. }, ProfileSel::SidedCurves { .. }, ProfileSel::SidedCurves { .. }]), "{picks:?}");
    assert!(matches!(&picks[4], ProfileSel::WholeBoundaries { .. }), "{picks:?}");
    assert_eq!(solidcraft_doc::Document::from_json(&s.doc.to_json()).unwrap(), *s.doc, "the saved picks reopen");
    assert!((total(&s) - total(&by_points("3.04 mm", &TWIN_PICKS))).abs() < 1e-3);
    // The radius grows until the line no longer cuts the lens: the regions are renumbered.
    run(&mut s, "parameters.change", json!({"name": "r", "expression": "3.45 mm"}));
    assert_eq!(last_error(&s), None);
    let built = total(&by_points("3.45 mm", &TWIN_PICKS[1..]));
    assert!((total(&s) - built).abs() < 1e-3, "{} after the change, {built} built so", total(&s));
}

/// A drawn rectangle `r1`..`r4` that crosses the outline of the box it is drawn on is cut in two
/// by that outline (projected reference geometry), and a square `q1`..`q4` stands apart.
fn cut_outline() -> Session {
    let mut s = Session::default();
    run(&mut s, "sketch.create", json!({"plane": "XY", "name": "S1"}));
    run(&mut s, "sketch.rectangle.two_point", json!({"p0": [0, 0], "p1": [40, 20]}));
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "solid.extrude", json!({"distance": "10 mm", "name": "E1"}));
    run(&mut s, "sketch.create", json!({"plane": {"face": [10, 10, 10]}, "name": "S2"}));
    run(&mut s, "sketch.line", json!({"points": [[30, 5], [50, 5], [50, 15], [30, 15]], "closed": true, "ids": ["r1", "r2", "r3", "r4"]}));
    run(&mut s, "sketch.line", json!({"points": [[60, 0], [70, 0], [70, 10], [60, 10]], "closed": true, "ids": ["q1", "q2", "q3", "q4"]}));
    run(&mut s, "sketch.finish", json!({}));
    s
}

/// A curve entry of a mixed list names the one region its curves bound, as a curve-only list does:
/// it is not grown to the whole drawn rectangle that the outline of the box cuts in two.
#[test]
fn a_curve_pick_in_a_mixed_list_is_not_grown_to_the_drawn_profile() {
    let piece = ["l4", "r3", "r4", "r1"];
    let volume_of = |profiles: Value| {
        let mut s = cut_outline();
        run(&mut s, "solid.extrude", json!({"sketch": "S2", "profiles": profiles, "distance": 5, "operation": "new"}));
        volumes(&s).iter().sum::<f64>() - 40.0 * 20.0 * 10.0
    };
    // The piece inside the box is 10 x 10 mm; the other piece (outside the box) is another 100 mm².
    assert!((volume_of(json!([{"curves": piece}])) - 100.0 * 5.0).abs() < 1e-3);
    let mixed = volume_of(json!([{"curves": piece}, {"point": [65, 5]}]));
    assert!((mixed - 200.0 * 5.0).abs() < 1e-3, "{mixed}");
}

/// A 40 × 30 block with a 20 × 20 notch, its six lines dimensioned to dof 0, the notch wall `l4`
/// driven by the parameter `D` (20 mm), extruded 10 mm with every profile.
fn notched_block() -> Session {
    let mut s = crate::session();
    run(&mut s, "parameters.add", json!({"name": "D", "expression": "20 mm"}));
    run(&mut s, "sketch.create", json!({"plane": "XY", "name": "Profile"}));
    run(&mut s, "sketch.line", json!({"points": [[0, 0], [40, 0], [40, 30], [20, 30], [20, 10], [0, 10]], "closed": true, "infer": true}));
    run(&mut s, "sketch.dimension", json!({"entities": ["l1"], "value": "40 mm"}));
    run(&mut s, "sketch.dimension", json!({"entities": ["l2"], "value": "30 mm"}));
    run(&mut s, "sketch.dimension", json!({"entities": ["l3"], "value": "20 mm"}));
    run(&mut s, "sketch.dimension", json!({"entities": ["l4"], "value": "D"}));
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "solid.extrude", json!({"distance": 10, "name": "Block"}));
    s
}

/// A parameter that runs the notch wall past the bottom line makes the one loop cross itself, so
/// it bounds two regions and the extrude of every profile makes two bodies. That stays as it was;
/// the extrude now says why (#29849), and says nothing again once the loop is simple.
#[test]
fn an_extrude_of_every_profile_says_when_its_loop_comes_to_cross_itself() {
    let mut s = notched_block();
    let block = s.doc.features.last().map(|f| f.id).unwrap_or_default();
    let warning = |s: &Session| s.model.result(block).and_then(|r| r.warning.clone());
    assert_eq!(volumes(&s).len(), 1);
    assert_eq!(warning(&s), None);
    let reply = run(&mut s, "parameters.change", json!({"name": "D", "expression": "35 mm"}));
    assert_eq!(reply["errors"], json!([]), "{reply}");
    assert_eq!(volumes(&s).len(), 2, "every profile is still taken");
    assert_eq!(
        warning(&s).as_deref(),
        Some("the outline of `Profile` crosses itself (`l1` and `l4` cross), so it bounds 2 regions and `Block` extrudes each of them")
    );
    run(&mut s, "parameters.change", json!({"name": "D", "expression": "20 mm"}));
    assert_eq!(volumes(&s).len(), 1);
    assert_eq!(warning(&s), None);
}

/// The note of `notched_block`'s extrude while `D` runs the notch wall `l4` past the bottom line.
const BLOCK_CROSSES: &str = "the outline of `Profile` crosses itself (`l1` and `l4` cross), so it bounds 2 regions and `Block` extrudes each of them";

/// `parameters.change` setting one parameter: by `name`, or (`many`) in `changes`.
fn change(s: &mut Session, many: bool, name: &str, expression: &str) -> Value {
    let p = if many { json!({"changes": {name: expression}}) } else { json!({"name": name, "expression": expression}) };
    run(s, "parameters.change", p)
}

/// The warning of the design's last feature (the extrude) on the timeline.
fn block_warning(s: &Session) -> Option<String> {
    let block = s.doc.features.last().map(|f| f.id).unwrap_or_default();
    s.model.result(block).and_then(|r| r.warning.clone())
}

/// `notched_block`'s outline and a second one like it beside it, whose notch wall `l10` is driven
/// by `E` (20 mm), in one sketch, extruded 10 mm with every profile.
fn two_notched_blocks() -> Session {
    let mut s = crate::session();
    run(&mut s, "parameters.add", json!({"name": "D", "expression": "20 mm"}));
    run(&mut s, "parameters.add", json!({"name": "E", "expression": "20 mm"}));
    run(&mut s, "sketch.create", json!({"plane": "XY", "name": "Profile"}));
    run(&mut s, "sketch.line", json!({"points": [[0, 0], [40, 0], [40, 30], [20, 30], [20, 10], [0, 10]], "closed": true, "infer": true}));
    run(&mut s, "sketch.line", json!({"points": [[100, 50], [140, 50], [140, 80], [120, 80], [120, 60], [100, 60]], "closed": true, "infer": true}));
    for (line, value) in
        [("l1", "40 mm"), ("l2", "30 mm"), ("l3", "20 mm"), ("l4", "D"), ("l7", "40 mm"), ("l8", "30 mm"), ("l9", "20 mm"), ("l10", "E")]
    {
        run(&mut s, "sketch.dimension", json!({"entities": [line], "value": value}));
    }
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "solid.extrude", json!({"distance": 10, "name": "Block"}));
    s
}

/// The `parameters.change` reply says when the change gives a feature a warning (#29849): a
/// parameter that makes the loop cross itself lists the extrude and its note in `warnings`, by
/// name and in `changes`.
#[test]
fn a_parameter_change_that_makes_a_loop_cross_itself_says_so_in_its_reply() {
    for many in [false, true] {
        let mut s = notched_block();
        let reply = change(&mut s, many, "D", "35 mm");
        assert_eq!(block_warning(&s).as_deref(), Some(BLOCK_CROSSES), "many: {many}");
        assert_eq!(reply["errors"], json!([]), "{reply}");
        assert_eq!(reply["warnings"], json!([{"feature": "Block", "warning": BLOCK_CROSSES}]), "{reply}");
    }
}

/// A change that keeps the crossing but changes the note (a second outline comes to cross as well)
/// lists the feature with its warning as it is now.
#[test]
fn a_parameter_change_that_changes_a_warning_gives_the_new_one_in_its_reply() {
    let second = "the outline of `Profile` crosses itself (`l7` and `l10` cross), so it bounds 2 regions and `Block` extrudes each of them";
    let both = format!("{BLOCK_CROSSES}; {second}");
    for many in [false, true] {
        let mut s = two_notched_blocks();
        assert_eq!((volumes(&s).len(), block_warning(&s)), (2, None), "many: {many}");
        change(&mut s, many, "D", "35 mm");
        assert_eq!(block_warning(&s).as_deref(), Some(BLOCK_CROSSES), "many: {many}");
        let reply = change(&mut s, many, "E", "35 mm");
        assert_eq!(volumes(&s).len(), 4, "every profile is still taken: {reply}");
        assert_eq!(block_warning(&s).as_deref(), Some(both.as_str()), "many: {many}");
        assert_eq!(reply["warnings"], json!([{"feature": "Block", "warning": both}]), "{reply}");
    }
}

/// A change that leaves every warning as it was lists none: no warning before or after, or the
/// same note before and after (the wall runs further past the bottom line).
#[test]
fn a_parameter_change_that_leaves_the_warnings_as_they_were_lists_none() {
    for many in [false, true] {
        let mut s = notched_block();
        let reply = change(&mut s, many, "D", "25 mm");
        assert_eq!(block_warning(&s), None, "many: {many}");
        assert!(reply.get("warnings").is_none(), "{reply}");
        change(&mut s, many, "D", "35 mm");
        let reply = change(&mut s, many, "D", "40 mm");
        assert_eq!(block_warning(&s).as_deref(), Some(BLOCK_CROSSES), "many: {many}");
        assert!(reply.get("warnings").is_none(), "{reply}");
    }
}

/// A change that ends a warning lists the feature with `warning: null`, so a caller that read the
/// note in an earlier reply learns that it no longer holds.
#[test]
fn a_parameter_change_that_ends_a_warning_lists_it_as_null() {
    for many in [false, true] {
        let mut s = notched_block();
        change(&mut s, many, "D", "35 mm");
        let reply = change(&mut s, many, "D", "20 mm");
        assert_eq!((volumes(&s).len(), block_warning(&s)), (1, None), "many: {many}");
        assert_eq!(reply["warnings"], json!([{"feature": "Block", "warning": null}]), "{reply}");
    }
}

/// A loop that only touches itself says nothing: one whose corner lies on another of its sides,
/// and a bow tie whose two middle corners are at one point. Each bounds two regions where they
/// touch, but no two of its curves cross.
#[test]
fn an_extrude_of_every_profile_is_quiet_about_a_loop_that_only_touches_itself() {
    let corner_on_a_side = json!([[0, 0], [40, 0], [40, 20], [20, 0], [0, 20]]);
    let bow_tie = json!([[0, 0], [20, 10], [40, 0], [40, 20], [20, 10], [0, 20]]);
    for points in [corner_on_a_side, bow_tie] {
        let mut s = crate::session();
        run(&mut s, "sketch.create", json!({"plane": "XY", "name": "Touching"}));
        run(&mut s, "sketch.line", json!({"points": points, "closed": true, "infer": false}));
        run(&mut s, "sketch.finish", json!({}));
        run(&mut s, "solid.extrude", json!({"distance": 5, "name": "Pieces"}));
        let id = s.doc.features.last().map(|f| f.id).unwrap_or_default();
        assert_eq!(last_error(&s), None, "{points}");
        assert!(!volumes(&s).is_empty(), "{points}");
        assert_eq!(s.model.result(id).and_then(|r| r.warning.clone()), None, "{points}");
    }
}

/// Refs #12767: the corner region of a rectangle bounded by a conic must extrude.
/// At rho=1/2 the conic is the quadratic Bezier (10,0), (20,0), (20,10).
/// Its area against the two rectangle sides is 10*10/6 mm²; height 10 gives 500/3 mm³.
#[test]
fn a_rectangle_corner_bounded_by_a_parabolic_conic_extrudes() {
    let mut s = crate::session();
    run(&mut s, "sketch.create", json!({"plane": "XY"}));
    run(&mut s, "sketch.line", json!({"points": [[0, 0], [20, 0], [20, 20], [0, 20]], "closed": true}));
    run(&mut s, "sketch.conic", json!({"start": [10, 0], "end": [20, 10], "apex": [20, 0], "rho": 0.5}));
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "solid.extrude", json!({"sketch": 1, "profiles": [1], "exact_regions": true, "distance": "10 mm", "operation": "new"}));
    assert_eq!(last_error(&s), None);
    let bodies = &s.model.state().bodies;
    assert_eq!(bodies.len(), 1);
    assert!(bodies[0].body.validity().is_empty(), "{:?}", bodies[0].body.validity());
    let measured = solidcraft_kernel::measure(&bodies[0].body).unwrap();
    assert!((measured.volume - 500.0 / 3.0).abs() < 1e-6, "{}", measured.volume);
}

/// A simple closed outline of 1000 lines, extruded with every profile, gives one body and no note
/// about a crossing, within a loose time bound: in the `ci` profile the extrude takes about 1 s
/// (1.7 s when every pair of its lines was searched for a crossing), and the bound is ten times
/// that, so a slower machine passes it.
#[test]
fn an_extrude_of_every_profile_of_a_large_simple_outline_is_quiet() {
    let n = 1000;
    let points: Vec<Value> = (0..n)
        .map(|i| {
            let t = std::f64::consts::TAU * f64::from(i) / f64::from(n);
            json!([100.0 * t.det_cos(), 100.0 * t.det_sin()])
        })
        .collect();
    let mut s = crate::session();
    run(&mut s, "sketch.create", json!({"plane": "XY", "name": "Outline"}));
    run(&mut s, "sketch.line", json!({"points": points, "closed": true, "infer": false}));
    run(&mut s, "sketch.finish", json!({}));
    let started = std::time::Instant::now();
    run(&mut s, "solid.extrude", json!({"distance": 5, "name": "Plate"}));
    let elapsed = started.elapsed();
    let id = s.doc.features.last().map(|f| f.id).unwrap_or_default();
    assert_eq!(last_error(&s), None);
    assert_eq!(volumes(&s).len(), 1);
    assert_eq!(s.model.result(id).and_then(|r| r.warning.clone()), None);
    assert!(elapsed < std::time::Duration::from_secs(10), "extrude of every profile of a {n}-line outline took {elapsed:?}");
}

/// The volume and face count of every body, smallest first.
fn measured(s: &mut Session) -> Vec<(f64, u64)> {
    let m = run(s, "inspect.measure", json!({}));
    let bodies = m["bodies"].as_array().expect("bodies");
    let mut all: Vec<(f64, u64)> = bodies.iter().map(|b| (b["volume_mm3"].as_f64().unwrap(), b["faces"].as_u64().unwrap())).collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all
}

fn same_bodies(what: &str, got: &[(f64, u64)], want: &[(f64, u64)]) {
    let same = got.len() == want.len() && got.iter().zip(want).all(|(g, w)| (g.0 - w.0).abs() < 1e-3 && g.1 == w.1);
    assert!(same, "{what}: {got:?}, wanted {want:?}");
}

/// The regions of the spline (0, 0), (80, 40), (-50, 40), (30, 0) and the line that closes it, 10 mm
/// thick: under the crossing (five faces) and the loop above it (three). From the curve's integral.
const UNDER_THE_CROSSING: (f64, u64) = (1222.089663, 5);
const LOOP_ABOVE_IT: (f64, u64) = (3622.089663, 3);

/// #41751: extruding a sketch whose spline crosses itself makes both of its regions, and each is
/// picked by a point in it, by its curves or by its place in the list, the larger first. The one
/// under the crossing was not there, and the loop had 341 faces.
#[test]
fn a_sketch_whose_spline_crosses_itself_extrudes_both_regions() {
    let (both, low, high) = ([UNDER_THE_CROSSING, LOOP_ABOVE_IT], [UNDER_THE_CROSSING], [LOOP_ABOVE_IT]);
    let picks: [(Value, &[(f64, u64)]); 7] = [
        (json!(null), &both),
        (json!([{"point": [15, 3]}]), &low),
        (json!([{"point": [15, 20]}]), &high),
        (json!([{"curves": ["s1", "base"]}]), &low),
        (json!([{"curves": ["s1"]}]), &high),
        (json!([0]), &high),
        (json!([1]), &low),
    ];
    for (profiles, want) in picks {
        let mut s = crate::session();
        run(&mut s, "sketch.create", json!({"plane": "XY", "name": "S"}));
        run(&mut s, "sketch.spline.control_point", json!({"points": [[0, 0], [80, 40], [-50, 40], [30, 0]], "degree": 3}));
        run(&mut s, "sketch.line", json!({"points": [[30, 0], [0, 0]], "ids": ["base"]}));
        run(&mut s, "sketch.finish", json!({}));
        let mut extrude = json!({"sketch": "S", "distance": 10, "body_name": "B"});
        if !profiles.is_null() {
            extrude["profiles"] = profiles.clone();
        }
        run(&mut s, "solid.extrude", extrude);
        same_bodies(&profiles.to_string(), &measured(&mut s), want);
    }
}

/// Designs the SolidCraft 0.74.0 release CLI saved with the sketch of #41751, when it had only the
/// loop, as chords (3621.931912 mm³, 341 faces). They open as saved and say what came out
/// differently; Undo shows them rebuilt:
/// - `extrude-self-crossing-spline-0.74.0.sc`, the whole sketch extruded: both regions.
/// - `extrude-self-crossing-spline-picked-0.74.0.sc`, the loop picked by a point in it, which is
///   saved as its curve: still the loop.
/// - `loft-self-crossing-spline-0.74.0.sc`, a loft from the whole sketch to a circle: refused, as
///   from any sketch of two regions, so its body is kept as saved and the open says that the loft
///   can't be rebuilt. After Undo it builds again with the loop picked as its section.
#[test]
fn designs_0_74_0_saved_with_one_region_of_a_self_crossing_spline_open_as_saved() {
    const LOFT_REFUSED: &str = "Loft1 can't be rebuilt in this version (each loft section must be one profile)";
    let saved = [(3621.931912280391, 341)];
    for (file, was, says, rebuilt) in [
        ("extrude-self-crossing-spline-0.74.0.sc", saved, "B came out differently", vec![UNDER_THE_CROSSING, LOOP_ABOVE_IT]),
        ("extrude-self-crossing-spline-picked-0.74.0.sc", saved, "B came out differently", vec![LOOP_ABOVE_IT]),
        ("loft-self-crossing-spline-0.74.0.sc", [(6767.729882527476, 341)], LOFT_REFUSED, vec![]),
    ] {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/tests/fixtures").join(file);
        let mut opened = crate::session();
        opened.open_stale = Some(Box::new(|_| panic!("nothing view-only is shown")));
        run(&mut opened, "doc.open", json!({"path": path}));
        same_bodies(&format!("{file} at once"), &measured(&mut opened), &was);
        let said = opened.settle_recheck(true).join(" ");
        assert!(said.contains(says), "{file}: {said}");
        let kept = measured(&mut opened);
        assert!(kept.iter().any(|b| (b.0 - was[0].0).abs() < 1e-3 && b.1 == was[0].1), "{file}: {kept:?} after {said}");
        run(&mut opened, "edit.undo", json!({}));
        same_bodies(&format!("{file} rebuilt"), &measured(&mut opened), &rebuilt);
        if says == LOFT_REFUSED {
            assert!(said.contains("The body as it was saved is kept"), "{said}");
            let sections = json!([{"sketch": "S", "profiles": [{"point": [15, 20]}]}, {"sketch": "T"}]);
            let params = json!({"sections": sections, "operation": "new"});
            run(&mut opened, "timeline.redefine", json!({"feature": "Loft1", "command": "solid.loft", "params": params}));
            // 30 mm from the loop to a circle of radius 6: between the prisms on the two.
            let made = measured(&mut opened);
            let (circle, whole) = (std::f64::consts::PI * 36.0 * 30.0, LOOP_ABOVE_IT.0 * 3.0);
            assert!(made.len() == 1 && made[0].0 > circle && made[0].0 < whole && made[0].1 < 10, "{made:?}");
        }
    }
    crate::wait_for_kept_designs();
}

/// A sketch `name` on the plane `offset` mm over XY of one cubic control spline, closed by a line.
fn closed_cubic(s: &mut Session, name: &str, offset: f64, points: [[f64; 2]; 4]) {
    let plane = if offset == 0.0 { json!({"plane": "XY", "name": name}) } else { json!({"plane": "XY", "offset": offset.to_string(), "name": name}) };
    run(s, "sketch.create", plane);
    run(s, "sketch.spline.control_point", json!({"points": points, "degree": 3}));
    run(s, "sketch.line", json!({"points": [points[3], points[0]], "infer": false}));
    run(s, "sketch.finish", json!({}));
}

/// A spline whose loop meets itself at 9.4° extrudes: over the loop as one closed wall, which turns
/// back there by more than 170°, SMLib's check refused the body ("Bad NonMonotonic CPts"). The
/// volumes are the curve's integrals between its passes of the crossing and of the line. The loop
/// (6.914) lies outside the region it touches (92.635). That one came out as 85.720 before #41751:
/// its two parts of the curve were joined through the loop, which was taken off it.
#[test]
fn a_spline_whose_loop_closes_narrowly_extrudes_every_region() {
    let mut s = crate::session();
    closed_cubic(&mut s, "S", 0.0, [[0.157, 19.669], [18.314, -3.433], [-29.985, -9.685], [1.686, -1.327]]);
    run(&mut s, "solid.extrude", json!({"sketch": "S", "distance": 10, "body_name": "B", "operation": "new"}));
    let got: Vec<f64> = measured(&mut s).iter().map(|b| b.0).collect();
    let want = [6.914172, 92.634569, 415.323017];
    assert!(got.len() == 3 && got.iter().zip(want).all(|(g, w)| (g - w).abs() < 1e-3), "{got:?}, wanted {want:?}");
}

/// The same for other features from such a loop alone. It is x = 20 + 2 (t^3 - t),
/// y = k (1/4 - t^2) for t from -1 to 1, which closes at 9.4° and has an area of 16/15 k:
/// extruded, lofted straight up to the same loop, and revolved about Y, 20 mm from its middle.
#[test]
fn a_loop_that_closes_narrowly_extrudes_lofts_and_revolves() {
    let points = [[19.538, -23.353412], [23.395333, 15.893295], [16.604667, 15.893295], [20.462, -23.353412]];
    let area = 25.948236;
    let at = json!([{"point": [20, 0]}]);
    for (feature, params, want) in [
        ("solid.extrude", json!({"sketch": "S", "profiles": at, "distance": 10}), 10.0 * area),
        ("solid.loft", json!({"sections": [{"sketch": "S", "profiles": at}, {"sketch": "T", "profiles": at}], "operation": "new"}), 10.0 * area),
        ("solid.revolve", json!({"sketch": "S", "profiles": at, "axis": "Y"}), 40.0 * std::f64::consts::PI * area),
    ] {
        let mut s = crate::session();
        closed_cubic(&mut s, "S", 0.0, points);
        closed_cubic(&mut s, "T", 10.0, points);
        run(&mut s, feature, params);
        let got = measured(&mut s);
        assert!(got.len() == 1 && (got[0].0 - want).abs() < 1e-5 * want, "{feature}: {got:?}, wanted {want}");
    }
}

/// Probe, not to be merged: 100 random cubics that cross themselves, each closed by a line: the angle
/// its loop closes at, its points, the volumes its regions have by the curve's integrals, and the
/// bodies 0.74.0 makes. Prints a line each and the counts; asserts nothing.
#[test]
fn probe_random_self_crossing_cubics() {
    #[rustfmt::skip]
    let rows: &[(f64, [[f64; 2]; 4], &[f64], &[f64])] = &[
(109.79, [[-10.006, -9.228], [-26.82, -17.094], [26.512, -29.594], [-19.551, -6.932]], &[90.380014, 532.733485], &[]),
(41.57, [[4.484, -17.823], [-7.783, 21.283], [23.912, 2.335], [-11.812, -26.7]], &[447.377062, 524.178269], &[76.801, 447.3]),
(28.44, [[-27.563, 17.816], [29.209, -0.273], [11.567, -25.207], [-26.914, 21.762]], &[114.719856, 1816.108804], &[1815.918]),
(17.72, [[11.355, -2.268], [-5.202, 20.176], [12.781, -16.209], [26.354, 3.683]], &[17.764877, 38.502578, 277.495449], &[38.49, 277.495]),
(72.59, [[-16.257, -8.021], [0.206, 19.865], [-2.042, -15.485], [-18.748, 10.236]], &[100.307313, 599.223148], &[100.282, 498.916]),
(105.19, [[17.039, 14.865], [-8.456, -1.954], [8.456, 27.19], [6.68, 7.326]], &[81.735631, 165.496747], &[165.467]),
(150.78, [[-5.395, 1.386], [-25.347, 28.471], [-7.844, 9.865], [-13.893, 13.352]], &[0.930232, 5.541835, 34.26769], &[5.542, 34.261]),
(103.52, [[17.395, -1.007], [6.021, 5.379], [29.409, -2.027], [-9.088, 4.09]], &[0.976303, 172.685251], &[0.975, 171.709]),
(32.2, [[-12.819, 29.866], [13.355, 6.698], [-18.877, -11.818], [-1.212, 9.764]], &[11.883186, 124.017727, 303.994445], &[123.985, 303.994]),
(12.46, [[23.955, -5.551], [-9.193, 29.316], [-11.62, -29.69], [2.652, 24.893]], &[1.808814, 2132.393436], &[1.807, 2130.585]),
(26.22, [[-3.533, -11.801], [12.898, -0.573], [-10.495, -6.379], [17.937, -19.586]], &[0.610498, 489.827424], &[0.609, 489.217]),
(42.22, [[5.601, 8.77], [-0.344, 22.295], [20.349, 23.988], [-11.744, -13.494]], &[28.545909, 55.967128, 105.081663], &[]),
(27.06, [[-11.471, 18.507], [-9.215, -25.121], [-29.335, -18.795], [-8.571, 18.551]], &[72.474411, 855.660219], &[855.535]),
(55.77, [[-9.811, 4.487], [-28.636, -5.957], [-23.178, 29.419], [18.98, -24.397]], &[6.869744, 265.880709, 382.936403], &[265.84, 382.936]),
(46.68, [[-12.703, -5.208], [24.731, -14.128], [-0.098, -27.333], [9.45, -3.981]], &[33.509724, 841.932546], &[33.496, 808.423]),
(44.95, [[11.091, 21.062], [-18.423, -9.171], [-22.83, 21.551], [3.993, 4.125]], &[176.587047, 778.538012], &[176.545, 601.951]),
(141.42, [[13.368, -24.023], [28.275, -15.565], [0.169, -24.42], [22.627, -22.73]], &[34.3727, 64.223036], &[64.21]),
(9.31, [[22.872, -7.358], [-22.875, -20.359], [10.298, -22.545], [26.103, 15.59]], &[5.853762, 1439.056842], &[5.849, 1433.203]),
(34.7, [[7.754, 28.666], [-19.428, 12.66], [14.014, -19.075], [-4.155, 15.632]], &[24.393732, 124.304146, 292.020594], &[124.304, 291.975]),
(116.12, [[28.543, -5.054], [-26.194, 12.221], [19.896, -18.926], [-2.096, 7.222]], &[112.591746, 557.077233], &[112.574, 444.485]),
(68.68, [[26.414, 1.846], [-15.853, -27.797], [0.135, 28.925], [20.348, -25.878]], &[466.073826, 1747.223526], &[466.012, 1281.15]),
(19.4, [[-2.639, 18.854], [-8.347, -8.414], [-29.851, -0.336], [21.58, 20.411]], &[26.904063, 1322.638701], &[26.892, 1295.735]),
(8.89, [[-20.871, 6.375], [8.617, -29.116], [-21.174, -16.017], [2.765, 16.945]], &[0.383152, 2297.803508], &[]),
(30.91, [[9.293, -15.804], [-22.007, -1.476], [-13.083, -23.799], [7.047, -0.084]], &[39.72434, 982.359536], &[39.706, 942.635]),
(13.34, [[4.501, -0.953], [-24.524, -26.883], [-16.708, -0.311], [6.953, -25.021]], &[0.430731, 1817.438775], &[0.43, 1817.008]),
(14.24, [[8.032, -10.321], [26.765, -20.363], [25.759, 10.365], [20.639, -18.41]], &[3.425817, 405.081688], &[3.423, 401.656]),
(34.26, [[-26.594, 26.231], [18.611, 2.957], [-3.859, -11.165], [1.463, 12.095]], &[52.683297, 515.139555], &[52.664, 462.456]),
(11.45, [[24.685, 1.599], [-5.821, 14.036], [17.303, -1.443], [28.043, 10.51]], &[8.427595, 368.615332], &[8.423, 360.188]),
(56.6, [[-24.111, 0.33], [22.797, -8.226], [-6.261, 16.366], [-13.567, -7.631]], &[413.195977, 414.176533], &[0.981, 413.141]),
(122.12, [[26.844, 2.284], [-23.461, 9.564], [29.043, -16.193], [11.874, 6.745]], &[173.54439, 570.243177], &[570.194]),
(4.5, [[24.419, -18.509], [-4.311, 20.631], [-24.175, 26.803], [20.111, -4.645]], &[7.298107, 887.120767], &[7.294, 879.823]),
(40.83, [[12.509, -6.514], [18.95, 8.113], [21.534, -5.468], [7.579, -5.187]], &[50.833067, 66.35381], &[66.327]),
(12.38, [[19.59, 15.513], [-19.988, -11.234], [20.407, -26.702], [-19.26, 29.22]], &[0.464788, 4720.495722], &[]),
(9.8, [[10.558, 21.769], [-12.571, -3.21], [22.857, -20.117], [-18.368, 24.146]], &[0.631266, 2799.993663], &[2799.362]),
(12.0, [[-1.383, 16.008], [5.095, -24.022], [3.937, 15.748], [-8.671, 5.982]], &[11.412996, 395.230218], &[11.408, 383.817]),
(12.54, [[-20.264, -25.778], [13.514, -9.187], [19.503, 22.863], [5.573, -6.631]], &[15.909777, 73.338501, 258.575622], &[73.317, 258.576]),
(2.54, [[-0.223, 10.888], [-24.015, 4.392], [-2.581, 11.16], [7.402, 11.633]], &[0.906888, 5.261108, 9.702818], &[0.907, 4.442]),
(14.45, [[-14.354, -5.956], [-29.575, -13.223], [-7.158, 0.653], [-17.302, -15.565]], &[3.908639, 18.804464, 49.085097], &[3.906, 14.896, 49.085]),
(3.95, [[10.231, 17.329], [19.618, -3.871], [17.259, -12.942], [15.0, 12.94]], &[0.768005, 228.431996], &[227.664]),
(8.15, [[15.168, 7.17], [-17.371, 13.347], [-27.318, 24.804], [14.121, 3.984]], &[74.411437, 234.050823], &[74.394, 159.639]),
(2.45, [[-8.736, 17.253], [9.29, 0.752], [26.324, -24.309], [-3.494, 14.313]], &[8.721617, 147.341804], &[138.62]),
(8.57, [[26.544, -24.107], [-29.744, 24.978], [-11.545, 18.754], [11.445, -12.399]], &[160.384956, 248.018613], &[247.99]),
(13.08, [[-0.96, -27.595], [19.153, 28.987], [3.603, 13.935], [5.259, -20.431]], &[214.164332, 336.948599], &[122.784, 214.132]),
(13.17, [[-16.111, -13.091], [8.114, -17.523], [-19.943, -6.977], [-12.629, -27.782]], &[2.010592, 5.340892, 216.32413], &[5.341, 214.314]),
(4.38, [[-15.037, 10.868], [-24.083, -6.279], [13.757, -3.386], [-19.407, -2.123]], &[0.160672, 5.732173, 317.06645], &[]),
(9.46, [[25.752, -28.015], [-10.226, 24.976], [14.363, -22.161], [28.779, -18.921]], &[51.551481, 557.458956], &[51.542, 505.907]),
(1.34, [[0.993, 10.745], [9.467, -9.726], [17.15, 13.613], [4.619, -7.24]], &[2e-06, 487.634539], &[]),
(12.8, [[10.678, -20.715], [24.419, 25.748], [10.442, 16.254], [18.341, -19.797]], &[74.914263, 662.157699], &[74.892, 587.243]),
(8.13, [[29.635, -22.08], [-8.941, 25.534], [13.493, 7.574], [23.425, -21.177]], &[77.714874, 414.69216], &[77.701, 336.977]),
(7.42, [[-26.868, -16.528], [11.488, 17.657], [18.528, 13.844], [-27.384, -15.448]], &[45.587516, 343.263452], &[343.215]),
(2.12, [[29.175, 6.032], [-23.529, 17.122], [-22.533, 24.029], [5.577, 7.657]], &[0.073806, 723.555402], &[]),
(3.15, [[-24.982, 19.719], [20.589, 28.792], [20.569, -19.642], [17.944, 2.649]], &[0.026512, 33.627131, 2358.989854], &[]),
(7.25, [[23.066, 28.822], [7.454, 14.487], [-23.809, 15.69], [7.045, 18.647]], &[16.947184, 46.612298, 56.637627], &[16.94, 39.69, 46.612]),
(11.47, [[15.135, 16.397], [-26.183, 2.076], [2.193, -14.015], [-16.629, 17.711]], &[0.067155, 2106.050016], &[]),
(5.16, [[6.369, -28.122], [27.066, -6.955], [20.341, -24.288], [-16.403, -27.782]], &[0.283447, 685.446748], &[]),
(6.36, [[18.611, -17.72], [-12.622, 21.586], [-25.636, 25.082], [21.878, -18.503]], &[118.276254, 250.280734], &[250.249]),
(2.02, [[-1.098, -0.573], [21.536, 9.849], [12.283, 4.348], [-18.419, -6.983]], &[0.003101, 7.450357, 16.887732], &[7.447, 9.441]),
(13.53, [[24.427, -13.698], [-25.124, -27.456], [-29.636, 27.529], [-8.458, -26.221]], &[11.752553, 2182.281353], &[11.746, 2170.529]),
(7.01, [[17.494, 6.702], [-18.733, -28.501], [1.26, -18.014], [19.902, 18.496]], &[44.325105, 468.055185], &[44.312, 423.73]),
(2.83, [[-28.802, 26.881], [24.635, 21.865], [-20.485, 27.042], [6.441, 22.347]], &[0.111664, 153.036428], &[]),
(3.68, [[-4.146, -2.503], [-21.437, 29.431], [27.768, 29.496], [-11.667, 23.259]], &[0.030266, 77.893172, 599.855009], &[]),
(6.89, [[29.997, 9.901], [10.065, 22.329], [29.346, 16.307], [22.487, 1.008]], &[0.10516, 388.294057], &[0.105, 388.189]),
(2.38, [[-5.197, 16.919], [26.431, -11.293], [-18.436, -10.34], [19.952, -3.531]], &[0.000206, 1109.419631], &[]),
(8.8, [[-0.32, -0.87], [28.025, 10.829], [-2.155, -10.969], [-13.445, 24.281]], &[0.553656, 75.358649, 442.306896], &[0.552, 75.359, 441.753]),
(9.65, [[21.177, -15.627], [22.514, -1.072], [-12.849, 0.652], [11.858, -3.569]], &[7.373474, 18.293963, 216.494556], &[18.286, 216.495]),
(3.9, [[11.499, -20.296], [19.346, -26.084], [23.614, -24.935], [-26.009, -4.48]], &[0.613886, 6.831154, 43.514503], &[]),
(10.58, [[-9.042, 27.698], [-23.036, -3.613], [-25.452, 3.049], [-13.317, 15.582]], &[28.421652, 109.00097], &[28.41, 80.579]),
(13.37, [[-4.816, -1.398], [29.884, 6.919], [12.675, 17.765], [8.848, -13.42]], &[1.109054, 1434.454309], &[1.107, 1433.345]),
(5.97, [[27.284, 15.536], [-10.496, -7.423], [13.285, 4.271], [18.979, 12.597]], &[16.046963, 136.460879], &[120.414]),
(7.84, [[1.422, 4.887], [-28.441, -10.336], [3.878, 15.001], [27.511, -11.954]], &[1.960604, 240.528905, 279.955987], &[1.958, 240.529, 277.995]),
(6.72, [[-2.056, 4.512], [-10.071, -12.856], [0.664, 22.967], [-7.543, -8.335]], &[3.79978, 63.247951], &[59.448]),
(5.13, [[-8.481, 29.84], [4.308, -17.3], [9.901, -19.728], [-7.119, 23.561]], &[17.752556, 198.782985], &[198.751]),
(7.25, [[29.145, 8.67], [-21.12, 20.702], [-29.485, -28.607], [-11.365, 12.716]], &[0.82408, 85.271048, 1033.206836], &[0.823, 85.271, 1032.383]),
(5.61, [[29.849, 8.961], [-15.232, -15.31], [-20.687, 15.604], [3.477, -13.17]], &[0.020242, 2128.195168], &[]),
(7.31, [[-1.22, 15.432], [22.363, -9.777], [18.021, -23.81], [9.039, 13.211]], &[4.893745, 733.207352], &[4.889, 728.314]),
(1.57, [[12.228, 23.601], [-5.421, -18.716], [1.615, -3.835], [11.232, 21.302]], &[0.652068, 42.173604], &[41.522]),
(8.69, [[-19.872, 10.564], [29.375, 1.874], [-17.483, 20.226], [-23.677, -14.043]], &[2.878713, 1191.397534], &[2.876, 1188.519]),
(1.36, [[-5.403, -29.491], [16.435, 26.444], [7.35, -3.575], [3.166, -0.702]], &[0.004217, 438.222536], &[]),
(4.46, [[0.2, 14.63], [-11.365, -27.737], [10.905, -28.989], [-24.316, 29.472]], &[0.101768, 3110.028098], &[]),
(6.6, [[-2.748, 3.146], [-15.734, 17.76], [-9.929, 17.182], [10.904, -20.958]], &[6.983977, 20.269518, 25.931333], &[5.662, 6.984, 20.261]),
(1.09, [[11.637, -22.415], [3.704, 28.939], [-25.284, -24.369], [10.119, 19.546]], &[9e-06, 2171.693455], &[]),
(8.08, [[3.311, 7.621], [4.295, -18.006], [19.619, -17.891], [-20.437, 26.616]], &[1.856347, 1185.738307], &[1.854, 1183.882]),
(7.88, [[21.862, 22.462], [-24.983, -5.635], [12.414, 28.62], [19.684, -4.726]], &[0.615943, 1799.210929], &[1798.595]),
(3.96, [[-3.959, -7.607], [-2.314, 27.918], [-11.691, -19.557], [23.691, -2.122]], &[0.02727, 189.515234, 402.852876], &[]),
(8.4, [[-20.452, -4.896], [28.425, -0.631], [18.713, 12.449], [1.404, -10.941]], &[0.834442, 1410.285374], &[0.833, 1409.451]),
(5.04, [[1.593, -2.501], [28.992, 12.158], [-9.273, -4.067], [-25.537, -28.79]], &[3.462801, 18.304884, 405.346328], &[18.298, 405.346]),
(8.43, [[24.34, 27.766], [-17.613, -20.246], [25.087, 24.148], [15.57, 21.645]], &[62.625942, 136.462697], &[73.837]),
(7.31, [[-4.221, 26.118], [14.712, -7.007], [4.827, 16.374], [-1.284, 13.801]], &[2.418091, 281.913037], &[2.416, 279.495]),
(3.53, [[13.21, -15.866], [-28.768, 12.217], [-12.469, -27.319], [-17.765, -10.08]], &[0.014569, 19.866346, 1253.201082], &[0.014, 19.852, 1253.201]),
(4.36, [[-0.668, -2.916], [-24.891, -10.588], [13.242, 3.759], [0.139, -10.553]], &[1.816768, 20.362828, 149.081219], &[1.815, 18.546, 149.081]),
(1.74, [[5.27, -1.646], [21.26, -21.998], [-4.101, 2.484], [11.282, 26.46]], &[0.002066, 132.652927, 326.646611], &[]),
(6.85, [[4.314, -13.638], [-16.08, -5.289], [-12.357, -11.028], [-2.649, -7.85]], &[0.162532, 196.040305], &[]),
(8.43, [[-1.167, 20.286], [25.579, 8.122], [-0.902, 25.869], [-18.414, 13.61]], &[6.981162, 52.685215, 129.807433], &[6.976, 52.685, 122.826]),
(3.17, [[-15.414, 16.387], [5.346, -14.571], [-27.99, 29.106], [-6.223, 26.441]], &[0.633398, 98.403632, 275.826558], &[0.633, 97.77, 275.827]),
(6.84, [[11.716, 13.691], [-13.664, -3.994], [-26.847, 18.177], [28.76, -8.028]], &[0.239098, 2368.725375], &[]),
(8.61, [[1.978, -18.701], [-2.484, 21.893], [-2.876, -19.013], [10.436, -3.765]], &[1.869546, 528.780486], &[1.868, 526.911]),
(6.98, [[6.502, -23.737], [-3.357, 28.761], [-19.57, 8.529], [24.435, -7.139]], &[0.229697, 3116.04083], &[]),
(2.64, [[20.789, -13.895], [29.989, -8.596], [27.508, -8.619], [9.782, -22.956]], &[0.393507, 26.96712], &[]),
(1.82, [[-16.516, 25.466], [-23.096, -19.104], [-18.235, -28.211], [-21.222, 27.503]], &[0.397093, 688.570363], &[]),
(2.72, [[1.986, 13.801], [-11.673, 10.404], [29.977, -3.194], [-15.975, 15.007]], &[0.160077, 440.029433], &[])
    ];
    let judged = |bodies: &[f64], exact: &[f64]| {
        let one = |b: f64| exact.iter().any(|x| (b - x).abs() <= (2e-4 * x).max(0.1));
        if bodies.is_empty() {
            "REFUSED"
        } else if !bodies.iter().all(|b| one(*b)) {
            "WRONG VOLUME"
        } else if bodies.len() != exact.len() {
            "REGION MISSING"
        } else {
            "RIGHT"
        }
    };
    let mut counts = std::collections::BTreeMap::<(&str, &str), usize>::new();
    for (i, (angle, points, exact, main)) in rows.iter().enumerate() {
        let mut s = crate::session();
        closed_cubic(&mut s, "S", 0.0, *points);
        let made = s.execute("solid.extrude", &json!({"sketch": "S", "distance": 10, "body_name": "B", "operation": "new"}));
        let now: Vec<f64> = if made.is_ok() { measured(&mut s).iter().map(|b| (b.0 * 1e3).round() / 1e3).collect() } else { Vec::new() };
        let (was, is) = (judged(main, exact), judged(&now, exact));
        *counts.entry((was, is)).or_default() += 1;
        let why = made.err().map(|e| e.to_string().chars().take(330).collect::<String>().replace('\n', " / ")).unwrap_or_default();
        eprintln!("PROBE {i} {angle:.2} deg | 0.74.0 {was} | now {is}");
        eprintln!("PROBE     exact {exact:?} sum {:.3}", exact.iter().sum::<f64>());
        eprintln!("PROBE     0.74.0 {main:?} sum {:.3}", main.iter().sum::<f64>());
        eprintln!("PROBE     now {now:?} sum {:.3} {why}", now.iter().sum::<f64>());
    }
    for ((was, is), n) in counts {
        eprintln!("PROBE TOTAL 0.74.0 {was}, now {is}: {n}");
    }
}

/// A DXF of one cubic spline of one span through its control `points`, for closed ones.
fn cubic_dxf(points: [[f64; 2]; 4]) -> String {
    let knots = format!("{}{}", "40\n0\n".repeat(4), "40\n1\n".repeat(4));
    let points: String = points.iter().map(|[x, y]| format!("10\n{x}\n20\n{y}\n30\n0\n")).collect();
    format!("0\nSECTION\n2\nENTITIES\n0\nSPLINE\n70\n0\n71\n3\n72\n8\n73\n4\n{knots}{points}0\nENDSEC\n0\nEOF\n")
}

/// #41767: closed splines that touch another outline at the point they close at extrude as bodies of
/// their own, whichever way round each is drawn. The spline has an area of 18, the triangle of 30:
/// two such splines were refused ("a face between two material regions"), and beside the triangle
/// the spline was lost without a message.
#[test]
fn closed_splines_touching_where_they_close_extrude_apart() {
    let right = [[0.0, 0.0], [5.0, -8.0], [15.0, 0.0], [0.0, 0.0]];
    let left = right.map(|[x, y]: [f64; 2]| [-x, -y]);
    let turned = |p: [[f64; 2]; 4]| [p[3], p[2], p[1], p[0]];
    let triangle = json!({"points": [[0, 0], [-10, 3], [-10, -3], [0, 0]]});
    for first in [right, turned(right)] {
        for (what, second, want) in [
            ("two splines", Some(left), [180.0, 180.0]),
            ("two splines, one turned", Some(turned(left)), [180.0, 180.0]),
            ("a spline and a triangle", None, [180.0, 300.0]),
        ] {
            let mut s = crate::session();
            run(&mut s, "sketch.create", json!({"plane": "XY", "name": "S"}));
            run(&mut s, "sketch.insert_dxf", json!({"text": cubic_dxf(first)}));
            match second {
                Some(points) => run(&mut s, "sketch.insert_dxf", json!({"text": cubic_dxf(points)})),
                None => run(&mut s, "sketch.line", triangle.clone()),
            };
            run(&mut s, "sketch.finish", json!({}));
            run(&mut s, "solid.extrude", json!({"sketch": "S", "distance": 10, "body_name": "P"}));
            let got: Vec<f64> = measured(&mut s).iter().map(|b| b.0).collect();
            assert!(got.len() == 2 && got.iter().zip(want).all(|(g, w)| (g - w).abs() < 1e-6 * w), "{what}: {got:?}, wanted {want:?}");
        }
    }
}

/// A figure of eight of one span whose chords cross within 0.000004 mm of the curve's own crossing:
/// x = 200 t (t² - 0.36) (t² - 1), y = -40 t² for t from -1 to 1, with lobes of 280.588 and
/// 573.159 mm². The larger one came out as their difference, 292.571. At 0.99 of its size the
/// crossing is among the curve's samples.
#[test]
fn both_lobes_of_an_eight_whose_chords_cross_on_the_curve_extrude() {
    let eight = [[0.0, -40.0], [102.4, -8.0], [-268.8, 8.0], [268.8, 8.0], [-102.4, -8.0], [0.0, -40.0]];
    for scale in [1.0, 0.99] {
        let mut s = crate::session();
        run(&mut s, "sketch.create", json!({"plane": "XY", "name": "S"}));
        run(&mut s, "sketch.spline.control_point", json!({"points": eight.map(|[x, y]: [f64; 2]| [scale * x, scale * y]), "degree": 5}));
        run(&mut s, "sketch.finish", json!({}));
        run(&mut s, "solid.extrude", json!({"sketch": "S", "distance": 10, "body_name": "P"}));
        let got: Vec<f64> = measured(&mut s).iter().map(|b| b.0).collect();
        let want = [2805.877029, 5731.591314].map(|v| v * scale * scale);
        assert!(got.len() == 2 && got.iter().zip(want).all(|(g, w)| (g - w).abs() < 1e-6 * w), "{scale}: {got:?}, wanted {want:?}");
    }
}
