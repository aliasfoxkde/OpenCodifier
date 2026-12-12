# Phase 2 report: A0 measurement, gap selection and pre-registered protocol

Date 2026-12-12. A0 is the deterministic engine from the Phase 0 release
build (`532cce80e0a0…`, arm
`relational-v2|builtin-lexical-v2|focused-v1@512`), run over the Phase 1
pilot (`cr-gen-v2`, 180 records, `pilot.jsonl` sha256 `406d96bc…`).

## 1. Tracks

**Track B (end-to-end) is measured.** The adapter
(`benchmarks/conceptual-reasoning/adapter/run_a0.py`) sends each pilot
record's rendered state text and question through a real
`opencodifier serve` `/v1/decide` call, twice per item.

**Track A (inference-only) is not available at A0.** The production
`RelationalSolver` always re-extracts facts from state text; there is no
internal seam that accepts pre-extracted typed facts, and adding one would
be a public API change. Per BENCHMARK_SPEC §5 this is recorded as a
limitation rather than solved by distorting the architecture. The Phase 3
proof path adds the internal seam this track needs.

## 2. A0 results on the 180-record pilot

Command:

```bash
python3 benchmarks/conceptual-reasoning/adapter/run_a0.py \
    --binary target/release/opencodifier \
    --pilot benchmarks/conceptual-reasoning/pilot/pilot.jsonl \
    --out /nas/Temp/work/oc-conceptual-reasoning/phase2/a0.jsonl \
    --summary /nas/Temp/work/oc-conceptual-reasoning/phase2/a0-summary.json \
    --port 8199
```

Raw run sha256 `71c210e2e8b7…` (outside the tree); committed summary
`a0-summary.json` sha256 `bdade29be89d…`.

| metric | value |
|---|---:|
| items | 180 |
| oracle-proven items | 144 |
| proven accuracy | 0.5417 (78/144) |
| latency p50 / p95 | 1.17 ms / 1.52 ms |
| replay determinism | 180/180 predictions |

| family | proven accuracy |
|---|---:|
| relation_composition | 43/48 = 0.896 |
| polarity_implication | 12/48 = 0.250 |
| finite_constraints | 23/48 = 0.479 |

## 3. Error taxonomy (CR-201)

Primary cause from observable A0 output only. Extraction is **not**
attributable at A0 because the response carries no facts; that is a recorded
limitation, not a silent assumption.

| primary | n | meaning |
|---|---:|---|
| correct | 78 | oracle-proven answer returned |
| delegated_verify | 42 | no proof; policy routed to verify |
| no_proof_then_abstain | 5 | no proof; policy abstained |
| wrong_accept | 19 | accepted answer differs from the oracle answer |
| delegated_on_ambiguous | 28 | oracle had no unique proof; engine delegated |
| false_acceptance | 5 | accepted on an ambiguous/conflicting/tied oracle case |
| accepted_ambiguous | 1 | accepted one of the oracle's tied answers |
| appropriate_abstain | 2 | abstained on an ambiguous case |

Delegation is not abstention: `delegated_verify` items were answered by the
downstream classifier, not silently abstained.

## 4. Gap selection (CR-202)

`polarity_implication` is the measured gap: 0.250 proven accuracy and 36
wrong outcomes among 48 proven items. It exercises exactly what the
deterministic stack cannot do (Horn-style implication with explicit
polarity). The relation family is already strong (0.896). The first operator
targets Horn implication and explicit polarity; no other family is expanded.

## 5. Power analysis (CR-203)

Paired binary design. `p10` = A0 wrong, candidate right; `p01` = A0 right,
candidate wrong; `δ = p10 − p01`; two-sided α = 0.05, power 0.80:

`n_groups = (z₀.₉₇₅ + z₀.₈)² · (p10 + p01) / δ²`

| discordance assumption | p10 | p01 | required groups |
|---|---:|---:|---:|
| pilot-optimistic (candidate fixes half of A0's proven errors, breaks none) | 0.00 | 0.229 | 36 |
| intermediate | 0.05 | 0.15 | 157 |
| **pre-registered conservative** | **0.12** | **0.20** | **393** |
| pessimistic | 0.15 | 0.23 | 466 |

The conservative case sizes the primary analysis at **400 composition-held-out
groups**; the materialized confirmatory set carries 1,010 of them
(over-powered rather than under-powered, and fixed before any result). The
locked effect is +8 pp net.

## 6. Frozen protocol (pre-registration)

Locked before any confirmatory run:

- **Primary endpoint:** exact final decision accuracy over oracle-proven
  items (Track B), on `composition_holdout` groups of the confirmatory set.
- **Primary comparison:** A0 versus one frozen A5 candidate.
- **Minimum practically important effect:** +8 pp net (δ = 0.08).
- **Sample size:** at least 400 composition-held-out groups; the
  materialized set has 1,010 (see `confirmatory-lock.json`).
- **Analysis:** scenario-group bootstrap (10,000 resamples, group as unit,
  95% percentile CI on the paired accuracy difference). McNemar's exact test
  as the sensitivity analysis. Groups, not variants, are independent units.
- **Multiple comparisons:** the primary endpoint is the only confirmatory
  claim. Family/split/perturbation breakdowns are exploratory and reported
  without significance claims.
- **Seeds:** generation seed `20261213`; analysis seeds fixed in the report
  script.
- **Stop rules:** if the CI is wider than the pre-registered effect
  (inconclusive), or any hard correctness gate fails, the decision is
  continue/stop, never a lowered threshold.
- **Blindness:** no independent seed custodian exists, so the confirmatory
  set is called **held-out**, not blind. It is not opened for tuning, and the
  candidate is frozen before it is evaluated.
- **Runs:** one confirmatory run per family/seed; all items reported, no
  post-hoc threshold selection.

## 7. Confirmatory split (CR-204)

Materialized after the protocol freeze from seed `20261213` with 1,800
groups per family: 27,000 records, 5,400 groups, 5,050 records in
`composition_holdout`. Artifacts live outside the tree at
`/nas/Temp/work/oc-conceptual-reasoning/confirmatory`; only the lock
(`confirmatory-lock.json`, no item content) is committed:
`pilot.jsonl` sha256 `90493ca1…`, manifest sha256 `10af94bb…`.
