# Ligações com fora: contrato

A clínica liga a Silvea a outros sistemas sem pedir a ninguém, vê se está funcionando e desliga num toque. Servidor em `servidor/crates/ligacoes`, banco na `0072_ligacoes.sql`, telas em `web/src/ligacoes`. Permissão nova: `GerenciarLigacoes`, da Gerência.

Regras que valem para todas:
1. **Segredo entra e não volta.** Fica no cofre, com a clínica no assunto. A tela vê o fim dele, quatro letras.
2. **Endereço digitado não é de confiança.** Só https, só rede pública, sem seguir desvio, falando com o número de rede que foi conferido (`nucleo::saida`, a mesma dos canais do painel).
3. **Sai o mínimo.** O aviso leva ids e o que mudou. Nome e telefone só se a clínica marcar `leva_contato`. Texto clínico nunca sai.
4. **Nada disso para a clínica.** A ligação caiu, o trabalho segue, e a fila espera.
5. **Provar antes de valer.** Toda ligação tem Testar, e o resultado aparece em palavras.

## Central (módulo `api`, nome na tela "Ligações")
| Rota | O que faz |
|---|---|
| `GET /ligacoes` | `{itens: [{id, nome, texto, grupo, estado: ligada | desligada | com_problema | espera_contrato, saude: {certas, erradas, ultima_em, ultimo_erro}, precisa: [{campo, nome, ajuda, segredo}], campos, finais, final, parada, versao}]}`. `campos` traz o que não é segredo, `finais` o fim de cada segredo, `parada` o motivo quando a Silvea parou a ligação em todas, `saude` é das últimas 24 horas e nula em quem não usa. Grupos: `mensagens`, `dinheiro`, `agenda`, `site`, `automacao`, `dados` |
| `PUT /ligacoes/{id}` `{versao, campos, pin}` | Liga ou troca. `versao` 0 na primeira vez. Segredo em branco mantém o de antes. Hoje só `whatsapp_oficial` se liga por aqui: as outras têm tela própria, 409 `tem_tela_propria`, e as que esperam contrato respondem 409 `espera_contrato`. Na primeira vez volta também `chega: {endereco, verificacao}`, uma vez só: é o que se cadastra na Meta |
| `POST /ligacoes/{id}/testar` | `{certo, texto, passos: [{nome, certo, texto}]}` |
| `POST /ligacoes/{id}/desligar` `{versao}` | Apaga o segredo e o endereço de volta. A mensagem aprovada que não saiu continua na lista, para alguém mandar por fora |
| `GET /ligacoes/registro?ligacao&situacao&cursor` | `{itens: [{id, quando, ligacao, sentido: saiu | entrou, o_que, situacao: certa | errada | espera, status, ms, tentativa, erro, proxima_em}], cursor}`, 30 dias |

Do começo: `chaves`, `avisos`, `calendario`, `botao_no_site`, `whatsapp_oficial` (Cloud API da Meta), `automacao` (receitas para n8n, Make e Zapier, que usam chaves e avisos), `banco` (o banco da própria clínica confirma o Pix; só aparece com o módulo `pix_automatico` e se cuida em `/pix/banco`, em `API-GESTAO.md`). `espera_contrato`: `tiss`, `laboratorio`.

## Chaves
`GET`, `POST /ligacoes/chaves` `{id?, nome, alcance: [..], dias, pin}`, `DELETE /ligacoes/chaves/{id}` `{motivo}`. A chave (`slc_...`) aparece uma vez. `alcance`: `agenda.ler`, `agenda.marcar`, `pacientes.ler`, `pacientes.gravar`, `contatos.gravar`, `dinheiro.ler`, `opinioes.ler`. Item: `{id, nome, comeco, alcance, quem, criada_em, expira_em, usada_em, usos_hoje, cortada_em, quem_ativo, versao}`. `quem` é quem responde por ela: saiu da clínica, a chave e o calendário param na hora, mesmo sem ninguém cortar. A lista traz também `alcances: [{id, texto}]`. Validade de 1 a 730 dias. Ao criar, `chave` traz o texto; repetir com o mesmo `id` devolve o item sem ela.

## API aberta
`/api/v1/aberta/...`, no endereço da clínica, com `Authorization: Bearer slc_...`. Sem cookie e sem `x-silvea`. Toda escrita aceita `Idempotency-Key`. 60 por minuto por chave, e o teto do dia vem do plano: 429 `teto_do_dia`. Toda resposta leva `x-restam-hoje`. Leitura de paciente entra no histórico com o nome da chave, uma linha por dia.

Erros, sempre `{erro: {codigo, mensagem}}`: 401 `chave_invalida`; 403 `fora_do_alcance` e `modulo_desligado`; 404 `nao_encontrado`; 409 `horario_ocupado`, `tipo_fechado`, `ja_passou`, `situacao`, `cpf_repetido`, `versao_antiga`; 413 `pedido_grande`; 422 com o campo no texto, `campo_desconhecido`, `marca_repetida`; 429 `muitas_por_minuto` e `teto_do_dia`, com `retry-after`; 503 `ligacao_parada`. Pedido repetido com a mesma `Idempotency-Key`, em até um dia, devolve a mesma resposta com `idempotency-replayed: true`. `x-restam-hoje` é um número, ou `sem-limite`.

Quem só grava recebe de volta o `id` e a `versao`: ler é outro alcance. Na agenda vem o `id` do paciente; nome e telefone, só se a chave também tem `pacientes.ler`. `mudou_desde` olha até 7 dias atrás, e horário que deixou de existir vem como `{id, tirado: true}`. Não saem por aqui: motivo, observação, o texto da opinião e a descrição do recebimento, porque costumam falar da saúde.

