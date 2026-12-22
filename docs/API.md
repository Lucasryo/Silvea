# Contrato da API

Base `/api/v1`. JSON em `snake_case`. Datas em RFC 3339 com fuso (`2026-12-21T10:15:00Z`); dia puro é `2026-12-21`. A clínica vem do endereço (`lumiar.silvea.app`), nunca do corpo.

- Sessão: cookie `silvea_sessao`, HttpOnly. Toda escrita leva o cabeçalho `x-silvea: 1`.
- Erro: `{"erro": {"codigo": "horario_ocupado", "mensagem": "texto para a pessoa"}}`. 401 `sem_sessao`, 403 `sem_acesso` ou `modulo_desligado`, 404 `nao_encontrado`, 409 `versao_antiga` ou conflito da área, 422 pedido errado, 429 `muitas_tentativas`, 503 `cheio`. Os dois últimos trazem `Retry-After` em segundos: a tela espera esse tempo e tenta de novo sozinha.
- PIN: 422 `sem_pin` (ainda não criou) ou `pin_errado`, 429 depois de 5 erros.
- `versao`: quem edita manda a que leu; a resposta traz a nova.
- Lista: `{"itens": [...], "cursor": "..." | null}`. Mande `?cursor=` para continuar.
- `[X]` é a permissão exigida.

## Identidade
| Rota | O que faz |
|---|---|
| `GET /clinica` | Público. `{id, slug, nome, cor, suave, logo, fuso, suspensa}` |
| `POST /entrar` `{email, senha}` | 204 e o cookie. 422 `entrada_errada`, 429 depois de 5 erros. 503 `cheio` quando muita gente entra junto, com a espera certa em `Retry-After` |
| `POST /sair` | 204 |
| `GET /eu` | `{usuario: {id, nome, email, cargo, profissional_id}, clinica, permissoes: [nome], modulos: [id ligado para esta pessoa]}` |
| `GET /modulos` [ConfigurarModulos] | `{itens: [{grupo, id, nome, texto, padrao, depende, estado, cargos, usuarios, porcentagem, versao}]}`. `padrao`: `fixo`, `ligado`, `teste`, `desligado`, `em_breve` |
| `PUT /modulos/{id}` [ConfigurarModulos] `{estado, cargos, usuarios, porcentagem, versao}` | `versao` 0 quando a clínica nunca mexeu. Devolve o item e vale na hora para todos. 409 `fixo`, `em_breve`, ou `depende` se o módulo de que precisa está desligado. 422 `pessoa_desconhecida` |
| `GET /equipe` [GerenciarUsuarios] | `{itens: [{id, nome, email, cargo, permissoes, mais, menos, ativo, tem_pin, versao}]}` |
| `POST /equipe` [GerenciarUsuarios] `{id?, nome, email, cargo, senha}` | 201 item. 409 `email_repetido` ou `id_repetido`, 422 `senha_fraca` (menos de 10 letras ou fácil demais), `email_invalido`, `nome_invalido` |
| `PATCH /equipe/{id}` [GerenciarUsuarios] `{versao, nome?, cargo?, mais?, menos?, ativo?}` | Devolve o item. Ninguém muda o próprio acesso: 409 `proprio_acesso`. Só a Gerência mexe em quem é da Gerência ou pode gerenciar pessoas: 403. Por isso a clínica nunca fica sem gerência. Mudar o acesso encerra as sessões da pessoa e fecha as telas dela na hora; mudar só o nome, não |
| `PUT /eu/pin` `{senha, pin}` | 204. PIN de 4 a 6 números. 422 `senha_errada` ou `pin_invalido`, 429 |
| `PUT /eu/senha` `{atual, nova}` | 204. Encerra as outras sessões. 422 `senha_errada`, `senha_fraca` ou `senha_igual`, 429 |
| `GET /auditoria?cursor&alvo_id&usuario_id` [VerAuditoria] | `{itens: [{id, quando, usuario: {id, nome} ou null, acao, alvo, alvo_id, detalhe}], cursor}` |

## Pacientes
| Rota | O que faz |
|---|---|
| `GET /pacientes?busca&cursor` [VerFichaPaciente] | Item curto `{id, nome, nome_social, nascimento, telefone, convenio, convenio_validade}`. Busca pelo começo de qualquer palavra, várias palavras juntas. Também por telefone (com ou sem DDD, ou os 4 últimos) e CPF |
| `GET /pacientes/{id}` [VerFichaPaciente] | Item completo com `cpf`, `email`, `versao` e `proximo` (compromisso ou null) |
| `POST /pacientes` [EditarPaciente] `{id?, nome, ...}` | 201 item completo. 409 `cpf_repetido`, 422 `cpf_invalido` |
| `PATCH /pacientes/{id}` [EditarPaciente] `{versao, ...}` | Só os campos que vierem; `null` limpa. Item completo |

## Agenda
`Compromisso`: `{id, paciente: {id, nome}, profissional_id, sala_id, tipo_id, inicio, fim, situacao, encaixe, nota, chegou_em, comecou_em, terminou_em, versao}`. `paciente.nome` é o nome social, quando há.
Situação: `marcado`, `confirmado`, `chegou`, `atendimento`, `finalizado`, `faltou`, `cancelado`.

