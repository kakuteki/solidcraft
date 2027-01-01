//! Not upstream (solidcraft#46154): a shell's curved step up to an open face, where a third
//! face's offset cuts it aslant.
//!
//! Upstream: none (solidcore-native).
//!
//! **The event.** An open face runs smoothly into a face that stays, along an edge. The shell
//! steps up there from the staying face's offset to the open face, square to both: each point of
//! the edge has its line of the step, the staying face's normal. At an end of the edge a third
//! face's offset ends the step. Where that offset holds such a line, as a side wall's does that
//! stands square to both faces, the step ends on the line. Where it does not, the step's two long
//! edges end at different points of the edge: a dome split upright and open on one side ends on
//! the staying side where the dome begins, and on the open side where the side wall's inside
//! reaches the dome.
//!
//! The step was then ruled between its two long edges as they ended, end to end: its lines stood
//! aslant, and its end was a straight one. Where the faces are flat across the edge (a dome split
//! through its axis) the step is a plane, which holds all those lines. Where they are not (a dome
//! split beside its axis, whose step is a cone), the surface between them was another one, and
//! its straight end left the third face's offset: taken where it did so by little, and the rim
//! came out slightly wrong, else no edge was found there and the shell was made without the rim.
//!
//! **What is built.** The step is ruled again over the whole of its longer edge, each point of
//! it joined to its own point of the input's edge, and ends where the third face's offset crosses
//! that surface. The gap in that offset's outline is closed along the same curve
//! (`close_loop_gap`).
//!
//! A step whose straight end lies on the surface ruled so, within the gaps' tolerance, stays as
//! it was: a plane, and every step whose two edges end at one point of the input's edge. So does
//! one that cannot be read as such a step, or whose end no single third face gives.
//!
//! Deviations: none (no upstream counterpart). No recursion; the loops run over the open faces'
//! edges, a step's two ends and the faces at a vertex.

use super::open_lens::{ends, Slot};
use super::p1::{OffsetExecutive, OffsetOperation};
use super::p2::OffsetNotifications;
use super::step_gaps::{chord_on_surface, closest_on, farthest_quarter, EDGE_OF_GAP_TOL};
use crate::curve::curve::{Curve, CurveKind};
use crate::error::{EntityRef, Result, SolidError};
use crate::geom::extent1d::Extent1d;
use crate::kernel::Kernel;
use crate::math::{Point3, EFF_ZERO, EFF_ZERO_PARAM};
use crate::nurbs::b_spline_curve::p2::ControlPointForm;
use crate::nurbs::b_spline_curve::BSplineCurve;
use crate::nurbs::b_spline_curve_n_lib::TrimMode;
use crate::nurbs::b_spline_surface::p2::IsoCurveOptions;
use crate::nurbs::b_spline_surface::{BSplineSurface, SurfParamType};
use crate::nurbs::b_spline_surface_n_lib::p2::OrientType;
use crate::offset::offset_geometry_creation::b_spline_with_nurb;
use crate::surface::extend::Continuity;
use crate::surface::side::BoxSide;
use crate::surface::surface::{Surface, SurfaceKind};
use crate::topology::{brep, edge, face, vertex, Brep, EdgeId, FaceId, VertexId};

const OP: &str = "offset::offset_executive::slanted_step";

/// The stations along a step at which its foot is asked to run at the pace of the input's edge.
const PACE_STATIONS: u32 = 16;

/// How far past the foot, as a part of the wall, the step is carried to look for its end: the
/// end can touch the foot where it starts (a dome's, where the dome begins).
const PAST_THE_FOOT: f64 = 0.1;

fn missing(why: &'static str) -> SolidError {
    SolidError::invalid_input(OP, why)
}

/// One end of a step.
struct StepEnd {
    /// Its point on the staying face's offset.
    foot: Point3,
    /// Its point on the open face.
    rim: Point3,
    /// The parameters of the two on the input's edge: of the point the foot's stands over, and
    /// of the rim's own.
    foot_at: f64,
    rim_at: f64,
    /// Whether the two are different points of that edge.
    slanted: bool,
}

/// A step as it was ruled, read against the input's edge.
struct Step {
    ends: [StepEnd; 2],
    /// Its edge on the staying face's offset, over the step's `v`.
    foot: BSplineCurve,
    /// Whether the foot is the step's side of greatest `u`.
    foot_last: bool,
}

