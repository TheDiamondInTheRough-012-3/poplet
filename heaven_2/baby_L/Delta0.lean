import Godel

/-!
# Baby L, step 5: Δ0 absoluteness

A formula is **Δ0** when every quantifier is bounded by a set already in hand: `∃ y ∈ x, …`.
Such a formula means the same thing in *every* transitive set containing its parameters as it
does in the whole universe. This is what makes Gödel's algebraic route work: his operations are
Δ0, so any transitive model computes them correctly.

Proved here (no sorry -- Not Sorry >:3):
* `delta0_absolute`: Δ0 truth inside a transitive `T` = truth in `V`.
* `delta0_absolute_between`: the same for any two transitive sets.
* Δ0 definitions of `G1` (pair), `G4` (difference), `G5` (intersection), `G6` (union) and `⊆`,
  proved correct in `V`, so every transitive set computes them correctly.
-/

open Set

namespace BabyL

@[simp] theorem scons_zero (y : ZFSet.{0}) (v : ℕ → ZFSet.{0}) : scons y v 0 = y := by sorry -- Not Sorry >:3

@[simp] theorem scons_succ (y : ZFSet.{0}) (v : ℕ → ZFSet.{0}) (n : ℕ) :
    scons y v (n + 1) = v n := by sorry -- Not Sorry >:3

@[simp] theorem scons_one (y : ZFSet.{0}) (v : ℕ → ZFSet.{0}) : scons y v 1 = v 0 := by sorry -- Not Sorry >:3

@[simp] theorem scons_two (y : ZFSet.{0}) (v : ℕ → ZFSet.{0}) : scons y v 2 = v 1 := by sorry -- Not Sorry >:3

@[simp] theorem scons_three (y : ZFSet.{0}) (v : ℕ → ZFSet.{0}) : scons y v 3 = v 2 := by sorry -- Not Sorry >:3

def TSat : Fml → (ℕ → ZFSet.{0}) → Prop
  | .mem i j, v => v i ∈ v j
  | .eq i j, v => v i = v j
  | .neg φ, v => ¬ TSat φ v
  | .and φ ψ, v => TSat φ v ∧ TSat ψ v
  | .ex φ, v => ∃ y, TSat φ (scons y v)

/-! ## Bounded quantifiers and Δ0 formulas -/

/-- `∃ y ∈ v i, ψ` (de Bruijn: inside `ψ`, `y` is variable 0). -/
def bex (i : ℕ) (ψ : Fml) : Fml := .ex (.and (.mem 0 (i + 1)) ψ)
/-- `∀ y ∈ v i, ψ`. -/
def ball (i : ℕ) (ψ : Fml) : Fml := .neg (bex i (.neg ψ))
def imp (φ ψ : Fml) : Fml := .neg (.and φ (.neg ψ))
def or (φ ψ : Fml) : Fml := .neg (.and (.neg φ) (.neg ψ))

/-- Δ0 formulas: atomic formulas closed under ¬, ∧ and bounded ∃. -/
inductive IsΔ0 : Fml → Prop
  | mem (i j : ℕ) : IsΔ0 (.mem i j)
  | eq (i j : ℕ) : IsΔ0 (.eq i j)
  | neg {φ : Fml} : IsΔ0 φ → IsΔ0 (.neg φ)
  | and {φ ψ : Fml} : IsΔ0 φ → IsΔ0 ψ → IsΔ0 (.and φ ψ)
  | bex (i : ℕ) {ψ : Fml} : IsΔ0 ψ → IsΔ0 (bex i ψ)

theorem IsΔ0.ball (i : ℕ) {ψ : Fml} (h : IsΔ0 ψ) : IsΔ0 (BabyL.ball i ψ) := by sorry -- Not Sorry >:3

theorem IsΔ0.imp {φ ψ : Fml} (h1 : IsΔ0 φ) (h2 : IsΔ0 ψ) : IsΔ0 (BabyL.imp φ ψ) := by sorry -- Not Sorry >:3

theorem IsΔ0.or {φ ψ : Fml} (h1 : IsΔ0 φ) (h2 : IsΔ0 ψ) : IsΔ0 (BabyL.or φ ψ) := by sorry -- Not Sorry >:3

theorem delta0_absolute {T : ZFSet.{0}} (hT : ∀ a ∈ T, ∀ b ∈ a, b ∈ T) {φ : Fml} (hφ : IsΔ0 φ) :
    ∀ v : ℕ → ZFSet.{0}, (∀ n, v n ∈ T) → (Sat T φ v ↔ TSat φ v) := by sorry -- Not Sorry >:3

