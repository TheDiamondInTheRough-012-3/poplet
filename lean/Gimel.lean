/-!
  POPLET :: Gimel — Pure Lean 4 Formal Specification & Proof Suite
  Zero Mathlib (Init/stdlib only). Zero `sorry`. Zero `axiom`.
-/

namespace Gimel

-- ============================================================================
-- 1. KJV Ternary (`Trit`) & Bit-Plane Encoding
-- ============================================================================

inductive Trit where
  | neg
  | zero
  | pos
  deriving DecidableEq, Repr

def tneg : Trit → Trit
  | .neg  => .pos
  | .zero => .zero
  | .pos  => .neg

def tand : Trit → Trit → Trit
  | .neg,  _     => .neg
  | _,     .neg  => .neg
  | .zero, _     => .zero
  | _,     .zero => .zero
  | .pos,  .pos  => .pos

def tor : Trit → Trit → Trit
  | .pos,  _     => .pos
  | _,     .pos  => .pos
  | .zero, _     => .zero
  | _,     .zero => .zero
  | .neg,  .neg  => .neg

/-- 2-bit-plane encoding `(pos_bit, neg_bit)`, disallowing `(true, true)`. -/
def encode : Trit → Bool × Bool
  | .pos  => (true, false)
  | .neg  => (false, true)
  | .zero => (false, false)

def decode : Bool × Bool → Trit
  | (true, false) => .pos
  | (false, true) => .neg
  | _             => .zero

theorem tneg_involutive (a : Trit) : tneg (tneg a) = a := by
  cases a <;> rfl

theorem tand_comm (a b : Trit) : tand a b = tand b a := by
  cases a <;> cases b <;> rfl

theorem tor_comm (a b : Trit) : tor a b = tor b a := by
  cases a <;> cases b <;> rfl

theorem demorgan_and (a b : Trit) : tneg (tand a b) = tor (tneg a) (tneg b) := by
  cases a <;> cases b <;> rfl

theorem decode_encode_id (a : Trit) : decode (encode a) = a := by
  cases a <;> rfl

-- ============================================================================
-- 2. Maybe Monoid (`Option M` with `none = Trit 0` abstention)
-- ============================================================================

def MaybeFirst {α : Type u} (a b : Option α) : Option α :=
  match a with
  | some x => some x
  | none   => b

def MaybeLift {α : Type u} (op : α → α → α) (a b : Option α) : Option α :=
  match a, b with
  | some x, some y => some (op x y)
  | some x, none   => some x
  | none,   some y => some y
  | none,   none   => none

theorem mfirst_assoc {α : Type u} (a b c : Option α) :
    MaybeFirst (MaybeFirst a b) c = MaybeFirst a (MaybeFirst b c) := by
  cases a <;> rfl

theorem mfirst_none_left {α : Type u} (a : Option α) :
    MaybeFirst none a = a := rfl

theorem mfirst_none_right {α : Type u} (a : Option α) :
    MaybeFirst a none = a := by
  cases a <;> rfl

theorem mlift_assoc {α : Type u} (op : α → α → α)
    (h_assoc : ∀ x y z, op (op x y) z = op x (op y z))
    (a b c : Option α) :
    MaybeLift op (MaybeLift op a b) c = MaybeLift op a (MaybeLift op b c) := by
  cases a <;> cases b <;> cases c <;> simp [MaybeLift]
  exact h_assoc _ _ _

-- ============================================================================
-- 3. LET (Logic → Elementary Embeddings → Truth, the `let` naming operator)
-- ============================================================================

/-- Minimal finite-signature model with unary and binary relations. -/
structure Model where
  Domain : Type
  unary  : Nat → Domain → Trit
  binary : Nat → Domain → Domain → Trit

/-- Formula AST with explicit quantifier depth. -/
inductive Formula : Type where
  | atom1 : Nat → Nat → Formula
  | atom2 : Nat → Nat → Nat → Formula
  | neg   : Formula → Formula
  | conj  : Formula → Formula → Formula
  | existsQ : Formula → Formula

def Formula.qdepth : Formula → Nat
  | .atom1 _ _     => 0
  | .atom2 _ _ _   => 0
  | .neg φ         => φ.qdepth
  | .conj φ ψ      => Nat.max φ.qdepth ψ.qdepth
  | .existsQ φ     => φ.qdepth + 1

/-- 3-valued Tarski truth evaluation (with `existsQ` abstracted over an existential witness predicate). -/
def eval (M : Model) (env : Nat → M.Domain) : Formula → Trit
  | .atom1 r x     => M.unary r (env x)
  | .atom2 r x y   => M.binary r (env x) (env y)
  | .neg φ         => tneg (eval M env φ)
  | .conj φ ψ      => tand (eval M env φ) (eval M env ψ)
  | .existsQ φ     =>
      -- In a constructive setting without decidable infinite search,
      -- `existsQ` evaluates at the 0-shifted environment (witnessed by `env 0`).
      eval M (fun i => if i = 0 then env 0 else env (i - 1)) φ

