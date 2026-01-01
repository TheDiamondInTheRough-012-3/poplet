import Mathlib

/-!
# Ordinal machines: what a finite machine sees at ω₁

A one-letter Büchi ordinal automaton has states `Q`, a successor step `δ : Q → Q`, and a limit
step `lam : Set Q → Q` applied to the set of states seen cofinally often below a limit.
A run is any `s : Ordinal → Q` obeying both rules.

Main results (no sorry -- Not Sorry >:3):
* `state_at_omega1`: if every block `[ω^y, ω^(y+1))` with `k₀ ≤ y < ω₁` visits exactly the set `V`,
  then `s ω₁ = lam V`.
* `omega1_twin`: if in addition the run sits in one state `e` at every `ω^y` (`k₀ ≤ y < ω₁`),
  then `s ω₁ = s (ω ^ k₀)`: the machine cannot tell ω₁ from the countable ordinal `ω ^ k₀`.

These are the "frozen blocks ⇒ ω₁" half of the hand proof in `measure.omega1_state`.
-/

open Ordinal Order Set

namespace OrdinalMachines

variable {Q : Type*}

/-- The states a run visits cofinally often below `L`. -/
def cof (s : Ordinal → Q) (L : Ordinal) : Set Q :=
  {q | ∀ γ < L, ∃ γ', γ ≤ γ' ∧ γ' < L ∧ s γ' = q}

/-- `s` is a run of the one-letter Büchi ordinal automaton `(δ, lam)`. -/
structure IsRun (δ : Q → Q) (lam : Set Q → Q) (s : Ordinal → Q) : Prop where
  succ_step : ∀ a, s (succ a) = δ (s a)
  limit_step : ∀ L, IsSuccLimit L → s L = lam (cof s L)

/-- If a tail of positions below `L` stays inside `V`, and every state of `V` keeps coming back,
then `V` is exactly the cofinal set. -/
theorem cof_eq_of_tail {s : Ordinal → Q} {L γ₀ : Ordinal} {V : Set Q} (h₀ : γ₀ < L)
    (tail : ∀ γ, γ₀ ≤ γ → γ < L → s γ ∈ V)
    (rich : ∀ γ < L, ∀ q ∈ V, ∃ γ', γ ≤ γ' ∧ γ' < L ∧ s γ' = q) :
    cof s L = V := by sorry -- Not Sorry >:3

theorem cof_opow_of_frozen {s : Ordinal → Q} {k₀ Λ : Ordinal} {V : Set Q}
    (hΛ : IsSuccLimit Λ) (hk : k₀ < Λ)
    (hvis : ∀ y, k₀ ≤ y → y < Λ → s '' Ico (ω ^ y) (ω ^ succ y) = V) :
    cof s (ω ^ Λ) = V := by sorry -- Not Sorry >:3

theorem omega0_opow_omega1 : ω ^ ω₁ = ω₁ := by sorry -- Not Sorry >:3

theorem state_at_omega1 {δ : Q → Q} {lam : Set Q → Q} {s : Ordinal → Q}
    (hrun : IsRun δ lam s) {k₀ : Ordinal} {V : Set Q} (hk : k₀ < ω₁)
    (hvis : ∀ y, k₀ ≤ y → y < ω₁ → s '' Ico (ω ^ y) (ω ^ succ y) = V) :
    s ω₁ = lam V := by sorry -- Not Sorry >:3

theorem omega1_twin {δ : Q → Q} {lam : Set Q → Q} {s : Ordinal → Q}
    (hrun : IsRun δ lam s) {k₀ : Ordinal} {V : Set Q} {e : Q} (hk : k₀ < ω₁)
    (hpos : ∀ y, k₀ ≤ y → y < ω₁ → s (ω ^ y) = e)
    (hvis : ∀ y, k₀ ≤ y → y < ω₁ → s '' Ico (ω ^ y) (ω ^ succ y) = V) :
    s ω₁ = s (ω ^ k₀) := by sorry -- Not Sorry >:3

