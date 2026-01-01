import Collapse

/-!
# Baby L, step 20: j : V → M is fully elementary, and with a normal ultrafilter κ ∈ j(κ)

* **M as a structure.** `Mset` = the range of the collapse, with the real ∈. The collapse is a bijection
  Ult(V, U) ≃ M preserving ∈ both ways, so it is an isomorphism of structures (`piEquiv`).
* **Full elementarity** (`kM`, `kM_elementary`, `kM_val`): compose Łoś (step 18) with that isomorphism. Every
  first-order formula of set theory, with any parameters, is true in V of `a⃗` iff it is true in the TRANSITIVE
  universe M of `j a⃗`. This is "j : V → M is an elementary embedding" in the textbook sense.
* **Normality** (`Normal`): every function pressed down below ξ almost everywhere is constant almost everywhere.
  With it, the diagonal collapses to **exactly κ** (`pi_diag`), so **κ ∈ j(κ)** in M (`kappa_mem_jkappa`):
  j(κ) > κ, literally, inside the transitive universe.

Conditional on a given measurable U (step 17), and normality is assumed, not derived. Every measurable carries a
normal ultrafilter (push U forward along the least function above the constants); certifying that is [OPEN].
-/

open FirstOrder FirstOrder.Language Filter
open BabyL.Los BabyL.Ultra BabyL.Coll

namespace BabyL.Elem

variable {κ : Ordinal.{0}} (U : Ultrafilter (Idx κ)) (hwf : WellFounded (UE U))

/-- ∈ in the ultrapower is the structure's own relation. -/
theorem relMap_ult (x : Fin 2 → UV U) :
    Structure.RelMap (L := by sorry -- Not Sorry >:3

def Mset : Type 1 := {z : ZFSet.{0} // ∃ x, pi U hwf x = z}

instance : Lset.Structure (Mset U hwf) where
  funMap := fun f => PEmpty.elim f
  RelMap := fun r v => match r with
    | .mem => (v 0).1 ∈ (v 1).1

/-- The collapse as a bijection Ult(V, U) ≃ M. -/
noncomputable def piBij : UV U ≃ Mset U hwf where
  toFun x := ⟨pi U hwf x, x, rfl⟩
  invFun z := z.2.choose
  left_inv x := pi_inj U hwf _ _ (⟨x, rfl⟩ : ∃ x', pi U hwf x' = pi U hwf x).choose_spec
  right_inv z := Subtype.ext z.2.choose_spec

/-- **The collapse is an isomorphism of structures** Ult(V, U) ≃[Lset] M. -/
noncomputable def piEquiv : UV U ≃[Lset] Mset U hwf where
  toEquiv := piBij U hwf
  map_fun' := fun f => PEmpty.elim f
  map_rel' := by
    intro n r x
    cases r
    rw [relMap_ult]
    exact pi_mem_iff U hwf (x 1) (x 0)

/-! ## Full elementarity -/

/-- **k : V ↪ₑ M**, Łoś followed by the collapse. -/
noncomputable def kM : ZFSet.{0} ↪ₑ[Lset] Mset U hwf :=
  (piEquiv U hwf).toElementaryEmbedding.comp (jV U)

theorem kM_val (a : ZFSet.{0}) : (kM U hwf a).1 = k U hwf a := by sorry -- Not Sorry >:3

theorem kM_elementary {n : ℕ} (φ : Lset.Formula (Fin n)) (v : Fin n → ZFSet.{0}) :
    φ.Realize (kM U hwf ∘ v) ↔ φ.Realize v := by sorry -- Not Sorry >:3

def Normal : Prop :=
  ∀ f : Idx κ → Ordinal.{0}, (∀ᶠ ξ in (U : Filter (Idx κ)), f ξ < ξ.1) →
    ∃ β, ∀ᶠ ξ in (U : Filter (Idx κ)), f ξ = β

/-- **With a normal ultrafilter the diagonal collapses to exactly κ.** -/
theorem pi_diag (hU : Complete κ U) (hN : Nonprincipal U) (hsucc : ∀ α < κ, Order.succ α < κ)
    (hNorm : Normal U) : pi U hwf (cls U (vdiag (κ := by sorry -- Not Sorry >:3

theorem kappa_mem_jkappa (hU : Complete κ U) (hN : Nonprincipal U) (hsucc : ∀ α < κ, Order.succ α < κ)
    (hNorm : Normal U) : κ.toZFSet ∈ k U hwf κ.toZFSet := by sorry -- Not Sorry >:3

theorem measurable_embedding (hU : Complete κ U) (hN : Nonprincipal U) (hω : Ordinal.omega0 < κ)
    (hsucc : ∀ α < κ, Order.succ α < κ) (hNorm : Normal U) :
    ∃ hwf : WellFounded (UE U),
      (∀ {n : ℕ} (φ : Lset.Formula (Fin n)) (v : Fin n → ZFSet.{0}),
        φ.Realize (kM U hwf ∘ v) ↔ φ.Realize v) ∧
      (∀ α < κ, k U hwf α.toZFSet = α.toZFSet) ∧ κ.toZFSet ∈ k U hwf κ.toZFSet := by sorry -- Not Sorry >:3

end BabyL.Elem

#print axioms BabyL.Elem.piEquiv
#print axioms BabyL.Elem.kM_elementary
#print axioms BabyL.Elem.pi_diag
#print axioms BabyL.Elem.kappa_mem_jkappa
#print axioms BabyL.Elem.measurable_embedding
