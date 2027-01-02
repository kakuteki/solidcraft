use super::*;

/// The sizes of the chamfers and fillets here, along the first face and along the second.
const FIRST: f64 = 2.5;
const SECOND: f64 = 1.2;

/// What lies between a round wall of radius `r`, the flat face square to it and the cone from `on_flat`
/// out on that face to `on_wall` along the wall: a triangle turned about the axis, its middle a third
/// of `on_flat` off the wall. Round a hole's rim, and round the foot of a boss.
fn ring_outside(r: f64, on_flat: f64, on_wall: f64) -> f64 {
    PI * on_flat * on_wall * (r + on_flat / 3.0)
}

/// As [`ring_outside`], the flat face inside the wall: round the end of a boss.
fn ring_inside(r: f64, on_flat: f64, on_wall: f64) -> f64 {
    PI * on_flat * on_wall * (r - on_flat / 3.0)
}

/// How much `command` changes the volume by. It is undone again.
#[track_caller]
fn changed_by(s: &mut Session, command: &str, p: &Value, flip: bool) -> f64 {
    let mut p = p.clone();
    p["flip"] = json!(flip);
    let before = volume(s);
    run(s, command, p);
    let changed = (volume(s) - before).abs();
    run(s, "edit.undo", json!({}));
    changed
}

/// The design of #46949: a box 48 x 16 x 36 with a hole of diameter `d` through its front face.
fn hole_in_the_front(d: f64) -> Session {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"corner": [0, 0, 0], "length": 48, "width": 16, "height": 36}));
    run(&mut s, "sketch.create", json!({"plane": {"face": [24, 0, 18]}, "name": "S"}));
    run(&mut s, "sketch.circle.center", json!({"center": [29.5, 21.5], "radius": d / 2.0}));
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "solid.extrude", json!({"sketch": "S", "distance": 16, "direction": "negative", "operation": "cut", "name": "Bore"}));
    s
}

/// #46949: the two faces at the rim of a hole in a side face both stand upright, so they face up alike
/// but for rounding, and rounding chose which has the first distance: in 0.80.0 the front face at most
/// diameters, the hole's wall at 9.1, 9.8, 10.4 and 12. It is the front face at every diameter, and the
/// wall with `flip`. So it is for a chamfer by a distance and an angle, for a fillet by two distances,
/// and for the chamfer of each copy a pattern makes of the hole (in 0.80.0 the one at 12 had it on its wall).
#[test]
fn a_side_holes_rim_has_its_first_distance_on_the_same_face_at_every_diameter() {
    let angle = SECOND.det_atan2(FIRST).to_degrees();
    for d in [5.1, 6.5, 7.9, 9.0, 9.1, 9.3, 9.8, 10.0, 10.4, 11.0, 12.0, 14.0] {
        let mut s = hole_in_the_front(d);
        let rim = json!([[29.5 + d / 2.0, 0, 21.5]]);
        for (key, value) in [("distance2", SECOND), ("angle", angle)] {
            let mut p = json!({"edges": rim, "distance": FIRST});
            p[key] = json!(value);
            // By an angle `flip` turns the same triangle round too: it is from the wall then.
            for (flip, on_front, on_wall) in [(false, FIRST, SECOND), (true, SECOND, FIRST)] {
                let (got, want) = (changed_by(&mut s, "solid.chamfer", &p, flip), ring_outside(d / 2.0, on_front, on_wall));
                assert!((got - want).abs() < 1e-5, "diameter {d}, {key}, flip {flip}: {got}, not {want}");
            }
        }
        // The fillet's sizes lie as the chamfer's do, and more is cut off where the longer one is on
        // the front face: what it cuts there is further from the hole's axis.
        let p = json!({"edges": rim, "type": "two_distance", "distance": FIRST, "distance2": SECOND});
        let [plain, flipped] = [false, true].map(|flip| changed_by(&mut s, "solid.fillet", &p, flip));
        assert!(plain > flipped + 1.0, "diameter {d}, fillet: {plain}, flipped {flipped}");
        let before = volume(&mut s);
        run(&mut s, "solid.chamfer", json!({"edges": rim, "distance": FIRST, "distance2": SECOND, "name": "Rim"}));
        run(&mut s, "solid.pattern.rectangular", json!({"features": ["Bore", "Rim"], "dir1": [-1, 0, 0], "count1": 2, "spacing1": 20}));
        let (got, want) = (before - volume(&mut s), 2.0 * ring_outside(d / 2.0, FIRST, SECOND) + PI * d * d * 4.0);
        assert!((got - want).abs() < 1e-5, "diameter {d}, with a copy: {got}, not {want}");
    }
}

