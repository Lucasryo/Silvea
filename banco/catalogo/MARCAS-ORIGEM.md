# De onde vêm `marcas.tsv`, `substancias.tsv` e as listas de `medicamentos.tsv`

`marcas.tsv` diz o que cada marca leva e em que folha ela sai: 12.873 marcas. `substancias.tsv` diz a folha de cada substância. O servidor usa os dois quando alguém escreve o nome à mão. **Pedem leitura de profissional de saúde antes de valer para paciente de verdade.**

## Fontes, lidas em 01/01/2027
| O quê | Onde |
|---|---|
| Marca e princípio ativo | Anvisa, Dados Abertos, medicamentos registrados no Brasil: <https://dados.anvisa.gov.br/dados/DADOS_ABERTOS_MEDICAMENTOS.csv> |
| Remédios à venda, forma e tarja | Anvisa, lista de preços da CMED: <https://dados.anvisa.gov.br/dados/TA_PRECO_MEDICAMENTO.csv> |
| Controlados, com a lista e os adendos | Portaria SVS/MS 344/1998, Anexo I, na RDC 1.052/2026, atualização 102 (DOU de 22/12/2026) |
| Antimicrobianos e GLP-1 | Instrução Normativa 360/2025, artigos 1º e 2º, no lugar da IN 244/2023 |

As normas estão em <https://anvisalegis.datalegis.net>.

## O que a fonte permite
Decreto 8.777/2016, artigo 4º: os dados que o Poder Executivo federal disponibiliza "são de livre utilização pelos Poderes Públicos e pela sociedade". O artigo 2º, inciso III, pede só o crédito da fonte, que está aqui. Texto de norma não tem direito de autor (Lei 9.610/1998, artigo 8º, inciso IV).

## Como foi feito
`python3 -I ferramentas/marcas.py DADOS_ABERTOS_MEDICAMENTOS.csv` e `python3 -I ferramentas/anvisa.py TA_PRECO_MEDICAMENTO.csv`.

- Entram os registros ativos e os antigos: gente continua receitando pelo nome que saiu de venda. Marca com mais de uma composição fica com a dos registros ativos e, se sobrar mais de uma, com a soma.
- Ficam fora fitoterápico, dinamizado, produto de baixo risco e gás.
- O sal sai do nome: `cloridrato de sertralina` é `sertralina`.

## Onde a norma abre exceção
- `adendo` é controlado que sai em Receita de Controle Especial, e não em talonário: codeína, tramadol e os outros da lista A2, fenobarbital, perampanel, difenoxilato, adesivo de buprenorfina e oxicodona de liberação controlada até 40 mg.
- Carisoprodol e loperamida estão na lista e saem sem retenção. Prometazina é isenta, e benzidamina, tretinoína, adapaleno, clostebol e tetracaína só são controlados fora do uso no local. Nenhum deles entra como controlado, menos a tretinoína em cápsula.
- Neomicina, bacitracina e tirotricina estão na lista dos antimicrobianos e também se vendem sem receita. Sozinhas não mudam a folha. Com outro antimicrobiano, vale o outro.

## Quando refazer
A Anvisa muda o Anexo I várias vezes por ano. Mudou, acerte a lista em `marcas.py` e em `anvisa.py`, rode os dois e confira a diferença linha por linha.