| Rota | Alcance |
|---|---|
| `GET /aberta` | qualquer: quem é a clínica e o que a chave pode |
| `GET /aberta/agenda?de&ate&profissional_id&mudou_desde&cursor` | `agenda.ler`. Até 31 dias |
| `GET /aberta/horarios?tipo_id&profissional_id&de&ate` | `agenda.ler`. Os mesmos do agendamento pelo link |
| `GET /aberta/profissionais`, `/aberta/tipos` | `agenda.ler` |
| `POST /aberta/agenda` `{paciente: {id} ou {nome, telefone, ...}, tipo_id, profissional_id, comeca_em}` | `agenda.marcar`. 409 `horario_ocupado` |
| `POST /aberta/agenda/{id}/confirmar`, `/desmarcar` `{motivo}` | `agenda.marcar` |
| `GET /aberta/pacientes?telefone ou cpf ou mudou_desde&cursor`, `GET /aberta/pacientes/{id}` | `pacientes.ler`. Cadastro, nunca prontuário |
| `POST /aberta/pacientes`, `PATCH /aberta/pacientes/{id}` | `pacientes.gravar` |
| `POST /aberta/contatos` `{nome, telefone ou email, origem, mensagem?}` | `contatos.gravar`. Cai no funil |
| `GET /aberta/recebimentos?de&ate&cursor` | `dinheiro.ler` |
| `GET /aberta/opinioes?de&ate&cursor` | `opinioes.ler` |
| `GET /aberta/openapi.json` | sem chave. O contrato para máquina, gerado do mesmo lugar que as rotas |

## IA ligada por MCP (módulo `ia_ligada`, desligado por padrão, depende de `api`)
Claude, ChatGPT, Cursor ou outro programa conversa com a operação da clínica em `POST /mcp`, no endereço dela. Servidor em `ligacoes/src/ia`, banco na `0089_ia_ligada.sql`, telas `Ia`, `PedidosDaIa` e `Entrada` em `web/src/ligacoes`. Para quem liga, `INTEGRAR.md`, parte 8.

1. **Não há segunda regra.** Cada ferramenta aponta uma rota da API aberta e roda a mesma função, com os mesmos campos, erros, alcances, limites e desfazer.
2. **Chave de IA e chave de sistema não se misturam.** A de IA tem `modo` e só abre `/mcp`: na API aberta recebe 403 `chave_de_ia`, senão escaparia da fila. A de sistema em `/mcp` recebe 403 `chave_de_sistema`.
3. **O modo decide o que acontece com uma mudança.** `le`: nem vê a ferramenta. `pede`, o de sempre: vira pedido. `faz`: vale na hora, só o que tem desfazer; `anotar_contato` vira pedido em qualquer modo.
4. **O que a IA pede é ensaiado antes de entrar na fila.** Roda dentro de uma transação que é jogada fora. O que daria errado volta para a IA, e ninguém recebe para aprovar.

### Protocolo
Streamable HTTP sem sessão: um pedido, uma resposta JSON, e qualquer servidor atende. Fala a versão 2026-07-28 (`server/discover`, `_meta` e os cabeçalhos `MCP-Protocol-Version`, `Mcp-Method`, `Mcp-Name`, que precisam bater com o corpo) e, no mesmo endereço, as de antes, que começam com `initialize`: 2025-11-25, 2025-06-18 e 2025-03-26. `GET` e `DELETE` respondem 405. `Origin` de outro lugar recebe 403. Corpo até 64 KB, uma mensagem por vez. Notificação recebe 202.

Ferramentas: `ver_clinica`, `ver_agenda`, `ver_horarios_livres`, `ver_profissionais`, `ver_tipos_de_atendimento`, `procurar_paciente`, `ver_paciente`, `ver_recebimentos`, `ver_opinioes`, `marcar_horario`, `confirmar_horario`, `desmarcar_horario`, `cadastrar_paciente`, `corrigir_cadastro`, `anotar_contato` e, para quem pede, `ver_pedidos`. `tools/list` traz só as que a chave alcança, com `inputSchema`, `outputSchema`, `readOnlyHint`, `destructiveHint`, `idempotentHint`. A resposta vem em `structuredContent` e em texto. Hora sai no relógio da clínica. Erro da clínica volta com `isError: true`, para a IA tentar de outro jeito; erro do programa volta como erro JSON-RPC. Roteiros prontos em `prompts/list`: `quem_falta_confirmar`, `fechar_o_dia`, `encaixar_buracos`, cada um só para quem alcança o que ele usa.

### Pedido
Na ferramenta que muda, a IA pode mandar `por_que`. Recebe `{pedido, ferramenta, situacao, vence_em, ajustado, recado, id}`. `situacao`: `espera`, `aprovado`, `recusado`, `vencido`, `desfeito`. O número é da clínica e anda de um em um. O mesmo pedido, repetido enquanto espera, devolve o mesmo número. Vence em um dia, ou quando o horário começa. Até 30 esperando por chave: 409 `fila_cheia`. Pedir o que já está assim: `nada_muda`, e nada entra na fila. A chave cortada leva a fila dela junto.

