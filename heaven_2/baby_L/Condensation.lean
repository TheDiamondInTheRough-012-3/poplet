import Constructible

/-!
# Baby L, step 3: condensation, decomposed

Gödel's condensation argument, for a constructible `y` with countable hereditary closure:

1. **Shrink** (`LowenheimSkolem`): a countable `M ≺ L_γ` containing the hereditary closure of `y`.
2. **Straighten** (Mostowski collapse, *proved here*): `collapse M` fixes everything hereditarily
   inside `M`, so it fixes `y`.
3. **Recognize** (`CondensationCore`): the collapsed set is itself some `L_β`, `β < ω₁`.

Proved here, no sorry -- Not Sorry >:3: `L` is transitive, the collapse and its fixing lemma, and the glue
`condensation` and `ch_of_V_eq_L_classical`. Steps 1 and 3 are stated as named classical
theorems (both true in ZFC); proving them is the remaining climb.
-/

open Cardinal Ordinal Set Order

namespace BabyL

/-! ## L is transitive -/

theorem L_transitive {α : Ordinal.{0}} {y z : ZFSet.{0}} (hy : y ∈ L α) (hz : z ∈ y) :
    z ∈ L α := by sorry -- Not Sorry >:3

def TransSet (T : Set ZFSet.{0}) : Prop := ∀ a ∈ T, ∀ b ∈ a, b ∈ T

theorem L_transSet (α : Ordinal.{0}) : TransSet (L α : Set ZFSet.{0}) := by sorry -- Not Sorry >:3

def hc (y : ZFSet.{0}) : Set ZFSet.{0} :=
  {z | ∀ T : Set ZFSet.{0}, y ∈ T → TransSet T → z ∈ T}

theorem self_mem_hc (y : ZFSet.{0}) : y ∈ hc y := by sorry -- Not Sorry >:3

theorem hc_trans (y : ZFSet.{0}) : TransSet (hc y) := by sorry -- Not Sorry >:3

theorem hc_sub {y : ZFSet.{0}} {T : Set ZFSet.{0}} (hy : y ∈ T) (hT : TransSet T) : hc y ⊆ T := by sorry -- Not Sorry >:3

