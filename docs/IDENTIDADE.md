# Identidade da Silvea

A mesma em toda clínica, na tela e no papel. Da clínica entra só texto: nome, endereço, telefone, CNPJ, CNES e o registro de quem assina.

## O que é nosso
1. **Linha do dia**, no pé do cabeçalho de toda tela: um traço por horário, na cor de quem atende, e o âmbar andando com o relógio.
2. **Âmbar é o agora.** Só aparece na hora corrente, em quem espera, no item aberto do menu, na marca e na mão da Silvea. Nunca é enfeite nem cor de botão.
3. **Pasta**: cada profissional tem uma das 8 cores, como lombada de prontuário na estante. É a barra da esquerda, de 3 px, em qualquer lugar em que a pessoa apareça. Use `pasta(id)`, de `web/src/agenda/pasta.ts`.
4. **Verde-mata** `#0f5c46` é ação e seleção. Silva quer dizer floresta.

## Peças
- **Barra lateral** de 224 px, com Clínica, Dinheiro e Gestão. **Cabeçalho** de 60 px com o nome da tela: a tela não repete o próprio nome em letra grande.
- **Faixa de ferramentas** logo abaixo, 54 px: filtro à esquerda, ação principal à direita. Uma ação verde por tela.
- **`.bandeja`** (`header` e `.miolo`) para número e resumo: moldura cinza com rótulo pequeno, miolo branco.
- **`.tabela`** para tudo que é lista de verdade: cabeçalho discreto, linha de 46 a 52 px, etiqueta de estado, ação no fim da linha. Lista com mais de dez itens não vira cartão.
- **Seleção em lote**: marcou uma linha, sobe uma barra no pé com quantas são e o que dá para fazer.
- **`.abas`** com traço embaixo para as partes de uma mesma coisa.
- **Gaveta** à direita (`Pop lado`) para criar, editar e ver detalhe sem perder a lista. Fluxo comprido tem passos no alto. Janela no centro só para decisão curta.
- **`.valor`** para dinheiro grande, com o cifrão em `small`.
- **Etiqueta** de raio 6, nunca cápsula. Estado tem sempre palavra, nunca só cor.

## Medidas
- Inter, 14 px no corpo e 13 no apoio. Título da tela 21. Números com a mesma largura.
- Raio: `--r-p` 7, `--r` 9, `--r-g` 14. Alvo `--alvo` 34 no mouse e 44 no dedo, sozinho. Botão `.bt`, principal `.bt.tinta`.
- Espaço de 4 em 4. Dentro 12 a 16, entre blocos 16, borda da página 20 por 24.
- Uma linha separa; sombra só no que flutua.

## O que não fazer
- Cartão dentro de cartão, tudo do mesmo tamanho, ícone dentro de quadradinho colorido, cápsulas por toda parte.
- Título com frase de efeito. O título diz o que é ou o que aconteceu.
- Número grande sozinho. Número vem com a comparação ou com o que fazer.
- Tela vazia com desenho e parabéns. Diga o que vai aparecer ali e dê a primeira ação.
- Cor fixa no componente. Tudo sai das variáveis de `web/src/app.css`.

## Movimento
Curva `cubic-bezier(.22,1,.36,1)`. Espiar 200 ms, janela 280, gaveta 320, saída 140. O que muda de lugar anda até o lugar novo. Mudou em outra tela, uma onda passa por cima. Uma coisa viva por tela. `prefers-reduced-motion` desliga tudo.

## Papel
Marca Silvea em tinta, com só a gota em âmbar. Nome da clínica à direita, dados no pé. Sem caixa colorida: tem de sair igual em impressora preto e branco.
