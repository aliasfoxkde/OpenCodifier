# Pilot audit (CR-107)

Pilot generated 2026-12-12 from `experimental/conceptual-reasoning-impl`.

| field | value |
|---|---|
| oracle | `cr-oracle-v1` (`benchmarks/conceptual-reasoning/oracle`, standalone workspace) |
| generator | `cr-gen-v2` |
| schema | 1 |
| seed | 20261212 |
| groups per family | 12 |
| command | `cargo run --bin oracle-gen -- --out-dir ../pilot` (from `oracle/`) |
| records | 180 |
| `pilot.jsonl` sha256 | `406d96bcdd9d5cbfdb8a67d3960cdc7204ac933d6dd887f43a38d51138fde76c` |
| manifest `output_sha256` | `406d96bcdd9d5cbfdb8a67d3960cdc7204ac933d6dd887f43a38d51138fde76c` (matches the file) |

## Counts

| dimension | counts |
|---|---|
| family | relation_composition 60, polarity_implication 60, finite_constraints 60 |
| perturbation | base 36, flip 36, hold 36, transfer 36, abstain 36 |
| split | in_distribution 100, template_holdout 45, composition_holdout 20, domain_holdout 15 |
| outcome | proven 144, tie 10, conflict 13, inconsistent 8, unknown 5 |
| scenario groups | 36 (12 per family) |

## Leakage checks

All six checks in the manifest pass:

1. `group_in_single_split` — no group spans two splits.
2. `reserved_template_only_in_template_holdout` — holdout templates appear nowhere else.
3. `heldout_domain_only_in_domain_holdout` — the held-out entity domain is confined to its split.
4. `reserved_signature_only_in_composition_holdout` — reserved operator compositions are confined.
5. `unique_state_text` — no duplicate state text across 180 records.
6. `unique_record_ids` — 180 distinct ids.

Fixed seed and versions reproduce the same bytes (test
`generation_is_byte_identical`).

## Oracle-invalid cases

**0 emitted.** Every emitted record passed `World::validate` (pilot bounds and
structural invariants) and the variant gates in `generate_group`: base, flip
and transfer are proven; flip's answer differs from base; hold preserves the
answer's candidate position; abstain is not proven. Rejected attempts are not
emitted, and rejection never consults production code.

## Reviewed examples (stratified)

| family | variant | record | oracle label | review note |
|---|---|---|---|---|
| relation | base | `cr-v1-rel-0000-base` | proven `search` | 4-cycle `payments→shipping→billing→search→payments`; witness path stops at `search`; other candidates unreachable |
| relation | flip | `cr-v1-rel-0000-flip` | proven `dispatch` | one edge retargeted; answer moves and stays unique |
| relation | hold | `cr-v1-rel-0000-hold` | proven `catalog` | consistent rename, reordered facts, one duplicated fact, one irrelevant edge; question re-rendered with the renamed source |
| relation | transfer | `cr-v1-rel-0000-transfer` | proven `people` | same structure under the alternate domain vocabulary |
| relation | abstain | `cr-v1-rel-0000-abstain` | tie `dispatch`, `search` | a second candidate becomes reachable: genuine tie |
| polarity | base | `cr-v1-pol-0000-base` | proven `yes` | one Horn rule fires over two positive premises |
| polarity | flip | `cr-v1-pol-0000-flip` | proven `no` | premise turned negative and conclusion explicitly denied; the rule no longer fires |
| polarity | hold | `cr-v1-pol-0000-hold` | proven `yes` | rename + reorder + duplicate + irrelevant rule |
| polarity | abstain | `cr-v1-pol-0000-abstain` | unknown | a premise is missing; absence never becomes negation |
| polarity | abstain | `cr-v1-pol-0001-abstain` | unknown | rule premises absent; an irrelevant fact does not change that |
| constraints | base | `cr-v1-fin-0000-base` | proven `teal` | unique assignment; every constraint checked by enumeration |
| constraints | flip | `cr-v1-fin-0000-flip` | proven `amber` | exclusion retargeted; unique answer changes |
| constraints | hold | `cr-v1-fin-0000-hold` | proven `teal` | duplicated and reordered constraints; answer unchanged |
| constraints | abstain | `cr-v1-fin-0000-abstain` | inconsistent | the queried domain is entirely excluded |
| constraints | abstain | `cr-v1-fin-0001-abstain` | inconsistent | domain exclusion contradicts the stated domain |

Witnesses were checked against the state text by hand for the base records
above: relation paths are edges present in the text; Horn derivations cite
the rule and the leaf facts; constraint assignments satisfy every stated
constraint.

## Limits

- This pilot is sized for schema, oracle and renderer validation, **not** for
  accuracy claims or statistical power. No confirmatory endpoint is
  evaluated here.
- Oracle semantics are implemented once, in this crate. Independence reduces
  common-mode error; it does not make the oracle infallible.
- Production performance never filtered the pilot: all 180 records are
  emitted from latent worlds regardless of whether the production parser or
  solver could handle their text.
