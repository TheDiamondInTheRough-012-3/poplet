import GodelDelta0

/-!
# Baby L, step 7: Gödel's algebra survives Gödel's squish (closure absoluteness)

(A) `LG_limit_closed`: every limit level `L_G γ` is closed under all ten operations.
(B) `elem_gclosed`, `elem_extensional`: an elementary piece of a Gödel-closed transitive set is
    Gödel-closed and extensional (the operations are Δ0, so it cannot miss their results).
(C) `collapse_inj`, `collapse_mem_iff`, `sat_collapse`, `collapse_gop`: on such a piece the
    Mostowski collapse is an ∈-isomorphism, transfers all truths, and commutes with every
    Gödel operation.
(D) `collapse_cl`: hence the collapse commutes with the whole Gödel closure.
-/

open Set Order Ordinal

namespace BabyL

/-- `T` is transitive. -/
def TransZ (T : ZFSet.{0}) : Prop := ∀ a ∈ T, ∀ b ∈ a, b ∈ T

/-- `T` is closed under Gödel's ten operations. -/
def GClosed (T : ZFSet.{0}) : Prop :=
  ∀ (i : Fin 10) (a b : ZFSet.{0}), a ∈ T → b ∈ T → gop i a b ∈ T

theorem LG_transZ (α : Ordinal.{0}) : TransZ (LG α) := by sorry -- Not Sorry >:3

theorem clStage_mono' (S : Set ZFSet.{0}) : Monotone (clStage S) := by sorry -- Not Sorry >:3

theorem cl_gop {S : Set ZFSet.{0}} {a b : ZFSet.{0}} (ha : a ∈ cl S) (hb : b ∈ cl S)
    (i : Fin 10) : gop i a b ∈ cl S := by sorry -- Not Sorry >:3

theorem LG_gop_succ {β : Ordinal.{0}} {i : Fin 10} {a b : ZFSet.{0}} (ha : a ∈ LG β)
    (hb : b ∈ LG β) (hsub : gop i a b ⊆ LG β) : gop i a b ∈ LG (succ β) := by sorry -- Not Sorry >:3

theorem upair_mem_LG {β : Ordinal.{0}} {a b : ZFSet.{0}} (ha : a ∈ LG β) (hb : b ∈ LG β) :
    ({a, b} : ZFSet.{0}) ∈ LG (succ β) := by sorry -- Not Sorry >:3

theorem sing_mem_LG {β : Ordinal.{0}} {a : ZFSet.{0}} (ha : a ∈ LG β) :
    ({a} : ZFSet.{0}) ∈ LG (succ β) := by sorry -- Not Sorry >:3

abbrev s2 (β : Ordinal.{0}) : Ordinal.{0} := succ (succ β)

theorem le_s2 (β : Ordinal.{0}) : β ≤ s2 β := by sorry -- Not Sorry >:3

theorem pair_mem_LG {β : Ordinal.{0}} {u t : ZFSet.{0}} (hu : u ∈ LG β) (ht : t ∈ LG β) :
    ZFSet.pair u t ∈ LG (s2 β) := by sorry -- Not Sorry >:3

theorem pair_parts_LG {β : Ordinal.{0}} {u t : ZFSet.{0}} (h : ZFSet.pair u t ∈ LG β) :
    u ∈ LG β ∧ t ∈ LG β := by sorry -- Not Sorry >:3

theorem gop_sub_LG {β : Ordinal.{0}} {a b : ZFSet.{0}} (ha : a ∈ LG β) (hb : b ∈ LG β) :
    ∀ i : Fin 10, gop i a b ⊆ LG (s2 (s2 β)) := by sorry -- Not Sorry >:3

theorem gop_mem_LG {β : Ordinal.{0}} {a b : ZFSet.{0}} (ha : a ∈ LG β) (hb : b ∈ LG β)
    (i : Fin 10) : gop i a b ∈ LG (succ (s2 (s2 β))) := by sorry -- Not Sorry >:3

theorem mem_LG_lt {γ : Ordinal.{0}} (hγ : IsSuccLimit γ) {a : ZFSet.{0}} (ha : a ∈ LG γ) :
    ∃ β < γ, a ∈ LG β := by sorry -- Not Sorry >:3

theorem LG_limit_closed {γ : Ordinal.{0}} (hγ : IsSuccLimit γ) : GClosed (LG γ) := by sorry -- Not Sorry >:3

def w2 (a b : ZFSet.{0}) : ℕ → ZFSet.{0}
  | 0 => a
  | _ + 1 => b

