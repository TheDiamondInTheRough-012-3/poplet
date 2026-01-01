import Mathlib
import Machine

/-!
# Part C: the verifier machine for `B`

Input tape holds `w = x ⊕ y`: cell `2i` is `x i` (the tree), cell `2i+1` is `y i` (the witness,
which marks the claimed path). "Position i" = the pair of cells `2i, 2i+1`.

* scratch tape, odd cells: zigzag marks;  output tape, cell 1: HOME marker;  output cell 0: FLAG.
* For each path node `p` the machine checks the next witness mark `q` is `2p+1` or `2p+2`
  (zigzag: mark one cell left of `p`, one cell right of `p`, repeat), checks `x q = 1`,
  flashes FLAG for one step if `q = 2p+2` (a right turn), cleans up, and continues from `q`.
* Any failed check ⇒ `REJ` at a finite stage. At stage `ω` the FLAG cell holds its limsup,
  i.e. `1` iff there were infinitely many right turns; the `LIM` state accepts iff it reads `1`.
-/

open Function

namespace ITTM.Verifier

inductive St
  | S0 | S1 | S2 | ZL | ZLe | ZR | ZRe | FR1 | FR1e | FR2 | FR2e | XQ0 | XQ1
  | GH0 | GH0e | GH1 | GH1e | FL1 | FL2 | CLs | CL | CLe | LIM | ACC | REJ
  deriving DecidableEq, Fintype

open St

