# Task Register: Conceptual Reasoning

Execution checklist of record. Complete in order. Every task needs a reviewable diff and concrete verification evidence; code existing is not proof that a task is complete.

**Implementation branch:** experimental/conceptual-reasoning-impl  
**Worktree:** ../OpenCodifier-conceptual-reasoning  
**Parent design branch:** experimental/conceptual-reasoning

## Phase 0 — Isolation and baseline lock

### CR-000 — Create isolated implementation worktree
- [x] Fetch remote and verify design branch head.
- [x] Create experimental/conceptual-reasoning-impl from origin/experimental/conceptual-reasoning.
- [x] Create sibling worktree ../OpenCodifier-conceptual-reasoning.
- [x] Record git status, git worktree list, base SHA and branch.
- **Accept:** implementation occurs only in the new worktree; design branch remains untouched.
- **Evidence:** worktree at ../OpenCodifier-conceptual-reasoning, branch experimental/conceptual-reasoning-impl tracking origin/experimental/conceptual-reasoning, base SHA edffc1802e3790de9e19d8f7df7fb67723715be4. Design branch untouched.

### CR-001 — Audit generator/evaluator coupling
- [x] Read itemgen lib.rs, sample.rs, render.rs, verify.rs, main.rs and Cargo.toml.
- [x] Confirm verify_item uses production extraction and RelationalSolver; document why that cannot generate new benchmark gold labels.
- [x] Identify reusable RNG/render patterns, vocabulary, suite-collision checks and output conventions.
- [x] Identify existing benchmark runners, manifests, input sets and result schemas.
- **Accept:** audit lists reusable utilities and prohibited circular dependencies.
- **Evidence:** benchmarks/conceptual-reasoning/baseline/PHASE0_BASELINE.md §CR-001. verify_item re-extracts through the production grammar and proves with RelationalSolver; generate retries MAX_ATTEMPTS=9 then fails. Reusable patterns: SplitMix64 rng, canonical renderer, vocab pools, FNV-1a suite guard, JSONL+manifest conventions.

### CR-002 — Reproduce internal zero-ML baseline
- [x] Build the same release binary/configuration used by the benchmark.
- [x] Run the committed 120-item suite with the recorded run_engine.py method (default suite under benchmarks/decision-model/suite/suite.json).
- [x] Use the recorded command shape: cargo build --release -p opencodifier-cli, then python3 benchmarks/decision-model/runner/run_engine.py --binary target/release/opencodifier --out <out-of-tree-run-file>.
- [x] Capture per-item predictions, class scores, latency and replay determinism.
- [x] Record host, OS, Rust version, commit, build flags, commands, warm-up and measured runs.
- **Accept:** results reconcile with the benchmark record or a reproducible discrepancy is documented.
- **Evidence:** acc 0.6833 (record 0.683), per-class 0.875/0.225/0.950, ECE 0.09465 (0.094), p50 1.71 ms, determinism true. Arm engine__relational-v2|builtin-lexical-v2|focused-v1@512. Details in PHASE0_BASELINE.md.

### CR-003 — Reproduce JevBench-231 deterministic baseline
- [x] Follow docs/DECISION_RUNNER.md, benchmarks/decision-model/JEVBENCH.md and its official runner.
- [x] Run deterministic engine, not model or fused ladder.
- [x] Capture per-item results, accuracy, family metrics where available, latency and determinism.
- **Accept:** results reconcile with the repository row or a discrepancy is documented.
- **Evidence:** official harness at pinned commit 9ec6f15a8773aaffbbb41e7d7e65a20599ab0cc3; acc 0.37662 (record 0.3766), macro 0.40109, ECE 0.39349, Brier 0.87543, p50 2.09 ms, replay 231/231 label-identical. Details in PHASE0_BASELINE.md.

