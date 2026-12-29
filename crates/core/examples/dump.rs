//! Writes the engine's real output for the UI tests (tests_ui/fixture.json):
//! cargo run -q -p datum-core --example dump > tests_ui/fixture.json
use datum_core::{bench, examples, geom::Geom, iso, library, solve, units};
use serde_json::json;

fn main() {
    let out = |m: &datum_core::model::Model| {
        let built = Geom::build(m);
        let pf = datum_core::preflight::preflight_with(m, &built);
        let (g, e) = match built { Ok(g) => (Some(g), None), Err(e) => (None, Some(e)) };
        json!({ "m": m, "path": null, "dirty": false, "undo": false, "redo": false, "created": [], "warnings": [], "geom": g, "geom_error": e, "preflight": pf, "hash": datum_core::model::model_hash(m) })
    };
    let mut results = serde_json::Map::new();
    let mut isos = serde_json::Map::new();
    let mut models = serde_json::Map::new();
    let mut vessels = serde_json::Map::new();
    let mut wells = serde_json::Map::new();
    for e in examples::list() {
        let m = examples::get(e.id).expect("example");
        if let Ok(r) = solve::analyze(&m) {
            results.insert(e.id.to_string(), serde_json::to_value(r).unwrap());
        }
        isos.insert(e.id.to_string(), serde_json::to_value(iso::draw(&m, 40).unwrap()).unwrap());
        models.insert(e.id.to_string(), out(&m));
        vessels.insert(e.id.to_string(), serde_json::to_value(datum_core::vessel::check_all(&m)).unwrap());
        wells.insert(e.id.to_string(), serde_json::to_value(datum_core::thermowell::check_all(&m)).unwrap());
    }
    // A large model for the window's speed checks (tests_ui/perf.cjs), not in the examples list.
    let big = examples::big(160);
    models.insert("big".into(), out(&big));
    results.insert("big".into(), serde_json::to_value(solve::analyze(&big).expect("big")).unwrap());
    let fix = json!({
        "examples_list": examples::list(),
        "models": models,
        "results": results,
        "iso": isos,
        "vessels": vessels,
        "thermowells": wells,
        "verification": bench::run(),
        "validation_report": datum_core::validation::html("test", "today"),
        "fluid_state": datum_core::fluid::Fluid::default().state(10e5, 273.15 + 180.0).unwrap(),
        "unit_table": (units::shown(false), units::shown(true), units::typed()),
        "library": { "sizes": library::sizes(), "dn": library::dn_sizes(), "dn_source": library::DN_SOURCE, "materials": library::materials(), "source": library::SIZE_SOURCE, "springs": datum_core::model::typical_springs() },
    });
    println!("{}", serde_json::to_string(&fix).unwrap());
}
