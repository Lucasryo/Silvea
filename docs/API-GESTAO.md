# Contrato da API: gestão, paciente e plataforma

Continua `docs/API.md`: mesma base, erros, `versao`, cursor, `id` criado na tela. Dinheiro é inteiro em centavos (`71000` é R$ 710). Porcentagem é em centésimos (`4000` é 40%). Mês é `2026-12`.

## Financeiro (`servidor/crates/financeiro`)
`Orçamento`: `{id, paciente: {id, nome}, profissional_id, titulo, origem, situacao, itens: [{ordem, procedimento_id, descricao, detalhe, quantidade, preco}], total, desconto, a_pagar, parcelas, valor_das_parcelas, valido_ate, chamar_em, motivo, chance, chance_motivos: [{sinal, texto}], criado_em, enviado_em, visto_em, visto_vezes, respondido_em, contatos, aprovacao, versao}`. O curto não tem `itens`, `valor_das_parcelas`, `contatos` nem `aprovacao`. `chance` vai de 5 a 95, só enquanto espera resposta: é conta por regra, não promessa, e cada sinal vem em `chance_motivos`. `aprovacao` é `{desconto_livre, quem: [{id, nome}]}` quando o desconto do rascunho precisa de PIN.

`Lançamento`: `{id, tipo, situacao, descricao, categoria, valor, taxa, forma, vence_em, dia, atrasado, confirmado_em, pelo_banco, paciente, convenio, orcamento_id, parcela, parcelas, resto_de, credito_de, cancelado_motivo, versao}`. `resto_de` aponta a conta paga a menos, e `credito_de` a que recebeu a mais. `dia` é quando conta no caixa: o vencimento e, depois de confirmado, o dia do dinheiro. Formas: `pix`, `credito`, `debito`, `dinheiro`, `boleto`, `convenio`, `transferencia`.

Eventos ao vivo, só com o id: `orcamento`, `caixa`, `repasse`, `autorizacao`, `producao`, `procedimento`, `convenio` e `meta`. Orçamento que fecha avisa só `orcamento`, mesmo criando parcelas: a tela do caixa ouve os dois.

Em toda escrita, repetir o mesmo pedido dá o mesmo resultado. Texto de motivo tem de 5 a 200 letras (422 `falta_motivo`).

Repasse, uma vez só por atendimento e nunca para cancelado:
- **Percentual** espera o dinheiro: conta no mês em que ele entra. Até lá aparece em `retido`. Estorno depois do mês fechado vira ajuste.
- **Valor fixo** é pelo atendimento feito: conta no mês dele, também em `aguarda` e `glosa`, e nunca em `retido`. Se o mês já tinha fechado quando o atendimento foi lançado, conta no primeiro aberto. Depois de fechado, o pagamento ainda pode entrar, cair ou ser glosado, sem ajuste e sem voltar ao repasse. `fica` pode ser negativo enquanto o dinheiro não entra.

