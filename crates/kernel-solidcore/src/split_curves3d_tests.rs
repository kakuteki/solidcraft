//! Split Face by curves in space (3D sketch curves, #22414): on the scratch sheet (a circular arc
//! 40 mm wide with an 8 mm rise, radius 29 mm, extruded 30 mm) and on a box's top, each piece's
//! area against its closed form.
use crate::*;
use cad_geom::det::DetMath;
use solidcore_record::{Plane, Seg2, Vec2, Vec3};
use solidcraft_geom::bspline::HPoint;
use solidcraft_geom::prelude::*;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

const R: f64 = 29.0;
const LENGTH: f64 = 30.0;

/// The half angle of the sheet's arc: asin(20 / 29).
fn half() -> f64 {
    (20.0 / R).det_asin()
}

/// The sheet's height above its chord at `x`: z = sqrt(29² − x²) − 21.
fn z(x: f64) -> f64 {
    (R * R - x * x).sqrt() - 21.0
}

/// The scratch sheet: x from -20 to 20, y from 0 to 30, its top at z = 8 over x = 0; one face.
fn sheet() -> Body {
    // Sketch x along X, sketch y along Z: the normal X × Z is -Y, so heights -30..0 are y 30..0.
    let plane = Plane::new(Vec3::ZERO, Vec3::X, Vec3::Z).unwrap();
    let start = (21.0f64).det_atan2(20.0);
    let arc = Seg2::Arc { center: Vec2::new(0.0, -21.0), radius: R, start, sweep: PI - 2.0 * start };
    let s = extrude_sheet(&plane, &[vec![arc]], -LENGTH, 0.0).unwrap();
    assert_eq!(s.face_count(), 1);
    s
}

/// Each face's area by SMLib's integration, smallest first.
fn areas(b: &Body) -> Vec<f64> {
    let form = b.ops_body().unwrap();
    let mut a: Vec<f64> = (0..b.face_count()).map(|f| form.0.face_area(&form.1, f, 1e-9).unwrap()).collect();
    a.sort_by(f64::total_cmp);
    a
}

fn rel(a: f64, b: f64) -> f64 {
    (a - b).abs() / b.abs().max(1e-9)
}

/// The whole sheet: the arc's length 29 · 2 asin(20/29) times 30.
fn whole() -> f64 {
    R * 2.0 * half() * LENGTH
}

fn split_by(body: &Body, faces: &[usize], wires: Vec<Vec<PathSeg>>, along: Option<Vec3>) -> Result<Body> {
    let tool = curves3d_tool(body, faces, wires, along)?;
    split_faces(body, faces, &tool)
}

#[test]
fn the_scratch_sheet_is_what_the_tests_say() {
    let a = areas(&sheet());
    assert!(rel(a[0], whole()) < 1e-9, "{a:?} against {}", whole());
}

/// A straight 3D line lying on the sheet along its length, ending on its two straight edges,
/// swept along the sheet's normal there (the default): the radial plane through the sheet's
/// axis, which meets the sheet in the line itself. The piece past it spans the angle from
/// asin(10/29) to asin(20/29).
#[test]
fn a_straight_line_on_the_sheet_splits_along_itself() {
    let s = sheet();
    let line = vec![PathSeg::Line { a: Vec3::new(10.0, 0.0, z(10.0)), b: Vec3::new(10.0, LENGTH, z(10.0)) }];
    let tool = curves3d_tool(&s, &[0], vec![line.clone()], None).unwrap();
    let SplitTool::Curves3d { wires } = &tool else { panic!("a 3D curve tool") };
    let normal = Vec3::new(10.0, 0.0, z(10.0) + 21.0) * (1.0 / R);
    assert!((wires[0].along - normal).len() < 1e-9, "the sweep is the sheet's normal at the line: {:?}", wires[0].along);
    let split = split_faces(&s, &[0], &tool).unwrap();
    assert_eq!(split.face_count(), 2);
    let a = areas(&split);
    let side = R * (half() - (10.0 / R).det_asin()) * LENGTH;
    assert!(rel(a[0], side) < 1e-6, "{} against {side}", a[0]);
    assert!(rel(a[1], whole() - side) < 1e-6, "{} against {}", a[1], whole() - side);
    assert!(rel(a[0] + a[1], whole()) < 1e-9);
}

/// A 3D spline across the sheet (a quadratic B-spline from edge to edge whose plan view is the
/// parabola y = 5 + x²/80), swept along +Z: the piece on the y = 0 side has the area
/// ∫ (5 + x²/80) · 29 / sqrt(29² − x²) dx over -20..20
/// = 29 · (10 asin(20/29) + (29² asin(20/29) − 20 · 21) / 80).
#[test]
fn a_spline_across_the_sheet_splits_it_in_two() {
    let s = sheet();
    let ctrl = [
        HPoint::weighted(Vec3::new(-20.0, 10.0, 0.0), 1.0),
        HPoint::weighted(Vec3::new(0.0, 0.0, 16.0), 1.0),
        HPoint::weighted(Vec3::new(20.0, 10.0, 0.0), 1.0),
    ];
    let spline = vec![PathSeg::Bezier(SpaceBezier::new(&ctrl).unwrap())];
    let split = split_by(&s, &[0], vec![spline], Some(Vec3::Z)).unwrap();
    assert_eq!(split.face_count(), 2);
    let a = areas(&split);
    let near = R * (10.0 * half() + (R * R * half() - 20.0 * 21.0) / 80.0);
    assert!((near - 300.448).abs() < 1e-3, "{near}");
    assert!(rel(a[0], near) < 1e-6, "{} against {near}", a[0]);
    assert!(rel(a[1], whole() - near) < 1e-6, "{} against {}", a[1], whole() - near);
}

/// The sheet's own cross-section at y = 15, an exact 3D arc from edge to edge over the top:
/// swept along the mean normal (in the arc's plane), it is that plane, which halves the sheet.
#[test]
fn an_arc_on_the_sheet_halves_it() {
    let s = sheet();
    let arc = vec![PathSeg::Arc { a: Vec3::new(-20.0, 15.0, 0.0), center: Vec3::new(0.0, 15.0, -21.0), axis: Vec3::Y, angle: 2.0 * half() }];
    let split = split_by(&s, &[0], vec![arc], None).unwrap();
    assert_eq!(split.face_count(), 2);
    let a = areas(&split);
    assert!(rel(a[0], whole() / 2.0) < 1e-6 && rel(a[1], whole() / 2.0) < 1e-6, "{a:?}");
}

/// The sheet's cross-section at y = 15 as a 3D arc that stops 0.005 mm short of each straight
/// edge (#37174): lengthened to the edges, the cut is one edge. The sheet's two straight edges are
/// each cut in two, its two end arcs stay, and the cut is one: 7 edges. An arc stopping 1 mm short
/// on purpose is carried on by a line as before, so its cut is three edges: 9. Both halve the sheet.
#[test]
fn an_arc_stopping_just_short_of_the_edges_cuts_as_one_edge() {
    let s = sheet();
    for (short, edges) in [(0.005, 7), (1.0, 9)] {
        let t = half() - short / R;
        let a = Vec3::new(-R * t.det_sin(), 15.0, R * t.det_cos() - 21.0);
        let arc = vec![PathSeg::Arc { a, center: Vec3::new(0.0, 15.0, -21.0), axis: Vec3::Y, angle: 2.0 * t }];
        let split = split_by(&s, &[0], vec![arc], None).unwrap();
        assert_eq!(split.face_count(), 2, "{short} mm short");
        assert_eq!(split.edge_count(), edges, "{short} mm short");
        let a = areas(&split);
        assert!(rel(a[0], whole() / 2.0) < 1e-6 && rel(a[1], whole() / 2.0) < 1e-6, "{a:?}");
    }
}

