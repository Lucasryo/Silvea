# Contrato da API: gestão, paciente e plataforma

Continua `docs/API.md`: mesma base, erros, `versao`, cursor, `id` criado na tela. Dinheiro é inteiro em centavos (`71000` é R$ 710). Porcentagem é em centésimos (`4000` é 40%). Mês é `2026-12`.

## Financeiro (`servidor/crates/financeiro`)
`Orçamento`: `{id, paciente: {id, nome}, profissional_id, titulo, origem, situacao, itens: [{ordem, procedimento_id, descricao, detalhe, quantidade, preco}], total, desconto, a_pagar, parcelas, valor_das_parcelas, valido_ate, chamar_em, motivo, chance, chance_motivos: [{sinal, texto}], criado_em, enviado_em, visto_em, visto_vezes, respondido_em, contatos, aprovacao, versao}`. O curto não tem `itens`, `valor_das_parcelas`, `contatos` nem `aprovacao`. `chance` vai de 5 a 95, só enquanto espera resposta: é conta por regra, não promessa, e cada sinal vem em `chance_motivos`. `aprovacao` é `{desconto_livre, quem: [{id, nome}]}` quando o desconto do rascunho precisa de PIN.

`Lançamento`: `{id, tipo, situacao, descricao, categoria, valor, taxa, forma, vence_em, dia, atrasado, confirmado_em, paciente, convenio, orcamento_id, parcela, parcelas, cancelado_motivo, versao}`. `dia` é quando conta no caixa: o vencimento e, depois de confirmado, o dia do dinheiro. Formas: `pix`, `credito`, `debito`, `dinheiro`, `boleto`, `convenio`, `transferencia`.

Eventos ao vivo, só com o id: `orcamento`, `caixa`, `repasse`, `autorizacao`, `producao`, `procedimento`, `convenio` e `meta`. Orçamento que fecha avisa só `orcamento`, mesmo criando parcelas: a tela do caixa ouve os dois.

Em toda escrita, repetir o mesmo pedido dá o mesmo resultado. Texto de motivo tem de 5 a 200 letras (422 `falta_motivo`).

Repasse, uma vez só por atendimento e nunca para cancelado:
- **Percentual** espera o dinheiro: conta no mês em que ele entra. Até lá aparece em `retido`. Estorno depois do mês fechado vira ajuste.
- **Valor fixo** é pelo atendimento feito: conta no mês dele, também em `aguarda` e `glosa`, e nunca em `retido`. Se o mês já tinha fechado quando o atendimento foi lançado, conta no primeiro aberto. Depois de fechado, o pagamento ainda pode entrar, cair ou ser glosado, sem ajuste e sem voltar ao repasse. `fica` pode ser negativo enquanto o dinheiro não entra.

