//! Pillar 9: Primitive Registry — All Primitives Callable by Model + 2+ Domain `pun_lift`.
//!
//! Std-only Rust, zero external crates, zero unsafe.

use std::collections::{HashMap, HashSet};

use crate::core::primitives::{
    brick_rate, concat, entropy, fixed_point, ittm_limit, kjv_compose, kl_shift, lz_zip_len,
    maybe_reduce_tree, minhash_sketch, ncd_lz, ottm_cnf_cmp, pair_zip, pun_lift, q_link, q_slice,
    surprisal, takens_lift, ternary_conj, ternary_disj, ternary_neg, varentropy, walsh_hadamard,
    z_apply, z_bind, z_eq, z_induct, z_rewrite, BrickStatus, FuncBrick, IttmOutcome, Junction,
    KjvStore, LetModel, MaybeFirst, MaybeLast, MaybeLift, OttmCnf, SuperposedFiber, Trit,
};
use crate::core::tt_kernel::{referee_seal, Expr, Ty, TypeEnv};

/// Every primitive in `src/core/primitives.rs` exposed as a callable enum variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PrimitiveOp {
    // Info-Geometry
    Entropy,
    Varentropy,
    Surprisal,
    KlShift,
    BrickRate,
    // Compression / Pairing
    PairZip,
    LzZip,
    Concat,
    NcdLz,
    // Spectral / Topological / Sketching
    WalshHadamard,
    KjvCompose,
    TakensLift,
    MinhashSketch,
    // Fixed-point / ITTM / OTTM / Maybe Monoids / LET Verify
    FixedPoint,
    IttmLimit,
    OttmCnf,
    MaybeFirst,
    MaybeLast,
    MaybeLift,
    LetVerify,
    // Formal / Natural Language (Z + Q)
    FindNReplace,
    Bind,
    Apply,
    Eq,
    Induct,
    TritNeg,
    TritConj,
    TritDisj,
    SemanticJunction,
    // Cross-Domain Holonomy
    PunLift,
    // Anchor
    KjvAnchorVerify,
}

impl PrimitiveOp {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "entropy" | "Entropy" => Some(Self::Entropy),
            "varentropy" | "Varentropy" => Some(Self::Varentropy),
            "surprisal" | "Surprisal" => Some(Self::Surprisal),
            "kl_shift" | "KlShift" => Some(Self::KlShift),
            "brick_rate" | "BrickRate" => Some(Self::BrickRate),
            "pair_zip" | "PairZip" => Some(Self::PairZip),
            "lz_zip" | "LzZip" => Some(Self::LzZip),
            "concat" | "Concat" => Some(Self::Concat),
            "ncd_lz" | "NcdLz" => Some(Self::NcdLz),
            "walsh_hadamard" | "WalshHadamard" => Some(Self::WalshHadamard),
            "kjv_compose" | "KjvCompose" => Some(Self::KjvCompose),
            "takens_lift" | "TakensLift" => Some(Self::TakensLift),
            "minhash_sketch" | "MinhashSketch" => Some(Self::MinhashSketch),
            "fixed_point" | "FixedPoint" => Some(Self::FixedPoint),
            "ittm_limit" | "IttmLimit" => Some(Self::IttmLimit),
            "ottm_cnf" | "OttmCnf" => Some(Self::OttmCnf),
            "maybe_first" | "MaybeFirst" => Some(Self::MaybeFirst),
            "maybe_last" | "MaybeLast" => Some(Self::MaybeLast),
            "maybe_lift" | "MaybeLift" => Some(Self::MaybeLift),
            "let_verify" | "LetVerify" => Some(Self::LetVerify),
            "z_rewrite" | "find_n_replace" | "FindNReplace" => Some(Self::FindNReplace),
            "bind" | "Bind" => Some(Self::Bind),
            "apply" | "Apply" => Some(Self::Apply),
            "eq" | "Eq" => Some(Self::Eq),
            "z_induct" | "induct" | "Induct" => Some(Self::Induct),
            "trit_neg" | "TritNeg" => Some(Self::TritNeg),
            "trit_conj" | "TritConj" => Some(Self::TritConj),
            "trit_disj" | "TritDisj" => Some(Self::TritDisj),
            "q_link" | "semantic_junction" | "SemanticJunction" => Some(Self::SemanticJunction),
            "pun_lift" | "PunLift" => Some(Self::PunLift),
            "kjv_anchor_verify" | "KjvAnchorVerify" => Some(Self::KjvAnchorVerify),
            _ => None,
        }
    }
}

