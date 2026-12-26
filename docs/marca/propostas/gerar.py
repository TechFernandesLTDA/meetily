"""Desenha as três direções de identidade (dezembro de 2026): SVG do ícone e do glifo, e as pranchas do quadro.

Uso: python3 docs/marca/propostas/gerar.py [pasta]   (sem pasta, só os SVG, aqui ao lado)
"""
import sys
import json,pathlib,datetime
AQUI=pathlib.Path(__file__).parent
BASE=pathlib.Path(sys.argv[1]) if len(sys.argv)>1 else None
P=BASE/'project' if BASE else None
SYS="system-ui,-apple-system,'Segoe UI',sans-serif"
# Símbolos em grade 100x100. c1 = traço principal, c2 = destaque, c3 = apoio.
def simA(c1,c2,c3=None):
    return (f'<path d="M50 49a11.5 11.5 0 0 1 23 0V71" fill="none" stroke="{c2}" stroke-width="13" stroke-linecap="round"></path>'
            f'<path d="M27 71V42a11.5 11.5 0 0 1 23 0V71" fill="none" stroke="{c1}" stroke-width="13" stroke-linecap="round"></path>')
def simB(c1,c2=None,c3=None):
    r=lambda x,y,h:f'<rect x="{x}" y="{y}" width="9.5" height="{h}" rx="4.75" fill="{c1}"></rect>'
    return r(20.25,25,50)+r(32.75,29,22)+r(45.25,41,22)+r(57.75,29,22)+r(70.25,25,50)
def simC(c1,c2,c3):
    return (f'<rect x="35" y="19" width="30" height="13" rx="6.5" fill="{c1}"></rect><rect x="35" y="68" width="30" height="13" rx="6.5" fill="{c1}"></rect>'
            f'<rect x="19" y="35" width="13" height="30" rx="6.5" fill="{c1}"></rect><circle cx="74.5" cy="50" r="9.5" fill="{c2}"></circle>'
            f'<rect x="39" y="39" width="22" height="22" rx="6" fill="{c3}"></rect>')