| Rota | O que faz |
|---|---|
| `GET /ligacoes/ia` [GerenciarLigacoes] | `{endereco, itens: [chave com modo, esperando, de, entre_de_novo], alcances, modos: [{id, nome, texto}]}`. `de` é a casa de quem entrou por consentimento |
| `POST /ligacoes/ia` `{id?, nome, alcance, modo, dias, pin}` [GerenciarLigacoes] | Chave para colar. De 1 a 365 dias. `chave` aparece uma vez. Desligar é `DELETE /ligacoes/chaves/{id}` |
| `GET /ligacoes/ia/pedidos?situacao=espera ou decididos&cursor` | Cada um vê só o que poderia fazer: `EditarAgenda` nos horários, `EditarPaciente` no cadastro, `GerenciarCampanhas` nos contatos. `{itens: [{id, numero, versao, ia, ferramenta, titulo, por_que, situacao, quem, tipo, profissional, quando, mudancas: [{campo, antes, depois}], visto, pode, tem_volta, vence_em, ajustado, recado, feito...}], cursor}` |
| `POST /ligacoes/ia/pedidos/{id}/aprovar` `{versao, visto, corpo?}` | `visto` é a versão do horário ou da ficha que a tela mostrou: mudou depois, 409 `versao_antiga`, e a pessoa confere de novo. `corpo` é o que ela ajustou. Roda no passo de quem aprovou, e volta pelo histórico como qualquer ação |
| `POST /ligacoes/ia/pedidos/{id}/recusar` `{versao, recado?}` | Nada muda. A IA lê o recado |
| `GET /ligacoes/registro?ligacao=ia&chave` | Cada chamada, com a ferramenta, a demora e se deu certo. Leitura também. Nunca o que foi pedido nem de quem |

409 `ja_decidido` e `pedido_vencido`. Evento ao vivo: `pedido_ia`.

### Entrada por consentimento (OAuth 2.1)
Para programa que não aceita chave colada. `GET /.well-known/oauth-protected-resource/mcp` (RFC 9728) e `GET /.well-known/oauth-authorization-server` (RFC 8414) dizem onde; o 401 de `/mcp` aponta para o primeiro. A tela é `/ligar-ia`, `POST /oauth/passe` troca o código e renova, `POST /oauth/sair` desliga (RFC 7009). As duas respondem 429, com `Retry-After`, depois de 30 erros da mesma rede num minuto.

- **Quem é o programa:** documento de metadados do cliente (CIMD). O `client_id` é um endereço https do próprio programa, lido só por `nucleo::saida`, sem seguir desvio, até 64 KB. O documento precisa dizer o próprio endereço e a volta. Cadastro automático (RFC 7591) não existe de propósito: a especificação atual o deixou para trás, e aceitaria qualquer nome sem prova.
- **PKCE** só S256. **Volta** exata, menos a porta quando é o próprio computador. **Código** vale um minuto e uma vez. **`resource`** precisa ser o `/mcp` desta clínica: 400 `invalid_target`.
- **Passes:** `sla_` abre `/mcp` por uma hora; `slr_` renova, vale 30 dias parado e troca a cada uso. Só o resumo fica no banco.
- **Corte sozinho:** código usado duas vezes, prova errada, volta trocada, programa trocado ou passe antigo usado de novo depois de dez segundos cortam a ligação inteira, e fica no histórico.
- `GET /ligacoes/ia/entrada?client_id&redirect_uri&...` devolve `{programa: {nome, casa, volta, so_aqui}, alcances, nao, torto}`. `POST` com `{pedida, alcance, modo, dias, pin}` devolve `{vai}`. Aceitar é da gerência, com PIN, e nunca mais do que o programa pediu.

## Avisos (webhooks)
`GET`, `POST /ligacoes/avisos` `{id?, nome, endereco, eventos: [..], leva_contato, pin}`, `PATCH`, `DELETE /ligacoes/avisos/{id}`, `POST /ligacoes/avisos/{id}/testar`, `POST /ligacoes/avisos/{id}/segredo` `{pin}` (troca, e o antigo vale por 24 horas), `GET /ligacoes/avisos/{id}/entregas?cursor`, `POST /ligacoes/entregas/{id}/reenviar` (202). O segredo (`whsec_...`) aparece uma vez.

Item: `{id, nome, endereco, eventos, leva_contato, ativo, desligado_porque, falhando_desde, antigo_ate, quem, criado_em, certas, erradas, esperando, versao}`. `endereco` é só o começo e o fim: o meio costuma ser senha. A lista traz também `eventos: [{id, nome}]`. No `PATCH` vai `versao` e só o que mudou; o PIN só para trocar o endereço ou passar a levar contato. Entrega: `{id, quando, tipo, o_que, situacao: certa | errada | espera | retirada, status, ms, tentativa, erro, proxima_em}`.

Eventos: `horario.marcado`, `horario.mudou`, `horario.confirmado`, `horario.desmarcado`, `paciente.chegou`, `atendimento.encerrado`, `paciente.criado`, `pagamento.recebido`, `pagamento.devolvido`, `contato.criado`, `opiniao.recebida`, `documento.emitido`.

Assinatura no padrão Standard Webhooks: `webhook-id`, `webhook-timestamp`, `webhook-signature: v1,<base64>`, HMAC-SHA256 de `id.timestamp.corpo`. O id é o mesmo em toda tentativa, e a hora é a da tentativa. Corpo: `{type, timestamp, data}`. Espera 10 s pela resposta. Falhou: tenta em 5 s, 5 min, 30 min, 2 h, 5 h, 10 h e 24 h. Cinco dias só com falha: desliga e avisa a gerência. A fila grava na mesma transação da mudança, e um servidor só, o que pegar a vez, entrega. `retry-after` maior que a nossa espera vale, até um dia. 410 desliga na hora. Reenviar manda com o mesmo id.

**Voltar atrás não deixa notícia falsa.** Todo aviso espera 10 segundos antes de sair. Desfez nesse tempo: a entrega fica `retirada`, e ninguém soube. Desfez depois: sai o evento contrário, com `desfeito: true`. Quem não ouve o contrário, ou o que não tem contrário, recebe `aviso.desfeito` com `{aviso, tipo, id}`: o número do aviso que deixou de valer. `aviso.desfeito` e `aviso.teste` não se escolhem, todo aviso pode receber.

