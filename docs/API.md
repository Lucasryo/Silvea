# Contrato da API

Base `/api/v1`. JSON em `snake_case`. Datas em RFC 3339 com fuso (`2026-12-21T10:15:00Z`); dia puro é `2026-12-21`. A clínica vem do endereço (`lumiar.silvea.app`), nunca do corpo.

- Sessão: cookie `silvea_sessao`, HttpOnly. Toda escrita leva o cabeçalho `x-silvea: 1`.
- Erro: `{"erro": {"codigo": "horario_ocupado", "mensagem": "texto para a pessoa"}}`. 401 `sem_sessao`, 403 `sem_acesso`, `modulo_desligado` ou `troque_a_senha` (senha provisória: só `GET /eu`, `PUT /eu/senha` e `POST /sair` respondem), 404 `nao_encontrado`, 409 `versao_antiga` ou conflito da área, 422 pedido errado, 429 `muitas_tentativas`, 503 `cheio`. Os dois últimos trazem `Retry-After` em segundos: a tela espera esse tempo e tenta de novo sozinha.
- Toda resposta traz `x-request-id`. Em 500 a tela mostra os oito primeiros como código (`3F9A-21BC`), e o painel da Silvea acha o pedido por ele.
- PIN: 422 `sem_pin` (ainda não criou) ou `pin_errado`, 429 depois de 5 erros.
- `versao`: quem edita manda a que leu; a resposta traz a nova.
- Lista: `{"itens": [...], "cursor": "..." | null}`. Mande `?cursor=` para continuar.
- `[X]` é a permissão exigida.

## Desfazer
O que cada ação volta está em `DESFAZER.md`. Toda escrita que muda dado da clínica responde com o cabeçalho `x-passo`: JSON com escape de URL, `{id, titulo, peso, pode}`. Vale também em 204 e em lista, e por isso não vai no corpo. `pode` já diz se a tela mostra o botão. A resposta de um desfazer traz `{id, titulo, peso, pode, desfaz, refaz, original}`: para refazer, ou desfazer de novo, use `original`.

| Rota | O que faz |
|---|---|
| `GET /passos?compromisso_id` ou `?alvo_id` ou `?paciente_id` ou `?meus=true` ou `?todos=true` [DesfazerDosOutros], `&cursor` | `{itens: [{id, quando, hora, quem, titulo, alvo, alvo_id, acao, peso, pode_desfazer, pode_refazer, desfeito: {por, hora, passo} ou null, desfaz, refaz}], cursor}`, 30 por vez, do mais novo. Só o que o acesso da pessoa alcança. `quem` nulo é o paciente, pelo celular |
| `GET /passos/{id}/desfazer` | A prévia: `{versao, titulo, quem, quando, peso, pode, por_que_nao, no_lugar: {texto, acao, id, opcoes: [{texto, em}]}, volta: [frases], fica: [frases], junto: [{id, frase, obrigatorio, pode, por_que_nao, pede}], pede: {motivo, pin}}`. Não muda nada. Um item marcado em `junto` soma o que ele pede |
| `POST /passos/{id}/desfazer` `{versao, junto?: [ids], motivo?, pin?, em?}` | `{passo, volta}`. Tudo ou nada. `em` é o de uma das `opcoes`, quando o lugar de antes está ocupado. 409 `previa_velha` traz a prévia nova em `previa`, ao lado de `erro`. Mandar o mesmo duas vezes faz uma. 422 `falta_motivo`, `falta_pin` |
| `GET` e `POST /passos/{id}/refazer` | Igual, com o id do passo original. Só enquanto ninguém mexeu depois |

`no_lugar.acao` é o caminho a abrir quando `pode` é falso, com `id` quando há: `abrir_atendimento`, `abrir_caixa`, `abrir_canal`, `abrir_item`, `abrir_lancamento`, `abrir_modulos`, `abrir_paciente`, `adendo`, `ajustar_repasse`, `cancelar_documento`, `cancelar_nota`, `cancelar_receita`, `cancelar_recibo`, `chegou`, `contar`, `corrigir_checagem`, `corrigir_nota`, `dar_recibo`, `devolver`, `emitir_nota`, `escolher_lugar`, `fazer_nota`, `fechar_mes`, `marcar`, `mensagem`, `mover_atendimento`, `pedir`, `reabrir_mes`, `recado`, `recolher_nota`, `refazer`, `refazer_documento`, `refazer_receita`, `suspender_infusao`, `ver_agenda`, `ver_historia`, `ver_notas`, `ver_regras`. Ação que a tela não conhece vira só o texto, sem botão.

