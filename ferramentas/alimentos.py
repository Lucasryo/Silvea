"""Faz `banco/catalogo/alimentos.tsv` com a Tabela Brasileira de Composição de Alimentos (TACO), 4ª edição.

    python3 -I ferramentas/alimentos.py Taco-4a-Edicao.xlsx taco_4_edicao_ampliada_e_revisada.pdf

As duas peças saem de https://nepa.unicamp.br/publicacoes/. A licença e a citação estão em
`banco/catalogo/ALIMENTOS-ORIGEM.md`. Precisa de `openpyxl` e do `pdftotext`.

A planilha traz os números com todas as casas e a publicação, arredondados. Entra o da planilha, arredondado como na
publicação, e cada um é conferido com a página impressa: se um só não bater, nada é gravado.
Traço, não aplicável, não pedido e em reavaliação ficam em branco: a Silvea diz que falta o dado, e nunca põe zero.
"""
import decimal
import json
import pathlib
import re
import subprocess
import sys

import openpyxl

SAIDA = pathlib.Path(__file__).parent.parent / 'banco/catalogo/alimentos.tsv'
FONTE = 'TACO 4ª edição, NEPA/UNICAMP, 2011'
TOTAL = 597

# Coluna da planilha, nome aqui e casas da publicação.
NUTRIENTES = [
    (3, 'kcal', 0), (5, 'proteina', 1), (8, 'carbo', 1), (6, 'gordura', 1), (9, 'fibra', 1), (7, 'colesterol', 0),
    (11, 'calcio', 0), (12, 'magnesio', 0), (15, 'fosforo', 0), (16, 'ferro', 1), (17, 'sodio', 0),
    (18, 'potassio', 0), (20, 'zinco', 1), (28, 'vitamina_c', 1),
]
# As colunas de cada uma das duas páginas da tabela principal.
PAGINAS = {'a': range(2, 13), 'b': range(14, 29)}
# A planilha publicada perdeu o nome desta linha: a publicação diz qual é.
NOMES = {540: 'Feijoada'}
GRUPOS = {
    'Bebidas (alcoólicas e não alcoólicas)': 'Bebidas',
    'Outros alimentos industrializados': 'Industrializados',
    'Miscelâneas': 'Temperos e diversos',
}


def arredonda(v, casas):
    return decimal.Decimal(repr(v)).quantize(decimal.Decimal(1).scaleb(-casas), decimal.ROUND_HALF_UP)


def do_livro(pdf):
    """{número: {'a': [células], 'b': [células]}}: as duas páginas da tabela principal de cada alimento."""
    texto = subprocess.run(['pdftotext', '-layout', pdf, '-'], capture_output=True, text=True, check=True).stdout
    corpo = texto[texto.index('Arroz, integral, cozido'):]
    corpo = corpo[:corpo.index('Valores em branco nesta tabela')]
    celula = re.compile(r'-?\d+(?:[.,]\d+)?|NA|Tr|\*')
    livro = {}
    for linha in ('1 ' + corpo).splitlines():
        m = re.match(r'\s*(\d{1,3})\s+(\S.*)', linha)
        if not m:
            continue
        # O nome acaba onde começam as colunas. O teor alcoólico é uma nota de rodapé grudada no número.
        partes = m[2].replace('¹', ' ').replace('²', ' ').split()
        n = 0
        while n < len(partes) and celula.fullmatch(partes[-1 - n]):
            n += 1
        pagina = 'b' if n == len(partes) else 'a'
        if n >= 6:
            livro.setdefault(int(m[1]), {}).setdefault(pagina, partes[len(partes) - n:])
    return livro


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    folha = openpyxl.load_workbook(sys.argv[1], data_only=True, read_only=True)['CMVCol taco3']
    livro = do_livro(sys.argv[2])
    grupo, linhas, conferidos, soltos, fora, vistos = '', [], 0, 0, [], 0
    for r in folha.iter_rows(values_only=True):
        if not isinstance(r[0], (int, float)):
            if r[0] and all(c is None for c in r[1:6]):
                grupo = GRUPOS.get(r[0].strip(), r[0].strip())
            continue
        n = int(r[0])
        vistos += 1
        assert n == vistos, f'a planilha pulou do {vistos - 1} para o {n}'
        # O número solto no fim do nome é a nota do teor alcoólico.
        nome = re.sub(r' \d$', '', re.sub(r'\s+', ' ', NOMES.get(n, r[1])).strip())
        # A obra escreve "cozida/10minutos": aqui se lê "cozida, 10 minutos".
        nome = re.sub(r'/(\d+) ?minutos\b', r', \1 minutos', nome)
        impresso = {}
        for pagina, colunas in PAGINAS.items():
            # Célula em branco some na publicação: o lugar das outras se acha pelas que a planilha tem.
            cheias = [c for c in colunas if str(r[c] if r[c] is not None else '').strip()]
            celulas = livro.get(n, {}).get(pagina, [])
            # Na primeira, o nome pode acabar em número e a conta vai do fim; na segunda, a linha só tem colunas.
            if pagina == 'a' and len(celulas) >= len(cheias):
                celulas = celulas[len(celulas) - len(cheias):]
            elif len(celulas) != len(cheias):
                cheias = [c for c in cheias if c <= 20]
            if len(celulas) >= len(cheias):
                impresso |= dict(zip(cheias, celulas))
        tem = {}
        for coluna, chave, casas in NUTRIENTES:
            v = r[coluna]
            valor = arredonda(v, casas) if isinstance(v, (int, float)) else None
            if coluna not in impresso:
                soltos += valor is not None
            else:
                conferidos += 1
                obra = impresso[coluna]
                obra = decimal.Decimal(obra.replace(',', '.')) if re.match(r'-?\d', obra) else None
                igual = obra == valor if None in (obra, valor) else abs(obra - valor) <= decimal.Decimal(1).scaleb(-casas)
                # Abaixo do que a coluna escreve, uma das duas diz traço e a outra, zero.
                assert igual or not (obra or valor), f'{n} {nome}: {chave} {v!r} na planilha, {obra} na publicação'
            # Menos do que a publicação consegue escrever é traço, não zero.
            if valor is not None and (valor > 0 or v == 0):
                tem[chave] = valor
        if tem:
            linhas.append((nome, grupo, tem))
        else:
            fora.append(f'{n} {nome}')
    assert vistos == TOTAL, vistos
    assert len({n for n, _, _ in linhas}) == len(linhas), 'nome repetido'
    with SAIDA.open('w', encoding='utf-8') as f:
        for nome, grupo, tem in sorted(linhas):
            por = json.dumps({k: float(v) if v % 1 else int(v) for k, v in tem.items()}, separators=(',', ':'))
            f.write(f'{nome}\t{grupo}\t{FONTE}\t{por}\n')
    print(f'{len(linhas)} alimentos. {conferidos} números conferidos com a publicação, {soltos} só na planilha.')
    print('Fora, sem nenhum número:', '; '.join(fora) or 'nenhum')


if __name__ == '__main__':
    main()
