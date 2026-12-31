# Silvea: regras do projeto

Sistema multi-clínica para clínicas brasileiras, com a marca Silvea na tela e no papel. Não há white label: da clínica entra só texto (nome, endereço, registros). Responda em português do Brasil, curto e direto.

## Passos que andam juntos
Mexeu no arquivo da esquerda, a tarefa só acaba com o da direita mudado também, mesmo que o pedido só fale de um lado. Cada par destes já deixou o CI vermelho mais de uma vez.

| Mexeu em | Mude também |
|---|---|
| `web/src/acesso/historico.ts`, ou ação nova em `auditoria` | a mesma frase nos dois: `historico.ts` para a tela e `fez`, em `servidor/crates/relatorios/src/palavras.rs`, para o papel |
| `servidor/crates/nucleo/src/permissao.rs` | `web/src/acesso/permissoes.ts`: mesmo nome, mesmos cargos |
| `tracing::warn!` ou `error!` novo no servidor | `web/src/plataforma/explica.ts`: uma regra de `TAREFAS` que case com a frase e não seja a última |
| Rota que grava | `ROTAS` e `ACOES` no `desfazer.rs` da área, a linha em `docs/DESFAZER.md` dizendo como volta (o teste `cobertura.rs` cobra), o contrato em `docs/API*.md` e o teste, com o vizinho |
| Tabela nova | `clinica_id`, `proteger('x')`, `VAI` ou `FICA` em `servidor/crates/cadastro/src/levar.rs`, e `captura('x')` com `Tabela::nova("x")` no `desfazer.rs` da área, ou o motivo em `FORA_DO_DIARIO`, em `servidor/silvea/src/cobertura.rs`. Com `paciente_id`, também `entra_no_paciente('x')`, depois dos gatilhos |
| Defeito | o teste que falhava antes |

## Antes de dizer que acabou
- Passe `git status` por essa tabela, linha por linha: o que está na esquerda tem o par na direita? O que faltar, faça agora, não deixe como aviso no relatório.
- Rode `node ferramentas/ci/confere.mjs`, que leva um segundo. Mexeu em Rust, `cargo fmt`; mexeu em tela, `npm run check`, `npm run build` e `npm run peso`.
- Leia o resultado e só então envie, em outro comando. `;` e `| tail` escondem a falha. Conferência que morreu ou não rodou não passou: não envie, diga o que faltou.
- Comando demorado vai em segundo plano, e o aviso chega sozinho. Nada de `sleep` nem de reler a saída.
- No navegador, liste os botões antes de clicar, com prazo de 3 segundos, e leia a captura só na mensagem seguinte à que a cria.

## O sistema
- `servidor/` em Rust, `banco/` em Postgres, `web/` em Svelte 5. O `prototipo/` é o desenho de antes, não vai para o produto.
- Antes de mexer, leia `docs/CONSTRUCAO.md` (regras e CI), `docs/OTIMIZACAO.md` (metas), `docs/API.md` e `docs/API-GESTAO.md` (contrato), `docs/PLANO.md` (ondas) e `docs/ARQUITETURA.md`.
- Muitas clínicas no mesmo banco: `clinica_id` em toda tabela, `proteger()` e `App::tx`. Rota nova tem teste de vizinho.
- Antes de enviar, rode `node ferramentas/ci/confere.mjs`: em um segundo diz o par que faltou (tabela, rota, permissão, frase, aviso).
- Migração é só acréscimo, com número na sequência. Mexeu em `banco/migracoes`, toque em `servidor/crates/nucleo/src/banco.rs` para compilar com ela.
- Skills em `.claude/skills` (`ORIGEM.md` diz qual usar quando): duas de movimento, para o site e a divulgação (pedido do cliente em 27/12/2026), e 36 de auditoria. As de auditoria servem para relatório com prova; o que está certo ou consertado fica em `docs/AUDITORIA.md`. Falha aberta não se escreve aqui.
- Quatro agentes em `.claude/agents/`: `alicerce`, `agenda`, `clinico`, `telas`. Cada um só edita a própria área; a sessão principal junta e faz o commit.
- Rodar: Postgres 16 no ar, `cd servidor`, `cargo run -p silvea -- migrar`, `psql < ../banco/exemplo.sql`, `psql < ../banco/exemplo-historia.sql` (dois meses de passado, para relatórios e direção), `psql < ../banco/exemplo-areas.sql` (as clínicas de cada profissão: Horta, Ipê, Quintal, Vértice e Alva), depois `exemplo-para-casa.sql`, `exemplo-nutricao-fora.sql`, `exemplo-veterinaria-funda.sql`, `exemplo-contas.sql` e `exemplo-dinheiro.sql`, `psql < ../banco/exemplo-painel.sql` (dez clínicas e um dia de movimento, para o painel), `cargo run -p silvea`. Endereço `http://lumiar.localhost:8081`, painel da Silvea em `http://painel.localhost:8081` (precisa de `SILVEA_COFRE`), senha dos exemplos em `banco/exemplo.sql`.

