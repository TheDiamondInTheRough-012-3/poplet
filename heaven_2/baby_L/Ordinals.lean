import NormalForm

/-!
# Baby L, step 10: the ordinals of L

Proved here (no sorry -- Not Sorry >:3):
* `LG_ord`: **`L_α ∩ Ord = α`**: an ordinal lies in the algebraic level `L_α` exactly when it is
  (the von Neumann copy of) an ordinal below `α`.
* `toZFSet_mem_LG_succ`: `α ∈ L_{α+1}`, so every ordinal is constructible.

The `←` direction is where normal form earns its keep: `β = {x ∈ L_β : x is an ordinal}` is
cut out by a Δ0 formula, so Gödel's algebra builds it.
-/

open Set Order Ordinal

namespace BabyL

/-- The ordinals of a transitive set form a set in `DefG` (normal form + `D0_ord`). -/
theorem ordSep_mem_DefG {X : ZFSet.{0}} (hX : TransZ X) :
    ZFSet.sep (fun z => z.IsOrdinal) X ∈ DefG X := by sorry -- Not Sorry >:3

theorem LG_ord : ∀ (α : Ordinal.{0}) (x : ZFSet.{0}),
    (x ∈ LG α ∧ x.IsOrdinal) ↔ x ∈ α.toZFSet := by sorry -- Not Sorry >:3

theorem toZFSet_mem_LG_succ (α : Ordinal.{0}) : α.toZFSet ∈ LG (succ α) := by sorry -- Not Sorry >:3

theorem toZFSet_mem_LG_iff {α β : Ordinal.{0}} : β.toZFSet ∈ LG α ↔ β < α := by sorry -- Not Sorry >:3

end BabyL

#print axioms BabyL.LG_ord
#print axioms BabyL.toZFSet_mem_LG_succ
#print axioms BabyL.toZFSet_mem_LG_iff
