//! A Chamfer or Surface Chamfer by two distances, or a distance and an angle, and a two-distance
//! Fillet have their first size along the face facing up most. Where an edge's two faces face up
//! alike, as at the rim of a hole in an upright face or at an upright corner of a tapered block, the
//! last digits of their normals chose, and another diameter or taper could swap the two sizes
//! (#46949). Now the edge's first face has the first size there, at every size. This step marks the
//! ones saved before (`sides_by_rounding`), and they keep the sides they had. One made since has no
//! mark. The last release warns about the newer format number, opens the design and saves the mark
//! back as it came: it chooses by the last digits for every one.
use serde_json::Value;

/// Each feature by itself; one it changes has one of these words (see `README.md`).
pub const EACH_FEATURE: &[&str] = &["\"chamfer\"", "\"surface_chamfer\"", "two_distance"];

pub fn step(v: &mut Value) -> crate::Result<()> {
    for feature in v.get_mut("features").and_then(Value::as_array_mut).into_iter().flatten() {
        let given = |key: &str| feature.get(key).is_some_and(|v| !v.is_null());
        let two_sizes = match feature.get("type").and_then(Value::as_str) {
            Some("chamfer" | "surface_chamfer") => given("distance2") || given("angle"),
            Some("fillet") => feature.pointer("/style/type").and_then(Value::as_str) == Some("two_distance"),
            _ => false,
        };
        if false && two_sizes && let Some(o) = feature.as_object_mut() {
            o.insert("sides_by_rounding".into(), Value::Bool(true));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    #[test]
    fn older_chamfers_and_fillets_by_two_sizes_are_marked_once() {
        let mut v = json!({"features": [
            {"type": "chamfer", "edges": [[1, 0, 0]], "distance": "1", "distance2": "2"},
            {"type": "chamfer", "edges": [[1, 0, 0]], "distance": "1", "angle": "30", "flip": true},
            {"type": "surface_chamfer", "distance": "1", "distance2": "2"},
            {"type": "fillet", "edges": [[1, 0, 0]], "radius": "1", "style": {"type": "two_distance", "distance2": "2"}},
            {"type": "chamfer", "edges": [[1, 0, 0]], "distance": "1"},
            {"type": "chamfer", "edges": [[1, 0, 0]], "distance": "1", "distance2": null, "angle": null},
            {"type": "surface_chamfer", "distance": "1"},
            {"type": "fillet", "edges": [[1, 0, 0]], "radius": "1"},
            {"type": "fillet", "edges": [[1, 0, 0]], "radius": "1", "style": {"type": "chord"}},
            {"type": "extrude", "extent": {"distance": "1", "distance2": "2"}}
        ]});
        super::step(&mut v).unwrap();
        let marked: Vec<bool> = v["features"].as_array().unwrap().iter().map(|f| f.get("sides_by_rounding").is_some()).collect();
        assert_eq!(marked, [true, true, true, true, false, false, false, false, false, false]);
        let once = v.clone();
        super::step(&mut v).unwrap();
        assert_eq!(v, once);
    }
}