/// The same on each side of a box, at a hole's rim and at the foot and the end of a round boss, at
/// diameters where 0.80.0 had some one way and some the other. The face is the one whose edge use the
/// kernel takes the edge by: the box's side at the hole and the foot, the boss's wall at its end.
#[test]
fn rims_on_every_side_of_a_box_have_their_first_distance_on_the_same_face_at_every_diameter() {
    // The middle of each side, sketch x along it (sketch y is up) and its outward normal.
    let sides = [
        ("front", [24.0, 0.0, 18.0], [1.0, 0.0, 0.0], [0.0, -1.0, 0.0]),
        ("back", [24.0, 48.0, 18.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
        ("left", [0.0, 24.0, 18.0], [0.0, -1.0, 0.0], [-1.0, 0.0, 0.0]),
        ("right", [48.0, 24.0, 18.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]),
    ];
    for (side, middle, across, out) in sides {
        for d in [3.7, 5.1, 7.2, 7.9, 9.8] {
            for hole in [true, false] {
                let mut s = Session::default();
                run(&mut s, "solid.box", json!({"corner": [0, 0, 0], "length": 48, "width": 48, "height": 36}));
                run(&mut s, "sketch.create", json!({"plane": {"origin": middle, "x_dir": across, "y_dir": [0, 0, 1]}, "name": "S"}));
                run(&mut s, "sketch.circle.center", json!({"center": [0, 0], "radius": d / 2.0}));
                run(&mut s, "sketch.finish", json!({}));
                let (distance, direction, operation) = if hole { (5, "negative", "cut") } else { (6, "positive", "join") };
                run(&mut s, "solid.extrude", json!({"sketch": "S", "distance": distance, "direction": direction, "operation": operation}));
                // The rim's point to one side of the axis, `along` the axis from the box.
                let point = |along: f64| -> Vec<f64> { (0..3).map(|i| middle[i] + d / 2.0 * across[i] + along * out[i]).collect() };
                let on_the_side = json!({"edges": [point(0.0)], "distance": FIRST, "distance2": SECOND});
                for (flip, on_flat, on_wall) in [(false, FIRST, SECOND), (true, SECOND, FIRST)] {
                    let (got, want) = (changed_by(&mut s, "solid.chamfer", &on_the_side, flip), ring_outside(d / 2.0, on_flat, on_wall));
                    assert!((got - want).abs() < 1e-5, "{side}, diameter {d}, hole {hole}, flip {flip}: {got}, not {want}");
                }
                // An end less than 5 across has no room for 2.5 all round.
                if hole || d < 5.0 {
                    continue;
                }
                let end = json!({"edges": [point(6.0)], "distance": FIRST, "distance2": SECOND});
                for (flip, on_flat, on_wall) in [(false, SECOND, FIRST), (true, FIRST, SECOND)] {
                    let (got, want) = (changed_by(&mut s, "solid.chamfer", &end, flip), ring_inside(d / 2.0, on_flat, on_wall));
                    assert!((got - want).abs() < 1e-5, "{side}, diameter {d}, the boss's end, flip {flip}: {got}, not {want}");
                }
            }
        }
    }
}

/// A straight edge: the bottom of a V whose sides both stand at 45 degrees and so face up alike. The
/// first distance is along the left side wherever the part stands. In 0.80.0 it was along the right one
/// with the bottom at 21.37 or 25.48 along x.
#[test]
fn a_v_grooves_bottom_has_its_first_distance_on_the_same_side_wherever_the_part_stands() {
    for x in [20.0, 21.37, 22.74, 24.11, 25.48, 26.85, 28.22] {
        let mut s = Session::default();
        run(&mut s, "sketch.create", json!({"plane": {"origin": [0, 0, 0], "x_dir": [1, 0, 0], "y_dir": [0, 0, 1]}, "name": "S"}));
        let outline = json!([[x - 20.0, 0], [x + 20.0, 0], [x + 20.0, 30], [x + 10.0, 30], [x, 20], [x - 10.0, 30], [x - 20.0, 30], [x - 20.0, 0]]);
        run(&mut s, "sketch.line", json!({"points": outline}));
        run(&mut s, "sketch.finish", json!({}));
        run(&mut s, "solid.extrude", json!({"sketch": "S", "distance": 20, "operation": "new"}));
        // The volume, and how far its middle is along x from the V's bottom times the volume.
        let size = |s: &mut Session| {
            let body = run(s, "inspect.measure", json!({}))["bodies"][0].clone();
            let volume = body["volume_mm3"].as_f64().unwrap();
            (volume, volume * (body["center_of_mass"][0].as_f64().unwrap() - x))
        };
        let (before, turn_before) = size(&mut s);
        for (flip, left, right) in [(false, FIRST, SECOND), (true, SECOND, FIRST)] {
            run(&mut s, "solid.chamfer", json!({"edges": [[x, -10, 20]], "distance": FIRST, "distance2": SECOND, "flip": flip}));
            let (after, turn_after) = size(&mut s);
            // A triangle with its corner in the V's bottom, `left` and `right` up its sides, 20 long.
            let middle = (right - left) * std::f64::consts::FRAC_1_SQRT_2 / 3.0;
            assert!((after - before - 10.0 * FIRST * SECOND).abs() < 1e-5, "{x}, flip {flip}: {before} to {after}");
            let got = (turn_after - turn_before) / (after - before);
            assert!((got - middle).abs() < 1e-5, "{x}, flip {flip}: its middle is {got} from the bottom, not {middle}");
            run(&mut s, "edit.undo", json!({}));
        }
    }
}

/// A side that leans by as little as a ten-thousandth of a degree faces up more, or less, than the wall of
/// a hole square to it, and that decides as before: leaning back it has the first distance, leaning
/// forward the wall has it.
#[test]
fn a_side_that_leans_a_little_still_says_which_face_has_the_first_distance() {
    for (lean, on_side) in [(20.0_f64, true), (-20.0, false), (1e-4, true), (-1e-4, false)] {
        let (sin, cos) = lean.to_radians().det_sin_cos();
        let back = 18.0 * sin / cos;
        for d in [9.0, 9.1, 9.8] {
            let mut s = Session::default();
            run(&mut s, "sketch.create", json!({"plane": {"origin": [0, 0, 0], "x_dir": [0, 1, 0], "y_dir": [0, 0, 1]}, "name": "W"}));
            run(&mut s, "sketch.line", json!({"points": [[0, 0], [30, 0], [30, 36], [2.0 * back, 36], [0, 0]]}));
            run(&mut s, "sketch.finish", json!({}));
            run(&mut s, "solid.extrude", json!({"sketch": "W", "distance": 48, "operation": "new"}));
            run(&mut s, "sketch.create", json!({"plane": {"origin": [24, back, 18], "x_dir": [1, 0, 0], "y_dir": [0, sin, cos]}, "name": "S"}));
            run(&mut s, "sketch.circle.center", json!({"center": [0, 0], "radius": d / 2.0}));
            run(&mut s, "sketch.finish", json!({}));
            run(&mut s, "solid.extrude", json!({"sketch": "S", "distance": 5, "direction": "negative", "operation": "cut"}));
            let p = json!({"edges": [[24.0 + d / 2.0, back, 18]], "distance": FIRST, "distance2": SECOND});
            let (on_flat, on_wall) = if on_side { (FIRST, SECOND) } else { (SECOND, FIRST) };
            let (got, want) = (changed_by(&mut s, "solid.chamfer", &p, false), ring_outside(d / 2.0, on_flat, on_wall));
            assert!((got - want).abs() < 1e-5, "leaning {lean}, diameter {d}: {got}, not {want}");
        }
    }
}

/// How much longer than square to its edge a chamfer's leg is along a wall of a block tapered by `taper`
/// degrees, in a level section: the upright edges lean by the taper along both walls.
fn level_leg(taper: f64) -> f64 {
    let t = taper.to_radians().det_tan();
    ((1.0 + 2.0 * t * t) / (1.0 + t * t)).sqrt()
}

/// Where the block of [`tapered_block`] has its middle when `corners` ((x, y) of the one chamfered, 0 or
/// 1, and whether its 1 mm is on the long wall) are chamfered by 1 and 3, and its volume is `volume`.
/// Each takes 30 level_leg^2 off: a level triangle 20 high, its middle at half height a third of each
/// leg in from the corner. The leg of 1 is along x on the long wall, of 3 on the short one.
fn middle_of_the_block(taper: f64, volume: f64, corners: &[([f64; 2], bool)]) -> [f64; 2] {
    let (leg, inset) = (level_leg(taper), 10.0 * taper.to_radians().det_tan());
    let taken = 30.0 * leg * leg;
    let along = |i: usize, half: f64| {
        let moment = corners.iter().map(|(corner, on_long)| {
            let third = if *on_long == (i == 0) { leg / 3.0 } else { leg };
            (2.0 * corner[i] - 1.0) * (half - inset - third)
        });
        half - taken * moment.sum::<f64>() / volume
    };
    [along(0, 20.0), along(1, 15.0)]
}

/// A block 40 x 30 x 20 whose walls lean in by the parameter `t`, `taper` degrees at first.
fn tapered_block(taper: f64) -> Session {
    let mut s = Session::default();
    run(&mut s, "parameters.add", json!({"name": "t", "expression": format!("{taper} deg")}));
    run(&mut s, "sketch.create", json!({"plane": "XY", "name": "S"}));
    run(&mut s, "sketch.line", json!({"points": [[0, 0], [40, 0], [40, 30], [0, 30]], "closed": true}));
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "solid.extrude", json!({"sketch": "S", "distance": 20, "operation": "new", "taper": "-t"}));
    s
}

/// The corners of the block, and whether the 1 mm of a chamfer 1 by 3 is on the long wall there: where
/// the walls do not lean, in 0.80.0 too.
const CORNERS: [([f64; 2], bool); 4] = [([0.0, 0.0], true), ([1.0, 0.0], false), ([1.0, 1.0], true), ([0.0, 1.0], false)];

/// The upright corners of a tapered block (#46949): its walls lean alike, so they face up alike but for
/// rounding. In 0.80.0 the 1 mm was on the other wall at 6 of these 16 tapered corners. It is on the
/// wall it is on without a taper, made at each taper or the taper changed after, and on the other with
/// `flip`.
#[test]
fn a_tapered_blocks_corners_have_their_first_distance_on_the_same_wall_at_every_taper() {
    let tapers = [0.0, 2.0, 4.0, 5.0, 10.0];
    let see = |s: &mut Session, taper: f64, corner: [f64; 2], on_long: bool, when: &str| {
        let body = run(s, "inspect.measure", json!({}))["bodies"][0].clone();
        let want = middle_of_the_block(taper, body["volume_mm3"].as_f64().unwrap(), &[(corner, on_long)]);
        for (i, want) in want.iter().enumerate() {
            let got = body["center_of_mass"][i].as_f64().unwrap();
            assert!((got - want).abs() < 1e-7, "{when}, corner {corner:?}, taper {taper}, axis {i}: {got}, not {want}");
        }
    };
    for (corner, on_long) in CORNERS {
        for flip in [false, true] {
            for made in tapers {
                let inset = 10.0 * made.to_radians().det_tan();
                let [x, y] = [(corner[0], 40.0), (corner[1], 30.0)].map(|(side, size)| side * size + (1.0 - 2.0 * side) * inset);
                let mut s = tapered_block(made);
                run(&mut s, "solid.chamfer", json!({"edges": [[x, y, 10]], "distance": 1, "distance2": 3, "flip": flip}));
                see(&mut s, made, corner, on_long != flip, "made");
                for taper in tapers {
                    run(&mut s, "parameters.change", json!({"name": "t", "expression": format!("{taper} deg")}));
                    see(&mut s, taper, corner, on_long != flip, &format!("made at {made}"));
                }
            }
        }
    }
}

/// The hole of #46949 by a parameter: its first distance stays on the front face as the diameter of the
/// built design changes. In 0.80.0 it went to the hole's wall at 9.1, 9.8, 10.4 and 12 and back.
#[test]
fn a_side_holes_first_distance_stays_on_its_face_as_the_diameter_changes() {
    let mut s = Session::default();
    run(&mut s, "parameters.add", json!({"name": "d", "expression": "9 mm"}));
    run(&mut s, "solid.box", json!({"corner": [0, 0, 0], "length": 48, "width": 16, "height": 36}));
    run(&mut s, "sketch.create", json!({"plane": {"face": [24, 0, 18]}, "name": "S"}));
    run(&mut s, "sketch.circle.center", json!({"center": [29.5, 21.5], "radius": "d/2"}));
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "solid.extrude", json!({"sketch": "S", "distance": 16, "direction": "negative", "operation": "cut"}));
    run(&mut s, "solid.chamfer", json!({"edges": [[34, 0, 21.5]], "distance": FIRST, "distance2": SECOND}));
    for d in [9.0, 9.1, 9.3, 9.8, 10.4, 11.0, 12.0, 9.0] {
        run(&mut s, "parameters.change", json!({"name": "d", "expression": format!("{d} mm")}));
        let (got, want) = (volume(&mut s), 48.0 * 16.0 * 36.0 - PI * d * d * 4.0 - ring_outside(d / 2.0, FIRST, SECOND));
        assert!((got - want).abs() < 1e-5, "diameter {d}: {got}, not {want}");
    }
}