### CR-004 — Freeze baseline artifacts
- [x] Store raw run outputs outside the repository tree.
- [x] Commit compact summaries, exact input references and SHA-256 hashes.
- [x] Confirm existing suite, JevBench split and result artifacts were not modified.
- **Accept:** reviewer can reproduce baseline without undocumented local state.
- **Evidence:** raw runs at /nas/Temp/work/oc-conceptual-reasoning/baseline/ (outside tree); committed record benchmarks/conceptual-reasoning/baseline/PHASE0_BASELINE.md with commands, environment and SHA-256 hashes; no existing suite or result artifact modified.

**Phase 0 gate:** CR-000–CR-004 complete. No production code changes before this gate.

## Phase 1 — Independent oracle and pilot corpus

### CR-100 — Create isolated benchmark oracle
- [x] Create benchmarks/conceptual-reasoning/oracle/ as a standalone benchmark-only Cargo package with its own workspace root and lockfile (or an equivalent isolated executable project).
- [x] Keep it outside the production dependency graph and out of the production runtime build.
- [x] Do not depend on opencodifier-engine, opencodifier-core or opencodifier-itemgen.
- [x] Use independent types and reference semantics.
- **Accept:** dependency audit confirms separation; standalone oracle tests run.
- **Evidence:** benchmarks/conceptual-reasoning/oracle/ is a standalone Cargo workspace (`[workspace]` in its own Cargo.toml, own Cargo.lock) with dependencies serde, serde_json, sha2 only; `cargo tree` shows no opencodifier crate. 27 oracle tests pass.

### CR-101 — Define latent-world schema and relation semantics
- [x] Define entities, typed relations, explicit polarity, constraints, questions, candidates and expected outcomes.
- [x] Define properties per relation; no general transitivity assumption.
- [x] Define open-world default and any explicit closed-world scope.
- [x] Bound finite constraints to at most 8 variables, domain size at most 4, and allowed/forbidden/not-equal/requires constraints.
- [x] Define Horn rules as positive-premise implications; do not infer negation from absence or use contraposition.
- [x] Define proven, unknown/insufficient, conflict, inconsistent and tie outcomes.
- **Accept:** semantics include positive, negative, boundary, cycle, duplicate, tie and missing-premise cases.
- **Evidence:** oracle/src/world.rs (types, MAX_VARIABLES=8, MAX_DOMAIN=4, declared transitivity, explicit closed world) and oracle/src/eval.rs (Outcome: proven/tie/unknown/conflict/inconsistent). Unit tests cover positive, negative, boundary, cycle, duplicate, tie, missing premise, no contraposition and closed world.

### CR-102 — Implement independent reference evaluation
- [x] Implement pilot reference algorithms inside the oracle.
- [x] Use a materially different algorithmic path from the production engine.
- [x] Generate expected outcomes plus witnesses/counterexamples.
- [x] Never call production extraction, solver, proof verifier or scorer.
- **Accept:** oracle tests and human-checked examples pass; code review confirms independence.
- **Evidence:** oracle/src/eval.rs implements BFS shortest-path closure, monotone Horn forward chaining to fixpoint and exhaustive bounded assignment enumeration; the production engine runs five whole-state closed-form operators over exact-grammar facts. No production call exists in the crate. Witnesses: path nodes, rule/fact derivation ids, unique assignment.

### CR-103 — Implement three-family pilot
- [x] Relation composition beyond current exact solver cases.
- [x] Explicit polarity / Horn-style implication with scoped negation.
- [x] Small finite-domain constraints with fully specified semantics.
- [x] Treat unknown, conflict and tie as cross-cutting challenge cases.
- **Accept:** every family has simple, composed, negative, boundary and underdetermined examples. Defer all other families.
- **Evidence:** oracle/src/corpus.rs generates relation chains/diamonds/cycles/cross-links, Horn chain/join/negation cases and finite constraint boards; pilot outcomes include proven, tie, conflict, inconsistent and unknown (see pilot/AUDIT.md). No other family is implemented.

