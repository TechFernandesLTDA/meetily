"""Na GPU: um modelo grande escreve conversas a partir das fichas; o verificador aprova ou descarta.

Uso: python3 gerar.py <treino|prova> <quantas fichas> <saida.jsonl> [minutos]
Retoma de onde parou. Descarte é normal: só entra par com gabarito verificável. A ficha recusada tenta de novo com
outra conversa, para o filtro não deixar só as reuniões fáceis. Os descartes vão para <saida>.descartes.
"""
import json
import os
import pathlib
import random
import re
import sys
import time

from vllm import LLM, SamplingParams

import fatos
import gabarito

parte, quantas, saida = sys.argv[1], int(sys.argv[2]), pathlib.Path(sys.argv[3])
LIMITE = time.time() + 60 * float(sys.argv[4] if len(sys.argv) > 4 else 600)
TENTATIVAS = 4
# 300 é o mínimo do treinar.py; a folga cobre pares recusados na leitura.
MAXIMO = 330 if parte == "treino" else 10**9
PROMPT_APP = json.loads(pathlib.Path(__file__).with_name("prompts.json").read_text())["standard_meeting"]
vram = float(os.environ["TREINO_VRAM_GB"])
# O de 4B escreve conversas em laço e inventa tarefas: abaixo de 20 GB, não vale gerar.
modelo = "Qwen/Qwen3.5-27B" if vram > 70 else "Qwen/Qwen3.5-27B-FP8" if vram > 38 else "Qwen/Qwen3.5-9B" if vram > 14 else None
# T4 (16 GB): o mesmo 9B da L4, comprimido em 4 bits para caber. Os critérios do verificador não mudam.
COMPRIME = {"quantization": "bitsandbytes"} if vram <= 20 else {}
ROTULO = f"{modelo} (bnb-4bit, T4)" if COMPRIME else modelo
PASSO = 48 if COMPRIME else 150  # blocos menores na T4: grava mais vezes
ESTILOS = ["direta e rápida", "informal, com brincadeiras leves", "cansada, no fim do dia", "um pouco confusa, com interrupções", "formal", "animada", "com gente mudando de assunto e voltando"]


def descreve(f):
    linhas = [f"Área: {f['area']}. Cliente ou projeto citado: {f['cliente']}.", f"Participantes (só estes falam): {', '.join(f['pessoas'])}."]
    for t in f["tarefas"]:
        dono = f"{t['dono']} assume" if t["dono"] else "Alguém precisa, mas NINGUÉM assume,"
        prazo = f"com prazo final \"{t['prazo']}\"" if t["prazo"] else "SEM prazo combinado"
        antes = f" (antes sugerem \"{t['prazo_antes']}\", que é recusado)" if t["prazo_antes"] and t["prazo"] else ""
        linhas.append(f"- Tarefa: {dono} \"{t['tarefa']}\", {prazo}{antes}.")
    linhas += [f"- Decisão tomada pelo grupo: {d}." for d in f["decisoes"]]
    linhas += [f"- Ideia comentada e deixada em aberto, sem decisão: {a}." for a in f["abertas"]]
    linhas += [f"- Valor citado: {v['assunto']}, {v['valor']}." for v in f["valores"]]
    return "\n".join(linhas)


def pede(mensagens, temperatura, maximo):
    par = SamplingParams(temperature=temperatura, top_p=0.95, max_tokens=maximo)
    r = llm.chat(mensagens, par, chat_template_kwargs={"enable_thinking": False})
    return [x.outputs[0].text for x in r]


def conversa(f):
    r = random.Random(f["id"])
    return [{"role": "user", "content": f"""Escreva a transcrição de uma reunião de trabalho em português do Brasil, falada, com hesitações e conversa solta entre os assuntos. Conversa {r.choice(ESTILOS)}, com {r.randint(18, 45)} falas.

Fatos que precisam acontecer, espalhados e em ordem qualquer:
{descreve(f)}

Regras:
- Uma fala por linha, no formato "Nome: fala". Nada além das falas: sem título, narração ou rubrica.
- Quem assume uma tarefa diz com a própria voz o que vai fazer e o prazo final, na mesma fala, repetindo as palavras da tarefa.
- Se a tarefa não tem prazo ou ninguém assume, isso fica claro na conversa.
- Uma decisão é fechada em voz alta pelo grupo, com as palavras dela. Uma ideia em aberto termina com alguém deixando para depois.
- Ninguém promete, pede ou assume qualquer outra tarefa, nem no fim ("vou mandar um e-mail", "eu aviso o pessoal").
- Não repita falas. Quando os assuntos acabarem, encerre.
- Use os prazos e valores exatamente como estão escritos, com os números em algarismos.
- Não cite nenhum outro número, data, tarefa, decisão ou pessoa."""}]


def leitura(falas):
    """Uma leitura sem a ficha: mostra o que um leitor atento encontraria e a ficha não tem."""
    texto = "\n".join(f"{q}: {t}" for q, t in falas)
    return [{"role": "user", "content": f"""Leia a reunião e responda só com um JSON com duas listas de frases curtas, em português:
"tarefas": tudo o que alguém se comprometeu a fazer ou que ficou para alguém fazer, com ou sem dono, com ou sem prazo;
"decisoes": só o que o grupo fechou na conversa. Ideia comentada, adiada ou sem conclusão não entra.
Não junte duas tarefas numa frase. Não inclua nada que não esteja na reunião.

Reunião:
{texto}"""}]