## Identidade
| Rota | O que faz |
|---|---|
| `GET /clinica` | Público. `{id, slug, nome, fuso, suspensa, chave}`. `chave` é o que a tela pública pergunta a quem chega: `nascimento`, `telefone` (só animal) ou `as_duas` (gente e animal), pelas áreas da clínica |
| `POST /entrar` `{email, senha}` | 204 e o cookie, quando a pessoa não tem segundo fator ou está num aparelho confiável. Senão 200 `{falta: codigo ou ligar, passe, segundos}`, sem cookie: o resto está em `API-GESTAO.md`, em Segundo fator. 422 `entrada_errada`, 429 depois de 5 erros. 503 `cheio` quando muita gente entra junto, com a espera certa em `Retry-After` |
| `POST /sair` | 204 |
| `POST /tropeco` `{texto, onde, pilha}` | 204, com ou sem sessão. A tela quebrou: vai o nome do defeito, a tela e a linha do código, sem nada digitado. O servidor limpa de novo, junta os iguais e recusa enxurrada |
| `GET /eu` | `{usuario: {id, nome, email, cargo, profissional_id, tem_pin, tem_conselho}, clinica, permissoes: [nome], modulos: [id ligado para esta pessoa], area, areas: [id], jeito, convenios, senha_provisoria}`. `area` dá a cara do sistema a esta pessoa: a que a gerência disse ou a do conselho, quando a clínica tem essa área; senão, a principal. `areas` são as da clínica, a principal primeiro, e quem nunca teve escolha é `medica`. `jeito` é `sozinho` ou `equipe`: muda a tela, e o servidor não recusa nada por ele. `tem_conselho` é null para quem não atende. Sem PIN ou sem conselho a pessoa não assina: avise antes. `senha_provisoria: true` é senha que outra pessoa deu: a tela pede para escolher a própria em `PUT /eu/senha`, e o servidor recusa todo o resto com 403 `troque_a_senha` até lá |
| `GET /modulos` [ConfigurarModulos] | `{itens: [{grupo, id, nome, texto, padrao, depende, estado, cargos, usuarios, porcentagem, versao, fora}], pedidos: [id], motivos: {id: texto}}`. `fora` é nulo, `plano`, `parado` ou `ainda_nao`. `padrao`: `fixo`, `ligado`, `teste`, `desligado`, `em_breve` |
| `POST /modulos/{id}/pedir` [ConfigurarModulos] | Pede à Silvea um módulo que o plano não leva. 409 `ja_alcanca` |
| `GET /comunicados` | `{itens: [{id, texto}]}`, os recados da Silvea que valem agora |
| `PUT /modulos/{id}` [ConfigurarModulos] `{estado, cargos, usuarios, porcentagem, versao}` | `versao` 0 quando a clínica nunca mexeu. Devolve o item e vale na hora para todos. 409 `fixo`, `em_breve`, `parado`, `fora_do_plano`, ou `depende` se o módulo de que precisa está desligado. 422 `pessoa_desconhecida` |
| `GET /equipe` [GerenciarUsuarios] | `{itens: [{id, nome, email, cargo, permissoes, mais, menos, ativo, tem_pin, fator, versao}]}`. `fator` diz se o segundo fator está ligado |
| `POST /equipe` [GerenciarUsuarios] `{id?, nome, email, cargo, senha}` | 201 item. 409 `email_repetido` ou `id_repetido`, 422 `senha_fraca` (menos de 10 letras ou fácil demais), `email_invalido`, `nome_invalido` |
| `PATCH /equipe/{id}` [GerenciarUsuarios] `{versao, nome?, cargo?, mais?, menos?, ativo?}` | Devolve o item. Ninguém muda o próprio acesso: 409 `proprio_acesso`. Só a Gerência mexe em quem é da Gerência ou pode gerenciar pessoas: 403. Por isso a clínica nunca fica sem gerência. Mudar o acesso encerra as sessões da pessoa e fecha as telas dela na hora; mudar só o nome, não |
| `PUT /eu/pin` `{senha, pin, pin_antigo?}` | 204. PIN de 4 a 6 números. `pin_antigo` leva o certificado digital junto; sem ele o certificado fica travado até a pessoa pôr o arquivo de novo. 422 `senha_errada`, `pin_invalido` ou `pin_errado`, 429 |
| `PUT /eu/senha` `{atual, nova}` | 204. Encerra as outras sessões e esquece os aparelhos confiáveis. 422 `senha_errada`, `senha_fraca` ou `senha_igual`, 429 |
| `POST /eu/conferir` `{pin}` ou `{senha}` | 204. A tela travou e a mesma pessoa voltou: só confere, a sessão é a de antes. 422 `pin_errado`, `sem_pin`, `senha_errada` ou `pedido_invalido` (os dois ou nenhum). 429 `muitas_tentativas`, com a mesma conta de assinar (PIN) e de entrar (senha) |
| `GET /eu/aparelhos` | `{telas: [{id, aparelho: {tipo, nome}, desde, visto_em, esta}], confiaveis: [{id, nome, desde, visto_em, expira_em}]}`. Onde a própria pessoa está dentro agora. Os de confiança se esquecem em `POST /eu/aparelhos/esquecer` |
| `POST /eu/aparelhos/encerrar` `{id?}` | `{encerradas}`. Uma tela da própria pessoa, ou todas menos esta. A tela em que se está sai por `POST /sair` |
| `POST /equipe/{id}/senha` `{pin, senha, motivo}` [GerenciarUsuarios] | 204. Senha provisória para quem esqueceu. A pessoa cai de todas as telas e dos aparelhos de confiança; PIN e segundo fator continuam. 409 `proprio_acesso`; 422 `falta_motivo`, `senha_fraca`, `pin_errado`; 403 quando quem pede não é Gerência e a pessoa manda na equipe |
| `GET /auditoria?cursor&alvo_id&paciente_id&usuario_id&acao` [VerAuditoria] | `{itens: [{id, quando, usuario: {id, nome} ou null, acao, alvo, alvo_id, alvo_nome, paciente: {id, nome} ou null, detalhe}], cursor}`. `alvo_nome` é a coisa ou a pessoa em que se mexeu, nulo quando não há nome. Nome de paciente só para quem tem VerFichaPaciente |
| `GET /auditoria/acoes` [VerAuditoria] | `{itens: [acao]}`, só as que já aconteceram nesta clínica, para o filtro |

### Abertura
Só em `abrir.<base>`, sem sessão. Nos outros endereços `/abertura/*` é 404, e em `abrir` todo o resto da API é 404. Cada rede tem um tanto por hora: 40 começos, 12 convites errados, 240 endereços, 12 clínicas e 4 pedidos. Passou, 429.

| Rota | O que faz |
|---|---|
| `POST /abertura/comeco` `{convite?}` | `{porta, visita, teste_dias, areas: [{id, nome, texto, conselhos}], area, jeito, enigma}`. `porta`: `convite`, `aberta`, `fila` ou `fechada`, que vem sozinha. `enigma` só sem convite: `{sal, bits}`, e a `conta` é o número que faz `sha256("sal:número")` começar com tantos zeros em bits. 422 `convite_nao_vale`, sem dizer por quê |
| `POST /abertura/passo` `{visita, passo, area?}` | 204. De 2 a 5, só para o painel saber onde param |
| `POST /abertura/endereco` `{visita, slug?, nome?, area?}` | `{slug, livre, sugestao, motivo}`. Só diz o que já se descobre abrindo o endereço |
| `POST /abertura/criar` `{visita, area, jeito, nome, slug, pessoa, atende, registro?: {conselho, numero, uf}, email, senha, pin, termos, conta?}` | 201 `{slug, passe}`. Clínica, contrato, gerência, profissional, tipos de atendimento e aceite dos termos numa transação, e o uso do convite junto: dois ao mesmo tempo, um só. 409 `slug_repetido`; 422 `slug_reservado`, `slug_invalido`, `falta_conselho`, `sem_quem_atende`, `email_invalido`, `senha_fraca`, `pin_invalido`, `termos_mudaram`, `visita_vencida`, `falta_a_conta`, `fora_do_convite`; `so_fila` e `porta_fechada` quando a porta mudou no caminho |
| `POST /abertura/pedido` `{visita, nome, telefone, clinica, area, conta?}` | 202. Entra na fila do painel |
| `GET /abertura/termos` | `{versao, partes: [{titulo, texto}]}`. A clínica guarda a versão, a hora e quem aceitou |

