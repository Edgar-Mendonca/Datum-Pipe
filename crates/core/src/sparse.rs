//! Datum Mesh's linear solver (copied), with several load cases per factorisation added: the
//! stiffness entries as triplets, supports by elimination (held degrees of freedom are removed and
//! may have prescribed values), and a sparse Cholesky factorisation from faer (MIT) with a
//! fill-reducing ordering.

use faer::linalg::solvers::Solve;
use faer::sparse::{SparseColMat, Triplet};
use faer::{Mat, Side};

/// The largest answer to the mechanism probe (on the stiffness scaled to a unit diagonal) that is
/// not a mechanism.
const PROBE_LIMIT: f64 = 1e15;

/// A symmetric system K u = f with n unknowns, built from (row, col, value) entries; repeated
/// entries add up.
#[derive(Default)]
pub struct System {
    pub n: usize,
    pub k: Vec<(usize, usize, f64)>,
    pub f: Vec<f64>,
}

/// How the solve went, for the solver report.
#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct Stats {
    /// Unknowns solved for (after supports are removed).
    pub equations: usize,
    /// Stored entries of the reduced stiffness matrix (lower triangle).
    pub nonzeros: usize,
    /// ‖K u − f‖ / ‖f‖ on the free unknowns.
    pub residual: f64,
    pub ms: f64,
}

impl System {
    pub fn new(n: usize) -> System {
        System { n, k: Vec::new(), f: vec![0.0; n] }
    }
    pub fn add(&mut self, i: usize, j: usize, v: f64) {
        if v != 0.0 {
            self.k.push((i, j, v));
        }
    }

    /// K u for the whole system (reactions are K u − f at held unknowns).
    pub fn mul(&self, u: &[f64]) -> Vec<f64> {
        let mut out = vec![0.0; self.n];
        for &(i, j, v) in &self.k {
            out[i] += v * u[j];
        }
        out
    }

    /// Solve with the unknowns in `held` fixed at the values in `fixed` (same length as n; only
    /// held entries are read). Returns the full solution. An error means the model can move
    /// without resistance (a mechanism) or the stiffness is not positive.
    pub fn solve(&self, held: &[bool], fixed: &[f64]) -> Result<(Vec<f64>, Stats), String> {
        let (mut u, st) = self.solve_many(held, &[(self.f.clone(), fixed.to_vec())])?;
        Ok((u.remove(0), st))
    }

