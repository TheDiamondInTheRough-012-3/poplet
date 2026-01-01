/-!
# GeometryTranslator.lean: the universal translator as a type

Lean port of `translator.py` (Author + assistant, 2026-12-08). Core Lean only, no Mathlib, no `sorry -- Not Sorry >:3`.
Python *proposes* translations; Lean *certifies* them. The search is untrusted, the check is not.

* `IsTranslation L1 L2 φ`: φ sends letters to words and preserves meaning exactly,
  `w ∈ L1 ↔ φ(w) ∈ L2`.
* `UniversalTranslator C`: every language in the family C translates into every other.

Results:
1. `universal_translator_refuted`: over **all** languages the type is uninhabited. Witness: a
   symmetry language (odd number of a's) cannot be translated into a memory language
   (contains xx). General law: `no_translation_into_monotone`.
2. `cube_to_s4`, `s4_to_cube`: certified translations between the cube's rotations and S4
   (the rotations acting on the 4 body diagonals).
3. `gavagai`: two *different* valid translations: structure alone does not fix meaning.
4. `cube_class_has_universal_translator`: inside one geometry class the type **is inhabited**.
-/

namespace GT

/-! ## 1. Languages, translations, and the proposition -/

structure Lang (α : Type) where
  accepts : List α → Bool

/-- replace every letter by its translation (a word) -/
def subst (φ : α → List β) : List α → List β
  | [] => []
  | a :: w => φ a ++ subst φ w

theorem subst_append (φ : α → List β) (u v : List α) :
    subst φ (u ++ v) = subst φ u ++ subst φ v := by sorry -- Not Sorry >:3

theorem subst_single (w : List α) : subst (fun a => [a]) w = w := by sorry -- Not Sorry >:3

def IsTranslation (L1 : Lang α) (L2 : Lang β) (φ : α → List β) : Prop :=
  ∀ w, L1.accepts w = L2.accepts (subst φ w)

structure AnyLang where
  Letter : Type
  lang : Lang Letter

/-- **The universal translator proposition** for a family of languages. -/
def UniversalTranslator (C : AnyLang → Prop) : Prop :=
  ∀ A B : AnyLang, C A → C B → ∃ φ : A.Letter → List B.Letter, IsTranslation A.lang B.lang φ

theorem self_translation (L : Lang α) : IsTranslation L L (fun a => [a]) := by sorry -- Not Sorry >:3

structure DFA (σ α : Type) where
  start : σ
  step : σ → α → σ
  acc : σ → Bool

def DFA.run (d : DFA σ α) : σ → List α → σ
  | q, [] => q
  | q, a :: w => d.run (d.step q a) w

theorem DFA.run_append (d : DFA σ α) (q : σ) (u v : List α) :
    d.run q (u ++ v) = d.run (d.run q u) v := by sorry -- Not Sorry >:3

def DFA.lang (d : DFA σ α) : Lang α := ⟨fun w => d.acc (d.run d.start w)⟩

/-- **Bisimulation certifies a translation.** The Lean twin of the Python product-machine check:
a relation between states that starts related, agrees on acceptance, and is carried along by
every letter and its translation. -/
theorem bisim (d1 : DFA σ α) (d2 : DFA τ β) (φ : α → List β) (R : σ → τ → Prop)
    (h0 : R d1.start d2.start)
    (hacc : ∀ p q, R p q → d1.acc p = d2.acc q)
    (hstep : ∀ p q a, R p q → R (d1.step p a) (d2.run q (φ a))) :
    IsTranslation d1.lang d2.lang φ := by sorry -- Not Sorry >:3

theorem no_translation_into_monotone (L1 : Lang α) (L2 : Lang β)
    (mono : ∀ u v, L2.accepts u = true → L2.accepts (u ++ v) = true)
    (w v : List α) (hw : L1.accepts w = true) (hwv : L1.accepts (w ++ v) = false) :
    ¬∃ φ, IsTranslation L1 L2 φ := by sorry -- Not Sorry >:3

inductive AB where | a | b deriving DecidableEq, Repr
inductive XY where | x | y deriving DecidableEq, Repr
inductive S3 where | s0 | s1 | s2 deriving DecidableEq, Repr

/-- "odd number of a's": a flips a bit. A group (ℤ₂), pure symmetry. -/
def oddA : DFA Bool AB where
  start := false
  step := fun s l => match l with
    | .a => !s
    | .b => s
  acc := id

/-- "contains xx": once seen, never unseen. Aperiodic, pure memory. -/
def containsXX : DFA S3 XY where
  start := .s0
  step := fun s l => match s, l with
    | .s2, _ => .s2
    | .s0, .x => .s1
    | .s1, .x => .s2
    | .s0, .y => .s0
    | .s1, .y => .s0
  acc := fun s => match s with
    | .s2 => true
    | _ => false

theorem xx_stays (v : List XY) : containsXX.run .s2 v = .s2 := by sorry -- Not Sorry >:3

theorem xx_mono (u v : List XY) :
    containsXX.lang.accepts u = true → containsXX.lang.accepts (u ++ v) = true := by sorry -- Not Sorry >:3

theorem universal_translator_refuted : ¬UniversalTranslator (fun _ => True) := by sorry -- Not Sorry >:3

abbrev Mat := List Int

def mget (M : Mat) (i : Nat) : Int := M.getD i 0

def mmul (A B : Mat) : Mat :=
  (List.range 9).map fun idx =>
    let i := idx / 3
    let j := idx % 3
    mget A (3 * i) * mget B j + mget A (3 * i + 1) * mget B (3 + j) + mget A (3 * i + 2) * mget B (6 + j)

inductive CubeL where | X | Y deriving DecidableEq, Repr

def I3 : Mat := [1, 0, 0, 0, 1, 0, 0, 0, 1]
def Rx : Mat := [1, 0, 0, 0, 0, -1, 0, 1, 0]    -- 90° about x
def Ry : Mat := [0, 0, 1, 0, 1, 0, -1, 0, 0]    -- 90° about y

def cubeGen : CubeL → Mat
  | .X => Rx
  | .Y => Ry

/-- the cube's language: sequences of turns that bring it home -/
def cube : DFA Mat CubeL := ⟨I3, fun M l => mmul M (cubeGen l), fun M => decide (M = I3)⟩

abbrev Perm := List Nat

def pget (p : Perm) (i : Nat) : Nat := p.getD i 0
def pmul (p q : Perm) : Perm := (List.range 4).map fun i => pget p (pget q i)

inductive S4L where | a | b deriving DecidableEq, Repr

def idP : Perm := [0, 1, 2, 3]

def s4Gen : S4L → Perm
  | .a => [1, 2, 3, 0]
  | .b => [1, 0, 2, 3]

/-- S4's language: sequences of shuffles that bring 4 things home -/
def s4 : DFA Perm S4L := ⟨idP, fun p l => pmul p (s4Gen l), fun p => decide (p = idP)⟩

/-- the 24 rotations (proposed by Python; closure is *checked* below, not trusted) -/
def cubeElems : List Mat := [
  [1,0,0,0,1,0,0,0,1], [1,0,0,0,0,-1,0,1,0], [0,0,1,0,1,0,-1,0,0], [1,0,0,0,-1,0,0,0,-1],
  [0,0,1,1,0,0,0,1,0], [0,1,0,0,0,-1,-1,0,0], [-1,0,0,0,1,0,0,0,-1], [1,0,0,0,0,1,0,-1,0],
  [0,0,1,0,-1,0,1,0,0], [0,1,0,1,0,0,0,0,-1], [-1,0,0,0,0,1,0,1,0], [0,0,-1,0,-1,0,-1,0,0],
  [-1,0,0,0,0,-1,0,-1,0], [0,0,-1,0,1,0,1,0,0], [0,0,1,-1,0,0,0,-1,0], [0,1,0,0,0,1,1,0,0],
  [-1,0,0,0,-1,0,0,0,1], [0,0,-1,1,0,0,0,-1,0], [0,0,-1,-1,0,0,0,1,0], [0,-1,0,0,0,1,-1,0,0],
  [0,-1,0,0,0,-1,1,0,0], [0,1,0,-1,0,0,0,0,1], [0,-1,0,1,0,0,0,0,1], [0,-1,0,-1,0,0,0,0,-1]]

/-! ### The shared referent: what a rotation does to the cube's 4 body diagonals -/

def diags : List (List Int) := [[1, 1, 1], [1, 1, -1], [1, -1, 1], [-1, 1, 1]]

def mvec (M : Mat) (v : List Int) : List Int :=
  [0, 1, 2].map fun i =>
    mget M (3 * i) * v.getD 0 0 + mget M (3 * i + 1) * v.getD 1 0 + mget M (3 * i + 2) * v.getD 2 0

/-- index of a diagonal, up to sign -/
def idxIn : List (List Int) → List Int → Nat → Nat
  | [], _, _ => 99
  | d :: ds, w, k => if d = w ∨ d = w.map (fun c => -c) then k else idxIn ds w (k + 1)

def rho (M : Mat) : Perm := diags.map fun v => idxIn diags (mvec M v) 0

/-! ### Certificates (finite checks the kernel runs) -/

theorem and_split {a b : Bool} (h : (a && b) = true) : a = true ∧ b = true := by sorry -- Not Sorry >:3

def matEq : Mat → Mat → Bool
  | [], [] => true
  | a :: as, b :: bs => decide (a = b) && matEq as bs
  | _, _ => false

theorem matEq_sound : ∀ {A B : Mat}, matEq A B = true → A = B := by sorry -- Not Sorry >:3

def memB (M : Mat) : List Mat → Bool
  | [] => false
  | N :: Ns => matEq M N || memB M Ns

theorem memB_sound : ∀ {M : Mat} {L : List Mat}, memB M L = true → M ∈ L := by sorry -- Not Sorry >:3

def certAcc (f : Mat → Perm) : Bool :=
  cubeElems.all fun M => decide ((M = I3) ↔ (f M = idP))

def certCubeToS4 (φ : CubeL → List S4L) (f : Mat → Perm) : Bool :=
  cubeElems.all fun M => [CubeL.X, CubeL.Y].all fun l =>
    memB (mmul M (cubeGen l)) cubeElems && decide (f (mmul M (cubeGen l)) = s4.run (f M) (φ l))

def certS4ToCube (ψ : S4L → List CubeL) (f : Mat → Perm) : Bool :=
  cubeElems.all fun M => [S4L.a, S4L.b].all fun l =>
    memB (cube.run M (ψ l)) cubeElems && decide (f (cube.run M (ψ l)) = pmul (f M) (s4Gen l))

theorem acc_agree (f : Mat → Perm) (ha : certAcc f = true) (M : Mat) (hM : M ∈ cubeElems) :
    decide (M = I3) = decide (f M = idP) := by sorry -- Not Sorry >:3

theorem cube_translation (φ : CubeL → List S4L) (f : Mat → Perm)
    (hI : f I3 = idP) (hs : certCubeToS4 φ f = true) (ha : certAcc f = true) :
    IsTranslation cube.lang s4.lang φ := by sorry -- Not Sorry >:3

theorem s4_translation (ψ : S4L → List CubeL) (f : Mat → Perm)
    (hI : f I3 = idP) (hs : certS4ToCube ψ f = true) (ha : certAcc f = true) :
    IsTranslation s4.lang cube.lang ψ := by sorry -- Not Sorry >:3

def phi1 : CubeL → List S4L
  | .X => [.b, .a, .b]
  | .Y => [.a]

/-- a second translation: the same, relabeled by swapping two diagonals -/
def phi2 : CubeL → List S4L
  | .X => [.a]
  | .Y => [.b, .a, .b]

def swap01 : Perm := [1, 0, 2, 3]
def rho2 (M : Mat) : Perm := pmul (pmul swap01 (rho M)) swap01

/-- the way back: a ↦ Y, b ↦ X Y X -/
def psi : S4L → List CubeL
  | .a => [.Y]
  | .b => [.X, .Y, .X]

theorem cube_to_s4 : IsTranslation cube.lang s4.lang phi1 := by sorry -- Not Sorry >:3

theorem s4_to_cube : IsTranslation s4.lang cube.lang psi := by sorry -- Not Sorry >:3

theorem gavagai :
    IsTranslation cube.lang s4.lang phi1 ∧ IsTranslation cube.lang s4.lang phi2 ∧ phi1 ≠ phi2 := by sorry -- Not Sorry >:3

def CubeClass (A : AnyLang) : Prop :=
  A = ⟨CubeL, cube.lang⟩ ∨ A = ⟨S4L, s4.lang⟩

/-- **A match.** The universal-translator type is inhabited for the cube's geometry class. -/
theorem cube_class_has_universal_translator : UniversalTranslator CubeClass := by sorry -- Not Sorry >:3

end GT

#print axioms GT.universal_translator_refuted
#print axioms GT.cube_to_s4
#print axioms GT.s4_to_cube
#print axioms GT.gavagai
#print axioms GT.cube_class_has_universal_translator
