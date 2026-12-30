"""Na GPU: ajusta o Qwen3.5 com os pares verificados e salva o adaptador e o modelo junto, para a prova.

Uso: python3 treinar.py <pares.jsonl> <pasta de saída> [Qwen/Qwen3.5-4B] [épocas]
A pergunta não conta na perda: o modelo só aprende a resposta.
"""
import json
import math
import os
import pathlib
import random
import sys

os.environ["UNSLOTH_DEFAULT_PACKING"] = "0"  # a trava abaixo conta um par por linha
from unsloth import FastLanguageModel
from datasets import Dataset
from trl import SFTConfig, SFTTrainer
from unsloth.chat_templates import train_on_responses_only

pares, pasta = sys.argv[1], pathlib.Path(sys.argv[2])
base = sys.argv[3] if len(sys.argv) > 3 else "Qwen/Qwen3.5-4B"
epocas = float(sys.argv[4]) if len(sys.argv) > 4 else 2
lote = 1 if float(os.environ.get("TREINO_VRAM_GB", 99)) < 20 else 2
pasta.mkdir(parents=True, exist_ok=True)

# O mesmo texto que o app monta (QWEN35_NONTHINKING_TEMPLATE em models.rs).
MOLDE = "<|im_start|>system\n{s}<|im_end|>\n<|im_start|>user\n{u}<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n{a}<|im_end|>"
linhas = [json.loads(l) for l in open(pares, encoding="utf-8")]
assert all(d["id"].startswith("treino-") for d in linhas), "prova não entra no treino"
random.Random(7).shuffle(linhas)
corte = max(len(linhas) // 25, min(20, len(linhas) // 5))  # na amostra, 1 em 5
textos = [{"text": MOLDE.format(s=d["system"], u=d["user"], a=d["assistant"])} for d in linhas]
if len(linhas) < int(os.environ.get("TREINO_MINIMO", 300)):
    raise SystemExit(f"só {len(linhas)} pares: pouco para ajustar o modelo")
passos = math.ceil((len(textos) - corte) / 8) * epocas
print(len(textos) - corte, "pares de treino,", corte, "de acompanhamento,", passos, "passos", flush=True)

modelo, tok = FastLanguageModel.from_pretrained(base, max_seq_length=6144, load_in_4bit=False, load_in_16bit=True)
modelo = FastLanguageModel.get_peft_model(
    modelo, r=16, lora_alpha=16, lora_dropout=0, bias="none", use_gradient_checkpointing="unsloth", random_state=7,
    target_modules=["q_proj", "k_proj", "v_proj", "o_proj", "gate_proj", "up_proj", "down_proj"], max_seq_length=6144,
)
tok = getattr(tok, "tokenizer", tok)
treinador = SFTTrainer(
    model=modelo, tokenizer=tok, train_dataset=Dataset.from_list(textos[corte:]), eval_dataset=Dataset.from_list(textos[:corte]),
    args=SFTConfig(
        dataset_text_field="text", max_seq_length=6144, per_device_train_batch_size=lote, gradient_accumulation_steps=8 // lote, num_train_epochs=epocas,
        learning_rate=1e-4, warmup_steps=max(1, round(passos / 12)), lr_scheduler_type="cosine", weight_decay=0.01, optim="adamw_8bit", seed=7, logging_steps=10,
        eval_strategy="steps", eval_steps=max(1, round(passos / 8)), per_device_eval_batch_size=lote, save_strategy="steps", save_steps=100, save_total_limit=2,
        output_dir=str(pasta / "passos"), report_to="none", dataset_num_proc=1, packing=False,
    ),
)
treinador = train_on_responses_only(treinador, instruction_part="<|im_start|>user\n", response_part="<|im_start|>assistant\n<think>\n\n</think>\n\n")
vistos, primeiro = len(treinador.train_dataset), treinador.train_dataset[0]
aprende = tok.decode([i for i in primeiro["labels"] if i != -100])
maior = max(len(x) for x in treinador.train_dataset["input_ids"])
print("RESULTADO", vistos, "pares contam na perda; maior tem", maior, "pedaços; aprende:", repr(aprende[:120]), "...", repr(aprende[-60:]), flush=True)
if vistos < len(textos) - corte or maior >= 6144 or not aprende.lstrip().startswith("#") or "<|im_end|>" not in aprende:
    raise SystemExit("o treino não está vendo a resposta inteira")
treinador.train(resume_from_checkpoint=any((pasta / "passos").glob("checkpoint-*")) if (pasta / "passos").exists() else False)
modelo.save_pretrained(str(pasta / "lora"))
tok.save_pretrained(str(pasta / "lora"))
(pasta / "historico.json").write_text(json.dumps(treinador.state.log_history, indent=1))
# Junto em 16 bits para a prova; o GGUF do app sai deste adaptador, depois de aprovado.
modelo.save_pretrained_merged(str(pasta / "junto"), tok, save_method="merged_16bit")
print("pronto", flush=True)
