# De onde vem o corpo em 3D

`corpo.bin` é uma obra derivada do BodyParts3D.

- Obra: BodyParts3D, © The Database Center for Life Science (DBCLS)
- Licença: CC Atribuição-CompartilhaIgual 2.1 Japão (CC BY-SA 2.1 JP), https://creativecommons.org/licenses/by-sa/2.1/jp/
- Página: https://dbarchive.biosciencedbc.jp/en/bodyparts3d/
- Arquivo usado: `partof_BP3D_4.0_obj_99.zip`

## O que mudou
- Pele: só a camada de fora, olhos fechados, bacia neutra, malha reduzida.
- Pulmões refeitos a partir do contorno dos lobos.
- Baço e tireoide são formas nossas. Não vêm do BodyParts3D.
- Sombras de contato calculadas e gravadas em cada ponto.
- 17 camadas, 247.889 triângulos, 1,15 MB.

## O que isso exige
- O crédito fica visível na tela, embaixo do corpo. Não tirar.
- `corpo.bin` e a cópia dele dentro de `prototipo/Corpo3D.dc.html` seguem na mesma licença CC BY-SA 2.1 JP.
- Antes de vender o Silvea com este modelo, confirmar com advogado o alcance do CompartilhaIgual.

Refazer: `python ferramentas/modelo3d.py PASTA_DOS_OBJ`. Serve para explicar, não para diagnosticar.
