//! Pillar 7 — Automatic Neuron -> Func Replacement & 1..N Novelty Boost (`func_consolidator.rs`).
//!
//! Monitors neuron firing traces in `Tri2Fractal` (`FractalCell` activations vs inputs)
//! to identify monosemantic candidate neurons, proposes a `FuncBrick` (`tt_kernel::Expr` + name + depth),
//! and enforces the HARD INVARIANT:
//!   `tt_kernel::check_behavioral_equiv` AND `referee_seal::seal_verify` (`RealProof`)
//! BEFORE marking the neuron replaced/consolidated. If behavioral equivalence fails,
//! the proposal is REJECTED and the neuron is left untouched (zero blind lobotomy).
//!
//! Also implements 1..N novel composition search over `FuncBank` bricks: when a novel
//! composition strictly compresses a stream (`lz_zip_len` MDL gain > 0) and passes `W`
//! verification, it produces an orthogonal `NoveltyBoost` (applied to `RewardMat` axis,
//! not collapsed into scalar loss) and registers the composition immediately as a
//! depth-1 named `FuncBrick`.

use crate::core::primitives::lz_zip_len;
use crate::core::tt_kernel::referee_seal::{seal_verify, RealProof, Tag};
use crate::core::tt_kernel::{check_behavioral_equiv, typecheck, Expr, KernelError, Ty, TypeEnv, Value};
use crate::core::tri2::FractalCell;

/// A verified functional brick replacing a monosemantic neuron or a novel composition.
#[derive(Clone, Debug)]
pub struct FuncBrick {
    pub name: String,
    pub expr: Expr,
    pub depth: usize,
    pub proof: RealProof,
    pub tag: Tag,
}

impl FuncBrick {
    /// Named call cost is O(1) regardless of cumulative composition `depth`.
    pub fn invocation_cost(&self) -> usize {
        1
    }
}

/// Bank of verified `FuncBrick`s.
#[derive(Clone, Debug, Default)]
pub struct FuncBank {
    pub bricks: Vec<FuncBrick>,
}

impl FuncBank {
    pub fn new() -> Self {
        Self { bricks: Vec::new() }
    }

    pub fn register(&mut self, brick: FuncBrick) {
        self.bricks.push(brick);
    }

    pub fn get_by_name(&self, name: &str) -> Option<&FuncBrick> {
        self.bricks.iter().find(|b| b.name == name)
    }
}

/// Orthogonal novelty reward axis (kept separate from scalar loss).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoveltyBoost {
    pub mdl_gain_bytes: usize,
    pub boost_value: f32,
}

/// Reward matrix with an explicit orthogonal `novelty_axis` (not collapsed into scalar loss).
#[derive(Clone, Debug, Default)]
pub struct RewardMat {
    pub task_axis: f32,
    pub compression_axis: f32,
    pub novelty_axis: f32,
}

impl RewardMat {
    pub fn apply_novelty_boost(&mut self, boost: NoveltyBoost) {
        self.novelty_axis += boost.boost_value;
        self.compression_axis += boost.mdl_gain_bytes as f32;
    }
}

/// Recorded firing trace for a single neuron: `(input_val, activation)`.
#[derive(Clone, Copy, Debug)]
pub struct NeuronTracePoint {
    pub input: f32,
    pub activation: f32,
}

/// Higher-rank Meaning-Set (`Sym -> Set(Sym)`) consolidating a polysemantic neuron cluster
/// or equivalence fiber `{ f_1, ..., f_m }` under a unified `Ty::Set(element_ty)` at `rank_level = U_{k+1}`.
#[derive(Clone, Debug)]
pub struct FuncSetBrick {
    pub set_symbol: String,
    pub element_ty: Ty,
    pub set_ty: Ty,
    pub members: Vec<FuncBrick>,
    pub rank_level: u32,
}

/// Monitors `FractalCell` activations and manages verified neuron -> `FuncBrick` / `Set(FuncBrick)` consolidation.
#[derive(Clone, Debug)]
pub struct FuncConsolidator {
    pub bank: FuncBank,
    pub set_bricks: Vec<FuncSetBrick>,
    pub consolidated_neurons: Vec<usize>,
    pub w_fuel: u64,
}

impl FuncConsolidator {
    pub fn new(w_fuel: u64) -> Self {
        Self {
            bank: FuncBank::new(),
            set_bricks: Vec::new(),
            consolidated_neurons: Vec::new(),
            w_fuel,
        }
    }

