//! Pillar 3: Minimal Fuel-Bounded Type Theory Kernel (`tt_kernel`),
//! Unforgeable `referee_seal::RealProof`, and 3-Witness Spoken Bus (`L`, `T`, `W`).
//!
//! Std-only Rust, zero external crates, zero unsafe, zero OS/shell exec.

use std::fmt;

use crate::core::trit_kjv::Trit;

/// Maximum AST node count permitted by the kernel to prevent DoS.
pub const MAX_AST_NODES: usize = 1024;

/// Types in the minimal fuel-bounded type theory.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Ty {
    Unit,
    Bool,
    Nat,
    Trit,
    Arrow(Box<Ty>, Box<Ty>),
    Pair(Box<Ty>, Box<Ty>),
    /// Powerset / Fiber Comprehension `Sym -> Set(Sym)` (`P(T)` jumping cardinal/universe rank `k -> k + 1`).
    Set(Box<Ty>),
    /// Universe level `U_k` for `U_k -> U_{k+1}` lifting.
    Universe(u32),
}

impl Ty {
    /// Returns the universe level of this type.
    pub fn universe_level(&self) -> u32 {
        match self {
            Ty::Universe(k) => *k,
            Ty::Set(elem) => elem.universe_level() + 1,
            Ty::Arrow(a, b) | Ty::Pair(a, b) => a.universe_level().max(b.universe_level()),
            _ => 0,
        }
    }

    /// Canonical FNV-1a structural hash of this type.
    pub fn canonical_structural_hash(&self) -> u64 {
        let mut h = 0xcbf29ce484222325u64;
        self.hash_into(&mut h);
        h
    }

    fn hash_into(&self, h: &mut u64) {
        const P: u64 = 0x100000001b3;
        let mix = |h: &mut u64, b: u8| {
            *h ^= b as u64;
            *h = h.wrapping_mul(P);
        };
        match self {
            Ty::Unit => mix(h, 0x01),
            Ty::Bool => mix(h, 0x02),
            Ty::Nat => mix(h, 0x03),
            Ty::Trit => mix(h, 0x04),
            Ty::Arrow(a, b) => {
                mix(h, 0x05);
                a.hash_into(h);
                b.hash_into(h);
            }
            Ty::Pair(a, b) => {
                mix(h, 0x06);
                a.hash_into(h);
                b.hash_into(h);
            }
            Ty::Set(elem) => {
                mix(h, 0x07);
                elem.hash_into(h);
            }
            Ty::Universe(k) => {
                mix(h, 0x08);
                for b in k.to_le_bytes() {
                    mix(h, b);
                }
            }
        }
    }
}

/// Expressions in the minimal fuel-bounded type theory (de Bruijn indexed).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Expr {
    UnitVal,
    BoolVal(bool),
    NatVal(u64),
    TritVal(i8),
    Var(usize),
    Lam(String, Ty, Box<Expr>),
    App(Box<Expr>, Box<Expr>),
    Pair(Box<Expr>, Box<Expr>),
    Fst(Box<Expr>),
    Snd(Box<Expr>),
    If(Box<Expr>, Box<Expr>, Box<Expr>),
    Succ(Box<Expr>),
    Pred(Box<Expr>),
    NatRec(Box<Expr>, Box<Expr>, Box<Expr>),
    Let(String, Box<Expr>, Box<Expr>),
    /// Universe lift `U_k -> U_{k+1}` checked strictly by `W`.
    Lift(u32, Box<Expr>),
}

impl Expr {
    /// Canonical FNV-1a structural hash of the AST, ignoring binder display names
    /// in `Expr::Lam` and `Expr::Let`.
    pub fn canonical_structural_hash(&self) -> u64 {
        let mut h = 0xcbf29ce484222325u64;
        self.hash_into(&mut h);
        h
    }

