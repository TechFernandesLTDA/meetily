"""Compara configurações de transcrição por WER, com intervalo de confiança pareado.

Uso: python3 avaliar.py refs.tsv saida.jsonl --base app-atual [--campo text]

O WER é do corpus (erros somados / palavras somadas). O intervalo de 95% da
diferença vem de bootstrap por áudio, pareado: só vale como ganho quando o
intervalo inteiro fica abaixo de zero.
"""
import argparse
import collections
import json
import random
import re
import unicodedata


def normalizar(t):
    t = unicodedata.normalize("NFKC", t).lower()
    t = re.sub(r"(?<=\d)[.,](?=\d)", "", t)
    t = "".join(c if c.isalnum() or c.isspace() else " " for c in t)
    return t.split()


def distancia(r, h):
    ant = list(range(len(h) + 1))
    for i, a in enumerate(r, 1):
        cur = [i]
        for j, b in enumerate(h, 1):
            cur.append(min(ant[j] + 1, cur[-1] + 1, ant[j - 1] + (a != b)))
        ant = cur
    return ant[-1]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("refs")
    ap.add_argument("saida")
    ap.add_argument("--base", required=True)
    ap.add_argument("--campo", default="text")
    ap.add_argument("--amostras", type=int, default=1000)
    a = ap.parse_args()

    refs = {}
    for linha in open(a.refs, encoding="utf-8"):
        k, t = linha.rstrip("\n").split("\t", 1)
        refs[k] = normalizar(t)

    erros, ms, vazios = (collections.defaultdict(dict) for _ in range(3))
    for linha in open(a.saida, encoding="utf-8", errors="replace"):
        if not linha.endswith("}\n"):
            continue  # última linha de uma medição ainda em andamento
        d = json.loads(linha)
        c, i = d["config"], d["id"]
        if i not in refs:
            continue
        h = normalizar(d[a.campo])
        erros[c][i] = distancia(refs[i], h)
        ms[c][i] = d["ms"]
        vazios[c][i] = not h

    ids = sorted(erros[a.base])
    total = sum(len(refs[i]) for i in ids)
    rng = random.Random(7)
    sorteios = [rng.choices(range(len(ids)), k=len(ids)) for _ in range(a.amostras)]
    n = [len(refs[i]) for i in ids]
    linhas = []
    for c, e in erros.items():
        if set(e) != set(ids):
            print(f"incompleta, ignorada: {c} ({len(e)}/{len(ids)})")
            continue
        dif = [e[i] - erros[a.base][i] for i in ids]
        reps = sorted(100 * sum(dif[k] for k in s) / sum(n[k] for k in s) for s in sorteios)
        lo, hi = reps[int(0.025 * len(reps))], reps[int(0.975 * len(reps)) - 1]
        tempos = sorted(ms[c].values())
        linhas.append((100 * sum(e.values()) / total, c, 100 * sum(dif) / total, lo, hi,
                       tempos[len(tempos) // 2], sum(vazios[c].values())))
    print(f"{len(ids)} áudios, {total} palavras, campo {a.campo}")
    print(f"{'config':34} {'WER%':>7} {'dif':>7} {'IC95 da dif':>17} {'p50 ms':>8} vazios")
    for wer, c, d, lo, hi, p50, v in sorted(linhas):
        marca = " *" if hi < 0 else (" pior" if lo > 0 else "")
        print(f"{c:34} {wer:7.2f} {d:+7.2f} [{lo:+6.2f}, {hi:+6.2f}] {p50:8.0f} {v:5}{marca}")


if __name__ == "__main__":
    main()