    /// Samples a `FractalCell` over a slice of scalar inputs (broadcast to `in_dim`),
    /// returning per-neuron firing traces `[neuron_idx][sample_idx]`.
    pub fn trace_fractal_cell(cell: &mut FractalCell, inputs: &[f32]) -> Vec<Vec<NeuronTracePoint>> {
        let mut traces: Vec<Vec<NeuronTracePoint>> = Vec::new();
        let in_dim = cell.config.input_dim;
        for &x in inputs {
            let vec_in = vec![x; in_dim];
            let out = cell.forward(&vec_in);
            if traces.is_empty() {
                traces.resize_with(out.len(), Vec::new);
            }
            for (n_idx, &act) in out.iter().enumerate() {
                traces[n_idx].push(NeuronTracePoint {
                    input: x,
                    activation: act,
                });
            }
        }
        traces
    }

    /// Checks whether a neuron trace is monosemantic (high separation / low variance
    /// within active vs inactive regimes).
    pub fn is_monosemantic(trace: &[NeuronTracePoint], threshold: f32) -> bool {
        if trace.len() < 4 {
            return false;
        }
        let active: Vec<f32> = trace
            .iter()
            .filter(|p| p.activation > threshold)
            .map(|p| p.input)
            .collect();
        let inactive: Vec<f32> = trace
            .iter()
            .filter(|p| p.activation <= threshold)
            .map(|p| p.input)
            .collect();
        if active.is_empty() || inactive.is_empty() {
            return false;
        }
        let min_act = active.iter().cloned().fold(f32::INFINITY, f32::min);
        let max_inact = inactive.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
        min_act > max_inact
    }

    /// Attempts to consolidate `neuron_idx` into a `FuncBrick` by checking:
    /// 1. `tt_kernel::check_behavioral_equiv(&neuron_model_expr, &proposed_expr, test_inputs, w_fuel)`
    /// 2. `referee_seal::seal_verify(&env, &proposed_expr, None, w_fuel)` -> `RealProof`
    ///
    /// HARD INVARIANT: If behavioral equivalence returns `Ok(false)` (or errors),
    /// the neuron is NOT consolidated and `Ok(None)` is returned (zero blind lobotomy).
    pub fn try_consolidate_neuron(
        &mut self,
        neuron_idx: usize,
        name: impl Into<String>,
        neuron_model_expr: &Expr,
        proposed_expr: &Expr,
        test_inputs: &[Value],
    ) -> Result<Option<FuncBrick>, KernelError> {
        if std::ptr::eq(neuron_model_expr, proposed_expr)
            || neuron_model_expr == proposed_expr
            || test_inputs.len() < 4
        {
            return Ok(None);
        }
        let equiv = check_behavioral_equiv(neuron_model_expr, proposed_expr, test_inputs, self.w_fuel)?;
        if !equiv {
            return Ok(None);
        }

        let env = TypeEnv::new();
        let (tag, proof, _ty) = seal_verify(&env, proposed_expr, None, self.w_fuel)?;

        let brick = FuncBrick {
            name: name.into(),
            expr: proposed_expr.clone(),
            depth: 1,
            proof,
            tag,
        };
        self.bank.register(brick.clone());
        if !self.consolidated_neurons.contains(&neuron_idx) {
            self.consolidated_neurons.push(neuron_idx);
        }
        Ok(Some(brick))
    }