    /// Several right-hand sides (load, prescribed values) with one factorisation: the load cases
    /// of one model. `self.f` is not used. The residual reported is the largest of the cases.
    pub fn solve_many(&self, held: &[bool], cases: &[(Vec<f64>, Vec<f64>)]) -> Result<(Vec<Vec<f64>>, Stats), String> {
        let t0 = std::time::Instant::now();
        let mut map = vec![usize::MAX; self.n];
        let mut m = 0;
        for i in 0..self.n {
            if !held[i] {
                map[i] = m;
                m += 1;
            }
        }
        let base = |fixed: &[f64]| -> Vec<f64> { (0..self.n).map(|i| if held[i] { fixed[i] } else { 0.0 }).collect() };
        if m == 0 {
            return Ok((cases.iter().map(|c| base(&c.1)).collect(), Stats { ms: t0.elapsed().as_secs_f64() * 1e3, ..Default::default() }));
        }
        let mut tri = Vec::with_capacity(self.k.len());
        let mut diag = vec![0.0f64; m];
        // Entries that couple free unknowns to held ones, for the prescribed values.
        let mut coupled: Vec<(usize, usize, f64)> = vec![];
        for &(i, j, v) in &self.k {
            match (map[i], map[j]) {
                (a, b) if a != usize::MAX && b != usize::MAX => {
                    if a >= b {
                        tri.push(Triplet::new(a, b, v));
                    }
                    if a == b {
                        diag[a] += v;
                    }
                }
                (a, usize::MAX) if a != usize::MAX => coupled.push((a, j, v)),
                _ => {}
            }
        }
        // The free unknowns, back to the full numbering (to say where a mechanism is).
        let inv: Vec<usize> = (0..self.n).filter(|&i| map[i] != usize::MAX).collect();
        if let Some(a) = diag.iter().position(|d| !(*d > 0.0 && d.is_finite())) {
            return Err(mechanism(Some(inv[a])));
        }
        let a = SparseColMat::<usize, f64>::try_new_from_triplets(m, m, &tri).map_err(|e| format!("Could not build the stiffness matrix: {e:?}"))?;
        let nonzeros = a.compute_nnz();
        let llt = match a.sp_cholesky(Side::Lower) {
            Ok(l) => l,
            // Not positive definite: find where with a slightly stiffened copy, whose answer to the
            // probe load is largest at the unknown nothing holds.
            Err(_) => return Err(mechanism(locate(m, &tri, &diag).map(|a| inv[a]))),
        };
        // Column 0.. are the loads; the last a probe on the matrix scaled to a unit diagonal
        // (D^-1/2 K D^-1/2, solved as K y = D^1/2 1 and read as D^1/2 y), whose answer is about 1 in
        // a compact model, larger in long chains of members, and enormous when rounding hid a zero
        // pivot (a mechanism). 0.8.4: it was K⁻¹ D 1, which changes with the units and the size of
        // the model (rotations against translations); the scaled one does not.
        let nc = cases.len();
        let mut b = Mat::<f64>::zeros(m, nc + 1);
        for (c, (f, fixed)) in cases.iter().enumerate() {
            for i in 0..self.n {
                if map[i] != usize::MAX {
                    b[(map[i], c)] += f[i];
                }
            }
            for &(a, j, v) in &coupled {
                if fixed[j] != 0.0 {
                    b[(a, c)] -= v * fixed[j];
                }
            }
        }
        let sq: Vec<f64> = diag.iter().map(|d| d.sqrt()).collect();
        for i in 0..m {
            b[(i, nc)] = sq[i];
        }
        let x = llt.solve(&b);
        // A member split into n pieces answers about n⁴; a singular matrix far more.
        let probe = |i: usize| sq[i] * x[(i, nc)];
        if (0..m).any(|i| !(probe(i).abs() < PROBE_LIMIT)) {
            let worst = (0..m).max_by(|&i, &j| probe(i).abs().total_cmp(&probe(j).abs()));
            return Err(mechanism(worst.map(|a| inv[a])));
        }
        let mut out = vec![];
        let mut worst = 0.0f64;
        for (c, (f, fixed)) in cases.iter().enumerate() {
            let mut u = base(fixed);
            for i in 0..self.n {
                if map[i] != usize::MAX {
                    u[i] = x[(map[i], c)];
                }
            }
            if !u.iter().all(|v| v.is_finite()) {
                return Err(mechanism(None));
            }
            // Iterative refinement with the same factors: long chains of members lose digits to
            // rounding, and two steps win them back.
            for _ in 0..2 {
                let ku = self.mul(&u);
                let mut r = Mat::<f64>::zeros(m, 1);
                for i in 0..self.n {
                    if map[i] != usize::MAX {
                        r[(map[i], 0)] = f[i] - ku[i];
                    }
                }
                let dx = llt.solve(&r);
                for i in 0..self.n {
                    if map[i] != usize::MAX {
                        u[i] += dx[(map[i], 0)];
                    }
                }
            }
            let ku = self.mul(&u);
            let (mut r2, mut f2) = (0.0, 0.0);
            for i in 0..self.n {
                if map[i] != usize::MAX {
                    r2 += (ku[i] - f[i]).powi(2);
                    f2 += f[i].powi(2) + ku[i].powi(2);
                }
            }
            worst = worst.max(if f2 > 0.0 { (r2 / f2).sqrt() } else { r2.sqrt() });
            out.push(u);
        }
        Ok((out, Stats { equations: m, nonzeros, residual: worst, ms: t0.elapsed().as_secs_f64() * 1e3 }))
    }
}

