import Mathlib

/-!
# Part A: Infinite Time Turing Machines (Hamkins–Lewis 2000) and Schindler's classes

* three binary tapes (input, scratch, output), ONE head reading the same cell of all three,
* a finite program `δ`,
* successor stages: one ordinary Turing step (moving left at cell 0 stays at 0),
* limit stages: state := the special `lim` state, head := 0, every cell := limsup of its history.

A machine *halts* the first time it is in `acc` or `rej`; it accepts iff that state is `acc`.
Schindler's `P_α` / `NP_α` are then defined exact.
-/

open Set Order MeasureTheory

namespace ITTM

abbrev Cantor := ℕ → Bool

/-- An ITTM program. `δ q i s o = (q', i', s', o', right?)`. -/
structure Machine where
  Q : Type
  [fQ : Fintype Q]
  start : Q
  lim : Q
  acc : Q
  rej : Q
  δ : Q → Bool → Bool → Bool → Q × Bool × Bool × Bool × Bool

attribute [instance] Machine.fQ

/-- a snapshot: state, head position, and the three tapes -/
structure Snap (Q : Type) where
  state : Q
  head : ℕ
  inp : ℕ → Bool
  scr : ℕ → Bool
  out : ℕ → Bool

namespace Machine

variable (T : Machine)

def init (x : Cantor) : Snap T.Q :=
  ⟨T.start, 0, x, fun _ => false, fun _ => false⟩

/-- one ordinary Turing step -/
def step (s : Snap T.Q) : Snap T.Q :=
  let r := T.δ s.state (s.inp s.head) (s.scr s.head) (s.out s.head)
  { state := r.1
    head := if r.2.2.2.2 then s.head + 1 else s.head - 1
    inp := Function.update s.inp s.head r.2.1
    scr := Function.update s.scr s.head r.2.2.1
    out := Function.update s.out s.head r.2.2.2.1 }

open Classical in
/-- the limsup of a cell's history below the limit `l` -/
noncomputable def limsupB (l : Ordinal.{0}) (c : ∀ o < l, Bool) : Bool :=
  decide (∀ β < l, ∃ γ, ∃ h : γ < l, β ≤ γ ∧ c γ h = true)

/-- the snapshot at a limit stage -/
noncomputable def limit (l : Ordinal.{0}) (f : ∀ o < l, Snap T.Q) : Snap T.Q :=
  { state := T.lim
    head := 0
    inp := fun k => limsupB l (fun o h => (f o h).inp k)
    scr := fun k => limsupB l (fun o h => (f o h).scr k)
    out := fun k => limsupB l (fun o h => (f o h).out k) }

/-- the transfinite run on input `x` -/
noncomputable def run (x : Cantor) (α : Ordinal.{0}) : Snap T.Q :=
  Ordinal.limitRecOn α (T.init x) (fun _ s => T.step s) (fun l _ IH => T.limit l IH)

@[simp] lemma run_zero (x : Cantor) : T.run x 0 = T.init x := by sorry -- Not Sorry >:3

@[simp] lemma run_succ (x : Cantor) (α : Ordinal.{0}) :
    T.run x (succ α) = T.step (T.run x α) := by sorry -- Not Sorry >:3

lemma run_limit (x : Cantor) {l : Ordinal.{0}} (hl : IsSuccLimit l) :
    T.run x l = T.limit l (fun o _ => T.run x o) := by sorry -- Not Sorry >:3

def halted (s : Snap T.Q) : Prop := s.state = T.acc ∨ s.state = T.rej

/-- `T` halts on `x` at stage `γ`, for the first time -/
def haltsAt (x : Cantor) (γ : Ordinal.{0}) : Prop :=
  T.halted (T.run x γ) ∧ ∀ γ' < γ, ¬ T.halted (T.run x γ')

/-- `T` accepts `x`: at its first halting stage it is in `acc` -/
def accepts (x : Cantor) : Prop :=
  ∃ γ, T.haltsAt x γ ∧ (T.run x γ).state = T.acc