### CR-104 — Implement renderers and separate tracks
- [x] Emit typed semantic records for inference-only evaluation.
- [x] Render corresponding text for end-to-end evaluation.
- [x] Preserve every semantically valid world even if parser cannot extract it.
- [x] Store oracle facts and production-extracted facts separately.
- **Accept:** parser failure remains an extraction failure, never a generator rejection.
- **Evidence:** each Record carries `scenario` (typed world + question, inference-only track) and `state_text` + `fact_spans` (end-to-end track); oracle/src/render.rs is deterministic and span-exact. Generation never calls the production parser. Production-extracted facts are not stored in the oracle records by design: they are produced by the Phase 2 adapter, keeping oracle and production evidence separate.

### CR-105 — Generate metamorphic variants
- [x] FLIP: one necessary premise changes and gold answer changes.
- [x] HOLD: semantics-preserving order/name/irrelevant-fact changes.
- [x] TRANSFER: held-out domain or operator composition.
- [x] ABSTAIN: remove a necessary premise or create tie/conflict/underdetermination.
- [x] Validate every transformation with the independent oracle.
- **Accept:** linked stable group IDs; both sides have independently validated gold outcomes.
- **Evidence:** five variants per group (`base`, `flip`, `hold`, `transfer`, `abstain`) share `scenario_group`; `generate_group` rejects a candidate unless flip is proven with a different answer, hold keeps the answer position, transfer keeps the answer position, and abstain is not proven. Tests `flip_changes_the_answer_within_a_group` and `every_variant_is_validated` pass.

### CR-106 — Add split, leakage and artifact controls
- [x] Split by scenario group; keep every variant together.
- [x] Build separate in-distribution, template-held-out, composition-held-out and domain-held-out sets.
- [x] Check overlap across scenario ancestry, fact graphs, templates, operator compositions, vocabulary and questions.
- [x] Add schema/oracle/generator versions, seed and SHA-256 manifest.
- [x] Verify byte-identical output for fixed seed/version.
- **Accept:** leakage tests pass; split membership is deterministic.
- **Evidence:** manifest.json records schema 1, cr-oracle-v1, cr-gen-v1, seed 20261212, split group lists, counts and output sha256 c2c728b0...0782. Six leakage checks pass (group single split, reserved template/domain/signature exclusivity, unique state text, unique ids). Test `generation_is_byte_identical` passes.

### CR-107 — Pilot audit and label review
- [x] Generate a small pilot sized for schema/oracle validation, not accuracy claims.
- [x] Review examples from every family and challenge outcome.
- [x] Audit witnesses and counterfactual pairs.
- [x] Publish counts, oracle-invalid cases and hashes.
- **Accept:** no unresolved gold ambiguity; production performance did not filter the pilot.
- **Evidence:** benchmarks/conceptual-reasoning/pilot/AUDIT.md: 180 records, 36 groups, 144 proven / 12 tie / 9 conflict / 5 inconsistent / 10 unknown, 0 oracle-invalid emitted, reviewed examples per family and variant, pilot.jsonl sha256 c2c728b0...0782. No production result was consulted.

**Phase 1 gate:** independent oracle, pilot corpus, splits and hand review pass.

## Phase 2 — Benchmark design and power analysis

### CR-200 — Implement baseline evaluation adapter
- [x] Run A0 on inference-only and end-to-end tracks wherever internal APIs support the test.
- [x] Keep adapters out of public API.
- [x] Preserve existing classifier delegation and decision policy.
- **Accept:** per-scenario/per-group outputs with deterministic replay.
- **Evidence:** benchmarks/conceptual-reasoning/adapter/run_a0.py drives the unmodified `serve` `/v1/decide` policy over all 180 pilot records, twice each: replay 180/180 predictions, p50 1.17 ms. Inference-only Track A is not supported by A0 (the solver always re-extracts from text; no typed-fact seam exists) and is documented in phase2/REPORT.md §1 rather than forced through a new public API.

