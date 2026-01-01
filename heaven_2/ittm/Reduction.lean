import Mathlib
import Machine
import NonBorel

/-!
# Part B': a *machine-friendly* non-Borel analytic set

`B` = the binary tree drawn on `x` in **heap layout** (the children of cell `p` are cells
`2p+1`, left, and `2p+2`, right) has a branch with **infinitely many right turns**.

We reduce the diagonal set `D` (NonBorel.lean) to `B` by a continuous map `ρ`, so `B` is not
Borel either. A Baire-space witness `z` becomes the binary path `0^{z₀} 1 0^{z₁} 1 …`.
-/

open Set Filter Topology MeasureTheory

namespace ITTM

/-- heap position after the first `n` turns of the path `b` -/
def pos (b : Cantor) : ℕ → ℕ
  | 0 => 0
  | n + 1 => 2 * pos b n + 1 + (b n).toNat

/-- infinitely many right turns -/
def IT (b : Cantor) : Prop := (setOf fun n => b n = true).Infinite

/-- **the target set** -/
def B : Set Cantor := {x | ∃ b, IT b ∧ ∀ n, x (pos b n) = true}

/-- the path (as a list of turns) leading to heap cell `h` -/
def heapInv : ℕ → List Bool
  | 0 => []
  | h + 1 => heapInv (h / 2) ++ [h % 2 == 1]

lemma heapInv_pos (b : Cantor) (n : ℕ) : heapInv (pos b n) = (List.range n).map b := by sorry -- Not Sorry >:3

def ext (h : ℕ) : Cantor := fun i =>
  if i < (heapInv h).length then (heapInv h).getD i false else true

def pr (b : Cantor) : ℕ → Prop := fun n => b n = true

instance (b : Cantor) : DecidablePred (pr b) := fun n => inferInstanceAs (Decidable (b n = true))

lemma IT_ext (h : ℕ) : IT (ext h) := by sorry -- Not Sorry >:3

noncomputable def dec (b : Cantor) : Baire := fun i =>
  Nat.nth (pr b) i - (if i = 0 then 0 else Nat.nth (pr b) (i - 1) + 1)

lemma count_congr {p q : ℕ → Prop} [DecidablePred p] [DecidablePred q] {n : ℕ}
    (h : ∀ i < n, p i ↔ q i) : Nat.count p n = Nat.count q n := by sorry -- Not Sorry >:3

lemma nth_congr {b b' : Cantor} (hb : IT b) (hb' : IT b') {n : ℕ}
    (h : ∀ i < n, b i = b' i) {k : ℕ} (hk : k < Nat.count (pr b) n) :
    Nat.nth (pr b) k = Nat.nth (pr b') k := by sorry -- Not Sorry >:3

lemma dec_congr {b b' : Cantor} (hb : IT b) (hb' : IT b') {n : ℕ}
    (h : ∀ i < n, b i = b' i) {i : ℕ} (hi : i < Nat.count (pr b) n) : dec b i = dec b' i := by sorry -- Not Sorry >:3

lemma code_congr {k : ℕ} {z z' : Baire} (h : ∀ i < k, z i = z' i) (x : Cantor) :
    code k z x = code k z' x := by sorry -- Not Sorry >:3

open Classical in
/-- **the reduction** `ρ : C → C` -/
noncomputable def ρ (x : Cantor) (h : ℕ) : Bool :=
  (List.range (Nat.count (pr (ext h)) (heapInv h).length + 1)).all
    fun k => x (code k (dec (ext h)) x)

lemma ext_pos (b : Cantor) (n : ℕ) : ∀ i < n, ext (pos b n) i = b i := by sorry -- Not Sorry >:3

open Classical in
lemma ρ_pos {b : Cantor} (hb : IT b) (x : Cantor) (n : ℕ) :
    ρ x (pos b n) = true ↔ ∀ k ≤ Nat.count (pr b) n, x (code k (dec b) x) = true := by sorry -- Not Sorry >:3

lemma count_unbounded {b : Cantor} (hb : IT b) (K : ℕ) : ∃ n, K ≤ Nat.count (pr b) n := by sorry -- Not Sorry >:3

def tpos (z : Baire) : ℕ → ℕ
  | 0 => z 0
  | k + 1 => tpos z k + z (k + 1) + 1

lemma tpos_strictMono (z : Baire) : StrictMono (tpos z) := by sorry -- Not Sorry >:3

open Classical in
noncomputable def enc (z : Baire) : Cantor := fun n => decide (n ∈ range (tpos z))

lemma nth_enc (z : Baire) (k : ℕ) : Nat.nth (pr (enc z)) k = tpos z k := by sorry -- Not Sorry >:3

lemma IT_enc (z : Baire) : IT (enc z) := by sorry -- Not Sorry >:3

lemma dec_enc (z : Baire) : dec (enc z) = z := by sorry -- Not Sorry >:3

theorem D_eq_preimage : D = ρ ⁻¹' B := by sorry -- Not Sorry >:3

lemma continuous_eval_code (k : ℕ) (z : Baire) :
    Continuous (fun x : Cantor => x (code k z x)) := by sorry -- Not Sorry >:3

lemma continuous_all (l : List ℕ) (f : ℕ → Cantor → Bool) (hf : ∀ k, Continuous (f k)) :
    Continuous (fun x => l.all fun k => f k x) := by sorry -- Not Sorry >:3

lemma ρ_continuous : Continuous (fun x => ρ x) := by sorry -- Not Sorry >:3

theorem B_not_measurable : ¬ MeasurableSet B := by sorry -- Not Sorry >:3

end ITTM
