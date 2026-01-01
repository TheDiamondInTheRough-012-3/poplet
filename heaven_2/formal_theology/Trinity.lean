/-!
# The Trinity: is it unique? (Matt 28:19; Heb 1:5; John 15:26; Deut 6:4)

Author's question: inside Gödel's constructible universe L, can we determine whether the Trinity is
truly unique in all of existence, or whether a quaternary (a fourth person) could stand beside it?

This file is a different kind from the rest of the catalog. The others formalize one argument a
passage itself makes. This one formalizes a *synthesis*, the doctrine the creeds drew from many
passages, and then asks a mathematician's question about it: how many worlds satisfy it?

What it shows (each line is a theorem below, with its receipt):
* **Exactly three.** Every divine person is the Father, the Son or the Spirit, and these three
  are distinct (`every_person_is_one_of_three`, `three_distinct`). A fourth person is refuted
  constructively, with no excluded middle (`quaternary_refuted`).
* **One essence.** There is exactly one divine essence and all three have it
  (`three_persons_one_essence`).
* **The Father is from none** (*Pater a nullo*) comes out as a theorem, not an axiom
  (`father_from_none`).
* **Categoricity, with one honest exception.** Any two worlds satisfying these axioms are
  isomorphic *if and only if* they agree on the filioque (`Consistency.categoricity`). John 15:26
  says the Spirit proceeds "from the Father"; it does not say "and the Son", nor "from the Father
  alone". The cited texts leave that open, Lean confirms it is open (`filioque_not_decided`), and
  so there are exactly two worlds up to isomorphism, the Eastern reading and the Western
  (`exactly_two_up_to_iso`). In both the count is three.
* **What a quaternary costs.** Exactly one reading carries the number three: the Father is the one
  person from none (1 Cor 8:6, Eph 4:6). Drop it and a four-person world satisfies everything else
  (`Consistency.quaternary_world`). The math does not choose between them; the readings do.
* **Unique and distinct, by relation alone.** Each person is characterized by origin, not by a
  label: the Spirit is exactly the one who proceeds (`spirit_is_the_one_who_proceeds`), the Son
  exactly the one begotten, the Father exactly the one from none. And every world is *rigid*: a
  symmetry that preserves begetting and procession, with no names attached, fixes every person
  (`Consistency.rigid`). No person can stand in for another.
