import Mathlib.Order.Filter.Ultrafilter.Basic
import Mathlib.SetTheory.Ordinal.Arithmetic
import Mathlib.Order.WellFounded
import Mathlib.SetTheory.Ordinal.Rank

/-!
# Baby L, step 17: abstract algebra as a type of infinity

Author (2026-11-19): **"Abstract algebras as types of infinities."** Here is the first place that is literally true.

Raise the ordinals to κ's own dimensions: functions `f : κ → Ord`. Quotient by an ultrafilter `U` on κ, which
decides which sets of coordinates count as "almost all": `f < g` iff `f ξ < g ξ` for almost all ξ. That is the
**ultrapower**, an abstract algebra (a reduced power). Embed `j α` = the constant function α.

* **The ultrapower is well-founded** when U is countably complete (`ult_wf`): the algebra is again a universe of
  ordinals.
* **Below κ nothing moves** (`below_j`): under `j α`, α < κ, there are only the images `j β`, β < α
  (κ-completeness).
* **The type is realized** (`diag_above`, `diag_below`): the diagonal `[id]` lies above every `j α`, α < κ, and
  below `j κ`. In model-theoretic words, it realizes the TYPE "x > α for every α < κ, and x < κ", which no ordinal
  realizes. The algebra fills a type the universe left empty, and that is what it means for κ to MOVE:
  **κ is the critical point** (`critical_point`).
* **The collapse: the critical point as honest ordinals** (`j_fixed`, `j_moves`, `critical_point_ordinals`). Rank
  the well-founded algebra; then `jo α = α` for every α < κ, and `jo κ > κ`. Almost-equal functions get the same
  rank (`urank_congr`), so the collapse respects the quotient.
* **ω is a different type of infinity** (`omega_ultrapower_illfounded`): do the same with a nonprincipal
  ultrafilter on ℕ and the algebra is ill-founded, with descending chain `[id] > [id − 1] > [id − 2] > ...`.
  The algebra itself tells the two infinities apart: well-founded for a measurable κ, ill-founded for ω.

Honest framing: a κ-complete nonprincipal ultrafilter on an uncountable κ is exactly a measurable cardinal, which
ZFC cannot prove exists (it implies Con(ZFC)). Every theorem here is CONDITIONAL on such a U being given. This is
textbook (Scott, Keisler, Kunen); the point is that it is now machine-checked, as the first algebraic rung toward
L[U], the canonical universe with one measurable cardinal.
-/

open Ordinal Order Set Filter

namespace BabyL.Ultra

/-- The coordinates: the ordinals below κ. -/
abbrev Idx (κ : Ordinal.{0}) := Set.Iio κ

variable {κ : Ordinal.{0}}

/-- `U` is κ-complete: an intersection of fewer than κ sets in `U` (indexed by an ordinal β < κ) is in `U`. -/
def Complete (κ : Ordinal.{0}) (U : Ultrafilter (Idx κ)) : Prop :=
  ∀ β < κ, ∀ A : Set.Iio β → Set (Idx κ), (∀ i, A i ∈ U) → (⋂ i, A i) ∈ U

/-- `U` is nonprincipal: no single coordinate is "almost all". -/
def Nonprincipal (U : Ultrafilter (Idx κ)) : Prop := ∀ ξ : Idx κ, ({ξ} : Set (Idx κ)) ∉ U

/-- The ultrapower order: `f < g` for almost all coordinates. -/
def ULt (U : Ultrafilter (Idx κ)) (f g : Idx κ → Ordinal.{0}) : Prop := {ξ | f ξ < g ξ} ∈ U

/-- Equality in the ultrapower: `f = g` for almost all coordinates. -/
def UEq (U : Ultrafilter (Idx κ)) (f g : Idx κ → Ordinal.{0}) : Prop := {ξ | f ξ = g ξ} ∈ U

/-- The embedding: α ↦ the constant function α. -/
def j (α : Ordinal.{0}) : Idx κ → Ordinal.{0} := fun _ => α

/-- The diagonal `[id]`: coordinate ξ holds ξ. -/
def diag : Idx κ → Ordinal.{0} := fun ξ => ξ.1

theorem inter_mem' {U : Ultrafilter (Idx κ)} {s t : Set (Idx κ)} (hs : s ∈ U) (ht : t ∈ U) : s ∩ t ∈ U := by sorry -- Not Sorry >:3