D={
'A':dict(nome='Duas vozes',arq='DuasVozes',sim=simA,tile='#185B62',c=('#FFFFFF','#FFB08F','#FFFFFF'),campo='#185B62',sobre='#FFFFFF',
  fonte='Figtree',gf='Figtree:wght@400;600;800',peso=800,esp='-0.025em',larg='normal',
  ideia='O m são duas vozes: a sua e a de quem participa. A mesma dupla de cores separa as falas na transcrição.',
  pal=[('Petróleo','#185B62','#FFFFFF'),('Pêssego','#FFB08F','#1E1D1B'),('Papel','#FBFAF8','#1E1D1B'),('Tinta','#1E1D1B','#FFFFFF')],
  L=dict(bg='#FBFAF8',side='#F3F1EC',card='#FFFFFF',ink='#1E1D1B',mut='#645F58',line='#E2DED7',btn='#185B62',bt='#FFFFFF',ac='#185B62',soft='#E2EEEF',voc='#FFD9C9',vt='#6B2B12',par='#DDEBEC',pt='#124A50',mk='#FFE3D7'),
  K=dict(bg='#1C1D1C',side='#141515',card='#252726',ink='#ECEAE5',mut='#ADA89F',line='#343634',btn='#26747C',bt='#FFFFFF',ac='#86CDD4',soft='#1D3336',voc='#5A2F1F',vt='#FFC9B1',par='#1D3B3F',pt='#A5DCE1',mk='#5A2F1F')),
'B':dict(nome='Marca-texto',arq='MarcaTexto',sim=simB,tile='#FFD92E',c=('#151512','#151512',None),campo='#FFD92E',sobre='#151512',
  fonte='Archivo',gf='Archivo:wdth,wght@112,400;112,700;112,850',peso=850,esp='-0.02em',larg='112%',
  ideia='As barras do som desenham um M. O amarelo faz o que o marca-texto faz no papel: destaca só o que importa na reunião.',
  pal=[('Marca-texto','#FFD92E','#151512'),('Tinta','#151512','#FFFFFF'),('Branco','#FFFFFF','#151512'),('Grafite','#62625A','#FFFFFF')],
  L=dict(bg='#FFFFFF',side='#F4F4F0',card='#FFFFFF',ink='#151512',mut='#62625A',line='#E1E1DA',btn='#151512',bt='#FFFFFF',ac='#151512',soft='#FFF4B8',voc='#151512',vt='#FFFFFF',par='#E9E9E3',pt='#33332E',mk='#FFE465'),
  K=dict(bg='#181815',side='#10100E',card='#21211D',ink='#F1F1EA',mut='#ABABA0',line='#34342E',btn='#FFD92E',bt='#151512',ac='#FFD92E',soft='#38320F',voc='#FFD92E',vt='#151512',par='#34342E',pt='#DDDDD3',mk='#5C500A')),
'C':dict(nome='Mesa',arq='Mesa',sim=simC,borda='<rect x="1.5" y="1.5" width="97" height="97" rx="21" fill="none" stroke="#3A4F73" stroke-width="3"></rect>',tile='#0A1628',c=('#FFFFFF','#12A98E','#3B82E6'),campo='#0A1628',sobre='#FFFFFF',
  fonte='Sora',gf='Sora:wght@400;600;700',peso=700,esp='-0.03em',larg='normal',
  ideia='Uma mesa vista de cima, com quem está falando em turquesa. Usa as cores e o nó redondo da Tech Fernandes.',
  pal=[('Marinho','#0A1628','#FFFFFF'),('Azul','#1C64C8','#FFFFFF'),('Turquesa','#12A98E','#0A1628'),('Neutro','#E8EDF5','#0A1628')],
  L=dict(bg='#FFFFFF',side='#EEF2F8',card='#FFFFFF',ink='#0A1628',mut='#51607A',line='#D8E0EC',btn='#1C64C8',bt='#FFFFFF',ac='#1C64C8',soft='#E4EEFC',voc='#CFF1EA',vt='#07594A',par='#E4EEFC',pt='#174F9C',mk='#CFF1EA'),
  K=dict(bg='#0E1B30',side='#0A1628',card='#16263F',ink='#E8EDF5',mut='#A3B1C8',line='#273853',btn='#2368C9',bt='#FFFFFF',ac='#8FBAF6',soft='#17335C',voc='#0E4A43',vt='#8FE6D5',par='#17335C',pt='#B3D0F9',mk='#0E4A43')),
}
def svg(inner,px,extra=''):
    return f'<svg viewBox="0 0 100 100" width="{px}" height="{px}" style="display:block;flex:none{extra}" aria-hidden="true">{inner}</svg>'
def tile(d,px):
    return svg(f'<rect x="0" y="0" width="100" height="100" rx="22.5" fill="{d["tile"]}"></rect>'+(d.get('borda') or '')+d['sim'](*d['c']),px)
def mono(d,px,cor): return svg(f'<g transform="translate(50 50) scale(1.45) translate(-50 {-50})">'+d['sim'](cor,cor,cor)+'</g>',px)
def pagina(titulo,corpo,w,h,fontes):
    links=''.join(f'<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family={f}&display=swap">' for f in fontes)
    return f'''<!doctype html>
<html lang="pt-BR">
<head>
<meta charset="utf-8">
<title>{titulo}</title>
<script src="./support.js"></script>
</head>
<body>
<x-dc>
<helmet>
{links}
<style>
body{{margin:0}}
a{{color:#185B62}}a:hover{{color:#0f3f44}}
</style>
</helmet>
{corpo}
</x-dc>
<script type="text/x-dc" data-dc-script data-props='{{"$preview":{{"width":{w},"height":{h}}}}}'>
class Component extends DCLogic {{
  renderVals() {{ return {{}}; }}
}}
</script>
</body>
</html>
'''
def nome(d,px,cor): return f'<span style="font-family:{d["fonte"]},{SYS.replace(chr(34),"")};font-weight:{d["peso"]};font-stretch:{d["larg"]};letter-spacing:{d["esp"]};font-size:{px}px;line-height:1.05;color:{cor}">Meetily Live Plus</span>'

