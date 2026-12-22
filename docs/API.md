# Contrato da API

Base `/api/v1`. JSON em `snake_case`. Datas em RFC 3339 com fuso (`2026-12-21T10:15:00Z`); dia puro é `2026-12-21`. A clínica vem do endereço (`lumiar.silvea.app`), nunca do corpo.

- Sessão: cookie `silvea_sessao`, HttpOnly. Toda escrita leva o cabeçalho `x-silvea: 1`.
- Erro: `{"erro": {"codigo": "horario_ocupado", "mensagem": "texto para a pessoa"}}`. 401 `sem_sessao`, 403 `sem_acesso` ou `modulo_desligado`, 404 `nao_encontrado`, 409 `versao_antiga` ou conflito da área, 422 pedido errado, 429 `muitas_tentativas`, 503 `cheio` com `Retry-After`.
- `versao`: quem edita manda a que leu; a resposta traz a nova.
- Lista: `{"itens": [...], "cursor": "..." | null}`. Mande `?cursor=` para continuar.
- `[X]` é a permissão exigida.

## Identidade
| Rota | O que faz |
|---|---|
| `GET /clinica` | Público. `{id, slug, nome, cor, suave, logo, fuso}` |
| `POST /entrar` `{email, senha}` | 204 e o cookie. 422 `entrada_errada`, 429 |
| `POST /sair` | 204 |
| `GET /eu` | `{usuario: {id, nome, email, cargo, profissional_id}, clinica, permissoes: [nome], modulos: [id ligado para esta pessoa]}` |
| `GET /modulos` [ConfigurarModulos] | `{itens: [{grupo, id, nome, texto, padrao, depende, estado, cargos, usuarios, porcentagem, versao}]}`. `padrao`: `fixo`, `ligado`, `teste`, `desligado`, `em_breve` |
| `PUT /modulos/{id}` [ConfigurarModulos] `{estado, cargos, usuarios, porcentagem, versao}` | `versao` 0 quando a clínica nunca mexeu. Devolve o item. 409 `depende` se o módulo de que precisa está desligado |
| `GET /equipe` [GerenciarUsuarios] | `{itens: [{id, nome, email, cargo, permissoes, mais, menos, ativo, tem_pin, versao}]}` |
| `POST /equipe` [GerenciarUsuarios] `{id?, nome, email, cargo, senha}` | 201 item |
| `PATCH /equipe/{id}` [GerenciarUsuarios] `{versao, nome?, cargo?, mais?, menos?, ativo?}` | Ninguém muda o próprio acesso nem deixa a clínica sem gerência. Encerra as sessões da pessoa |
| `PUT /eu/pin` `{senha, pin}` | 204. PIN de 4 a 6 números |
| `PUT /eu/senha` `{atual, nova}` | 204. Encerra as outras sessões |
| `GET /auditoria?cursor&alvo_id&usuario_id` [VerAuditoria] | `{itens: [{id, quando, usuario: {id, nome} ou null, acao, alvo, alvo_id, detalhe}], cursor}` |

## Pacientes
| Rota | O que faz |
|---|---|
| `GET /pacientes?busca&cursor` [VerFichaPaciente] | Item curto `{id, nome, nome_social, nascimento, telefone, convenio, convenio_validade}`. Busca pelo começo de qualquer palavra, várias palavras juntas |
| `GET /pacientes/{id}` [VerFichaPaciente] | Item completo com `cpf`, `email`, `versao` e `proximo` (compromisso ou null) |
| `POST /pacientes` [EditarPaciente] `{id?, nome, ...}` | 201. 409 `cpf_repetido`. Confere o dígito do CPF |
| `PATCH /pacientes/{id}` [EditarPaciente] `{versao, ...}` | Item completo |

## Agenda
`Compromisso`: `{id, paciente: {id, nome}, profissional_id, sala_id, tipo_id, inicio, fim, situacao, encaixe, nota, chegou_em, comecou_em, terminou_em, versao}`.
Situação: `marcado`, `confirmado`, `chegou`, `atendimento`, `finalizado`, `faltou`, `cancelado`.

