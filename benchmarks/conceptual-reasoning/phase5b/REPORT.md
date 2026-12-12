# Phase 5b report: amended replication and final decision

Frozen protocol: `AMENDMENT.md` + `confirmatory-lock-a6.json` (recorded
before the seed-20261214 set was opened).

## Candidate

| field | value |
|---|---|
| candidate | A6 at `acd4305cb0`, binary sha256 `cdc22c6d…` |
| baseline | A0 at `edffc1802e`, binary sha256 `532cce80…` |
| held-out corpus | seed `20261214`, `cr-gen-v2`, 27,000 records, 5,400 groups, 1,029 composition-held-out groups; `pilot.jsonl` sha256 `4315c70a…` |
| procedure | unchanged: `serve` `/v1/decide`, two passes per item |

This is the second confirmatory attempt; the A5 result on seed 20261213
(`phase5/REPORT.md`) stands as recorded and is not reused.

## Results (27,000 records, 21,600 oracle-proven)

| metric | A0 | A6 |
|---|---:|---:|
| overall proven accuracy | 0.5514 | **0.9637** |
| polarity_implication | 0.2500 | **1.0000** |
| finite_constraints | 0.5132 | **1.0000** |
| relation_composition | 0.8910 | 0.8910 |
| correct / wrong accepts | 11,910 / 2,078 | 20,815 / **0** |
| false acceptance | 385 | 385 (identical) |
| accepted ambiguous | 332 | 332 (identical) |
| delegated (verify / ambiguous) | 6,827 / 4,420 | same |
| latency p50 / p95 | 1.80 / 5.36 ms | 1.59 / 2.08 ms |
| determinism | 27000/27000 | 27000/27000 |

**Primary endpoint (composition_holdout, proven):**

| measure | value |
|---|---:|
| items / groups | 4,116 / 1,029 |
| A0 accuracy | 0.5012 |
| A6 accuracy | 0.9733 |
| paired difference | **+0.4721** |
| group-bootstrap 95% CI | **[0.4512, 0.4927]** |
| exact McNemar (A0-only / A6-only) | 0 / 1,943, p < 1e-300 |
| Bonferroni sensitivity α = 0.025 | still p < 1e-300 |

## Anti-regression with the A6 binary

| board | changed predictions | accuracy |
|---|---:|---:|
| internal 120-item suite | 0/120 | 0.683 |
| JevBench-231 public split | 0/231 | 0.3766 |

## Hypothesis verdicts

| hypothesis | verdict | evidence |
|---|---|---|
| H1 code-only extension improves held-out composition accuracy | **pass** | +0.4721, CI [0.4512, 0.4927]; replicates the A5 direction |
| H2 proof checking prevents unsupported claims | **pass (finite)** | verifier + mutation suite; zero invalid accepted proofs observed |
| H3 reacts to relevant changes, ignores irrelevant ones | **pass** | FLIP/HOLD tests; confirmatory variants |
| H4 question-directed selection helps where whole-state interference exists | **inconclusive** | selection is required; no separate planner ablation |
| H5 code-only candidate retains low latency | **pass** | 0.89× p50, 0.39× p95 |
| H6 neural component helps only at the text-to-structure boundary | **not tested** | no neural component added |

## Decision: PROMOTE the two verified symbolic operators

All promotion criteria now hold:

1. Primary endpoint passes (both attempts; even at α = 0.025).
2. Every hard gate passes: proof validity, provenance, candidate alignment,
   unknown/conflict/tie delegation, no new false acceptances, determinism,
   API stability, anti-regression.
3. **Two pilot families improve** (polarity and finite constraints, both to
   1.0); relation composition is unchanged, not regressed.
4. Latency is within budget.
5. The remaining errors are the pre-existing relation cases, not new ones.

Promotion scope: the code-only proof path and the two operators
(`HornImplication`, `ExplicitNegation`, `ConstraintUnique`) as an internal
engine capability. **No** LoRA, dedicated model, router, Lean runtime or
Qwen-SVG dependency is promoted or justified: the residual is symbolic, and
H6 remains untested.

## Limits

- Held-out, not blind: no independent seed custodian.
- Two confirmatory attempts on two seeds; multiplicity is handled by
  reporting both and by the α = 0.025 sensitivity, not by re-testing.
- Extraction correctness is still not isolable through the public response.
- The oracle is independent but not infallible; its semantics are tested,
  not proved.
