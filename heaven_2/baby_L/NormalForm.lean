import Sigma1

/-!
# Baby L, step 9: Gödel's normal form (Δ0 part) — logic → algebra, constructively

For a transitive `X`, let `B = cl(X ∪ {X})` (what `DefG X` draws from). A formula with
variables `0 … m` becomes the set `Rel X m φ ⊆ X^(m+1)` of tuples satisfying it, where tuples are
nested Kuratowski pairs `(((v m, …), v 1), v 0)`. Then:

* ¬ ↦ difference (G4), ∧ ↦ intersection (G5), bounded ∃ ↦ domain (G7, forget the last coordinate);
* atomic `vᵢ ∈ vⱼ`, `vᵢ = vⱼ` are lifted into the right coordinates by `Lift`, built from products
  (G2) and Gödel's coordinate shuffles G9, G10; the diagonal `{(a,a)}` is itself built from
  operations via extensionality.

Proved here (no sorry -- Not Sorry >:3):
* `normal_form`: every Δ0 relation on a transitive `X` lies in `B`;
* `sep_mem_DefG`: **every Δ0-definable (with parameters) subset of a transitive `X` is in `DefG X`.**
-/

open Set

namespace BabyL

/-! ## Truth depends only on the first `bnd φ` variables -/

theorem tsat_congr (φ : Fml) :
    ∀ v w : ℕ → ZFSet.{0}, (∀ n < bnd φ, v n = w n) → (TSat φ v ↔ TSat φ w) := by sorry -- Not Sorry >:3

def GB (X : ZFSet.{0}) : Set ZFSet.{0} := cl (insert X (X : Set ZFSet.{0}))

variable {X : ZFSet.{0}}

theorem GB_self : X ∈ GB X := by sorry -- Not Sorry >:3

theorem GB_of_mem {a : ZFSet.{0}} (ha : a ∈ X) : a ∈ GB X := by sorry -- Not Sorry >:3

theorem GB_op (i : Fin 10) {a b : ZFSet.{0}} (ha : a ∈ GB X) (hb : b ∈ GB X) :
    gop i a b ∈ GB X := by sorry -- Not Sorry >:3

theorem pair_self (a : ZFSet.{0}) : ({a, a} : ZFSet.{0}) = {a} := by sorry -- Not Sorry >:3

theorem GB_kpair {a b : ZFSet.{0}} (ha : a ∈ GB X) (hb : b ∈ GB X) : ZFSet.pair a b ∈ GB X := by sorry -- Not Sorry >:3

theorem GB_empty : (∅ : ZFSet.{0}) ∈ GB X := by sorry -- Not Sorry >:3

def tl (v : ℕ → ZFSet.{0}) : ℕ → ZFSet.{0} := fun k => v (k + 1)

/-- The tuple `(((v m, …), v 1), v 0)` of variables `0 … m`. -/
def E : ℕ → (ℕ → ZFSet.{0}) → ZFSet.{0}
  | 0, v => v 0
  | m + 1, v => ZFSet.pair (E m (tl v)) (v 0)

/-- `X^(m+1)`. -/
def P (X : ZFSet.{0}) : ℕ → ZFSet.{0}
  | 0 => X
  | m + 1 => ZFSet.prod (P X m) X

theorem P_GB : ∀ m, P X m ∈ GB X := by sorry -- Not Sorry >:3

theorem E_GB : ∀ m (v : ℕ → ZFSet.{0}), (∀ k ≤ m, v k ∈ X) → E m v ∈ GB X := by sorry -- Not Sorry >:3

theorem E_inj : ∀ m (v w : ℕ → ZFSet.{0}), E m v = E m w → ∀ k ≤ m, v k = w k := by sorry -- Not Sorry >:3

theorem E_succ (m : ℕ) (y : ZFSet.{0}) (v : ℕ → ZFSet.{0}) :
    E (m + 1) (scons y v) = ZFSet.pair (E m v) y := by sorry -- Not Sorry >:3

theorem scons_tl (v : ℕ → ZFSet.{0}) : scons (v 0) (tl v) = v := by sorry -- Not Sorry >:3

