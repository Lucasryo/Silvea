# De onde vêm o corpo e os dentes em 3D

`corpo.bin` e `dentes.bin` são obras derivadas do BodyParts3D.

- Obra: BodyParts3D, © The Database Center for Life Science (DBCLS)
- Licença: CC Atribuição-CompartilhaIgual 2.1 Japão (CC BY-SA 2.1 JP), https://creativecommons.org/licenses/by-sa/2.1/jp/
- Página: https://dbarchive.biosciencedbc.jp/en/bodyparts3d/
- Arquivos usados: `partof_BP3D_4.0_obj_99.zip` no corpo e `isa_BP3D_4.0_obj_99.zip` nos dentes (FJ1268 a FJ1281)

## O que mudou no corpo
- Pele: só a camada de fora, olhos fechados, bacia neutra, malha reduzida.
- Pulmões refeitos a partir do contorno dos lobos.
- Baço e tireoide são formas nossas. Não vêm do BodyParts3D.
- Sombras de contato calculadas e gravadas em cada ponto.
- 17 camadas, 247.889 triângulos, 1,15 MB.

## O que mudou nos dentes
- 14 dentes do lado direito, com raiz, malha suavizada. O lado esquerdo é o espelho.
- Sisos feitos a partir do segundo molar. Gengiva e canais são formas nossas. Não vêm do BodyParts3D.
- Eixos de cada dente calculados para achar coroa, raiz e faces. A altura da coroa segue proporções médias aproximadas.
- 18 peças, 100.884 triângulos, 0,52 MB.

## O que isso exige
- O crédito fica visível na tela, embaixo do corpo e da arcada. Não tirar.
- `corpo.bin`, `dentes.bin` e as cópias dentro de `prototipo/Corpo3D.dc.html` e `prototipo/Arcada3D.dc.html` seguem na mesma licença CC BY-SA 2.1 JP.
- Antes de vender o Silvea com estes modelos, confirmar com advogado o alcance do CompartilhaIgual.

Refazer: `python ferramentas/modelo3d.py PASTA` e `python -I ferramentas/dentes3d.py PASTA_DOS_FJ`. Serve para explicar, não para diagnosticar.
