# Regras de construção

Valem para gente e para agente. Quem quebrar uma regra explica no pedido de mudança, ou muda a regra antes.

## Como o código se divide
- `servidor/`: Rust. Um programa só, dividido em áreas: `nucleo`, `identidade`, `agenda`, `clinico`. Área depende do `nucleo`, nunca de outra área. Se uma precisa da outra, conversa pelo banco ou por evento.
- `banco/migracoes/`: o esquema. `banco/exemplo.sql`: clínicas fictícias para desenvolver. `banco/exemplo-historia.sql`, depois dele: dois meses de passado. `banco/exemplo-painel.sql`: mais dez clínicas e um dia de movimento, para o painel da Silvea. Os três rodam quantas vezes for preciso.
- `banco/catalogo/medicamentos.tsv`: quase dois mil remédios dos dados abertos da Anvisa, com a folha certa de cada um. Quem grava é o `silvea migrar`. Para atualizar, baixe a lista de preços da CMED e rode `python3 -I ferramentas/anvisa.py TA_PRECO_MEDICAMENTO.csv`. As listas da Portaria 344 estão escritas no script e pedem conferência de farmacêutico antes de vender. Ao lado, `marcas.tsv` e `substancias.tsv` dizem o que cada marca registrada leva e em que folha sai, para o nome escrito à mão: saem de `ferramentas/marcas.py`, com a fonte e as exceções em `MARCAS-ORIGEM.md`. O servidor lê os dois na compilação.
- `web/`: telas em Svelte 5 e TypeScript, geradas como arquivos estáticos.
- `docs/API.md` é o contrato. Mudou a rota, muda o contrato no mesmo commit.
- `prototipo/` é a referência visual. Não entra no produto.

## Clínicas separadas
1. Toda tabela com dado de clínica tem `clinica_id` na frente da chave primária, das estrangeiras e dos índices, e passa por `proteger()`.
2. Todo acesso passa por `App::tx`. Nada de `app.banco` direto em rota de clínica.
3. A clínica vem do endereço, nunca do corpo do pedido.
4. Rota nova com id tem teste de vizinho: pessoa da clínica A pedindo o id da B recebe 404.

## Rotas
1. Primeira linha confere a permissão: `s.exige(Permissao::X)?`. Se é de módulo: `app.exige_modulo(&s, "id").await?`.
2. Use `Corpo`, `Busca` e `Caminho` do núcleo, que devolvem o nosso formato de erro.
3. Escrita recebe `versao` e faz `update ... where id = $1 and versao = $2`. Zero linhas: `NaoEncontrado` ou `VersaoAntiga`.
4. Quem cria pode mandar o `id` (uuid v7). Repetir o mesmo pedido devolve o mesmo resultado, sem duplicar.
5. Mudança grava `auditoria::registra` e `eventos::publica` na mesma transação.
6. O que não tem volta pede `pin` e `motivo`, conferidos no servidor.
7. Regra que não pode falhar mora no banco: choque de horário, documento assinado, histórico.
8. Lista sempre tem limite e cursor. Nunca `offset`.
9. Página que o servidor escreve e que deve abrir também no domínio principal entra em `silvea/src/site.rs`. Sem isso, ali ela é 404.

## Rust
- `unwrap`, `expect`, `panic`, `todo` e `unsafe` são barrados fora de teste.
- SQL é texto fixo com `$1`. Montar SQL com `format!` só com valor que nós geramos, com comentário do porquê.
- Nada pesado na linha que atende pedido: conta de mais de 1 ms vai para `spawn_blocking`.
- Transação curta: nunca espere rede, senha ou arquivo com ela aberta.
- Dependência nova precisa de motivo escrito. Primeiro veja se a biblioteca padrão resolve.
- Nomes em português, como no resto do projeto.

## Dado de saúde
- Registro do servidor não leva nome, texto clínico, CPF, e-mail nem corpo de pedido. Só ids.
- Ler prontuário também entra no histórico.
- Sugestão nunca decide: mostra o que é, por quê e a certeza. A pessoa aprova.
- Só dado fictício no repositório, que é público. Segredo nunca, nem de teste.