O que vai em `data`: horário `{horario_id, paciente_id, profissional_id, tipo_id, comeca_em, termina_em, situacao}`, e `antes` em `horario.mudou`; `atendimento.encerrado` `{atendimento_id, horario_id, paciente_id, profissional_id}`; `paciente.criado` `{paciente_id}`; pagamento `{lancamento_id, paciente_id, horario_id, valor, forma, dia, devolve}`, em centavos; `contato.criado` `{contato_id, origem_id}`; `opiniao.recebida` `{opiniao_id, horario_id, profissional_id, nota}`; `documento.emitido` `{documento_id, paciente_id}`, sem o tipo, que diria da saúde. Com `leva_contato` vai também `contato: {nome, telefone}`, lido na hora de sair.

## Calendário
`GET`, `POST /ligacoes/calendarios` `{profissional_id ou null, mostra: ocupado | iniciais}`, `DELETE`. Item: `{id, profissional_id, profissional, mostra, quem, criado_em, lido_em, versao}`. Ao criar vem `endereco`, uma vez só: `/calendario/{segredo}.ics`, para Google, Apple e Outlook. Um mês para trás e seis para a frente, sem o que foi desmarcado. Nunca leva nome inteiro, motivo nem bloqueio. Apagou, o endereço morre. Google e Outlook perguntam de tempos em tempos, então uma mudança pode levar horas para aparecer lá.

## Botão no site
`GET /ligacoes/botao` devolve `{codigo, endereco}`: o trecho para colar e o endereço da página, para quem prefere um link. O trecho é um arquivo nosso (`/botao.js`), sem rastreio, que põe um botão para `/marcar`. Lá a pessoa diz nome, telefone e nascimento, ganha uma ficha nova e segue para o agendamento pelo link. A ficha é sempre nova, mesmo que os dados já existam: a página nunca conta a um estranho quem é paciente, e a equipe junta as duas depois. Até 30 fichas por hora. Depende de `api` e de `agendamento_online`.

## O que chega
`POST /chega/{ligacao}/{segredo}`: confirmação de quem está do outro lado. Hoje, só o WhatsApp. Confere a assinatura ou o segredo, responde 200 na hora, grava e trata depois, uma vez por id do evento. O que veio fica fechado no cofre até ser tratado, e então é apagado. `GET` no mesmo endereço é a conferência que a Meta faz ao cadastrar.
- **WhatsApp:** entregue, lida, falhou, e a resposta da pessoa vai para a caixa de entrada. "Confirmo" ou "Não vou" vira sugestão na agenda, só quando a frase é curta e clara e o horário é um só.
- **Sai pelo WhatsApp** a mensagem que alguém aprovou. Fora das 24 horas depois da última resposta da pessoa, a Meta só aceita modelo aprovado: vai com o `modelo`, que tem um espaço só, o do texto. Na dúvida se chegou, não manda de novo: marca como falha e pede para conferir.

| Rota [EditarAgenda] | O que faz |
|---|---|
| `GET /ligacoes/entrada?cursor` | `{itens: [{id, quando, telefone, texto ou null, pacientes: [{id, nome}], sugere: confirmar | desmarcar | null, sugestao: aberta | aceita | recusada | null, horario: {id, comeca_em, situacao} ou null, lida, versao}], cursor}`. Texto nulo é áudio, foto ou arquivo: ver no aparelho |
| `POST /ligacoes/entrada/{id}/lida` | Marca que alguém leu |
| `POST /ligacoes/sugestoes/{id}/aceitar`, `/recusar` | Muda a agenda, ou não. 409 `ja_decidida`, e `mudou` quando o horário já não é o de antes. Os dois se desfazem |

A tela recebe `resposta` no canal ao vivo.

## Limites
Do plano, com exceção por clínica. `nucleo::limites_plano`, banco na `0073_limites.sql`.

| Recurso | Passou |
|---|---|
| `pessoas` | não cria outra |
| `profissionais` | não cria outro |
| `arquivos_mb` | avisa em 80% e em 100%. Nunca barra exame nem documento |
| `mensagens_mes` | as automáticas esperam, a manual sai |
| `chamadas_dia` | 429 na API aberta |
| `avisos` | não cria outro |
| `ia_mes` | a ajuda da IA para, a tela diz, e o trabalho segue |

**Limite nunca impede atender, ler, prescrever, assinar nem cobrar.**
`GET /plano` [ConfigurarModulos]: `{plano: {id, nome}, limites: [{id, nome, usado, teto ou null, passou: barra | avisa, renova_em}]}`. Teto nulo é sem limite.

