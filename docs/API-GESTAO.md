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
| Rota | O que faz |
|---|---|
| `GET /documentos?dia&situacao&paciente_id&cursor` [VerDocumentos] | Tipo clínico só com `VerProntuario` |
| `GET /documentos/modelos`, `PUT /documentos/modelos/{id}` | |
| `POST /documentos` `{id?, paciente_id, modelo_id, campos}` | Preenche o que dá e devolve `faltam` |
| `PUT /documentos/{id}`, `POST /documentos/{id}/emitir` `{versao, pin}`, `POST /documentos/{id}/cancelar` `{versao, pin, motivo}` | Atestado, exame e encaminhamento: só quem prescreve. Declaração: recepção |
| `POST /links` `{assunto, assunto_id}` | `{url, expira_em}`. O segredo aparece uma vez |
| `GET /pacientes/{id}/consentimentos`, `POST` | |

Do lado do paciente, sem sessão, com o segredo no cabeçalho `x-link` e a data de nascimento na primeira vez. Cinco erros encerram o link. Resposta nunca traz mais do que aquele assunto.

| Rota | O que faz |
|---|---|
| `POST /p/abrir` `{nascimento}` | O assunto do link, já no formato da tela |
| `PUT /p/preconsulta` `{versao, respostas}`, `POST /p/preconsulta/enviar` | Alergia informada vira aviso para a equipe conferir, nunca registro direto |
| `POST /p/chegada` | Marca `chegou`. `{posicao, previsao}` |
| `POST /p/documento/assinar` `{nome, traco}` | |
| `POST /p/orcamento/resposta` `{resposta, texto?}` | Vira aviso para a recepção, não fecha sozinho |

## Especialidades (`servidor/crates/clinico`)
| Rota | O que faz |
|---|---|
| `GET /pacientes/{id}/arcada`, `PUT` `{versao, dentes, plano}` [VerProntuario, EditarProntuario, módulo `arcada_3d`] | |
| `POST /pacientes/{id}/arcada/orcamento` [Prescrever] | Cria o orçamento em rascunho, com um item por tratamento |
| `POST /infusoes`, `GET`, `PUT /infusoes/{id}`, `POST .../assinar`, `POST .../checagens`, `POST .../encerrar` [módulo `infusao`] | Quem prescreve não checa: 409 `duas_pessoas` |
| `GET /infusoes/sala` | Poltronas de agora |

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
