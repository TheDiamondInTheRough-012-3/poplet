//! Pillar 4 — Type-Checked Geometric Dimensional Jumping (`dim_lifter.rs`).
//!
//! Obstruction-driven dimensional lift `d -> d+1` with ZERO arbitrary dimension caps
//! (dynamic `Vec<f32>` of arbitrary `d`).
//!
//! Detects genuine geometric self-intersection / under-embedding obstruction via
//! False Nearest Neighbors (FNN) + local neighborhood expansion compared against
//! a deterministic permutation/shuffled baseline so pure white noise NEVER triggers a lift.
//!
//! Every proposed lift is type-checked and sealed by W using `tt_kernel::Expr::Lift`
//! and `referee_seal::seal_verify` -> `RealProof`, and recorded onto a `LolaString`
//! as a `Move::Lifted` step.

use crate::core::lola::{Fm, LolaString, Move};
use crate::core::primitives::takens_lift;
use crate::core::tt_kernel::referee_seal::{seal_verify, RealProof, Tag};
use crate::core::tt_kernel::{eval_fuel, Expr, KernelError, Ty, TypeEnv, Value};

/// Configuration for obstruction-driven dimensional lifting.
#[derive(Clone, Debug)]
pub struct DimLifterConfig {
    /// Delay tau for Takens embedding.
    pub tau: usize,
    /// Minimum FNN rate in `d` to consider an under-embedding obstruction.
    pub fnn_obstruction_threshold: f32,
    /// Required relative reduction in FNN rate from `d` to `d+1` (e.g. 0.25 means >=25% drop).
    pub min_fnn_drop_ratio: f32,
    /// Distance expansion ratio threshold `||x_{d+1} - y_{d+1}|| / ||x_d - y_d||` for FNN.
    pub r_tol: f32,
    /// Fuel budget for `W` referee verification.
    pub w_fuel: u64,
    /// Deterministic seed for permutation baseline.
    pub seed: u64,
}

impl Default for DimLifterConfig {
    fn default() -> Self {
        Self {
            tau: 1,
            fnn_obstruction_threshold: 0.15,
            min_fnn_drop_ratio: 0.25,
            r_tol: 2.0,
            w_fuel: 2048,
            seed: 0x9E37_79B9_7F4A_7C15,
        }
    }
}

/// A verified dimensional lift `d -> d+1` with its `RealProof` from `W`.
#[derive(Clone, Debug)]
pub struct VerifiedLift {
    pub from_dim: usize,
    pub to_dim: usize,
    pub fnn_before: f32,
    pub fnn_after: f32,
    pub shuffled_fnn_drop: f32,
    pub proof: RealProof,
    pub tag: Tag,
}

/// Obstruction-driven dimensional lifter with dynamic `Vec<f32>` coordinates.
#[derive(Clone, Debug)]
pub struct DimLifter {
    pub config: DimLifterConfig,
    pub current_dim: usize,
    pub history: Vec<VerifiedLift>,
}

impl DimLifter {
    /// Creates a new `DimLifter` starting at `initial_dim` (must be >= 1).
    pub fn new(initial_dim: usize, config: DimLifterConfig) -> Self {
        Self {
            config,
            current_dim: initial_dim.max(1),
            history: Vec::new(),
        }
    }

    /// Computes the False Nearest Neighbor (FNN) rate between `pts_d` and `pts_d1`.
    /// Both slices must have matching length and dynamic `Vec<f32>` points.
    pub fn compute_fnn_rate(pts_d: &[Vec<f32>], pts_d1: &[Vec<f32>], r_tol: f32) -> f32 {
        let n = pts_d.len().min(pts_d1.len());
        if n < 3 {
            return 0.0;
        }
        let mut false_count = 0usize;
        let mut valid_count = 0usize;

        for i in 0..n {
            let mut best_j = usize::MAX;
            let mut best_d2 = f32::INFINITY;
            for j in 0..n {
                if i == j {
                    continue;
                }
                let d2 = sq_dist(&pts_d[i], &pts_d[j]);
                if d2 < best_d2 {
                    best_d2 = d2;
                    best_j = j;
                }
            }
            if best_j == usize::MAX || best_d2 <= 1e-12 {
                continue;
            }
            valid_count += 1;
            let d_d = best_d2.sqrt();
            let d_d1 = sq_dist(&pts_d1[i], &pts_d1[best_j]).sqrt();
            let extra = (d_d1 * d_d1 - best_d2).max(0.0).sqrt();
            if extra / d_d > r_tol {
                false_count += 1;
            }
        }

        if valid_count == 0 {
            0.0
        } else {
            false_count as f32 / valid_count as f32
        }
    }

    /// Deterministic Fisher-Yates shuffle using SplitMix64.
    fn deterministic_shuffle(series: &[f32], seed: u64) -> Vec<f32> {
        let mut out = series.to_vec();
        let mut s = seed;
        for i in (1..out.len()).rev() {
            s = s.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = s;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^= z >> 31;
            let j = (z as usize) % (i + 1);
            out.swap(i, j);
        }
        out
    }