## A mensalidade
Só [ConfigurarModulos], e tudo responde também com a clínica só para leitura. O cartão é digitado na página de quem cobra, nunca aqui. A volta do navegador e o aviso de quem cobra não liberam nada: só apressam a pergunta que decide.
- `GET /assinatura`: `{ligada, so_leitura, a_pagar, cupom, teste: {ate, dias} ou null, plano: {id, nome} ou null, pessoas, assinatura, planos: [{id, nome, valor, cheio, ate, cabe, desconto: {vezes, do_cupom} ou null, so_plano, pessoa, fora}], muda, mudando, troca, a_mais: {tem, ate}, comeca_em, abertas, faturas: [{id, valor, situacao: aberta | paga | devolvida | contestada | perdida, de, ate, paga_em, ver, devolvido}], marcado, termos: {versao, partes: [[titulo, texto]]}}`. `valor` em centavos, o que sai na primeira cobrança; `cheio`, sem desconto nenhum, e com `desconto` as primeiras `vezes` cobranças saem por `valor` e as outras por `cheio`. `a_pagar`: nasceu pelo site e ainda não fez o primeiro pagamento, e por isso está só para leitura. `cupom` é o guardado, à espera da assinatura: `{codigo, por_cento, valor, meses}`, com `por_cento` ou `valor`, nunca os dois. `ate` nulo é sem limite de pessoas. `comeca_em` nulo cobra na hora. `abertas`: há uma página de pagamento aberta. `marcado` é o plano da última ida ao pagamento que não terminou paga: a tela abre nele, e não no da clínica. `devolvido` é o que voltou de uma cobrança que segue paga. `so_plano` é o plano sem as pessoas a mais, `pessoa` é o preço por mês de cada uma (nulo não vende) e `fora` são os recursos que ele não leva; no plano da clínica, `ate`, `valor` e `cheio` já contam as que ela tem. `muda`: dá para trocar de plano agora. `mudando`: a última troca ainda não teve resposta do pagamento. `troca` é a marcada para o mês que vem: `{plano: {id, nome}, a_mais, valor, em, ate}`. `a_mais`: quantas a clínica paga além das do plano, e quantas o plano tem sem elas. Boleto emitido e não pago: `assinatura` nula e a fatura `aberta` com `ver`.
- `assinatura`: `{situacao: marcada | ativa | atrasada | cancelada, plano: {id, nome}, valor, como: cartao | boleto | null, final, cobra_em, pago_ate, cancela_em, atrasada_desde, leitura_em, versao, volta: {valor, em} ou null, devolve_ate, pediu: {id, em, ate, respondeu} ou null}`, ou nula para quem ainda não assinou. `volta`: o desconto acaba em `em`, e a primeira cobrança depois desse dia sai por `valor`, sozinha. `devolve_ate` é o último dia dos 7 em que a Silvea devolve tudo, contados do primeiro pagamento; quem devolve é uma pessoa. Depois disso vem nulo. `pediu` é o pedido do dinheiro de volta ainda sem fim: quando foi feito, até quando a Silvea responde e se ela já respondeu. Some quando alguém o dá por resolvido ou quando o dinheiro volta.
- `GET /assinatura` traz também: `nota`, os dados de quem compra (`{documento, nome, cep, endereco, numero, complemento, bairro, cidade, uf}`), ou nulo enquanto falta; `aumento`, `{de, para, em}`, o preço que sobe depois dos 30 dias de aviso, ou nulo; `email`, `{endereco, confirmado, corrige}`, o de quem comprou; e `solta_em`, o dia em que o endereço de quem nunca pagou fica livre.
- `PUT /assinatura/nota` com os campos de `nota`: guarda de quem é a nota da mensalidade, e devolve o mesmo do `GET`. Nada disso vai para quem cobra. 422 `documento_invalido`, `cep_invalido`, `uf_invalida`.
- `PUT /assinatura/email` `{email, senha}`: quem comprou corrige o próprio e-mail enquanto não confirmou nenhum. O link de antes morre e sai um novo para o certo. 409 `email_ja_confirmado`, `email_repetido`; 422 `senha_errada`, `email_invalido`.
- `POST /assinatura/pagar` `{plano, termos}` → `{ir}`, a página de pagamento. Repetir devolve a mesma. 409 `cobranca_desligada`, `ja_assina`, `plano_nao_cabe`, `termos_mudaram`; 422 `plano_desconhecido`, `falta_nota`; 503 `cobranca_fora`; 429.
- `POST /assinatura/mudar/conta` `{plano, a_mais}` → `{plano: {id, nome}, a_mais, ate, por_mes, cheio, desconto_ate, agora, quando, cobra_em, em}`. Só faz a conta. `agora` sai do cartão ao confirmar; `quando` nulo vale na hora, e com dia vale na próxima cobrança. Se a mensalidade sobe, vale já e cobra a diferença dos dias que faltam; se desce ou fica igual, espera o mês virar; nos dias grátis, vale já sem cobrar. No mesmo plano, quem já tem pessoas a mais segue no preço em que comprou. 409 `sem_assinatura`, `atrasada`, `vai_acabar`, `clinica_suspensa`, `ja_marcada`, `conferindo`, `plano_nao_cabe`, `cobranca_desligada`; 422 `plano_desconhecido`, `nada_mudou`, `sem_pessoa_a_mais`, `valor_baixo`; 503 `cobranca_fora`; 429.
- `POST /assinatura/mudar` `{plano, a_mais, em, agora, por_mes, termos}`: confirma a conta lida, e devolve o mesmo do `GET`. `em`, `agora` e `por_mes` voltam como vieram, e valem 15 minutos. Mais: 409 `conta_mudou`, `cartao_recusou` (nada mudou), `termos_mudaram`. Num 503 em que a resposta se perdeu, `mudando` fica verdadeiro e a troca se acerta sozinha.
- `DELETE /assinatura/mudar`: desiste da troca marcada, e devolve o mesmo do `GET`. 409 `nada_marcado`.
- `POST /assinatura/cupom` `{codigo}`: guarda o cupom com a clínica, no lugar do que houver, e devolve o mesmo do `GET`, já com os preços. Maiúscula, espaço e traço não importam. 422 `cupom_nao_vale`, sem dizer por quê; 409 `ja_assina`, `cupom_ja_usado`; 429. `DELETE /assinatura/cupom` tira e devolve o mesmo. Desconto que alguém da Silvea deu à clínica não soma com cupom: vale o que foi dado.
- `POST /assinatura/conferir`: pergunta agora e devolve o mesmo do `GET`. Vinte por minuto. Quem cobra fora do ar: sai o que já se sabe.
- `POST /assinatura/portal` → `{ir}`: trocar o cartão, ver recibos, cancelar. 409 `sem_assinatura`; 503 `cobranca_fora`.
- `GET /termos` → `{versao, novos, mudou: [frase], partes: [[titulo, texto]]}`. `novos` só quando alguém da clínica já aceitou uma versão mais velha, ao abrir, ao assinar ou ao mudar de plano, e ninguém aceitou a de agora. `mudou` sai de `web/src/vitrine/termos-mudancas.json`, com tudo o que mudou desde aquele aceite.
- `POST /termos/aceitar` `{versao}` → 204. Guarda a versão, a hora e quem aceitou, e entra no histórico. 409 `termos_mudaram`.
- `GET /eu` traz `assinatura: {situacao, atrasada_desde, leitura_em, cancela_em}` ou nulo, e `teste` fica nulo para quem já assinou. `a_pagar`: a clínica espera o primeiro pagamento; a tela pede só isso, e tudo solta quando ele entra.
- `POST /chega/cobranca/stripe`, só em `abrir.<base>`: o aviso de quem cobra, conferido pela assinatura do corpo. 200 mesmo repetido ou de cliente desconhecido; 400 sem assinatura certa; 404 com a cobrança desligada ou em outro endereço.

