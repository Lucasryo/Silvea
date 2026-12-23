# De onde vem `alimentos.tsv`

Tabela Brasileira de Composição de Alimentos (TACO), 4ª edição revisada e ampliada. Núcleo de Estudos e Pesquisas em Alimentação (NEPA), Universidade Estadual de Campinas (UNICAMP). Campinas, 2011.

Página da obra: <https://nepa.unicamp.br/publicacoes/>. Aberta em 22/12/2026.

## O que a obra permite
- No livro, página ii: "É permitida a reprodução parcial ou total desta obra, desde que citada a fonte."
- Na página da obra, o NEPA esclarece que a base "pode ser utilizada por terceiros, inclusive na elaboração e no desenvolvimento de aplicativos", sem autorização prévia, com a autoria e a referência citadas. A TACO não pode aparecer como produto de quem a usa.

Por isso a fonte vai escrita em cada linha, a tela mostra a fonte de cada alimento, e o papel do plano cita a TACO.

## Como foi feito
`python3 -I ferramentas/alimentos.py planilha.xlsx livro.pdf`. Os números saem da planilha, com o arredondamento do livro, e foram conferidos com as páginas impressas: 7.756 números, nenhum diferente. Outros 262 estão só na planilha.

- 596 dos 597 alimentos. Fica fora o 591, "Coco, verde, cru", que a obra diz estar em reavaliação.
- A planilha publicada perdeu o nome do 540. O livro diz: Feijoada.
- Traço, não aplicável e não pedido ficam em branco. Nunca viram zero.
- Os valores são por 100 g da parte que se come.

## O que não tem
- Medida caseira. A TACO não traz. A tabela de medidas do IBGE (POF 2008-2009) existe, mas o livro não diz que pode ser reproduzida: fica fora até alguém confirmar. A Silvea aprende as medidas que cada clínica escreve nos próprios planos.
- TBCA (USP). O uso em sistema pede licença paga: nada veio de lá.