## Testes
- Rota tem teste com Postgres de verdade, pela `apoio::Banca`: caminho feliz, sem permissão e vizinho.
- Regra pura tem teste de unidade ao lado do código.
- Defeito corrigido ganha teste que falhava antes.
- Teste que falha às vezes é defeito. Não se pula nem se desliga.
- Mexeu em tela: `NODE_PATH=$(npm root -g) node ferramentas/robo.js --telas=agenda` anda por ela como cada cargo, nas cinco larguras e só com o teclado, num banco só dele, e sai com 1 se achar algo torto. Sem `--telas` vê o sistema inteiro. Fica fora do CI, que passa por todas as telas de outro jeito.

## Mais de um agente na mesma máquina
- Comando pesado (cargo, `npm run build`, vitest, navegador) vai por `ferramentas/agente/vez <comando>`: espera vaga e memória, na ordem de chegada. Uma compilação do zero chegou a 3,9 GB com 4 trabalhos, 1 GB por trabalho. Em 16 GB e 4 núcleos são 2 vagas; em 7,7 GB, 1 vaga e o cargo com no máximo 4 trabalhos.
- Um vigia do CI por commit (`gh run watch --exit-status`, em segundo plano). Nada de `sleep` com `grep` à mão: quem roda em segundo plano avisa quando acaba.

## Agente procurando e provando
- Prova avulsa no navegador usa `ferramentas/agente/prova.js`: acha o Playwright, entra na clínica e, se o botão não existe, para em 2 s dizendo os que existem e o caminho da foto. O modo de usar está no alto do arquivo.
- Procure com `git grep`, nunca `grep -r` na raiz ou em `servidor`: ele lê também a pasta de compilação, de 18 GB, e leva até 2 minutos no lugar de 0,02 s.

## CI
Nada entra na `main` com vermelho. `.github/workflows/ci.yml` corre em paralelo, e "Tudo verde" espera por todos:
1. **Regras da casa**: `node ferramentas/ci/confere.mjs`, um segundo. É a parte das skills de auditoria que uma máquina sabe conferir. Rode antes de enviar.
2. **Formatação e clippy**, sem aviso.
3. **Testes do servidor**, com Postgres. `ferramentas/ci/molde.sh` põe as migrações uma vez no molde do banco, e cada teste nasce pronto. São quatro máquinas, cada uma com os crates que `ferramentas/ci/parte.sh` diz: compila só o seu e roda todos juntos, com o nextest. Crate novo entra sozinho na última.
4. **Web**: tipos, testes, montagem e orçamento de peso.
5. **Montagem** (`monta.yml`): o servidor numa máquina e as telas em outra, uma vez só, para as migrações, a carga e as telas usarem. Quem precisar do sistema pronto num trabalho novo baixa daqui, em vez de montar de novo.
6. **Migrações e carga**: do zero, em cima do banco de antes, a cópia avulsa que sai e volta, e a versão curta do teste de 1200 pessoas, com limite de tempo de resposta. O nosso código vai sem otimização, então aqui ele responde mais devagar do que no ar, contra a mesma meta.
7. **Segurança**: dependência com falha conhecida e segredo no código.
8. **Telas** (`telas.yml`): sobe o sistema com os exemplos e passa pela clínica de cada profissão, no computador e no celular, com `volta.js` e `responsivo.js`. São seis máquinas, cada uma com um terço das pessoas, e nela os dois roteiros correm ao mesmo tempo. As capturas ficam guardadas só quando falha. Toda noite, na `main`, vão os outros tamanhos, as janelas e a consulta aberta. Antes deles vai a jornada, `ferramentas/jornada.js`, que grava de verdade: marca quem nunca veio, atende, receita dois remédios, recebe e confere o caixa do dia.

Ramo `claude/` roda só no envio, sem a `main` junto, e o pedido de junção não repete. As migrações dele se comparam sempre com a `main`, e não com o envio anterior. Antes de juntar, traga a `main` para o ramo, envie e espere "Tudo verde" nesse último commit; se ela andou depois disso, repita. Android e Ponte só olham os arquivos deles, e por isso rodam nos dois.