## Regra principal: inovar sempre
Antes de desenhar tela ou recurso, pesquise o design mais recente no mundo e escolha uma solução atual, não a padrão. Pergunta de corte: isso existe igual em qualquer SaaS? Se sim, repense. O cliente pede MUITOS pop-outs e cartões animados, 3D onde ele explica algo, e IA com controle.

## Decisões tomadas
- Nome: Silvea (antes Seiva). Falta análise de marca por advogado e registrar o domínio.
- Infusão é módulo opcional, desligado por padrão. O centro é agenda, atendimento, paciente e gestão.
- Funcionalidades entram por módulos com feature flags: por clínica, por cargo, em teste e por porcentagem.
- O painel da Silvea (`web/src/plataforma`, `servidor/crates/plataforma`) manda no que cada clínica alcança: plano, exceção com ou sem prazo, aos poucos e parada em todas com motivo. Dentro do que alcança, quem liga é a gerência. O painel nunca lê paciente, prontuário nem agenda. Quem assina é cobrado sozinho pelo fornecedor; de quem não assina, a cobrança só registra. Ninguém é suspenso sozinho: depois de 7 dias sem pagar (pedido do cliente em 30/12/2026) uma pessoa da Silvea pode marcar só para leitura, que vale de madrugada, e pagando volta sozinho. O painel também manda no site (pedido do cliente em 31/12/2026): nome, tamanho, preço, recurso, frase, ordem e destaque de cada plano mudam lá e aparecem no site, na abertura e em Meu plano na visita seguinte. O servidor escreve isso na página (`servidor/silvea/src/vitrine.rs`), e `web/src/vitrine/no-site.json` é só a reserva para quando o banco não responde.
- O painel é também o console de operação: visão geral, erros agrupados, registros, caminhos, alertas com incidente e página pública `/situacao`, auditoria com selo, acessos, papéis e chaves de leitura. Texto que vai para lá passa por `nucleo::diario`, que tira aspas e números. Botão que o papel não alcança não aparece (`web/src/plataforma/posso.svelte.ts`), e o servidor recusa do mesmo jeito.
- O dia de quem atende abre no alto de Hoje, com Atender em cada paciente (`MeuDia.svelte`). A tela Atendimento, sem ninguém aberto, mostra a mesma lista.
- Mapa do corpo é 3D de verdade, com modelo anatômico, seletor de órgãos e de regiões. Já está no Atendimento, no lugar do mapa plano.
- Evolução é uma caixa grande de texto livre, para escrever ou ditar, sem campo nem título de Queixa, Exame e Conduta: médico não usa (pedido do cliente em 22/12/2026). Só o texto é obrigatório para encerrar. Texto antigo com títulos continua lido em partes. O ditado usa a voz do navegador, módulo `ditado`. Lacuna `___` anda com F2, `/` abre frases. A Silvea lê o texto por regras e liga a frase à ação na margem, sem fazer nada sozinha. O que falta aparece no rodapé, ao lado de Encerrar.
- O corpo vem do BodyParts3D, licença CC BY-SA 2.1 JP. O crédito na tela é obrigatório. Ver `ferramentas/modelo/ORIGEM.md`.
- Arcada dentária em 3D é módulo opcional para clínicas odontológicas, ao lado do Odontograma. A clínica de exemplo é a Aroeira.
- Na arcada, a boca abre como um livro: fechada, aberta e mapa são três paradas do mesmo movimento. Tocar num dente mostra raiz, faces e caminhos com preço; o caminho aparece no dente antes de escolher. O plano é uma linha do tempo: arrastar muda a boca a cada visita. Sugestão de caminho e leitura do ditado são por regras (`caminhos` e `entende` em `arcada_dados.py`).
- A UI se baseia na do salte.app: estrutura, densidade e padrões de peça. Cor, marca, texto e assinatura são nossos, em `docs/IDENTIDADE.md`. Nada de logo, imagem, texto ou arquivo deles no repositório.
- Cada profissão tem o seu sistema (pedido do cliente em 22/12/2026). O tipo da clínica e o jeito, sozinha ou com equipe, são escolhidos no painel da Silvea, na venda. A pessoa entra e já encontra o menu, o Hoje, a consulta, as palavras e os papéis da profissão dela. Áreas em `nucleo/src/areas.rs`, contrato em `docs/API-AREAS.md`. Área médica e odonto não notam diferença.
- A peça central é `web/src/areas/sistemas.ts`: diz o menu e as partes da consulta de cada profissão. Ferramenta nova de profissão entra ali e em `areas/atendimento/ParteAberta.svelte`, dentro da consulta, nunca como tela solta. Quem atende vê a própria área; quem não atende vê as da clínica.
- Uma profissão não vê nada da outra (pedido do cliente em 23/12/2026): só o essencial é comum (agenda, cadastro, documentos, dinheiro, segurança). O módulo diz a quem serve em `nucleo/src/modulos.rs` (`.de(...)`), e o servidor recusa mesmo ligado. Receita de remédio só existe na médica, odonto e veterinária: estética não receita (pedido do cliente em 23/12/2026). A psicologia tem Prescrições (`areas/cuidado`, coluna `cuidado` de `receitas`): prática, orientação e encaminhamento, com PIN e papel. Psicólogo não prescreve remédio por lei, e o servidor recusa nome e dose. Palavra que muda por profissão vem de `areas/palavras.svelte.ts`.
- Menu enxuto (pedido do cliente em 25/12/2026): no máximo oito lugares, e o resto aparece ao passar o mouse. Tela nova entra em `web/src/menu/lugares.ts`, nunca solta. Em lista, a ação da linha também só aparece com o mouse, o foco ou o dedo, e nada se repete em dois cartões da mesma tela.
- Pop-out com capa (pedido do cliente em 25/12/2026): foto da natureza e miniatura viva em toda janela de criar, configurar, concluir e explicar, `<Pop capa=...>`. Ela afina, mas nunca some. Regras em `docs/IDENTIDADE.md`, fotos CC0 com origem em `web/src/pecas/capas/ORIGEM.md`. Nada de foto de outro sistema.
- Serviços e preços é uma tela só, no menu de toda clínica (`web/src/precos`, `telas/Servicos.svelte`): com hora marcada, cobrados à parte, convênios e reajuste com prévia.
- Consulta não é tudo igual (pedido do cliente em 26/12/2026): cada serviço tem nome, especialidade, quem faz e preço, e o preço pode mudar por pessoa. Marcar mostra o serviço e quanto sai antes de confirmar (`agenda/Servico.svelte`, `agenda/QuemPaga.svelte`, `GET /agenda/precos`).
- Convênio se escolhe numa lista, nunca se escreve (pedido do cliente em 26/12/2026): `convenios/Escolhe.svelte` em toda tela, `pacientes.convenio_id` no banco. A página de cada um, `/convenios/{id}`, tem extrato, consultas, regras e cadastro. Texto antigo se liga em Convênios. Pagar particular só desta vez é do horário (`compromissos.particular`), não da ficha.
- Endereço sai em toda receita e prescrição, e entra no documento por `[endereço do paciente]`. Atestado não leva, porque vai para o patrão. No animal, sai o do tutor, com nome e CPF. O que falta na ficha a Silvea avisa (`cadastro/Falta.svelte`) e nunca trava.
- Nutrição e psicologia nascem no jeito sozinha, sem recepção, recados nem salas. A nutricionista atende também grupos de academia e empresas de alimento, com visita técnica. O controle diário da cozinha é do Bopra.
- Peças em 3D: corpo e arcada (médica e odonto), corpo que muda com as medidas (nutrição, `areas/nutricao/corpo`), cão e gato (veterinária), a casa por cômodos (terapia ocupacional, `areas/comodos`, desenho nosso). A fono tem o corte da boca à garganta (`areas/garganta`), com as consistências da IDDSI: número e nome não mudam, e o crédito na tela é obrigatório. A origem e a licença de cada malha ficam em `ferramentas/modelo/ORIGEM.md`.
- Link do celular: gente abre com a data de nascimento, animal abre com os 4 últimos números do telefone do tutor. Visita técnica fecha com PIN.
- A Silvea se instala no aparelho pelo navegador (`web/public/sw.js`, `nucleo/app.svelte.ts`, `/app.webmanifest`). O `sw.js` nunca guarda nada: só mostra a página de sem internet. Arquivo que sai do sistema passa por `guardaNoAparelho`, porque o iPhone instalado não imprime nem baixa como os outros. Paciente continua no link.
- O aplicativo do Android é só para quem atende (`aplicativo/android`, Kotlin com Compose, `docs/ANDROID.md`): nativo é o dia, a digital, o papel, a câmera e o ditado; o resto são as telas de `web/` por dentro, com a mesma sessão. Tela nova não entra no aplicativo. Mexeu em `web/src/nucleo/noapp*`, mexa em `dentro/Ponte.kt`. Mudou cor em `app.css`, mude em `desenho/Tema.kt`. iPhone vem depois, em Swift, com a mesma divisão.
- O site (`web/src/vitrine`, texto em `web/ferramentas/site-conteudo.mjs`) é branco e claro, com paisagens, planos e o caminho até abrir a clínica em `/abrir` (pedido do cliente em 27/12/2026, no lugar da imersão em 3D, que ficou feia; a régua de acabamento é o salte.app). A frase é "Você pede. A Silvea faz.", com o Assistente trabalhando no topo; "o sistema que fala" com a profissão trocando foi recusado. Fala da IA, das coisas boas e da diferença entre os planos (pedido do cliente em 27/12/2026). Por enquanto, o site conta só o que já funciona: fala do Assistente, e a IA que ouve a consulta, organiza as anotações ou liga Claude e ChatGPT volta ao texto quando estiver ligada e provada (decisão da Nina em 27/12/2026, que o cliente ainda pode mudar). Cada profissão tem a sua foto (`web/src/vitrine/oficios`), e cada guia a do assunto dele (`web/src/vitrine/guias`), nunca paisagem (pedido do cliente em 27/12/2026). Cada profissão tem também a sua página e a sua peça, fotografada do sistema por `ferramentas/vitrine_pecas.js`; a paisagem fica atrás do Assistente. Frase nova passa pelo motor em `promessas.test.ts`. Como funciona por dentro não se conta, porque concorrente lê. Botão e cartão de plano têm cor: o de começar é âmbar cheio, e o segundo botão e os planos levam borda âmbar (pedido do cliente em 27/12/2026). Nada de número, cliente ou depoimento inventado. Planos, preço, faixa e janela de promoção vêm do painel e nunca ficam no repositório, que é público (pedido do cliente em 30/12/2026). Número de pessoas e nome de plano nunca se escrevem à mão numa página: `agora()`, de `web/ferramentas/site-agora.mjs`. Os termos são `web/src/vitrine/termos.json`, o mesmo arquivo que a clínica aceita: mudou uma palavra, mude a versão. Quem procura um sistema vem antes de qualquer artigo, e cada página responde a uma busca só (pedido do cliente em 29/12/2026): as três de sistema estão em `web/ferramentas/site-sistemas.mjs`. O endereço é limpo, `/sistema-para-clinica-odontologica/`, servido por `servidor/silvea/src/site.rs` só no domínio principal, com mapa, `robots.txt` e `llms.txt`; clínica, painel e abertura ficam fora da busca. Guias em `/guias/` (`web/ferramentas/site-guias.mjs`) respondem na primeira frase, com a norma ao lado: só entra o que foi lido no texto dela, e mudou a regra, muda o guia e a data. Os artigos moram em `web/ferramentas/artigos`, e tema repetido leva ao que já existe por `web/ferramentas/site-desvios.mjs` (pedido do cliente em 29/12/2026, sem esperar advogado nem profissional de saúde): artigo de cuidado não traz dose, técnica, conduta, intervalo nem sinal de alerta. Regras em `docs/PRODUTO.md`. Faltam o número em `contato.ts` e o domínio.
- Clínica sozinha guarda CPF no lugar do CNPJ, e ele não sai em papel.
- O mapa das relações da psicologia é como a anotação sigilosa: só quem escreveu abre, e não vai para o papel nem para a busca.
- A mensalidade da Silvea é cobrada pelo Stripe (decidido pelo cliente em 30/12/2026, no lugar de "a instituição fica por último"; Asaas não entra). O cartão é digitado na página dele e nunca passa por aqui. Não há teste grátis: quem vem pelo site escolhe o plano, preenche a clínica, paga e só então usa, com 7 dias para pedir tudo de volta, que uma pessoa devolve no Stripe (pedido do cliente em 30/12/2026). Convite pode ter dias grátis ou cobrança combinada à parte. Cupom dá desconto por alguns meses, e no fim o preço cheio volta sozinho no Stripe. A assinatura é só mensal, e trocar de fornecedor é escrever outro arquivo ao lado de `servidor/crates/plataforma/src/assinatura/stripe.rs`. Quem decide se pagou é a pergunta ao Stripe: o aviso dele só apressa, e a volta do navegador não libera nada. A ligação de cada clínica com o banco dela é outra coisa, e está logo abaixo.
- O Pix se confirma sozinho pelo banco da própria clínica (pedido do cliente em 25/12/2026): a gerência escolhe o banco numa lista, em Dados da clínica, e liga a conta dela. A lista é `banco/quais.rs`: quem segue o padrão do Banco Central muda só o endereço, e quem tem API própria ganha um tradutor, como `mercado_pago.rs` (pedido do cliente em 26/12/2026). Endereço só vem pronto se foi conferido na documentação do banco; nos outros a gerência cola o que o gerente mandou, e a Silvea testa ao ligar. A logo de cada banco aparece só nessa tela, sem mudança (pedido do cliente em 26/12/2026), com origem em `web/src/pix/marcas/ORIGEM.md`. O QR nasce no banco, com o valor travado, e morre quando a conta fecha de outro jeito (`codigos.rs`); se o banco não cria, sai o da chave. A Silvea só cria, consulta e cancela cobrança: nunca manda nem devolve dinheiro, e nada do paciente vai para o banco. Chave de teste só em localhost. Código em `financeiro/src/banco` e `web/src/pix/Banco.svelte`, módulo `pix_automatico`. Só dá baixa sozinho quando o código é nosso. Pagou a menos, entra o que veio e o resto fica numa conta aberta (`resto_de`); pagou a mais, a sobra é crédito da pessoa (`credito_de`), pedido do cliente em 25/12/2026. Pix direto pela chave aparece em Últimos Pix (`caixa/PopUltimos.svelte`), e quem diz de qual conta é, é gente. O resto vai para conferir no Caixa. É a única exceção à confirmação humana de pagamento.
- O dono tem outro produto, o Bopra (bopra.com.br), para a nutricionista responsável técnica de cozinha. A Silvea é para o consultório: não repetir o Bopra aqui. Dele veio o princípio da Vigilância em dia.
- Servidores: um sistema geral, uma segunda máquina com o banco repetido e troca confirmada por gente, cópia em outra empresa. Máquina só de uma clínica apenas por contrato ou tamanho. IA por fornecedor, atrás de porta trocável.
- Preço não se escreve neste repositório, que é público. Cada recurso responde: quanto isto devolve para a clínica e quanto trabalho tira de alguém?
- A TACO (596 alimentos) está em `banco/catalogo`, com a origem ao lado. A TBCA é paga: não entra.
- Em clínica de animal, a ficha do paciente é o animal e os contatos são do tutor. Animal, vacina e sessão usam as mesmas telas com a palavra trocada (`web/src/areas/palavras.svelte.ts`).