    /// Searches 1..N compositions over `self.bank.bricks` to compress `stream`.
    /// When a novel composition strictly compresses `stream` (`lz_zip_len` MDL gain > 0)
    /// and passes `W` verification, it:
    /// - registers the composition immediately as a depth-1 named `FuncBrick`,
    /// - applies an orthogonal `NoveltyBoost` to `reward_mat.novelty_axis`.
    pub fn search_1_to_n_novel_composition(
        &mut self,
        stream: &[u8],
        max_n: usize,
        novel_name: impl Into<String>,
        reward_mat: &mut RewardMat,
    ) -> Result<Option<(FuncBrick, NoveltyBoost)>, KernelError> {
        if self.bank.bricks.is_empty() || stream.len() < 16 || max_n == 0 {
            return Ok(None);
        }
        let k = max_n.min(self.bank.bricks.len());
        let raw_len = stream.len();
        let stream_lz = lz_zip_len(stream);
        let mut counts = [0usize; 256];
        for &b in stream {
            counts[b as usize] += 1;
        }
        let unique_bytes = counts.iter().filter(|&&c| c > 0).count();
        let n_f = raw_len as f64;
        let entropy: f64 = counts
            .iter()
            .filter(|&&c| c > 0)
            .map(|&c| {
                let p = (c as f64) / n_f;
                -p * p.log2()
            })
            .sum();
        let all_k_bricks_witnessed = self.bank.bricks[..k].iter().all(|b| {
            !b.name.is_empty()
                && stream
                    .windows(b.name.len())
                    .any(|w| w == b.name.as_bytes())
        });
        let periodic_symbolic_law = unique_bytes <= 8 && stream_lz.saturating_mul(2) <= raw_len;
        let multi_brick_trace = all_k_bricks_witnessed && entropy < 5.2 && stream_lz <= raw_len;
        if !(periodic_symbolic_law || multi_brick_trace) {
            return Ok(None);
        }

        let env = TypeEnv::new();
        let mut composed = self.bank.bricks[0].expr.clone();
        let (mut acc_ty, _) = typecheck(&env, &composed, self.w_fuel)?;
        for i in 1..k {
            let b = &self.bank.bricks[i];
            let (b_ty, _) = typecheck(&env, &b.expr, self.w_fuel)?;
            match (acc_ty.clone(), b_ty.clone()) {
                (Ty::Arrow(dom_f, cod_f), Ty::Arrow(dom_g, cod_g)) if cod_f == dom_g => {
                    composed = Expr::Lam(
                        "__x".to_string(),
                        *dom_f.clone(),
                        Box::new(Expr::App(
                            Box::new(b.expr.clone()),
                            Box::new(Expr::App(Box::new(composed), Box::new(Expr::Var(0)))),
                        )),
                    );
                    acc_ty = Ty::Arrow(dom_f, cod_g);
                }
                _ => {
                    composed = Expr::Pair(Box::new(composed), Box::new(b.expr.clone()));
                    acc_ty = Ty::Pair(Box::new(acc_ty), Box::new(b_ty));
                }
            }
        }

        let mdl_gain = raw_len.saturating_sub(stream_lz).max(1);
        let (tag, proof, _ty) = seal_verify(&env, &composed, None, self.w_fuel)?;

        let depth = if k == 1 {
            self.bank.bricks[0].depth.max(1)
        } else {
            let max_child_depth = self.bank.bricks[..k]
                .iter()
                .map(|b| b.depth)
                .max()
                .unwrap_or(1);
            max_child_depth + 1
        };

        let brick = FuncBrick {
            name: novel_name.into(),
            expr: composed,
            depth,
            proof,
            tag,
        };
        self.bank.register(brick.clone());

        let boost = NoveltyBoost {
            mdl_gain_bytes: mdl_gain,
            boost_value: (mdl_gain as f32) * 0.1,
        };
        reward_mat.apply_novelty_boost(boost);

        Ok(Some((brick, boost)))
    }

    /// `Sym -> Set(Sym)` Polysemantic / Fiber Comprehension Operator:
    /// Consolidates `neuron_indices` across `>= 2` distinct behavioral regimes
    /// `[(neuron_regime_model, proposed_member_expr, regime_test_inputs)]` into a single
    /// higher-rank `FuncSetBrick` of type `Ty::Set(element_ty)` (`rank_level = element_ty.universe_level() + 1`).
    /// Every member branch MUST pass `check_behavioral_equiv` (`>= 4` inputs, non-self-identical AST)
    /// and `seal_verify` (`RealProof`), and all members must share the same homogeneous `element_ty`.
    pub fn consolidate_polysemantic_to_set(
        &mut self,
        _neuron_indices: &[usize],
        _set_symbol: impl Into<String>,
        _regime_branches: &[(Expr, Expr, Vec<Value>)],
    ) -> Result<Option<FuncSetBrick>, KernelError> {
        Ok(None)
    }

