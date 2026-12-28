"""Fichas de fatos para as reuniões sintéticas do treino Tech Fernandes.

A ficha vem antes da conversa: um modelo grande escreve o diálogo a partir dela, e o
gabarito do resumo sai da própria ficha. Por isso cada tarefa, prazo e valor do gabarito
é verdade por construção.

Treino e prova não dividem assunto, nomes nem clientes. Nenhuma reunião real entra aqui.
"""
import random

AREAS = {
    "treino": {
        "software": (["corrigir a tela de login", "publicar a versão nova do aplicativo", "documentar a integração", "abrir o chamado do servidor", "revisar os testes automáticos", "migrar o banco de homologação"],
                     ["adiar o lançamento em duas semanas", "manter o servidor atual por mais um ano", "não aceitar pedidos novos até a entrega", "contratar mais um desenvolvedor"], ["a licença anual", "o custo da nuvem", "a multa por atraso"]),
        "vendas": (["enviar a proposta revisada", "ligar para o comprador", "fechar o contrato de suporte", "montar a tabela de preços", "marcar a visita ao cliente", "atualizar o funil de vendas"],
                   ["dar dez por cento de desconto só no plano anual", "não baixar o preço", "abrir uma filial em Curitiba", "oferecer teste de trinta dias"], ["a proposta", "a comissão", "o desconto"]),
        "marketing": (["aprovar as fotos da campanha", "escrever o texto do site", "contratar o fotógrafo", "programar as postagens", "medir o resultado dos anúncios", "revisar a marca nas embalagens"],
                      ["trocar a agência de anúncios", "cortar a verba de rádio", "lançar a campanha depois do carnaval", "patrocinar a corrida da cidade"], ["a verba da campanha", "o cachê", "o custo por clique"]),
        "recursos humanos": (["publicar a vaga de analista", "revisar a política de férias", "preparar a integração dos novos", "fechar a folha de pagamento", "aplicar a pesquisa de clima", "renovar o plano de saúde"],
                             ["manter o trabalho híbrido", "congelar contratações até julho", "pagar o bônus em duas parcelas", "mudar o plano de saúde"], ["o vale-refeição", "o bônus", "o reajuste do plano"]),
        "obra": (["comprar o cimento", "chamar o eletricista", "pedir a licença na prefeitura", "medir o segundo andar", "trocar o encanamento", "contratar a pintura"],
                 ["começar pelo telhado", "parar a obra na semana do feriado", "usar piso de cerâmica", "refazer a parte elétrica toda"], ["o orçamento da obra", "a mão de obra", "o material"]),
        "escola": (["montar o calendário de provas", "avisar as famílias", "reservar o auditório", "comprar os livros", "organizar a feira de ciências", "revisar as notas"],
                   ["adiar a prova de matemática", "abrir uma turma nova à tarde", "manter o uniforme atual", "liberar o uso do celular no recreio"], ["a mensalidade", "o custo do passeio", "o material didático"]),
    },
    "prova": {
        "clínica": (["confirmar os pacientes da semana", "renovar o alvará", "calibrar os aparelhos", "treinar a recepção", "digitalizar os prontuários", "comprar luvas e máscaras"],
                    ["atender também aos sábados", "deixar de aceitar um dos convênios", "trocar o sistema de agenda", "abrir uma sala de espera infantil"], ["o repasse do convênio", "a manutenção do raio-x", "o aluguel da sala"]),
        "transporte": (["trocar os pneus do caminhão", "renovar o seguro da frota", "redesenhar a rota do litoral", "contratar dois motoristas", "negociar o preço do diesel", "instalar os rastreadores"],
                       ["terceirizar as entregas do interior", "vender os dois caminhões antigos", "parar de entregar aos domingos", "cobrar taxa de reentrega"], ["o frete", "o seguro", "o pedágio do mês"]),
        "restaurante": (["trocar o fornecedor de carnes", "imprimir o cardápio novo", "consertar a câmara fria", "treinar os garçons", "fechar o cardápio do casamento", "regularizar os bombeiros"],
                        ["fechar às segundas", "tirar a pizza do cardápio", "abrir para o café da manhã", "aceitar reserva só pelo telefone"], ["o tíquete médio", "a conta de gás", "o conserto do forno"]),
    },
}
NOMES = {
    "treino": ["Marina", "Otávio", "Beatriz", "Caio", "Helena", "Rafael", "Lívia", "Tomás", "Priscila", "Igor", "Sandra", "Wagner", "Débora", "Fábio", "Natália", "Júlio", "Renata", "Cláudio", "Aline", "Murilo"],
    "prova": ["Teresa", "Henrique", "Vanessa", "Eduardo", "Cecília", "Samuel", "Regina", "Vinícius", "Antônio", "Bruna"],
}
CLIENTES = {
    "treino": ["Aurora", "Boreal", "Solaris", "Vértice", "Casa Lima", "Grupo Nova Era", "Tecnomar", "Padaria Real", "Kronos", "Ypê Azul"],
    "prova": ["Santa Clara", "Rodolog", "Bistrô 42", "Via Norte", "Kappa"],
}
PRAZOS = ["segunda-feira", "terça-feira", "quarta-feira", "quinta-feira", "sexta-feira", "amanhã", "o fim do mês", "a semana que vem"] + [f"dia {d}" for d in range(2, 31)]


def ficha(parte, semente):
    r = random.Random(f"{parte}-{semente}")
    area = r.choice(sorted(AREAS[parte]))
    tarefas, decisoes, valores = AREAS[parte][area]
    gente = r.sample(NOMES[parte], r.randint(2, 5))
    f = {"id": f"{parte}-{semente:05}", "area": area, "pessoas": gente, "cliente": r.choice(CLIENTES[parte]), "tarefas": [], "decisoes": [], "valores": [], "abertas": []}
    for t in r.sample(tarefas, r.randint(0 if r.random() < 0.1 else 1, 5)):
        prazo = r.choice(PRAZOS)
        # Uma parte tem correção no meio da fala, outra não tem prazo, outra não tem dono.
        caso = r.random()
        item = {"tarefa": t, "dono": r.choice(gente), "prazo": prazo, "prazo_antes": None}
        if caso < 0.25:
            item["prazo_antes"] = r.choice([p for p in PRAZOS if p != prazo])
        elif caso < 0.37:
            item["prazo"] = None
        elif caso < 0.45:
            item["dono"] = None
        f["tarefas"].append(item)
    escolhidas = r.sample(decisoes, min(len(decisoes), r.randint(0, 3)))
    f["decisoes"] = escolhidas
    # Ideia discutida e não decidida: não pode virar decisão no resumo.
    sobra = [d for d in decisoes if d not in escolhidas]
    if sobra and r.random() < 0.4:
        f["abertas"] = [r.choice(sobra)]
    for v in r.sample(valores, r.randint(0, 2)):
        f["valores"].append({"assunto": v, "valor": r.choice([f"{r.randint(2, 98)} mil reais", f"{r.randint(120, 980)} reais", f"{r.randint(3, 40)} por cento", f"{r.randint(11, 95)} mil e quinhentos reais"])})
    return f