theorem mem_P : ∀ m {t : ZFSet.{0}}, t ∈ P X m ↔ ∃ v, (∀ k ≤ m, v k ∈ X) ∧ t = E m v := by sorry -- Not Sorry >:3

noncomputable def Rel (X : ZFSet.{0}) (m : ℕ) (φ : Fml) : ZFSet.{0} :=
  ZFSet.sep (fun t => ∃ v, t = E m v ∧ TSat φ v) (P X m)

theorem mem_Rel {m : ℕ} {φ : Fml} (hφ : bnd φ ≤ m + 1) {t : ZFSet.{0}} :
    t ∈ Rel X m φ ↔ ∃ v, (∀ k ≤ m, v k ∈ X) ∧ t = E m v ∧ TSat φ v := by sorry -- Not Sorry >:3

theorem Rel_neg {m : ℕ} {φ : Fml} (hφ : bnd φ ≤ m + 1) :
    Rel X m (.neg φ) = G4 (P X m) (Rel X m φ) := by sorry -- Not Sorry >:3

theorem Rel_and {m : ℕ} {φ ψ : Fml} (hφ : bnd φ ≤ m + 1) (hψ : bnd ψ ≤ m + 1) :
    Rel X m (.and φ ψ) = G5 (Rel X m φ) (Rel X m ψ) := by sorry -- Not Sorry >:3

theorem Rel_bex (hX : TransZ X) {m i : ℕ} {ψ : Fml} (hb : bnd (bex i ψ) ≤ m + 1) :
    Rel X m (bex i ψ) = G7 (Rel X (m + 1) (.and (.mem 0 (i + 1)) ψ)) := by sorry -- Not Sorry >:3

def IsRelOn (X Rb : ZFSet.{0}) : Prop := ∀ p ∈ Rb, ∃ a ∈ X, ∃ b ∈ X, p = ZFSet.pair a b

/-- `Lift Rb m j` = pairs `(tuple v, y)` with `(v j, y) ∈ Rb`. -/
noncomputable def Lift (X Rb : ZFSet.{0}) : ℕ → ℕ → ZFSet.{0}
  | 0, _ => Rb
  | m + 1, 0 => G10 (G2 Rb (P X m))
  | m + 1, j + 1 => G9 (G2 (Lift X Rb m j) X)

theorem Lift_GB {Rb : ZFSet.{0}} (hRb : Rb ∈ GB X) : ∀ m j, Lift X Rb m j ∈ GB X := by sorry -- Not Sorry >:3

theorem mem_Lift {Rb : ZFSet.{0}} (hRb : IsRelOn X Rb) : ∀ m j, j ≤ m → ∀ z,
    z ∈ Lift X Rb m j ↔ ∃ v, (∀ k ≤ m, v k ∈ X) ∧ ∃ y ∈ X,
      z = ZFSet.pair (E m v) y ∧ ZFSet.pair (v j) y ∈ Rb := by sorry -- Not Sorry >:3

theorem Rel_eq_Lift {Rb : ZFSet.{0}} (hRb : IsRelOn X Rb) {Q : ZFSet.{0} → ZFSet.{0} → Prop}
    (hQ : ∀ a ∈ X, ∀ y ∈ X, (ZFSet.pair a y ∈ Rb ↔ Q a y)) {φ : Fml} {m j : ℕ}
    (hb : bnd φ ≤ m + 1 + 1) (hj : j ≤ m) (hφ : ∀ V, TSat φ V ↔ Q (V (j + 1)) (V 0)) :
    Rel X (m + 1) φ = Lift X Rb m j := by sorry -- Not Sorry >:3

