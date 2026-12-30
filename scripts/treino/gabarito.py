"""Da ficha e da conversa para o par de treino: confere a conversa e monta o resumo certo."""
import re
import unicodedata

INGLES = re.compile(r"\b(the|and|with|will|meeting|none noted|action items|summary)\b", re.I)


def dobra(t):
    return "".join(c for c in unicodedata.normalize("NFD", t.lower()) if not unicodedata.combining(c))


def palavras(t):
    return [p for p in re.findall(r"[a-z0-9]+", dobra(t)) if len(p) > 3 or p.isdigit()]


def contem(trecho, texto):
    """As palavras com conteúdo do trecho estão no texto (aceita flexão: "comprar"/"compro")."""
    alvo = palavras(texto)
    return all(any(a[:4] == p[:4] for a in alvo) for p in palavras(trecho))


def ler_conversa(texto, pessoas):
    falas = []
    for linha in texto.strip().splitlines():
        m = re.match(r"^\W*([A-ZÀ-Ý][\wÀ-ÿ]+)\W*:\s*(.+)$", linha.strip())
        if m and m[1] in pessoas:
            falas.append((m[1], m[2].strip().strip('"')))
        elif linha.strip():
            return None  # rubrica, narração ou alguém de fora da ficha
    return falas if len(falas) >= 8 else None


PRAZO = re.compile(r"\b(dia \d+|fim do mes|semana que vem|(?:segunda|terca|quarta|quinta|sexta)(?:-feira)?|amanha|hoje)\b")
ASSUME = re.compile(r"\b(eu|vou|assumo|fico|comigo|minha|meu)\b")
PROMESSA = re.compile(r"(?<!nao )\b(?:vou|fico de|a gente vai)\s+(?:ja\s+|tambem\s+|la\s+)?([a-z]{2,}[aei]r)\b")
# Verbos que não criam tarefa sozinhos: "vou ver", "vou tentar", "vamos começar".
LEVES = set("ver tentar ter ser estar ficar ir vir poder precisar querer fazer assumir cuidar falar dizer comecar encerrar fechar voltar seguir dar deixar conseguir esperar continuar terminar resolver focar pensar conversar correr sair pegar pagar atrasar esquecer precisar".split())
ABERTO = re.compile(r"\b(abert\w*|sem (?:decis|defin)\w*|nao (?:foi|houve|ha|ficou|se|decid|defin)\w*|depois|avali\w*|discut\w*|ideia\w*|suger\w*|sugest\w*|coment\w*|pendent\w*|estud\w*|possibilidade|cogit\w*|considera\w*)\b")
FECHADO = re.compile(r"\b(decid|aprov|defin|acord|optou|optaram|vai|vao|sera|serao)\w*")


def tem_prazo(prazo, texto):
    """O prazo inteiro, não uma palavra dele: "semana que vem" não é "semana do feriado"."""
    p = re.sub(r"^(o|a) ", "", dobra(prazo)).replace("-feira", "")
    return re.search(rf"\b{re.escape(p)}\b", dobra(texto)) is not None


def parecidas(a, b):
    """Quanto do trecho a aparece em b, de 0 a 1."""
    p, alvo = palavras(a), palavras(b)
    return sum(any(x[:4] == y[:4] for y in alvo) for x in p) / len(p) if p else 0


def pergunta(texto):
    """"Eu envio até sexta, tá?" afirma; "quem envia até sexta?" pergunta."""
    return texto.rstrip().endswith("?") and not re.search(r"[,.] (ta|ta bom|ne|certo|ok|beleza|combinado|viu)\?$", dobra(texto.rstrip()))