`POST /entrar/chegada` `{passe}`, no endereço da clínica nova: 204 e o cookie. O bilhete vale uma vez, por dez minutos, só naquela clínica. 422 `passe_vencido`. `GET /eu` traz `teste: {ate, dias, perto, avisada}` para quem tem ConfigurarModulos numa clínica em teste, senão nulo. `POST /teste/visto` [ConfigurarModulos] 204: a gerência leu o aviso do prazo.

### Instalar no aparelho
`GET /app.webmanifest`, fora de `/api/v1` e sem sessão: o cartão que o navegador lê para instalar. O nome vem da clínica do endereço; em `painel`, abre a plataforma. Endereço sem clínica dá 404.

## Pacientes
| Rota | O que faz |
|---|---|
| `GET /pacientes?busca&cursor` [VerFichaPaciente] | Item curto `{id, nome, nome_social, nascimento, telefone, convenio, convenio_validade, falecido_em}`. Quem morreu vem depois de todos os vivos. Busca pelo começo de qualquer palavra, várias palavras juntas. Também por telefone (com ou sem DDD, ou os 4 últimos) e CPF |
| `GET /pacientes/{id}` [VerFichaPaciente] | Item completo com `cpf`, `email`, `versao` e `proximo` (compromisso ou null) |
| `GET /pacientes/{id}/movimentos?cursor` [VerFichaPaciente] | `{itens: [{tipo: horario, dinheiro ou mensagem, id, quando, titulo, texto, situacao, valor, por}], cursor}`, do mais novo ao mais antigo. Cada pessoa recebe só o que o cargo dela já vê: agenda, financeiro e mensagens. Quem lê prontuário não recebe o horário que já virou atendimento |
| `POST /pacientes` [EditarPaciente] `{id?, nome, ...}` | 201 item completo. 409 `cpf_repetido`, 422 `cpf_invalido` |
| `PATCH /pacientes/{id}` [EditarPaciente] `{versao, ...}` | Só os campos que vierem; `null` limpa. Item completo |
| `GET /pacientes/{id}/papel?modelo` [VerFichaPaciente] | PDF da ficha: `cadastro` (padrão) ou `atendimento`, com as medidas em branco para escrever à mão. Alergia e remédio em uso só saem para quem tem `VerProntuario`, e aí conta como leitura do prontuário. Entra no histórico |
| `GET /pacientes/papel?modelo` [VerFichaPaciente] | As mesmas duas fichas em branco |

## Agenda
`Compromisso`: `{id, paciente: {id, nome}, profissional_id, sala_id, tipo_id, inicio, fim, situacao, encaixe, nota, chegou_em, comecou_em, terminou_em, convenio_id?, equipamento_id?, serie_id?, serie_n?, senha?, atraso_min?, pelo_celular?, marcou_sozinho?, por_video, versao}`. `por_video` é o do horário, ou o do tipo quando ninguém mudou. Os que têm `?` só vêm quando existem. `pelo_celular` diz que foi a própria pessoa quem confirmou ou desmarcou no último passo. `marcou_sozinho` diz que ela marcou pelo link, e não muda mais. `paciente.nome` é o nome social, quando há.
Situação: `marcado`, `confirmado`, `chegou`, `atendimento`, `finalizado`, `faltou`, `cancelado`.

