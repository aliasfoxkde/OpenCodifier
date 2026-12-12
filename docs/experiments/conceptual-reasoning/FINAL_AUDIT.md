# Final Audit: Conceptual Reasoning Experiment

**Audit date:** 2026-12-12  
**Audited implementation baseline:** main at d93d9950d9f04946a5055db939b275e4f5ce77d8  
**Status:** design approved for implementation planning; this branch has not changed production code.

## Executive verdict

**Proceed with a narrowed, code-first experiment. Do not build a general reasoning framework yet.**

The central idea is technically credible and fits OpenCodifier's deterministic-first purpose. The repository already has a typed decision IR, exact-grammar fact extraction, a deterministic relational solver, calibrated decision handling, verification/escalation, a trace mechanism, and benchmark infrastructure.

The prior proposal was directionally sound but too broad for a first implementation. It combined a new benchmark, independent oracle, broad evidence graph, proof DAG, proof checker, multiple operator families, question-focused planner, eight benchmark families, Lean formalization, and a future LoRA path. Doing all of this before measuring the first narrow experiment risks creating a large symbolic subsystem without proving that it improves the engine.

The corrected plan:
1. Reproduce and freeze current baselines.
2. Build a genuinely independent benchmark oracle.
3. Start with a small pilot of three semantic families.
4. Add only the minimum proof-checking and inference functionality needed to test a specific gap.
5. Measure the code-only result before considering a neural component.

## Findings and required corrections

### F1 — Existing itemgen is not an independent oracle
**Severity: critical benchmark-validity risk.**

The current crates/opencodifier-itemgen/src/verify.rs explicitly calls the production extractor and RelationalSolver to verify generated examples. Its generator also retries or rejects samples that fail this production verification. This is appropriate for the existing solver-verified training corpus. It is not suitable as the gold-label oracle for an experiment intended to measure whether a new solver is correct or generalizes.

Reusing that path would create circular validation and could filter out exactly the cases where the production engine fails.

**Correction:** implement a benchmark-only oracle under benchmarks/conceptual-reasoning/oracle/. It must have its own types and reference semantics, and no dependency on opencodifier-engine, opencodifier-core, or opencodifier-itemgen. Keep it outside the production dependency graph. Its algorithms should be independently implemented, not wrappers around production functions.

The new generator must not discard or resample a semantically valid world because the production parser or solver fails. Production failures are benchmark outcomes and must remain in the score.

### F2 — The previous 4,000-item target was arbitrary
**Severity: high statistical-validity risk.**

Eight families × 500 examples, a 60/20/20 split, and a proposed +8 percentage-point gate were planning numbers, not outputs of a sample-size or power analysis. Three seeds alone do not establish statistical power.

**Correction:** use a small pilot to validate oracle, schema, rendering, split logic, and scoring. Then estimate paired disagreement rates on development data and calculate confirmatory sample size for a pre-registered minimum practically important effect, 80% power, and a two-sided 5% significance level. Retain +8 pp as an initial target effect, not as a statistically justified conclusion. Lock sample size and acceptance criteria before confirmatory evaluation.

If the required sample size is beyond practical limits, report that and do not claim a powered result.

### F3 — Original family scope was too broad
**Severity: high delivery and semantic risk.**

Implementing eight families, multiple counterfactual types, a generic proof system, and a planner in one phase makes it difficult to attribute gains or failures.

**Correction:** pilot three narrow families:
- Relation composition beyond exact cases already covered by the existing solver.
- Explicit polarity / Horn-style implication with carefully scoped negation.
- Small finite constraint reasoning with fully specified semantics.

Unknown, contradiction, tie, and insufficient-evidence cases are cross-cutting outcomes, not a general uncertainty calculus.

Defer temporal intervals, general quantification, broad argumentation, continuous dynamics, and general-purpose SAT/SMT solving. Add a family only when a measured residual justifies it.

### F4 — Isolate reasoning from parsing
A wrong final answer can result from extraction, normalization, question interpretation, inference, candidate mismatch, or policy. One end-to-end score cannot diagnose the cause.

**Correction:** maintain two separate evaluation tracks:
1. **Inference-only:** pass typed, oracle-generated facts to internal test interfaces for the reasoning component. This isolates inference from text parsing. Do not add a public API merely for this test.
2. **End-to-end:** render the same worlds into state text and pass them through the actual OpenCodifier extraction and decision pipeline.

For end-to-end evaluation, record parser errors separately. Do not condition the benchmark on successful extraction.

### F5 — Proof validity is not evidence correctness
A certificate can be valid relative to an incorrectly extracted fact. A deterministic verifier checks that a conclusion follows from the supplied normalized evidence; it does not prove that the parser correctly interpreted the original input. The existing fact extractor returns typed facts but does not currently attach source byte spans or stable evidence IDs.

**Correction:** separate metrics for extraction correctness, inference correctness, certificate validity/provenance, candidate/question alignment, and final decision/policy outcome. Add the smallest internal span-aware extraction wrapper needed to map a normalized fact back to its source sentence/byte range; do not break the existing public extractor or trace contract. Test UTF-8 boundaries and repeated/duplicate sentences.