/// A 3D quadratic span on a box's 40 × 30 top from x = 0.005 to 39.995, short of both side edges
/// (#37174). Its x runs evenly and y = 5 + 20 t (1 − t), so its own extension reaches the edges:
/// the box's 12 edges, the two side edges each cut in two, and one cut make 15. Under it lie
/// 39.99 · (5 + 20 / 6) = 333.25 mm² and 0.005 · 5 at each end: 333.30 mm².
#[test]
fn a_spline_stopping_just_short_of_the_edges_cuts_as_one_edge() {
    let b = box_solid(Vec3::ZERO, Vec3::new(40.0, 30.0, 20.0)).unwrap();
    let top = b.face_within(Vec3::new(20.0, 15.0, 20.0), 1e-6).unwrap().unwrap();
    let ctrl = [
        HPoint::weighted(Vec3::new(0.005, 5.0, 20.0), 1.0),
        HPoint::weighted(Vec3::new(20.0, 15.0, 20.0), 1.0),
        HPoint::weighted(Vec3::new(39.995, 5.0, 20.0), 1.0),
    ];
    let spline = vec![PathSeg::Bezier(SpaceBezier::new(&ctrl).unwrap())];
    let tool = curves3d_tool(&b, &[top], vec![spline], None).unwrap();
    let (split, from) = split_faces_with_map(&b, &[top], &tool).unwrap();
    assert_eq!(split.face_count(), 7);
    assert_eq!(split.edge_count(), 15);
    let form = split.ops_body().unwrap();
    let mut a: Vec<f64> =
        (0..split.face_count()).filter(|f| from.get(*f) == Some(&top)).map(|f| form.0.face_area(&form.1, f, 1e-9).unwrap()).collect();
    a.sort_by(f64::total_cmp);
    assert_eq!(a.len(), 2, "{a:?}");
    assert!(rel(a[0], 333.3) < 1e-5 && rel(a[1], 1200.0 - 333.3) < 1e-5, "{a:?}");
}

/// Ends of a spline on a box's 40 × 30 top that the full padding does not suit (#37174).
///
/// The first curve's end slows down: its last span runs x = 0, 39.945, 39.995 in control points,
/// so carried on it turns back at x = 39.99506, before the edge. It is left as it is and continued
/// by the line along its end, which makes one more edge: 12 + 2 + 2 = 16. With `u = 1 - t` it lies
/// `0.1 · u²` below y = 15 and `dx = 2 (39.945 · u + 0.05 · t) du`, so the area under it is
/// `15 · 39.995 - 0.1 · (39.945 / 2 + 0.05 / 6) = 597.92692`, and the line adds `0.005 · 15 =
/// 0.075`. It bends to a radius of 0.05 at its end, where it is slowest; a radius near the
/// tolerance the kernel's check takes for a kink.
///
/// The second ends in a span only 0.01 long, which can be carried on by its own length and no
/// further: enough for the 0.005 to the edge. A line and that span cut: 12 + 2 + 2 = 16 again, with
/// no third piece.
#[test]
fn a_short_end_is_lengthened_only_where_its_own_curve_reaches_the_edge() {
    let b = box_solid(Vec3::ZERO, Vec3::new(40.0, 30.0, 20.0)).unwrap();
    let top = b.face_within(Vec3::new(20.0, 15.0, 20.0), 1e-6).unwrap().unwrap();
    let span = |points: [[f64; 2]; 3]| {
        let ctrl = points.map(|[x, y]| HPoint::weighted(Vec3::new(x, y, 20.0), 1.0));
        PathSeg::Bezier(SpaceBezier::new(&ctrl).unwrap())
    };
    let cut = |wire: Vec<PathSeg>| {
        let tool = curves3d_tool(&b, &[top], vec![wire], None).unwrap();
        split_faces_with_map(&b, &[top], &tool).unwrap()
    };
    let (split, from) = cut(vec![span([[0.0, 14.9], [39.945, 15.0], [39.995, 15.0]])]);
    assert_eq!((split.face_count(), split.edge_count()), (7, 16));
    let form = split.ops_body().unwrap();
    let least = (0..split.face_count())
        .filter(|f| from.get(*f) == Some(&top))
        .map(|f| form.0.face_area(&form.1, f, 1e-9).unwrap())
        .fold(f64::INFINITY, f64::min);
    assert!(rel(least, 598.001_917) < 1e-6, "{least}");

    let to = Vec3::new(39.985, 14.999, 20.0);
    let line = PathSeg::Line { a: Vec3::new(0.0, 14.0, 20.0), b: to };
    let (split, _) = cut(vec![line, span([[39.985, 14.999], [39.99, 15.0], [39.995, 15.0]])]);
    assert_eq!((split.face_count(), split.edge_count()), (7, 16));
}

/// A closed 3D circle of radius 5 on a box's top, swept along the top's normal (the default):
/// the disc and the rest, the disc named inside the loop.
#[test]
fn a_closed_circle_cuts_a_disc_out_of_a_top() {
    let b = box_solid(Vec3::ZERO, Vec3::new(40.0, 30.0, 20.0)).unwrap();
    let top = b.face_within(Vec3::new(20.0, 15.0, 20.0), 1e-6).unwrap().unwrap();
    let circle = vec![PathSeg::Arc { a: Vec3::new(25.0, 15.0, 20.0), center: Vec3::new(20.0, 15.0, 20.0), axis: Vec3::Z, angle: TAU }];
    let tool = curves3d_tool(&b, &[top], vec![circle], None).unwrap();
    let (split, from) = split_faces_with_map(&b, &[top], &tool).unwrap();
    assert_eq!(split.face_count(), 7);
    let pieces: Vec<usize> = (0..split.face_count()).filter(|f| from.get(*f) == Some(&top)).collect();
    assert_eq!(pieces.len(), 2);
    let form = split.ops_body().unwrap();
    let mut a: Vec<(f64, usize)> = pieces.iter().map(|f| (form.0.face_area(&form.1, *f, 1e-9).unwrap(), *f)).collect();
    a.sort_by(|x, y| x.0.total_cmp(&y.0));
    assert!(rel(a[0].0, 25.0 * PI) < 1e-6 && rel(a[1].0, 1200.0 - 25.0 * PI) < 1e-6, "{a:?}");
    let sides = split_piece_sides(&split, &[a[0].1, a[1].1], &tool).unwrap();
    assert_eq!(sides.fields, vec![FieldKind::Loop]);
    assert_eq!(sides.sides, vec![vec![Some(true)], vec![Some(false)]], "the disc is inside the loop");
}

/// A closed 3D circle of radius 0.005 (under the 0.01 a loop used to be sampled to, which made it
/// one chord and no turn) on the top of a 0.04 × 0.03 × 0.02 box cuts a disc of 0.005² π out of
/// it, named inside the loop whichever way round the circle is drawn.
#[test]
fn a_small_closed_circle_is_inside_either_way_round() {
    let b = box_solid(Vec3::ZERO, Vec3::new(0.04, 0.03, 0.02)).unwrap();
    let top = b.face_within(Vec3::new(0.02, 0.015, 0.02), 1e-9).unwrap().unwrap();
    for angle in [TAU, -TAU] {
        let circle = vec![PathSeg::Arc { a: Vec3::new(0.025, 0.015, 0.02), center: Vec3::new(0.02, 0.015, 0.02), axis: Vec3::Z, angle }];
        let tool = curves3d_tool(&b, &[top], vec![circle], None).unwrap();
        let (split, from) = split_faces_with_map(&b, &[top], &tool).unwrap();
        let pieces: Vec<usize> = (0..split.face_count()).filter(|f| from.get(*f) == Some(&top)).collect();
        let form = split.ops_body().unwrap();
        let mut a: Vec<(f64, usize)> = pieces.iter().map(|f| (form.0.face_area(&form.1, *f, 1e-12).unwrap(), *f)).collect();
        a.sort_by(|x, y| x.0.total_cmp(&y.0));
        assert_eq!(a.len(), 2, "{angle}: {a:?}");
        assert!(rel(a[0].0, 0.005 * 0.005 * PI) < 1e-6, "{angle}: {a:?}");
        let sides = split_piece_sides(&split, &[a[0].1, a[1].1], &tool).unwrap();
        assert_eq!(sides.sides, vec![vec![Some(true)], vec![Some(false)]], "{angle}: the disc is inside the loop");
    }
}

