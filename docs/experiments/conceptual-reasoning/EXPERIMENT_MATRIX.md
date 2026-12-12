# Experiment Matrix and Decision Gates

**Status:** pre-registered design. No experimental result is claimed by this document.

## 1. Primary question

Can a deterministic, proof-centered extension improve OpenCodifier's ability to answer compositional questions on held-out structures while retaining its current millisecond-scale behavior and zero-ML default?

The primary comparison is against the frozen main-branch engine, not against a moving baseline or a newly trained model.

## 2. Experimental arms

Run each arm on identical immutable dataset manifests.

| Arm | Description | Purpose |
|---|---|---|
| A0: baseline | Main-branch zero-ML engine, unchanged | Reference floor |
| A1: extraction breadth | Extend the current exact fact grammar with additional typed forms; no new inference rules | Isolate parsing coverage |
| A2: proof certificates | Add explicit premise IDs, rule IDs, and a verifier for a minimal rule set | Isolate proof accounting and soundness |
| A3: compositional operators | Add only pre-registered operators with explicit semantics and side conditions | Measure actual inference breadth |
| A4: focused planner | Deterministically select relevant evidence and a bounded operator sequence for the question | Measure scope reduction and planning |
| A5: bounded composition | Combine A2–A4 under deterministic node/depth/time budgets | Candidate code-only system |
| M0: E1-E reference | Existing E1-E decision model, unmodified, where request mapping permits | Neural reference, not a dependency |
| M1: conditional model probe | Only after A5 is measured: one auxiliary LoRA-backed extractor/planner if a specific semantic-normalization gap is demonstrated | Test whether learning solves a proven residual |

A1–A5 are cumulative only where the ablation supports the dependency. Also retain isolated ablations so the contribution of extraction, inference, and planning can be measured separately.

Do not train an adapter while the pure-code experiments are in progress. Do not add a model router in this branch's first experiment.

## 3. Hypotheses

| ID | Hypothesis | Evidence required |
|---|---|---|
| H1 | Typed fact extraction plus explicit operator semantics improves held-out compositional accuracy over A0 | Paired accuracy by family and composition depth |
| H2 | Proof certificates prevent unsupported conclusions | Independent verifier finds zero invalid accepted proofs |
| H3 | Conceptual reasoning is sensitive to relevant premise changes and invariant to irrelevant changes | FLIP strict-pair and HOLD invariance results |
| H4 | Question-focused reasoning reduces irrelevant-evidence interference | Accuracy and latency as distractor volume increases |
| H5 | The code-only system improves quality without giving away the latency advantage | Warm p50/p95 versus A0 on the same host |
| H6 | A model is only useful at the language-to-structure boundary | M1 improves extraction/normalization on held-out paraphrases, while the proof kernel remains unchanged and independently verifies every accepted conclusion |

A failed hypothesis is a valid outcome. Do not revise the success criteria after observing the hidden-test results.

## 4. Ablations

Run the following comparisons:
- A0 vs A1: extraction coverage only.
- A1 vs A2: certificates and verification cost.
- A2 vs A3: operator coverage and soundness.
- A3 vs A4: question-focused selection versus whole-state evaluation.
- A3 vs A5: value of bounded composition.
- A5 with and without each operator family.
- A5 with randomized premise order and distractor volume.
- A5 strict proof-only versus proof-plus-delegation posture.
- A5 versus M0 on the same supported question subset.
- M1 versus deterministic extraction, keeping inference and proof verification fixed.

Do not compare model arms on a subset they cannot represent without reporting that limitation.

## 5. Correctness and safety gates

Hard gates, not weighted metrics:

