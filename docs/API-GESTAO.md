# Contrato da API: gestão, paciente e plataforma

Continua `docs/API.md`: mesma base, erros, `versao`, cursor, `id` criado na tela. Dinheiro é inteiro em centavos (`71000` é R$ 710). Porcentagem é em centésimos (`4000` é 40%). Mês é `2026-12`.

## Financeiro (`servidor/crates/financeiro`)
`Orçamento`: `{id, paciente: {id, nome}, profissional_id, titulo, origem, situacao, itens: [{ordem, procedimento_id, descricao, detalhe, quantidade, preco}], total, desconto, parcelas, valido_ate, chamar_em, motivo, chance, enviado_em, visto_em, visto_vezes, respondido_em, contatos, versao}`. `chance` é conta por regra, com o porquê em `chance_motivos`.

| Rota | O que faz |
|---|---|
| `GET /procedimentos`, `PUT /procedimentos/{id}` [VerFinanceiro para ler, ConfigurarFaturamento para mudar] | Tabela de preços |
| `GET /convenios`, `PUT /convenios/{id}` [VerFaturamento, ConfigurarFaturamento] | |
| `GET /orcamentos?situacao&paciente_id&cursor` [VenderPacote] | Item curto, sem itens |
| `GET /orcamentos/quadro` [VenderPacote] | `{hoje: [...], adiante: [...], fecharam: [...], recusaram: [...], somas}` numa ida |
| `POST /orcamentos` [VenderPacote] `{id?, paciente_id, profissional_id?, titulo, origem?, itens, desconto?, parcelas?, valido_ate?}` | O servidor soma. Preço vem da tabela quando há `procedimento_id` |
| `GET /orcamentos/{id}`, `PUT /orcamentos/{id}` `{versao, ...}` | Só rascunho muda |
| `POST /orcamentos/{id}/enviar` `{versao, aprovado_por_pin?}` | Desconto acima do ajuste `desconto_livre` pede PIN de quem tem `EditarFinanceiro`. Deixa a mensagem pronta, não manda |
| `POST /orcamentos/{id}/resposta` `{versao, resposta, texto?, chamar_em?}` | `fechou` cria as parcelas previstas no caixa. `recusou` pede texto |
| `GET /autorizacoes`, `POST`, `PATCH /autorizacoes/{id}` [VerFaturamento, LancarAtendimento] | |
| `GET /caixa?de&ate&cursor` [VerFinanceiro] | `{itens, somas: {entrou, saiu, a_entrar, a_sair}}` |
| `POST /caixa` [EditarFinanceiro] `{id?, tipo, descricao, categoria, valor, vence_em, forma?, paciente_id?, parcelas?}` | |
| `POST /caixa/{id}/confirmar` [EditarFinanceiro] `{versao, forma, taxa?}` | Sempre uma pessoa. Marca a produção ligada como recebida |
| `POST /caixa/{id}/cancelar` [EditarFinanceiro] `{versao, pin, motivo}` | |
| `GET /repasses?mes` [VerFinanceiro] | Por profissional: `{produzido, nao_entrou, retido, descontos, base, fica, ajuste, a_receber, linhas: n, sem_regra: [...], fechado}` |
| `GET /repasses/{profissional_id}/linhas?mes&cursor` [VerFinanceiro, ou o próprio profissional] | Cada linha com a regra usada e a conta |
| `POST /producao` [LancarAtendimento], `PATCH /producao/{id}` | |
| `GET /repasses/regras`, `POST`, `POST /repasses/regras/{id}/encerrar` `{ate}` [EditarFinanceiro] | 409 `regra_repetida` |
| `POST /repasses/ajustes` [EditarFinanceiro] `{id?, profissional_id, mes, valor, motivo}` | |
| `POST /repasses/fechar` [EditarFinanceiro] `{mes, pin, conferido: total que a tela mostrou}` | 409 `total_mudou`, `sem_regra` |
| `GET /direcao?mes` [VerIndicadores] | Entrou, vai entrar, saiu, sobra, ocupação por profissional, faltas, orçamentos parados, autorizações, meta, tudo comparado com o mês anterior até o mesmo dia |
| `PUT /metas/{mes}` [DefinirMetas] | |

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