impl Step {
    /// The step on `surface` up to the stretch `over` of `along`, the input's edge; `wall` is the
    /// shell's. `None` where the surface is not ruled between that edge and one that runs beside
    /// it at the wall's distance, square to it and at its pace.
    fn read(
        kernel: &Kernel,
        surface: &Surface,
        along: &BSplineCurve,
        over: &Extent1d,
        wall: f64,
        tol: f64,
    ) -> Result<Option<Self>> {
        let SurfaceKind::BSpline(ruled) = surface.kind() else {
            return Ok(None);
        };
        if ruled.degree(SurfParamType::U) != 1 {
            return Ok(None);
        }
        let domain = ruled.natural_uv_domain();
        let side = |u: f64| -> Result<(BSplineCurve, [Point3; 2])> {
            let made = ruled.create_iso_parametric_curve(
                kernel,
                SurfParamType::U,
                u,
                IsoCurveOptions::default(),
            )?;
            let ivl = made.curve.natural_interval();
            let ends = [
                made.curve.evaluate_point(ivl.min())?,
                made.curve.evaluate_point(ivl.max())?,
            ];
            Ok((made.curve, ends))
        };
        // where each end of a side stands over the input's edge, and how far from it
        let place = |[a, b]: [Point3; 2]| -> Result<Option<[(f64, f64); 2]>> {
            Ok(
                match (
                    closest_on(kernel, along, over, a, tol)?,
                    closest_on(kernel, along, over, b, tol)?,
                ) {
                    (Some(a), Some(b)) => Some([a, b]),
                    _ => None,
                },
            )
        };
        let first = side(domain.min().x)?;
        let last = side(domain.max().x)?;
        let (Some(at_first), Some(at_last)) = (place(first.1)?, place(last.1)?) else {
            return Ok(None);
        };
        let on_edge = |at: &[(f64, f64); 2]| at.iter().all(|(_, off)| *off <= tol);
        let beside = |at: &[(f64, f64); 2]| at.iter().all(|(_, off)| (off - wall).abs() <= tol);
        let (foot, foot_ends, feet, rim_ends, rims, foot_last) =
            if on_edge(&at_last) && beside(&at_first) {
                (first.0, first.1, at_first, last.1, at_last, false)
            } else if on_edge(&at_first) && beside(&at_last) {
                (last.0, last.1, at_last, first.1, at_first, true)
            } else {
                return Ok(None);
            };
        // the foot runs at the edge's pace, square to it
        let ivl = foot.natural_interval();
        let [(from, _), (to, _)] = feet;
        for i in 1..PACE_STATIONS {
            let part = f64::from(i) / f64::from(PACE_STATIONS);
            let on_foot = foot.evaluate_point(ivl.evaluate(part))?;
            let under = along.evaluate(from + (to - from) * part, 1, true, true)?;
            let (Some(under), Some(run)) = (under.first(), under.get(1)) else {
                return Ok(None);
            };
            let (up, run) = (on_foot - *under, run.unitize()?);
            if (up.length() - wall).abs() > tol || up.dot(run).abs() > tol {
                return Ok(None);
            }
        }
        let [foot_a, foot_b] = foot_ends;
        let [rim_a, rim_b] = rim_ends;
        let [(rim_from, _), (rim_to, _)] = rims;
        let end = |foot: Point3, rim: Point3, foot_at: f64, rim_at: f64| -> Result<StepEnd> {
            let apart = along
                .evaluate_point(foot_at)?
                .distance(along.evaluate_point(rim_at)?);
            Ok(StepEnd {
                foot,
                rim,
                foot_at,
                rim_at,
                slanted: apart > tol,
            })
        };
        Ok(Some(Self {
            ends: [
                end(foot_a, rim_a, from, rim_from)?,
                end(foot_b, rim_b, to, rim_to)?,
            ],
            foot,
            foot_last,
        }))
    }

