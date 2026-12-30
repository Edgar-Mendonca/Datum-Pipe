//! The validation report (0.7.30): one printable document for a project's file, with what this
//! version calculates, every benchmark solved by it against its independent reference, and what
//! is not validated. Written by the engine from the same checks as Help › Verification, so it is
//! always true for the version that writes it.

use crate::bench::{run, Check};

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// What the app calculates, as the report states it.
const SCOPE: &[&str] = &[
    "Piping flexibility and stress by the stiffness method: straight pipe and bends as 3D beams with shear, bends with their flexibility factor, tees, reducers, rigid parts, expansion joints; supports with stiffness, gaps, one-way action and friction, springs and hangers; soil springs for buried pipe.",
    "Code stresses using the published equations of the process piping code (ASME B31.3), the power piping code (ASME B31.1) or the European piping standard (EN 13480-3): sustained, displacement stress range, occasional; minimum wall for pressure, with walls that need special consideration (D/6, P/(SE) > 0.385) given Lamé's stresses, and the high pressure wall (Chapter IX).",
    "Pipe under external pressure (vacuum, a jacket's core): elastic collapse between stiffeners, collapse with yield and ovality as a screening, and the code's check with your chart factors; the pressure test's minimum and its yield and rating limits, hydrostatic or pneumatic.",
    "Load cases: weight, pressure, temperature and imposed movements of up to nine operating cases, hydrotest, cold spring, wind, static seismic, relief valve thrust, combinations; every operating case with the occasional loads; support loads also at the hot modulus.",
    "Dynamics: natural modes (lumped masses, spans divided for the dynamics where needed), response spectrum (CQC, missing mass), harmonic response.",
    "Equipment nozzles against published criteria, flange leakage by the equivalent pressure method, vessels (shells, heads, nozzles, saddles, skirts, flanges, external pressure), thermowells.",
];

/// What is not validated or not checked, in plain words.
const LIMITS: &[&str] = &[
    "Stress intensification and flexibility factors are the h-based expressions from Markl's fatigue tests unless you give your own; editions that take them from ASME B31J give other values, mostly at tees.",
    "Allowable stresses are your inputs; the library's are typical values, not a code's tabulated ones. The report's basis says which you used.",
    "Branch reinforcement at tees and the pressure ratings of fittings, flanges and valves are not checked.",
    "External pressure: the code check needs the chart factors A and B from your code edition (none are in the app); stiffening rings, bends' ovality and axial compression with the pressure are not checked. The collapse with yield and ovality is a screening, not a code allowable.",
    "Local stresses in vessel shells at nozzles are not calculated (the vessel nozzle's flexibility is your input).",
    "Buried pipe: the codes' own rules for restrained buried pipe are not applied.",
    "The natural modes use lumped masses without rotary inertia; one-way supports and gaps are taken as touching (installed) or as the chosen operating case left them, and friction is left out, in the dynamics.",
    "The public piping benchmark problems published by nuclear regulators (whole lines with modes and spectra) are not yet in the set below; the dynamics are checked against closed-form results.",
    "Nothing here is a certification. Results must be checked by a qualified engineer against the code edition that applies to the project.",
];

/// The report as a self-contained HTML document. `date` as the caller writes it.
pub fn html(version: &str, date: &str) -> String {
    html_of(&run(), version, date)
}

pub fn html_of(rows: &[Check], version: &str, date: &str) -> String {
    let pass = rows.iter().filter(|r| r.pass).count();
    let groups = {
        let mut g: Vec<u32> = rows.iter().map(|r| r.bench).collect();
        g.dedup();
        g.len()
    };
    let mut o = String::new();
    o.push_str("<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>Datum Pipe ");
    o.push_str(&esc(version));
    o.push_str(" validation report</title><style>body{font:10pt/1.4 'IBM Plex Sans',Arial,sans-serif;margin:18mm;color:#1d1d1b}h1{font-size:16pt;margin:0 0 4pt}h2{font-size:12pt;margin:16pt 0 4pt}table{border-collapse:collapse;width:100%;font-size:8pt}th,td{border-bottom:1px solid #ccc;padding:2pt 4pt;text-align:left;vertical-align:top}td.r,th.r{text-align:right;font-family:'IBM Plex Mono',monospace;white-space:nowrap}.fail{color:#b00020;font-weight:600}.muted{color:#666}ul{margin:4pt 0 0 14pt;padding:0}@media print{body{margin:0}tr{break-inside:avoid}}</style></head><body>");
    o.push_str(&format!("<h1>Datum Pipe {}: validation report</h1><p class=\"muted\">Written {} by the version it describes. Every check below was solved by this version's engine just now and compared with a reference worked out independently (by hand, closed-form theory or statics); the same checks run as tests before every release.</p>", esc(version), esc(date)));
    o.push_str(&format!("<h2>1. Result</h2><p><b>{pass} of {} checks pass</b>, in {groups} benchmarks.{}</p>", rows.len(), if pass == rows.len() { "" } else { " <span class=\"fail\">Some checks fail: do not use this version for design.</span>" }));
    o.push_str("<h2>2. What this version calculates</h2><ul>");
    for s in SCOPE {
        o.push_str(&format!("<li>{}</li>", esc(s)));
    }
    o.push_str("</ul><h2>3. Benchmarks</h2><table><thead><tr><th>#</th><th>Benchmark</th><th>Quantity</th><th class=\"r\">Datum Pipe</th><th class=\"r\">Reference</th><th class=\"r\">Error</th><th class=\"r\">Tolerance</th><th>Reference from</th><th></th></tr></thead><tbody>");
    for r in rows {
        o.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td class=\"r\">{:.6e}</td><td class=\"r\">{:.6e}</td><td class=\"r\">{}</td><td class=\"r\">{:.0e}</td><td>{}</td><td{}>{}</td></tr>",
            r.bench,
            esc(&r.name),
            esc(&r.quantity),
            r.result,
            r.reference,
            if r.error < 1e-12 { "&lt; 1e-12".to_string() } else { format!("{:.1e}", r.error) },
            r.tolerance,
            esc(&r.source),
            if r.pass { "" } else { " class=\"fail\"" },
            if r.pass { "pass" } else { "FAIL" }
        ));
    }
    o.push_str("</tbody></table><p class=\"muted\">SI base units (m, N, Pa, K, kg, s). Error: relative to the reference (absolute where the reference is 0).</p><h2>4. Not validated, or not checked</h2><ul>");
    for s in LIMITS {
        o.push_str(&format!("<li>{}</li>", esc(s)));
    }
    o.push_str("</ul></body></html>\n");
    o
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_validation_report_lists_every_check_and_says_when_one_fails() {
        let mut rows = crate::bench::run();
        let doc = super::html_of(&rows, "9.9.9", "today");
        assert!(doc.starts_with("<!DOCTYPE html>") && doc.contains(&format!("{} of {} checks pass", rows.len(), rows.len())));
        assert_eq!(doc.matches("<tr><td>").count(), rows.len());
        assert!(doc.contains("Not validated") && !doc.contains("FAIL"));
        rows[0].pass = false;
        let doc = super::html_of(&rows, "9.9.9", "today");
        assert!(doc.contains("do not use this version") && doc.contains(">FAIL<"));
    }
}
