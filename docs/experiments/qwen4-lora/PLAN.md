# Qwen4-35B-A3B LoRA for the model rung

Status: planning. Branch `plan/qwen4-35b-a3b-lora`. No adapter has been
trained. Every memory figure below is quoted from the cited public
documentation; no benchmark number is invented.

## 1. Hypothesis and role

The model rung in OpenCodifier is an **optional verifier/fallback** behind
`InferenceBackend` for low-confidence decisions. It is never the default:
the zero-ML engine answers first, and the rung is consulted only when the
policy says so.

- **Hypothesis (H6):** a neural component helps only at the text-to-structure
  boundary, so a LoRA on a strong open model should improve the low-confidence
  tail and calibration, not the deterministic core.
- **Success:** at a stated latency/RSS budget, engine+rung beats engine-only
  on the low-confidence tail (fusion study), without new false acceptances.
- **Non-goals:** replacing the deterministic stack, changing any public
  request/response schema or trace version, and deploying a 35B model as the
  CPU fallback (it is not CPU-viable; see §3).
- **Text-only:** the rung is a Jev-style text classifier (state, question,
  candidates). No image input is used; vision weights stay frozen and idle,
  and LoRA targets only language attention/MoE projections.

## 2. Model facts (grounded)

| Property | Value | Source |
|---|---|---|
| Model | `Qwen/Qwen4-35B-A3B` | HF card |
| License | Apache-2.0 | HF card |
| Modality | image-text-to-text (VLM); text-only use is supported | HF card |
| Parameters | 35B total, 3B active, plus 20B n-gram embedding and 2B MTP | HF card |
| BF16 checkpoint | ~113.7 GB | Unsloth guide |
| Layers | 40 = 10 × (3 × (Gated DeltaNet → MoE) → 1 × (Qwen Sparse Attention → MoE)) | HF card |
| Experts | 256 routed, 8 active + 1 shared, intermediate 512 | HF card |
| Hidden | 2048 | HF card |
| Context | 1,048,576 native | HF card |
| Tokenizer | remote code (needs `tiktoken`, `trust_remote_code=True`) | HF card |
| Thinking | `reasoning_effort` xhigh/high/low/off; default high | HF card |

The "35B" label understates memory: the 20B n-gram table and 2B MTP are
stored too. Plan for roughly the 113.7 GB BF16 checkpoint unless using a
pre-quantized build.

## 3. Hardware matrix

| Tier | Fits | Use |
|---|---|---|
| 1×24 GB (RTX 4090 / L4 / A10G) | QLoRA with offload, attention+GDN LoRA, experts frozen, seq 1024, micro-batch 1 | Smoke test only (Unsloth reports 8 GB VRAM + 32 GB RAM fits `UD-Q4_K_XL` with attention LoRA and auto offload; T4-class runs are slow) |
| 1×48 GB (L40S / A6000) | QLoRA attention-only comfortably; experts LoRA tight with offload | Medium run |
| 1×80–96 GB (A100 / H100 / RTX PRO 6000) | Full linear LoRA incl. experts at seq 1024–2048, micro-batch 1 | Primary training arm (Axolotl: QLoRA ~47 GiB at micro-batch 1 on 96 GB with offload; Unsloth BF16 peak 84 GB, NF4 all-linear 41 GB) |
| 4×80/96 GB | NeMo AutoModel LoRA recipe / FSDP2 | Vision+text or longer sequences |
| 8× | ms-swift FSDP2 recipe | Full-speed reference |

Host RAM: at least 64 GB (Axolotl's `ple_cpu_offload: true` saves 38.1 GiB
VRAM but uses ~41 GiB host RAM); 128 GB is comfortable. Disk: 120 GB+ for
the BF16 checkpoint plus datasets and adapters.

**Modal (burst first):** L4/A10G for the smoke test; A100-80GB or H100 for
the full run. **Vast.ai (later):** RTX 4090 24 GB for smoke, A100 80 GB for
full. V100s are not preferred: FP16-only training has the documented
loss-scale/NaN caveat on Qwen4 (Unsloth).

## 4. Data plan

- **Sources:** the repo's decision suite (development copy), oracle-generated
  scenarios from the non-confirmatory seeds, and hard negatives. The
  confirmatory seeds (20261213/20261214) are never used for training.
- **Format:** chat messages; system prompt carries the decision schema and the
  candidate list; user turn is the state text; assistant turn is a single
  JSON object `{"answer": "<candidate id>"}` (no chain-of-thought,
  `reasoning_effort: "off"`).
- **Splits:** by scenario group, never by record; a decontamination pass
  (n-gram overlap) against JevBench and every held-out set.
- **Size:** 5k–20k SFT rows, hard negatives at 1:1 to 1:3.
- **Label quality:** oracle-verified; production predictions are never used
  as labels.

## 5. Training recipe

- **Framework:** Unsloth first (Qwen4 support, lowest VRAM), Axolotl as the
  reproducible reference. Pinned base revision, recorded in the manifest.