| Rota | O que faz |
|---|---|
| `GET /agenda?de&ate` [VerAgenda] | `de` e `ate` são dias da clínica e os dois entram. Até 42 dias. `{agora, profissionais: [{id, nome, curto, sala_id, usuario_id, tipos: [{id, duracao_min}], expediente: [{dia, de_min, ate_min}]}], salas: [{id, nome}], tipos: [{id, nome, duracao_min, cor, por_video}], equipamentos: [{id, nome}], compromissos: [...], bloqueios: [{id, profissional_id, sala_id, inicio, fim, motivo}]}`. Com `ETag`: guarde e mande em `If-None-Match`, o 304 vem sem corpo. Inclui os cancelados |
| `GET /agenda/papel?de&dias&profissional_id&notas` [VerAgenda] | PDF. `dias` 1 (padrão) é o dia, uma folha por profissional, com os horários livres; de 2 a 7, uma folha deitada por profissional. Sem cancelados. A `nota` do horário só sai com `notas=true`, porque a folha fica no balcão. Telefone e idade só para quem tem `VerFichaPaciente`. 422 `periodo_invalido`. Entra no histórico |
| `POST /agenda/compromissos` [EditarAgenda] `{id?, paciente_id, profissional_id, sala_id?, tipo_id, inicio, duracao_min?, encaixe?, nota?, espera_id?, convenio_id?, equipamento_id?, confirmado?, por_video?, acima_do_teto?}` | 201 compromisso, `confirmado` se a pessoa acabou de dizer sim. 409 `horario_ocupado`, `sala_ocupada`, `equipamento_ocupado`, `bloqueado`. Sem `sala_id` vale a sala do profissional; `null` é sem sala. Encaixe passa por cima de pessoa e sala, nunca de bloqueio. 409 `teto_de_encaixe` quando quem atende já recebeu no dia os encaixes que a gerência definiu; `acima_do_teto: true` passa, e pede GerenciarEquipe. Vale também no `PATCH` |
| `GET /agenda/compromissos/{id}` [VerAgenda] | Compromisso |
| `GET /compromissos/{id}/comprovante?de&papel` [VerAgenda] | PDF. `de`: `agendamento` (padrão) ou `comparecimento`. `papel`: `folha` (padrão) ou `bobina` de 80 mm. 409 `horario_cancelado`, e `sem_chegada` no comparecimento de quem não chegou. CPF e nascimento só saem para quem tem `VerFichaPaciente`. Entra no histórico |
| `PATCH /agenda/compromissos/{id}` [EditarAgenda] `{versao, inicio?, duracao_min?, profissional_id?, sala_id?, encaixe?, nota?, tipo_id?, convenio_id?, equipamento_id?, por_video?, acima_do_teto?}` | Mudar de lugar, de tipo ou de convênio. Trocar o tipo não muda o tempo reservado. Quem já confirmou ou chegou e muda de dia volta a `marcado`: a confirmação era daquele dia, e a clínica pergunta de novo. Outra hora do mesmo dia não muda nada. Mesmos 409 de marcar, e `passo_invalido` se já começou. Trocou de profissional sem dizer a sala, vai para a sala dele |
| `POST /agenda/compromissos/{id}/situacao` [MovimentarFila ou EditarAgenda] `{versao, para, motivo?, motivo_id?}` | 409 `passo_invalido`. Cancelar pede `EditarAgenda` e `motivo` ou `motivo_id`; reabrir cancelado pede `EditarAgenda`. `finalizado` volta para `atendimento` enquanto não houver evolução encerrada: 409 `tem_evolucao`. Com o módulo `painel_chamada`, chegar dá a `senha` do dia. Cancelar, dar falta, reabrir e voltar a chegada trazem também `fica: [frases]` quando há dinheiro desta visita no caixa ou devolvido. As frases são as da prévia de desfazer; sem acesso a dinheiro, vêm sem o valor |
| `POST /agenda/compromissos/{id}/retorno` [EditarAgenda ou EditarProntuario] `{versao, em?, dispensa?}` | Até quando voltar, ou por que não precisa. O prazo nasce sozinho ao finalizar, se o tipo tem `retorno_dias` |
| `GET /agenda/retornos?profissional_id&cursor` [VerAgenda] [módulo `retorno_no_prazo`] | Quem precisa voltar e não marcou: `{itens: [{id, paciente, telefone, profissional_id, tipo_id, atendido_em, retorno_em, atrasado_dias, versao}], cursor}` |
| `POST /agenda/trocar` [EditarAgenda] `{a: {id, versao}, b: {id, versao}}` | `{itens: [2]}`. Um no lugar do outro, cada um com a própria duração. Quem já confirmou ou chegou e vai para outro dia volta a `marcado`. Vale também ao mudar uma série |
| `GET /agenda/encaixe?profissional_id&tipo_id&inicio&duracao_min&sem` [VerAgenda] [módulo `encaixe_certo`] | `{duracao_min, espera_min, maior_atraso_min, atrasados: [{id, paciente, inicio, atraso_min}], melhores: [{inicio, atraso_min, espera_min}], teto, encaixes}`. `sem` é o horário que vai mudar de lugar e não conta. `teto` é o limite do dia, nulo sem limite, e `encaixes` quantos já há. `espera_min` é de quem entra; `melhores` traz até 3 pontos do dia |
| `POST /agenda/series/ver` [EditarAgenda] `{profissional_id, tipo_id, inicio, cada_dias, vezes, duracao_min?, sala_id?, equipamento_id?, inicios?, a_partir?}` | Confere sem gravar: `{itens: [{inicio, livre, por_que: ocupado, bloqueado, fora_do_horario ou null, motivo, perto: [vagas]}]}`. `inicios` (de 1 a 60) no lugar de `inicio`, `cada_dias` e `vezes` confere datas escolhidas uma a uma. `a_partir` é um horário da série que vai mudar: ele e os seguintes não contam como ocupado. `motivo` é o texto do bloqueio, como o nome do feriado |
| `POST /agenda/series` [EditarAgenda] `{id?, nome?, paciente_id, profissional_id, sala_id?, tipo_id, convenio_id?, equipamento_id?, duracao_min?, nota?, espera_id?, por_video?, inicios: [de 2 a 60]}` | 201 `{id, itens}`. Ou entram todos, ou nenhum |
| `GET /agenda/series/{id}` [VerAgenda], `PATCH` [EditarAgenda] `{a_partir, versao, inicio?, duracao_min?, profissional_id?, sala_id?, tipo_id?, trocas?: [{id, inicio}]}` | Muda este e os seguintes que ainda não aconteceram, guardando a distância entre eles. `trocas` dá outra hora a alguns, um por um. Para mudar um só, use o `PATCH` do compromisso |
| `POST /agenda/series/{id}/cancelar` [EditarAgenda] `{a_partir?, motivo?, motivo_id?}` | Os que ainda não aconteceram |
| `GET /agenda/catalogo` [VerAgenda] | `{salas, equipamentos, motivos, tipos}` com tudo, também o que saiu de uso. Cada tipo traz `profissionais: [{id, duracao_min, preco}]` e `por_video`, verdadeiro quando ninguém precisa ir à clínica |
| `PUT /agenda/salas/{id}`, `/equipamentos/{id}` `{versao, nome, ordem?, ativo?}`, `/motivos/{id}` `{versao, uso: cancelamento ou falta, nome, ordem?, ativo?}`, `/tipos/{id}` `{versao, nome, duracao_min, cor?, preparo?, preco?, retorno_dias?, online?, por_video?, ordem?, ativo?, profissionais?}` [GerenciarEquipe] | `versao` 0 cria. Sem `por_video`, o tipo novo é na clínica e o que já existe fica como está. 409 `nome_repetido` em motivo. Preço e duração do profissional ganham dos do tipo |
| `GET /agenda/vagas?profissional_id&tipo_id&de&dias` [VerAgenda] | `{itens: [{profissional_id, sala_id, inicio, fim}]}`, no máximo 60. Dentro do horário da clínica. Sem `profissional_id`, todos que fazem o tipo. `dias` até 42, padrão 7 |
| `GET /agenda/espera` [VerAgenda] | `{itens: [{id, paciente: {id, nome}, profissional_id, tipo_id, preferencia, dias, periodos, aviso_min, criado_em, versao}], cursor}`, quem espera há mais tempo primeiro |
| `POST /agenda/espera` [EditarAgenda], `DELETE /agenda/espera/{id}` | `{id?, paciente_id, profissional_id?, tipo_id, preferencia?, dias?: [0 a 6], periodos?: [manha, tarde, noite], aviso_min?}`: 201 item. `aviso_min` é com quanto aviso a pessoa consegue vir. Nulo é sem preferência. 422 `quando_invalido`. Sair: 204 |
| `PATCH /agenda/espera/{id}` [EditarAgenda] `{versao, profissional_id?, preferencia?, dias?, periodos?, aviso_min?}` | Vai tudo junto: o que não veio fica sem preferência. O lugar na lista não muda |
| `GET /agenda/quem/{paciente_id}` [VerAgenda] | Com quem se está falando, antes de marcar: `{proximos: [{id, inicio, profissional_id, tipo_id, situacao, serie_id?}], faltas_ano, desmarcou_ano, veio_ano, ultima_visita, ultima_com, aceita_mensagem, telefone}`. `desmarcou_ano` conta só o que foi em cima da hora, menos de um dia antes. `telefone` só para quem tem `VerFichaPaciente`. Nada aqui impede de marcar |
| `GET /agenda/confirmacoes?de&ate` [VerAgenda] | A fila do que falta confirmar, até 15 dias: `{limite_hora, itens: [{compromisso_id, paciente, profissional_id, tipo_id, inicio, versao, por_video, telefone?, aceita_mensagem, quantos, ultimo: {id, por, quando, quem, resposta} ou null, ate, passou}]}`. Junta o que a equipe pediu com as mensagens de assunto `confirmacao` já aprovadas ou enviadas; sem `quem`, foi a rotina. `ate` é a hora do ajuste `confirma_ate` no dia de trabalho anterior. Pedido feito para outra hora do mesmo compromisso não conta |
| `POST /agenda/compromissos/{id}/pedido` [MovimentarFila ou EditarAgenda] `{id?, por: mensagem, ligacao ou pessoalmente, resposta?: nao_atendeu ou vai_ver}` | 201 `{id}`. Guarda quem pediu, quando e por onde. Não manda nada. 409 `paciente_nao_quer` se a pessoa recusou mensagem, `passo_invalido` se o horário já não espera o sim |
| `GET /agenda/abertas` [VerAgenda] | As vagas que ninguém preencheu: `{itens: [{id, profissional_id, sala_id, inicio, fim, de: {compromisso_id, paciente_id, nome, tipo_id, desmarcou}, dono: {id, nome} ou null, situacao, criada_em, versao, chamados: [{id, paciente, espera_id, por, quem, chamado_em, responder_ate, resposta, versao}]}]}`. Nasce no banco quando alguém desmarca ou muda de lugar um horário dos próximos 8 dias, por qualquer caminho. Some quando alguém entra no lugar, o horário é fechado ou a hora passa |
| `POST /agenda/abertas/{id}` [EditarAgenda] `{versao, faz: pega, solta ou fecha, motivo?}` | A vaga. `pega` põe quem pediu como dono, `fecha` tira da lista e deixa o horário livre. 409 `versao_antiga` se a colega pegou antes |
| `POST /agenda/abertas/{id}/chamados` [EditarAgenda] `{id?, paciente_id, espera_id?, por: mensagem ou ligacao, minutos}` | 201 vaga. `minutos`, de 5 a 2880, é o prazo da resposta, e nunca passa da hora da vaga. Quem chama primeiro vira dono. 409 `ja_chamado`, `vaga_preenchida`, `paciente_nao_quer` |
| `PATCH /agenda/chamados/{id}` [EditarAgenda] `{versao, resposta: quer ou recusou}` | A vaga. Quem quer ainda precisa ser marcado, pela rota de marcar |
| `GET /agenda/vazamento?de&ate&profissional_id` [VerIndicadores ou EditarAgenda] | Onde a agenda vaza, até 92 dias, só o que já passou: `{de, ate, dias, hora_vale, celulas: [{dia, hora, conta: {aberto_min, usado_min, vazio_min, falta_min, desmarcou_min, faltas, desmarcados, vieram, atrasados, atraso_min}, valor?: {falta, desmarcou, vazio}}]}`. `dia` 0 é domingo. Desmarcou é menos de um dia antes; atraso, de 10 minutos para cima. O tempo que outra pessoa preencheu não conta como perdido. `valor` e `hora_vale` só com `VerFinanceiro`: o vazio vale o que a hora atendida rendeu no período |
| `POST /agenda/bloqueios` [EditarAgenda], `DELETE /agenda/bloqueios/{id}` | `{id?, profissional_id?, sala_id?, inicio, fim, motivo, manter?}`: 201 bloqueio. Sem pessoa e sem sala, fecha a clínica. 409 `tem_compromisso` se já há gente marcada; `manter: true` bloqueia e deixa como está. Tirar: 204 |
| `GET /ao-vivo` [VerAgenda] | `text/event-stream`. Eventos: `compromisso` (o compromisso inteiro), `espera` `{id}`, `atendimento` `{id, versao}`, `modulos` `{}`, `comunicado` `{}`, `ajuda` `{}`, `recarregue` `{}` e `mudou` `{tipo, id, versao}` para `aplicacao`, `autorizacao`, `avaliacao`, `aviso`, `caixa`, `confirmacao`, `convenio`, `documento`, `empresa`, `estoque`, `grupo`, `infusao`, `internacao`, `mensagem`, `meta`, `mural`, `nota`, `opiniao`, `orcamento`, `para_casa`, `plano_alimentar`, `procedimento`, `producao`, `recado`, `recibo`, `recordatorio`, `repasse`, `tarefa`, `tratamento`, `tutor`, `vacina`, `vaga` e `vigilancia`: a tela que mostra aquilo busca de novo. Sinal de vida a cada 20 s. Ignore `compromisso` com `versao` menor ou igual à da tela. Quem volta depois de cair recebe `recarregue` |