impl System {
    /// The lowest `count` natural modes of K φ = ω² M φ with M the diagonal `mass` (0 where an
    /// unknown has no mass, as rotations with lumped masses), the `held` unknowns fixed: subspace
    /// iteration (K factorised once; trial vectors K⁻¹ M X made M-orthonormal; the small projected
    /// problem solved by Jacobi rotations) until the eigenvalues settle. Returns (ω², φ) with
    /// φᵀ M φ = 1, lowest first.
    pub fn modes(&self, held: &[bool], mass: &[f64], count: usize) -> Result<Vec<(f64, Vec<f64>)>, String> {
        let mut map = vec![usize::MAX; self.n];
        let mut m = 0;
        for i in 0..self.n {
            if !held[i] {
                map[i] = m;
                m += 1;
            }
        }
        let inv: Vec<usize> = (0..self.n).filter(|&i| map[i] != usize::MAX).collect();
        let mf: Vec<f64> = inv.iter().map(|&i| mass[i]).collect();
        let massive: Vec<usize> = (0..m).filter(|&i| mf[i] > 0.0).collect();
        let p = count.min(massive.len());
        if p == 0 || m == 0 {
            return Ok(vec![]);
        }
        let mut tri = vec![];
        let mut diag = vec![0.0f64; m];
        for &(i, j, v) in &self.k {
            let (a, b) = (map[i], map[j]);
            if a != usize::MAX && b != usize::MAX {
                if a >= b {
                    tri.push(Triplet::new(a, b, v));
                }
                if a == b {
                    diag[a] += v;
                }
            }
        }
        if let Some(a) = diag.iter().position(|d| !(*d > 0.0 && d.is_finite())) {
            return Err(mechanism(Some(inv[a])));
        }
        let a = SparseColMat::<usize, f64>::try_new_from_triplets(m, m, &tri).map_err(|e| format!("Could not build the stiffness matrix: {e:?}"))?;
        let llt = a.sp_cholesky(Side::Lower).map_err(|_| mechanism(locate(m, &tri, &diag).map(|a| inv[a])))?;
        let q = (2 * p).min(p + 8).min(massive.len());
        // Starting vectors: the masses, then unit vectors where mass over stiffness is largest.
        let mut order = massive.clone();
        order.sort_by(|&i, &j| (mf[j] / diag[j]).total_cmp(&(mf[i] / diag[i])));
        let mut x: Vec<Vec<f64>> = vec![mf.clone()];
        for &i in order.iter().take(q - 1) {
            let mut v = vec![0.0; m];
            v[i] = 1.0;
            x.push(v);
        }
        let solve = |cols: &[Vec<f64>]| -> Vec<Vec<f64>> {
            let mut b = Mat::<f64>::zeros(m, cols.len());
            for (c, v) in cols.iter().enumerate() {
                for i in 0..m {
                    b[(i, c)] = v[i];
                }
            }
            let s = llt.solve(&b);
            (0..cols.len()).map(|c| (0..m).map(|i| s[(i, c)]).collect()).collect()
        };
        let mdot = |a: &[f64], b: &[f64]| -> f64 { (0..m).map(|i| a[i] * mf[i] * b[i]).sum() };
        let dot = |a: &[f64], b: &[f64]| -> f64 { a.iter().zip(b).map(|(x, y)| x * y).sum() };
        let mut lam_old = vec![f64::INFINITY; q];
        let mut result = vec![];
        for _iter in 0..80 {
            // Y = M X; X̄ = K⁻¹ Y, so K X̄ = Y.
            let y: Vec<Vec<f64>> = x.iter().map(|v| (0..m).map(|i| mf[i] * v[i]).collect()).collect();
            let mut xb = solve(&y);
            let mut kx = y;
            // M-orthonormalise X̄ (Gram–Schmidt), doing the same to K X̄.
            let mut keep: Vec<usize> = vec![];
            for c in 0..xb.len() {
                for &k in &keep {
                    let r = mdot(&xb[c], &xb[k]);
                    for i in 0..m {
                        xb[c][i] -= r * xb[k][i];
                        kx[c][i] -= r * kx[k][i];
                    }
                }
                let nrm = mdot(&xb[c], &xb[c]).sqrt();
                if nrm > 1e-300 && nrm.is_finite() {
                    for i in 0..m {
                        xb[c][i] /= nrm;
                        kx[c][i] /= nrm;
                    }
                    keep.push(c);
                }
            }
            let xb: Vec<Vec<f64>> = keep.iter().map(|&c| xb[c].clone()).collect();
            let kx: Vec<Vec<f64>> = keep.iter().map(|&c| kx[c].clone()).collect();
            let qq = xb.len();
            // The projected stiffness Kr = X̄ᵀ K X̄ (M-orthonormal basis: Mr = I).
            let mut kr = vec![vec![0.0; qq]; qq];
            for a in 0..qq {
                for b in a..qq {
                    let v = (dot(&xb[a], &kx[b]) + dot(&xb[b], &kx[a])) / 2.0;
                    kr[a][b] = v;
                    kr[b][a] = v;
                }
            }
            let (lam, vecs) = jacobi(kr);
            let mut idx: Vec<usize> = (0..qq).collect();
            idx.sort_by(|&a, &b| lam[a].total_cmp(&lam[b]));
            x = idx.iter().map(|&k| (0..m).map(|i| (0..qq).map(|c| xb[c][i] * vecs[c][k]).sum()).collect()).collect();
            let lam_s: Vec<f64> = idx.iter().map(|&k| lam[k]).collect();
            let settled = (0..p.min(qq)).all(|k| ((lam_s[k] - lam_old[k]) / lam_s[k]).abs() < 1e-11);
            lam_old = lam_s.clone();
            lam_old.resize(q, f64::INFINITY);
            result = (0..p.min(qq)).map(|k| (lam_s[k], x[k].clone())).collect();
            if settled {
                break;
            }
        }
        Ok(result.into_iter().map(|(l, v)| {
            let mut full = vec![0.0; self.n];
            for (k, &i) in inv.iter().enumerate() {
                full[i] = v[k];
            }
            (l, full)
        }).collect())
    }
}