| Rota | O que faz |
|---|---|
| `GET /procedimentos` [VerFinanceiro, VenderPacote ou LancarAtendimento], `PUT /procedimentos/{id}` [ConfigurarFaturamento] `{versao, nome, preco, ativo?}` | Tabela de preços. `versao` 0 cria. 409 `nome_repetido`, também quando só muda a maiúscula ou o acento |
| `POST /precos/reajuste` [ConfigurarFaturamento, e GerenciarEquipe se mexe em atendimento] `{atendimentos: [{id, versao, preco, pessoas: [{id, preco}]}], procedimentos: [{id, versao, preco}]}` | Grava os preços da prévia, todos ou nenhum. 422 `nada_escolhido`, `valor_invalido`. 409 `versao_antiga`. Devolve `{mudaram}`. Volta num passo só, e o que já foi cobrado não muda |
| `GET /convenios` [VerFaturamento, VerFinanceiro ou LancarAtendimento], `PUT /convenios/{id}` [ConfigurarFaturamento] `{versao, nome, ativo?}` | Igual |
| `GET /orcamentos?situacao&paciente_id&cursor` [VenderPacote] | Item curto, sem itens. `pacote_id` é o pacote que conta as sessões dele |
| `GET /orcamentos/quadro` [VenderPacote] | `{hoje: [...], adiante: [...], fecharam: [...], recusaram: [...], somas: {hoje: {n, valor, esperado}, ...}}` numa ida. Até 100 por coluna, `somas` conta todos. Quem respondeu fica 30 dias. `esperado` é valor vezes chance, só em `hoje` e `adiante` |
| `POST /orcamentos` [VenderPacote] `{id?, paciente_id, profissional_id?, titulo, origem?, itens, desconto?, parcelas?, valido_ate?}` | O servidor soma. Preço vem da tabela quando há `procedimento_id`, ou é o de `profissional_id`, se ele tem preço próprio no serviço ligado. Vale 30 dias se não disser. Dia que já passou, aqui ou no `PUT`: 422 `validade_vencida` |
| `GET /orcamentos/{id}`, `PUT /orcamentos/{id}` `{versao, ...}` | Só rascunho muda. 409 `passo_invalido` |
| `GET /orcamentos/{id}/papel` [VenderPacote] | PDF para o paciente: itens, desconto, formas de pagar e validade. Com desconto por aprovar, 409 `falta_aprovacao`. Rascunho, recusado e cancelado saem com a palavra atravessada. Entra no histórico |
| `POST /orcamentos/{id}/aprovar` [VenderPacote] `{versao, aprovado_por?, aprovado_por_pin}` | Aprova o desconto sem enviar, para o papel poder sair. Havendo outra pessoa que aprove, quem montou não aprova: 409 `quem_montou_nao_aprova`. Sozinha, aprova, e o histórico diz `quem_montou`. `aprovacao.so_quem_montou` avisa a tela. Mudou o total, aprova de novo |
| `POST /orcamentos/{id}/enviar` `{versao, aprovado_por?, aprovado_por_pin?, como?}` | Desconto acima do ajuste `desconto_livre` (centésimos, padrão 1000) pede PIN de quem tem `EditarFinanceiro`: 422 `falta_aprovacao`. `aprovado_por` é um id de `aprovacao.quem`; sem ele, o PIN é de quem está na tela. A mesma regra de quem aprova. O orçamento já traz `mensagem`, para copiar antes. `como: mandei` diz que a mensagem já foi, `celular` que vai pelo link; sem ele, a mensagem fica pronta na fila. Não manda nada |
| `POST /orcamentos/{id}/resposta` `{versao, resposta, texto?, chamar_em?, primeira_em?}` | `fechou`, `pensando`, `sem_resposta` ou `recusou`. `fechou` cria as parcelas previstas no caixa, a primeira em `primeira_em` ou hoje. `recusou` pede texto. Quem recusou pode fechar depois |
| `GET /autorizacoes?situacao&paciente_id&cursor` [VerFaturamento ou LancarAtendimento] | Sem `situacao`, traz `pedida`, `autorizada` e `negada`. Autorizada que passou da data já vem `vencida` |
| `POST /autorizacoes` [LancarAtendimento] `{id?, paciente_id, convenio_id, descricao, sessoes?, pedida_em?, vence_em?}`, `PATCH /autorizacoes/{id}` `{versao, situacao?, descricao?, sessoes?, usadas?, vence_em?, recurso_ate?, motivo?}` | `negada` pede motivo. Usou a última sessão, vira `usada` sozinha |
| `GET /caixa/maiores?de&ate&tipo&situacao` [VerFinanceiro] | `{quantos, soma, itens}`: a conta inteira do período e as cinco maiores linhas. `tipo` é `entrada` ou `saida`; `situacao`, `previsto` ou `confirmado` |
| `GET /caixa?de&ate&cursor&paciente_id` [VerFinanceiro] | `{itens, cursor, somas: {entrou, saiu, a_entrar, a_sair, taxas}}`, até um ano. `entrou` é o valor cheio, `taxas` é o que o cartão tirou |
| `POST /caixa` [EditarFinanceiro] `{id?, tipo, descricao, categoria?, valor, vence_em, forma?, paciente_id?, convenio_id?, compromisso_id?, parcelas?, producao?: [ids]}` | Devolve `{itens: [...]}`, uma por parcela. `valor` é o total, o servidor divide. `producao` liga os atendimentos que o pagamento cobre: 409 `pagamento_menor` |
| `GET /caixa/taxas` [ReceberNoBalcao ou EditarFinanceiro] | As taxas combinadas da maquininha: `{itens: [{forma, de, ate, taxa}]}`, `taxa` em centésimos (319 é 3,19%) e `de` a `ate` em número de vezes. É daqui que a janela de receber mostra quanto fica para a clínica. Grava-se em `PUT /extrato/maquininha/combinado` |
| `POST /caixa/{id}/confirmar` [EditarFinanceiro, ou ReceberNoBalcao na conta de paciente] `{versao, forma, taxa?, valor?}` | Sempre uma pessoa. `valor` é o que entrou, na conta de paciente: a menos, o resto fica numa conta aberta (`falta`); a mais, vira `credito` da pessoa. Marca a produção ligada como recebida e reparte a taxa entre as linhas. Entrada no `credito` ou no `debito` sem `taxa` leva a combinada de uma vez só; zero dito é zero |
| `POST /caixa/{id}/cancelar` [EditarFinanceiro] `{versao, motivo, pin?}` | O PIN é obrigatório quando já estava confirmado: 422 `falta_pin`. Atendimento de mês aberto volta a esperar. De mês fechado, vira ajuste no primeiro mês aberto. Repassado por valor fixo volta a esperar, sem ajuste |
| `GET /caixa/{id}/devolver` [EditarFinanceiro] | Antes de devolver: `{pagamento, resta, recibo: {id, numero} ou null, nota: {id, situacao, numero} ou null, fica: [frases]}`. `fica` diz o que acontece com o recibo e com a nota deste dinheiro. 409 `passo_invalido` se ele não entrou |
| `POST /caixa/{id}/devolver` [EditarFinanceiro] `{versao, id?, valor?, forma, pin, motivo}` | Tudo ou parte. Cria uma saída ligada ao pagamento, que continua lá: `{pagamento, devolucao}`. 422 `estorno_maior` |
| `POST /caixa/{id}/forma` [EditarFinanceiro] `{versao, forma, taxa?, motivo}` | Entrou por outro caminho, ou sem a taxa. Valor, dia e quem recebeu ficam, e o repasse em aberto se acerta |
| `POST /caixa/{id}/dividir` [EditarFinanceiro] `{versao, partes: [{forma, valor, taxa?}], motivo}` | De 2 a 6 partes que somam o valor: 422 `soma_diferente`. 409 `ja_dividido`, `ja_devolvido` |
| `POST /caixa/{id}/desconto` [EditarFinanceiro] `{versao, valor, pin?, motivo}` | O desconto inteiro sobre o valor cheio, antes de receber. Zero tira. 422 `desconto_maior`, `falta_pin` |
| `POST /producao` [LancarAtendimento ou EditarFinanceiro] `{id?, profissional_id, paciente_id, procedimento_id, convenio_id?, compromisso_id?, lancamento_id?, dia?, valor?, desconto?, desconto_nome?}` | Sem `valor`, o preço da tabela. Sem convênio é particular. `lancamento_id` só com EditarFinanceiro, e a linha leva a parte dela no desconto e na devolução daquela conta. Sessão de pacote feita na agenda cria a linha sozinha, com `pacote_uso_id` e o valor daquela sessão: `recebido` quando a parcela que chega até ela entrou, ou quando estava paga antes da Silvea. A sessão anotada à mão não cria, porque não se sabe quem atendeu |
| `PATCH /producao/{id}` `{versao, ...}` | Também `situacao`: `aguarda`, `glosa` ou `cancelado`, as duas últimas com `explicacao`. `recebido` só vem de pagamento confirmado. Trocar ou tirar o `lancamento_id` troca ou tira também o desconto que veio da conta; o que era só da linha fica. Glosa pede RegistrarGlosa ou EditarFinanceiro. 409 `ja_recebido`, `mes_fechado`. Na resposta, `fechado` é já repassada. Com `repasse_fixo` ela ainda aceita `lancamento_id`, `aguarda` e `glosa`, e mais nada |
| `GET /repasses?mes` [VerFinanceiro, ou o próprio profissional, que só vê a sua linha] [módulo `repasses`] | `{mes, fechado: {id, em, por} ou null, total, itens}`. Cada item: `{profissional: {id, nome, curto}, produzido, nao_entrou, retido, descontos, base, repasse, fica, ajuste, a_receber, linhas: n, ajustes: [{id, valor, motivo, por, em}], sem_regra: [{id, dia, paciente, procedimento_id, procedimento, convenio_id, valor}]}` `fora_da_conta: {n, soma, convenio, itens: [{id, dia, paciente, servico, profissional, valor, porque, convenio}]}` traz o que foi atendido nos 12 meses até o fim do mês e não virou produção: `porque` é `conta`, que entra por `POST /repasses/contar`, ou `convenio`, que se responde em Convênios. Vão até 50 em `itens`, e `n` e `convenio` contam todos. Para quem só vê a própria linha, vem vazio |
| `GET /repasses/{profissional_id}/linhas?mes&cursor` [VerFinanceiro, ou o próprio profissional] | Cada linha com `regra: {id, nome, tipo, valor, de}`, `base`, `repasse`, `retido` e `conta`, a conta em palavras. `conta_em` diz o mês, quando entrou mas conta depois. A página pode vir com menos linhas do que cabe: siga o `cursor` até ele ser `null` |
| `GET /repasses/{profissional_id}/papel?mes` [VerFinanceiro, ou o próprio profissional] | PDF do mês: cada linha com a conta, os ajustes, as regras em palavras, o que ficou de fora e se o mês está fechado. Até 1000 linhas; passou disso, o papel diz quantas faltam. Entra no histórico |
| `GET /repasses/regras?profissional_id&encerradas&cursor`, `POST` `{id?, profissional_id, procedimento_id?, convenio_id?, particular?, tipo, valor, de, ate?}`, `POST /repasses/regras/{id}/encerrar` `{ate}` [EditarFinanceiro] | `tipo` é `percentual` ou `fixo`. Procedimento pesa mais que quem paga, e vale a regra do dia do atendimento, mesmo que ela mude antes do pagamento. 409 `regra_repetida`, `ja_encerrada` |
| `POST /repasses/contar` [EditarFinanceiro] [módulo `repasses`] `{mes, visitas?: [id]}` | Leva para a conta o que `fora_da_conta` mostra, pela mesma regra do fim da consulta. Sem `visitas`, leva todos, até 1000 por vez. Devolve `{quantos}`. 409 `nada_a_contar`, também para visita de outra clínica; 422 `visitas_invalidas` |
| `POST /repasses/ajustes` [EditarFinanceiro] `{id?, profissional_id, mes, valor, motivo}` | Negativo tira. 409 `mes_fechado` |
| `POST /repasses/fechar` [EditarFinanceiro] `{mes, pin, conferido: o total que a tela mostrou}` | Fecha a clínica toda. Devolve o mesmo que `GET /repasses`. Cria uma saída prevista no caixa para cada pessoa, e saldo negativo passa para o mês seguinte. 409 `total_mudou`, `sem_regra`, `nada_a_fechar`, `mes_fechado` |
| `POST /repasses/reabrir` [EditarFinanceiro] `{mes, pin, motivo}` | O mesmo que `GET /repasses`. O fechamento antigo fica guardado em `reabertos`, e as saídas previstas saem do caixa. 409 `mes_aberto`, `repasse_pago` com o repasse já pago, `mes_seguinte_fechado` |
| `GET /direcao?mes` [VerIndicadores] | `{ate, antes_ate, acabou, dias_abertos, por_dia, entrou, saiu, taxas, sobra, hoje, vai_entrar, vai_sair, previsao, meta, dias, agenda, orcamentos_parados, autorizacoes}`. No mês que corre, conta até ontem e compara com o anterior até o mesmo dia; `hoje` vem à parte. `entrou` e `saiu` são `{valor, antes, variacao, partes: [{nome, valor, antes}]}`, e `variacao` é por dia aberto, em centésimos; `por_dia`, `{valor, antes}`, é o que entrou dividido pelos dias abertos. `agenda` tem minutos abertos e ocupados, `ocupacao` em centésimos, pela mesma conta do relatório de atendimentos (`nucleo::ocupacao`: só os dias que a pessoa abriu, até ontem) e `faltas`, no total e por profissional. Parado é orçamento enviado há mais de 15 dias |
| `GET /caixa/gaveta` [ReceberNoBalcao ou EditarFinanceiro] | O que entrou hoje em cada forma, para fechar o dia: `{so_minha, formas: [{forma, quantos, soma}], dinheiro, passou: {seu, de_outros, devolvido, pago}, conferida: {quando, contado, esperado} ou null}`. O dinheiro é o da gaveta inteira, de quem quer que tenha mexido nela. Sem VerFinanceiro, as outras formas trazem só o que a própria pessoa recebeu, e as saídas vêm somadas, sem dizer de quê. `dinheiro` já desconta devolução e saída em dinheiro, e não conta o fundo de troco |
| `POST /caixa/gaveta` [igual] `{contado}` | Guarda o dinheiro contado e escreve a diferença na folha do dia. Contar de novo troca a conta anterior da mesma pessoa. Não corrige nenhum lançamento |
| `GET /balcao/{compromisso_id}` [ReceberNoBalcao ou EditarFinanceiro] | O que falta receber de quem está na frente: `{paciente, tipo, convenio, no_pacote, tem_pix, preco, abertas: [{id, descricao, valor, vence_em, atrasado, parcela, parcelas, resto_de, versao, daqui, usa_credito}], recebidas: [{id, descricao, valor, forma, quando, devolvido, daqui}], feitos: [{id, nome, valor}], credito}`. `credito` é o que a pessoa já pagou a mais. O `valor` de `feitos` é o que a pessoa deve: o material não abaixa a conta dela. `preco` é o do tipo, só enquanto nada foi cobrado por este horário e nenhum pacote de sessões o cobre (`no_pacote`). Nunca mostra o caixa da clínica |
| `POST /balcao/{compromisso_id}` [igual] `{id?, valor, descricao?, forma?, taxa?, feitos?, vistos?}` | Recebe. Sem `forma`, fica a receber, e daí sai o QR. No cartão sem `taxa`, vale a combinada (`GET /caixa/taxas`). `feitos` são os atendimentos que o dinheiro cobre; sem dizer, o preço da visita que já acabou paga o atendimento dela. `vistos` é quantas `abertas` e `recebidas` com `daqui` a tela mostrava: se outra pessoa mexeu no meio, 409 `balcao_mudou`. Pix que já veio no extrato, do mesmo valor e com o nome da pessoa ou do tutor, é aproveitado em vez de entrar de novo. O dinheiro abate as contas abertas do horário: a menos, o que falta continua aberto; a mais, vira crédito. Desfazer volta tudo |
| `GET` e `POST /balcao/paciente/{paciente_id}` [igual] | O mesmo, sem horário: a parcela do orçamento e o atendimento lançado que ninguém pagou |
| `GET /balcao/sem-conta?de&ate` [ReceberNoBalcao, EditarFinanceiro, VerFinanceiro ou VerIndicadores] | O que foi atendido e ninguém pôs numa conta: `{n, soma, itens: [{id, compromisso_id, paciente: {id, nome}, nome, dia, valor}]}`, até 200. Não soma em lugar nenhum. Sem dias, o último ano. Convênio, pacote, clube e orçamento fechado não entram |
| `GET /caixa/frente` [VerFinanceiro] | Módulo `previsao_caixa`. Os próximos 90 dias numa linha: `{hoje, ate, saldo, falta, falta_certa, itens, costume, devem, esquecidas, cartao_sem_dia}`. `saldo` é nulo enquanto ninguém disse nem trouxe extrato, e aí não há `falta`. Se há: `{valor, base, dia, fonte: extrato ou pessoa, desde, velho, contas}`, com `desde` o que o caixa confirmou depois, sem a venda no cartão. As guias entregues entram no dia em que o contrato diz que o convênio paga, mais a demora costumeira dele. `falta`: `{dia, fica, fundo_em, fundo, volta}`, o primeiro dia que termina abaixo de zero; `falta_certa` é a mesma conta sem o costume. Cada item: `{id, versao, dia, era, valor, nome, categoria, fonte, porque}`, com `valor` negativo para o que sai e `fonte`: `caixa`, `repete` (a pessoa disse que volta), `costuma` (saiu todo mês) ou `maquininha`. `costume`: `{semanas, fonte, entra, sai}`, 91 valores por dia, só o que falta para chegar à média, sem repetir o que já tem data; nulo com menos de quatro semanas. `devem` é o que já devia ter entrado e `esquecidas` as contas vencidas há mais de 30 dias: nenhum dos dois entra na linha |
| `POST /caixa/saldo` [EditarFinanceiro] `{id?, valor}` | Quanto há nas contas agora. Vale até o próximo, ou até um extrato mais novo. Pode ser negativo |
| `POST /caixa/{id}/adiar` [EditarFinanceiro] `{versao, para}` | A conta esperada muda de dia, de hoje até um ano à frente. `adiado_de` guarda o vencimento de origem. 422 `dia_invalido`, 409 `versao_antiga` ou `passo_invalido` |
| `GET /custo` [VerFinanceiro] | Os fatos de quanto custa abrir a porta, em média por mês dos últimos três meses inteiros com caixa: `{meses, partes, entrou, taxas, atendimentos, atendidos_min, abertos_min, dias, servicos}`. Cada parte: `{categoria, onde, media, dito, versao, de_fabrica}`, com `onde` `casa` (paga com ou sem paciente), `atendimento` (só existe porque houve atendimento) ou `fora`. `dito` é o que a pessoa escreveu no lugar da média. Aluguel, contas da casa e equipe aparecem mesmo zerados, para a tela perguntar. Falta e cancelamento não contam como atendimento. A conta por hora, o ponto de empate e a simulação são da tela, em `web/src/custo/regra.ts` |
| `PUT /custo` [EditarFinanceiro] `{versao, categoria, onde, valor}` | O que a pessoa sabe e o caixa não. `valor` nulo volta para a média. `versao` 0 cria. 422 `custo_invalido`, `valor_invalido`, 409 `versao_antiga` |
| `GET /pacotes-vendidos?paciente_id` [módulo `pacotes`, VenderPacote ou VerFinanceiro] | `{itens, soma, mais}`. Cada pacote: `{id, versao, paciente_id, paciente, nome, tipo_id, tipo, total, preco, validade, vendido_em, antes, feitas, pago, a_receber, atrasado, ultima, proxima, parado_em, parado_motivo, devolvido, a_devolver, venceu, feito, a_atender, passou}`. `preco` já vem sem o desconto dado numa parcela. `feito` é o preço repartido pelas sessões já feitas; `a_atender`, o que foi pago e ainda não atendido; `passou`, o atendido e ainda não pago; `a_devolver`, a parte da devolução que ainda não saiu do caixa. A lista traz até 500, e `mais` diz quantos ficaram de fora. `soma` é o total da casa, conta todos e só vem para quem tem VerFinanceiro. Terminado e pago some depois de três meses |
| `POST /pacotes-vendidos` [VenderPacote] `{id?, paciente_id, nome, tipo_id?, total, preco, validade?, parcelas?, vence_em?, antes?, pago_antes?, orcamento_id?, a_parte?}` | Vende. Com `orcamento_id`, de orçamento fechado, valem o preço e as parcelas dele e nada novo é cobrado; 409 `orcamento_com_pacote` se já virou um. Sem ele, e com um orçamento fechado do mesmo tratamento, 409 `orcamento_fechado`, a não ser com `a_parte: true`. As parcelas nascem no caixa como previstas, na categoria `pacotes`. `antes` e `pago_antes` são de quem começou fora da Silvea, e não voltam ao caixa. Sem `tipo_id`, qualquer atendimento gasta. 422 `sessoes_invalidas`, `valor_invalido`, `parcelas_demais`, `dia_invalido`. A visita gasta sessão do pacote só se não estiver paga de outro jeito: cobrança avulsa ou uso do plano do clube vêm antes |
| `GET /pacotes-vendidos/{id}` [igual à lista] | `{pacote, usos: [{id, versao, dia, nota, sozinha, com}], parcelas: [{id, valor, vence_em, situacao, entrada}]}`. `sozinha` é a sessão que veio do fim de um atendimento |
| `PUT /pacotes-vendidos/{id}` [VenderPacote] `{versao, validade}` | Muda a validade. Vazia, não vence. 422 `dia_invalido` antes do dia da venda |
| `POST /pacotes-vendidos/{id}/usos` [VenderPacote] `{id?, dia, nota?}` | A sessão que não passou pela agenda. 409 `pacote_acabou` |
| `POST /pacotes-vendidos/{id}/usos/{uso}/tirar` [VenderPacote] `{versao}` | A sessão volta para o saldo |
| `POST /pacotes-vendidos/{id}/parar` [EditarFinanceiro] `{versao, devolver, motivo}` | O já atendido e não pago (`passou`) continua a receber, nas parcelas que vencem primeiro, e a última delas fica só com o que falta. As outras abertas ficam canceladas. Com `devolver` acima de zero, todas saem. `devolver` vira conta a pagar de hoje, ligada ao pagamento que ela devolve (`estorno_de`): o mais novo em que couber, ou mais de um. 422 `devolve_demais` acima do que a pessoa pagou |
| `GET /devedores` [VerFinanceiro] | `{hoje, soma, prometido, itens: [{paciente_id, nome, telefone, soma, dias, passo, hoje, contas, ditos}]}`, do atraso maior para o menor. Convênio não entra. Cada conta traz `resto_de` quando é o que faltou de outra, paga a menos. `passo`: `voltar` (o dia prometido passou), `falar`, `decidir` (três conversas sem combinado), `esperar` (falaram há menos de três dias), `prometeu` ou `parado`. `hoje` diz se já falaram hoje. `ditos`: `{id, como, texto, promete, dia, por}`, só o que veio depois do vencimento mais velho |
| `POST /devedores/{paciente_id}/conversas` [EditarFinanceiro] `{id?, como, texto?, promete?}` | Anota a conversa. `como`: `falou`, `sem_resposta`, `prometeu` (pede `promete`, de hoje até seis meses), `parou` ou `voltou`. Nada é enviado por aqui |
| `POST /devedores/{paciente_id}/parcelar` [EditarFinanceiro] `{id?, contas: [{id, versao}], parcelas, vence_em}` | As contas escolhidas ficam canceladas e nascem de 1 a 24 parcelas com o mesmo total, sem multa nem juro. Se todas eram do mesmo orçamento ou pacote, as novas continuam dele, e da categoria e da conta se for uma só. O desconto já dado anda junto. Os atendimentos que a conta velha cobria se repartem pelas parcelas novas, e quem atendeu recebe conforme cada uma entra. Repasse de valor fixo conta uma vez só, e os relatórios contam um atendimento. 409 `versao_antiga` |
| `GET /extrato` [VerFinanceiro] | O financeiro montado com o que chegou por arquivo, à parte do caixa: `{hoje, contas, meses, perguntas: {quantas, itens}, repetem, previsao, maquininha}`. `contas`: `{id, nome, cartao, linhas, saldo, saldo_em, ate, faltam: [{de, ate}]}`. Cada mês: `{mes, entrou, saiu, andou, linhas, fechadas, sem_nome, quantas_sem_nome, prontas: {quantas, entrou, saiu, novas, pagam, ja}, fatias: [{categoria, entrou, valor, quantas}], de_quem, para_quem}`. `andou` só mudou de conta e não conta como gasto nem receita. Pergunta tem `tipo` `conta` (com `opcoes`), `palpite` ou `aberta`, a `chave` para responder e o `porque`. O que as regras acham não se guarda: é lido de novo a cada vez |
| `GET /extrato/linhas?mes&entrou&categoria` [VerFinanceiro] | As linhas de uma fatia, com `porque`, `fechada` e quantas `iguais`. Sem `categoria`, as que ainda não têm nome |
| `POST /extrato/arquivos?nome&id&conta` [EditarFinanceiro] corpo é o arquivo | A porta de entrada das linhas. OFX, CSV ou planilha, até 10 MB, em qualquer codificação comum. Extrato e relatório da maquininha se reconhecem pelo conteúdo. Devolve `{tipo: extrato, maquininha ou repetido, chegou: [{conta_id, conta, nova, linhas, novas, de, ate}]}`. Linha que já veio em outro arquivo não entra de novo. 409 `qual_conta` quando o arquivo não diz de que conta é: mande outra vez com `conta` igual ao id ou a `nova` |
| `POST /extrato/responder` [EditarFinanceiro] `{grupo, categoria}`, `{ids, categoria}` ou `{ids: [um], lancamento_id}` | Por grupo, vale para todas as iguais e para as próximas. Por id, só para elas. Com `lancamento_id`, aponta a conta que a linha paga, que só recebe a baixa no fechamento |
| `POST /extrato/fechar` [EditarFinanceiro] `{mes?, quantas, entrou, saiu}` | Leva ao caixa tudo o que já tem explicação, num passo só, no dia do banco. Os três números são os que a tela mostrou: 409 `mudou` se outra pessoa mexeu no meio. Sem `mes`, todos. 422 `nada_pronto`. O depósito da maquininha não vira lançamento quando as vendas de cartão já no caixa, no mês ou no anterior, chegam à metade dele |
| `POST /extrato/repete` [EditarFinanceiro] `{grupo, nome, categoria, valor, dia, repete}` | O sim cria os próximos vencimentos como previstos, e o não guarda a resposta. Devolve `{vencimentos}` |
| `GET /extrato/maquininha?mes` [VerFinanceiro] | `{vendido, taxa, a_mais, grupos: [{forma, parcelas, vendas, bruto, taxa, cobra, combinada, a_mais, passaram}], dias: [{dia, esperado, caiu, como}], fora_do_caixa}`. `como`: `certo`, `diferente`, `falta`, `a_cair` ou `sem_extrato`. Taxa em centésimos de 1% |
| `PUT /extrato/maquininha/combinado` [EditarFinanceiro] `{forma, de, ate, taxa}` | A taxa do contrato, por forma e faixa de parcelas |
| `GET /pix` [ReceberNoBalcao, EditarFinanceiro ou ConfigurarFaturamento] | `{tipo, chave, nome, cidade, versao}` ou nulo |
| `PUT /pix` [ConfigurarFaturamento] `{versao, tipo, chave, nome, cidade, pin}` | A chave da clínica. `versao` 0 cria. `tipo`: cpf, cnpj, telefone, email, aleatoria. A chave entra como a pessoa cola. 422 `pix_invalido`, `falta_pin` |
| `GET /caixa/{id}/pix` [ReceberNoBalcao ou EditarFinanceiro] | O código desta cobrança, que pode esperar uns segundos pelo banco. Se ele aceitou e ainda não entregou o código, sai o da chave com `porque`, e o do banco aparece na próxima vez: `{codigo, qr: {lado, traco}, valor, nome, marca, sozinho, porque}`. Com o banco ligado, o código nasce nele, com o valor travado, e vale 7 dias; `porque` diz a razão quando ele não criou e o código saiu da chave da clínica. `sozinho`: o banco da clínica está ligado e avisa quando cair; a tela pergunta de novo quando `caixa` muda. `traco` é o desenho para um `path`. `marca` volta no extrato e aponta o lançamento. 409 `sem_pix`, `ja_entrou`, `passo_invalido` |
| `GET /pix/banco` [ConfigurarFaturamento ou VerFinanceiro] | A ligação com o banco da clínica, módulo `pix_automatico`: `{estado: desligada, certa ou com_problema, mostra: {banco, nome, onde, identificacao, email, certificado, lista, cria, sem_codigo, ensaio}, certificado_ate, ligada_em, olhou_em, erro, versao, baixas, conferir, tem_chave, bancos: [{id, nome, pronto, certificado, lista, ensaia}], pode_ensaiar, email}`. `lista`: conta também o Pix feito direto pela chave. `sem_codigo`: por que o código não nasce no banco. Segredo não volta nunca. `baixas` são as dos últimos 30 dias |
| `PUT /pix/banco` [ConfigurarFaturamento] `{versao, banco, endereco, entrada, identificacao, segredo, email, ensaio, arquivos, senha, pin}` | Liga ou troca. `banco` é um de `bancos`. `mercado_pago` pede `segredo` (o Access Token) e `email` da clínica; `efi` pede identificação, segredo e certificado; os outros (`sicredi`, `bradesco`, `santander`, `inter`, `btg`, `outro`) pedem também os endereços, no padrão do Banco Central (`cob.write cob.read pix.read`; se o banco só deixa ler, liga com `pix.read` e o código sai da chave). O que vier em branco fica como estava, menos quando troca de banco. `ensaio` é chave de teste, só em localhost. Antes de guardar, cria uma cobrança de um real e cancela. `arquivos` em base64: o `.pfx` com a senha, ou o certificado e a chave. 409 `sem_pix`, `banco_recusou` (o recado diz o que acertar). 422 `falta_banco`, `sem_ensaio`, `falta_pin`, `endereco_invalido`, `certificado_invalido`, `certificado_vencido`, `senha_do_arquivo` |
| `POST /pix/banco/olhar` [ConfigurarFaturamento ou EditarFinanceiro] | Pergunta agora, no máximo de 5 em 5 segundos. Devolve como `GET` |
| `POST /pix/banco/desligar` [ConfigurarFaturamento] `{versao}` | Recebe o que já foi pago, cancela no banco os códigos em aberto, para de perguntar e apaga o que o banco deu |
| `GET /pix/conferir` [VerFinanceiro] | O que caiu e não bateu: `{itens: [{id, lancamento_id, valor, era, dia, entrou_em, porque, descricao, paciente, versao}], faltas: [{id, valor, veio, descricao, dia, paciente, credito, versao}], creditos: [{id, valor, descricao, dia, paciente}], parou, certificado_ate}`. `faltas` são os restos ainda abertos de quem pagou a menos. `porque`: valor, ja_paga, cancelada, devolvido, mes_fechado, desfeita (a conta voltou atrás depois de o Pix cair). `parou` é o que houve, quando o banco não responde |
| `GET /pix/ultimos?dias=` [VerFinanceiro] | O que caiu na conta da clínica, de hoje ou de até 7 dias, lido do banco na hora e sem guardar nada: `{itens: [{numero, valor, quando, nome, recado, devolvido, conta, ja_no_caixa, sugere: [{id, descricao, valor, vence_em, versao, inteira, paciente, pelo_nome}]}], abertas, parou}`. `conta` é a que já ficou com ele, `ja_no_caixa` a que parece ser dele e foi confirmada à mão, `sugere` até três pelo nome e pelo valor, `abertas` as outras, para procurar. O CPF de quem pagou não passa. `nao_conta`: este banco só responde pelos códigos que ele criou, e `itens` traz os que já caíram por eles, com `conta.desfeita` quando a conta voltou atrás. 409 `banco_desligado` |
| `POST /pix/ultimos` [EditarFinanceiro] `{numero, lancamento_id, versao}` | Este Pix é desta conta. O valor vem do banco, nunca do pedido. A menos e a mais valem como no código. Devolve como `GET /caixa/{id}/caiu`. 409 `pix_sumiu`, `pix_devolvido`, `pix_ja_usado`, `valor_diferente` (conta que não se parte), `banco_recusou` |
| `GET /caixa/{id}/caiu` [ReceberNoBalcao ou EditarFinanceiro] | O que houve com a conta do código: `{valor, entrou, falta: {id, valor, versao} ou null, credito, saldo}`. Pagou a menos: `valor` é o que entrou e `falta` a conta nova, só do resto. Pagou a mais: a conta fecha e `credito` é o que sobrou. `saldo` é o crédito que a pessoa pode usar nesta conta. Convênio, conta sem paciente e mensalidade não se partem: vão para conferir |
| `POST /caixa/{id}/credito` [ReceberNoBalcao ou EditarFinanceiro] `{versao}` | Paga com o crédito da pessoa, tudo ou uma parte, sem contar o dinheiro de novo: `{lancamento, usado, falta, credito}`. 409 `sem_credito`, `credito_nao_serve` |
| `POST /pix/conferir/{id}` [EditarFinanceiro] `{versao}` | Uma pessoa viu e resolveu. Volta com Desfazer |

A baixa sozinha só acontece quando o código é de uma cobrança desta clínica, aberta, e o valor é o mesmo, até o centavo. O lançamento sai com `pelo_banco: true`, e no histórico quem fez é o banco. Com um código aberto na tela a pergunta é a cada 10 segundos; na semana em que houve cobrança, a cada 5 minutos; parado, de hora em hora. Pix que não é de cobrança daqui não fica guardado.
| `PUT /metas/{mes}` [DefinirMetas] `{versao, valor}` | Quanto a clínica quer que sobre. `versao` 0 cria |

### Convênios, de ponta a ponta

Um atendimento de convênio passa por paradas: `feito`, `enviado`, `pago`, e o desvio do que foi negado. A linha nasce sozinha em `producao` quando o compromisso vira `finalizado`, na mesma transação, uma só por visita, e sai se a visita é reaberta ou marcada como engano antes de alguém levá-la adiante. Quem paga é o convênio escolhido no horário ou, na falta, o vínculo da ficha (`pacientes.convenio_id`); ficha ainda sem vínculo vale pelo nome ou por um dos `tambem`. O serviço é o do tipo de atendimento, ou o de mesmo nome. Particular também nasce, já ligado ao pagamento que houver, mas só quando o tipo tem preço ou alguém pagou. O que não dá para saber aparece em `soltas`. A sessão da autorização desce junto, e volta junto.

Prazo nenhum está no código: todos vêm da ficha do convênio, não contam o primeiro dia e, com `cai_no_util`, passam ao próximo dia útil quando caem em feriado da clínica ou fim de semana.

