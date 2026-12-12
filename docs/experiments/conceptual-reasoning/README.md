# Conceptual Reasoning: Proof-Centered Engine Experiment

**Status:** design and benchmark specification committed; runtime implementation not started.  
**Branch:** experimental/conceptual-reasoning  
**Base:** main at d93d9950d9f04946a5055db939b275e4f5ce77d8

## 1. Objective

Determine whether OpenCodifier can improve compositional and relational decision quality through a broader, typed, deterministic reasoning engine before adding another neural model.

The working thesis is:

> Useful reasoning is the construction and transformation of a problem representation: identify relevant concepts, constrain the search space, apply valid operations, preserve provenance, and verify that the conclusion follows. A model may help interpret language, but the system should not need a model to perform operations that can be stated and checked exactly.

This is an engineering hypothesis, not a claim that all reasoning is symbolic or that neural models cannot reason.

## 2. Why this belongs in OpenCodifier

OpenCodifier already has most of the correct extension points:

- A canonical typed decision IR in opencodifier-core.
- Exact-grammar fact extraction in crates/opencodifier-engine/src/facts.rs.
- A deterministic RelationalSolver in crates/opencodifier-engine/src/relational.rs. It currently runs five whole-state operators: root cause, healthiest group, first restored, soonest deadline, and most recent event.
- Candidate-safe proof behavior: a proof outside the supplied candidate set delegates instead of selecting a second-best candidate.
- A confidence gate, verifier/escalation path, deterministic execution trace, and a ProofAwareCalibration wrapper that preserves exact single-entry proof distributions.
- Existing generators and evaluation seams in opencodifier-itemgen and benchmarks/decision-model.

Do not create a second decision pipeline, a parallel public IR, a new crate, or a second proof solver. Extend the existing engine and generator only where the experiment demonstrates a missing capability. Keep the stable v1 wire contracts unchanged.

The existing ProofAwareCalibration is a calibration boundary for exact proof distributions; it is not a general proof-term checker or formal proof kernel. The new work should not duplicate its responsibility.

## 3. Baseline: keep benchmark surfaces separate

The source-of-truth records are docs/BENCHMARKS.md and benchmarks/decision-model/results/REPORT.md. Values below are the measurements recorded there at the branch base.

| Surface | Existing reference | Result | Latency |
|---|---|---:|---:|
| JevBench-231 public split | deterministic engine | 0.3766 | 2.0 ms p50 |
| JevBench-231 public split | E1-E Qwen3.5-2B verdict-slot LoRA | 0.6840 | 0.58 s p50 |
| Internal 120-item locked suite | zero-ML engine overall | 0.683 | 1.3 ms p50 |
| Internal 120-item locked suite | zero-ML relational_compositional class | 0.950 | 1.3 ms p50 |
| Internal 120-item locked suite | E1-E holdout | 0.8083 | model-tier latency |

These values are not interchangeable. In particular, 0.950 is the relational class result on the internal locked suite, not whole-engine accuracy and not JevBench accuracy.

The 120-item internal suite remains frozen. JevBench remains a public external check. Neither is the dataset to tune the new operators against.

## 4. Proposed architecture

~~~text
request + state
      |
      v
existing canonical IR and candidate set
      |
      v
focused concept/evidence extraction
      |
      v
typed evidence graph with provenance
      |
      v
deterministic operator selection and bounded proof search
      |
      v
proof-certificate verifier
      |
      +---- valid, unique, candidate-safe proof ---> proven distribution
      |
      +---- no proof / ambiguity / conflict -------> existing delegation,
                                                     confidence, verify,
                                                     abstain, escalation
~~~

The first implementation is pure Rust. No transformer, LoRA, adapter router, external theorem-prover process, or network call is on the request path.

The proof system must distinguish three things:

1. **Evidence interpretation:** what normalized facts the extractor claims the input states.
2. **Inference validity:** whether a conclusion follows from those normalized facts under declared rules.
3. **Decision policy:** whether the verified conclusion is sufficient to answer this request or should be verified/abstained.

A proof of (2) does not establish that natural-language extraction in (1) was correct. Evidence provenance and conservative extraction remain mandatory.

## 5. Core design choices

- Reuse existing types and modules; do not create a second general-purpose IR.
- Keep new proof structures internal/private until their semantics and serialization are stable.
- Use typed relations, explicit polarity, unique premise IDs, source spans, and rule IDs.
- Treat absence of a fact as unknown unless a task explicitly declares a closed-world scope.
- Keep explicit negation distinct from contradiction. Conflicting positive and negative evidence must be surfaced, not silently resolved.
- Apply transitivity only to relation types whose semantics declare it valid.
- Require unique winners for max/min/ordering questions; ties mean no proof.
- Proofs must cite source evidence and inference rules. A trace is an execution record, not generated chain-of-thought.
- Search must have deterministic ordering and explicit limits on depth, nodes, and time.
- If proof verification fails, reject the proof and delegate. Never convert a failed proof into a fallback guess from a narrowed candidate set.

## 6. Implementation order

1. Freeze the benchmark contract and reproduce all existing baselines.
2. Extend the existing item generator with a new independent oracle and hidden composition splits.
3. Introduce typed evidence/proof certificates inside opencodifier-engine, without changing the public request/response schema.
4. Add a minimal verified set of inference rules, starting with the relation and constraint families that address observed failures.
5. Add deterministic question-focused planning and bounded backward/forward chaining only after the direct operator path is measured.
6. Run all new and existing evaluations; record per-family results, proof soundness, abstention, latency, and regressions.
7. Only if a specific extraction/planning failure remains after the code-only ceiling is measured, evaluate one small LoRA-backed auxiliary component.

## 7. Promotion rule

Nothing from this branch is promoted merely because it passes the generated suite. A candidate must:

- Improve the hidden compositional test by at least 8 absolute percentage points over the frozen baseline, with a paired 95% confidence interval excluding zero.
- Improve the targeted weak families, not merely the easiest relation templates.
- Produce zero invalid accepted proof certificates in the evaluation corpus.
- Preserve the existing internal locked-suite and JevBench baselines within 0.5 percentage points, unless a measured and explicitly approved trade-off is documented.
- Preserve candidate-set safety and abstention behavior.
- Stay within the latency budget in EXPERIMENT_MATRIX.md.
- Pass deterministic replay and all CI/property tests.

If the deterministic approach cannot meet these gates, record the failure and its exact boundary. Do not paper over it with extra rules or quietly replace the baseline.

## 8. Documents

- BENCHMARK_SPEC.md — dataset structure, independent oracle, splits, metrics, and leakage controls.
- EXPERIMENT_MATRIX.md — experimental arms, hypotheses, stop rules, and promotion gates.
- LEAN_AND_PROOF_ARCHITECTURE.md — Lean-derived proof-checking concepts and their Rust mapping.
- QWEN_SVG_ASSESSMENT.md — what transfers from Qwen-SVG and what does not.
- HANDOFF.md — atomic implementation handoff for the coding agent.

## 9. Non-goals

This experiment is not:

- A general conversational model.
- A replacement for E1-E or the existing model ladder.
- A full natural-language theorem prover.
- A claim that all reasoning reduces to geometry, symbolic logic, or graph traversal.
- A wholesale import of Quantitative Symbolic Dynamics or Sophontic code.
- A reason to add a router before a second model actually exists and demonstrably earns its cost.

The target is a faster and more reliable deterministic decision engine with a larger verified reasoning envelope.
