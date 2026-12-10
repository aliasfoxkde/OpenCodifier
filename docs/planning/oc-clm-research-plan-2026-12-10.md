# OC-CLM research and agent execution plan

**Status:** Proposed research track; documentation only.  
**Opened:** 2026-12-10  
**Design of record:** [OC-CLM design](../OC_CLM_DESIGN.md)  
**Related records:** [Training](../TRAINING.md), [Research](../RESEARCH.md) §6.1, [Plan](../PLAN.md), [Release policy](../RELEASE_POLICY.md).

## Objective

Determine whether a compact, encoder-independent contrastive decision model can improve OpenCodifier's speed/quality frontier using its existing decision corpus, E1-E work, and solver-verified data generation.

The first target is not to reproduce CLM-8B. It is to learn state/action projection heads over smaller encoders and evaluate whether they can become a new inexpensive rung in the existing cascade.

## Scope and guardrails

- Research only until the operator explicitly authorizes a training/implementation arm.
- No change to the default pipeline, public API, policy gates, model-release policy, or production dependencies in this track.
- No private corpora, raw agent traces, checkpoints, or embedding caches in Git.
- Keep external-source experiments isolated from the corpus of record.
- Never mix training and evaluation by row alone; split on task, trajectory, and source group.
- Keep raw model outputs as measurements, not as ground truth.
- Deterministic engine and existing E1-E remain baselines; no model is promoted based on upstream claims.

## Ordered work queue

### P0 — Documentation and compatibility audit — DONE in this branch

- [x] Inspect CLM model card, source layout, head implementation, schema, trainer, and public data references.
- [x] Inspect OpenCodifier E1-E model card, training record, embedding classifier, runtime traits, item generator, cache and release policy.
- [x] Record non-mergeability of CLM's Qwen3-8B heads with the Qwen3.5-2B E1-E LoRA.
- [x] Record dataset-license restrictions and the distinction between model weights, datasets, and pseudo-labels.
- [x] Correct the E1-E local model-card corpus reference to match the authoritative training record.
- [x] Publish architecture, experiment sequence, acceptance gates, and agent handoff.

### P1 — Data inventory and normalized schema — FIRST AGENT TASK

**Goal:** produce a reproducible, out-of-tree inventory and adapter. Do not train yet.

1. Inspect existing out-of-tree training manifests and confirm the authoritative E1-E corpus hash/path from the training host. The repository record identifies E1-E as e1-iterb (177,999 rows); verify the operator's local artifact matches before consuming it.
2. Explicitly distinguish e1-iterb from the separate e1-softlabel-v2 dataset (187,822 rows). Do not silently substitute one for the other.
3. Audit which training inputs contain a full candidate set, candidate descriptions, hard labels, soft distributions, confidence, source, and task/group identity.
4. Implement a small out-of-tree adapter that emits the versioned OC-CLM intermediate record in OC_CLM_DESIGN.md §5.1. Keep the adapter deterministic and idempotent.
5. Add an adapter audit report: source SHA-256, record counts, per-kind/per-family census, missing-field counts, label normalization checks, duplicate/near-duplicate counts, conflict/quarantine counts, and split/task overlap checks.
6. Map opencodifier-itemgen accepted outputs into the same schema. Preserve solver proof/guard metadata and minimal-pair relationship.
7. Produce no dataset artifact in the repository. Commit only adapter code/spec and a safe aggregate manifest after the operator's data policy allows it.

**P1 exit gate:** every emitted example has a stable ID, valid candidate list, normalized target, source/license provenance, task/group identity, and split; zero train/eval task or source overlap; unresolved conflicts are excluded/quarantined; source checksums reproduce.

### P2 — Encoder adapter and representation cache

**Goal:** prove one encoder can emit reproducible fixed-width vectors for both state and candidate text.

1. Start with an existing small embedding backend already represented in benchmarks/decision-model. Do not assume a vendor-specific pooler can be removed.
2. Define a versioned state template (state + question) and candidate template (candidate description).
3. Pin model and tokenizer revisions, pooling, truncation, normalization, and precision.
4. Reuse the existing EmbeddingBackend where its contract fits. For causal-LM hidden states, add only a narrow optional pooling backend; do not put an ML dependency in core or engine.
5. Cache encoder vectors separately by exact role/text and full encoder/preprocessing identity.
6. Add shape, finite-value, normalization, empty-input, long-input, batch-order, cache-hit, and deterministic replay fixtures.

**P2 exit gate:** the same text and artifact produce the same vector within declared runtime tolerance; input order is preserved; cache invalidation is proven for encoder, adapter, tokenizer, pooling, template, and precision changes.

### P3 — Frozen-encoder projection-head pilot

**Goal:** determine whether dual heads improve over plain cosine on the same encoder.

1. Build the smallest head trainer outside the Rust serving runtime. Reuse upstream CLM code under its Apache-2.0 terms or implement the equivalent objective with provenance.
2. Train separate state/action heads. Sweep projection widths (initially 128/256/512) and a small, pre-registered set of widths/depths.
3. Compare bidirectional InfoNCE and per-question soft cross-entropy.
4. Compare hard targets with existing soft teacher distributions where valid.
5. Apply group masking; prove same-question candidates are not accidentally treated as negatives against each other.
6. Run a tiny smoke subset before any full training run; record runtime, memory, steps, loss, and artifact digest.
7. Keep train/validation split task/trajectory/source-disjoint.

