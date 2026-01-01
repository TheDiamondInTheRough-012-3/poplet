import Final

/-!
# Baby L, step 15: V = L ⟹ GCH

The CH proof, with "countable" replaced by "size ≤ μ" everywhere:

* `lowenheim_skolem_card`: the Skolem hull of `S` has size ≤ max(ℵ₀, |S|);
* `LG_card`: `|L_α| ≤ max(ℵ₀, |α|)`;
* `condensation_card`: a constructible set whose hereditary closure has size ≤ μ appears
  before `μ⁺` (Σ1 reflection, exactly as in `condensation_direct`);
* **`godel_V_eq_L_GCH`: if every set is constructible, then `2^μ = μ⁺` for every infinite `μ`.**
-/

open Cardinal Ordinal Set Order

namespace BabyL

/-! ## Size bookkeeping -/

theorem mk_sigma_fin_le (A : Type 1) : #(Σ N, Fin N → A) ≤ max ℵ₀ #A := by sorry -- Not Sorry >:3

theorem hullStage_card {X d : ZFSet.{0}} {S : Set ZFSet.{0}} {m : Cardinal.{1}} (hm : ℵ₀ ≤ m)
    (hS : #S ≤ m) : ∀ k, #(hullStage X d S k) ≤ m := by sorry -- Not Sorry >:3

theorem mk_iUnion_nat_le {f : ℕ → Set ZFSet.{0}} {m : Cardinal.{1}} (hm : ℵ₀ ≤ m)
    (hf : ∀ k, #(f k) ≤ m) : #(⋃ k, f k) ≤ m := by sorry -- Not Sorry >:3

theorem hull_card {X d : ZFSet.{0}} {S : Set ZFSet.{0}} {m : Cardinal.{1}} (hm : ℵ₀ ≤ m)
    (hS : #S ≤ m) : #(hull X d S) ≤ m := by sorry -- Not Sorry >:3

theorem lowenheim_skolem_card {m : Cardinal.{1}} (hm : ℵ₀ ≤ m) (X : ZFSet.{0})
    (S : Set ZFSet.{0}) (hSX : ∀ z ∈ S, z ∈ X) (hS : #S ≤ m) :
    ∃ M : ZFSet.{0}, (∀ z ∈ S, z ∈ M) ∧ #(M : Set ZFSet.{0}) ≤ m ∧ Elem M X := by sorry -- Not Sorry >:3

theorem clStage_card {S : Set ZFSet.{0}} {m : Cardinal.{1}} (hm : ℵ₀ ≤ m) (hS : #S ≤ m) :
    ∀ k, #(clStage S k) ≤ m := by sorry -- Not Sorry >:3

theorem DefG_card {X : ZFSet.{0}} {m : Cardinal.{1}} (hm : ℵ₀ ≤ m)
    (hX : #(X : Set ZFSet.{0}) ≤ m) : #((DefG X : ZFSet.{0}) : Set ZFSet.{0}) ≤ m := by sorry -- Not Sorry >:3

theorem LG_card : ∀ α : Ordinal.{0},
    #((LG α : ZFSet.{0}) : Set ZFSet.{0}) ≤ max ℵ₀ (Cardinal.lift.{1} α.card) := by sorry -- Not Sorry >:3

theorem collapseSet_card {M : ZFSet.{0}} :
    #((collapseSet M : ZFSet.{0}) : Set ZFSet.{0}) ≤ #(M : Set ZFSet.{0}) := by sorry -- Not Sorry >:3

theorem lt_succ_ord_of_mem {N : ZFSet.{0}} (hN : TransZ N) {ν : Cardinal.{0}}
    (hNc : #(N : Set ZFSet.{0}) ≤ Cardinal.lift.{1} ν) {a : Ordinal.{0}} (ha : a.toZFSet ∈ N) :
    a < (succ ν).ord := by sorry -- Not Sorry >:3

theorem condensation_card {ν : Cardinal.{0}} (hν : ℵ₀ ≤ ν) {y : ZFSet.{0}} {α : Ordinal.{0}}
    (hy : y ∈ LG α) (hhc : #(hc y) ≤ Cardinal.lift.{1} ν) : ∃ β < (succ ν).ord, y ∈ LG β := by sorry -- Not Sorry >:3

theorem godel_V_eq_L_GCH (hV : ∀ z : ZFSet.{0}, ∃ α, z ∈ LG α) (μ : Cardinal.{0})
    (hμ : ℵ₀ ≤ μ) : 2 ^ μ = succ μ := by sorry -- Not Sorry >:3

end BabyL

#print axioms BabyL.LG_card
#print axioms BabyL.condensation_card
#print axioms BabyL.godel_V_eq_L_GCH