    /// The step ruled between its foot and the stretch of `along` the foot stands over, in the
    /// order and the directions it had. `None` where its rim is the longer of the two.
    fn ruled_again(&self, kernel: &Kernel, along: &BSplineCurve) -> Result<Option<BSplineSurface>> {
        let [a, b] = &self.ends;
        let mut keep = Extent1d::from_min_max(a.foot_at.min(b.foot_at), a.foot_at.max(b.foot_at));
        let past = EFF_ZERO_PARAM * (1.0 + keep.max_dimension());
        if [a.rim_at, b.rim_at]
            .iter()
            .any(|t| *t < keep.min() - past || *t > keep.max() + past)
        {
            return Ok(None);
        }
        let mut rim = along.clone();
        rim.trim(kernel, &mut keep, TrimMode::Notify)?;
        if a.foot_at > b.foot_at {
            let whole = rim.natural_interval();
            rim.reverse_parameterization(&whole)?;
        }
        rim.edit_parameterization(&self.foot.natural_interval())?;
        let mut sides = if self.foot_last {
            [rim, self.foot.clone()]
        } else {
            [self.foot.clone(), rim]
        };
        BSplineCurve::make_curves_compatible(&mut sides, EFF_ZERO_PARAM)?;
        let [first, last] = sides;
        BSplineSurface::create_ruled_surface(&first, &last, SurfParamType::U).map(Some)
    }
}

/// The one curve `a` and `b` have in common from the first of `ends` to the second, each of its
/// points proved within `tol` of both, its ends at those points. `None` where there is none, or
/// more than one.
fn section_between(
    kernel: &Kernel,
    a: &Surface,
    b: &Surface,
    [from, to]: [Point3; 2],
    tol: f64,
) -> Result<Option<BSplineCurve>> {
    // (as close as the edges beside it are, a tenth of the gaps' tolerance: `section_bridge`)
    let within = 0.25 * EDGE_OF_GAP_TOL * tol;
    let (curves, status) =
        crate::intersect::api_intersectors::intersect_surfaces_within(kernel, a, b, Some(within));
    eprintln!("       {} curves, {status:?}", curves.len());
    match status {
        Err(e) if e.is_cancelled() => return Err(e),
        Err(_) => return Ok(None),
        Ok(()) => {}
    }
    let on_a = a.natural_uv_domain_with_nurb(kernel)?;
    let on_b = b.natural_uv_domain_with_nurb(kernel)?;
    let mut found = None;
    for c in &curves {
        let CurveKind::BSpline(section) = c.kind() else {
            continue;
        };
        let ivl = section.natural_interval();
        let (Some((t0, d0)), Some((t1, d1))) = (
            closest_on(kernel, section, &ivl, from, tol)?,
            closest_on(kernel, section, &ivl, to, tol)?,
        ) else {
            continue;
        };
        let (s, e) = (
            section.evaluate_point(ivl.min())?,
            section.evaluate_point(ivl.max())?,
        );
        eprintln!(
            "         curve ({:.6} {:.6} {:.6}) to ({:.6} {:.6} {:.6}), {d0:.7} and {d1:.7} from the ends",
            s.x, s.y, s.z, e.x, e.y, e.z
        );
        if d0 > tol || d1 > tol || (t1 - t0).abs() <= EFF_ZERO * (1.0 + ivl.max_dimension()) {
            continue;
        }
        let mut piece = section.clone();
        let mut keep = Extent1d::from_min_max(t0.min(t1), t0.max(t1));
        piece.trim(kernel, &mut keep, TrimMode::Notify)?;
        if t0 > t1 {
            let whole = piece.natural_interval();
            piece.reverse_parameterization(&whole)?;
        }
        if !piece.is_rational()? {
            let last = piece.number_control_points()?.saturating_sub(1);
            piece.set_control_point(ControlPointForm::NonRational, 0, from, 1.0)?;
            piece.set_control_point(ControlPointForm::NonRational, last, to, 1.0)?;
        }
        let proved = (
            chord_on_surface(kernel, a, &on_a, &piece, tol, false)?,
            chord_on_surface(kernel, b, &on_b, &piece, tol, false)?,
        );
        eprintln!("         proved on the step and on the other face: {proved:?}");
        if proved != (true, true) {
            continue;
        }
        if found.is_some() {
            return Ok(None);
        }
        found = Some(piece);
    }
    Ok(found)
}

/// `c` run the other way, over the same interval.
fn turned(c: &BSplineCurve) -> Result<BSplineCurve> {
    let mut c = c.clone();
    let ivl = c.natural_interval();
    c.reverse_parameterization(&ivl)?;
    Ok(c)
}

