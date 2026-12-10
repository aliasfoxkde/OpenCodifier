# OC-CLM: Encoder-Independent Contrastive Decision Models

**Status:** Research/design proposal only. No runtime integration or new training arm is shipped by this document.  
**Last reviewed:** 2026-12-10

## Executive decision

Use Contrastive-LM (CLM) as an **architecture, objective, and training-pipeline reference**. Do not adopt its Qwen3-8B-locked checkpoint as OpenCodifier's production encoder, and do not make OpenCodifier dependent on Qwen3-8B.

The recommended research direction is an encoder-independent OpenCodifier contrastive scorer:

- A pluggable encoder produces a fixed-width representation for a state/query and each candidate/action.
- Separate state and action projection heads map those representations into a shared scoring space.
- A learned scale and cosine/dot-product score rank only the supplied candidates.
- Rust owns the distribution, calibration, confidence gates, trace, cache identity, and abstention.
- The encoder and projection heads are optional artifacts. The deterministic engine remains useful without either.

Start by comparing existing small embedding encoders and Qwen3.5-2B base/E1-E representations. Train projection heads first; investigate a contrastive LoRA only if frozen-encoder heads show a measured ceiling.

**This is not a proposal to merge CLM weights into the E1-E LoRA.** The artifacts are structurally incompatible. The transferable assets are the method, source implementation, training objective, data schema ideas, and selected separately licensed datasets where policy permits.

## 1. What CLM contains

CLM-v0.1-8B is not a conventional token-generating assistant. Its released checkpoint contains two projection heads: one for states and one for actions/candidates. The reference encoder is a frozen Qwen3-8B model using last-token pooling. The released head expects a 4,096-dimensional encoder representation and projects into a 512-dimensional scoring space.

The upstream implementation scores a state/candidate pair using the learned logit scale multiplied by cosine similarity between the projected state vector and projected candidate vector. A softmax over the current candidate set produces the relative distribution.

The training implementation exposes two useful modes:

- **Typed choice training:** candidates belonging to a question are compared using either bidirectional in-batch InfoNCE or per-question soft cross-entropy. The target can be a hard label or an annotator/teacher distribution.
- **State/action trajectory training:** paired state/action examples use bidirectional in-batch InfoNCE. Samples representing the same task step/group are masked from becoming negatives against one another.

The upstream code keeps the encoder frozen during projection-head fine-tuning. The encoder does the expensive representation work; the two relatively small heads learn task-specific compatibility. State and action projections are cached separately so reusable candidate representations do not need to be recomputed for every request.