/// Eigenvalues and eigenvectors (columns) of a small symmetric matrix by cyclic Jacobi rotations.
pub fn jacobi(mut a: Vec<Vec<f64>>) -> (Vec<f64>, Vec<Vec<f64>>) {
    let n = a.len();
    let mut v = vec![vec![0.0; n]; n];
    for i in 0..n {
        v[i][i] = 1.0;
    }
    for _sweep in 0..100 {
        let off: f64 = (0..n).flat_map(|i| (0..n).filter(move |&j| j != i).map(move |j| (i, j))).map(|(i, j)| a[i][j] * a[i][j]).sum();
        let tot: f64 = (0..n).map(|i| a[i][i] * a[i][i]).sum::<f64>() + off;
        if off <= 1e-30 * tot.max(1e-300) {
            break;
        }
        for p in 0..n {
            for q in p + 1..n {
                if a[p][q].abs() < 1e-300 {
                    continue;
                }
                let theta = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
                let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
                let t = if theta == 0.0 { 1.0 } else { t };
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for k in 0..n {
                    let (akp, akq) = (a[k][p], a[k][q]);
                    a[k][p] = c * akp - s * akq;
                    a[k][q] = s * akp + c * akq;
                }
                for k in 0..n {
                    let (apk, aqk) = (a[p][k], a[q][k]);
                    a[p][k] = c * apk - s * aqk;
                    a[q][k] = s * apk + c * aqk;
                }
                for k in 0..n {
                    let (vkp, vkq) = (v[k][p], v[k][q]);
                    v[k][p] = c * vkp - s * vkq;
                    v[k][q] = s * vkp + c * vkq;
                }
            }
        }
    }
    ((0..n).map(|i| a[i][i]).collect(), v)
}

/// The message for a model that can move freely; with the unknown it is free at, marked
/// "[dof n]" for the caller to turn into a node and a direction.
fn mechanism(dof: Option<usize>) -> String {
    let at = dof.map(|d| format!(" [dof {d}]")).unwrap_or_default();
    format!("The model can move without resistance{at}: add supports so it cannot slide or turn as a whole, and check that every part is connected.")
}