/// A closed 3D loop (10, 5, 20), (30, 25, 20), (10, 25, 22), (30, 5, 22) swept along +Z: seen
/// along the sweep a bow tie crossing itself at (20, 15), its lobes the triangles of area
/// ½ · 20 · 10 = 100 above and below that point, turning opposite ways (the total turn is 0). The
/// 40 × 30 top splits into the two lobes and the rest, 1200 − 200 = 1000, and no piece is named
/// inside or outside the loop, since no one side of it is inside for both lobes.
#[test]
fn a_loop_crossing_itself_along_the_sweep_names_no_inside() {
    let b = box_solid(Vec3::ZERO, Vec3::new(40.0, 30.0, 20.0)).unwrap();
    let top = b.face_within(Vec3::new(20.0, 15.0, 20.0), 1e-6).unwrap().unwrap();
    let p = [Vec3::new(10.0, 5.0, 20.0), Vec3::new(30.0, 25.0, 20.0), Vec3::new(10.0, 25.0, 22.0), Vec3::new(30.0, 5.0, 22.0)];
    let bow: Vec<PathSeg> = (0..4).map(|i| PathSeg::Line { a: p[i], b: p[(i + 1) % 4] }).collect();
    let tool = curves3d_tool(&b, &[top], vec![bow], Some(Vec3::Z)).unwrap();
    let (split, from) = split_faces_with_map(&b, &[top], &tool).unwrap();
    let pieces: Vec<usize> = (0..split.face_count()).filter(|f| from.get(*f) == Some(&top)).collect();
    let form = split.ops_body().unwrap();
    let mut a: Vec<(f64, usize)> = pieces.iter().map(|f| (form.0.face_area(&form.1, *f, 1e-9).unwrap(), *f)).collect();
    a.sort_by(|x, y| x.0.total_cmp(&y.0));
    assert_eq!(a.len(), 3, "{a:?}");
    assert!(rel(a[0].0, 100.0) < 1e-6 && rel(a[1].0, 100.0) < 1e-6 && rel(a[2].0, 1000.0) < 1e-6, "{a:?}");
    let faces: Vec<usize> = a.iter().map(|x| x.1).collect();
    let sides = split_piece_sides(&split, &faces, &tool).unwrap();
    assert_eq!(sides.fields, vec![FieldKind::Loop]);
    assert_eq!(sides.sides, vec![vec![None], vec![None], vec![None]], "neither lobe is called inside");
}

/// A 3D line rising steeply over a box's top, from (20, 15, 20) to (20.01, 15, 30), swept along +Z:
/// its sheet is the plane y = 15, and its ends, run on until they have passed the top across the
/// sweep (not only 0.001 of that), halve the 40 × 30 top: 600 and 600.
#[test]
fn a_steep_line_runs_on_across_the_sweep() {
    let b = box_solid(Vec3::ZERO, Vec3::new(40.0, 30.0, 20.0)).unwrap();
    let top = b.face_within(Vec3::new(20.0, 15.0, 20.0), 1e-6).unwrap().unwrap();
    let steep = vec![PathSeg::Line { a: Vec3::new(20.0, 15.0, 20.0), b: Vec3::new(20.01, 15.0, 30.0) }];
    let tool = curves3d_tool(&b, &[top], vec![steep], Some(Vec3::Z)).unwrap();
    let (split, from) = split_faces_with_map(&b, &[top], &tool).unwrap();
    assert_eq!(split.face_count(), 7);
    let form = split.ops_body().unwrap();
    let a: Vec<f64> = (0..split.face_count()).filter(|f| from.get(*f) == Some(&top)).map(|f| form.0.face_area(&form.1, f, 1e-9).unwrap()).collect();
    assert_eq!(a.len(), 2, "{a:?}");
    assert!(a.iter().all(|x| rel(*x, 600.0) < 1e-6), "{a:?}");
}

/// An open clockwise quarter arc on a box's top (radius 5 about (20, 15), from (25, 15) to
/// (20, 10), turning -90° about +Z) is continued along its own travel: before its start toward +Y
/// to the edge at y = 30, after its end toward -X to the edge at x = 0. The piece holding the
/// corner (0, 30) is the rectangle 25 × 20 less the 5 × 5 corner the arc rounds, plus the
/// quarter disc: 500 − 25 + 25π/4; the other is the rest of 1200.
#[test]
fn a_clockwise_open_arc_runs_on_along_its_travel() {
    let b = box_solid(Vec3::ZERO, Vec3::new(40.0, 30.0, 20.0)).unwrap();
    let top = b.face_within(Vec3::new(20.0, 15.0, 20.0), 1e-6).unwrap().unwrap();
    let arc = vec![PathSeg::Arc { a: Vec3::new(25.0, 15.0, 20.0), center: Vec3::new(20.0, 15.0, 20.0), axis: Vec3::Z, angle: -FRAC_PI_2 }];
    let tool = curves3d_tool(&b, &[top], vec![arc], None).unwrap();
    let (split, from) = split_faces_with_map(&b, &[top], &tool).unwrap();
    assert_eq!(split.face_count(), 7);
    let form = split.ops_body().unwrap();
    let mut a: Vec<f64> =
        (0..split.face_count()).filter(|f| from.get(*f) == Some(&top)).map(|f| form.0.face_area(&form.1, f, 1e-9).unwrap()).collect();
    a.sort_by(f64::total_cmp);
    let corner = 475.0 + 25.0 * PI / 4.0;
    assert_eq!(a.len(), 2, "{a:?}");
    assert!(rel(a[0], corner) < 1e-6 && rel(a[1], 1200.0 - corner) < 1e-6, "{a:?} against {corner}");
}