def onde(falas, t, tarefas=()):
    """Fala que prova a tarefa: não é pergunta e é do dono ou cita o dono. O prazo final está nela ou logo depois."""
    boas = []
    for i, (quem, texto) in enumerate(falas):
        if pergunta(texto) or not contem(t["tarefa"], texto):
            continue
        if t["dono"] and quem != t["dono"] and dobra(t["dono"]) not in dobra(texto):
            continue
        longe = 0
        if t["prazo"] and not tem_prazo(t["prazo"], texto):
            outras = [o["tarefa"] for o in tarefas if o["tarefa"] != t["tarefa"]]
            longe = next((n for n, (_, f) in enumerate(falas[i + 1:i + 4], 1) if tem_prazo(t["prazo"], f) and not pergunta(f)), 0)
            if not longe or any(contem(o, f) for o in outras for _, f in falas[i + 1:i + 1 + longe]):
                continue
        boas.append((longe, quem != t["dono"], i))
    return min(boas)[2] if boas else None


def janela(trecho, falas, tamanho=3):
    """Pedaço curto da conversa em que o trecho inteiro aparece; None se só existe espalhado."""
    for i in range(len(falas)):
        for n in range(1, tamanho + 1):
            texto = " ".join(t for _, t in falas[i:i + n])
            if contem(trecho, texto):
                return texto
    return None


def aprovar(ficha, falas):
    """None se a conversa serve; senão, o motivo."""
    tudo = " ".join(t for _, t in falas)
    ditas = [dobra(re.sub(r"\W+", " ", t)).strip() for _, t in falas]
    longas = [d for d in ditas if len(d.split()) > 4]  # "tá", "até mais" e "combinado" se repetem em toda reunião
    if max(ditas.count(d) for d in ditas) > 4 or len(set(longas)) < 0.95 * len(longas):
        return "conversa em laço"
    if len(re.findall(r"\b(\w+), \1, \1\b", dobra(tudo))) > 2:
        return "conversa em laço"
    for t in ficha["tarefas"]:
        if janela(t["tarefa"], falas) is None:
            return "tarefa ausente"
        if onde(falas, t, ficha["tarefas"]) is None:
            return "tarefa sem fala clara"
        for quem, texto in falas:
            if pergunta(texto) or not contem(t["tarefa"], texto):
                continue
            if not t["prazo"] and PRAZO.search(dobra(texto)):
                return "ganhou prazo"
            if not t["dono"] and ASSUME.search(dobra(texto)):
                return "ganhou dono"
    for v in ficha["valores"]:
        numeros = re.findall(r"\d+", v["valor"])
        if not any(all(re.search(rf"\b{n}\b", p) for n in numeros) and contem(v["assunto"], p)
                   for p in (" ".join(t for _, t in falas[i:i + 2]) for i in range(len(falas)))):
            return "valor fora do assunto"
    for d in ficha["decisoes"]:
        perto = janela(d, falas)
        if perto is None:
            return "decisão ausente"
        if dobra(d).startswith("nao ") and not re.search(r"\b(nao|nem|sem|nada)\b", dobra(perto)):
            return "decisão ao contrário"
    if set(re.findall(r"\d+", tudo)) - set(re.findall(r"\d+", str(ficha))):
        return "número a mais"
    if INGLES.search(tudo):
        return "inglês"
    fatos = [t["tarefa"] for t in ficha["tarefas"]] + ficha["decisoes"] + ficha["abertas"]
    for i, (_, texto) in enumerate(falas):
        verbos = [v for v in PROMESSA.findall(dobra(texto)) if v not in LEVES]
        perto = " ".join(t for _, t in falas[max(0, i - 1): i + 1])
        if verbos and not any(parecidas(x, perto) >= 0.5 for x in fatos):
            return "tarefa a mais"
    return None


def conferir_leitura(ficha, leitura):
    """Outra leitura, sem ver a ficha, listou tarefas e decisões: o que sobra ou falta derruba o par."""
    fatos = [t["tarefa"] for t in ficha["tarefas"]]
    for t in leitura["tarefas"]:
        if not any(parecidas(x, str(t)) >= 0.5 for x in fatos + ficha["decisoes"] + ficha["abertas"]):
            return "leitura achou tarefa a mais"
    lidas = [str(d) for d in leitura["decisoes"]]
    if any(parecidas(a, d) >= 0.7 for a in ficha["abertas"] for d in lidas):
        return "ideia aberta soa decidida"
    # Uma decisão pode voltar na lista de tarefas; o que não pode é sumir.
    if any(not any(parecidas(d, x) >= 0.5 for x in lidas + [str(t) for t in leitura["tarefas"]]) for d in ficha["decisoes"]):
        return "decisão não soa decidida"
    return None


