# Agent Handoff: Begin Conceptual Reasoning Experiment

## Assignment

Start implementation from this design branch in a **new Git branch and separate worktree**. Do not work directly on experimental/conceptual-reasoning.

Repository: https://github.com/aliasfoxkde/OpenCodifier  
Design branch: experimental/conceptual-reasoning  
Implementation branch: experimental/conceptual-reasoning-impl  
Worktree: ../OpenCodifier-conceptual-reasoning

## 1. Create isolated worktree

From the existing OpenCodifier checkout:

~~~bash
git fetch origin
git status --short
git worktree list
git branch --list 'experimental/conceptual-reasoning-impl'

# Only if the implementation branch/worktree does not already exist:
git worktree add \
  -b experimental/conceptual-reasoning-impl \
  ../OpenCodifier-conceptual-reasoning \
  origin/experimental/conceptual-reasoning

cd ../OpenCodifier-conceptual-reasoning
git status --short --branch
git rev-parse HEAD
~~~

If the implementation branch/worktree already exists, inspect and resume safely. Do not delete, reset or overwrite it. Confirm it starts from the latest design-branch commit.

## 2. Read in this order

1. docs/experiments/conceptual-reasoning/FINAL_AUDIT.md
2. docs/experiments/conceptual-reasoning/ROADMAP.md
3. docs/experiments/conceptual-reasoning/TASKS.md
4. docs/experiments/conceptual-reasoning/BENCHMARK_SPEC.md
5. docs/experiments/conceptual-reasoning/EXPERIMENT_MATRIX.md
6. docs/experiments/conceptual-reasoning/LEAN_AND_PROOF_ARCHITECTURE.md

Inspect current engine, itemgen and benchmark code before editing.

## 3. Start with Phase 0 only

Complete CR-000 through CR-004:
- Audit existing itemgen/verification coupling.
- Reproduce existing internal zero-ML baseline.
- Reproduce JevBench-231 deterministic-engine baseline.
- Record exact commands, environment, commit, manifests, per-item outputs and hashes.
- Verify existing inputs and artifacts remain unchanged.

Do not begin proof-engine or operator implementation before Phase 0 passes. Document discrepancies with evidence; never silently adjust the baseline.

## 4. Critical benchmark rule

Existing opencodifier-itemgen is not an independent oracle: its verifier invokes the production extractor and RelationalSolver, and the generator retries samples that fail that verification.

Do not reuse that path for new benchmark gold labels. Build a benchmark-only oracle under benchmarks/conceptual-reasoning/oracle/ with no dependency on:
- opencodifier-engine
- opencodifier-core
- opencodifier-itemgen

Never filter semantically valid examples because production parsing/inference fails. Those failures are what this benchmark must measure.

## 5. Scope and implementation rules

- First pilot: relation composition, explicit polarity/Horn-style implication, small finite constraints (maximum 8 variables and 4 values/domain; only pre-specified constraint forms).
- Unknown, contradiction, tie and missing evidence are cross-cutting outcomes.
- Separate inference-only and end-to-end evaluations.
- No universal reasoning DSL, generic SAT/SMT solver, eight-family engine or full QSD catalogue.
- Extend current engine seams; do not create a duplicate pipeline or public IR.
- Proof structures remain private; no public response/trace-version changes.
- Proposed proof is untrusted until the verifier validates it. Existing ProofAwareCalibration is not a proof verifier, and a p=1.0 distribution is not a proof certificate.
- Preserve source byte spans/evidence IDs where needed; do not claim provenance when extraction has discarded it.
- Missing evidence is unknown unless an explicit closed-world contract applies.
- Transitivity and other relation properties must be declared.
- Invalid/ambiguous/out-of-budget/out-of-ballot proofs delegate; never select next-best candidate.
- No LoRA, dedicated model, router, Lean runtime or Qwen-SVG dependency initially.
- No placeholders, dead alternatives, duplicate methods or question-specific production fixtures.
- If two approaches perform equivalently, keep the simpler one.

## 6. Continue through the roadmap

After Phase 0, work through TASKS.md in order:
- Phase 1: independent oracle and pilot corpus.
- Phase 2: benchmark methodology and power analysis.
- Phase 3: minimal proof certificate/verifier.
- Phase 4: code-only inference extension.
- Phase 5: confirmatory evaluation and promote/continue/stop decision.

Lean formalization and auxiliary LoRA are optional, evidence-gated follow-ups, not prerequisites.

## 7. Deliverables and PR path

For every task: make a focused commit, run relevant tests, update TASKS.md with evidence/status, record commands/seeds/hashes, and preserve frozen baselines. Keep raw run outputs outside source tree where existing conventions require it. Do not open confirmatory data before candidate/protocol freeze.

Final deliverables:
- Baseline reproduction report.
- Independent oracle and tests.
- Versioned pilot/confirmatory manifests.
- Split/leakage and power-analysis report.
- Proof certificate/verifier tests.
- Isolated ablation results.
- Inference-only and end-to-end benchmark report.
- Final decision with pass/fail/inconclusive status for each hypothesis.

When implementation is complete, open a PR from experimental/conceptual-reasoning-impl into experimental/conceptual-reasoning. Do not target main until a separate promotion decision approves the measured result.
