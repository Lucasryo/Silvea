# Identidade da Silvea

A mesma em toda clínica, na tela e no papel. Da clínica entra só texto: nome, endereço, telefone, CNPJ, CNES e o registro de quem assina.

A regra de cima: **limpo primeiro**. Branco, preto e cinza fazem a tela. A cor da gota mostra onde agir. Se dá para tirar, tira.

## O que é nosso
1. **A cor da gota**, âmbar `#f9b52b`. É o botão principal, a aba aberta, a seleção, o progresso, o agora e todo movimento. Um botão âmbar por bloco, e só na ação que mais importa ali. Texto em cima dela é sempre `--sobre-cor`, nunca branco. Âmbar nunca é cor de letra no branco: não se lê.
2. **A gota no toque.** Onde o dedo encosta num botão nasce uma gota da nossa cor, que se abre e some. Um ouvinte só, em `web/src/pecas/toque.ts`.
3. **Pasta**: cada profissional tem uma das 8 cores, como lombada de prontuário na estante. É só a barra da esquerda, de 3 px. O cartão fica branco. Use `pasta(id)`, de `web/src/agenda/pasta.ts`.

## Cor
- **Verde não existe no sistema.** Nem na ação, nem no "feito", nem no papel.
- Feito fica quieto, em cinza. Cor de estado é só para o que ainda pede alguém: `--atencao` em cobre, `--critico` em vermelho. Sempre com a palavra junto.
- Link é tinta com um traço âmbar embaixo. Etiqueta âmbar clara é para o que acontece agora.
- Iniciais, contadores e bandejas são cinza. O tipo de atendimento nasce sem cor; a clínica põe se quiser.

## Ícone
- **Onde há palavra, não há ícone.** Menu, botão, aba, linha de lista, etiqueta e aviso são só texto.
- Ícone entra em dois casos: quando ele é o botão inteiro (fechar, setas, busca, mais e menos, sino) e no aviso de alergia, por segurança. A seta de voltar pode ter o nome do lugar ao lado.
- Um tamanho e um traço só, dados por `Icone.svelte`. Todo botão que é só ícone tem `aria-label`.
- Ícone novo em `icones.ts` só depois de tentar com palavra.

## Peças
- **Barra lateral** de 224 px, só texto, com Clínica, Dinheiro e Gestão. **Cabeçalho** de 60 px com o nome da tela: a tela não repete o próprio nome em letra grande.
- **Faixa de ferramentas** logo abaixo, 54 px: filtro à esquerda, ação principal à direita. O que se usa pouco mora nos três pontos, por extenso.
- **`.bandeja`** (`header` e `.miolo`) para número e resumo: moldura cinza com rótulo pequeno, miolo branco.
- **`.tabela`** para tudo que é lista de verdade: cabeçalho discreto, linha de 46 a 52 px, etiqueta de estado, ação no fim da linha. Lista com mais de dez itens não vira cartão.
- **Seleção em lote**: marcou uma linha, sobe uma barra no pé com quantas são e o que dá para fazer.
- **`.abas`** com traço âmbar embaixo para as partes de uma mesma coisa.
- **Gaveta** à direita (`Pop lado`) para criar, editar e ver detalhe sem perder a lista. Fluxo comprido tem passos no alto. Janela no centro só para decisão curta.
- **`.valor`** para dinheiro grande, com o cifrão em `small`.
- **Etiqueta** de raio 6, nunca cápsula. Estado tem sempre palavra, nunca só cor.

## Medidas
- Inter, 14 px no corpo e 13 no apoio. Título da tela 21. Números com a mesma largura.
- Raio: `--r-p` 7, `--r` 9, `--r-g` 14. Alvo `--alvo` 34 no mouse e 44 no dedo, sozinho. Botão `.bt`, principal `.bt.tinta`.
- Tamanhos: de 320 px a 1440, em pé e deitado. O que gruda no pé da tela para em `var(--menu)`, acima do menu de baixo. Campo usa letra de no mínimo `var(--campo)`, 16 no dedo, para o iPhone não dar zoom. Peça que mora em mais de um lugar olha o próprio espaço (`container-type`), não a tela. Prova: `ferramentas/responsivo.js`.
- Espaço de 4 em 4. Dentro 12 a 16, entre blocos 16, borda da página 20 por 24.
- Uma linha separa; sombra só no que flutua.
- Foco de teclado em tinta. Campo em uso: borda em tinta e halo âmbar.

## O que não fazer
- Desenho que precisa de explicação. A linha do dia no cabeçalho e a estante da entrada saíram por isso: se a pessoa pergunta o que é, não serve.
- Cartão dentro de cartão, tudo do mesmo tamanho, ícone ao lado de palavra, cápsulas por toda parte.
- Fundo colorido em cartão que não está acontecendo agora.
- Título com frase de efeito. O título diz o que é ou o que aconteceu.
- Número grande sozinho. Número vem com a comparação ou com o que fazer.
- Tela vazia com desenho e parabéns. Diga o que vai aparecer ali e dê a primeira ação. Nas telas principais o desenho é a própria tela, em silhueta e viva (`pecas/Previa.svelte`), nunca enfeite.
- Cor fixa no componente. Tudo sai das variáveis de `web/src/app.css`.

## Movimento
Curva `cubic-bezier(.22,1,.36,1)`. Espiar 200 ms, janela 280, gaveta 320, saída 140. O que se mexe e tem cor, tem a cor da gota: o toque, a onda de quem mudou em outra tela, o progresso e a comemoração. O que muda de lugar anda até o lugar novo. Uma coisa viva por tela. `prefers-reduced-motion` desliga tudo.

## Papel
Marca Silvea em tinta, com só a gota em âmbar. Nome da clínica à direita, dados no pé. Sem caixa colorida: tem de sair igual em impressora preto e branco.
