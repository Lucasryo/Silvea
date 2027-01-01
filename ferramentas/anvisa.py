"""Faz `banco/catalogo/medicamentos.tsv` com os dados abertos da Anvisa (lista de preços da CMED).

    python3 -I ferramentas/anvisa.py TA_PRECO_MEDICAMENTO.csv

O arquivo sai de https://dados.anvisa.gov.br/dados/TA_PRECO_MEDICAMENTO.csv. Entra o que se vende em farmácia
e foi vendido no último ano. A folha da receita vem da lista da Portaria 344 escrita aqui embaixo e, no que
não está nela, da tarja oficial. Na dúvida, fica fora e sai no relatório: quem prescreve ainda
pode escrever o nome à mão, e a receita sai do mesmo jeito.

Associação é o ponto perigoso: o arquivo lista as substâncias numa ordem e as forças em outra. Cada força só vai para
uma substância quando bate com a do remédio vendido sozinho, e quando só existe um jeito de bater. Senão, fica fora.
"""
import collections
import csv
import itertools
import pathlib
import re
import sys
import unicodedata

SAIDA = pathlib.Path(__file__).parent.parent / 'banco/catalogo/medicamentos.tsv'

# Portaria 344/1998, Anexo I na RDC 1.052/2026 (DOU de 22/12/2026), só o que se vende em farmácia. '' é controle especial em duas vias, pelos adendos das listas A2 e B1.
LISTAS = {
    'A1': 'morfina metadona oxicodona fentanila hidromorfona buprenorfina tapentadol petidina',
    'A3': 'metilfenidato lisdexanfetamina',
    'B1': 'alprazolam bromazepam clobazam clonazepam clordiazepoxido cloxazolam diazepam estazolam flunitrazepam '
          'flurazepam lorazepam midazolam modafinila nitrazepam triexifenidil zolpidem zopiclona eszopiclona',
    'B2': 'sibutramina anfepramona femproporex mazindol',
    'C1': 'agomelatina amitriptilina aripiprazol atomoxetina biperideno brexpiprazol bupropiona buspirona '
          'carbamazepina citalopram clomipramina clorpromazina clozapina desvenlafaxina donepezila duloxetina '
          'entacapona escitalopram etossuximida fenitoina fluoxetina flufenazina fluvoxamina gabapentina galantamina '
          'haloperidol imipramina lacosamida lamotrigina levetiracetam levomepromazina litio lurasidona memantina '
          'mirtazapina naltrexona nortriptilina olanzapina oxcarbazepina paliperidona paroxetina periciazina '
          'pimozida pramipexol pregabalina primidona quetiapina risperidona rivastigmina ropinirol selegilina '
          'sertralina sulpirida tioridazina topiramato tranilcipromina trazodona trifluoperazina valproato valproico '
          'venlafaxina vigabatrina vortioxetina ziprasidona brivaracetam cisaprida dissulfiram '
          'amissulprida tiagabina rufinamida celecoxibe etoricoxibe divalproato zuclopentixol '
          'deutetrabenazina tetrabenazina amantadina dapoxetina leflunomida teriflunomida rasagilina ramelteona rotigotina',
    'C2': 'isotretinoina acitretina',
    'C3': 'talidomida lenalidomida pomalidomida',
    'C5': 'testosterona nandrolona oxandrolona somatropina estanozolol',
    '': 'codeina tramadol fenobarbital perampanel',
}
CONTROLE = {s: lista for lista, nomes in LISTAS.items() for s in nomes.split()}
# IN 360/2025, artigo 2º: receita retida sem ser antibiótico nem controlado. O servidor acha pelo nome, em `marcas.tsv`.
GLP1 = set('semaglutida liraglutida dulaglutida tirzepatida lixisenatida'.split())
# Classe terapêutica do arquivo, e a família que a conferência de alergia entende.
FAMILIA = [('J1C', 'penicilina'), ('J1D', 'cefalosporina'), ('J1F', 'macrolideo'), ('J1A', 'tetraciclina'), ('J1E', 'sulfa'),
           ('J1G', 'quinolona')]
AINES = set('ibuprofeno diclofenaco naproxeno cetoprofeno dexcetoprofeno nimesulida meloxicam piroxicam tenoxicam cetorolaco aceclofenaco '
            'indometacina etodolaco flurbiprofeno loxoprofeno celecoxibe etoricoxibe mefenamico acetilsalicilico'.split())