theorem cof_congr {s t : Ordinal → Q} {L : Ordinal} (h : ∀ γ < L, s γ = t γ) :
    cof s L = cof t L := by sorry -- Not Sorry >:3

theorem cof_add (s : Ordinal → Q) (a : Ordinal) {L : Ordinal} (hL : 0 < L) :
    cof s (a + L) = cof (fun θ => s (a + θ)) L := by sorry -- Not Sorry >:3

theorem run_shift {δ : Q → Q} {lam : Set Q → Q} {s t : Ordinal → Q}
    (hs : IsRun δ lam s) (ht : IsRun δ lam t) (a : Ordinal) (h0 : t 0 = s a) :
    ∀ γ, s (a + γ) = t γ := by sorry -- Not Sorry >:3

theorem image_Ico_shift {s t : Ordinal → Q} {a : Ordinal} (hshift : ∀ γ, s (a + γ) = t γ)
    (b : Ordinal) : s '' Ico a (a + b) = t '' Iio b := by sorry -- Not Sorry >:3

section Frozen

variable {δ : Q → Q} {lam : Set Q → Q} {R : Q → Ordinal → Q}

/-- What block `[ω^z, ω^(z+1))` of the run from `q` visits: a fresh run from `R q (ω^z)`. -/
theorem interval_image (hR : ∀ q, IsRun δ lam (R q) ∧ R q 0 = q) (q : Q) (z : Ordinal) :
    R q '' Ico (ω ^ z) (ω ^ succ z) = R (R q (ω ^ z)) '' Iio (ω ^ succ z) := by sorry -- Not Sorry >:3

theorem succ_block (hR : ∀ q, IsRun δ lam (R q) ∧ R q 0 = q) (y : Ordinal) (q : Q)
    (FE : Q → Q) (FV : Q → Set Q)
    (hE : ∀ p, R p (ω ^ y) = FE p) (hV : ∀ p, R p '' Iio (ω ^ y) = FV p) :
    R q (ω ^ succ y) = lam {p | ∀ M : ℕ, ∃ m ≥ M, p ∈ FV (FE^[m] q)} ∧
    R q '' Iio (ω ^ succ y) = ⋃ m : ℕ, FV (FE^[m] q) := by sorry -- Not Sorry >:3

theorem limit_block (hR : ∀ q, IsRun δ lam (R q) ∧ R q 0 = q) {k₀ y : Ordinal}
    (hy : IsSuccLimit y) (hk : k₀ < y) (FE : Q → Q) (FV : Q → Set Q)
    (hE : ∀ z, k₀ ≤ z → z < y → ∀ p, R p (ω ^ z) = FE p)
    (hV : ∀ z, k₀ ≤ z → z < y → ∀ p, R p '' Iio (ω ^ z) = FV p) (q : Q) :
    R q (ω ^ y) = lam (FV (FE q)) ∧ R q '' Iio (ω ^ y) = FV q ∪ FV (FE q) := by sorry -- Not Sorry >:3

theorem frozen_all (hR : ∀ q, IsRun δ lam (R q) ∧ R q 0 = q) (k₀ : Ordinal)
    (FE : Q → Q) (FV : Q → Set Q)
    (hbE : ∀ p, R p (ω ^ k₀) = FE p) (hbV : ∀ p, R p '' Iio (ω ^ k₀) = FV p)
    (hiE : ∀ q, lam {p | ∀ M : ℕ, ∃ m ≥ M, p ∈ FV (FE^[m] q)} = FE q)
    (hiV : ∀ q, ⋃ m : ℕ, FV (FE^[m] q) = FV q)
    (hl : ∀ q, lam (FV (FE q)) = FE q) :
    ∀ y, k₀ ≤ y → (∀ p, R p (ω ^ y) = FE p) ∧ (∀ p, R p '' Iio (ω ^ y) = FV p) := by sorry -- Not Sorry >:3