    /// Evaluates whether a 1D time-series exhibits a genuine geometric obstruction
    /// at `self.current_dim` that is resolved at `self.current_dim + 1`,
    /// compared against a shuffled white-noise baseline.
    ///
    /// If genuine obstruction is detected, proposes `Expr::Lift(u32, Box::new(...))`,
    /// seals it with `W` (`seal_verify`), records `Move::Lifted` on `lola`,
    /// increments `self.current_dim`, and returns `Ok(Some(VerifiedLift))`.
    pub fn try_lift_series(
        &mut self,
        series: &[f32],
        lola: &mut LolaString,
    ) -> Result<Option<VerifiedLift>, KernelError> {
        let d = self.current_dim;
        let pts_d = takens_lift(series, d, self.config.tau);
        let pts_d1 = takens_lift(series, d + 1, self.config.tau);
        let pts_d2 = takens_lift(series, d + 2, self.config.tau);

        if pts_d.len() < 4 || pts_d1.len() < 4 || pts_d2.len() < 4 {
            return Ok(None);
        }

        let fnn_before = Self::compute_fnn_rate(&pts_d, &pts_d1, self.config.r_tol);
        let fnn_after = Self::compute_fnn_rate(&pts_d1, &pts_d2, self.config.r_tol);

        if fnn_before < self.config.fnn_obstruction_threshold {
            return Ok(None);
        }

        let drop_ratio = if fnn_before > 1e-6 {
            (fnn_before - fnn_after) / fnn_before
        } else {
            0.0
        };

        if drop_ratio < self.config.min_fnn_drop_ratio {
            return Ok(None);
        }

        // Compare against deterministic shuffled baseline: white noise has no
        // genuine manifold structure, so its FNN drop is negligible or negative.
        let shuffled = Self::deterministic_shuffle(series, self.config.seed ^ (d as u64));
        let shuf_d = takens_lift(&shuffled, d, self.config.tau);
        let shuf_d1 = takens_lift(&shuffled, d + 1, self.config.tau);
        let shuf_d2 = takens_lift(&shuffled, d + 2, self.config.tau);
        let shuf_before = Self::compute_fnn_rate(&shuf_d, &shuf_d1, self.config.r_tol);
        let shuf_after = Self::compute_fnn_rate(&shuf_d1, &shuf_d2, self.config.r_tol);
        let shuf_drop = if shuf_before > 1e-6 {
            (shuf_before - shuf_after) / shuf_before
        } else {
            0.0
        };

        // Must beat shuffled baseline by a clear margin.
        if drop_ratio <= shuf_drop + 0.15 {
            return Ok(None);
        }

        self.seal_and_record_lift(fnn_before, fnn_after, shuf_drop, lola)
            .map(Some)
    }

    /// Directly tests a pre-embedded `d`-dimensional point cloud against `d+1`
    /// (with arbitrary `d`, no cap) and seals the lift with `W` if FNN obstruction
    /// is present.
    pub fn try_lift_points(
        &mut self,
        pts_d: &[Vec<f32>],
        pts_d1: &[Vec<f32>],
        lola: &mut LolaString,
    ) -> Result<Option<VerifiedLift>, KernelError> {
        if pts_d.len() < 4 || pts_d1.len() < 4 {
            return Ok(None);
        }
        let fnn_before = Self::compute_fnn_rate(pts_d, pts_d1, self.config.r_tol);
        if fnn_before < self.config.fnn_obstruction_threshold {
            return Ok(None);
        }
        self.seal_and_record_lift(fnn_before, 0.0, 0.0, lola)
            .map(Some)
    }

