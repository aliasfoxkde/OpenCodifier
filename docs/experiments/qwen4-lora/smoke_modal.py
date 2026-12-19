"""Modal smoke test: text-only QLoRA on Qwen4-35B-A3B.

This is a pipeline smoke test, not a quality run: it validates that the model
loads in 4-bit on one GPU, that LoRA attaches to the language projections,
that a few optimizer steps run, and that the adapter saves. Vision weights
are never invoked. Run from this directory:

    modal run smoke_modal.py --max-steps 10
"""

import modal

app = modal.App("oc-qwen4-smoke")

image = (
    modal.Image.debian_slim(python_version="3.12")
    .pip_install(
        "torch",
        "transformers",
        "accelerate",
        "peft",
        "bitsandbytes",
        "datasets",
        "tiktoken",
        "pillow",
        "huggingface_hub",
        "xgrammar",
    )
    .add_local_file("smoke.jsonl", remote_path="/data/smoke.jsonl")
)

hf_cache = modal.Volume.from_name("oc-hf-cache", create_if_missing=True)


@app.function(
    image=image,
    gpu="A10G",
    timeout=4 * 3600,
    volumes={"/root/.cache/huggingface": hf_cache},
)
def train(max_steps: int = 10) -> str:
    import json

    import torch
    from datasets import Dataset
    from peft import LoraConfig, get_peft_model, prepare_model_for_kbit_training
    from transformers import (
        AutoModelForImageTextToText,
        AutoTokenizer,
        BitsAndBytesConfig,
        DataCollatorForLanguageModeling,
        Trainer,
        TrainingArguments,
    )

    model_id = "Qwen/Qwen4-35B-A3B"
    tokenizer = AutoTokenizer.from_pretrained(model_id, trust_remote_code=True)
    if tokenizer.pad_token is None:
        tokenizer.pad_token = tokenizer.eos_token

    quant = BitsAndBytesConfig(
        load_in_4bit=True,
        bnb_4bit_quant_type="nf4",
        bnb_4bit_compute_dtype=torch.bfloat16,
        bnb_4bit_use_double_quant=True,
    )
    model = AutoModelForImageTextToText.from_pretrained(
        model_id,
        quantization_config=quant,
        device_map="auto",
        trust_remote_code=True,
        torch_dtype=torch.bfloat16,
        attn_implementation="sdpa",
    )
    model = prepare_model_for_kbit_training(model, use_gradient_checkpointing=True)

    # Text-only: LoRA touches language attention projections only. Vision
    # weights are frozen and never invoked by the data pipeline.
    lora = LoraConfig(
        r=8,
        lora_alpha=16,
        lora_dropout=0.0,
        bias="none",
        task_type="CAUSAL_LM",
        target_modules=["q_proj", "k_proj", "v_proj", "o_proj"],
    )
    model = get_peft_model(model, lora)

    rows = [json.loads(line) for line in open("/data/smoke.jsonl")]

    def encode(row: dict) -> dict:
        text = tokenizer.apply_chat_template(
            row["messages"], tokenize=False, add_generation_prompt=False
        )
        return tokenizer(text, truncation=True, max_length=512)

    dataset = Dataset.from_list(rows).map(encode, remove_columns=["messages"])

    args = TrainingArguments(
        output_dir="/tmp/out",
        per_device_train_batch_size=1,
        gradient_accumulation_steps=4,
        max_steps=max_steps,
        learning_rate=1e-4,
        logging_steps=1,
        save_strategy="no",
        bf16=True,
        gradient_checkpointing=True,
        report_to=[],
    )
    trainer = Trainer(
        model=model,
        args=args,
        train_dataset=dataset,
        data_collator=DataCollatorForLanguageModeling(tokenizer, mlm=False),
    )
    trainer.train()
    model.save_pretrained("/tmp/adapter")
    losses = [entry.get("loss") for entry in trainer.state.log_history if "loss" in entry]
    return f"SMOKE_OK steps={max_steps} losses={losses}"


@app.local_entrypoint()
def main(max_steps: int = 10) -> None:
    print(train.remote(max_steps=max_steps))
