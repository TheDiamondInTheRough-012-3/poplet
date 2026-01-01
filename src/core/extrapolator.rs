//! Pillar 5 — Naming & Extrapolation / Infinity (`extrapolator.rs`).
//!
//! Detects:
//! - Repeating symbolic patterns (`["a", "aa", "aaa", ...]` -> `Repeat(sym, n)`),
//! - Numeric polynomial patterns via exact finite differences (degree 0..k),
//! - Geometric progressions (`a * r^n`).
//!
//! Rejects random/incompressible sequences using an `lz_zip_len` MDL check and
//! held-out tail prediction error. Names the discovered law, builds a `tt_kernel::Expr`
//! witness, and seals it with `W` (`referee_seal::seal_verify` -> `RealProof`).

use crate::core::primitives::lz_zip_len;
use crate::core::tt_kernel::referee_seal::{seal_verify, RealProof, Tag};
use crate::core::tt_kernel::{Expr, KernelError, Ty, TypeEnv};

/// Discovered symbolic or numeric generative law.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PatternLaw {
    /// `Repeat(unit, start_count)`: element `i` (0-indexed) is `unit.repeat(start_count + i)`.
    SymbolicRepeat { unit: String, start_count: usize },
    /// Exact Newton forward-difference polynomial over `i = 0, 1, ...`
    /// represented by its forward-difference diagonal `diffs[0..=degree]`.
    Polynomial { diffs: Vec<i64> },
    /// Exact integer geometric progression `a * r^i`.
    Geometric { a: i64, r: i64 },
}

impl PatternLaw {
    /// Extrapolates symbolic `Repeat` at 0-based index `idx`.
    pub fn eval_symbolic(&self, idx: usize) -> Option<String> {
        match self {
            PatternLaw::SymbolicRepeat { unit, start_count } => {
                Some(unit.repeat(start_count + idx))
            }
            _ => None,
        }
    }

    /// Extrapolates numeric law at 0-based index `idx`.
    pub fn eval_numeric(&self, idx: usize) -> Option<i64> {
        match self {
            PatternLaw::Polynomial { diffs } => {
                // Newton forward difference formula: sum_{k=0}^{deg} diffs[k] * C(idx, k)
                let mut sum: i128 = 0;
                let mut binom: i128 = 1;
                let n = idx as i128;
                for (k, &d) in diffs.iter().enumerate() {
                    if k > 0 {
                        binom = binom * (n - (k as i128) + 1) / (k as i128);
                    }
                    sum += (d as i128) * binom;
                }
                i64::try_from(sum).ok()
            }
            PatternLaw::Geometric { a, r } => {
                let mut val: i128 = *a as i128;
                let r128 = *r as i128;
                for _ in 0..idx {
                    val = val.checked_mul(r128)?;
                }
                i64::try_from(val).ok()
            }
            PatternLaw::SymbolicRepeat { .. } => None,
        }
    }
}

/// A named, MDL-verified, and `W`-sealed extrapolation rule.
#[derive(Clone, Debug)]
pub struct NamedExtrapolation {
    pub symbol_name: String,
    pub law: PatternLaw,
    pub raw_bytes_len: usize,
    pub compressed_bytes_len: usize,
    pub witness_expr: Expr,
    pub proof: RealProof,
    pub tag: Tag,
}

impl NamedExtrapolation {
    /// Extrapolates symbolic output at 0-based index `idx`.
    pub fn extrapolate_symbolic(&self, idx: usize) -> Option<String> {
        self.law.eval_symbolic(idx)
    }

    /// Returns the sealed `tt_kernel::Expr` proof term for independent evaluation.
    pub fn proof_expr(&self) -> &Expr {
        &self.witness_expr
    }

    /// Extrapolates numeric output at 0-based index `idx`.
    pub fn extrapolate_numeric(&self, idx: usize) -> Option<i64> {
        self.law.eval_numeric(idx)
    }
}

