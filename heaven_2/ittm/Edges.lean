import Mathlib
import Machine
import Verifier

/-!
# Part C, continued: one edge of the path at a time

`Hc p` : the machine sits on HOME, positions `0..2p` marked, about to resolve the child of `p`.
`Rc q i`: zigzag round `i` around the new node `q` (positions `q-i..q+i` marked).

* `init`      : start ⟶ `Hc 0`                         (needs `x 0 = 1`)
* `resolveL`  : `Hc p` ⟶ `Rc (2p+1) 0`                  (needs `y(2p+1) = 1`, `x(2p+1) = 1`)
* `resolveR`  : `Hc p` ⟶ `Rc (2p+2) 0`, flashing FLAG  (needs `y(2p+1)=0`, `y(2p+2)=1`, `x(2p+2)=1`)
* `rounds`    : `Rc q 0` ⟶ `Rc q q`                     (needs `y = 0` on `q+1..2q`)
* `final`     : `Rc q q` ⟶ `Hc q`
and every failed check halts in `REJ`.
-/

open Function

namespace ITTM.Verifier

open St

def Hc (w : ℕ → Bool) (p : ℕ) : Cfg := cfg ZL 1 w (marks 0 (2 * p)) hm
def Rc (w : ℕ → Bool) (q i : ℕ) : Cfg := cfg ZLe (2 * (q + i)) w (marks (q - i) (q + i)) hm

/-- halts (rejecting) at some finite stage -/
def Rej (C : Cfg) : Prop := ∃ m, (stp^[m] C).state = REJ

lemma hm_odd_ne {k : ℕ} (hk : k ≠ 0) : hm (2 * k + 1) = false := by sorry -- Not Sorry >:3

lemma NH_cfg {q : St} {h : ℕ} {w s o : ℕ → Bool} (hq1 : q ≠ ACC) (hq2 : q ≠ REJ) :
    NH (cfg q h w s o) := by sorry -- Not Sorry >:3

lemma Rej.of_reach {P : Cfg → Prop} {C C' : Cfg} {m : ℕ} (h : Reach P C C' m) (h' : Rej C') :
    Rej C := by sorry -- Not Sorry >:3

lemma Rej.of_step {C : Cfg} (h : (stp C).state = REJ) : Rej C := by sorry -- Not Sorry >:3

variable {w : ℕ → Bool}

/-! ### start -/

lemma init_ok (hx : w 0 = true) : Reach NHF (V.init w) (Hc w 0) 3 := by sorry -- Not Sorry >:3

lemma init_rej (hx : w 0 = false) : Rej (V.init w) := by sorry -- Not Sorry >:3

lemma round_pre (q i : ℕ) (hi : i < q) :
    Reach NHF (Rc w q i) (cfg ZR (2 * (q + i + 1) + 1) w (marks (q - i - 1) (q + i)) hm)
      (8 * i + 5) := by sorry -- Not Sorry >:3

lemma round_ok (q i : ℕ) (hi : i < q) (hy : w (2 * (q + i + 1) + 1) = false) :
    Reach NHF (Rc w q i) (Rc w q (i + 1)) (8 * i + 6) := by sorry -- Not Sorry >:3

lemma round_rej (q i : ℕ) (hi : i < q) (hy : w (2 * (q + i + 1) + 1) = true) :
    Rej (Rc w q i) := by sorry -- Not Sorry >:3

lemma rounds_ok (q : ℕ) :
    ∀ i ≤ q, (∀ k, q < k → k ≤ q + i → w (2 * k + 1) = false) →
    ∃ m, Reach NHF (Rc w q 0) (Rc w q i) m := by sorry -- Not Sorry >:3

lemma rounds_rej (q : ℕ) (h : ∃ k, q < k ∧ k ≤ 2 * q ∧ w (2 * k + 1) = true) :
    Rej (Rc w q 0) := by sorry -- Not Sorry >:3

lemma final_ok (q : ℕ) (hq : 1 ≤ q) : Reach NHF (Rc w q q) (Hc w q) (4 * q - 1) := by sorry -- Not Sorry >:3

lemma resolve_pre (p : ℕ) :
    Reach NHF (Hc w p) (cfg FR1 (2 * (2 * p + 1) + 1) w (marks 0 (2 * p)) hm) (4 * p + 2) := by sorry -- Not Sorry >:3

lemma home_clean (q : ℕ) (hq : 1 ≤ q) (s0 : ℕ → Bool) (hs0 : s0 = marks 0 (q - 1)) :
    Reach NHF (cfg CL 1 w s0 hm) (Rc w q 0) (2 * q + 1) := by sorry -- Not Sorry >:3

lemma resolveL_ok (p : ℕ) (hy : w (2 * (2 * p + 1) + 1) = true)
    (hx : w (2 * (2 * p + 1)) = true) :
    Reach NHF (Hc w p) (Rc w (2 * p + 1) 0) (12 * p + 11) := by sorry -- Not Sorry >:3

lemma resolveL_rej (p : ℕ) (hy : w (2 * (2 * p + 1) + 1) = true)
    (hx : w (2 * (2 * p + 1)) = false) : Rej (Hc w p) := by sorry -- Not Sorry >:3

def flagCfg (w : ℕ → Bool) (p : ℕ) : Cfg := cfg FL2 0 w (marks 0 (2 * p + 1)) hmF

lemma resolveR_pre (p : ℕ) (hy1 : w (2 * (2 * p + 1) + 1) = false) :
    Reach NHF (Hc w p) (cfg FR2 (2 * (2 * p + 2) + 1) w (marks 0 (2 * p + 1)) hm) (4 * p + 4) := by sorry -- Not Sorry >:3

lemma resolveR_rej1 (p : ℕ) (hy1 : w (2 * (2 * p + 1) + 1) = false)
    (hy2 : w (2 * (2 * p + 2) + 1) = false) : Rej (Hc w p) := by sorry -- Not Sorry >:3

lemma resolveR_mid (p : ℕ) (hy1 : w (2 * (2 * p + 1) + 1) = false)
    (hy2 : w (2 * (2 * p + 2) + 1) = true) :
    Reach NHF (Hc w p) (cfg XQ1 (2 * (2 * p + 2)) w (marks 0 (2 * p + 1)) hm) (4 * p + 5) := by sorry -- Not Sorry >:3

lemma resolveR_rej2 (p : ℕ) (hy1 : w (2 * (2 * p + 1) + 1) = false)
    (hy2 : w (2 * (2 * p + 2) + 1) = true) (hx : w (2 * (2 * p + 2)) = false) : Rej (Hc w p) := by sorry -- Not Sorry >:3

lemma resolveR_toFlag (p : ℕ) (hy1 : w (2 * (2 * p + 1) + 1) = false)
    (hy2 : w (2 * (2 * p + 2) + 1) = true) (hx : w (2 * (2 * p + 2)) = true) :
    Reach NHF (Hc w p) (flagCfg w p) (8 * p + 12) := by sorry -- Not Sorry >:3

lemma flag_up (p : ℕ) : (flagCfg w p).out 0 = true := by sorry -- Not Sorry >:3

lemma resolveR_fromFlag (p : ℕ) :
    Reach NH (flagCfg w p) (Rc w (2 * p + 2) 0) (4 * p + 6) := by sorry -- Not Sorry >:3

end ITTM.Verifier