## Pedir ajuda
`GET`, `POST /ajuda` `{id?, assunto, texto, tela?, codigo?, devolver?}`, `GET /ajuda/{id}`, `POST /ajuda/{id}/mensagens` `{texto}`, `POST /ajuda/{id}/resolvido` `{nota?: 1 a 5}`. A tela avisa: não escreva nome de paciente. O servidor tira CPF, CNPJ, telefone e e-mail do assunto e do texto antes de gravar, e deixa data, hora e valor. Quem abriu e a gerência veem. Clínica suspensa também pede. 30 por hora por pessoa. Escrever num resolvido abre de novo.

`Ajuda`: `{id, n, quem, meu, assunto, situacao, prioridade, codigo, tela, criado_em, mexeu_em, prazo_em, nota, versao, mensagens: [{quando, de: clinica | silvea, quem, texto}]}`. A lista vem sem `mensagens`, com `cursor` igual ao `n` da última. `codigo` aceita `3F9A-21BC`: 422 `codigo_invalido`. Evento `ajuda` a cada mudança.

# Painel da Silvea: o que soma
Tudo em `/plataforma/...`, com os papéis de `API-GESTAO.md`. Banco na `0074_empresa.sql`.

## Financeiro
| Rota | O que faz |
|---|---|
| `GET /plataforma/financeiro?meses=12` | `{hoje: {recorrente, clinicas, media, a_receber, atrasado}, meses: [{mes, comeco, nova, voltou, cresceu, encolheu, perdida, fim, recebido, gasto, clinicas}], retencao: {liquida, bruta, clinicas}, planos: [{plano, clinicas, valor}], atraso: [{faixa: 1a7 | 8a30 | 31a60 | mais, clinicas, valor}], previsao: [{mes, certo, provavel, conta: "como foi calculado"}], turmas: [{mes, entraram, ficaram: [n]}]}`. Recorrente é a soma do que cada clínica ativa paga por mês |
| `GET /plataforma/financeiro/movimentos?mes&tipo&clinica&cursor` | De onde veio cada número. Sem `mes`, o de agora; com `clinica` e sem `mes`, todos os dela, e `mes` volta nulo: `{quando, clinica, tipo, de, para, motivo}` |
| `GET`, `POST /plataforma/gastos` `{id?, nome, valor, mes, todo_mes, tipo: servidor | ferramenta | gente | imposto | venda | outro}`, `PATCH`, `DELETE` | [financeiro] |
| `POST /plataforma/clinicas/{id}/desconto` `{versao, valor, ate, motivo}`, `DELETE` | [financeiro]. Acaba sozinho no dia |

A tabela `plataforma_receita` guarda cada mudança (entrou, mudou de valor, suspendeu, voltou, saiu) por gatilho em `contratos` e no preço dos planos: a conta de um mês passado não muda.

- `comeco + nova + voltou + cresceu - encolheu - perdida = fim`, tudo positivo. `mes` é o primeiro dia, em Brasília. Clínica em implantação só entra quando fica ativa. Fim de desconto conta como `cresceu` no dia seguinte ao último.
- `retencao` vem em centésimos de por cento: 9310 é 93,1%. Nulo quando não havia ninguém no começo do período.
- `previsao`: seis meses. `certo` é o contratado, já sem os descontos que acabam. `provavel` soma a média do que os três últimos meses fechados mudaram, e `conta` diz isso com os números.
- `seguro_desde`: antes deste dia a conta foi montada pelo contrato e pelo histórico (`deduzido` no movimento). Dali em diante, cada mudança foi anotada na hora.
- `atraso` só olha os meses em que o painel já registrava pagamento da clínica. Ninguém é cobrado nem suspenso por ele.
- Movimento: `{id, quando, clinica, tipo, o_que, de, para, motivo, deduzido}`. `de` nulo é quem não pagava; `para` nulo é quem parou.
- Gasto: `PATCH {versao, nome?, valor?, tipo?, ate?, desde_sempre?}`. Valor novo do que se repete vale deste mês em diante, em outra linha; `desde_sempre` corrige também o passado. `DELETE` do que se repete para no mês passado. `GET ?mes` responde `{mes, itens, total}`.
- Desconto: `valor` em centavos, até a mensalidade inteira. Entra em `ClinicaDaPlataforma` como `desconto: {valor, ate, motivo}` ou nulo. 422 `desconto_invalido`, `dia_invalido`. `DELETE` aceita `?versao=`.