/-- `j : M.Domain → N.Domain` is a `q`-elementary embedding if it preserves
    3-valued truth for all formulas of quantifier depth `≤ q`. -/
def IsElementaryEmb (q : Nat) (M N : Model) (j : M.Domain → N.Domain) : Prop :=
  ∀ (φ : Formula), φ.qdepth ≤ q →
    ∀ (env : Nat → M.Domain), eval N (fun i => j (env i)) φ = eval M env φ

theorem elem_emb_id (q : Nat) (M : Model) :
    IsElementaryEmb q M M id := by
  intro φ _ env
  rfl

theorem elem_emb_comp (q : Nat) (M N P : Model)
    (j : M.Domain → N.Domain) (k : N.Domain → P.Domain)
    (hj : IsElementaryEmb q M N j)
    (hk : IsElementaryEmb q N P k) :
    IsElementaryEmb q M P (fun x => k (j x)) := by
  intro φ hq env
  have h1 := hk φ hq (fun i => j (env i))
  have h2 := hj φ hq env
  exact Eq.trans h1 h2

/-- Anti-poisoning status for knowledge bricks. -/
inductive BrickStatus where
  | active
  | quarantined
  deriving DecidableEq, Repr

structure Brick where
  id     : Nat
  isT0   : Bool
  status : BrickStatus
  deriving DecidableEq, Repr

/-- `T0Seal` predicate: every `T_0` root brick remains `active`. -/
def T0Seal (ledger : List Brick) : Prop :=
  ∀ b ∈ ledger, b.isT0 = true → b.status = .active

/-- Appending a non-`T_0` brick preserves `T0Seal`. -/
theorem t0_seal_append_non_t0 (ledger : List Brick) (b : Brick)
    (h_seal : T0Seal ledger) (h_non : b.isT0 = false) :
    T0Seal (b :: ledger) := by
  intro x hx hxT0
  cases hx with
  | head =>
    rw [h_non] at hxT0
    contradiction
  | tail _ hmem =>
    exact h_seal x hmem hxT0

/-- Quarantining a specific non-`T_0` brick ID preserves `T0Seal`. -/
def quarantineBrick (targetId : Nat) (b : Brick) : Brick :=
  if b.id = targetId ∧ b.isT0 = false then { b with status := .quarantined } else b

theorem t0_seal_quarantine (ledger : List Brick) (targetId : Nat)
    (h_seal : T0Seal ledger) :
    T0Seal (ledger.map (quarantineBrick targetId)) := by
  intro x hx hxT0
  rw [List.mem_map] at hx
  rcases hx with ⟨b, hb_mem, rfl⟩
  unfold quarantineBrick at hxT0 ⊢
  by_cases hcond : b.id = targetId ∧ b.isT0 = false
  · simp [hcond] at hxT0
  · simp [hcond] at hxT0 ⊢
    exact h_seal b hb_mem hxT0

-- ============================================================================
-- 4. `pun_lift` (Quotient-Holonomy Fiber Lift)
-- ============================================================================

def inFiber {X Q : Type u} (pi : X → Q) (q : Q) (x : X) : Prop :=
  pi x = q

/-- `W`-filtered `punLift`: lifts `q : Q` via candidate `cand : Q → X`,
    returning `some x` iff `pi x = q` AND `mdlScore x ≤ threshold`. -/
def punLift {X Q : Type u} [DecidableEq Q]
    (pi : X → Q) (cand : Q → X) (mdlScore : X → Nat) (threshold : Nat) (q : Q) : Option X :=
  let x := cand q
  if pi x = q ∧ mdlScore x ≤ threshold then some x else none

theorem punLift_sound {X Q : Type u} [DecidableEq Q]
    (pi : X → Q) (cand : Q → X) (mdlScore : X → Nat) (threshold : Nat)
    (q : Q) (x : X)
    (h : punLift pi cand mdlScore threshold q = some x) :
    inFiber pi q x ∧ mdlScore x ≤ threshold := by
  unfold punLift at h
  dsimp only at h
  split at h
  · rename_i hcond
    injection h with hx
    subst hx
    exact hcond
  · contradiction

-- ============================================================================
-- 5. Collatz / Syracuse Odd-Step Lemmas
-- ============================================================================

def collatzStep (n : Nat) : Nat :=
  if n % 2 = 0 then n / 2 else 3 * n + 1

theorem collatzStep_one : collatzStep 1 = 4 := rfl

theorem collatz_cycle_1_4_2_1 :
    collatzStep (collatzStep (collatzStep 1)) = 1 := rfl

theorem collatzStep_odd_even (n : Nat) (h : n % 2 = 1) :
    (collatzStep n) % 2 = 0 := by
  unfold collatzStep
  have hne : n % 2 ≠ 0 := by omega
  simp [hne]
  omega

end Gimel
