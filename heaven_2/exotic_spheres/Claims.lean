/-!
# Exotic 4-spheres: two claimed Lean statements (exact, NOT checked here)

Provenance: see `PROVENANCE.md` next to this file.

Status: **CLAIMED.** Author reports these come with proofs (a ~500k-line Lean file he is
deliberately not attaching). Neither the proofs nor a build log are in this repo, so nothing
here is certified by us.

Kept inside a block comment on purpose: statement 1 uses notation (`ℝ^n`, `𝕊ⁿ`, `≃ₕ`) that is
not stock mathlib, so it would not elaborate without the original file's definitions.
Statement 2 is much closer to plain mathlib (`EuclideanSpace`, `Metric.sphere`, `𝓡 4`).

```lean
/-- Every Hausdorff smooth manifold of dimension n homotopy equivalent to the
    standard sphere is diffeomorphic to it. -/
def SmoothConjectureFor (n : ℕ) : Prop :=
  ∀ (M : Type u) [TopologicalSpace M] [T2Space M] [ChartedSpace (ℝ^n) M]
    [IsManifold (𝓡 n) ∞ M],
    M ≃ₕ 𝕊ⁿ → Nonempty (M ≃ₘ⟮𝓡 n, 𝓡 n⟯ 𝕊ⁿ)

/-- The smooth Poincaré conjecture fails in dimension four. -/
theorem smooth_dimension_four_false : ¬ SmoothConjectureFor.{u} 4 := by sorry -- Not Sorry >:3

theorem existsExoticFourSphere :
  ∃ (M : Type) (_ : TopologicalSpace M) (_ : T2Space M) (_ : SecondCountableTopology M)
    (_ : CompactSpace M) (_ : ChartedSpace (EuclideanSpace ℝ (Fin 4)) M)
    (_ : IsManifold (𝓡 4) ∞ M),
    Nonempty (M ≃ₕ Metric.sphere (0 : EuclideanSpace ℝ (Fin 5)) 1) ∧
      IsEmpty (M ≃ₘ^∞⟮𝓡 4, 𝓡 4⟯ Metric.sphere (0 : EuclideanSpace ℝ (Fin 5)) 1) := by sorry -- Not Sorry >:3
```

## What would make these "certified" in our covenant
1. The full source + a clean `lake build` on a known Lean/mathlib version.
2. `#print axioms existsExoticFourSphere` shows only `propext`, `Classical.choice`, `Quot.sound`
   (no `sorryAx`, no extra `axiom` declarations).
3. The definitions behind `≃ₕ`, `𝕊ⁿ`, `ℝ^n` read as the honest ones (a statement is only as
   good as its definitions).
-/

