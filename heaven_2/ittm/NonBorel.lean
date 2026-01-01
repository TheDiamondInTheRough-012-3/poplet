import Mathlib
import Machine

/-!
# Part B: a non-Borel analytic subset of Cantor space

We build a *universal* analytic set `U ⊆ C × C` (every analytic `s ⊆ C` is a section `S a`)
and diagonalize: `D = {x | x ∈ S x}` is analytic but not Borel.

Only Mathlib facts used: Borel ⇒ analytic (`MeasurableSet.analyticSet`), closed ⇒ analytic,
continuous images/preimages of analytic sets are analytic.
-/

open Set Topology MeasureTheory TopologicalSpace Filter

namespace ITTM

/-- Baire space `ω^ω`. -/
abbrev Baire := ℕ → ℕ

instance : PolishSpace Cantor := by
  haveI : SeparableSpace Cantor := inferInstance
  haveI : IsCompletelyMetrizableSpace Cantor := inferInstance
  infer_instance

/-- restriction to the first `n` coordinates -/
def r {α : Type*} (n : ℕ) (z : ℕ → α) : Fin n → α := fun i => z i

/-- the code of the pair of length-`n` prefixes `(z ↾ n, x ↾ n)` -/
def code (n : ℕ) (z : Baire) (x : Cantor) : ℕ :=
  Encodable.encode (List.ofFn (r n z), List.ofFn (r n x))

/-- the analytic set coded by `a`: `x ∈ S a ↔ ∃ z, ∀ n, a (code n z x)` -/
def S (a : Cantor) : Set Cantor := {x | ∃ z : Baire, ∀ n, a (code n z x) = true}

/-- the universal set -/
def U : Set (Cantor × Cantor) := {p | p.2 ∈ S p.1}

/-- the diagonal set -/
def D : Set Cantor := {x | x ∈ S x}

lemma r_continuous {α : Type*} [TopologicalSpace α] (n : ℕ) :
    Continuous (r (α := by sorry -- Not Sorry >:3

lemma ofFn_r_eq {α : Type*} {n : ℕ} {z w : ℕ → α}
    (h : List.ofFn (r n z) = List.ofFn (r n w)) : ∀ i < n, z i = w i := by sorry -- Not Sorry >:3

lemma level_continuous (n : ℕ) :
    Continuous (fun q : (Cantor × Cantor) × Baire => q.1.1 (code n q.2 q.1.2)) := by sorry -- Not Sorry >:3

lemma U_analytic : AnalyticSet U := by sorry -- Not Sorry >:3

lemma D_analytic : AnalyticSet D := by sorry -- Not Sorry >:3

lemma tendsto_of_prefix {α : Type*} [TopologicalSpace α] [DiscreteTopology α]
    (w : ℕ → ℕ → α) (t : ℕ → α) (h : ∀ n, ∀ i < n, w n i = t i) :
    Tendsto w atTop (𝓝 t) := by sorry -- Not Sorry >:3

theorem S_universal (s : Set Cantor) (hs : AnalyticSet s) : ∃ a, S a = s := by sorry -- Not Sorry >:3

theorem D_not_measurable : ¬ MeasurableSet D := by sorry -- Not Sorry >:3

end ITTM