- **LoRA:** rank 16–32, alpha 32, dropout 0–0.05. Targets: `q_proj`, `k_proj`,
  `v_proj`, `o_proj`, `linear_attn.in_proj_qkv`, `in_proj_z`, `in_proj_b`,
  `in_proj_a`, `out_proj`; MoE experts only in the 80 GB tier.
- **Quantization:** NF4 double-quant with BF16 compute for QLoRA. Prefer
  A100/H100 (BF16) over V100 (FP16).
- **Optimization:** seq 1024–4096, micro-batch 1, gradient accumulation 8–16,
  lr 1e-4–2e-4 cosine, warmup ~20 steps, 1–3 epochs, `adamw_8bit`,
  gradient checkpointing, packing off.
- **Export:** adapter-only safetensors plus a manifest (base revision,
  adapter sha256, dataset sha256, config).

## 6. Evaluation gates

1. **Primary:** fusion study at matched latency on the low-confidence tail,
   engine-only vs engine+rung (paired, group bootstrap).
2. **Decision quality:** 120-item suite overall and by class, ECE/Brier after
   temperature scaling on development data.
3. **Transfer:** JevBench-231 and the conceptual-reasoning held-out sets.
4. **Safety:** no new false acceptances; abstains when uncertain; greedy
   determinism.
5. **Budget:** record p50/p95, peak RSS and VRAM. The rung must stay inside the
   pre-registered latency budget (set before the run from the smoke-test
   measurement, not after seeing accuracy).
6. **Stop rule:** if it does not beat the best recorded small-model arm on the
   tail, stop; do not tune thresholds post hoc.

## 7. Phases

| Phase | Work | Exit criterion |
|---|---|---|
| P0 | Model access, license check, pinned revision; environment on Modal | Checkpoint loads; one forward pass on a text prompt |
| P1 | Dataset generation, split, decontamination, manifests | Splits reviewed; no held-out overlap |
| P2 | QLoRA smoke on Modal L4/A10G (100–300 steps) | Finite loss, adapter saves, eval script runs |
| P3 | Full QLoRA on Modal A100-80GB/H100 | Validation loss plateau; adapter + manifest |
| P4 | Evaluation and fusion study | All gates measured and reported |
| P5 | Scale or move to Vast.ai rented GPUs only if P4 is promising or Modal credits run out | Cost/benefit recorded |
| P6 | Integration behind `InferenceBackend` (opt-in), adapter manifest | Feature-gated tests; no default change |
| P7 | Report and promote/continue/stop decision | PR with evidence |

## 8. Cost model (GPU-hours, to be validated)

`GPU-hours = steps × seconds_per_step / 3600`, filled from the smoke run.
Rough envelopes: smoke 1–2 GPU-h; one QLoRA epoch over ~10k rows at seq 2048
on one A100-80GB ≈ 20–50 GPU-h; evaluation 2–5 GPU-h. Provider rates are
whatever Modal/Vast.ai quote at booking time; no dollar figure is asserted
here.

## 9. Risk register

| Risk | Mitigation |
|---|---|
| Gated DeltaNet kernels unsupported by the training stack | Use Unsloth/Axolotl documented targets; smoke-test first |
| Remote-code tokenizer (`tiktoken`) | Pin the exact revision and vendor the tokenizer files |
| 20B n-gram table dominates memory | CPU offload (`ple_cpu_offload`) on big-RAM hosts |
| FP16 NaN on V100 | Prefer BF16 GPUs; lower `UNSLOTH_FP16_INIT_SCALE` if needed |
| Synthetic-data overfit | Group splits, hard negatives, held-out transfer sets |
| Leakage from confirmatory seeds | Hard rule: never train on 20261213/20261214 artifacts |
| Adapter/base incompatibility | Pin base revision; record it in the manifest |
| Calibration collapse | Temperature scaling on dev; report ECE before/after |
| Cost overrun | Smoke-first, step-time estimate, stop rules |

## 10. Deliverables

This plan; dataset manifests; training configs; adapter + manifest; evaluation
JSON; a report with the promote/continue/stop decision; and a PR. The branch
`plan/qwen4-35b-a3b-lora` exists for the plan and later training artifacts.

## 11. Remote execution notes

- Sync the repo by clone/pull from origin, never by ad-hoc copies.
- Secrets (Modal, Vast.ai, HF) stay in environment variables, never in the
  repo.
- Modal first for burst capacity; Vast.ai only after the smoke test proves
  the recipe.

## Sources

- Qwen4-35B-A3B model card, https://huggingface.co/Qwen/Qwen4-35B-A3B
- Unsloth Qwen4 fine-tuning guide, https://unsloth.ai/docs/models/qwen4/train
- Axolotl Qwen4 guide, https://docs.axolotl.ai/docs/models/qwen4.html
- NeMo AutoModel Qwen4-35B-A3B, https://docs.nvidia.com/nemo/automodel/model-coverage/vision-language-models/qwen/Qwen4-35B-A3B
- ms-swift Qwen4 MoE best practice, https://github.com/modelscope/ms-swift