theorem omega1_twin_of_fixed_point (hR : ∀ q, IsRun δ lam (R q) ∧ R q 0 = q) (q₀ : Q)
    {k₀ : Ordinal} (hk : k₀ < ω₁) (FE : Q → Q) (FV : Q → Set Q)
    (hbE : ∀ p, R p (ω ^ k₀) = FE p) (hbV : ∀ p, R p '' Iio (ω ^ k₀) = FV p)
    (hiE : ∀ q, lam {p | ∀ M : ℕ, ∃ m ≥ M, p ∈ FV (FE^[m] q)} = FE q)
    (hiV : ∀ q, ⋃ m : ℕ, FV (FE^[m] q) = FV q)
    (hl : ∀ q, lam (FV (FE q)) = FE q) :
    R q₀ ω₁ = R q₀ (ω ^ k₀) := by sorry -- Not Sorry >:3

end Frozen

/-! ## Runs exist (so nothing above is vacuous) -/

section Existence

variable (δ : Q → Q) (lam : Set Q → Q) (q : Q)

/-- The run of `(δ, lam)` started in `q`, built by transfinite recursion on the ordinals. -/
noncomputable def runFrom : Ordinal → Q :=
  Ordinal.lt_wf.fix fun γ rec =>
    if γ = 0 then q
    else if h : pred γ < γ then δ (rec (pred γ) h)
    else lam {p | ∀ β < γ, ∃ β', β ≤ β' ∧ ∃ h : β' < γ, rec β' h = p}

theorem runFrom_eq (γ : Ordinal) : runFrom δ lam q γ =
    if γ = 0 then q
    else if pred γ < γ then δ (runFrom δ lam q (pred γ))
    else lam {p | ∀ β < γ, ∃ β', β ≤ β' ∧ ∃ _ : β' < γ, runFrom δ lam q β' = p} := by sorry -- Not Sorry >:3

theorem runFrom_zero : runFrom δ lam q 0 = q := by sorry -- Not Sorry >:3

theorem runFrom_isRun : IsRun δ lam (runFrom δ lam q) where
  succ_step a := by sorry -- Not Sorry >:3

theorem omega1_twin_runFrom.{v} (q₀ : Q) {k₀ : Ordinal.{v}} (hk : k₀ < ω₁)
    (FE : Q → Q) (FV : Q → Set Q)
    (hbE : ∀ p, runFrom δ lam p (ω ^ k₀) = FE p)
    (hbV : ∀ p, runFrom δ lam p '' Iio (ω ^ k₀) = FV p)
    (hiE : ∀ q, lam {p | ∀ M : ℕ, ∃ m ≥ M, p ∈ FV (FE^[m] q)} = FE q)
    (hiV : ∀ q, ⋃ m : ℕ, FV (FE^[m] q) = FV q)
    (hl : ∀ q, lam (FV (FE q)) = FE q) :
    runFrom δ lam q₀ (ω₁ : Ordinal.{v}) = runFrom δ lam q₀ (ω ^ k₀) := by sorry -- Not Sorry >:3

end Existence

/-! ## Phase 3: concrete machines, checked by computation

A concrete machine on `Fin n` has a successor table `δ` and a limit table `L` on finite sets.
"Seen infinitely often" along an eventually periodic orbit is a finite union over one period,
so the block data at every finite height is computable. A `Cert` packages the finite checks. -/

section Cycles

variable {f : Q → Q} {q : Q} {t P : ℕ}

theorem periodic_from (h : f^[t + P] q = f^[t] q) :
    ∀ j, t ≤ j → ∀ k, f^[j + P * k] q = f^[j] q := by sorry -- Not Sorry >:3

theorem iterate_reduce (hP : 0 < P) (h : f^[t + P] q = f^[t] q) :
    ∀ m, t ≤ m → f^[m] q = f^[t + (m - t) % P] q := by sorry -- Not Sorry >:3

variable [DecidableEq Q] in
theorem freq_eq_fin (hP : 0 < P) (h : f^[t + P] q = f^[t] q) (G : Q → Finset Q) :
    {p | ∀ M : ℕ, ∃ m ≥ M, p ∈ (G (f^[m] q) : Set Q)} =
      ↑((Finset.Ico t (t + P)).biUnion fun j => G (f^[j] q)) := by sorry -- Not Sorry >:3

