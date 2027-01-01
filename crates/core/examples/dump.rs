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
    // 0.8.9: the L-bend with its hydrotest case turned off (the example has it): the pressure test's
    // longitudinal limit cannot be checked, so the test is incomplete.
    {
        let mut d = datum_core::doc::Doc::new(examples::get("lbend").expect("lbend"));
        let mut st = d.m.settings.clone();
        st.hydro = false;
        d.apply(datum_core::doc::Op::SetSettings { s: st, units: "SI".into() }).expect("hydrotest off");
        d.m.name = "A simple L-bend, no hydrotest case".into();
        models.insert("lbend_nohyd".into(), out(&d.m));
        results.insert("lbend_nohyd".into(), serde_json::to_value(solve::analyze(&d.m).expect("lbend")).unwrap());
    }
    // A large model for the window's speed checks (tests_ui/perf.cjs), not in the examples list.
    let big = examples::big(160);
    models.insert("big".into(), out(&big));
    results.insert("big".into(), serde_json::to_value(solve::analyze(&big).expect("big")).unwrap());
    // 0.8.7: the .pcf import's preview for a clean file and one with oddities, the model the odd one
    // makes, and a comparison of the L-bend with a hotter copy whose cycles and one support changed.
    let clean = datum_core::import::pcf(include_str!("../../../docs/examples/6-P-101.pcf")).expect("sample");
    let odd = datum_core::import::pcf(ODD).expect("odd");
    let mut odd_out = out(&odd.model);
    odd_out["warnings"] = json!(std::iter::once(format!("Imported {} components from odd.pcf with {} changes from the file, listed in Messages: check the schedules (Std wall), the material, the line conditions and the supports.", odd.components, odd.report.changes.len())).chain(odd.warnings.clone()).collect::<Vec<_>>());
    odd_out["dirty"] = json!(true);
    let lb = examples::get("lbend").unwrap();
    let mut hot = lb.clone();
    hot.conds[0].t[0] = datum_core::model::K0 + 300.0;
    hot.settings.cycles = 20000.0;
    hot.supports[1].tag = "A-30 rev B".into();
    let mut cmp = datum_core::compare::compare(&lb, &hot);
    cmp.file = "L-bend hot.dpipe".into();
    let fix = json!({
        "pcf_preview": { "clean": { "file": "6-P-101.pcf", "report": clean.report }, "odd": { "file": "odd.pcf", "report": odd.report } },
        "pcf_import": odd_out,
        "comparison": cmp,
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

/// A file with an unknown component, an outside diameter for a bore, a 3.2 mm gap and an eccentric
/// reducer (the UI checks of the import preview).
const ODD: &str = "UNITS-BORE MM\nUNITS-CO-ORDS MM\nUNITS-WEIGHT KGS\nPIPELINE-REFERENCE ODD-1\nPIPE\n    END-POINT 0 0 0 168.0\n    END-POINT 3000 0 0 168.0\nWIDGET\n    END-POINT 3000 0 0 150\n    END-POINT 3500 0 0 150\nPIPE\n    END-POINT 3503.2 0 0 150\n    END-POINT 6000 0 0 150\nREDUCER-ECCENTRIC\n    END-POINT 6000 0 0 150\n    END-POINT 6200 0 0 100\nPIPE\n    END-POINT 6200 0 0 100\n    END-POINT 8000 0 0 100\nSUPPORT\n    CO-ORDS 0 0 0 0\n    NAME ANC-1\nSUPPORT\n    CO-ORDS 8000 0 0 0\n    NAME ANC-2\n";