| Rota | O que faz |
|---|---|
| `GET /agenda?de&ate` [VerAgenda] | `de` e `ate` são dias da clínica e os dois entram. Até 42 dias. `{agora, profissionais: [{id, nome, curto, sala_id, usuario_id, tipos: [{id, duracao_min}], expediente: [{dia, de_min, ate_min}]}], salas: [{id, nome}], tipos: [{id, nome, duracao_min}], compromissos: [...], bloqueios: [{id, profissional_id, sala_id, inicio, fim, motivo}]}`. Com `ETag`: guarde e mande em `If-None-Match`, o 304 vem sem corpo. Inclui os cancelados |
| `POST /agenda/compromissos` [EditarAgenda] `{id?, paciente_id, profissional_id, sala_id?, tipo_id, inicio, duracao_min?, encaixe?, nota?, espera_id?}` | 201 compromisso. 409 `horario_ocupado`, `sala_ocupada`, `bloqueado`. Sem `sala_id` vale a sala do profissional; `null` é sem sala. Encaixe passa por cima de pessoa e sala, nunca de bloqueio |
| `GET /agenda/compromissos/{id}` [VerAgenda] | Compromisso |
| `PATCH /agenda/compromissos/{id}` [EditarAgenda] `{versao, inicio?, duracao_min?, profissional_id?, sala_id?, encaixe?, nota?}` | Mudar de lugar. Mesmos 409 de marcar, e `passo_invalido` se já começou. Trocou de profissional sem dizer a sala, vai para a sala dele |
| `POST /agenda/compromissos/{id}/situacao` [MovimentarFila ou EditarAgenda] `{versao, para, motivo?}` | 409 `passo_invalido`. Cancelar pede `EditarAgenda` e motivo; reabrir cancelado pede `EditarAgenda`. `finalizado` não volta |
| `GET /agenda/vagas?profissional_id&tipo_id&de&dias` [VerAgenda] | `{itens: [{profissional_id, sala_id, inicio, fim}]}`, no máximo 60. Sem `profissional_id`, todos que fazem o tipo. `dias` até 42, padrão 7 |
| `GET /agenda/espera` [VerAgenda] | `{itens: [{id, paciente: {id, nome}, profissional_id, tipo_id, preferencia, criado_em, versao}], cursor}`, quem espera há mais tempo primeiro |
| `POST /agenda/espera` [EditarAgenda], `DELETE /agenda/espera/{id}` | `{id?, paciente_id, profissional_id?, tipo_id, preferencia?}`: 201 item. Sair: 204 |
| `POST /agenda/bloqueios` [EditarAgenda], `DELETE /agenda/bloqueios/{id}` | `{id?, profissional_id?, sala_id?, inicio, fim, motivo, manter?}`: 201 bloqueio. Sem pessoa e sem sala, fecha a clínica. 409 `tem_compromisso` se já há gente marcada; `manter: true` bloqueia e deixa como está. Tirar: 204 |
| `GET /ao-vivo` [VerAgenda] | `text/event-stream`. Eventos: `compromisso` (o compromisso inteiro), `espera` `{id}`, `atendimento` `{id, versao}`, `modulos` `{}`, `recarregue` `{}` e `mudou` `{tipo, id, versao}` para `autorizacao`, `aviso`, `caixa`, `convenio`, `documento`, `estoque`, `infusao`, `mensagem`, `meta`, `mural`, `opiniao`, `orcamento`, `procedimento`, `producao`, `recado`, `repasse` e `tarefa`: a tela que mostra aquilo busca de novo. Sinal de vida a cada 20 s. Ignore `compromisso` com `versao` menor ou igual à da tela. Quem volta depois de cair recebe `recarregue` |

## Clínico
`Marca`: `{id, regiao, lado, tipo, forca, desde, nota}` e o que mais o corpo em 3D precisar, como `ponto: [x, y, z]`: o servidor guarda como veio. Até 200 marcas. `marcas` e `exame` têm até 100 KB cada; `texto`, até 50 mil letras.

`Item de receita`: `{medicamento_id?, nome, unidade, tipo?, dose, vezes, se_precisar, dias, continuo, instrucao, quantidade}`. No rascunho pode faltar `dose`, `vezes`, `dias` e `quantidade`, mas o que vier tem de caber na faixa: dose até 1000, 1 a 24 vezes por dia, 1 a 365 dias, quantidade de 1 a 2000. Para assinar, cada item diz quanto, quando (`vezes` ou `se_precisar: true`), até quando (`dias` ou `continuo: true`) e a quantidade. Escrito à mão não leva `medicamento_id`. A resposta traz também `folha`: `simples`, `antibiotico` ou `controlado`, o mais cuidadoso entre o que a pessoa disse e o que o catálogo diz. Quantas vias e qual validade cada folha tem ainda depende de conferência.