/// Where a matrix that is not positive definite is free: factorise it stiffened by 1e-9 of its
/// diagonal and load it with its diagonal; the largest answer is the free unknown.
fn locate(m: usize, tri: &[Triplet<usize, usize, f64>], diag: &[f64]) -> Option<usize> {
    let mut t2: Vec<Triplet<usize, usize, f64>> = tri.to_vec();
    let top = diag.iter().cloned().fold(0.0f64, |a, b| a.max(b.abs())).max(1.0);
    for (i, d) in diag.iter().enumerate() {
        t2.push(Triplet::new(i, i, 1e-9 * d.abs().max(1e-6 * top)));
    }
    let a = SparseColMat::<usize, f64>::try_new_from_triplets(m, m, &t2).ok()?;
    let llt = a.sp_cholesky(Side::Lower).ok()?;
    let mut b = Mat::<f64>::zeros(m, 1);
    for i in 0..m {
        b[(i, 0)] = diag[i].abs().max(1e-6 * top);
    }
    let x = llt.solve(&b);
    (0..m).max_by(|&i, &j| x[(i, 0)].abs().total_cmp(&x[(j, 0)].abs()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chain_of_springs() {
        // Three springs in a row, k = 1, 2, 4; the left end held, 1 N pulling the right end:
        // extensions 1, 1/2, 1/4, so the end moves 1.75.
        let mut s = System::new(4);
        for (a, k) in [(0, 1.0), (1, 2.0), (2, 4.0)] {
            s.add(a, a, k);
            s.add(a + 1, a + 1, k);
            s.add(a, a + 1, -k);
            s.add(a + 1, a, -k);
        }
        s.f[3] = 1.0;
        let held = [true, false, false, false];
        let (u, st) = s.solve(&held, &[0.0; 4]).unwrap();
        assert!((u[3] - 1.75).abs() < 1e-12 && st.equations == 3 && st.residual < 1e-12);
        // A prescribed end movement instead of the force.
        let mut s2 = System { f: vec![0.0; 4], ..s };
        s2.f[3] = 0.0;
        let (u, _) = s2.solve(&[true, false, false, true], &[0.0, 0.0, 0.0, 1.75]).unwrap();
        assert!((u[1] - 1.0).abs() < 1e-12);
        // Nothing held: the chain floats away.
        assert!(s2.solve(&[false; 4], &[0.0; 4]).is_err());
    }

    /// A plane cantilever of n beam elements of length h (unknowns u, v, θ at each node), with the
    /// section of a 6" pipe scaled with the length (A × s², I × s⁴), held at node 0 (all three, or
    /// only v and θ when `free_axial`), loaded at its tip.
    fn cantilever(n: usize, s: f64, free_axial: bool) -> Result<Vec<f64>, String> {
        let (e, a, i, h) = (2e11, 5.6e-3 * s * s, 1.17e-5 * s.powi(4), 0.5 * s);
        let mut k = System::new(3 * (n + 1));
        let (ka, kb) = (e * a / h, e * i / h.powi(3));
        for el in 0..n {
            let d = [3 * el, 3 * el + 1, 3 * el + 2, 3 * el + 3, 3 * el + 4, 3 * el + 5];
            let m = [
                [ka, 0.0, 0.0, -ka, 0.0, 0.0],
                [0.0, 12.0 * kb, 6.0 * kb * h, 0.0, -12.0 * kb, 6.0 * kb * h],
                [0.0, 6.0 * kb * h, 4.0 * kb * h * h, 0.0, -6.0 * kb * h, 2.0 * kb * h * h],
                [-ka, 0.0, 0.0, ka, 0.0, 0.0],
                [0.0, -12.0 * kb, -6.0 * kb * h, 0.0, 12.0 * kb, -6.0 * kb * h],
                [0.0, 6.0 * kb * h, 2.0 * kb * h * h, 0.0, -6.0 * kb * h, 4.0 * kb * h * h],
            ];
            for r in 0..6 {
                for c in 0..6 {
                    k.add(d[r], d[c], m[r][c]);
                }
            }
        }
        let mut held = vec![false; 3 * (n + 1)];
        held[0] = !free_axial;
        held[1] = true;
        held[2] = true;
        k.f[3 * n + 1] = -1000.0;
        k.solve(&held, &vec![0.0; 3 * (n + 1)]).map(|x| x.0)
    }

    #[test]
    fn the_mechanism_test_does_not_depend_on_the_scale() {
        // 0.8.4: the probe was K⁻¹ D 1, which grows with the size of the model (its rotations
        // against its translations); on the stiffness scaled to a unit diagonal it does not. A long
        // chain solves at every size, with the tip's deflection P L³ / 3EI (L × s, I × s⁴: × 1/s);
        // held only against bending, it slides along its axis at every size.
        let n = 400;
        let l = 0.5 * n as f64;
        for s in [1e-3, 1.0, 1e3, 1e6] {
            let u = cantilever(n, s, false).unwrap_or_else(|e| panic!("scale {s}: {e}"));
            let exact = -1000.0 * (l * s).powi(3) / (3.0 * 2e11 * 1.17e-5 * s.powi(4));
            assert!(((u[3 * n + 1] - exact) / exact).abs() < 1e-6, "scale {s}: {} {exact}", u[3 * n + 1]);
            assert!(cantilever(n, s, true).unwrap_err().contains("without resistance"), "scale {s}");
        }
    }
}