## Clínico
`Marca`: `{id, regiao, lado, tipo, forca, desde, nota}` e o que mais o corpo em 3D precisar, como `ponto: [x, y, z]`: o servidor guarda como veio. Até 200 marcas. `marcas` e `exame` têm até 100 KB cada; `texto`, até 50 mil letras.

`Item de receita`: `{medicamento_id?, nome, unidade, tipo?, dose, vezes, se_precisar, dias, continuo, instrucao, quantidade}`. No rascunho pode faltar `dose`, `vezes`, `dias` e `quantidade`, mas o que vier tem de caber na faixa: dose até 1000, 1 a 24 vezes por dia, 1 a 365 dias, quantidade de 1 a 2000. Para assinar, cada item diz quanto, quando (`vezes` ou `se_precisar: true`), até quando (`dias` ou `continuo: true`) e a quantidade. Escrito à mão não leva `medicamento_id`. A resposta traz também `folha`: `simples`, `antibiotico` ou `controlado`, o mais cuidadoso entre o que a pessoa disse e o que o catálogo diz. Quantas vias e qual validade cada folha tem ainda depende de conferência.

`Aviso`: `{id, item, tipo, texto, certeza, trava}`. `item` é a posição na lista, `tipo` é `alergia` ou `repetido`, `certeza` é `alta` ou `media`. O `id` não muda enquanto o remédio e o motivo forem os mesmos. `trava` é verdadeiro em alergia registrada com certeza alta: só assina com justificativa escrita. Os outros pedem ciência. O módulo `alergia_interacao` desligado tira só os de `repetido`; o de alergia aparece e trava sempre. Na receita assinada, cada aviso leva a `justificativa` que a pessoa escreveu.