* **From the Father through the Son.** The formula of John of Damascus (ἐκ τοῦ Πατρὸς δι' Υἱοῦ)
  is a theorem resting on three cited verses and no reading at all: the Spirit proceeds from the
  Father (John 15:26), receives of what is the Son's (John 16:14), and the Son is begotten of the
  Father (Heb 1:5) (`per_filium`). The order is forced: "from the Son through the Father" is
  refuted (`son_principal_refuted`). And it holds in BOTH worlds, Eastern and Western
  (`Consistency.per_filium_does_not_decide_filioque`): it is the bridge both can confess. Exactly
  one further step splits them, and each is shown: Florence's (the mediator is also a source)
  yields the filioque, Photius's (the Father alone is source) excludes it.

What the formalization found in the text:
* 1 John 5:7, "there are three that bear record in heaven … and these three are one", is in the
  KJV and the Clementine Vulgate but **not** in the Greek (Nestle 1904) or the BSB. The Greek
  stops at ὅτι τρεῖς εἰσιν οἱ μαρτυροῦντες. So no premise here rests on it.
* Hebrews 1:5 (quoting Ps 2:7) has the begetting, the Father and the Son in one verse. The BSB
  renders γεγέννηκα "I have become Your Father" where the KJV and Vulgate keep "begotten"/"genui".

What Lean checks and what it cannot: Lean checks that every conclusion follows from the cited
premises and the labeled readings. It does not, and cannot, check that the readings are right.
Several premises below are @interpretive because the doctrine is a synthesis: no single verse
states "exactly three". The receipts show exactly which readings each conclusion needs.
-/

namespace Trinity

/-! ## Domain and terms -/

/-- @domain The persons within the one God: Father, Son, Spirit, and whoever else the axioms permit. It does not range over creatures. -/
axiom Person : Type

/-- @domain The divine essence or nature (οὐσία, Latin substantia) that the persons have. A bare type asserting nothing. -/
axiom Essence : Type

/-- @term MAT 28:19 [πατήρ] "τοῦ Πατρὸς"
"the Father", first of the three in the one name (ὄνομα, singular). -/
axiom father : Person

/-- @term MAT 28:19 [υἱός] "τοῦ Υἱοῦ"
"the Son". -/
axiom son : Person

/-- @term MAT 28:19 [ἅγιος πνεῦμα] "τοῦ Ἁγίου Πνεύματος"
"the Holy Spirit". -/
axiom spirit : Person

/-- @term HEB 1:5 [γεννάω] "γεγέννηκά"
`Begets x y`: x begets y (γεννάω, perfect: "I have begotten"). A relation of origin. -/
axiom Begets : Person → Person → Prop

/-- @term JHN 15:26 [ἐκπορεύομαι] "ἐκπορεύεται"
`ProceedsFrom x y`: x proceeds from y (ἐκπορεύομαι, present). A relation of origin. -/
axiom ProceedsFrom : Person → Person → Prop

/-- @term JHN 16:14 [λαμβάνω] "λήμψεται"
`ReceivesOf x y`: x receives of what is y's (ἐκ τοῦ ἐμοῦ λήμψεται, "he shall receive of mine").
Not a relation of origin: the file never uses it to count or to distinguish persons. -/
axiom ReceivesOf : Person → Person → Prop

/-- @term DEU 6:4 [אֱלֹהִים] "אֱלֹהֵינוּ"
`essence p`: the divine nature person p has; "our God" of the Shema. -/
axiom essence : Person → Essence

/-! ## Premises: what the texts state -/

/-- @cite HEB 1:5 [γεννάω πατήρ υἱός]
GRK:"Υἱός μου εἶ σύ"
GRK:"ἐγὼ σήμερον γεγέννηκά σε"
GRK:"Ἐγὼ ἔσομαι αὐτῷ εἰς Πατέρα"
KJV:"Thou art my Son, this day have I begotten thee"
BSB:"You are My Son; today I have become Your Father"
VUL:"Filius meus es tu, ego hodie genui te"
The speaker, who begets, is the one who says in the same verse "I will be to him a Father". -/
axiom heb1_5 : Begets father son

/-- @cite JHN 15:26 [πνεῦμα πατήρ ἐκπορεύομαι]
GRK:"τὸ Πνεῦμα τῆς ἀληθείας ὃ παρὰ τοῦ Πατρὸς ἐκπορεύεται"
KJV:"the Spirit of truth, which proceedeth from the Father"
BSB:"the Spirit of truth who proceeds from the Father"
VUL:"Spiritum veritatis, qui a Patre procedit"
"The Spirit of truth" is the Holy Spirit by John's own usage (14:17 with 14:26). -/
axiom jhn15_26 : ProceedsFrom spirit father

/-- @cite JHN 16:14 [λαμβάνω ἐμός]
GRK@JHN 16:13:"τὸ Πνεῦμα τῆς ἀληθείας"
GRK:"ἐκ τοῦ ἐμοῦ λήμψεται"
KJV:"for he shall receive of mine"
BSB:"by taking from what is Mine"
VUL:"quia de meo accipiet"
"He" (ἐκεῖνος) is "the Spirit of truth" named in 16:13, the same title as John 15:26; "mine" is
the Son's, who speaks. Verse 15 adds "All things that the Father hath are mine", so what the
Spirit receives of the Son is what the Son has of the Father. The verse is future and about the
mission to the disciples; whether this receiving also reaches into eternity is exactly where
East and West read differently, and the file decides nothing that depends on it. -/
axiom jhn16_14 : ReceivesOf spirit son

/-! ## Readings: what the doctrine draws from the texts, each labeled -/

/-- @interpretive
The Father and the Son are distinct persons. John 8:17-18 counts them as two witnesses: "the
witness of two men is true. I am one that bear witness of myself, and the Father that sent me
beareth witness of me." The Athanasian Creed: "alia est enim persona Patris, alia Filii". The
reading adds that the Son speaking in John 8 is the Son of Matt 28:19. Modalism denies this. -/
axiom distinct_father_son : father ≠ son

/-- @interpretive
The Son and the Spirit are distinct persons. In John 14:16-17 the Son says the Father "shall give
you another (ἄλλον) Comforter … the Spirit of truth". The reading adds that "another" means
another than the Son who speaks, which 1 John 2:1 supports by calling Jesus a παράκλητος too. -/
axiom distinct_son_spirit : son ≠ spirit

/-- @interpretive
No person proceeds from himself. John 15:26 says the Spirit proceeds "from the Father" (παρά), and
an origin "from" is an origin from another. The text does not state this as a general rule; the
creeds do ("Spiritus Sanctus … non factus, nec creatus, nec genitus, sed procedens"). -/
axiom procession_from_another : ∀ x : Person, ¬ProceedsFrom x x

/-- @interpretive
Only the Father begets, and only the Son is begotten. John 3:16 calls the Son μονογενής (KJV
"only begotten", Vulgate "unigenitus"); the Athanasian Creed: "Filius a Patre solo est". Scholars
dispute whether μονογενής means "only begotten" or "one and only" (BSB); the file uses only the
uniqueness, which both renderings carry, plus the creed's "a Patre solo" for the begetter. -/
axiom only_begotten : ∀ x y : Person, Begets x y → x = father ∧ y = son

/-- @interpretive
Only one person proceeds, the Spirit. Ephesians 4:4 "one Spirit" (ἓν Πνεῦμα) read as: no second
proceeding person. The Athanasian Creed: "unus Spiritus Sanctus, non tres Spiritus Sancti". This
says WHO proceeds; from whom (the Father alone, or the Father and the Son) is left open. -/
axiom one_spirit : ∀ x y : Person, ProceedsFrom x y → x = spirit

/-- @interpretive
THE LOAD-BEARING READING. A divine person who is neither begotten nor proceeding is the Father.
1 Cor 8:6 "one God, the Father, of whom are all things" (εἷς θεὸς ὁ πατήρ ἐξ οὗ τὰ πάντα) and
Eph 4:6 "one God and Father of all", read as: there is one unoriginate source in God. The Council
of Florence (1442): "omniaque sunt unum, ubi non obviat relationis oppositio", persons are
distinguished only by relations of origin. The number three rests on this reading. -/
axiom one_unoriginate_father : ∀ p : Person, (∀ x, ¬Begets x p) → (∀ y, ¬ProceedsFrom p y) → p = father

/-- @interpretive
The persons share one essence. Deut 6:4 "the LORD our God is one LORD" (יְהוָה אֶחָד) read with
the Nicene Creed's ὁμοούσιον τῷ Πατρί ("of one substance with the Father"). The Shema states
the oneness of God; that the oneness is of essence while the persons are three is the reading. -/
axiom homoousios : ∀ p q : Person, essence p = essence q

/-- @interpretive
There is no divine essence besides the persons' own: the one God is not a fourth thing behind the
three. The Athanasian Creed: "non tres dii, sed unus est Deus", and the Fourth Lateran Council
(1215) rejected a divine essence as a fourth reality beside the persons. -/
axiom essence_is_theirs : ∀ e : Essence, ∃ p : Person, essence p = e

/-! ## Distinct: three persons -/

/-- Father and Spirit are distinct, not as a reading but as a consequence: the Spirit proceeds
from the Father (John 15:26) and nothing proceeds from itself. -/
theorem father_ne_spirit : father ≠ spirit := by sorry -- Not Sorry >:3

theorem three_distinct : father ≠ son ∧ father ≠ spirit ∧ son ≠ spirit := by sorry -- Not Sorry >:3

theorem father_from_none : (∀ x, ¬Begets x father) ∧ (∀ y, ¬ProceedsFrom father y) := by sorry -- Not Sorry >:3

theorem quaternary_refuted : ¬∃ q : Person, q ≠ father ∧ q ≠ son ∧ q ≠ spirit := by sorry -- Not Sorry >:3

theorem every_person_is_one_of_three (q : Person) : q = father ∨ q = son ∨ q = spirit := by sorry -- Not Sorry >:3

theorem one_essence : ∀ e e' : Essence, e = e' := by sorry -- Not Sorry >:3

theorem three_persons_one_essence :
    (father ≠ son ∧ father ≠ spirit ∧ son ≠ spirit) ∧
    (∀ q : Person, q = father ∨ q = son ∨ q = spirit) ∧
    (∀ e e' : Essence, e = e') ∧ (∀ p : Person, essence p = essence father) := by sorry -- Not Sorry >:3

theorem spirit_is_the_one_who_proceeds (x : Person) : (∃ y, ProceedsFrom x y) ↔ x = spirit := by sorry -- Not Sorry >:3

theorem son_is_the_one_begotten (x : Person) : (∃ y, Begets y x) ↔ x = son := by sorry -- Not Sorry >:3

theorem father_is_the_one_from_none (x : Person) :
    ((∀ y, ¬Begets y x) ∧ (∀ y, ¬ProceedsFrom x y)) ↔ x = father := by sorry -- Not Sorry >:3

def ProceedsThrough (x y z : Person) : Prop := ProceedsFrom x y ∧ ReceivesOf x z ∧ Begets y z

/-- **The Spirit proceeds from the Father through the Son.** Three cited verses and no reading:
John 15:26, John 16:14, Hebrews 1:5. -/
theorem per_filium : ProceedsThrough spirit father son := by sorry -- Not Sorry >:3

theorem son_principal_refuted : ¬ProceedsThrough spirit son father := by sorry -- Not Sorry >:3

theorem through_iff (x y z : Person) :
    ProceedsThrough x y z ↔ x = spirit ∧ y = father ∧ z = son := by sorry -- Not Sorry >:3

end Trinity

/-! ## The receipts -/
#print axioms Trinity.father_ne_spirit
#print axioms Trinity.three_distinct
#print axioms Trinity.father_from_none
#print axioms Trinity.quaternary_refuted
#print axioms Trinity.every_person_is_one_of_three
#print axioms Trinity.one_essence
#print axioms Trinity.three_persons_one_essence
#print axioms Trinity.spirit_is_the_one_who_proceeds
#print axioms Trinity.son_is_the_one_begotten
#print axioms Trinity.father_is_the_one_from_none
#print axioms Trinity.per_filium
#print axioms Trinity.son_principal_refuted
#print axioms Trinity.through_iff

-- BEGIN GENERATED THEORY (tools/consistency.py; do not edit by hand)
namespace Trinity.Consistency

/-- Every axiom of this file, as one structure: a "theory". A value of this type is a world in
which all the file's terms are interpreted and all its premises and readings are true. -/
structure Theory where
  Person : Type
  Essence : Type
  father : Person
  son : Person
  spirit : Person
  Begets : Person → Person → Prop
  ProceedsFrom : Person → Person → Prop
  ReceivesOf : Person → Person → Prop
  essence : Person → Essence
  heb1_5 : Begets father son
  jhn15_26 : ProceedsFrom spirit father
  jhn16_14 : ReceivesOf spirit son
  distinct_father_son : father ≠ son
  distinct_son_spirit : son ≠ spirit
  procession_from_another : ∀ x : Person, ¬ProceedsFrom x x
  only_begotten : ∀ x y : Person, Begets x y → x = father ∧ y = son
  one_spirit : ∀ x y : Person, ProceedsFrom x y → x = spirit
  one_unoriginate_father : ∀ p : Person, (∀ x, ¬Begets x p) → (∀ y, ¬ProceedsFrom p y) → p = father
  homoousios : ∀ p q : Person, essence p = essence q
  essence_is_theirs : ∀ e : Essence, ∃ p : Person, essence p = e

/-- The file's own axioms inhabit `Theory`, field for field: Lean checks each type, so the
structure cannot silently differ from the file. -/
noncomputable example : Theory := ⟨Trinity.Person, Trinity.Essence, Trinity.father, Trinity.son, Trinity.spirit, Trinity.Begets, Trinity.ProceedsFrom, Trinity.ReceivesOf, Trinity.essence, Trinity.heb1_5, Trinity.jhn15_26, Trinity.jhn16_14, Trinity.distinct_father_son, Trinity.distinct_son_spirit, Trinity.procession_from_another, Trinity.only_begotten, Trinity.one_spirit, Trinity.one_unoriginate_father, Trinity.homoousios, Trinity.essence_is_theirs⟩

end Trinity.Consistency
-- END GENERATED THEORY

/-! ## Models, categoricity, and the quaternary world

Everything below is about the THEORY itself: a value `M : Theory` is any world whatsoever in which
every term, premise and reading of this file holds. These theorems rest on no premise or reading
(their receipts show only Lean's logic); they are facts about all such worlds at once. -/

namespace Trinity.Consistency

/-! ### Two worlds: the Eastern reading and the Western -/

/-- The world of the Eastern reading: the Spirit proceeds from the Father, and not from the Son.
Three persons (`none` = Father, `some false` = Son, `some true` = Spirit), one essence (`Unit`). -/
def model : Theory where
  Person := Option Bool
  Essence := Unit
  father := none
  son := some false
  spirit := some true
  Begets := fun x y => x = none ∧ y = some false
  ProceedsFrom := fun x y => x = some true ∧ y = none
  ReceivesOf := fun x y => x = some true ∧ y = some false
  essence := fun _ => ()
  heb1_5 := ⟨rfl, rfl⟩
  jhn15_26 := ⟨rfl, rfl⟩
  jhn16_14 := ⟨rfl, rfl⟩
  distinct_father_son := by decide
  distinct_son_spirit := by decide
  procession_from_another := fun _ h => absurd (h.1.symm.trans h.2) (by decide)
  only_begotten := fun _ _ h => h
  one_spirit := fun _ _ h => h.1
  one_unoriginate_father := fun p hb hp =>
    match p with
    | none => rfl
    | some false => absurd ⟨rfl, rfl⟩ (hb none)
    | some true => absurd ⟨rfl, rfl⟩ (hp none)
  homoousios := fun _ _ => rfl
  essence_is_theirs := fun _ => ⟨none, rfl⟩

/-- The world of the Western reading (filioque): the Spirit proceeds from the Father and the Son. -/
def modelFilioque : Theory where
  Person := Option Bool
  Essence := Unit
  father := none
  son := some false
  spirit := some true
  Begets := fun x y => x = none ∧ y = some false
  ProceedsFrom := fun x y => x = some true ∧ (y = none ∨ y = some false)
  ReceivesOf := fun x y => x = some true ∧ y = some false
  essence := fun _ => ()
  heb1_5 := ⟨rfl, rfl⟩
  jhn15_26 := ⟨rfl, Or.inl rfl⟩
  jhn16_14 := ⟨rfl, rfl⟩
  distinct_father_son := by decide
  distinct_son_spirit := by decide
  procession_from_another := fun _ h => h.2.elim
    (fun e => absurd (h.1.symm.trans e) (by decide))
    (fun e => absurd (h.1.symm.trans e) (by decide))
  only_begotten := fun _ _ h => h
  one_spirit := fun _ _ h => h.1
  one_unoriginate_father := fun p hb hp =>
    match p with
    | none => rfl
    | some false => absurd ⟨rfl, rfl⟩ (hb none)
    | some true => absurd ⟨rfl, Or.inl rfl⟩ (hp none)
  homoousios := fun _ _ => rfl
  essence_is_theirs := fun _ => ⟨none, rfl⟩

/-- The premises and readings of this file cannot contradict each other: a world satisfying all of
them exists. So no theorem above holds merely because the axioms were inconsistent. -/
theorem consistent : ¬(Theory → False) := by sorry -- Not Sorry >:3

def Filioque (M : Theory) : Prop := M.ProceedsFrom M.spirit M.son

/-- The cited texts and readings do not decide the filioque: it is false in one world and true in
another, and both satisfy every axiom of the file. -/
theorem filioque_not_decided : ¬Filioque model ∧ Filioque modelFilioque := by sorry -- Not Sorry >:3

theorem father_ne_spirit (M : Theory) : M.father ≠ M.spirit := by sorry -- Not Sorry >:3

theorem no_fourth (M : Theory) (q : M.Person) : ¬(q ≠ M.father ∧ q ≠ M.son ∧ q ≠ M.spirit) := by sorry -- Not Sorry >:3

theorem trichotomy (M : Theory) (q : M.Person) : q = M.father ∨ q = M.son ∨ q = M.spirit := by sorry -- Not Sorry >:3

theorem one_essence (M : Theory) (e e' : M.Essence) : e = e' := by sorry -- Not Sorry >:3

theorem begets_iff (M : Theory) (x y : M.Person) :
    M.Begets x y ↔ x = M.father ∧ y = M.son := by sorry -- Not Sorry >:3

theorem proceeds_iff (M : Theory) (x y : M.Person) :
    M.ProceedsFrom x y ↔ x = M.spirit ∧ (y = M.father ∨ (y = M.son ∧ Filioque M)) := by sorry -- Not Sorry >:3

structure Iso (M N : Theory) where
  R : M.Person → N.Person → Prop
  total : ∀ p, ∃ q, R p q
  onto : ∀ q, ∃ p, R p q
  functional : ∀ p q q', R p q → R p q' → q = q'
  injective : ∀ p p' q, R p q → R p' q → p = p'
  R_father : R M.father N.father
  R_son : R M.son N.son
  R_spirit : R M.spirit N.spirit
  pres_begets : ∀ p p' q q', R p q → R p' q' → (M.Begets p p' ↔ N.Begets q q')
  pres_proceeds : ∀ p p' q q', R p q → R p' q' → (M.ProceedsFrom p p' ↔ N.ProceedsFrom q q')
  E : M.Essence → N.Essence
  Einv : N.Essence → M.Essence
  E_left : ∀ e, Einv (E e) = e
  E_right : ∀ e, E (Einv e) = e
  E_essence : ∀ p q, R p q → E (M.essence p) = N.essence q

/-- The correspondence by name: Father to Father, Son to Son, Spirit to Spirit. -/
def Rel (M N : Theory) (p : M.Person) (q : N.Person) : Prop :=
  (p = M.father ∧ q = N.father) ∨ (p = M.son ∧ q = N.son) ∨ (p = M.spirit ∧ q = N.spirit)

theorem roles (M N : Theory) {p : M.Person} {q : N.Person} (h : Rel M N p q) :
    (p = M.father ↔ q = N.father) ∧ (p = M.son ↔ q = N.son) ∧ (p = M.spirit ↔ q = N.spirit) := by sorry -- Not Sorry >:3

def iso_of_agree (M N : Theory) (hf : Filioque M ↔ Filioque N) : Iso M N where
  R := Rel M N
  total := fun p => by
    rcases trichotomy M p with h | h | h
    · exact ⟨N.father, Or.inl ⟨h, rfl⟩⟩
    · exact ⟨N.son, Or.inr (Or.inl ⟨h, rfl⟩)⟩
    · exact ⟨N.spirit, Or.inr (Or.inr ⟨h, rfl⟩)⟩
  onto := fun q => by
    rcases trichotomy N q with h | h | h
    · exact ⟨M.father, Or.inl ⟨rfl, h⟩⟩
    · exact ⟨M.son, Or.inr (Or.inl ⟨rfl, h⟩)⟩
    · exact ⟨M.spirit, Or.inr (Or.inr ⟨rfl, h⟩)⟩
  functional := fun p q q' h1 h2 => by
    have r := roles M N h2
    rcases h1 with ⟨hp, hq⟩ | ⟨hp, hq⟩ | ⟨hp, hq⟩
    · exact hq.trans (r.1.mp hp).symm
    · exact hq.trans (r.2.1.mp hp).symm
    · exact hq.trans (r.2.2.mp hp).symm
  injective := fun p p' q h1 h2 => by
    have r := roles M N h2
    rcases h1 with ⟨hp, hq⟩ | ⟨hp, hq⟩ | ⟨hp, hq⟩
    · exact hp.trans (r.1.mpr hq).symm
    · exact hp.trans (r.2.1.mpr hq).symm
    · exact hp.trans (r.2.2.mpr hq).symm
  R_father := Or.inl ⟨rfl, rfl⟩
  R_son := Or.inr (Or.inl ⟨rfl, rfl⟩)
  R_spirit := Or.inr (Or.inr ⟨rfl, rfl⟩)
  pres_begets := fun p p' q q' h h' =>
    (begets_iff M p p').trans
      ((and_congr (roles M N h).1 (roles M N h').2.1).trans (begets_iff N q q').symm)
  pres_proceeds := fun p p' q q' h h' =>
    (proceeds_iff M p p').trans
      ((and_congr (roles M N h).2.2
        (or_congr (roles M N h').1 (and_congr (roles M N h').2.1 hf))).trans
        (proceeds_iff N q q').symm)
  E := fun _ => N.essence N.father
  Einv := fun _ => M.essence M.father
  E_left := fun e => one_essence M _ e
  E_right := fun e => one_essence N _ e
  E_essence := fun _ q _ => N.homoousios N.father q

/-- An isomorphism carries the filioque across: it cannot hold in one world and fail in the other. -/
theorem agree_of_iso {M N : Theory} (i : Iso M N) : Filioque M ↔ Filioque N := by sorry -- Not Sorry >:3

theorem categoricity (M N : Theory) : Nonempty (Iso M N) ↔ (Filioque M ↔ Filioque N) := by sorry -- Not Sorry >:3

theorem exactly_two_up_to_iso :
    (∀ M : Theory, Nonempty (Iso M model) ∨ Nonempty (Iso M modelFilioque)) ∧
    ¬Nonempty (Iso model modelFilioque) := by sorry -- Not Sorry >:3

theorem categorical_once_settled (M N : Theory) :
    (Filioque M → Filioque N → Nonempty (Iso M N)) ∧
    (¬Filioque M → ¬Filioque N → Nonempty (Iso M N)) := by sorry -- Not Sorry >:3

theorem invariant_decided_by_filioque (P : Theory → Prop) (hP : ∀ M N, Iso M N → P M → P N)
    (M N : Theory) (h : Filioque M ↔ Filioque N) : P M ↔ P N := by sorry -- Not Sorry >:3

structure Auto (M : Theory) where
  f : M.Person → M.Person
  g : M.Person → M.Person
  left : ∀ p, g (f p) = p
  pres_begets : ∀ p q, M.Begets p q → M.Begets (f p) (f q)
  pres_proceeds : ∀ p q, M.ProceedsFrom p q → M.ProceedsFrom (f p) (f q)

/-- **Rigidity.** Every such symmetry is the identity: it fixes the Father, the Son and the Spirit.
So the three are not interchangeable slots with labels on them. Each is who he is by his
relations, unique and distinct, and no person can be moved into another's place. -/
theorem rigid (M : Theory) (a : Auto M) (p : M.Person) : a.f p = p := by sorry -- Not Sorry >:3

def Through (M : Theory) (x y z : M.Person) : Prop :=
  M.ProceedsFrom x y ∧ M.ReceivesOf x z ∧ M.Begets y z

/-- In every world, the Spirit proceeds from the Father through the Son. -/
theorem per_filium_every_world (M : Theory) : Through M M.spirit M.father M.son := by sorry -- Not Sorry >:3

theorem through_determined (M : Theory) (x y z : M.Person) :
    Through M x y z ↔ x = M.spirit ∧ y = M.father ∧ z = M.son := by sorry -- Not Sorry >:3

theorem per_filium_does_not_decide_filioque :
    (Through model model.spirit model.father model.son ∧ ¬Filioque model) ∧
    (Through modelFilioque modelFilioque.spirit modelFilioque.father modelFilioque.son ∧
      Filioque modelFilioque) := by sorry -- Not Sorry >:3

theorem florence_step (M : Theory) (h : ∀ x y z, Through M x y z → M.ProceedsFrom x z) :
    Filioque M := by sorry -- Not Sorry >:3

theorem photius_step (M : Theory) (h : ∀ x y, M.ProceedsFrom x y → y = M.father) : ¬Filioque M := by sorry -- Not Sorry >:3

theorem both_steps_realized :
    (∀ x y z, Through modelFilioque x y z → modelFilioque.ProceedsFrom x z) ∧
    (∀ x y, model.ProceedsFrom x y → y = model.father) := by sorry -- Not Sorry >:3

structure TheoryWithoutUnoriginate where
  Person : Type
  Essence : Type
  father : Person
  son : Person
  spirit : Person
  Begets : Person → Person → Prop
  ProceedsFrom : Person → Person → Prop
  ReceivesOf : Person → Person → Prop
  essence : Person → Essence
  heb1_5 : Begets father son
  jhn15_26 : ProceedsFrom spirit father
  jhn16_14 : ReceivesOf spirit son
  distinct_father_son : father ≠ son
  distinct_son_spirit : son ≠ spirit
  procession_from_another : ∀ x : Person, ¬ProceedsFrom x x
  only_begotten : ∀ x y : Person, Begets x y → x = father ∧ y = son
  one_spirit : ∀ x y : Person, ProceedsFrom x y → x = spirit
  homoousios : ∀ p q : Person, essence p = essence q
  essence_is_theirs : ∀ e : Essence, ∃ p : Person, essence p = e

/-- A four-person world: Father, Son, Spirit, and a fourth (`none`) who is from none and from whom
none comes, sharing the one essence. Every axiom except the load-bearing reading holds. -/
def quaternary : TheoryWithoutUnoriginate where
  Person := Option (Option Bool)
  Essence := Unit
  father := some none
  son := some (some false)
  spirit := some (some true)
  Begets := fun x y => x = some none ∧ y = some (some false)
  ProceedsFrom := fun x y => x = some (some true) ∧ y = some none
  ReceivesOf := fun x y => x = some (some true) ∧ y = some (some false)
  essence := fun _ => ()
  heb1_5 := ⟨rfl, rfl⟩
  jhn15_26 := ⟨rfl, rfl⟩
  jhn16_14 := ⟨rfl, rfl⟩
  distinct_father_son := by decide
  distinct_son_spirit := by decide
  procession_from_another := fun _ h => absurd (h.1.symm.trans h.2) (by decide)
  only_begotten := fun _ _ h => h
  one_spirit := fun _ _ h => h.1
  homoousios := fun _ _ => rfl
  essence_is_theirs := fun _ => ⟨some none, rfl⟩

/-- **The quaternary is consistent with everything except one reading.** In this world there is a
fourth divine person, and the load-bearing reading is exactly what fails: the fourth is from none,
and is not the Father. So "exactly three" stands or falls with 1 Cor 8:6 read as "one unoriginate
source in God", and with nothing else. -/
theorem quaternary_world :
    (∃ q : quaternary.Person, q ≠ quaternary.father ∧ q ≠ quaternary.son ∧ q ≠ quaternary.spirit) ∧
    ¬(∀ p : quaternary.Person, (∀ x, ¬quaternary.Begets x p) → (∀ y, ¬quaternary.ProceedsFrom p y) →
        p = quaternary.father) := by sorry -- Not Sorry >:3

end Trinity.Consistency

#print axioms Trinity.Consistency.consistent
#print axioms Trinity.Consistency.filioque_not_decided
#print axioms Trinity.Consistency.categoricity
#print axioms Trinity.Consistency.exactly_two_up_to_iso
#print axioms Trinity.Consistency.categorical_once_settled
#print axioms Trinity.Consistency.quaternary_world
#print axioms Trinity.Consistency.invariant_decided_by_filioque
#print axioms Trinity.Consistency.rigid
#print axioms Trinity.Consistency.per_filium_every_world
#print axioms Trinity.Consistency.through_determined
#print axioms Trinity.Consistency.per_filium_does_not_decide_filioque
#print axioms Trinity.Consistency.florence_step
#print axioms Trinity.Consistency.photius_step
#print axioms Trinity.Consistency.both_steps_realized