| Rota | O que faz |
|---|---|
| `GET /convenios/caminho?mes` [VerFaturamento ou VerFinanceiro] | `{hoje, convenios: [{id, nome, ativo, dia_entrega, sem_prazo, feito, enviado, negado, pago}], soltas}`. Cada parada tem `n` e `valor`; `feito` traz `passou`, `perto`, `primeiro` e `sem_senha`; `enviado`, `passou`, `atrasado` e `primeiro`; `negado`, `passou`, `perto`, `primeiro`, `contestado`, `sem_resposta` e `perdido`; `pago`, `ultimo`. Sem `mes`, é tudo em aberto e o pago deste mês. `soltas` são as visitas que ninguém cobrou, juntas por `{texto, convenio_id, convenio, tipo_id, tipo, n, procedimento_id}` |
| `GET /convenios/linhas?convenio_id&parada&mes` [VerFaturamento ou VerFinanceiro] | O que está em `feito`, `enviado` ou `pago`, com `{id, dia, paciente, servico, codigo, profissional, valor, senha, sem_senha, papel, envia_ate, enviada_em, protocolo, paga_ate, recebido_em, versao}`. Até 500 |
| `GET /convenios/aviso?compromisso_id`, ou `?paciente_id&tipo_id&dia` [VerAgenda] | O que falta para o convênio pagar, sem valor nenhum: `{convenio, convenio_id, dia, servico, nao_cobra, validade, carteirinha, pede_senha, papel, feita, senha, autorizacao: {id, descricao, sessoes, restam, vence_em} ou null, pedida, venceu, falta}`. `falta` usa `cadastro`, `carteirinha`, `carteirinha_vencida` e `senha`. Particular responde `null` |
| `GET /convenios/opcoes` [VerAgenda ou EditarPaciente] | `{itens: [{id, nome}]}`, só os em uso, por nome, até 500. É a lista do seletor da ficha e da agenda, sem prazo, preço nem dinheiro. Particular não vem: é `convenio_id` nulo |
| `GET /convenios/{id}/extrato?de&ate&cursor` [VerFaturamento ou VerFinanceiro] | O que foi feito por ele, pelo dia do atendimento, do mais novo ao mais antigo, 50 por vez: `{itens: [{id, dia, paciente: {id, nome}, servico, profissional, valor, recebido, negado, situacao, compromisso_id, senha, enviada_em, protocolo, paga_ate, recebido_em}], cursor}`. `situacao`: `feito`, `enviado`, `pago` ou `negado`. `valor` é o combinado, `recebido` o que entrou, `negado` o que foi recusado e não voltou: pago a menos vem como `pago`, com `negado` maior que zero. Sem `de` e `ate`, o mês de agora. Até um ano. 422 `periodo_invalido` |
| `GET /convenios/{id}/numeros?de&ate` [VerFaturamento ou VerFinanceiro] | O mesmo período em números: `{de, ate, consultas, pacientes, faltas, atendimentos, faturado, recebido, em_aberto, negado, ticket_medio, dias_ate_pagar, dias_do_atendimento, fichas}`. `consultas` são os horários finalizados que ele paga, também o retorno que não se cobra; `atendimentos`, as linhas cobradas. `em_aberto` é o feito e o enviado que ninguém pagou nem recusou. `ticket_medio` é o faturado dividido pelas visitas cobradas. `dias_ate_pagar` conta da entrega ao pagamento, `dias_do_atendimento` do atendimento ao pagamento. Os três são nulos sem o que contar. `fichas` são os pacientes ligados a ele hoje |
| `GET /convenios/a-vincular` [ConfigurarFaturamento] | As fichas com convênio só escrito, juntas pelo texto: `{fichas, itens: [{texto, fichas, sugestao: {id, nome} ou null}]}`, da mais usada para a menos, até 200. `fichas` de fora é o total. "Cedro", "cedro" e "Convênio Cedro" são o mesmo texto. `sugestao` é o convênio em uso com esse nome |
| `POST /convenios/vincular` [ConfigurarFaturamento] `{texto, convenio_id}` | Liga de uma vez todas as fichas com esse texto. `convenio_id` nulo, que tem de vir escrito, passa todas a particular. O texto fica aprendido em `tambem` do convênio, para as próximas. Devolve `{quantas, faltam}`: são até 2000 por vez, e com `faltam` maior que zero se repete o pedido. 422 `convenio_desativado`. 404 se ninguém tem esse texto. Volta num passo só. Visita que já acabou sem virar conta continua em `soltas` |
| `GET /convenios/{id}` [VerFaturamento, VerFinanceiro ou ConfigurarFaturamento] | A ficha, com `aniversario`, `servicos: [{procedimento_id, nome, tabela, pede_senha, papel, codigo, preco, desde, depois, depois_em}]` e `motivos: [{motivo, vezes, valor, voltou}]` de um ano |
| `PUT /convenios/{id}/ficha` [ConfigurarFaturamento] `{versao, tambem, contato, dia_entrega, enviar_em, contestar_em, responde_em, paga_em, dias_uteis, cai_no_util, contrato_em, observacao}` | Troca a ficha inteira. Prazos de 1 a 730 dias, vazios quando o contrato não diz |
| `PUT /convenios/{id}/servicos` [ConfigurarFaturamento] `{itens: [{procedimento_id, pede_senha, papel, codigo}]}` | Só os que vierem mudam |
| `POST /convenios/{id}/precos` [ConfigurarFaturamento] `{de, itens: [{procedimento_id, preco}]}` | Preço a partir de um dia; vazio volta à tabela da clínica. Com dia que já passou, acerta o que nasceu sozinho desde ele, ainda não foi enviado e ninguém corrigiu à mão: `mudaram` diz quantos |
| `POST /convenios/cobrar` [ConfigurarFaturamento] `{texto, tipo_id, convenio_id, procedimento_id, mes?}` ou `{tipo_id, nao_cobra: true}` | Responde a uma das `soltas`. As visitas viram conta, a resposta vale para as próximas, e as fichas com esse texto ficam ligadas ao convênio |
| `POST /convenios/{id}/enviar` [GerenciarLotesTiss ou EditarFinanceiro] `{id?, producao, enviada_em?, protocolo?}` | Marca a entrega: `{id, quantos, paga_ate}`. Nada é transmitido. 409 `lista_mudou`. Repetir o `id` não entrega duas vezes |
| `POST /convenios/{id}/receber` [BaixarGuia ou EditarFinanceiro] `{id?, linhas: [{id, pago}], dia?}` | Uma entrada confirmada no caixa para todas. O que veio a menos entra em `/glosas` como `pagou_menos`. Se o extrato já pôs no caixa um depósito deste convênio com o mesmo valor, de até 45 dias antes e sem atendimento ligado, é ele que paga as guias, no dia em que caiu: nada nasce, e o `id` da resposta é o dele. Repetir o `id` não recebe duas vezes |
| `POST /convenios/{id}/negar` [RegistrarGlosa ou EditarFinanceiro] `{producao, motivo, texto?, soube_em?}` | `motivo`: `falta_senha`, `senha_vencida`, `carteirinha`, `dados`, `fora_do_prazo`, `papel`, `nao_cobre`, `repetido` ou `outro`, este com `texto`. Devolve `contesta_ate`, contado de `soube_em` |
| `GET /glosas?situacao&convenio_id&mes` [VerFaturamento ou VerFinanceiro] | A fila, por dias que faltam e depois por valor. `situacao=todas` traz as resolvidas. `faltam` negativo já passou, `vezes` é quantas vezes este convênio deu este motivo em um ano |
| `PATCH /glosas/{id}` `{versao, acao, ...}` | `recorrer` `{dia?, recurso?}`, `recuperar` `{valor?, dia?}`, `perder` `{texto?}`, `reabrir` e `corrigir` `{motivo?, texto?, recurso?, soube_em?, contesta_ate?}`. `recuperar` pede BaixarGuia, o resto RegistrarGlosa, ou EditarFinanceiro. O dinheiro que volta entra no caixa e no repasse de quem atendeu; com o mês fechado, como ajuste no primeiro aberto |
| `GET /glosas/{id}/papel` [RegistrarGlosa ou EditarFinanceiro] | A carta de contestação em PDF, para assinar à mão. Sem `recurso`, sai como rascunho. Entra no histórico |

`POST` e `PATCH /autorizacoes` aceitam `procedimento_id`, e o `PATCH` também `senha`. `PATCH /producao/{id}` aceita `senha`. `POST /producao` do serviço que a visita já lançou responde 409 `ja_lancado`. `GET /eu` traz `convenios`: sem nenhum em uso, a tela não mostra nada disto.

## Recibos e notas (`servidor/crates/recibos`)
Tudo sai com a marca Silvea. Dinheiro em centavos. No balcão é quem tem ReceberNoBalcao ou EditarFinanceiro.

`Recibo`: `{id, tipo, numero, paciente_id, paciente, pagador, pagador_cpf, valor, pago_em, emitido_em, emitido_por, cancelado_em, cancelado_motivo, refaz, refeito_por, lancamentos, versao}`. `tipo` é `recibo` ou `estorno`, na mesma contagem. `numero` é `2026/00017`: por clínica e por ano, sem buraco, e o cancelado continua na lista. Enquanto o recibo vale, o pagamento dele não muda: 409 `tem_recibo` no caixa.

| Rota | O que faz |
|---|---|
| `GET /recibos?paciente_id&lancamento_id&de&ate&cursor` [balcão com paciente ou lançamento, VerFinanceiro sem] | Lista. `de` e `ate` são o dia do dinheiro |
| `POST /recibos` [balcão] `{id?, lancamentos: [ids], pagador?: {nome, cpf?}}` | Sem `pagador`, é o paciente, ou o responsável quando ele é menor. Do animal, é o tutor, aqui, na nota e no recibo do ano. De pagamento dividido em formas, basta uma parte. Com a devolução, sai recibo de estorno. 409 `nao_entrou`, `ja_tem_recibo` |
| `GET /recibos/{id}` [balcão ou VerFinanceiro], `GET /recibos/{id}/pdf?via` | PDF. `via=2` diz segunda via. O cancelado sai com "cancelado" atravessado |
| `POST /recibos/{id}/cancelar` [EditarFinanceiro] `{versao, motivo, pin, refazer?: {id?, pagador?}}` | `{recibo, novo}`. Com `refazer`, o novo nasce na mesma hora, com os mesmos pagamentos e outro número |
| `GET /pacientes/{id}/pagamentos?ano` [balcão ou VerFinanceiro] | `{ano, pagadores, itens}`: o que entrou no ano, já sem as devoluções, um total para cada pessoa que pagou |
| `GET /pacientes/{id}/recibo-anual?ano&cpf` [balcão ou VerFinanceiro] | PDF para o imposto de renda. Com mais de um pagador, pede `cpf`: 409 `mais_de_um_pagador` |

### Nota de serviço, módulo `nota_fiscal`
Padrão nacional, leiaute 1.02. `Nota`: `{id, situacao, ambiente, serie, numero, paciente_id, paciente, tomador: {nome, documento, email?, telefone?, endereco?: {ibge, cep, rua, numero, complemento?, bairro}}, valor, competencia, descricao, substitui, substitui_codigo, substituida_por, chave, numero_nfse, emitida_em, recusa_codigo, recusa_texto, cancelada_em, cancelada_motivo, saindo, criada_em, lancamentos, onde, iss_retido, imposto?, versao}`. `onde` é `clinica`, `fora` ou `distancia`. `iss_retido` é a empresa que paga recolhendo o ISS no lugar da clínica. `imposto`, só em `GET /notas/{id}` do que já foi para a fila, é lido do próprio arquivo: `{nbs, classe, retido, cbs, ibs, iss, liquido}`, valores em centavos, e os que o governo calcula só aparecem na emitida. `situacao`: `rascunho`, `na_fila`, `emitida`, `recusada`, `cancelada`, `substituida`. `numero` é o da clínica, dado na primeira ida à fila; `numero_nfse` é o do governo. `saindo` quer dizer que já foi mandada e a resposta não veio: ninguém tira da fila. A resposta chega pelo aviso `nota`.

O envio ao governo ainda não existe neste servidor: a nota é montada, numerada, assinada quando há certificado, e fica `na_fila`. Quando o envio for ligado, a que ficou sem assinatura é assinada na saída, com o certificado da empresa. Se não houver um que sirva, ela volta para `rascunho` com `recusa_codigo: "sem_assinatura"` e o motivo em `recusa_texto`. Nenhuma sai sem assinar.

**IBS e CBS.** As datas, a tabela e o endereço de cada fonte moram em `recibos/src/reforma.rs`. Conta o dia do serviço: regime regular desde 01/10/2026; Simples, desde 01/03/2027, ou desde 01/10/2026 quando `ibscbs_regular` diz que ela recolhe por fora. Antes do dia, a nota sai sem o grupo; depois, só com a classificação confirmada (409 `falta_classificacao`). O servidor propõe pelo anexo do governo, e quem confirma é a gerência com o contador: guarda quem e quando.

| Rota | O que faz |
|---|---|
| `GET /notas/configuracao` [VerFinanceiro ou ConfigurarFaturamento], `PUT` [ConfigurarFaturamento] `{versao, ambiente, serie, simples, simples_apuracao?, regime_especial?, servico, servico_municipal?, aliquota?, tributos_federais?, tributos_estaduais?, tributos_municipais?, leva_inscricao?, descricao?, ibscbs_regular?, iss_retido_empresa?, nbs?, classe?}` | `{config, falta: [{o_que, texto, acao}], servicos: [{codigo, nome, classes: [{nbs, classe, nome, efeito, porque}], onde}], proposto, ibscbs: {regular, simples}}`. `servicos` são os da profissão da clínica, `proposto` é o dela, e a primeira de `classes` é a proposta. `nbs` e `classe` vão juntos e só servem se forem do serviço escolhido. `falta` vazia é pronto para emitir. `ambiente` 1 é de verdade, 2 é teste. `simples`: `nao`, `mei` ou `me_epp`. Alíquota e impostos em centésimos de por cento. São respostas do contador. `versao` 0 cria |
| `GET /notas?situacao&paciente_id&lancamento_id&cursor` [VerFinanceiro], `GET /notas/{id}` | Lista e uma |
| `GET /notas/por-fazer?de&ate` [VerFinanceiro] | Até 500 pagamentos que entraram e ainda não têm nota, sem os de convênio: `{id, dia, descricao, valor, paciente_id, paciente, pagador, falta_cpf}`. Período de até um ano |
| `POST /notas` [EditarFinanceiro] `{id?, lancamentos: [ids], tomador?, descricao?, competencia?, onde?, iss_retido?}` | Rascunho. Para CNPJ, `iss_retido` nasce como a configuração manda; em nota de pessoa é 422 `nao_retem`. Sem `tomador`, é quem pagou, pelo cadastro. CNPJ pede endereço: 422 `falta_endereco`. Sem CPF: 422 `falta_cpf`. 409 `ja_tem_nota`. Sem `descricao`, a da configuração, ou "Serviços de saúde": não diga o procedimento sem precisar |
| `PUT /notas/{id}` `{versao, tomador?, descricao?, competencia?, onde?, iss_retido?}` | Só `rascunho` e `recusada`. O valor é a soma dos pagamentos |
| `POST /notas/{id}/emitir` [EditarFinanceiro] `{versao, pin}` | Vai para a fila com número. Com o envio ligado, espera até 6 s e já devolve `emitida` ou `recusada`. 409 `falta_configurar`, `falta_cadastro`, `falta_certificado`, `pagamento_mudou`, `ja_devolvido` |
| `POST /notas/{id}/recolher` `{versao}` | Da fila para rascunho. 409 `nota_saindo` |
| `POST /notas/{id}/cancelar` [EditarFinanceiro] `{versao, motivo, codigo?, pin?}` | O que não saiu é descartado aqui. `emitida` pede PIN, motivo de 15 letras e `codigo`: 1 erro na emissão, 2 serviço não prestado, 9 outros. Só cancela com o sim do governo: 409 `governo_recusou`, `governo_fora_do_ar`, `emissor_desligado` |
| `POST /notas/{id}/substituir` `{id?, codigo}` | Rascunho que troca uma `emitida`. Códigos 01 a 05 e 99. A antiga vale até a nova sair |
| `GET /notas/{id}/xml?qual` [VerFinanceiro] | `nfse`, `dps`, `pedido_cancelamento` ou `cancelamento`. Sem `qual`, o do governo, ou a declaração |

## Operação (`servidor/crates/operacao`)
Nome de paciente em recado, tarefa e mensagem vem em `paciente: {id, nome}` para quem tem `VerFichaPaciente` e `{oculto: true}` para os outros. O que a pessoa escreve no texto livre aparece para todo o canal. Eventos ao vivo, só com o id: `estoque` (o item), `recado` (o canal), `tarefa` (também na passagem), `mural`, `mensagem` e `bloqueio` (horário ou feriado mudou, chega como `recarregue`).