PENICILINAS = {'amoxicilina', 'ampicilina', 'benzilpenicilina', 'fenoximetilpenicilina', 'oxacilina', 'piperacilina'}
ANTIMICROBIANO = re.compile(r'^(J1|S1A|S1C|S2A|S2C|S3A|S3C|D6A|D7B|G1|G04A9)')
# Quem dá o nome à associação, do jeito que todo mundo chama.
PRIMEIROS = {'AMOXICILINA', 'SULFAMETOXAZOL', 'LOSARTANA', 'VALSARTANA', 'OLMESARTANA', 'TELMISARTANA', 'PARACETAMOL', 'DIPIRONA'}
SAIS = re.compile(
    r'^(HEMI|MONO|DI|TRI|SESQUI)?(CLORIDRATO|BROMIDRATO|SULFATO|FOSFATO|ACETATO|MALEATO|SUCCINATO|TARTARATO|MESILATO|BESILATO|'
    r'NITRATO|CITRATO|CARBONATO|FUMARATO|HEMIFUMARATO|HEMITARTARATO|BITARTARATO|OXALATO|TOSILATO|TROMETAMOL|PAMOATO|EMBONATO|PROPIONATO|'
    r'DIPROPIONATO|VALERATO|FUROATO|PALMITATO|ESTOLATO|XINAFOATO|DIMESILATO|LACTATO|GLICONATO|UNDECILATO|DECANOATO|ENANTATO|CIPIONATO|'
    r'RESINATO|HIDROXINAFTOATO|TRIFENATATO|LEVOMALATO|BENZOATO|HIDROGENOMALEATO|DICLORIDRATO|CAMSILATO|ESILATO|FENDIZOATO|ALGINATO|SALICILATO|BUTILBROMETO|BROMETO|IODETO|'
    r'AXETILA|MONONITRATO|DINITRATO|ERBUMINA|ARGININA|LISINATO|NAPSILATO|HICLATO|CLORETO)( ACIDO)? DE ')
FIM = re.compile(
    r'[ ]+(SODIC[AO]|DISSODIC[AO]|POTASSIC[AO]|CALCIC[AO]|MAGNESIC[AO]|MONOSSODIC[AO]|DE SODIO|DE POTASSIO|DE CALCIO|DE LISINA|'
    r'(MONO|DI|TRI|TETRA|PENTA|HEXA|HEPTA|SESQUI|SEMI|HEMI)-?H?IDRATAD[AO]|ANIDR[AO]|MICRONIZAD[AO]|BENZATINA|HEMI-HIDRATAD[AO]|'
    r'MONOETANOLAMINA|AXETILA|PIVOXILA|PROXETILA|MEDOXOMILA|CILEXETILA|ETEXILATO|ALAFENAMIDA)$')
# Sal que muda o remédio fica com o nome inteiro.
INTEIROS = {'CLORETO DE SODIO', 'CLORETO DE POTASSIO', 'CARBONATO DE CALCIO', 'CARBONATO DE LITIO', 'SULFATO DE ZINCO', 'CITRATO DE POTASSIO',
            'SULFATO FERROSO', 'DINITRATO DE ISOSSORBIDA', 'MONONITRATO DE ISOSSORBIDA', 'BUTILBROMETO DE ESCOPOLAMINA',
            'BICARBONATO DE SODIO', 'NITRATO DE PRATA', 'SULFATO DE MAGNESIO', 'CLORETO DE MAGNESIO', 'BROMETO DE IPRATROPIO',
            'BROMETO DE TIOTROPIO', 'ALGINATO DE SODIO', 'PICOSSULFATO DE SODIO', 'PROPIONATO DE CLOBETASOL', 'SULFATO DE GLICOSAMINA'}
