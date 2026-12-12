# Coding-Agent Handoff: Conceptual Reasoning Experiment

## Assignment

Implement the first code-only experiment described in this directory on branch experimental/conceptual-reasoning. The objective is to test a proof-centered deterministic improvement to OpenCodifier, not to create a new model or parallel engine.

Read first:
1. README.md
2. BENCHMARK_SPEC.md
3. EXPERIMENT_MATRIX.md
4. LEAN_AND_PROOF_ARCHITECTURE.md

## Non-negotiable constraints

- Work only on this branch.
- Preserve the frozen baseline and existing benchmark artifacts.
- Do not edit the stable public v1 request/response schema.
- Do not add a new crate or duplicate the decision pipeline.
- Extend crates/opencodifier-itemgen for dataset generation and its independent oracle.
- Extend crates/opencodifier-engine only at the existing facts/relational seams.
- Do not add LoRA, a dedicated model, an adapter router, Lean as a runtime dependency, or Qwen-SVG as a dependency.
- No question-specific fixtures in production code.
- No silent fallback from failed proof to the next-best candidate.
- No unknown-to-false conversion unless an explicit closed-world contract is present.
- No unbounded graph traversal or proof search.
- No placeholder implementation, dead alternate implementation, or duplicate function path. Make one clear implementation decision and remove superseded code when replacing it.

## Atomic task order

### CR-01 — Baseline lock and generator audit
- Reproduce the baseline commands and record exact commit, host, toolchain, data manifests, and outputs.
- Inspect existing itemgen architecture and generator conventions before adding anything.
- Confirm the existing internal suite remains byte-identical.
- Deliver a short benchmark baseline artifact and a report of existing generator extension points.

### CR-02 — Independent conceptual benchmark oracle
- Implement latent-world scenario generation in opencodifier-itemgen.
- Implement oracle evaluation independently from opencodifier-engine.
- Start with relation-chain, polarity, and unknown/abstention families.
- Generate linked FLIP and HOLD pairs and validate them through the oracle.
- Add deterministic seed, group split, schema validation, and SHA-256 manifest support.
- Do not add all eight families until the first three have valid gold semantics.

### CR-03 — Dataset audit and first hidden holdout
- Generate the pilot dataset.
- Run group-level leakage checks.
- Add hand-reviewed fixtures for each implemented family.
- Freeze manifest before any engine tuning.
- Publish per-family counts and oracle validity.

### CR-04 — Minimal proof certificate
- Design the smallest private engine representation that supports evidence leaves, rule applications, source provenance, deterministic ordering, and a root conclusion.
- Implement an independent verifier for the initial rule set.
- Add negative tests for invalid premises, wrong rule types, missing evidence, wrong conclusion, and stale rule registry version.
- Keep public responses unchanged; surface only bounded execution facts in the existing trace/report path if appropriate.

### CR-05 — First operator expansion
- Choose the smallest set of operators justified by CR-02/CR-03 failures.
- Declare their semantic preconditions in one registry.
- Add unit, property, metamorphic, and adversarial tests.
- Compare A0/A1/A2/A3 exactly as prescribed.

### CR-06 — Results and decision
- Run the frozen hidden holdout once after the implementation is fixed.
- Run all required seeds and anti-regression benchmarks.
- Produce per-family tables, FLIP/HOLD results, proof validity, abstention, latency, and failure taxonomy.
- State whether each hypothesis passed or failed.
- Do not silently widen the scope or train a model to rescue a failed code-only result.

## Expected deliverables

- Reproducible baseline report.
- Versioned generator and independent oracle.
- Immutable dataset manifests and split-leakage tests.
- Proof-certificate schema and verifier tests.
- Per-arm benchmark artifacts.
- A concise outcome decision: promote, continue with a bounded follow-up, or stop.

## Completion rule

Do not stop after CR-01 or after documenting the plan. Continue through the atomic tasks in order, subject to the hard gates in EXPERIMENT_MATRIX.md. If a task fails, document the exact blocker and preserve the last passing state; do not create a competing implementation to work around it.