| Rota | O que faz |
|---|---|
| `GET /painel` [VerAgenda] | O dia de quem abriu, numa ida: `{agora, frase, decisoes: [{id, tipo, titulo, texto, hora, acao: {texto, tela, id}}], na_clinica: [{compromisso_id, paciente_id, nome, profissional, sala, situacao, inicio, ha_min, dura_min}], resumo: {em_atendimento, esperando, por_vir, atendidos, faltaram, texto}}`. Profissional vê a própria agenda, os outros a clínica. Até 12 decisões, a mais urgente primeiro; `texto` é o porquê. Tipos: `contrato`, `espera`, `pagar` (foi atendido hoje e nada entrou no caixa; só para quem recebe), `devolver` (pagou, desmarcou nos últimos 7 dias ou daqui para a frente, e não remarcou; `acao.id` é o lançamento, só para quem devolve), `fechado` (está marcado num período que a clínica fechou e falta remarcar; `acao.id` é o horário, só para quem muda a agenda), `atraso`, `passagem`, `aviso`, `confirmar`, `nao_chegou`, `receita`, `tarefa`, `orcamento`, `estoque`, `validade`, `vencido`, `mensagem`, `cuidado` (cuidado de quem está internado que passou da hora, numa linha só, para quem abre a internação), `prazo` (o que muda por lei e em que dia, só para a gerência: a nota sem a classificação de IBS e CBS, desde 90 dias antes até confirmar, e a receita com retenção que passa a sair em papel, nos 30 dias antes, em clínica onde alguém assina com certificado; e, até 30 dias antes, o certificado da empresa e até três papéis que vencem). Mais de três iguais de `espera`, `nao_chegou` ou `confirmar` viram uma, com `acao.id` nulo. Aviso de alergia vem só como contagem, e só para quem abre prontuário |
| `GET /estoque` [módulo `estoque`] | `{itens: [{id, nome, unidade, unidades, passo, entrega_dias, ativo, saldo, vencido, uso_por_dia, falta_dias, acaba_em, vence_antes: [{lote_id, quantidade, vence_em}], pedir, lotes: [{id, lote, vence_em, saldo, vencido}], versao}]}`. O uso é a média de 30 dias. `saldo` não conta o vencido. `pedir` é acabar antes de a entrega chegar |
| `POST /estoque/itens` `{id?, nome, unidade, unidades, passo?, entrega_dias?}`, `PATCH /estoque/itens/{id}` `{versao, ..., ativo?}` [GerenciarEquipe] | 409 `nome_repetido` |
| `POST /estoque/movimentos` `{id?, item_id, tipo, quantidade, lote?, vence_em?, destino?, motivo?}` | `entrada`, `uso`, `perda` ou `contagem` (a quantidade contada). Devolve o item novo e `movimentos: [{lote, quantidade}]`. Uso sai do lote que vence primeiro e pode sair de dois. Perda e contagem pedem motivo. 409 `sem_saldo`, `lote_vencido` |
| `GET /estoque/itens/{id}/movimentos?cursor` | `{itens: [{id, tipo, quantidade, lote, destino, motivo, por, quando}], cursor}` |
| `GET /recados` [módulo `recados`, como tudo até o mural] | Conversas da pessoa: `{itens: [{id, nome, direta, pessoas, novos, ultimo: {de, texto, enviado_em}, versao}]}`. `novos` vai até 100, que quer dizer 100 ou mais |
| `POST /recados/canais` `{id?, nome, pessoas}`, `PATCH /recados/canais/{id}` `{versao, nome?, pessoas?}` [GerenciarEquipe] | `pessoas` é a lista inteira. Cuidar do canal não dá direito a ler |
| `POST /recados/direta` `{usuario_id}` | Abre a conversa de duas pessoas, sempre a mesma |
| `GET /recados/{canal_id}?cursor` | Do mais novo para o mais velho: `{itens: [{id, de, texto, paciente, enviado_em, respostas, tarefa}], cursor}`. Fora do canal é 404, até para a gerência |
| `POST /recados/{canal_id}` `{id?, texto, paciente_id?}`, `POST /recados/{canal_id}/lido` `{ate?}` | `ate` é o último recado visto; sem ele, tudo até agora |
| `PUT /recados/{id}/resposta` `{resposta}` | `entendi`, `ja_vou`, `feito`, `em_10` ou nulo para tirar |
| `GET /tarefas?feitas&cursor&paciente_id`, `POST /tarefas` `{id?, texto, para?, para_cargo?, paciente_id?, recado_id?, prazo?}` | Sem `para` nem `para_cargo`, é de quem criou. Cada um vê as suas, as do cargo e as que pediu; GerenciarEquipe vê todas. Com `paciente_id`, só as daquela pessoa, e pede VerFichaPaciente |
| `POST /tarefas/{id}/feita` `{versao, feita?}` | `feita: false` desfaz |
| `GET /passagem?dia`, `POST /passagem` `{id?, para, texto, tarefas: [ids]}` | Quem passou, quem recebe e a gerência veem. 422 `tarefa_de_outro` |
| `POST /passagem/{id}/lida` `{pin}` | Só quem recebe. As tarefas abertas da lista passam a ser dela |
| `GET /mural`, `POST /mural` `{id?, titulo, texto?, ate?}`, `DELETE /mural/{id}` [GerenciarEquipe para escrever], `POST /mural/{id}/lido` | `leram` é a conta; `faltam`, com nomes, só para quem publica |
| `GET /ajustes`, `PUT /ajustes/{chave}` [ConfigurarModulos para mudar] `{valor, versao}` | `{itens: [{chave, nome, aceita, padrao, valor, cumpre, versao}]}`. `versao` 0 é nunca mexido. `aceita` diz o tipo e os limites. Chaves: `desconto_livre`, `falta_min`, `confirma_ate`, `parado_min`, `papel`, `receita_dias_simples`, `receita_dias_antibiotico`, `receita_dias_controle`, `receita_vias_antibiotico`, `receita_vias_controle`, `horario_mensagens`, `mensagens_semana`, `mensagens_dia`, `rotinas`, `encarregado_dados`. `cumpre: false` é ajuste guardado que nenhuma parte obedece ainda |
| `GET /horarios` [VerAgenda], `PUT /horarios` [GerenciarEquipe] `{dias: [{dia, de_min, ate_min}], quem_atende?: {pausa?: {de_min, ate_min}}}` | A semana inteira de uma vez; dia que não vem fica fechado. O `GET` traz também `feriados: [{dia, nome}]` de hoje em diante, `pausa`, o intervalo comum de quem acompanha a clínica, e `proprios`, quantos têm expediente diferente. Com `quem_atende`, o expediente de quem acompanhava a clínica muda junto, com a pausa ou sem ela; quem tem horário próprio não é tocado. 422 `pausa_invalida` |
| `PUT /feriados/{dia}` `{nome, manter?}`, `DELETE /feriados/{dia}` [GerenciarEquipe] | Cria um bloqueio do dia inteiro, que a agenda respeita. Com gente marcada, 409 `tem_compromisso`, e `manter: true` fecha assim mesmo sem desmarcar |
| `GET /regras` [ConfigurarModulos] | `{itens: [{id, frase, quando, limite, acao, exceto, profissional_id, ligada, fixa, cumpre, vencida_por, historico, versao}], fixas: [{id, frase, porque, fixa}], pecas: {quando, acoes, exceto}}`. `pecas` é a lista fechada do que dá para escolher; peça serve quando a `area` do gatilho está em `areas`. `cumpre: true` é regra que o painel já aplica (`conf`, `espera`, `passa`, `semass`); as outras ficam escritas até a tela dona obedecer. `vencida_por` é a regra de cima que manda o contrário |
| `POST /regras` `{id?, quando, limite?, acao, exceto?, profissional_id?, nota?}`, `PATCH /regras/{id}` `{versao, ..., ligada?, nota?}`, `PUT /regras/ordem` `{ids}` | A frase sai do servidor. 409 `fixa` para as que protegem o paciente. `ids` é a lista inteira. Até 60 por clínica |
| `POST /regras/testar` `{quando, limite?, acao, exceto?, profissional_id?, caso?: {valor, excecao}}` | `{frase, cumpre, de_hoje, casos: [{caso, acontece, porque}], fez_algo: false}`. Sem `caso`, usa a agenda de hoje para `conf`, `espera` e `passa`. Não grava nada |
| `POST /regras/entender` [ConfigurarModulos, módulo `rotinas`] `{texto}` | Lê a frase por regras. `{entendi, tipo: rotina, regra ou nulo, quando, passos, nivel, profissional_id, frase, trechos: [{de, ate, o_que}], faltou, sobrou, avisos}`. `de` e `ate` contam letras. Não grava nada |
| `POST /regras/provar` [ConfigurarModulos, módulo `rotinas`] `{regra_id?, quando, passos?, nivel?, profissional_id?, dias: 30 ou 90, dia?}` | O que a rotina teria feito com os dados da clínica. `{frase, mensagens, tarefas, pessoas, segurou, esperou, motivos, pararam, normal, maior_dia, pontos: [{dia, min, vai, tarefa, segura}], exageros: [{nome, seriam, em_dias, recebe, horas}], quantos_exageros, fatos, casos, freios, gravou: false}`. Com `dia`, `casos` traz só aquele dia, com nome, hora, texto e por que segurou |
| `GET /regras/feitos?dias=1, 7 ou 30` [ConfigurarModulos, módulo `rotinas`] | `{de, ate, frase, paradas, whatsapp, cortada, itens: [{regra_id, quando, nome, frase, mensagens, tarefas, mostrou, segurou, retirou, desfeitos, esperam, sairam, voltaram, voltou, casos}]}`. `voltaram` só conta quem fez algo depois de a mensagem sair, e o caso está em `casos` |
| `POST /regras/feitos/desfazer` `{ids}` | `{desfeitos, ja_tinham_ido}`. 409 `ja_saiu` quando nada mais dá para voltar |
| `GET /mensagens?situacao&cursor` [GerenciarCampanhas] | Sem `situacao`, as prontas. Cada uma traz `telefone`, `paciente_aceita`, `sai_sozinha` e `aviso`. Sem o WhatsApp oficial ligado, `sai_sozinha` é falso e a tela oferece copiar |
| `POST /mensagens` `{id?, paciente_id, texto, assunto, assunto_id?, sair_em?}`, `POST /mensagens/{id}/aprovar`, `/enviada`, `/cancelar` `{versao}` | Assuntos: `confirmacao`, `aviso`, `retorno`. `aprovar` não envia. `enviada` é a pessoa dizendo que mandou por fora. 409 `paciente_nao_quer` quando a última resposta sobre mensagens foi não |

### Rotinas
A rotina é uma regra com `acao: "rotina"`, `passos` e `nivel`: um motor só. Entra por `POST /regras` e muda por `PATCH /regras/{id}` com `{versao, passos?, nivel?, ligada?, profissional_id?, segue?}`.

- **Passo:** `{n, dias, hora, fazer, para?, texto?}` ou `{n, min, fazer, ...}`. `dias` e `min` contam do acontecido, negativos antes dele; `hora` é em minutos do dia. `fazer` é `mensagem` ou `tarefa`, e `para` é `recepcao`, `quem`, `financeiro` ou `gerencia`. Até 5 passos. `n` é do servidor e não muda quando os outros mudam: é ele que garante uma vez só.
- **Quando:** `r_confirma`, `r_falta`, `r_vaga`, `r_retorno`, `r_orcamento`, `r_conta`, `r_aniversario`, `r_preparo`, `r_resumo`, `r_estoque`. Uma rotina de cada por profissional: 409 `ja_ha_uma`.
- **Nível:** `mostra` só registra, `prepara` deixa a mensagem esperando o sim, `sozinha` manda na hora. Dinheiro e saúde vão até `prepara`, e o servidor recusa o resto. Sem conta de WhatsApp ligada, `sozinha` também espera um toque.
- **Ligar conta 30 dias de prova** e guarda o normal da rotina. Passou de três vezes a média, de uma vez e meia o maior dia e de 12, ela para e fica com `parou: {em, ia, normal, porque}`. `segue: true` libera só o dia de hoje.
- **Freios:** `horario_mensagens`, `mensagens_semana` (soma tudo o que a pessoa recebeu, de rotina ou de gente) e `mensagens_dia`. Aniversário e outro convite só com permissão de divulgação. `PUT /ajustes/rotinas` com `paradas` para todas, e o que estava aprovado e não saiu volta a esperar.
- **Com a equipe:** em `r_confirma`, quem a recepção já perguntou no dia, à mão ou pela fila, não recebe a mesma pergunta da rotina; a tarefa de ligar continua, `nao_atendeu` não conta e `vai_ver` encerra. Em `r_vaga` vale desmarcar por qualquer caminho e a série dos próximos 8 dias; não oferece hora bloqueada, nem duas vezes à mesma pessoa, nem com menos aviso do que ela pediu.
- **Relógio:** um laço por servidor, a cada 30 segundos. A clínica é pega em `rotina_vez` com `skip locked`, cada caso tem linha única em `rotina_feitos`, e a mensagem nasce na mesma transação. Vale do que acontecer depois de ligar.
- **Módulo `hora_do_lembrete`:** com três dias de resposta em 180 dias, a mensagem marcada por dia e hora sai na hora do meio entre as respostas da pessoa. A prova no passado usa a mesma conta.
- `GET /regras` traz `rotinas: {prontas, voz, lacunas, paradas, whatsapp, freios}`, nulo com o módulo desligado. `GET /painel` traz `rotinas: {texto, esperam}` para quem configura.

## Documentos e paciente (`servidor/crates/documentos`)
`assina` diz de quem é a palavra: `profissional`, `recepcao`, `paciente` ou `os_dois`. Com `profissional` ou `os_dois` o documento é **clínico**: ler pede também `VerProntuario` e entra no histórico; escrever, emitir e cancelar é só de quem prescreve, no próprio nome. Os outros pedem `ColherAssinaturaPaciente`. Atestado, exame e encaminhamento são sempre clínicos. Todas as rotas de documento pedem `VerDocumentos`.

| Rota | O que faz |
|---|---|
| `GET /documentos?dia&situacao&paciente_id&cursor` | `{itens: [{id, tipo, titulo, assina, situacao, paciente: {id, nome}, por, quando, visto_em, paciente_assinou_em}], cursor}`, 50 por vez, do mais novo. Sem o texto. Quem não vê prontuário não recebe os clínicos |
| `GET /documentos/modelos?area` | `{areas: [ids], itens: [{id, tipo, nome, texto, assina, areas: [ids], ativo, sozinhos, perguntas, normas: [{nome, link}], da_norma, conferir, mudado_em, mudado_por, versao}]}`. Vêm só os da área de quem está na sessão, se a clínica a tiver; para os outros, os de todas as áreas da clínica. `?area=` pede uma (422 `area_desconhecida`). `areas` vazia no modelo serve a todas. Campo é `[entre colchetes]`. `sozinhos` o sistema preenche, `perguntas` a tela pergunta. `conferir: true` é texto da casa que ainda pede a leitura de um profissional: some quando a clínica põe o dela. `da_norma` é o texto de fábrica da folha que segue norma, e vazio nas outras: o ajuste por frase, que roda na tela, não tira o que está nele. `versao` 0 é o modelo pronto que a clínica nunca mudou |
| `PUT /documentos/modelos/{id}` [ConfigurarModulos] `{versao, tipo, nome, texto, assina, ativo?, areas?}` | O modelo. Sem `areas`, ficam as que já estavam. `versao` 0 muda um pronto ou cria outro, com id da tela. 422 `quem_assina` |
| `POST /documentos` `{id?, paciente_id, modelo_id, atendimento_id?, campos: {nome: resposta}}` | 201 Documento em rascunho. 409 `modelo_desligado`, 422 `outra_area` quando o modelo é de outra profissão |
| `GET /documentos/{id}` | Documento: `{id, tipo, titulo, assina, situacao, paciente, profissional, por, atendimento_id, modelo_id, base, campos, faltam, texto, emitido_em, resumo_hash, visto_em, paciente_assinou_em, paciente_assinatura: {nome, modo, traco?}, paciente_resumo, cancelado_em, cancelado_motivo, link: {expira_em, aberto_em}, criado_em, versao}`. `base` tem os colchetes, `texto` é o que sai no papel |
| `PUT /documentos/{id}` `{versao, titulo?, base?, campos?}` | Documento com `faltam` refeito. `campos` vai inteiro. 409 `emitido` |
| `DELETE /documentos/{id}` | 204, só rascunho. 409 `emitido` |
| `GET /documentos/{id}/papel` | PDF: o que saiu, ou o rascunho com a marca. Assinado pelo paciente no celular, sai com o registro dessa assinatura. 409 `cancelado` |
| `POST /documentos/{id}/emitir` `{versao, pin, cid_autorizado?}` | Gera e guarda o PDF, com o certificado se houver: a resposta traz `papel` e, se for o caso, `aviso_certificado` (ver Papel em `API.md`). `emitido`, ou `aguarda_paciente` quando o paciente assina. 422 `falta_preencher`, 409 `sem_conselho` quando a folha é de quem atende e falta o registro, menos na estética e na podologia, 422 `resposta_invalida` quando hora, dia, número de dias ou CPF não existe, pelo nome do campo, 422 `falta_autorizacao_cid` quando há CID: a tela pergunta ao paciente e manda de novo com `cid_autorizado: true` |
| `POST /documentos/{id}/cancelar` `{versao, pin, motivo}` | O texto e a assinatura ficam, e o link para de abrir |
| `POST /links` `{assunto, assunto_id}` | 201 `{url, expira_em}`. O segredo aparece uma vez, depois do `#`. Link novo encerra o anterior do mesmo assunto. 422 `falta_nascimento`, ou `falta_telefone` quando é animal e o tutor está sem telefone (aí o nascimento não faz falta), 409 `sem_link` quando ainda não é hora ou já passou |
| `GET /pacientes/{id}/consentimentos` [VerFichaPaciente] | `{atual: {mensagens, campanhas, imagem, pesquisa, gravacao}, itens}`. Nulo é que ninguém perguntou, e não vale como sim |
| `POST /pacientes/{id}/consentimentos` [EditarPaciente] `{id?, finalidade, aceita, origem}` | 201. Cada resposta é uma linha nova; vale a última |
| `GET /avisos?paciente_id&cursor` | O que o paciente disse pelo celular e espera alguém, do mais antigo: `{itens: [{id, tipo, paciente, assunto_id, dados, criado_em}], cursor}`. `alergia` só com `VerProntuario`, `cadastro` com `EditarPaciente`, `orcamento` com `VenderPacote` |
| `POST /avisos/{id}/conferir` `{resultado: registrado, descartado ou visto, nota?}` | 204. Não registra nada sozinho: alergia se registra no prontuário e cadastro se muda na ficha. Alergia dada como `registrado` sem estar na ficha continua avisando na receita. 409 `ja_conferido` |
| `GET /preconsultas/{compromisso_id}` [VerProntuario] | `{compromisso_id, paciente_id, situacao: nao_comecou, comecou, enviada ou conferida, respostas, perguntas: [{id, pergunta, resposta, valor}], termo, enviada_em, conferida_em, conferida_por, versao}`. As respostas só depois do envio. `perguntas` são as da área, na ordem, com o texto que a pessoa leu e a resposta já em palavras ("5,2 kg", "Menos que o normal"): a tela só escreve |
| `POST /preconsultas/{compromisso_id}/conferir` [VerProntuario] `{versao}` | Daí em diante o paciente não muda mais. 409 `falta_enviar`, `ja_conferida` |

Assunto do link, quem cria e até quando vale: `documento` já emitido (quem pode ler), até o fim do dia, ou do dia seguinte quando faltam menos de 2 horas; `receita` assinada [VerProntuario], 7 dias; `orcamento` enviado [VenderPacote], até a validade e no máximo 30 dias; `preconsulta` e `chegada`, com o id do compromisso [EditarAgenda ou MovimentarFila], até o fim do dia da consulta. Por vídeo, o de `chegada` também se cria com a consulta já aberta.

A assinatura do paciente é registro interno, com resumo do texto. Não é assinatura digital com certificado ICP-Brasil, e a tela não pode dizer que é.

### Lado do paciente
Sem sessão. O segredo vem do `#` do endereço e vai no cabeçalho `x-link`, com `x-silvea: 1`. A primeira abertura em cada aparelho pede a chave e devolve um cookie que a tela não lê; dali em diante `POST /p/abrir {}` reabre sem ela. Vale o último aparelho, mesmo que a ficha mude depois. Cinco erros encerram o link. Link que não existe, venceu, foi encerrado, é de outra clínica ou veio com a chave errada: sempre 422 `link_fechado`, com a mesma frase.

**A chave**, em todos os assuntos: de gente, a data de nascimento; de animal, os 4 últimos números do telefone do tutor (`tutores.telefone`), porque a data dele costuma ser estimada. Quem decide é o servidor (`chave_do_paciente`, na 0087).
- `link_fechado` diz o que perguntar: `erro: {codigo, mensagem, chave: "nascimento" ou "telefone"}`. A tela manda `POST /p/abrir {}`, lê `erro.chave` e mostra o campo certo. Link que não existe responde com a chave da clínica.
- A chave do outro tipo conta como erro. 422 `telefone_invalido` (não são 4 números) e `pedido_invalido` (vieram as duas) não contam.
- No link de animal, o quinto erro e tudo depois dele respondem 429 `muitas_tentativas`, também com `erro.chave` e sem `Retry-After`: esperar não adianta, a clínica manda outro. No de gente continua `link_fechado`.

Nada fica guardado no aparelho (`no-store`). Muitos erros da mesma origem: 429.