| Rota | O que faz |
|---|---|
| `GET /procedimentos` [VerFinanceiro, VenderPacote ou LancarAtendimento], `PUT /procedimentos/{id}` [ConfigurarFaturamento] `{versao, nome, preco, ativo?}` | Tabela de preços. `versao` 0 cria. 409 `nome_repetido` |
| `GET /convenios` [VerFaturamento, VerFinanceiro ou LancarAtendimento], `PUT /convenios/{id}` [ConfigurarFaturamento] `{versao, nome, ativo?}` | Igual |
| `GET /orcamentos?situacao&paciente_id&cursor` [VenderPacote] | Item curto, sem itens |
| `GET /orcamentos/quadro` [VenderPacote] | `{hoje: [...], adiante: [...], fecharam: [...], recusaram: [...], somas: {hoje: {n, valor, esperado}, ...}}` numa ida. Até 100 por coluna, `somas` conta todos. Quem respondeu fica 30 dias. `esperado` é valor vezes chance, só em `hoje` e `adiante` |
| `POST /orcamentos` [VenderPacote] `{id?, paciente_id, profissional_id?, titulo, origem?, itens, desconto?, parcelas?, valido_ate?}` | O servidor soma. Preço vem da tabela quando há `procedimento_id`. Vale 30 dias se não disser |
| `GET /orcamentos/{id}`, `PUT /orcamentos/{id}` `{versao, ...}` | Só rascunho muda. 409 `passo_invalido` |
| `POST /orcamentos/{id}/enviar` `{versao, aprovado_por?, aprovado_por_pin?}` | Desconto acima do ajuste `desconto_livre` (centésimos, padrão 1000) pede PIN de quem tem `EditarFinanceiro`: 422 `falta_aprovacao`. `aprovado_por` é um id de `aprovacao.quem`; sem ele, o PIN é de quem está na tela. Devolve o orçamento e `mensagem` pronta, não manda |
| `POST /orcamentos/{id}/resposta` `{versao, resposta, texto?, chamar_em?, primeira_em?}` | `fechou`, `pensando`, `sem_resposta` ou `recusou`. `fechou` cria as parcelas previstas no caixa, a primeira em `primeira_em` ou hoje. `recusou` pede texto. Quem recusou pode fechar depois |
| `GET /autorizacoes?situacao&paciente_id&cursor` [VerFaturamento ou LancarAtendimento] | Sem `situacao`, traz `pedida`, `autorizada` e `negada`. Autorizada que passou da data já vem `vencida` |
| `POST /autorizacoes` [LancarAtendimento] `{id?, paciente_id, convenio_id, descricao, sessoes?, pedida_em?, vence_em?}`, `PATCH /autorizacoes/{id}` `{versao, situacao?, descricao?, sessoes?, usadas?, vence_em?, recurso_ate?, motivo?}` | `negada` pede motivo. Usou a última sessão, vira `usada` sozinha |
| `GET /caixa?de&ate&cursor` [VerFinanceiro] | `{itens, cursor, somas: {entrou, saiu, a_entrar, a_sair, taxas}}`, até um ano. `entrou` é o valor cheio, `taxas` é o que o cartão tirou |
| `POST /caixa` [EditarFinanceiro] `{id?, tipo, descricao, categoria?, valor, vence_em, forma?, paciente_id?, convenio_id?, compromisso_id?, parcelas?, producao?: [ids]}` | Devolve `{itens: [...]}`, uma por parcela. `valor` é o total, o servidor divide. `producao` liga os atendimentos que o pagamento cobre: 409 `pagamento_menor` |
| `POST /caixa/{id}/confirmar` [EditarFinanceiro] `{versao, forma, taxa?}` | Sempre uma pessoa. Marca a produção ligada como recebida e reparte a taxa entre as linhas |
| `POST /caixa/{id}/cancelar` [EditarFinanceiro] `{versao, motivo, pin?}` | O PIN é obrigatório quando já estava confirmado: 422 `falta_pin`. Atendimento de mês aberto volta a esperar. De mês fechado, vira ajuste no primeiro mês aberto. Repassado por valor fixo volta a esperar, sem ajuste |
| `POST /producao` [LancarAtendimento ou EditarFinanceiro] `{id?, profissional_id, paciente_id, procedimento_id, convenio_id?, compromisso_id?, lancamento_id?, dia?, valor?, desconto?, desconto_nome?}` | Sem `valor`, o preço da tabela. Sem convênio é particular. `lancamento_id` só com EditarFinanceiro |
| `PATCH /producao/{id}` `{versao, ...}` | Também `situacao`: `aguarda`, `glosa` ou `cancelado`, as duas últimas com `explicacao`. `recebido` só vem de pagamento confirmado. Glosa pede RegistrarGlosa ou EditarFinanceiro. 409 `ja_recebido`, `mes_fechado`. Na resposta, `fechado` é já repassada. Com `repasse_fixo` ela ainda aceita `lancamento_id`, `aguarda` e `glosa`, e mais nada |
| `GET /repasses?mes` [VerFinanceiro, ou o próprio profissional, que só vê a sua linha] [módulo `repasses`] | `{mes, fechado: {em, por} ou null, total, itens}`. Cada item: `{profissional: {id, nome, curto}, produzido, nao_entrou, retido, descontos, base, repasse, fica, ajuste, a_receber, linhas: n, ajustes: [{id, valor, motivo, por, em}], sem_regra: [{id, dia, paciente, procedimento_id, procedimento, convenio_id, valor}]}` |
| `GET /repasses/{profissional_id}/linhas?mes&cursor` [VerFinanceiro, ou o próprio profissional] | Cada linha com `regra: {id, nome, tipo, valor, de}`, `base`, `repasse`, `retido` e `conta`, a conta em palavras. `conta_em` diz o mês, quando entrou mas conta depois. A página pode vir com menos linhas do que cabe: siga o `cursor` até ele ser `null` |
| `GET /repasses/regras?profissional_id&encerradas&cursor`, `POST` `{id?, profissional_id, procedimento_id?, convenio_id?, particular?, tipo, valor, de, ate?}`, `POST /repasses/regras/{id}/encerrar` `{ate}` [EditarFinanceiro] | `tipo` é `percentual` ou `fixo`. Procedimento pesa mais que quem paga, e vale a regra do dia do atendimento, mesmo que ela mude antes do pagamento. 409 `regra_repetida`, `ja_encerrada` |
| `POST /repasses/ajustes` [EditarFinanceiro] `{id?, profissional_id, mes, valor, motivo}` | Negativo tira. 409 `mes_fechado` |
| `POST /repasses/fechar` [EditarFinanceiro] `{mes, pin, conferido: o total que a tela mostrou}` | Fecha a clínica toda. Devolve o mesmo que `GET /repasses`. Cria uma saída prevista no caixa para cada pessoa, e saldo negativo passa para o mês seguinte. 409 `total_mudou`, `sem_regra`, `nada_a_fechar`, `mes_fechado` |
| `GET /direcao?mes` [VerIndicadores] | `{ate, antes_ate, acabou, dias_abertos, entrou, saiu, taxas, sobra, hoje, vai_entrar, vai_sair, previsao, meta, dias, agenda, orcamentos_parados, autorizacoes}`. No mês que corre, conta até ontem e compara com o anterior até o mesmo dia; `hoje` vem à parte. `entrou` e `saiu` são `{valor, antes, variacao, partes: [{nome, valor, antes}]}`, e `variacao` é por dia aberto, em centésimos. `agenda` tem minutos abertos e ocupados, `ocupacao` em centésimos e `faltas`, no total e por profissional. Parado é orçamento enviado há mais de 15 dias |
| `PUT /metas/{mes}` [DefinirMetas] `{versao, valor}` | Quanto a clínica quer que sobre. `versao` 0 cria |

