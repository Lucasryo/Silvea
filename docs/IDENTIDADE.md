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

## Tela escura
Cada pessoa escolhe em Minha conta: Clara, que é o padrão, Escura ou Como o aparelho. Fica guardado no aparelho, e `web/public/tela.js` pinta antes do primeiro desenho. Vale só no sistema da clínica: site, televisão da sala, celular do paciente, painel da Silvea e tudo que é papel continuam claros.

- As cores estão em `web/src/escura.css`, com os mesmos nomes da clara. É carvão quente, nunca preto puro nem azul. O âmbar é o mesmo, com o mesmo texto em cima.

| Peça | Página | Janela |
|---|---|---|
| Papel | `#1b1a18` | `#23211f` |
| Névoa | `#252321` | `#2e2c29` |
| Bandeja, o recuo | `#131211` | `#1a1917` |
| Linha e linha forte | `#302e2b` e `#4a4642` | `#383531` e `#55504b` |

- Letra: `#f2f0ec`, `#bfbbb4` e `#a39f98`. Feito `#cbc7c0`, atenção `#f29a6b`, crítico `#ff9a9f`, cada um com o fundo suave dele. A pior letra dá 5,2:1, e as pastas, clareadas, passam de 5:1.
- No escuro a sombra não separa: a janela é mais clara que a página e tem um fio em volta.
- Fundo de cartão é `var(--papel)`, nunca `#fff`. Letra em cima do âmbar é `--sobre-cor`, nunca `--tinta`, que aqui é clara.
- Um tom que só existe num desenho fica com a cor da clara ao lado: `var(--fio, #cfcfcb)`. A escura define `--fio`, e a clara não muda.
- `.sempre-claro` guarda as cores claras numa peça: a folha mostrada na tela, o visor de exames, a câmera, o vídeo e a carteirinha.
- `escura.css` vale só em `screen`: a impressão sai sempre clara.

## Ícone
- **Onde há palavra, não há ícone.** Menu, botão, aba, linha de lista, etiqueta e aviso são só texto.
- Ícone entra em dois casos: quando ele é o botão inteiro (fechar, setas, busca, mais e menos, sino) e no aviso de alergia, por segurança. A seta de voltar pode ter o nome do lugar ao lado.
- Um tamanho e um traço só, dados por `Icone.svelte`. Todo botão que é só ícone tem `aria-label`.
- Ícone novo em `icones.ts` só depois de tentar com palavra.

## Peças
- **Barra lateral** de 204 px, só texto, com no máximo oito lugares. Parar o mouse num nome abre ao lado o cartão com as outras telas do lugar, quem vem agora e o que dá para fazer ali; ao trocar de nome, o cartão escorre. Fixar deixa até quatro telas à vista, por pessoa e por aparelho. No dedo é o primeiro toque; no teclado, a seta para a direita. Tela nova ganha lugar em `web/src/menu/lugares.ts`.
- **Em repouso, só o que se lê.** Numa lista, a ação da linha aparece com o mouse em cima ou com o foco, no lugar da hora ou do detalhe. No dedo ela fica à vista. O que aparece assim nunca é o único caminho.
- **A fala da profissão.** Título, botão, aviso, vazio e nome lido pelo leitor de tela trocam junto: `pal.` em frase nossa, `naFala` no texto que vem do servidor. Clínica sozinha não ouve falar de recepção, e quem não receita não lê a palavra receita. Tela comum se prova nas seis clínicas de exemplo, não só na médica.
- **Cada coisa num lugar só.** Uma pessoa ou um aviso não se repete em dois cartões da mesma tela.
- **Cabeçalho** de 60 px com o nome da tela: a tela não repete o próprio nome em letra grande.
- **Faixa de ferramentas** logo abaixo, 54 px: filtro à esquerda, ação principal à direita. O que se usa pouco mora nos três pontos, por extenso.
- **`.bandeja`** (`header` e `.miolo`) para número e resumo: moldura cinza com rótulo pequeno, miolo branco.
- **`.tabela`** para tudo que é lista de verdade: cabeçalho discreto, linha de 46 a 52 px, etiqueta de estado, ação no fim da linha. Lista com mais de dez itens não vira cartão.
- **Seleção em lote**: marcou uma linha, sobe uma barra no pé com quantas são e o que dá para fazer.
- **`.abas`** com traço âmbar embaixo para as partes de uma mesma coisa.
- **Capa** (`<Pop capa="ficha">`, lista em `web/src/pecas/capas/capas.ts`): foto da natureza emoldurada no alto e, sobre ela, a miniatura viva do que vai acontecer. Vai em toda janela de criar, configurar, concluir e explicar. Não vai no que é pequeno e rápido (calendário, menu, escolha de uma linha), no que mostra um item já aberto, nem no que é sério: cancelar, desfazer, conflito, alergia e dado de saúde. Cada assunto tem a sua luz: mar é agenda, lago é gente e celular, luz na água é papel, tarefa e assinatura, praia é dinheiro, serra é regra e número, nuvem é aviso, arquivo, estoque e aparelho. O título fica embaixo da foto, nunca em cima. A miniatura conta a história uma vez, em menos de cinco segundos, e para. Conteúdo comprido afina a foto sozinho, de 156 para 84 e depois 60 px, mas ela nunca some: a mesma janela tem capa sempre. A miniatura fala da profissão: o vulto é de gente, e de cão e gato na clínica de animal, e a comida é um prato. Ela nunca mostra dado de saúde nem nome de paciente. Foto nova só com licença de uso comercial, escrita em `capas/ORIGEM.md`.
- **Janela no centro** para criar e para decidir. **Gaveta** à direita para ver e mexer num item sem perder a lista. Formulário curto nunca abre em gaveta, onde sobraria vazio. Fluxo comprido tem passos no alto.
- **`.valor`** para dinheiro grande, com o cifrão em `small`.
- **Etiqueta** de raio 6, nunca cápsula. Estado tem sempre palavra, nunca só cor.

## Medidas
- Inter, 14 px no corpo e 13 no apoio. Título da tela 21. Números com a mesma largura.
- Raio: `--r-p` 7, `--r` 9, `--r-g` 14, e 20 no pop-out. Alvo `--alvo` 34 no mouse e 44 no dedo, sozinho. Botão `.bt`, principal `.bt.tinta`.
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

## E-mail
Um desenho só, em `servidor/crates/plataforma/src/cartas.rs`: a gota, a capa (um pedaço da nossa tela sobre a foto), um assunto, um botão âmbar e o motivo de a mensagem ter chegado.

- Código, botão e dado são texto. Com a imagem bloqueada a mensagem continua inteira, e a versão em texto nasce do mesmo bloco.
- A capa é igual para todos: nela não entra nome, dia, hora, valor nem código. Nada mede quem abriu ou tocou. Assunto sério, como falha e cancelamento, não leva foto.
- Para endereço que ainda não foi confirmado não vai nome de pessoa nem de clínica.
- Sem script e sem letra de fora. O GIF toca uma vez e começa pela cena pronta. No escuro valem as cores da tela escura.
- Capa nova: `ferramentas/correio.js`, com nome de arquivo novo. O antigo fica, porque mensagem já entregue ainda pede por ele.