def cronometrar(falas, r):
    s, saida = r.randint(2, 9), []
    for quem, texto in falas:
        saida.append((f"{s // 60:02}:{s % 60:02}", quem, texto))
        s += max(2, round(len(texto) / 14)) + r.randint(0, 4)
    return saida


def frase(t):
    return t[0].upper() + t[1:]


def resumo_padrao(ficha, linhas, prosa):
    """Gabarito do modelo "Standard Meeting": tabelas e decisões vêm da ficha, não de um modelo."""
    falas = [(q, t) for _, q, t in linhas]
    decisoes = "\n".join(f"- {frase(d)}." for d in ficha["decisoes"]) or "Nada registrado nesta seção."
    if ficha["tarefas"]:
        tabela = "| **Responsável** | Tarefa | Prazo | Trecho da transcrição | Horário do trecho |\n| --- | --- | --- | --- | --- |"
        for t in ficha["tarefas"]:
            hora, quem, texto = linhas[onde(falas, t, ficha["tarefas"])]
            tabela += f"\n| {t['dono'] or 'Não definido'} | {frase(t['tarefa'])} | {frase(t['prazo']) if t['prazo'] else 'Não definido'} | {quem}: {texto.replace('|', '/')} | {hora} |"
    else:
        tabela = "Nada registrado nesta seção."
    return (f"# {prosa['titulo']}\n\n**Resumo**\n\n{prosa['resumo']}\n\n**Decisões**\n\n{decisoes}\n\n**Tarefas**\n\n{tabela}\n\n"
            f"**Destaques da conversa**\n\n{prosa['destaques']}")


def frases(texto):
    return [f for f in re.split(r"(?<=[.;!?])\s+|\n+", texto) if f.strip()]


def aprovar_prosa(ficha, prosa):
    texto = "\n".join(prosa.values())
    if INGLES.search(texto) or any(len(prosa[k].split()) < n for k, n in (("titulo", 3), ("resumo", 20), ("destaques", 15))):
        return "prosa curta ou em inglês"
    if re.match(r"\s*[\[{]", prosa["destaques"]):
        return "lista crua"
    fatos = [(f"{t['prazo'] or ''} {t['prazo_antes'] or ''} {t['tarefa']}", t["tarefa"]) for t in ficha["tarefas"]]
    fatos += [(f"{v['valor']} {v['assunto']}", v["assunto"]) for v in ficha["valores"]] + [(d, d) for d in ficha["decisoes"] + ficha["abertas"]]
    fatos += [(ficha["cliente"], ficha["cliente"])]
    for f in frases(texto):
        # Cada número fica na frase do seu assunto: o cachê não vira o preço da agência.
        for n in set(re.findall(r"\d+", f)):
            if not any(re.search(rf"\b{n}\b", fato) and parecidas(assunto, f) >= 0.5 for fato, assunto in fatos):
                return "número fora do assunto"
        d = dobra(f)
        for ideia in ficha["abertas"]:
            if parecidas(ideia, f) >= 0.7 and FECHADO.search(d) and not ABERTO.search(d):
                return "ideia aberta virou decisão"
        for t in ficha["tarefas"]:
            if t["prazo_antes"] and t["prazo"] and parecidas(t["tarefa"], f) >= 0.5 and tem_prazo(t["prazo_antes"], f) and not tem_prazo(t["prazo"], f):
                if not any(tem_prazo(t["prazo_antes"], o["prazo"] or "") and parecidas(o["tarefa"], f) >= 0.5 for o in ficha["tarefas"]):
                    return "prazo velho"
    return None if any(p in texto for p in ficha["pessoas"]) else "sem nomes"