## Operação (`servidor/crates/operacao`)
Nome de paciente em recado, tarefa e mensagem vem em `paciente: {id, nome}` para quem tem `VerFichaPaciente` e `{oculto: true}` para os outros. O que a pessoa escreve no texto livre aparece para todo o canal. Eventos ao vivo, só com o id: `estoque` (o item), `recado` (o canal), `tarefa` (também na passagem), `mural`, `mensagem` e `bloqueio` (horário ou feriado mudou, chega como `recarregue`).

| Rota | O que faz |
|---|---|
| `GET /painel` [VerAgenda] | O dia de quem abriu, numa ida: `{agora, frase, decisoes: [{id, tipo, titulo, texto, hora, acao: {texto, tela, id}}], na_clinica: [{compromisso_id, paciente_id, nome, profissional, sala, situacao, inicio, ha_min, dura_min}], resumo: {em_atendimento, esperando, por_vir, atendidos, faltaram, texto}}`. Profissional vê a própria agenda, os outros a clínica. Até 12 decisões, a mais urgente primeiro; `texto` é o porquê. Tipos: `contrato`, `espera`, `atraso`, `passagem`, `aviso`, `confirmar`, `nao_chegou`, `receita`, `tarefa`, `orcamento`, `estoque`, `validade`, `vencido`, `mensagem`. Mais de três iguais de `espera`, `nao_chegou` ou `confirmar` viram uma, com `acao.id` nulo. Aviso de alergia vem só como contagem, e só para quem abre prontuário |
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
| `GET /tarefas?feitas&cursor`, `POST /tarefas` `{id?, texto, para?, para_cargo?, paciente_id?, recado_id?, prazo?}` | Sem `para` nem `para_cargo`, é de quem criou. Cada um vê as suas, as do cargo e as que pediu; GerenciarEquipe vê todas |
| `POST /tarefas/{id}/feita` `{versao, feita?}` | `feita: false` desfaz |
| `GET /passagem?dia`, `POST /passagem` `{id?, para, texto, tarefas: [ids]}` | Quem passou, quem recebe e a gerência veem. 422 `tarefa_de_outro` |
| `POST /passagem/{id}/lida` `{pin}` | Só quem recebe. As tarefas abertas da lista passam a ser dela |
| `GET /mural`, `POST /mural` `{id?, titulo, texto?, ate?}`, `DELETE /mural/{id}` [GerenciarEquipe para escrever], `POST /mural/{id}/lido` | `leram` é a conta; `faltam`, com nomes, só para quem publica |
| `GET /ajustes`, `PUT /ajustes/{chave}` [ConfigurarModulos para mudar] `{valor, versao}` | `{itens: [{chave, nome, aceita, padrao, valor, cumpre, versao}]}`. `versao` 0 é nunca mexido. `aceita` diz o tipo e os limites. Chaves: `desconto_livre`, `falta_min`, `parado_min`, `papel`, `horario_mensagens`, `encarregado_dados`. `cumpre: false` é ajuste guardado que nenhuma parte obedece ainda |
| `GET /horarios` [VerAgenda], `PUT /horarios` [GerenciarEquipe] `{dias: [{dia, de_min, ate_min}]}` | A semana inteira de uma vez; dia que não vem fica fechado. O `GET` traz também `feriados: [{dia, nome}]` de hoje em diante |
| `PUT /feriados/{dia}` `{nome, manter?}`, `DELETE /feriados/{dia}` [GerenciarEquipe] | Cria um bloqueio do dia inteiro, que a agenda respeita. Com gente marcada, 409 `tem_compromisso`, e `manter: true` fecha assim mesmo sem desmarcar |
| `GET /regras` [ConfigurarModulos] | `{itens: [{id, frase, quando, limite, acao, exceto, profissional_id, ligada, fixa, cumpre, vencida_por, historico, versao}], fixas: [{id, frase, porque, fixa}], pecas: {quando, acoes, exceto}}`. `pecas` é a lista fechada do que dá para escolher; peça serve quando a `area` do gatilho está em `areas`. `cumpre: true` é regra que o painel já aplica (`conf`, `espera`, `passa`, `semass`); as outras ficam escritas até a tela dona obedecer. `vencida_por` é a regra de cima que manda o contrário |
| `POST /regras` `{id?, quando, limite?, acao, exceto?, profissional_id?, nota?}`, `PATCH /regras/{id}` `{versao, ..., ligada?, nota?}`, `PUT /regras/ordem` `{ids}` | A frase sai do servidor. 409 `fixa` para as que protegem o paciente. `ids` é a lista inteira. Até 60 por clínica |
| `POST /regras/testar` `{quando, limite?, acao, exceto?, profissional_id?, caso?: {valor, excecao}}` | `{frase, cumpre, de_hoje, casos: [{caso, acontece, porque}], fez_algo: false}`. Sem `caso`, usa a agenda de hoje para `conf`, `espera` e `passa`. Não grava nada |
| `GET /mensagens?situacao&cursor` [GerenciarCampanhas] | Sem `situacao`, as prontas. Cada uma traz `telefone`, `paciente_aceita`, `sai_sozinha: false` e `aviso`, porque não há canal contratado: a tela oferece copiar |
| `POST /mensagens` `{id?, paciente_id, texto, assunto, assunto_id?, sair_em?}`, `POST /mensagens/{id}/aprovar`, `/enviada`, `/cancelar` `{versao}` | Assuntos: `confirmacao`, `aviso`, `retorno`. `aprovar` não envia. `enviada` é a pessoa dizendo que mandou por fora. 409 `paciente_nao_quer` quando a última resposta sobre mensagens foi não |