| Rota | O que faz |
|---|---|
| `POST /atendimentos` [EditarProntuario] `{id?, compromisso_id}` ou `{id?, paciente_id}` | 201 se abriu, 200 se já existia. Mesmo corpo do `GET`. Só quem atende. Põe o compromisso em `atendimento`. 409 `nao_abre` (cancelado, faltou ou já finalizado) ou `outro_profissional`. Por paciente, devolve o aberto que a pessoa já tem com ele: confira `comecou_em` |
| `GET /atendimentos/{id}` [VerProntuario] | `{id, situacao, paciente: {id, nome, nome_social, nascimento, convenio}, alergias: [...], alergia_perguntada: {em, por} \| null, profissional: {id, nome}, compromisso_id, texto, marcas, exame, comecou_em, encerrado_em, resumo_hash, adendos: [{id, texto, autor, criado_em}], receitas: [{id, situacao, itens}], versao}` |
| `PUT /atendimentos/{id}/rascunho` [EditarProntuario] `{versao, texto?, marcas?, exame?}` | `{versao}`. Mande só a parte que mudou, inteira. Só o dono. 409 `versao_antiga` ou `encerrado`, e nada é sobrescrito. Repetir o mesmo envio depois de uma queda de rede devolve a versão já gravada. Não entra no histórico nem vira evento |
| `POST /atendimentos/{id}/encerrar` [EditarProntuario] `{versao, pin}` | `{versao, encerrado_em, resumo_hash}`. Só o dono. Fecha, guarda o resumo SHA-256 e finaliza o compromisso. 422 `pin_errado`, `falta_evolucao`; 409 `encerrado` |
| `GET /atendimentos/{id}/mover?paciente_id` [EditarProntuario] | Levar o rascunho para a pessoa certa: `{pode, por_que_nao, versao, volta: [frases]}` |
| `POST /atendimentos/{id}/mover` [EditarProntuario] `{versao, paciente_id, motivo}` | `{versao, paciente_id, compromisso_id, feito}`. Só antes de encerrar. 409 `encerrado`, `mesmo_paciente`, `tem_assinado`, `ja_aberto` |
| `POST /atendimentos/{id}/engano` [EditarProntuario] `{versao, pin, motivo}` | Evolução encerrada no paciente errado. Continua legível em `GET /atendimentos/{id}`, com `enganado_em` e `enganado_motivo`, e sai da linha: `GET /pacientes/{id}/linha?enganos=true` traz só essas. 409 `aberto`, `ja_marcado` |
| `POST /atendimentos/{id}/adendos` [EditarProntuario] `{id?, texto, pin}` | 201 `{id, texto, autor, criado_em}`. Só em atendimento encerrado: 409 `aberto` |
| `GET /atendimentos/{id}/papel` [VerProntuario] | PDF da evolução por partes, com o que foi marcado no corpo e os adendos. Aberto sai com "rascunho" atravessado. Entra no histórico de leitura |
| `GET /pacientes/{id}/linha?cursor` [VerProntuario] | Linha do tempo, 30 por vez: `{itens: [{tipo: "atendimento", "receita" ou "prescricao", id, quando, profissional, resumo, situacao}], cursor}`. `profissional` é o nome |
| `GET /pacientes/{id}/alergias`, `POST` `{id?, substancia, reacao?, gravidade?}`, `POST .../alergias/{id}/retirar` `{motivo}`, `POST .../alergias/nenhuma` | Ler [VerProntuario] `{itens: [{id, substancia, reacao, gravidade, registrada_em}], perguntada: {em, por} \| null}`, mudar [EditarProntuario]: 201 o item, 204. `nenhuma` guarda que alguém perguntou e a pessoa não tem; some quando uma alergia é registrada, e com alergia na ficha responde `tem_alergia`. 409 `alergia_repetida`. `gravidade`: `leve`, `moderada`, `grave`, `desconhecida` |
| `GET /frases`, `PUT /frases/{atalho}` `{texto}`, `DELETE /frases/{atalho}` [EditarProntuario] | `{itens: [{atalho, texto, minha}]}`. As da pessoa ganham das da clínica. Gravar e apagar mexem só nas da pessoa: 204 |
| `GET /medicamentos?busca` [Prescrever] | Até 20: `{itens: [{id, nome, unidade, tipo}]}`. Começo de qualquer palavra, sem ligar para acento |
| `POST /receitas` [Prescrever] `{id?, paciente_id, atendimento_id?, itens}` | 201 receita com `avisos`. 409 `nao_receita` na profissão que não receita. Na psicologia sai com `cuidado: true`: o item é `{nome, instrucao, vezes?, se_precisar?, dias?, continuo?}`, sem dose, e 422 `remedio_na_prescricao` quando ele receita remédio |
| `GET /receitas?situacao&cursor` [VerProntuario] | `{itens: [{id, paciente_id, paciente, situacao, remedios: [nome], criada_em, assinada_em}], cursor}`. Só as de quem pede, da mais nova à mais antiga. 403 para quem não atende |
| `GET /receitas/costumo` [Prescrever] | `{itens: [{item, vezes}]}`: até seis remédios que esta pessoa mais assina do mesmo jeito, das últimas duzentas receitas dela. Sem paciente. `item` tem a forma de um item da receita |
| `GET /receitas/{id}` [VerProntuario] | `{id, paciente: {id, nome, nome_social, nascimento}, profissional: {id, nome, conselho}, atendimento_id, situacao, itens, avisos, criada_em, assinada_em, resumo_hash, cancelada_em, cancelada_motivo, versao}`. Rascunho recalcula os avisos; assinada mostra os que foram vistos |
| `PUT /receitas/{id}` [Prescrever] `{versao, itens}` | Receita com `avisos`. O rascunho grava com qualquer aviso. 409 `assinada` |
| `DELETE /receitas/{id}` [Prescrever] | 204. Só rascunho, e só de quem escreveu. 409 `assinada`. O histórico guarda que houve |
| `POST /receitas/{id}/assinar` [Prescrever] `{versao, pin, cientes: [{id, justificativa?}]}` | Receita. Só quem prescreveu. Os avisos são refeitos na hora: alergia registrada depois do rascunho também vale. 409 `aviso_sem_ciencia` com aviso não visto, 409 `falta_justificativa` com aviso que trava e menos de 10 letras escritas, 422 `receita_vazia`, `falta_como_tomar` (na de cuidado, `falta_como_fazer`) ou `falta_talonario`. Gera e guarda um PDF por folha, assinado com o certificado se houver; `aviso_certificado` na resposta (`certificado_vencido` ou `certificado_travado`) diz por que saiu para assinar à mão |
| `GET /receitas/{id}/papel?folha=0` [VerProntuario] | PDF da folha: a guardada, ou como sairia, com "rascunho" atravessado. Entra no histórico de leitura. 409 `de_talonario` na folha de notificação, 409 `cancelada` |
| `POST /receitas/{id}/cancelar` [Prescrever] `{versao, pin, motivo}` | Receita. Só quem prescreveu, e só a assinada. Fica no histórico como cancelada |