def comparar():
    def col(titulo,sub,t,m):
        dock=lambda bg,b:f'<div style="display:flex;align-items:center;justify-content:center;gap:18px;height:96px;background:{bg};border-radius:20px">{t(64)}{t(32)}{t(16)}</div>'
        barra=lambda bg,c:f'<div style="display:flex;align-items:center;justify-content:center;height:36px;flex:1;background:{bg};border-radius:8px">{m(18,c)}</div>'
        return f'''<div style="display:flex;flex-direction:column;gap:18px">
<div style="display:flex;justify-content:center;padding:8px 0 10px">{t(200)}</div>
<div style="display:flex;flex-direction:column;gap:2px;min-height:52px"><h2 style="margin:0;font-size:22px;line-height:1.2;font-weight:700">{titulo}</h2><span style="font-size:15px;color:#55555c">{sub}</span></div>
{dock('#EDEDF0','')}{dock('#1D1D20','')}
<div style="display:flex;gap:10px">{barra('#E4E9F2','#111')}{barra('#26282D','#fff')}</div>
</div>'''
    img=lambda px:f'<div style="width:{px}px;height:{px}px;overflow:hidden;border-radius:{px*.225:.1f}px;flex:none"><img src="/_blob/ICONE_ATUAL" alt="" style="width:{px*1.2427:.1f}px;height:{px*1.2427:.1f}px;margin:{-px*.1214:.1f}px;display:block"></div>'
    from textwrap import dedent
    mic=lambda px,c:svg(f'<rect x="35" y="8" width="30" height="52" rx="15" fill="{c}"></rect><path d="M21 46a29 29 0 0 0 58 0M50 75V91M34 91H66" fill="none" stroke="{c}" stroke-width="8" stroke-linecap="round"></path>',px)
    cols=col('Ícone atual','Fica guardado no histórico',img,mic)
    for k,s in (('A','Petróleo e pêssego'),('B','Amarelo e tinta'),('C','Cores da Tech Fernandes')):
        d=D[k]; cols+=col(f'{k}. {d["nome"]}',s,lambda px,d=d:tile(d,px),lambda px,c,d=d:mono(d,px,c))
    return f'''<div style="width:1280px;height:760px;box-sizing:border-box;padding:52px 56px;background:#ffffff;color:#141417;font-family:{SYS};display:flex;flex-direction:column;gap:30px">
<h1 style="margin:0;font-size:38px;line-height:1.1;font-weight:700;letter-spacing:-0.02em">Os quatro ícones nos mesmos lugares</h1>
<div style="display:grid;grid-template-columns:repeat(4, minmax(0, 1fr));gap:32px">{cols}</div>
<p style="margin:0;font-size:15px;line-height:1.5;color:#55555c">De cima para baixo: tamanho grande, Dock e barra de tarefas em 64, 32 e 16 px (claro e escuro) e barra de menus em 18 px.</p>
</div>'''

def identidade(k):
    d=D[k]; s=d['sobre']
    pal=''.join(f'<div style="flex:1;background:{c};color:{t};padding:14px 16px;height:104px;box-sizing:border-box;display:flex;flex-direction:column;justify-content:flex-end;gap:2px"><span style="font-size:15px;font-weight:600">{n}</span><span style="font-size:14px">{c}</span></div>' for n,c,t in d['pal'])
    return f'''<div style="width:1280px;height:720px;box-sizing:border-box;display:grid;grid-template-columns:560px 720px;background:#ffffff;color:#141417;font-family:{SYS}">
<div style="background:{d['campo']};color:{s};padding:56px;display:flex;flex-direction:column;justify-content:space-between;overflow:hidden">
<div style="display:flex;margin:-10px 0 0 -46px">{svg(d['sim'](*d['c']),430)}</div>
<h1 style="margin:0">{nome(d,46,s)}</h1>
</div>
<div style="padding:52px 56px;display:flex;flex-direction:column;justify-content:space-between;gap:26px">
<div style="display:flex;flex-direction:column;gap:10px"><h2 style="margin:0;font-family:{d['fonte']},sans-serif;font-stretch:{d['larg']};font-weight:{d['peso']};letter-spacing:{d['esp']};font-size:34px;line-height:1.1">{k}. {d['nome']}</h2>
<p style="margin:0;font-size:18px;line-height:1.5;max-width:560px">{d['ideia']}</p></div>
<div style="display:flex;border-radius:14px;overflow:hidden;box-shadow:inset 0 0 0 1px #0000001f;border:1px solid #dcdce0">{pal}</div>
<div style="display:grid;grid-template-columns:repeat(2, minmax(0, 1fr));gap:28px">
<div style="display:flex;flex-direction:column;gap:8px"><span style="font-family:{d['fonte']},sans-serif;font-stretch:{d['larg']};font-weight:{d['peso']};letter-spacing:{d['esp']};font-size:30px;line-height:1.15">Decisões e tarefas prontas</span><span style="font-size:15px;color:#55555c">{d['fonte']}: nome, títulos e site</span></div>
<div style="display:flex;flex-direction:column;gap:8px"><span style="font-size:18px;line-height:1.45">Ana revisa o contrato até sexta e envia para a equipe.</span><span style="font-size:15px;color:#55555c">Fonte do sistema: interface do app</span></div>
</div>
<div style="display:flex;align-items:flex-end;gap:26px">{tile(d,96)}{tile(d,48)}{tile(d,32)}{tile(d,16)}<div style="display:flex;gap:10px;margin-left:auto"><div style="background:#E4E9F2;border-radius:8px;padding:9px 16px">{mono(d,18,'#111')}</div><div style="background:#26282D;border-radius:8px;padding:9px 16px">{mono(d,18,'#fff')}</div></div></div>
</div>
</div>'''