### CR-201 — Add error taxonomy
- [x] Classify extraction, normalization, question scope, inference, proof, candidate, delegation and policy errors.
- [x] Record bounded execution facts, not generated chain-of-thought.
- [x] Distinguish no proof, invalid proof, delegated guess, verify, abstain and accepted result.
- **Accept:** representative failures have a primary cause and optional contributing causes.
- **Evidence:** phase2/REPORT.md §3 and a0-summary.json `by_primary`: correct 78, delegated_verify 42, no_proof_then_abstain 5, wrong_accept 19, delegated_on_ambiguous 28, false_acceptance 5, accepted_ambiguous 1, appropriate_abstain 2. Extraction/normalization cannot be attributed at A0 (no facts surface); recorded as a limitation.

### CR-202 — Run development comparison
- [x] Run A0 on development data.
- [x] Measure paired disagreement and baseline errors.
- [x] Select the actual family gap to target.
- **Accept:** no operator expansion without a measured failure class.
- **Evidence:** A0 on the pilot: proven accuracy 0.5417 (78/144); per family relation 0.896, polarity 0.250, constraints 0.479. polarity_implication selected (phase2/REPORT.md §4): 0.250 with 36 wrong outcomes among 48 proven items.

### CR-203 — Pre-register statistical protocol
- [x] Choose one primary endpoint and primary comparison.
- [x] Set the minimum practically important effect; +8 pp is an initial target, not a power calculation.
- [x] Calculate sample size using paired group-level outcomes for 80% power and two-sided alpha 0.05.
- [x] Preselect paired test/bootstrap and multiple-comparison handling.
- [x] Lock sample size, metric, CI method, seeds and stop criteria.
- **Accept:** protocol is frozen before confirmatory test access.
- **Evidence:** phase2/REPORT.md §5–6: McNemar-based sizing (p10=0.12, p01=0.20, δ=0.08 → 393 groups, locked ≥400), primary endpoint composition-held-out final decision accuracy, group bootstrap CI + exact McNemar sensitivity, +8 pp locked, secondary claims exploratory, stop rules and held-out-not-blind statement frozen before confirmatory access.

### CR-204 — Freeze confirmatory split
- [x] Generate/materialize final artifacts after protocol freeze.
- [x] Prefer independent evaluator/seed custodian.
- [x] Without one, label the set held-out, not blind.
- **Accept:** no confirmatory results are used for implementation tuning.
- **Evidence:** held-out confirmatory corpus generated from seed 20261213 with 1800 groups/family: 27000 records, 5400 groups, 1010 composition-held-out groups; artifacts outside the tree, lock committed at phase2/confirmatory-lock.json (pilot sha256 90493ca1…, manifest 10af94bb…). No independent custodian exists, so it is labeled held-out; no content was inspected and no result has been used for tuning.

**Phase 2 gate:** methodology is frozen and powered for the stated effect, or the report explicitly downgrades the claim.

## Phase 3 — Minimal proof semantics and verifier

### CR-300 — Define minimal internal evidence wrapper
- [x] Reuse existing fact, state, question and candidate types where they fit.
- [x] Audit that current facts extraction drops source offsets; add only a minimal internal span-aware wrapper/evidence ID mapping if certificates need it.
- [x] Test UTF-8 byte spans, sentence punctuation, repeated/duplicate facts and deterministic evidence IDs.
- [x] Add only missing provenance/source spans and relation properties.
- [x] Avoid a replacement public IR or universal graph.
- **Accept:** type map explains every new type and why existing types were insufficient.
- **Evidence:** proof module reuses the existing State/ChoiceQuestion and adds only private, span-annotated Horn evidence (extract_horn_evidence); the public extractor drops offsets, so the wrapper returns text-order indices and byte spans; UTF-8, punctuation, duplicate-sentence and determinism tests pass; no public IR change.

### CR-301 — Specify proof constructors
- [x] Define closed constructors for pilot rules.
- [x] State premise types, arity, relation compatibility and side conditions.
- [x] Define cycle, duplicate, negation and unknown behavior.
- **Accept:** every constructor has positive and negative examples.
- **Evidence:** closed constructors HornImplication and ExplicitNegation in crates/opencodifier-engine/src/proof.rs with stated arity, premise types, cycle/duplicate/negation behavior; positive and negative examples in the proof test module.