1. **Proof soundness:** zero accepted invalid certificates in generated and adversarial tests.
2. **Evidence integrity:** every proof leaf must refer to an existing evidence item; every rule node must satisfy its declared premises and side conditions.
3. **Candidate integrity:** a proof outside the request candidate set must not be remapped to the next-best candidate.
4. **Unknown integrity:** absence of evidence does not become false unless a declared closed-world scope permits that inference.
5. **Conflict integrity:** unresolved positive/negative conflict cannot be accepted as a unique proof.
6. **Determinism:** same canonical input and engine version produce byte-identical distributions and canonical proof artifacts.
7. **Boundedness:** operator count, proof depth, graph size, and elapsed-time budgets are explicit. Limit exhaustion delegates or abstains.
8. **No regression:** existing suite and JevBench results remain within 0.5 percentage points of the recorded baseline; any exception requires a separate decision record.

Any hard-gate failure blocks the arm, even if its average accuracy rises.

## 6. Performance budget

Baseline reference measurements recorded in the repository:
- Internal zero-ML suite: approximately 1.3 ms p50 for the relational engine.
- JevBench-231: 2.0 ms p50 for the deterministic engine.

Measure on the same pinned host, build profile, and runner. Initial budget:
- Warm p50 no more than 3× the same-host A0 p50.
- Warm p95 no more than 5× the same-host A0 p95.
- No unbounded search or allocation.
- Publish absolute values, hardware, compiler, build flags, input-size distribution, warm-up policy, and run count.

The absolute 5 ms p50 / 20 ms p95 target is a useful deployment objective, not a substitute for the relative comparison when the benchmark host differs.

## 7. Statistical protocol

- Use scenario-group paired comparisons, not independent row estimates.
- Bootstrap confidence intervals by scenario group, preserving linked variants.
- Use at least three independent generator seeds for the final evaluation.
- Report all runs, not just the best seed.
- Report the mean, median, 95% confidence interval, family metrics, and failure examples.
- Freeze the implementation commit and dataset manifest before opening hidden-test results.
- Keep development results separate from hidden-test results.
- For latency, warm up first, then run repeated measurements and report p50/p95. Do not mix compilation, model loading, or startup costs into warm decision latency; report those separately.

## 8. Promotion criteria

A5 is a candidate for production integration only if all of the following hold:

- At least +8 absolute percentage points over A0 on the hidden composition-held-out subset, with paired 95% CI excluding zero.
- A measurable improvement on at least three non-trivial reasoning families, including relation composition and at least one of constraints, temporal reasoning, polarity, or set/cardinality reasoning.
- Zero invalid accepted proof certificates.
- No increase in confidently wrong decisions on unknown/contradictory cases.
- Existing internal suite and JevBench regress by no more than 0.5 percentage points.
- Performance stays inside the relative budgets.
- Deterministic replay, property tests, and all workspace CI pass.

If these criteria are not met, do not merge the experimental implementation as the new default. Preserve the result and state exactly which hypothesis failed.

## 9. Stop rules

Stop adding operators when:
- They only improve train-like template accuracy, not composition-held-out performance.
- Their semantic preconditions cannot be stated precisely.
- They require arbitrary exceptions or question-specific fixtures.
- They introduce unsound transitivity or silently collapse unknown into false.
- They increase runtime beyond budget without a material improvement in accepted-decision quality.
- Two approaches are statistically indistinguishable; choose the simpler implementation.

If A5 is strong on canonical facts but weak on held-out natural-language forms, that is a clear reason to test an auxiliary parser model. It is not a reason to replace the proof engine with a model.

## 10. Neural-model decision gate

Only after A5:
- Classify residual errors into extraction, concept linking, operator selection, proof verification, and decision policy.
- If residual errors are semantic normalization, trial one LoRA adapter on the existing supported model family as an auxiliary structured extractor/planner.
- Keep the current E1-E verdict model and model router unchanged.
- Model output must be typed proposals, never trusted proof conclusions.
- Deterministic verification remains mandatory.
- Compare adapter inference cost against the number of additional cases it resolves.
- If no single adapter materially improves the residual, stop. A dedicated model and router require separate evidence and a separate design decision.