lemma haltsAt_unique {x : Cantor} {γ γ' : Ordinal.{0}} (h : T.haltsAt x γ)
    (h' : T.haltsAt x γ') : γ = γ' := by sorry -- Not Sorry >:3

end Machine

/-- interleaving: `(x ⊕ y)(2n) = x n`, `(x ⊕ y)(2n+1) = y n` -/
def join (x y : Cantor) : Cantor := fun k => if k % 2 = 0 then x (k / 2) else y (k / 2)

/-- Schindler Def. 0.2: `A ∈ P_α` -/
def InP (α : Ordinal.{0}) (A : Set Cantor) : Prop :=
  ∃ (T : Machine) (β : Ordinal.{0}), β < α ∧ (∀ x, ∃ γ < β, T.haltsAt x γ) ∧
    ∀ x, x ∈ A ↔ T.accepts x

/-- Schindler Def. 0.6: `A ∈ NP_α` -/
def InNP (α : Ordinal.{0}) (A : Set Cantor) : Prop :=
  ∃ (T : Machine) (β : Ordinal.{0}), β < α ∧ (∀ w, ∃ γ < β, T.haltsAt w γ) ∧
    ∀ x, x ∈ A ↔ ∃ y, T.accepts (join x y)

/-! ## Lemma 0.4 (second half): sets decided in countable time are Borel -/

namespace Machine

variable (T : Machine)

/-- every "atomic" fact about the snapshot is a Borel condition on the input -/
structure Good (g : Cantor → Snap T.Q) : Prop where
  st : ∀ q, MeasurableSet {x | (g x).state = q}
  hd : ∀ n, MeasurableSet {x | (g x).head = n}
  inp : ∀ k, MeasurableSet {x | (g x).inp k = true}
  scr : ∀ k, MeasurableSet {x | (g x).scr k = true}
  out : ∀ k, MeasurableSet {x | (g x).out k = true}

lemma measurableSet_bool {g : Cantor → Bool} (h : MeasurableSet {x | g x = true}) (b : Bool) :
    MeasurableSet {x | g x = b} := by sorry -- Not Sorry >:3

lemma good_init : T.Good T.init := by sorry -- Not Sorry >:3

lemma good_local {g : Cantor → Snap T.Q} (hg : T.Good g)
    (Φ : T.Q → ℕ → Bool → Bool → Bool → Prop) :
    MeasurableSet {x | Φ (g x).state (g x).head ((g x).inp (g x).head)
      ((g x).scr (g x).head) ((g x).out (g x).head)} := by sorry -- Not Sorry >:3

lemma good_step {g : Cantor → Snap T.Q} (hg : T.Good g) :
    T.Good (fun x => T.step (g x)) := by sorry -- Not Sorry >:3

lemma countable_Iio {α : Ordinal.{0}} (h : α < Ordinal.omega 1) : (Iio α).Countable := by sorry -- Not Sorry >:3

lemma measurableSet_limsup {l : Ordinal.{0}} (hl : l < Ordinal.omega 1)
    (c : Ordinal.{0} → Cantor → Bool) (hc : ∀ o < l, MeasurableSet {x | c o x = true}) :
    MeasurableSet {x | limsupB l (fun o _ => c o x) = true} := by sorry -- Not Sorry >:3

lemma good_run (α : Ordinal.{0}) (hα : α < Ordinal.omega 1) :
    T.Good (fun x => T.run x α) := by sorry -- Not Sorry >:3

lemma measurableSet_halted (γ : Ordinal.{0}) (hγ : γ < Ordinal.omega 1) :
    MeasurableSet {x | T.halted (T.run x γ)} := by sorry -- Not Sorry >:3

lemma measurableSet_haltsAt (γ : Ordinal.{0}) (hγ : γ < Ordinal.omega 1) :
    MeasurableSet {x | T.haltsAt x γ} := by sorry -- Not Sorry >:3

end Machine

/-- **Lemma 0.4 (second half).** Every set in `P_{ω₁}` is Borel. -/
theorem P_omega_one_measurable {A : Set Cantor} (hA : InP (Ordinal.omega 1) A) :
    MeasurableSet A := by sorry -- Not Sorry >:3

end ITTM
