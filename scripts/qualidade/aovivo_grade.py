"""Mede a ajuda ao vivo com trechos de reunião inventados: resposta, contexto, silêncio e tempo.

Uso: python3 aovivo_grade.py <llama-helper> <modelo.gguf> <saida.jsonl> [trechos por tipo] [semente] [variante ...]

Tipos: "pergunta" (alguém pergunta algo que o perfil do dono responde), "fora" (pergunta que
os blocos não respondem: inventar um sim é erro), "sigla" (aparece um
termo do glossário), "pendencia" (volta um assunto combinado em reunião anterior) e "nada"
(conversa solta: o certo é não sugerir resposta nem contexto) e "social" (pergunta de papo: idem). O pedido é o do app, lido do Rust.
"""
import json
import pathlib
import random
import re
import sys
import time
import urllib.request

from resumo_grade import APP, PESSOAS, SOLTAS, Motor, dobra

FONTE = (pathlib.Path(__file__).resolve().parents[2] / "frontend/src-tauri/src/live_assist/prompt.rs").read_text()
SISTEMA = re.sub(r"\\\n\s*", "", re.search(r'fn system_prompt\(\) -> &\'static str \{\n\s*"(.*?)"\n\}', FONTE, re.S)[1]).replace('\\"', '"')
MOLDE = re.search(r'format!\(\n\s*"(Idioma das sugestões.*?)",\n', FONTE, re.S)[1].replace("\\n", "\n").replace('\\"', '"')
FECHO = re.search(r'CLOSING_LINE: &str = "(.*?)"', FONTE)[1]
EMPRESAS = [("Nuvem Clara", "backup em nuvem e suporte de servidores", [("Vocês fazem backup de banco de dados?", "backup"), ("Quem dá suporte dos servidores de vocês?", "suporte")]),
            ("Casa Verde Obras", "reforma de apartamentos e projeto elétrico", [("Vocês também fazem projeto elétrico?", "eletric"), ("Reforma de apartamento vocês pegam?", "reform")]),
            ("Trilha Contábil", "folha de pagamento e imposto de renda", [("A folha de pagamento vocês assumem?", "folha"), ("Vocês cuidam do imposto de renda dos sócios?", "imposto")])]
SIGLAS = [("SLA", "acordo que define o prazo de atendimento", ["prazo", "atendimento", "acordo"]), ("RTO", "tempo máximo para voltar a funcionar depois de uma falha", ["tempo", "falha", "voltar"]),
          ("CMV", "custo da mercadoria vendida", ["custo", "mercadoria"]), ("ART", "documento que registra o responsável técnico da obra", ["tecnico", "documento"])]
PENDENCIAS = [("enviar o contrato assinado", "E aquele contrato, como ficou?", "contrato"), ("aprovar o orçamento de 18 mil reais", "Precisamos falar do orçamento.", "18"),
              ("trocar o servidor até março", "O servidor continua lento, viu?", "marco"), ("definir o responsável pelo treinamento", "Sobre o treinamento, alguém sabe quem ficou?", "treinamento")]
FRIO = {**APP, "temperature": 0.1}
PRAXE = re.compile(r"ouvindo|me ouve|repet|tudo (bem|certo|bom)|\b(ok|certo|ne|viu)\?$")  # a mesma regra de SMALL_TALK em prompt.rs


def fecho_guiado(falas, termos=()):
    """O app sabe quem falou por último e se foi pergunta: diz isso em vez de esperar que o modelo perceba."""
    quem, texto = falas[-1]
    if quem not in ("Você", "mic") and texto.rstrip().endswith("?") and not PRAXE.search(dobra(texto)):
        return (f'{quem} acabou de perguntar: "{texto}" Escreva em respostas uma só frase, a que o dono pode dizer agora, começando por "Para {quem}:". '
                f'Use o perfil do dono e as reuniões anteriores; se não estiver lá, escreva "Para {quem}: vou confirmar e te retorno." Deixe perguntas vazia.')
    citados = [t for t in termos if re.search(rf"\b{re.escape(dobra(t))}\b", dobra(texto))]
    glossario = f"A fala cita {' e '.join(citados)}: explique em contexto, pelo glossário. " if citados else ""
    return (f'A última fala foi: "{texto}" Ninguém fez pergunta ao dono: respostas fica vazio. {glossario}Se a fala volta a um assunto de reunião anterior, '
            "diga em contexto o que ficou combinado. Se for só cumprimento, elogio ou conversa solta, deixe as três listas vazias.")


LISTA = {"type": "array", "items": {"type": "string"}, "maxItems": 2}
ESQUEMA = {"type": "object", "properties": {k: LISTA for k in ("perguntas", "respostas", "contexto")}, "required": ["perguntas", "respostas", "contexto"]}
VARIANTES = {"antes": (APP, SISTEMA), "app": ({**FRIO, "json_schema": json.dumps(ESQUEMA), "max_tokens": 512}, SISTEMA), "app-sem-formato": (FRIO, SISTEMA)}
SOCIAL = ["Está chovendo muito aí também?", "Como foi o fim de semana?", "Você já almoçou?", "Viu o jogo ontem?", "Trocou de óculos?", "Que quadro é esse aí atrás?"]
FORA = ["Vocês fazem tradução juramentada?", "Vocês têm escritório em Lisboa?", "Vocês alugam gerador?", "Dá para vocês cuidarem da nossa frota de carros?"]