## Documentos e paciente (`servidor/crates/documentos`)
`assina` diz de quem é a palavra: `profissional`, `recepcao`, `paciente` ou `os_dois`. Com `profissional` ou `os_dois` o documento é **clínico**: ler pede também `VerProntuario` e entra no histórico; escrever, emitir e cancelar é só de quem prescreve, no próprio nome. Os outros pedem `ColherAssinaturaPaciente`. Atestado, exame e encaminhamento são sempre clínicos. Todas as rotas de documento pedem `VerDocumentos`.

| Rota | O que faz |
|---|---|
| `GET /documentos?dia&situacao&paciente_id&cursor` | `{itens: [{id, tipo, titulo, assina, situacao, paciente: {id, nome}, por, quando, visto_em, paciente_assinou_em}], cursor}`, 50 por vez, do mais novo. Sem o texto. Quem não vê prontuário não recebe os clínicos |
| `GET /documentos/modelos` | `{itens: [{id, tipo, nome, texto, assina, ativo, sozinhos, perguntas, mudado_em, mudado_por, versao}]}`. Campo é `[entre colchetes]`. `sozinhos` o sistema preenche, `perguntas` a tela pergunta. `versao` 0 é o modelo pronto que a clínica nunca mudou |
| `PUT /documentos/modelos/{id}` [ConfigurarModulos] `{versao, tipo, nome, texto, assina, ativo?}` | O modelo. `versao` 0 muda um pronto ou cria outro, com id da tela. 422 `quem_assina` |
| `POST /documentos` `{id?, paciente_id, modelo_id, atendimento_id?, campos: {nome: resposta}}` | 201 Documento em rascunho. 409 `modelo_desligado` |
| `GET /documentos/{id}` | Documento: `{id, tipo, titulo, assina, situacao, paciente, profissional, por, atendimento_id, modelo_id, base, campos, faltam, texto, emitido_em, resumo_hash, visto_em, paciente_assinou_em, paciente_assinatura: {nome, modo, traco?}, paciente_resumo, cancelado_em, cancelado_motivo, link: {expira_em, aberto_em}, criado_em, versao}`. `base` tem os colchetes, `texto` é o que sai no papel |
| `PUT /documentos/{id}` `{versao, titulo?, base?, campos?}` | Documento com `faltam` refeito. `campos` vai inteiro. 409 `emitido` |
| `DELETE /documentos/{id}` | 204, só rascunho. 409 `emitido` |
| `POST /documentos/{id}/emitir` `{versao, pin, cid_autorizado?}` | `emitido`, ou `aguarda_paciente` quando o paciente assina. 422 `falta_preencher`, 422 `falta_autorizacao_cid` quando há CID: a tela pergunta ao paciente e manda de novo com `cid_autorizado: true` |
| `POST /documentos/{id}/cancelar` `{versao, pin, motivo}` | O texto e a assinatura ficam, e o link para de abrir |
| `POST /links` `{assunto, assunto_id}` | 201 `{url, expira_em}`. O segredo aparece uma vez, depois do `#`. Link novo encerra o anterior do mesmo assunto. 422 `falta_nascimento`, 409 `sem_link` quando ainda não é hora ou já passou |
| `GET /pacientes/{id}/consentimentos` [VerFichaPaciente] | `{atual: {mensagens, campanhas, imagem, pesquisa, gravacao}, itens}`. Nulo é que ninguém perguntou, e não vale como sim |
| `POST /pacientes/{id}/consentimentos` [EditarPaciente] `{id?, finalidade, aceita, origem}` | 201. Cada resposta é uma linha nova; vale a última |
| `GET /avisos?paciente_id&cursor` | O que o paciente disse pelo celular e espera alguém, do mais antigo: `{itens: [{id, tipo, paciente, assunto_id, dados, criado_em}], cursor}`. `alergia` só com `VerProntuario`, `cadastro` com `EditarPaciente`, `orcamento` com `VenderPacote` |
| `POST /avisos/{id}/conferir` `{resultado: registrado, descartado ou visto, nota?}` | 204. Não registra nada sozinho: alergia se registra no prontuário e cadastro se muda na ficha. 409 `ja_conferido` |
| `GET /preconsultas/{compromisso_id}` [VerProntuario] | `{compromisso_id, paciente_id, situacao: nao_comecou, comecou, enviada ou conferida, respostas, termo, enviada_em, conferida_em, conferida_por, versao}`. As respostas só depois do envio |
| `POST /preconsultas/{compromisso_id}/conferir` [VerProntuario] `{versao}` | Daí em diante o paciente não muda mais. 409 `falta_enviar`, `ja_conferida` |

