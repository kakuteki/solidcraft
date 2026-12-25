use super::*;

/// Throwaway: random cuts and joins copied in five ways, each compared with its original piece by piece.
#[test]
fn probe_random_cut_and_join_copies() {
    let mut seed = 0x2545_F491_4F6C_DD1D_u64;
    let mut next = |n: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % n
    };
    let shown = |s: &Session| -> Vec<(f64, [f64; 3])> {
        s.world_state().unwrap().bodies.iter().map(|b| { let m = b.measure().unwrap(); (m.volume, [m.centroid.x, m.centroid.y, m.centroid.z]) }).collect()
    };
    let mut tally = std::collections::BTreeMap::<String, [usize; 4]>::new();
    for k in 0..300 {
        let shape = next(4); // 0: a bar, 1: an L, 2: a U, cut; 3: a bar and a joined block
        let (l0, l1) = (20 + next(40), 20 + next(60));
        let (h0, h1) = (16 + next(40), 16 + next(60));
        let (x, y) = (2 + next(15), if next(2) == 0 { 10 } else { -10 });
        let (b0, b1) = (4 + next(30), 4 + next(60));
        let later = next(3) > 0;
        let route = k % 5;
        let build = |s: &mut Session| {
            run(s, "solid.box", json!({"length": l0, "width": 10, "height": 10, "corner": [0, 0, 0], "body_name": "Body1", "name": "Base"}));
            for (n, at) in [(1, 0), (2, 14)] {
                if shape != 3 && shape >= n {
                    let h = if n == 1 { h0 } else { 25 };
                    run(s, "solid.box", json!({"length": 5 + n, "width": 10, "height": h, "corner": [at, 0, 5], "operation": "join", "targets": ["Body1"], "name": format!("Leg{n}")}));
                }
            }
        };
        let mut s = Session::default();
        let inside = route == 1 || route == 3;
        if inside {
            run(&mut s, "component.create", json!({"name": "Part", "grounded": false}));
        }
        build(&mut s);
        if route == 2 || route == 4 {
            run(&mut s, "component.create", json!({"name": "Part", "grounded": false}));
            run(&mut s, "component.move_bodies", json!({"bodies": ["Body1"], "component": "Part"}));
            run(&mut s, "component.activate", json!({"component": "Part"}));
        }
        match shape {
            0 => _ = run(&mut s, "solid.box", json!({"length": 1, "width": 30, "height": 30, "corner": [x, -10, -10], "operation": "cut", "targets": ["Body1"], "name": "Parts"})),
            1 | 2 => _ = run(&mut s, "solid.box", json!({"length": 90, "width": 30, "height": 1, "corner": [-10, -10, 11], "operation": "cut", "targets": ["Body1"], "name": "Parts"})),
            _ => {
                run(&mut s, "solid.box", json!({"length": b0, "width": 10, "height": 10, "corner": [l0 + 10, y, 0], "operation": "join", "targets": ["Body1"], "name": "Block"}));
                run(&mut s, "solid.box", json!({"length": 15, "width": 10, "height": 10, "corner": [l0 - 5, 0, 0], "operation": "join", "targets": ["Body1"], "name": "Longer"}));
            }
        }
        if later {
            run(&mut s, "solid.box", json!({"length": 400, "width": 1, "height": 400, "corner": [-5, 0.5, -10], "operation": "cut", "targets": ["Body1"], "name": "Later"}));
        }
        if shape == 3 {
            run(&mut s, "timeline.edit", json!({"feature": "Block", "set": {"length": b1}}));
        } else {
            run(&mut s, "timeline.edit", json!({"feature": "Base", "set": {"length": l1}}));
            if shape >= 1 {
                run(&mut s, "timeline.edit", json!({"feature": "Leg1", "set": {"height": h1}}));
            }
        }
        run(&mut s, "component.activate", json!({"component": 0}));
        let original = shown(&s);
        let (way, copy, y) = match route {
            0 => {
                let names: Vec<String> = s.doc.features.iter().map(|f| f.name.clone()).collect();
                run(&mut s, "timeline.copy", json!({"features": names}));
                ("1 timeline.paste", s.execute("timeline.paste", &json!({"translate": [0, 90, 0]})).map(|_| shown(&s)[original.len()..].to_vec()), 90.0)
            }
            1 | 2 => {
                let way = if inside { "2 paste_new, own body" } else { "3 paste_new, body from outside" };
                (way, s.execute("component.paste_new", &json!({"component": "Part", "translate": [0, 90, 0]})).map(|_| shown(&s)[original.len()..].to_vec()), 90.0)
            }
            _ => {
                let part = s.doc.components.iter().find(|c| c.name == "Part").unwrap().id;
                let occurrence = s.doc.occurrence_of(part).unwrap().id;
                let copy = crate::ForeignCopy::of(&s, Vec::new(), vec![vec![occurrence]]).unwrap();
                let mut target = Session { foreign_copy: Some(std::sync::Arc::new(copy)), ..Session::default() };
                let way = if inside { "4 another design, own body" } else { "5 another design, body from outside" };
                (way, target.execute("component.paste_from_design", &json!({})).map(|_| shown(&target)), 0.0)
            }
        };
        let kind = ["bar cut", "L cut", "U cut", "join"][shape as usize];
        let row = tally.entry(format!("{way}, {kind}")).or_default();
        row[0] += 1;
        match copy {
            Err(e) => {
                row[3] += 1;
                eprintln!("PROBE {k} {way} {kind}: {e}");
            }
            Ok(copy) => {
                let same = copy.len() == original.len()
                    && copy.iter().zip(&original).all(|((v, p), (w, q))| (v - w).abs() < 1e-5 && (p[0] - q[0]).abs() < 1e-5 && (p[1] - q[1] - y).abs() < 1e-5 && (p[2] - q[2]).abs() < 1e-5);
                row[if same { 1 } else { 2 }] += 1;
                if !same {
                    eprintln!("PROBE {k} {way} {kind} differs: {original:?} {copy:?}");
                }
            }
        }
    }
    for (way, [all, same, differ, refused]) in &tally {
        eprintln!("PROBE TALLY {way}: {all} designs, {same} equal, {differ} different, {refused} refused");
    }
}