## Design system
Vale `docs/IDENTIDADE.md`, com as variáveis em `web/src/app.css`. Em resumo:
- Limpo primeiro: branco, preto e cinza neutros. Verde não existe no sistema (pedido do cliente em 22/12/2026).
- A cor da gota, âmbar #F9B52B, é botão principal, seleção, progresso, o agora e todo movimento. Texto em cima dela é tinta #1D1608, nunca branco. Âmbar nunca é cor de letra no branco.
- Onde há palavra, não há ícone. Ícone só quando ele é o botão inteiro e no aviso de alergia. Um tamanho e um traço só (`Icone.svelte`).
- Cada profissional tem a cor da sua pasta (`--pasta-1` a `--pasta-8`), só na barra de 3 px. O cartão é branco.
- Tinta #17181A, texto 2 #54565A, texto 3 #6C6E72. Névoa #F8F8F7, bandeja #F5F5F4, linha #ECECEA, linha forte #DCDCD9.
- Estados: feito em cinza #45474B, atenção em cobre #A5430B, crítico #BD2130, cada um com o fundo suave. Nunca só cor.
- Fonte Inter, 14 no corpo. Raio 7, 9 e 14. Alvo de 34px no mouse e 44px no dedo, contraste mínimo 4,5:1.
- Tela escura (`web/src/escura.css`): cor sempre por variável, nunca `#fff` escrito. Folha, exame e vídeo levam `.sempre-claro`.
- Texto sem travessão, sem jargão, sem emoji.
- O `prototipo/` ficou com o visual antigo: vale pelo comportamento, não pela aparência.

