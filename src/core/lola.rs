//! Exact 1:1 Rust conformance to `Heaven_2/LOLA/lean/Lola.lean` (Part A finite strings
//! + Part B transfinite `ω² + 1` strings), synchronized with `StringKjv`.

use crate::core::trit_kjv::{StringKjv, Trit};

/// Propositional formula (`Fm` in `Lola.lean`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Fm {
    Top,
    Atom(u32),
    Imp(Box<Fm>, Box<Fm>),
}

impl Fm {
    pub fn imp(a: Fm, b: Fm) -> Self {
        Self::Imp(Box::new(a), Box::new(b))
    }

    /// Structural 64-bit FNV-1a hash for `StringKjv` key/value mirroring.
    pub fn structural_hash(&self) -> u64 {
        fn hash_into(fm: &Fm, h: &mut u64) {
            match fm {
                Fm::Top => {
                    *h ^= 0x01;
                    *h = h.wrapping_mul(0x100000001b3);
                }
                Fm::Atom(i) => {
                    *h ^= 0x02;
                    *h = h.wrapping_mul(0x100000001b3);
                    *h ^= *i as u64;
                    *h = h.wrapping_mul(0x100000001b3);
                }
                Fm::Imp(a, b) => {
                    *h ^= 0x03;
                    *h = h.wrapping_mul(0x100000001b3);
                    hash_into(a, h);
                    hash_into(b, h);
                }
            }
        }
        let mut h = 0xcbf29ce484222325u64;
        hash_into(self, &mut h);
        h
    }
}

/// Evaluates `fm` under `valuation` (`Fm.eval` in `Lola.lean`).
pub fn eval_fm(fm: &Fm, valuation: &dyn Fn(u32) -> bool) -> bool {
    match fm {
        Fm::Top => true,
        Fm::Atom(i) => valuation(*i),
        Fm::Imp(a, b) => !eval_fm(a, valuation) || eval_fm(b, valuation),
    }
}

/// Modus ponens: `x = a -> b`, `y = a` gives `[b]`.
pub fn mp(p: &Fm, e: &Fm) -> Vec<Fm> {
    match p {
        Fm::Imp(a, b) if a.as_ref() == e => vec![b.as_ref().clone()],
        _ => Vec::new(),
    }
}

/// Hypothetical syllogism: `a -> b`, `b -> c` gives `[a -> c]`.
pub fn hs(p: &Fm, e: &Fm) -> Vec<Fm> {
    match (p, e) {
        (Fm::Imp(a, b), Fm::Imp(b2, c)) if b == b2 => {
            vec![Fm::Imp(a.clone(), c.clone())]
        }
        _ => Vec::new(),
    }
}

/// The one rule, in exact order: `mp p e ++ mp e p ++ hs p e ++ hs e p`.
pub fn rule(p: &Fm, e: &Fm) -> Vec<Fm> {
    let mut out = mp(p, e);
    out.extend(mp(e, p));
    out.extend(hs(p, e));
    out.extend(hs(e, p));
    out
}

/// Walks `below` nearest-first to find the first fresh formula in `rule(t, e)`.
pub fn partner(t: &Fm, seen: &[Fm], below: &[Fm]) -> Option<Fm> {
    for e in below {
        for c in rule(t, e) {
            if !seen.contains(&c) {
                return Some(c);
            }
        }
    }
    None
}

/// Does `x`, paired with something on `r`, still give a fresh truth?
pub fn has_fresh(r: &[Fm], x: &Fm) -> bool {
    r.iter()
        .any(|e| rule(x, e).iter().any(|c| !r.contains(c)))
}

/// Move on the LOLA string (`Move` in `Lola.lean`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Move {
    Deduce(Fm),
    Lifted(Fm),
    Edge(Fm),
}

impl Move {
    pub fn formula(&self) -> &Fm {
        match self {
            Move::Deduce(f) | Move::Lifted(f) | Move::Edge(f) => f,
        }
    }