Assunto do link, quem cria e até quando vale: `documento` já emitido (quem pode ler), até o fim do dia, ou do dia seguinte quando faltam menos de 2 horas; `receita` assinada [VerProntuario], 7 dias; `orcamento` enviado [VenderPacote], até a validade e no máximo 30 dias; `preconsulta` e `chegada`, com o id do compromisso [EditarAgenda ou MovimentarFila], até o fim do dia da consulta.

A assinatura do paciente é registro interno, com resumo do texto. Não é assinatura digital com certificado ICP-Brasil, e a tela não pode dizer que é.

### Lado do paciente
Sem sessão. O segredo vem do `#` do endereço e vai no cabeçalho `x-link`, com `x-silvea: 1`. A primeira abertura em cada aparelho pede a data de nascimento e devolve um cookie que a tela não lê; dali em diante `POST /p/abrir {}` reabre sem a data. Vale o último aparelho. Cinco datas erradas encerram o link. Link que não existe, venceu, foi encerrado, é de outra clínica ou veio com a data errada: sempre 422 `link_fechado`, com a mesma frase. Nada fica guardado no aparelho (`no-store`). Muitos erros da mesma origem: 429.

| Rota | O que faz |
|---|---|
| `POST /p/abrir` `{nascimento?}` | `{assunto, expira_em, paciente, [assunto]: {...}}`. `paciente` é só como a pessoa é chamada |
| `PUT /p/preconsulta` `{versao, respostas}` | `{versao, faltam}`. Pode vir pela metade. Mudar depois de enviar volta a rascunho. 409 `ja_conferida` |
| `POST /p/preconsulta/enviar` | `{versao, enviada}`. 422 `falta_responder`. Alergia nova, cadastro mudado e alergia registrada que o paciente nega viram aviso, nunca registro |
| `POST /p/chegada` | Com link de `chegada` ou de `preconsulta`: `{situacao, inicio, profissional, chegou_em, posicao, previsao}`. Marca `chegou`; repetir devolve a mesma chegada. 409 `ainda_nao` antes do dia |
| `POST /p/documento/assinar` `{nome, traco?}` | `{situacao, assinado_em, assinado_por}`. `traco` é o caminho do desenho (`M10 20 L30 40`); sem ele vale o nome escrito. 422 `falta_nome`, `falta_assinar`, `desenho_invalido`. 409 `ja_assinado`, `so_leitura` |
| `POST /p/orcamento/resposta` `{resposta: quero, pensando ou nao_quero, texto?}` | Vira aviso para a equipe, não fecha sozinho. 409 `orcamento_fechado` |

`/p/abrir` por assunto:
- `documento`: `{tipo, titulo, texto, situacao, emitido_em, resumo_hash, assinado_em, assinado_por, profissional}`
- `receita`: `{assinada_em, resumo_hash, itens, profissional}`, sem os avisos da equipe
- `orcamento`: `{titulo, situacao, total, desconto, parcelas, valido_ate, profissional, itens, resposta}`
- `preconsulta`: `{inicio, situacao, chegou_em, profissional, respostas, enviada_em, conferida, versao, cadastro: {nome, telefone_final, email, convenio}, termo}`, com o e-mail coberto
- `chegada`: o mesmo de `POST /p/chegada`

`respostas`: `{dados_certos, cadastro: {nome?, telefone?, email?, convenio?}, motivo, conta, alergia: nao, sim ou nsei, alergias: [{substancia, reacao?}], sem_remedio, remedios: [texto], autorizacao: {nome, traco?}, chamar, ajudas: [letra, calma, roda, libras]}`. `cadastro` leva só o que mudou. `faltam` usa os nomes `dados`, `motivo`, `alergia`, `remedios`, `autorizacao` e `chamar`.