## Movimento
- Curva única `cubic-bezier(.22,1,.36,1)`: sai rápido, assenta devagar, como líquido.
- Espiar 180 a 220ms, modal 280ms, gaveta 320ms, saída 140ms.
- Nascer da gota: pop-out grande começa como a gota âmbar no ponto do clique e se abre em cartão. Ver `c3Gota` em `Corpo3D.dc.html`.
- Cartões entram em cascata, levantam no hover e abrem a partir de si mesmos. Um cartão vivo por tela. Conclusão tem comemoração.
- Esc fecha, foco visível, `prefers-reduced-motion` desliga tudo sem esconder nada.
- Ação que não dá para desfazer pede PIN e motivo.

## IA
- Dentro da tela, no ponto da decisão, nunca um chat ao lado de outra tela. A conversa tem lugar próprio, o Assistente (pedido do cliente em 25/12/2026).
- Assistente (`web/src/assistente`, `telas/Assistente.svelte`): a frase vira cartão que se confere, e o que saiu fica como canhoto, com comprovante e Desfazer. Quem faz é sempre `web/src/faz`, pelas rotas de sempre e com a permissão da pessoa. Sozinho, só marcar, remarcar e lembrete, e só com tudo dito e com volta (`regra.ts`). Papel assinado, dinheiro, estoque e mensagem pedem o toque. As regras leem primeiro; a IA só lê o que elas não entendem, não executa nada, e o cartão dela sempre espera. Pedido novo entra em `faz/entende.ts` e `faz/regras.ts`: vale no Ctrl K e no Assistente, e no `FAZ` de `servidor/crates/ia/src/conversa.rs`.
- A gota (`assistente/GotaViva.svelte`) fica no canto de toda tela e voa para o centro do Assistente, já sabendo de quem é a ficha aberta (pedido do cliente em 25/12/2026). Vazio, ele é só a gota, uma pergunta, a caixa, os atalhos e três ideias, no painel de cantos redondos com foto (`Palco.svelte`; fundo, nome, atalhos e Conferir tudo antes moram em `assistente_jeitos`, pedido do cliente em 25/12/2026). Toque em atalho sem nada escrito na hora sempre espera outro toque. O pedido se lê como frase, e cada parte dela se troca num toque (`FraseViva.svelte`, ordem das palavras em `monta.ts`). O movimento está em `envio.ts`, `Pensa.svelte`, `Frase.svelte` e nos jeitos da `GotaViva`: só em fala nova, nunca segura a resposta, a etapa escrita é a verdadeira e número não conta. `@` aponta a pessoa (`Escreve.svelte`): vale só naquela frase, e o nome curto é o que as regras e a IA leem. Pergunta de remédio e de pessoa se lê pela frase inteira em `pergunta/dito.ts`, responde em `remedio.ts` e `pessoa.ts`, e o que sai da ficha não fica guardado na conversa (`clinica`). Remédio nunca diz dose, nem que pode, nem interação. Pix pela conversa é `faz/cobra.ts`; quem dá baixa é gente. O motor desce depois (`motor.ts`): nada que entende ou faz entra direto na tela, senão ela passa do peso.
- Mostra o que vai fazer, por quê e a certeza; a pessoa aprova, ajusta ou recusa, e pode desfazer.
- Texto que a IA ajudou a escrever diz isso no prontuário (`atendimentos.ajuda_ia`, `ia/src/ajuda.rs`, `web/src/ia/ajuda.ts`), na tela, no papel e no que o paciente leva, e entra no resumo que tranca. Caminho novo de texto da IA para o prontuário passa por ali. Contar ao paciente é um toque, lembrado só na médica, e nunca trava.
- Clínico: sugere, nunca diagnostica. Quem decide e assina é a pessoa. Pagamento com confirmação humana, menos o Pix que o banco da clínica confirma e a mensalidade da Silvea, que o fornecedor confirma.

