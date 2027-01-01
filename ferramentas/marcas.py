"""Faz `banco/catalogo/marcas.tsv` e `banco/catalogo/substancias.tsv`: o que cada marca leva, e em que folha sai.

    python3 -I ferramentas/marcas.py DADOS_ABERTOS_MEDICAMENTOS.csv

O arquivo sai de https://dados.anvisa.gov.br/dados/DADOS_ABERTOS_MEDICAMENTOS.csv: todo medicamento registrado, com o
nome de venda e o princípio ativo. As listas daqui debaixo são cópia das normas, e `MARCAS-ORIGEM.md` diz quais. Mudou a
norma, muda a lista e roda de novo.

Marca com mais de uma composição fica com a dos registros ativos. Se ainda houver mais de uma, vale a soma delas: na
dúvida, avisa a mais, nunca a menos.
"""
import collections
import csv
import importlib.util
import pathlib
import re
import sys

AQUI = pathlib.Path(__file__).parent
CATALOGO = AQUI.parent / 'banco/catalogo'
_spec = importlib.util.spec_from_file_location('anvisa', AQUI / 'anvisa.py')
anvisa = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(anvisa)

# Portaria 344/1998, Anexo I, na RDC 1.052/2026 (atualização 102). `adendo` é a substância que a norma manda sair em
# Receita de Controle Especial, e não em notificação. Nome como a Anvisa registra, sem acento.
LISTAS = {
    'A1': 'alfentanila;butorfanol;difenoxina;fentanila;hidrocodona;hidromorfona;metadona;morfina;opio;oximorfona;'
          'oxicodona;petidina;piritramida;remifentanila;sufentanila;tapentadol;viminol;buprenorfina',
    'A3': 'anfetamina;clorfentermina;dexanfetamina;dronabinol;femetrazina;fenfluramina;lisdexanfetamina;metilfenidato',
    'B1': 'alobarbital;alprazolam;amineptina;amobarbital;armodafinila;bromazepam;brotizolam;butalbital;camazepam;cetamina;'
          'cetazolam;clobazam;clonazepam;clorazepam;clorazepato;clordiazepoxido;clotiazepam;cloxazolam;delorazepam;'
          'diazepam;escetamina;estazolam;eszopiclona;etizolam;fludiazepam;flunitrazepam;flurazepam;halazepam;haloxazolam;'
          'lemborexante;loflazepato de etila;loprazolam;lorazepam;lormetazepam;medazepam;meprobamato;mesocarbo;midazolam;'
          'modafinila;nitrazepam;fencanfamina;nordazepam;oxazepam;oxazolam;pemolina;pentazocina;pentobarbital;pinazepam;'
          'pipradrol;prazepam;prolintano;remimazolam;secobarbital;temazepam;tetrazepam;tiopental;triazolam;'
          'triexifenidil;zaleplona;zolpidem;zopiclona',
    'B2': 'aminorex;anfepramona;femproporex;fendimetrazina;fentermina;mazindol;mefenorex;sibutramina',
    'C1': 'acepromazina;acido valproico;agomelatina;amantadina;amissulprida;amitriptilina;amoxapina;aripiprazol;asenapina;'
          'atomoxetina;benfluorex;biperideno;brexpiprazol;brivaracetam;bupropiona;buspirona;butriptilina;canabidiol;'
          'carbamazepina;celecoxibe;cenobamato;ciclopentolato;cisaprida;citalopram;clometiazol;clomipramina;clorpromazina;'
          'clorprotixeno;clotiapina;clozapina;dapoxetina;desflurano;desipramina;desvenlafaxina;deutetrabenazina;'
          'dexmedetomidina;disopiramida;dissulfiram;divalproato;donepezila;doxepina;droperidol;duloxetina;enflurano;'
          'entacapona;escitalopram;estiripentol;etomidato;etoricoxibe;etossuximida;fenitoina;flufenazina;flumazenil;'
          'fluoxetina;flupentixol;fluvoxamina;gabapentina;galantamina;haloperidol;halotano;hidrato de cloral;imipramina;'
          'isoflurano;lacosamida;lamotrigina;leflunomida;levetiracetam;levomepromazina;levomilnaciprana;lisurida;litio;'
          'loxapina;lumiracoxibe;lurasidona;maprotilina;mavacanteno;memantina;mesoridazina;metilnaltrexona;metisergida;'
          'metixeno;mianserina;milnaciprana;miltefosina;minaprina;mirtazapina;misoprostol;moclobemida;molnupiravir;'
          'naloxona;naltrexona;nefazodona;nortriptilina;olanzapina;opipramol;oxcarbazepina;oxibuprocaina;paliperidona;'
          'parecoxibe;paroxetina;penfluridol;perfenazina;pergolida;periciazina;pimozida;pipamperona;pipotiazina;'
          'pramipexol;pregabalina;primidona;proclorperazina;promazina;propofol;protriptilina;proximetacaina;quetiapina;'
          'ramelteona;rasagilina;reboxetina;ribavirina;rimonabanto;risperidona;rivastigmina;rofecoxibe;ropinirol;'
          'rotigotina;rufinamida;selegilina;sertralina;sevoflurano;sulpirida;tacrina;teriflunomida;tetrabenazina;tiagabina;'
          'tianeptina;tiaprida;tioridazina;tiotixeno;tolcapona;topiramato;tranilcipromina;trazodona;trifluoperazina;'
          'trimipramina;troglitazona;valdecoxibe;valproato;valproico;venlafaxina;veraliprida;vigabatrina;vilazodona;'
          'vortioxetina;ziprasidona;zotepina;zuclopentixol;cannabis sativa',
    'C2': 'acitretina;bexaroteno;isotretinoina',
    'C3': 'talidomida;lenalidomida;pomalidomida',
    'C5': 'androstanolona;boldenona;drostanolona;estanozolol;fluoximesterona;gestrinona;mesterolona;metandienona;metandriol;'
          'metenolona;metiltestosterona;nandrolona;oxandrolona;oximetolona;prasterona;deidroepiandrosterona;somapacitana;'
          'somatrogona;somatropina;testosterona;trembolona',
    'adendo': 'acetildiidrocodeina;codeina;dextropropoxifeno;diidrocodeina;etilmorfina;folcodina;nalbufina;nalorfina;tramadol;'
              'fenobarbital;metilfenobarbital;barbital;barbexaclona;perampanel;difenoxilato',
}
# Na lista, mas com adendo que tira a retenção: carisoprodol e loperamida saem sem reter, prometazina e benzidamina tópica
# ficam isentas, e tretinoína, adapaleno, clostebol e tetracaína só se vendem em farmácia para uso no local.
# Ceftriaxona, cetamina e outras de uso em hospital ficam: aqui a folha mais cuidadosa não atrapalha ninguém.