    fn hash_into(&self, h: &mut u64) {
        const P: u64 = 0x100000001b3;
        let mix = |h: &mut u64, b: u8| {
            *h ^= b as u64;
            *h = h.wrapping_mul(P);
        };
        match self {
            Expr::UnitVal => mix(h, 0x10),
            Expr::BoolVal(v) => {
                mix(h, 0x11);
                mix(h, if *v { 1 } else { 0 });
            }
            Expr::NatVal(n) => {
                mix(h, 0x12);
                for b in n.to_le_bytes() {
                    mix(h, b);
                }
            }
            Expr::TritVal(t) => {
                mix(h, 0x13);
                mix(h, *t as u8);
            }
            Expr::Var(idx) => {
                mix(h, 0x14);
                for b in (*idx as u64).to_le_bytes() {
                    mix(h, b);
                }
            }
            Expr::Lam(_, ty, body) => {
                mix(h, 0x15);
                ty.hash_into(h);
                body.hash_into(h);
            }
            Expr::App(f, x) => {
                mix(h, 0x16);
                f.hash_into(h);
                x.hash_into(h);
            }
            Expr::Pair(a, b) => {
                mix(h, 0x17);
                a.hash_into(h);
                b.hash_into(h);
            }
            Expr::Fst(e) => {
                mix(h, 0x18);
                e.hash_into(h);
            }
            Expr::Snd(e) => {
                mix(h, 0x19);
                e.hash_into(h);
            }
            Expr::If(c, t, e) => {
                mix(h, 0x1a);
                c.hash_into(h);
                t.hash_into(h);
                e.hash_into(h);
            }
            Expr::Succ(e) => {
                mix(h, 0x1b);
                e.hash_into(h);
            }
            Expr::Pred(e) => {
                mix(h, 0x1c);
                e.hash_into(h);
            }
            Expr::NatRec(z, s, n) => {
                mix(h, 0x1d);
                z.hash_into(h);
                s.hash_into(h);
                n.hash_into(h);
            }
            Expr::Let(_, a, b) => {
                mix(h, 0x1e);
                a.hash_into(h);
                b.hash_into(h);
            }
            Expr::Lift(lvl, e) => {
                mix(h, 0x1f);
                for b in lvl.to_le_bytes() {
                    mix(h, b);
                }
                e.hash_into(h);
            }
        }
    }

    /// Counts AST nodes (bounded) to guard against oversized expressions.
    pub fn node_count(&self) -> usize {
        match self {
            Expr::UnitVal
            | Expr::BoolVal(_)
            | Expr::NatVal(_)
            | Expr::TritVal(_)
            | Expr::Var(_) => 1,
            Expr::Lam(_, _, body)
            | Expr::Fst(body)
            | Expr::Snd(body)
            | Expr::Succ(body)
            | Expr::Pred(body)
            | Expr::Lift(_, body) => {
                1usize.saturating_add(body.node_count())
            }
            Expr::App(a, b) | Expr::Pair(a, b) | Expr::Let(_, a, b) => {
                1usize.saturating_add(a.node_count()).saturating_add(b.node_count())
            }
            Expr::If(a, b, c) | Expr::NatRec(a, b, c) => 1usize
                .saturating_add(a.node_count())
                .saturating_add(b.node_count())
                .saturating_add(c.node_count()),
        }
    }

    /// Returns `true` iff the AST contains at least one computational/abstraction node
    /// (`Lam`, `App`, `NatRec`, `Let`, `If`, or `Lift`), rejecting bare ground literals.
    pub fn has_computational_structure(&self) -> bool {
        match self {
            Expr::Lam(_, _, _)
            | Expr::App(_, _)
            | Expr::NatRec(_, _, _)
            | Expr::Let(_, _, _)
            | Expr::If(_, _, _)
            | Expr::Lift(_, _) => true,
            Expr::Fst(a) | Expr::Snd(a) | Expr::Succ(a) | Expr::Pred(a) => {
                a.has_computational_structure()
            }
            Expr::Pair(a, b) => {
                a.has_computational_structure() || b.has_computational_structure()
            }
            Expr::UnitVal
            | Expr::BoolVal(_)
            | Expr::NatVal(_)
            | Expr::TritVal(_)
            | Expr::Var(_) => false,
        }
    }
}

/// Runtime values produced by `eval_fuel`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    UnitVal,
    BoolVal(bool),
    NatVal(u64),
    TritVal(i8),
    PairVal(Box<Value>, Box<Value>),
    Closure {
        param_name: String,
        body: Expr,
        env: Vec<Value>,
    },
}

/// Typing environment (de Bruijn stack: index 0 is the most recent binding).
#[derive(Clone, Debug, Default)]
pub struct TypeEnv {
    bindings: Vec<(String, Ty)>,
}

impl TypeEnv {
    pub fn new() -> Self {
        Self {
            bindings: Vec::new(),
        }
    }

    pub fn push(&mut self, name: impl Into<String>, ty: Ty) {
        self.bindings.push((name.into(), ty));
    }

    pub fn pop(&mut self) -> Option<(String, Ty)> {
        self.bindings.pop()
    }

    pub fn get(&self, idx: usize) -> Option<&Ty> {
        let len = self.bindings.len();
        if idx < len {
            Some(&self.bindings[len - 1 - idx].1)
        } else {
            None
        }
    }

    pub fn len(&self) -> usize {
        self.bindings.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bindings.is_empty()
    }
}

/// Errors returned by the typechecker, evaluator, or referee seal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KernelError {
    OutOfFuel,
    UnboundVar(usize),
    TypeMismatch { expected: String, found: String },
    InvalidTrit(i8),
    UniverseMismatch { expected: u32, found: u32 },
    NotAFunction,
    NotAPair,
    NotANat,
    NotABool,
    AstTooLarge(usize),
}