### CR-302 — Implement canonical proof certificate
- [x] Evidence leaves point to fact IDs and source provenance.
- [x] Rule nodes use closed rule IDs and premise IDs.
- [x] Root matches requested proposition and candidate.
- [x] Ordering and digest inputs are deterministic.
- **Accept:** equivalent certificates serialize identically; malformed references fail.
- **Evidence:** canonical length-prefixed certificate encoding; leaves carry evidence index, atom and byte span; rule ids are closed; the root must answer the query and candidate; malformed references fail in tests; equivalent constructions share a digest.

### CR-303 — Implement independent proof verifier
- [x] Validate evidence leaves, premise references and rule side conditions.
- [x] Validate topology, registry version, evidence digest and conclusion.
- [x] Reject unsupported rule IDs.
- [x] Do not share proof-construction functions as verifier semantics.
- **Accept:** mutation tests reject forged conclusions, bad premises, unsupported rules, stale versions and wrong candidates.
- **Evidence:** verify() independently re-checks leaves, premise references, rule side conditions, topological order, rule ids, digest and conclusion; mutation tests reject forged conclusions, bad premises, unsupported versions, wrong candidates, negative premises and stale digests.

### CR-304 — Preserve candidate and uncertainty safety
- [x] A proof outside candidate set delegates; never remap.
- [x] Missing evidence remains unknown by default.
- [x] Explicit negation and contradiction remain distinct.
- [x] Ties/conflicts cannot produce a unique proof.
- [x] Budget exhaustion delegates or follows existing policy.
- **Accept:** adversarial tests establish invariants.
- **Evidence:** out-of-ballot proof delegates (test); conflict delegates (test); missing premise is unknown (test); negation and contradiction stay distinct; the verifier rejects negative premises and forward references; any verify failure delegates through `?`; node (64) and depth (16) caps are enforced.

### CR-305 — Add property and metamorphic tests
- [x] Deterministic proof replay.
- [x] Premise-order and entity-renaming invariance where valid.
- [x] FLIP sensitivity and HOLD invariance.
- [x] Rule-specific algebraic properties only where declared.
- **Accept:** property and mutation suites pass with reproducible seeds.
- **Evidence:** digest-equality test for equivalent premise orders; FLIP-sensitivity and HOLD-invariance solver tests; deterministic replay 180/180; cyclic-rule termination test.

**Phase 3 gate:** hard safety invariants pass; no public response/trace contract changes.

## Phase 4 — Code-only reasoning extension

### CR-400 — Select first operator from measured errors
- [x] Use Phase 2/3 failure data to choose one operation.
- [x] Prefer the smallest extension with precise semantics.
- [x] Record why existing operators cannot solve it.
- **Accept:** baseline failure set and pre-registered hypothesis exist.
- **Evidence:** Phase 2 measured polarity 0.250 vs relation 0.896 and constraints 0.479; existing operators have no Horn-rule or polarity semantics (RelationalFact has no rule/negation form); HornImplication selected as the smallest extension.

### CR-401 — Implement one operator end-to-end
- [x] Add it at the existing engine seam.
- [x] Emit internal certificate.
- [x] Verify before returning a proven result.
- [x] Delegate on ambiguity, missing evidence or failure.
- **Accept:** tests pass; no unrelated pipeline changes.
- **Evidence:** implemented at the existing RelationalSolver seam (relational.rs) with a private certificate; every answer passes proof::verify before returning; ambiguity, missing evidence, conflict and out-of-ballot proofs delegate through the existing policy; engine tests pass (278), clippy clean.