## Implantação e chamados
| Rota | O que faz |
|---|---|
| `GET /plataforma/implantacao` | `{etapas: [{id, nome}], itens: [{clinica, etapa, desde, dias, quem, feito: {area, equipe, pacientes, agenda, primeiro_atendimento, primeiro_recebimento}, trava, telefone, responsavel, dentro: {com, recebe, vem, onde, falta, aberta, parada_dias}}]}`. Entra quem está em implantação, quem ainda não pagou e quem pagou há menos de 45 dias e não fez o primeiro recebimento. `dentro` é o passo em que a clínica está e há quantos dias ninguém dela mexe, sem nada do que ela escreveu. `feito` vem do uso, sem abrir dado. `trava` diz o que está parado há mais tempo |
| `PATCH /plataforma/implantacao/{clinica}` `{versao, etapa?, quem?}` | [atendimento] |
| `GET /plataforma/chamados?situacao&quem&busca&cursor`, `GET /plataforma/chamados/{id}` | `Chamado`: `{id, n, clinica, quem, assunto, situacao: novo | andando | espera_clinica | resolvido, prioridade: normal | alta | parou, dono, tela, codigo, registro, erro_id, criado_em, primeira_resposta_min, prazo_em, nota, mensagens: [{quando, de: clinica | silvea | nota, quem, texto}], versao}`. O código leva direto ao pedido que falhou |
| `PATCH /plataforma/chamados/{id}` `{versao, situacao?, prioridade?, dono?}`, `POST /plataforma/chamados/{id}/mensagens` `{texto, interna}` | [atendimento, operacao] |
| `GET /plataforma/saude-das-clinicas` | `{itens: [{clinica, pontos: 0 a 100, antes, partes: [{nome, pontos, de, porque}]}]}`. Uso, gente ativa, recursos usados, chamados, erros, pagamento. Conta aberta, sem número mágico |
| `GET`, `POST /plataforma/tarefas-da-equipe` `{id?, texto, clinica_id?, para?, ate?}`, `PATCH`, `DELETE` | [todos, menos leitura]. As abertas e as feitas em 7 dias: `{id, texto, clinica, para, ate, feita_em, feita_por, pediu, criada_em, versao}`. `PATCH {versao, texto?, clinica_id?, para?, ate?, feita?}` |

- Etapas: `dados`, `modulos`, `migracao`, `equipe`, `primeiro_dia`. O item leva `versao`, que é a do contrato. `trava` aparece depois de cinco dias na mesma etapa.
- Chamados: `situacao` aceita também `abertos`, `quem` aceita `ninguem`, e há `clinica`. A lista traz `somas: {novo, andando, espera_clinica, atrasados}`. Prazo de resposta: uma hora se parou o trabalho, quatro se é alta, um dia útil no resto. Responder passa a vez para a clínica e zera o prazo.
- O código se liga ao registro em até um minuto, porque o registro chega ao banco segundos depois do erro.
- `GET /plataforma/resumo` traz `chamados: {novos_sem_dono, passaram_do_prazo}`: os que ninguém pegou e os que já deviam ter resposta.
- Texto interno perde CPF, telefone e e-mail. O que vai para a clínica sai como escrito, para a Silvea poder dar o próprio telefone.
- Saúde: uso 25, gente ativa 20, pagamento 20, recursos 15, chamados 10, erros 10. `antes` é a nota de 30 a 45 dias atrás. Só clínica ativa ou em atenção. Sai uma por dia para `plataforma_saude_dias`.

## Limites e ligações
| Rota | O que faz |
|---|---|
| `GET`, `PUT /plataforma/planos/{id}/limites` `{versao, limites: {id: n ou null}, quem_ja_esta?}` | [financeiro]. `quem_ja_esta` e `desfaz` como em `PUT /plataforma/planos/{id}` |
| `GET`, `PUT /plataforma/clinicas/{id}/limites` `{versao, limites: {id: {teto, ate, motivo} ou null}}` | [atendimento, financeiro] |
| `GET /plataforma/limites/perto` | Quem passou de 80%: é conversa de venda, não bloqueio. Plano de uma pessoa nasce cheio e não entra por isso |
| `GET /plataforma/ligacoes` | Cada ligação com quantas clínicas usam, certas e erradas em 24 h, e as que estão com problema |
| `POST /plataforma/ligacoes/{id}/parar` `{motivo}`, `/voltar` | [operacao]. Para em todas |
| `GET`, `PUT /plataforma/provedores/{id}` | [dono]. As nossas: `email`. A conta de quem cobra a mensalidade tem rota própria, `/plataforma/provedores/cobranca`, em `API-GESTAO.md` |
| `GET /plataforma/provedores/nuvem`, `PUT .../nuvem/{id}` `{versao, ligado, cliente?, segredo?, endereco?}`, `POST .../nuvem/{id}/provar` | [dono]. A credencial da Silvea em cada prestador de certificado em nuvem. `GET` e `PUT`: `{volta_em, itens: [{id, nome, empresa, pede, endereco_pronto, endereco_de_ensaio, ligado, final, cliente, endereco, mudou_em, versao, usado_em, ultimo_erro}]}`. `volta_em` é o endereço a cadastrar lá. O segredo não volta, em branco mantém, e mudar o endereço pede que se cole de novo. `provar`: `{chegou, erro}`, 409 `prestador_desligado` |
| `POST /plataforma/provedores/{id}/provar` | [dono]. Manda um teste para o e-mail de quem pediu. `{chegou, erro}`. 409 `correio_desligado` |