/// A mirrored hole's rim runs the other way round, so its first face is its wall: the original's is the
/// front face. Its chamfer has its first distance on the side it had in 0.80.0, here its front face too.
#[test]
fn a_mirrored_side_holes_chamfer_is_not_turned_over() {
    for d in [9.8, 10.4, 12.0] {
        for mirror in [json!({"origin": [36, 0, 0], "normal": [1, 0, 0]}), json!({"origin": [0, 8, 0], "normal": [0, 1, 0]})] {
            let mut s = Session::default();
            run(&mut s, "solid.box", json!({"corner": [0, 0, 0], "length": 72, "width": 16, "height": 36}));
            run(&mut s, "sketch.create", json!({"plane": {"origin": [12, 0, 18], "x_dir": [1, 0, 0], "y_dir": [0, 0, 1]}, "name": "S"}));
            run(&mut s, "sketch.circle.center", json!({"center": [0, 0], "radius": d / 2.0}));
            run(&mut s, "sketch.finish", json!({}));
            run(&mut s, "solid.extrude", json!({"sketch": "S", "distance": 5, "direction": "negative", "operation": "cut", "name": "Bore"}));
            let p = json!({"edges": [[12.0 + d / 2.0, 0, 18]], "distance": FIRST, "distance2": SECOND, "name": "Rim"});
            run(&mut s, "solid.chamfer", p);
            run(&mut s, "solid.mirror", json!({"features": ["Bore", "Rim"], "plane": mirror}));
            let want = 72.0 * 16.0 * 36.0 - 2.0 * (PI * d * d / 4.0 * 5.0 + ring_outside(d / 2.0, FIRST, SECOND));
            let got = volume(&mut s);
            assert!((got - want).abs() < 1e-5, "diameter {d}, mirrored by {mirror}: {got}, not {want}");
        }
    }
}

