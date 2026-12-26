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


def onde(falas, ficha_tarefa):
    """Fala em que o dono assume a tarefa com o prazo final."""
    melhor, nota = None, 0
    for i, (quem, texto) in enumerate(falas):
        perto = " ".join(t for _, t in falas[max(0, i - 2): i + 1])
        n = 2 * contem(ficha_tarefa["tarefa"], texto) + contem(ficha_tarefa["tarefa"], perto) + (quem == ficha_tarefa["dono"])
        if ficha_tarefa["prazo"]:
            n += 2 * contem(ficha_tarefa["prazo"], texto)
        if n > nota:
            melhor, nota = i, n
    return melhor if nota >= 3 else None


def aprovar(ficha, falas):
    """None se a conversa serve; senão, o motivo."""
    tudo = " ".join(t for _, t in falas)
    for t in ficha["tarefas"]:
        if not contem(t["tarefa"], tudo):
            return "tarefa ausente"
        if t["prazo"] and not contem(t["prazo"], tudo):
            return "prazo ausente"
        if onde(falas, t) is None:
            return "tarefa sem fala clara"
    for v in ficha["valores"]:
        if not all(n in tudo for n in re.findall(r"\d+", v["valor"])):
            return "valor ausente"
    if any(not contem(d, tudo) for d in ficha["decisoes"]):
        return "decisão ausente"
    permitidos = set(re.findall(r"\d+", str(ficha)))
    if set(re.findall(r"\d+", tudo)) - permitidos:
        return "número a mais"
    if INGLES.search(tudo):
        return "inglês"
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
            hora, quem, texto = linhas[onde(falas, t)]
            tabela += f"\n| {t['dono'] or 'Não definido'} | {frase(t['tarefa'])} | {frase(t['prazo']) if t['prazo'] else 'Não definido'} | {quem}: {texto.replace('|', '/')} | {hora} |"
    else:
        tabela = "Nada registrado nesta seção."
    return (f"# {prosa['titulo']}\n\n**Resumo**\n\n{prosa['resumo']}\n\n**Decisões**\n\n{decisoes}\n\n**Tarefas**\n\n{tabela}\n\n"
            f"**Destaques da conversa**\n\n{prosa['destaques']}")


def aprovar_prosa(ficha, prosa):
    texto = " ".join(prosa.values())
    if INGLES.search(texto) or any(len(prosa[k].split()) < n for k, n in (("titulo", 3), ("resumo", 20), ("destaques", 15))):
        return "prosa curta ou em inglês"
    if set(re.findall(r"\d+", texto)) - set(re.findall(r"\d+", str(ficha))):
        return "número inventado"
    citados = set(re.findall(r"\b[A-ZÀ-Ý][a-zà-ÿ]+\b", texto))
    if any(t["prazo_antes"] and contem(t["prazo_antes"], texto) and not contem(t["prazo"] or "", texto) for t in ficha["tarefas"]):
        return "prazo velho"
    for ideia in ficha["abertas"]:
        if re.search(r"(decid|aprov|defin)\w*[^.]{0,60}" + re.escape(dobra(ideia)[:18]), dobra(texto)):
            return "ideia aberta virou decisão"
    return None if citados else "sem nomes"


if __name__ == "__main__":
    ficha = {"tarefas": [{"tarefa": "comprar o cimento", "dono": "Caio", "prazo": "dia 12", "prazo_antes": "dia 9"}], "decisoes": ["usar piso de cerâmica"],
             "valores": [{"assunto": "o material", "valor": "23 mil reais"}], "abertas": ["começar pelo telhado"], "pessoas": ["Caio", "Lívia"]}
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
    assert aprovar({**ficha, "tarefas": [{**ficha["tarefas"][0], "prazo": "dia 27"}]}, falas) == "prazo ausente"
    assert aprovar(ficha, falas + [("Caio", "São 99 sacos.")]) == "número a mais"
    assert ler_conversa(conversa + "\n(risos)", ficha["pessoas"]) is None
    prosa = {"titulo": "Compra de material da obra", "resumo": "Caio e Lívia alinharam a compra de material da obra. Caio compra o cimento até o dia 12, e o piso será de cerâmica, com o material em 23 mil reais.", "destaques": "Caio explicou que o prazo inicial não era possível. A ideia de começar pelo telhado ficou para depois, sem definição na conversa."}
    assert aprovar_prosa(ficha, prosa) is None
    assert aprovar_prosa(ficha, {**prosa, "resumo": prosa["resumo"].replace("dia 12", "dia 9")}) is not None
    import random
    print(resumo_padrao(ficha, cronometrar(falas, random.Random(1)), prosa))