# Acento que o arquivo oficial traz só às vezes, ou nome pelo qual todo mundo procura.
NOMES = {'COLECALCIFEROL': 'Vitamina D', 'DIPIRONA': 'Dipirona', 'ACIDO CLAVULANICO': 'clavulanato', 'CLAVULANATO': 'clavulanato'}
FORMAS = [
    (r'^(CAP|PO|COM)\b.*INAL', 'cápsula', 'para inalar'),
    (r'^(COM|DRG)\b.*(LIB|PROL|RETARD|CONT|MODIF|XR|CR)', 'comprimido', 'liberação prolongada'),
    (r'^COM\b.*(SUBL)', 'comprimido', 'sublingual'), (r'^COM\b.*(ORODISP|DISP|DESINT)', 'comprimido', 'dissolve na boca'),
    (r'^COM\b.*(EFEV)', 'comprimido', 'efervescente'), (r'^COM\b.*(MAST)', 'comprimido', 'mastigável'),
    (r'^COM\b.*VAG', 'comprimido', 'vaginal'), (r'^(COM|DRG|PAS)\b', 'comprimido', ''),
    (r'^CAP\b.*(LIB|PROL|RETARD|MODIF)', 'cápsula', 'cápsula de liberação prolongada'), (r'^CAP\b', 'cápsula', 'cápsula'),
    (r'^(SOL|SUS|EMU)\b.*\b(OFT)', 'gota', 'colírio'), (r'^(POM|GEL)\b.*OFT', 'aplicação', 'pomada para os olhos'),
    (r'^(SOL|SUS)\b.*\b(OTO|OT)\b', 'gota', 'gotas para o ouvido'),
    (r'^(SOL|SUS|SPR)\b.*\bNAS', 'jato', 'spray nasal'), (r'^(AER|SUS AER|SOL AER|SUS SPR|PO INAL|CAP.*INAL|SOL.*INAL|PO AER)', 'jato', 'para inalar'),
    (r'^(XPE|ELX)\b', 'ml', 'xarope'), (r'^SOL\b.*\bGOT|^SUS\b.*\bGOT|^SOL OR\b.*CGT', 'gota', 'gotas'),
    (r'^SUS\b.*INJ|^SOL\b.*INJ|^PO\b.*INJ|^(PO|SOL)\b.*INFUS|^EMU INJ|^SOL DIL', 'ampola', 'injetável'),
    (r'^(PO|GRAN)\b.*SUS\b.*OR|^SUS\b.*OR\b|^SUS OR', 'ml', 'suspensão'), (r'^SOL\b.*OR\b|^SOL OR', 'ml', 'solução'),
    (r'^(PO|GRAN)\b', 'sachê', 'sachê'),
    (r'^CREM\b.*VAG|^GEL\b.*VAG|^POM\b.*VAG', 'aplicação', 'creme vaginal'), (r'^(OVL|OVULO)', 'óvulo', 'óvulo'), (r'^SUP\b', 'supositório', 'supositório'),
    (r'^CREM\b', 'aplicação', 'creme'), (r'^POM\b', 'aplicação', 'pomada'), (r'^GEL\b', 'aplicação', 'gel'), (r'^(LOC|EMU)\b', 'aplicação', 'loção'),
    (r'^SHAM|^XAMP', 'aplicação', 'xampu'), (r'^ADES', 'adesivo', 'adesivo'), (r'^SOL\b.*(CAPI|DERM|TOP)|^SPR|^ESM', 'aplicação', 'solução para a pele'),
]


def sem(t):
    return ''.join(c for c in unicodedata.normalize('NFD', t) if unicodedata.category(c) != 'Mn')


def limpa(t):
    return ' '.join(sem(t).upper().replace('\xa0', ' ').split())


def base(substancia):
    """`CLORIDRATO DE SERTRALINA` vira `SERTRALINA`, com o acento que veio."""
    s = ' '.join(substancia.replace('\xa0', ' ').split())
    while True:
        n = limpa(s)
        if n in INTEIROS:
            return s
        m = SAIS.match(n)
        if m:
            s = s[m.end():]  # tirar acento não muda o número de letras
            continue
        m = FIM.search(n)
        if m and m.start() > 3:
            s = s[:m.start()]
            continue
        return s


def dose(ap):
    """A força e o resto. `(100 + 25) MG COM REV` e `50MG/ML SUS OR` viram texto de gente."""
    ap = ' '.join(ap.replace('\xa0', ' ').upper().replace('PÓ', 'PO').split())
    n = r'\d[\d.]*(?:,\d+)?'
    u = r'(?:MG|MCG|G|UI|ML|MEQ|%|KUI|U)(?:/(?:\d*(?:,\d+)?\s?)?(?:ML|G|DOSE|H|GOTA|ACION|ATU|JATO))?'
    m = re.match(rf'\(({n}(?:\s*\+\s*{n})+)\)\s*({u})\s+(.*)', ap)
    if m:
        partes = [(x.strip(), m[2]) for x in m[1].split('+')]
        return partes, m[3]
    m = re.match(rf'({n}\s*{u}(?:\s*\+\s*{n}\s*{u})*)\s+(.*)', ap)
    if not m:
        return None, ap
    return [re.match(rf'({n})\s*(.*)', x.strip()).groups() for x in m[1].split('+')], m[2]


UN = {'MG': 'mg', 'MCG': 'mcg', 'G': 'g', 'UI': 'UI', 'ML': 'ml', '%': '%', 'MEQ': 'mEq', 'U': 'UI', 'KUI': None}


