# Benchmark Specification: Conceptual Reasoning v1

**Status:** proposed benchmark contract; generator implementation pending.  
**Canonical location:** crates/opencodifier-itemgen for generation and oracle code; emitted immutable artifacts under benchmarks/conceptual-reasoning/.

## 1. What this benchmark must establish

The experiment needs to distinguish genuine compositional improvement from better matching of familiar sentence templates.

It must answer:

1. Can the engine correctly combine multiple concepts and relations when the composition was not present in development examples?
2. Can it identify which evidence is relevant and ignore irrelevant evidence?
3. Does a minimal change to a necessary premise change the answer when it should?
4. Does a meaning-preserving change leave the answer unchanged?
5. Does it recognize missing, contradictory, tied, or insufficient evidence and abstain rather than manufacture certainty?
6. Are accepted conclusions accompanied by valid, provenance-linked proof certificates?
7. Does the gain remain useful at deterministic-engine latency?

The benchmark is separate from the existing 120-item locked suite, JevBench-231, and jabr OOD evaluation. Those existing boards remain unchanged.

## 2. Target dataset size and families

Generate 4,000 canonical base scenarios for v1: 8 families × 500 scenarios. This is a target for the first complete dataset, not a claim that these records already exist.

| Family | Scope | Examples of required operations |
|---|---|---|
| Relation chains | Dependencies, precedence, reachability, implication chains | Composition, transitive closure where valid, path reasoning |
| Polarity and negation | Explicit positive/negative facts, necessary/sufficient conditions | Negation handling, contradiction detection, scope preservation |
| Constraints | Required, forbidden, mutually exclusive, capacity and assignment constraints | Constraint propagation, elimination, satisfiability |
| Sets and quantification | Membership, inclusion, all/some/none, exactly/at-least/at-most | Set operations, quantifier scope, cardinality |
| Aggregation and comparison | Counts, thresholds, extrema, rankings | Arithmetic, argmax/argmin, tie detection |
| Temporal reasoning | Before/after, deadlines, intervals, explicit event order | Partial-order reasoning, interval constraints |
| Evidence and provenance | Multiple sources, duplicate evidence, source identity, conflicting claims | Evidence selection, support/contradiction, provenance retention |
| Unknown and ambiguity | Missing premises, underdetermined outcomes, cycles, unresolved conflicts | Open-world handling, proof failure, abstain/verify |

Every family must include single-step controls, multi-step cases, distractors, hard negatives, and cases that cannot be answered from the supplied evidence.

Do not treat every relation as transitive. The generator must declare the algebraic properties of each relation explicitly.

## 3. Metamorphic and counterfactual variants

Each canonical scenario belongs to a scenario group. Generate linked variants for the following conditions:

- **FLIP:** change exactly one answer-determining premise or constraint so the gold answer changes. Both the original and changed item must be scored; a successful flip requires both answers correct.
- **HOLD:** apply meaning-preserving transformations: reorder premises, rename entities consistently, add irrelevant facts, add harmless duplicates where duplicate semantics permit, or use a separately registered equivalent wording. The answer and proof obligation must remain equivalent.
- **TRANSFER:** hold the underlying reasoning structure constant while moving to a held-out domain vocabulary, entity type, or operator composition.
- **ABSTAIN:** remove a necessary premise, introduce a genuine tie, or add an unresolved contradiction. The expected result is the policy-appropriate abstain/verify outcome, not a forced answer.

A transformation must be validated against the independent oracle before it is admitted. A paraphrase is not a HOLD merely because it looks similar to a human reader.

Pair IDs and parent scenario IDs must be retained in the dataset. All members of a pair or group must remain in the same split.

## 4. Split policy and leakage controls

Use group-level splits, not random row splits:

- Train: 60% of scenario groups.
- Development: 20% of scenario groups.
- Hidden test: 20% of scenario groups.

The hidden test must additionally include three separately reported challenge subsets:

1. **Template-held-out:** surface grammar templates not used in train or development.
2. **Composition-held-out:** familiar primitive operators combined in unseen sequences or structures.
3. **Domain-held-out:** unfamiliar entity names and domain vocabulary with the same formal semantics.

The split key must include template family, operator signature, and scenario-group identity. Entity names, paraphrase siblings, FLIP/HOLD pairs, and generated descendants may not cross a split boundary.

Use fixed, recorded seeds. Keep the hidden-test seed and generated artifacts outside the training process. Publish SHA-256 manifests for every emitted dataset and oracle version. A future model may use the training split; the deterministic engine must not receive handwritten exceptions derived from hidden examples.

## 5. Independent oracle

The oracle must not call RelationalSolver, the new proof verifier, or any engine inference function to decide the expected answer. Otherwise the benchmark risks verifying the implementation against itself.

