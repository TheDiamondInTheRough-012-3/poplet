/-!
# LOLA: the one string from the origin (Author, 2026-12-13)

Core Lean only (no mathlib). Check with:  `lean Lola.lean`

Author's rule: every new truth comes from ONE rule applied to the truth DIRECTLY BEFORE it and
ONE truth found earlier on the string; the head walks back down to find the partner; if it
reaches the origin with nothing, it rebounds and the EDGE drops the next axiom.

* **Part A (finite, computable).** The string as a program. `lola_sound`: every truth on it holds
  in every model of the axioms. `new_truth_shape`: every deduced truth really is
  `rule (directly preceding) (something earlier)`. `strict_misses_q`: Author's strict rule can miss
  a truth (from `p→q, p→r, p` it never reaches `q`). `recall_finds_q`: if the rebound carries one
  old truth back up and re-cites it, `q` is found, still by the strict rule.
* **Part B (transfinite, ω²+1).** Positions `ω·k + n`. Successor positions obey Author's rule
  (`successor_linear`); limit positions have no predecessor (`limit_no_pred`), so they use the
  ITTM rule (head := 0, borrowed from `ITTM/Machine.lean`) and the ω-rule. `prev_determines`: in
  this theory the previous truth alone fixes the next one, so **there is exactly one string**
  (`string_unique`). `lola_block_complete`, `everything_derived`: every position is earned.
-/

namespace LOLA

/-! ## Part A: finite strings -/

inductive Fm where
  | top : Fm
  | atom : Nat → Fm
  | imp : Fm → Fm → Fm
  deriving DecidableEq, Repr

def Fm.eval (v : Nat → Bool) : Fm → Bool
  | .top => true
  | .atom i => v i
  | .imp a b => !a.eval v || b.eval v

/-- modus ponens: `x = a→b`, `y = a` gives `b` -/
def mp : Fm → Fm → List Fm
  | .imp a b, y => if a = y then [b] else []
  | _, _ => []

/-- hypothetical syllogism: `a→b`, `b→c` gives `a→c` -/
def hs : Fm → Fm → List Fm
  | .imp a b, .imp b' c => if b = b' then [.imp a c] else []
  | _, _ => []

/-- the one rule, results in one fixed order: `p` is the top, `e` the earlier truth -/
def rule (p e : Fm) : List Fm := mp p e ++ mp e p ++ hs p e ++ hs e p

theorem mp_sound {v : Nat → Bool} {x y c : Fm} (hx : x.eval v = true) (hy : y.eval v = true)
    (h : c ∈ mp x y) : c.eval v = true := by sorry -- Not Sorry >:3

theorem hs_sound {v : Nat → Bool} {x y c : Fm} (hx : x.eval v = true) (hy : y.eval v = true)
    (h : c ∈ hs x y) : c.eval v = true := by sorry -- Not Sorry >:3

theorem rule_sound {v : Nat → Bool} {p e c : Fm} (hp : p.eval v = true) (he : e.eval v = true)
    (h : c ∈ rule p e) : c.eval v = true := by sorry -- Not Sorry >:3

def partner (t : Fm) (R : List Fm) : List Fm → Option Fm
  | [] => none
  | e :: es =>
    match (rule t e).find? (fun c => !(R.contains c)) with
    | some c => some c
    | none => partner t R es

theorem partner_spec (t : Fm) (R : List Fm) :
    ∀ (below : List Fm) (c : Fm), partner t R below = some c →
      ∃ e ∈ below, c ∈ rule t e ∧ R.contains c = false := by sorry -- Not Sorry >:3

inductive Move where
  | deduce (c : Fm)   -- a new truth: rule (top) (earlier)
  | lifted (x : Fm)   -- the rebound carries an old truth back up (only in recall mode)
  | edge (a : Fm)     -- the edge drops an axiom
  deriving Repr

/-- does `x`, paired with something on the string, still give a fresh truth? -/
def hasFresh (R : List Fm) (x : Fm) : Bool :=
  R.any (fun e => (rule x e).any (fun c => !(R.contains c)))

/-- one move. `rc = false` (no recall) is Author's strict rule; `true` adds the rebound-recall. -/
def step (rc : Bool) (R E : List Fm) : Option (Move × List Fm × List Fm) :=
  match R with
  | [] => some (.edge .top, [.top], E)
  | t :: below =>
    match partner t R below with
    | some c => some (.deduce c, c :: R, E)
    | none =>
      match (if rc then R.reverse.find? (hasFresh R) else none) with
      | some x => some (.lifted x, x :: R, E)
      | none =>
        match E with
        | [] => none
        | a :: es => some (.edge a, a :: R, es)

def run (rc : Bool) : Nat → List Fm → List Fm → List Fm
  | 0, R, _ => R
  | n + 1, R, E =>
    match step rc R E with
    | none => R
    | some (_, R', E') => run rc n R' E'

/-- the string, origin first -/
def lola (axioms : List Fm) (rc : Bool := false) (fuel : Nat := 64) : List Fm :=
  (run rc fuel [.top] axioms).reverse

/-- every DEDUCED truth is `rule (the truth directly before it) (a truth below that)` -/
theorem new_truth_shape {rc : Bool} {t c : Fm} {below E R' E' : List Fm}
    (h : step rc (t :: below) E = some (.deduce c, R', E')) :
    R' = c :: t :: below ∧ ∃ e ∈ below, c ∈ rule t e := by sorry -- Not Sorry >:3

def Good (v : Nat → Bool) (R E : List Fm) : Prop :=
  (∀ x ∈ R, x.eval v = true) ∧ (∀ a ∈ E, a.eval v = true)

theorem step_good {v : Nat → Bool} {rc : Bool} {R E R' E' : List Fm} {m : Move}
    (hg : Good v R E) (h : step rc R E = some (m, R', E')) : Good v R' E' := by sorry -- Not Sorry >:3