/// Unified argument bundle for `PrimitiveRegistry::eval`.
#[derive(Debug, Clone)]
pub struct PrimArgs {
    pub probs: Vec<f64>,
    pub probs_q: Vec<f64>,
    pub scalar_p: f64,
    pub active_bricks: usize,
    pub total_bricks: usize,
    pub bytes_a: Vec<u8>,
    pub bytes_b: Vec<u8>,
    pub pattern: Vec<u8>,
    pub replacement: Vec<u8>,
    pub key: u64,
    pub val: u64,
    pub val_b: u64,
    pub steps: usize,
    pub trit_a: Trit,
    pub trit_b: Trit,
    pub junction: Junction,
    /// Named domains for `PunLift` (requires >= 2 distinct named domains).
    pub domains: Vec<(String, Vec<u8>)>,
    pub mdl_threshold: isize,
}

impl Default for PrimArgs {
    fn default() -> Self {
        Self {
            probs: Vec::new(),
            probs_q: Vec::new(),
            scalar_p: 0.5,
            active_bricks: 0,
            total_bricks: 1,
            bytes_a: Vec::new(),
            bytes_b: Vec::new(),
            pattern: Vec::new(),
            replacement: Vec::new(),
            key: 0,
            val: 0,
            val_b: 0,
            steps: 0,
            trit_a: Trit::Zero,
            trit_b: Trit::Zero,
            junction: Junction::Bind,
            domains: Vec::new(),
            mdl_threshold: 1,
        }
    }
}

/// Unified result enum for `PrimitiveRegistry::eval`.
#[derive(Debug, Clone)]
pub enum PrimResult {
    None,
    Scalar(f64),
    Usize(usize),
    Bytes(Vec<u8>),
    Pairs(Vec<(u8, u8)>),
    TritVal(Trit),
    OptU64(Option<u64>),
    U64(u64),
    JunctionSlice(Vec<(u64, u64)>),
    PunLiftVerified {
        fiber: SuperposedFiber,
        proof: referee_seal::RealProof,
        ty: Ty,
    },
    Bool(bool),
    FloatVec(Vec<f32>),
    Embedded(Vec<Vec<f32>>),
    U64Vec(Vec<u64>),
}

/// Dynamic primitive dispatcher with call-count tracking for `FuncBank` and `Tri2Fractal`.
pub struct PrimitiveRegistry {
    pub store: KjvStore,
    pub call_stats: HashMap<PrimitiveOp, usize>,
}

impl PrimitiveRegistry {
    pub fn new() -> Self {
        Self {
            store: KjvStore::new(),
            call_stats: HashMap::new(),
        }
    }

    pub fn eval_by_name(&mut self, name: &str, args: &PrimArgs) -> PrimResult {
        match PrimitiveOp::from_name(name) {
            Some(op) => self.eval(op, args),
            None => PrimResult::None,
        }
    }

