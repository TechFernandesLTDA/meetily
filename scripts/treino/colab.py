"""Treino completo numa máquina só: dados, prova, ajuste e respostas dos dois modelos.

Uso (de scripts/treino):
  tf-colab run --gpu A100,L4 --max-min 300 --teto-unidades 60 --insistir-min 240 \\
    --enviar fatos.py --enviar gabarito.py --enviar gerar.py --enviar treinar.py --enviar responder.py --enviar prompts.json \\
    --baixar /content/resultado.tar.gz.00 --baixar ... --destino <pasta> colab.py <fichas de treino> <fichas de prova> <épocas>

Só dados sintéticos. vLLM e Unsloth pedem versões diferentes do torch, por isso cada um tem o seu ambiente.
"""
import os
import pathlib
import subprocess
import sys
import time

os.chdir("/content")
treino, prova, epocas = (sys.argv[1:] + ["900", "60", "2"][len(sys.argv) - 1:])[:3]
T0 = time.time()


def roda(*cmd):
    print(f"[{(time.time() - T0) / 60:.1f} min]", *cmd, flush=True)
    subprocess.run(cmd, check=True)


roda("nvidia-smi", "--query-gpu=name,memory.total", "--format=csv,noheader")
roda("pip", "install", "-q", "uv")
for nome, pacote in (("vllm", "vllm"), ("ajuste", "unsloth")):
    roda("uv", "venv", "-q", "--python", "3.12", f"/content/amb-{nome}")
    roda("uv", "pip", "install", "-q", "--python", f"/content/amb-{nome}/bin/python", pacote)
v, a = "/content/amb-vllm/bin/python", "/content/amb-ajuste/bin/python"
roda(v, "gerar.py", "prova", prova, "prova.jsonl")
roda(v, "gerar.py", "treino", treino, "treino.jsonl")
roda(v, "responder.py", "Qwen/Qwen3.5-4B", "prova.jsonl", "resposta-base.jsonl")
roda(a, "treinar.py", "treino.jsonl", "modelo", "Qwen/Qwen3.5-4B", epocas)
roda(v, "responder.py", "modelo/junto", "prova.jsonl", "resposta-tf.jsonl")
roda("tar", "czf", "resultado.tar.gz", "prova.jsonl", "treino.jsonl", "resposta-base.jsonl", "resposta-tf.jsonl", "modelo/lora", "modelo/historico.json")
roda("split", "-b", "40m", "-d", "-a", "2", "resultado.tar.gz", "resultado.tar.gz.")
for i in range(8):  # quantidade fixa de partes, para o --baixar
    pathlib.Path(f"resultado.tar.gz.{i:02}").touch()
print(f"tudo pronto em {(time.time() - T0) / 60:.0f} min", flush=True)