A receita traz `folhas`: `[{tipo, itens, vias, validade, farmacia, papel}]`, uma por papel que a farmácia pede. `tipo` é `simples`, `antimicrobiano`, `retida` (GLP-1), `controle_especial` (no máximo três itens por folha) ou `notificacao`; `itens` são posições na lista; `vias` e `validade` só vêm no rascunho; `papel` é o que saiu. `farmacia` é `{eletronica, ate, texto}`: o que a farmácia aceita assinando hoje ou, na assinada, no dia em que foi. `ate` é o último dia de assinar para valer pelo celular. Item com `lista` da Portaria 344 fora de C1 e C5 é de notificação: sai no talonário oficial, à mão, e o item leva `talonario` com o número (até 40 letras).

**O que muda em 04/03/2027.** Antibiótico, GLP-1 e controle especial assinados até 03/03/2027 valem pelo celular com o certificado, até o fim da validade. Do dia 4 em diante a farmácia só os aceita pelo celular com o número do SNCR, que a Silvea ainda não recebe: o servidor tira essas folhas em papel, em duas vias, com a linha para a caneta, mesmo para quem tem certificado. As outras folhas da mesma receita seguem assinadas. Quem força uma via só no ajuste recebe duas nesse caso. A regra e as fontes moram em `clinico/src/farmacia.rs`, e o dia em `nucleo/src/prazos.rs`. Talonário continua só à mão. Em `POST /assinar-lote`, o item traz `em_papel: true` quando alguma folha ainda pede caneta. No link do paciente, `receita.no_papel` diz que há folha que não está no PDF. Na veterinária a mesma data vale para remédio de gente; produto veterinário controlado segue o Ministério da Agricultura e não sai daqui.

## Consulta por vídeo (`servidor/crates/video`)
Módulo `telemedicina`, desligado por padrão, para medicina, odontologia, nutrição, veterinária, psicologia, fisioterapia, fonoaudiologia e terapia ocupacional. Estética e podologia ficam de fora: não achamos regra própria do conselho. Imagem e som vão de aparelho a aparelho por WebRTC, cifrados, e nunca passam pelo servidor, que só leva os recados com que um acha o outro. Nada é gravado.

O jeito é do tipo de atendimento (`por_video` em `/catalogo/tipos`), e um horário pode fugir dele: `por_video` em `POST` e `PATCH /agenda/compromissos`. Todo `Compromisso` traz `por_video`.

`Sala`: `{id, paciente_aqui, equipe_aqui, aceito_em, lugar, comecou_em, encerrado_em, encerrado_como: "equipe" \| "atendimento" \| "tempo", fotos, versao}`. `fotos` é quantas o paciente deixou guardar. "Aqui" é quem deu sinal nos últimos 40 segundos.

A sala abre 30 minutos antes do horário e fecha 2 horas depois do fim, a não ser que o atendimento esteja aberto. Entrar devolve um `passe`: vale o último de cada lado, e quem entrou antes sai com `outro_aparelho`. Assim nunca há terceira pessoa. O servidor guarda só o resumo do passe.