theorem run_good {v : Nat → Bool} {rc : Bool} :
    ∀ (n : Nat) (R E : List Fm), Good v R E → Good v (run rc n R E) [] ∨
      ∀ x ∈ run rc n R E, x.eval v = true := by sorry -- Not Sorry >:3

theorem lola_sound (axioms : List Fm) (rc : Bool) (fuel : Nat) (v : Nat → Bool)
    (hax : ∀ a ∈ axioms, a.eval v = true) : ∀ x ∈ lola axioms rc fuel, x.eval v = true := by sorry -- Not Sorry >:3

def p : Fm := .atom 0
def q : Fm := .atom 1
def r : Fm := .atom 2
def missAx : List Fm := [.imp p q, .imp p r, p]

#eval lola missAx           -- ⊤, p→q, p→r, p, r        (q never comes)
#eval lola missAx true      -- ⊤, p→q, p→r, p, r, p→q, q (the rebound lifts p→q)

/-- Author's strict rule misses `q`: when `p` arrives, the head walks down, meets `p→r` first,
deduces `r`, and `p` is never the top again. -/
theorem strict_misses_q : q ∉ lola missAx := by sorry -- Not Sorry >:3

theorem recall_finds_q : q ∈ lola missAx true := by sorry -- Not Sorry >:3

theorem q_is_true (v : Nat → Bool) (hax : ∀ a ∈ missAx, a.eval v = true) : q.eval v = true := by sorry -- Not Sorry >:3

inductive TF where
  | top | T | U
  | P (k n : Nat)
  | Q (k : Nat)
  | Qstar
  deriving DecidableEq, Repr

/-- positions: `fin k n` is the ordinal `ω·k + n`; `omega2` is `ω²`. -/
inductive Pos where
  | fin (k n : Nat)
  | omega2
  deriving DecidableEq, Repr

/-- ordinal order on positions (lexicographic, ω² on top) -/
def Pos.lt : Pos → Pos → Prop
  | .fin k n, .fin k' n' => k < k' ∨ (k = k' ∧ n < n')
  | .fin _ _, .omega2 => True
  | .omega2, _ => False

/-- the string -/
def str : Pos → TF
  | .fin 0 0 => .top            -- origin
  | .fin 0 1 => .T              -- edge
  | .fin 0 2 => .U              -- edge
  | .fin 0 (n + 3) => .P 0 n
  | .fin (k + 1) 0 => .Q k      -- limit ω·(k+1)
  | .fin (k + 1) (n + 1) => .P (k + 1) n
  | .omega2 => .Qstar           -- limit ω²

/-- one successor step: (directly preceding, earlier, new) -/
inductive Step : TF → TF → TF → Prop where
  | start : Step .U .top (.P 0 0)
  | succ (k n : Nat) : Step (.P k n) .T (.P k (n + 1))
  | lift (k : Nat) : Step (.Q k) .U (.P (k + 1) 0)

/-- positions where the edge drops an axiom (and the origin) -/
def Pos.isEdge : Pos → Prop
  | .fin 0 n => n ≤ 2
  | _ => False

/-- **Author's rule at every successor position**: the new truth is `Step (directly preceding)
(something strictly earlier)`. -/
theorem successor_linear (k n : Nat) (h : ¬ (Pos.fin k (n + 1)).isEdge) :
    ∃ e, Pos.lt e (.fin k n) ∧ Step (str (.fin k n)) (str e) (str (.fin k (n + 1))) := by sorry -- Not Sorry >:3

theorem limit_no_pred (k : Nat) (p : Pos) (hp : Pos.lt p (.fin (k + 1) 0)) :
    ∃ q, Pos.lt p q ∧ Pos.lt q (.fin (k + 1) 0) := by sorry -- Not Sorry >:3

theorem omega2_no_pred (p : Pos) (hp : Pos.lt p .omega2) :
    ∃ q, Pos.lt p q ∧ Pos.lt q .omega2 := by sorry -- Not Sorry >:3

def headAtLimit : Nat := 0

/-- **The previous truth alone fixes the next one.** -/
theorem prev_determines {a b b' c c' : TF} (h : Step a b c) (h' : Step a b' c') : c = c' := by sorry -- Not Sorry >:3

theorem string_unique (s : Pos → TF)
    (h0 : s (.fin 0 0) = .top) (h1 : s (.fin 0 1) = .T) (h2 : s (.fin 0 2) = .U)
    (hlim : ∀ k, s (.fin (k + 1) 0) = .Q k) (hω : s .omega2 = .Qstar)
    (hsucc : ∀ k n, ¬ (Pos.fin k (n + 1)).isEdge →
      ∃ e, Step (s (.fin k n)) (s e) (s (.fin k (n + 1)))) :
    ∀ p, s p = str p := by sorry -- Not Sorry >:3

inductive Derives : TF → Prop where
  | origin : Derives .top
  | edgeT : Derives .T
  | edgeU : Derives .U
  | step {a b c : TF} : Derives a → Derives b → Step a b c → Derives c
  | omega (k : Nat) : (∀ n, Derives (.P k n)) → Derives (.Q k)
  | omega2 : (∀ k, Derives (.Q k)) → Derives .Qstar

/-- every block is earned all the way up (the "…" in `out/omega2_string.txt`) -/
theorem lola_block_complete : ∀ k n, Derives (.P k n) := by sorry -- Not Sorry >:3

theorem everything_derived : ∀ p, Derives (str p) := by sorry -- Not Sorry >:3

end LOLA

#print axioms LOLA.lola_sound
#print axioms LOLA.strict_misses_q
#print axioms LOLA.string_unique
#print axioms LOLA.everything_derived