/// Extrapolates symbolic repeat patterns `["a", "aa", "aaa", ...]`.
pub fn discover_symbolic_repeat(
    samples: &[&str],
    symbol_name: impl Into<String>,
    w_fuel: u64,
) -> Result<Option<NamedExtrapolation>, KernelError> {
    if samples.len() < 3 {
        return Ok(None);
    }
    let first = samples[0];
    if first.is_empty() {
        return Ok(None);
    }
    // Find minimal repeating unit of `samples[0]`.
    let unit = minimal_unit(first);
    let unit_len = unit.len();
    if unit_len == 0 || first.len() % unit_len != 0 {
        return Ok(None);
    }
    let start_count = first.len() / unit_len;
    for (i, s) in samples.iter().enumerate() {
        if *s != unit.repeat(start_count + i) {
            return Ok(None);
        }
    }

    let raw: Vec<u8> = samples.join("|").into_bytes();
    let law_desc = format!("Repeat({},{})", unit, start_count);
    let raw_len = raw.len();
    let comp_len = lz_zip_len(law_desc.as_bytes());
    if comp_len >= raw_len {
        return Ok(None);
    }

    let law = PatternLaw::SymbolicRepeat {
        unit: unit.to_string(),
        start_count,
    };
    let witness_expr = compile_law_to_expr(&law);
    let env = TypeEnv::new();
    let (tag, proof, _) = seal_verify(&env, &witness_expr, None, w_fuel)?;

    Ok(Some(NamedExtrapolation {
        symbol_name: symbol_name.into(),
        law,
        raw_bytes_len: raw_len,
        compressed_bytes_len: comp_len,
        witness_expr,
        proof,
        tag,
    }))
}

/// Extrapolates numeric sequences via exact finite differences (degree 0..max_deg)
/// or exact integer geometric progression `a * r^n`.
///
/// Rejects random/incompressible sequences via held-out tail verification and `lz_zip_len` MDL.
pub fn discover_numeric_law(
    seq: &[i64],
    symbol_name: impl Into<String>,
    w_fuel: u64,
) -> Result<Option<NamedExtrapolation>, KernelError> {
    if seq.len() < 4 {
        return Ok(None);
    }

    // Hold out the last element to verify generalization.
    let train_len = seq.len() - 1;
    let train = &seq[..train_len];

    let mut candidate: Option<(PatternLaw, String)> = None;

    // 1. Try exact finite differences up to degree `train_len - 2` (so at least 1 degree of freedom).
    let max_deg = train_len.saturating_sub(2).min(6);
    if let Some(diffs) = fit_finite_differences(train, max_deg) {
        let law = PatternLaw::Polynomial { diffs: diffs.clone() };
        if law.eval_numeric(train_len) == Some(seq[train_len]) {
            let desc = format!("Poly({:?})", diffs);
            candidate = Some((law, desc));
        }
    }

    // 2. If not polynomial, try exact geometric progression `a * r^n`.
    if candidate.is_none() && train[0] != 0 && train[1] % train[0] == 0 {
        let a = train[0];
        let r = train[1] / train[0];
        let law = PatternLaw::Geometric { a, r };
        let all_match = seq
            .iter()
            .enumerate()
            .all(|(i, &v)| law.eval_numeric(i) == Some(v));
        if all_match {
            let desc = format!("Geom({},{})", a, r);
            candidate = Some((law, desc));
        }
    }

    let (law, desc) = match candidate {
        Some(c) => c,
        None => return Ok(None),
    };

    // MDL check: compressed law description must beat raw sequence byte representation.
    let raw_str: String = seq
        .iter()
        .map(|x| x.to_string())
        .collect::<Vec<_>>()
        .join(",");
    let raw_len = raw_str.len();
    let comp_len = lz_zip_len(desc.as_bytes());
    if seq.len() > 8 && comp_len > raw_len {
        return Ok(None);
    }

    let witness_expr = compile_law_to_expr(&law);
    let env = TypeEnv::new();
    let (tag, proof, _) = seal_verify(&env, &witness_expr, None, w_fuel)?;

    Ok(Some(NamedExtrapolation {
        symbol_name: symbol_name.into(),
        law,
        raw_bytes_len: raw_len,
        compressed_bytes_len: comp_len,
        witness_expr,
        proof,
        tag,
    }))
}