impl OffsetExecutive {
    /// Cuts again every curved step up to an open face that ends aslant (see the module notes).
    /// Run once every edge is mated, before the loop gaps are closed.
    ///
    /// # Errors
    ///
    /// Those of the topology queries, the curve and surface constructions and the face builds; a
    /// cancelled intersection.
    pub(super) fn cut_slanted_steps(
        &mut self,
        kernel: &mut Kernel,
        original: &Brep,
        notifications: &mut OffsetNotifications<'_>,
    ) -> Result<()> {
        self.slanted_ends.clear();
        if !self.inset()
            || !self.merge_results()
            || self.operation() == OffsetOperation::LocalOperation
        {
            return Ok(());
        }
        let open = self.shell_faces().to_vec();
        let standing = brep::p1::faces(self.required_offset_brep()?, None)?;
        let mut steps = Vec::new();
        for &o in &open {
            for along in face::p4::edges(original, o, None, false, None)? {
                let faces = edge::faces(original, along, None)?;
                let beside = match faces.as_slice() {
                    [a, b] if *a == o => *b,
                    [a, b] if *b == o => *a,
                    _ => continue,
                };
                if open.contains(&beside) {
                    continue;
                }
                // (a plane's step is no closing face: it is trimmed, and its ends are straight)
                let mut made = self.edge_to_faces.seconds(along);
                made.retain(|f| self.closing_faces().contains(f) && standing.contains(f));
                if let [step] = made.as_slice() {
                    steps.push((*step, along, [o, beside]));
                }
            }
        }
        for (step, along, faces) in steps {
            self.cut_slanted_step(kernel, original, step, along, faces, notifications)?;
        }
        Ok(())
    }

    /// Cuts `step`, built along the input's edge `along` between its two `faces`, where an end of
    /// it is aslant.
    fn cut_slanted_step(
        &mut self,
        kernel: &mut Kernel,
        original: &Brep,
        step: FaceId,
        along: EdgeId,
        faces: [FaceId; 2],
        notifications: &mut OffsetNotifications<'_>,
    ) -> Result<()> {
        let tol = 10.0 * self.approximation_tol_3d().max(original.tolerance());
        let wall = self.offset_distance().abs();
        let (Some(first), Some(last)) = (
            edge::start_vertex(original, along)?,
            edge::end_vertex(original, along)?,
        ) else {
            return Ok(());
        };
        let Some(curve) = edge::curve(original, along)? else {
            return Ok(());
        };
        let Some(curve) = b_spline_with_nurb(kernel, curve)?.filter(|_| first != last) else {
            return Ok(());
        };
        let over = edge::interval(original, along)?;
        let Some(surface) = self.required_offset_brep()?.face(step)?.surface.clone() else {
            return Ok(());
        };
        let Some(read) = Step::read(kernel, &surface, &curve, &over, wall, tol)? else {
            eprintln!("     step {step:?} along {along:?}: not read");
            return Ok(());
        };
        for end in &read.ends {
            eprintln!(
                "     step {step:?} along {along:?}: foot ({:.6} {:.6} {:.6}) over {:.6}, rim ({:.6} {:.6} {:.6}) at {:.6}, slanted {}",
                end.foot.x, end.foot.y, end.foot.z, end.foot_at, end.rim.x, end.rim.y, end.rim.z, end.rim_at, end.slanted
            );
        }
        if !read.ends.iter().any(|end| end.slanted) {
            return Ok(());
        }
        let Some(ruled) = read.ruled_again(kernel, &curve)?.map(Surface::from) else {
            eprintln!("       its rim is the longer");
            return Ok(());
        };
        let domain = ruled.natural_uv_domain_with_nurb(kernel)?;
        let mut leaves = false;
        for end in read.ends.iter().filter(|end| end.slanted) {
            let straight = BSplineCurve::create_line_segment(3, end.foot, end.rim)?;
            let off = farthest_quarter(kernel, &ruled, &domain, &straight, tol)?;
            eprintln!("       the straight end is {off:?} off the surface, tolerance {tol}");
            leaves |= off.is_none_or(|off| off > tol);
        }
        if !leaves {
            return Ok(());
        }

        // the step's ends, on it carried past its foot
        let foot_side = if read.foot_last {
            BoxSide::UMax
        } else {
            BoxSide::UMin
        };
        let past = match ruled.extended_sides_keeping_parameters(
            kernel,
            &[foot_side],
            Continuity::Ruled,
            PAST_THE_FOOT * wall,
        ) {
            Ok(carried) => carried.surface,
            Err(e) if e.is_cancelled() => return Err(e),
            Err(e) => {
                eprintln!("       not carried past its foot: {e}");
                ruled.clone()
            }
        };
        let [a, b] = &read.ends;
        let mut cuts = Vec::new();
        for (end, other) in [(a, b), (b, a)] {
            if !end.slanted {
                continue;
            }
            let corner = if end.foot_at < other.foot_at {
                first
            } else {
                last
            };
            let ends = [end.foot, end.rim];
            let Some(cut) = self.end_on_a_third_face(
                kernel,
                original,
                corner,
                faces,
                &past,
                ends,
                tol,
                notifications,
            )?
            else {
                eprintln!("       no end found");
                return Ok(());
            };
            cuts.push((ends, cut));
        }

        let loops = self.offset_loops(kernel, original, step)?;
        let (mut made, mut placed) = (Vec::new(), 0);
        for outline in loops {
            let mut slots = Vec::new();
            for (slot, _) in outline {
                let (from, to) = ends(kernel, &slot.curve, OrientType::Same)?;
                let mut curve = slot.curve;
                for ([foot, rim], cut) in &cuts {
                    if from.distance(*foot) <= tol && to.distance(*rim) <= tol {
                        curve = Curve::from(cut.clone());
                        placed += 1;
                    } else if from.distance(*rim) <= tol && to.distance(*foot) <= tol {
                        curve = Curve::from(turned(cut)?);
                        placed += 1;
                    }
                }
                slots.push(Slot {
                    curve,
                    uv: None,
                    orientation: slot.orientation,
                    sources: slot.sources,
                    chain: false,
                    near: None,
                    whole: None,
                    vertices: None,
                });
            }
            made.push(slots);
        }
        eprintln!("       {} ends, {placed} placed", cuts.len());
        if placed != cuts.len() {
            return Ok(());
        }
        let new =
            self.replace_offset_face_on(kernel, step, Some((ruled, domain)), made, notifications);
        if let Err(e) = &new {
            eprintln!("       the face could not be made: {e}");
        }
        let new = new?;
        self.replace_closing_face(step, new);
        self.slanted_ends
            .extend(cuts.into_iter().map(|(_, cut)| cut));
        Ok(())
    }

