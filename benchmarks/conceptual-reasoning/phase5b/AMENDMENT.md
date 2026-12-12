# Protocol amendment: A6 finite-constraints replication

Frozen 2026-12-12 **before** the seed-20261214 held-out set was opened for
results.

## Why an amendment

The Phase 5 protocol pre-registered A0 versus A5 (Horn operator only) on the
seed-20261213 set. That result stands as recorded. A6 adds the
finite-constraints operator after that set was opened, so evaluating A6 on
the same data would be exploratory reuse, not a confirmatory test.

## What is frozen

- **Candidate:** A6 at commit `acd4305cb0`, release binary
  `cdc22c6db4b2…` (`target/release/opencodifier`).
- **Baseline:** A0 at commit `edffc1802e`, binary `532cce80e0a0…`.
- **Held-out set:** freshly generated before opening, seed `20261214`,
  `cr-gen-v2`, 1,800 groups per family: 27,000 records, 5,400 groups, 1,029
  composition-held-out groups. Artifacts outside the tree at
  `/nas/Temp/work/oc-conceptual-reasoning/confirmatory-a6`;
  `pilot.jsonl` sha256 `4315c70a…`, manifest sha256 `ee901fff…`. The
  seed-20261213 set is **not** reused for any A6 confirmatory claim.
- **Primary endpoint:** unchanged — exact final decision accuracy over
  oracle-proven items on composition-held-out groups.
- **Primary comparison:** A0 versus A6.
- **Minimum effect:** +8 pp net.
- **Analysis:** unchanged group bootstrap (10,000 resamples, seed
  20261212) and exact McNemar sensitivity.
- **Multiplicity:** this is a second confirmatory attempt. It is reported
  alongside the A5 result; a Bonferroni-corrected α = 0.025 is included as
  the conservative sensitivity.
- **Promotion criteria:** unchanged, including "improves at least two pilot
  families".
- **Blindness:** held-out, not blind; no independent seed custodian.
- **Stop rules:** unchanged. No threshold is lowered after seeing data.

## What is not claimed

No confirmatory claim is made for any other family, split or perturbation,
and no claim is made about extraction correctness (still not isolable
through the public response).