I=dict(lista='M4 6h16M4 12h16M4 18h10',cal='M5 6h14v13H5zM5 10h14M9 3v4M15 3v4',ok='M5 12l4 4 10-10',gente='M9 11a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM3 20c0-4 3-6 6-6s6 2 6 6M16 5a3 3 0 0 1 0 6M18 14c2 1 3 3 3 6',busca='M11 18a7 7 0 1 0 0-14 7 7 0 0 0 0 14zM16 16l5 5')
def ic(n,c,px=17): return f'<svg viewBox="0 0 24 24" width="{px}" height="{px}" style="flex:none;display:block" aria-hidden="true"><path d="{I[n]}" fill="none" stroke="{c}" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"></path></svg>'
def tela(k,modo):
    d=D[k]; t=d[modo]; rec='#D92626' if modo=='L' else '#F0605C'
    tit=f"font-family:{d['fonte']},sans-serif;font-stretch:{d['larg']};font-weight:{d['peso']};letter-spacing:{d['esp']}"
    nav=''.join(f'<div style="display:flex;align-items:center;gap:10px;height:32px;padding:0 10px;border-radius:7px;font-size:14px;{"background:"+t["soft"]+";color:"+t["ac"]+";font-weight:600" if i==0 else "color:"+t["ink"]}">{ic(n,t["ac"] if i==0 else t["mut"])}{r}</div>' for i,(n,r) in enumerate((('lista','Reuniões'),('cal','Agenda'),('ok','Tarefas'),('gente','Clientes'))))
    conv=''.join(f'<div style="display:flex;flex-direction:column;gap:1px;padding:7px 10px"><span style="font-size:14px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis">{a}</span><span style="font-size:12.5px;color:{t["mut"]}">{b}</span></div>' for a,b in (('Revisão do orçamento','Ontem, 42 min'),('Entrevista com clientes','Terça, 31 min'),('Alinhamento semanal','Segunda, 25 min')))
    mk=lambda x:f'<strong style="font-weight:650">{x}</strong>' if k!='B' else f'<span style="background:{t["mk"]};border-radius:3px;padding:1px 4px;margin:0 -1px">{x}</span>'
    falas=(('p','12:06','A gente consegue abrir o cadastro ainda em janeiro?'),
           ('v','12:14',f'Consegue, se o contrato sair até sexta. {mk("Fechamos o lançamento em 19 de janeiro")}.'),
           ('p','12:31',f'Combinado. A Ana revisa o contrato e {mk("o orçamento fica em R$\u00a018\u00a0mil")}.'),
           ('p','12:44','E quem fala com o fornecedor sobre o prazo da entrega?'),
           ('v','12:52','Eu falo hoje à tarde e aviso no grupo.'),
           ('p','12:58','Perfeito. Então a divulgação começa na segunda, dia 11.'))
    tr=''.join(f'<div style="display:grid;grid-template-columns:108px minmax(0, 1fr) 44px;gap:14px;align-items:start"><span style="justify-self:start;font-size:13px;font-weight:600;padding:3px 9px;border-radius:99px;background:{t["voc" if q=="v" else "par"]};color:{t["vt" if q=="v" else "pt"]}">{"Você" if q=="v" else "Participantes"}</span><p style="margin:0;font-size:16px;line-height:1.55">{x}</p><span style="font-size:12.5px;line-height:1.9;color:{t["mut"]};text-align:right">{h}</span></div>' for q,h,x in falas)
    card=lambda a,b,x='':f'<div style="background:{t["card"]};border:1px solid {t["line"]};border-radius:11px;padding:13px 14px;display:flex;flex-direction:column;gap:6px"><span style="font-size:13px;font-weight:600;color:{t["ac"]}">{a}</span><span style="font-size:14.5px;line-height:1.45">{b}</span>{x}</div>'
    dots=''.join(f'<span style="width:12px;height:12px;border-radius:50%;background:{c}"></span>' for c in ('#FF5F57','#FEBC2E','#28C840'))
    onda=''.join(f'<span style="width:3px;height:{h}px;border-radius:2px;background:{rec}"></span>' for h in (8,16,11,20,13,7))
    return f'''<div style="width:1280px;height:800px;box-sizing:border-box;display:grid;grid-template-columns:232px minmax(0, 1fr) 316px;background:{t['bg']};color:{t['ink']};font-family:{SYS}">
<div style="background:{t['side']};border-right:1px solid {t['line']};padding:16px 12px;display:flex;flex-direction:column;gap:16px">
<div style="display:flex;gap:8px;padding:0 6px">{dots}</div>
<div style="display:flex;align-items:center;gap:9px;padding:2px 6px">{tile(d,26)}<span style="{tit};font-size:16px;white-space:nowrap">Meetily Live Plus</span></div>
<button type="button" style="height:36px;border:0;border-radius:9px;background:{t['btn']};color:{t['bt']};font:600 14px {SYS}">Nova reunião</button>
<div style="display:flex;flex-direction:column;gap:2px">{nav}</div>
<div style="display:flex;flex-direction:column;gap:2px"><span style="font-size:12.5px;color:{t['mut']};padding:4px 10px">Reuniões anteriores</span>{conv}</div>
</div>
<div style="display:flex;flex-direction:column;padding:26px 36px 24px">
<div style="display:flex;align-items:center;justify-content:space-between;gap:16px"><h1 style="margin:0;{tit};font-size:26px;line-height:1.2">Lançamento de janeiro</h1>
<span style="display:flex;align-items:center;gap:8px;font-size:14px;font-weight:600;white-space:nowrap"><span style="width:9px;height:9px;border-radius:50%;background:{rec}"></span>Gravando 13:04</span></div>
<div style="display:flex;flex-direction:column;gap:22px;margin-top:34px">{tr}</div>
<div style="display:flex;align-items:center;gap:9px;margin-top:26px;font-size:14px;color:{t['mut']}"><span style="width:8px;height:8px;border-radius:50%;background:{t['ac']}"></span>Ouvindo…</div>
<div style="margin-top:auto;display:flex;justify-content:center"><div style="display:flex;align-items:center;gap:14px;background:{t['card']};border:1px solid {t['line']};border-radius:99px;padding:8px 18px 8px 8px;box-shadow:0 6px 20px #0000001a">
<button type="button" style="height:44px;padding:0 20px;border-radius:99px;border:1px solid {t['line']};background:{t['card']};color:{t['ink']};font:600 14px {SYS}">Pausar</button>
<button type="button" style="height:44px;padding:0 20px;border-radius:99px;border:0;background:#C81E1E;color:#ffffff;font:600 14px {SYS}">Parar</button>
<div style="display:flex;align-items:center;gap:3px">{onda}</div></div></div>
</div>
<div style="border-left:1px solid {t['line']};background:{t['side']};padding:26px 18px;display:flex;flex-direction:column;gap:13px">
<div style="display:flex;align-items:center;justify-content:space-between"><h2 style="margin:0;{tit};font-size:18px">Ajuda ao vivo</h2></div>
<button type="button" style="height:40px;border-radius:9px;border:1px solid {t['line']};background:{t['card']};color:{t['ink']};font:600 14px {SYS}">O que eu perdi?</button>
{card('Pergunta para você','Quem fala com o fornecedor sobre o prazo da entrega?')}
{card('Decisão','Lançamento em 19 de janeiro')}
{card('Tarefa','Ana revisa o contrato até sexta')}
{card('Alerta',f'Orçamento de R$\u00a018\u00a0mil. Na reunião anterior eram {mk("R$\u00a015\u00a0mil")}.')}
<span style="margin-top:auto;font-size:12.5px;color:{t['mut']}">Reunião de exemplo</span>
</div>
</div>'''
if __name__=='__main__':
    x=lambda t:t.replace('<svg ','<svg xmlns="http://www.w3.org/2000/svg" ',1).replace(' style="display:block;flex:none" aria-hidden="true"','')+'\n'
    for d in D.values():
        (AQUI/f"{d['arq']}-icone.svg").write_text(x(tile(d,1024)))
        (AQUI/f"{d['arq']}-barra-de-menus.svg").write_text(x(mono(d,36,'#000000')))
    if not BASE: raise SystemExit
    P.mkdir(parents=True,exist_ok=True)
    blob=(BASE/'blob.txt'); b=blob.read_text().strip() if blob.exists() else 'ICONE_ATUAL'
    todas=[d['gf'] for d in D.values()]
    f={'Main.dc.html':('Comparação dos ícones',comparar().replace('ICONE_ATUAL',b),1280,760,[])}
    boards={'Main.dc.html':dict(x=0,y=0,w=1280,h=760,title='Comparação dos ícones')}
    y=760+120
    for k,d in D.items():
        for i,(suf,tt,corpo,h) in enumerate((('','identidade',identidade(k),720),('Claro','tela clara',tela(k,'L'),800),('Escuro','tela escura',tela(k,'K'),800))):
            n=f"{d['arq']}{suf}.dc.html"; f[n]=(f"{k}. {d['nome']}, {tt}",corpo,1280,h,[d['gf']])
            boards[n]=dict(x=i*1360,y=y,w=1280,h=h,title=f[n][0])
        y+=920
    for n,(tt,c,w,h,fo) in f.items(): (P/n).write_text(pagina(tt,c,w,h,fo))
    (P/'canvas.json').write_text(json.dumps(dict(v=3,createdOnFiles=dict(v=1,at=datetime.datetime.now(datetime.timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ')),title='Meetily Live Plus: três direções',launch=dict(view='canvas'),pages=[],boards=boards,order=list(boards),notes={},designSystems=[]),ensure_ascii=False,indent=1))
    # prévia local e contraste
    prev=BASE/'previa'; prev.mkdir(exist_ok=True)
    for n,(tt,c,w,h,fo) in f.items():
        l=''.join(f'<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family={x}&display=block">' for x in fo)
        (prev/n.replace('.dc.html','.html')).write_text(f'<meta charset=utf-8>{l}<style>body{{margin:0}}</style>'+c.replace('/_blob/'+b,'atual.png'))
    lum=lambda x:sum(w*((v/12.92) if v<=.03928 else ((v+.055)/1.055)**2.4) for w,v in zip((.2126,.7152,.0722),(int(x[i:i+2],16)/255 for i in (1,3,5))))
    cr=lambda a,b:(max(lum(a),lum(b))+.05)/(min(lum(a),lum(b))+.05)
    for k,d in D.items():
        for m in 'LK':
            t=d[m]; pares=dict(texto=('ink','bg'),apoio_lateral=('mut','side'),apoio=('mut','bg'),botao=('bt','btn'),acento=('ac','card'),nav=('ac','soft'),voce=('vt','voc'),part=('pt','par'),marca=('ink','mk'))
            r={n:round(cr(t[a],t[b]),1) for n,(a,b) in pares.items()}; print(k,m,'mín',min(r.values()),r if min(r.values())<4.5 else '')
        print(k,'ícone',[round(cr(d['tile'],x),1) for x in d['c'] if x],'paleta',[round(cr(c,t),1) for _,c,t in d['pal']])