## Relatórios, RDO e opinião (`servidor/crates/relatorios`)
Todo número tem uma conta só: o RDO, a tela e a planilha saem da mesma consulta em `modelos.rs`. Eventos ao vivo: `opiniao` e, para nota até 6, `tarefa`.

| Rota | O que faz |
|---|---|
| `GET /relatorios` | Só os que o cargo abre: `{itens: [{id, grupo, nome, diz, por_profissional}]}`. Grupos: Agenda, Dinheiro, Pacientes, Clínica |
| `GET /relatorios/{id}?de&ate&profissional_id&formato` | `{id, nome, de, ate, colunas: [{nome, tipo}], linhas: [[...]], total, cortada, definicoes}`. `tipo` é `texto`, `numero`, `dinheiro` (centavos), `porcento` (centésimos), `minutos`, `dia` ou `hora` (já escrita na hora da clínica). Até 400 dias e 500 linhas na tela. `formato=csv` ou `xlsx` baixa até 20 mil linhas; com nome de paciente, fica no histórico |
| `GET /rdo?dia` [VerIndicadores ou VerFinanceiro] | `{dia, hoje, fechado_em, numeros: [{chave, grupo, nome, diz, tipo, dia, acumulado}], tabelas: {atendimentos, recebido, producao}, mudou: [{chave, nome, tipo, era, agora}], por_quem: [{quando, quem, acao, alvo, alvo_id, motivo}]}`. `acumulado` vai do dia 1 até o dia pedido. O dia fecha sozinho depois de 0h05, e a foto não muda. `mudou` compara a foto com agora. Cada cargo vê só as linhas que pode |
| `POST /rdo/anotacoes` `{id?, dia, texto}`, `PATCH /rdo/anotacoes/{id}` `{tirada}` | O que aconteceu no dia e nenhum número conta. As duas devolvem as anotações do dia, que também vêm em `GET /rdo`: `anotacoes: [{id, texto, de, criado_em, minha}]`. Tirar volta com `tirada: false`; cada um mexe nas suas, a gerência em todas |
| `GET /retorno?de&ate` [VerIndicadores] | O que voltou porque alguém foi atrás: `{total: {quantos, recebido}, grupos: [{tipo, quantos, recebido}], casos: [{tipo, compromisso_id, orcamento_id, paciente_id, paciente, profissional, desde, quando, recebido}], cortada, mensalidade}`. Tipos, na ordem em que valem: `espera` (veio de quem esperava vaga), `campanha` (marcou até 30 dias depois de mensagem de retorno ou campanha), `falta` (remarcou até 30 dias depois de faltar), `contato` (primeira consulta de quem procurou a clínica) e `orcamento` (fechou depois de alguém chamar). Só consulta finalizada, cada uma uma vez, e só o primeiro horário depois do que foi feito. `recebido` e `mensalidade` só com VerFinanceiro |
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
| `POST /pacientes/{id}/arcada/orcamento` [Prescrever] `{versao}` | 201 `{orcamento: {id, situacao}, itens, total, sem_preco}`. Um item por tratamento. Atualiza o rascunho que já saiu daqui e não mexe no que o balcão acrescentou; enviado não muda, nasce outro. 422 `plano_vazio` |

`dentes`: `{"46": {f: {O: "carie"}, falta, polpa, trinca, canal, coroa, impl, ponte, nota}}`, faces `O V L M D`, estados `carie` e `rest`. `plano`: `[{id, n: 46, k: rest, canal, coroa, impl, ponte, extr ou espera, fora?, procedimento_id?, visita?}]`, um por dente; `fora` não vai para o orçamento.

O preço vem de Procedimentos: o `procedimento_id` escolhido, o de mesmo nome (Restauração, Canal e coroa, Coroa, Implante e coroa, Ponte de três dentes, Extração) ou a soma das etapas (Tratamento de canal, Implante, Coroa do implante, Preparo da ponte, Ponte). Sem preço, o item entra com 0 e `sem_preco: true`: a tela avisa antes de enviar.