- Fornecedor: `claude.rs`, ou `aberto.rs` com `SILVEA_IA_ENDERECO` (DeepSeek, Qwen, Mistral, máquina nossa). Escolha só depois da prova das vinte frases, `servidor/crates/ia/tests/prova.rs`. Dado de clínica não vai para a API da própria DeepSeek, que guarda na China e pode treinar com ele: modelo aberto, só hospedado no Brasil.

## Protótipo (`.dc.html`)
Só para quem for mexer em `prototipo/`. Tela do produto é Svelte, em `web/src`.
- `{{ caminho }}` é só busca pontilhada, nunca expressão. Calcule em `renderVals()`.
- `<sc-if value>`, `<sc-for list as>`, `<dc-import name="Menu">`. Lógica em `class Component extends DCLogic`, JS clássico.
- Componentes compartilhados: `Menu`, `Pessoa` (cartão ao passar o mouse no nome), `Bolsa`.
- `Corpo3D.dc.html` é gerado: edite `ferramentas/corpo3d.py`, `corpo3d.js` e `corpo_dados.py` e rode `python ferramentas/corpo3d.py` na raiz. `modelo3d.py` só refaz a malha.
- `Arcada3D.dc.html` é gerado: edite `ferramentas/arcada3d.py`, `arcada3d.js` e `arcada_dados.py` e rode `python ferramentas/arcada3d.py` na raiz. `dentes3d.py` só refaz a malha. `lib3d.py` serve às duas peças: mudou nela, rode os dois geradores. Aceita `cor` e `suave` da clínica.
- Em outra tela: `<dc-import name="Corpo3D" modo="peca" altura marcas exame pedido avisa>`. `avisa(resumo)` conta dores e achados a cada mudança; `pedido` (objeto novo) aceita `{marcas, exame}`, `{abre}`, `{orgao}` ou `{grande: true}`. Não ponha `transform` em volta: o painel grande é fixo na janela. Exemplo em `Atendimento.dc.html`.
- Nome de prop de `dc-import` é sempre uma palavra minúscula.
- `prototipo/support.js` é só o visualizador local, simplificado. Redesenha só o que mudou: foco, texto digitado e animação ficam. A prancha no claude.ai usa outro motor.
- Tela de sistema: 1440x960 no estado inicial, sem rolagem lateral em 500px.

