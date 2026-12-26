"""Mede o Parakeet com o mesmo decodificador TDT do app (parakeet_engine/model.rs).

Uso: python3 parakeet_grade.py <pasta do modelo> <grade.tsv> <saida.jsonl> <pasta com manifesto.tsv>...

O codificador roda uma vez por áudio; só a decodificação muda entre as configurações.
Chaves da grade: max_tokens (emissões por quadro), blank (penalidade do vazio),
pad_ms (silêncio acrescentado no fim), ganho (alvo de RMS; 0 = áudio como veio).
"""
import json
import math
import pathlib
import re
import sys
import time

import numpy as np
import onnxruntime as ort

modelo, grade, saida, *pastas = sys.argv[1:]
modelo = pathlib.Path(modelo)
op = ort.SessionOptions()
op.intra_op_num_threads = 4
CPU = ["CPUExecutionProvider"]


def abrir(nome):
    f = modelo / f"{nome}.int8.onnx"
    return ort.InferenceSession(str(f if f.exists() else modelo / f"{nome}.onnx"), op, providers=CPU)


pre, enc, dec = abrir("nemo128"), abrir("encoder-model"), abrir("decoder_joint-model")
vocab = {}
for linha in open(modelo / "vocab.txt", encoding="utf-8"):
    t, i = linha.rstrip("\n").rsplit(" ", 1)
    vocab[int(i)] = t.replace("\u2581", " ")
N = len(vocab)
BLANK = next(i for i, t in vocab.items() if t == "<blk>")
ESTADO = {e.name: [d if isinstance(d, int) else 1 for d in e.shape] for e in dec.get_inputs() if e.name.startswith("input_states")}


def codificar(x):
    f, fl = pre.run(["features", "features_lens"], {"waveforms": x[None], "waveforms_lens": np.array([len(x)], np.int64)})
    o, ol = enc.run(["outputs", "encoded_lengths"], {"audio_signal": f, "length": fl})
    return o.transpose(0, 2, 1)[0], int(ol[0])


def decodificar(o, n, max_tokens=3, blank=0.0):
    est = {k: np.zeros(s, np.float32) for k, s in ESTADO.items()}
    ids, lp, t, emit = [], 0.0, 0, 0
    while t < n:
        r = dec.run(
            ["outputs", "output_states_1", "output_states_2"],
            {"encoder_outputs": o[t][None, :, None], "targets": np.array([[ids[-1] if ids else BLANK]], np.int32),
             "target_length": np.array([1], np.int32), **est},
        )
        l = r[0].reshape(-1)
        v = l[:N].copy()
        v[BLANK] -= blank
        tok = int(v.argmax())
        if tok != BLANK:
            est = dict(zip(sorted(ESTADO), r[1:]))
            m = float(l[:N].max())
            lp += float(l[tok]) - m - math.log(float(np.exp(l[:N] - m).sum()))
            ids.append(tok)
            emit += 1
        pula = int(l[N:].argmax()) if len(l) > N else int(tok == BLANK)
        if pula == 0 and (tok == BLANK or emit >= max_tokens):
            pula = 1
        if pula:
            t += pula
            emit = 0
    texto = re.sub(r"\A\s|\s\B|(\s)\b", lambda m: " " if m[1] else "", "".join(vocab[i] for i in ids))
    return texto, math.exp(lp / len(ids)) if ids else 0.0, len(ids)


configs = []
for linha in open(grade):
    if linha.strip():
        nome, _, kv = linha.rstrip("\n").partition("\t")
        configs.append((nome, {k: float(v) for k, v in (p.split("=") for p in kv.split(",") if p)}))

for pasta in map(pathlib.Path, pastas):
    t0, segundos = time.time(), 0.0
    destino = pathlib.Path(saida).with_name(f"{pathlib.Path(saida).stem}__{pasta.name}.jsonl")
    with open(destino, "w", encoding="utf-8") as f:
        for linha in open(pasta / "manifesto.tsv"):
            i, arq = linha.rstrip("\n").split("\t")
            x = np.fromfile(arq, "<f4")
            segundos += len(x) / 16000
            feitos = {}
            for nome, kv in configs:
                chave = (kv.get("pad_ms", 0), kv.get("ganho", 0))
                if chave not in feitos:
                    y = x
                    if chave[1]:
                        g = chave[1] / (float(np.sqrt(np.mean(x * x))) + 1e-9)
                        y = x * min(g, 0.99 / (float(np.abs(x).max()) + 1e-9))
                    y = np.concatenate([y, np.zeros(int(chave[0] * 16), "f4")])
                    a = time.time()
                    feitos[chave] = (*codificar(y), time.time() - a)
                o, n, te = feitos[chave]
                a = time.time()
                txt, p, k = decodificar(o, n, int(kv.get("max_tokens", 3)), kv.get("blank", 0.0))
                f.write(json.dumps({"config": nome, "id": i, "prob": round(p, 4), "tokens": k, "ms": round(1000 * (te + time.time() - a), 1),
                                    "text": txt, "raw": txt}, ensure_ascii=False, separators=(",", ":")) + "\n")
    print(pasta.name, f"{segundos / 60:.1f} min de áudio em {time.time() - t0:.0f}s", flush=True)
