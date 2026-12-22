# Fontes dos papéis

Todas na SIL Open Font License 1.1, que permite embutir em documento e em programa vendido. O texto da licença vai junto, em `LICENCA-*.txt`.

| Arquivo | De onde | O que mudou |
|---|---|---|
| `onest.ttf` | [google/fonts, ofl/onest](https://github.com/google/fonts/tree/main/ofl/onest), `Onest[wght].ttf` | nada |
| `noto-sans.ttf` | [google/fonts, ofl/notosans](https://github.com/google/fonts/tree/main/ofl/notosans) | largura fixa em 100 e só as letras que a Onest não tem: grego, µ, sobrescrito, subscrito |
| `noto-math.ttf` | [google/fonts, ofl/notosansmath](https://github.com/google/fonts/tree/main/ofl/notosansmath) | só setas, sinais de conta e formas |
| `noto-simbolos.ttf` | [google/fonts, ofl/notosanssymbols2](https://github.com/google/fonts/tree/main/ofl/notosanssymbols2) | só marcas e símbolos |

A Onest da tela (`web/src/fontes/onest.woff2`) é um recorte. Aqui vai a inteira: nome de gente leva letra que a tela não precisa.
O recorte das outras se refaz com `python corta.py`, com `fonttools` e os quatro arquivos originais na mesma pasta.
