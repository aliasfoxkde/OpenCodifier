# Conceptual Reasoning: Proof-Centered Engine Experiment

**Status:** executed on experimental/conceptual-reasoning-impl; two verified symbolic operators promoted (benchmarks/conceptual-reasoning/phase5b/REPORT.md).  
**Design branch:** experimental/conceptual-reasoning  
**Implementation branch:** experimental/conceptual-reasoning-impl (agent-created worktree)

## 1. Objective

Determine whether OpenCodifier can improve compositional decision quality using a bounded, proof-centered deterministic engine before adding another neural model.

The working thesis is:

> Useful reasoning can be engineered as explicit problem representation and transformation: identify relevant concepts, constrain the search space, apply valid operations, preserve evidence, and verify that the conclusion follows.

This is an engineering hypothesis, not a claim that all reasoning is symbolic or that neural representations are useless.

## 2. Why this belongs in OpenCodifier

OpenCodifier already has:
- A canonical typed decision IR in opencodifier-core.
- Exact-grammar fact extraction in crates/opencodifier-engine/src/facts.rs.
- A deterministic RelationalSolver in crates/opencodifier-engine/src/relational.rs with whole-state operators for root cause, healthiest group, first restored, soonest deadline and most recent event.
- Candidate-safe proof behavior: an answer outside the candidate set delegates rather than choosing a second-best candidate.
- Confidence, calibration, verification/escalation and deterministic trace infrastructure.
- Existing benchmark runners and deterministic item generation in opencodifier-itemgen.

The first implementation should extend these seams. It must not create a second decision pipeline, duplicate public IR, or replace E1-E.

## 3. Audit-driven plan correction

The existing opencodifier-itemgen generator is not a suitable benchmark oracle: its verify_item function calls the production extractor and RelationalSolver, and generation retries items that fail this verification. Reusing it for gold labels would make the benchmark circular and bias examples toward current solver capabilities. Also, ProofAwareCalibration is a calibration wrapper for singleton distributions, not a proof checker; the current relational solver does not emit a source-linked proof certificate.

The revised plan requires an isolated benchmark oracle with independent types and reference semantics, no production crate dependencies, and no production-dependent sample rejection. See FINAL_AUDIT.md.

The earlier fixed 4,000-example target is removed. Pilot data validates oracle/schema. Confirmatory sample size is calculated using development-set paired disagreement and a pre-registered minimum practically important effect.

## 4. Baselines (keep surfaces separate)

Recorded at the audited main commit:

| Surface | System | Result | Latency |
|---|---|---:|---:|
| JevBench-231 public split | deterministic engine | 0.3766 | 2.0 ms p50 |
| JevBench-231 public split | E1-E Qwen3.5-2B verdict-slot LoRA | 0.6840 | 0.58 s p50 |
| Internal 120-item suite | zero-ML engine overall | 0.683 | 1.3 ms p50 |
| Internal relational-compositional class | zero-ML engine | 0.950 | 1.3 ms p50 |
| Internal holdout suite | E1-E | 0.8083 | model-tier latency |

The 0.950 result is only the internal relational-compositional class, not whole-engine or JevBench performance. Sources of truth: docs/BENCHMARKS.md and benchmarks/decision-model/results/REPORT.md.

## 5. Narrow first scope

Pilot three families:
1. Relation composition beyond current exact cases.
2. Explicit polarity and scoped Horn-style implication.
3. Small finite-domain constraint reasoning.

Unknown, contradiction, tie and insufficient-evidence cases are cross-cutting. Keep finite constraints tiny and fully specified (maximum 8 variables, maximum domain size 4, narrowly defined constraints). General SAT/SMT, broad quantification, temporal interval algebra, general argumentation, continuous dynamics and a universal proof DSL are deferred.

## 6. Architecture

~~~text
latent-world benchmark oracle (separate program)
       | expected semantics / witnesses
       v
typed facts ----------------------> inference-only tests
       |
       v
rendered state text
       |
       v
existing extraction + decision pipeline
       |
       v
minimal bounded reasoning operator
       |
       v
internal proof certificate -> independent verifier
       |                         |
       +----- valid --------------+--> proven, candidate-safe result
       |
       +----- absent/invalid/ambiguous/out-of-budget
                                  |
                                  v
                         existing delegation/policy
~~~

The request path remains deterministic Rust-only initially. The benchmark oracle is not part of production.

Two results are required:
- Inference-only correctness on typed latent facts.
- End-to-end correctness through actual text extraction and decision.

## 7. Proof and uncertainty rules

- A proof is valid only relative to its cited normalized facts.
- The proof verifier is distinct from the code proposing the proof.
- Each evidence leaf references a real input fact and provenance.
- Missing evidence is unknown unless an explicit closed-world contract applies.
- Explicit negation differs from absence; unresolved conflict differs from both.
- Only explicitly declared relation properties may be used.
- Ties, out-of-ballot proofs and budget exhaustion must not become forced answers.
- No proof means delegate; it does not automatically mean final abstention.
- Public response and trace contracts remain unchanged.

## 8. Execution documents

- FINAL_AUDIT.md — critical findings and corrections.
- ROADMAP.md — gated phases and milestones.
- TASKS.md — atomic task register and acceptance tests.
- BENCHMARK_SPEC.md — oracle, dataset, split and scoring contract.
- EXPERIMENT_MATRIX.md — arms, hypotheses, statistics and stop rules.
- LEAN_AND_PROOF_ARCHITECTURE.md — Lean-derived trust boundary.
- QWEN_SVG_ASSESSMENT.md — transferable representation concepts.
- HANDOFF.md — copy/paste implementation instructions.

## 9. Neural and formal-method gates

No LoRA, dedicated model, router, Lean runtime or Qwen-SVG dependency is part of the initial experiment.

Lean may later formalize stable rule semantics and check selected properties, with explicit correspondence to Rust. An auxiliary LoRA is justified only if measured residuals are extraction/normalization errors; E1-E is not assumed to be a suitable extractor. Neural outputs remain proposals checked by the deterministic verifier.

## 10. Non-goals

This is not a chatbot, replacement for E1-E, general theorem prover, universal SAT/SMT system, recreation of every QSD operator, or claim that all reasoning reduces to geometry, graph traversal or symbolic logic.

The target is a measured extension of OpenCodifier's verified deterministic reasoning envelope. A well-supported negative result is a valid outcome.
