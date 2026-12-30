"""Compara o modelo base com o ajustado na prova sintética, contra a ficha de fatos e não contra um texto.

Uso: python3 nota.py <resposta-base.jsonl> <resposta-tf.jsonl>
A prova usa assuntos, nomes e clientes que o treino não vê. Vale a diferença por reunião, com margem de erro.
"""
import json
import random
import re
import sys

from gabarito import dobra, frases, parecidas, tem_prazo

# +1: quanto maior, melhor. -1: quanto menor, melhor.
MEDIDAS = {"tarefas certas": 1, "tarefas a mais": -1, "decisões certas": 1, "decisões a mais": -1, "ideia aberta como decisão": -1, "prazo antigo": -1, "número inventado": -1, "formato certo": 1}


def secao(texto, nome):
    m = re.search(rf"^\W*{nome}\W*$(.*?)(?=^\s*(?:\*\*|#+ )(?:Resumo|Decisões|Tarefas|Destaques)|\Z)", texto, re.S | re.M)
    return m[1].strip() if m else None


def linhas_tabela(texto):
    linhas = [[c.strip(" *") for c in l.strip().strip("|").split("|")] for l in (texto or "").splitlines() if l.strip().startswith("|")]
    return [l for l in linhas[1:] if len(l) >= 3 and not set("".join(l)) <= set("-: ")]


def mede(ficha, texto):
    decisoes, tarefas = secao(texto, "Decisões"), secao(texto, "Tarefas")
    lista = [l for l in (decisoes or "").splitlines() if re.match(r"\s*[-*•\d]", l)]
    tabela = linhas_tabela(tarefas)
    n = dict.fromkeys(MEDIDAS, 0)
    usadas = set()
    for t in ficha["tarefas"]:
        for i, (dono, tarefa, prazo, *_) in enumerate(tabela):
            if i in usadas or parecidas(t["tarefa"], tarefa) < 0.6:
                continue
            usadas.add(i)
            sem = r"nao (definid|informad|especificad)|sem (prazo|dono|respons)|^\W*$|a definir|ninguem|indefinid"
            certo_dono = dobra(t["dono"]) in dobra(dono) if t["dono"] else re.search(sem, dobra(dono)) is not None
            certo_prazo = tem_prazo(t["prazo"], prazo) if t["prazo"] else re.search(sem, dobra(prazo)) is not None
            n["tarefas certas"] += certo_dono and certo_prazo
            n["prazo antigo"] += bool(t["prazo_antes"] and tem_prazo(t["prazo_antes"], prazo) and not certo_prazo)
            break
    n["tarefas a mais"] = len(tabela) - len(usadas)
    n["decisões certas"] = sum(any(parecidas(d, l) >= 0.7 for l in lista) for d in ficha["decisoes"])
    n["ideia aberta como decisão"] = sum(any(parecidas(a, l) >= 0.7 for l in lista) for a in ficha["abertas"])
    n["decisões a mais"] = sum(not any(parecidas(d, l) >= 0.7 for d in ficha["decisoes"] + ficha["abertas"]) for l in lista)
    # O horário do trecho e o "1." de uma lista não são números da reunião.
    limpo = re.sub(r"\[?\b\d{1,2}:\d\d\b\]?|^\s*\d+\.\s", " ", texto, flags=re.M)
    n["número inventado"] = len(set(re.findall(r"\d+", limpo)) - set(re.findall(r"\d+", str(ficha))) - {"00", "000", "500"})
    n["formato certo"] = int(texto.lstrip().startswith("# ") and None not in (decisoes, tarefas, secao(texto, "Resumo"), secao(texto, "Destaques da conversa")))
    return n


def main():
    base, tf = ({(d := json.loads(l))["id"]: d for l in open(a, encoding="utf-8")} for a in sys.argv[1:3])
    ids = sorted(set(base) & set(tf))
    assert len(ids) == len(base) == len(tf), "as duas respostas precisam ser da mesma prova"
    pares = [(mede(base[i]["ficha"], base[i]["texto"]), mede(tf[i]["ficha"], tf[i]["texto"])) for i in ids]
    fichas = [base[i]["ficha"] for i in ids]
    total = {"tarefas certas": sum(len(f["tarefas"]) for f in fichas), "decisões certas": sum(len(f["decisoes"]) for f in fichas),
             "ideia aberta como decisão": sum(len(f["abertas"]) for f in fichas), "formato certo": len(ids)}
    print(f"{len(ids)} reuniões")
    print(f"{'medida':28}{'base':>10}{'TF':>10}  diferença (95%)      veredito")
    r = random.Random(7)
    for m, sentido in MEDIDAS.items():
        dif = [t[m] - b[m] for b, t in pares]
        sorteios = sorted(sum(r.choices(dif, k=len(dif))) for _ in range(4000))
        baixo, alto = sorteios[100], sorteios[-101]
        veredito = "empate" if baixo <= 0 <= alto else "melhorou" if sum(dif) * sentido > 0 else "PIOROU"
        de = f"/{total[m]}" if m in total else ""
        print(f"{m:28}{str(sum(b[m] for b, _ in pares)) + de:>10}{str(sum(t[m] for _, t in pares)) + de:>10}  {sum(dif):+4} ({baixo:+} a {alto:+})".ljust(72) + veredito)


if __name__ == "__main__":
    main()