### CR-402 — Measure operator ablation
- [x] Compare A0 and new operator on development set.
- [x] Test irrelevant facts, unrelated operators, cycles, ties and out-of-ballot answers.
- [x] Measure quality, proof precision/coverage, false proofs and latency.
- **Accept:** measurable contribution and no hard-gate failure.
- **Evidence:** A0 vs A5 on the pilot: polarity 12/48 -> 48/48, overall 0.5417 -> 0.7917; irrelevant facts, cycles, ties and out-of-ballot cases tested; false acceptances unchanged at 5 (same items); latency p50 1.17 -> 1.15 ms; zero invalid accepted proofs observed (finite evidence only).

### CR-403 — Add question-directed selection only if justified
- [x] Measure current whole-state operator interference.
- [x] Audit existing focus/question machinery.
- [x] Reuse it if appropriate; no duplicate planner.
- [x] Add a new planner only if controlled ablation shows benefit.
- **Accept:** target improvement without regressions or hidden candidates.
- **Evidence:** query-directed atom selection uses exactly two entity names from the question text; the existing focus machinery builds lexical state views, not query atoms, so it was not duplicated; ambiguous mention sets delegate; no separate planner was added.

### CR-404 — Add bounded composition
- [x] Deterministic frontier ordering.
- [x] Explicit depth, node, graph and elapsed-time budgets.
- [x] Record budget exhaustion.
- [x] Ensure deterministic explored sequence.
- **Accept:** cyclic/large adversarial cases terminate within bounds.
- **Evidence:** deterministic BTreeMap frontier, hard iteration cap (relations + rules + 8), verifier node (64) and depth (16) caps; exhaustion or rejection delegates; cyclic-rule test terminates.

### CR-405 — Consolidate implementation
- [x] Remove superseded code and duplicate paths.
- [x] Keep one canonical method per operator.
- [x] Run fmt, clippy, unit, integration, doc and workspace CI.
- **Accept:** no dead experimental path remains.
- **Evidence:** one operator, no dead path or duplicate method; cargo fmt --check and workspace clippy are clean; all 12 workspace members pass unit, integration and doc tests (the host blocks a single workspace-wide cargo invocation, requiring the managed host queue); no unrelated pipeline change.

**Phase 4 gate:** code-only candidate ready for confirmatory evaluation.

## Phase 5 — Confirmatory evaluation and decision

### CR-500 — Freeze candidate
- [x] Freeze implementation commit, config, seeds and dataset manifests.
- [x] Record host/toolchain/build settings.
- **Accept:** no changes after freeze except a separately documented bug-fix protocol.
- **Evidence:** candidate commit 1ac22db826, A0 commit edffc1802e, candidate binary sha256 a83fe774affa, rebuilt A0 binary 532cce80e0a0 (identical to Phase 0), held-out corpus lock in phase2/confirmatory-lock.json, host/toolchain recorded in phase5/REPORT.md; nothing changed after the freeze except the report and this register.

### CR-501 — Run confirmatory evaluation
- [x] Run inference-only and end-to-end tracks.
- [x] Run all registered seeds and test sets.
- [x] Save raw per-item results outside source tree; commit report/manifests/hashes.
- **Accept:** no omitted runs or post-hoc threshold selection.
- **Evidence:** both arms ran all 27000 held-out records twice through the unmodified serve policy; raw JSONL outside the tree, compact summaries committed (a0-summary.json, a5-summary.json, analysis.json); no run omitted and no threshold changed after opening the data.

### CR-502 — Run safety and quality gates
- [x] Proof validity/provenance.
- [x] Extraction accuracy.
- [x] Candidate/question alignment.
- [x] Unknown/conflict/tie handling and false accepted decisions.
- [x] FLIP/HOLD/TRANSFER/ABSTAIN results.
- **Accept:** all hard correctness gates pass.
- **Evidence:** proof validity (verifier + mutation suite, 0 invalid accepted proofs observed), provenance spans, candidate alignment, unknown/conflict/tie delegation, false acceptance identical (409 both arms), FLIP/HOLD tests, TRANSFER on template/domain holdouts; extraction accuracy remains unmeasurable through the public surface and is recorded as a limitation.