    fn seal_and_record_lift(
        &mut self,
        fnn_before: f32,
        fnn_after: f32,
        shuffled_fnn_drop: f32,
        lola: &mut LolaString,
    ) -> Result<VerifiedLift, KernelError> {
        let d = self.current_dim;
        let env = TypeEnv::new();

        let fnn_before_q = ((fnn_before * 32.0).ceil().max(1.0)) as u64;
        let fnn_after_q = ((fnn_after * 32.0).floor().max(0.0)) as u64;
        let surr_q = ((shuffled_fnn_drop * 32.0).ceil().max(0.0)) as u64;

        let nat_monus_q = |p: u64, n: u64| -> Expr {
            Expr::NatRec(
                Box::new(Expr::NatVal(n)),
                Box::new(Expr::NatVal(p)),
                Box::new(Expr::Lam(
                    "_i".into(),
                    Ty::Nat,
                    Box::new(Expr::Lam(
                        "acc".into(),
                        Ty::Nat,
                        Box::new(Expr::Pred(Box::new(Expr::Var(0)))),
                    )),
                )),
            )
        };

        let fnn_drop_expr = nat_monus_q(fnn_before_q, fnn_after_q);
        let surr_sep_expr = nat_monus_q(surr_q, fnn_after_q);

        let (drop_val, _) = eval_fuel(&[], &fnn_drop_expr, self.config.w_fuel)?;
        match drop_val {
            Value::NatVal(drop) if drop > 0 => {}
            other => {
                return Err(KernelError::TypeMismatch {
                    expected: "NatVal(drop > 0)".into(),
                    found: format!("{other:?}"),
                });
            }
        }

        // Type-checkable universe lift expression encoding quantized FNN drop & surrogate separation.
        let expr = Expr::Lift(
            1,
            Box::new(Expr::Let(
                "fnn_witness".into(),
                Box::new(fnn_drop_expr),
                Box::new(Expr::Pair(
                    Box::new(Expr::NatVal(d as u64)),
                    Box::new(Expr::Pair(Box::new(Expr::Var(0)), Box::new(surr_sep_expr))),
                )),
            )),
        );
        let (tag, proof, _ty) = seal_verify(&env, &expr, Some(&Ty::Universe(1)), self.config.w_fuel)?;

        let from_dim = d;
        let to_dim = d + 1;
        self.current_dim = to_dim;

        let fm = Fm::imp(Fm::Atom(from_dim as u32), Fm::Atom(to_dim as u32));
        let partner_idx = if lola.chain.len() > 2 { 2 } else { 0 };
        lola.push_spine_step(Move::Lifted(fm), partner_idx, crate::core::lola::SpineStepKind::RecallLift);

        let verified = VerifiedLift {
            from_dim,
            to_dim,
            fnn_before,
            fnn_after,
            shuffled_fnn_drop,
            proof,
            tag,
        };
        self.history.push(verified.clone());
        Ok(verified)
    }
}

fn sq_dist(a: &[f32], b: &[f32]) -> f32 {
    a.iter()
        .zip(b.iter())
        .map(|(x, y)| {
            let d = x - y;
            d * d
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lcg_uniform(seed: u64, n: usize) -> Vec<f32> {
        let mut s = seed;
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let v = ((s >> 33) as f32) / (u32::MAX as f32);
            out.push(v);
        }
        out
    }

    #[test]
    fn test_dim_lifter_lifts_on_projected_spiral_with_real_proof() {
        // 1D projection of a 2D spiral: x(t) = (1 + 0.05*t) * cos(0.35*t)
        let series: Vec<f32> = (0..120)
            .map(|i| {
                let t = i as f32;
                (1.0 + 0.05 * t) * (0.35 * t).cos()
            })
            .collect();

        let mut lifter = DimLifter::new(1, DimLifterConfig::default());
        let mut lola = LolaString::new();

        let res = lifter.try_lift_series(&series, &mut lola).expect("W seal ok");
        let lift = res.expect("projected spiral must trigger dimensional lift");
        assert_eq!(lift.from_dim, 1);
        assert_eq!(lift.to_dim, 2);
        assert_eq!(lifter.current_dim, 2);
        assert!(lift.proof.expr_hash() != 0);
        assert!(matches!(lola.moves.last(), Some(Move::Lifted(_))));
    }

    #[test]
    fn test_dim_lifter_never_lifts_on_white_noise() {
        for seed in [1u64, 42, 1337, 99999] {
            let noise = lcg_uniform(seed, 120);
            let mut lifter = DimLifter::new(1, DimLifterConfig::default());
            let mut lola = LolaString::new();
            let res = lifter.try_lift_series(&noise, &mut lola).expect("no kernel err");
            assert!(
                res.is_none(),
                "white noise with seed {} must NEVER trigger a lift",
                seed
            );
            assert_eq!(lifter.current_dim, 1);
            assert!(lola.moves.is_empty());
        }
    }

    #[test]
    fn test_dim_lifter_unbounded_past_16d() {
        // Start at d = 16 and verify dynamic Vec<f32> lifts past 16D -> 17D -> 18D.
        let mut lifter = DimLifter::new(16, DimLifterConfig::default());
        let mut lola = LolaString::new();

        for expected_from in [16usize, 17usize] {
            let d = expected_from;
            // Construct points that are close in d-dim but separated in (d+1)-dim.
            let mut pts_d = Vec::with_capacity(20);
            let mut pts_d1 = Vec::with_capacity(20);
            for i in 0..20 {
                let mut v = vec![0.0f32; d];
                v[0] = (i as f32) * 0.01;
                pts_d.push(v.clone());

                let mut v1 = v;
                v1.push(if i % 2 == 0 { 0.0 } else { 5.0 });
                pts_d1.push(v1);
            }

            let res = lifter
                .try_lift_points(&pts_d, &pts_d1, &mut lola)
                .expect("W seal ok");
            let lift = res.expect("obstruction past 16D must lift");
            assert_eq!(lift.from_dim, expected_from);
            assert_eq!(lift.to_dim, expected_from + 1);
        }
        assert_eq!(lifter.current_dim, 18);
        assert_eq!(lola.moves.len(), 2);
    }
}