/// A sweep lying in the face's tangent plane all along the curve is refused, and so is a curve
/// whose sheet misses the face; a zero direction is refused too.
#[test]
fn a_sweep_along_the_face_and_a_curve_that_misses_are_refused() {
    let b = box_solid(Vec3::ZERO, Vec3::new(40.0, 30.0, 20.0)).unwrap();
    let top = b.face_within(Vec3::new(20.0, 15.0, 20.0), 1e-6).unwrap().unwrap();
    let along_x = vec![PathSeg::Line { a: Vec3::new(5.0, 15.0, 20.0), b: Vec3::new(35.0, 15.0, 20.0) }];
    let e = curves3d_tool(&b, &[top], vec![along_x.clone()], Some(Vec3::Y)).unwrap_err().to_string();
    assert!(e.contains("tangent"), "{e}");
    let e = curves3d_tool(&b, &[top], vec![along_x.clone()], Some(Vec3::ZERO)).unwrap_err().to_string();
    assert!(e.contains("nonzero"), "{e}");
    // Along the line itself (here also along the top): refused as running along the face.
    let e = split_by(&b, &[top], vec![along_x], Some(Vec3::X)).unwrap_err().to_string();
    assert!(e.contains("tangent"), "{e}");
    // A line standing up through the top swept along itself: its sweep has no area.
    let upright = vec![PathSeg::Line { a: Vec3::new(20.0, 15.0, 10.0), b: Vec3::new(20.0, 15.0, 30.0) }];
    let e = split_by(&b, &[top], vec![upright], Some(Vec3::Z)).unwrap_err().to_string();
    assert!(e.contains("along the split direction"), "{e}");
    // Beside the sheet: it lies over no point of the face, so there is no normal to default to;
    // along +Z its sheet stands beside the face and misses it.
    let s = sheet();
    let beside = vec![PathSeg::Line { a: Vec3::new(30.0, 0.0, 0.0), b: Vec3::new(30.0, LENGTH, 0.0) }];
    let e = split_by(&s, &[0], vec![beside.clone()], None).unwrap_err().to_string();
    assert!(e.contains("give a direction"), "{e}");
    let e = split_by(&s, &[0], vec![beside], Some(Vec3::Z)).unwrap_err().to_string();
    assert!(e.contains("does not cross"), "{e}");
    assert!(curves3d_tool(&s, &[0], vec![], None).is_err());
    assert!(curves3d_tool(&s, &[0], vec![vec![]], None).is_err());
    let quarter = vec![PathSeg::Arc { a: Vec3::new(-20.0, 15.0, 0.0), center: Vec3::new(0.0, 15.0, -21.0), axis: Vec3::Y, angle: FRAC_PI_2 * 5.0 }];
    assert!(split_by(&s, &[0], vec![quarter], None).is_err(), "more than a turn");
}

/// A loop on the front of a cylinder of radius 40 and height 100: where the cylinder of radius
/// `r` about the x axis at mid height meets the front, as `n` lines short enough to lie on it.
fn loop_on_the_front(r: f64, n: usize) -> Vec<PathSeg> {
    let at = |i: usize| {
        let t = TAU * (i % n) as f64 / n as f64;
        let (y, z) = (r * t.det_cos(), r * t.det_sin());
        Vec3::new((1600.0 - y * y).sqrt(), y, 50.0 + z)
    };
    (0..n).map(|i| PathSeg::Line { a: at(i), b: at(i + 1) }).collect()
}

/// A closed curve lying on the front of a cylinder cuts one patch out of the side, not the same
/// one out of the back as well (#37175). The patch is the polygon's seen along x, each strip
/// stretched by 40 / sqrt(1600 − y²): ∫ 2 sqrt(15² − y²) · 40 / sqrt(1600 − y²) dy = 719.99 for
/// the circle, less under 0.2 % for the polygon. The tool left as it was made still cuts both.
#[test]
fn a_loop_on_the_front_of_a_cylinder_leaves_the_back_whole() {
    let b = cylinder(Vec3::ZERO, Vec3::Z, 40.0, 100.0).unwrap();
    let side = b.face_within(Vec3::new(40.0, 0.0, 50.0), 1e-6).unwrap().unwrap();
    let through = curves3d_tool(&b, &[side], vec![loop_on_the_front(15.0, 96)], Some(Vec3::X)).unwrap();
    let held = curves3d_on_faces(&b, &[side], &through).unwrap().unwrap();
    let SplitTool::Curves3d { wires } = &held else { panic!("a 3D curve tool") };
    let [lo, hi] = wires[0].span.unwrap();
    // The far side is nearest behind the loop's widest points, 2 sqrt(1600 − 225) away.
    assert!((lo + (1600.0f64 - 225.0).sqrt()).abs() < 1e-6 && hi == f64::INFINITY, "{lo} {hi}");

    let patches = |tool: &SplitTool| {
        let (split, from) = split_faces_with_map(&b, &[side], tool).unwrap();
        let pieces: Vec<usize> = (0..split.face_count()).filter(|f| from.get(*f) == Some(&side)).collect();
        let form = split.ops_body().unwrap();
        let mut a: Vec<(f64, usize)> = pieces.iter().map(|f| (form.0.face_area(&form.1, *f, 1e-9).unwrap(), *f)).collect();
        a.sort_by(|x, y| x.0.total_cmp(&y.0));
        let faces: Vec<usize> = a.iter().map(|x| x.1).collect();
        let sides = split_piece_sides(&split, &faces, tool).unwrap().sides;
        (a.iter().map(|x| x.0).collect::<Vec<_>>(), sides, split)
    };
    let (areas, _, _) = patches(&through);
    assert_eq!(areas.len(), 3, "swept through, the back is cut too: {areas:?}");
    let (areas, sides, split) = patches(&held);
    assert_eq!(areas.len(), 2, "{areas:?}");
    assert!(areas[0] < 719.99 && areas[0] > 719.99 * 0.998, "{areas:?}");
    assert!(rel(areas[0] + areas[1], 80.0 * PI * 100.0) < 1e-6, "{areas:?}");
    assert_eq!(sides, vec![vec![Some(true)], vec![Some(false)]], "the patch is inside the loop, the rest outside");
    assert!(split.face_within(Vec3::new(-40.0, 0.0, 50.0), 1e-6).unwrap() == split.face_within(Vec3::new(-40.0, 0.0, 5.0), 1e-6).unwrap());
}

/// Only a closed curve on the faces that its sweep meets again gets a span: a circle on a flat
/// top, an open line along the front of a cylinder and a loop held off it are swept as before.
#[test]
fn a_curve_that_needs_no_span_keeps_its_whole_sweep() {
    let spanned =
        |b: &Body, f: usize, w: Vec<PathSeg>| curves3d_on_faces(b, &[f], &curves3d_tool(b, &[f], vec![w], Some(Vec3::X)).unwrap()).unwrap().is_some();
    let b = box_solid(Vec3::ZERO, Vec3::new(40.0, 30.0, 20.0)).unwrap();
    let end = b.face_within(Vec3::new(40.0, 15.0, 10.0), 1e-6).unwrap().unwrap();
    let circle = vec![PathSeg::Arc { a: Vec3::new(40.0, 20.0, 10.0), center: Vec3::new(40.0, 15.0, 10.0), axis: Vec3::X, angle: TAU }];
    assert!(!spanned(&b, end, circle));
    let c = cylinder(Vec3::ZERO, Vec3::Z, 40.0, 100.0).unwrap();
    let side = c.face_within(Vec3::new(40.0, 0.0, 50.0), 1e-6).unwrap().unwrap();
    let line = vec![PathSeg::Line { a: Vec3::new(40.0, 0.0, 10.0), b: Vec3::new(40.0, 0.0, 90.0) }];
    assert!(!spanned(&c, side, line));
    let off = vec![PathSeg::Arc { a: Vec3::new(45.0, 20.0, 50.0), center: Vec3::new(45.0, 0.0, 50.0), axis: Vec3::X, angle: TAU }];
    assert!(!spanned(&c, side, off));
    // Corners on the cylinder, chords through it: no curve on the face, though its ends are.
    let x = 79.0f64.sqrt();
    let corners = [[40.0, 0.0, 20.0], [x, 39.0, 20.0], [x, 39.0, 80.0], [x, -39.0, 80.0], [x, -39.0, 20.0]].map(|[x, y, z]| Vec3::new(x, y, z));
    let chords = (0..5).map(|i| PathSeg::Line { a: corners[i], b: corners[(i + 1) % 5] }).collect();
    assert!(!spanned(&c, side, chords));
    // Two rulings joined by arcs lie on it all the way round.
    let arc = |a: [f64; 3], z: f64, axis: Vec3| PathSeg::Arc {
        a: Vec3::new(a[0], a[1], a[2]),
        center: Vec3::new(0.0, 0.0, z),
        axis,
        angle: 2.0 * 0.6f64.det_asin(),
    };
    let ruling = |y: f64, a: f64, b: f64| PathSeg::Line { a: Vec3::new(32.0, y, a), b: Vec3::new(32.0, y, b) };
    let strip =
        vec![arc([32.0, -24.0, 20.0], 20.0, Vec3::Z), ruling(24.0, 20.0, 80.0), arc([32.0, 24.0, 80.0], 80.0, -Vec3::Z), ruling(-24.0, 80.0, 20.0)];
    assert!(spanned(&c, side, strip));
}

