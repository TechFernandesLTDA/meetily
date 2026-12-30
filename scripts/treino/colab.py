"""Uma etapa do treino na GPU. São duas, para ler os dados antes de gastar com o ajuste.

Uso (de scripts/treino; os arquivos .py e prompts.json vão com --enviar):
  tf-colab run ... --baixar /content/prova.jsonl --baixar /content/treino.jsonl colab.py dados <fichas de treino> <fichas de prova> <minutos>
  tf-colab run ... --enviar treino.jsonl --enviar prova.jsonl --baixar /content/resultado.tar.gz.00 ... colab.py ajuste <épocas>

Só dados sintéticos. vLLM e Unsloth pedem versões diferentes do torch, por isso cada um tem o seu ambiente.
"""
import os
import pathlib
import subprocess
import sys
import time

os.chdir("/content")
etapa, *resto = sys.argv[1:]
T0 = time.time()


def roda(*cmd):
    """A saída vai para um arquivo e o fim dela aparece aqui: no Colab, o que o programa escreve não chega ao registro."""
    print(f"[{(time.time() - T0) / 60:.1f} min]", *cmd, flush=True)
    with open("passo.log", "w+", encoding="utf-8", errors="replace", newline="\n") as log:
        codigo = subprocess.run(cmd, stdout=log, stderr=subprocess.STDOUT).returncode
        log.seek(0)
        linhas = [l.rstrip().split("\r")[-1][:400] for l in log if l.strip()]
    print(*(linhas[-80:] if codigo else [l for l in linhas if l.startswith("RESULTADO")] or linhas[-3:]), sep="\n", flush=True)
    if codigo:
        raise RuntimeError(f"parou em {cmd[1]}, código {codigo}")


def conta(arquivo, minimo):
    n = sum(1 for _ in open(arquivo, encoding="utf-8")) if os.path.exists(arquivo) else 0
    print(arquivo, n, "pares aprovados", flush=True)
    if n < minimo:
        raise RuntimeError(f"{arquivo}: {n} pares, preciso de {minimo}")


# Lido fora do Python: quem toca na GPU antes do vLLM o obriga a abrir outro processo.
placa, memoria = subprocess.check_output(["nvidia-smi", "--query-gpu=name,memory.total", "--format=csv,noheader,nounits"], text=True).splitlines()[0].split(", ")
os.environ["TREINO_VRAM_GB"] = str(float(memoria) * 1.048576 / 1000)
os.environ["TREINO_DTYPE"] = "float16" if "T4" in placa else "auto"  # a T4 não tem bf16
print(placa, memoria, "MiB", flush=True)
roda("pip", "install", "-q", "uv")
v, a = "/content/amb-vllm/bin/python", "/content/amb-ajuste/bin/python"


def ambiente(nome, pacote):
    roda("uv", "venv", "-q", "--allow-existing", "--python", "3.12", f"/content/amb-{nome}")
    roda("uv", "pip", "install", "-q", "--python", f"/content/amb-{nome}/bin/python", pacote)


ambiente("vllm", "vllm")
if "T4" in placa:  # compressão em 4 bits para o professor caber na T4
    roda("uv", "pip", "install", "-q", "--python", "/content/amb-vllm/bin/python", "bitsandbytes", "vllm-bnb-plugin")
if etapa == "dados":
    treino, prova, minutos = resto
    if float(memoria) > 36000:  # GPUs grandes: 180 min deixam 60 de folga no --max-min 240 para o último lote e o download
        minutos = min(float(minutos), 180)
    for nome in ("prova", "treino"):  # o --baixar pede os quatro, mesmo vazios
        pathlib.Path(f"{nome}.jsonl").touch()
        pathlib.Path(f"{nome}.jsonl.descartes").touch()
    if prova != "0":  # 0 = a prova já ficou completa numa rodada anterior
        roda(v, "gerar.py", "prova", prova, "prova.jsonl", str(float(minutos) / 3))
    conta("prova.jsonl", 1)
    roda(v, "gerar.py", "treino", treino, "treino.jsonl", str(float(minutos) - (time.time() - T0) / 60))
    conta("treino.jsonl", 1)
else:
    ambiente("ajuste", "unsloth")
    roda(v, "responder.py", "Qwen/Qwen3.5-4B", "prova.jsonl", "resposta-base.jsonl")
    roda(a, "treinar.py", "treino.jsonl", "modelo", "Qwen/Qwen3.5-4B", *resto)
    roda(v, "responder.py", "modelo/junto", "prova.jsonl", "resposta-tf.jsonl")
    roda("tar", "czf", "resultado.tar.gz", "resposta-base.jsonl", "resposta-tf.jsonl", "modelo/lora", "modelo/historico.json")
    roda("split", "-b", "40m", "-d", "-a", "2", "resultado.tar.gz", "resultado.tar.gz.")
    for i in range(8):  # quantidade fixa de partes, para o --baixar
        pathlib.Path(f"resultado.tar.gz.{i:02}").touch()
print(f"tudo pronto em {(time.time() - T0) / 60:.0f} min", flush=True)