def numero(v, u):
    v = v.replace('.', '') if re.fullmatch(r'\d{1,3}(\.\d{3})+', v) else v.replace('.', ',')
    x = float(v.replace(',', '.'))
    if u == 'g' and x < 10 and v and round(x * 1000) == x * 1000:
        x, u = x * 1000, 'mg'
    t = f'{x:.4f}'.rstrip('0').rstrip('.')
    inteiro, _, resto = t.partition('.')
    inteiro = f'{int(inteiro):,}'.replace(',', '.') if len(inteiro) > 3 else inteiro
    return inteiro + (',' + resto if resto else ''), u


def forca(partes):
    saida = []
    for v, u in partes:
        un, _, por = u.partition('/')
        un = UN.get(un)
        if not un or float(v.replace('.', '').replace(',', '.')) == 0:
            return None
        por = por.strip().lower().replace('acion', 'jato').replace('atu', 'jato')
        n, un = numero(v, un)
        n = re.sub(r',0+$', '', re.sub(r'(,\d*?)0+$', r'\1', n)).rstrip(',')
        saida.append(f'{n} {un}'.replace(' %', '%') + (f'/{por}' if por else ''))
    return ' + '.join(saida)


def casa(chave, partes, sozinhos):
    """A força de cada substância, na ordem das substâncias, ou nada quando há dúvida."""
    fora = [k for k in chave if k not in sozinhos]
    if fora and not (len(chave) == 2 and 'CLAVULAN' in fora[0]):
        return None
    certas = {p for p in itertools.permutations(partes)
              if all(k not in sozinhos or forca([x]) in sozinhos[k] for k, x in zip(chave, p, strict=True))}
    if len(certas) != 1:
        return None
    certa = list(certas.pop())
    # O clavulanato não se vende sozinho, mas é sempre a menor parte.
    peso = [float(numero(*x)[0].replace('.', '').replace(',', '.')) for x in certa]
    return None if fora and peso[chave.index(fora[0])] >= max(peso) else certa


def forma(resto):
    r = limpa(resto)
    return next(((un, f) for p, un, f in FORMAS if re.search(p, r)), None)


def minusculo(s):
    s = NOMES.get(limpa(s), s.lower())
    return s