/// The circle along the top of a ring (major radius 30, minor 10) goes round it: cut only where it
/// lies, the ring's side still divides (at the curve and the face's own seam), and the bottom,
/// which the whole sweep cuts too, is left whole. The pieces add up to 4π² · 30 · 10.
#[test]
fn a_loop_round_a_ring_is_cut_along_its_top_only() {
    let b = torus(Vec3::ZERO, 30.0, 10.0).unwrap();
    assert_eq!(b.face_count(), 1);
    let top = vec![PathSeg::Arc { a: Vec3::new(30.0, 0.0, 10.0), center: Vec3::new(0.0, 0.0, 10.0), axis: Vec3::Z, angle: TAU }];
    let through = curves3d_tool(&b, &[0], vec![top], None).unwrap();
    let on = curves3d_on_faces(&b, &[0], &through).unwrap().unwrap();
    let (all, one) = (split_faces(&b, &[0], &through).unwrap(), split_faces(&b, &[0], &on).unwrap());
    assert!(one.face_count() > 1 && one.face_count() < all.face_count(), "{} and {}", one.face_count(), all.face_count());
    for s in [&all, &one] {
        assert!(rel(areas(s).iter().sum(), 4.0 * PI * PI * 300.0) < 1e-6, "{:?}", areas(s));
    }
}

/// A sheet of radius 10 and height 40 about the z axis, from 0 to `turn` degrees.
fn wall(turn: f64) -> Body {
    let arc = Seg2::Arc { center: Vec2::new(0.0, 0.0), radius: 10.0, start: 0.0, sweep: turn.to_radians() };
    extrude_sheet(&Plane::XY, &[vec![arc]], 0.0, 40.0).unwrap()
}

/// The point of that sheet `degrees` round, at height `z`.
fn on_wall(degrees: f64, z: f64) -> Vec3 {
    let t = degrees.to_radians();
    Vec3::new(10.0 * t.det_cos(), 10.0 * t.det_sin(), z)
}

/// A line 60 degrees round a wall, from z = 10 to 30, cuts the wall along itself and on to both rims,
/// not on the far side at 240 degrees (#40052): 10 · π/3 · 40 = 418.879 mm² and the rest. The
/// smaller piece is on the line's left whatever the wall's turn, also where the other one comes
/// round behind the line. The tool left as it was made cuts the far side of a 270 degree wall too.
#[test]
fn a_line_along_a_wall_leaves_the_far_side_whole() {
    let line = vec![PathSeg::Line { a: on_wall(60.0, 10.0), b: on_wall(60.0, 30.0) }];
    let near = 10.0 * PI / 3.0 * 40.0;
    for turn in [200.0, 270.0, 330.0] {
        let b = wall(turn);
        assert_eq!(b.face_count(), 1);
        let through = curves3d_tool(&b, &[0], vec![line.clone()], None).unwrap();
        assert!(curves3d_on_faces(&b, &[0], &through).unwrap().is_none(), "an open line is no loop");
        let held = open_curves3d_on_faces(&b, &[0], &through);
        // Up to 240 degrees round, there is no far side for the sweep to meet.
        if turn < 240.0 {
            assert!(held.unwrap().is_none());
            continue;
        }
        let held = held.unwrap().unwrap();
        assert_eq!(split_faces(&b, &[0], &through).unwrap().face_count(), 3);
        let split = split_faces(&b, &[0], &held).unwrap();
        let a = areas(&split);
        assert_eq!(a.len(), 2, "{turn}: {a:?}");
        assert!(rel(a[0], near) < 1e-6 && rel(a[1], 400.0 * f64::to_radians(turn) - near) < 1e-6, "{turn}: {a:?}");
        let at = |degrees: f64| split.face_within(on_wall(degrees, 20.0), 1e-6).unwrap().unwrap();
        let sides = split_piece_sides(&split, &[at(30.0), at(250.0)], &held).unwrap().sides;
        // Swept outwards and drawn upwards, the line has the smaller angles on its left.
        assert_eq!(sides, vec![vec![Some(true)], vec![Some(false)]], "{turn}");
    }
}

/// On a whole cylinder the line cuts where it lies and nowhere else: no edge at 240 degrees.
#[test]
fn a_line_along_a_whole_cylinder_leaves_the_back_whole() {
    let b = cylinder(Vec3::ZERO, Vec3::Z, 10.0, 40.0).unwrap();
    let side = b.face_within(on_wall(180.0, 20.0), 1e-6).unwrap().unwrap();
    let line = vec![PathSeg::Line { a: on_wall(60.0, 10.0), b: on_wall(60.0, 30.0) }];
    let through = curves3d_tool(&b, &[side], vec![line], None).unwrap();
    let held = open_curves3d_on_faces(&b, &[side], &through).unwrap().unwrap();
    let face = |s: &Body, degrees: f64| s.face_within(on_wall(degrees, 20.0), 1e-6).unwrap().unwrap();
    let all = split_faces(&b, &[side], &through).unwrap();
    assert_ne!(face(&all, 235.0), face(&all, 245.0), "swept through, the back is cut");
    let one = split_faces(&b, &[side], &held).unwrap();
    assert_eq!(face(&one, 235.0), face(&one, 245.0));
    assert_ne!(face(&one, 59.0), face(&one, 61.0));
    assert!(rel(areas(&one).iter().sum(), 2.0 * PI * 10.0 * 40.0 + 2.0 * PI * 100.0) < 1e-9);
}

/// A curve keeps its whole sweep where the wall has no far side, and where its continuation leaves
/// the wall before the edge: an arc round it that ends inside it.
#[test]
fn an_open_curve_with_no_far_side_or_leaving_the_wall_keeps_its_whole_sweep() {
    let held = |b: &Body, w: Vec<PathSeg>| {
        let tool = curves3d_tool(b, &[0], vec![w], None).unwrap();
        open_curves3d_on_faces(b, &[0], &tool).unwrap().is_some()
    };
    let line = vec![PathSeg::Line { a: on_wall(60.0, 10.0), b: on_wall(60.0, 30.0) }];
    assert!(!held(&wall(120.0), line));
    let arc = vec![PathSeg::Arc { a: on_wall(40.0, 20.0), center: Vec3::new(0.0, 0.0, 20.0), axis: Vec3::Z, angle: FRAC_PI_2 / 2.0 }];
    assert!(!held(&wall(270.0), arc));
}

/// A cone's sheet about the z axis, from 0 to `turn` degrees: radius `a` at the bottom, `b` at the
/// height `h`; and the point of it `degrees` round, at the share `up` of its height.
fn cone_wall([a, b, h]: [f64; 3], turn: f64) -> Body {
    let up = Plane::new(Vec3::ZERO, Vec3::X, Vec3::Z).unwrap();
    let side = Seg2::Line { a: Vec2::new(a, 0.0), b: Vec2::new(b, h) };
    let s = revolve_sheet(&up, &[vec![side]], Vec2::ZERO, Vec2::Y, 0.0, turn.to_radians()).unwrap();
    assert_eq!(s.face_count(), 1);
    s
}

