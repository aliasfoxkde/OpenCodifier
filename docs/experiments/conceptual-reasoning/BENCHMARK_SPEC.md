# Benchmark Specification: Conceptual Reasoning v1

**Status:** proposed, subject to Phase 0/1 audit.  
**Pilot families:** relation composition, explicit polarity/Horn-style implication, small finite constraints.  
**Evaluation root:** benchmarks/conceptual-reasoning/  
**Independent oracle:** benchmark-only package under benchmarks/conceptual-reasoning/oracle/

## 1. Questions the benchmark must answer

1. Can the engine combine concepts and relations across held-out compositions, rather than match familiar sentence templates?
2. Can it identify necessary evidence and ignore irrelevant evidence?
3. Does changing a necessary premise produce the correct answer change?
4. Do meaning-preserving transformations leave the result invariant?
5. Does it distinguish positive evidence, explicit negation, contradiction, unknown and insufficient evidence?
6. Can every conclusion marked as proven carry a valid provenance-linked proof?
7. Does a code-only improvement retain the low-latency advantage?
8. Which layer failed: extraction, normalization, question focus, inference, proof checking, candidate alignment or policy?

A single aggregate accuracy number is insufficient.

## 2. Baseline surfaces

This benchmark is separate from the existing 120-item locked internal suite, JevBench-231 public split, jabr OOD evaluation and model-training corpora. Existing boards must remain unchanged and be re-run for anti-regression.

Values recorded at the audited base commit:

| Surface | System | Result | Recorded latency |
|---|---|---:|---:|
| Internal 120-item suite | zero-ML engine overall | 0.683 | 1.3 ms p50 |
| Internal relational-compositional class | zero-ML engine | 0.950 | 1.3 ms p50 |
| JevBench-231 | deterministic engine | 0.3766 | 2.0 ms p50 |
| JevBench-231 | E1-E Qwen3.5-2B verdict-slot LoRA | 0.6840 | 0.58 s p50 |
| Internal holdout suite | E1-E | 0.8083 | model-tier latency |

The 0.950 figure is only the internal relational-compositional class. It is not whole-suite or JevBench accuracy.

Sources of truth: docs/BENCHMARKS.md, benchmarks/decision-model/results/REPORT.md and benchmarks/decision-model/README.md.

## 3. Existing generator caveat

The current opencodifier-itemgen package generates a useful solver-verified training corpus. Its verifier calls the production extractor and RelationalSolver; its generation loop retries items that fail verification.

Do not reuse it as the gold-label oracle. That would make benchmark labels dependent on the system being tested and could discard valid scenarios the current engine cannot solve.

The new oracle must:
- Be a standalone benchmark-only Cargo package with its own workspace root and lockfile, or an equivalently isolated executable project.
- Have no dependency on opencodifier-engine, opencodifier-core or opencodifier-itemgen.
- Use independent latent-world types and reference semantics.
- Not call production extraction, solver, proof verifier or candidate scorer.
- Never discard a semantically valid scenario because production parsing/inference fails.
- Produce labels and witnesses/counterexamples from the latent world.

Production parser/solver results are evaluated against the oracle, not used to certify it.

## 4. Pilot families and deferred scope

Start with three families:

| Pilot family | Required semantics | Initial operations |
|---|---|---|
| Relation composition | Typed relations with declared properties; cycles and disconnected components | Reachability/composition only where valid |
| Polarity and implications | Explicit positive/negative evidence; implication direction and scope | Horn-style chaining; contradiction preservation |
| Finite constraints | Small finite domains with exact constraints | Elimination, propagation, unique solution, unsatisfiable/tied outcomes |

Unknown, contradiction, tie and insufficient-evidence cases are cross-cutting labels.

Pilot semantics are intentionally bounded:

- Relation composition: only explicitly declared relation properties are available. The pilot may declare depends_on transitive for its own task semantics; no other relation inherits transitivity by default.
- Horn-style implications: rules have a positive conjunction of premises and a positive conclusion. Explicit negative literals may be recorded, but absence never creates a negative fact. Do not implement contraposition, negation-as-failure or unrestricted classical logic in the pilot.
- Finite constraints: at most 8 variables, each with a domain of at most 4 values. Restrict constraints to explicitly documented allowed/forbidden values, pairwise not-equal, and directed requires constraints. The oracle may enumerate at most 4^8 assignments. Zero solutions means inconsistent; exactly one means uniquely solved; more than one means underdetermined. The production implementation must enforce an explicit work budget too.

