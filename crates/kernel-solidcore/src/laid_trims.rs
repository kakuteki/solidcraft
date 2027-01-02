//! The straight edges of the faces beside a blend's edge, their trims laid on them again, for a blend
//! that only their width is in the way of (#46356).
//!
//! Where a cut ends an edge on an imported edge that lies off its face, the new edge's trims on its two
//! faces end on that edge's two trims, which are as far apart as it lies off. The gap is along the new
//! edge's own line: one trim runs further along it than the other. But a trim is held to its edge at
//! the same parameter, so the edge is made as wide as that gap (solidcore's `keep_trim_covered`) from
//! one end to the other, and the vertex at its other end with it, where nothing is apart. A blend that
//! starts there takes two points nearer than that for one: a blend smaller than the gap is refused, or
//! comes to nothing.
//!
//! Drawn again from the edge's line, each trim ends where the edge does and the edge needs no width.
//! The gap is then between two trims at the far vertex, which is as wide already.

use std::collections::{BTreeMap, BTreeSet};

use solidcore_record::Vec3;
use solidcore_record::brep::{Brep, Curve, Curve2, Edge, Face, Loop, Surface};
use solidcraft_geom::prelude::*;

use crate::body::Body;
use crate::surfaces::uv_line;

/// A straight edge's trims as its line draws them on the flat faces beside it.
struct Laid {
    /// Each use's trim at the edge's start and end, in the order of the edge's uses.
    trims: Vec<[[f64; 2]; 2]>,
    /// How far the edge lies off those faces.
    off: f64,
}