- Limite do plano: `{plano: {id, nome}, versao, limites: {id: n ou null}}`, com a versão do plano. Da clínica: `{itens: [{id, nome, passou, usado, teto, do_plano, excecao: {teto, ate, motivo} ou null}], versao}`, versão 0 quando não há nada combinado. Perto: `{itens: [{clinica, plano, id, nome, passou, usado, teto}]}`. Nos dois `PUT`, só o que vier muda. 422 `limite_desconhecido`, `teto_invalido`.
- Ligação: `{id, nome, clinicas, certas, erradas, esperando, parada: {motivo, desde, quem} ou null, com_problema: [{clinica, erro, erradas, desde}]}`, até 20 com problema.
- Provedor: `PUT {versao, ligado, remetente?, servidor?, porta?, usuario?, segredo?}`. Responde `{id, ligado, final, remetente, servidor, porta, usuario, mudou_em, versao, usado_em, ultimo_erro, esperando}`. Segredo em branco mantém, e desligar apaga. 422 `falta_segredo`, `segredo_invalido`, `email_invalido`, `servidor_invalido`. Tudo sai por TLS e com o mesmo desenho (`plataforma/src/cartas.rs`), sempre com a versão em texto. As imagens saem do domínio principal, em `/correio/`: abrem sem entrar, são as mesmas para todos e a mensagem se lê sem elas. O que não sai na hora tenta de novo sozinho até o link vencer. O segredo do link nasce na hora do envio e não fica no banco, só o resumo dele.
- Avisos por e-mail (`plataforma/src/avisos.rs`, fila `correio_avisos`): nascem da própria mudança, no banco, e esperam uma folga antes de sair. O que voltou atrás nesse tempo não sai.
  - À pessoa da equipe, só no e-mail que ela confirmou: aparelho novo, senha trocada, dois passos ligado ou desligado e resposta da ajuda. O e-mail trocado conta ao endereço de antes. O convite para a equipe sai sem nome e sem segredo.
  - A quem abriu a clínica pela página de abrir: boas-vindas quando ela abre, e quem parou no pagamento recebe um lembrete uma hora depois e o último em três dias, só enquanto falta pagar e para uma clínica por semana em cada endereço. O botão leva `#prova=`, que confirma o e-mail em `POST /eu/email/link`.
  - A quem paga a mensalidade (`plataforma/src/cartas/cobranca.rs`), uma vez por fato: cartão recusado, clínica marcada para só leitura, assinatura que acabou e resposta ao pedido de devolução. Cada uma diz o que aconteceu e o que fazer. Vai a quem comprou; sem isso, à gerência de e-mail confirmado.
  - À gerência: boas-vindas depois de confirmar o e-mail, na clínica que a equipe da Silvea montou, plano mudado, mensalidade perto do dia, falha que a Silvea tornou pública e a volta dela.
  - Ao paciente, módulo `email_paciente`, desligado até o painel liberar: horário marcado, mudado ou cancelado, lembrete da véspera, documento e recibo. Diz a clínica, o dia e a hora, nunca nome, serviço, profissional nem especialidade. O conteúdo fica no link, que abre com a data de nascimento. Quem pediu para não receber mensagens não recebe.
  - Série conta uma vez, com quantos horários vêm depois. O que saiu ao paciente fica no histórico como `mandou_email`.
  - `SILVEA_CORREIO_DIA` (60) é o teto de avisos por dia, de todas as clínicas juntas, porque a conta de e-mail é uma só. O que passou dele espera o dia seguinte, se ainda servir. Aviso de segurança não entra na conta nem espera.
- Para ver as mensagens sem contratar ninguém: `SILVEA_CORREIO_PASTA=/tmp/correio cargo run -p silvea` guarda cada uma em arquivo, texto e página, e não manda nada. Só no computador de quem programa: com o cookie seguro ligado, o servidor não sobe assim.

## Desenvolvedor e estrutura
| Rota | O que faz |
|---|---|
| `GET /plataforma/dev` | `{versao, migracoes: [{n, nome, em}], filas: [{nome, esperando, mais_velha_s, falhas}], tarefas, banco: {conexoes, travas, consultas}, api: {chamadas_24h, erradas, chaves_ativas, por_rota}, avisos: {certos, errados, esperando}}` |
| `GET /plataforma/dev/entregas?clinica&situacao&cursor` | Sem o corpo |
| `GET /plataforma/estrutura` | `{pecas: [{id, nome, papel, no_ar, desde, texto}], replica: {ligada, atraso_s, atraso_bytes} ou null, copia: {ultima, prova}, espaco: {usado, total, cheio_em_dias}, folga: {pedidos_s, pico, cabem_clinicas, conta}, ia: {ligada, onde, certas, erradas, ms}, ouvido: {ligado, onde}, falta: [{o_que, porque}]}` |

- Entrega: `{id, quando, clinica, aviso, evento, situacao: certa | errada | espera, status, ms, tentativa, erro, proxima_em}`. Sem o corpo, sem o nome do aviso e sem o endereço, que em muita ferramenta é a própria senha.
- `replica` vem de `estado_da_replica()` (`0077_replica.sql`): nenhuma linha é `null`. Com a reserva caída, `ligada` é falso e `atraso_s` conta desde a última vez em que a vigia a viu em dia. O tamanho do disco vem da vigia, em `plataforma_maquina`.
- `estrutura` em MB. `espaco.usado` é do disco, ou do banco enquanto a máquina não conta o dela. `cheio_em_dias` é a tendência de 30 dias do banco, a partir de 7. `folga.medida` diz se a prova de carga foi nesta máquina; sem ela, vale a referência de `CARGA.md`. `copia` leva também `ultima_certa` e `prova_certa`.
- O que o banco não sabe da máquina, os scripts de `entrega/` escrevem em `plataforma_maquina (nome, numero, detalhe, quando)`: `disco_usado_mb`, `disco_total_mb` e `carga_pedidos_s`.
- Financeiro, saúde, limites perto, ligações, `dev` e `estrutura` ficam guardados de 10 a 60 segundos, para o painel aberto não pesar em quem atende.
