"""Na GPU: um modelo resume as reuniões da prova com o mesmo pedido do app.

Uso: python3 responder.py <modelo> <prova.jsonl> <saida.jsonl>
"""
import json
import os
import sys

from vllm import LLM, SamplingParams

# O vLLM pode reabrir este arquivo num segundo processo; sem esta trava, ele recomeçaria tudo.
if __name__ == "__main__":
    modelo, prova, saida = sys.argv[1:]
    linhas = [json.loads(l) for l in open(prova, encoding="utf-8")]
    llm = LLM(modelo, max_num_seqs=32, dtype=os.environ.get("TREINO_DTYPE", "auto"), tokenizer="Qwen/Qwen3.5-4B", max_model_len=8192, gpu_memory_utilization=0.85, limit_mm_per_prompt={"image": 0, "video": 0}, seed=7)
    MOLDE = "<|im_start|>system\n{system}<|im_end|>\n<|im_start|>user\n{user}<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n"
    par = SamplingParams(temperature=0.1, top_k=20, top_p=0.8, presence_penalty=0.3, repetition_penalty=1.05, max_tokens=3000, stop=["<|im_end|>"])
    with open(saida, "w", encoding="utf-8") as f:
        for l, r in zip(linhas, llm.generate([MOLDE.format(**l) for l in linhas], par)):
            f.write(json.dumps({"id": l["id"], "ficha": l["ficha"], "texto": r.outputs[0].text}, ensure_ascii=False) + "\n")