def main(arquivo):
    linhas = list(csv.DictReader(open(arquivo, encoding='utf-8-sig'), delimiter=';'))
    sozinhos = collections.defaultdict(set)
    for x in linhas:
        if ';' not in x['SUBSTÂNCIA']:
            partes, _ = dose(x['APRESENTAÇÃO'])
            if partes and len(partes) == 1 and forca(partes):
                sozinhos[limpa(base(x['SUBSTÂNCIA']))].add(forca(partes))
    grupos, acento, tarjas, fora = collections.defaultdict(collections.Counter), {}, collections.defaultdict(collections.Counter), collections.Counter()
    classes = collections.defaultdict(collections.Counter)
    for x in linhas:
        com = next(v for k, v in x.items() if k.startswith('COMERCIALIZA'))
        subs = [base(s) for s in x['SUBSTÂNCIA'].split(';')]
        if len(subs) > 3:
            fora['mais de três substâncias'] += 1
            continue
        for s in subs:
            k = limpa(s)
            if k not in acento or sem(s) != s:
                acento[k] = s
        partes, resto = dose(x['APRESENTAÇÃO'])
        f = partes and forma(resto)
        chave = tuple(limpa(s) for s in subs)
        if f and partes and len(subs) > 1:
            partes = casa(chave, partes, sozinhos) if len(partes) == len(subs) else None
            if not partes:
                fora['associação sem certeza da ordem das forças'] += 1
                continue
        t = partes and forca(partes)
        # Pó para suspensão com o peso do frasco, e não por ml, enganaria na dose.
        if not f or not t or len(partes) != len(subs) or f[0] in ('ml', 'gota') and '/' not in t:
            fora['apresentação que o gerador não lê'] += 1
            continue
        # A tarja vem de qualquer linha do remédio: muitas das vendidas estão com ela em branco.
        tarja = x['TARJA'].strip()
        if not tarja.startswith('-'):
            tarjas[tuple(sorted(limpa(s) for s in subs)), f[1] if f[0] in ('gota', 'aplicação', 'óvulo') else ''][tarja] += 1
        if x['RESTRIÇÃO HOSPITALAR'] != 'Não' or com != 'Sim':
            continue
        if len({'/' in u for _, u in partes}) > 1:
            fora['força por grama junto com força inteira'] += 1
            continue
        if '/ml' in t and f[0] == 'sachê':
            f = ('ml', 'suspensão')
        if 'INSULINA' in chave[0]:
            f = ('unidade', f[1])  # insulina se prescreve em unidades, nunca em ampolas
        # A mesma associação vem em ordens diferentes. Fica uma só.
        ordem = sorted(range(len(chave)), key=lambda i: (chave[i] not in PRIMEIROS, chave[i]))
        chave, t = tuple(chave[i] for i in ordem), forca([partes[i] for i in ordem])
        grupos[chave, t][f] += 1
        classes[chave][x['CLASSE TERAPÊUTICA'].split(' - ')[0].strip()] += 1

    prontos, duvida = {}, collections.Counter()
    for (chave, t), fs in grupos.items():
        classe = classes[chave].most_common(1)[0][0]
        nomes = [minusculo(acento[k]) for k in chave]
        chaves = {p for k in chave for p in k.lower().split()}
        for n, ((unidade, qual), quantas) in enumerate(fs.most_common()):
            if GLP1 & chaves and unidade == 'ampola':
                unidade = 'aplicação'  # é caneta de várias aplicações, e não ampola que se usa inteira
            # Tretinoína só é controlada por boca: o creme sai em receita simples, pelo adendo da lista C2.
            controle = [CONTROLE[p] for p in chaves if p in CONTROLE] + ['C2'] * ('tretinoina' in chaves and unidade == 'cápsula')
            tj = tarjas[tuple(sorted(chave)), qual if unidade in ('gota', 'aplicação', 'óvulo') else '']
            total = sum(tj.values())
            preta, retida = tj['Tarja Preta'] / total if total else 0, tj['Tarja Vermelha sob restrição'] / total if total else 0
            lista = ''
            if controle:
                lista = max(controle, key=lambda x: ('', 'C5', 'C1', 'C2', 'C3', 'B2', 'B1', 'A3', 'A1').index(x))
                local = unidade in ('aplicação', 'gota') and qual not in ('gotas',)
                # Quem manda é a lista da norma. A tarja da lista de preços vem velha ou em branco em muito controlado.
                if local:
                    duvida[f'{" + ".join(chave)}: na lista {lista or "adendo"}, mas a tarja diz {dict(tj)}'] += 1
                    continue
                # Adendos 5 e 8 da lista A1: liberação controlada até 40 mg e adesivo saem em receita, e não em talonário.
                if 'oxicodona' in chaves and 'prolongada' in qual and float(t.split()[0].replace(',', '.')) <= 40 or \
                        'buprenorfina' in chaves and unidade == 'adesivo':
                    lista = ''
                tipo = 'controlado'
            elif GLP1 & chaves:
                tipo = 'simples'
            elif ANTIMICROBIANO.match(classe) and retida >= 0.5 or classe.startswith('J1') and not preta:
                tipo = 'antibiotico'
            elif total and preta + retida <= 0.2:
                tipo = 'simples'
            else:
                duvida[f'{" + ".join(chave)} ({classe}): tarja {dict(tj)}'] += 1
                continue
            nome = ' com '.join([nomes[0], *nomes[1:2]]) + (f' e {nomes[2]}' if len(nomes) == 3 else '')
            nome = nome[0].upper() + nome[1:] + ' ' + t
            # A forma mais comum fica só com o nome; as outras dizem qual são.
            comum = n == 0 and unidade in ('comprimido', 'cápsula') and qual in ('', 'cápsula')
            if not comum:
                nome += f', {qual or unidade}'
            familia = [f for c, f in FAMILIA if classe.startswith(c)]
            if PENICILINAS & chaves:
                familia = ['penicilina']
            if AINES & chaves:
                familia = ['anti-inflamatorio']
            if any(k.startswith('SULFA') for k in chave) and tipo == 'antibiotico':
                familia = ['sulfa']
            subs = [sem(minusculo(k) if k != 'COLECALCIFEROL' else 'colecalciferol').lower() for k in chave]
            subs = list(dict.fromkeys([subs[0], *familia, *subs[1:]]))
            if len(nome) <= 120 and nome not in prontos:
                prontos[nome] = (nome, unidade, tipo, lista, '|'.join(subs))
    SAIDA.parent.mkdir(exist_ok=True)
    with open(SAIDA, 'w', encoding='utf-8', newline='\n') as f:
        for x in sorted(prontos.values(), key=lambda x: sem(x[0]).lower()):
            f.write('\t'.join(x) + '\n')
    print(len(prontos), 'remédios em', SAIDA, SAIDA.stat().st_size // 1024, 'KB')
    print(collections.Counter((x[2], x[3]) for x in prontos.values()))
    print('fora:', dict(fora), 'em dúvida:', len(duvida))
    for k, n in duvida.most_common(400):
        print('  ', k)


if __name__ == '__main__':
    main(sys.argv[1])