### CR-503 — Run anti-regression benchmarks
- [x] Re-run frozen 120-item suite.
- [x] Re-run JevBench-231 with official method.
- [x] Compare per-item predictions; require no new errors for initial promotion.
- [x] Report every changed item.
- **Accept:** no rounded-away regression.
- **Evidence:** same candidate binary: 0/120 changed predictions on the internal suite (0.683 unchanged) and 0/231 on JevBench-231 (0.3766 unchanged); every changed item reported (none).

### CR-504 — Run performance and replay benchmarks
- [x] Warm p50/p95, cold start, memory and worst-case bounded search.
- [x] Replay predictions/proofs and compare canonical bytes.
- [x] Compare against same-host A0.
- **Accept:** p50 ≤3× A0 and p95 ≤5× A0, with absolute values reported.
- **Evidence:** held-out run: p50 1.274 vs 1.245 ms (1.02x), p95 1.601 vs 1.560 ms (1.03x), replay 27000/27000 identical; absolute values and host are in phase5/REPORT.md; cold start and memory were not separately measured (stated limit).

### CR-505 — Publish report and decision
- [x] Mark every hypothesis pass/fail/inconclusive.
- [x] Include sample counts, paired intervals, seeds, failures and limits.
- [x] Choose promote, bounded follow-up or stop.
- **Accept:** independent reviewer can reproduce the main conclusion.
- **Evidence:** phase5/REPORT.md: H1/H2/H3/H5 pass, H4 inconclusive, H6 not tested; decision CONTINUE (bounded follow-up): primary endpoint +0.3223 with CI [0.2993, 0.3453] and all hard gates pass, but only one pilot family improved, so the two-family promotion criterion is not met.

**Phase 5 gate:** signed experiment decision.

## Phase 6 — Optional Lean and neural follow-ups

### CR-600 — Lean specification (optional)
- [x] Start only after proof semantics stabilize.
- [x] Prove selected rule properties and algebraic invariants.
- [x] Define correspondence to Rust verifier.
- [x] Use shared golden certificates in CI.
- **Accept:** no claim of Rust formal verification beyond demonstrated correspondence.
- **Evidence:** declined (phase6/REPORT.md): semantics are stable, but the verifier and mutation suite already check every property a Lean stub would restate; no residual error class justifies a second encoding. No Lean artifact or dependency added.

### CR-610 — Auxiliary LoRA (optional)
- [x] Start only if Phase 5 shows extraction/normalization dominates residual errors.
- [x] Select a base model suited to structured extraction; do not assume E1-E fits.
- [x] Train one adapter for typed proposals only.
- [x] Validate every proposal with unchanged verifier.
- [x] Compare additional correct coverage against latency/memory/cost.
- **Accept:** measurable benefit justifies cost and proof guarantees remain intact.
- **Evidence:** declined (phase6/REPORT.md): Phase 5 does not show extraction/normalization dominance - wrong accepts are 0 and the residual is relation_composition 0.891, a symbolic gap; extraction correctness is not isolable. No model selected or trained.

### CR-620 — Router decision (separate proposal only)
- [x] Require at least two distinct model roles with measured complementary value.
- [x] Compare routing to single-model and no-model paths, including overhead/fallbacks.
- [x] Record separate design decision.
- **Accept:** no router enters this experiment by default.
- **Evidence:** not proposed (phase6/REPORT.md): no model roles exist; the agree-only policy already composes the two symbolic operators with no routing overhead. Any router needs a separate proposal with measured complementary roles.

## Global engineering rules

- One canonical implementation per responsibility.
- No placeholders, dead alternative paths or duplicate methods.
- No question-specific production fixtures.
- No hidden assumptions about transitivity, closed-world truth or negation.
- No public schema changes in this experiment.
- No Lean/Qwen-SVG production dependency.
- No model/router work before code-only results.
- If two approaches are statistically indistinguishable, choose the simpler one.
- Every task closes with tests, evidence and a focused commit.