References:
- [Projection-head implementation](https://github.com/Contrastive-LM/CLM/blob/main/src/clm/heads.py)
- [Contrastive trainer](https://github.com/Contrastive-LM/CLM/blob/main/src/clm/trainer.py)
- [Data adapters](https://github.com/Contrastive-LM/CLM/blob/main/src/clm/adapters.py)
- [State/action rendering and scoring](https://github.com/Contrastive-LM/CLM/blob/main/src/clm/schema.py)
- [Encoder embedding recipe](https://github.com/Contrastive-LM/CLM/blob/main/src/clm/embed_utils.py)

CLM's published benchmark claims are upstream claims, not OpenCodifier measurements. The DeepSWE and Terminal-Bench verifier figures use fine-tuned heads; they must not be attributed to the untouched zero-shot checkpoint. OpenCodifier's historical research also records weak CLM-8B zero-shot performance on its typed-decision board. The case for this work is the **transferable contrastive method**, not a claim that the 8B checkpoint is already a good OpenCodifier model.

## 2. Reuse boundaries

| Asset | Reuse decision | Notes |
|---|---|---|
| CLM architecture and training objective | **Reuse** | Reimplement/adapt the dual-head and contrastive training pattern. |
| CLM Python source | **Reuse as reference** | Upstream repository is Apache-2.0. Keep training tooling out of the Rust serving path. |
| CLM-v0.1-8B projection checkpoint | **Reference-only for other encoders** | Its input width and feature distribution are tied to Qwen3-8B last-token-pooled embeddings. |
| CLM checkpoint with Qwen3-8B | **Optional reproduction/teacher experiment** | Requires the matching encoder, tokenizer, pooling, truncation, and preprocessing contract. |
| Existing E1-E LoRA | **Reuse as an encoder variant** | Load it on its own Qwen3.5-2B base, extract the agreed hidden representation, and train new heads. It is not directly mergeable with CLM's heads. |
| Existing OpenCodifier training data | **Primary candidate source** | Convert through a versioned adapter; keep corpora and raw traces out of the repository. |
| CLM DeepSWE embedding dataset | **Isolated external experiment only** | MIT-licensed, Qwen3-8B 4,096-d float16 features. Not directly usable by a 2B/static encoder; policy review required. |
| CLM Nemotron pretraining dataset | **Do not ingest yet** | The reviewed Hugging Face page exposes 62.5M rows but no clear dataset license field. Verify provenance and derivative-training rights before use. |
| CLM weights as original training examples | **Not possible** | Weights do not contain a recoverable copy of the original training records. Teacher-scored outputs are derived pseudo-labels, not extracted source data. |

### 2.1 Why the checkpoint cannot be merged into E1-E

E1-E is a verdict-slot LoRA adapter over Qwen3.5-2B. CLM-v0.1-8B is two independent projection MLPs over a 4,096-dimensional Qwen3-8B pooled representation. The Qwen3.5-2B family has a different hidden width and a different representation distribution.

Therefore:

- Do not add CLM tensors to the E1-E LoRA.
- Do not load the CLM heads on top of Qwen3.5-2B and assume shape compatibility.
- Do not treat an encoder width match as sufficient compatibility: pooling, tokenizer revision, truncation, normalization, and encoder weights are part of the model contract.
- A Qwen3-8B LoRA would be a new encoder identity; its heads must be fine-tuned and revalidated against that changed representation.

The useful hybrid is: **E1-E supplies an encoder candidate; newly trained OpenCodifier heads supply the contrastive decision layer.**

### 2.2 Data and licensing boundaries

- [CLM-v0.1-8B](https://huggingface.co/Contrastive-LM/CLM-v0.1-8B): model weights marked Apache-2.0; base Qwen3-8B is also represented as Apache-2.0 in its model card.
- [DeepSWE CLM training embeddings](https://huggingface.co/datasets/Contrastive-LM/deepswe-clm-train-embeddings-8k): marked MIT. The reviewed dataset contains 405,919 steps, 4,701 trajectories, and 113 tasks, represented as Qwen3-8B last-token-pooled 4,096-d float16 embeddings.
- [CLM Nemotron pretraining dataset](https://huggingface.co/datasets/Contrastive-LM/CLM-v0.1-Pretrain-Nemotron): 62.5M rows are visible, but the reviewed page did not expose a clear license field. Do not include it in the corpus of record until source provenance and derivative-training rights are verified.

OpenCodifier's corpus-of-record policy is stricter than "the file is downloadable." Do not merge external data merely because a repository is public or model weights have a permissive license. An external experiment needs its own source manifest, license decision, split, and artifact namespace. The current release policy remains authoritative.

## 3. Existing OpenCodifier assets to reuse

| Existing asset | Contribution to OC-CLM |
|---|---|
| E1-E Qwen3.5-2B verdict-slot LoRA | Strongest in-house encoder/adaptation candidate to compare with the unadapted base. |
| Training record and private corpus manifests | Training provenance, split discipline, hard-negative findings, and prior failure analysis. |
| opencodifier-itemgen | Deterministic, solver-verified relational/contrastive examples and one-fact-corrupted minimal pairs. |
| VIVERE extraction/consensus lane | Candidate extraction, dispute resolution, gap analysis, and evidence quality. |
| EmbeddingBackend | Existing text-to-vector runtime boundary for compatible embedding encoders. |
| EmbeddingClassifier | Current cosine baseline. OC-CLM must demonstrate value beyond this baseline. |
| ModelManifest and CacheKeyBuilder | Artifact integrity and decision/projection cache invalidation. |
| Calibration and ladder gates | Keep raw softmax separate from calibrated confidence; preserve abstention/escalation. |
| Decision-model benchmark harness | Same-surface accuracy, calibration, determinism, latency, and resource comparisons. |

### 3.1 E1-E provenance correction

The authoritative E1-E training record (TRAINING.md §9.9–§9.9.1 and the later corpus A/B correction) identifies **e1-iterb, 177,999 rows** as the E1-E training corpus. The separate 187,822-row e1-softlabel-v2 corpus is a different arm/distribution and must not be silently substituted or described as E1-E's source.

Preserve the E1-E reference results:
- Internal holdout best accuracy: 0.8083.
- Relational/compositional rel200 best range: 0.718–0.732.
- JevBench-231 accuracy: 0.6840.
- Captured JevBench p50 latency: 0.58 s in the documented T5500 GPU1 run.
- Calibration is required; the documented temperature fit reduced holdout ECE from 0.179 to 0.117.

These figures are surface- and harness-specific. The current release policy and benchmark evidence remain authoritative.

## 4. Proposed OC-CLM architecture

### 4.1 Encoder-independent contract

Do not bake Qwen model names or hidden dimensions into the classifier. The encoder artifact declares its representation width and immutable identity. The projection-head artifact declares the input width it was trained against and rejects mismatches.

Logical flow:

1. Render state and question with a versioned state template.
2. Render each candidate with a versioned action template.
3. Encode state text and action texts with the selected encoder.
4. Apply distinct state and action projection heads.
5. Normalize projected vectors.
6. Score every supplied candidate using the learned scale and similarity.
7. Return raw logits/distribution to the OpenCodifier model layer.
8. Apply existing calibration, confidence/OOD, policy, verification, abstention, and escalation rules.

The classifier never invents candidates and never silently drops a candidate because its score is weak.

### 4.2 Proposed model artifact manifest

| Field | Purpose |
|---|---|
| format_version | Versioned artifact schema. |
| model_id | Stable identity for the entire encoder/head pair. |
| encoder_id + revision/digest | Exact encoder weights and revision. |
| adapter_id + digest | Optional LoRA identity; none for a base encoder. |
| tokenizer_id + revision/digest | Exact tokenizer. |
| pooling | Last-token, mean, or model-specific rule. |
| truncation | Max tokens and head/tail policy. |
| state_template_version | State + instruction rendering contract. |
| action_template_version | Candidate rendering contract. |
| normalization | Encoder and projection normalization rules. |
| input_dim / projection_dim | Head shape contract. |
| head_config | MLP dimensions, depth, activation, layer norm/residual configuration. |
| logit_scale | Learned scale or its stored log value. |
| head_digest / encoder_digest | Artifact integrity. |
| training_data_manifest | Dataset IDs, source licenses, counts, filters, split hashes—never private corpus data. |
| calibration_id | Separate calibrated artifact/version. |

A change to encoder weights, LoRA, tokenizer, pooling, truncation, rendering, normalization, or either head changes model/cache identity. Cache reuse across such a boundary is invalid.

### 4.3 Encoder tiers to compare

These are experiment candidates, not production commitments:

| Tier | Encoder candidate | Why investigate |
|---|---|---|
| Static/lightweight | Existing Model2Vec/VTX, GTE, MiniLM, or EmbeddingGemma-class paths already in the benchmark work | Cheapest semantic rung and CPU-friendly serving. |
| Small encoder | A 0.3B–0.8B embedding-capable encoder selected from measured local options | Stronger context without defaulting to 2B. |
| 2B encoder | Qwen3.5-2B base | Contextual representation at manageable scale relative to CLM-8B. |
| 2B adapted encoder | Qwen3.5-2B + E1-E LoRA | Test whether task adaptation improves representation geometry for contrastive ranking. |

Important caveat: VTX-JEV-3's benchmark integration includes a vendor-side position-gated pooler. A bare Model2Vec table is not equivalent to that full decision path. Reuse only implementation and pooling behavior that can be lawfully inspected and faithfully reproduced; benchmark it as its own arm.

### 4.4 Projection heads

Start with independent MLP heads that accept the selected encoder width and project to a compact shared space (initial sweep: 128, 256, and 512 dimensions). Keep state and action heads separate. Use L2-normalized scoring with a learned temperature/scale.

Do not assume CLM's 4,096-to-512 shape is optimal for 2B or static encoders. Hidden width is an encoder property; projection width is tunable.

For an encoder that exposes vectors through EmbeddingBackend, the existing trait may supply raw vectors. For causal-LM hidden states, an explicit pooling adapter/runner is required; InferenceBackend transports named inference tensors and is not itself a pooled-text embedding API. Keep any new backend boundary narrow and object-safe. Do not add Python, vLLM, a vector database, or network dependencies to core/engine.

Projection heads may initially run as a small Rust implementation or exported ONNX model behind the existing runtime feature boundary. Choose after measuring parity, portability, and latency; do not pre-commit to ONNX.

## 5. Training design

### 5.1 Canonical training example

Convert existing records into a versioned intermediate schema, then adapt it to the selected trainer. Example:

~~~json
{
  "record_id": "stable-record-id",
  "task_id": "task-or-trajectory-id",
  "group_id": "question-or-step-id",
  "state": "context without duplicated question text",
  "question": "Which action satisfies the request?",
  "candidates": [
    {"id": "native", "text": "Use the deterministic native function."},
    {"id": "retrieval", "text": "Retrieve external reference material."},
    {"id": "llm", "text": "Escalate to a generative model."}
  ],
  "target": {"native": 0.92, "retrieval": 0.05, "llm": 0.03},
  "source": "approved-source-id",
  "source_revision": "immutable-revision",
  "license": "verified-license",
  "split": "train",
  "provenance": {"label_kind": "teacher_soft"}
}
~~~

The example is illustrative. IDs, source revisions, licenses, targets, and split assignments must come from actual manifests—not placeholders in generated corpus output.

For Boolean questions, render explicit true/false candidates. For ordered score questions, preserve level order and target distribution. For choice questions, preserve candidate IDs separately from descriptions.

### 5.2 Data lanes

1. **Existing typed-decision corpus:** use the exact E1-E corpus identity and a conversion adapter. Preserve teacher distributions where present.
2. **Solver-verified itemgen data:** convert accepted relational/contrastive examples and minimal pairs. The generator's solver/guard result is the source of truth for synthetic gold labels.
3. **VIVERE-approved extraction:** use only rows that pass existing provenance, near-duplicate, consensus/dispute, and source-license rules. Keep uncertain/disputed examples quarantined or down-weighted under explicit policy.
4. **Agent/harness outcome traces:** add only after task identity, action, outcome, and reward semantics are verified. Split by task/trajectory, not random row.
5. **External CLM data:** keep in a separate probe namespace until license and compatibility review is recorded. Never silently merge it into the corpus of record.

### 5.3 Negative construction

Use three categories:

- **In-batch negatives:** other state/action pairs, with group masking so alternative candidates from the same question or task step are not incorrectly treated as unrelated negatives.
- **Hard negatives:** plausible alternatives that fail one or more constraints; source from verified candidate sets, solver-verified minimal pairs, or adjudicated outcomes.
- **False-negative protection:** duplicates/near-duplicates, interchangeable candidates, and unresolved label conflicts must be grouped, masked, quarantined, or otherwise excluded under a documented rule.

A high-volume negative stream is not automatically useful. TRAINING.md's corpus history shows composition and relational density can matter more than raw row count. Preserve per-kind/per-family balance and audit relational/compositional transfer.

### 5.4 Objective sequence

1. Frozen encoder + bidirectional InfoNCE as the initial CLM-style objective.
2. Frozen encoder + per-question soft cross-entropy to use complete teacher/annotator distributions.
3. Hard-negative refinement with group masks and verified negatives.
4. Optional contrastive LoRA only after the frozen-head ceiling is measured.
5. Optional student transfer from a stronger teacher/encoder into static or smaller encoders.

Compare hard labels and soft targets. Do not assume upstream CLM defaults are optimal for OpenCodifier's choice/Boolean/score mixture.

### 5.5 Distillation from CLM

The original CLM checkpoint can be used as a teacher only with its matching Qwen3-8B encoder and representation contract. It may rank OpenCodifier candidate sets and produce relative score distributions. These outputs can become teacher supervision in an isolated, provenance-tagged experiment.

This does not extract CLM's original training examples. It distills teacher behavior and inherits its errors, candidate-set bias, and calibration limitations. Use independent labels, deterministic verifiers, and held-out evaluation to validate transfer.

## 6. Serving and runtime integration

Proposed placement:

- **opencodifier-runtime:** optional encoder/pooling and projection execution boundary, with stable model_id, dimensions, typed errors, and finite-vector validation.
- **opencodifier-model:** ContrastiveClassifier implementing the existing engine Classifier contract; state/action rendering, head compatibility checks, cosine/logit-scale math, and complete candidate distribution.
- **opencodifier-engine:** no CLM-specific logic. Use existing classifier/rung assembly and confidence policy.
- **CLI/HTTP/MCP/WASM:** no new public API required for the first experiment. Existing model/rung selection should select the optional classifier.

The current EmbeddingClassifier is the baseline, not a substitute for the contrastive implementation. It embeds query/state and candidates in one shared encoder space and applies plain cosine similarity. OC-CLM needs distinct projection heads and a versioned state/action rendering contract.

### 6.1 Cache and determinism

Keep at least these identities distinct:

- Encoder vector cache: encoder + adapter + tokenizer + pooling + truncation + normalization + text hash.
- Projected state cache: encoder identity + state-head digest + state template + state text hash.
- Projected action cache: encoder identity + action-head digest + action template + candidate text hash.
- Final decision cache: existing canonical request key extended by the stable composite model identity and calibration version.

Cache candidate/action representations across requests only when exact candidate text and all relevant model/preprocessing identities match. Do not reuse state vectors across different question templates. A head/encoder swap must invalidate relevant caches.

Identical inputs under identical artifacts must replay deterministically. Raw scores are not calibrated confidence. Rust remains authoritative for softmax, calibration, confidence/OOD reporting, and outcome routing.

### 6.2 Closed-set and abstention behavior

Contrastive distributions are relative to the supplied candidate set. A score of 0.99 does not prove that the selected candidate is correct or that the set contains a correct candidate.

Include an explicit unknown/none-of-the-above candidate where task semantics support it, and retain calibrated confidence, OOD, policy, verifier, and abstention gates. A model must be allowed to decline rather than force a choice. Security, authorization, preconditions, and deterministic postcondition checks remain outside model authority.

## 7. Experiment matrix and promotion gates

| Arm | Encoder | Adaptation | Head | Purpose |
|---|---|---|---|---|
| B0 | Existing E1-E inference path | Existing verdict-slot LoRA | None | Same-surface production baseline |
| B1 | Existing small embedding baseline | Frozen | New dual heads | Cheapest OC-CLM proof |
| B2 | Qwen3.5-2B base | Frozen | New dual heads | Base contextual representation |
| B3 | Qwen3.5-2B + E1-E LoRA | Frozen after adapter | New dual heads | Test transfer from existing adapter |
| B4 | Best encoder from B1–B3 | Contrastive LoRA | New dual heads | Joint encoder/head optimization |
| B5 | Best large/medium teacher | Distillation only | Small encoder's heads | Reduce inference cost after a winner exists |

Do not launch all arms at once. Run the ordered plan, stopping when an earlier rung fails its gate.

### 7.1 Mandatory measurements

Every run reports:
- Top-1 accuracy and macro/family breakdown.
- Full-distribution ECE, Brier, NLL, and per-kind calibration.
- Risk-coverage/selective accuracy and abstention/unknown behavior.
- Relational/compositional and hard-negative slice results.
- P50/P95/P99 end-to-end latency, with encoder, projection, scoring, and cache-hit paths separated.
- Throughput under concurrent requests, peak RAM/VRAM, artifact size, and cold-start cost.
- Replay determinism, malformed-input behavior, and parity between training/exported/serving implementations.
- Model/data/tokenizer/pooling/head/calibration digests and exact benchmark/evaluation revisions.

Do not compare latency across different runtimes, hardware, batch sizes, or cache postures without labeling the differences. Keep public JevBench, internal holdout, rel200, and new probe splits as separate surfaces.

### 7.2 Promotion criteria

A candidate must:

1. Pass the current release policy: internal suite >= 0.68 and JevBench-231 >= 0.6494 for publishable weights.
2. Beat or justify itself against the strongest same-size/same-runtime baseline, not merely clear the floor. For a 2B replacement, E1-E remains the same-size quality reference until a newer measured arm supersedes it.
3. Preserve or improve calibration and risk-coverage at intended operating coverage; raw softmax may not be exposed as confidence.
4. Demonstrate an actual latency/resource or quality advantage for its target rung. A small accuracy increase that costs materially more latency is not automatically a win.
5. Pass replay, artifact-manifest, license, provenance, and leakage checks.
6. Remain optional and explicit-opt-in; no automatic weight downloads or default-ladder change without a separate decision.

For a smaller fast rung, matching E1-E accuracy is not assumed. It must earn its position through measured cascade trade-off (quality at chosen coverage/cost), not an invented standalone accuracy claim.

## 8. Risks and non-goals

| Risk | Control |
|---|---|
| Encoder/head representation mismatch | Strict manifest compatibility and load-time dimension/config validation. |
| Candidate-set overconfidence | Explicit unknown candidate, calibration, OOD, risk-coverage, and abstention. |
| False negatives in contrastive batches | Group masks, task/step identity, duplicate/conflict quarantine. |
| Existing LoRA hurts embedding geometry | Base vs E1-E encoder A/B; do not assume adaptation helps. |
| Training memorizes data composition | Per-kind/family balance, task-disjoint holdout, hard-slice transfer tests. |
| External data license unclear | Separate probe lane; no corpus-of-record ingest without documented approval. |
| Export/runtime drift | Frozen parity fixtures and digest-pinned tokenizer/pooling/template. |
| Model rung becomes mandatory | Optional backend; zero-ML engine remains complete. |

Non-goals:
- Replacing deterministic engine, policy gate, or verifier with CLM.
- Shipping or requiring Qwen3-8B.
- Merging the CLM projection checkpoint into the E1-E LoRA.
- Replacing E1-E before an equivalent measured comparison.
- Downloading external datasets or weights automatically.
- Committing private data, raw traces, model weights, or large embedding caches.
- Adding a Python training runtime dependency to the Rust serving binary.
- Claiming upstream CLM benchmarks as OpenCodifier results.

## 9. Source register

- [CLM-v0.1-8B model card](https://huggingface.co/Contrastive-LM/CLM-v0.1-8B) — Apache-2.0 model weights; architecture and claimed evaluations.
- [CLM source repository](https://github.com/Contrastive-LM/CLM) — Apache-2.0 implementation, head, schema, trainer, embedding adapters.
- [CLM heads](https://github.com/Contrastive-LM/CLM/blob/main/src/clm/heads.py) — reference hidden width, projection shape, checkpoint structure.
- [CLM trainer](https://github.com/Contrastive-LM/CLM/blob/main/src/clm/trainer.py) — bidirectional/group-masked InfoNCE and typed-choice modes.
- [CLM data adapters](https://github.com/Contrastive-LM/CLM/blob/main/src/clm/adapters.py) — supported state/action/candidate data layouts.
- [CLM fine-tuning guide](https://github.com/Contrastive-LM/CLM#fine-tuning-clm-on-your-own-data) — custom data and head fine-tuning.
- [NVIDIA NeMo CLM recipe](https://docs.nvidia.com/nemo/automodel/model-coverage/decision-models/contrastive-lm/CLM-v0.1-8B) — independent recipe documentation.
- [DeepSWE CLM training embeddings](https://huggingface.co/datasets/Contrastive-LM/deepswe-clm-train-embeddings-8k) — MIT-licensed Qwen3-8B feature dataset.
- [CLM Nemotron pretraining dataset](https://huggingface.co/datasets/Contrastive-LM/CLM-v0.1-Pretrain-Nemotron) — license/provenance review required before use.
- [OpenCodifier training record](TRAINING.md) — source-of-truth training runs, corpus gates, failed arms, and model lineage.
- [OpenCodifier release policy](RELEASE_POLICY.md) — artifact publication and corpus provenance policy.
- [OpenCodifier benchmark report](../benchmarks/decision-model/results/REPORT.md) — measured model comparisons; do not substitute upstream CLM claims.