# IN 360/2025, artigo 1º. Neomicina, bacitracina e tirotricina ficam fora desta lista porque também se vendem sem
# receita; a associação com outro antimicrobiano entra pelo outro.
ANTIMICROBIANOS = (
    'acido fusidico;fusidico;fusidato;acido nalidixico;acido oxolinico;acido pipemidico;amicacina;amoxicilina;ampicilina;'
    'azitromicina;aztreonam;besifloxacino;brodimoprima;capreomicina;carbenicilina;cefaclor;cefadroxila;cefalexina;cefalotina;'
    'cefazolina;cefepima;cefodizima;cefoperazona;cefotaxima;cefoxitina;cefpodoxima;cefpiroma;cefprozila;ceftazidima;'
    'ceftarolina;ceftobiprol;ceftriaxona;cefuroxima;axetilcefuroxima;ciprofloxacino;claritromicina;clindamicina;clofazimina;'
    'clorfenesina;cloranfenicol;cloxacilina;dactinomicina;daptomicina;dapsona;delamanida;dicloxacilina;diidroestreptomicina;'
    'diritromicina;doripenem;doxiciclina;eritromicina;ertapenem;espectinomicina;espiramicina;estreptomicina;etambutol;'
    'etionamida;fosfomicina;ftalilsulfatiazol;gatifloxacino;gemifloxacino;gentamicina;gramicidina;imipenem;isoniazida;'
    'levofloxacino;linezolida;limeciclina;lincomicina;lomefloxacino;loracarbef;metenamina;meropenem;metampicilina;'
    'metronidazol;minociclina;miocamicina;mitomicina;moxifloxacino;mupirocina;netilmicina;nitrofural;nitrofurantoina;'
    'nitroxolina;norfloxacino;ofloxacino;oxacilina;oxitetraciclina;pefloxacino;benzilpenicilina;fenoximetilpenicilina;'
    'penicilina;piperacilina;pirazinamida;polimixina;pristinamicina;protionamida;retapamulina;rifabutina;rifamicina;'
    'rifampicina;rifapentina;rosoxacino;roxitromicina;sulbactam;sulfacetamida;sulfadiazina;sulfadoxina;sulfaguanidina;'
    'sulfamerazina;sulfanilamida;sulfametizol;sulfametoxazol;sulfametoxipiridazina;sulfatiazol;sultamicilina;tazobactam;'
    'tedizolida;teicoplanina;telitromicina;tetraciclina;tianfenicol;ticarcilina;tigeciclina;tobramicina;trimetoprima;'
    'trovafloxacino;vancomicina')
# IN 360/2025, artigo 2º: fica na farmácia sem ser antibiótico nem controlado.
GLP1 = 'semaglutida;liraglutida;dulaglutida;tirzepatida;lixisenatida'

ORDEM = ['simples', 'retida', 'antibiotico', 'controlado']
# Do mais leve ao que pede mais papel.
LEVE = ['adendo', 'C5', 'C1', 'C2', 'C3', 'B2', 'B1', 'A3', 'A1']
DE = {s: ('controlado', lista) for lista, nomes in LISTAS.items() for s in nomes.split(';')}
DE |= {s: ('antibiotico', '') for s in ANTIMICROBIANOS.split(';')}
DE |= {s: ('retida', '') for s in GLP1.split(';')}
# Liberação controlada de até 40 mg e adesivo sem reservatório: os adendos 5 e 8 da lista A1 mandam em receita, não em talonário.
SEM_TALONARIO = {'oxycontin', 'restiva', 'norspan', 'butrans', 'targin'}