Fora do "Tudo verde", **Datas ruins** (`datas.yml`) roda toda noite, na `main`, os mesmos testes com o relógio do processo e o do Postgres em dia 1º, 15, 31 à noite, 29 de fevereiro, 1º e 4 de março e a última noite do ano. Avisa e não trava a entrega. O relógio do Postgres é o nosso, `ferramentas/ci/relogio.c`: muda só o dia e deixa os prazos de comando e de trava disparando na hora, o que o roteiro confere antes de começar. Para refazer uma data: `ferramentas/ci/noutra-data.sh '2027-03-01 00:20' <comando>`. Teste que depende do dia fixa o relógio, com `apoio::poe_relogio` e `Banca::acerta` no servidor ou `vi.useFakeTimers` nas telas, ou calcula o esperado pela regra.

Programa do Ubuntu num trabalho se instala por `ferramentas/ci/pacotes.sh`, que guarda os pacotes: o espelho às vezes anda tão devagar que segura uma máquina por minutos.

### Regra nova
- Fica em `ferramentas/ci`, num dos arquivos por assunto: `banco`, `servidor`, `telas`, `documentos`, `esteira` e `pares`, que é o que mora em dois lugares (tabela nova, rota que grava, permissão, frase, aviso) e avisa antes do teste de verdade, sem tomar o lugar dele. Lê texto, não instala nada e diz arquivo, linha e conserto.
- Entra só se pegar o erro e não acusar o que está certo. As duas coisas se provam em `prova.test.mjs`, que quebra a regra na memória. Falso alarme ensina a ignorar o vermelho.
- Se um teste ao lado do código dá conta, é lá que mora. Se pede julgamento, fica na skill.
- Exceção se escreve na lista da regra, com motivo. A que não serve mais também é acusada.

### Travas da esteira
A regra "Travas da esteira" cobra de todo trabalho novo:
- só leitura do repositório; escrever, só a entrega, e só no depósito de imagens;
- ação de fora presa pelo código do commit, com a versão ao lado;
- prazo em todo trabalho, e "Tudo verde" esperando por ele;
- nenhum segredo ao alcance de pedido de fora, e texto de pedido nunca escrito dentro de comando;
- arquivo baixado com a soma conferida.

## Entrega
- `ensaio.yml` monta as imagens de verdade, uma vez só, e roda nela os dois ensaios, `ensaio-reserva.sh` numa máquina e `ensaio.sh` em outra. As dependências do Rust são uma etapa à parte do `Dockerfile`, que só refaz quando muda um `Cargo.toml` ou o `Cargo.lock`. Na `main` a imagem sai com toda a otimização, igual à que vai para o ar; nos ramos, com menos, para o ensaio começar antes. O `entrega/ensaio.sh`: instala do zero, entra por https, troca de versão com gente usando, perde o depósito de cópias por alguns minutos, volta no tempo e perde a máquina. Vermelho ali é entrega quebrada, mesmo com o CI verde.
- A `main` verde gera uma imagem com o número do commit. Verde é o CI e o Ensaio: cada um que acaba pergunta pelo outro (`entrega.yml`), e commit que não mexe no que vai para a máquina conta com o último Ensaio da `main`. O servidor recebe só o programa pronto, nunca o código.
- Migração corre antes da troca e é compatível com a versão que está no ar: primeiro acrescenta, depois usa, e só numa entrega seguinte remove. Assim voltar atrás é ligar a imagem anterior. O `migrar` de uma versão aceita o banco de outra mais nova e diz isso no registro; se falta uma migração no meio das que ele conhece, para.
- Índice em tabela grande: `create index concurrently`, em migração própria. Parou no meio, rode `migrar` de novo: ele tira o que ficou pela metade e refaz (`migra`, em `nucleo/src/banco.rs`).
- Espera por outra empresa dentro de um pedido vai por `limites::la_fora`, sem transação aberta e com prazo próprio: devolve a vez da clínica e o relógio do pedido para.
- Migração que já foi para um servidor nunca é editada.
