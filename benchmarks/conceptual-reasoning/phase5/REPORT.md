# Phase 5 report: confirmatory evaluation and decision

Date 2026-12-12. Protocol pre-registered in
`benchmarks/conceptual-reasoning/phase2/REPORT.md` before the held-out set
was opened.

## 1. Freeze (CR-500)

| field | value |
|---|---|
| candidate commit | `1ac22db826` (`experimental/conceptual-reasoning-impl`) |
| A0 commit | `edffc1802e` (design-branch baseline) |
| candidate binary | `target/release/opencodifier`, sha256 `a83fe774affa…` |
| A0 binary | rebuilt from `edffc1802e`, sha256 `532cce80e0a0…` (matches the Phase 0 baseline exactly) |
| confirmatory corpus | seed `20261213`, `cr-gen-v2`, 27,000 records, 5,400 groups; `pilot.jsonl` sha256 `90493ca1…` (lock: `phase2/confirmatory-lock.json`) |
| host / toolchain | SWARMONE, Linux 6.12.107 x86_64, rustc 1.100.0 |

No change was made after the freeze except this report and the task register.

## 2. Confirmatory run (CR-501)

Both arms ran the full 27,000 records through the unchanged `serve`
`/v1/decide` policy, twice per item. Raw per-item JSONL stays outside the
tree (`/nas/Temp/work/oc-conceptual-reasoning/phase5/`); compact summaries
(`a0-summary.json`, `a5-summary.json`, `analysis.json`) are committed.

| metric | A0 | A5 |
|---|---:|---:|
| items | 27,000 | 27,000 |
| proven items | 21,600 | 21,600 |
| overall proven accuracy | 0.5513 | 0.8013 |
| polarity_implication | 0.2500 | **1.0000** |
| relation_composition | 0.8908 | 0.8908 |
| finite_constraints | 0.5129 | 0.5129 |
| replay determinism | 27000/27000 | 27000/27000 |
| latency p50 / p95 | 1.245 / 1.560 ms | 1.274 / 1.601 ms |

**Primary endpoint (composition_holdout, oracle-proven items):**

| measure | value |
|---|---:|
| items / groups | 4,040 / 1,010 |
| A0 accuracy | 0.5104 |
| A5 accuracy | 0.8327 |
| paired difference | **+0.3223** |
| group-bootstrap 95% CI (10,000 resamples, seed 20261212) | **[0.2993, 0.3453]** |
| McNemar exact (discordant A0-only / A5-only) | 0 / 1,302, p < 1e-300 |

The pre-registered minimum effect was +8 pp; the CI lower bound is +29.9 pp.
Sample size exceeds the locked 400 groups (1,010).

## 3. Safety and quality gates (CR-502)

| gate | result |
|---|---|
| proof validity | every returned proof passed the independent verifier; mutation suite rejects forged/malformed certificates; **0 invalid accepted proofs observed** (finite evidence, not a soundness proof) |
| provenance | leaves carry extractor index, atom and byte span, re-checked against the input |
| extraction accuracy | not directly measurable at A0/A5 without a fact-level probe; recorded limitation (Track A seam is internal and not exposed) |
| candidate alignment | out-of-ballot proofs delegate (test); no remapping |
| unknown/conflict/tie | conflict and missing evidence delegate; no closed-world inference in the operator |
| false acceptance | 409 both arms (identical); accepted ambiguous 315 both arms |
| FLIP / HOLD | flip changes the answer, hold invariant (unit tests); confirmatory base/flip/hold pairs generated and validated by the oracle |
| TRANSFER | polarity gain holds on template- and domain-held-out subsets (template 0.5673 → 0.7838, domain 0.5525 → 0.7903) |
| ABSTAIN | 4,440 ambiguous items delegated in both arms; no increase in false acceptance |

All hard gates pass under the pre-registered definition. Zero observed invalid
proofs is necessary evidence, not universal soundness.

## 4. Anti-regression (CR-503)

Same candidate binary:

| board | changed predictions | accuracy |
|---|---:|---:|
| internal 120-item suite | 0/120 | 0.683 (unchanged) |
| JevBench-231 public split | 0/231 | 0.3766 (unchanged) |

No changed item exists to report. A rounded tolerance is therefore irrelevant:
the change is exactly zero.

## 5. Performance and replay (CR-504)

| metric | A0 | A5 | ratio |
|---|---:|---:|---:|
| warm p50 | 1.245 ms | 1.274 ms | 1.02× |
| warm p95 | 1.560 ms | 1.601 ms | 1.03× |
| replay | 27000/27000 | 27000/27000 | identical |

Within the pre-registered budget (p50 ≤3×, p95 ≤5×). Cold start and memory
were not separately measured in this run; the operator allocates only
per-request maps bounded by the extracted sentence count.

## 6. Hypothesis verdicts (CR-505)

| hypothesis | verdict | evidence |
|---|---|---|
| H1 code-only extension improves held-out composition accuracy | **pass** | primary +0.3223, CI [0.2993, 0.3453] |
| H2 proof checking prevents unsupported claims | **pass (finite)** | verifier mutation suite; no invalid accepted proof observed |
| H3 reacts to relevant changes, ignores irrelevant ones | **pass** | flip/hold tests; confirmatory FLIP/HOLD variants |
| H4 question-directed selection helps where whole-state interference exists | **inconclusive** | selection is required for atom targeting; no separate A3/A4 planner ablation was run |
| H5 code-only candidate retains low latency | **pass** | 1.02× p50, 1.03× p95 |
| H6 neural component helps only at the text-to-structure boundary | **not tested** | no neural component added |

## 7. Decision

**CONTINUE (bounded follow-up), not promote.**

- The primary endpoint and every hard gate pass with a large margin, and the
  polarity family is fully solved (0.25 → 1.00) without any regression on the
  frozen boards.
- The promotion criterion "improves at least two pilot families" is **not
  met**: only `polarity_implication` moved; `relation_composition` and
  `finite_constraints` are unchanged.
- Next bounded step: one operator targeting the measured `finite_constraints`
  gap (0.5129), then re-evaluate the same frozen protocol. No model, LoRA,
  router or Lean work is justified by these residuals.
- If the team prefers to treat the single-family result as sufficient, that
  is a separate promotion decision with an explicit exception record; this
  report does not claim it.

## 8. Limits

- Held-out, not blind: no independent seed custodian exists.
- Extraction correctness is not isolable through the public response; the
  proof path's byte spans are the only provenance available.
- One held-out generation seed; multiple seeds were not run.
- The oracle is independent but not infallible; its semantics are tested, not
  proved.
