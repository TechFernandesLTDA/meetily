"""Conta o que cada configuração escreveu em áudio sem fala.

Uso: python3 alucinacoes.py saida.jsonl
"""
import collections
import json
import sys

textos = collections.defaultdict(list)
for linha in open(sys.argv[1], encoding="utf-8"):
    if linha.endswith("}\n"):
        d = json.loads(linha)
        textos[d["config"]].append(d)
print(f"{'config':34} {'com texto':>10} {'palavras':>9} {'prob med.':>9}")
todos = collections.Counter()
for c, ds in textos.items():
    com = [d for d in ds if d["raw"].strip()]
    p = sorted(d["prob"] for d in com)
    print(f"{c:34} {len(com):5}/{len(ds):<4} {sum(len(d['raw'].split()) for d in com):9} {p[len(p) // 2] if p else 0:9.2f}")
    todos.update(d["raw"].strip() for d in com)
print("\nfrases inventadas mais comuns:")
for t, n in todos.most_common(40):
    print(f"{n:5}  {t[:110]}")
