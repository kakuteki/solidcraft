use std::collections::BTreeMap;

use super::*;

type Bodies = BTreeMap<String, (f64, [f64; 3])>;

fn shown(s: &Session) -> Bodies {
    s.world_state().unwrap().bodies.iter().map(|b| { let m = b.measure().unwrap(); (b.name.clone(), (m.volume, [m.centroid.x, m.centroid.y, m.centroid.z])) }).collect()
}

/// Throwaway: random bars with blocks joined along edges and later features, each with three renames.
#[test]
fn probe_random_renames() {
    let mut tally = BTreeMap::<String, [usize; 3]>::new();
    for k in 0..400_u64 {
        let mut seed = 0x2545_F491_4F6C_DD1D_u64 ^ (k + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut next = |n: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % n
        };
        let mut s = Session::default();
        let length = 15 + next(30);
        run(&mut s, "solid.box", json!({"length": length, "width": 10, "height": 10, "corner": [0, 0, 0], "body_name": "Body1", "name": "Bar"}));
        let kind = ["join", "cut"][usize::from(next(4) == 0)];
        if kind == "join" {
            let corners = [json!([length, 10, 0]), json!([-8, -10, 0]), json!([length, -10, 0])];
            for corner in corners.iter().take(1 + next(3) as usize) {
                run(&mut s, "solid.box", json!({"length": 8, "width": 10, "height": 10, "corner": corner, "operation": "join", "targets": ["Body1"]}));
            }
        } else {
            run(&mut s, "solid.box", json!({"length": 1, "width": 30, "height": 30, "corner": [6, -10, -10], "operation": "cut", "targets": ["Body1"]}));
        }
        let laters = next(4);
        for _ in 0..laters {
            let names: Vec<String> = shown(&s).into_keys().collect();
            let on = &names[next(names.len() as u64) as usize];
            let at = shown(&s)[on].1;
            let done = match next(4) {
                0 => s.execute("solid.move", &json!({"bodies": [on], "translate": [0, 0, 30 + next(40)]})),
                1 => s.execute("solid.box", &json!({"length": 400, "width": 1, "height": 400, "corner": [-200, at[1] + 1.0, -200], "operation": "cut", "targets": [on]})),
                2 => s.execute("solid.box", &json!({"length": 2, "width": 2, "height": 400, "corner": [at[0] - 1.0, at[1] + 2.0, -200], "operation": "cut", "targets": [on]})),
                _ => s.execute("solid.move", &json!({"bodies": [on], "translate": [0, 0, 200 + next(50)], "copy": true})),
            };
            done.unwrap_or_else(|e| panic!("{k}: {e}"));
        }
        let key = format!("{kind}, {}", if laters == 0 { "nothing later" } else { "later features" });
        let row = tally.entry(key).or_default();
        row[0] += 1;
        let marker = next(3) == 0;
        let mut ok = true;
        for step in 0..3 {
            let before = shown(&s);
            let names: Vec<String> = before.keys().cloned().collect();
            let old = names[next(names.len() as u64) as usize].clone();
            let new = format!("N{step}");
            let bar_first = marker && step == 0;
            let old = if bar_first { "Body1".to_string() } else { old };
            if bar_first {
                run(&mut s, "timeline.rollback", json!({"position": 1}));
            }
            let mut want = before.clone();
            let body = want.remove(&old).unwrap();
            want.insert(new.clone(), body);
            let renamed = s.execute("body.rename", &json!({"body": old, "name": new}));
            if bar_first {
                run(&mut s, "timeline.rollback", json!({"position": "end"}));
            }
            let found = shown(&s);
            let failed: Vec<_> = s.model.results.iter().filter_map(|r| r.error.clone()).collect();
            let same = found.len() == want.len()
                && found.iter().zip(&want).all(|((a, (v, p)), (b, (w, q)))| a == b && (v - w).abs() < 1e-5 && (0..3).all(|i| (p[i] - q[i]).abs() < 1e-5));
            // A piece nothing in the design names may be numbered after the new name.
            let after_old = format!("{old} (");
            let named = |b: &str| b.starts_with(&after_old) && s.doc.features.iter().any(|f| serde_json::to_string(f).unwrap().contains(&format!("\"{b}\"")));
            let sizes = |b: &Bodies| { let mut v: Vec<i64> = b.values().map(|b| (b.0 * 1e3).round() as i64).collect(); v.sort_unstable(); v };
            let same = same || !before.keys().any(|b| named(b)) && sizes(&found) == sizes(&want);
            if renamed.is_err() || !failed.is_empty() || !same {
                eprintln!("PROBE {k} {kind} step {step} marker {bar_first}: {old} to {new}: {:?} {failed:?} {found:?}, not {want:?}", renamed.err().map(|e| e.to_string()));
                ok = false;
                break;
            }
        }
        row[if ok { 1 } else { 2 }] += 1;
    }
    for (key, [all, good, bad]) in &tally {
        eprintln!("PROBE TALLY {key}: {all} designs, {good} right, {bad} wrong");
    }
}