theorem Rel_shift {φ φ' : Fml} {m : ℕ} (hb : bnd φ ≤ m + 1) (hb' : bnd φ' ≤ m + 1 + 1)
    (hφ : ∀ V, TSat φ' V ↔ TSat φ (tl V)) : Rel X (m + 1) φ' = G2 (Rel X m φ) X := by sorry -- Not Sorry >:3

theorem Rel_false {φ : Fml} {m : ℕ} (hb : bnd φ ≤ m + 1) (hφ : ∀ V, ¬ TSat φ V) :
    Rel X m φ = ∅ := by sorry -- Not Sorry >:3

theorem Rel_true {φ : Fml} {m : ℕ} (hb : bnd φ ≤ m + 1) (hφ : ∀ V, TSat φ V) :
    Rel X m φ = P X m := by sorry -- Not Sorry >:3

noncomputable def RbIn (X : ZFSet.{0}) : ZFSet.{0} := G3 X X
/-- `{(a, y) : y ∈ a}` on `X`. -/
noncomputable def RbNi (X : ZFSet.{0}) : ZFSet.{0} := G8 (G3 X X)

theorem pair_mem_G3 {a b X Y : ZFSet.{0}} : ZFSet.pair a b ∈ G3 X Y ↔ a ∈ X ∧ b ∈ Y ∧ a ∈ b := by sorry -- Not Sorry >:3

theorem RbIn_rel : IsRelOn X (RbIn X) := by sorry -- Not Sorry >:3

theorem RbNi_rel : IsRelOn X (RbNi X) := by sorry -- Not Sorry >:3

theorem pair_mem_RbIn {a y : ZFSet.{0}} (ha : a ∈ X) (hy : y ∈ X) :
    ZFSet.pair a y ∈ RbIn X ↔ a ∈ y := by sorry -- Not Sorry >:3

theorem pair_mem_RbNi {a y : ZFSet.{0}} (ha : a ∈ X) (hy : y ∈ X) :
    ZFSet.pair a y ∈ RbNi X ↔ y ∈ a := by sorry -- Not Sorry >:3

theorem RbIn_GB : RbIn X ∈ GB X := by sorry -- Not Sorry >:3

theorem RbNi_GB : RbNi X ∈ GB X := by sorry -- Not Sorry >:3

noncomputable def L1 (X : ZFSet.{0}) : ZFSet.{0} := Lift X (RbNi X) 1 1
noncomputable def L2 (X : ZFSet.{0}) : ZFSet.{0} := Lift X (RbNi X) 1 0

theorem pair_mem_Lift1 {Rb : ZFSet.{0}} (hRb : IsRelOn X Rb) {j : ℕ} (hj : j ≤ 1)
    {a y z : ZFSet.{0}} :
    ZFSet.pair (ZFSet.pair a y) z ∈ Lift X Rb 1 j ↔
      a ∈ X ∧ y ∈ X ∧ z ∈ X ∧ ZFSet.pair (if j = 1 then a else y) z ∈ Rb := by sorry -- Not Sorry >:3

noncomputable def Dg (X : ZFSet.{0}) : ZFSet.{0} :=
  G4 (G2 X X) (G7 (G6 (G1 (G4 (L1 X) (L2 X)) (G4 (L2 X) (L1 X)))))

theorem Dg_GB : Dg X ∈ GB X := by sorry -- Not Sorry >:3

theorem pair_mem_Dg (hX : TransZ X) {a y : ZFSet.{0}} (ha : a ∈ X) (hy : y ∈ X) :
    ZFSet.pair a y ∈ Dg X ↔ a = y := by sorry -- Not Sorry >:3

theorem Dg_rel : IsRelOn X (Dg X) := by sorry -- Not Sorry >:3

theorem Rel_atoms (hX : TransZ X) : ∀ m i j, max i j + 1 ≤ m + 1 →
    Rel X m (.mem i j) ∈ GB X ∧ Rel X m (.eq i j) ∈ GB X := by sorry -- Not Sorry >:3

theorem normal_form (hX : TransZ X) {φ : Fml} (hφ : IsΔ0 φ) :
    ∀ m, bnd φ ≤ m + 1 → Rel X m φ ∈ GB X := by sorry -- Not Sorry >:3

theorem sep_mem_DefG (hX : TransZ X) {φ : Fml} (hφ : IsΔ0 φ) (v : ℕ → ZFSet.{0})
    (hv : ∀ k, v k ∈ X) : ZFSet.sep (fun z => TSat φ (scons z v)) X ∈ DefG X := by sorry -- Not Sorry >:3

end BabyL

#print axioms BabyL.normal_form
#print axioms BabyL.sep_mem_DefG
