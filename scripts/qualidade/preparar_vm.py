"""Prepara a VM do Colab: compila o whisper.cpp do app e baixa o FLEURS pt_br.

FLEURS (google/fleurs, CC-BY 4.0) é fala pública lida em pt-BR. A divisão "dev"
serve para escolher parâmetros; a "test" só confirma, uma vez.
Nenhum áudio de reunião entra aqui.
"""
import csv
import os
import pathlib
import re
import subprocess
import tarfile

RAIZ = pathlib.Path("/content/meetily")
RAIZ.mkdir(exist_ok=True)
CRATE = "https://static.crates.io/crates/whisper-rs-sys/whisper-rs-sys-0.11.1.crate"


def sh(cmd):
    r = subprocess.run(cmd, shell=True, capture_output=True, text=True)
    if r.returncode:
        raise SystemExit(f"falhou: {cmd}\n{r.stdout[-2000:]}\n{r.stderr[-3000:]}")
    return r.stdout


print(sh("nvidia-smi --query-gpu=name,memory.total --format=csv,noheader").strip(), "| CPUs", os.cpu_count())

fonte = RAIZ / "whisper-rs-sys-0.11.1"
if not fonte.exists():
    sh(f"curl -fsSL {CRATE} -o {RAIZ}/w.crate && tar -xzf {RAIZ}/w.crate -C {RAIZ}")
build = RAIZ / "build"
if not (RAIZ / "whisper_grade").exists():
    # Compilar as 109 variantes do CUDA leva horas nas 2 CPUs da VM. Os Whisper têm cabeças
    # de atenção de 64 e o app só baixa f16, q5_0, q5_1 e q8_0: o resto nunca é chamado
    # (por isso a ligação aceita símbolos indefinidos, resolvidos só no uso).
    for v in (fonte / "whisper.cpp/ggml/src/ggml-cuda/template-instances").glob("*.cu"):
        if not re.search(r"fattn-wmma|hs64-f16-f16|mmq-instance-(q5_0|q5_1|q8_0)\.", v.name):
            v.unlink()
    # O CUDA 13 da VM não compila para as arquiteturas antigas do padrão: usa só a da GPU.
    arq = sh("nvidia-smi --query-gpu=compute_cap --format=csv,noheader").split()[0].replace(".", "")
    sh(
        f"cmake -S {fonte}/whisper.cpp -B {build} -DCMAKE_BUILD_TYPE=Release -DGGML_CUDA=ON "
        f"-DCMAKE_CUDA_ARCHITECTURES={arq} -DCMAKE_CUDA_STANDARD=17 -DCMAKE_CXX_STANDARD=17 "
        f"-DBUILD_SHARED_LIBS=ON -DWHISPER_BUILD_EXAMPLES=OFF -DWHISPER_BUILD_TESTS=OFF"
    )
    sh(f"cmake --build {build} -j{os.cpu_count()}")
    libs = sorted({str(p.parent) for p in build.rglob("lib*.so")})
    flags = " ".join(f"-L{d} -Wl,-rpath,{d}" for d in libs)
    sh(
        f"g++ -O2 -std=c++17 /content/whisper_grade.cpp -I{fonte}/whisper.cpp/include "
        f"-I{fonte}/whisper.cpp/ggml/include {flags} -Wl,--allow-shlib-undefined -Wl,-z,lazy -lwhisper -lggml -o {RAIZ}/whisper_grade"
    )
print("whisper_grade compilado")

sh("pip install -q huggingface_hub soundfile numpy scipy")
import numpy as np  # noqa: E402
import soundfile as sf  # noqa: E402
from huggingface_hub import hf_hub_download  # noqa: E402

for div in ("dev", "test"):
    pasta = RAIZ / "fleurs" / div
    if (pasta / "refs.tsv").exists():
        continue
    pasta.mkdir(parents=True, exist_ok=True)
    tsv = hf_hub_download("google/fleurs", f"data/pt_br/{div}.tsv", repo_type="dataset")
    tar = hf_hub_download("google/fleurs", f"data/pt_br/audio/{div}.tar.gz", repo_type="dataset")
    with tarfile.open(tar) as t:
        t.extractall(pasta, filter="data")
    wavs = {p.name: p for p in pasta.rglob("*.wav")}
    n = 0
    with open(tsv, encoding="utf-8") as f, open(pasta / "refs.tsv", "w", encoding="utf-8") as r, open(
        pasta / "manifesto.tsv", "w"
    ) as m:
        for linha in csv.reader(f, delimiter="\t", quoting=csv.QUOTE_NONE):
            nome, ref = linha[1], linha[2]
            if nome not in wavs:
                continue
            x, sr = sf.read(wavs[nome], dtype="float32")
            assert sr == 16000 and x.ndim == 1, (nome, sr, x.shape)
            alvo = pasta / (nome[:-4] + ".f32")
            np.asarray(x, dtype="<f4").tofile(alvo)
            r.write(f"{nome[:-4]}\t{ref}\n")
            m.write(f"{nome[:-4]}\t{alvo}\n")
            n += 1
    print(div, n, "áudios")
print("pronto")