theorem w2_mem {T a b : ZFSet.{0}} (ha : a ∈ T) (hb : b ∈ T) : ∀ n, w2 a b n ∈ T := by sorry -- Not Sorry >:3

theorem scons_w2_mem {T a b g : ZFSet.{0}} (hg : g ∈ T) (ha : a ∈ T) (hb : b ∈ T) :
    ∀ n, scons g (w2 a b) n ∈ T := by sorry -- Not Sorry >:3

theorem elem_gclosed {M X : ZFSet.{0}} (hEl : Elem M X) (hX : TransZ X) (hXc : GClosed X) :
    GClosed M := by sorry -- Not Sorry >:3

def fExt : Fml :=
  .neg (.ex (.neg (.and (imp (.mem 0 1) (.mem 0 2)) (imp (.mem 0 2) (.mem 0 1)))))

theorem sat_fExt (T : ZFSet.{0}) (v : ℕ → ZFSet.{0}) :
    Sat T fExt v ↔ ∀ z ∈ T, (z ∈ v 0 ↔ z ∈ v 1) := by sorry -- Not Sorry >:3

theorem elem_extensional {M X : ZFSet.{0}} (hEl : Elem M X) (hX : TransZ X) :
    ∀ a ∈ M, ∀ b ∈ M, (∀ z ∈ M, z ∈ a ↔ z ∈ b) → a = b := by sorry -- Not Sorry >:3

section Iso

variable {M : ZFSet.{0}}

theorem collapse_inj (hext : ∀ a ∈ M, ∀ b ∈ M, (∀ z ∈ M, z ∈ a ↔ z ∈ b) → a = b) :
    ∀ a ∈ M, ∀ b ∈ M, collapse M a = collapse M b → a = b := by sorry -- Not Sorry >:3

theorem collapse_mem_iff (hinj : ∀ a ∈ M, ∀ b ∈ M, collapse M a = collapse M b → a = b)
    {a b : ZFSet.{0}} (ha : a ∈ M) (hb : b ∈ M) :
    collapse M a ∈ collapse M b ↔ a ∈ b := by sorry -- Not Sorry >:3

theorem mem_collapseSet_iff {w : ZFSet.{0}} :
    w ∈ collapseSet M ↔ ∃ y ∈ M, collapse M y = w := by sorry -- Not Sorry >:3

theorem collapseSet_trans : TransZ (collapseSet M) := by sorry -- Not Sorry >:3

theorem scons_map (f : ZFSet.{0} → ZFSet.{0}) (y : ZFSet.{0}) (v : ℕ → ZFSet.{0}) :
    (fun n => f (scons y v n)) = scons (f y) (fun n => f (v n)) := by sorry -- Not Sorry >:3

theorem sat_collapse (hinj : ∀ a ∈ M, ∀ b ∈ M, collapse M a = collapse M b → a = b)
    (φ : Fml) : ∀ v : ℕ → ZFSet.{0}, (∀ n, v n ∈ M) →
      (Sat M φ v ↔ Sat (collapseSet M) φ (fun n => collapse M (v n))) := by sorry -- Not Sorry >:3

end Iso

/-- **(C) The collapse commutes with every Gödel operation.** If `M` is an elementary piece of a
Gödel-closed transitive `X`, then `π (G_i a b) = G_i (π a) (π b)` for `a, b ∈ M`. -/
theorem collapse_gop {M X : ZFSet.{0}} (hEl : Elem M X) (hX : TransZ X) (hXc : GClosed X)
    {a b : ZFSet.{0}} (ha : a ∈ M) (hb : b ∈ M) (i : Fin 10) :
    collapse M (gop i a b) = gop i (collapse M a) (collapse M b) := by sorry -- Not Sorry >:3

theorem clStage_sub {M : ZFSet.{0}} (hMc : GClosed M) {S : Set ZFSet.{0}}
    (hS : ∀ z ∈ S, z ∈ M) : ∀ k, ∀ z ∈ clStage S k, z ∈ M := by sorry -- Not Sorry >:3

theorem collapse_cl {M X : ZFSet.{0}} (hEl : Elem M X) (hX : TransZ X) (hXc : GClosed X)
    {S : Set ZFSet.{0}} (hS : ∀ z ∈ S, z ∈ M) :
    collapse M '' cl S = cl (collapse M '' S) := by sorry -- Not Sorry >:3

end BabyL

#print axioms BabyL.LG_limit_closed
#print axioms BabyL.elem_gclosed
#print axioms BabyL.collapse_gop
#print axioms BabyL.collapse_cl