| Rota | O que faz |
|---|---|
| `POST /p/abrir` `{nascimento}`, `{telefone_final: "0000"}` ou `{}` | `{assunto, expira_em, paciente, [assunto]: {...}}`. `paciente` é só como a pessoa é chamada. `encarregado_dados` é o texto do ajuste de mesmo nome, ou nulo: mostre no rodapé. `telefone` é o da clínica, ou nulo |
| `PUT /p/preconsulta` `{versao, respostas}` | `{versao, faltam}`. Pode vir pela metade. Mudar depois de enviar volta a rascunho. 409 `ja_conferida` |
| `POST /p/preconsulta/enviar` | `{versao, enviada}`. 422 `falta_responder`. Alergia nova, cadastro mudado e alergia registrada que o paciente nega viram aviso, nunca registro |
| `POST /p/chegada` | Com link de `chegada` ou de `preconsulta`: `{situacao, inicio, tipo, duracao_min, preparo, profissional, chegou_em, posicao, previsao}`, com o `preparo` só até a chegada, e `area`, `jeito`, `por_video` e `tutor`, em `API-AREAS.md`. Marca `chegou`; repetir devolve a mesma chegada. 409 `ainda_nao` antes do dia |
| `POST /p/pagar` | Com link de `chegada` ou de `preconsulta`, no módulo `pix_consulta`: cria a cobrança da visita, a receber, e devolve `{valor, pago, pix: {codigo, qr, nome, sozinho}}`. Pagou a menos: vem também `entrou`, e `valor` é o que falta. Com crédito na clínica, vem `credito`. Repetir devolve a mesma. O valor é o da tabela da clínica, nunca o do pedido. 409 `nada_a_pagar` no convênio, no que já foi pago e sem chave Pix. Quem dá baixa é a clínica: nada aqui sabe que o dinheiro caiu. `/p/abrir` e `/p/chegada` trazem o mesmo em `a_pagar`, ou nulo |
| `POST /p/atraso` `{minutos}` | "Vou me atrasar", com os mesmos links. De 5 a 90, e 0 tira o aviso. Devolve o mesmo de `/p/chegada`, com `atraso_min` e, para quem ainda não chegou, `casa_atrasada_min` (quanto a agenda corre atrasada, a partir de 10 minutos). A agenda recebe na hora, e remarcar apaga o aviso. 409 `ainda_nao`, `passou` |
| `POST /p/presenca` `{resposta: vou, nao_vou ou outro_dia, compromisso_id?}` | Antes da hora, com os mesmos links e com o de `agendar`, que manda em `compromisso_id` qual dos horários da pessoa. `vou` confirma, `nao_vou` desmarca, `outro_dia` desmarca e põe a pessoa na lista de espera. Devolve o mesmo de `/p/chegada`; desmarcado por ela vem com `pode_voltar`, e `vou` traz de volta enquanto o horário estiver livre: senão, 409 `horario_ocupado`. 409 `passou`, `mudou`. A chegada e o atraso de horário desmarcado dão 409 `desmarcado` |
| `POST /p/documento/assinar` `{nome, traco?}` | `{situacao, assinado_em, assinado_por}`. `traco` é o caminho do desenho (`M10 20 L30 40`); sem ele vale o nome escrito. 422 `falta_nome`, `falta_assinar`, `desenho_invalido`. 409 `ja_assinado`, `so_leitura` |
| `GET /p/papel?folha` | O PDF com a assinatura digital, o mesmo que a farmácia confere. Só com link de `documento` ou `receita`, e só as folhas que vieram em `pdfs`. 404 para as outras |
| `POST /p/orcamento/resposta` `{resposta: quero, pensando ou nao_quero, texto?}` | Vira aviso para a equipe, não fecha sozinho. 409 `orcamento_fechado` |
| `POST /p/vagas` `{tipo_id, profissional_id?, de}` [módulo `agendamento_online`] | Sete dias a partir de `de`: `{itens: [{profissional_id, inicio, fim}]}`, até 60, de daqui a duas horas até 60 dias |
| `POST /p/agendar` `{id?, tipo_id, profissional_id, inicio}` [módulo `agendamento_online`] | 201 `{id, inicio, situacao}`. Só em horário livre da lista. Para hoje ou amanhã nasce `confirmado`; mais longe, `marcado`. Na agenda, `marcou_sozinho`. 409 `horario_ocupado`, `ja_marcou` com dois horários futuros marcados por aqui |

`/p/abrir` por assunto:
- `para_casa`: o de hoje, a semana e o que já foi marcado, em `API-AREAS.md`. Marcar é `POST /p/para-casa/marcar`, e tirar, `POST /p/para-casa/desmarcar`
- `agendar`: `{tipos: [{id, nome, duracao_min, preparo, profissionais: [{id, nome}]}], marcados: [{id, inicio, tipo, profissional}]}`. Só tipos com `online: true`. O link sai de `POST /links {assunto: agendar, assunto_id: o paciente}` e vale 7 dias
- `documento`: `{tipo, titulo, texto, situacao, emitido_em, resumo_hash, assinado_em, assinado_por, profissional, pdfs}`. `pdfs` são as folhas com assinatura digital, `[{folha, titulo}]`: vazio quando saiu para assinar à mão
- `receita`: `{assinada_em, resumo_hash, itens, profissional, pdfs}`, sem os avisos da equipe
- `orcamento`: `{titulo, situacao, total, desconto, parcelas, valido_ate, profissional, itens, resposta, a_pagar}`. `a_pagar` só depois que a clínica fecha: a próxima parcela em aberto, `{valor, vence_em, parcela, parcelas, resto, pix: {codigo, nome, qr, sozinho} ou null}`
- `preconsulta`: `{inicio, tipo, duracao_min, preparo, situacao, chegou_em, profissional, respostas, enviada_em, conferida, versao, cadastro: {nome, telefone_final, email, convenio}, termo, area, perguntas: [Pergunta], apoio}`, com o e-mail coberto. As perguntas da área estão logo abaixo
- `chegada`: o mesmo de `POST /p/chegada`. `preconsulta` traz também tudo o que está ali

`respostas`: `{dados_certos, cadastro: {nome?, telefone?, email?, convenio?}, motivo, conta, alergia: nao, sim ou nsei, alergias: [{substancia, reacao?}], sem_remedio, remedios: [texto], autorizacao: {nome, traco?}, chamar, ajudas: [letra, calma, roda, libras]}`. `cadastro` leva só o que mudou. `faltam` usa os nomes `dados`, `alergia`, `remedios`, `autorizacao` e `chamar`.

**Perguntas da área.** Quem define é o servidor (`documentos/src/perguntas.rs`), pela área de quem vai atender. Médica e odontologia recebem `perguntas: []` e nada muda para elas.
- `Pergunta`: `{id, texto, tipo: escolha | texto | numero | sim_nao | escala, principal, opcoes?: [{id, texto}], de?, ate?, unidade_um?, unidade?}`. `opcoes` só em `escolha`; `de` e `ate` em `numero` e `escala` (sempre de 0 a 10). `unidade_um` vale acima de 0 e abaixo de 2 ("1 copo", "1,5 hora"); `unidade`, no resto.
- A resposta vai em `respostas.perguntas`, `{id: valor}`: o id da opção, o texto (até 2000 letras), o número, `true` ou `false`, ou o inteiro da escala. `null`, vazio e pergunta de outra área saem sem erro. 422 `resposta_invalida` diz qual pergunta.
- Nenhuma é obrigatória. Nem o motivo, que saiu de `faltam`: quem prefere contar só para quem atende manda sem ele. A que vem com `principal: true` já diz o motivo, e a tela não pergunta de novo.
- `apoio` é `null`, menos na psicologia: `{texto, telefones: [{nome, numero, texto}]}`, com o CVV 188 e o SAMU 192. Mostre sempre, com o número de tocar. Não há pergunta de risco pelo celular.
- Ids por área: nutrição `objetivo, refeicoes, intestino, agua, sono, treino, restricao, nao_come`; veterinária `notou, desde, come, bebe, fezes, vomito, onde_vive, outros_animais, peso`; psicologia `trouxe, ja_fez, mora_com, emergencia`; fisioterapia `onde, desde, dor, nao_consegue`; fonoaudiologia e terapia ocupacional `onde, desde, nao_consegue`; estética `incomoda, ja_fez, gestacao, medicamentos`; podologia `diabetes, sensibilidade, calcado`.
- Em veterinária o `termo` fala do prontuário do animal.

## Relatórios, RDO e opinião (`servidor/crates/relatorios`)
Todo número tem uma conta só: o RDO, a tela e a planilha saem da mesma consulta em `modelos.rs`. Eventos ao vivo: `opiniao` e, para nota até 6, `tarefa`.

| Rota | O que faz |
|---|---|
| `GET /relatorios` | Só os que o cargo abre: `{itens: [{id, grupo, nome, diz, por_profissional}]}`. Grupos: Agenda, Dinheiro, Pacientes, Clínica. `devolucoes` é só dinheiro devolvido a quem já tinha pago; cobrança cancelada não entra |
| `GET /relatorios/{id}?de&ate&profissional_id&formato` | `{id, nome, de, ate, colunas: [{nome, tipo}], linhas: [[...]], total, cortada, definicoes}`. `tipo` é `texto`, `numero`, `dinheiro` (centavos), `porcento` (centésimos), `minutos`, `dia` ou `hora` (já escrita na hora da clínica). Até 400 dias e 500 linhas na tela. `formato=csv` ou `xlsx` baixa até 20 mil linhas; com nome de paciente, fica no histórico |
| Relatório `margem`, módulo `margem` [VerFinanceiro] | Por procedimento, pelo dia em que o dinheiro entrou, sempre a média por atendimento: `Quantos`, `Preço`, `Material`, `Taxa`, `Repasse`, `Sobra`, `Margem`, `Sala, em minutos`, `Sobra por hora`. O que falta para a conta vem como a frase `"sem dado"` no lugar do número: material que ninguém lançou, repasse de mês que não fechou, tempo de visita com mais de um procedimento. Sem o repasse não há sobra. Módulo desligado: some da lista e responde 403 |
| `GET /relatorios/{id}/papel?de&ate&profissional_id` | O mesmo relatório em PDF deitado, com o cartão "O que cada número quer dizer". Até 300 linhas: passou disso, o papel diz que foi cortado e manda baixar o arquivo. Relatório com nome de paciente entra no histórico |
| `GET /rdo?dia` [VerIndicadores ou VerFinanceiro] | `{dia, hoje, fechado_em, numeros: [{chave, grupo, nome, diz, tipo, dia, acumulado}], tabelas: {atendimentos, recebido, producao}, mudou: [{chave, nome, tipo, era, agora}], por_quem: [{quando, quem, acao, alvo, alvo_id, motivo}], desfeito: [{quando, quem, o_que, motivo}], aqui: {atendimento, chegou}}`. `aqui` é quem já está na clínica. `desfeito` é o que alguém voltou atrás naquele dia, sem nome de paciente. `acumulado` vai do dia 1 até o dia pedido. O dia fecha sozinho depois de 0h05, e a foto não muda. `mudou` compara a foto com agora. Cada cargo vê só as linhas que pode |
| `GET /rdo/{dia}/papel` [VerIndicadores ou VerFinanceiro] | O dia em PDF, com o que mudou depois do fechamento, o que foi desfeito e as anotações. Dia fechado usa os números guardados |
| `POST /rdo/anotacoes` `{id?, dia, texto}`, `PATCH /rdo/anotacoes/{id}` `{tirada}` | O que aconteceu no dia e nenhum número conta. As duas devolvem as anotações do dia, que também vêm em `GET /rdo`: `anotacoes: [{id, texto, de, criado_em, minha}]`. Tirar volta com `tirada: false`; cada um mexe nas suas, a gerência em todas |
| `GET /retorno?de&ate` [VerIndicadores] | O que voltou porque alguém foi atrás: `{total: {quantos, recebido}, grupos: [{tipo, quantos, recebido}], casos: [{tipo, compromisso_id, orcamento_id, paciente_id, paciente, profissional, desde, quando, recebido}], cortada, mensalidade}`. Tipos, na ordem em que valem: `espera` (veio de quem esperava vaga), `campanha` (marcou até 30 dias depois de mensagem de retorno ou campanha), `falta` (remarcou até 30 dias depois de faltar), `contato` (primeira consulta de quem procurou a clínica) e `orcamento` (fechou depois de alguém chamar). Só consulta finalizada, cada uma uma vez, e só o primeiro horário depois do que foi feito. `recebido` e `mensalidade` só com VerFinanceiro |
| `GET /contador?mes=2026-11` [VerFinanceiro], módulo `pasta_contador` | O que vai na pasta do contador, antes de baixar: `{mes, corre, entrou, saiu, taxas, sobra, a_entrar, a_sair, formas: [{nome, quantos, entrou, saiu}], categorias: [...], arquivos: [{id, nome, diz, linhas}], falta: [{id, quantos, valor}]}`. Os totais são os de `GET /caixa` no mesmo mês. `corre`: o mês não acabou. `falta`, na ordem: `sem_confirmar_entrada` e `sem_confirmar_saida` (venceu e ninguém confirmou), `nota_recusada`, `nota_na_fila`, `nota_sem_xml`, `repasse_aberto`, `sem_papel` (paciente pagou e não tem recibo nem nota). 422 `periodo_invalido`, 409 `mes_grande` acima de 50 mil linhas |
| `POST /contador` `{mes, pin}` [VerFinanceiro], módulo `pasta_contador` | O zip: `LEIA-ME.txt`, `resumo.pdf`, `caixa.csv`, `em-aberto.csv`, `recibos.csv`, `estornos.csv`, `notas.csv`, `repasses.csv` e `notas/{chave}.xml`. Arquivo sem linha não vai, e o LEIA-ME diz qual. Nota só do ambiente de verdade; repasse só fechado. Fica no histórico. 409 `pasta_ocupada`: já há duas saindo, tente de novo |
| `GET /opinioes?de&ate&profissional_id&abertas&cursor` [VerIndicadores, ou o próprio profissional] | `{respostas, nps, notas: [quantas de 0 a 10], so_a_nota, itens: [{id, quando, nota, texto, paciente_id, paciente, telefone, profissional, tratada_em, tratada_por, tratamento, versao}], cursor}`. Quem atende vê só as contas, com `so_a_nota`. `abertas` são as notas até 6 sem tratamento |
| `POST /opinioes/{id}/tratar` [VerIndicadores] `{versao, tratamento}` | O que foi feito com quem saiu triste |

O convite é `POST /links` com `assunto: "opiniao"` e o id do compromisso finalizado. Vale 14 dias, uma vez por visita e uma por mês: 409 `sem_link`. No celular, `POST /p/abrir` traz `opiniao: {profissional, quando, nota, texto}` e `POST /p/opiniao` recebe `{nota, texto?}`. Depois de enviada não muda: 409 `ja_respondeu`.

## Especialidades (`servidor/crates/clinico`)
Módulo desligado: 403 `modulo_desligado` em todas.

### Arcada, módulo `arcada_3d`
| Rota | O que faz |
|---|---|
| `GET /pacientes/{id}/arcada` [VerProntuario] | `{dentes, plano, versao, mudada_em, mudada_por, orcamento: {id, situacao}}`. Boca que ninguém marcou vem vazia, com `versao` 0 |
| `PUT /pacientes/{id}/arcada` [EditarProntuario] `{versao, dentes, plano}` | A arcada. Cada gravação guarda a versão anterior. 422 `arcada_invalida` |
| `GET /pacientes/{id}/arcada/versoes?cursor` e `/versoes/{versao}` [VerProntuario] | `{itens: [{versao, quando, por}], cursor}`, e a boca de uma versão |
| `POST /pacientes/{id}/arcada/orcamento` [Prescrever] `{versao}` | 201 `{orcamento: {id, situacao}, itens, total, sem_preco}`. Um item por tratamento. Atualiza o rascunho que já saiu daqui e não mexe no que o balcão acrescentou; enviado não muda, nasce outro. Mudou o tanto de itens, o título volta a ser o da arcada. `total` e `preco` vêm nulos para quem não vê dinheiro. 422 `plano_vazio` |

`dentes`: `{"46": {f: {O: "carie"}, falta, polpa, trinca, canal, coroa, impl, ponte, nota}}`, faces `O V L M D`, estados `carie` e `rest`. `plano`: `[{id, n: 46, k: rest, canal, coroa, impl, ponte, extr ou espera, fora?, procedimento_id?, visita?}]`, um por dente; `fora` não vai para o orçamento.

O preço vem de Procedimentos: o `procedimento_id` escolhido, o de mesmo nome (Restauração, Canal e coroa, Coroa, Implante e coroa, Ponte de três dentes, Extração) ou a soma das etapas (Tratamento de canal, Implante, Coroa do implante, Preparo da ponte, Ponte). Sem preço, o item entra com 0 e `sem_preco: true`: a tela avisa antes de enviar.

### Infusão, módulo `infusao`
| Rota | O que faz |
|---|---|
| `POST /infusoes` [Prescrever] `{id?, paciente_id, compromisso_id?, indicacao, orientacao, inicio?, itens}` | 201 Folha em rascunho, com `avisos`. A `via` do item: `ev`, `im`, `sc`, `vo` ou `outra`, esta com a `observacao` dizendo por onde. A tela ainda não oferece `outra`, só mostra a que já estiver na folha |
| `GET /infusoes?paciente_id&cursor` [VerProntuario] | `{itens: [{id, situacao, indicacao, medicamentos, profissional, criada_em, assinada_em, encerrada_em}], cursor}` |
| `GET /infusoes/sala` [VerProntuario] | Todas as folhas abertas, também a esquecida de ontem: `{itens: [{id, situacao, poltrona, paciente, alergias, profissional, inicio, assinada_em, termina_em, faltam, itens, checagens, versao}]}` |
| `GET /infusoes/{id}` [VerProntuario] | Folha: o que foi escrito, mais `checagens`, `faltam`, `avisos`, `resumo_hash`, `poltrona`, `encerrada_em`, `encerrada_por`, `suspensa_motivo`, `versao` |
| `PUT /infusoes/{id}` [Prescrever] `{versao, indicacao, orientacao, inicio?, itens}` | Só rascunho, e só de quem escreveu. 409 `assinada` |
| `POST /infusoes/{id}/assinar` [Prescrever] `{versao, pin, cientes}` | `cientes` igual à receita, e alergia registrada trava igual. 422 `folha_vazia`, `falta_completar` |
| `GET /infusoes/{id}/papel?via` [VerProntuario] | PDF da folha. `via`: `prescricao` (padrão) é a guardada, ou o rascunho com a marca; `sala` é a folha para a caneta, com as horas, quem fez, os motivos e a suspensão já registrados. A folha traz `papel` e, ao assinar, `aviso_certificado` |
| `POST /infusoes/{id}/checagens` [VerProntuario] `{id?, item_id, tipo: feito ou nao_feito, hora?, motivo?, corrige?, correcao?}` | 201 Folha. 409 `duas_pessoas` (quem prescreve não checa), `ja_checado`, `ja_corrigido`, `folha_fechada`. 422 `falta_motivo`, `hora_futura`, `hora_antiga` (mais de um dia), `antes_da_prescricao`: feito antes da assinatura só com `motivo`, que fica na folha |
| `PUT /infusoes/{id}/poltrona` [VerProntuario] `{versao, poltrona}` | De 1 a 200, ou nulo. 409 `poltrona_ocupada` |
| `POST /infusoes/{id}/encerrar` [VerProntuario] `{versao, pin}` | 409 `falta_checar`. O que é só se precisar não impede |
| `POST /infusoes/{id}/suspender` [Prescrever] `{versao, pin, motivo}` | O que já foi checado fica |

Item: `{id, medicamento_id?, medicamento, dose, diluente, volume_ml, minutos, via: ev, im, sc ou vo, se_necessario, espera_min?, observacao}`. O `id` é da tela e é obrigatório. A resposta soma `gotas_min` (20 gotas por mL), `ml_h`, `previsto_em` e `termina_em`: é conta do que a pessoa escreveu, o sistema não escolhe dose nem tempo. Cada bolsa começa `espera_min` depois da anterior, 5 quando não diz. Aviso novo: `ritmo`, acima de 200 gotas por minuto, sem travar.

