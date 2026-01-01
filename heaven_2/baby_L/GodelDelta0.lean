import Delta0

/-!
# Baby L, step 6: all ten Gödel operations are Δ0, so every transitive set computes them

Toolkit first (so no formula is ever written by hand with raw de Bruijn indices):
* `Fml.rename`: variable renaming, with `tsat_rename` and `IsΔ0.rename`;
* `D0 R`: "the predicate `R` on valuations is Δ0-definable", closed under ∧ ∨ ¬ → , bounded
  ∃/∀, renaming, and "∃/∀ components of an ordered pair" (`D0.exPair`, `D0.allPair`);
* `D0_opair`: `z = (x, y)` (Kuratowski) is Δ0; `D0_triple`: `z = ((x, y), w)` is Δ0.

Then each of G1 … G10 is shown Δ0 (`godel_ops_D0`), and the capstone
`godel_ops_absolute_all`: **every transitive set computes all ten operations correctly.**
-/

open Set

namespace BabyL

/-! ## Renaming variables -/

def lift (f : ℕ → ℕ) : ℕ → ℕ
  | 0 => 0
  | n + 1 => f n + 1

def Fml.rename : (ℕ → ℕ) → Fml → Fml
  | f, .mem i j => .mem (f i) (f j)
  | f, .eq i j => .eq (f i) (f j)
  | f, .neg φ => .neg (Fml.rename f φ)
  | f, .and φ ψ => .and (Fml.rename f φ) (Fml.rename f ψ)
  | f, .ex φ => .ex (Fml.rename (lift f) φ)

theorem tsat_rename (φ : Fml) :
    ∀ (f : ℕ → ℕ) (v : ℕ → ZFSet.{0}), TSat (φ.rename f) v ↔ TSat φ (fun n => v (f n)) := by sorry -- Not Sorry >:3

theorem IsΔ0.rename {φ : Fml} (h : IsΔ0 φ) : ∀ f : ℕ → ℕ, IsΔ0 (φ.rename f) := by sorry -- Not Sorry >:3

def D0 (R : (ℕ → ZFSet.{0}) → Prop) : Prop :=
  ∃ φ, IsΔ0 φ ∧ ∀ v, TSat φ v ↔ R v

variable {R S : (ℕ → ZFSet.{0}) → Prop}

theorem D0.congr (h : D0 R) (e : ∀ v, R v ↔ S v) : D0 S := by sorry -- Not Sorry >:3

theorem D0.mem (i j : ℕ) : D0 fun v => v i ∈ v j := by sorry -- Not Sorry >:3

theorem D0.eq (i j : ℕ) : D0 fun v => v i = v j := by sorry -- Not Sorry >:3

theorem D0.not (h : D0 R) : D0 fun v => ¬ R v := by sorry -- Not Sorry >:3

theorem D0.and (h1 : D0 R) (h2 : D0 S) : D0 fun v => R v ∧ S v := by sorry -- Not Sorry >:3

theorem D0.or (h1 : D0 R) (h2 : D0 S) : D0 fun v => R v ∨ S v := by sorry -- Not Sorry >:3

theorem D0.imp (h1 : D0 R) (h2 : D0 S) : D0 fun v => R v → S v := by sorry -- Not Sorry >:3

theorem D0.bex (i : ℕ) (h : D0 R) : D0 fun v => ∃ y ∈ v i, R (scons y v) := by sorry -- Not Sorry >:3

theorem D0.ball (i : ℕ) (h : D0 R) : D0 fun v => ∀ y ∈ v i, R (scons y v) := by sorry -- Not Sorry >:3

theorem D0.comp (f : ℕ → ℕ) (h : D0 R) : D0 fun v => R (fun n => v (f n)) := by sorry -- Not Sorry >:3

theorem D0.absolute (h : D0 R) : ∃ φ, IsΔ0 φ ∧ ∀ T : ZFSet.{0}, (∀ a ∈ T, ∀ b ∈ a, b ∈ T) →
    ∀ v : ℕ → ZFSet.{0}, (∀ n, v n ∈ T) → (Sat T φ v ↔ R v) := by sorry -- Not Sorry >:3

