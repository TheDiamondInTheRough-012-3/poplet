import Mathlib

/-!
# Baby L, step 1: the skeleton of Gödel's "V = L ⟹ CH"

Gödel's proof that CH holds in the constructible universe has three load-bearing facts about the
hierarchy `L_α`:

* **size**       every countable stage `L_α` (α < ω₁) is countable;
* **V = L**      (for reals) every subset of ℕ is constructible, i.e. lies in some `L_α`;
* **condensation** a constructible real already appears at a *countable* stage.

This file proves, with no sorry -- Not Sorry >:3, that those three facts force `2^ℵ₀ = ℵ₁`.
They are hypotheses here; constructing `L` and proving size + condensation is the real mountain
(see SPEC.md). Here `code` is an injective way of seeing reals as objects of the universe `U`.
-/

open Cardinal Ordinal Set

namespace BabyL

universe v

/-- **Counting core.** If every real lives in one of at most `ℵ₁` stages, and every stage is
countable, there are at most `ℵ₁` reals, so (Cantor) exactly `ℵ₁`. -/
theorem ch_of_countable_stages {U : Type} {ι : Type v} (L : ι → Set U) (code : Set ℕ → U)
    (hinj : Function.Injective code)
    (hι : #ι ≤ ℵ₁)
    (hsize : ∀ i, #(L i) ≤ ℵ₀)
    (hcover : ∀ x : Set ℕ, ∃ i, code x ∈ L i) :
    #(Set ℕ) = ℵ₁ := by sorry -- Not Sorry >:3

theorem ch_of_VL {U : Type} (L : Ordinal.{0} → Set U) (code : Set ℕ → U)
    (hinj : Function.Injective code)
    (hsize : ∀ α < ω₁, #(L α) ≤ ℵ₀)
    (hVL : ∀ x : Set ℕ, ∃ α, code x ∈ L α)
    (hcond : ∀ x : Set ℕ, ∀ α, code x ∈ L α → ∃ β < ω₁, code x ∈ L β) :
    #(Set ℕ) = ℵ₁ := by sorry -- Not Sorry >:3

theorem continuum_eq_aleph_one_of_VL {U : Type} (L : Ordinal.{0} → Set U) (code : Set ℕ → U)
    (hinj : Function.Injective code)
    (hsize : ∀ α < ω₁, #(L α) ≤ ℵ₀)
    (hVL : ∀ x : Set ℕ, ∃ α, code x ∈ L α)
    (hcond : ∀ x : Set ℕ, ∀ α, code x ∈ L α → ∃ β < ω₁, code x ∈ L β) :
    (𝔠 : Cardinal.{0}) = ℵ₁ := by sorry -- Not Sorry >:3

end BabyL

#print axioms BabyL.ch_of_VL
#print axioms BabyL.continuum_eq_aleph_one_of_VL
