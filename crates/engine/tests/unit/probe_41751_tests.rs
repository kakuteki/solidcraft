//! Which sketches with a curve that passes one point twice still lose a region (#41751, #41767).

use serde_json::Value;
use solidcraft_derive::json;

use crate::Session;

type P = [f64; 2];

fn run(s: &mut Session, id: &str, p: Value) -> Value {
    s.execute(id, &p).unwrap_or_else(|e| panic!("{id}: {e}"))
}

/// One cubic over its whole span, as a DXF spline: a closed one with a corner can't be drawn.
fn dxf(points: [P; 4]) -> (&'static str, Value) {
    let mut text = String::from("0\nSECTION\n2\nENTITIES\n0\nSPLINE\n70\n0\n71\n3\n72\n8\n73\n4\n");
    for knot in [0, 0, 0, 0, 1, 1, 1, 1] {
        text += &format!("40\n{knot}\n");
    }
    for [x, y] in points {
        text += &format!("10\n{x}\n20\n{y}\n30\n0\n");
    }
    text += "0\nENDSEC\n0\nEOF\n";
    ("sketch.insert_dxf", json!({ "text": text }))
}

fn spline(points: [P; 4]) -> (&'static str, Value) {
    ("sketch.spline.control_point", json!({"points": points, "degree": 3}))
}

fn lines(points: &[P]) -> (&'static str, Value) {
    ("sketch.line", json!({ "points": points }))
}

/// The bodies of the sketch extruded by 10, each its volume and its number of faces, by volume.
fn extruded(curves: Vec<(&'static str, Value)>) -> Vec<(f64, usize)> {
    let mut s = crate::session();
    run(&mut s, "sketch.create", json!({"plane": "XY", "name": "S"}));
    for (command, p) in curves {
        run(&mut s, command, p);
    }
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "solid.extrude", json!({"sketch": "S", "distance": 10}));
    let state = s.model.state();
    let mut bodies: Vec<(f64, usize)> =
        state.bodies.iter().map(|b| (solidcraft_kernel::measure(&b.body).unwrap().volume, b.body.face_count())).collect();
    bodies.sort_by(|a, b| a.0.total_cmp(&b.0));
    println!("bodies (volume, faces): {bodies:?}");
    bodies
}

fn check(bodies: &[(f64, usize)], volumes: &[f64]) {
    assert_eq!(bodies.len(), volumes.len(), "{bodies:?}, wanted {volumes:?}");
    for ((got, _), want) in bodies.iter().zip(volumes) {
        assert!((got - want).abs() < 1e-3 * want, "{bodies:?}, wanted {volumes:?}");
    }
}

/// A closed cubic from the origin and back: 18 mm^2, 180 mm^3 at 10 mm (by integration).
const LOOP: [P; 4] = [[0.0, 0.0], [5.0, -8.0], [15.0, 0.0], [0.0, 0.0]];

fn turned(points: [P; 4]) -> [P; 4] {
    points.map(|[x, y]| [-x, -y])
}

/// The cubic of #41751, which crosses itself at x = 15.
const CROSSING: [P; 4] = [[0.0, 0.0], [80.0, 40.0], [-50.0, 40.0], [30.0, 0.0]];

/// The volumes, 10 mm high, under [`CROSSING`]'s two regions: the one between the crossing and the
/// line, and the loop above it. The curve is its own mirror image about x = 15, so it crosses
/// itself where x(t) = 15; the areas are half the integral of x dy - y dx, by Simpson's rule.
fn crossing_volumes() -> [f64; 2] {
    let at = |t: f64| -> (P, P) {
        let u = 1.0 - t;
        let sum = |w: [f64; 4], k: usize| CROSSING.iter().zip(w).map(|(p, w)| p[k] * w).sum::<f64>();
        let place = [u * u * u, 3.0 * t * u * u, 3.0 * t * t * u, t * t * t];
        let speed = [-3.0 * u * u, 3.0 * u * u - 6.0 * t * u, 6.0 * t * u - 3.0 * t * t, 3.0 * t * t];
        ([sum(place, 0), sum(place, 1)], [sum(speed, 0), sum(speed, 1)])
    };
    let (mut low, mut high) = (0.01, 0.2);
    for _ in 0..60 {
        let middle = 0.5 * (low + high);
        if at(middle).0[0] < 15.0 { low = middle } else { high = middle }
    }
    let swept = |from: f64, to: f64| {
        let n = 200;
        let sum: f64 = (0..=n)
            .map(|i| {
                let ([x, y], [dx, dy]) = at(from + (to - from) * f64::from(i) / f64::from(n));
                let weight = if i == 0 || i == n { 1.0 } else { f64::from(2 + 2 * (i % 2)) };
                weight * (x * dy - y * dx)
            })
            .sum();
        0.5 * sum * (to - from) / f64::from(3 * n)
    };
    // The line back along y = 0 adds nothing to the integral.
    let (under, over) = (swept(0.0, low) + swept(1.0 - low, 1.0), swept(low, 1.0 - low));
    [10.0 * under.abs(), 10.0 * over.abs()]
}

/// The expected values themselves: those #41751 gives.
#[test]
fn probe_0_the_expected_volumes_are_those_of_the_issue() {
    let [under, over] = crossing_volumes();
    assert!((under - 1222.09).abs() < 0.01 && (over - 3622.09).abs() < 0.01, "{under} {over}");
}

/// #41751: both regions of a spline that crosses itself, closed by a line.
#[test]
fn probe_1_a_self_crossing_spline_and_a_line_give_two_regions() {
    check(&extruded(vec![spline(CROSSING), lines(&[[30.0, 0.0], [0.0, 0.0]])]), &crossing_volumes());
}

/// #41751: the loop keeps the exact curve: one wall and two caps (it had 341 faces).
#[test]
fn probe_2_the_loop_of_a_self_crossing_spline_is_one_wall() {
    let bodies = extruded(vec![spline(CROSSING), lines(&[[30.0, 0.0], [0.0, 0.0]])]);
    assert_eq!(bodies.last().map(|b| b.1), Some(3), "{bodies:?}");
}

/// #41767: two closed one-span splines that touch where each starts and ends.
#[test]
fn probe_3_two_closed_splines_touching_at_their_ends_give_two_bodies() {
    check(&extruded(vec![dxf(LOOP), dxf(turned(LOOP))]), &[180.0, 180.0]);
}

/// The same spline with a triangle at that point (300 mm^3): 0.74.0 loses the spline's region.
#[test]
fn probe_4_a_closed_spline_touching_a_triangle_keeps_its_region() {
    let triangle = [[0.0, 0.0], [-10.0, 3.0], [-10.0, -3.0], [0.0, 0.0]];
    check(&extruded(vec![dxf(LOOP), lines(&triangle)]), &[180.0, 300.0]);
}

/// A control that 0.74.0 builds: the two loops of `probe_3` with each spline cut at its middle.
#[test]
fn probe_5_the_same_loops_in_two_splines_each_give_two_bodies() {
    let halves = |[a, b, c, d]: [P; 4]| {
        let mid = |p: P, q: P| [0.5 * (p[0] + q[0]), 0.5 * (p[1] + q[1])];
        let (ab, bc, cd) = (mid(a, b), mid(b, c), mid(c, d));
        let (abc, bcd) = (mid(ab, bc), mid(bc, cd));
        let m = mid(abc, bcd);
        [spline([a, ab, abc, m]), spline([m, bcd, cd, d])]
    };
    check(&extruded([halves(LOOP), halves(turned(LOOP))].concat()), &[180.0, 180.0]);
}
