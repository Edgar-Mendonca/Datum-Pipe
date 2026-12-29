//! Datum Pipe desktop shell: owns the open model, files, options and recovery, and talks to the
//! window. All calculation is in `datum-core`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod update;

use datum_core::doc::{Doc, Op};
use datum_core::model::{self, Model};
use datum_core::{bench, examples, geom::Geom, iso, library, solve, units};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_dialog::DialogExt;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Options {
    /// Minutes between recovery saves; 0 turns them off.
    autosave: u32,
    beta: bool,
    /// auto, light or dark.
    theme: String,
    open_last: bool,
    /// Display units for new models: SI or US.
    units: String,
    /// Stress-ratio colours: "rainbow" (blue to red) or "viridis" (colour-blind safe).
    contours: String,
    /// Show node numbers in the 3D view.
    labels: bool,
    /// The deformed shape's scale (0 = automatic).
    deform: f64,
    paper: String,
    landscape: bool,
    company: String,
    /// Analyze again after every edit (results stay current while you work).
    auto_analyze: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self { autosave: 5, beta: false, theme: "auto".into(), open_last: false, units: "SI".into(), contours: "rainbow".into(), labels: true, deform: 0.0, paper: "A4".into(), landscape: false, company: String::new(), auto_analyze: true }
    }
}

struct App {
    doc: Doc,
    opts: Options,
    /// The last analysis's results (0.8.6), for the workbook; written only for the model they are of.
    last: Option<solve::Results>,
    /// A .pcf import waiting for the window's Import (0.8.7), with its file's name.
    pending: Option<(datum_core::import::Imported, String)>,
}

struct St(Mutex<App>);

impl St {
    /// A command that panicked must not lock every later one out, so a poisoned lock is reused.
    fn lock(&self) -> std::sync::MutexGuard<'_, App> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}
type R<T> = Result<T, String>;

/// What the window needs after every change: the whole model (small: the mesh and results are
/// sent separately) and the document's state.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Out {
    m: Model,
    path: Option<String>,
    dirty: bool,
    undo: bool,
    redo: bool,
    created: Vec<u32>,
    /// What a damaged file lost or changed when it was opened.
    warnings: Vec<String>,
    /// The analysis geometry (bends as arcs) for the 3D view, or why it cannot be built yet.
    geom: Option<Geom>,
    geom_error: Option<String>,
    /// The pre-flight check: what is wrong or worth a look before an analysis, each with its node
    /// or element.
    preflight: Vec<datum_core::preflight::Issue>,
    /// The model's hash (what the analysis reads), to compare with the results' `model_hash`.
    hash: String,
}

fn out(a: &App) -> Out {
    let built = Geom::build(&a.doc.m);
    let preflight = datum_core::preflight::preflight_with(&a.doc.m, &built);
    let (geom, geom_error) = match built {
        Ok(g) => (Some(g), None),
        Err(e) => (None, Some(e)),
    };
    Out { m: a.doc.m.clone(), path: a.doc.path.clone(), dirty: a.doc.dirty, undo: a.doc.can_undo(), redo: a.doc.can_redo(), created: vec![], warnings: vec![], geom, geom_error, preflight, hash: datum_core::model::model_hash(&a.doc.m) }
}

fn dir(app: &AppHandle, data: bool) -> Option<PathBuf> {
    let d = if data { app.path().app_data_dir() } else { app.path().app_config_dir() }.ok()?;
    std::fs::create_dir_all(&d).ok()?;
    Some(d)
}

fn fresh(a: &App, mut m: Model) -> Model {
    if m.elements.is_empty() && (a.opts.units == "SI" || a.opts.units == "US") {
        m.units = a.opts.units.clone();
    }
    m
}

// ---------------------------------------------------------------- the model

#[tauri::command]
fn state(st: State<St>) -> Out {
    out(&st.lock())
}

#[tauri::command]
fn apply(st: State<St>, op: Op) -> R<Out> {
    let mut a = st.lock();
    let created = a.doc.apply(op)?;
    let notes = std::mem::take(&mut a.doc.notes);
    let mut o = out(&a);
    o.created = created;
    o.warnings = notes;
    Ok(o)
}