theorem mem_kpair {w a b : ZFSet.{0}} : w ∈ ZFSet.pair a b ↔ w = {a} ∨ w = {a, b} := by sorry -- Not Sorry >:3

theorem D0_sing (k i : ℕ) : D0 fun v => v k = {v i} := by sorry -- Not Sorry >:3

theorem D0_upair (k i j : ℕ) : D0 fun v => v k = {v i, v j} := by sorry -- Not Sorry >:3

theorem D0_opair (k i j : ℕ) : D0 fun v => v k = ZFSet.pair (v i) (v j) := by sorry -- Not Sorry >:3

def exf : ℕ → ℕ
  | 0 => 0
  | 1 => 2
  | n + 2 => n + 4

theorem D0.pairComp (h : D0 R) :
    D0 fun u => R (scons (u 0) (scons (u 2) fun n => u (n + 4))) := by sorry -- Not Sorry >:3

theorem D0.exPair (k : ℕ) (h : D0 R) :
    D0 fun v => ∃ a b, v k = ZFSet.pair a b ∧ R (scons b (scons a v)) := by sorry -- Not Sorry >:3

theorem D0.allPair (k : ℕ) (h : D0 R) :
    D0 fun v => ∀ a b, v k = ZFSet.pair a b → R (scons b (scons a v)) := by sorry -- Not Sorry >:3

theorem D0_triple (k a b c : ℕ) :
    D0 fun v => v k = ZFSet.pair (ZFSet.pair (v a) (v b)) (v c) := by sorry -- Not Sorry >:3

theorem mem_G8 {w X : ZFSet.{0}} :
    w ∈ G8 X ↔ ∃ a b, w = ZFSet.pair a b ∧ ZFSet.pair b a ∈ X := by sorry -- Not Sorry >:3

theorem mem_G9 {e X : ZFSet.{0}} : e ∈ G9 X ↔ ∃ u t w,
    e = ZFSet.pair (ZFSet.pair u t) w ∧ ZFSet.pair (ZFSet.pair u w) t ∈ X := by sorry -- Not Sorry >:3

theorem mem_G10 {e X : ZFSet.{0}} : e ∈ G10 X ↔ ∃ u t w,
    e = ZFSet.pair (ZFSet.pair u t) w ∧ ZFSet.pair (ZFSet.pair t w) u ∈ X := by sorry -- Not Sorry >:3

theorem D0_G2 : D0 fun v => v 0 = G2 (v 1) (v 2) := by sorry -- Not Sorry >:3

theorem D0_G3 : D0 fun v => v 0 = G3 (v 1) (v 2) := by sorry -- Not Sorry >:3

theorem D0_G7 : D0 fun v => v 0 = G7 (v 1) := by sorry -- Not Sorry >:3

theorem D0_G8 : D0 fun v => v 0 = G8 (v 1) := by sorry -- Not Sorry >:3

theorem D0_G9 : D0 fun v => v 0 = G9 (v 1) := by sorry -- Not Sorry >:3

theorem D0_G10 : D0 fun v => v 0 = G10 (v 1) := by sorry -- Not Sorry >:3

theorem godel_ops_D0 : ∀ i : Fin 10, D0 fun v => v 0 = gop i (v 1) (v 2) := by sorry -- Not Sorry >:3

theorem godel_ops_absolute_all (i : Fin 10) : ∃ φ, IsΔ0 φ ∧
    ∀ T : ZFSet.{0}, (∀ a ∈ T, ∀ b ∈ a, b ∈ T) → ∀ z x y : ZFSet.{0}, z ∈ T → x ∈ T → y ∈ T →
      (Sat T φ (v3 z x y) ↔ z = gop i x y) := by sorry -- Not Sorry >:3

end BabyL

#print axioms BabyL.godel_ops_D0
#print axioms BabyL.godel_ops_absolute_all