### Infusão, módulo `infusao`
| Rota | O que faz |
|---|---|
| `POST /infusoes` [Prescrever] `{id?, paciente_id, compromisso_id?, indicacao, orientacao, inicio?, itens}` | 201 Folha em rascunho, com `avisos` |
| `GET /infusoes?paciente_id&cursor` [VerProntuario] | `{itens: [{id, situacao, indicacao, medicamentos, profissional, criada_em, assinada_em, encerrada_em}], cursor}` |
| `GET /infusoes/sala` [VerProntuario] | Todas as folhas abertas, também a esquecida de ontem: `{itens: [{id, situacao, poltrona, paciente, alergias, profissional, inicio, assinada_em, termina_em, faltam, itens, checagens, versao}]}` |
| `GET /infusoes/{id}` [VerProntuario] | Folha: o que foi escrito, mais `checagens`, `faltam`, `avisos`, `resumo_hash`, `poltrona`, `encerrada_em`, `encerrada_por`, `suspensa_motivo`, `versao` |
| `PUT /infusoes/{id}` [Prescrever] `{versao, indicacao, orientacao, inicio?, itens}` | Só rascunho, e só de quem escreveu. 409 `assinada` |
| `POST /infusoes/{id}/assinar` [Prescrever] `{versao, pin, cientes}` | `cientes` igual à receita, e alergia registrada trava igual. 422 `folha_vazia`, `falta_completar` |
| `POST /infusoes/{id}/checagens` [VerProntuario] `{id?, item_id, tipo: feito ou nao_feito, hora?, motivo?, corrige?, correcao?}` | 201 Folha. 409 `duas_pessoas` (quem prescreve não checa), `ja_checado`, `ja_corrigido`, `folha_fechada`. 422 `falta_motivo`, `hora_futura`, `hora_antiga` (mais de um dia) |
| `PUT /infusoes/{id}/poltrona` [VerProntuario] `{versao, poltrona}` | De 1 a 200, ou nulo. 409 `poltrona_ocupada` |
| `POST /infusoes/{id}/encerrar` [VerProntuario] `{versao, pin}` | 409 `falta_checar`. O que é só se precisar não impede |
| `POST /infusoes/{id}/suspender` [Prescrever] `{versao, pin, motivo}` | O que já foi checado fica |

Item: `{id, medicamento_id?, medicamento, dose, diluente, volume_ml, minutos, via: ev, im, sc ou vo, se_necessario, espera_min?, observacao}`. O `id` é da tela e é obrigatório. A resposta soma `gotas_min` (20 gotas por mL), `ml_h`, `previsto_em` e `termina_em`: é conta do que a pessoa escreveu, o sistema não escolhe dose nem tempo. Cada bolsa começa `espera_min` depois da anterior, 5 quando não diz. Aviso novo: `ritmo`, acima de 200 gotas por minuto, sem travar.

Errou a checagem: manda outra com `corrige` (o id da errada) e `correcao` (o que estava errado). As duas ficam; a errada vem com `corrigida: true`.

Situações: `rascunho`, `assinada`, `em_curso` (a primeira checagem põe), `encerrada`, `suspensa`.

## IA e consulta falada (`servidor/crates/ia`)
Três módulos, desligados: `ia_escrita`, `consulta_falada` (pede `ia_escrita`) e `ia_numeros`. Além do módulo, a gerência precisa aceitar o acordo. Sem fornecedor no servidor, `cabeca` vem falso e a tela esconde os botões.

| Rota | O que faz |
|---|---|
| `GET /ia` | `{cabeca, ouvido, acordo: {aceita, por, quando} ou null, usados, sugeridas, aceitas, custo, teto}`, tudo deste mês. `custo` em milionésimos de dólar, só para quem tem ConfigurarModulos |
| `PUT /ia/acordo` [ConfigurarModulos] `{aceita, teto?, pin}` | Cada mudança é uma linha nova; as antigas ficam |
| `POST /atendimentos/{id}/organizar` `{id?, texto?, gravacao_id?}` | 202 com o pedido. Avisa em `ia` quando acaba. Só o dono do atendimento aberto |
| `POST /ia/perguntas` `{id?, texto, hoje, relatorios: [{id, nome, diz}], pessoas: [{id, nome}]}` | 202. A resposta é um dos relatórios enviados, um período e uma pessoa da lista, ou nenhum. Número da clínica não sai |
| `GET /ia/pedidos?cursor` | `{itens: [{id, assunto, quem, saiu, situacao, erro, total, aceitos, criado_em, demorou_ms, custo}], cursor}`. Com VerAuditoria vê o de todos, sem ela só o próprio |
| `GET /ia/pedidos/{id}`, `POST /ia/pedidos/{id}/decidir` `{aceitos}` | Só quem pediu. Zero quer dizer que desfez |
| `GET`, `POST /atendimentos/{id}/gravacoes` `{id?, concordou}` | Sem `concordou` é 422 `sem_consentimento`. O sim fica nos consentimentos do paciente |
| `PUT /gravacoes/{id}/pedacos/{n}?de_ms=` | WAV de 16 kHz, um canal, 16 bits, até 500 KB. Repetir o mesmo `n` não duplica |
| `POST /gravacoes/{id}/parar`, `GET`, `DELETE /gravacoes/{id}` | Apagar tira as falas do banco na hora |

Item do rascunho: `{parte: queixa, exame, conduta ou orienta, texto, fontes: [posição da frase], alertas: [{tipo, o_que}]}`. Tipos: `sem_fonte`, `numero`, `negacao`, `palavra`. Com alerta, entra desmarcado.

Erros: `ia_fora` (sem fornecedor), `sem_acordo`, `teto_da_ia`, `ia_ocupada`, `som_invalido`, `falta_texto`, `texto_longo`.