fn on_cone([a, b, h]: [f64; 3], degrees: f64, up: f64) -> Vec3 {
    let (t, r) = (degrees.to_radians(), a + (b - a) * up);
    Vec3::new(r * t.det_cos(), r * t.det_sin(), h * up)
}

/// The faces of `b` split by `wires`, held to where they lie, smallest first; `None` where no
/// curve is held.
fn held_areas(b: &Body, faces: &[usize], wires: Vec<Vec<PathSeg>>) -> Option<Vec<f64>> {
    let through = curves3d_tool(b, faces, wires, None).unwrap();
    let held = open_curves3d_on_faces(b, faces, &through).unwrap()?;
    // A picked face that only the whole sweep met is left whole.
    Some(areas(&split_faces_where_crossed(b, faces, &held).unwrap().0))
}

fn assert_areas(got: &[f64], mut want: Vec<f64>, what: &str) {
    want.sort_by(f64::total_cmp);
    assert!(got.len() == want.len() && got.iter().zip(&want).all(|(g, w)| rel(*g, *w) < 1e-6), "{what}: {got:?} against {want:?}");
}

/// A line along a cone cuts it along itself and on to both rims, and leaves the far side whole
/// (#40531). A cone of radii a and b and height h, turned t degrees, has the area
/// (a + b) · sqrt(h² + (a − b)²) · π · t/360, and the line at 60 degrees takes 60/t of it. From
/// most of these no normal of the face meets the far side: the issue's cone, one that widens
/// upwards, one at 45 degrees and a flatter one. The third is tall and leans over 30 degrees: past
/// its small rim the far side is nearer than half its distance from the face.
#[test]
fn a_line_along_a_cone_leaves_the_far_side_whole() {
    let issue = [32.722_217_409_529_39, 16.420_977_911_238_943, 24.847_152_421_900_212];
    for shape in [issue, [35.45, 41.2, 20.65], [40.0, 5.0, 50.0], [15.0, 40.0, 25.0], [12.0, 40.0, 10.0], [20.0, 18.0, 40.0]] {
        for turn in [300.0, 360.0] {
            let b = cone_wall(shape, turn);
            let whole = (shape[0] + shape[1]) * (shape[2] * shape[2] + (shape[0] - shape[1]) * (shape[0] - shape[1])).sqrt() * PI * turn / 360.0;
            assert_areas(&areas(&b), vec![whole], "the cone itself");
            // The sheet may turn either way from its seam.
            let backwards = turn < 360.0 && b.face_within(on_cone(shape, 330.0, 0.5), 1e-6).unwrap().is_some();
            let way = if backwards { -1.0 } else { 1.0 };
            let line = vec![PathSeg::Line { a: on_cone(shape, 60.0 * way, 0.2), b: on_cone(shape, 60.0 * way, 0.7) }];
            let through = curves3d_tool(&b, &[0], vec![line.clone()], None).unwrap();
            assert_eq!(split_faces(&b, &[0], &through).unwrap().face_count(), 3, "swept through, the far side is cut: {shape:?}");
            let got = held_areas(&b, &[0], vec![line]).unwrap_or_default();
            assert_areas(&got, vec![whole * 60.0 / turn, whole * (1.0 - 60.0 / turn)], &format!("{shape:?} {turn}"));
        }
    }
}

/// Where the line's cut and the far side's meet at a vertex of the face, a cone's tip, the line cuts
/// up to the tip only: 60 degrees of the cone's π · 20 · sqrt(20² + 30²).
#[test]
fn a_line_to_a_cones_tip_leaves_the_far_side_whole() {
    let shape = [20.0, 0.0, 30.0];
    let b = cone_wall(shape, 360.0);
    let whole = PI * 20.0 * 1300f64.sqrt();
    assert_areas(&areas(&b), vec![whole], "the cone itself");
    let line = vec![PathSeg::Line { a: on_cone(shape, 60.0, 0.2), b: on_cone(shape, 60.0, 0.7) }];
    let got = held_areas(&b, &[0], vec![line]).unwrap_or_default();
    assert_areas(&got, vec![whole / 6.0, whole * 5.0 / 6.0], "to the tip");
}

/// Several lines in one split each cut where they lie: at 60 and 100 degrees, and at 60 and 240,
/// where each lies on the other's far side. 400 mm² a radian.
#[test]
fn several_lines_on_a_wall_each_cut_their_own_side() {
    let b = wall(330.0);
    let line = |degrees: f64| vec![PathSeg::Line { a: on_wall(degrees, 10.0), b: on_wall(degrees, 30.0) }];
    for (at, pieces) in [([60.0, 100.0], [60.0, 40.0, 230.0]), ([60.0, 240.0], [60.0, 180.0, 90.0])] {
        let got = held_areas(&b, &[0], at.map(line).to_vec()).unwrap_or_default();
        assert_areas(&got, pieces.map(|d| 400.0 * f64::to_radians(d)).to_vec(), &format!("{at:?}"));
    }
}

/// A line across two picked faces, a wall split at half its height, cuts both, and neither on the
/// far side.
#[test]
fn a_line_across_two_faces_leaves_their_far_sides_whole() {
    let level = Plane::new(Vec3::new(0.0, 0.0, 20.0), Vec3::X, Vec3::Y).unwrap();
    let b = split_faces(&wall(270.0), &[0], &SplitTool::Plane(level)).unwrap();
    assert_eq!(b.face_count(), 2);
    let line = vec![PathSeg::Line { a: on_wall(60.0, 10.0), b: on_wall(60.0, 30.0) }];
    let got = held_areas(&b, &[0, 1], vec![line]).unwrap_or_default();
    let (near, rest) = (200.0 * PI / 3.0, 200.0 * PI * 7.0 / 6.0);
    assert_areas(&got, vec![near, near, rest, rest], "both halves");
}

/// An S of flat walls 12 mm apart joined by half circles, 40 mm high: a line up the middle one
/// meets the outer two at the same distance on both sides, and cuts neither.
#[test]
fn a_line_between_two_walls_as_far_on_both_sides_cuts_neither() {
    let line = |a: [f64; 2], b: [f64; 2]| Seg2::Line { a: Vec2::new(a[0], a[1]), b: Vec2::new(b[0], b[1]) };
    let chain = vec![
        line([-12.0, 4.0], [-12.0, -4.0]),
        Seg2::Arc { center: Vec2::new(-6.0, -4.0), radius: 6.0, start: PI, sweep: PI },
        line([0.0, -4.0], [0.0, 4.0]),
        Seg2::Arc { center: Vec2::new(6.0, 4.0), radius: 6.0, start: PI, sweep: -PI },
        line([12.0, 4.0], [12.0, -4.0]),
    ];
    let b = extrude_sheet(&Plane::XY, &[chain], 0.0, 40.0).unwrap();
    assert_eq!(b.face_count(), 5);
    let flats: Vec<usize> = [-12.0, 0.0, 12.0].iter().map(|x| b.face_within(Vec3::new(*x, 1.0, 20.0), 1e-6).unwrap().unwrap()).collect();
    let up = vec![PathSeg::Line { a: Vec3::new(0.0, 0.0, 10.0), b: Vec3::new(0.0, 0.0, 30.0) }];
    let through = curves3d_tool(&b, &flats, vec![up.clone()], None).unwrap();
    assert_eq!(split_faces(&b, &flats, &through).unwrap().face_count(), 8);
    let SplitTool::Curves3d { wires } = open_curves3d_on_faces(&b, &flats, &through).unwrap().unwrap() else { panic!("a 3D curve tool") };
    let [low, high] = wires[0].span.unwrap();
    assert!((low + 6.0).abs() < 1e-9 && (high - 6.0).abs() < 1e-9, "{low} {high}");
    let half = 6.0 * PI * 40.0;
    assert_areas(&held_areas(&b, &flats, vec![up]).unwrap(), vec![160.0, 160.0, 320.0, 320.0, half, half], "the S");
}