impl fmt::Display for KernelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            KernelError::OutOfFuel => write!(f, "out of fuel"),
            KernelError::UnboundVar(i) => write!(f, "unbound de Bruijn variable {i}"),
            KernelError::TypeMismatch { expected, found } => {
                write!(f, "type mismatch: expected {expected}, found {found}")
            }
            KernelError::InvalidTrit(v) => write!(f, "invalid trit value {v} (must be -1, 0, or 1)"),
            KernelError::UniverseMismatch { expected, found } => {
                write!(f, "universe mismatch: expected U_{expected}, found U_{found}")
            }
            KernelError::NotAFunction => write!(f, "expected function type/value"),
            KernelError::NotAPair => write!(f, "expected pair type/value"),
            KernelError::NotANat => write!(f, "expected Nat type/value"),
            KernelError::NotABool => write!(f, "expected Bool type/value"),
            KernelError::AstTooLarge(n) => write!(f, "AST too large ({n} > {MAX_AST_NODES})"),
        }
    }
}

#[inline]
fn consume_fuel(fuel: u64) -> Result<u64, KernelError> {
    if fuel == 0 {
        Err(KernelError::OutOfFuel)
    } else {
        Ok(fuel - 1)
    }
}

/// Fuel-bounded typechecker. Returns `(inferred_type, remaining_fuel)`.
pub fn typecheck(env: &TypeEnv, expr: &Expr, fuel: u64) -> Result<(Ty, u64), KernelError> {
    let nodes = expr.node_count();
    if nodes > MAX_AST_NODES {
        return Err(KernelError::AstTooLarge(nodes));
    }
    let mut local_env = env.clone();
    typecheck_inner(&mut local_env, expr, fuel)
}

fn typecheck_inner(env: &mut TypeEnv, expr: &Expr, fuel: u64) -> Result<(Ty, u64), KernelError> {
    let fuel = consume_fuel(fuel)?;
    match expr {
        Expr::UnitVal => Ok((Ty::Unit, fuel)),
        Expr::BoolVal(_) => Ok((Ty::Bool, fuel)),
        Expr::NatVal(_) => Ok((Ty::Nat, fuel)),
        Expr::TritVal(v) => {
            if *v == -1 || *v == 0 || *v == 1 {
                Ok((Ty::Trit, fuel))
            } else {
                Err(KernelError::InvalidTrit(*v))
            }
        }
        Expr::Var(idx) => match env.get(*idx) {
            Some(ty) => Ok((ty.clone(), fuel)),
            None => Err(KernelError::UnboundVar(*idx)),
        },
        Expr::Lam(name, param_ty, body) => {
            env.push(name.clone(), param_ty.clone());
            let res = typecheck_inner(env, body, fuel);
            env.pop();
            let (ret_ty, rem) = res?;
            Ok((Ty::Arrow(Box::new(param_ty.clone()), Box::new(ret_ty)), rem))
        }
        Expr::App(func, arg) => {
            let (func_ty, fuel) = typecheck_inner(env, func, fuel)?;
            let (arg_ty, fuel) = typecheck_inner(env, arg, fuel)?;
            match func_ty {
                Ty::Arrow(param_ty, ret_ty) => {
                    if *param_ty == arg_ty {
                        Ok((*ret_ty, fuel))
                    } else {
                        Err(KernelError::TypeMismatch {
                            expected: format!("{param_ty:?}"),
                            found: format!("{arg_ty:?}"),
                        })
                    }
                }
                _ => Err(KernelError::NotAFunction),
            }
        }
        Expr::Pair(a, b) => {
            let (ta, fuel) = typecheck_inner(env, a, fuel)?;
            let (tb, fuel) = typecheck_inner(env, b, fuel)?;
            Ok((Ty::Pair(Box::new(ta), Box::new(tb)), fuel))
        }
        Expr::Fst(p) => {
            let (tp, fuel) = typecheck_inner(env, p, fuel)?;
            match tp {
                Ty::Pair(a, _) => Ok((*a, fuel)),
                _ => Err(KernelError::NotAPair),
            }
        }
        Expr::Snd(p) => {
            let (tp, fuel) = typecheck_inner(env, p, fuel)?;
            match tp {
                Ty::Pair(_, b) => Ok((*b, fuel)),
                _ => Err(KernelError::NotAPair),
            }
        }
        Expr::If(cond, t_br, f_br) => {
            let (tc, fuel) = typecheck_inner(env, cond, fuel)?;
            if tc != Ty::Bool {
                return Err(KernelError::NotABool);
            }
            let (tt, fuel) = typecheck_inner(env, t_br, fuel)?;
            let (tf, fuel) = typecheck_inner(env, f_br, fuel)?;
            if tt == tf {
                Ok((tt, fuel))
            } else {
                Err(KernelError::TypeMismatch {
                    expected: format!("{tt:?}"),
                    found: format!("{tf:?}"),
                })
            }
        }
        Expr::Succ(n) => {
            let (tn, fuel) = typecheck_inner(env, n, fuel)?;
            if tn == Ty::Nat {
                Ok((Ty::Nat, fuel))
            } else {
                Err(KernelError::NotANat)
            }
        }
        Expr::Pred(n) => {
            let (tn, fuel) = typecheck_inner(env, n, fuel)?;
            if tn == Ty::Nat {
                Ok((Ty::Nat, fuel))
            } else {
                Err(KernelError::NotANat)
            }
        }
        Expr::NatRec(n, base, step) => {
            let (tn, fuel) = typecheck_inner(env, n, fuel)?;
            if tn != Ty::Nat {
                return Err(KernelError::NotANat);
            }
            let (t_base, fuel) = typecheck_inner(env, base, fuel)?;
            let (t_step, fuel) = typecheck_inner(env, step, fuel)?;
            let expected_step = Ty::Arrow(
                Box::new(Ty::Nat),
                Box::new(Ty::Arrow(Box::new(t_base.clone()), Box::new(t_base.clone()))),
            );
            if t_step == expected_step {
                Ok((t_base, fuel))
            } else {
                Err(KernelError::TypeMismatch {
                    expected: format!("{expected_step:?}"),
                    found: format!("{t_step:?}"),
                })
            }
        }
        Expr::Let(name, val, body) => {
            let (tv, fuel) = typecheck_inner(env, val, fuel)?;
            env.push(name.clone(), tv);
            let res = typecheck_inner(env, body, fuel);
            env.pop();
            res
        }
        Expr::Lift(target_level, inner) => {
            let (t_inner, fuel) = typecheck_inner(env, inner, fuel)?;
            let current_level = t_inner.universe_level();
            if *target_level == current_level.saturating_add(1) {
                Ok((Ty::Universe(*target_level), fuel))
            } else {
                Err(KernelError::UniverseMismatch {
                    expected: current_level.saturating_add(1),
                    found: *target_level,
                })
            }
        }
    }
}