    /// The end, from the first of `ends` to the second, that the offset of the one other face at
    /// the input's vertex `corner` gives the step `past`, which stands between `faces`. `None`
    /// where no offset there holds both ends, or two do.
    #[allow(clippy::too_many_arguments)]
    fn end_on_a_third_face(
        &mut self,
        kernel: &mut Kernel,
        original: &Brep,
        corner: VertexId,
        faces: [FaceId; 2],
        past: &Surface,
        ends: [Point3; 2],
        tol: f64,
        notifications: &mut OffsetNotifications<'_>,
    ) -> Result<Option<BSplineCurve>> {
        let [from, to] = ends;
        let mut found = None;
        for third in vertex::faces(original, corner)? {
            if faces.contains(&third) || self.shell_faces().contains(&third) {
                continue;
            }
            let Ok(offset) = self.offset_face_of(original, third) else {
                continue;
            };
            let surface = self.required_offset_brep()?.face(offset)?.surface.clone();
            let surface = surface.ok_or_else(|| missing("offset face without surface"))?;
            // (as `close_loop_gap` carries it)
            let key = (notifications.result_key_of)(EntityRef::Face(offset)).key.0;
            let margin = self.offset_extension_margin(offset).max(from.distance(to));
            let carried = match self.extended_offset_face(kernel, key, offset, &surface, margin) {
                Ok(carried) => carried.clone(),
                Err(e) if e.is_cancelled() => return Err(e),
                Err(_) => continue,
            };
            let Some(end) = section_between(kernel, past, &carried, ends, tol)? else {
                continue;
            };
            if found.is_some() {
                return Ok(None);
            }
            found = Some(end);
        }
        Ok(found)
    }

    /// The end a curved step was cut to ([`Self::cut_slanted_steps`]) that runs between `from`
    /// and `to`, run from the first to the second.
    pub(super) fn slanted_end(
        &self,
        [from, to]: [Point3; 2],
        tol: f64,
    ) -> Result<Option<BSplineCurve>> {
        for end in &self.slanted_ends {
            let ivl = end.natural_interval();
            let (a, b) = (
                end.evaluate_point(ivl.min())?,
                end.evaluate_point(ivl.max())?,
            );
            if a.distance(from) <= tol && b.distance(to) <= tol {
                return Ok(Some(end.clone()));
            }
            if a.distance(to) <= tol && b.distance(from) <= tol {
                return turned(end).map(Some);
            }
        }
        Ok(None)
    }
}