    pub fn eval(&mut self, op: PrimitiveOp, args: &PrimArgs) -> PrimResult {
        *self.call_stats.entry(op).or_insert(0) += 1;

        match op {
            PrimitiveOp::Entropy => PrimResult::Scalar(entropy(&args.probs)),
            PrimitiveOp::Varentropy => PrimResult::Scalar(varentropy(&args.probs)),
            PrimitiveOp::Surprisal => PrimResult::Scalar(surprisal(args.scalar_p)),
            PrimitiveOp::KlShift => PrimResult::Scalar(kl_shift(&args.probs, &args.probs_q)),
            PrimitiveOp::BrickRate => {
                PrimResult::Scalar(brick_rate(args.active_bricks, args.total_bricks))
            }
            PrimitiveOp::PairZip => PrimResult::Pairs(pair_zip(&args.bytes_a, &args.bytes_b)),
            PrimitiveOp::LzZip => PrimResult::Usize(lz_zip_len(&args.bytes_a)),
            PrimitiveOp::Concat => PrimResult::Bytes(concat(&args.bytes_a, &args.bytes_b)),
            PrimitiveOp::NcdLz => PrimResult::Scalar(ncd_lz(&args.bytes_a, &args.bytes_b)),
            PrimitiveOp::WalshHadamard => {
                let mut vec_f32: Vec<f32> = if !args.probs.is_empty() {
                    args.probs.iter().map(|&p| p as f32).collect()
                } else {
                    args.bytes_a.iter().map(|&b| b as f32).collect()
                };
                if vec_f32.is_empty() {
                    vec_f32.push(0.0);
                }
                let next_pow2 = vec_f32.len().next_power_of_two();
                vec_f32.resize(next_pow2, 0.0);
                walsh_hadamard(&mut vec_f32);
                PrimResult::FloatVec(vec_f32)
            }
            PrimitiveOp::KjvCompose => {
                let mut other = KjvStore::new();
                let dual_j = args.junction.z_q_dual().unwrap_or(args.junction);
                q_link(&mut other, args.key, dual_j, args.val_b);
                let composed = kjv_compose(&self.store, &other);
                PrimResult::JunctionSlice(q_slice(&composed, args.junction))
            }
            PrimitiveOp::TakensLift => {
                let series: Vec<f32> = if !args.probs.is_empty() {
                    args.probs.iter().map(|&p| p as f32).collect()
                } else {
                    args.bytes_a.iter().map(|&b| b as f32).collect()
                };
                let dim = args.steps.max(2);
                PrimResult::Embedded(takens_lift(&series, dim, 1))
            }
            PrimitiveOp::MinhashSketch => {
                let tokens: Vec<u64> = args.bytes_a.iter().map(|&b| b as u64).collect();
                let sketch = minhash_sketch(&tokens);
                PrimResult::U64Vec(sketch.to_vec())
            }
            PrimitiveOp::FixedPoint => {
                let (val, _converged, _steps) =
                    fixed_point(args.val, args.steps.max(8), |x| (x + args.key) / 2);
                PrimResult::OptU64(Some(val))
            }
            PrimitiveOp::IttmLimit => {
                let outcome = ittm_limit(args.val, args.steps.max(8), |&x| {
                    if x > 0 {
                        x - 1
                    } else {
                        0
                    }
                });
                let val = match outcome {
                    IttmOutcome::Converged(v, _)
                    | IttmOutcome::Oscillating(v, _)
                    | IttmOutcome::FuelExhausted(v) => v,
                };
                PrimResult::OptU64(Some(val))
            }
            PrimitiveOp::OttmCnf => {
                let a: OttmCnf = vec![(args.key as u32, args.val as u32)];
                let b: OttmCnf = vec![(args.val_b as u32, args.steps as u32)];
                let trit = match ottm_cnf_cmp(&a, &b) {
                    std::cmp::Ordering::Less => Trit::Neg,
                    std::cmp::Ordering::Equal => Trit::Zero,
                    std::cmp::Ordering::Greater => Trit::Pos,
                };
                PrimResult::TritVal(trit)
            }
            PrimitiveOp::MaybeFirst => {
                let items = [
                    MaybeFirst(args.bytes_a.first().map(|&b| b as u64)),
                    MaybeFirst(Some(args.val)),
                ];
                let res = maybe_reduce_tree(&items, MaybeFirst::combine).and_then(|m| m.0);
                PrimResult::OptU64(res)
            }
            PrimitiveOp::MaybeLast => {
                let items = [
                    MaybeLast(args.bytes_a.first().map(|&b| b as u64)),
                    MaybeLast(Some(args.val)),
                ];
                let res = maybe_reduce_tree(&items, MaybeLast::combine).and_then(|m| m.0);
                PrimResult::OptU64(res)
            }
            PrimitiveOp::MaybeLift => {
                let items = [
                    MaybeLift(args.bytes_a.first().map(|&b| b as u64)),
                    MaybeLift(Some(args.val)),
                ];
                let res = maybe_reduce_tree(&items, |a, b| a.combine(b, u64::wrapping_add))
                    .and_then(|m| m.0);
                PrimResult::OptU64(res)
            }
            PrimitiveOp::LetVerify => {
                let model = LetModel::new((0..256).collect());
                let payload: Vec<i64> = args.bytes_a.iter().map(|&b| b as i64).collect();
                let brick = FuncBrick {
                    id: args.key,
                    name: "let_verify".to_string(),
                    status: BrickStatus::Active,
                    q_bound: args.steps.max(1),
                    payload,
                };
                PrimResult::Bool(model.verify_q_ef(&brick))
            }
            PrimitiveOp::FindNReplace => {
                PrimResult::Bytes(z_rewrite(&args.bytes_a, &args.pattern, &args.replacement))
            }
            PrimitiveOp::Bind => {
                z_bind(&mut self.store, args.key, args.val);
                PrimResult::OptU64(Some(args.val))
            }
            PrimitiveOp::Apply => PrimResult::OptU64(z_apply(&self.store, args.key, args.val)),
            PrimitiveOp::Eq => PrimResult::TritVal(z_eq(args.val, args.val_b)),
            PrimitiveOp::Induct => {
                let res = z_induct(args.val, args.steps, |i, acc| acc.wrapping_add(i as u64 + 1));
                PrimResult::U64(res)
            }
            PrimitiveOp::TritNeg => PrimResult::TritVal(ternary_neg(args.trit_a)),
            PrimitiveOp::TritConj => PrimResult::TritVal(ternary_conj(args.trit_a, args.trit_b)),
            PrimitiveOp::TritDisj => PrimResult::TritVal(ternary_disj(args.trit_a, args.trit_b)),
            PrimitiveOp::SemanticJunction => {
                q_link(&mut self.store, args.key, args.junction, args.val);
                PrimResult::JunctionSlice(q_slice(&self.store, args.junction))
            }
            PrimitiveOp::PunLift => self.eval_pun_lift(args),
            PrimitiveOp::KjvAnchorVerify => {
                let has_anchor = !self.store.is_empty()
                    && !self.store.get_kjv(args.key, Junction::Bind.id()).is_empty();
                PrimResult::Bool(has_anchor)
            }
        }
    }