No servidor: `SILVEA_IA_CHAVE` e `SILVEA_IA_MODELO` andam juntas; `SILVEA_IA_PRECOS` é `entrada,saída` em dólares por milhão, para a conta do custo; `SILVEA_OUVIDO` é o endereço de um whisper-server. Sem elas, o sistema funciona e a IA não aparece.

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
| `PUT /clube/adesoes/{id}/pessoas/{paciente_id}` `{versao, dentro}` | Dependente entra e sai |
| `POST /clube/adesoes/{id}/usos` `{id?, paciente_id, procedimento_id, compromisso_id?, liberado?}` | 409 `na_espera`, `em_atraso`, `limite_usado`, `nao_inclui`, `fora_do_plano`. `liberado` é o motivo de quem passa por cima dos três primeiros [EditarFinanceiro] |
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
| `POST /p/aqui` `{tela, porta, nome, nascimento}` (pública) | `porta` é o código que a televisão mostra e troca a cada dez minutos. Devolve `{link}` de chegada, que segue por `/p/abrir` e `/p/chegada`. 422 `nao_achei` para tudo que não bate, 422 `porta_velha`, 429 depois de 30 erros na mesma tela |

`/p/chegada` devolve também `chamado: {quando, sala}`, nulo enquanto ninguém chamou.

## Identidade, acessos e marca (`servidor/crates/identidade`)
| Rota | O que faz |
|---|---|
| `GET /acessos` [GerenciarUsuarios] | `{sessoes: [{id, pessoa: {id, nome, cargo}, aparelho: {tipo, nome}, desde, visto_em, minha, sinais: [{id, texto}]}], recusadas: [{pessoa, tentativas, presa, ultima_em}]}`. Aparelho é `pc`, `cel`, `tab` ou `outro`. Sinais: `aparelho_novo` (não está nas 30 entradas anteriores da pessoa) e `hora` (entrou entre 22:00 e 06:00). `pessoa` nula em `recusadas` é e-mail que não é da equipe; o e-mail não sai |
| `POST /acessos/encerrar` `{sessao_id}`, `{usuario_id}` ou `{todos_menos_eu: true}` | Cai na hora. A tela de quem pede nunca cai junto. Devolve `{encerradas}` |
| `GET /marca`, `PUT /marca` [ConfigurarModulos] `{versao, nome, subtitulo, cor, suave, logo, selo, endereco, cnpj, cnes}` | Sempre a marca inteira. 422 `contraste_baixo` quando a cor fica abaixo de 4,5 para 1 sobre o branco ou sobre a suave. `logo` é o texto do SVG ou um endereço de dados SVG ou PNG, até 48 KB; volta sempre como endereço de dados. O SVG é escrito de novo só com desenho, e `tirado` conta o que saiu. CNPJ com ou sem pontos, com letra também |

`Clinica`, em `/clinica` e `/eu`, traz `suspensa`. Com ela, toda escrita responde 409 `clinica_suspensa`, menos entrar, sair, trocar a senha e encerrar acessos. Ler e baixar continuam.

## Plataforma (`servidor/crates/plataforma`)
Só no endereço `painel.<base>`, com outra sessão (cookie `silvea_plataforma`, 8 horas) e outro papel no banco, que não enxerga paciente, prontuário nem agenda. Nos outros endereços `/plataforma/*` é 404, e em `painel` todo o resto da API é 404. A primeira pessoa nasce no servidor: `silvea plataforma <e-mail> <nome>`, com a senha na entrada padrão.

`ClinicaDaPlataforma`: `{id, nome, slug, endereco, cor, area, situacao, passo, aviso, plano: {id, nome}, responsavel, desde, usuarios, modulos: [ids ligados], usada_em, versao}`. Situações: `implantacao`, `ativa`, `atencao`, `suspensa`, `encerrada`. A implantação tem 5 passos.

| Rota | O que faz |
|---|---|
| `POST /plataforma/entrar` `{email, senha}`, `POST /plataforma/sair`, `GET /plataforma/eu` | Cinco erros prendem por 5 minutos |
| `GET /plataforma/planos` | `{itens: [{id, nome, preco, usuarios_ate}]}` |
| `GET /plataforma/clinicas?situacao&busca&cursor` | `{itens: [ClinicaDaPlataforma], cursor, somas: {situação: n}}` |
| `POST /plataforma/clinicas` `{id?, nome, slug, plano, area?, responsavel, email}` | Cria a clínica, o contrato, a primeira gerência e as listas iniciais numa transação. `senha_inicial` aparece só nesta resposta; repetir com o mesmo `id` antes de alguém entrar sorteia outra, depois vem nula. 409 `slug_repetido`, 422 `slug_reservado` |
| `PATCH /plataforma/clinicas/{id}` `{versao, plano?, situacao?, passo?, area?, responsavel?, aviso?}` | Suspender e encerrar pedem `aviso`, que a gerência lê no painel. Nunca apaga |
| `GET /plataforma/historico?clinica_id&cursor` | `{itens: [{id, quando, acao, quem, clinica, detalhe}], cursor}` |
