# Conceptual Reasoning Roadmap

**Design branch:** experimental/conceptual-reasoning  
**Implementation branch:** experimental/conceptual-reasoning-impl (created by the coding agent in a separate worktree)

This roadmap is gate-driven, not date-driven. Advance only when the prior phase passes. Do not run model experiments while the deterministic result remains unknown.

## Phase 0 — Isolation and baseline lock
**Outcome:** reproducible record of current engine behavior.

- Create a new implementation branch and Git worktree from the design branch.
- Audit itemgen, fact extraction, relational solver, focus module, execution trace and benchmark runners.
- Reproduce the locked internal engine suite and JevBench-231 deterministic baseline using the repository's method of record.
- Record commit, toolchain, host, build profile, commands, data manifests, warm-up, repetitions and output hashes.
- Confirm existing test inputs and baseline artifacts are unchanged.

**Exit gate:** baselines reproduce or discrepancies are explained with evidence. No engine implementation before this gate.

## Phase 1 — Independent oracle and pilot corpus
**Outcome:** a small, trustworthy set of scenarios whose gold labels do not depend on OpenCodifier's solver.

- Add a benchmark-only oracle package under benchmarks/conceptual-reasoning/oracle/ with no production crate dependencies.
- Define independent latent-world types and reference semantics.
- Pilot relation composition, explicit polarity/Horn-style implication, and small finite constraints.
- Treat unknown, conflict, tie and incomplete evidence as explicit outcomes.
- Generate typed semantic records and corresponding text renderings.
- Generate validated FLIP, HOLD, TRANSFER and ABSTAIN variants.
- Preserve every semantically valid scenario even when production parsing/inference fails.
- Validate group splits, template/composition/domain holdouts, schema, determinism, hashes and human-reviewed examples.

**Exit gate:** independent-oracle audit passes; fixed seed/version is byte-identical; no leakage; no production-dependent rejection or labeling; no material pilot label errors.

## Phase 2 — Benchmark design and power analysis
**Outcome:** a pre-registered confirmatory benchmark.

- Implement a runner for the unchanged baseline.
- Keep inference-only and end-to-end scoring separate.
- Classify extraction, inference, proof, candidate, and policy errors separately.
- Use development data to estimate paired disagreement rates and calculate sample size for 80% power at two-sided alpha 0.05.
- Lock the primary endpoint, practically important effect, sample size, split/seed manifests, secondary metrics and multiple-comparison policy before final evaluation.
- Keep confirmatory data inaccessible to tuning until candidate freeze; without an independent evaluator, call the set held-out rather than blind.

**Exit gate:** methodology and manifests are frozen and reproducible. If sample size is impractical, report the limitation rather than overclaim.

## Phase 3 — Minimal proof semantics and verifier
**Outcome:** small internal proof-checking path for the pilot operators.

- Specify exact semantics for pilot relations/operators, including transitivity, polarity, scope and closed-world rules.
- Reuse existing fact/question types where possible; add only missing internal provenance data.
- Add the smallest closed set of proof constructors and certificates required.
- Implement a verifier for evidence leaves, rule IDs, premise types, side conditions, topology, conclusion, candidate membership and evidence/question digests.
- Keep proof types private; do not change public request/response or trace contracts.
- Add invalid-certificate, mutation, property and replay tests.

**Exit gate:** all accepted test proofs pass; injected malformed proofs are rejected; unknown/conflict/tie/out-of-ballot behavior is safe. Finite tests are necessary evidence, not mathematical proof of universal soundness.

## Phase 4 — Code-only reasoning extension
**Outcome:** bounded, measured improvement over the current deterministic path.

- Inspect pilot failures and select one operator family at a time.
- Implement only operations addressing a measured gap with precise semantics.
- Reuse existing focus/question machinery where it fits.
- Add question-directed operator selection only if an ablation demonstrates whole-state interference.
- Bound search deterministically by depth, node count and elapsed time.
- On missing, ambiguous, contradictory, invalid or out-of-budget proof, delegate through existing policy.
- Run isolated and cumulative ablations; remove superseded code.

**Exit gate:** code-only candidate meets quality, proof-safety, abstention, anti-regression and performance gates. Otherwise stop or document the exact residual; do not add model complexity to rescue the score.

## Phase 5 — Confirmatory evaluation and decision
**Outcome:** reproducible promote / continue / stop decision.

- Freeze code and dataset manifests before opening confirmatory data.
- Run all registered seeds and test sets once under the pinned protocol.
- Publish accuracy, paired comparisons, confidence intervals, proof validity, evidence quality, counterfactual performance, abstention, latency, determinism and failures.
- Re-run frozen internal suite and JevBench comparisons.
- Report negative findings and protocol deviations.

**Exit gate:** experiment decision is recorded. No production promotion without every mandatory gate.

## Phase 6 — Optional Lean specification
**Start only after Phase 3 semantics stabilize.**

- Formalize selected rule constructors and algebraic properties in Lean.
- Prove high-value properties such as soundness of selected rule composition and closure invariants.
- Compare the formal model with the Rust verifier using shared golden certificates or a documented correspondence argument.
- Run Lean in CI or a separate verification job, never on the request path.

Optional. Do not claim the Rust implementation is formally verified without an actual correspondence argument.

## Phase 7 — Optional neural boundary experiment
**Start only after Phase 5 identifies a language-normalization residual.**

- Classify remaining errors.
- Proceed only if they are primarily extraction, paraphrase interpretation or concept linking.
- Select one small model suitable for structured extraction; do not assume E1-E is appropriate.
- Train one LoRA to emit constrained typed proposals, not answers or proofs.
- Validate every proposal with the unchanged deterministic proof checker.
- Compare added correct decisions against latency, memory and operational cost.
- Keep E1-E and the model router unchanged. A multi-model router requires a separate design decision.

**Exit gate:** the auxiliary model improves the measured residual enough to justify its cost without weakening proof guarantees. Otherwise, do not ship it.

## Promotion path

The implementation branch should merge into experimental/conceptual-reasoning after review and a complete report. A separate promotion decision and pull request can then target main. The design branch itself is not a production change.