### F6 — Do not overbuild the proof system
A proof DAG and small verifier are sensible experiments. A generic rule registry, theorem-proving DSL, arbitrary expressions, or universal evidence graph are not justified yet.

**Correction:** begin with the smallest closed set of proof constructors needed for the pilot. Keep them private to opencodifier-engine. Do not change the public IR, response schema, or trace contract. The verifier must validate constructors and side conditions independently of the code that proposes them.

A rejected or unverified proof delegates through the existing path. Never choose a second-best candidate just because the proved answer is absent from the ballot.

### F7 — Existing whole-state solver behavior needs measurement
The current relational solver runs a small set of whole-state operators and requires simultaneously firing operators to agree. The current focus module is a recall-oriented lexical view builder for long state text; it is not a semantic relational planner. That is conservative, but it creates concrete questions:
- Can unrelated facts trigger an operator that disagrees with the relevant result?
- Does the question identify which relation or aggregation is being asked about?
- Are cycles, duplicates, ties and disconnected components handled consistently?
- Are relation properties declared, or is transitivity assumed?
- Does the candidate set contain the proven answer?

**Correction:** measure these failure modes before adding a planner. Reuse existing focus/question machinery where applicable. Add question-directed operator selection only if an ablation shows whole-state interference is a material error source.

Do not replace existing solver behavior wholesale. Keep it as A0 and add one measured capability at a time.

### F8 — Delegation is not abstention
The relational solver delegates when it cannot prove a unique answer. The downstream classifier and policy gate may still return a decision.

**Correction:** score separately:
- Whether the proof path proved a unique answer.
- Whether it delegated instead of claiming a proof.
- What the configured full pipeline returned.

For ambiguous, contradictory, and incomplete cases, do not label absence of proof as successful final abstention. Measure false acceptance and confidence behavior separately.

### F9 — Anti-regression needs item-level criteria
A 0.5 percentage-point tolerance is not meaningful for 120- and 231-item boards: one changed item is approximately 0.83 pp and 0.43 pp respectively.

**Correction:** compare paired predictions on exact frozen item sets. Require no new baseline errors for the initial promotion candidate. Report exact changed items and paired statistics. Any intentional regression needs an explicit decision record.

### F10 — Calibration is not proof verification
The existing ProofAwareCalibration wrapper preserves singleton distributions rather than flattening their probability through temperature calibration. It does not consume a proof certificate, inspect evidence, or validate inference rules. The current RelationalSolver returns a decision distribution; it does not emit a source-linked proof DAG.

**Correction:** do not treat a p=1.0 singleton distribution or ProofAwareCalibration as evidence that an inference was independently verified. The new verifier is a separate responsibility and must check a concrete certificate against the normalized facts and declared rule semantics.

### F11 — Lean is a verification aid, not a runtime dependency
Lean can formalize selected inference rules and verify proof terms in its kernel. It does not automatically prove an arbitrary Rust implementation matches those definitions.

**Correction:** implement the runtime verifier in Rust first. Once semantics stabilize, optionally specify selected properties in Lean and use shared golden vectors or an explicit correspondence strategy. Do not claim Rust is formally verified merely because a similar theorem compiles in Lean.

### F12 — Qwen-SVG is an analogy, not a core dependency
The Qwen-SVG assessment in this branch is based on the public README and repository tree, not a full technical-report or model-implementation audit.

The transferable idea is explicit, editable intermediate representation. The non-transferable leap would be treating generated code that executes as proof that it represents intent correctly.

**Correction:** keep Qwen-SVG as a separate asset-generation/tooling track. Do not add it to the OpenCodifier engine, runtime, benchmark, or Cargo dependencies.

### F13 — The neural-model plan must target the right residual
E1-E is a candidate-conditioned verdict-slot model. It must not be assumed to be a natural-language fact extractor or proof planner.

**Correction:** keep E1-E unchanged as a comparison arm. Consider one auxiliary LoRA only after the code-only ceiling is measured and residual failures are specifically classified as language normalization or concept extraction. Select a model architecture suitable for structured extraction. Model output proposes typed facts/plans; the proof verifier remains authoritative. No router until multiple justified model components exist.

## Corrected architecture

~~~text
latent-world oracle (separate benchmark program)
              |
              v
 typed facts / rendered text
              |
              v
 existing extraction and decision pipeline
              |
              v
 small, bounded reasoning operation
              |
              v
 internal proof certificate
              |
              v
 independent Rust verifier
          /             \
       valid        absent / invalid / ambiguous
         |                    |
         v                    v
 candidate-safe result   existing delegate / gate
~~~

The oracle is not part of the production request path.

## Audit limitations

This was a static repository and documentation audit through GitHub tooling. It did not clone the repository or execute workspace tests, rerun internal or JevBench measurements, inspect hidden model artifacts, read the full Qwen-SVG technical report PDF, or implement the oracle/proof verifier/operators.

This branch contains design documentation only. No benchmark improvement is claimed.

## Final recommendation

Approve the narrowed experiment. The independent oracle and baseline lock are mandatory first gates. A well-supported negative result is a valid outcome if it is reproducible and identifies where the current approach stops working.