#[tauri::command]
fn history(st: State<St>, redo: bool) -> Out {
    let mut a = st.lock();
    if redo {
        a.doc.redo();
    } else {
        a.doc.undo();
    }
    out(&a)
}

#[tauri::command]
fn examples_list() -> Vec<examples::Example> {
    examples::list()
}

/// A new model: a worked example by id, or a blank one.
#[tauri::command]
fn new_model(app: AppHandle, st: State<St>, example: Option<String>) -> R<Out> {
    let mut a = st.lock();
    leave(&app, &a);
    let m = match example.as_deref() {
        Some(id) => examples::get(id).ok_or("That example does not exist.")?,
        None => Model::new(),
    };
    let m = fresh(&a, m);
    a.doc = Doc::new(m);
    Ok(out(&a))
}

/// Analyze the open model: every load case, stresses, support and nozzle loads. Runs off the
/// window's thread.
#[tauri::command]
async fn analyze(st: State<'_, St>) -> R<solve::Results> {
    let m = st.lock().doc.m.clone();
    let r = tauri::async_runtime::spawn_blocking(move || solve::analyze(&m)).await.map_err(|e| e.to_string())??;
    st.lock().last = Some(r.clone());
    Ok(r)
}

/// The results as an .xlsx workbook (0.8.6), as a data URL for the window's save dialog: the last
/// analysis's, only while it is still of the open model. The window gives its analysis status and
/// the cases and tables chosen; the date is now.
#[tauri::command]
async fn export_xlsx(st: State<'_, St>, info: datum_core::xlsx::Info) -> R<String> {
    let (m, r) = {
        let a = st.lock();
        let r = a.last.clone().filter(|r| r.model_hash == model::model_hash(&a.doc.m)).ok_or("The model changed since this analysis, or it has not been analysed: press F5, then save the workbook.")?;
        (a.doc.m.clone(), r)
    };
    let info = datum_core::xlsx::Info { date: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(), ..info };
    tauri::async_runtime::spawn_blocking(move || datum_core::xlsx::export(&m, &r, &info).map(|b| datum_core::xlsx::data_url(&b))).await.map_err(|e| e.to_string())?
}

/// The isometric drawing of the open model, at most `per_sheet` elements a sheet (0: one sheet).
#[tauri::command]
fn isometric(st: State<St>, per_sheet: usize) -> R<iso::Iso> {
    iso::draw(&st.lock().doc.m, per_sheet)
}

/// The verification benchmarks, solved now by this version's engine.
#[tauri::command]
async fn verification() -> R<Vec<bench::Check>> {
    tauri::async_runtime::spawn_blocking(bench::run).await.map_err(|e| e.to_string())
}

/// A fluid's state at p (Pa absolute) and T (K) (0.8.1): the window shows it, the engine works it out.
#[tauri::command]
fn fluid_state(fluid: datum_core::fluid::Fluid, p: f64, t: f64) -> R<datum_core::fluid::FluidState> {
    fluid.state(p, t)
}