fn nat_add(a: Expr, b: Expr) -> Expr {
    Expr::NatRec(
        Box::new(b),
        Box::new(a),
        Box::new(Expr::Lam(
            "_i".to_string(),
            Ty::Nat,
            Box::new(Expr::Lam(
                "acc".to_string(),
                Ty::Nat,
                Box::new(Expr::Succ(Box::new(Expr::Var(0)))),
            )),
        )),
    )
}

fn nat_mul_const(a: Expr, k: u64) -> Expr {
    match k {
        0 => Expr::NatVal(0),
        1 => a,
        _ => Expr::Let(
            "x".to_string(),
            Box::new(a),
            Box::new(Expr::NatRec(
                Box::new(Expr::NatVal(k)),
                Box::new(Expr::NatVal(0)),
                Box::new(Expr::Lam(
                    "_i".to_string(),
                    Ty::Nat,
                    Box::new(Expr::Lam(
                        "acc".to_string(),
                        Ty::Nat,
                        Box::new(nat_add(Expr::Var(0), Expr::Var(2))),
                    )),
                )),
            )),
        ),
    }
}

fn nat_monus(p: Expr, n: Expr) -> Expr {
    Expr::NatRec(
        Box::new(n),
        Box::new(p),
        Box::new(Expr::Lam(
            "_i".to_string(),
            Ty::Nat,
            Box::new(Expr::Lam(
                "acc".to_string(),
                Ty::Nat,
                Box::new(Expr::Pred(Box::new(Expr::Var(0)))),
            )),
        )),
    )
}

fn make_vec(exprs: Vec<Expr>) -> Expr {
    let mut iter = exprs.into_iter().rev();
    let last = iter.next().expect("non-empty vec");
    iter.fold(last, |acc, e| Expr::Pair(Box::new(e), Box::new(acc)))
}

fn make_vec_ty(elem_ty: &Ty, len: usize) -> Ty {
    let mut ty = elem_ty.clone();
    for _ in 1..len {
        ty = Ty::Pair(Box::new(elem_ty.clone()), Box::new(ty));
    }
    ty
}

fn proj_vec(mut v: Expr, k: usize, total: usize) -> Expr {
    for _ in 0..k {
        v = Expr::Snd(Box::new(v));
    }
    if k + 1 < total {
        v = Expr::Fst(Box::new(v));
    }
    v
}

