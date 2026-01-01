import Mathlib

open MeasureTheory Topology TopologicalSpace

example : IsCompletelyMetrizableSpace (ℕ → Bool) := inferInstance
example : SeparableSpace (ℕ → Bool) := inferInstance
example : SecondCountableTopology (ℕ → Bool) := inferInstance
example : PolishSpace (ℕ → ℕ) := inferInstance
example : SecondCountableTopology Bool := inferInstance
