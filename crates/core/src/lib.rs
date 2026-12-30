//! Datum Pipe engine: the piping model and its edits, the pipe and material library, units, the
//! load cases, and (from 0.1.1) the 3D pipe element solver, code checks, isometrics, the report
//! data and the verification benchmarks. Pure Rust; the window only shows what this computes.

// Numerical code reads best with index loops and explicit NaN-rejecting comparisons.
#![allow(clippy::needless_range_loop, clippy::too_many_arguments, clippy::type_complexity, clippy::neg_cmp_op_on_partial_ord)]

pub mod basis;
pub mod bench;
pub mod cases;
pub mod code;
pub mod compare;
pub mod doc;
pub mod elements;
pub mod equip;
pub mod flange;
pub mod examples;
pub mod fluid;
pub mod if97_data;
pub mod export;
pub mod geom;
pub mod import;
pub mod iso;
pub mod isocad;
mod hardening;
pub mod library;
pub mod mat;
pub mod relief;
pub mod schedule;
pub mod model;
pub mod preflight;
pub mod pressure;
pub mod solve;
pub mod soil;
pub mod thermowell;
pub mod sparse;
pub mod vessel;
pub mod units;
pub mod validation;
pub mod xlsx;
mod worked;