/// The validation report (0.7.30): every benchmark solved now, as a printable document.
#[tauri::command]
async fn validation_report(date: String) -> R<String> {
    tauri::async_runtime::spawn_blocking(move || datum_core::validation::html(env!("CARGO_PKG_VERSION"), &date)).await.map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct Library {
    sizes: Vec<library::Size>,
    dn: Vec<library::DnSize>,
    dn_source: &'static str,
    materials: Vec<library::LibMaterial>,
    source: &'static str,
    springs: Vec<datum_core::model::SpringSize>,
}

/// The pipe sizes and schedules, and the materials library.
#[tauri::command]
fn library() -> Library {
    Library { sizes: library::sizes(), dn: library::dn_sizes(), dn_source: library::DN_SOURCE, materials: library::materials(), source: library::SIZE_SOURCE, springs: datum_core::model::typical_springs() }
}

/// How every quantity is shown in SI and US units (from the engine's unit table).
#[tauri::command]
fn unit_table() -> (Vec<units::Shown>, Vec<units::Shown>, Vec<units::Typed>) {
    (units::shown(false), units::shown(true), units::typed())
}

// ---------------------------------------------------------------- files

fn pick(app: &AppHandle, name: &str, exts: &[&str]) -> Option<PathBuf> {
    app.dialog().file().add_filter(name, exts).blocking_pick_file().and_then(|f| f.into_path().ok())
}

#[tauri::command]
async fn open(app: AppHandle, st: State<'_, St>, path: Option<String>) -> R<Option<Out>> {
    let Some(path) = path.map(PathBuf::from).or_else(|| pick(&app, "Datum Pipe model", &["dpipe"])) else { return Ok(None) };
    let text = std::fs::read_to_string(&path).map_err(|e| format!("Could not open {}: {e}", path.display()))?;
    let (m, warnings) = model::from_json(&text)?;
    remember(&app, &path);
    let mut a = st.lock();
    leave(&app, &a);
    a.doc = Doc::new(m);
    a.doc.path = Some(path.display().to_string());
    // 0.7.26: a file mended on opening is not the file on disk: it opens unsaved and without its
    // name, so a save asks for a new one and the original stays as it was.
    let mut warnings = warnings;
    if !warnings.is_empty() {
        a.doc.path = None;
        a.doc.mark_unsaved();
        warnings.push("Save it under a new name: the original file is kept as it was.".into());
    }
    let mut o = out(&a);
    o.warnings = warnings;
    Ok(Some(o))
}

/// What a .pcf import would make (0.8.7): the file's name and the import's reconciliation. The
/// model waits in the shell until the window says Import.
#[derive(Serialize)]
struct PcfPreview {
    file: String,
    report: datum_core::import::Reconcile,
}

/// File › Import, first step (0.8.7): reads a plain-text piping component file (.pcf) and imports
/// it, but keeps the model aside: nothing changes until `import_pcf`.
#[tauri::command]
async fn preview_pcf(app: AppHandle, st: State<'_, St>, path: Option<String>) -> R<Option<PcfPreview>> {
    let Some(path) = path.map(PathBuf::from).or_else(|| pick(&app, "Piping component file", &["pcf", "PCF", "txt"])) else { return Ok(None) };
    let bytes = std::fs::read(&path).map_err(|e| format!("Could not open {}: {e}", path.display()))?;
    let text = String::from_utf8_lossy(&bytes);
    let r = datum_core::import::pcf(&text)?;
    let file = path.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
    let report = r.report.clone();
    st.lock().pending = Some((r, file.clone()));
    Ok(Some(PcfPreview { file, report }))
}

/// File › Import, second step: the previewed model as a new, unsaved model.
#[tauri::command]
fn import_pcf(app: AppHandle, st: State<St>) -> R<Out> {
    let mut a = st.lock();
    let (r, file) = a.pending.take().ok_or("Nothing to import: choose the file again.")?;
    leave(&app, &a);
    a.doc = Doc::new(r.model);
    a.doc.mark_unsaved();
    let mut o = out(&a);
    let n = r.report.changes.len();
    let changes = match n { 0 => "no changes from the file".to_string(), 1 => "1 change from the file, listed in Messages".into(), n => format!("{n} changes from the file, listed in Messages") };
    o.warnings = std::iter::once(format!("Imported {} components from {file} with {changes}: check the schedules (Std wall), the material, the line conditions and the supports.", r.components)).chain(r.warnings).collect();
    Ok(o)
}

/// Compare with another model (0.8.7): reads a .dpipe file and compares the open model with it,
/// inputs and (when both analyse) results. Runs off the window's thread.
#[tauri::command]
async fn compare_with(app: AppHandle, st: State<'_, St>, path: Option<String>) -> R<Option<datum_core::compare::Comparison>> {
    let Some(path) = path.map(PathBuf::from).or_else(|| pick(&app, "Datum Pipe model", &["dpipe"])) else { return Ok(None) };
    let text = std::fs::read_to_string(&path).map_err(|e| format!("Could not open {}: {e}", path.display()))?;
    let (b, warnings) = model::from_json(&text)?;
    let a = st.lock().doc.m.clone();
    let file = path.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
    let mut c = tauri::async_runtime::spawn_blocking(move || datum_core::compare::compare(&a, &b)).await.map_err(|e| e.to_string())?;
    c.file = file;
    if !warnings.is_empty() {
        c.notes.insert(0, format!("The other file was damaged or older and was mended on reading ({} changes): it is compared as mended.", warnings.len()));
    }
    Ok(Some(c))
}

/// The open model's thermowells, checked (0.7.9).
#[tauri::command]
fn thermowell_check(st: State<St>) -> Vec<datum_core::thermowell::ThermowellCheck> {
    datum_core::thermowell::check_all(&st.lock().doc.m)
}

/// The open model's pressure vessels, checked.
#[tauri::command]
fn vessel_check(st: State<St>) -> Vec<datum_core::vessel::VesselCheck> {
    datum_core::vessel::check_all(&st.lock().doc.m)
}

/// The open model as a piping component file (.pcf), for the window to save.
#[tauri::command]
fn export_pcf(st: State<St>) -> R<String> {
    datum_core::export::pcf(&st.lock().doc.m)
}

#[tauri::command]
async fn save(app: AppHandle, st: State<'_, St>, as_new: bool) -> R<Option<Out>> {
    let (known, name) = {
        let a = st.lock();
        (a.doc.path.clone().filter(|_| !as_new), a.doc.m.name.clone())
    };
    let path = match known {
        Some(p) => PathBuf::from(p),
        None => match app.dialog().file().add_filter("Datum Pipe model", &["dpipe"]).set_file_name(format!("{name}.dpipe")).blocking_save_file() {
            Some(f) => f.into_path().map_err(|e| e.to_string())?,
            None => return Ok(None),
        },
    };
    let mut a = st.lock();
    write_whole(&path, model::to_json(&a.doc.m)).map_err(|e| format!("Could not save {}: {e}", path.display()))?;
    a.doc.path = Some(path.display().to_string());
    a.doc.mark_saved();
    remember(&app, &path);
    clear_recovery(&app);
    Ok(Some(out(&a)))
}

/// The isometric as a CAD drawing (`kind` "dxf" or "dwg"), saved where the user picks.
#[tauri::command]
async fn export_iso(app: AppHandle, st: State<'_, St>, kind: String, opts: datum_core::isocad::Opts, date: String) -> R<Option<String>> {
    // The model copied out, so the analysis behind the result tags does not hold the window.
    let m = st.lock().doc.m.clone();
    let d = datum_core::isocad::drawing(&m, &opts, &date)?;
    let bytes = if kind == "dwg" { datum_core::isocad::dwg(&d)? } else { datum_core::isocad::dxf(&d).into_bytes() };
    let name = m.name;
    let ext = if kind == "dwg" { "dwg" } else { "dxf" };
    let Some(path) = app.dialog().file().add_filter(ext.to_uppercase(), &[ext]).set_file_name(format!("{name} isometric.{ext}")).blocking_save_file().and_then(|f| f.into_path().ok()) else { return Ok(None) };
    write_whole(&path, bytes).map_err(|e| format!("Could not save {}: {e}", path.display()))?;
    Ok(Some(path.display().to_string()))
}

/// Saves a picture or a file the window made (SVG text, PNG data URL, CSV text).
#[tauri::command]
async fn save_file(app: AppHandle, name: String, data: String) -> R<Option<String>> {
    let ext = name.rsplit('.').next().unwrap_or("txt").to_string();
    let Some(path) = app.dialog().file().add_filter(ext.to_uppercase(), &[&ext]).set_file_name(&name).blocking_save_file().and_then(|f| f.into_path().ok()) else { return Ok(None) };
    let bytes = match data.strip_prefix("data:").and_then(|d| d.split_once(";base64,")) {
        Some((_, b64)) => base64_decode(b64)?,
        None => data.into_bytes(),
    };
    write_whole(&path, bytes).map_err(|e| format!("Could not save {}: {e}", path.display()))?;
    Ok(Some(path.display().to_string()))
}

/// Writes a file whole or not at all (0.7.20): into a temporary file beside it, then renamed over it,
/// so a crash, a power cut or a full disk while saving never leaves a cut-off model.
fn write_whole(path: &Path, bytes: impl AsRef<[u8]>) -> std::io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".saving");
    let tmp = PathBuf::from(tmp);
    let r = std::fs::write(&tmp, bytes).and_then(|_| std::fs::rename(&tmp, path));
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r
}

