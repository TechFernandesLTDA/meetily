"""Gera condições de reunião a partir do FLEURS pt_br, com sementes fixas.

Uso: python3 dificultar.py <dev|test> [quantos áudios por condição]

Cada condição vira uma pasta em /content/meetily/cond/<div>-<condição> com
refs.tsv e manifesto.tsv. "semfala" não tem texto de referência: tudo que o
modelo escrever ali é alucinação.
"""
import os
import pathlib
import subprocess
import sys

import numpy as np
from scipy.signal import fftconvolve

SR = 16000
RAIZ = pathlib.Path(os.environ.get("MEETILY_MEDICAO", "/content/meetily"))
div = sys.argv[1]
quantos = int(sys.argv[2]) if len(sys.argv) > 2 else 386
rng = np.random.default_rng({"dev": 11, "test": 23}[div])

base = RAIZ / "fleurs" / div
refs = dict(l.rstrip("\n").split("\t", 1) for l in open(base / "refs.tsv", encoding="utf-8"))
ids = sorted(refs)
rng.shuffle(ids)
audio = {i: np.fromfile(base / f"{i}.f32", dtype="<f4") for i in ids}


def rms(x):
    return float(np.sqrt(np.mean(x * x) + 1e-12))


def rosa(n):
    f = np.fft.rfftfreq(n, 1 / SR)
    e = np.fft.rfft(rng.standard_normal(n)) / np.sqrt(np.maximum(f, 20))
    x = np.fft.irfft(e, n)
    return (x / rms(x)).astype("f4")


def vozes(n, quantas=5):
    x = np.zeros(n, "f4")
    for i in rng.choice(ids, quantas, replace=False):
        a = np.resize(audio[i], n)
        x += np.roll(a / rms(a), int(rng.integers(n)))
    return x / rms(x)


def com_ruido(x, ruido, snr):
    y = x + ruido * rms(x) * 10 ** (-snr / 20)
    return y / max(1.0, float(np.abs(y).max()) / 0.99)


def sala(x, rt60=0.6):
    n = int(rt60 * SR)
    ri = rng.standard_normal(n) * 10 ** (-3 * np.arange(n) / n) * 0.05
    ri[0] = 1.0
    y = fftconvolve(x, ri)[: len(x) + n // 2]
    return (y * rms(x) / rms(y)).astype("f4")


def chamada(x):
    """Ida e volta por Opus de banda estreita a 12 kbps, como numa ligação ruim."""
    cmd = "ffmpeg -v error -f f32le -ar 16000 -ac 1 -i - -ar 8000 -c:a libopus -b:a 12k -f ogg - | " \
          "ffmpeg -v error -f ogg -i - -f f32le -ar 16000 -ac 1 -"
    r = subprocess.run(["bash", "-c", cmd], input=x.astype("<f4").tobytes(), capture_output=True, check=True)
    return np.frombuffer(r.stdout, "<f4")


def gravar(cond, itens):
    p = RAIZ / "cond" / f"{div}-{cond}"
    p.mkdir(parents=True, exist_ok=True)
    with open(p / "refs.tsv", "w", encoding="utf-8") as r, open(p / "manifesto.tsv", "w") as m:
        for i, x, t in itens:
            f = p / f"{i}.f32"
            np.asarray(x, "<f4").tofile(f)
            r.write(f"{i}\t{t}\n")
            m.write(f"{i}\t{f}\n")
    print(cond, len(itens), flush=True)


usar = ids[:quantos]
gravar("ruido5", [(i, com_ruido(audio[i], rosa(len(audio[i])), 5), refs[i]) for i in usar])
gravar("vozes5", [(i, com_ruido(audio[i], vozes(len(audio[i])), 5), refs[i]) for i in usar])
gravar("sala", [(i, sala(audio[i]), refs[i]) for i in usar])
gravar("baixo", [(i, audio[i] * (0.004 / rms(audio[i])) + rosa(len(audio[i])) * 0.0004, refs[i]) for i in usar])
gravar("chamada", [(i, chamada(audio[i]), refs[i]) for i in usar])

# Trechos longos: o app junta fala contínua em pedaços de até ~28 s.
longos, atual, texto = [], [], []
for i in ids:
    if atual and sum(map(len, atual)) + len(audio[i]) > 28 * SR:
        longos.append((f"longo{len(longos):03}", np.concatenate(atual), " ".join(texto)))
        atual, texto = [], []
    atual += [audio[i], np.zeros(int(rng.uniform(0.2, 0.6) * SR), "f4")]
    texto.append(refs[i])
gravar("longo", [x for x in longos if len(x[1]) <= 29 * SR])

sem = []
for k in range(200):
    n = int(rng.uniform(1.0, 20.0) * SR)
    x = rosa(n) * rng.choice([0.0003, 0.003, 0.02])
    if k % 4 == 1:  # cliques de teclado
        for p in rng.integers(0, n - 200, int(n / SR * 5)):
            x[p : p + 200] += rng.standard_normal(200) * np.exp(-np.arange(200) / 30) * 0.1
    elif k % 4 == 2:  # zumbido de rede
        t = np.arange(n) / SR
        x += 0.02 * (np.sin(2 * np.pi * 60 * t) + 0.5 * np.sin(2 * np.pi * 180 * t))
    elif k % 4 == 3:  # tom de chamada
        t = np.arange(n) / SR
        x += 0.08 * np.sin(2 * np.pi * 425 * t) * ((t % 5) < 1)
    sem.append((f"sem{k:03}", x.astype("f4"), ""))
gravar("semfala", sem)