Errou a checagem: manda outra com `corrige` (o id da errada) e `correcao` (o que estava errado). As duas ficam; a errada vem com `corrigida: true`.

Situações: `rascunho`, `assinada`, `em_curso` (a primeira checagem põe), `encerrada`, `suspensa`.

## IA e consulta falada (`servidor/crates/ia`)
Quatro módulos, desligados: `ia_escrita`, `consulta_falada` (pede `ia_escrita`), `ia_numeros` e `ia_conversa` (pede `assistente`). Além do módulo, a gerência precisa aceitar o acordo. Sem fornecedor no servidor, `cabeca` vem falso e a tela esconde os botões.

| Rota | O que faz |
|---|---|
| `GET /ia` | `{cabeca, ouvido, acordo: {aceita, por, quando} ou null, usados, sugeridas, aceitas, custo, teto}`, tudo deste mês. `custo` em milionésimos de dólar, só para quem tem ConfigurarModulos |
| `PUT /ia/acordo` [ConfigurarModulos] `{aceita, teto?, pin}` | Cada mudança é uma linha nova; as antigas ficam |
| `POST /atendimentos/{id}/organizar` `{id?, texto?, gravacao_id?}` | 202 com o pedido. Avisa em `ia` quando acaba. Só o dono do atendimento aberto |
| `POST /ia/perguntas` `{id?, texto, hoje, relatorios: [{id, nome, diz}], pessoas: [{id, nome}]}` | 202. A resposta é um dos relatórios enviados, um período e uma pessoa da lista, ou nenhum. Número da clínica não sai |
| `POST /ia/conversa` `{id?, texto, hoje, minuto, faz, temas, profissionais, tipos, equipe, antes, aberto}` | 202, assunto `conversa`. Lê a frase do Assistente quando as regras da tela não entendem. Nunca faz nada. Está logo abaixo |
| `GET /ia/pedidos?cursor` | `{itens: [{id, assunto, quem, saiu, situacao, erro, total, aceitos, criado_em, demorou_ms, custo}], cursor}`. Com VerAuditoria vê o de todos, sem ela só o próprio. `assunto` é `organiza`, `numeros` ou `conversa`; em `conversa`, `total` zero quer dizer que a IA não entendeu |
| `GET /ia/pedidos/{id}`, `POST /ia/pedidos/{id}/decidir` `{aceitos}` | Só quem pediu. Zero quer dizer que desfez. Do assunto `organiza`, a resposta traz também `ajuda_ia` e `ajuda_ia_contada_em` do atendimento, gravados junto: 409 `encerrado` se ele já fechou. A tela só põe o texto depois desta resposta |
| `PUT /atendimentos/{id}/ajuda-ia` [EditarProntuario] `{contada}` | Quem foi atendido soube que a IA ajudou, ou foi engano. Só o dono do atendimento aberto. Devolve `{ajuda_ia, ajuda_ia_contada_em}`. Não muda a versão. 409 `sem_ajuda`, `encerrado` |
| `GET`, `POST /atendimentos/{id}/gravacoes` `{id?, concordou}` | Sem `concordou` é 422 `sem_consentimento`. O sim fica nos consentimentos do paciente |
| `PUT /gravacoes/{id}/pedacos/{n}?de_ms=` | WAV de 16 kHz, um canal, 16 bits, até 500 KB. Repetir o mesmo `n` não duplica |
| `POST /gravacoes/{id}/parar`, `GET`, `DELETE /gravacoes/{id}` | Apagar tira as falas do banco na hora |

Item do rascunho: `{parte: queixa, exame, conduta ou orienta, texto, fontes: [posição da frase], alertas: [{tipo, o_que}]}`. Tipos: `sem_fonte`, `numero`, `negacao`, `palavra`. Com alerta, entra desmarcado.

**A frase do Assistente (`POST /ia/conversa`).** A tela manda o que a pessoa escreveu e só o que ela já vê e pode: `texto` (3 a 600 letras), `hoje` (AAAA-MM-DD), `minuto` do dia, `faz` e `temas` com os códigos de `web/src/faz` e `web/src/pergunta`, `profissionais: [{id, nome, diz}]`, `tipos` e `equipe: [{id, nome}]` (até 300 cada), `antes: [{quem: pessoa ou silvea, texto}]` (até 8, com 300 letras cada) e `aberto`, que diz se há um paciente na tela. Código que o servidor não conhece é ignorado.

`resultado`: `{passos: [{faz, frase, quem?, dela?, prof?, tipo?, dia?, ate?, hora?, turno?, encaixe?, dias?, exames?, area?, motivo?, valor?, forma?, para?, texto?, item?, quantidade?, minutos?, remedios?: [{nome, como}]}], pergunta?: {tema, de, ate, quem?}, fala?}`. `hora` em minutos do dia, `turno` é `manha`, `tarde` ou `noite`, `valor` em centavos, `forma` como no caixa, `para` é o id de alguém da equipe, `todos`, `Recepcao`, `Financeiro`, `Enfermagem` ou `Gerencia`. Em `mensagem`, `motivo` é `confirmar`. `total` é o número de passos, ou 1 quando só há pergunta.

- O que sai: a frase e o `antes` com nome, telefone, documento e e-mail trocados por marcas, e as listas de quem atende, da equipe e dos tipos. As palavras da frase são conferidas com as dos pacientes e tutores da clínica; quem ainda não tem ficha se esconde por exclusão, porque toda palavra que o servidor não conhece vira marca. O mapa das marcas só existe na memória do pedido, e o resultado volta com as palavras da pessoa.
- O que volta é conferido, e o que não passa cai, campo por campo, para a tela perguntar: código fora das listas enviadas, dia fora de um ano atrás a dois à frente, `ate` que não vem depois de `dia`, número que ninguém disse (`valor`, `hora`, `dias`, `minutos`, `quantidade`), nome que não estava na conversa, remédio e exame que a pessoa não escreveu letra por letra, motivo e texto com palavra de fora. No máximo 8 passos.
- `fala` tem até 240 letras e só vem sem passo e sem pergunta. Se ela diz que algo foi feito ou dá conselho de saúde, é trocada por um pedido para escrever de outro jeito.
- O `resultado` deste assunto some do banco depois de um dia, e não vai no arquivo que a clínica leva embora. A conta de uso fica.

Erros: `ia_fora` (sem fornecedor), `sem_acordo`, `teto_da_ia`, `ia_ocupada`, `som_invalido`, `falta_texto`, `texto_longo`, `pedido_invalido`.

No servidor: `SILVEA_IA_CHAVE` e `SILVEA_IA_MODELO` andam juntas. Só com elas, o fornecedor é o Claude. Com `SILVEA_IA_ENDERECO`, é qualquer um que aceite `POST {endereço}/chat/completions` (sempre `https`, menos na própria máquina), e `SILVEA_IA_MAIS` é um objeto JSON com o que só ele entende. Quem não aceita formato fechado recebe o formato escrito no pedido, e a resposta passa pela mesma conferência. `SILVEA_IA_PRECOS` é `entrada,saída` em dólares por milhão, para a conta do custo; `SILVEA_OUVIDO` é o endereço de um whisper-server. Sem elas, o sistema funciona e a IA não aparece.

## Assistente (`servidor/crates/ia/src/assistente.rs`)
Módulo `assistente`, ligado, pede `faz_para_mim`. Guarda a conversa da pessoa com a Silvea. O que ela pede é feito pela tela, nas rotas de sempre, com a permissão e o desfazer de cada uma. Só quem escreveu lê: colega, gerência e outra clínica recebem 404.

| Rota | O que faz |
|---|---|
| `GET`, `PUT /assistente/jeito` `{versao, fundo, chama, antes, atalhos: [{id, nome, passos}]}` | O Assistente do jeito da pessoa, que só ela lê. `fundo`: `dia`, `mar`, `lago`, `luz`, `praia`, `serra`, `nuvem` ou `liso`. Até 20 atalhos, de 1 a 5 frases cada; `___` é o que se completa na hora. `versao` 0 é quem nunca mexeu. 409 `mudou`, se mudou em outro aparelho |
| `GET /assistente/conversas?cursor` | `{itens: [{id, titulo, mexido_em}], cursor}`, 50 por vez, a mexida por último primeiro. `cursor` é opaco |
| `GET /assistente/conversas/{id}` | `{id, titulo, mexido_em, falas: [{id, quem, conteudo, criado_em}]}`, na ordem. `quem` é `pessoa` ou `silvea`. `conteudo` é um objeto que o servidor não lê |
| `POST /assistente/conversas/{id}/falas` `{titulo, falas: [{id, quem, conteudo}]}` | Cria a conversa se ela não existe e acrescenta. Fala com id que já está lá tem o `conteudo` trocado. Repetir não duplica |
| `DELETE /assistente/conversas/{id}` | 204, também quando já estava apagada. Volta por 7 dias |
| `POST /assistente/conversas/{id}/voltar` | Desfaz o apagar |

Limites: título de 1 a 80 letras (`titulo_invalido`), 1 a 20 falas por vez (`falas_demais`), 16 KB por conteúdo (`fala_longa`), 400 falas por conversa (409 `conversa_cheia`). Conversa parada há 90 dias some de vez, e apagada some depois de 7. As falas não entram no histórico nem no registro do servidor, e não vão no arquivo que a clínica leva embora: a gerência leria a conversa dos outros.

## Comercial (`servidor/crates/comercial`)
Três módulos: `novos_contatos`, `campanhas` e `planos`. Avisos ao vivo: `contato`, `campanha`, `clube`.

### Novos contatos [GerenciarCampanhas]
`Contato`: `{id, nome, telefone, email, origem, indicado_por, interesse, valor, passo, etapa, motivo, chamar_em, responsavel, paciente, compromisso_id, marcado_para, criado_em, mudou_em, versao}`. `passo` é onde o cartão está: `novo`, `conversa`, `marcou`, `veio`, `perdido`. `marcou` e `veio` saem da agenda da ficha ligada, então o cartão anda sozinho e volta sozinho quando a recepção desfaz. `etapa` é só o que uma pessoa decidiu.

| Rota | O que faz |
|---|---|
| `GET /contatos/quadro` | `{colunas: [{passo, quantos, valor, itens}]}`, até 30 cartões por coluna. Quem veio ou desistiu sai depois de 30 dias |
| `GET /contatos?passo&busca&cursor` | A lista inteira |
| `GET /contatos/parecidos?telefone` | `{contatos, pacientes}` com o mesmo telefone, com ou sem o 55 |
| `POST /contatos`, `PUT /contatos/{id}` | `{id?, versao?, nome, telefone?, email?, origem_id?, indicado_por?, interesse?, valor?, chamar_em?, responsavel?}` |
| `GET /contatos/{id}` | `{contato, passos: [{id, tipo, texto, por, quando}]}` |
| `POST /contatos/{id}/etapa` `{versao, etapa, motivo?}` | `novo`, `conversa` ou `perdido`, à vontade. `perdido` pede motivo. 422 `etapa_da_agenda` para `marcou` e `veio` |
| `POST /contatos/{id}/passos` `{versao, tipo, texto?, chamar_em?}` | `anotacao`, `ligacao` ou `mensagem`. Falar com quem é novo já vira conversa. `chamar_em` nulo tira o lembrete |
| `POST /contatos/{id}/paciente` `{versao, paciente_id?}` [EditarPaciente] | Liga a uma ficha, ou cria uma com nome, telefone e e-mail |
| `POST /contatos/{id}/soltar` `{versao}` [EditarPaciente] | Desfaz a ligação. A ficha fica |
| `POST /contatos/{id}/apagar` `{versao, pin, motivo}` | A pessoa pediu para sair: nome, telefone e anotações somem de vez |
| `GET /origens`, `PUT /origens/{id}` `{versao?, nome, ativa?}` | 409 `nome_repetido` |
| `GET /origens/{id}/gastos/{AAAA-MM}` [VerIndicadores] | `{valor, versao}`, ou nulo se ninguém anotou |
| `PUT /origens/{id}/gastos/{AAAA-MM}` `{versao?, valor}` [VerIndicadores] | Só para a conta, não lança no caixa |
| `GET /origens/resultado?de&ate` | `{itens: [{origem_id, nome, contatos, marcaram, vieram, desistiram, gasto, recebido, custo_por_pessoa}]}`. `gasto` e `custo_por_pessoa` só com VerIndicadores, `recebido` só com VerFinanceiro |

### Campanhas [GerenciarCampanhas]
Nada sai sozinho: preparar põe na fila da recepção, que aprova como toda mensagem. Só recebe quem disse sim para `campanhas`, e quem já recebeu nos últimos 30 dias descansa. O público nunca é escolhido por dado de saúde.

`Campanha`: `{id, nome, publico, dias, texto, situacao, preparada_em, criada_em, versao, na_fila, enviadas, marcaram}`. Públicos: `aniversario` (faz anos nos próximos `dias`, 1 a 60), `sumiu` (sem vir há `dias`, 30 a 1825), `orcamento_parado` (enviado há mais de `dias`, 1 a 365). Situações: `rascunho`, `preparada`, `encerrada`.

| Rota | O que faz |
|---|---|
| `GET /campanhas`, `GET /campanhas/{id}` | `marcaram` conta quem marcou até 30 dias depois de receber |
| `PUT /campanhas/{id}` `{versao?, nome, publico, dias, texto}` | Só em rascunho. Aceita `{nome}` e `{clinica}`; outra chave dá 422 `chave_desconhecida`. O servidor acrescenta como sair da lista |
| `GET /campanhas/{id}/previa` | `{publico, sem_permissao, sem_telefone, receberam_ha_pouco, vao_receber, ficam_para_depois, exemplo}`. Até 500 por vez |
| `POST /campanhas/{id}/preparar` `{versao}` | 409 `ninguem_para_receber` |
| `POST /campanhas/{id}/recolher` `{versao}` | Tira da fila o que não saiu. Volta a rascunho se nada saiu, encerra se saiu |

### Plano da clínica
Toda resposta traz `aviso`: não é plano de saúde. A tela mostra perto do preço. Cada adesão guarda uma cópia do que foi vendido: mudar o plano só vale para quem entrar depois.

`Adesao`: `{id, plano_id, titular, contrato: {nome, preco, carencia_dias, dependentes, desconto, inclui: [{procedimento_id, nome, vezes, cada}]}, inicio, dia_vence, situacao, cancelada_em, motivo, pessoas: [{id, nome, titular}], atrasadas, proxima, vai_ate, versao}`. `vezes` nulo é sem limite, `cada` é `mes` ou `ano`, contados do dia da adesão.

As rotas que mostram ou mudam uma adesão devolvem `{adesao, saldo: [{procedimento_id, vezes, cada, usadas, volta_em}], usos, mensalidades: [{numero, lancamento_id, valor, vence_em, situacao}], libera_em, aviso}`. Receber uma mensalidade é receber o lançamento dela em `/caixa`.

| Rota | O que faz |
|---|---|
| `GET /clube/planos` [VenderPacote] | `{itens: [{id, nome, texto, preco, carencia_dias, dependentes, desconto, ativo, versao, inclui, na_tabela, pessoas, por_mes, titulares}], aviso}`. `por_mes` soma as mensalidades de quem está dentro, pelo preço contratado |
| `PUT /clube/planos/{id}` [EditarFinanceiro] | `{versao?, nome, texto?, preco, carencia_dias?, dependentes?, desconto?, ativo?, inclui: [{procedimento_id, vezes, cada}]}` |
| `GET /clube/adesoes?situacao&cursor` [VenderPacote] | `ativa` (padrão), `atrasada` ou `cancelada` |
| `POST /clube/adesoes` `{id?, plano_id, paciente_id, dia_vence, dependentes?}` [VenderPacote] | Doze mensalidades previstas no caixa. 409 `ja_tem_plano` |
| `GET /clube/adesoes/{id}` [VenderPacote], `GET /pacientes/{id}/clube` [VerFichaPaciente] | A segunda devolve `{clube}`, nulo para quem não está em nenhum |
| `GET /clube/adesoes/{id}/papel` [VenderPacote] | Contrato da adesão em PDF, com o aviso de que não é plano de saúde e linha para o titular e a clínica assinarem. Usa o combinado no dia da venda. Cancelada sai com a palavra atravessada. Entra no histórico |
| `PUT /clube/adesoes/{id}/pessoas/{paciente_id}` `{versao, dentro}` | Dependente entra e sai |
| `POST /clube/adesoes/{id}/usos` `{id?, paciente_id, procedimento_id, compromisso_id?, liberado?}` | 409 `na_espera`, `em_atraso`, `limite_usado`, `nao_inclui`, `fora_do_plano`. `liberado` é o motivo de quem passa por cima dos três primeiros [EditarFinanceiro]. Marcado depois da visita, a cobrança dela que ainda espera sai; desfeito, volta |
| `POST /clube/usos/{id}/desfazer` `{versao}` | Devolve a vez |
| `POST /clube/adesoes/{id}/renovar` `{versao}` | Mais doze meses. 409 `cedo_demais` com mais de dois meses pela frente |
| `GET /clube/adesoes/{id}/conta` | `{pago, meses_pagos, deve, sai_do_caixa, meses_que_saem, usado_na_tabela}`, para mostrar antes de cancelar |
| `POST /clube/adesoes/{id}/cancelar` `{versao, motivo}` | O vencido continua devido, o que não venceu sai do caixa |
| `POST /clube/adesoes/{id}/reabrir` `{versao}` | As mesmas pessoas e só as mensalidades que o cancelamento tirou |

## Sala de espera (`servidor/crates/sala`)
A televisão que chama e a chegada pelo código dela. Aviso ao vivo: `chamada`. Na sala aparecem só primeiro nome, inicial do último, sala e profissional.

A televisão abre `/tv`, sem usuário nem senha. O segredo fica só no aparelho e vai no cabeçalho `x-tela`; o banco guarda o resumo.

| Rota | O que faz |
|---|---|
| `POST /tv` (pública) | `{segredo, codigo}`. O código de seis números vale 15 minutos, e cabem vinte telas à espera |
| `GET /tv` com `x-tela` (pública) | `{ligada: false, codigo}` ou `{ligada: true, id, nome, recado, clinica, fuso, agora, porta, chamadas: [{id, nome, sala, profissional, quando}]}`. 404: desligada ou vencida, a tela começa de novo |
| `GET /telas` [MovimentarFila] | `{itens: [{id, nome, recado, so_o_primeiro, ligada_em, por, versao}]}` |
| `POST /telas/ligar` `{codigo, nome}` [MovimentarFila] | Confirma a televisão que mostra este código |
| `PATCH /telas/{id}` `{versao, nome, recado, so_o_primeiro}`, `POST /telas/{id}/desligar` [MovimentarFila] | Desligar corta na hora |
| `GET /chamadas` [VerAgenda] | A última de cada pessoa, hoje: `{itens: [{id, compromisso_id, sala, quando, por, vezes}]}` |
| `POST /chamadas` `{id?, compromisso_id, sala_id?}` [MovimentarFila] | Só quem já chegou: 409 `nao_chegou`. Dois toques em quatro segundos são uma chamada |
| `POST /chamadas/{id}/tirar` [MovimentarFila] | Sai da televisão |
| `POST /p/aqui` `{tela, porta, nome, nascimento}` ou `{tela, porta, nome, telefone_final}` (pública) | Para animal, `nome` é o dele e `telefone_final` é do tutor. Qual perguntar vem em `chave`, de `GET /clinica`. `porta` é o código que a televisão mostra e troca a cada dez minutos. Devolve `{link}` de chegada, que segue por `/p/abrir` e `/p/chegada`. 422 `nao_achei` para tudo que não bate, 422 `porta_velha`, 429 depois de 30 erros na mesma tela |

