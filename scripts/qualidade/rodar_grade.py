"""Roda uma grade do whisper_grade na VM, para um ou mais modelos.

Uso: python3 rodar_grade.py <grade.tsv> <pasta com refs.tsv e manifesto.tsv> <rotulo> <modelo.bin>...

A saída vai para /content/meetily/saida/<rotulo>__<modelo>.jsonl e o placar para
o .txt de mesmo nome. Grade já concluída não roda de novo.
"""
import pathlib
import subprocess
import sys

RAIZ = pathlib.Path("/content/meetily")
grade, pasta, rotulo, *modelos = sys.argv[1:]
pasta = pathlib.Path(pasta)
saida = RAIZ / "saida"
saida.mkdir(exist_ok=True)
(RAIZ / "modelos").mkdir(exist_ok=True)
base = open(grade).readline().split("\t")[0]

for modelo in modelos:
    arq = RAIZ / "modelos" / modelo
    if not arq.exists():
        parcial = arq.with_suffix(".parcial")
        subprocess.run(
            ["curl", "-fsSL", f"https://huggingface.co/ggerganov/whisper.cpp/resolve/main/{modelo}", "-o", str(parcial)],
            check=True,
        )
        parcial.rename(arq)
    nome = f"{rotulo}__{modelo[5:-4]}"
    jsonl, placar = saida / f"{nome}.jsonl", saida / f"{nome}.txt"
    if placar.exists():
        continue
    jsonl.unlink(missing_ok=True)
    with open(saida / f"{nome}.log", "w") as log:
        subprocess.run(
            [str(RAIZ / "whisper_grade"), str(arq), str(pasta / "manifesto.tsv"), grade, str(jsonl)],
            check=True, stdout=log, stderr=log,
        )
    r = subprocess.run(
        [sys.executable, "/content/avaliar.py", str(pasta / "refs.tsv"), str(jsonl), "--base", base],
        check=True, capture_output=True, text=True,
    )
    placar.write_text(r.stdout)
    print(nome, flush=True)
    print(r.stdout, flush=True)