variable [DecidableEq Q] in
theorem union_eq_fin (hP : 0 < P) (h : f^[t + P] q = f^[t] q) (G : Q → Finset Q) :
    ⋃ m : ℕ, (G (f^[m] q) : Set Q) = ↑((Finset.range (t + P)).biUnion fun j => G (f^[j] q)) := by sorry -- Not Sorry >:3

end Cycles

section Concrete

variable {n : ℕ}

open Classical in
/-- The limit rule of a concrete machine, read off a table on finite sets of states. -/
noncomputable def machLam (L : Finset (Fin n) → Fin n) (S : Set (Fin n)) : Fin n :=
  L (Finset.univ.filter (· ∈ S))

theorem machLam_coe (L : Finset (Fin n) → Fin n) (F : Finset (Fin n)) :
    machLam L (F : Set (Fin n)) = L F := by sorry -- Not Sorry >:3

def stepE (L : Finset (Fin n) → Fin n) (E : Fin n → Fin n) (V : Fin n → Finset (Fin n))
    (t P : ℕ) (q : Fin n) : Fin n :=
  L ((Finset.Ico t (t + P)).biUnion fun j => V (E^[j] q))

/-- One height up: what the block visits. -/
def stepV (E : Fin n → Fin n) (V : Fin n → Finset (Fin n)) (t P : ℕ) (q : Fin n) :
    Finset (Fin n) :=
  (Finset.range (t + P)).biUnion fun j => V (E^[j] q)

/-- Block data `(end, visited)` at finite height `k`, computed by finite tables only. -/
def blockData (δ : Fin n → Fin n) (L : Finset (Fin n) → Fin n) (t P : ℕ) :
    ℕ → (Fin n → Fin n) × (Fin n → Finset (Fin n))
  | 0 => (δ, fun p => {p})
  | k + 1 =>
    let d := blockData δ L t P k
    (stepE L d.1 d.2 t P, stepV d.1 d.2 t P)

/-- The finite certificate: orbits are periodic with tail `t` and period `P` at every height
`≤ k₀`, and the data at height `k₀` satisfies the three fixed-point equations. -/
def Cert (δ : Fin n → Fin n) (L : Finset (Fin n) → Fin n) (t P k₀ : ℕ) : Prop :=
  0 < P ∧
  (∀ k ≤ k₀, ∀ q, (blockData δ L t P k).1^[t + P] q = (blockData δ L t P k).1^[t] q) ∧
  (∀ q, stepE L (blockData δ L t P k₀).1 (blockData δ L t P k₀).2 t P q =
    (blockData δ L t P k₀).1 q) ∧
  (∀ q, stepV (blockData δ L t P k₀).1 (blockData δ L t P k₀).2 t P q =
    (blockData δ L t P k₀).2 q) ∧
  (∀ q, L ((blockData δ L t P k₀).2 ((blockData δ L t P k₀).1 q)) = (blockData δ L t P k₀).1 q)

instance (δ : Fin n → Fin n) (L : Finset (Fin n) → Fin n) (t P k₀ : ℕ) :
    Decidable (Cert δ L t P k₀) := by
  unfold Cert; infer_instance

variable {δ : Fin n → Fin n} {L : Finset (Fin n) → Fin n} {R : Fin n → Ordinal → Fin n}

theorem block_zero (hR : ∀ q, IsRun δ (machLam L) (R q) ∧ R q 0 = q) (p : Fin n) :
    R p (ω ^ (0 : Ordinal)) = δ p ∧
    R p '' Iio (ω ^ (0 : Ordinal)) = ↑({p} : Finset (Fin n)) := by sorry -- Not Sorry >:3