/// The body `name`'s volume and middle.
fn measured(s: &mut Session, name: &str) -> (f64, [f64; 3]) {
    let body = run(s, "inspect.measure", json!({"bodies": [name]}))["bodies"][0].clone();
    (body["volume_mm3"].as_f64().unwrap(), [0, 1, 2].map(|i| body["center_of_mass"][i].as_f64().unwrap()))
}

/// `chamfer-sides-by-rounding-0.80.0.sc`, as SolidCraft 0.80.0 saved it: three boxes with a hole of 12
/// through the front, its rim chamfered 2.5 by 1.2 (`Two`), by the same as an angle (`Angle`) and
/// rounded by the two (`Round`), where rounding had put the 2.5 on the hole's wall, and the
/// block of [`tapered_block`] at 2 degrees, its corners chamfered 1 by 3, where it had put the 1 on the
/// short wall at the first three and on the long one at the last. They keep those sides (#46949), with
/// nothing said as the design opens, built again, edited by field and in the window, and saved again.
/// One made in it now has the 2.5 on the front face.
#[test]
fn chamfers_saved_by_0_80_0_keep_the_sides_they_have() {
    let bored = 48.0 * 16.0 * 36.0 - PI * 36.0 * 16.0;
    let corners = [([0.0, 0.0], false), ([1.0, 0.0], false), ([1.0, 1.0], false), ([0.0, 1.0], true)];
    // What the round of `Round` takes off: the same as a new one with `flip`.
    let round = |first: f64, flip: bool| {
        let rim = json!({"edges": [[35.5, 0, 21.5]], "type": "two_distance", "distance": first, "distance2": SECOND});
        changed_by(&mut hole_in_the_front(12.0), "solid.fillet", &rim, flip)
    };
    let holds = |s: &mut Session, first: f64, when: &str| {
        for (name, taken) in [("Two", ring_outside(6.0, SECOND, first)), ("Angle", ring_outside(6.0, SECOND, FIRST)), ("Round", round(first, true))] {
            let (got, want) = (measured(s, name).0, bored - taken);
            assert!((got - want).abs() < 1e-5, "{when}, {name}: {got}, not {want}");
        }
        let (volume, middle) = measured(s, "Block");
        for (i, want) in middle_of_the_block(2.0, volume, &corners).iter().enumerate() {
            assert!((middle[i] - want).abs() < 1e-7, "{when}, the block, axis {i}: {}, not {want}", middle[i]);
        }
        assert!(s.model.results.iter().all(|r| r.error.is_none()), "{when}: {:?}", s.model.results);
    };
    let steps = ["By two distances", "By an angle", "Rounded", "Corner 1", "Corner 2", "Corner 3", "Corner 4"];
    let open = |path: &std::path::Path| {
        let mut s = Session { open_stale: Some(Box::new(|_| panic!("nothing view-only is shown"))), ..Session::default() };
        run(&mut s, "doc.open", json!({"path": path}));
        let said = s.settle_recheck(true).join(" ");
        assert!(!said.contains("came out differently"), "{said}");
        s
    };
    let build_again = |s: &mut Session| {
        for name in steps {
            for suppressed in [true, false] {
                run(s, "timeline.suppress", json!({"feature": name, "suppressed": suppressed}));
            }
        }
    };
    let mut s = open(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/tests/fixtures/chamfer-sides-by-rounding-0.80.0.sc"));
    holds(&mut s, FIRST, "opened");
    build_again(&mut s);
    holds(&mut s, FIRST, "built again");
    run(&mut s, "timeline.edit", json!({"feature": "By two distances", "set": {"distance": 2}}));
    run(&mut s, "timeline.edit", json!({"feature": "Rounded", "set": {"radius": 2}}));
    holds(&mut s, 2.0, "edited by field");
    let p = json!({"edges": [[155.5, 0, 21.5]], "body": "Two", "distance": 1.5, "distance2": SECOND});
    run(&mut s, "timeline.redefine", json!({"feature": "By two distances", "command": "solid.chamfer", "params": p}));
    let p = json!({"edges": [[275.5, 0, 21.5]], "body": "Round", "type": "two_distance", "distance": 1.5, "distance2": SECOND});
    run(&mut s, "timeline.redefine", json!({"feature": "Rounded", "command": "solid.fillet", "params": p}));
    holds(&mut s, 1.5, "edited in the window");
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("again.sc");
    run(&mut s, "file.save_as", json!({"path": path}));
    let mut s = open(&path);
    build_again(&mut s);
    holds(&mut s, 1.5, "saved, opened and built again");

    run(&mut s, "timeline.delete", json!({"feature": "By two distances"}));
    run(&mut s, "solid.chamfer", json!({"edges": [[155.5, 0, 21.5]], "body": "Two", "distance": FIRST, "distance2": SECOND}));
    let (got, want) = (measured(&mut s, "Two").0, bored - ring_outside(6.0, FIRST, SECOND));
    assert!((got - want).abs() < 1e-5, "made now: {got}, not {want}");
}
