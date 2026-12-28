"""Na GPU: um modelo grande escreve conversas a partir das fichas; o verificador aprova ou descarta.

Uso: python3 gerar.py <treino|prova> <quantas fichas> <saida.jsonl>
Retoma de onde parou. Descarte é normal: só entra par de treino com gabarito verificável.
"""
import json
import pathlib
import random
import re
import sys

import torch
from vllm import LLM, SamplingParams

import fatos
import gabarito

parte, quantas, saida = sys.argv[1], int(sys.argv[2]), pathlib.Path(sys.argv[3])
PROMPT_APP = json.loads(pathlib.Path(__file__).with_name("prompts.json").read_text())["standard_meeting"]
vram = torch.cuda.get_device_properties(0).total_memory / 1e9
modelo = "Qwen/Qwen3.5-27B" if vram > 70 else "Qwen/Qwen3.5-9B" if vram > 20 else "Qwen/Qwen3.5-4B"
print("professor:", modelo, f"{vram:.0f} GB", flush=True)
llm = LLM(modelo, max_model_len=8192, gpu_memory_utilization=0.9, limit_mm_per_prompt={"image": 0, "video": 0}, seed=7)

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
- Quem assume uma tarefa diz com a própria voz o que vai fazer e o prazo final, na mesma fala.
- Use os prazos e valores exatamente como estão escritos, com os números em algarismos.
- Não cite nenhum outro número, data, tarefa, decisão ou pessoa."""}]


def prosa(f, falas):
    texto = "\n".join(f"{q}: {t}" for q, t in falas)
    return [{"role": "user", "content": f"""Leia a reunião e responda só com um JSON, em português do Brasil, com as chaves "titulo" (4 a 9 palavras, sem data), "resumo" (um parágrafo de 2 a 5 frases com o essencial) e "destaques" (um parágrafo ou lista com "- " sobre os assuntos, os motivos e o que ficou em aberto).

Fatos conferidos:
{descreve(f)}

Só afirme o que está na reunião. Uma ideia em aberto não é decisão. Se um prazo foi trocado, use só o final. Não cite número que não esteja nos fatos.

Reunião:
{texto}"""}]


feitos = {json.loads(l)["id"] for l in open(saida)} if saida.exists() else set()
fichas = [f for f in (fatos.ficha(parte, i) for i in range(quantas)) if f["id"] not in feitos]
motivos = {}
for k in range(0, len(fichas), 200):
    lote, bons = fichas[k:k + 200], []
    for f, texto in zip(lote, pede([conversa(f) for f in lote], 0.9, 3000)):
        falas = gabarito.ler_conversa(texto, f["pessoas"])
        motivo = "formato" if falas is None else gabarito.aprovar(f, falas)
        motivos[motivo or "conversa ok"] = motivos.get(motivo or "conversa ok", 0) + 1
        if not motivo:
            bons.append((f, falas))
    if bons:
        with open(saida, "a", encoding="utf-8") as arq:
            for (f, falas), texto in zip(bons, pede([prosa(f, falas) for f, falas in bons], 0.4, 900)):
                try:
                    p = json.loads(re.search(r"\{.*\}", texto, re.S)[0])
                    p = {c: str(p[c]).strip() for c in ("titulo", "resumo", "destaques")}
                    motivo = gabarito.aprovar_prosa(f, p)
                except (TypeError, KeyError, ValueError):
                    motivo = "json"
                motivos[motivo or "par ok"] = motivos.get(motivo or "par ok", 0) + 1
                if motivo:
                    continue
                linhas = gabarito.cronometrar(falas, random.Random(f["id"]))
                transcricao = "\n".join(f"[{h}] {q}: {t}" for h, q, t in linhas)
                arq.write(json.dumps({"id": f["id"], "ficha": f, "system": PROMPT_APP,
                                      "user": f"<transcript_chunks>\n{transcricao}\n</transcript_chunks>\n",
                                      "assistant": gabarito.resumo_padrao(f, linhas, p)}, ensure_ascii=False) + "\n")
    print(k + len(lote), "/", len(fichas), motivos, flush=True)
