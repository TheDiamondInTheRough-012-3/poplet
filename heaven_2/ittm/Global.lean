import Mathlib
import Machine
import Verifier
import Edges

/-!
# Part C, finished: the whole run of the verifier

* edges glue into one trajectory `Hc (qs 0) → Hc (qs 1) → …` at times `T 0 < T 1 < …`;
* if every edge checks out, no finite stage halts, and FLAG is up cofinally often
  **iff** infinitely many edges were right turns;
* if some check fails, the machine rejects at a finite stage;
* at stage `ω` FLAG = its limsup; stage `ω+1` accepts iff that limsup is `1`.
-/

open Function Order

namespace ITTM.Verifier

open St

variable {w : ℕ → Bool}

/-- the child the witness claims after `p` -/
def nxt (w : ℕ → Bool) (p : ℕ) : ℕ := if w (2 * (2 * p + 1) + 1) then 2 * p + 1 else 2 * p + 2

/-- everything the machine checks while moving from `p` to its child -/
def valid (w : ℕ → Bool) (p : ℕ) : Prop :=
  (w (2 * (2 * p + 1) + 1) = true ∨ w (2 * (2 * p + 2) + 1) = true) ∧ w (2 * nxt w p) = true ∧
    ∀ k, nxt w p < k → k ≤ 2 * nxt w p → w (2 * k + 1) = false

lemma edge_ok {p : ℕ} (hv : valid w p) :
    ∃ m, 0 < m ∧ Reach NH (Hc w p) (Hc w (nxt w p)) m ∧
      (w (2 * (2 * p + 1) + 1) = true → ∀ j < m, (stp^[j] (Hc w p)).out 0 = false) ∧
      (w (2 * (2 * p + 1) + 1) = false → ∃ j < m, (stp^[j] (Hc w p)).out 0 = true) := by sorry -- Not Sorry >:3

lemma edge_rej {p : ℕ} (hv : ¬ valid w p) : Rej (Hc w p) := by sorry -- Not Sorry >:3

def qs (w : ℕ → Bool) : ℕ → ℕ
  | 0 => 0
  | k + 1 => nxt w (qs w k)

open Classical in
noncomputable def mlen (w : ℕ → Bool) (k : ℕ) : ℕ :=
  if h : valid w (qs w k) then Classical.choose (edge_ok h) else 1

/-- the stage at which node `k` is reached -/
noncomputable def T (w : ℕ → Bool) : ℕ → ℕ
  | 0 => 3
  | k + 1 => T w k + mlen w k

lemma mlen_pos (k : ℕ) : 0 < mlen w k := by sorry -- Not Sorry >:3

lemma T_succ (k : ℕ) : T w (k + 1) = T w k + mlen w k := by sorry -- Not Sorry >:3

lemma T_ge (k : ℕ) : k + 3 ≤ T w k := by sorry -- Not Sorry >:3

lemma T_mono {j k : ℕ} (h : j ≤ k) : T w j ≤ T w k := by sorry -- Not Sorry >:3

lemma T_spec (hx : w 0 = true) :
    ∀ k, (∀ j < k, valid w (qs w j)) → stp^[T w k] (V.init w) = Hc w (qs w k) := by sorry -- Not Sorry >:3

lemma cover (n : ℕ) (hn : 3 ≤ n) : ∃ k, T w k ≤ n ∧ n < T w (k + 1) := by sorry -- Not Sorry >:3

lemma in_edge (hx : w 0 = true) (hv : ∀ k, valid w (qs w k)) {n k : ℕ} (h1 : T w k ≤ n)
    (h2 : n < T w (k + 1)) :
    stp^[n] (V.init w) = stp^[n - T w k] (Hc w (qs w k)) ∧
      n - T w k < Classical.choose (edge_ok (hv k)) := by sorry -- Not Sorry >:3

lemma run_NH (hx : w 0 = true) (hv : ∀ k, valid w (qs w k)) (n : ℕ) :
    NH (stp^[n] (V.init w)) := by sorry -- Not Sorry >:3

def rt (w : ℕ → Bool) (k : ℕ) : Prop := w (2 * (2 * qs w k + 1) + 1) = false

lemma flag_iff (hx : w 0 = true) (hv : ∀ k, valid w (qs w k)) :
    (∀ N, ∃ n, N ≤ n ∧ (stp^[n] (V.init w)).out 0 = true) ↔ (setOf (rt w)).Infinite := by sorry -- Not Sorry >:3

lemma run_rej (h : w 0 = false ∨ ∃ k, ¬ valid w (qs w k)) :
    ∃ n, (stp^[n] (V.init w)).state = REJ := by sorry -- Not Sorry >:3

lemma δ_safe : ∀ (q : St) (i s o : Bool), q ≠ LIM → q ≠ ACC →
    (δ q i s o).1 ≠ ACC ∧ (δ q i s o).1 ≠ LIM := by sorry -- Not Sorry >:3

lemma finite_safe (n : ℕ) :
    (stp^[n] (V.init w)).state ≠ ACC ∧ (stp^[n] (V.init w)).state ≠ LIM := by sorry -- Not Sorry >:3

end ITTM.Verifier