    pub fn junction(&self) -> Trit {
        match self {
            Move::Deduce(_) => Trit::Pos,
            Move::Lifted(_) => Trit::Zero,
            Move::Edge(_) => Trit::Neg,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpineStepKind {
    SensoryEdge,
    DeduceCombine,
    RecallLift,
    OmegaLimit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpineKjvStep {
    pub prev_idx: usize,
    pub partner_idx: usize,
    pub next_idx: usize,
    pub kind: SpineStepKind,
}

/// LOLA string starting at origin `[Fm::Top]`, storing the ordered `Fm` chain,
/// the `Vec<Move>` trace, the `Vec<SpineKjvStep>` spine, and a synchronized `StringKjv` index.
#[derive(Clone, Debug)]
pub struct LolaString {
    pub chain: Vec<Fm>,
    pub moves: Vec<Move>,
    pub steps: Vec<SpineKjvStep>,
    pub kjv: StringKjv,
    seen_hashes: std::collections::HashSet<u64>,
}

impl LolaString {
    pub fn new() -> Self {
        let mut kjv = StringKjv::new(1.0);
        let origin = Fm::Top;
        let h = origin.structural_hash();
        kjv.append(h, Trit::Neg, h, [0.0, 0.0, 0.0, 0.0]);
        let mut seen_hashes = std::collections::HashSet::new();
        seen_hashes.insert(h);
        Self {
            chain: vec![origin],
            moves: Vec::new(),
            steps: Vec::new(),
            kjv,
            seen_hashes,
        }
    }

    #[inline]
    pub fn contains_hash(&self, h: u64) -> bool {
        self.seen_hashes.contains(&h)
    }

    pub fn push_spine_step(&mut self, mv: Move, partner_idx: usize, kind: SpineStepKind) -> usize {
        let prev_idx = self.chain.len() - 1;
        let next_idx = self.chain.len();
        let partner_idx = if prev_idx == 0 { 0 } else { partner_idx.min(prev_idx - 1) };
        let prev_hash = self.chain[prev_idx].structural_hash();
        let next_fm = mv.formula().clone();
        let next_hash = next_fm.structural_hash();
        self.seen_hashes.insert(next_hash);
        let junc = match kind {
            SpineStepKind::DeduceCombine => Trit::Pos,
            SpineStepKind::RecallLift | SpineStepKind::OmegaLimit => Trit::Zero,
            SpineStepKind::SensoryEdge => Trit::Neg,
        };
        let coord = [
            next_idx as f32,
            junc as i8 as f32,
            (next_hash & 0xFFFF) as f32,
            partner_idx as f32,
        ];
        self.kjv.append(prev_hash, junc, next_hash, coord);
        self.chain.push(next_fm);
        self.moves.push(mv);
        self.steps.push(SpineKjvStep {
            prev_idx,
            partner_idx,
            next_idx,
            kind,
        });
        next_idx
    }

    pub fn causal_descendants(&self, root_idx: usize) -> Vec<usize> {
        if root_idx >= self.chain.len() {
            return Vec::new();
        }
        let mut in_cone = vec![false; self.chain.len()];
        in_cone[root_idx] = true;
        let mut cone = vec![root_idx];
        for step in &self.steps {
            if step.next_idx > root_idx && (in_cone[step.prev_idx] || in_cone[step.partner_idx]) {
                in_cone[step.next_idx] = true;
                cone.push(step.next_idx);
            }
        }
        cone
    }

    pub fn verify_universal_kjv_invariants(&self) -> bool {
        if self.kjv.len() != self.chain.len() {
            return false;
        }
        let entries = self.kjv.entries();
        for next_idx in 1..self.kjv.len() {
            let entry = &entries[next_idx];
            if entry.key != self.chain[next_idx - 1].structural_hash() {
                return false;
            }
            if entry.value != self.chain[next_idx].structural_hash() {
                return false;
            }
            let p_idx = entry.coord[3] as usize;
            if next_idx == 1 {
                if p_idx != 0 {
                    return false;
                }
            } else if p_idx >= next_idx - 1 {
                return false;
            }
        }
        true
    }

    /// Verifies `new_truth_shape`: every `Move::Deduce(c)` satisfies `c in rule(prev, earlier)`
    /// for some earlier truth on the string.
    pub fn verify_new_truth_shape(&self) -> bool {
        for (i, mv) in self.moves.iter().enumerate() {
            if let Move::Deduce(c) = mv {
                // `chain[i]` is `prev` (since `chain[0] = Top` and `moves[i]` produced `chain[i + 1]`).
                let prev = &self.chain[i];
                let earlier_slice = &self.chain[..i];
                let found = earlier_slice.iter().any(|e| rule(prev, e).contains(c));
                if !found {
                    return false;
                }
            }
        }
        true
    }
}

impl Default for LolaString {
    fn default() -> Self {
        Self::new()
    }
}

/// Runs LOLA from origin `[Fm::Top]` with `fuel` steps and `recall_on_rebound` (`rc`).
pub fn run_lola(axioms: &[Fm], fuel: usize, recall_on_rebound: bool) -> LolaString {
    let mut ls = LolaString::new();
    let mut e_rem: Vec<Fm> = axioms.to_vec();

    for _ in 0..fuel {
        let prev_idx = ls.chain.len() - 1;
        let top = ls.chain[prev_idx].clone();

        let mut deduced = None;
        for e_idx in (0..prev_idx).rev() {
            for c in rule(&top, &ls.chain[e_idx]) {
                if !ls.chain.contains(&c) && c.structural_hash() != top.structural_hash() {
                    deduced = Some((c, e_idx));
                    break;
                }
            }
            if deduced.is_some() {
                break;
            }
        }

        if let Some((c, e_idx)) = deduced {
            ls.push_spine_step(Move::Deduce(c), e_idx, SpineStepKind::DeduceCombine);
        } else if recall_on_rebound {
            if let Some(e_idx) = (0..prev_idx).find(|&i| has_fresh(&ls.chain, &ls.chain[i])) {
                let x = ls.chain[e_idx].clone();
                ls.push_spine_step(Move::Lifted(x), e_idx, SpineStepKind::RecallLift);
            } else if !e_rem.is_empty() {
                let a = e_rem.remove(0);
                ls.push_spine_step(Move::Edge(a), 0, SpineStepKind::SensoryEdge);
            } else {
                break;
            }
        } else if !e_rem.is_empty() {
            let a = e_rem.remove(0);
            ls.push_spine_step(Move::Edge(a), 0, SpineStepKind::SensoryEdge);
        } else {
            break;
        }
    }
    ls
}

fn collect_atoms(fm: &Fm, out: &mut Vec<u32>) {
    match fm {
        Fm::Top => {}
        Fm::Atom(i) => {
            if !out.contains(i) {
                out.push(*i);
            }
        }
        Fm::Imp(a, b) => {
            collect_atoms(a, out);
            collect_atoms(b, out);
        }
    }
}

fn is_propositional_tautology(fm: &Fm) -> bool {
    match fm {
        Fm::Top => true,
        Fm::Imp(_, b) if matches!(**b, Fm::Top) => true,
        Fm::Imp(a, b) if a == b => true,
        Fm::Imp(a, b) => {
            if let Fm::Imp(_, c) = &**b {
                a == c
            } else {
                false
            }
        }
        _ => false,
    }
}

/// Checks `Good` / `lola_sound` across all `2^k` truth assignments over atoms in `axioms` and `string`
/// (when `k <= 16`), or via sound syntactic derivation verification when `k > 16`.
pub fn verify_lola_sound(axioms: &[Fm], string: &LolaString) -> bool {
    let mut atoms = Vec::new();
    for a in axioms {
        collect_atoms(a, &mut atoms);
    }
    for f in &string.chain {
        collect_atoms(f, &mut atoms);
    }
    let n = atoms.len();
    if n <= 16 {
        let total = 1usize << n;
        for mask in 0..total {
            let val = |atom: u32| -> bool {
                if let Some(pos) = atoms.iter().position(|&a| a == atom) {
                    ((mask >> pos) & 1) == 1
                } else {
                    false
                }
            };
            let axioms_hold = axioms.iter().all(|a| eval_fm(a, &val));
            if axioms_hold && !string.chain.iter().all(|f| eval_fm(f, &val)) {
                return false;
            }
        }
        return true;
    }

    // For large atom counts (n > 16), verify sound derivability from axioms + Top.
    let mut proven: Vec<Fm> = Vec::with_capacity(axioms.len() + string.chain.len() + 1);
    let mut proven_hashes: std::collections::HashSet<u64> =
        std::collections::HashSet::with_capacity(axioms.len() + string.chain.len() + 1);

    let top = Fm::Top;
    proven_hashes.insert(top.structural_hash());
    proven.push(top);

    for a in axioms {
        let h = a.structural_hash();
        if proven_hashes.insert(h) {
            proven.push(a.clone());
        }
    }

    for f in &string.chain {
        let fh = f.structural_hash();
        let sound = if proven_hashes.contains(&fh) || is_propositional_tautology(f) {
            true
        } else {
            // Check Modus Ponens: Imp(lhs, f) in proven and lhs in proven
            let mp_ok = proven.iter().any(|p| {
                if let Fm::Imp(lhs, rhs) = p {
                    rhs.as_ref() == f && proven_hashes.contains(&lhs.structural_hash())
                } else {
                    false
                }
            });
            if mp_ok {
                true
            } else {
                // Check general rule(p1, p2) over proven formulas
                let mut rule_ok = false;
                'outer: for p1 in &proven {
                    for p2 in &proven {
                        if rule(p1, p2).contains(f) {
                            rule_ok = true;
                            break 'outer;
                        }
                    }
                }
                rule_ok
            }
        };

        if !sound {
            return false;
        }
        if proven_hashes.insert(fh) {
            proven.push(f.clone());
        }
    }
    true
}

// ============================================================================
// Part B: Transfinite string (ω² + 1)
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TF {
    Top,
    T,
    U,
    P(usize, usize),
    Q(usize),
    QStar,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pos {
    Fin(usize, usize),
    Omega2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Step {
    Start,
    Succ(usize, usize),
    Lift(usize),
}

impl Step {
    pub fn relation(self) -> (TF, TF, TF) {
        match self {
            Step::Start => (TF::U, TF::Top, TF::P(0, 0)),
            Step::Succ(k, n) => (TF::P(k, n), TF::T, TF::P(k, n + 1)),
            Step::Lift(k) => (TF::Q(k), TF::U, TF::P(k + 1, 0)),
        }
    }
}

/// ITTM limit rule (`headAtLimit := 0` in `Lola.lean`): returns `0` at limit ordinals
/// (`Pos::Fin(k, 0)` with `k > 0`, and `Pos::Omega2`), and `n` at successor/origin `Pos::Fin(_, n)`.
pub fn head_at_limit(pos: Pos) -> usize {
    match pos {
        Pos::Fin(k, 0) if k > 0 => 0,
        Pos::Omega2 => 0,
        Pos::Fin(_, n) => n,
    }
}

/// Canonical transfinite string `str : Pos -> TF` from `Lola.lean`.
pub fn str_at(pos: Pos) -> TF {
    match pos {
        Pos::Fin(0, 0) => TF::Top,
        Pos::Fin(0, 1) => TF::T,
        Pos::Fin(0, 2) => TF::U,
        Pos::Fin(0, n) => TF::P(0, n - 3),
        Pos::Fin(k, 0) => TF::Q(k - 1),
        Pos::Fin(k, n) => TF::P(k, n - 1),
        Pos::Omega2 => TF::QStar,
    }
}

/// Inductive `Derives` verifier for `TF`.
pub fn verify_derives(tf: &TF) -> bool {
    match tf {
        TF::Top | TF::T | TF::U => true,
        TF::P(0, 0) => {
            let (a, b, c) = Step::Start.relation();
            c == *tf && verify_derives(&a) && verify_derives(&b)
        }
        TF::P(k, 0) => {
            let (a, b, c) = Step::Lift(*k - 1).relation();
            c == *tf && verify_derives(&a) && verify_derives(&b)
        }
        TF::P(k, n) => {
            let (a, b, c) = Step::Succ(*k, *n - 1).relation();
            c == *tf && verify_derives(&a) && verify_derives(&b)
        }
        TF::Q(k) => verify_derives(&TF::P(*k, 0)),
        TF::QStar => verify_derives(&TF::Q(0)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn miss_ax() -> (Fm, Fm, Fm, Vec<Fm>) {
        let p = Fm::Atom(0);
        let q = Fm::Atom(1);
        let r = Fm::Atom(2);
        let ax = vec![Fm::imp(p.clone(), q.clone()), Fm::imp(p.clone(), r.clone()), p.clone()];
        (p, q, r, ax)
    }

    #[test]
    fn test_new_truth_shape() {
        let (_, _, _, ax) = miss_ax();
        let strict = run_lola(&ax, 64, false);
        let recall = run_lola(&ax, 64, true);
        assert!(strict.verify_new_truth_shape());
        assert!(recall.verify_new_truth_shape());
    }

    #[test]
    fn test_strict_misses_q_vs_recall_finds_q() {
        let (_, q, r, ax) = miss_ax();
        let strict = run_lola(&ax, 64, false);
        assert!(strict.chain.contains(&r));
        assert!(!strict.chain.contains(&q));

        let recall = run_lola(&ax, 64, true);
        assert!(recall.chain.contains(&q));
    }

    #[test]
    fn test_lola_sound_all_valuations() {
        let (_, _, _, ax) = miss_ax();
        let strict = run_lola(&ax, 64, false);
        let recall = run_lola(&ax, 64, true);
        assert!(verify_lola_sound(&ax, &strict));
        assert!(verify_lola_sound(&ax, &recall));
    }

    #[test]
    fn test_transfinite_head_at_limit_and_derives() {
        assert_eq!(head_at_limit(Pos::Fin(1, 0)), 0);
        assert_eq!(head_at_limit(Pos::Fin(5, 0)), 0);
        assert_eq!(head_at_limit(Pos::Omega2), 0);
        assert_eq!(head_at_limit(Pos::Fin(0, 3)), 3);

        assert_eq!(str_at(Pos::Fin(0, 0)), TF::Top);
        assert_eq!(str_at(Pos::Fin(1, 0)), TF::Q(0));
        assert_eq!(str_at(Pos::Omega2), TF::QStar);

        assert!(verify_derives(&TF::Top));
        assert!(verify_derives(&TF::P(0, 0)));
        assert!(verify_derives(&TF::P(2, 3)));
        assert!(verify_derives(&TF::Q(1)));
        assert!(verify_derives(&TF::QStar));
    }

    #[test]
    fn test_lola_string_kjv_sync() {
        let (_, _, _, ax) = miss_ax();
        let recall = run_lola(&ax, 64, true);
        assert_eq!(recall.kjv.len(), recall.chain.len());
        assert_eq!(recall.kjv.entries()[0].junction, Trit::Neg);
        assert!(recall.moves.iter().zip(recall.kjv.entries()[1..].iter()).all(|(m, e)| {
            m.junction() == e.junction && m.formula().structural_hash() == e.value
        }));
        assert!(recall.verify_universal_kjv_invariants());
        let cone = recall.causal_descendants(1);
        assert!(!cone.is_empty());
    }
}