Defer general-purpose SAT/SMT solving, broad quantification, general argumentation, temporal interval algebra, continuous/noisy dynamics and a generic proof DSL. Add a family only after a measured residual justifies it.

## 5. Two evaluation tracks

### Track A — inference-only
Pass typed facts and questions derived from the latent world directly to internal test interfaces for the reasoning component. This isolates inference from text extraction.

- Test adapters must not become public APIs.
- Convert oracle types to engine types through an explicit test adapter.
- Keep the oracle independent.
- Include candidate alignment and proof verification.
- If this requires distorting production architecture, document the limitation rather than creating a public benchmark-only schema.

### Track B — end-to-end
Render the same latent worlds into state text and run them through actual extraction and decision pipeline.

Record oracle facts, production-extracted facts, extraction omissions/additions, proof attempt/certificate, final distribution and policy outcome.

Do not generate only examples the production parser can handle. Parser failure is a valid benchmark failure.

## 6. Scenarios and transformations

Each scenario has a stable group ID. All variants and descendants remain in the same split.

- **FLIP:** change one answer-determining fact/constraint so the expected result changes. Strict success requires both pair members correct.
- **HOLD:** reorder premises, rename entities consistently, add irrelevant facts, or use a registered semantic-equivalent wording. The result remains unchanged.
- **TRANSFER:** preserve formal structure but use held-out domain vocabulary, template or operator composition.
- **ABSTAIN:** remove a necessary premise, create a real tie, or introduce unresolved conflict/underdetermination.

The independent oracle validates every transformation. Similar wording alone is not enough to call a variant HOLD.

Include positive/negative examples, one- and multi-step examples, hard negatives, cycles, disconnected components, out-of-ballot candidates, irrelevant-evidence growth, duplicate statements where semantics are defined, unknowns and contradictions.

## 7. Split and leakage policy

Use group-aware splits. Keep every base scenario, FLIP/HOLD twin, paraphrase, domain rendering and descendant together.

Create separately reported evaluation subsets:
1. In-distribution group holdout: unseen groups, familiar templates/domains/operator signatures.
2. Template-held-out: templates absent from train/development.
3. Composition-held-out: operator compositions absent from train/development.
4. Domain-held-out: entity vocabulary/domain absent from train/development.

A random group split does not establish composition/domain transfer. Audit overlap across scenario ancestry, normalized fact graphs, template IDs, operator signatures/compositions, entity vocabulary, domains, questions and candidate descriptions.

Keep challenge labels orthogonal where possible and report intersections; overlapping challenge labels are not independent observations.

Prefer an independent evaluator to reserve confirmatory seed/manifests until implementation freeze. Without one, call the set held-out, not blind. Publish seed and manifest after final evaluation for reproducibility.

## 8. Sample size and statistical protocol

Do not fix total dataset size before inspecting the pilot's paired disagreement profile.

1. Generate a small pilot for semantics, schema, renderer and oracle validation. Pilot size is not an accuracy claim.
2. Use development data to estimate baseline accuracy and paired disagreement.
3. Choose the minimum practically important effect before confirmatory evaluation. The initial +8 pp target is proposed, not a power calculation.
4. Calculate sample size for 80% power and two-sided 5% significance using paired, group-level outcomes.
5. Freeze endpoint, sample size, method, seeds and secondary comparison policy.
6. Use a pre-registered paired test and/or scenario-group bootstrap. Do not treat variants from one group as independent.
7. Control multiple comparisons for secondary family/subset claims or label them exploratory.
8. Use multiple generation seeds for robustness, not as a substitute for power.

If power requirements are impractical, narrow the claim or report an exploratory result. Do not lower the threshold after confirmatory results are opened.

## 9. Independent oracle methodology

The oracle latent-world model contains entities, typed relations, explicit polarity/provenance, finite-domain constraints, question/candidates, expected outcome and independent witness/counterexample.