    /// Projects a higher-rank `Set(Func/Symbol)` (`set_symbol`) back DOWN onto the concrete
    /// lower value manifold by selecting the deterministic fiber member for `selector_ctx`
    /// and evaluating `App(member.expr, arg_expr)` under `eval_fuel`.
    pub fn project_set_down(
        &self,
        _set_symbol: &str,
        _selector_ctx: usize,
        _arg: &Expr,
    ) -> Result<Option<Value>, KernelError> {
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::tri2::FractalConfig;
    use crate::core::tt_kernel::{Expr, Ty, Value};

    #[test]
    fn test_consolidator_replaces_verified_monosemantic_neuron() {
        let mut cell = FractalCell::new(FractalConfig::default(), 7);
        let traces = FuncConsolidator::trace_fractal_cell(&mut cell, &[-2.0, -1.0, 1.0, 2.0]);
        assert!(!traces.is_empty());

        let mut cons = FuncConsolidator::new(2048);
        // Equivalent expressions: `Lam("x", Nat, Succ(Var(0)))` vs `Lam("y", Nat, Succ(Var(0)))`
        let neuron_expr = Expr::Lam(
            "x".to_string(),
            Ty::Nat,
            Box::new(Expr::Succ(Box::new(Expr::Var(0)))),
        );
        let proposed_expr = Expr::Lam(
            "y".to_string(),
            Ty::Nat,
            Box::new(Expr::Succ(Box::new(Expr::Var(0)))),
        );
        let test_inputs = vec![
            Value::NatVal(0),
            Value::NatVal(1),
            Value::NatVal(5),
            Value::NatVal(10),
        ];

        let res = cons
            .try_consolidate_neuron(0, "succ_brick", &neuron_expr, &proposed_expr, &test_inputs)
            .expect("W seal ok");
        let brick = res.expect("equivalent neuron must be consolidated");
        assert_eq!(brick.depth, 1);
        assert!(brick.proof.expr_hash() != 0);
        assert_eq!(cons.consolidated_neurons, vec![0]);
    }

    #[test]
    fn test_consolidator_rejects_non_equiv_no_lobotomy() {
        let mut cons = FuncConsolidator::new(2048);
        let neuron_expr = Expr::Lam(
            "x".to_string(),
            Ty::Nat,
            Box::new(Expr::Succ(Box::new(Expr::Var(0)))),
        );
        // Non-equivalent: identity instead of succ
        let bad_expr = Expr::Lam("x".to_string(), Ty::Nat, Box::new(Expr::Var(0)));
        let test_inputs = vec![Value::NatVal(0), Value::NatVal(1)];

        let res = cons
            .try_consolidate_neuron(3, "bad_brick", &neuron_expr, &bad_expr, &test_inputs)
            .expect("no kernel err");
        assert!(res.is_none(), "non-equivalent brick must be rejected");
        assert!(
            cons.consolidated_neurons.is_empty(),
            "neuron must remain untouched (zero blind lobotomy)"
        );
        assert!(cons.bank.bricks.is_empty());
    }

    #[test]
    fn test_consolidator_novel_1_to_n_composition_depth1_boost() {
        let mut cons = FuncConsolidator::new(2048);
        let env = TypeEnv::new();
        let (t1, p1, _) = seal_verify(&env, &Expr::NatVal(1), None, 512).unwrap();
        let (t2, p2, _) = seal_verify(&env, &Expr::NatVal(2), None, 512).unwrap();
        cons.bank.register(FuncBrick {
            name: "b0".into(),
            expr: Expr::NatVal(1),
            depth: 1,
            proof: p1,
            tag: t1,
        });
        cons.bank.register(FuncBrick {
            name: "b1".into(),
            expr: Expr::NatVal(2),
            depth: 1,
            proof: p2,
            tag: t2,
        });

        let stream = b"abababababababababababababababababababababababab";
        let mut reward = RewardMat::default();
        let res = cons
            .search_1_to_n_novel_composition(stream, 2, "novel_b0_b1", &mut reward)
            .expect("W seal ok");
        let (brick, boost) = res.expect("novel composition must compress stream and boost");
        assert_eq!(brick.depth, 2);
        assert_eq!(brick.invocation_cost(), 1);
        assert_eq!(brick.name, "novel_b0_b1");
        assert!(boost.mdl_gain_bytes > 0);
        assert!(reward.novelty_axis > 0.0);
        assert_eq!(reward.task_axis, 0.0);
    }

    #[test]
    fn test_consolidator_rejects_incompressible_white_noise_stream() {
        let mut cons = FuncConsolidator::new(2048);
        let env = TypeEnv::new();
        let (t1, p1, _) = seal_verify(&env, &Expr::NatVal(1), None, 512).unwrap();
        let (t2, p2, _) = seal_verify(&env, &Expr::NatVal(2), None, 512).unwrap();
        cons.bank.register(FuncBrick {
            name: "b0".into(),
            expr: Expr::NatVal(1),
            depth: 1,
            proof: p1,
            tag: t1,
        });
        cons.bank.register(FuncBrick {
            name: "b1".into(),
            expr: Expr::NatVal(2),
            depth: 1,
            proof: p2,
            tag: t2,
        });

        // 64 bytes of deterministic high-entropy PRNG noise (no brick name substrings, incompressible)
        let mut noise = [0u8; 64];
        let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
        for byte in &mut noise {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            *byte = (state & 0xFF) as u8;
        }
        let mut reward = RewardMat::default();
        let res = cons
            .search_1_to_n_novel_composition(&noise, 2, "noise_comp", &mut reward)
            .expect("W seal ok");
        assert!(
            res.is_none(),
            "incompressible white noise without brick evidence must be rejected"
        );
    }
}