Generate each scenario from a latent world model containing:
- Canonical entities and typed relations.
- Explicit positive and negative facts.
- Declared relation properties and constraints.
- The intended question and candidate set.
- The expected result, including whether the evidence is sufficient.
- An independently generated witness or counterexample.

Compute the gold result from the latent world model using reference semantics in opencodifier-itemgen. Generate expected proof obligations and evidence IDs separately from the production verifier. Differential tests then compare the production engine with the independent oracle.

The oracle itself needs unit tests, metamorphic tests, and hand-reviewed examples. Every operator must include positive, negative, boundary, tie, contradiction, and missing-evidence cases.

For any item where the question is not fully determined by the world model, the oracle must emit unknown/ambiguous rather than guessing.

## 6. Proposed record schema

The emitted format should be versioned JSONL. The following is illustrative; implementation should reuse existing itemgen conventions where possible rather than introducing a second dataset framework.

~~~json
{
  "schema_version": 1,
  "id": "cr-v1-rel-000001",
  "scenario_group": "rel-chain-0042",
  "split": "hidden_test",
  "family": "relation_chain",
  "domain": "service_dependencies",
  "template_id": "dependency-chain-v2",
  "operator_signature": ["depends_on", "transitive_reachability"],
  "seed": 20261212,
  "state_text": "billing depends on catalog. dispatch depends on billing.",
  "facts": [
    {
      "id": "f1",
      "kind": "relation",
      "subject": "billing",
      "predicate": "depends_on",
      "object": "catalog",
      "polarity": "positive",
      "source_id": "s1"
    }
  ],
  "question": {
    "type": "choice",
    "text": "Which component is an upstream dependency of dispatch?",
    "candidate_ids": ["catalog", "billing", "reports"]
  },
  "expected": {
    "status": "proven",
    "answer_id": "catalog",
    "support_ids": ["f1", "f2"],
    "proof_template": "dependency-transitivity-v1"
  },
  "perturbation": {
    "kind": "base",
    "parent_id": null
  }
}
~~~

The complete schema should include source spans, oracle version, generator version, and perturbation metadata. Do not add ungrounded confidence numbers to gold labels. Unknown and contradiction are explicit states, not empty or missing answer strings.

## 7. Metrics

Report aggregate results and per-family/per-subset results.

| Metric | Definition |
|---|---|
| Exact decision accuracy | Correct typed answer/outcome divided by all cases |
| Proof precision | Accepted proof certificates whose conclusions follow from their cited premises |
| Proof coverage | Cases correctly answered with a valid proof divided by all cases |
| Unsupported-proof rate | Accepted proofs that do not follow from cited premises; target is exactly zero |
| Evidence precision/recall | Correctness and completeness of cited supporting evidence |
| FLIP strict-pair accuracy | Both original and counterfactual members correct |
| HOLD invariance | Same correct result across all semantics-preserving variants |
| Transfer accuracy | Accuracy on held-out domains and compositions |
| Abstention quality | Correct abstain/verify behavior on insufficient, tied, or contradictory cases |
| Selective risk / coverage | Error among accepted cases at each coverage level |
| Calibration | ECE and Brier score for non-proof delegated distributions |
| Latency | Warm p50/p95 plus cold-start and worst-case bounded-search latency |
| Determinism | Exact output and proof-certificate replay equality |

A perfect proof-validity score does not imply perfect fact extraction. Report extraction errors separately from inference errors and policy-gate errors.

## 8. Required slices

At minimum, report:
- One-step versus two-to-eight-step reasoning depth.
- Primitive operator versus composed operator.
- In-distribution versus each held-out subset.
- Positive, negative, contradictory, and unknown evidence.
- Candidate-set size and candidate-order position.
- Irrelevant-evidence volume.
- Premise order and entity renaming.
- Unique winner versus tie.
- Each family crossed with FLIP/HOLD/TRANSFER/ABSTAIN.

Also include a failure ledger with input, extracted facts, chosen operators, proof certificate, expected result, actual result, and classified root cause.

## 9. Existing benchmarks and anti-regression

Before any implementation change, reproduce:
- The existing internal locked suite and its per-class results.
- JevBench-231 with the repository's official harness and exact pinned configuration.
- The current zero-ML engine and E1-E reference arms where available.

Do not add the new records to an existing benchmark to make a combined number look better. Publish the new suite as its own board. Preserve the old result artifacts and manifests.

## 10. Dataset acceptance

The dataset is not ready for model or engine tuning until:
- Every record passes schema validation.
- All group and split leakage tests pass.
- Every FLIP/HOLD transformation is validated by the independent oracle.
- Every gold proof witness can be checked by a separate reference checker.
- Unknown, contradiction, tie, and incomplete-evidence labels are represented in every relevant family.
- The same seed and generator version produce byte-identical canonical records.
- A small human-reviewed sample from every family is checked against the intended semantics.
- The manifest records generator, oracle, schema, seed, and content hashes.