| Rota | O que faz |
|---|---|
| `GET /agenda?de&ate` [VerAgenda] | Até 42 dias. `{agora, profissionais: [{id, nome, curto, sala_id, usuario_id, tipos: [{id, duracao_min}], expediente: [{dia, de_min, ate_min}]}], salas: [{id, nome}], tipos: [{id, nome, duracao_min}], compromissos: [...], bloqueios: [{id, profissional_id, sala_id, inicio, fim, motivo}]}`. Com `ETag` |
| `POST /agenda/compromissos` [EditarAgenda] `{id?, paciente_id, profissional_id, sala_id?, tipo_id, inicio, duracao_min?, encaixe?, nota?, espera_id?}` | 201 compromisso. 409 `horario_ocupado`, `sala_ocupada`, `bloqueado` |
| `GET /agenda/compromissos/{id}` [VerAgenda] | Compromisso |
| `PATCH /agenda/compromissos/{id}` [EditarAgenda] `{versao, inicio?, duracao_min?, profissional_id?, sala_id?, encaixe?, nota?}` | Mudar de lugar |
| `POST /agenda/compromissos/{id}/situacao` [MovimentarFila ou EditarAgenda] `{versao, para, motivo?}` | 409 `passo_invalido`. Cancelar pede `EditarAgenda` e motivo |
| `GET /agenda/vagas?profissional_id&tipo_id&de&dias` [VerAgenda] | `{itens: [{profissional_id, sala_id, inicio, fim}]}`, no máximo 60 |
| `GET /agenda/espera` [VerAgenda] | `{itens: [{id, paciente: {id, nome}, profissional_id, tipo_id, preferencia, criado_em, versao}]}` |
| `POST /agenda/espera` [EditarAgenda], `DELETE /agenda/espera/{id}` | Entrar e sair da lista |
| `POST /agenda/bloqueios` [EditarAgenda], `DELETE /agenda/bloqueios/{id}` | `{profissional_id?, sala_id?, inicio, fim, motivo}` |
| `GET /ao-vivo` [VerAgenda] | `text/event-stream`. Eventos: `compromisso` (o compromisso inteiro), `espera` `{id}`, `atendimento` `{id, versao}`, `modulos` `{}`, `recarregue` `{}`. Sinal de vida a cada 20 s |

## Clínico
`Marca`: `{id, regiao, lado, tipo, forca, desde, nota}`. `Item de receita`: `{medicamento_id, nome, unidade, tipo, dose, vezes, dias, instrucao, quantidade}`.

| Rota | O que faz |
|---|---|
| `POST /atendimentos` [EditarProntuario] `{id?, compromisso_id}` ou `{id?, paciente_id}` | Abre ou devolve o que já está aberto. Só quem atende. Põe o compromisso em `atendimento` |
| `GET /atendimentos/{id}` [VerProntuario] | `{id, situacao, paciente: {id, nome, nome_social, nascimento, convenio}, alergias: [...], profissional: {id, nome}, compromisso_id, texto, marcas, exame, comecou_em, encerrado_em, adendos, receitas: [{id, situacao, itens}], versao}` |
| `PUT /atendimentos/{id}/rascunho` [EditarProntuario] `{versao, texto, marcas, exame}` | `{versao}`. Só o dono. 409 `encerrado` |
| `POST /atendimentos/{id}/encerrar` [EditarProntuario] `{versao, pin}` | Fecha, guarda o resumo SHA-256 e finaliza o compromisso. 422 `pin_errado`, `falta_conduta` |
| `POST /atendimentos/{id}/adendos` [EditarProntuario] `{id?, texto, pin}` | 201. Só em atendimento encerrado |
| `GET /pacientes/{id}/linha?cursor` [VerProntuario] | Linha do tempo: `{itens: [{tipo: "atendimento" ou "receita", id, quando, profissional, resumo, situacao}], cursor}` |
| `GET /pacientes/{id}/alergias`, `POST` `{id?, substancia, reacao?, gravidade?}`, `POST .../alergias/{id}/retirar` `{motivo}` | Ler [VerProntuario], mudar [EditarProntuario] |
| `GET /frases`, `PUT /frases/{atalho}` `{texto}`, `DELETE /frases/{atalho}` [EditarProntuario] | As da pessoa ganham das da clínica |
| `GET /medicamentos?busca` [Prescrever] | Até 20: `{id, nome, unidade, tipo}`. `tipo`: `simples`, `antibiotico`, `controlado` |
| `POST /receitas` [Prescrever] `{id?, paciente_id, atendimento_id?, itens}` | 201 receita com `avisos` |
| `GET /receitas/{id}` [VerProntuario] | `{id, paciente, profissional, situacao, itens, avisos, assinada_em, resumo_hash, cancelada_motivo, versao}` |
| `PUT /receitas/{id}` [Prescrever] `{versao, itens}` | Receita com `avisos: [{id, item, tipo: "alergia" ou "repetido", texto, certeza}]`. O aviso não trava, pede ciência |
| `POST /receitas/{id}/assinar` [Prescrever] `{versao, pin, cientes: [id do aviso]}` | 409 `aviso_sem_ciencia` com aviso não visto |
| `POST /receitas/{id}/cancelar` [Prescrever] `{versao, pin, motivo}` | Fica no histórico como cancelada |

Assinar aqui é registro interno com PIN. A receita impressa leva assinatura de próprio punho até entrar a assinatura digital com certificado ICP-Brasil.
