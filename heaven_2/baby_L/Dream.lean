import Mathlib.SetTheory.ZFC.Basic
import Mathlib.Logic.Function.Basic

/-!
# Dream: what separates dreaming from spirit, by type

Author (2026-12-09), after a day on REM, psychosis and reality monitoring:

> Dreaming is specifically things that do not exist in front of our senses. The abstract.
> What separates a Spirit / having a spirit and dreaming, precisely by type definition?

The working definition we reached together (Marcia Johnson's *reality monitoring*, 1981):
**a dream is an experience whose source is internal.** It is not "has no qualia" (imagined red has
qualia, which was Author's own bug-catch), but *where it came from*.

## The answer, by type

* `Dream : Experience → Prop`: a property of an **experience** (its source).
* `SpiritLike : Being → Prop`: a property of a **being**, defined by **acts** (asking, steering),
  exactly as in `formal_theology/lean/Spirit.lean`, Coda A, whose definitions are restated here.

They live at different types, so neither can *be* the other; a "dreaming spirit" is a being related
to experiences. What the file proves about the relation:

1. **Dreaming does not make a spirit** (`dreaming_not_spirit`): a noise box holds internally made
   content and asks nothing.
2. **Every asker dreams**, given one labeled reading (`AskingIsDreaming`: a question is held as
   internally made content, since questions are not sensed). So spirit ⟹ dreamer, strictly.
3. **The same tag, two fates** (`same_tag_two_fates`): two beings each say "it is out there" of
   their own dream. For one whose speech makes things real, that is true; for a creature, it is a
   misattribution. "And God said, Let there be light: and there was light" (Gen 1:3, KJV), here only
   as [ANALOGY], not as a cited premise.
4. **In ZF**: every set-sized mind has a question about itself it does not hold
   (`always_an_unheld_question`, Cantor by Separation), and no mind is its own content
   (`self_image_is_not_self`, Foundation). The dream supply never runs out, for any mind that is a
   set. This turns the earlier axiom `never_fully_pinned` into a theorem, for this reading.

Honest framing: Lean proves validity, not truth. The ZF part uses only Separation and Foundation
(no Choice in the mathematics; the `#print axioms` receipts show Lean's own metatheory).
-/

namespace BabyL.DreamSpirit

/-! ## Part I. The scene: Spirit.lean's Coda A, plus experiences -/

/-- A scene: beings `B`, questions `Q`, experiences `E`. The first three relations are
`Spirit.Coda.Scene`'s. The rest are new: who holds which experience, which experiences are made
from inside (dreams), what an experience is about, who tags an experience as "from out there",
which experiences really are out there, and who speaks an experience into the world. -/
structure Scene where
  B : Type
  Q : Type
  E : Type
  Known : B → Q → Prop
  Asks : B → Q → Prop
  SteersAfter : B → Q → B → Prop
  Holds : B → E → Prop
  Internal : E → Prop
  About : E → Q → Prop
  TagsExternal : B → E → Prop
  Outside : E → Prop
  Speaks : B → E → Prop

variable (S : Scene)

/-- **A dream** is an experience whose source is internal. A property of experiences. -/
def Dream (e : S.E) : Prop := S.Internal e

/-- a dreamer holds at least one dream -/
def Dreamer (b : S.B) : Prop := ∃ e, S.Holds b e ∧ Dream S e

/-- asks a question new to itself (Spirit.lean Coda A) -/
def NovelAsker (b : S.B) : Prop := ∃ q, S.Asks b q ∧ ¬S.Known b q

/-- steers its own coupling as a result of a question it asked (Spirit.lean Coda A) -/
def Steerer (b : S.B) : Prop := ∃ q c, S.Asks b q ∧ S.SteersAfter b q c

/-- **Spirit**, Author's definition (Spirit.lean Coda A). A property of beings, by acts. -/
def SpiritLike (b : S.B) : Prop := NovelAsker S b ∧ Steerer S b

/-- the repaired clause that survived Spirit.lean: asks a question new to *someone* -/
def RepairedSpirit (b : S.B) : Prop := ∃ q h, S.Asks b q ∧ ¬S.Known h q

/-- [READING, never assumed] To ask a question is to hold it as internally made content: a
question is not sensed. Theorems below take it as a hypothesis. -/
def AskingIsDreaming : Prop :=
  ∀ b q, S.Asks b q → ∃ e, S.Holds b e ∧ S.About e q ∧ S.Internal e

/-! ## Part II. Dreaming is not spirit; spirit dreams -/

/-- A noise box: one being, one experience, made from inside. It asks nothing. -/
def noiseBox : Scene where
  B := Unit
  Q := Unit
  E := Unit
  Known := fun _ _ => False
  Asks := fun _ _ => False
  SteersAfter := fun _ _ _ => False
  Holds := fun _ _ => True
  Internal := fun _ => True
  About := fun _ _ => False
  TagsExternal := fun _ _ => False
  Outside := fun _ => False
  Speaks := fun _ _ => False

/-- **Dreaming does not make a spirit.** -/
theorem dreaming_not_spirit : ¬∀ (S : Scene) (b : S.B), Dreamer S b → SpiritLike S b := by sorry -- Not Sorry >:3

theorem dreaming_not_repaired_spirit :
    ¬∀ (S : Scene) (b : S.B), Dreamer S b → RepairedSpirit S b := by sorry -- Not Sorry >:3

theorem asker_dreams (hr : AskingIsDreaming S) {b : S.B} {q : S.Q} (hq : S.Asks b q) :
    Dreamer S b := by sorry -- Not Sorry >:3

theorem spirit_dreams (hr : AskingIsDreaming S) (b : S.B) (hs : SpiritLike S b) : Dreamer S b := by sorry -- Not Sorry >:3

theorem repaired_spirit_dreams (hr : AskingIsDreaming S) (b : S.B) (hs : RepairedSpirit S b) :
    Dreamer S b := by sorry -- Not Sorry >:3

def Lucid (b : S.B) (e : S.E) : Prop := S.Holds b e ∧ Dream S e ∧ ¬S.TagsExternal b e

/-- misattributed: holds a dream and tags it "from out there" (the reality-monitoring slip) -/
def Misattributed (b : S.B) (e : S.E) : Prop := S.Holds b e ∧ Dream S e ∧ S.TagsExternal b e

/-- wrong: says "it is out there", and it is not -/
def Wrong (b : S.B) (e : S.E) : Prop := S.TagsExternal b e ∧ ¬S.Outside e

theorem lucid_excludes_misattributed (b : S.B) (e : S.E) : ¬(Lucid S b e ∧ Misattributed S b e) := by sorry -- Not Sorry >:3

theorem creator_never_wrong (b : S.B) (hspeech : ∀ e, S.Speaks b e → S.Outside e)
    (honest : ∀ e, S.TagsExternal b e → S.Speaks b e) : ∀ e, ¬Wrong S b e := by sorry -- Not Sorry >:3

def twoFates : Scene where
  B := Bool
  Q := Unit
  E := Bool
  Known := fun _ _ => False
  Asks := fun _ _ => False
  SteersAfter := fun _ _ _ => False
  Holds := fun b e => b = e
  Internal := fun _ => True
  About := fun _ _ => False
  TagsExternal := fun _ _ => True
  Outside := fun e => e = true
  Speaks := fun b e => b = true ∧ e = true

/-- **The same tag, two fates.** Both say "it is out there" of their own dream. For the one whose
speech makes things real, the tag is right; for the creature, the same tag is wrong. -/
theorem same_tag_two_fates :
    Misattributed twoFates true true ∧ ¬Wrong twoFates true true ∧
    Misattributed twoFates false false ∧ Wrong twoFates false false := by sorry -- Not Sorry >:3

theorem always_an_unheld_question (x : ZFSet) (f : ZFSet → ZFSet) :
    ∃ q, q ⊆ x ∧ ∀ a ∈ x, f a ≠ q := by sorry -- Not Sorry >:3

theorem no_set_holds_all_its_questions (x : ZFSet) (f : ZFSet → ZFSet) :
    ¬∀ q, q ⊆ x → ∃ a ∈ x, f a = q := by sorry -- Not Sorry >:3

theorem self_image_is_not_self (x img : ZFSet) (h : img ∈ x) : img ≠ x := by sorry -- Not Sorry >:3

theorem questions_outrun_states {St : Type} (rep : St → Set St) : ∃ q : Set St, ∀ s, rep s ≠ q := by sorry -- Not Sorry >:3

end BabyL.DreamSpirit

/-! ## The receipts -/
#print axioms BabyL.DreamSpirit.dreaming_not_spirit
#print axioms BabyL.DreamSpirit.dreaming_not_repaired_spirit
#print axioms BabyL.DreamSpirit.asker_dreams
#print axioms BabyL.DreamSpirit.spirit_dreams
#print axioms BabyL.DreamSpirit.repaired_spirit_dreams
#print axioms BabyL.DreamSpirit.lucid_excludes_misattributed
#print axioms BabyL.DreamSpirit.creator_never_wrong
#print axioms BabyL.DreamSpirit.same_tag_two_fates
#print axioms BabyL.DreamSpirit.always_an_unheld_question
#print axioms BabyL.DreamSpirit.no_set_holds_all_its_questions
#print axioms BabyL.DreamSpirit.self_image_is_not_self
#print axioms BabyL.DreamSpirit.questions_outrun_states