| Rota | O que faz |
|---|---|
| `GET /videos` [VerAgenda] | Os horários por vídeo de hoje: `{itens: [{compromisso_id, aceitou, comecou, na_sala, acabou}]}` |
| `GET /atendimentos/{id}/video` [VerProntuario] | `{cabe, por_video, minha, janela: "cedo" \| "aberta" \| "passou" \| "fechada", abre_em, sala, conversas, falta_presencial, rele, telefone, tutor, profissional, conselho, area, ato}`. `tutor` é quem aparece no vídeo quando o paciente é um animal. `conversas` são as que começaram, com o termo lido, e continuam legíveis com o módulo desligado |
| `POST /atendimentos/{id}/video` [EditarProntuario] `{excecao?}` | 201 abriu, 200 voltou: `{sala, passe, depois, caminhos}`. Só quem atende, com o atendimento aberto e vindo de um horário. `caminhos` vai direto em `iceServers`, com senha de 4 horas, ou vazio sem relé. 409 `ainda_nao`, `passou`, `encerrado`, `sem_horario`, `nao_cabe`; na veterinária, 409 `falta_presencial` sem consulta presencial registrada antes, e então `excecao` diz o motivo, que fica no prontuário |
| `POST /videos/{id}/sinais` [EditarProntuario] `{passe, sinais: [{}]}` | 204. Até 40 por vez e 64 KB cada, 240 pedidos por minuto. 409 `outro_aparelho`, `encerrado` |
| `POST /videos/{id}/ouvir` [EditarProntuario] `{passe, depois, versao}` | `{sala, sinais, depois}`, na hora se há novidade ou em até 15 segundos. `{fora: true}` se a sala acabou no meio da espera |
| `POST /videos/{id}/comecou` [EditarProntuario] `{passe}` | `Sala`. A tela chama quando recebe imagem ou som do outro lado. Só a primeira vez conta. 409 `sem_paciente` |
| `POST /videos/{id}/encerrar` [EditarProntuario] `{}` | `Sala`. Só quem atende. Não encerra o atendimento. Encerrar o atendimento, terminar, cancelar ou marcar falta no horário fecha a sala junto |

**No celular do paciente**, com o link da chegada ou da pré-consulta e a mesma conferência de quem é:

| Rota | O que faz |
|---|---|
| `POST /p/video` | `{ligado: false}` quando não é por vídeo. Senão `{ligado, janela, abre_em, termo: {pontos: [{titulo, texto}], resumo}, sala, rele, profissional, conselho, area, ato}` |
| `POST /p/video/entrar` `{termo, aceito, lugar}` | `{sala, passe, depois, caminhos}`. `termo` é o resumo do texto que estava na tela: 409 `termo_mudou` se ele mudou. `lugar` é a cidade e o bairro de agora. 409 `chegue_antes`, `encerrado`; depois de encerrada, só quem atende reabre |
| `POST /p/video/sinais`, `/ouvir` | Como os da equipe. O número da sala não vai nem vem: é a do link |
| `POST /p/video/foto` `{passe, id}` | `Sala`. O sim a uma foto, com o número que o arquivo vai ter na ficha. Até 20 por conversa |
| `POST /p/video/sair` `{passe}` | 204. A sala continua aberta para ele voltar |

No canal ao vivo da equipe chega `{tipo: "video", id, versao}` quando a sala muda. O PDF do atendimento ganha a parte Por vídeo, com começo, fim, a hora do aceite e onde a pessoa disse estar.

## Papel e assinatura digital (`servidor/crates/assinatura`)

`papel` é `{id, tipo, titulo, ordem, digital, codigo, emitido_em, cancelado_em}`. O arquivo guardado não muda. Cancelar receita, documento ou folha de infusão marca o papel, e a página do QR passa a dizer.

| Rota | Resposta |
|---|---|
| `GET /papeis/{id}` [VerDocumentos, e VerProntuario se for clínico] | O PDF que saiu, `Cache-Control: private, no-store`. O clínico entra no histórico de leitura |
| `GET /eu/certificado` | `{ligada, certificado}`. `certificado` é null ou `{id, titular, documento (mascarado), emissor, serie, vale_de, vale_ate, posto_em, situacao, versao}`, com `situacao` `pronto`, `vencido` ou `travado` |
| `POST /eu/certificado` `{arquivo (base64), senha}` | Prévia: titular, documento, emissor, validade e `avisos` (`nome_diferente`, `cnpj_diferente`, `vence_logo`, `servidor_de_teste`). Nada é guardado. 422 `senha_do_arquivo`, `certificado_invalido`, `certificado_vencido`, `fora_da_icp`, `certificado_de_empresa`, `certificado_de_pessoa` ou `outra_pessoa`; 409 `assinatura_desligada` |
| `POST /eu/certificado/confirmar` `{arquivo, senha, pin}` | 201, igual ao `GET`. Troca o que houver. A senha do arquivo não fica guardada |
| `DELETE /eu/certificado` `{pin}` | 204. A chave é apagada, a lembrança de quem assinou fica |
| `GET, POST, DELETE /clinica/certificado`, `POST /clinica/certificado/confirmar` [ConfigurarFaturamento] | O da empresa, só para nota fiscal. Não assina papel de ninguém |
| `GET /para-assinar` [Prescrever] | O que esta pessoa começou e não assinou, do mais antigo, até 30: `{itens: [{tipo, id, versao, titulo, dentro, quando, paciente: {id, nome}}]}` |
| `POST /assinar-lote` [Prescrever] `{pin, itens: [{tipo, id, versao, cientes?, cid_autorizado?}]}` | De 1 a 30, `tipo` `receita`, `infusao` ou `documento`. `{digital, aviso_certificado, itens: [{tipo, id, assinado, erro?: {codigo, mensagem}}]}`: um que falha não segura os outros |
| `GET /c/{codigo}`, sem sessão | `{documento, vale, emissor, emitido_em, cancelado_em, assinado_por}`. `documento` é só a família do papel. Nunca o conteúdo nem de quem é. 404 se não for desta clínica |
| `POST /c/{codigo}` `{segredo}`, sem sessão | Com o código secreto do papel: também `titulo`, `paciente` e `sha256`. 422 `segredo_errado`, 429 depois de dez erros em dez minutos |

Fora de `/api/v1`, no endereço da clínica: a página `/c/{codigo}` que o QR abre, `/c/{codigo}/arquivo?_secretCode=` com o PDF, e `/c/{codigo}?_format=application/validador-iti+json&_secretCode=`, que o validador do ITI chama (401 com segredo errado, 404 se não existe, se foi cancelado ou se não tem assinatura digital).

A função só liga com `SILVEA_COFRE` no servidor. Sem ela, `ligada` é false e todo papel sai para assinar à mão.

Alergia que o paciente informou pelo celular e ninguém conferiu também aparece em `avisos`, com certeza `media` e sem travar.

Assinar aqui é registro interno com PIN. A receita impressa leva assinatura de próprio punho até entrar a assinatura digital com certificado ICP-Brasil.