## Dados fictícios
Dia: segunda, 21/12/2026, 10:20. Equipe: Dra. Marina Falcão, Dr. Davi Arantes, Enf. Paula Reis, Bia Moura (recepção), Nico Tavares (financeiro), Sofia Lins (gerência). Nair Coelho, 58 anos, alergia a penicilina, em consulta. Na Quintal, veterinária: Dra. Yara Monte. Na Horta, nutrição: Lia Prado. Na Ipê, psicologia: Inara Veiga. Na Vértice, reabilitação: Caetano Brito. Na Alva, estética: Dra. Noemi Prata. Na Aroeira: Dra. Tainá Rocha e Raul Pimenta, 41 anos; preços da arcada são exemplo. Nunca use dado de paciente real. Este repositório é público.

## Ver e testar
- `python -m http.server 8080` na raiz.
- `node ferramentas/ver.js Corpo3D saida.png "Coração"` clica nos botões pelo texto e captura (precisa de Playwright e do servidor no ar).
- `node ferramentas/volta.js 1440` e `390`: entra na clínica de cada profissão e abre todas as telas e abas, acusando erro. Mudou tela comum, rode em todas, nunca só na médica.
- `node ferramentas/evals/roda.mjs`: os esquecimentos que os agentes repetiram, refeitos com o Claude Code numa cópia descartável, com nota por script. Mexeu neste arquivo, em `.claude` ou numa instrução, rode antes e depois. Gasta cota da assinatura.
- `node ferramentas/assistente.js` (`LENTO=4` imita um celular simples): do Enter à resposta, quadros, memória e peso do Assistente. Mexeu nele, meça antes e depois.
- `node ferramentas/responsivo.js 390` (e `320`, `deitado`, `tablet`, `tablet-deitado`, `1280`): mede se cada tela cabe, com `dentro` para ficha e consulta abertas e `janelas` para os pop-outs. Sai com 1 se achar algo. Tela nova passa nos seis tamanhos.
- Mais de um agente na máquina: comando pesado vai por `ferramentas/agente/vez <comando>`. Um vigia do CI por commit, nunca `sleep` à mão.
- Procure com `git grep`: `grep -r` lê a pasta de compilação, de 18 GB.
- Prova avulsa no navegador: `require` de `ferramentas/agente/prova.js`, que diz os botões da tela quando o nome está errado.

## Estado
As telas do produto estão em `web/src`, todas no visual de `docs/IDENTIDADE.md`. O que entrou em cada onda e o que depende de contrato está em `docs/PLANO.md`; o que cada recurso faz, em `docs/PRODUTO.md`.

## Próximos passos
1. Pôr no ar: `entrega/instala.sh` faz tudo numa máquina nova (https, cópia contínua, vigia), e `entrega/ensaio.sh` prova do zero. A `main` publica a imagem do sistema e a do banco sozinha, depois dos testes (primeira vez em 23/12/2026). Falta servidor, domínio com `*.` e depósito das cópias em outra empresa.
2. Conferir com o mundo de fora: certificado A1 real no validador do ITI, uma nota no ambiente de teste do governo, uma chave Pix real, a API Pix de uma conta de empresa, impressora de folha e de bobina.
3. Leitura de profissional de saúde e de advogado: alergias, modelos de documento, termos, contrato do plano, licença CompartilhaIgual dos modelos em 3D e registro da marca.
4. Contratos: WhatsApp oficial, IA e transcrição, convênio (TISS).