fn base64_decode(s: &str) -> R<Vec<u8>> {
    let val = |c: u8| match c {
        b'A'..=b'Z' => Some(c - b'A'),
        b'a'..=b'z' => Some(c - b'a' + 26),
        b'0'..=b'9' => Some(c - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    };
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0);
    for c in s.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=') {
        acc = acc << 6 | val(c).ok_or("The picture data is damaged.")? as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------- options, recovery, recent

fn options_file(app: &AppHandle) -> Option<PathBuf> {
    dir(app, false).map(|d| d.join("options.json"))
}

#[tauri::command]
fn options(st: State<St>) -> Options {
    st.lock().opts.clone()
}

#[tauri::command]
fn set_options(app: AppHandle, st: State<St>, opts: Options) -> Out {
    if let Some(f) = options_file(&app) {
        let _ = write_whole(&f, serde_json::to_string(&opts).unwrap_or_default());
    }
    let mut a = st.lock();
    a.opts = opts;
    out(&a)
}

#[derive(Serialize, Deserialize)]
struct Recovery {
    name: String,
    path: Option<String>,
    saved: String,
}

fn recovery_files(app: &AppHandle) -> Option<(PathBuf, PathBuf)> {
    dir(app, true).map(|d| (d.join("recovery.dpipe"), d.join("recovery.json")))
}

/// Leaving a model with changes the user chose not to save (they were asked first): its recovered
/// copy goes too, or a later start would offer it back (0.7.20). A model with nothing unsaved
/// leaves the recovery file alone (at start, the last file opens before a crash's copy is offered).
fn leave(app: &AppHandle, a: &App) {
    if a.doc.dirty {
        clear_recovery(app);
    }
}

fn clear_recovery(app: &AppHandle) {
    if let Some((a, b)) = recovery_files(app) {
        let _ = std::fs::remove_file(a);
        let _ = std::fs::remove_file(b);
    }
}

#[tauri::command]
fn autosave(app: AppHandle, st: State<St>) {
    let a = st.lock();
    if let (true, Some((file, meta))) = (a.doc.dirty, recovery_files(&app)) {
        let info = Recovery { name: a.doc.m.name.clone(), path: a.doc.path.clone(), saved: chrono::Local::now().format("%d-%b-%y %H:%M").to_string() };
        let _ = write_whole(&file, model::to_json(&a.doc.m));
        let _ = write_whole(&meta, serde_json::to_string(&info).unwrap_or_default());
    }
}

#[tauri::command]
fn recovery(app: AppHandle) -> Option<Recovery> {
    let (file, meta) = recovery_files(&app)?;
    file.exists().then_some(())?;
    serde_json::from_str(&std::fs::read_to_string(meta).ok()?).ok()
}

#[tauri::command]
fn recover(app: AppHandle, st: State<St>, keep: bool) -> R<Option<Out>> {
    let info = recovery(app.clone());
    let files = recovery_files(&app);
    if !keep {
        clear_recovery(&app);
        return Ok(None);
    }
    let (file, _) = files.ok_or("No recovered model was found.")?;
    let (m, warnings) = model::from_json(&std::fs::read_to_string(file).map_err(|e| e.to_string())?)?;
    let mut a = st.lock();
    a.doc = Doc::new(m);
    a.doc.path = info.and_then(|i| i.path);
    a.doc.mark_unsaved();
    let mut o = out(&a);
    o.warnings = warnings;
    Ok(Some(o))
}

fn recent_paths(app: &AppHandle) -> Vec<String> {
    options_file(app).map(|f| f.with_file_name("recent.json")).and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn remember(app: &AppHandle, path: &Path) {
    let p = path.display().to_string();
    let mut v = recent_paths(app);
    v.retain(|x| *x != p);
    v.insert(0, p);
    v.truncate(12);
    if let Some(f) = options_file(app).map(|f| f.with_file_name("recent.json")) {
        let _ = std::fs::write(f, serde_json::to_string(&v).unwrap_or_default());
    }
}

#[derive(Serialize)]
struct Recent {
    path: String,
    name: String,
    modified: String,
}

#[tauri::command]
fn recent(app: AppHandle) -> Vec<Recent> {
    recent_paths(&app)
        .into_iter()
        .filter_map(|p| {
            let m = std::fs::metadata(&p).ok()?.modified().ok()?;
            let modified = chrono::DateTime::<chrono::Local>::from(m).format("%d-%b-%y %H:%M").to_string();
            let name = Path::new(&p).file_stem()?.to_string_lossy().into_owned();
            Some(Recent { path: p, name, modified })
        })
        .collect()
}

#[tauri::command]
fn startup_file(app: AppHandle, st: State<St>) -> Option<String> {
    let last = || if st.lock().opts.open_last { recent_paths(&app).into_iter().find(|p| Path::new(p).exists()) } else { None };
    std::env::args().skip(1).find(|a| a.to_lowercase().ends_with(".dpipe")).or_else(last)
}

/// Opens one of the project's GitHub pages in the browser (only those).
#[tauri::command]
fn open_url(url: String) -> R<()> {
    if !url.starts_with("https://github.com/Edgar-Mendonca/Datum-Pipe") && !url.starts_with("https://edgar-mendonca.github.io/Datum") {
        return Err("Only the Datum GitHub pages can be opened.".into());
    }
    #[cfg(windows)]
    let r = std::process::Command::new("explorer").arg(&url).spawn();
    #[cfg(not(windows))]
    let r = std::process::Command::new("xdg-open").arg(&url).spawn();
    r.map(|_| ()).map_err(|e| e.to_string())
}

#[tauri::command]
fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[tauri::command]
fn quit(app: AppHandle) {
    clear_recovery(&app);
    app.exit(0);
}

#[tauri::command]
async fn check_update(st: State<'_, St>) -> R<update::Info> {
    let beta = st.lock().opts.beta;
    tauri::async_runtime::spawn_blocking(move || update::check(beta)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn install_update(app: AppHandle, url: String, sums: Option<String>) -> R<()> {
    tauri::async_runtime::spawn_blocking(move || update::install(&app, &url, sums.as_deref())).await.map_err(|e| e.to_string())?
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let opts: Options = options_file(app.handle()).and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
            let a = App { doc: Doc::new(Model::new()), opts, last: None, pending: None };
            let m = fresh(&a, Model::new());
            app.manage(St(Mutex::new(App { doc: Doc::new(m), ..a })));
            Ok(())
        })
        .on_window_event(|w, e| {
            if let WindowEvent::CloseRequested { api, .. } = e {
                if w.state::<St>().lock().doc.dirty {
                    api.prevent_close();
                    let _ = w.emit("close-requested", ());
                } else {
                    clear_recovery(w.app_handle());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            state, apply, history, examples_list, new_model, library, unit_table, analyze, verification, isometric, open, preview_pcf, import_pcf, compare_with, export_pcf, vessel_check, thermowell_check, export_iso, save, save_file,
            options, set_options, autosave, recovery, recover, recent, startup_file, open_url, version, quit, check_update, install_update, validation_report, fluid_state, export_xlsx
        ])
        .run(tauri::generate_context!())
        .expect("Datum Pipe failed to start");
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_save_replaces_the_file_whole_and_leaves_nothing_beside_it() {
        let dir = std::env::temp_dir().join(format!("dpipe-save-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("model.dpipe");
        super::write_whole(&f, "first").unwrap();
        super::write_whole(&f, "second, longer").unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "second, longer");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        // A save that cannot be written leaves the file as it was.
        assert!(super::write_whole(&dir.join("missing").join("x.dpipe"), "x").is_err());
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "second, longer");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
