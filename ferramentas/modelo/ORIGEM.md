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

# De onde vem o corpo das medidas (nutrição)

`web/src/areas/nutricao/corpo/medido.bin` vem do MakeHuman. Não tem nada do BodyParts3D e não segue a licença dele.

- Obra: malha `hm08` e formas do MakeHuman, © Data Collection AB, Joel Palmius e Jonas Hauquier, a partir do trabalho de Manuel Bastioni
- Endereço: https://github.com/makehumancommunity/makehuman
- Versão: commit `a8bc2d54ff0ac92e78ff71431b1023eda42bf482`, de junho de 2024
- Licença: CC0 1.0, https://creativecommons.org/publicdomain/zero/1.0/. Está no próprio arquivo da malha e no de cada forma ("explicitly released as CC0 in september 2020"), em `LICENSE.md` (parte C) e em `LICENSE.ASSETS.md`. O programa do MakeHuman é AGPL: nenhum código dele entrou aqui.
- Texto da CC0, no que importa: a pessoa abre mão, no mundo todo e até onde a lei deixa, dos direitos de autor e conexos sobre a obra. Qualquer um copia, muda e distribui, também com fim comercial, sem pedir. A obra vem sem garantia nenhuma.
- Arquivos usados: `makehuman/data/3dobjs/base.obj` e as formas de `makehuman/data/targets/macrodetails` (sexo, idade, peso, músculo e altura).

## O que mudou
- Média das três origens que o MakeHuman traz: o manequim não é de nenhuma.
- Rosto, orelhas, umbigo, mamilos e virilha alisados até sumir. Regata e short são pintura nossa.
- Meio corpo com 2.500 pontos e 4.889 triângulos, 231 KB. O outro lado é o espelho, e a tela afina a malha.
- Seis formas de cada sexo, mais as faixas onde a fita passa. A conta que leva da medida à forma é nossa, em `conta.ts`.

O crédito na tela não é obrigatório. Refazer: `python -I ferramentas/corpo_medido.py PASTA_DO_MAKEHUMAN`. Serve para conversar, não para diagnosticar.

# De onde vêm o cão e o gato (veterinária)

Os seis arquivos de `web/src/areas/animal/corpo/modelo/` são escultura nossa, feita por função de distância em `ferramentas/bicho3d.py`. Nenhuma malha de fora entrou: não há licença de terceiro nem crédito obrigatório.

- Proporção do esqueleto do cão: conferida na prancha de Ellenberger e Baum, em domínio público, https://commons.wikimedia.org/wiki/File:Dog_anatomy_lateral_skeleton_view.jpg
- Escore de 1 a 9: segue o que descrevem as tabelas da WSAVA. As figuras delas serviram só de comparação, sem copiar traço nem texto. Cão: https://wsava.org/wp-content/uploads/2020/01/Body-Condition-Score-Dog.pdf. Gato: https://wsava.org/wp-content/uploads/2020/01/Cat-Body-Condition-Scoring-2017.pdf
- O que ficou de fora: os esqueletos da Universidade de Edimburgo, CC BY 4.0, https://open.ed.ac.uk/?p=1487, porque só baixam com conta e não trazem pele nem órgão. Modelo de pesquisa, como o SMAL, não serve para uso comercial.
- Pele e ossos são meio corpo, e o outro lado é o espelho. Os órgãos são inteiros, porque não são iguais dos dois lados.
- Ossos e órgãos são esquemáticos, e a tela diz isso.

Refazer: `python ferramentas/bicho3d.py`. Precisa de numpy, scipy, scikit-image, trimesh, fast_simplification, numba, embreex e pillow. Serve para explicar, não para diagnosticar.

# A casa e o corte da garganta (terapia ocupacional e fono)

Os dois desenhos são nossos, feitos em código: `web/src/areas/comodos` e `web/src/areas/garganta`. Nenhuma malha nem imagem de fora entrou.

- Consistências de 0 a 7: quadro da IDDSI, https://iddsi.org/framework/, licença CC BY-SA 4.0. Só a tradução é permitida: número, nome e definição não mudam, e o crédito na tela é obrigatório. Eles pedem para não usar o nome nem o quadro em propaganda ou venda: não citar na vitrine nem no vídeo.
- Riscos da casa: banheiro, cozinha, escada e circulação seguem a lista do Manual MSD, https://www.msdmanuals.com/professional/multimedia/table/home-assessment-checklist-for-hazards-that-increase-risk-of-falling. Quarto, sala, entrada e quintal são de uso comum e pedem leitura de terapeuta ocupacional.
- Servem para explicar e registrar, não para diagnosticar.

# De onde vêm as peças do site

`web/src/vitrine/quadros` são imagens feitas por nós, quadro a quadro, com luz calculada no Blender (`ferramentas/vitrine`). Os modelos abaixo foram baixados do acervo Objaverse (Hugging Face, `allenai/objaverse`) e a licença de cada um foi conferida no Sketchfab em 24/12/2026: Creative Commons Atribuição, CC BY 4.0, que aceita uso comercial. Todos foram modificados: material, cor, recorte e movimento. O crédito no pé do site é obrigatório.

| Peça | Nome no Sketchfab | Autor |
| --- | --- | --- |
| Coração | [Human heart](https://sketchfab.com/3d-models/3928acc031924b49af53b9be02423d5b) | Freddan755 |
| Dentes | [Teeth](https://sketchfab.com/3d-models/3a0fb31b9d864b27a0846aca8579461c) | dewa |
| Cachorro | [Dog](https://sketchfab.com/3d-models/a89b49b3d9c647a8805d8d5287f47f48) | Yury Misiyuk |
| Joelho | [Femur, Patella, Tibia, Fibula, and Foot](https://sketchfab.com/3d-models/e0401c95f53c46df97b1db1cf21f3a56) | Kayla Carter |
| Mão | [hand](https://sketchfab.com/3d-models/a43c9c9059b24e2aa4af08d1a76f0916) | kevinruiz |
| Rosto | [Female Head Textured](https://sketchfab.com/3d-models/e774147bf2224e6f83ec89f67ec2ecb6) | Alexander Antipov |
| Pé | [Foot](https://sketchfab.com/3d-models/509d9d6331ce4bafa386ae7b87d0e61b) | mitch.harvey |
| Ossos do pé | [Right Foot Bones](https://sketchfab.com/3d-models/e80b6eb57bdb4eeea749fc23409e8022) | IRevans |

- Nosso, feito de conta em `ferramentas/vitrine`: laranja, novelo, água e botão. A gota é ao vivo, em `web/src/vitrine/gota.ts`.
- Os modelos não entram no repositório, só as imagens. Para refazer: baixar cada um com as seis primeiras letras do endereço (`3928ac.glb`), rodar `ferramentas/vitrine/filma.py`, depois `ferramentas/vitrine_movimento.py` e `ferramentas/vitrine_quadros.py`.
- Antes de trocar uma peça, conferir a página dela no Sketchfab: modelo que o autor retirou do ar não se usa, mesmo que continue no acervo.
- O rosto é de um modelo digital, não de uma pessoa conhecida. São ilustração, não anatomia para estudo.