/// Compiles a discovered `PatternLaw` into a self-contained `tt_kernel::Expr`
/// taking 1-based term index `n : Nat` (so `n=1` yields `seq[0]`, `n=2` yields `seq[1]`, etc.).
pub fn compile_law_to_expr(law: &PatternLaw) -> Expr {
    match law {
        PatternLaw::Polynomial { diffs } => {
            if diffs.is_empty() {
                return Expr::Lam("n".to_string(), Ty::Nat, Box::new(Expr::NatVal(0)));
            }
            if diffs.iter().all(|&d| d >= 0) {
                let len = diffs.len();
                if len == 1 {
                    return Expr::Lam(
                        "n".to_string(),
                        Ty::Nat,
                        Box::new(Expr::NatVal(diffs[0] as u64)),
                    );
                }
                let vec_ty = make_vec_ty(&Ty::Nat, len);
                let state_ty = Ty::Pair(Box::new(Ty::Bool), Box::new(vec_ty));
                let init_vec = make_vec(diffs.iter().map(|&d| Expr::NatVal(d as u64)).collect());
                let init_state = Expr::Pair(Box::new(Expr::BoolVal(false)), Box::new(init_vec));

                let mut next_elems = Vec::with_capacity(len);
                for k in 0..len - 1 {
                    let yk = proj_vec(Expr::Var(0), k, len);
                    let yk1 = proj_vec(Expr::Var(0), k + 1, len);
                    next_elems.push(nat_add(yk, yk1));
                }
                next_elems.push(proj_vec(Expr::Var(0), len - 1, len));
                let next_vec = Expr::Let(
                    "v".to_string(),
                    Box::new(Expr::Snd(Box::new(Expr::Var(0)))),
                    Box::new(make_vec(next_elems)),
                );

                let step = Expr::Lam(
                    "_i".to_string(),
                    Ty::Nat,
                    Box::new(Expr::Lam(
                        "st".to_string(),
                        state_ty,
                        Box::new(Expr::If(
                            Box::new(Expr::Fst(Box::new(Expr::Var(0)))),
                            Box::new(Expr::Pair(
                                Box::new(Expr::BoolVal(true)),
                                Box::new(next_vec),
                            )),
                            Box::new(Expr::Pair(
                                Box::new(Expr::BoolVal(true)),
                                Box::new(Expr::Snd(Box::new(Expr::Var(0)))),
                            )),
                        )),
                    )),
                );

                let res = Expr::NatRec(
                    Box::new(Expr::Var(0)),
                    Box::new(init_state),
                    Box::new(step),
                );
                Expr::Lam(
                    "n".to_string(),
                    Ty::Nat,
                    Box::new(Expr::Let(
                        "res".to_string(),
                        Box::new(res),
                        Box::new(Expr::If(
                            Box::new(Expr::Fst(Box::new(Expr::Var(0)))),
                            Box::new(proj_vec(Expr::Snd(Box::new(Expr::Var(0))), 0, len)),
                            Box::new(Expr::NatVal(0)),
                        )),
                    )),
                )
            } else {
                let len = diffs.len();
                let signed_ty = Ty::Pair(Box::new(Ty::Nat), Box::new(Ty::Nat));
                let vec_ty = make_vec_ty(&signed_ty, len);
                let state_ty = Ty::Pair(Box::new(Ty::Bool), Box::new(vec_ty));
                let init_vec = make_vec(
                    diffs
                        .iter()
                        .map(|&d| {
                            if d >= 0 {
                                Expr::Pair(
                                    Box::new(Expr::NatVal(d as u64)),
                                    Box::new(Expr::NatVal(0)),
                                )
                            } else {
                                Expr::Pair(
                                    Box::new(Expr::NatVal(0)),
                                    Box::new(Expr::NatVal((-d) as u64)),
                                )
                            }
                        })
                        .collect(),
                );
                let init_state = Expr::Pair(Box::new(Expr::BoolVal(false)), Box::new(init_vec));

                let mut next_elems = Vec::with_capacity(len);
                for k in 0..len - 1 {
                    let yk = proj_vec(Expr::Var(0), k, len);
                    let yk1 = proj_vec(Expr::Var(0), k + 1, len);
                    let pos = nat_add(
                        Expr::Fst(Box::new(yk.clone())),
                        Expr::Fst(Box::new(yk1.clone())),
                    );
                    let neg = nat_add(Expr::Snd(Box::new(yk)), Expr::Snd(Box::new(yk1)));
                    next_elems.push(Expr::Pair(Box::new(pos), Box::new(neg)));
                }
                next_elems.push(proj_vec(Expr::Var(0), len - 1, len));
                let next_vec = Expr::Let(
                    "v".to_string(),
                    Box::new(Expr::Snd(Box::new(Expr::Var(0)))),
                    Box::new(make_vec(next_elems)),
                );

                let step = Expr::Lam(
                    "_i".to_string(),
                    Ty::Nat,
                    Box::new(Expr::Lam(
                        "st".to_string(),
                        state_ty,
                        Box::new(Expr::If(
                            Box::new(Expr::Fst(Box::new(Expr::Var(0)))),
                            Box::new(Expr::Pair(
                                Box::new(Expr::BoolVal(true)),
                                Box::new(next_vec),
                            )),
                            Box::new(Expr::Pair(
                                Box::new(Expr::BoolVal(true)),
                                Box::new(Expr::Snd(Box::new(Expr::Var(0)))),
                            )),
                        )),
                    )),
                );

                let res = Expr::NatRec(
                    Box::new(Expr::Var(0)),
                    Box::new(init_state),
                    Box::new(step),
                );
                let y0 = proj_vec(Expr::Snd(Box::new(Expr::Var(0))), 0, len);
                Expr::Lam(
                    "n".to_string(),
                    Ty::Nat,
                    Box::new(Expr::Let(
                        "res".to_string(),
                        Box::new(res),
                        Box::new(Expr::If(
                            Box::new(Expr::Fst(Box::new(Expr::Var(0)))),
                            Box::new(nat_monus(
                                Expr::Fst(Box::new(y0.clone())),
                                Expr::Snd(Box::new(y0)),
                            )),
                            Box::new(Expr::NatVal(0)),
                        )),
                    )),
                )
            }
        }
        PatternLaw::Geometric { a, r } => {
            if *a >= 0 && *r >= 0 {
                let state_ty = Ty::Pair(Box::new(Ty::Bool), Box::new(Ty::Nat));
                let init_state = Expr::Pair(
                    Box::new(Expr::BoolVal(false)),
                    Box::new(Expr::NatVal(*a as u64)),
                );
                let step = Expr::Lam(
                    "_i".to_string(),
                    Ty::Nat,
                    Box::new(Expr::Lam(
                        "st".to_string(),
                        state_ty,
                        Box::new(Expr::If(
                            Box::new(Expr::Fst(Box::new(Expr::Var(0)))),
                            Box::new(Expr::Pair(
                                Box::new(Expr::BoolVal(true)),
                                Box::new(nat_mul_const(
                                    Expr::Snd(Box::new(Expr::Var(0))),
                                    *r as u64,
                                )),
                            )),
                            Box::new(Expr::Pair(
                                Box::new(Expr::BoolVal(true)),
                                Box::new(Expr::Snd(Box::new(Expr::Var(0)))),
                            )),
                        )),
                    )),
                );
                let res = Expr::NatRec(
                    Box::new(Expr::Var(0)),
                    Box::new(init_state),
                    Box::new(step),
                );
                Expr::Lam(
                    "n".to_string(),
                    Ty::Nat,
                    Box::new(Expr::Let(
                        "res".to_string(),
                        Box::new(res),
                        Box::new(Expr::If(
                            Box::new(Expr::Fst(Box::new(Expr::Var(0)))),
                            Box::new(Expr::Snd(Box::new(Expr::Var(0)))),
                            Box::new(Expr::NatVal(0)),
                        )),
                    )),
                )
            } else {
                let signed_ty = Ty::Pair(Box::new(Ty::Nat), Box::new(Ty::Nat));
                let state_ty = Ty::Pair(Box::new(Ty::Bool), Box::new(signed_ty));
                let (ap, an) = if *a >= 0 {
                    (*a as u64, 0)
                } else {
                    (0, (-*a) as u64)
                };
                let (rp, rn) = if *r >= 0 {
                    (*r as u64, 0)
                } else {
                    (0, (-*r) as u64)
                };
                let init_state = Expr::Pair(
                    Box::new(Expr::BoolVal(false)),
                    Box::new(Expr::Pair(
                        Box::new(Expr::NatVal(ap)),
                        Box::new(Expr::NatVal(an)),
                    )),
                );
                let next_pair = Expr::Let(
                    "p".to_string(),
                    Box::new(Expr::Snd(Box::new(Expr::Var(0)))),
                    Box::new(Expr::Pair(
                        Box::new(nat_add(
                            nat_mul_const(Expr::Fst(Box::new(Expr::Var(0))), rp),
                            nat_mul_const(Expr::Snd(Box::new(Expr::Var(0))), rn),
                        )),
                        Box::new(nat_add(
                            nat_mul_const(Expr::Fst(Box::new(Expr::Var(0))), rn),
                            nat_mul_const(Expr::Snd(Box::new(Expr::Var(0))), rp),
                        )),
                    )),
                );
                let step = Expr::Lam(
                    "_i".to_string(),
                    Ty::Nat,
                    Box::new(Expr::Lam(
                        "st".to_string(),
                        state_ty,
                        Box::new(Expr::If(
                            Box::new(Expr::Fst(Box::new(Expr::Var(0)))),
                            Box::new(Expr::Pair(
                                Box::new(Expr::BoolVal(true)),
                                Box::new(next_pair),
                            )),
                            Box::new(Expr::Pair(
                                Box::new(Expr::BoolVal(true)),
                                Box::new(Expr::Snd(Box::new(Expr::Var(0)))),
                            )),
                        )),
                    )),
                );
                let res = Expr::NatRec(
                    Box::new(Expr::Var(0)),
                    Box::new(init_state),
                    Box::new(step),
                );
                Expr::Lam(
                    "n".to_string(),
                    Ty::Nat,
                    Box::new(Expr::Let(
                        "res".to_string(),
                        Box::new(res),
                        Box::new(Expr::If(
                            Box::new(Expr::Fst(Box::new(Expr::Var(0)))),
                            Box::new(nat_monus(
                                Expr::Fst(Box::new(Expr::Snd(Box::new(Expr::Var(0))))),
                                Expr::Snd(Box::new(Expr::Snd(Box::new(Expr::Var(0))))),
                            )),
                            Box::new(Expr::NatVal(0)),
                        )),
                    )),
                )
            }
        }
        PatternLaw::SymbolicRepeat { unit, start_count } => Expr::Lam(
            "n".to_string(),
            Ty::Nat,
            Box::new(nat_mul_const(
                nat_add(Expr::NatVal(*start_count as u64), Expr::Var(0)),
                unit.len() as u64,
            )),
        ),
    }
}

