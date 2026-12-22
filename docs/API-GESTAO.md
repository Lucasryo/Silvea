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
| Rota | O que faz |
|---|---|
| `GET /painel` [VerAgenda] | O dia de quem abriu: `{agora, frase, decisoes: [{id, tipo, titulo, texto, acao}], na_clinica, resumo}`, conforme o cargo |
| `GET /estoque` [módulo `estoque`] | Item com lotes, uso por dia (30 dias), `acaba_em`, `falta_dias`, `vence_antes` |
| `POST /estoque/itens`, `PATCH /estoque/itens/{id}` [GerenciarEquipe] | |
| `POST /estoque/movimentos` `{id?, item_id, tipo, quantidade, lote?, vence_em?, destino?, motivo?}` | Uso sai do lote que vence primeiro, no servidor. 409 `sem_saldo` |
| `GET /estoque/itens/{id}/movimentos?cursor` | |
| `GET /recados`, `GET /recados/{canal_id}?cursor`, `POST /recados/{canal_id}` `{id?, texto, paciente_id?}`, `PUT /recados/{id}/resposta`, `POST /recados/{canal_id}/lido` [módulo `recados`] | Só quem está no canal. Nome de paciente com link respeita a permissão de quem lê |
| `GET /tarefas`, `POST /tarefas`, `POST /tarefas/{id}/feita` `{versao}` | |
| `GET /passagem?dia`, `POST /passagem`, `POST /passagem/{id}/lida`, `GET /mural`, `POST`, `DELETE` | |
| `GET /ajustes`, `PUT /ajustes/{chave}` [ConfigurarModulos] `{valor, versao}` | Chaves e limites no código |
| `GET /horarios`, `PUT /horarios`, `PUT /feriados/{dia}`, `DELETE` [GerenciarEquipe] | A agenda respeita |
| `GET /regras`, `POST`, `PATCH /regras/{id}`, `PUT /regras/ordem`, `POST /regras/testar` [ConfigurarModulos] | Traz também as que protegem o paciente, com `fixa: true` |
| `GET /mensagens?situacao`, `POST /mensagens/{id}/aprovar`, `POST /mensagens/{id}/cancelar` [GerenciarCampanhas] | Sem canal contratado, fica aprovada e parada, e a tela diz isso |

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
| `GET /pacientes/{id}/consentimentos` [VerFichaPaciente] | `{atual: {mensagens, campanhas, imagem, pesquisa}, itens}`. Nulo é que ninguém perguntou, e não vale como sim |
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

## Identidade, acessos e marca (`servidor/crates/identidade`)
| Rota | O que faz |
|---|---|
| `GET /acessos` [GerenciarUsuarios] | Quem está dentro, aparelho, desde quando, sinais estranhos e entradas recusadas |
| `POST /acessos/encerrar` `{usuario_id? , todos_menos_eu?}` | |
| `GET /marca`, `PUT /marca` [ConfigurarModulos] `{nome, subtitulo, cor, suave, logo, selo, endereco, cnpj, cnes}` | Recusa cor com contraste abaixo de 4,5:1. Logo em SVG é limpo no servidor |

## Plataforma (`servidor/crates/plataforma`)
Só no endereço `painel.<base>`, com outra sessão e outro papel no banco, que não enxerga paciente, prontuário nem agenda.

| Rota | O que faz |
|---|---|
| `POST /plataforma/entrar`, `POST /plataforma/sair` | |
| `GET /plataforma/clinicas?situacao&busca` | Nome, área, situação, plano, módulos ligados, responsável, última vez usada |
| `POST /plataforma/clinicas` `{id?, nome, slug, plano, responsavel, email}` | Cria a clínica, o contrato, a primeira gerência e as listas iniciais numa transação |
| `PATCH /plataforma/clinicas/{id}` `{versao, plano?, situacao?, passo?}` | Suspender avisa e deixa ler e baixar os dados, nunca apaga |