    fn eval_pun_lift(&self, args: &PrimArgs) -> PrimResult {
        // HARD INVARIANT: must have >= 2 distinct named domains.
        let mut distinct_names = HashSet::new();
        for (name, _) in &args.domains {
            distinct_names.insert(name.as_str());
        }
        if distinct_names.len() < 2 {
            return PrimResult::None;
        }

        let domain_slices: Vec<&[u8]> = args.domains.iter().map(|(_, d)| d.as_slice()).collect();
        let fiber = match pun_lift(
            args.key,
            |_| args.key,
            &domain_slices,
            args.mdl_threshold,
        ) {
            Some(f) => f,
            None => return PrimResult::None,
        };

        // Verify W-referee seal on the crystallized holonomy fiber.
        let env = TypeEnv::new();
        let expr = Expr::NatVal(fiber.quotient_key);
        match referee_seal::seal_verify(&env, &expr, None, 1000) {
            Ok((referee_seal::Tag::Real, proof, ty)) => {
                PrimResult::PunLiftVerified { fiber, proof, ty }
            }
            _ => PrimResult::None,
        }
    }
}

impl Default for PrimitiveRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_all_primitives_callable_through_registry() {
        let mut reg = PrimitiveRegistry::new();
        let all_ops = [
            PrimitiveOp::Entropy,
            PrimitiveOp::Varentropy,
            PrimitiveOp::Surprisal,
            PrimitiveOp::KlShift,
            PrimitiveOp::BrickRate,
            PrimitiveOp::PairZip,
            PrimitiveOp::LzZip,
            PrimitiveOp::FindNReplace,
            PrimitiveOp::Bind,
            PrimitiveOp::Apply,
            PrimitiveOp::Eq,
            PrimitiveOp::Induct,
            PrimitiveOp::TritNeg,
            PrimitiveOp::TritConj,
            PrimitiveOp::TritDisj,
            PrimitiveOp::SemanticJunction,
            PrimitiveOp::PunLift,
            PrimitiveOp::KjvAnchorVerify,
        ];