# Registro antigo escreve de outro jeito. À esquerda, como está lá.
TROCA = {
    'acido acetil salicilico': 'acido acetilsalicilico', 'acido acetilsalicilsalicilico': 'acido acetilsalicilico',
    'n butilescopolamina': 'escopolamina', 'butilbrometo de escopolamina': 'escopolamina',
    'mucato de isometepteno': 'isometepteno', 'carbonato de litio': 'litio', 'cefadroxil': 'cefadroxila',
    'ciprofloxacina': 'ciprofloxacino', 'cefprozil': 'cefprozila', 'clavulanato': 'acido clavulanico',
    'clavulanato de potassio': 'acido clavulanico', 'mandelamina': 'metenamina', 'dipirona monoidratada': 'dipirona',
    'canabidiol cbd': 'canabidiol',
}
FORA = {'', 'agua', 'agua para injetaveis', 'nao informado', 'nao consta', 'diversos', 'associacao', 'polivitaminico'}
CATEGORIAS = {'Similar', 'Genérico', 'Novo', 'Específico', 'Biológico', ''}


def limpa(t):
    return ' '.join(re.findall(r'[a-z0-9]+', anvisa.sem(t).lower()))


def cita(nome, dentro):
    return f' {nome} ' in f' {dentro} '


def folha(substancia):
    achou = [DE[s] for s in DE if cita(s, substancia)]
    return max(achou, key=lambda x: (ORDEM.index(x[0]), LEVE.index(x[1]) if x[1] else 0), default=('simples', ''))


def junta(folhas):
    return max(folhas, key=lambda x: (ORDEM.index(x[0]), LEVE.index(x[1]) if x[1] else 0), default=('simples', ''))


def substancias(principio):
    partes = (limpa(anvisa.base(s)) for s in re.split(r'[,;+]', re.sub(r'\([^)]*\)', ' ', principio)))
    partes = (TROCA.get(s, s) for s in partes)
    return frozenset(s for s in partes if s not in FORA and 3 <= len(s) <= 60 and not s[0].isdigit())


def le(arquivo):
    ativas, antigas = collections.defaultdict(set), collections.defaultdict(set)
    nomes = collections.Counter()
    with open(arquivo, encoding='latin-1', newline='') as f:
        for x in csv.DictReader(f, delimiter=';'):
            if x['CATEGORIA_REGULATORIA'] not in CATEGORIAS:
                continue
            marca, leva = limpa(re.sub(r'\([^)]*\)', ' ', x['NOME_PRODUTO'])), substancias(x['PRINCIPIO_ATIVO'])
            if not leva:
                continue
            nomes.update(leva)
            (ativas if x['SITUACAO_REGISTRO'] == 'Ativo' else antigas)[marca].add(leva)
    return ativas, antigas, nomes


def main(arquivo):
    ativas, antigas, nomes = le(arquivo)
    marcas = {}
    for marca in sorted(ativas.keys() | antigas.keys()):
        if not 3 <= len(marca) <= 40 or len(marca.split()) > 4 or marca[0].isdigit():
            continue
        leva = sorted(frozenset().union(*(ativas.get(marca) or antigas[marca])))
        # Genérico com o nome da própria substância, com ou sem o laboratório: a substância já diz tudo.
        if all(any(p in marca.split() for p in s.split() if len(p) > 4) for s in leva) or len(leva) > 8:
            continue
        tipo, lista = junta(folha(s) for s in leva)
        if marca.split()[0] in SEM_TALONARIO:
            lista = 'adendo'
        # O que manda na folha vem na frente: é ele que a busca mostra.
        leva.sort(key=lambda s: (folha(s) != (tipo, lista), folha(s)[0] == 'simples', s))
        marcas[marca] = ('|'.join(leva), tipo, lista)
    # "Tylex 30" e "Tylex": a mais curta com a mesma composição basta, porque a leitura procura o começo.
    for marca in list(marcas):
        p = marca.split()
        if any(marcas.get(' '.join(p[:n])) == marcas[marca] for n in range(1, len(p))):
            del marcas[marca]
    subs = {s: folha(s) for s, n in nomes.items() if n >= 3 and len(s.split()) <= 3} | {
        s: f for s, f in DE.items() if s not in ('valproico', 'fusidico')}
    with open(CATALOGO / 'marcas.tsv', 'w', encoding='utf-8', newline='\n') as f:
        f.writelines('\t'.join((m, *v)) + '\n' for m, v in sorted(marcas.items()))
    with open(CATALOGO / 'substancias.tsv', 'w', encoding='utf-8', newline='\n') as f:
        f.writelines('\t'.join((s, *v)) + '\n' for s, v in sorted(subs.items()))
    print(len(marcas), 'marcas', collections.Counter(v[1] for v in marcas.values()))
    print(len(subs), 'substâncias', collections.Counter(v[0] for v in subs.values()))


if __name__ == '__main__':
    main(sys.argv[1])