/// Fuel-bounded evaluator. Terminates on every input with zero panics.
pub fn eval_fuel(env: &[Value], expr: &Expr, fuel: u64) -> Result<(Value, u64), KernelError> {
    let fuel = consume_fuel(fuel)?;
    match expr {
        Expr::UnitVal => Ok((Value::UnitVal, fuel)),
        Expr::BoolVal(b) => Ok((Value::BoolVal(*b), fuel)),
        Expr::NatVal(n) => Ok((Value::NatVal(*n), fuel)),
        Expr::TritVal(v) => {
            if *v == -1 || *v == 0 || *v == 1 {
                Ok((Value::TritVal(*v), fuel))
            } else {
                Err(KernelError::InvalidTrit(*v))
            }
        }
        Expr::Var(idx) => {
            let len = env.len();
            if *idx < len {
                Ok((env[len - 1 - *idx].clone(), fuel))
            } else {
                Err(KernelError::UnboundVar(*idx))
            }
        }
        Expr::Lam(param_name, _, body) => Ok((
            Value::Closure {
                param_name: param_name.clone(),
                body: (**body).clone(),
                env: env.to_vec(),
            },
            fuel,
        )),
        Expr::App(func, arg) => {
            let (f_val, fuel) = eval_fuel(env, func, fuel)?;
            let (a_val, fuel) = eval_fuel(env, arg, fuel)?;
            apply_value(f_val, a_val, fuel)
        }
        Expr::Pair(a, b) => {
            let (va, fuel) = eval_fuel(env, a, fuel)?;
            let (vb, fuel) = eval_fuel(env, b, fuel)?;
            Ok((Value::PairVal(Box::new(va), Box::new(vb)), fuel))
        }
        Expr::Fst(p) => {
            let (vp, fuel) = eval_fuel(env, p, fuel)?;
            match vp {
                Value::PairVal(a, _) => Ok((*a, fuel)),
                _ => Err(KernelError::NotAPair),
            }
        }
        Expr::Snd(p) => {
            let (vp, fuel) = eval_fuel(env, p, fuel)?;
            match vp {
                Value::PairVal(_, b) => Ok((*b, fuel)),
                _ => Err(KernelError::NotAPair),
            }
        }
        Expr::If(cond, t_br, f_br) => {
            let (vc, fuel) = eval_fuel(env, cond, fuel)?;
            match vc {
                Value::BoolVal(true) => eval_fuel(env, t_br, fuel),
                Value::BoolVal(false) => eval_fuel(env, f_br, fuel),
                _ => Err(KernelError::NotABool),
            }
        }
        Expr::Succ(n) => {
            let (vn, fuel) = eval_fuel(env, n, fuel)?;
            match vn {
                Value::NatVal(k) => Ok((Value::NatVal(k.saturating_add(1)), fuel)),
                _ => Err(KernelError::NotANat),
            }
        }
        Expr::Pred(n) => {
            let (vn, fuel) = eval_fuel(env, n, fuel)?;
            match vn {
                Value::NatVal(k) => Ok((Value::NatVal(k.saturating_sub(1)), fuel)),
                _ => Err(KernelError::NotANat),
            }
        }
        Expr::NatRec(n_expr, base_expr, step_expr) => {
            let (vn, mut fuel) = eval_fuel(env, n_expr, fuel)?;
            let count = match vn {
                Value::NatVal(k) => k,
                _ => return Err(KernelError::NotANat),
            };
            let (mut acc, rem) = eval_fuel(env, base_expr, fuel)?;
            fuel = rem;
            let (step_fn, rem) = eval_fuel(env, step_expr, fuel)?;
            fuel = rem;
            for i in 0..count {
                fuel = consume_fuel(fuel)?;
                let (partial, rem1) = apply_value(step_fn.clone(), Value::NatVal(i), fuel)?;
                let (next_acc, rem2) = apply_value(partial, acc, rem1)?;
                acc = next_acc;
                fuel = rem2;
            }
            Ok((acc, fuel))
        }
        Expr::Let(_, val, body) => {
            let (vv, fuel) = eval_fuel(env, val, fuel)?;
            let mut next_env = env.to_vec();
            next_env.push(vv);
            eval_fuel(&next_env, body, fuel)
        }
        Expr::Lift(_, inner) => eval_fuel(env, inner, fuel),
    }
}