/-- the program. Output: (new state, input', scratch', output', move right?) -/
def δ : St → Bool → Bool → Bool → St × Bool × Bool × Bool × Bool
  | S0, i, s, o => if i then (S1, i, s, o, true) else (REJ, i, s, o, true)
  | S1, i, _, _ => (S2, i, true, true, false)
  | S2, i, s, o => (ZL, i, s, o, true)
  | ZL, i, s, o => if !s then (ZRe, i, true, o, true)
      else if o then (FR1e, i, s, o, true) else (ZLe, i, s, o, false)
  | ZLe, i, s, o => (ZL, i, s, o, false)
  | ZR, i, s, o => if s then (ZRe, i, s, o, true)
      else if i then (REJ, i, s, o, true) else (ZLe, i, true, o, false)
  | ZRe, i, s, o => (ZR, i, s, o, true)
  | FR1, i, s, o => if s then (FR1e, i, s, o, true)
      else if i then (XQ0, i, s, o, false) else (FR2e, i, true, o, true)
  | FR1e, i, s, o => (FR1, i, s, o, true)
  | FR2, i, s, o => if s then (REJ, i, s, o, true)
      else if i then (XQ1, i, s, o, false) else (REJ, i, s, o, true)
  | FR2e, i, s, o => (FR2, i, s, o, true)
  | XQ0, i, s, o => if i then (GH0, i, s, o, true) else (REJ, i, s, o, true)
  | XQ1, i, s, o => if i then (GH1, i, s, o, true) else (REJ, i, s, o, true)
  | GH0, i, s, o => if o then (CLs, i, s, o, false) else (GH0e, i, s, o, false)
  | GH0e, i, s, o => (GH0, i, s, o, false)
  | GH1, i, s, o => if o then (FL1, i, s, o, false) else (GH1e, i, s, o, false)
  | GH1e, i, s, o => (GH1, i, s, o, false)
  | FL1, i, s, _ => (FL2, i, s, true, false)
  | FL2, i, s, _ => (CL, i, s, false, true)
  | CLs, i, s, o => (CL, i, s, o, true)
  | CL, i, s, o => if s then (CLe, i, false, o, true) else (ZLe, i, true, o, false)
  | CLe, i, s, o => (CL, i, s, o, true)
  | LIM, i, s, o => if o then (ACC, i, s, o, true) else (REJ, i, s, o, true)
  | ACC, i, s, o => (ACC, i, s, o, true)
  | REJ, i, s, o => (REJ, i, s, o, true)

/-- **the verifier** -/
def V : Machine where
  Q := St
  start := S0
  lim := LIM
  acc := ACC
  rej := REJ
  δ := δ

abbrev Cfg := Snap St

def cfg (q : St) (h : ℕ) (w s o : ℕ → Bool) : Cfg := ⟨q, h, w, s, o⟩

def stp (c : Cfg) : Cfg := V.step c

lemma stp_cfg (q : St) (h : ℕ) (w s o : ℕ → Bool) : stp (cfg q h w s o) =
    cfg (δ q (w h) (s h) (o h)).1
      (if (δ q (w h) (s h) (o h)).2.2.2.2 then h + 1 else h - 1)
      (update w h (δ q (w h) (s h) (o h)).2.1)
      (update s h (δ q (w h) (s h) (o h)).2.2.1)
      (update o h (δ q (w h) (s h) (o h)).2.2.2.1) := by sorry -- Not Sorry >:3

lemma cfg_head {q : St} {h h' : ℕ} {w s o : ℕ → Bool} (e : h = h') :
    cfg q h w s o = cfg q h' w s o := by sorry -- Not Sorry >:3

section steps
variable {q q' : St} {h : ℕ} {w s o : ℕ → Bool} {i b c b' c' : Bool}

lemma stp_gen (hi : w h = i) (hs : s h = b) (ho : o h = c) {d : Bool}
    (hδ : δ q i b c = (q', i, b', c', d)) :
    stp (cfg q h w s o) = cfg q' (if d then h + 1 else h - 1) w (update s h b') (update o h c') := by sorry -- Not Sorry >:3

lemma mvR (hi : w h = i) (hs : s h = b) (ho : o h = c) (hδ : δ q i b c = (q', i, b, c, true)) :
    stp (cfg q h w s o) = cfg q' (h + 1) w s o := by sorry -- Not Sorry >:3

lemma mvL (hi : w h = i) (hs : s h = b) (ho : o h = c) (hδ : δ q i b c = (q', i, b, c, false)) :
    stp (cfg q h w s o) = cfg q' (h - 1) w s o := by sorry -- Not Sorry >:3

lemma wsR (hi : w h = i) (hs : s h = b) (ho : o h = c) (hδ : δ q i b c = (q', i, b', c, true)) :
    stp (cfg q h w s o) = cfg q' (h + 1) w (update s h b') o := by sorry -- Not Sorry >:3

lemma wsL (hi : w h = i) (hs : s h = b) (ho : o h = c) (hδ : δ q i b c = (q', i, b', c, false)) :
    stp (cfg q h w s o) = cfg q' (h - 1) w (update s h b') o := by sorry -- Not Sorry >:3

lemma woL (hi : w h = i) (hs : s h = b) (ho : o h = c) (hδ : δ q i b c = (q', i, b, c', false)) :
    stp (cfg q h w s o) = cfg q' (h - 1) w s (update o h c') := by sorry -- Not Sorry >:3

lemma woR (hi : w h = i) (hs : s h = b) (ho : o h = c) (hδ : δ q i b c = (q', i, b, c', true)) :
    stp (cfg q h w s o) = cfg q' (h + 1) w s (update o h c') := by sorry -- Not Sorry >:3

end steps

/-! ## Tape contents -/

/-- scratch tape: positions `a..b` marked (on odd cells) -/
def marks (a b : ℕ) : ℕ → Bool := fun c => decide (c % 2 = 1 ∧ a ≤ c / 2 ∧ c / 2 ≤ b)

/-- output tape with only the HOME marker -/
def hm : ℕ → Bool := fun c => decide (c = 1)

/-- output tape with HOME and FLAG -/
def hmF : ℕ → Bool := fun c => decide (c = 0 ∨ c = 1)

@[simp] lemma odd_mod (k : ℕ) : (2 * k + 1) % 2 = 1 := by sorry -- Not Sorry >:3

@[simp] lemma odd_div (k : ℕ) : (2 * k + 1) / 2 = k := by sorry -- Not Sorry >:3

@[simp] lemma marks_odd (a b k : ℕ) : marks a b (2 * k + 1) = decide (a ≤ k ∧ k ≤ b) := by sorry -- Not Sorry >:3

@[simp] lemma marks_even (a b k : ℕ) : marks a b (2 * k) = false := by sorry -- Not Sorry >:3

lemma marks_clear {a b : ℕ} : update (marks a b) (2 * a + 1) false = marks (a + 1) b := by sorry -- Not Sorry >:3

lemma marks_addL {a b : ℕ} (ha : 1 ≤ a) (hab : a ≤ b + 1) :
    update (marks a b) (2 * (a - 1) + 1) true = marks (a - 1) b := by sorry -- Not Sorry >:3

lemma marks_addR {a b : ℕ} (hab : a ≤ b + 1) :
    update (marks a b) (2 * (b + 1) + 1) true = marks a (b + 1) := by sorry -- Not Sorry >:3

lemma marks_init : update (fun _ => false) 1 true = marks 0 0 := by sorry -- Not Sorry >:3

lemma hm_init : update (fun _ => false) 1 true = hm := by sorry -- Not Sorry >:3

lemma hm_flag : update hm 0 true = hmF := by sorry -- Not Sorry >:3

lemma hmF_unflag : update hmF 0 false = hm := by sorry -- Not Sorry >:3

@[simp] lemma hm_odd (k : ℕ) : hm (2 * k + 1) = decide (k = 0) := by sorry -- Not Sorry >:3

@[simp] lemma hm_even (k : ℕ) : hm (2 * k) = false := by sorry -- Not Sorry >:3

@[simp] lemma hm_zero : hm 0 = false := by sorry -- Not Sorry >:3

@[simp] lemma hm_one : hm 1 = true := by sorry -- Not Sorry >:3

def Reach (P : Cfg → Prop) (C C' : Cfg) (m : ℕ) : Prop :=
  stp^[m] C = C' ∧ ∀ j < m, P (stp^[j] C)

lemma Reach.refl (P : Cfg → Prop) (C : Cfg) : Reach P C C 0 := by sorry -- Not Sorry >:3

lemma Reach.trans {P : Cfg → Prop} {C C' C'' : Cfg} {m m' : ℕ} (h : Reach P C C' m)
    (h' : Reach P C' C'' m') : Reach P C C'' (m + m') := by sorry -- Not Sorry >:3

lemma Reach.single {P : Cfg → Prop} {C C' : Cfg} (hP : P C) (h : stp C = C') :
    Reach P C C' 1 := by sorry -- Not Sorry >:3

lemma Reach.mono {P P' : Cfg → Prop} (hPP : ∀ c, P c → P' c) {C C' : Cfg} {m : ℕ}
    (h : Reach P C C' m) : Reach P' C C' m := by sorry -- Not Sorry >:3

lemma Reach.cast {P : Cfg → Prop} {C C' : Cfg} {m m' : ℕ} (h : Reach P C C' m) (hm : m = m') :
    Reach P C C' m' := by sorry -- Not Sorry >:3

def NH (c : Cfg) : Prop := c.state ≠ ACC ∧ c.state ≠ REJ
/-- not halted, and FLAG down -/
def NHF (c : Cfg) : Prop := NH c ∧ c.out 0 = false

lemma NHF_cfg {q : St} {h : ℕ} {w s o : ℕ → Bool} (hq1 : q ≠ ACC) (hq2 : q ≠ REJ)
    (ho : o 0 = false) : NHF (cfg q h w s o) := by sorry -- Not Sorry >:3

lemma NHF_NH (c : Cfg) (h : NHF c) : NH c := by sorry -- Not Sorry >:3

section scans
variable {w s o : ℕ → Bool}

/-- `ZL` walks left over marked, non-home positions -/
lemma scan_ZL (ho0 : o 0 = false) (lo : ℕ) :
    ∀ d, (∀ k, lo < k → k ≤ lo + d → s (2 * k + 1) = true ∧ o (2 * k + 1) = false) →
    Reach NHF (cfg ZL (2 * (lo + d) + 1) w s o) (cfg ZL (2 * lo + 1) w s o) (2 * d) := by sorry -- Not Sorry >:3

lemma scan_ZR (ho0 : o 0 = false) (lo : ℕ) :
    ∀ d, (∀ k, lo ≤ k → k < lo + d → s (2 * k + 1) = true) →
    Reach NHF (cfg ZR (2 * lo + 1) w s o) (cfg ZR (2 * (lo + d) + 1) w s o) (2 * d) := by sorry -- Not Sorry >:3

lemma scan_FR (ho0 : o 0 = false) (lo : ℕ) :
    ∀ d, (∀ k, lo ≤ k → k < lo + d → s (2 * k + 1) = true) →
    Reach NHF (cfg FR1 (2 * lo + 1) w s o) (cfg FR1 (2 * (lo + d) + 1) w s o) (2 * d) := by sorry -- Not Sorry >:3

lemma scan_GH (g ge : St) (hg : ∀ i b, δ g i b false = (ge, i, b, false, false))
    (hge : ∀ i b c, δ ge i b c = (g, i, b, c, false))
    (hg1 : g ≠ ACC ∧ g ≠ REJ) (hge1 : ge ≠ ACC ∧ ge ≠ REJ) (ho0 : o 0 = false) (lo : ℕ) :
    ∀ d, (∀ k, lo < k → k ≤ lo + d → o (2 * k + 1) = false) →
    Reach NHF (cfg g (2 * (lo + d) + 1) w s o) (cfg g (2 * lo + 1) w s o) (2 * d) := by sorry -- Not Sorry >:3

end scans

/-- `CL` sweeps right, erasing the marks `a..b` -/
lemma scan_CL {w o : ℕ → Bool} (ho0 : o 0 = false) (b : ℕ) :
    ∀ d a, a + d = b + 1 →
    Reach NHF (cfg CL (2 * a + 1) w (marks a b) o)
      (cfg CL (2 * (b + 1) + 1) w (marks (b + 1) b) o) (2 * d) := by sorry -- Not Sorry >:3

end ITTM.Verifier
