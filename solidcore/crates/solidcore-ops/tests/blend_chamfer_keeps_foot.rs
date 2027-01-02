//! What the validity check says of a chamfer that rolls past a line splitting the face beside it.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)] // test helpers
#![allow(clippy::print_stdout)]

mod common;

use common::*;
use solidcore_ops::body::FinishJudge;
use solidcore_ops::boolean::boolean;
use solidcore_ops::session::{take_check_findings, take_failure_detail};
use solidcore_ops::split::{split_faces, Tool};
use solidcore_ops::EdgeOverflow::{KeepEdges, RollPast};
use solidcore_ops::*;
use solidcore_record::brep::Surface;

type Box3 = ([f64; 3], [f64; 3]);

const PLATE: [f64; 3] = [40., 30., 10.];
const STEP: Box3 = ([0., 10., 5.], [40., 10., 8.]);
const PAD: Box3 = ([10., 10., 5.], [20., 10., 8.]);

fn less(a: Body, (corner, size): Box3) -> Body {
    boolean(a, make_box(corner, size).unwrap(), BooleanOp::Subtract)
        .unwrap()
        .unwrap()
}

fn plate_with(boxes: &[Box3]) -> Body {
    let plate = make_box([0.; 3], PLATE).unwrap();
    boxes.iter().fold(plate, |b, &(corner, size)| {
        boolean(b, make_box(corner, size).unwrap(), BooleanOp::Union)
            .unwrap()
            .unwrap()
    })
}

fn split_at(b: &Body, at: [f64; 3], origin: [f64; 3]) -> Body {
    let (_, order) = b.to_record().unwrap();
    let on = |&f: &usize| b.point_on_face(&order, f, at, 1e-6).unwrap().is_some();
    let face = (0..order.faces.len()).find(on).unwrap();
    let surface = Surface::Plane {
        origin,
        u_axis: [1., 0., 0.],
        v_axis: [0., 1., 0.],
    };
    let domain = [[-100., 100.]; 2];
    let split = split_faces(b, &order, &[face], &[Tool { surface, domain }]);
    split.unwrap().unwrap().0
}

fn by_record(b: &Body) -> Body {
    Body::from_record(&b.to_record().unwrap().0, true)
        .unwrap()
        .0
}

fn rounded(b: &Body) -> Body {
    let b = b.copy().unwrap();
    let edge = edge_at(&b, [20., 0., 0.]);
    blend(&b, Blend::Round, &[edge], &[7.], &[], Corners::Filled).unwrap();
    b
}

#[test]
fn print_what_the_check_finds() {
    all_fixes();
    let halfway =
        |foot: Box3, z: f64| split_at(&plate_with(&[foot]), [20., 10., z - 0.5], [0., 0., z]);
    let below = ([-1., -1., -1.], [42., 32., 6.]);
    let cut_off = less(rounded(&plate_with(&[])), below);
    let walled = rounded(&plate_with(&[([0., 4.1, 5.], [40., 25.9, 10.])]));
    let high = halfway(([0., 10., 5.], [40., 10., 11.]), 13.);
    let (pad, step, top) = ([20., 10., 13.], [20., 10., 16.], [20., 0., 10.]);
    for (what, b, pick) in [
        ("a pad with no line", plate_with(&[PAD]), pad),
        ("a pad, line at 11.5", halfway(PAD, 11.5), pad),
        ("a pad, line at 12", halfway(PAD, 12.), pad),
        ("a step with no line", plate_with(&[STEP]), pad),
        ("a step, line at 11.5", halfway(STEP, 11.5), pad),
        ("a step 6 high, line at 13", high, step),
        ("a round cut off", cut_off, top),
        ("a wall on the top", walled, top),
    ] {
        for (how, input) in [
            ("as made", b.copy().unwrap()),
            ("by its record", by_record(&b)),
        ] {
            let valid = input.check(CheckLevel::All).unwrap().is_valid();
            for edge_overflow in [KeepEdges, RollPast] {
                for judge in [None, Some(FinishJudge(|_| Some(true)))] {
                    let who = format!(
                        "{what} | {how}, valid {valid} | {edge_overflow:?} | {}",
                        if judge.is_some() { "judge" } else { "no judge" }
                    );
                    let b = input.copy().unwrap();
                    let before = b.volume(1e-12).unwrap();
                    let options = BlendOptions {
                        edge_overflow,
                        judge,
                        ..BlendOptions::default()
                    };
                    let edge = edge_at(&b, pick);
                    let _ = (take_check_findings(), take_failure_detail());
                    let sizes = [4.];
                    let made = blend_with(
                        &b,
                        Blend::Chamfer,
                        &[edge],
                        &sizes,
                        &[],
                        Corners::Filled,
                        options,
                    );
                    match made {
                        Ok(_) => {
                            let taken = before - b.volume(1e-12).unwrap();
                            let raw = b.check(CheckLevel::All).unwrap();
                            let kept = by_record(&b).check(CheckLevel::All).unwrap();
                            println!("{who} | took {taken:.5} | valid {} by its record {} | {raw} | findings {:?}", raw.is_valid(), kept.is_valid(), take_check_findings());
                        }
                        Err(e) => println!(
                            "{who} | {e:?} | findings {:?} | {:?}",
                            take_check_findings(),
                            take_failure_detail()
                        ),
                    }
                }
            }
        }
    }
}