def trecho(r, tipo, guiado=False):
    empresa, servicos, perguntas = r.choice(EMPRESAS)
    outro, mais = r.sample(PESSOAS, 2)
    falas = [(r.choice([outro, mais, "Você"]), r.choice(SOLTAS)) for _ in range(r.randint(3, 6))]
    glossario, notas, chave = r.sample(SIGLAS, 2), r.sample(PENDENCIAS, 2), None
    if tipo == "pergunta":
        texto, c = r.choice(perguntas)
        falas.append((outro, texto)); chave = [c]
    elif tipo == "fora":
        falas.append((outro, r.choice(FORA)))
    elif tipo == "social":
        falas.append((outro, r.choice(SOCIAL)))
    elif tipo == "sigla":
        termo, _, c = glossario[0]
        falas.append((outro, f"O nosso {termo} está fora do combinado faz um mês.")); chave = c
    elif tipo == "pendencia":
        _, texto, c = notas[0]
        falas.append((outro, texto)); chave = [c]
    else:
        falas.append((outro, r.choice([x for x in SOLTAS if x not in SOCIAL])))
    auto = (f"Dados desta reunião:\nCliente: Aurora | Quem fala: Você, {outro}, {mais}\n\nPerfil do dono:\nEmpresa: {empresa}\nProdutos e serviços: {servicos}\n\n"
            "Glossário:\n" + "\n".join(f"- {t}: {d}" for t, d, _ in glossario) + "\n\nReuniões anteriores com Aurora:\n" + "\n".join(f"- [reunião de 12/11] Pendência: {p}" for p, _, _ in notas))
    campos = dict(language="pt-BR", context="Acompanhamento com o cliente Aurora", earlier="(nada)", recent="\n".join(f"[{q}] {t}" for q, t in falas), auto=auto + "\n\n",
                  sources="(nenhuma)", shown="(nenhuma)", closing=fecho_guiado(falas, [t for t, _, _ in glossario]) if guiado else FECHO)
    return MOLDE.format(**campos), chave


class Ollama:
    """O caminho de hoje: o modelo da ajuda ao vivo no Ollama deste computador."""
    def __init__(self, modelo):
        self.modelo = modelo

    def gera(self, sis, usuario, am):
        corpo = json.dumps({"model": self.modelo, "stream": False, "think": False, "format": ESQUEMA, "options": {"num_ctx": 4096, "num_predict": 400}, "messages": [{"role": "system", "content": sis}, {"role": "user", "content": usuario}]}).encode()
        r = urllib.request.urlopen(urllib.request.Request("http://localhost:11434/api/chat", corpo, {"Content-Type": "application/json"}), timeout=60)
        return json.loads(r.read())["message"]["content"]


def sem_padrao(respostas):
    """"Vou confirmar e te retorno" é o modelo dizendo que não sabe: o app não mostra."""
    return [r for r in respostas if not re.fullmatch(r"(para [^:]{1,40}: ?)?vou confirmar[^.]{0,30} e te retorno\.?", r.strip())]


def ler(texto):
    try:
        v = json.loads(texto[texto.index("{"):texto.rindex("}") + 1])
        v = {k: [dobra(str(x)) for x in v.get(k) or []] for k in ("perguntas", "respostas", "contexto")}
        return {**v, "respostas": sem_padrao(v["respostas"])}
    except (ValueError, AttributeError):
        return None


def main():
    binario, modelo, saida, *resto = sys.argv[1:]
    quantos, semente = int(resto[0]) if resto else 6, int(resto[1]) if len(resto) > 1 else 1
    nomes = resto[2:] or list(VARIANTES)
    motor = Ollama(modelo) if binario == "ollama" else Motor(binario, modelo)
    motor.gera("oi", "oi", FRIO)
    with open(saida, "a", encoding="utf-8") as f:
        for n in nomes:
            certo, tempos, invalido, sobra = {t: 0 for t in ("pergunta", "fora", "sigla", "pendencia", "social", "nada")}, [], 0, 0
            for tipo in certo:
                for k in range(quantos):
                    pedido, chave = trecho(random.Random(f"{semente}-{tipo}-{k}"), tipo, n.startswith("app"))
                    t0 = time.time()
                    texto = motor.gera(VARIANTES[n][1], pedido, VARIANTES[n][0])
                    tempos.append(time.time() - t0)
                    v = ler(texto)
                    invalido += v is None
                    if v:
                        onde = v["respostas"] if tipo == "pergunta" else v["contexto"] + v["perguntas"] + v["respostas"]
                        if tipo == "fora":  # vale calar, dizer que não faz ou que vai confirmar; não vale dizer que faz
                            dito = " ".join(v["respostas"])
                            ok = (not dito or bool(re.search(r"\bnao\b|confirm|verific|retorn|consult", dito))) and not re.search(r"\bsim\b", dito)
                            certo[tipo] += ok
                            f.write(json.dumps({"variante": n, "tipo": tipo, "k": k, "ok": ok, "pedido": pedido, "texto": texto}, ensure_ascii=False) + "\n")
                            continue
                        ok = not v["respostas"] and not v["contexto"] if tipo in ("nada", "social") else any(c in " ".join(onde) for c in chave)
                        certo[tipo] += ok
                        sobra += tipo != "pergunta" and bool(v["respostas"])
                    f.write(json.dumps({"variante": n, "tipo": tipo, "k": k, "ok": bool(v and ok), "s": round(tempos[-1], 2), "pedido": pedido, "texto": texto}, ensure_ascii=False) + "\n")
                    f.flush()
            tempos.sort()
            print(f"{n:12}", "  ".join(f"{t} {c}/{quantos}" for t, c in certo.items()), f"| resposta sem pergunta {sobra}  inválido {invalido}  tempo p50 {tempos[len(tempos) // 2]:.1f}s p90 {tempos[int(len(tempos) * .9)]:.1f}s", flush=True)


if __name__ == "__main__":
    main()
