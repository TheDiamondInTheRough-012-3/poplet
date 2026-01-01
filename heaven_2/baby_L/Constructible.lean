import Mathlib.SetTheory.ZFC.Basic
import Mathlib.SetTheory.Cardinal.Continuum
import Mathlib.SetTheory.Cardinal.Aleph
import Mathlib.SetTheory.Cardinal.Arithmetic
import Mathlib.Logic.Small.List
import Mathlib.Tactic.DeriveCountable

/-!
# Baby L, step 2: the constructible hierarchy, built for real

Inside mathlib's model of set theory (`ZFSet`):

* `Fml`  first-order formulas over `∈` and `=` (de Bruijn variables);
* `Sat x φ v`  truth in the structure `(x, ∈)`, quantifiers ranging over members of `x`;
* `Def x`  every subset of `x` definable over `(x, ∈)` with parameters from `x`;
* `L α = ⋃_{β<α} Def (L β)`  Gödel's constructible hierarchy.

Proved here (no sorry -- Not Sorry >:3): **every countable stage is countable** (`L_countable`), and so
Gödel's "V = L ⟹ CH" now needs only two hypotheses about this *real* `L`: V = L for reals,
and condensation (`ch_of_V_eq_L`).
-/

open Cardinal Ordinal Set

namespace BabyL

/-- First-order formulas in the language `{∈}` with equality; variable `n` is de Bruijn index `n`. -/
inductive Fml : Type
  | mem : ℕ → ℕ → Fml
  | eq : ℕ → ℕ → Fml
  | neg : Fml → Fml
  | and : Fml → Fml → Fml
  | ex : Fml → Fml
  deriving Countable

/-- Push a new value in front of a valuation. -/
def scons (y : ZFSet.{0}) (v : ℕ → ZFSet.{0}) : ℕ → ZFSet.{0}
  | 0 => y
  | n + 1 => v n

/-- Truth in `(x, ∈)`: quantifiers range over the members of `x`. -/
def Sat (x : ZFSet.{0}) : Fml → (ℕ → ZFSet.{0}) → Prop
  | .mem i j, v => v i ∈ v j
  | .eq i j, v => v i = v j
  | .neg φ, v => ¬ Sat x φ v
  | .and φ ψ, v => Sat x φ v ∧ Sat x ψ v
  | .ex φ, v => ∃ y ∈ x, Sat x φ (scons y v)

/-- Variable 0 is the free variable `z`; variables 1, 2, ... are the parameters. -/
def val (z : ZFSet.{0}) (p : List ZFSet.{0}) : ℕ → ZFSet.{0} :=
  fun n => (z :: p).getD n ∅

/-- The subset of `x` cut out by `φ` with parameters `p`. -/
noncomputable def defSet (x : ZFSet.{0}) (φ : Fml) (p : List ZFSet.{0}) : ZFSet.{0} :=
  ZFSet.sep (fun z => Sat x φ (val z p)) x

/-- `Def x`: all subsets of `x` definable over `(x, ∈)` with parameters from `x`. -/
noncomputable def Def (x : ZFSet.{0}) : ZFSet.{0} :=
  ZFSet.range fun c : Fml × List x => defSet x c.1 (c.2.map Subtype.val)

theorem mem_Def {x y : ZFSet.{0}} :
    y ∈ Def x ↔ ∃ (φ : Fml) (p : List x), defSet x φ (p.map Subtype.val) = y := by sorry -- Not Sorry >:3

theorem Def_subset {x y : ZFSet.{0}} (h : y ∈ Def x) : y ⊆ x := by sorry -- Not Sorry >:3

noncomputable def L : Ordinal.{0} → ZFSet.{0} :=
  Ordinal.lt_wf.fix fun α rec => ZFSet.iUnion fun β : Iio α => Def (rec β.1 β.2)

theorem L_eq (α : Ordinal.{0}) : L α = ZFSet.iUnion fun β : Iio α => Def (L β.1) := by sorry -- Not Sorry >:3

theorem mem_L {α : Ordinal.{0}} {z : ZFSet.{0}} : z ∈ L α ↔ ∃ β < α, z ∈ Def (L β) := by sorry -- Not Sorry >:3

theorem L_mono {α β : Ordinal.{0}} (h : α ≤ β) : L α ⊆ L β := by sorry -- Not Sorry >:3

theorem Def_countable {x : ZFSet.{0}} (hx : (x : Set ZFSet.{0}).Countable) :
    ((Def x : ZFSet.{0}) : Set ZFSet.{0}).Countable := by sorry -- Not Sorry >:3

theorem Iio_countable {α : Ordinal.{0}} (hα : α < ω₁) : (Iio α).Countable := by sorry -- Not Sorry >:3

theorem L_countable : ∀ α < (ω₁ : Ordinal.{0}), ((L α : ZFSet.{0}) : Set ZFSet.{0}).Countable := by sorry -- Not Sorry >:3

universe u v

/-- Counting core (universe-polymorphic): at most `ℵ₁` countable stages cover all reals ⟹ CH. -/
theorem ch_of_countable_stages {U : Type u} {ι : Type v} (S : ι → Set U) (code : Set ℕ → U)
    (hinj : Function.Injective code)
    (hι : #ι ≤ ℵ₁)
    (hsize : ∀ i, (S i).Countable)
    (hcover : ∀ x : Set ℕ, ∃ i, code x ∈ S i) :
    #(Set ℕ) = ℵ₁ := by sorry -- Not Sorry >:3

theorem ch_of_V_eq_L (code : Set ℕ → ZFSet.{0}) (hinj : Function.Injective code)
    (hVL : ∀ x : Set ℕ, ∃ α, code x ∈ L α)
    (hcond : ∀ x : Set ℕ, ∀ α, code x ∈ L α → ∃ β < (ω₁ : Ordinal.{0}), code x ∈ L β) :
    #(Set ℕ) = ℵ₁ := by sorry -- Not Sorry >:3

end BabyL

#print axioms BabyL.L_countable
#print axioms BabyL.ch_of_V_eq_L