Use reference algorithms that differ materially from the production implementation. For example, if production uses graph traversal, the reference may use a separately implemented reachability matrix or bounded path enumeration over small generated worlds. The finite-constraint oracle should use bounded exhaustive enumeration; the production solver may use propagation/search, giving the two paths independent failure modes.

Avoid shared semantic helpers between oracle and production. Shared serialization/stable IDs are acceptable; shared rule evaluation is not.

Validate the oracle with unit tests, hand-calculated examples, internal metamorphic checks, mutation tests and human review of a stratified sample. The oracle is software and can be wrong; independence and review reduce common-mode errors but do not make it infallible.

## 10. Versioned record shape

Use versioned JSONL. Illustrative record:

~~~json
{
  "schema_version": 1,
  "id": "cr-v1-rel-000001",
  "scenario_group": "rel-chain-0042",
  "family": "relation_composition",
  "domain": "service_dependencies",
  "template_id": "dependency-chain-v2",
  "operator_signature": ["depends_on", "transitive_reachability"],
  "seed": 20261212,
  "state_text": "billing depends on catalog. dispatch depends on billing.",
  "world": {
    "entities": ["billing", "catalog", "dispatch"],
    "relations": [
      {"subject": "billing", "predicate": "depends_on", "object": "catalog"},
      {"subject": "dispatch", "predicate": "depends_on", "object": "billing"}
    ]
  },
  "question": {
    "type": "choice",
    "text": "Which component is an upstream dependency of dispatch?",
    "candidate_ids": ["catalog", "billing", "reports"]
  },
  "expected": {
    "status": "proven",
    "answer_id": "catalog",
    "witness_id": "witness-0001"
  },
  "perturbation": {
    "kind": "base",
    "parent_id": null
  }
}
~~~

Actual schema must distinguish positive, explicit negative, unknown, conflict and underdetermined. Include source spans, oracle/generator versions, stable IDs and manifest references. Never invent confidence numbers as gold labels.

## 11. Metrics

Report overall and per family, depth, challenge subset and outcome.

| Metric | Definition |
|---|---|
| Exact inference accuracy | Correct inference result from typed facts |
| End-to-end decision accuracy | Correct final typed decision after parsing and policy |
| Extraction precision/recall | Production facts versus oracle facts |
| Proof precision | Correctness of accepted proof certificates |
| Proof coverage | Cases correctly answered with verified proof |
| Invalid-proof rate | Accepted proof whose conclusion does not follow; zero observed is necessary, not universal proof |
| Provenance integrity | Correct source evidence and rule ancestry |
| FLIP strict-pair accuracy | Both original and changed examples correct |
| HOLD invariance | Same correct result across semantic-preserving variants |
| Transfer accuracy | Performance on held-out templates/compositions/domains |
| Abstention quality | Appropriate no-proof/delegation/verify/abstain outcomes |
| False acceptance | Wrong answer accepted on unknown/conflict/tie cases |
| Selective risk/coverage | Error among accepted decisions by coverage |
| Calibration | ECE/Brier for delegated distributions, not exact proofs |
| Latency | Warm p50/p95, cold-start and bounded worst case |
| Determinism | Exact replay of decision and canonical proof artifact |

Keep no-proof, delegated guess, verify, abstain and proven results distinct. Delegation is not abstention.

## 12. Anti-regression and artifact rules

Re-run:
- The committed 120-item internal suite using its established runner.
- JevBench-231 using the repository's official method.
- jabr OOD if shared paths likely affect that board.

For the first promotion candidate, require no new wrong predictions on exact frozen internal and JevBench items. Report every changed item and paired comparison; a rounded tolerance smaller than one item is meaningless.

Keep raw outputs outside the source tree where existing conventions require it. Commit compact report, input/generator manifests, hashes, commands and environment record.

## 13. Dataset acceptance

- Independent oracle has no production crate dependency.
- Gold semantics are not derived from production extractor or solver.
- Production failures are not filtered from generated records.
- Schema and latent-world validation pass.
- Group/template/composition/domain leakage checks pass.
- FLIP/HOLD/TRANSFER/ABSTAIN are independently validated.
- Unknown/conflict/tie/incomplete evidence are represented.
- Fixed seed/version emits byte-identical canonical data.
- Stratified human-reviewed sample passes.
- Manifest records schema, oracle, generator, seeds, splits and SHA-256 hashes.