/// A wall bent as a cubic spline into a C: a line up its lower arm leaves the upper arm, which the
/// line's sweep meets, whole. The pieces are the spline's lengths, by Simpson's rule, times 40.
#[test]
fn a_line_on_a_spline_wall_leaves_the_other_arm_whole() {
    let p = [[10.0, -8.0], [-20.0, -12.0], [-20.0, 12.0], [10.0, 8.0]];
    let v = |i: usize| Vec2::new(p[i][0], p[i][1]);
    let b = extrude_sheet(&Plane::XY, &[vec![Seg2::Cubic { p0: v(0), p1: v(1), p2: v(2), p3: v(3) }]], 0.0, 40.0).unwrap();
    assert_eq!(b.face_count(), 1);
    let at = |t: f64, k: usize| {
        let u = 1.0 - t;
        u * u * u * p[0][k] + 3.0 * u * u * t * p[1][k] + 3.0 * u * t * t * p[2][k] + t * t * t * p[3][k]
    };
    let speed = |t: f64| {
        let u = 1.0 - t;
        let d = |k: usize| 3.0 * (u * u * (p[1][k] - p[0][k]) + 2.0 * u * t * (p[2][k] - p[1][k]) + t * t * (p[3][k] - p[2][k]));
        (d(0) * d(0) + d(1) * d(1)).sqrt()
    };
    let length = |from: f64, to: f64| {
        let step = (to - from) / 2000.0;
        let term = |i: u32| {
            speed(from + step * f64::from(i))
                * if i == 0 || i == 2000 {
                    1.0
                } else if i % 2 == 1 {
                    4.0
                } else {
                    2.0
                }
        };
        (0..=2000).map(term).sum::<f64>() * step / 3.0
    };
    let t = 0.15;
    let line = vec![PathSeg::Line { a: Vec3::new(at(t, 0), at(t, 1), 10.0), b: Vec3::new(at(t, 0), at(t, 1), 30.0) }];
    let through = curves3d_tool(&b, &[0], vec![line.clone()], None).unwrap();
    assert_eq!(split_faces(&b, &[0], &through).unwrap().face_count(), 3, "swept through, the other arm is cut");
    let got = held_areas(&b, &[0], vec![line]).unwrap_or_default();
    assert_areas(&got, vec![40.0 * length(0.0, t), 40.0 * length(t, 1.0)], "the C");
}
/// Throwaway for #40531: random walls and curves, split by the rule of #40158 (0) and two others.
#[test]
fn try_40531_random_walls() {
    let mut seed = 40531u64;
    let mut rnd = |lo: f64, hi: f64| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        lo + (hi - lo) * ((seed >> 11) as f64 / (1u64 << 53) as f64)
    };
    let mut tally: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let mut spent = [0.0f64; 2];
    for (kind, count) in [
        ("issue", 1),
        ("second", 1),
        ("gentle", 40),
        ("cone", 300),
        ("near45", 100),
        ("steep", 60),
        ("part", 120),
        ("cylinder", 100),
        ("round", 60),
        ("sphere", 100),
        ("tip", 60),
        ("pole", 40),
        ("ball", 20),
    ] {
        for i in 0..count {
            let h = if kind == "issue" {
                24.847152421900212
            } else if kind == "second" {
                20.65
            } else if kind == "gentle" {
                rnd(30.0, 45.0)
            } else {
                rnd(8.0, 45.0)
            };
            let (mut a, mut b) = (rnd(5.0, 45.0), rnd(5.0, 45.0));
            match kind {
                "issue" => (a, b) = (32.72221740952939, 16.420977911238943),
                "second" => (a, b) = (35.45, 41.2),
                "gentle" => b = a + (h * 0.05f64).min(0.3 * a) * rnd(-1.0, 1.0),
                "near45" => b = a + h * rnd(0.85, 1.18),
                "steep" => b = a + h * rnd(1.2, 3.0),
                "cylinder" => b = a,
                "tip" => b = 0.0,
                _ => {}
            }
            let turn = if kind == "part" { rnd(1.1 * PI, 1.95 * PI) } else { TAU };
            let at = rnd(0.1, 0.9) * turn;
            let sphere = matches!(kind, "sphere" | "pole" | "ball");
            let rad = a;
            let (mut t0, mut t1) = (rnd(-1.2, -0.1), rnd(0.1, 1.2));
            if matches!(kind, "pole" | "ball") {
                t1 = FRAC_PI_2;
            }
            if kind == "ball" {
                t0 = -FRAC_PI_2;
            }
            let profile = if sphere {
                Seg2::Arc { center: Vec2::ZERO, radius: rad, start: t0, sweep: t1 - t0 }
            } else {
                Seg2::Line { a: Vec2::new(a, 0.0), b: Vec2::new(b, h) }
            };
            let up = Plane::new(Vec3::ZERO, Vec3::X, Vec3::Z).unwrap();
            let Ok(body) = revolve_sheet(&up, &[vec![profile]], Vec2::ZERO, Vec2::Y, 0.0, turn) else {
                *tally.entry(format!("{kind}: not built")).or_default() += 1;
                continue;
            };
            // The way the sheet turns, read off its own shape.
            let on = |s: f64, g: f64| {
                let (r, z) = if sphere { (rad * g.det_cos(), rad * g.det_sin()) } else { (a + (b - a) * g, h * g) };
                Vec3::new(r * (s * at).det_cos(), r * (s * at).det_sin(), z)
            };
            let mid = if sphere { 0.5 * (t0 + t1) } else { 0.5 };
            // Just past the seam on the side a part turn covers.
            let r = if sphere { rad * mid.det_cos() } else { 0.5 * (a + b) };
            let z = if sphere { rad * mid.det_sin() } else { 0.5 * h };
            let near = |t: f64| body.face_within(Vec3::new(r * t.det_cos(), r * t.det_sin(), z), 1e-6).ok().flatten().is_some();
            assert!(near(0.05) || near(-0.05), "{kind} {i}: the wall is not where the test thinks");
            let s = if near(0.05) { 1.0 } else { -1.0 };
            let (g0, g1) = if sphere { (t0, t1) } else { (rnd(0.05, 0.4), rnd(0.6, 0.95)) };
            let wire = if sphere {
                // A meridian from rim to rim.
                let axis = Vec3::new((s * at).det_sin(), -(s * at).det_cos(), 0.0);
                PathSeg::Arc { a: on(s, g0), center: Vec3::ZERO, axis, angle: g1 - g0 }
            } else if kind == "round" {
                let p = on(s, g0);
                PathSeg::Arc { a: p, center: Vec3::new(0.0, 0.0, p.z), axis: Vec3::Z, angle: rnd(0.3, 1.5) }
            } else {
                PathSeg::Line { a: on(s, g0), b: on(s, g1) }
            };
            for g in [g0, 0.5 * (g0 + g1), g1] {
                assert!(body.face_within(on(s, g), 1e-6).unwrap().is_some(), "{kind} {i}: the line is not on the wall");
            }
            let area: f64 = areas(&body).iter().sum();
            let share = at / turn;
            let mut want = [area * share, area * (1.0 - share)];
            want.sort_by(f64::total_cmp);
            let wire_end = wire.along(1.0).map(|(p, _)| p);
            let through = match curves3d_tool(&body, &[0], vec![vec![wire]], None) {
                Ok(t) => t,
                Err(e) => {
                    *tally.entry(format!("{kind}: no tool: {e}")).or_default() += 1;
                    continue;
                }
            };
            if kind != "round" {
                let end = wire_end.unwrap();
                assert!((end - on(s, g1)).len() < 1e-6, "{kind} {i}: the curve does not end on the wall");
            }
            let mut got: Vec<(String, Vec<f64>)> = Vec::new();
            for rule in 0..2u8 {
                crate::splitface::RULE.with(|r| r.set(Some(rule)));
                let start = std::time::Instant::now();
                let held = open_curves3d_on_faces(&body, &[0], &through);
                spent[usize::from(rule)] += start.elapsed().as_secs_f64();
                let (how, made) = match held {
                    Ok(Some(t)) => match split_faces(&body, &[0], &t) {
                        Ok(b) => ("held", Ok(b)),
                        Err(_) => ("fell back", split_faces(&body, &[0], &through)),
                    },
                    Ok(None) => ("whole", split_faces(&body, &[0], &through)),
                    Err(_) => ("error", split_faces(&body, &[0], &through)),
                };
                let why = made.as_ref().err().map(|e| format!(" ({e})")).unwrap_or_default();
                // The same sides, told #40158's way and at the edges.
                if let (1, "held", Ok(b), Ok(Some(tool))) = (rule, how, &made, &open_curves3d_on_faces(&body, &[0], &through)) {
                    let all: Vec<usize> = (0..b.face_count()).collect();
                    let sides = |r| {
                        crate::splitface::RULE.with(|x| x.set(Some(r)));
                        split_piece_sides(b, &all, tool).unwrap().sides
                    };
                    let (was, now) = (sides(0), sides(1));
                    *tally.entry(format!("SIDES {kind} same {}", was == now)).or_default() += 1;
                    if was != now {
                        println!("CHANGED sides {kind} {i}: {was:?} {now:?}");
                    }
                }
                let a = made.map(|b| areas(&b)).unwrap_or_default();
                let right = a.len() == 2 && rel(a[0], want[0]) < 1e-6 && rel(a[1], want[1]) < 1e-6;
                got.push((format!("{how} {}{why} {}", a.len(), if right { "right" } else { "-" }), a));
            }
            crate::splitface::RULE.with(|r| r.set(None));
            // The probe stands only where rule 0 does as #40158 did in the app.
            match kind {
                "issue" | "second" => assert!(got[0].0.starts_with("whole 3"), "{kind}: {got:?}"),
                "gentle" | "cylinder" => assert!(got[0].0 == "held 2 right", "{kind} {i} a {a} b {b} h {h}: {got:?} want {want:?}"),
                _ => {}
            }
            let key = format!("{kind}: 0 {} | 1 {}", got[0].0, got[1].0);
            // Where rule 0 was right, the others must give the same areas.
            for k in 1..2 {
                let same = got[k].1.len() == got[0].1.len() && got[k].1.iter().zip(&got[0].1).all(|(x, y)| rel(*x, *y) < 1e-6);
                if got[0].0.contains("right") && !same {
                    println!("CHANGED {kind} {i} rule {k}: {:?} {:?}", got[0], got[k]);
                }
            }
            if kind != "round" && (!got[1].0.contains("right")) {
                let half = ((a - b).abs() / h).det_atan2(1.0).to_degrees();
                let round = |a: &[f64]| a.iter().map(|x| (x * 1e3).round() / 1e3).collect::<Vec<f64>>();
                println!(
                    "LEFT {kind} {i}: a {a:.3} b {b:.3} h {h:.3} half angle {half:.2} areas {:?} want {want:?} at {:.1} turn {:.1} t {t0:.2} {t1:.2} {key}",
                    round(&got[1].1),
                    at.to_degrees(),
                    turn.to_degrees()
                );
            }
            *tally.entry(key).or_default() += 1;
        }
    }
    println!("SPENT {spent:?}");
    for (k, n) in &tally {
        println!("TALLY {n:4} {k}");
    }
}