fn apply_value(func: Value, arg: Value, fuel: u64) -> Result<(Value, u64), KernelError> {
    let fuel = consume_fuel(fuel)?;
    match func {
        Value::Closure { body, mut env, .. } => {
            env.push(arg);
            eval_fuel(&env, &body, fuel)
        }
        _ => Err(KernelError::NotAFunction),
    }
}

/// Checks behavioral equivalence of two function expressions `e1` and `e2`
/// across a slice of `test_inputs` under a strict fuel budget.
pub fn check_behavioral_equiv(
    e1: &Expr,
    e2: &Expr,
    test_inputs: &[Value],
    fuel: u64,
) -> Result<bool, KernelError> {
    let mut rem = fuel;
    let (v1, r1) = eval_fuel(&[], e1, rem)?;
    rem = r1;
    let (v2, r2) = eval_fuel(&[], e2, rem)?;
    rem = r2;

    for input in test_inputs {
        let (out1, r_out1) = apply_value(v1.clone(), input.clone(), rem)?;
        let (out2, r_out2) = apply_value(v2.clone(), input.clone(), r_out1)?;
        rem = r_out2;
        if out1 != out2 {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Deterministic 64-bit FNV-1a hash helper for ASTs, types, and symbols.
pub fn fnv1a_hash_bytes(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// Unforgeable referee seal module.
/// `RealProof` has private fields so NO code outside `referee_seal` can mint it.
pub mod referee_seal {
    use super::{eval_fuel, fnv1a_hash_bytes, typecheck, Expr, KernelError, Ty, TypeEnv};

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Tag {
        Proposed,
        Real,
        Vetoed,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct RealProof {
        expr_hash: u64,
        ty_hash: u64,
        universe_level: u32,
        fuel_used: u64,
        _private: (),
    }

    impl RealProof {
        pub fn expr_hash(&self) -> u64 {
            self.expr_hash
        }

        pub fn ty_hash(&self) -> u64 {
            self.ty_hash
        }

        pub fn universe_level(&self) -> u32 {
            self.universe_level
        }

        pub fn fuel_used(&self) -> u64 {
            self.fuel_used
        }
    }

    /// The ONLY way to mint `RealProof` and `Tag::Real`:
    /// passes `typecheck` (and optional `expected_ty`) + `eval_fuel` (when `env` is empty).
    pub fn seal_verify(
        env: &TypeEnv,
        expr: &Expr,
        expected_ty: Option<&Ty>,
        fuel: u64,
    ) -> Result<(Tag, RealProof, Ty), KernelError> {
        let (inferred_ty, rem_fuel) = typecheck(env, expr, fuel)?;
        if let Some(exp) = expected_ty {
            if &inferred_ty != exp {
                return Err(KernelError::TypeMismatch {
                    expected: format!("{exp:?}"),
                    found: format!("{inferred_ty:?}"),
                });
            }
        }

        let final_fuel = if env.is_empty() {
            let (_, eval_rem) = eval_fuel(&[], expr, rem_fuel)?;
            eval_rem
        } else {
            rem_fuel
        };

        let expr_hash = fnv1a_hash_bytes(format!("{expr:?}").as_bytes());
        let ty_hash = fnv1a_hash_bytes(format!("{inferred_ty:?}").as_bytes());
        let proof = RealProof {
            expr_hash,
            ty_hash,
            universe_level: inferred_ty.universe_level(),
            fuel_used: fuel.saturating_sub(final_fuel),
            _private: (),
        };

        Ok((Tag::Real, proof, inferred_ty))
    }
}

/// A proposal submitted to the 3-Witness Spoken Bus (`L`, `T`, `W`).
#[derive(Clone, Debug)]
pub struct SpokenProposal {
    pub symbol: String,
    pub spoken_tokens: Vec<u32>,
    pub expr: Expr,
    pub expected_ty: Option<Ty>,
    pub mdl_gain_bits: f32,
    pub lola_consistent: bool,
}

/// Verdict recorded for each of the 3 witnesses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WitnessVerdict {
    pub l_dreamer: Trit,
    pub t_keeper: Trit,
    pub w_referee: Trit,
}

/// A symbol promoted to the crystal table with an unforgeable `RealProof`.
#[derive(Clone, Debug)]
pub struct PromotedSymbol {
    pub symbol: String,
    pub spoken_tokens: Vec<u32>,
    pub ty: Ty,
    pub tag: referee_seal::Tag,
    pub proof: referee_seal::RealProof,
}

/// Result of `WitnessBus::propose_and_adjudicate`.
#[derive(Clone, Debug)]
pub struct AdjudicationResult {
    pub verdict: WitnessVerdict,
    pub tag: referee_seal::Tag,
    pub promoted: Option<PromotedSymbol>,
}

/// 3-Witness Spoken Bus (`L` Dreamer, `T` Keeper, `W` Referee).
#[derive(Clone, Debug)]
pub struct WitnessBus {
    sealed_hashes: Vec<u64>,
    fuel_budget: u64,
}

impl WitnessBus {
    pub fn new(sealed_hashes: Vec<u64>, fuel_budget: u64) -> Self {
        Self {
            sealed_hashes,
            fuel_budget,
        }
    }

    /// Witness `L` (Dreamer/Logos): non-empty spoken form + positive MDL gain + computational AST
    /// + honest MDL bound against `spoken_tokens` compressibility.
    pub fn check_l_dreamer(&self, proposal: &SpokenProposal) -> Trit {
        if proposal.symbol.is_empty()
            || proposal.spoken_tokens.is_empty()
            || !proposal.mdl_gain_bits.is_finite()
            || proposal.mdl_gain_bits <= 0.0
            || proposal.expr.node_count() < 2
            || !proposal.expr.has_computational_structure()
        {
            return Trit::Neg;
        }
        let max_plausible_bits = (proposal.spoken_tokens.len() as f32) * 16.0;
        if proposal.mdl_gain_bits > max_plausible_bits {
            return Trit::Neg;
        }
        if proposal.spoken_tokens.len() >= 16 {
            let bytes: Vec<u8> = proposal
                .spoken_tokens
                .iter()
                .map(|&t| (t & 0xFF) as u8)
                .collect();
            if crate::core::primitives::lz_zip_len(&bytes) >= bytes.len()
                && proposal.mdl_gain_bits > 4.0
            {
                return Trit::Neg;
            }
        }
        Trit::Pos
    }

    /// Witness `T` (Keeper/Time): LOLA consistency + no symbol-hash or canonical AST-hash collision
    /// with sealed `T_0` or crystal table.
    pub fn check_t_keeper(&self, proposal: &SpokenProposal) -> Trit {
        let sym_hash = fnv1a_hash_bytes(proposal.symbol.as_bytes());
        let ast_hash = proposal.expr.canonical_structural_hash();
        if proposal.lola_consistent
            && !self.sealed_hashes.contains(&sym_hash)
            && !self.sealed_hashes.contains(&ast_hash)
        {
            Trit::Pos
        } else {
            Trit::Neg
        }
    }

    /// Witness `W` (Referee/Witness): runs `referee_seal::seal_verify`.
    pub fn check_w_referee(
        &self,
        env: &TypeEnv,
        proposal: &SpokenProposal,
    ) -> (Trit, Option<(referee_seal::RealProof, Ty)>) {
        match referee_seal::seal_verify(
            env,
            &proposal.expr,
            proposal.expected_ty.as_ref(),
            self.fuel_budget,
        ) {
            Ok((referee_seal::Tag::Real, proof, ty)) => (Trit::Pos, Some((proof, ty))),
            _ => (Trit::Neg, None),
        }
    }

    /// Adjudicates a `SpokenProposal`.
    /// Promotes to `PromotedSymbol` with `Tag::Real` and `RealProof` IF AND ONLY IF
    /// `[L: Pos, T: Pos, W: Pos]` AND `RealProof` is present.
    pub fn propose_and_adjudicate(
        &mut self,
        env: &TypeEnv,
        proposal: SpokenProposal,
    ) -> AdjudicationResult {
        let l = self.check_l_dreamer(&proposal);
        let t = self.check_t_keeper(&proposal);
        let (w, w_proof) = self.check_w_referee(env, &proposal);

        let verdict = WitnessVerdict {
            l_dreamer: l,
            t_keeper: t,
            w_referee: w,
        };

        if l == Trit::Pos && t == Trit::Pos && w == Trit::Pos {
            if let Some((proof, ty)) = w_proof {
                self.sealed_hashes
                    .push(fnv1a_hash_bytes(proposal.symbol.as_bytes()));
                self.sealed_hashes
                    .push(proposal.expr.canonical_structural_hash());
                return AdjudicationResult {
                    verdict,
                    tag: referee_seal::Tag::Real,
                    promoted: Some(PromotedSymbol {
                        symbol: proposal.symbol,
                        spoken_tokens: proposal.spoken_tokens,
                        ty,
                        tag: referee_seal::Tag::Real,
                        proof,
                    }),
                };
            }
        }

        AdjudicationResult {
            verdict,
            tag: referee_seal::Tag::Vetoed,
            promoted: None,
        }
    }

    /// Adjudicates a `SpokenProposal` with Witness `T` (Keeper) independently verifying
    /// actual `LolaString` soundness (`verify_lola_sound(axioms, spine)`) and rejecting
    /// duplicate canonical AST expressions even when renamed or when `lola_consistent` lies.
    pub fn adjudicate_with_lola(
        &mut self,
        env: &TypeEnv,
        axioms: &[crate::core::lola::Fm],
        spine: &crate::core::lola::LolaString,
        mut proposal: SpokenProposal,
    ) -> AdjudicationResult {
        let sound = crate::core::lola::verify_lola_sound(axioms, spine);
        proposal.lola_consistent = proposal.lola_consistent && sound;
        self.propose_and_adjudicate(env, proposal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_typecheck_and_eval_lam_app_pair_trit() {
        let env = TypeEnv::new();
        // (\x: Nat. (x, 1_trit)) 42
        let expr = Expr::App(
            Box::new(Expr::Lam(
                "x".into(),
                Ty::Nat,
                Box::new(Expr::Pair(
                    Box::new(Expr::Var(0)),
                    Box::new(Expr::TritVal(-1)),
                )),
            )),
            Box::new(Expr::NatVal(42)),
        );
        let (ty, rem) = typecheck(&env, &expr, 100).expect("typecheck");
        assert_eq!(ty, Ty::Pair(Box::new(Ty::Nat), Box::new(Ty::Trit)));
        assert!(rem < 100);

        let (val, _) = eval_fuel(&[], &expr, 100).expect("eval");
        assert_eq!(
            val,
            Value::PairVal(Box::new(Value::NatVal(42)), Box::new(Value::TritVal(-1)))
        );
    }

    #[test]
    fn test_natrec_and_lift() {
        let env = TypeEnv::new();
        // Sum 0..4 = 0 + 0 + 1 + 2 + 3 = 6
        let step = Expr::Lam(
            "i".into(),
            Ty::Nat,
            Box::new(Expr::Lam(
                "acc".into(),
                Ty::Nat,
                Box::new(Expr::If(
                    Box::new(Expr::BoolVal(true)),
                    Box::new(Expr::Succ(Box::new(Expr::Var(0)))),
                    Box::new(Expr::Var(0)),
                )),
            )),
        );
        let natrec = Expr::NatRec(
            Box::new(Expr::NatVal(4)),
            Box::new(Expr::NatVal(0)),
            Box::new(step),
        );
        let (ty, _) = typecheck(&env, &natrec, 200).expect("natrec typecheck");
        assert_eq!(ty, Ty::Nat);
        let (val, _) = eval_fuel(&[], &natrec, 200).expect("natrec eval");
        assert_eq!(val, Value::NatVal(4));

        // Lift U_0 -> U_1
        let lift_ok = Expr::Lift(1, Box::new(Expr::NatVal(7)));
        let (lty, _) = typecheck(&env, &lift_ok, 50).expect("lift ok");
        assert_eq!(lty, Ty::Universe(1));

        // Lift U_0 -> U_2 must fail
        let lift_bad = Expr::Lift(2, Box::new(Expr::NatVal(7)));
        assert!(matches!(
            typecheck(&env, &lift_bad, 50),
            Err(KernelError::UniverseMismatch {
                expected: 1,
                found: 2
            })
        ));
    }

    #[test]
    fn test_fuel_exhaustion_clean() {
        let env = TypeEnv::new();
        let expr = Expr::NatRec(
            Box::new(Expr::NatVal(1000)),
            Box::new(Expr::NatVal(0)),
            Box::new(Expr::Lam(
                "i".into(),
                Ty::Nat,
                Box::new(Expr::Lam(
                    "acc".into(),
                    Ty::Nat,
                    Box::new(Expr::Succ(Box::new(Expr::Var(0)))),
                )),
            )),
        );
        assert_eq!(eval_fuel(&[], &expr, 25), Err(KernelError::OutOfFuel));
        assert_eq!(typecheck(&env, &expr, 2), Err(KernelError::OutOfFuel));
    }

    #[test]
    fn test_behavioral_equiv() {
        let id1 = Expr::Lam("x".into(), Ty::Nat, Box::new(Expr::Var(0)));
        let id2 = Expr::Lam(
            "x".into(),
            Ty::Nat,
            Box::new(Expr::Let(
                "y".into(),
                Box::new(Expr::Var(0)),
                Box::new(Expr::Var(0)),
            )),
        );
        let inputs = [Value::NatVal(0), Value::NatVal(5), Value::NatVal(99)];
        assert_eq!(check_behavioral_equiv(&id1, &id2, &inputs, 200), Ok(true));
    }

    #[test]
    fn test_referee_seal_mints_and_rejects() {
        let env = TypeEnv::new();
        let valid = Expr::Succ(Box::new(Expr::NatVal(1)));
        let (tag, proof, ty) =
            referee_seal::seal_verify(&env, &valid, Some(&Ty::Nat), 50).expect("valid");
        assert_eq!(tag, referee_seal::Tag::Real);
        assert_eq!(ty, Ty::Nat);
        assert!(proof.fuel_used() > 0);
        assert_ne!(proof.expr_hash(), 0);

        let ill_typed = Expr::Succ(Box::new(Expr::BoolVal(true)));
        assert!(referee_seal::seal_verify(&env, &ill_typed, None, 50).is_err());
    }

    #[test]
    fn test_witness_bus_3_witness_unanimity() {
        let env = TypeEnv::new();
        let t0_hash = fnv1a_hash_bytes(b"T_0_ANCHOR");
        let mut bus = WitnessBus::new(vec![t0_hash], 100);

        let good = SpokenProposal {
            symbol: "succ_nat".into(),
            spoken_tokens: vec![10, 20],
            expr: Expr::Lam("x".into(), Ty::Nat, Box::new(Expr::Succ(Box::new(Expr::Var(0))))),
            expected_ty: Some(Ty::Arrow(Box::new(Ty::Nat), Box::new(Ty::Nat))),
            mdl_gain_bits: 3.5,
            lola_consistent: true,
        };
        let res = bus.propose_and_adjudicate(&env, good);
        assert_eq!(res.tag, referee_seal::Tag::Real);
        assert!(res.promoted.is_some());
        assert_eq!(
            res.verdict,
            WitnessVerdict {
                l_dreamer: Trit::Pos,
                t_keeper: Trit::Pos,
                w_referee: Trit::Pos,
            }
        );

        // L vetoes (mdl_gain_bits <= 0.0)
        let bad_l = SpokenProposal {
            symbol: "bad_l".into(),
            spoken_tokens: vec![1],
            expr: Expr::NatVal(1),
            expected_ty: Some(Ty::Nat),
            mdl_gain_bits: 0.0,
            lola_consistent: true,
        };
        let res_l = bus.propose_and_adjudicate(&env, bad_l);
        assert_eq!(res_l.tag, referee_seal::Tag::Vetoed);
        assert!(res_l.promoted.is_none());
        assert_eq!(res_l.verdict.l_dreamer, Trit::Neg);

        // T vetoes (collision with T_0_ANCHOR)
        let bad_t = SpokenProposal {
            symbol: "T_0_ANCHOR".into(),
            spoken_tokens: vec![1],
            expr: Expr::NatVal(1),
            expected_ty: Some(Ty::Nat),
            mdl_gain_bits: 2.0,
            lola_consistent: true,
        };
        let res_t = bus.propose_and_adjudicate(&env, bad_t);
        assert_eq!(res_t.tag, referee_seal::Tag::Vetoed);
        assert!(res_t.promoted.is_none());
        assert_eq!(res_t.verdict.t_keeper, Trit::Neg);

        // W vetoes (ill-typed expr)
        let bad_w = SpokenProposal {
            symbol: "bad_w".into(),
            spoken_tokens: vec![1],
            expr: Expr::Succ(Box::new(Expr::BoolVal(false))),
            expected_ty: None,
            mdl_gain_bits: 2.0,
            lola_consistent: true,
        };
        let res_w = bus.propose_and_adjudicate(&env, bad_w);
        assert_eq!(res_w.tag, referee_seal::Tag::Vetoed);
        assert!(res_w.promoted.is_none());
        assert_eq!(res_w.verdict.w_referee, Trit::Neg);
    }
}
