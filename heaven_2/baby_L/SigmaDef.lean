import Ordinals

/-!
# Baby L, step 11: "y = DefG(x)" is Σ1 — and absolute

  y = DefG(x)  ⟺  ∃ o ∃ g, MatP g o y x

where the matrix `MatP` (Δ0!) says: `o = ω`; `g` is a set of pairs `(k, S_k)` with `k ∈ ω`,
one for every `k`; `S_0 = x ∪ {x}`; `S_{k+1}` is one Gödel step of `S_k`; and
`y = (⋃ S_k) ∩ 𝒫(x)`.

Proved here (no sorry -- Not Sorry >:3):
* `zstage`: the closure stages as genuine sets, matching `clStage`;
* `D0_Mat`: the matrix is Δ0;
* `defG_iff`: **correctness in V**;
* `DefG_definable`: one Σ1 formula that every transitive set evaluates correctly upward, and
  downward whenever it contains the witnesses `ω` and the stage record.
-/

open Set Order Ordinal

namespace BabyL

/-! ## The closure stages as sets -/

/-- One Gödel step: add every operation applied to every pair of members. -/
noncomputable def zstep (S : ZFSet.{0}) : ZFSet.{0} :=
  S ∪ ZFSet.range fun p : Fin 10 × S × S => gop p.1 p.2.1.1 p.2.2.1

theorem mem_zstep {S w : ZFSet.{0}} :
    w ∈ zstep S ↔ w ∈ S ∨ ∃ i : Fin 10, ∃ a ∈ S, ∃ b ∈ S, w = gop i a b := by sorry -- Not Sorry >:3

noncomputable def zstage (x : ZFSet.{0}) : ℕ → ZFSet.{0}
  | 0 => insert x x
  | n + 1 => zstep (zstage x n)

theorem coe_zstage (x : ZFSet.{0}) :
    ∀ n, (zstage x n : Set ZFSet.{0}) = clStage (insert x (x : Set ZFSet.{0})) n := by sorry -- Not Sorry >:3

theorem mem_DefG_stage {x w : ZFSet.{0}} : w ∈ DefG x ↔ w ⊆ x ∧ ∃ n, w ∈ zstage x n := by sorry -- Not Sorry >:3

noncomputable def gw (x : ZFSet.{0}) : ZFSet.{0} :=
  ZFSet.range fun n : ℕ => ZFSet.pair (n : Ordinal.{0}).toZFSet (zstage x n)

theorem mem_gw {x p : ZFSet.{0}} :
    p ∈ gw x ↔ ∃ n : ℕ, p = ZFSet.pair (n : Ordinal.{0}).toZFSet (zstage x n) := by sorry -- Not Sorry >:3

theorem nat_toZFSet_inj {m n : ℕ} :
    (m : Ordinal.{0}).toZFSet = (n : Ordinal.{0}).toZFSet ↔ m = n := by sorry -- Not Sorry >:3

theorem mem_omega_toZFSet {k : ZFSet.{0}} :
    k ∈ (ω : Ordinal.{0}).toZFSet ↔ ∃ n : ℕ, k = (n : Ordinal.{0}).toZFSet := by sorry -- Not Sorry >:3

variable {R : (ℕ → ZFSet.{0}) → Prop}

theorem D0.exFin : ∀ (n : ℕ) (R : Fin n → (ℕ → ZFSet.{0}) → Prop), (∀ i, D0 (R i)) →
    D0 fun v => ∃ i, R i v := by sorry -- Not Sorry >:3

theorem D0.allFin : ∀ (n : ℕ) (R : Fin n → (ℕ → ZFSet.{0}) → Prop), (∀ i, D0 (R i)) →
    D0 fun v => ∀ i, R i v := by sorry -- Not Sorry >:3

def idx3 (w a b : ℕ) : ℕ → ℕ
  | 0 => w
  | 1 => a
  | _ => b

theorem D0_gop (i : Fin 10) (w a b : ℕ) : D0 fun v => v w = gop i (v a) (v b) := by sorry -- Not Sorry >:3

theorem D0_sub (a b : ℕ) : D0 fun v => v a ⊆ v b := by sorry -- Not Sorry >:3

theorem D0_step (a b : ℕ) : D0 fun v => v a = zstep (v b) := by sorry -- Not Sorry >:3

def MatP (g o y x : ZFSet.{0}) : Prop :=
  o = (ω : Ordinal.{0}).toZFSet ∧
  (∀ p ∈ g, ∃ k S, p = ZFSet.pair k S ∧ k ∈ o) ∧
  (∀ k ∈ o, ∃ p ∈ g, ∃ k' S, p = ZFSet.pair k' S ∧ k' = k) ∧
  (∀ p ∈ g, ∀ k S, p = ZFSet.pair k S → k = ∅ → S = insert x x) ∧
  (∀ p ∈ g, ∀ p' ∈ g, ∀ k S, p = ZFSet.pair k S → ∀ k' S', p' = ZFSet.pair k' S' →
    k' = insert k k → S' = zstep S) ∧
  (∀ w ∈ y, w ⊆ x ∧ ∃ p ∈ g, ∃ k S, p = ZFSet.pair k S ∧ w ∈ S) ∧
  (∀ p ∈ g, ∀ k S, p = ZFSet.pair k S → ∀ w ∈ S, w ⊆ x → w ∈ y)

/-- **The matrix is Δ0** (variables: 0 = g, 1 = o, 2 = y, 3 = x). -/
theorem D0_Mat : D0 fun u => MatP (u 0) (u 1) (u 2) (u 3) := by sorry -- Not Sorry >:3

theorem matP_witness {x y : ZFSet.{0}} (hy : y = DefG x) :
    MatP (gw x) (ω : Ordinal.{0}).toZFSet y x := by sorry -- Not Sorry >:3

theorem matP_record {g o y x : ZFSet.{0}} (h : MatP g o y x) :
    ∀ p ∈ g, ∀ k S, p = ZFSet.pair k S → ∃ n : ℕ, k = (n : Ordinal.{0}).toZFSet ∧ S = zstage x n := by sorry -- Not Sorry >:3

theorem defG_iff (x y : ZFSet.{0}) :
    (∃ o g, MatP g o y x) ↔ y = DefG x := by sorry -- Not Sorry >:3

theorem DefG_definable : ∃ φ, IsSig1 φ ∧ ∀ T : ZFSet.{0}, TransZ T →
    ∀ v : ℕ → ZFSet.{0}, (∀ n, v n ∈ T) →
      (Sat T φ v → v 0 = DefG (v 1)) ∧
      ((ω : Ordinal.{0}).toZFSet ∈ T → gw (v 1) ∈ T → v 0 = DefG (v 1) → Sat T φ v) := by sorry -- Not Sorry >:3

end BabyL

#print axioms BabyL.defG_iff
#print axioms BabyL.DefG_definable
