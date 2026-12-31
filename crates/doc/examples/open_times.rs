//! How long designs of format 108 (0.78.0) with many splines take to read, and to build after that.
//! Uses only what `solidcraft-doc` had before #45301 too, so it runs at any commit since.

use std::fmt::Write as _;
use std::time::Instant;

use solidcraft_doc::{Document, Model};

/// One sketch, as an SVG drawing goes in: `curves` cubic splines of one piece, in paths of ten that meet end to
/// end, 40 to a row. With `closed` the last one closes at a corner, with `held` a constraint holds the first point.
fn drawing(id: usize, curves: usize, closed: bool, held: bool) -> String {
    let mut points = String::from(r#"{"id":"origin","pos":[0.0,0.0],"fixed":true}"#);
    let mut splines = String::new();
    let mut last = 0;
    let mut point = |x: f64, y: f64| {
        last += 1;
        write!(points, r#",{{"id":"p{last}","pos":[{x:?},{y:?}],"fixed":false}}"#).unwrap();
        last
    };
    let mut from = 0;
    for i in 0..curves {
        let (x, y) = ((i % 40) as f64 * 10.0, (i / 40) as f64 * 10.0);
        if i % 10 == 0 {
            from = point(x, y);
        }
        let (a, b) = (point(x + 3.0, y + 2.0 + (i % 7) as f64 * 0.5), point(x + 6.0, y - 2.0 - (i % 5) as f64 * 0.5));
        let to = if closed && i + 1 == curves { from } else { point(x + if i % 10 == 9 { 9.0 } else { 10.0 }, y) };
        let comma = if i == 0 { "" } else { "," };
        let name = i + 1;
        write!(splines, r#"{comma}{{"id":"s{name}","type":"spline","pts":[{from},{a},{b},{to}],"control":true,"degree":3,"construction":false}}"#)
            .unwrap();
        from = to;
    }
    let constraints = if held { r#"{"id":"k1","type":"coincident","p":0,"q":1}"# } else { "" };
    format!(
        r#"{{"id":{id},"name":"Drawing{id}","suppressed":false,"type":"sketch","plane":{{"type":"origin","name":"XY"}},"sketch":{{"points":[{points}],"curves":[{splines}],"constraints":[{constraints}],"counters":{{"k":1,"p":{last},"s":{curves}}}}}}}"#
    )
}

fn design(drawings: usize, curves: usize, closed: bool, held: bool) -> String {
    let features: Vec<String> = (1..=drawings).map(|id| drawing(id, curves, closed, held)).collect();
    let (features, next) = (features.join(","), drawings + 1);
    format!(
        r#"{{"format":"solidcraft/108","name":"Drawings","units":"mm","params":[],"features":[{features}],"next_id":{next},"next_component_color_index":0}}"#
    )
}

fn main() {
    println!("KCI {:<54} {:>6} {:>9} {:>6} {:>9}", "design", "MB", "read ms", "marked", "build ms");
    for (what, drawings, curves, closed, held, build) in [
        ("1 drawing of 100 open curves", 1, 100, false, false, true),
        ("4 drawings of 3,000 open curves", 4, 3000, false, false, true),
        ("6 drawings of 1,000 open curves", 6, 1000, false, false, true),
        ("4 drawings of 3,000 curves, one closed in each", 4, 3000, true, false, false),
        ("4 drawings of 3,000 open curves, a point held in each", 4, 3000, false, true, false),
    ] {
        let text = design(drawings, curves, closed, held);
        // The best of up to five, in 15 s at most.
        let (started, mut best, mut doc) = (Instant::now(), f64::INFINITY, None);
        for _ in 0..5 {
            let at = Instant::now();
            doc = Some(Document::from_json(&text).expect("the design reads"));
            best = best.min(at.elapsed().as_secs_f64());
            if started.elapsed().as_secs() >= 10 {
                break;
            }
        }
        let doc = doc.expect("read at least once");
        let marked = doc.to_json().matches("\"one_wall_loops\"").count();
        let built = if build {
            let at = Instant::now();
            let mut model = Model::new();
            model.evaluate(&doc);
            for result in &model.results {
                assert!(result.error.is_none(), "{}: {:?}", result.name, result.error);
            }
            format!("{:.0}", at.elapsed().as_secs_f64() * 1e3)
        } else {
            "-".into()
        };
        println!("KCI {what:<54} {:>6.1} {:>9.1} {marked:>6} {built:>9}", text.len() as f64 / 1e6, best * 1e3);
    }
}