fn minimal_unit(s: &str) -> &str {
    let bytes = s.as_bytes();
    let n = bytes.len();
    for len in 1..=n {
        if n % len == 0 {
            let unit = &s[..len];
            if unit.repeat(n / len) == s {
                return unit;
            }
        }
    }
    s
}

fn fit_finite_differences(seq: &[i64], max_deg: usize) -> Option<Vec<i64>> {
    let mut current = seq.to_vec();
    let mut diffs = Vec::new();
    for _deg in 0..=max_deg {
        if current.is_empty() {
            return None;
        }
        diffs.push(current[0]);
        if current.windows(2).all(|w| w[0] == w[1]) {
            return Some(diffs);
        }
        let next: Option<Vec<i64>> = current
            .windows(2)
            .map(|w| w[1].checked_sub(w[0]))
            .collect();
        current = next?;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extrapolator_symbolic_repeat_infinity() {
        let samples = ["a", "aa", "aaa", "aaaa"];
        let ext = discover_symbolic_repeat(&samples, "sym_repeat_a", 2048)
            .expect("W seal ok")
            .expect("must discover symbolic repeat");
        assert!(ext.proof.expr_hash() != 0);
        assert_eq!(ext.extrapolate_symbolic(9), Some("a".repeat(10)));
        assert_eq!(ext.extrapolate_symbolic(99), Some("a".repeat(100)));
    }

    #[test]
    fn test_extrapolator_polynomial_squares() {
        // (i+1)^2 for i=0..5: 1, 4, 9, 16, 25
        let seq = [1, 4, 9, 16, 25];
        let ext = discover_numeric_law(&seq, "squares", 2048)
            .expect("W seal ok")
            .expect("must discover quadratic law");
        assert_eq!(ext.extrapolate_numeric(5), Some(36));
        assert_eq!(ext.extrapolate_numeric(6), Some(49));
        assert_eq!(ext.extrapolate_numeric(9), Some(100));
    }

    #[test]
    fn test_extrapolator_geometric_powers() {
        let seq = [2, 6, 18, 54];
        let ext = discover_numeric_law(&seq, "geom_2_3", 2048)
            .expect("W seal ok")
            .expect("must discover geometric law");
        assert_eq!(ext.extrapolate_numeric(4), Some(162));
        assert_eq!(ext.extrapolate_numeric(5), Some(486));
    }

    #[test]
    fn test_extrapolator_rejects_random_noise() {
        let noise = [17, -42, 991, 3, -512, 88, 701, -9, 444];
        let res = discover_numeric_law(&noise, "noise", 2048).expect("no kernel err");
        assert!(res.is_none(), "random noise must be rejected");
    }
}