/// Throwaway: several lines in one split of a random cone or cylinder, some opposite each other,
/// against the closed form; and a line beside an arc that ends inside, against #40158.
#[test]
fn try_40531_several() {
    let mut seed = 77u64;
    let mut rnd = |lo: f64, hi: f64| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        lo + (hi - lo) * ((seed >> 11) as f64 / (1u64 << 53) as f64)
    };
    let mut tally: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for i in 0..200 {
        let a = rnd(5.0, 45.0);
        let b = if i % 4 == 0 { a } else { rnd(5.0, 45.0) };
        let shape = [a, b, rnd(8.0, 45.0)];
        let body = cone_wall(shape, 360.0);
        let whole = areas(&body)[0];
        let n = 2 + i % 5;
        let mut at: Vec<f64> = (0..n).map(|_| rnd(5.0, 355.0)).collect();
        if i % 2 == 0 {
            at[1] = if at[0] < 175.0 {
                at[0] + 180.0
            } else if at[0] > 185.0 {
                at[0] - 180.0
            } else {
                20.0
            };
        }
        let wires: Vec<Vec<PathSeg>> = at.iter().map(|d| vec![PathSeg::Line { a: on_cone(shape, *d, 0.2), b: on_cone(shape, *d, 0.7) }]).collect();
        let mut ends = at.clone();
        ends.extend([0.0, 360.0]);
        ends.sort_by(f64::total_cmp);
        if ends.windows(2).any(|w| w[1] - w[0] < 1.0) {
            continue;
        }
        let mut want: Vec<f64> = ends.windows(2).map(|w| whole * (w[1] - w[0]) / 360.0).collect();
        want.sort_by(f64::total_cmp);
        let got = held_areas(&body, &[0], wires).unwrap_or_default();
        let right = got.len() == want.len() && got.iter().zip(&want).all(|(g, w)| rel(*g, *w) < 1e-6);
        *tally.entry(format!("several lines, opposite {}: right {right}", i % 2 == 0)).or_default() += 1;
        if !right {
            println!("CHANGED several {i} {shape:?} {at:?}: {got:?} want {want:?}");
        }
    }
    for i in 0..40 {
        let b = wall(rnd(200.0, 350.0));
        let (d, start) = (rnd(5.0, 60.0), rnd(70.0, 120.0));
        let z = rnd(5.0, 35.0);
        let wires = vec![
            vec![PathSeg::Line { a: on_wall(d, 10.0), b: on_wall(d, 30.0) }],
            vec![PathSeg::Arc { a: on_wall(start, z), center: Vec3::new(0.0, 0.0, z), axis: Vec3::Z, angle: rnd(0.2, 1.0) }],
        ];
        let through = curves3d_tool(&b, &[0], wires, None).unwrap();
        let by = |rule: Option<u8>| {
            crate::splitface::RULE.with(|r| r.set(rule));
            let held = open_curves3d_on_faces(&b, &[0], &through).unwrap();
            crate::splitface::RULE.with(|r| r.set(None));
            areas(&split_faces(&b, &[0], held.as_ref().unwrap_or(&through)).unwrap())
        };
        let (was, now) = (by(Some(0)), by(None));
        let same = was.len() == now.len() && was.iter().zip(&now).all(|(a, b)| rel(*a, *b) < 1e-6);
        *tally.entry(format!("line and arc: as #40158 {same}")).or_default() += 1;
        if !same {
            println!("CHANGED line and arc {i}: {was:?} {now:?}");
        }
    }
    for (k, n) in &tally {
        println!("TALLY {n:4} {k}");
    }
}
