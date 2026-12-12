# Phase 6 report: optional Lean, neural and router follow-ups

Phase 6 items are conditional. This report records each determination against
its stated trigger, with the Phase 5 evidence. No artifact is created where
the trigger is absent.

## CR-600 — Lean specification (optional): declined

- **Trigger:** "start only after proof semantics stabilize." The semantics
  are stable (`proof.rs`, version 1, mutation-tested), so the trigger was
  evaluated rather than ignored.
- **Finding:** no residual limitation needs formalization. The Rust verifier
  already checks the properties a Lean stub would restate: a Horn node's
  conclusion is the cited rule's conclusion and every rule premise is proved;
  a negation node's conclusion is the atom of a cited negative leaf;
  a `ConstraintUnique` value is the value every enumerated solution agrees
  on. The mutation suite exercises the failure of each.
- **Cost:** a second encoding plus a correspondence proof is maintenance
  burden with no measured error class it uniquely explains.
- **Not done:** no Lean artifact, no shared golden certificates, no Lean
  runtime dependency. No claim of Rust formal verification is made.
- **Reopen if:** a specific verifier bug or ambiguous rule semantics is
  demonstrated that tests cannot pin down.

## CR-610 — Auxiliary LoRA (optional): declined

- **Trigger:** "start only if Phase 5 shows extraction/normalization
  dominates residual errors."
- **Finding:** it does not. After A6, held-out wrong accepts are 0 and the
  only residual is `relation_composition` at 0.891, a symbolic operator
  coverage gap present before this experiment. Extraction correctness is
  still not isolable through the public response, so an extraction-dominance
  claim is not even measurable with the current surface.
- **Not done:** no base model selected, no adapter trained, no model
  dependency added. Every returned proof still passes the unchanged
  verifier.
- **Reopen if:** a fact-level probe shows extraction/normalization errors
  dominating and a typed-proposal adapter is the smallest fix.

## CR-620 — Router decision (separate proposal only): not proposed

- **Trigger:** "at least two distinct model roles with measured
  complementary value."
- **Finding:** there are no model roles in this experiment. The two symbolic
  operators are complementary by family, but the existing policy (every
  firing operator must agree) already composes them with no routing
  overhead; a router cannot beat the best single policy on the measured
  data.
- **Not done:** no router, no separate design decision, no model path.
- **Reopen only as:** a separate proposal with measured complementary model
  roles.

## Closing state

No Lean, Qwen-SVG, model, LoRA or router dependency was added. The code-only
candidate remains the promoted artifact: three verified symbolic
constructors (`HornImplication`, `ExplicitNegation`, `ConstraintUnique`) over
a private proof path, with no public schema change.