/// `body` with the straight edges of the flat faces beside the edges `picked` laid on those faces again
/// (module docs), each as wide as it lies off them and no less than the body's tolerance, and the
/// vertices they end at no wider than the edges there need. Its faces, edges and vertices are `body`'s,
/// one for one, and no edge or vertex gets wider.
///
/// `None` where no end of `picked` is wider than the body's tolerance, where no edge gets narrower, and
/// where the record's check ([`solidcore_ops::record_check::agreement`], Check Body's) refuses it.
pub(crate) fn laid_beside(body: &Body, picked: &[usize]) -> Option<Body> {
    let record = body.record();
    let picked: Vec<&Edge> = picked.iter().filter_map(|&e| record.edges.get(e)).collect();
    let wide = |&v: &u32| record.vertices.get(v as usize).is_some_and(|v| v.tolerance > record.tolerance);
    if !picked.iter().flat_map(|e| &e.vertices).any(wide) {
        return None;
    }
    let beside: BTreeSet<u32> = picked.iter().flat_map(|e| &e.uses).map(|u| u.face).collect();
    let mut out = record.clone();
    let mut needs = BTreeMap::new();
    for (i, edge) in record.edges.iter().enumerate() {
        if edge.tolerance <= record.tolerance || !edge.uses.iter().any(|u| beside.contains(&u.face)) {
            continue;
        }
        let Some(laid) = laid(record, edge) else { continue };
        let tolerance = laid.off.max(record.tolerance);
        if tolerance >= edge.tolerance {
            continue;
        }
        for (at, &[a, z]) in edge.uses.iter().zip(&laid.trims) {
            let face = out.faces.get_mut(at.face as usize)?;
            for (side, x) in face.domain.iter_mut().zip([[a[0], z[0]], [a[1], z[1]]]) {
                *side = [side[0].min(x[0]).min(x[1]), side[1].max(x[0]).max(x[1])];
            }
            let Loop::Edges { edges } = face.loops.get_mut(at.r#loop as usize)? else { return None };
            edges.get_mut(at.position as usize)?.pcurve = uv_line(a, z, edge.interval).into();
        }
        out.edges.get_mut(i)?.tolerance = tolerance;
        needs.extend(edge.vertices.map(|v| (v, record.tolerance)));
    }
    if needs.is_empty() {
        return None;
    }
    for edge in &out.edges {
        for (v, t) in edge.vertices.into_iter().zip(edge.interval) {
            let Some(need) = needs.get_mut(&v) else { continue };
            // a curved edge's end is not worked out: a vertex it ends at stays as wide as it is
            let gap = on_line(edge, t).zip(out.vertices.get(v as usize)).map_or(f64::INFINITY, |(p, v)| p.dist(v.point.into()));
            *need = need.max(edge.tolerance).max(gap);
        }
    }
    for (v, need) in needs {
        let vertex = out.vertices.get_mut(v as usize)?;
        vertex.tolerance = vertex.tolerance.min(need);
    }
    // Deliberate: a record that can't be a body, or whose trims the check finds off, is not blended.
    let made = Body::from_record(out).ok()?.with_unchecked_faces(body.unchecked_faces());
    solidcore_ops::record_check::agreement(made.record()).ok()?;
    Some(Body {
        color: body.color,
        import_note: body.import_note.clone(),
        paint: body.paint.clone(),
        material: body.material.clone(),
        splits: body.splits.clone(),
        face_sources: body.face_sources.clone(),
        regularization_protected: body.regularization_protected,
        rounds_extended: body.rounds_extended.clone(),
        history: body.history.clone(),
        rounds: body.rounds.clone(),
        ..made
    })
}

/// The point at `t` of an edge whose curve is a line.
fn on_line(edge: &Edge, t: f64) -> Option<Vec3> {
    let (Curve::Line { start, end }, None) = (&edge.curve, &edge.nurbs) else { return None };
    let (start, end) = (Vec3::from(*start), Vec3::from(*end));
    Some(start + (end - start) * t)
}

/// A flat face's origin and its two axes.
fn flat(face: &Face) -> Option<[Vec3; 3]> {
    if face.nurbs.is_some() {
        return None;
    }
    match face.surface {
        Surface::Plane { origin, u_axis, v_axis } => Some([origin.into(), u_axis.into(), v_axis.into()]),
        Surface::PlaneThrough { origin, u_point, v_point } => {
            let origin = Vec3::from(origin);
            Some([origin, Vec3::from(u_point) - origin, Vec3::from(v_point) - origin])
        }
        _ => None,
    }
}

/// `edge`'s trims drawn from its line, where it is one, every face beside it is flat and every trim it
/// has is straight.
fn laid(record: &Brep, edge: &Edge) -> Option<Laid> {
    let [Some(start), Some(end)] = edge.interval.map(|t| on_line(edge, t)) else { return None };
    let mut laid = Laid { trims: Vec::with_capacity(edge.uses.len()), off: 0.0 };
    for at in &edge.uses {
        let face = record.faces.get(at.face as usize)?;
        let Loop::Edges { edges } = face.loops.get(at.r#loop as usize)? else { return None };
        let straight = |trim: &Curve2| matches!(trim, Curve2::Spline { points, .. } if points.len() == 2);
        if !straight(&edges.get(at.position as usize)?.pcurve) {
            return None;
        }
        let [origin, u, v] = flat(face)?;
        let (uu, uv, vv) = (u.dot(u), u.dot(v), v.dot(v));
        let whole = uu * vv - uv * uv;
        let mut foot = |p: Vec3| {
            let (along_u, along_v) = ((p - origin).dot(u), (p - origin).dot(v));
            let [x, y] = [(along_u * vv - along_v * uv) / whole, (along_v * uu - along_u * uv) / whole];
            // (both are straight, so they are furthest apart at an end)
            let off = (origin + u * x + v * y).dist(p);
            laid.off = laid.off.max(off);
            off.is_finite().then_some([x, y])
        };
        let trim = [foot(start)?, foot(end)?];
        laid.trims.push(trim);
    }
    Some(laid)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use crate::{box_solid, cylinder};

    /// How far past its edge's end the long trim runs.
    const GAP: f64 = 0.03;

    /// The edge of `b` from `p` to `q`, whichever way it runs.
    fn edge_between(b: &Brep, p: [f64; 3], q: [f64; 3]) -> usize {
        let at = |v: u32| b.vertices[v as usize].point;
        let ends = |e: &Edge| e.vertices.map(at);
        b.edges.iter().position(|e| ends(e) == [p, q] || ends(e) == [q, p]).unwrap()
    }

    /// A 20 x 20 x 10 box whose edge from the origin along x has one trim that runs `GAP` past its far
    /// end, and is as wide as that, as are its ends (a record holds twice the gap); and that edge.
    fn box_with_a_long_trim() -> (Body, usize) {
        let mut b = box_solid(Vec3::ZERO, Vec3::new(20.0, 20.0, 10.0)).unwrap().record().clone();
        let long = edge_between(&b, [0.0; 3], [20.0, 0.0, 0.0]);
        let [near, far] = b.edges[long].vertices;
        let at = b.edges[long].uses[0];
        let Loop::Edges { edges } = &mut b.faces[at.face as usize].loops[at.r#loop as usize] else { panic!("an edge loop") };
        let Curve2::Spline { points, .. } = &mut *edges[at.position as usize].pcurve else { panic!("a straight trim") };
        let last = usize::from(b.vertices[near as usize].point == [0.0; 3]);
        for x in 0..2 {
            points[last][x] += (points[last][x] - points[1 - last][x]) / 20.0 * GAP;
        }
        for side in b.faces.iter_mut().flat_map(|f| &mut f.domain) {
            *side = [side[0] - 1.0, side[1] + 1.0];
        }
        b.edges[long].tolerance = 2.0 * GAP;
        for v in [near, far] {
            b.vertices[v as usize].tolerance = 2.0 * GAP;
        }
        (Body::from_record(b).unwrap(), long)
    }

    /// The long trim ends with its edge again, and the edge and its ends are as wide as the rest of the
    /// box. Nothing else is changed.
    #[test]
    fn an_edge_as_wide_as_its_trim_is_long_is_laid_again() {
        let (body, long) = box_with_a_long_trim();
        let was = body.record();
        solidcore_ops::record_check::agreement(was).unwrap();
        let upright = edge_between(was, [0.0; 3], [0.0, 0.0, 10.0]);
        let made = laid_beside(&body, &[upright]).expect("a wide end and an edge to lay");
        let now = made.record();
        assert_eq!(now.edges[long].tolerance, was.tolerance);
        let mut tight = now.clone();
        tight.edges[long].tolerance = 1e-9;
        solidcore_ops::record_check::agreement(&tight).expect("both trims are on the edge");
        for (was_at, now_at) in was.vertices.iter().zip(&now.vertices) {
            assert_eq!((now_at.point, now_at.tolerance), (was_at.point, was.tolerance));
        }
        let others = |b: &Brep| b.edges.iter().enumerate().filter(|(e, _)| *e != long).map(|(_, e)| e.clone()).collect::<Vec<_>>();
        assert_eq!(others(now), others(was));
    }

    /// Nothing is laid beside an edge whose ends are as narrow as the body, where the wide edge lies off
    /// its face by all of its width, nor on a round wall.
    #[test]
    fn an_edge_that_needs_its_width_keeps_it() {
        let (body, long) = box_with_a_long_trim();
        let clear = edge_between(body.record(), [0.0, 20.0, 0.0], [0.0, 20.0, 10.0]);
        assert!(laid_beside(&body, &[clear]).is_none(), "its ends are narrow");

        let mut off = body.record().clone();
        let Curve::Line { start, end } = &mut off.edges[long].curve else { panic!("a straight edge") };
        for p in [start, end] {
            p[1] -= 2.0 * GAP;
        }
        let (record, lies) = (&off, &off.edges[long]);
        assert!((laid(record, lies).unwrap().off - 2.0 * GAP).abs() < 1e-12, "off the one face by all of its width");

        let mut round = cylinder(Vec3::ZERO, Vec3::Z, 5.0, 10.0).unwrap().record().clone();
        let wide = 2.0 * GAP;
        round.edges.iter_mut().for_each(|e| e.tolerance = wide);
        round.vertices.iter_mut().for_each(|v| v.tolerance = wide);
        let rod = Body::from_record(round).unwrap();
        let every: Vec<usize> = (0..rod.record().edges.len()).collect();
        assert!(laid_beside(&rod, &every).is_none(), "a rim is no line, and a seam is on a round wall");
    }
}