`/p/chegada` devolve também `chamado: {quando, sala}`, nulo enquanto ninguém chamou.

## Identidade e acessos (`servidor/crates/identidade`)
| Rota | O que faz |
|---|---|
| `GET /acessos` [GerenciarUsuarios] | `{sessoes: [{id, pessoa: {id, nome, cargo}, aparelho: {tipo, nome}, desde, visto_em, minha, sinais: [{id, texto}]}], recusadas: [{pessoa, tentativas, presa, ultima_em}]}`. Aparelho é `pc`, `cel`, `tab` ou `outro`. Sinais: `aparelho_novo` (não está nas 30 entradas anteriores da pessoa) e `hora` (entrou entre 22:00 e 06:00). `pessoa` nula em `recusadas` é e-mail que não é da equipe; o e-mail não sai |
| `POST /acessos/encerrar` `{sessao_id}`, `{usuario_id}` ou `{todos_menos_eu: true}` | Cai na hora. A tela de quem pede nunca cai junto. Devolve `{encerradas}` |

`clinica`, no `/eu`, traz `suspensa`. Com ela, toda escrita da equipe responde 409 `clinica_suspensa`, menos entrar, sair, trocar a senha, encerrar acessos e cuidar da assinatura. Ler e baixar continuam, e o paciente continua abrindo o link dele. Para quem não entrou, a recusa é 409 `agora_nao`, sem o porquê.

## Plataforma (`servidor/crates/plataforma`)
Financeiro, implantação, chamados, saúde das clínicas, limites, ligações, desenvolvedor e estrutura estão em `API-LIGACOES.md`, em "Painel da Silvea: o que soma".

Só no endereço `painel.<base>`, com outra sessão (cookie `silvea_plataforma`, 8 horas) e outro papel no banco, que não enxerga paciente, prontuário nem agenda. Nos outros endereços `/plataforma/*` é 404, e em `painel` todo o resto da API é 404. A primeira pessoa nasce no servidor: `silvea plataforma <e-mail> <nome>`, com a senha na entrada padrão.

`ClinicaDaPlataforma`: `{id, nome, slug, endereco, area, areas: {ids, jeito, versao}, situacao, passo, aviso, plano: {id, nome}, responsavel, desde, usuarios, modulos: [ids ligados], usada_em, versao, valor, dia_vence, telefone, email, pedidos: [id de módulo], experimenta: [{modulo, ate}], uso: [14 números]}`. `area` é a especialidade em texto livre; `areas` é o tipo de sistema, o principal primeiro, com o `jeito` de trabalhar (`sozinho` ou `equipe`) e a versão própria, 0 para clínica antiga sem escolha, que vale como médica. `valor` nulo é o preço do plano. `uso` conta pessoas por dia, do mais antigo até hoje. Situações: `implantacao`, `ativa`, `atencao`, `suspensa`, `encerrada`. A implantação tem 5 passos.

| Rota | O que faz |
|---|---|
| `POST /plataforma/entrar` `{email, senha}`, `POST /plataforma/sair`, `GET /plataforma/eu` | Cinco erros prendem por 5 minutos. A senha certa nunca entra sozinha: 200 `{falta: codigo ou ligar, passe, segundos}`, e segue como em Segundo fator, com `/plataforma/entrar/ligar` e `/plataforma/entrar/codigo`. Sem aparelho confiável. 409 `sem_cofre` quando o servidor subiu sem a chave |
| `GET /plataforma/planos` | `{itens: [{id, nome, preco, usuarios_ate, fora, versao}]}`. `fora` são os recursos que o plano não leva |
| `PUT /plataforma/planos/{id}` `{versao, nome, preco, usuarios_ate, fora}` | `versao` 0 cria. Vale na hora para todas as clínicas do plano. `usuarios_ate` é o mesmo número do limite `pessoas` do plano: mudar um muda o outro e sobe a `versao`. A comparação com o site é da tela, por `web/src/vitrine/no-site.json`; o servidor não recusa plano diferente do site. 422 `plano_invalido`, `recurso_da_base` |
| `GET /plataforma/areas` | `{itens: [{id, nome, texto, modulos}]}`, os tipos de sistema que existem |
| `GET /plataforma/clinicas?situacao&busca&area&cursor` | `{itens: [ClinicaDaPlataforma], cursor, somas: {situação: n}}` |
| `POST /plataforma/clinicas` `{id?, nome, slug, plano, area?, areas: [id em ordem], jeito?, responsavel, email}` | Cria a clínica, o contrato, a primeira gerência e as listas iniciais numa transação, com os módulos do tipo de sistema ligados. Os tipos de atendimento são os da área, com nome, duração, cor e dias de retorno, sem preço; com mais de uma área, a soma, e o nome repetido vale como a primeira diz. A primeira gerência só lê prontuário e atende depois de pôr o próprio registro em `POST /profissionais`. `jeito` sem nada é `equipe`. Traz `fora: [id]`, os módulos da área que o plano não leva. 422 `sem_area`, `area_desconhecida`, `jeito_desconhecido`. `senha_inicial` aparece só nesta resposta; repetir com o mesmo `id` antes de alguém entrar sorteia outra, depois vem nula. 409 `slug_repetido`, 422 `slug_reservado` |
| `PATCH /plataforma/clinicas/{id}` `{versao, plano?, situacao?, passo?, area?, responsavel?, aviso?, valor?, dia_vence?, telefone?, email?}` | `valor` negativo volta ao preço do plano, e telefone ou e-mail em branco limpam. Desconto valendo maior do que a mensalidade nova: 422 `desconto_maior`. `situacao: ativa` em quem parou no meio da chegada volta a `implantacao`. Suspender e encerrar pedem `aviso`, que a gerência lê no painel. Nunca apaga |
| `PUT /plataforma/clinicas/{id}/areas` `{areas: [id em ordem], jeito?, versao}` | Só o dono e quem cuida do atendimento. Troca o tipo de sistema na hora, com aviso `modulos` para quem está com a tela aberta. Liga o que falta e nunca desliga, e não mexe nos tipos de atendimento que a clínica já tem. Sem `jeito`, fica o de antes. `{areas, jeito, versao, ligou, fora}`. 409 `versao_antiga` |
| `POST /plataforma/clinicas/{id}/anotar` `{texto}` | De 3 a 600 letras. Vai para o histórico |
| `GET /plataforma/recursos`, `GET /plataforma/recursos/{id}` | A lista traz `mapa`, uma letra por clínica na ordem de `clinicas`: `u` usa, `p` pode e não usa, `f` está fora. Um só traz cada clínica com `{usa, fora, no_plano, propria, excecao, ate, versao, lugar, pediu}` e `saude`, as falhas antes e depois da última mudança |
| `PUT /plataforma/recursos/{id}` `{versao, alcance, porcentagem?, motivo?}` | `alcance`: `todas`, `parte` ou `nenhuma`. Parar pede motivo, que a gerência lê. Entra primeiro quem tem o menor `lugar`: subir a porcentagem nunca tira de quem já tem. 409 `fixo`, `em_breve`, `versao_antiga` |
| `GET /plataforma/clinicas/{id}/recursos`, `PUT /plataforma/clinicas/{id}/recursos/{modulo}` `{versao, estado, ate?}` | `estado`: `ligado` dá mesmo fora do plano, `fora` tira, `plano` desfaz a exceção. `ate` empresta até o dia. Dar um leva junto aquilo de que ele depende, e responde o pedido. 409 `parado` |
| `GET /plataforma/cobranca?mes=AAAA-MM`, `PUT /plataforma/cobranca/{clinica}/{AAAA-MM}` `{versao, situacao, valor, em?, como?}` | `aberta`, `paga` ou `perdoada`. Paga sem valor: 422 `nada_entrou`. Cada item traz `sozinha`: o fornecedor cobra, e marcar `paga` à mão dá 409 `cobra_sozinho` |
| `GET /plataforma/assinaturas` | `{ligada, dias_para_leitura, itens: [{clinica, nome, situacao, plano, valor, valor_contrato, como, final, cobra_em, pago_ate, cancela_em, atrasada_desde, dias_atraso, pode_leitura, leitura_em, so_leitura, falhas, visto_em, versao}]}`. Quem pede uma pessoa vem primeiro |
| `POST /plataforma/clinicas/{id}/assinatura` `{versao, faz, aviso?}` [dono, financeiro] | `faz`: `leitura` marca só para leitura às 3h da próxima madrugada da clínica, com o aviso que ela vai ler (409 `cedo_demais` antes de 7 dias sem pagar); `desiste` tira a marca; `valor` passa a cobrar o valor do contrato da próxima vez; `cancela` para de cobrar já, sem devolver; `conferir` pergunta agora ao fornecedor. 409 `fornecedor_recusou`, `sem_assinatura` |
| `GET`, `PUT /plataforma/provedores/cobranca` `{versao, ligado, chave?, aviso?, endereco?}`, `POST .../provar` [dono] | A conta no fornecedor. `{id, ligado, final, teste, avisos_em, endereco, mudou_em, versao, usado_em, ultimo_erro}`. `avisos_em` é o endereço para cadastrar lá. A chave não volta, em branco mantém, e a de teste não vale no ar. Com clínica assinando não desliga: 409 `tem_assinatura` |
| `GET /plataforma/sistema` | `{agora, alertas, servidores, linha, fatos, marcas, movimento, banco, falhas}`. `linha` são as últimas 24 horas em 288 pedaços de cinco minutos. A rota que falhou aparece pelo desenho, `GET /pacientes/{id}`, nunca pelo endereço pedido |
| `GET`, `POST /plataforma/equipe` `{nome, email, papel, codigo}`, `PATCH /plataforma/equipe/{id}` `{ativo?, papel?, codigo}` | Pôr, tirar e mudar papel pede o código do aplicativo de quem faz. `senha_inicial` aparece uma vez. Ninguém muda o próprio acesso, e sempre sobra um dono |
| `GET`, `POST /plataforma/comunicados` `{id?, texto, ate, clinica_id?}`, `POST /plataforma/comunicados/{id}/recolher` | Recado no alto da tela. Sem `clinica_id` vai para todas |
| `GET /plataforma/historico?clinica_id&quem&assunto&de&ate&busca&cursor` | `{itens: [{id, n, quando, acao, quem, clinica, detalhe, origem, aparelho, elo}], cursor}`. `assunto`: `acesso`, `clientes`, `recursos`, `cobranca`, `equipe`, `operacao`, `saida` |
| `GET /plataforma/historico/conferir` | `{total, quebrou, selo}`. Cada linha leva o resumo da anterior: `quebrou` é o número da primeira que não confere, ou nulo |
| `POST /plataforma/exportar` `{o_que, filtro?}` | Planilha CSV de `auditoria`, `registros` ou `uso`, com o filtro da tela e até 20 mil linhas. Fica no histórico |
| `GET /plataforma/resumo` | A primeira tela: hoje e a semana passada, erros, incidentes abertos, clientes, disponibilidade |
| `GET /plataforma/medidas?periodo` | `periodo`: `1h`, `24h`, `7d` ou `30d`. `{passo_s, pedacos, linha, antes, fatos}`. `fatos` é o que a equipe mudou |
| `GET /plataforma/rotas?periodo`, `GET /plataforma/rotas/uma?rota&periodo` | Cada caminho com pedidos, falhas, média, p50, p95 e p99, e o mesmo período de antes. Uma só vem hora a hora |
| `GET /plataforma/saude` | `{dias, meta, versoes, tarefas, tabelas, banco, consultas}`. `meta` é 99,9% em 30 dias. `consultas` é nulo onde o banco não conta |
| `GET /plataforma/uso` | Cada clínica com pessoas por dia, dias com uso, pedidos e espaço. Conta, nunca diz quem |
| `GET /plataforma/erros?estado&origem&busca&ordem`, `GET`, `PATCH /plataforma/erros/{id}` `{versao, estado?, na_proxima?, dono?}` | O mesmo defeito é uma linha só. `estado`: `aberto`, `resolvido`, `ignorado`. Resolvido que acontece de novo volta sozinho; com `na_proxima`, só se for em outra versão |
| `GET /plataforma/registros?periodo&de&ate&nivel&rota&clinica&servidor&versao&codigo&erro&busca&cursor&depois` | Tudo o que falhou, foi recusado ou demorou, e um em cada cinquenta dos normais. `busca` aceita o código de oito letras que a pessoa viu na tela. `depois` traz só o que chegou desde o último `topo` |
| `GET`, `POST /plataforma/incidentes` `{id?, titulo, texto, nivel, publico?}`, `PATCH /plataforma/incidentes/{id}` `{versao, assumir?, publico?, titulo?}`, `POST /plataforma/incidentes/{id}/notas` `{situacao, texto, publico?}` | As regras abrem e fecham sozinhas. `titulo` é o que as clínicas leem na página de situação: contar o que uma regra abriu sem ele dá 422 `falta_titulo`. O que uma pessoa abriu fecha com `situacao: resolvido`. 409 `fecha_sozinho` |
| `PATCH /plataforma/regras/{id}` `{versao, ligada?, limite?, silencio_min?}` | `limite` negativo volta ao padrão. Silêncio cala o aviso, não o registro, por até sete dias |
| `GET`, `POST /plataforma/canais` `{nome, tipo, endereco, nivel}`, `PATCH`, `DELETE /plataforma/canais/{id}`, `POST /plataforma/canais/{id}/provar` | `tipo`: `slack`, `discord`, `outro`. Só https e endereço público. O endereço fica cifrado e não volta |
| `GET /plataforma/seguranca`, `DELETE /plataforma/sessoes/{id}`, `DELETE /plataforma/sessoes/outras` | Travas, sessões da equipe, entradas recusadas por rede e segundo fator das clínicas |
| `GET`, `POST /plataforma/chaves` `{nome, alcance, dias, codigo}`, `DELETE /plataforma/chaves/{id}` | `alcance`: `metricas`, `auditoria`, `erros`, `clinicas`. De 1 a 366 dias. `chave` aparece uma vez |
| `GET /plataforma/leitura`, `/leitura/metricas`, `/leitura/auditoria?depois`, `/leitura/erros`, `/leitura/clinicas` | Para outra ferramenta, com `Authorization: Bearer slv_...`. Só lê. `metricas` vem no texto do Prometheus. 120 por minuto |
| `POST /plataforma/tropeco`, e `POST /tropeco` no endereço da clínica `{texto, onde?, pilha?}` | A tela conta que quebrou. Do texto sai tudo o que pode ser de alguém. Sempre 204 |

### Abertura
Quem recebe um convite abre a própria clínica em `abrir.<base>`; o lado de fora está em `API.md`, em Abertura. Ver é de todos, mudar é do dono e de quem cuida do atendimento, e a porta é só do dono.

| Rota | O que faz |
|---|---|
| `GET /plataforma/abertura` | `{porta: {porta, plano, teste_dias, por_dia, versao}, convites, pedidos, funil, testes}`. `funil` são os últimos 30 dias, de quem abriu o link até a primeira consulta, com `visitas` dizendo só a área e o passo em que cada uma parou. Nome só de quem pediu para entrar, nunca de paciente |
| `POST /plataforma/abertura/convites` `{id?, para, plano, teste_dias?, area?, jeito?, usos, vale_dias, email?}` | `segredo` aparece uma vez: no banco fica só o resumo. Com `email`, a Silvea manda o convite na hora e responde `email: {foi}`: não saiu, o convite vale do mesmo jeito. 422 `email_invalido`. Sem `area`, a pessoa escolhe. Sem `teste_dias`, a clínica nasce contratada |
| `DELETE /plataforma/abertura/convites/{id}` | Corta na hora. A clínica que já nasceu dele continua |
| `PUT /plataforma/abertura/porta` `{versao, porta, plano, teste_dias, por_dia}` [dono] | `porta`: `fechada`, como ela nasce, `fila` ou `aberta`. `por_dia` é quantas clínicas nascem por dia sem convite; passou disso, vira fila |
| `POST /plataforma/abertura/pedidos/{id}/aprovar`, `.../recusar` | Aprovar devolve um convite de um uso, para mandar a quem pediu, com o plano que a pessoa escolheu ou, sem escolha, o da porta. O contato de quem foi recusado sai da lista |
| `POST /plataforma/clinicas/{id}/teste` `{versao, faz, dias?, aviso?}` | `faz`: `estender` (também devolve quem ficou só leitura), `avisei`, `cliente` ou `leitura`. O fim do prazo não muda nada sozinho: quem passa para só leitura é uma pessoa daqui, só em clínica que nasceu em teste, com o prazo vencido e o aviso dado há três dias ou mais. 409 `sem_teste`, `teste_sem_aviso`, `versao_antiga`. Em só leitura, levar os dados embora continua funcionando |

### Papéis da equipe
Todos veem tudo, porque aqui não há dado de paciente. Mudar depende do papel, e o servidor responde 403 `sem_acesso` a quem não pode.

| Papel | Muda |
|---|---|
| `dono` | Tudo. Só ele mexe na equipe e nas chaves |
| `operacao` | Recursos, erros, alertas, incidentes e canais |
| `atendimento` | Clínicas, recados e o que cada uma ganha à parte |
| `financeiro` | Planos, mensalidades e o que é de cobrança na clínica |
| `leitura` | Nada |

### Situação
`GET /situacao`, em qualquer endereço e sem entrar: página pública com 90 dias de disponibilidade e os incidentes que a equipe publicou.

Toda resposta da API leva `x-request-id`. Os oito primeiros são o código que a tela mostra quando algo falha.

### Quando uma clínica alcança um recurso
Nesta ordem, e a primeira que responde vale: parado em todas, fora; exceção da clínica dentro do prazo, dada ou tirada; plano que não leva, fora; saindo aos poucos e ainda não chegou nela, fora; o resto, dentro. Dentro não é ligado: quem liga e desliga é a gerência da clínica. Está em `nucleo/src/modulos.rs`.

## Cadastro (`servidor/crates/cadastro`)
Eventos ao vivo: `paciente` (junção e importação no fim), `anexo` e `exame`, só com o id. Motivo tem de 5 a 200 letras (422 `falta_motivo`). O histórico guarda o nome dos campos que mudaram, nunca o valor.

