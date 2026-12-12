# Experiment Matrix and Decision Gates

**Status:** pre-registered design template. No result is claimed.

## 1. Primary question

Can a deterministic, proof-centered extension improve OpenCodifier's compositional decisions on held-out structures while retaining its zero-ML default and low-latency profile?

Primary comparison: frozen main-branch deterministic engine versus one frozen code-only candidate. Model training is not part of this initial comparison.

## 2. Experimental arms

| Arm | Description | Question isolated |
|---|---|---|
| A0 — baseline | Main-branch deterministic engine, unchanged | Current capability floor |
| A1 — extraction | A0 plus narrowly expanded fact normalization/extraction where needed | Does text interpretation cause failures? |
| A2 — proof | A1 plus minimal proof certificates and independent verification | Does proof checking prevent unsupported conclusions? |
| A3 — operators | A2 plus one measured operator family at a time | Does a new operation solve the identified gap? |
| A4 — focus | A3 plus question-directed operation selection, only if justified | Does whole-state interference/relevance selection matter? |
| A5 — bounded composition | Best supported A2–A4 components under deterministic budgets | Does the code-only system improve end-to-end decisions? |
| M0 — E1-E reference | Existing E1-E verdict-slot adapter, unchanged | Neural comparison only, not assumed to parse |
| M1 — optional extractor LoRA | One adapter on a suitable structured-extraction base model, only after A5 | Does learning help a proven language-normalization residual? |

Run isolated ablations as well as cumulative arms. Do not assume every component helps.

## 3. Pilot scope

Initial evaluation covers relation composition, explicit polarity/Horn-style implication, and small finite constraints. Unknown, contradiction, tie and insufficient-evidence cases are cross-cutting.

Defer all other families until the pilot shows a concrete missing capability. Do not recreate a full QSD catalogue or build a generic theorem prover.

## 4. Hypotheses

| ID | Hypothesis | Required evidence |
|---|---|---|
| H1 | Code-only extensions improve held-out composition accuracy over A0 | Paired group-level accuracy by family/depth |
| H2 | Proof checking prevents unsupported proof claims | Mutation suite and independent oracle comparison |
| H3 | System reacts to relevant changes and ignores irrelevant ones | FLIP strict-pair and HOLD invariance |
| H4 | Question-directed selection helps where whole-state interference exists | Controlled A3/A4 ablation |
| H5 | Code-only candidate retains low latency | Same-host A0/A5 p50/p95 and bounded worst case |
| H6 | Neural component helps only at the text-to-structure boundary | M1 improves held-out extraction while proof semantics/verifier stay fixed |

Failed hypotheses are valid results. Do not revise criteria after confirmatory evaluation.

## 5. Required ablations

- A0 vs A1: extraction.
- A1 vs A2: certificate/verifier safety and cost.
- A2 vs A3: each operator contribution.
- A3 vs A4: question focus.
- Each operator alone and removed from A5.
- A5 with irrelevant facts, duplicate evidence, premise reorder, cycles, ties and out-of-ballot candidates.
- A5 proof-only versus full delegation/policy path.
- A5 vs M0 only on tasks both can represent.
- M1 vs deterministic extraction with inference/proof checking fixed.

## 6. Hard correctness gates

1. **Oracle independence:** reference evaluator has no production-code dependency/call.
2. **No sample selection bias:** valid scenarios are retained even when production parser/solver fails.
3. **Proof integrity:** accepted certificates are valid relative to cited normalized facts; malformed/invalid proofs are rejected. ProofAwareCalibration and a singleton p=1.0 distribution do not satisfy this gate.
4. **Evidence integrity:** each proof leaf references real input evidence.
5. **Candidate integrity:** out-of-ballot proof delegates; never remap to another candidate.
6. **Unknown integrity:** absence is not false unless explicitly closed-world.
7. **Conflict integrity:** unresolved positive/negative conflict cannot be accepted as unique proof.
8. **Relation integrity:** only explicitly declared relation properties are applied.
9. **Boundedness:** depth, nodes, graph size and elapsed time are capped; exhaustion delegates/follows policy.
10. **Determinism:** same canonical input/build yields byte-identical decisions and proofs.
11. **API stability:** no public v1 IR/response or trace-version change.
12. **Anti-regression:** no new wrong predictions on frozen internal suite and JevBench-231 for initial promotion.

Zero invalid proofs in finite tests is necessary, not a mathematical proof of universal soundness.

## 7. Statistical protocol

- One primary endpoint: exact final decision accuracy on composition-held-out test, with inference-only accuracy reported diagnostically.
- Set the minimum practically important effect before confirmatory evaluation. The initial +8 pp target is provisional.
- Calculate sample size for 80% power and two-sided alpha 0.05 using paired group-level outcomes.
- Preselect a paired test and/or scenario-group bootstrap. Do not treat variants from one scenario as independent.
- Control family/subset multiple comparisons or label them exploratory.
- Use multiple seeds for robustness, not as a substitute for power.
- Freeze code, inputs, manifests and thresholds before confirmatory evaluation.
- Without an independent seed custodian, label results held-out, not blind.
- Report all runs, failures, and protocol deviations.

## 8. Performance budget

Audited baseline:
- Internal zero-ML suite: approximately 1.3 ms p50 for relational engine.
- JevBench-231: approximately 2.0 ms p50 for deterministic engine.

Measure on same pinned host/toolchain/build/runner.

Initial relative budget:
- Warm p50 ≤3× same-host A0.
- Warm p95 ≤5× same-host A0.
- No unbounded traversal, retries or memory growth.
- Publish absolute timing, cold start, memory, hardware, compiler, input sizes and run count.

## 9. Promotion criteria

Promote A5 only when:
- It achieves the pre-registered practical improvement on primary held-out composition endpoint.
- Paired 95% CI excludes no improvement under the pre-registered method.
- It improves at least two pilot families, not just one templated relation family.
- Every hard correctness gate passes.
- No new errors appear on frozen internal suite or JevBench-231.
- Performance stays within budget.
- Deterministic replay and full CI pass.
- Report includes residual weaknesses and scope.

If power/evaluation integrity is inadequate, result is inconclusive, not pass.

## 10. Stop rules

Stop/narrow when gains occur only on familiar templates; oracle independence fails; correctness requires question-specific exceptions; hidden assumptions appear about transitivity/closed-world/negation; verifier duplicates constructor logic; confident wrong answers rise on ambiguous cases; latency exceeds budget without material gain; competing approaches are indistinguishable; or residual errors are parsing, not inference.

When two approaches are statistically indistinguishable, choose the simpler one.

## 11. Neural-model gate

No LoRA, dedicated model or router is part of A0–A5.

Only after code-only evaluation:
- Classify residual errors by extraction, normalization, linking, operator choice, inference, proof checking and policy.
- If errors are language interpretation, test one base model suitable for structured extraction.
- Do not assume E1-E's verdict-slot adapter is a suitable extractor.
- Constrain outputs to typed proposals; keep Rust verifier authoritative.
- Compare additional correct coverage against latency, memory, maintenance and false-accept cost.
- A router requires a separate design decision and proven complementary model value.
