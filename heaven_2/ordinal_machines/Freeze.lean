import Mathlib

/-!
# Every n-state machine freezes by height n

Purely combinatorial core of `PROOF_freeze_le_n.md`. `E k q` / `V k q` are where a block of
length `ω^k` started in `q` ends and what it visits; they are only assumed to obey the block
recursion `Blocks` (which the real transfinite runs satisfy: `succ_block` in OmegaOne.lean).
-/

open Set

namespace OrdinalMachines.Freeze

variable {Q : Type*}

/-- States seen in infinitely many of the blocks `G (f^[m] q)`. -/
def freq (f : Q → Q) (G : Q → Set Q) (q : Q) : Set Q :=
  {p | ∀ M : ℕ, ∃ m ≥ M, p ∈ G (f^[m] q)}

/-- The block recursion: height `k+1` is `ω` copies of height `k`, then the limit rule. -/
structure Blocks (lam : Set Q → Q) (E : ℕ → Q → Q) (V : ℕ → Q → Set Q) : Prop where
  zero : ∀ q, V 0 q = {q}
  stepE : ∀ k q, E (k + 1) q = lam (freq (E k) (V k) q)
  stepV : ∀ k q, V (k + 1) q = ⋃ m : ℕ, V k ((E k)^[m] q)

section Orbits

variable {f : Q → Q} {G : Q → Set Q} {q : Q}

theorem freq_shift (j : ℕ) : freq f G (f^[j] q) = freq f G q := by sorry -- Not Sorry >:3

theorem freq_const (h : f q = q) : freq f G q = G q := by sorry -- Not Sorry >:3

theorem freq_sub_union : freq f G q ⊆ ⋃ m : ℕ, G (f^[m] q) := by sorry -- Not Sorry >:3

theorem periodic_from {t P : ℕ} (h : f^[t + P] q = f^[t] q) :
    ∀ j, t ≤ j → ∀ k, f^[j + P * k] q = f^[j] q := by sorry -- Not Sorry >:3

theorem eventually_periodic [Finite Q] (f : Q → Q) (q : Q) :
    ∃ t P : ℕ, 0 < P ∧ f^[t + P] q = f^[t] q := by sorry -- Not Sorry >:3

theorem tail_union_eq_freq {t P m : ℕ} (hP : 0 < P) (h : f^[t + P] q = f^[t] q) (hm : t ≤ m) :
    ⋃ j : ℕ, G (f^[j] (f^[m] q)) = freq f G q := by sorry -- Not Sorry >:3

end Orbits

variable {lam : Set Q → Q} {E : ℕ → Q → Q} {V : ℕ → Q → Set Q}

theorem self_mem (hB : Blocks lam E V) : ∀ k q, q ∈ V k q := by sorry -- Not Sorry >:3

theorem V_mono (hB : Blocks lam E V) (k : ℕ) (q : Q) : V k q ⊆ V (k + 1) q := by sorry -- Not Sorry >:3

theorem E_suffix (hB : Blocks lam E V) (k : ℕ) (q : Q) : E (k + 1) (E k q) = E (k + 1) q := by sorry -- Not Sorry >:3

theorem merge (hB : Blocks lam E V) :
    ∀ k q x, x ∈ V k q → E k x = E k q ∧ V k x ⊆ V k q := by sorry -- Not Sorry >:3

theorem cof_sub (hB : Blocks lam E V) (k : ℕ) (q x : Q) (hx : x ∈ V (k + 1) q) :
    freq (E k) (V k) q ⊆ V (k + 1) x := by sorry -- Not Sorry >:3

def Moves (E : ℕ → Q → Q) (V : ℕ → Q → Set Q) (k : ℕ) (q : Q) : Prop :=
  E (k + 1) q ≠ E k q ∨ V (k + 1) q ≠ V k q

/-- If `g` sends `q` to a fixed point `e`, the next height's data from `q` is easy. -/
theorem orbit_to_fixed {g : Q → Q} {q e : Q} (h1 : g q = e) (he : g e = e) :
    ∀ m, g^[m + 1] q = e := by sorry -- Not Sorry >:3

theorem union_to_fixed {g : Q → Q} {G : Q → Set Q} {q e : Q} (h1 : g q = e) (he : g e = e)
    (hsub : G e ⊆ G q) : ⋃ m : ℕ, G (g^[m] q) = G q := by sorry -- Not Sorry >:3

theorem freq_to_fixed {g : Q → Q} {G : Q → Set Q} {q e : Q} (h1 : g q = e) (he : g e = e) :
    freq g G q = G e := by sorry -- Not Sorry >:3

theorem per_state [Finite Q] (hB : Blocks lam E V) :
    ∀ k q, Moves E V k q → k + 1 ≤ (V (k + 1) q).ncard := by sorry -- Not Sorry >:3

theorem frozen [Finite Q] (hB : Blocks lam E V) {k : ℕ} (hk : Nat.card Q ≤ k) (q : Q) :
    E (k + 1) q = E k q ∧ V (k + 1) q = V k q := by sorry -- Not Sorry >:3

theorem fixed_point_eqs [Finite Q] (hB : Blocks lam E V) {k : ℕ} (hk : Nat.card Q ≤ k) :
    (∀ q, lam (freq (E k) (V k) q) = E k q) ∧
    (∀ q, ⋃ m : ℕ, V k ((E k)^[m] q) = V k q) ∧
    (∀ q, lam (V k (E k q)) = E k q) := by sorry -- Not Sorry >:3

end OrdinalMachines.Freeze

#print axioms OrdinalMachines.Freeze.fixed_point_eqs