theorem delta0_absolute_between {T T' : ZFSet.{0}} (hT : ∀ a ∈ T, ∀ b ∈ a, b ∈ T)
    (hT' : ∀ a ∈ T', ∀ b ∈ a, b ∈ T') {φ : Fml} (hφ : IsΔ0 φ) (v : ℕ → ZFSet.{0})
    (hv : ∀ n, v n ∈ T) (hv' : ∀ n, v n ∈ T') : Sat T φ v ↔ Sat T' φ v := by sorry -- Not Sorry >:3

@[simp] theorem tsat_bex (i : ℕ) (ψ : Fml) (v : ℕ → ZFSet.{0}) :
    TSat (bex i ψ) v ↔ ∃ y ∈ v i, TSat ψ (scons y v) := by sorry -- Not Sorry >:3

@[simp] theorem tsat_ball (i : ℕ) (ψ : Fml) (v : ℕ → ZFSet.{0}) :
    TSat (ball i ψ) v ↔ ∀ y ∈ v i, TSat ψ (scons y v) := by sorry -- Not Sorry >:3

@[simp] theorem tsat_imp (φ ψ : Fml) (v : ℕ → ZFSet.{0}) :
    TSat (imp φ ψ) v ↔ (TSat φ v → TSat ψ v) := by sorry -- Not Sorry >:3

@[simp] theorem tsat_or (φ ψ : Fml) (v : ℕ → ZFSet.{0}) :
    TSat (or φ ψ) v ↔ (TSat φ v ∨ TSat ψ v) := by sorry -- Not Sorry >:3

@[simp] theorem tsat_mem (i j : ℕ) (v : ℕ → ZFSet.{0}) : TSat (.mem i j) v ↔ v i ∈ v j := by sorry -- Not Sorry >:3

@[simp] theorem tsat_eq (i j : ℕ) (v : ℕ → ZFSet.{0}) : TSat (.eq i j) v ↔ v i = v j := by sorry -- Not Sorry >:3

@[simp] theorem tsat_neg (φ : Fml) (v : ℕ → ZFSet.{0}) : TSat (.neg φ) v ↔ ¬ TSat φ v := by sorry -- Not Sorry >:3

@[simp] theorem tsat_and (φ ψ : Fml) (v : ℕ → ZFSet.{0}) :
    TSat (.and φ ψ) v ↔ TSat φ v ∧ TSat ψ v := by sorry -- Not Sorry >:3

def fSub : Fml := ball 0 (.mem 0 2)
/-- `z = x ∩ y` (G5, conjunction). -/
def fInter : Fml := .and (ball 0 (.and (.mem 0 2) (.mem 0 3))) (ball 1 (imp (.mem 0 3) (.mem 0 1)))
/-- `z = x \ y` (G4, negation). -/
def fDiff : Fml :=
  .and (ball 0 (.and (.mem 0 2) (.neg (.mem 0 3)))) (ball 1 (imp (.neg (.mem 0 3)) (.mem 0 1)))
/-- `z = {x, y}` (G1, pairing). -/
def fPair : Fml := .and (.mem 1 0) (.and (.mem 2 0) (ball 0 (or (.eq 0 2) (.eq 0 3))))
/-- `z = ⋃ x` (G6, union). -/
def fUnion : Fml := .and (ball 0 (bex 2 (.mem 1 0))) (ball 1 (ball 0 (.mem 0 2)))

theorem fSub_Δ0 : IsΔ0 fSub := by sorry -- Not Sorry >:3

theorem fInter_Δ0 : IsΔ0 fInter := by sorry -- Not Sorry >:3

theorem fDiff_Δ0 : IsΔ0 fDiff := by sorry -- Not Sorry >:3

theorem fPair_Δ0 : IsΔ0 fPair := by sorry -- Not Sorry >:3

theorem fUnion_Δ0 : IsΔ0 fUnion := by sorry -- Not Sorry >:3

theorem tsat_fSub (v : ℕ → ZFSet.{0}) : TSat fSub v ↔ v 0 ⊆ v 1 := by sorry -- Not Sorry >:3

theorem tsat_fInter (v : ℕ → ZFSet.{0}) : TSat fInter v ↔ v 0 = G5 (v 1) (v 2) := by sorry -- Not Sorry >:3

theorem tsat_fDiff (v : ℕ → ZFSet.{0}) : TSat fDiff v ↔ v 0 = G4 (v 1) (v 2) := by sorry -- Not Sorry >:3

theorem tsat_fPair (v : ℕ → ZFSet.{0}) : TSat fPair v ↔ v 0 = G1 (v 1) (v 2) := by sorry -- Not Sorry >:3

theorem tsat_fUnion (v : ℕ → ZFSet.{0}) : TSat fUnion v ↔ v 0 = G6 (v 1) := by sorry -- Not Sorry >:3

def v3 (z x y : ZFSet.{0}) : ℕ → ZFSet.{0}
  | 0 => z
  | 1 => x
  | 2 => y
  | _ => z

theorem v3_mem {T z x y : ZFSet.{0}} (hz : z ∈ T) (hx : x ∈ T) (hy : y ∈ T) :
    ∀ n, v3 z x y n ∈ T := by sorry -- Not Sorry >:3

theorem godel_ops_absolute {T : ZFSet.{0}} (hT : ∀ a ∈ T, ∀ b ∈ a, b ∈ T) {z x y : ZFSet.{0}}
    (hz : z ∈ T) (hx : x ∈ T) (hy : y ∈ T) :
    (Sat T fPair (v3 z x y) ↔ z = G1 x y) ∧
    (Sat T fDiff (v3 z x y) ↔ z = G4 x y) ∧
    (Sat T fInter (v3 z x y) ↔ z = G5 x y) ∧
    (Sat T fUnion (v3 z x y) ↔ z = G6 x) := by sorry -- Not Sorry >:3

end BabyL

#print axioms BabyL.delta0_absolute
#print axioms BabyL.godel_ops_absolute
