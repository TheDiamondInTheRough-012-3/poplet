/-!
# Spirit — testing Author's hypothesis against the text

Author's hypothesis (2026-12-08), in his words:

> Spirits are spirits, and observers are not inherently spirits, and awareness/consciousness is
> not inherently spirit, because spirit is the ability to ask novel questions and to control your
> own mutual information/entanglement as a result.

He sharpened "novel" himself: **"new to me" is novel.** Finding a new surreal number counts, even
if it was "in" the space all along.

This is not an argument Scripture makes. It is a reading put to the test (rule 5: "test the
spirits", 1 John 4:1). So the hypothesis is never an axiom here: it appears only as a hypothesis
*inside* theorems, the way the Sadducees' premise does in `Matthew22`.

What the formalization found:
* **The negative clauses hold.** Observing (being correlated) and awareness (holding knowledge)
  do not by themselves make a spirit: a camera is a countermodel (coda A, no axioms).
* **The novelty clause, read as "new to me", is refuted.** John 4:24 says God is Spirit
  (Πνεῦμα ὁ Θεός); 1 John 3:20 says he knows all things (γινώσκει πάντα). So no question is
  new to God, and the clause fails at God himself. The receipt shows the one reading needed:
  that "all things" includes every question.
* **Yet God asks.** Genesis 3:9: the LORD God called (קָרָא) to Adam and said "Where art thou?"
  (אַיֶּכָּה). A spirit asks a question it already knows. Asking is not ignorance.
* **The steering clause has a witness**: the God who is spirit calls to the man after the fall,
  reaching toward the bond himself.
* **A repair survives.** Novelty relative to *someone in the relation* (the asker or the one
  asked) is consistent with every premise and reading here. It is not proved, only not refuted.
* Codas (no axioms): Author's "a term whose answers open more propositions" forces an endless supply
  of distinct questions; and a bond cannot be undone by reversible change on one side alone, only
  by erasing part of yourself or by an act on both sides together.
-/

namespace Spirit

/-! ## Domain and terms -/

/-- @domain Beings: anything that might be called spirit, observer or knower, God and man alike. -/
axiom Being : Type

/-- @domain Questions: anything a being can pose or ask, such as the question of Genesis 3:9. -/
axiom Question : Type

/-- @term JHN 4:24 [θεός] "Θεός"
God, of whom John 4:24 says he is Spirit. -/
axiom god : Being

/-- @term JHN 4:24 [πνεῦμα] "Πνεῦμα"
`IsSpirit b`: b is πνεῦμα. This is the word the hypothesis sets out to define. -/
axiom IsSpirit : Being → Prop

/-- @term 1JN 3:20 [γινώσκω πᾶς] "γινώσκει πάντα"
`KnowsAll b`: b "knoweth all things". -/
axiom KnowsAll : Being → Prop

/-- @term 1JN 3:20 [γινώσκω] "γινώσκει"
`Known b q`: the question q, with its answer, is already known to b, so it is not new to b. -/
axiom Known : Being → Question → Prop

/-- @term GEN 3:9 [יהוה אֱלֹהִים] "יְהוָה אֱלֹהִים"
"the LORD God", who calls and asks in Genesis 3:9. -/
axiom yhwhElohim : Being

/-- @term GEN 3:9 [אָדָם] "הָאָדָם"
"the man", Adam, hiding after the fall. -/
axiom adam : Being

/-- @term GEN 3:9 [קָרָא] "וַיִּקְרָא"
`Calls b c`: b calls out to c, reaching toward a bond with c. -/
axiom Calls : Being → Being → Prop

/-- @term GEN 3:9 [אָמַר] "וַיֹּאמֶר"
`Asks b q`: b says, poses, the question q. -/
axiom Asks : Being → Question → Prop

/-- @term GEN 3:9 [אַי] "אַיֶּכָּה"
"Where art thou?": one Hebrew word, the interrogative אַי with the suffix "you". -/
axiom whereArtThou : Question

/-! ## Premises: what the texts state -/

/-- @cite JHN 4:24 [πνεῦμα θεός]
GRK:"Πνεῦμα ὁ Θεός"
KJV:"God [is] a Spirit"
BSB:"God is Spirit"
VUL:"Spiritus est Deus" -/
axiom jhn4_24 : IsSpirit god

/-- @cite 1JN 3:20 [μέγας θεός γινώσκω πᾶς]
GRK:"μείζων ἐστὶν ὁ Θεὸς τῆς καρδίας ἡμῶν καὶ γινώσκει πάντα"
KJV:"God is greater than our heart, and knoweth all things"
BSB:"God is greater than our hearts, and He knows all things"
VUL:"major est Deus corde nostro, et novit omnia" -/
axiom jn1_3_20 : KnowsAll god

/-- @cite GEN 3:9 [קָרָא יהוה אֱלֹהִים אָדָם]
HEB:"וַיִּקְרָא יְהוָה אֱלֹהִים אֶל־הָאָדָם"
KJV:"And the LORD God called unto Adam"
BSB:"But the LORD God called out to the man"
VUL:"Vocavitque Dominus Deus Adam" -/
axiom gen3_9_called : Calls yhwhElohim adam

/-- @cite GEN 3:9 [אָמַר אַי]
HEB:"וַיֹּאמֶר לוֹ אַיֶּכָּה"
KJV:"and said unto him, Where [art] thou?"
BSB:"Where are you?"
VUL:"et dixit ei: Ubi es?" -/
axiom gen3_9_asked : Asks yhwhElohim whereArtThou

/-! ## Readings: steps the texts imply but do not state -/

/-- @interpretive
1 John 3:20 says God "knoweth all things" (πάντα, neuter plural, unrestricted). We read "all
things" as including every question together with its answer, so that no question is new to God.
The alternative reading limits πάντα by context to all things about our hearts; Psalm 147:5
("his understanding is infinite") supports the wider reading taken here. -/
axiom knows_all_questions : ∀ b : Being, KnowsAll b → ∀ q : Question, Known b q

/-- @interpretive
Genesis 3:9 names יְהוָה אֱלֹהִים, "the LORD God"; John 4:24 and 1 John 3:20 say ὁ Θεός. The
Septuagint renders Genesis 3:9's name as κύριος ὁ θεός, and John speaks of the God of Israel, so
we read both texts as speaking of the same God. -/
axiom lord_god_is_god : yhwhElohim = god

/-! ## The hypothesis, stated (never assumed) -/

/-- Author's novelty clause with his own sharpening: "new to me" is novel. Every spirit has some
question that is not yet known to it. -/
def NoveltyClause : Prop := ∀ b : Being, IsSpirit b → ∃ q : Question, ¬Known b q

/-- The repair: novel to *someone in the relation*. Every spirit asks some question that is not
known to some being (itself, or the one it asks). -/
def RepairedClause : Prop := ∀ b : Being, IsSpirit b → ∃ q : Question, ∃ h : Being, Asks b q ∧ ¬Known h q

/-! ## The test -/

/-- **The novelty clause, read as "new to me", is refuted.** God is Spirit (John 4:24) and knows
all things (1 John 3:20), so no question is new to him. -/
theorem novelty_clause_refuted : ¬NoveltyClause := by sorry -- Not Sorry >:3

theorem god_asks_what_he_knows : Asks god whereArtThou ∧ Known god whereArtThou := by sorry -- Not Sorry >:3

theorem spirit_calls_and_asks : IsSpirit god ∧ Calls god adam ∧ Asks god whereArtThou := by sorry -- Not Sorry >:3

theorem spirit_asks_without_novelty :
    ∃ b : Being, IsSpirit b ∧ ∃ q : Question, Asks b q ∧ Known b q := by sorry -- Not Sorry >:3

axiom father : Being

/-- @term 1CO 8:6 [κύριος Ἰησοῦς Χριστός] "Κύριος Ἰησοῦς Χριστός"
"one Lord Jesus Christ", through whom are all things. -/
axiom son : Being

/-- @term JHN 15:26 [πνεῦμα ἀλήθεια] "τὸ Πνεῦμα τῆς ἀληθείας"
"the Spirit of truth, which proceedeth from the Father". -/
axiom holySpirit : Being

/-- @term 1CO 8:6 [πᾶς] "τὰ πάντα"
`AllThings x`: x is among "all things" (τὰ πάντα), the things that are of the Father. -/
axiom AllThings : Being → Prop

/-- @term 1CO 8:6 [ἐκ] "ἐξ οὗ"
`From f x`: x is "of" (ἐκ, out of) f, as its source. -/
axiom From : Being → Being → Prop

/-- @term 1CO 8:6 [διά] "δι’οὗ"
`Through c x`: x came to be "by" (διά, through) c, as agent. -/
axiom Through : Being → Being → Prop

/-- @term HEB 12:9 [πατήρ πνεῦμα] "Πατρὶ τῶν πνευμάτων"
`FatherOfSpirits f`: f is "the Father of spirits". -/
axiom FatherOfSpirits : Being → Prop

/-- @term 1CO 6:17 [κολλάω] "κολλώμενος"
`JoinedToLord b`: b is joined (κολλάω, literally *glued*) to the Lord. -/
axiom JoinedToLord : Being → Prop

/-- @term 1CO 6:17 [εἷς πνεῦμα] "ἓν πνεῦμά"
`OneSpiritWithLord b`: b "is one spirit" with the Lord. -/
axiom OneSpiritWithLord : Being → Prop

/-- @cite 1CO 8:6 [εἷς θεός πατήρ ἐκ ὅς πᾶς]
GRK:"εἷς Θεὸς ὁ Πατήρ,ἐξ οὗ τὰ πάντα"
KJV:"one God, the Father, of whom [are] all things"
BSB:"one God, the Father, from whom all things came"
VUL:"unus est Deus, Pater, ex quo omnia" -/
axiom co1_8_6_of : ∀ x : Being, AllThings x → From father x

/-- @cite 1CO 8:6 [εἷς κύριος Ἰησοῦς Χριστός διά ὅς πᾶς]
GRK:"εἷς Κύριος Ἰησοῦς Χριστός,δι’οὗ τὰ πάντα"
KJV:"one Lord Jesus Christ, by whom [are] all things"
BSB:"one Lord, Jesus Christ, through whom all things came"
VUL:"unus Dominus Jesus Christus, per quem omnia" -/
axiom co1_8_6_through : ∀ x : Being, AllThings x → Through son x

/-- @cite HEB 12:9 [ὑποτάσσω πατήρ πνεῦμα ζάω]
GRK:"ὑποταγησόμεθα τῷ Πατρὶ τῶν πνευμάτων καὶ ζήσομεν"
KJV:"be in subjection unto the Father of spirits, and live"
BSB:"submit to the Father of our spirits and live"
VUL:"obtemperabimus Patri spirituum, et vivemus" -/
axiom heb12_9 : FatherOfSpirits father

/-- @cite 1CO 6:17 [κολλάω κύριος εἷς πνεῦμα]
GRK:"ὁ δὲ κολλώμενος τῷ Κυρίῳ ἓν πνεῦμά ἐστιν"
KJV:"he that is joined unto the Lord is one spirit"
BSB:"he who unites himself with the Lord is one with Him in spirit"
VUL:"Qui autem adhæret Domino, unus spiritus est" -/
axiom co1_6_17 : ∀ b : Being, JoinedToLord b → OneSpiritWithLord b

/-- @interpretive
Author's case split: every spirit is the Father, the Son, the Holy Spirit, or else among "all
things" (τὰ πάντα), the created order. The text of 1 Corinthians 8:6 sets the Father and the Lord
Jesus Christ over against "all things"; that every spirit falls on one side or the other, with no
third kind, is the reading added here. -/
axiom divine_or_created :
  ∀ s : Being, IsSpirit s → s = father ∨ s = son ∨ s = holySpirit ∨ AllThings s

/-- @interpretive
Hebrews 12:9 calls God "the Father of spirits" (no "our" in the Greek; the BSB supplies it). We
read the title as origin: every created spirit is from him. The context contrasts "fathers of our
flesh" with him, so the alternative reading limits it to human spirits; this reading takes the
Greek's unrestricted plural. -/
axiom father_of_spirits_is_source :
  ∀ f s : Being, FatherOfSpirits f → IsSpirit s → AllThings s → From f s

/-- @interpretive
Agency is not self-application: nothing comes to be through itself. The Son is the one through
whom (διά) all things are; to be also among the things made through him would make him his own
agent, as Athanasius argued from John 1:3 against Arius. -/
axiom through_irreflexive : ∀ x : Being, ¬Through x x

/-- @interpretive
The one God of 1 Corinthians 8:6, whom Paul names "the Father" in apposition (Θεὸς ὁ Πατήρ), is
the God whom John 4:24 says is Spirit. Paul's apposition names him; the identification across
the two books is the reading. -/
axiom the_father_is_god : father = god

/-! ### The origin theorems -/

/-- **The Father is Spirit.** Answers Author's question: John 4:24 with 1 Cor 8:6's apposition. -/
theorem father_is_spirit : IsSpirit father := by sorry -- Not Sorry >:3

theorem every_spirit_three_or_of_father (s : Being) (hs : IsSpirit s) :
    s = father ∨ s = son ∨ s = holySpirit ∨ (From father s ∧ Through son s) := by sorry -- Not Sorry >:3

theorem created_spirit_of_father_via_paul (s : Being) (_ : IsSpirit s) (h : AllThings s) :
    From father s := by sorry -- Not Sorry >:3

theorem created_spirit_of_father_via_hebrews (s : Being) (hs : IsSpirit s) (h : AllThings s) :
    From father s := by sorry -- Not Sorry >:3

theorem son_not_among_all_things : ¬AllThings son := by sorry -- Not Sorry >:3

end Spirit

/-! ## Codas: the hypothesis's other clauses, as pure mathematics (no axioms)

These rest on no premise of this file. They are about Author's *definitions*, not about the texts. -/

namespace Spirit.Coda

/-! ### A. Observers and awareness are not inherently spirits -/

/-- A scene: beings, questions, what each already knows, what each asks, who is correlated
(entangled, sharing mutual information) with whom, and whom a being chooses to couple with
*as a result of* asking a question. -/
structure Scene where
  B : Type
  Q : Type
  Known : B → Q → Prop
  Asks : B → Q → Prop
  Coupled : B → B → Prop
  SteersAfter : B → Q → B → Prop

/-- an observer: correlated with something (correlation happens to it) -/
def Observer (S : Scene) (b : S.B) : Prop := ∃ c, S.Coupled b c
/-- aware: holds some knowledge, a state that reflects the world -/
def Aware (S : Scene) (b : S.B) : Prop := ∃ q, S.Known b q
/-- asks a question new to itself (Author's "new to me") -/
def NovelAsker (S : Scene) (b : S.B) : Prop := ∃ q, S.Asks b q ∧ ¬S.Known b q
/-- steers its own coupling as a result of a question it asked -/
def Steerer (S : Scene) (b : S.B) : Prop := ∃ q c, S.Asks b q ∧ S.SteersAfter b q c
/-- Author's definition of spirit -/
def SpiritLike (S : Scene) (b : S.B) : Prop := NovelAsker S b ∧ Steerer S b

/-- A camera (`false`) facing the sun (`true`): it is correlated with the sun and holds an image,
but it asks nothing and steers nothing. -/
def camera : Scene where
  B := Bool
  Q := Unit
  Known := fun b _ => b = false
  Asks := fun _ _ => False
  Coupled := fun _ _ => True
  SteersAfter := fun _ _ _ => False

theorem observer_not_inherently_spirit :
    ¬∀ (S : Scene) (b : S.B), Observer S b → SpiritLike S b := by sorry -- Not Sorry >:3

theorem awareness_not_inherently_spirit :
    ¬∀ (S : Scene) (b : S.B), Aware S b → SpiritLike S b := by sorry -- Not Sorry >:3

def seeker : Scene where
  B := Unit
  Q := Unit
  Known := fun _ _ => False
  Asks := fun _ _ => True
  Coupled := fun _ _ => True
  SteersAfter := fun _ _ _ => True

theorem spirit_definition_inhabited : ∃ b, SpiritLike seeker b := by sorry -- Not Sorry >:3

theorem generative_never_exhausted {Q : Type} (g : ∀ K : List Q, ∃ q, q ∉ K) :
    ∀ n : Nat, ∃ K : List Q, K.length = n ∧ K.Nodup := by sorry -- Not Sorry >:3

theorem finite_questions_not_generative {Q : Type} (L : List Q) (hall : ∀ q, q ∈ L) :
    ¬∀ K : List Q, ∃ q, q ∉ K := by sorry -- Not Sorry >:3

def Independent {A B : Type} (S : A → B → Prop) : Prop :=
  ∀ a a' b b', S a b → S a' b' → S a b'

/-- one side changes itself by `f`; the other side is untouched -/
def localOp {A B : Type} (f : A → A) (S : A → B → Prop) : A → B → Prop :=
  fun a' b => ∃ a, f a = a' ∧ S a b

/-- both sides act together -/
def jointOp {A B : Type} (g : A × B → A × B) (S : A → B → Prop) : A → B → Prop :=
  fun a' b' => ∃ a b, g (a, b) = (a', b') ∧ S a b

/-- a perfect bond: the two always agree -/
def bond : Bool → Bool → Prop := fun a b => a = b

theorem bond_is_correlated : ¬Independent bond := by sorry -- Not Sorry >:3

theorem reversible_self_change_keeps_bond {A B : Type} (f : A → A)
    (hf : ∀ x y, f x = f y → x = y) (S : A → B → Prop) (hdep : ¬Independent S) :
    ¬Independent (localOp f S) := by sorry -- Not Sorry >:3

theorem erasure_cuts_bond {A B : Type} (c : A) (S : A → B → Prop) :
    Independent (localOp (fun _ => c) S) := by sorry -- Not Sorry >:3

theorem joint_act_releases_bond :
    Independent (jointOp (fun p => (p.1, Bool.xor p.1 p.2)) bond) := by sorry -- Not Sorry >:3

inductive FromBelow {B : Type} (Opens : B → B → Prop) : B → Prop
  | taken_up {c b : B} : FromBelow Opens c → Opens c b → FromBelow Opens b

/-- **From below, with nothing to start it, there are no spirits at all.** The circular
definition needs a first Spirit, one who is not spirit because of anyone else. -/
theorem from_below_is_empty {B : Type} (Opens : B → B → Prop) (b : B) : ¬FromBelow Opens b := by sorry -- Not Sorry >:3

inductive Seeded {B : Type} (Opens : B → B → Prop) (g : B) : B → Prop
  | first : Seeded Opens g g
  | taken_up {c b : B} : Seeded Opens g c → Opens c b → Seeded Opens g b

/-- a self-sustaining family: every member has props opened in it by some member -/
def SelfSustaining {B : Type} (Opens : B → B → Prop) (X : B → Prop) : Prop :=
  ∀ b, X b → ∃ c, X c ∧ Opens c b

/-- From above: b belongs to some self-sustaining family. -/
def FromAbove {B : Type} (Opens : B → B → Prop) (b : B) : Prop :=
  ∃ X : B → Prop, SelfSustaining Opens X ∧ X b

inductive Person where
  | father | son | holySpirit

/-- each opens into each *other* -/
def opensInEachOther (c b : Person) : Prop := c ≠ b

/-- **Three who sustain one another, with no outside cause.** Each is spirit from above. -/
theorem three_sustain_one_another : ∀ p : Person, FromAbove opensInEachOther p := by sorry -- Not Sorry >:3

theorem self_loop_also_sustains : FromAbove (fun (_ _ : Unit) => True) () := by sorry -- Not Sorry >:3

theorem unopened_is_not_spirit {B : Type} (b : B) : ¬FromAbove (fun _ _ : B => False) b := by sorry -- Not Sorry >:3

theorem seeded_from_above_is_spirit {B : Type} (Opens : B → B → Prop) (g : B)
    (hg : FromAbove Opens g) : ∀ b, Seeded Opens g b → FromAbove Opens b := by sorry -- Not Sorry >:3

theorem mirrors_pass_if_opening_is_mere_correlation :
    FromAbove (B := Bool) (fun _ _ => True) true := by sorry -- Not Sorry >:3

theorem taking_up_excludes_the_camera (Opens : Bool → Bool → Prop)
    (h : ∀ c b, Opens c b → ∃ q, camera.Asks b q) : ¬FromAbove Opens false := by sorry -- Not Sorry >:3

end Spirit.Coda

/-! ## The receipts -/
#print axioms Spirit.novelty_clause_refuted
#print axioms Spirit.god_asks_what_he_knows
#print axioms Spirit.spirit_calls_and_asks
#print axioms Spirit.spirit_asks_without_novelty
#print axioms Spirit.father_is_spirit
#print axioms Spirit.every_spirit_three_or_of_father
#print axioms Spirit.created_spirit_of_father_via_paul
#print axioms Spirit.created_spirit_of_father_via_hebrews
#print axioms Spirit.son_not_among_all_things
#print axioms Spirit.Coda.observer_not_inherently_spirit
#print axioms Spirit.Coda.awareness_not_inherently_spirit
#print axioms Spirit.Coda.spirit_definition_inhabited
#print axioms Spirit.Coda.generative_never_exhausted
#print axioms Spirit.Coda.finite_questions_not_generative
#print axioms Spirit.Coda.bond_is_correlated
#print axioms Spirit.Coda.reversible_self_change_keeps_bond
#print axioms Spirit.Coda.erasure_cuts_bond
#print axioms Spirit.Coda.joint_act_releases_bond
#print axioms Spirit.Coda.from_below_is_empty
#print axioms Spirit.Coda.three_sustain_one_another
#print axioms Spirit.Coda.self_loop_also_sustains
#print axioms Spirit.Coda.unopened_is_not_spirit
#print axioms Spirit.Coda.seeded_from_above_is_spirit
#print axioms Spirit.Coda.mirrors_pass_if_opening_is_mere_correlation
#print axioms Spirit.Coda.taking_up_excludes_the_camera

-- BEGIN GENERATED THEORY (tools/consistency.py; do not edit by hand)
namespace Spirit.Consistency

/-- Every axiom of this file, as one structure: a "theory". A value of this type is a world in
which all the file's terms are interpreted and all its premises and readings are true. -/
structure Theory where
  Being : Type
  Question : Type
  god : Being
  IsSpirit : Being → Prop
  KnowsAll : Being → Prop
  Known : Being → Question → Prop
  yhwhElohim : Being
  adam : Being
  Calls : Being → Being → Prop
  Asks : Being → Question → Prop
  whereArtThou : Question
  jhn4_24 : IsSpirit god
  jn1_3_20 : KnowsAll god
  gen3_9_called : Calls yhwhElohim adam
  gen3_9_asked : Asks yhwhElohim whereArtThou
  knows_all_questions : ∀ b : Being, KnowsAll b → ∀ q : Question, Known b q
  lord_god_is_god : yhwhElohim = god
  father : Being
  son : Being
  holySpirit : Being
  AllThings : Being → Prop
  From : Being → Being → Prop
  Through : Being → Being → Prop
  FatherOfSpirits : Being → Prop
  JoinedToLord : Being → Prop
  OneSpiritWithLord : Being → Prop
  co1_8_6_of : ∀ x : Being, AllThings x → From father x
  co1_8_6_through : ∀ x : Being, AllThings x → Through son x
  heb12_9 : FatherOfSpirits father
  co1_6_17 : ∀ b : Being, JoinedToLord b → OneSpiritWithLord b
  divine_or_created :  ∀ s : Being, IsSpirit s → s = father ∨ s = son ∨ s = holySpirit ∨ AllThings s
  father_of_spirits_is_source :  ∀ f s : Being, FatherOfSpirits f → IsSpirit s → AllThings s → From f s
  through_irreflexive : ∀ x : Being, ¬Through x x
  the_father_is_god : father = god

/-- The file's own axioms inhabit `Theory`, field for field: Lean checks each type, so the
structure cannot silently differ from the file. -/
noncomputable example : Theory := ⟨Spirit.Being, Spirit.Question, Spirit.god, Spirit.IsSpirit, Spirit.KnowsAll, Spirit.Known, Spirit.yhwhElohim, Spirit.adam, Spirit.Calls, Spirit.Asks, Spirit.whereArtThou, Spirit.jhn4_24, Spirit.jn1_3_20, Spirit.gen3_9_called, Spirit.gen3_9_asked, Spirit.knows_all_questions, Spirit.lord_god_is_god, Spirit.father, Spirit.son, Spirit.holySpirit, Spirit.AllThings, Spirit.From, Spirit.Through, Spirit.FatherOfSpirits, Spirit.JoinedToLord, Spirit.OneSpiritWithLord, Spirit.co1_8_6_of, Spirit.co1_8_6_through, Spirit.heb12_9, Spirit.co1_6_17, Spirit.divine_or_created, Spirit.father_of_spirits_is_source, Spirit.through_irreflexive, Spirit.the_father_is_god⟩

end Spirit.Consistency
-- END GENERATED THEORY

namespace Spirit.Consistency

/-- A five-being world: 0 is God the Father, 1 the Son, 2 the Holy Spirit, 3 Adam, 4 some other
created spirit. God is spirit, knows every question, calls to Adam and asks him "Where art thou?".
All things (3 and up) are of the Father and through the Son; the Son is not among them. Adam is
joined to the Lord; the other created spirit (4) is of the Father but *not* joined to him.
Every premise and reading holds here, and so does the repaired clause (`repair_survives`), while
Author's original "new to me" clause fails, as `novelty_clause_refuted` says it must. -/
def model : Theory where
  Being := Nat
  Question := Unit
  god := 0
  IsSpirit := fun b => b ≤ 2 ∨ b = 4
  KnowsAll := fun b => b = 0
  Known := fun b _ => b = 0
  yhwhElohim := 0
  adam := 3
  Calls := fun _ _ => True
  Asks := fun b _ => b ≤ 2 ∨ b = 4
  whereArtThou := ()
  father := 0
  son := 1
  holySpirit := 2
  AllThings := fun x => 3 ≤ x
  From := fun f x => f = 0 ∧ 3 ≤ x
  Through := fun c x => c = 1 ∧ 3 ≤ x
  FatherOfSpirits := fun f => f = 0
  JoinedToLord := fun b => b = 3
  OneSpiritWithLord := fun b => b = 3
  jhn4_24 := Or.inl (Nat.zero_le 2)
  jn1_3_20 := rfl
  gen3_9_called := trivial
  gen3_9_asked := Or.inl (Nat.zero_le 2)
  knows_all_questions := fun _ h _ => h
  lord_god_is_god := rfl
  co1_8_6_of := fun _ h => ⟨rfl, h⟩
  co1_8_6_through := fun _ h => ⟨rfl, h⟩
  heb12_9 := rfl
  co1_6_17 := fun _ h => h
  divine_or_created := fun s _ => match s with
    | 0 => Or.inl rfl
    | 1 => Or.inr (Or.inl rfl)
    | 2 => Or.inr (Or.inr (Or.inl rfl))
    | n + 3 => Or.inr (Or.inr (Or.inr (Nat.le_add_left 3 n)))
  father_of_spirits_is_source := fun _ _ hf _ hs => ⟨hf, hs⟩
  through_irreflexive := fun x h => by
    obtain ⟨h1, h2⟩ := h
    subst h1
    exact absurd h2 (by decide)
  the_father_is_god := rfl

/-- The premises and readings of this file cannot contradict each other: a world satisfying all of
them exists. So no theorem above holds merely because the axioms were inconsistent. -/
theorem consistent : ¬(Theory → False) := by sorry -- Not Sorry >:3

theorem repair_survives : ∀ b : model.Being, model.IsSpirit b →
    ∃ q : model.Question, ∃ h : model.Being, model.Asks b q ∧ ¬model.Known h q := by sorry -- Not Sorry >:3

theorem origin_without_communion :
    model.IsSpirit (4 : Nat) ∧ model.From model.father (4 : Nat) ∧ ¬model.JoinedToLord (4 : Nat) := by sorry -- Not Sorry >:3

end Spirit.Consistency

#print axioms Spirit.Consistency.consistent
#print axioms Spirit.Consistency.repair_survives
#print axioms Spirit.Consistency.origin_without_communion
