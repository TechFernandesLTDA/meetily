#!/usr/bin/env python3
"""Teste de gravação sem pessoa: gera uma reunião fictícia com vozes do
computador, roda o app compilado com `--features teste-gravacao` e confere o
que ele escreveu. Ver docs/teste-de-gravacao.md.

    python3 teste.py <pasta> [executável do app] [argumentos do app]

Sem o executável, só gera `mic.wav` e `system.wav` na pasta.
Vozes: `say` no Mac, System.Speech no Windows, piper no Linux
(PIPER=<executável>, PIPER_VOZES=<voz1.onnx>:<voz2.onnx>).
"""

import json
import os
import subprocess
import sys
import unicodedata
import wave
from array import array
from pathlib import Path

RATE = 48000
# "outros" sai no som do computador, "eu" sai no microfone.
FALAS = [
    ("outros", "Bom dia. Vamos começar a reunião sobre o lançamento do site novo."),
    ("eu", "Bom dia. O layout da página inicial já está aprovado e pronto para publicar."),
    ("outros", "Ótimo. Então fica decidido que vamos publicar o site na sexta-feira."),
    ("eu", "Certo. Eu vou revisar os textos da página de preços até quarta-feira."),
    ("outros", "Perfeito. E eu vou mandar as fotos dos produtos amanhã de manhã."),
    ("eu", "Também precisamos testar o formulário de contato antes de publicar."),
    ("outros", "Concordo. O Carlos fica responsável por testar o formulário até quinta."),
    ("eu", "Então estamos combinados. Obrigado, até mais."),
]
# Uma palavra que tem de aparecer e quem a disse.
ESPERADO = [
    ("outros", "lancamento"),
    ("outros", "sexta"),
    ("eu", "precos"),
    ("outros", "fotos"),
    ("eu", "contato"),
    ("outros", "quinta"),
]


def falar(quem, texto, destino):
    """Grava uma fala em WAV mono de 16 bits."""
    if sys.platform == "darwin":
        voz = os.environ.get("SAY_VOZ", "Luciana")
        ritmo = "165" if quem == "eu" else "185"
        subprocess.run(
            ["say", "-v", voz, "-r", ritmo, "-o", str(destino), f"--data-format=LEI16@{RATE}", texto],
            check=True,
        )
    elif sys.platform == "win32":
        ritmo = -1 if quem == "eu" else 1
        script = (
            "Add-Type -AssemblyName System.Speech;"
            "$s = New-Object System.Speech.Synthesis.SpeechSynthesizer;"
            "$s.SelectVoiceByHints('NotSet', 'NotSet', 0, [Globalization.CultureInfo]'pt-BR');"
            f"$s.Rate = {ritmo};"
            f"$f = New-Object System.Speech.AudioFormat.SpeechAudioFormatInfo({RATE}, 'Sixteen', 'Mono');"
            "$s.SetOutputToWaveFile($env:FALA_WAV, $f);"
            "$s.Speak($env:FALA_TEXTO); $s.Dispose()"
        )
        subprocess.run(
            ["powershell", "-NoProfile", "-Command", script],
            check=True,
            env={**os.environ, "FALA_WAV": str(destino), "FALA_TEXTO": texto},
        )
    else:
        vozes = os.environ["PIPER_VOZES"].split(":")
        subprocess.run(
            [os.environ.get("PIPER", "piper"), "-m", vozes[0 if quem == "eu" else 1], "-f", str(destino)],
            input=texto.encode(),
            check=True,
            capture_output=True,
        )


def para_48k(dados, taxa):
    """Os aparelhos entregam 48 kHz; o piper fala em 22,05 kHz."""
    if taxa == RATE:
        return dados
    origem = array("h", dados)
    ultimo = len(origem) - 1
    saida = array("h", bytes(2 * (len(origem) * RATE // taxa)))
    for i in range(len(saida)):
        posicao = i * taxa / RATE
        j = int(posicao)
        seguinte = origem[min(j + 1, ultimo)]
        saida[i] = int(origem[j] + (seguinte - origem[j]) * (posicao - j))
    return saida.tobytes()


def gerar(pasta):
    """Monta as duas faixas, uma fala de cada vez, com pausa entre elas."""
    faixas = {"eu": bytearray(), "outros": bytearray()}
    for i, (quem, texto) in enumerate(FALAS):
        fala = pasta / f"fala{i}.wav"
        falar(quem, texto, fala)
        with wave.open(str(fala)) as w:
            assert (w.getnchannels(), w.getsampwidth()) == (1, 2), fala
            dados = para_48k(w.readframes(w.getnframes()), w.getframerate())
        fala.unlink()
        pausa = bytes(int(RATE * 1.4) * 2)
        outro = "outros" if quem == "eu" else "eu"
        faixas[quem] += dados + pausa
        faixas[outro] += bytes(len(dados)) + pausa
    for quem, nome in (("eu", "mic.wav"), ("outros", "system.wav")):
        with wave.open(str(pasta / nome), "wb") as w:
            w.setnchannels(1)
            w.setsampwidth(2)
            w.setframerate(RATE)
            w.writeframes(bytes(faixas[quem]))


def simples(texto):
    return unicodedata.normalize("NFD", texto.lower()).encode("ascii", "ignore").decode()


def conferir(resultado):
    """Devolve a lista de problemas; vazia quando passou."""
    if not resultado.get("ok"):
        return [resultado.get("erro", "nenhum trecho transcrito")]
    trechos = [(t["quem"] == "Você", simples(t["texto"])) for t in resultado["trechos"]]
    problemas = []
    for quem, palavra in ESPERADO:
        lados = {voce for voce, texto in trechos if palavra in texto}
        if not lados:
            problemas.append(f"faltou a fala com '{palavra}'")
        elif (quem == "eu") not in lados:
            problemas.append(f"'{palavra}' ficou com a pessoa errada")
    return problemas


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    pasta = Path(sys.argv[1]).resolve()
    pasta.mkdir(parents=True, exist_ok=True)
    gerar(pasta)
    if len(sys.argv) < 3:
        return
    saida = pasta / "resultado.json"
    saida.unlink(missing_ok=True)
    with open(pasta / "app.log", "w") as log:
        app = subprocess.run(
            sys.argv[2:],
            env={**os.environ, "MEETILY_TESTE_AUDIO": str(pasta)},
            stdout=log,
            stderr=subprocess.STDOUT,
            cwd=pasta,
            timeout=1500,
        )
    if not saida.exists():
        sys.exit(f"FALHOU: o app fechou (código {app.returncode}) sem escrever o resultado. Ver app.log.")
    problemas = conferir(json.loads(saida.read_text(encoding="utf-8")))
    if problemas:
        sys.exit("FALHOU: " + "; ".join(problemas))
    print("PASSOU")


if __name__ == "__main__":
    main()
