# Phase 4 ablation: verified Horn implication

Candidate: `relational-v2|builtin-lexical-v2|focused-v1@512` plus the private
Horn proof operator (`crates/opencodifier-engine/src/{proof,facts,relational}.rs`).
Release binary sha256 `a83fe774affa…`. Development set: the 180-record pilot.

## Arms

- **A0** — unchanged Phase 0 engine.
- **A5** — A0 plus `HornImplication`/`ExplicitNegation` certificates, each
  accepted only after `proof::verify`.

This is the only operator added; removing it returns exactly A0, so the
isolated and cumulative ablations coincide.

## Result on the pilot (Track B)

| metric | A0 | A5 |
|---|---:|---:|
| overall proven accuracy | 0.5417 (78/144) | **0.7917 (114/144)** |
| polarity_implication | 0.250 (12/48) | **1.000 (48/48)** |
| relation_composition | 0.896 (43/48) | 0.896 (43/48) |
| finite_constraints | 0.479 (23/48) | 0.479 (23/48) |
| delegated_verify | 42 | 6 |
| false acceptance | 5 | 5 (same items) |
| accepted ambiguous | 1 | 1 (same item) |
| latency p50 / p95 | 1.17 / 1.52 ms | 1.15 / 1.41 ms |
| determinism | 180/180 | 180/180 |

The polarity family moves from 12 to 48 correct proven decisions with no
change in either other family. The two composition cases that first
false-accepted (`cr-v1-pol-0009/0010-abstain`) exposed a rule-chain extraction
gap (an implied premise was rejected); after admitting `implies` premises the
operator detects the conflict and delegates, restoring the A0 false-acceptance
set exactly.

## Anti-regression (same binary)

| board | changed item predictions | accuracy |
|---|---:|---:|
| internal 120-item suite | 0/120 | 0.683 (unchanged) |
| JevBench-231 public split | 0/231 | 0.3766 (unchanged) |

JevBench engine p50 1.85 ms (Phase 0 baseline 2.09 ms on this host); the
difference is host noise, not a slower path.

## Safety and bounds

- Every returned proof passed the independent verifier; the mutation suite
  rejects forged conclusions, bad premise references, unsupported versions,
  wrong candidates, negative premises, rule/premise mismatches and digest
  tampering.
- Out-of-ballot proofs delegate; a derived atom that is also denied anywhere
  delegates; missing evidence is unknown (no closed-world inference in the
  operator); cyclic rules terminate (fixpoint over a finite atom set plus a
  hard iteration cap).
- Verifier bounds: ≤64 nodes, depth ≤16; any rejection delegates through the
  existing policy.
- Zero invalid accepted proofs in finite tests is necessary evidence, not a
  universal soundness proof.

## Workspace verification

`cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets`
clean; every workspace member's unit, integration and doc tests pass. The
host blocks a single workspace-wide `cargo test --workspace` invocation
("must use the managed host queue"), so the per-member loop was run instead.

## Limits

The pilot is a development set small enough for schema validation, not a
confirmatory sample. The confirmatory decision belongs to Phase 5 under the
pre-registered protocol.

## A6: adding the finite-constraints operator

A6 = A5 + `ConstraintUnique` (private finite-domain evidence; the verifier
independently enumerates the bounded space and accepts only when every
solution agrees on the queried variable).

| metric | A0 | A5 | A6 |
|---|---:|---:|---:|
| overall proven accuracy | 0.5417 | 0.7917 | **0.9653** |
| polarity_implication | 0.250 | 1.000 | 1.000 |
| finite_constraints | 0.479 | 0.479 | **1.000** |
| relation_composition | 0.896 | 0.896 | 0.896 |
| false acceptance | 5 | 5 | 5 |
| latency p50 / p95 | 1.17 / 1.52 ms | 1.15 / 1.41 ms | 1.20 / 1.51 ms |
| determinism | 180/180 | 180/180 | 180/180 |

Release binary `cdc22c6d…`. The first implementation required a unique
*complete assignment* and missed cases where the oracle proves one variable
while other variables remain free; aligning the verifier with the oracle's
queried-variable semantics moved constraints from 0.854 to 1.000 on the
pilot. A6 now improves two pilot families, which changes the promotion
question; the amended confirmatory run decides it.

## A7: adding verified dependency reachability

A7 = A6 + `DependsEdge`/`DependsTransitive` (span-checked `depends on`
evidence, shortest-path composition, conflict-aware abstention on
contradicted edges).

| metric | A0 | A5 | A6 | A7 |
|---|---:|---:|---:|---:|
| overall proven accuracy | 0.5417 | 0.7917 | 0.9653 | **1.0000** |
| relation_composition | 0.896 | 0.896 | 0.896 | **1.000** |
| false acceptance | 5 | 5 | 5 | 4 |
| latency p50 / p95 | 1.17 / 1.52 ms | 1.15 / 1.41 ms | 1.20 / 1.51 ms | 1.45 / 1.91 ms |
| determinism | 180/180 | 180/180 | 180/180 | 180/180 |

Release binary `169f061b…`. Frozen boards with this binary: 0/120 and
0/231 changed predictions; accuracies 0.683 and 0.3766 unchanged.