`Aviso`: `{id, item, tipo, texto, certeza, trava}`. `item` é a posição na lista, `tipo` é `alergia` ou `repetido`, `certeza` é `alta` ou `media`. O `id` não muda enquanto o remédio e o motivo forem os mesmos. `trava` é verdadeiro em alergia registrada com certeza alta: só assina com justificativa escrita. Os outros pedem ciência. O módulo `alergia_interacao` desligado tira só os de `repetido`; o de alergia aparece e trava sempre. Na receita assinada, cada aviso leva a `justificativa` que a pessoa escreveu.

| Rota | O que faz |
|---|---|
| `POST /atendimentos` [EditarProntuario] `{id?, compromisso_id}` ou `{id?, paciente_id}` | 201 se abriu, 200 se já existia. Mesmo corpo do `GET`. Só quem atende. Põe o compromisso em `atendimento`. 409 `nao_abre` (cancelado, faltou ou já finalizado) ou `outro_profissional`. Por paciente, devolve o aberto que a pessoa já tem com ele: confira `comecou_em` |
| `GET /atendimentos/{id}` [VerProntuario] | `{id, situacao, paciente: {id, nome, nome_social, nascimento, convenio}, alergias: [...], profissional: {id, nome}, compromisso_id, texto, marcas, exame, comecou_em, encerrado_em, resumo_hash, adendos: [{id, texto, autor, criado_em}], receitas: [{id, situacao, itens}], versao}` |
| `PUT /atendimentos/{id}/rascunho` [EditarProntuario] `{versao, texto?, marcas?, exame?}` | `{versao}`. Mande só a parte que mudou, inteira. Só o dono. 409 `versao_antiga` ou `encerrado`, e nada é sobrescrito. Repetir o mesmo envio depois de uma queda de rede devolve a versão já gravada. Não entra no histórico nem vira evento |
| `POST /atendimentos/{id}/encerrar` [EditarProntuario] `{versao, pin}` | `{versao, encerrado_em, resumo_hash}`. Só o dono. Fecha, guarda o resumo SHA-256 e finaliza o compromisso. 422 `pin_errado`, `falta_conduta`; 409 `encerrado` |
| `POST /atendimentos/{id}/adendos` [EditarProntuario] `{id?, texto, pin}` | 201 `{id, texto, autor, criado_em}`. Só em atendimento encerrado: 409 `aberto` |
| `GET /pacientes/{id}/linha?cursor` [VerProntuario] | Linha do tempo, 30 por vez: `{itens: [{tipo: "atendimento" ou "receita", id, quando, profissional, resumo, situacao}], cursor}`. `profissional` é o nome |
| `GET /pacientes/{id}/alergias`, `POST` `{id?, substancia, reacao?, gravidade?}`, `POST .../alergias/{id}/retirar` `{motivo}` | Ler [VerProntuario] `{itens: [{id, substancia, reacao, gravidade, registrada_em}]}`, mudar [EditarProntuario]: 201 o item, 204. 409 `alergia_repetida`. `gravidade`: `leve`, `moderada`, `grave`, `desconhecida` |
| `GET /frases`, `PUT /frases/{atalho}` `{texto}`, `DELETE /frases/{atalho}` [EditarProntuario] | `{itens: [{atalho, texto, minha}]}`. As da pessoa ganham das da clínica. Gravar e apagar mexem só nas da pessoa: 204 |
| `GET /medicamentos?busca` [Prescrever] | Até 20: `{itens: [{id, nome, unidade, tipo}]}`. Começo de qualquer palavra, sem ligar para acento |
| `POST /receitas` [Prescrever] `{id?, paciente_id, atendimento_id?, itens}` | 201 receita com `avisos` |
| `GET /receitas/{id}` [VerProntuario] | `{id, paciente: {id, nome, nome_social, nascimento}, profissional: {id, nome, conselho}, atendimento_id, situacao, itens, avisos, criada_em, assinada_em, resumo_hash, cancelada_em, cancelada_motivo, versao}`. Rascunho recalcula os avisos; assinada mostra os que foram vistos |
| `PUT /receitas/{id}` [Prescrever] `{versao, itens}` | Receita com `avisos`. O rascunho grava com qualquer aviso. 409 `assinada` |
| `DELETE /receitas/{id}` [Prescrever] | 204. Só rascunho, e só de quem escreveu. 409 `assinada`. O histórico guarda que houve |
| `POST /receitas/{id}/assinar` [Prescrever] `{versao, pin, cientes: [{id, justificativa?}]}` | Receita. Só quem prescreveu. Os avisos são refeitos na hora: alergia registrada depois do rascunho também vale. 409 `aviso_sem_ciencia` com aviso não visto, 409 `falta_justificativa` com aviso que trava e menos de 10 letras escritas, 422 `receita_vazia` ou `falta_como_tomar` |
| `POST /receitas/{id}/cancelar` [Prescrever] `{versao, pin, motivo}` | Receita. Só quem prescreveu, e só a assinada. Fica no histórico como cancelada |

Alergia que o paciente informou pelo celular e ninguém conferiu também aparece em `avisos`, com certeza `media` e sem travar.

Assinar aqui é registro interno com PIN. A receita impressa leva assinatura de próprio punho até entrar a assinatura digital com certificado ICP-Brasil.