**P3 exit gate:** the frozen-head arm beats the same encoder's plain cosine baseline on held-out candidate-ranking metrics and does not regress calibration/risk-coverage beyond registered tolerance. Otherwise stop or revise the objective before using more compute.

### P4 — Encoder A/B and hard-negative refinement

Run these as separate arms, not one mixed run:

- Small/static embedding encoder + dual heads.
- Qwen3.5-2B base encoder + dual heads.
- Qwen3.5-2B + E1-E LoRA encoder + newly trained dual heads.

Only after the frozen-encoder A/B is understood, add solver-verified minimal pairs and adjudicated hard negatives. Maintain source/per-kind/family counts so a larger dataset cannot hide a composition regression.

**P4 exit gate:** at least one arm demonstrates a measurable advantage on hard/relational slices and full held-out surfaces. If E1-E adaptation makes embedding/ranking quality worse, keep the base encoder or select a different encoder; do not force the LoRA into the design.

### P5 — Optional contrastive LoRA / joint adaptation

Only proceed when P3/P4 show a frozen encoder ceiling.

- Train a separate contrastive LoRA on the selected encoder; do not mutate E1-E's released adapter.
- Start with a narrowly scoped target-module set and record it as a new arm.
- Preserve the existing E1-E task benchmark and rel200 slice as regression checks.
- Compare LoRA + head against frozen encoder + head and the existing decision model.
- If joint adaptation does not beat the frozen-head result at a favorable cost/quality point, reject it.

**P5 exit gate:** measurable improvement on same-surface quality and target latency/footprint without breaking existing decision behavior or release gates.

### P6 — Export, Rust serving, and cascade integration

1. Freeze an artifact manifest for encoder, optional LoRA, tokenizer, pooling, templates, heads, and calibration.
2. Export the projection heads only after the training implementation is stable; keep the encoder separate.
3. Establish a frozen parity fixture for trainer vs exported heads vs Rust serving. Define tolerances before comparing.
4. Implement the optional ContrastiveClassifier in opencodifier-model, using existing runtime interfaces where valid. Keep scoring/calibration in Rust and use typed errors for mismatches.
5. Add a stable composite model ID to cache identity and verify cache invalidation for every artifact/recipe change.
6. Add classifier/rung fixtures and end-to-end tests. Do not edit engine policy or default ladder for this experiment.
7. Run full just ci and relevant benchmark harness. Record evidence before any new decision record or default-lane proposal.

**P6 exit gate:** parity, determinism, artifact verification, calibration, cache invalidation, optional feature behavior, zero-ML build, and all CI gates pass.

### P7 — Small-student/distillation research

After a teacher/large encoder wins, test whether its candidate rankings/soft distributions can transfer to smaller encoders. Treat pseudo-labels as teacher-derived data, not recovered CLM source data. Keep teacher errors, disagreement, confidence, and provenance recorded. No student becomes a release candidate without independent held-out labels and the normal release gate.

## Benchmark and promotion rules

Every arm uses the same pinned evaluation surfaces and protocol as the current model board. Report public JevBench-231, internal holdout, rel200/relational slices, per-family accuracy, ECE, Brier, NLL, risk-coverage, abstention rate, P50/P95/P99 latency, throughput, peak RAM/VRAM, model/head size, cache posture, and replay determinism.

The current weight-release floor remains internal suite >= 0.68 and JevBench-231 >= 0.6494. A replacement at 2B must also beat or justify itself against E1-E on the same runtime/surface; passing the floor is not a reason to replace a stronger same-size model. Smaller rungs are judged by measured cascade contribution and operating cost, not by pretending they must match 2B standalone accuracy.

No default ladder or production release change without a separate decision record and operator approval.

## Agent handoff

The first implementation assignment is **P1 only**:

> Work on a fresh branch from this research branch. Read OC_CLM_DESIGN.md, this plan, TRAINING.md §9.9–§9.10 and its later corpus A/B correction, RELEASE_POLICY.md, and CLAUDE.md. Audit the existing out-of-tree E1-E data manifests; confirm the authoritative e1-iterb source and hash; do not substitute e1-softlabel-v2. Implement only the deterministic, out-of-tree normalized-data adapter and its validation/reporting. Map existing opencodifier-itemgen outputs without changing runtime crates. Keep all corpora, raw traces, embeddings, and weights outside Git. Add tests for schema validation, soft-target normalization, group identity, duplicate/conflict handling, license/provenance completeness, task-disjoint splits, and deterministic output. Do not train, download external data, integrate CLM weights, modify the default ladder, or change public APIs. Run focused tests and just ci; update this plan with measured artifact counts/hashes and remaining P1 findings. Stop at the P1 exit gate and report evidence before starting P2.

The agent must not claim that P1 implements OC-CLM. P1 only establishes safe, reproducible input data for later experiments.