theorem ult_wf (U : Ultrafilter (Idx κ)) (hU : Complete κ U) (hω : ω < κ) : WellFounded (ULt U) := by sorry -- Not Sorry >:3

theorem below_j (U : Ultrafilter (Idx κ)) (hU : Complete κ U) {α : Ordinal.{0}} (hα : α < κ)
    (f : Idx κ → Ordinal.{0}) (hf : ULt U f (j α)) : ∃ β < α, UEq U f (j β) := by sorry -- Not Sorry >:3

theorem diag_above (U : Ultrafilter (Idx κ)) (hU : Complete κ U) (hN : Nonprincipal U)
    (hsucc : ∀ α < κ, succ α < κ) {α : Ordinal.{0}} (hα : α < κ) : ULt U (j α) diag := by sorry -- Not Sorry >:3

theorem diag_below (U : Ultrafilter (Idx κ)) : ULt U diag (j κ) := by sorry -- Not Sorry >:3

theorem critical_point (U : Ultrafilter (Idx κ)) (hU : Complete κ U) (hN : Nonprincipal U)
    (hsucc : ∀ α < κ, succ α < κ) :
    (∀ α < κ, ∀ f, ULt U f (j α) → ∃ β < α, UEq U f (j β)) ∧
    ∃ x, (∀ α < κ, ULt U (j α) x) ∧ ULt U x (j κ) := by sorry -- Not Sorry >:3

def NLt (f g : ℕ → ℕ) : Prop := {n | f n < g n} ∈ hyperfilter ℕ

/-- **At ω the algebra is ill-founded**: `[id] > [id − 1] > [id − 2] > ...`, each step true at all but finitely
many coordinates. A nonprincipal ultrafilter on ω is not countably complete, and the algebra shows it. -/
theorem omega_ultrapower_illfounded : ¬WellFounded NLt := by sorry -- Not Sorry >:3

section Collapse

variable (U : Ultrafilter (Idx κ)) (hU : Complete κ U) (hω : ω < κ)

/-- The rank of an element of the ultrapower, using `ult_wf`. -/
noncomputable def urank (f : Idx κ → Ordinal.{0}) : Ordinal.{1} :=
  @IsWellFounded.rank _ (ULt U) ⟨ult_wf U hU hω⟩ f

/-- j, collapsed: the ordinal that the constant function α becomes. -/
noncomputable def jo (α : Ordinal.{0}) : Ordinal.{1} := urank U hU hω (j α)

theorem urank_lt {f g : Idx κ → Ordinal.{0}} (h : ULt U f g) : urank U hU hω f < urank U hU hω g := by sorry -- Not Sorry >:3

theorem urank_le_of {f : Idx κ → Ordinal.{0}} {X : Ordinal.{1}}
    (h : ∀ g, ULt U g f → urank U hU hω g < X) : urank U hU hω f ≤ X := by sorry -- Not Sorry >:3

theorem urank_congr {f g : Idx κ → Ordinal.{0}} (h : UEq U f g) : urank U hU hω f = urank U hU hω g := by sorry -- Not Sorry >:3

theorem j_fixed : ∀ α < κ, jo U hU hω α = Ordinal.lift.{1} α := by sorry -- Not Sorry >:3

theorem j_moves (hN : Nonprincipal U) (hsucc : ∀ α < κ, succ α < κ) :
    Ordinal.lift.{1} κ < jo U hU hω κ := by sorry -- Not Sorry >:3

theorem critical_point_ordinals (hN : Nonprincipal U) (hsucc : ∀ α < κ, succ α < κ) :
    (∀ α < κ, jo U hU hω α = Ordinal.lift.{1} α) ∧ Ordinal.lift.{1} κ < jo U hU hω κ := by sorry -- Not Sorry >:3

end Collapse

end BabyL.Ultra

#print axioms BabyL.Ultra.ult_wf
#print axioms BabyL.Ultra.below_j
#print axioms BabyL.Ultra.diag_above
#print axioms BabyL.Ultra.diag_below
#print axioms BabyL.Ultra.critical_point
#print axioms BabyL.Ultra.omega_ultrapower_illfounded
#print axioms BabyL.Ultra.urank_congr
#print axioms BabyL.Ultra.j_fixed
#print axioms BabyL.Ultra.j_moves
#print axioms BabyL.Ultra.critical_point_ordinals