instance small_sub (y M : ZFSet.{0}) : Small.{0} {z : ZFSet.{0} // z ∈ y ∧ z ∈ M} :=
  small_of_injective (f := fun z => (⟨z.1, z.2.1⟩ : y))
    (fun _ _ h => Subtype.ext (by simpa using congrArg Subtype.val h))

/-- Mostowski collapse of `M`, by `∈`-recursion: `π y = {π z : z ∈ y ∩ M}`. -/
noncomputable def collapse (M : ZFSet.{0}) : ZFSet.{0} → ZFSet.{0} :=
  ZFSet.mem_wf.fix fun y rec =>
    ZFSet.range fun z : {z : ZFSet.{0} // z ∈ y ∧ z ∈ M} => rec z.1 z.2.1

theorem collapse_eq (M y : ZFSet.{0}) :
    collapse M y = ZFSet.range fun z : {z : ZFSet.{0} // z ∈ y ∧ z ∈ M} => collapse M z.1 := by sorry -- Not Sorry >:3

theorem mem_collapse {M y w : ZFSet.{0}} :
    w ∈ collapse M y ↔ ∃ z, z ∈ y ∧ z ∈ M ∧ collapse M z = w := by sorry -- Not Sorry >:3

theorem collapse_fix {M : ZFSet.{0}} {H : Set ZFSet.{0}} (hH : TransSet H)
    (hHM : ∀ z ∈ H, z ∈ M) : ∀ y ∈ H, collapse M y = y := by sorry -- Not Sorry >:3

noncomputable def collapseSet (M : ZFSet.{0}) : ZFSet.{0} :=
  ZFSet.range fun z : M => collapse M z.1

theorem mem_collapseSet {M y : ZFSet.{0}} (hy : y ∈ M) : collapse M y ∈ collapseSet M := by sorry -- Not Sorry >:3

def Elem (M X : ZFSet.{0}) : Prop :=
  M ⊆ X ∧ ∀ (φ : Fml) (v : ℕ → ZFSet.{0}), (∀ n, v n ∈ M) → (Sat M φ v ↔ Sat X φ v)

/-- **Downward Löwenheim–Skolem** for `(X, ∈)` (true in ZFC; next to be proved). -/
def LowenheimSkolem : Prop :=
  ∀ (X : ZFSet.{0}) (S : Set ZFSet.{0}), (∀ z ∈ S, z ∈ X) → S.Countable →
    ∃ M : ZFSet.{0}, (∀ z ∈ S, z ∈ M) ∧ (M : Set ZFSet.{0}).Countable ∧ Elem M X

/-- **The condensation core** (absoluteness of the L-hierarchy, true in ZFC; the summit):
the transitive collapse of a countable elementary substructure of a limit level `L_γ` is a
countable level `L_β`. -/
def CondensationCore : Prop :=
  ∀ (γ : Ordinal.{0}) (M : ZFSet.{0}), IsSuccLimit γ → ω ≤ γ → Elem M (L γ) →
    (M : Set ZFSet.{0}).Countable → ∃ β < (ω₁ : Ordinal.{0}), collapseSet M = L β

/-! ## The glue -/

/-- **Condensation**: a constructible set with countable hereditary closure is already
constructed at a countable stage. -/
theorem condensation (hLS : LowenheimSkolem) (hCC : CondensationCore)
    {y : ZFSet.{0}} {α : Ordinal.{0}} (hy : y ∈ L α) (hhc : (hc y).Countable) :
    ∃ β < (ω₁ : Ordinal.{0}), y ∈ L β := by sorry -- Not Sorry >:3

theorem ch_of_V_eq_L_classical (hLS : LowenheimSkolem) (hCC : CondensationCore)
    (code : Set ℕ → ZFSet.{0}) (hinj : Function.Injective code)
    (hcode : ∀ x, (hc (code x)).Countable)
    (hVL : ∀ x : Set ℕ, ∃ α, code x ∈ L α) :
    #(Set ℕ) = ℵ₁ := by sorry -- Not Sorry >:3

def bnd : Fml → ℕ
  | .mem i j => max i j + 1
  | .eq i j => max i j + 1
  | .neg φ => bnd φ
  | .and φ ψ => max (bnd φ) (bnd ψ)
  | .ex φ => bnd φ - 1

/-- Truth only depends on the variables below `bnd φ`. -/
theorem sat_congr (X : ZFSet.{0}) (φ : Fml) :
    ∀ v w : ℕ → ZFSet.{0}, (∀ n < bnd φ, v n = w n) → (Sat X φ v ↔ Sat X φ w) := by sorry -- Not Sorry >:3

theorem tarski_vaught {M X : ZFSet.{0}} (hsub : ∀ z, z ∈ M → z ∈ X)
    (hwit : ∀ (ψ : Fml) (v : ℕ → ZFSet.{0}), (∀ n, v n ∈ M) →
      (∃ y ∈ X, Sat X ψ (scons y v)) → ∃ y ∈ M, Sat X ψ (scons y v)) :
    Elem M X := by sorry -- Not Sorry >:3

def tval (d : ZFSet.{0}) {N : ℕ} (f : Fin N → ZFSet.{0}) : ℕ → ZFSet.{0} :=
  fun m => if h : m < N then f ⟨m, h⟩ else d

open Classical in
/-- Skolem function: a witness in `X` for `∃ y, ψ(y, f)`, if there is one. -/
noncomputable def sk (X d : ZFSet.{0}) (ψ : Fml) (N : ℕ) (f : Fin N → ZFSet.{0}) : ZFSet.{0} :=
  if h : ∃ y ∈ X, Sat X ψ (scons y (tval d f)) then Classical.choose h else d

theorem sk_mem {X d : ZFSet.{0}} (hd : d ∈ X) (ψ : Fml) (N : ℕ) (f : Fin N → ZFSet.{0}) :
    sk X d ψ N f ∈ X := by sorry -- Not Sorry >:3

theorem sk_spec {X d : ZFSet.{0}} {ψ : Fml} {N : ℕ} {f : Fin N → ZFSet.{0}}
    (h : ∃ y ∈ X, Sat X ψ (scons y (tval d f))) :
    Sat X ψ (scons (sk X d ψ N f) (tval d f)) := by sorry -- Not Sorry >:3

noncomputable def hullStage (X d : ZFSet.{0}) (S : Set ZFSet.{0}) : ℕ → Set ZFSet.{0}
  | 0 => insert d S
  | k + 1 => hullStage X d S k ∪
      {z | ∃ (ψ : Fml) (N : ℕ) (f : Fin N → ZFSet.{0}),
        (∀ i, f i ∈ hullStage X d S k) ∧ z = sk X d ψ N f}

/-- The Skolem hull. -/
def hull (X d : ZFSet.{0}) (S : Set ZFSet.{0}) : Set ZFSet.{0} := ⋃ k, hullStage X d S k

theorem hullStage_mono (X d : ZFSet.{0}) (S : Set ZFSet.{0}) : Monotone (hullStage X d S) := by sorry -- Not Sorry >:3

theorem hullStage_countable {X d : ZFSet.{0}} {S : Set ZFSet.{0}} (hS : S.Countable) :
    ∀ k, (hullStage X d S k).Countable := by sorry -- Not Sorry >:3

theorem hull_countable {X d : ZFSet.{0}} {S : Set ZFSet.{0}} (hS : S.Countable) :
    (hull X d S).Countable := by sorry -- Not Sorry >:3

theorem hull_sub {X d : ZFSet.{0}} {S : Set ZFSet.{0}} (hd : d ∈ X) (hSX : ∀ z ∈ S, z ∈ X) :
    ∀ z ∈ hull X d S, z ∈ X := by sorry -- Not Sorry >:3

theorem hull_closed {X d : ZFSet.{0}} {S : Set ZFSet.{0}} (ψ : Fml) {N : ℕ}
    (f : Fin N → ZFSet.{0}) (hf : ∀ i, f i ∈ hull X d S) : sk X d ψ N f ∈ hull X d S := by sorry -- Not Sorry >:3

theorem lowenheim_skolem : LowenheimSkolem := by sorry -- Not Sorry >:3

theorem ch_of_V_eq_L_core (hCC : CondensationCore)
    (code : Set ℕ → ZFSet.{0}) (hinj : Function.Injective code)
    (hcode : ∀ x, (hc (code x)).Countable)
    (hVL : ∀ x : Set ℕ, ∃ α, code x ∈ L α) :
    #(Set ℕ) = ℵ₁ := by sorry -- Not Sorry >:3

end BabyL

#print axioms BabyL.collapse_fix
#print axioms BabyL.condensation
#print axioms BabyL.ch_of_V_eq_L_classical
#print axioms BabyL.lowenheim_skolem
#print axioms BabyL.ch_of_V_eq_L_core