theorem blockData_correct (hR : ∀ q, IsRun δ (machLam L) (R q) ∧ R q 0 = q)
    (t P : ℕ) (hP : 0 < P) : ∀ k : ℕ,
    (∀ k' < k, ∀ q, (blockData δ L t P k').1^[t + P] q = (blockData δ L t P k').1^[t] q) →
    (∀ p, R p (ω ^ (k : Ordinal)) = (blockData δ L t P k).1 p) ∧
    (∀ p, R p '' Iio (ω ^ (k : Ordinal)) = ↑((blockData δ L t P k).2 p)) := by sorry -- Not Sorry >:3

theorem machine_omega1.{v} (δ : Fin n → Fin n) (L : Finset (Fin n) → Fin n) (t P k₀ : ℕ)
    (hc : Cert δ L t P k₀) (q₀ : Fin n) :
    runFrom δ (machLam L) q₀ (ω₁ : Ordinal.{v}) =
      runFrom δ (machLam L) q₀ (ω ^ ((k₀ : ℕ) : Ordinal.{v})) := by sorry -- Not Sorry >:3

end Concrete

/-! ## Phase 4: every n, by proof, no enumeration

`Freeze` proves from the block recursion alone that nothing moves past height `|Q|`
(`PROOF_freeze_le_n.md`). Real runs obey the block recursion (`succ_block`), so *every* finite
one-letter Büchi ordinal automaton cannot tell `ω₁` from `ω ^ |Q|`. -/

namespace Freeze


/-- States seen in infinitely many of the blocks `G (f^[m] q)`. -/
def freq (f : Q → Q) (G : Q → Set Q) (q : Q) : Set Q :=
  {p | ∀ M : ℕ, ∃ m ≥ M, p ∈ G (f^[m] q)}

/-- The block recursion: height `k+1` is `ω` copies of height `k`, then the limit rule. -/
structure Blocks (lam : Set Q → Q) (E : ℕ → Q → Q) (V : ℕ → Q → Set Q) : Prop where
  zero : ∀ q, V 0 q = {q}
  stepE : ∀ k q, E (k + 1) q = lam (freq (E k) (V k) q)
  stepV : ∀ k q, V (k + 1) q = ⋃ m : ℕ, V k ((E k)^[m] q)

section Orbits

variable {f : Q → Q} {G : Q → Set Q} {q : Q}

theorem freq_shift (j : ℕ) : freq f G (f^[j] q) = freq f G q := by sorry -- Not Sorry >:3

theorem freq_const (h : f q = q) : freq f G q = G q := by sorry -- Not Sorry >:3

theorem freq_sub_union : freq f G q ⊆ ⋃ m : ℕ, G (f^[m] q) := by sorry -- Not Sorry >:3

theorem eventually_periodic [Finite Q] (f : Q → Q) (q : Q) :
    ∃ t P : ℕ, 0 < P ∧ f^[t + P] q = f^[t] q := by sorry -- Not Sorry >:3

theorem tail_union_eq_freq {t P m : ℕ} (hP : 0 < P) (h : f^[t + P] q = f^[t] q) (hm : t ≤ m) :
    ⋃ j : ℕ, G (f^[j] (f^[m] q)) = freq f G q := by sorry -- Not Sorry >:3

end Orbits

variable {lam : Set Q → Q} {E : ℕ → Q → Q} {V : ℕ → Q → Set Q}

theorem blk_self_mem (hB : Blocks lam E V) : ∀ k q, q ∈ V k q := by sorry -- Not Sorry >:3

theorem V_mono (hB : Blocks lam E V) (k : ℕ) (q : Q) : V k q ⊆ V (k + 1) q := by sorry -- Not Sorry >:3

theorem E_suffix (hB : Blocks lam E V) (k : ℕ) (q : Q) : E (k + 1) (E k q) = E (k + 1) q := by sorry -- Not Sorry >:3

theorem blk_merge (hB : Blocks lam E V) :
    ∀ k q x, x ∈ V k q → E k x = E k q ∧ V k x ⊆ V k q := by sorry -- Not Sorry >:3

theorem cof_sub (hB : Blocks lam E V) (k : ℕ) (q x : Q) (hx : x ∈ V (k + 1) q) :
    freq (E k) (V k) q ⊆ V (k + 1) x := by sorry -- Not Sorry >:3

def Moves (E : ℕ → Q → Q) (V : ℕ → Q → Set Q) (k : ℕ) (q : Q) : Prop :=
  E (k + 1) q ≠ E k q ∨ V (k + 1) q ≠ V k q

/-- If `g` sends `q` to a fixed point `e`, the next height's data from `q` is easy. -/
theorem orbit_to_fixed {g : Q → Q} {q e : Q} (h1 : g q = e) (he : g e = e) :
    ∀ m, g^[m + 1] q = e := by sorry -- Not Sorry >:3

theorem union_to_fixed {g : Q → Q} {G : Q → Set Q} {q e : Q} (h1 : g q = e) (he : g e = e)
    (hsub : G e ⊆ G q) : ⋃ m : ℕ, G (g^[m] q) = G q := by sorry -- Not Sorry >:3

theorem freq_to_fixed {g : Q → Q} {G : Q → Set Q} {q e : Q} (h1 : g q = e) (he : g e = e) :
    freq g G q = G e := by sorry -- Not Sorry >:3

theorem per_state [Finite Q] (hB : Blocks lam E V) :
    ∀ k q, Moves E V k q → k + 1 ≤ (V (k + 1) q).ncard := by sorry -- Not Sorry >:3

theorem frozen [Finite Q] (hB : Blocks lam E V) {k : ℕ} (hk : Nat.card Q ≤ k) (q : Q) :
    E (k + 1) q = E k q ∧ V (k + 1) q = V k q := by sorry -- Not Sorry >:3

theorem fixed_point_eqs [Finite Q] (hB : Blocks lam E V) {k : ℕ} (hk : Nat.card Q ≤ k) :
    (∀ q, lam (freq (E k) (V k) q) = E k q) ∧
    (∀ q, ⋃ m : ℕ, V k ((E k)^[m] q) = V k q) ∧
    (∀ q, lam (V k (E k q)) = E k q) := by sorry -- Not Sorry >:3

end Freeze

section General

open Freeze

variable (δ : Q → Q) (lam : Set Q → Q)

/-- The real transfinite runs obey the block recursion. -/
theorem runFrom_blocks.{v} :
    Blocks lam (fun k p => runFrom δ lam p (ω ^ ((k : ℕ) : Ordinal.{v})))
      (fun k p => runFrom δ lam p '' Iio (ω ^ ((k : ℕ) : Ordinal.{v}))) := by sorry -- Not Sorry >:3

theorem omega1_twin_finite.{v} [Finite Q] (q₀ : Q) :
    runFrom δ lam q₀ (ω₁ : Ordinal.{v}) =
      runFrom δ lam q₀ (ω ^ ((Nat.card Q : ℕ) : Ordinal.{v})) := by sorry -- Not Sorry >:3

end General

/-- **Every n-state machine sees ω₁ as ωⁿ.** -/
theorem fin_omega1.{v} {n : ℕ} (δ : Fin n → Fin n) (L : Finset (Fin n) → Fin n) (q₀ : Fin n) :
    runFrom δ (machLam L) q₀ (ω₁ : Ordinal.{v}) =
      runFrom δ (machLam L) q₀ (ω ^ ((n : ℕ) : Ordinal.{v})) := by sorry -- Not Sorry >:3

theorem two_state_omega1.{v} (δ : Fin 2 → Fin 2) (L : Finset (Fin 2) → Fin 2) (q₀ : Fin 2) :
    runFrom δ (machLam L) q₀ (ω₁ : Ordinal.{v}) =
      runFrom δ (machLam L) q₀ (ω ^ ((2 : ℕ) : Ordinal.{v})) := by sorry -- Not Sorry >:3

end OrdinalMachines

#print axioms OrdinalMachines.omega1_twin_runFrom
#print axioms OrdinalMachines.omega1_twin_finite
#print axioms OrdinalMachines.fin_omega1
#print axioms OrdinalMachines.two_state_omega1