def le_json(texto):
    return json.loads(re.search(r"\{.*\}", texto, re.S)[0])


def prosa(f, falas):
    texto = "\n".join(f"{q}: {t}" for q, t in falas)
    return [{"role": "user", "content": f"""Leia a reunião e responda só com um JSON, em português do Brasil, com as chaves "titulo" (4 a 9 palavras, sem data), "resumo" (um parágrafo de 2 a 5 frases com o essencial) e "destaques" (um parágrafo ou lista com "- " sobre os assuntos, os motivos e o que ficou em aberto).

Fatos conferidos:
{descreve(f)}

Só afirme o que está na reunião. Uma ideia em aberto não é decisão. Se um prazo foi trocado, use só o final. Não cite número que não esteja nos fatos.

Reunião:
{texto}"""}]


# O vLLM pode reabrir este arquivo num segundo processo; sem esta trava, ele recomeçaria tudo.
if __name__ == "__main__":
    if modelo is None:
        raise SystemExit(f"{vram:.0f} GB não bastam para um professor bom")
    print("professor:", modelo, f"{vram:.0f} GB", flush=True)
    # O padrão (256 conversas juntas) não cabe: cada uma ocupa um bloco fixo de memória. Na L4 o modelo de 9B quase enche a placa.
    juntas = 64 if vram > 70 else 24 if vram > 38 else 12
    llm = LLM(modelo, max_num_seqs=juntas, dtype=os.environ["TREINO_DTYPE"], max_model_len=8192, gpu_memory_utilization=0.92 if vram > 38 else 0.95, limit_mm_per_prompt={"image": 0, "video": 0}, seed=7, **COMPRIME)

    feitos = {json.loads(l)["id"] for l in open(saida, encoding="utf-8")} if saida.exists() else set()
    todas = [f for f in (fatos.ficha(parte, i) for i in range(quantas)) if f["id"] not in feitos]
    motivos, acabou = {}, False
    with open(saida, "a", encoding="utf-8") as arq, open(f"{saida}.descartes", "a", encoding="utf-8") as fora:
        def recusa(f, motivo, texto):
            motivos[motivo] = motivos.get(motivo, 0) + 1
            fora.write(json.dumps({"id": f["id"], "motivo": motivo, "ficha": f, "texto": texto}, ensure_ascii=False) + "\n")
            faltam.append(f)

        for k in range(0, len(todas), PASSO):
            faltam = todas[k:k + PASSO]
            for vez in range(TENTATIVAS):
                acabou = time.time() > LIMITE
                if acabou or not faltam or len(feitos) + motivos.get("aprovado", 0) >= MAXIMO:
                    break
                fichas, faltam, bons = faltam, [], []
                for f, texto in zip(fichas, pede([conversa(f) for f in fichas], 0.9, 3000)):
                    falas = gabarito.ler_conversa(texto, f["pessoas"])
                    motivo = "formato" if falas is None else gabarito.aprovar(f, falas)
                    recusa(f, motivo, texto) if motivo else bons.append((f, falas))
                lidos, bons = bons, []
                for (f, falas), texto in zip(lidos, pede([leitura(falas) for _, falas in lidos], 0, 900) if lidos else []):
                    try:
                        motivo = gabarito.conferir_leitura(f, le_json(texto))
                    except (TypeError, KeyError, ValueError):
                        motivo = "leitura sem json"
                    recusa(f, motivo, "\n".join(f"{q}: {t}" for q, t in falas) + "\n\n" + texto) if motivo else bons.append((f, falas))
                for (f, falas), texto in zip(bons, pede([prosa(f, falas) for f, falas in bons], 0.4, 900) if bons else []):
                    try:
                        p = le_json(texto)
                        p = {c: ("\n".join(f"- {x}" for x in p[c]) if isinstance(p[c], list) else str(p[c])).strip() for c in ("titulo", "resumo", "destaques")}
                        motivo = gabarito.aprovar_prosa(f, p)
                    except (TypeError, KeyError, ValueError):
                        motivo = "prosa sem json"
                    if motivo:
                        recusa(f, motivo, texto)
                        continue
                    motivos["aprovado"] = motivos.get("aprovado", 0) + 1
                    linhas = gabarito.cronometrar(falas, random.Random(f["id"]))
                    transcricao = "\n".join(f"[{h}] {q}: {t}" for h, q, t in linhas)
                    arq.write(json.dumps({"id": f["id"], "professor": ROTULO, "tentativa": vez + 1, "ficha": f, "system": PROMPT_APP,
                                          "user": f"<transcript_chunks>\n{transcricao}\n</transcript_chunks>\n",
                                          "assistant": gabarito.resumo_padrao(f, linhas, p)}, ensure_ascii=False) + "\n")
                arq.flush()
                print(k + len(todas[k:k + PASSO]), "/", len(todas), "volta", vez + 1, motivos, flush=True)
            if acabou:
                break
    print("RESULTADO", parte, ROTULO, "parou no tempo" if acabou else "fim", motivos, flush=True)
