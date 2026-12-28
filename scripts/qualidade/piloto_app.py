"""Piloto automático do app de verdade, com a IA embutida, em reuniões inventadas.

  python3 piloto_app.py banco <modelo.sqlite> <saida.sqlite> <curtas> <longas> [semente]
  MEETILY_APP_DATA=... MEETILY_TEST_DB=<saida.sqlite> <teste do Rust> --ignored real_autopilot --nocapture > log
  python3 piloto_app.py nota <saida.sqlite>.json <log>

O modelo é um banco vazio criado pelo próprio app. A nota confere as tarefas (dono e data) e se
o e-mail diz o mesmo que as tarefas: dono errado num e-mail é pior do que tarefa que faltou.
"""
import datetime
import json
import random
import re
import shutil
import sqlite3
import sys

from autopiloto_grade import alongar, data_certa, dobra
from resumo_grade import PESSOAS, reuniao


def banco(modelo, saida, curtas, longas, semente=1):
    shutil.copy(modelo, saida)
    db = sqlite3.connect(saida)
    db.execute("DELETE FROM transcripts")
    db.execute("DELETE FROM meetings")
    fichas = {}
    for k in range(int(curtas) + int(longas)):
        r = random.Random(int(semente) * 100 + k)
        texto, fatos = reuniao(r)
        if k >= int(curtas):
            texto = alongar(r, texto)
        falas = [re.match(r"\[[\d:]+\] ([^:]+): (.*)", l).groups() for l in texto.split("\n")]
        eu, dia, i = sorted({q for q, _ in falas})[0], datetime.date(2026, 9, 1) + datetime.timedelta(r.randrange(100)), f"m{k:02}"
        quando = f"{dia}T17:00:00Z"
        db.execute("INSERT INTO meetings(id, title, created_at, updated_at) VALUES (?, 'Reunião', ?, ?)", (i, quando, quando))
        for n, (q, t) in enumerate(falas):
            quem = "mic" if q == eu else q
            db.execute("INSERT INTO transcripts(id, meeting_id, transcript, timestamp, audio_start_time, audio_end_time, duration, speaker, speaker_key) VALUES (?,?,?,?,?,?,?,?,?)",
                       (f"{i}-{n}", i, t, quando, n * 6.0, n * 6.0 + 5, 5.0, quem, quem))
        fichas[i] = dict(eu=eu, dia=str(dia), fatos=fatos, longa=k >= int(curtas))
    db.commit()
    json.dump(fichas, open(saida + ".json", "w"), ensure_ascii=False)


def dono_no_email(linhas, chave, eu):
    """Quem o e-mail diz que faz a tarefa: nomes e "eu/você" na linha que fala dela, ou na seguinte."""
    for n, l in enumerate(linhas):
        if chave in l:
            perto = l + " " + (linhas[n + 1] if n + 1 < len(linhas) and not re.match(r"\s*([-*]|\d+\.)", linhas[n + 1]) else "")
            nomes = {dobra(p) for p in PESSOAS if re.search(rf"\b{dobra(p)}\b", perto)}
            if re.search(r"\b(eu|voce|mim|minha responsabilidade)\b|\b(enviarei|farei|vou|fico)\b", perto):
                nomes.add(dobra(eu))
            return nomes
    return None


def nota(fichas, log):
    fichas = json.load(open(fichas))
    soma = dict(reunioes=0, tarefas=0, certas=0, data=0, email_certo=0, email_errado=0, email_sem_dono=0, voce_no_email=0)
    for l in open(log, errors="replace"):
        if not l.startswith("RESULTADO "):
            continue
        r = json.loads(l[10:])
        f = fichas[r["meetingId"]]
        soma["reunioes"] += 1
        email = [dobra(x) for x in (r["emailBody"] or "").split("\n")]
        soma["voce_no_email"] += any(re.search(r"\bvoce\b", x) for x in email)
        for t in (x for x in f["fatos"] if x["tipo"] == "tarefa"):
            dono, chave, prazo = t["partes"]
            meus = {dono} | ({"voce"} if dono == dobra(f["eu"]) else set())
            ach = [x for x in r["tasks"] if chave in dobra(x["text"]) and dobra(x["owner"] or "").split(" ")[0] in meus]
            soma["tarefas"] += 1
            soma["certas"] += bool(ach)
            soma["data"] += any(data_certa(prazo, datetime.date.fromisoformat(f["dia"])).strftime("%d/%m") in (x["due"] or "") for x in ach)
            quem = dono_no_email(email, chave, f["eu"])
            if quem is not None:
                soma["email_certo" if dono in quem else "email_errado" if quem else "email_sem_dono"] += 1
                if quem and dono not in quem:
                    print("e-mail errado:", r["meetingId"], t["partes"], "diz", quem)
    print(soma)


if __name__ == "__main__":
    {"banco": banco, "nota": nota}[sys.argv[1]](*sys.argv[2:])