if __name__ == "__main__":
    ficha = {"tarefas": [{"tarefa": "comprar o cimento", "dono": "Caio", "prazo": "dia 12", "prazo_antes": "dia 9"}], "decisoes": ["usar piso de cerâmica"],
             "valores": [{"assunto": "o material", "valor": "23 mil reais"}], "abertas": ["começar pelo telhado"], "pessoas": ["Caio", "Lívia"], "cliente": "Aurora"}
    conversa = """Lívia: Bom dia, Caio, tudo bem?
Caio: Tudo, e você?
Lívia: Tudo. Você consegue comprar o cimento até o dia 9?
Caio: Dia 9 não dá. Eu compro o cimento até o dia 12.
Lívia: Combinado.
Caio: Podíamos começar pelo telhado, o que acha?
Lívia: Vamos ver isso depois. Mas o piso fica decidido: vamos usar piso de cerâmica.
Caio: Fechado. O material ficou em 23 mil reais."""
    falas = ler_conversa(conversa, ficha["pessoas"])
    assert aprovar(ficha, falas) is None and onde(falas, ficha["tarefas"][0]) == 3
    tarefa = ficha["tarefas"][0]
    com = lambda **k: {**ficha, "tarefas": [{**tarefa, **k}]}
    assert aprovar(com(prazo="dia 27"), falas) == "tarefa sem fala clara"
    assert aprovar(com(prazo=None, prazo_antes=None), falas) == "ganhou prazo"
    assert aprovar(com(dono=None), falas) == "ganhou dono"
    assert not tem_prazo("a semana que vem", "parar na semana do feriado") and tem_prazo("o fim do mês", "até o fim do mês") and not tem_prazo("dia 2", "dia 22")
    # O prazo pode vir na resposta seguinte, mas a pergunta não prova a tarefa.
    partida = [("Lívia", "Quem vai comprar o cimento?"), ("Caio", "Eu compro o cimento."), ("Lívia", "Até quando?"), ("Caio", "Dia 12.")]
    assert onde(partida, tarefa, ficha["tarefas"]) == 1 and onde(partida[:1], tarefa) is None
    assert aprovar(ficha, falas + [("Lívia", "Eu vou mandar um e-mail para a equipe.")]) == "tarefa a mais"
    assert aprovar({**ficha, "decisoes": ["não baixar o preço"]}, falas + [("Lívia", "Então vamos baixar o preço.")]) == "decisão ao contrário"
    assert aprovar(ficha, falas + [("Caio", "A gente espera a chuva passar logo.")] * 3) == "conversa em laço"
    assert conferir_leitura(ficha, {"tarefas": ["comprar cimento"], "decisoes": ["piso de cerâmica"]}) is None
    assert conferir_leitura(ficha, {"tarefas": ["comprar cimento", "ligar para o banco"], "decisoes": ["piso de cerâmica"]}) == "leitura achou tarefa a mais"
    assert conferir_leitura(ficha, {"tarefas": [], "decisoes": ["piso de cerâmica", "começar pelo telhado"]}) == "ideia aberta soa decidida"
    assert aprovar(ficha, falas + [("Caio", "São 99 sacos.")]) == "número a mais"
    assert ler_conversa(conversa + "\n(risos)", ficha["pessoas"]) is None
    prosa = {"titulo": "Compra de material da obra", "resumo": "Caio e Lívia alinharam a compra de material da obra. Caio compra o cimento até o dia 12, e o piso será de cerâmica, com o material em 23 mil reais.", "destaques": "Caio explicou que o prazo inicial não era possível. A ideia de começar pelo telhado ficou para depois, sem definição na conversa."}
    assert aprovar_prosa(ficha, prosa) is None
    assert aprovar_prosa(ficha, {**prosa, "resumo": prosa["resumo"].replace("dia 12", "dia 9")}) is not None
    assert aprovar_prosa(ficha, {**prosa, "destaques": "Caio e Lívia decidiram começar pelo telhado, porque o tempo ajuda e a equipe já está pronta para isso."}) == "ideia aberta virou decisão"
    assert aprovar_prosa(ficha, {**prosa, "destaques": "O piso de cerâmica vai custar 23 mil reais, e a dupla gostou do valor, que cabe no bolso de todos."}) == "número fora do assunto"
    import random
    print(resumo_padrao(ficha, cronometrar(falas, random.Random(1)), prosa))