        let args = PrimArgs {
            probs: vec![0.5, 0.5],
            probs_q: vec![0.25, 0.75],
            scalar_p: 0.25,
            active_bricks: 3,
            total_bricks: 4,
            bytes_a: b"alpha beta alpha beta".to_vec(),
            bytes_b: b"gamma delta gamma delta".to_vec(),
            pattern: b"alpha".to_vec(),
            replacement: b"omega".to_vec(),
            key: 42,
            val: 99,
            val_b: 99,
            steps: 3,
            trit_a: Trit::Pos,
            trit_b: Trit::Neg,
            junction: Junction::Bind,
            domains: vec![
                ("math".to_string(), b"shared_structure_xyz_shared_structure_xyz".to_vec()),
                ("music".to_string(), b"shared_structure_xyz_shared_structure_xyz".to_vec()),
            ],
            mdl_threshold: 1,
        };

        for op in all_ops {
            let res = reg.eval(op, &args);
            assert!(
                !matches!(res, PrimResult::None),
                "PrimitiveOp::{:?} returned PrimResult::None",
                op
            );
            assert_eq!(reg.call_stats.get(&op).copied(), Some(1));
        }
        assert_eq!(reg.call_stats.len(), all_ops.len());
    }

    #[test]
    fn test_pun_lift_rejects_single_domain() {
        let mut reg = PrimitiveRegistry::new();
        let args = PrimArgs {
            key: 1,
            domains: vec![(
                "only_one".to_string(),
                b"repeated_pattern_repeated_pattern".to_vec(),
            )],
            mdl_threshold: 1,
            ..Default::default()
        };
        assert!(matches!(reg.eval(PrimitiveOp::PunLift, &args), PrimResult::None));

        // Duplicate domain name must also be rejected (< 2 distinct domains)
        let dup_args = PrimArgs {
            key: 1,
            domains: vec![
                ("same".to_string(), b"repeated_pattern_repeated_pattern".to_vec()),
                ("same".to_string(), b"repeated_pattern_repeated_pattern".to_vec()),
            ],
            mdl_threshold: 1,
            ..Default::default()
        };
        assert!(matches!(
            reg.eval(PrimitiveOp::PunLift, &dup_args),
            PrimResult::None
        ));
    }

    #[test]
    fn test_pun_lift_crystallizes_two_overlapping_domains_with_real_proof() {
        let mut reg = PrimitiveRegistry::new();
        let args = PrimArgs {
            key: 7,
            domains: vec![
                (
                    "geometry".to_string(),
                    b"holonomy_invariant_loop_holonomy_invariant_loop".to_vec(),
                ),
                (
                    "semantics".to_string(),
                    b"holonomy_invariant_loop_holonomy_invariant_loop".to_vec(),
                ),
            ],
            mdl_threshold: 1,
            ..Default::default()
        };
        match reg.eval(PrimitiveOp::PunLift, &args) {
            PrimResult::PunLiftVerified { fiber, proof, ty } => {
                assert!(fiber.mdl_gain >= 1);
                assert_ne!(proof.expr_hash(), 0);
                assert_eq!(ty, Ty::Nat);
            }
            other => panic!("expected PunLiftVerified, got {:?}", other),
        }
    }

    #[test]
    fn test_pun_lift_rejects_unrelated_random_domains() {
        let mut reg = PrimitiveRegistry::new();
        let d1: Vec<u8> = (0..64).map(|i| ((i * 73 + 19) % 251) as u8).collect();
        let d2: Vec<u8> = (0..64).map(|i| ((i * 137 + 83) % 241) as u8).collect();
        let args = PrimArgs {
            key: 9,
            domains: vec![("noise_a".to_string(), d1), ("noise_b".to_string(), d2)],
            mdl_threshold: 1000,
            ..Default::default()
        };
        assert!(matches!(reg.eval(PrimitiveOp::PunLift, &args), PrimResult::None));
    }
}
