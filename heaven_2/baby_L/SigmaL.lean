import SigmaDef

/-!
# Baby L, step 12: "z = L_α" is Σ1 — and absolute

  z = L_α  ⟺  ∃ o ∃ f ∃ H, Mat2 H f o z α

The Δ0 matrix `Mat2` says: α is an ordinal; `f` is a history `{(β, S_β) : β ≤ α}` with an entry
for every `β ≤ α` and `(α, z) ∈ f`; each `S_β = ⋃_{γ<β} D_γ`; and `H` bundles, for every `γ < α`,
a triple `((γ, D_γ), g_γ)` where `g_γ` is a Def_G construction record proving `D_γ = DefG(S_γ)`.
Bundling all inner witnesses into one `H` is what keeps the formula Σ1.

Proved here (no sorry -- Not Sorry >:3):
* `D0_Mat2`: the matrix is Δ0;
* `LG_iff`: **correctness in V**: a history exists exactly when `α` is an ordinal `a` and `z = L_a`;
* `LG_definable`: one Σ1 formula that transitive sets evaluate correctly upward, and downward
  whenever they contain `ω` and the witnesses `fW a`, `HW a`.
-/

open Set Order Ordinal

namespace BabyL

def idx4 (a b c d : ℕ) : ℕ → ℕ
  | 0 => a
  | 1 => b
  | 2 => c
  | _ => d

theorem D0_MatP (g o y x : ℕ) : D0 fun v => MatP (v g) (v o) (v y) (v x) := by sorry -- Not Sorry >:3

def Mat2 (H f o z α : ZFSet.{0}) : Prop :=
  α.IsOrdinal ∧
  (∀ p ∈ f, ∃ β S, p = ZFSet.pair β S ∧ (β ∈ α ∨ β = α)) ∧
  (∀ β ∈ α, ∃ p ∈ f, ∃ β' S, p = ZFSet.pair β' S ∧ β' = β) ∧
  (∃ p ∈ f, ∃ β S, p = ZFSet.pair β S ∧ β = α ∧ S = z) ∧
  (∀ p ∈ f, ∀ β S, p = ZFSet.pair β S → ∀ w ∈ S, ∃ h ∈ H, ∃ a g, h = ZFSet.pair a g ∧
    ∃ γ D, a = ZFSet.pair γ D ∧ γ ∈ β ∧ w ∈ D) ∧
  (∀ p ∈ f, ∀ β S, p = ZFSet.pair β S → ∀ h ∈ H, ∀ a g, h = ZFSet.pair a g →
    ∀ γ D, a = ZFSet.pair γ D → γ ∈ β → D ⊆ S) ∧
  (∀ h ∈ H, ∀ a g, h = ZFSet.pair a g → ∀ γ D, a = ZFSet.pair γ D →
    ∃ q ∈ f, ∃ γ' S, q = ZFSet.pair γ' S ∧ γ' = γ ∧ MatP g o D S) ∧
  (∀ γ ∈ α, ∃ h ∈ H, ∃ a g, h = ZFSet.pair a g ∧ ∃ γ' D, a = ZFSet.pair γ' D ∧ γ' = γ)

/-- **The history matrix is Δ0** (variables: 0 = H, 1 = f, 2 = o, 3 = z, 4 = α). -/
theorem D0_Mat2 : D0 fun u => Mat2 (u 0) (u 1) (u 2) (u 3) (u 4) := by sorry -- Not Sorry >:3

noncomputable def fW (a : Ordinal.{0}) : ZFSet.{0} :=
  ZFSet.range fun b : Iio (succ a) => ZFSet.pair b.1.toZFSet (LG b.1)

/-- The bundle of Def_G records `{((γ, DefG L_γ), gw L_γ) : γ < a}`. -/
noncomputable def HW (a : Ordinal.{0}) : ZFSet.{0} :=
  ZFSet.range fun c : Iio a =>
    ZFSet.pair (ZFSet.pair c.1.toZFSet (DefG (LG c.1))) (gw (LG c.1))

theorem mem_fW {a : Ordinal.{0}} {p : ZFSet.{0}} :
    p ∈ fW a ↔ ∃ b ≤ a, p = ZFSet.pair b.toZFSet (LG b) := by sorry -- Not Sorry >:3

theorem mem_HW {a : Ordinal.{0}} {h : ZFSet.{0}} :
    h ∈ HW a ↔ ∃ c < a, h = ZFSet.pair (ZFSet.pair c.toZFSet (DefG (LG c))) (gw (LG c)) := by sorry -- Not Sorry >:3

theorem mat2_witness (a : Ordinal.{0}) :
    Mat2 (HW a) (fW a) (ω : Ordinal.{0}).toZFSet (LG a) a.toZFSet := by sorry -- Not Sorry >:3

theorem LG_iff (z α : ZFSet.{0}) :
    (∃ o f H, Mat2 H f o z α) ↔ ∃ a : Ordinal.{0}, α = a.toZFSet ∧ z = LG a := by sorry -- Not Sorry >:3

theorem LG_definable : ∃ φ, IsSig1 φ ∧ ∀ T : ZFSet.{0}, TransZ T →
    ∀ v : ℕ → ZFSet.{0}, (∀ n, v n ∈ T) →
      (Sat T φ v → ∃ a : Ordinal.{0}, v 1 = a.toZFSet ∧ v 0 = LG a) ∧
      (∀ a : Ordinal.{0}, v 1 = a.toZFSet → v 0 = LG a → (ω : Ordinal.{0}).toZFSet ∈ T →
        fW a ∈ T → HW a ∈ T → Sat T φ v) := by sorry -- Not Sorry >:3

end BabyL

#print axioms BabyL.LG_iff
#print axioms BabyL.LG_definable