### Fichas
| Rota | O que faz |
|---|---|
| `GET /pacientes/{id}/ficha` [VerFichaPaciente], `PATCH` [EditarPaciente] `{versao, ...}` | `cep, rua, numero, complemento, bairro, cidade, uf, ibge, mae, sexo, tratamento, responsavel_nome, responsavel_cpf, responsavel_parentesco, responsavel_telefone, emergencia_nome, emergencia_parentesco, emergencia_telefone, carteirinha, conheceu, observacao, ativo, falecido_em, versao`, mais `idade`, `menor`, `junto_de: {id, nome}` e `faltam: {documento, nota, menor}`, listas de campos vazios para cada uso. Só os campos que vierem; `null` limpa. Quem nunca teve ficha vem vazia, com `versao` 0. `observacao` é recado de balcão, não é prontuário. 409 `ja_juntado` |
| `GET /municipios?busca&uf` [quem entrou] | `{itens: [{ibge, nome, uf}]}`, sem ligar para acento, os 20 mais parecidos. Só com `uf`, o estado inteiro. Lista do IBGE de 22/12/2026, igual para todas as clínicas; o navegador guarda por um dia |
| `GET /profissionais` e `GET /profissionais/{id}` [GerenciarUsuarios] | `{itens: [{id, nome, curto, conselho, sala_id, ordem, ativo, versao, encaixes_dia, usuario: {id, nome, cargo, ativo} ou null, tipos: [{id, duracao_min}], expediente: [{dia, de_min, ate_min}], horarios_futuros}]}`. Vêm também os desligados, no fim. `dia` 0 é domingo; minutos desde a meia-noite, hora da clínica |
| `POST /profissionais` `{id?, nome, curto?, usuario_id?, sala_id?, duracao_min?, tipos?, expediente?, conselho?, numero?, uf?, especialidades?, cpf?, telefone?, endereco?}` [GerenciarUsuarios] | 201. Repetir com o mesmo `id` devolve o que já existe. Sem `usuario_id`: atende e não entra no sistema. Sem `tipos`: todos os da clínica, menos os de especialidade que não é a da pessoa. Sem `expediente`: o horário da clínica (com lista vazia ele não aparece nas vagas, mas dá para marcar direto na grade). `duracao_min` vale para o tipo que não disser a sua. 422 `pessoa_nao_atende` (só Profissional, Enfermagem ou Gerência; ligar a Gerência é só com Gerência, e ela lê prontuário enquanto tiver agenda), `falta_conselho` (conselho, número e UF vão juntos), `expediente_invalido`, `duracao_invalida`, `tipo_repetido`, `nome_invalido`; 409 `pessoa_ja_atende`, `pessoa_desligada`. Quem está ligado a um usuário que pode receitar precisa de conselho, número e estado: 422 `falta_conselho`, também ao ligar o acesso, ao religar e ao mudar a ficha |
| `PATCH /profissionais/{id}` `{versao, nome?, curto?, ordem?, usuario_id?, sala_id?, duracao_min?, tipos?, expediente?, encaixes_dia?}` [GerenciarUsuarios] | `usuario_id` e `sala_id` nulos tiram. `encaixes_dia`, de 0 a 50, é o limite de encaixes por dia, e nulo tira o limite. `tipos` e `expediente` trocam a lista inteira. Conselho e especialidades mudam na ficha, abaixo |
| `POST /profissionais/{id}/desligar` e `/religar` `{versao}` [GerenciarUsuarios] | Nada se apaga. 409 `tem_horarios` com a quantidade na mensagem (e em `horarios_futuros` do `GET`) quando há horário marcado ou confirmado daqui para frente; 409 `passo_errado` se já estava assim |
| `GET /profissionais/{id}/ficha`, `PATCH` `{versao, ...}` [GerenciarEquipe, ou a própria pessoa] | `conselho, numero, uf, especialidades: [{nome, rqe}], cpf, telefone, endereco, versao` e `faltam: {documento}`. Gravar atualiza também o `conselho` que já sai nos papéis |
| `GET /clinica/dados`, `PATCH` `{versao, ...}` [ConfigurarModulos] | `razao_social, inscricao_municipal, telefone, email`, o endereço em partes, `responsavel_nome, responsavel_registro, cnpj, cpf, cnes, versao` e `faltam: {documento, nota}`. `cpf` é de quem atende sem CNPJ: com ele, `faltam.documento` não cobra `cnpj`, e `faltam.nota` continua cobrando. Só fica guardado, não sai em papel nem em `GET /clinica`, e o `PUT` não o aceita. 422 `cpf_invalido`. Também `nome`, `subtitulo` e `endereco` numa linha. Só o que vier muda |
| `PUT /clinica/dados` `{versao, nome, subtitulo, endereco, cnpj, cnes, telefone}` [ConfigurarModulos] | O que sai no alto e no pé do papel, sempre inteiro: o que não vier fica vazio. Mesma resposta e mesma `versao` do `GET`. `endereco` é a linha pronta; mudar as partes pelo `PATCH` monta a linha de novo. CNPJ com letra vale. 422 `nome_invalido`, `cnpj_invalido`, `campo_invalido`. A clínica não tem logo, cor nem selo: tela e papel levam a marca Silvea |

422 `campo_invalido`, com a frase dizendo qual campo.

### Segundo fator (em `identidade`)
Depois de `POST /entrar` com 200, `passe` vale 5 minutos e serve só para isto. `falta: ligar` é cargo que a clínica obriga e ainda não ligou.

| Rota | O que faz |
|---|---|
| `POST /entrar/ligar` `{passe}` | `{otpauth, segredo}`. A tela desenha o QR do `otpauth`; `segredo` é para digitar à mão |
| `POST /entrar/codigo` `{passe, codigo, confiar?}` | 200 `{reservas, restam}` e o cookie. `codigo` são os 6 números do aplicativo ou um código de reserva. `reservas` traz os 10 códigos só quando acabou de ligar, uma vez. `confiar: true` não pede de novo neste aparelho por 30 dias. 422 `codigo_errado` ou `passe_vencido`, 429 |
| `GET /eu/fator` | `{ligado, desde, exigido, reservas: quantas restam, aparelhos: [{id, nome, desde, visto_em, expira_em}], disponivel}` |
| `POST /eu/fator` `{senha}`, `POST /eu/fator/confirmar` `{codigo}` | O QR, e depois `{reservas: [10 códigos]}`. Confirmar fecha as outras telas da pessoa. 409 `fator_ligado` ou `sem_cofre` |
| `POST /eu/fator/reservas` `{codigo}` | 10 códigos novos. Os antigos param de valer |
| `POST /eu/fator/desligar` `{senha, codigo}` | 204. 409 `fator_obrigatorio` |
| `POST /eu/aparelhos/esquecer` `{id?}` | `{esquecidos}`. Sem `id`, todos |
| `POST /equipe/{id}/fator/zerar` `{pin, motivo}` [GerenciarUsuarios] | 204. Para quem perdeu o celular. Fecha as telas da pessoa. 409 `proprio_acesso` ou `fator_desligado`; 403 quando quem pede não é Gerência e a pessoa manda na equipe ou alcança mais que ela |
| `GET /acessos/fator` [GerenciarUsuarios], `PUT` `{versao, cargos}` | `{cargos, versao, faltam_ligar}`. Só a Gerência muda |

### Juntar fichas repetidas [EditarPaciente]
| Rota | O que faz |
|---|---|
| `GET /repetidos` | Até 50 pares: `{itens: [{iguais: [nome, nascimento, telefone], fichas: [{id, nome, nascimento, telefone, com_cpf, criada_em, versao, horarios}]}]}`, a mais antiga primeiro. CPF igual não aparece: o banco já não aceita a segunda ficha |
| `POST /repetidos/recusar` `{um, outro, diferentes?}` | 204. São pessoas diferentes: o par não volta. `diferentes: false` desfaz |
| `GET /pacientes/{id}/juntar/{outro}` | Prévia. `id` sai e `outro` fica: `{sai, fica, vai_junto: [{tabela, nome, quantos}], avisos, impede: {codigo, mensagem} ou null}`. Quem não lê prontuário vê dele só a soma |
| `POST /pacientes/{id}/juntar/{outro}` `{id?, versao_sai, versao_fica, motivo, pin}` | 201 Junção. Campo vazio da ficha que fica é completado; nada dela é trocado. Horários, prontuário, caixa, contatos e plano da clínica vão junto. 409 `ja_juntado`, `alergia_diferente`, `atendimento_aberto`, `dois_planos` (tire uma do plano antes), `ja_saiu_do_plano` (junte ao contrário), `mesma_vaga` (as duas chamadas para a mesma vaga da agenda, sem resposta). A prévia já diz em `impede` |
| `GET /juncoes` | As 100 últimas: `{itens: [{id, sai, fica, motivo, levou, completou, feita_por, feita_em, desfeita_em, desfeita_motivo, versao}]}` |
| `POST /juncoes/{id}/desfazer` `{versao, motivo, pin}` | Cada linha volta para a ficha de antes. O que nasceu depois da junção fica onde está. 409 `ja_separado`, `junto_depois`, `cpf_repetido` |

### Importar planilha [ConfigurarModulos]
Passos: `lida`, `conferindo`, `conferida`, `entrando`, `pronta`, `desfazendo`, `desfeita`. Os que terminam em "ndo" andam sozinhos no servidor: a tela pergunta de novo a cada segundo e mostra `andou` de `total`.

| Rota | O que faz |
|---|---|
| `POST /importacoes/enviar?tipo&nome&id` com o arquivo no corpo | `tipo`: `pacientes`, `agenda`, `procedimentos`. CSV ou XLSX, até 10 MB e 20 mil linhas. 201 Importação. 422 `arquivo_grande`, `planilha_estragada`, `planilha_vazia` e outros, com a frase certa |
| `GET /importacoes`, `GET /importacoes/{id}` | `{id, tipo, arquivo, situacao, total, andou, colunas: [{nome, campo, exemplos}], campos: [{id, nome, obrigatorio}], faltam, contas: {situação: n, com_aviso}, versao, ...}`. A lista vem sem colunas |
| `GET /importacoes/{id}/linhas?situacao&cursor` | 100 por vez: `{itens: [{linha, situacao, porque, alvo_id, nome, celulas}], cursor}`. `linha` é o número no Excel. Situações: `nova`, `repete`, `erro`, `entrou`, `voltou`, `ficou` |
| `POST /importacoes/{id}/conferir` `{versao, colunas?}` | 202. `colunas` é um campo ou nulo para cada coluna do arquivo, na ordem. Pode repetir. 422 `falta_coluna`, `coluna_repetida`, `colunas_erradas`. Em clínica só de animal o CPF é do tutor: dois animais com o mesmo CPF são duas fichas, e ele fica na primeira. Vale também na mudança |
| `POST /importacoes/{id}/confirmar` `{versao}` | 202. Só agora entra. 409 `nada_para_entrar` |
| `POST /importacoes/{id}/desfazer` `{versao, motivo, pin}` | 202. Sai tudo que ninguém tocou. O que mudou ou já está em uso fica, na lista `ficou`, com o porquê |

409 `passo_errado` quando a importação não está no passo. Quem envia e não confirma em 7 dias perde a cópia.

### A mudança inteira [ConfigurarModulos]
Tudo que o sistema antigo exportou, de uma vez: ZIP, CSV, XLSX, XML, JSON, HTML, VCF, ICS, PDF e fotos. Uma mudança aberta por clínica. Passos: `chegando`, `lendo`, `conferindo`, `conferida`, `entrando`, `provando`, `pronta`, `desfazendo`, `desfeita`. Do segundo em diante, os que terminam em "ndo" andam sozinhos: a tela pergunta de novo a cada segundo. Se o servidor caiu no meio, o `GET` seguinte retoma de onde parou.

| Rota | O que faz |
|---|---|
| `GET /mudancas` | `{itens: [{id, fonte, situacao, criada_por, criada_em, confirmada_em, pronta_em, desfeita_em, versao}]}`. A não confirmada se apaga em 30 dias |
| `POST /mudancas` `{id?, fonte?}` | 201 Mudança. Com uma aberta, devolve ela. `fonte` é o nome do sistema antigo, e sem ele vale o da última vez: é o que casa o código do paciente |
| `GET /mudancas/{id}` | A Mudança: o resumo, mais `contas_arquivos`, `arquivos` (até 200, os recusados primeiro, com `porque` e `recebido` em bytes), `partes: [{id, tipo, nome, arquivo, folha, situacao, total, andou, certeza, sistema, colunas, faltam, contas, escondida}]`, `tipos` com os campos de cada lista, `sem_dono: {profissional, tipo}` com os nomes que ninguém reconheceu, `equipe`, `tipos_atendimento`, `nomes` e `vista` (primeiros pacientes e primeira semana da agenda, com `entrou`). `escondida` é lista de saúde para quem não tem [VerProntuario]: sem exemplos nem conteúdo |
| `POST /mudancas/{id}/arquivos` `{arquivos: [{id, caminho, tamanho}]}` | O que vai chegar, até 1000 por pedido, 2 GB cada, 10 GB no total. 201 `{pedaco, por_envio, arquivos: [{pedido, id, pedacos, lido}]}`. O mesmo caminho e tamanho de novo devolve o `id` de antes e quantos pedaços já chegaram |
| `POST /mudancas/{id}/enviar?arquivo&n` com os bytes no corpo | Até 4 pedaços de 1 MB, a partir do `n`. Repetir não duplica. 422 `envio_pela_metade` |
| `DELETE /mudancas/{id}/arquivos/{arquivo}` | 204, só antes de ler |
| `POST /mudancas/{id}/ler` `{versao}` | 202. Lê e confere. 409 `falta_arquivo`, `sem_arquivo` |
| `PATCH /mudancas/{id}/partes/{parte}` `{versao, tipo?, colunas?}` | 202. Diz o que a lista é, ou o campo de cada coluna, e confere de novo. Coluna nula vai para uma anotação do paciente |
| `POST /mudancas/{id}/nomes` `{versao, profissional?: {nome: id}, tipo?: {nome: id}}` | 202. Quem é o profissional ou o atendimento que o sistema antigo escrevia |
| `POST /mudancas/{id}/confirmar` `{versao}` | 202. Só agora entra. 409 `nada_para_entrar` |
| `POST /mudancas/{id}/desfazer` `{versao, motivo, pin}` | 202. Sai tudo que ninguém tocou. Alergia de quem ficou não sai |
| `DELETE /mudancas/{id}` | 204. Antes de entrar, apaga os arquivos e o que foi lido |
| `GET /mudancas/{id}/prova` | `{fonte, situacao, pronta_em, partes: [{id, tipo, nome, arquivo, folha, veio, entrou, ja, completou, fora, olhadas, certas, bate, motivos, valor, no_caixa}], recusados, quantos_recusados, amostra}`. `bate` é: cada linha guardada foi aberta de novo e está igual ao arquivo. 409 `sem_prova` antes do fim |
| `GET /mudancas/{id}/prova/papel`, `GET /mudancas/carta?fonte` | PDF: a prova, e o pedido ao fornecedor antigo |
| `GET /mudancas/{id}/amostra`, `POST` `{n, resposta: certo, errado ou nulo, nota?}` | Dez pessoas sorteadas: `{n, nome, paciente_id, linhas: [{coluna, antes, campo, depois, onde, igual}], numeros, agora, resposta, nota}`. O clínico só vem com [VerProntuario] |
| `GET /importacoes/{parte}/linhas` | Serve também às partes da mudança, com as situações `completa` e `completou` a mais |

Na ficha: `GET /pacientes/{id}/trazidos?tipo&cursor` [VerFichaPaciente] `{itens, cursor, codigos}` e `GET /trazidos/{id}`: `{id, tipo, quando, quando_texto, autor, titulo, texto, fonte, conferido_em, conferido_por}`. `tipo`: `evolucao`, `anotacao`, `remedio` e `horario` pedem [VerProntuario], `cadastro` não. Ninguém corrige o que veio: `POST /trazidos/{id}/conferir` e `POST /alergias/{id}/conferir` `{conferido}` [EditarProntuario] só marcam. A linha do tempo ganha o tipo `trazido`, com `escrito` (a data com as letras de lá) e `titulo`, e a alergia ganha `trazida` e `conferida`.

### Arquivos do paciente
Tipos: `exame`, `laudo` e `foto` são prontuário, `documento` não. Abrir pede [VerProntuario] ou, no documento, [VerFichaPaciente]. Enviar exame pode quem edita o prontuário, quem o lê ou quem edita a ficha: a recepção recebe o papel, mas não o abre depois.

| Rota | O que faz |
|---|---|
| `POST /pacientes/{id}/anexos/enviar?tipo&titulo&feito_em&id` com o arquivo no corpo | PDF, JPG, PNG ou WebP até 15 MB, conferido pelo conteúdo. 201 `{id, paciente_id, tipo, titulo, feito_em, situacao, formato, tamanho, enviado_por, enviado_por_nome, enviado_em, excluido_em, excluido_motivo, versao}`. 422 `arquivo_nao_serve`, `arquivo_grande`, `envio_cortado`, `falta_titulo` |
| `GET /pacientes/{id}/anexos?cursor&excluidos` | `{itens, cursor}`, 50 por vez, só os que a pessoa pode abrir |
| `GET /anexos/{id}/arquivo` | O arquivo, sempre para baixar. Para mostrar na tela: buscar, e abrir como `blob:` num quadro isolado |
| `PATCH /anexos/{id}` `{versao, tipo?, titulo?, feito_em?}` | Tirar do prontuário pede [EditarProntuario] |
| `POST /anexos/{id}/excluir` `{versao, motivo}`, `POST /anexos/{id}/voltar` `{versao}` | Excluir é marcar: volta inteiro. Quem enviou pode tirar e trazer de volta por 15 minutos contados de `enviado_em`, mesmo sem poder abrir; guarde o `id` e a `versao` da resposta do envio. Depois, só quem escreve no prontuário, ou quem enviou e pode ver |

### Resultados de exame
| Rota | O que faz |
|---|---|
| `GET /pacientes/{id}/exames?cursor` [VerProntuario], `POST` [EditarProntuario] `{id?, nome, feito_em, laboratorio?, anexo_id?, itens}` | Item: `{nome, valor?, texto?, unidade?, faixa_min?, faixa_max?, faixa_texto?}`, com `valor` ou `texto`. Número pode vir `"5,6"`. A resposta soma `fora`: `abaixo`, `acima` ou `dentro` da faixa escrita no laudo, e nulo sem faixa. É conta, não interpretação. Registrado não muda: retire e registre de novo |
| `GET /pacientes/{id}/exames/no-tempo` [VerProntuario] | `{itens: [{nome, unidade, pontos: [{exame_id, feito_em, valor, texto, faixa_min, faixa_max, faixa_texto, fora}]}]}`, do mais antigo ao mais novo, 100 por item. Unidade diferente é outra linha |
| `POST /exames/{id}/retirar` `{versao, motivo}`, `POST /exames/{id}/voltar` `{versao}` [EditarProntuario] | Sai da linha do tempo e fica na lista, marcado |

### Levar os dados
| Rota | O que faz |
|---|---|
| `POST /levar` `{pin}` [ConfigurarModulos], módulo `levar_dados` | Um zip com um CSV por tabela e um LEIA-ME. Vai só o que a pessoa pode ver: sem [VerProntuario], o prontuário fica de fora e o LEIA-ME diz, junto com o aviso de alergia da pré-consulta e o registro de que alguém perguntou. Senhas, sessões e conversas da equipe nunca saem. Os arquivos dos pacientes vão como lista. Um arquivo por clínica de cada vez: 409 `ja_levando`. Muitas clínicas ao mesmo tempo no servidor: 409 `levar_ocupado` |
| `POST /pacientes/{id}/levar` `{pin}` [VerFichaPaciente] | `{clinica, aviso, dados: {tabela: [linhas]}}`, para entregar à pessoa. Mesma regra do prontuário. Em clínica de duas profissões ou mais, quem atende leva só o da sua, e `aviso_da_profissao` diz isso; no zip, o aviso vai no LEIA-ME |
