# Phase 0 baseline lock

Recorded 2026-12-12 on `experimental/conceptual-reasoning-impl`, worktree
`../OpenCodifier-conceptual-reasoning`.

## Environment

| field | value |
|---|---|
| host | SWARMONE |
| OS / arch | Linux 6.12.107+deb13-amd64 x86_64 |
| CPUs | 16 |
| rustc | 1.100.0 (0ef1bc386 2026-11-09) |
| cargo | 1.100.0 (3acc79c0c 2026-11-05) |
| python | 3.13.5 |
| toolchain file | `rust-toolchain.toml` channel = stable |
| source commit | `edffc1802e3790de9e19d8f7df7fb67723715be4` |
| build | `cargo build --release -p opencodifier-cli` (release profile, default features) |

Binary: `target/release/opencodifier`,
sha256 `532cce80e0a0434332a16999774bc364e407f189cdc2339c7f67375711d4be1d`.

Raw run outputs live outside the tree at
`/nas/Temp/work/oc-conceptual-reasoning/baseline/`.

## CR-002 — internal 120-item zero-ML suite

Command (from the worktree root):

```bash
cargo build --release -p opencodifier-cli
python3 benchmarks/decision-model/runner/run_engine.py \
    --binary target/release/opencodifier \
    --out /nas/Temp/work/oc-conceptual-reasoning/baseline/engine__baseline.json
```

Input: `benchmarks/decision-model/suite/suite.json`, 120 items,
sha256 `9f0afaf63a650e8e549a7c413a478951b3dd99475952dc9d5e79aa8d1031ddf7`.

| metric | reproduced | record (`docs/BENCHMARKS.md`) |
|---|---:|---:|
| blended accuracy | 0.6833 | 0.683 |
| metadata_match | 0.875 | 0.875 |
| lexical_semantic | 0.225 | 0.225 |
| relational_compositional | 0.950 | 0.950 |
| ECE | 0.09465 | 0.094 |
| p50 / p95 latency | 1.71 ms / 2.49 ms | 1.3 ms |
| determinism (2 passes) | predictions match, max prob delta 0.0 | yes |

Arm identity from the live engine:
`engine__relational-v2|builtin-lexical-v2|focused-v1@512`.
Outcomes over 120 items: accept 42, verify 27, abstain 51.
The 1.3 ms record row was measured on a different host; the accuracy,
per-class and ECE figures reconcile exactly.

Run file sha256 `5c3dc80e008fb8ea2d276afd5c7302a6a770b16443a01f1fc811a0a12778117b`.

## CR-003 — JevBench-231 deterministic engine

Harness: official `fstandhartinger/jevbench` clone at
`/nas/Temp/work/oc-model-eval/jevbench-ref`, commit
`9ec6f15a8773aaffbbb41e7d7e65a20599ab0cc3` (the commit pinned in
`benchmarks/decision-model/JEVBENCH.md`).

Public split inputs (231 items):

| file | sha256 |
|---|---|
| `datasets/public/easy.jsonl` | `231df3c2c8e88a1a8c137ebe85de96ba70fabd330849098ac7b3c52c70b7172b` |
| `datasets/public/hard.jsonl` | `89e9e6becb33ed88c1de7d42dcc87531b2fb64cfaef4e1986faf7c37b3f80ebb` |
| `datasets/public/original.jsonl` | `5c2414edb3006b8bfcb70fda433f0f9ca015759433849f8d3104328a1f7c4180` |

Command:

```bash
REF=/nas/Temp/work/oc-model-eval/jevbench-ref
python3 benchmarks/decision-model/runner/run_jevbench.py --arm engine \
    --binary target/release/opencodifier \
    --tasks $REF/datasets/public/easy.jsonl,$REF/datasets/public/hard.jsonl,$REF/datasets/public/original.jsonl \
    --out-dir /nas/Temp/work/oc-conceptual-reasoning/baseline/jevbench-engine
```

Deterministic stack only (`serve` defaults; no model rung, no fused ladder).

| metric | reproduced | record (`docs/BENCHMARKS.md`) |
|---|---:|---:|
| accuracy | 0.37662 (87/231) | 0.3766 |
| macro accuracy | 0.40109 | 0.4011 |
| ECE | 0.39349 | 0.393 |
| Brier | 0.87543 | 0.875 |
| p50 / p95 latency | 2.09 ms / 3.58 ms | 2.0 ms |
| replay determinism | 231/231 label-identical | 231/231 |

`summary.json` sha256 `ffbbb2cef7a63e6f91c12befe836d26157e1be78af085c6d340e17f052e39482`;
`results.jsonl` sha256 `1fb8aa4e4e607278fc43d2646bcf3a903f218f58e26b746699ac9eebc392c159`.

## CR-001 — itemgen / evaluator coupling audit

Files read: `crates/opencodifier-itemgen/{Cargo.toml,src/lib.rs,src/main.rs,
src/sample.rs,src/render.rs,src/verify.rs}`.

**Circular dependency (prohibited as a gold oracle).**
`verify::verify_item` re-extracts the rendered state through the production
grammar and proves the full ballot with
`opencodifier_engine::RelationalSolver` (the zero-ML serving stack), requiring
probability 1.0 on the gold and zero elsewhere. `lib::generate` retries a
failing item up to `MAX_ATTEMPTS = 9` with a bumped sub-seed and then fails the
run (`GenError::Unverifiable`). Any item the production parser or solver cannot
handle is therefore rejected or resampled, never emitted. `Cargo.toml` depends
on `opencodifier-core` and `opencodifier-engine`. Using it for benchmark gold
labels would make labels dependent on the system under test and would filter
out exactly the production failures the experiment must measure.

**Reusable (non-semantic) utilities, to be re-implemented or pattern-copied
inside the isolated oracle, never imported:**

- `rng::Rng` — SplitMix64 deterministic RNG.
- `render::canonical_sentence` / `state_text` — grammar-exact fact sentences,
  fixed canonical form for round-trip checks.
- `vocab` domain pools and status synonyms.
- `verify::SuiteGuard` — FNV-1a normalized exact match plus 12-word shingle
  collision guard against the decision suite.
- Output conventions: JSONL records plus a manifest JSON with counts,
  censuses and guard outcomes; `--probe-every` held-out split.

**Existing benchmark surfaces:** `benchmarks/decision-model/suite/suite.json`
(120 items), `suite_holdout.json`, `suite_holdout_rel200.json`, the JevBench
public split (231 items) and the runners under
`benchmarks/decision-model/runner/`.
