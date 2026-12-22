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
| `GET /ligacoes` | `{itens: [{id, nome, texto, grupo, estado: ligada | desligada | com_problema | espera_contrato, saude: {certas, erradas, ultima_em, ultimo_erro}, precisa: [{campo, nome, ajuda, segredo}], final, versao}]}`. Grupos: `mensagens`, `dinheiro`, `agenda`, `site`, `automacao`, `dados` |
| `PUT /ligacoes/{id}` `{versao, campos, pin}` | Liga ou troca. Segredo em branco mantém o de antes |
| `POST /ligacoes/{id}/testar` | `{certo, texto, passos: [{nome, certo, texto}]}` |
| `POST /ligacoes/{id}/desligar` `{versao}` | Apaga o segredo |
| `GET /ligacoes/registro?ligacao&situacao&cursor` | `{itens: [{id, quando, ligacao, sentido: saiu | entrou, o_que, situacao: certa | errada | espera, status, ms, tentativa, erro, proxima_em}], cursor}`, 30 dias |

Do começo: `chaves`, `avisos`, `calendario`, `botao_no_site`, `whatsapp_oficial` (Cloud API da Meta), `asaas` (cobrança com Pix e aviso de pago), `automacao` (receitas para n8n, Make e Zapier, que usam chaves e avisos). `espera_contrato`: `tiss`, `laboratorio`.

## Chaves
`GET`, `POST /ligacoes/chaves` `{id?, nome, alcance: [..], dias, pin}`, `DELETE /ligacoes/chaves/{id}` `{motivo}`. A chave (`slc_...`) aparece uma vez. `alcance`: `agenda.ler`, `agenda.marcar`, `pacientes.ler`, `pacientes.gravar`, `contatos.gravar`, `dinheiro.ler`, `opinioes.ler`. Item: `{id, nome, comeco, alcance, quem, criada_em, expira_em, usada_em, usos_hoje, cortada_em, versao}`.

## API aberta
`/api/v1/aberta/...`, no endereço da clínica, com `Authorization: Bearer slc_...`. Sem cookie e sem `x-silvea`. Toda escrita aceita `Idempotency-Key`. 60 por minuto por chave, e o teto do dia vem do plano: 429 `teto_do_dia`. Toda resposta leva `x-restam-hoje`. Leitura de paciente entra no histórico com o nome da chave.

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

## Avisos (webhooks)
`GET`, `POST /ligacoes/avisos` `{id?, nome, endereco, eventos: [..], leva_contato, pin}`, `PATCH`, `DELETE /ligacoes/avisos/{id}`, `POST /ligacoes/avisos/{id}/testar`, `POST /ligacoes/avisos/{id}/segredo` `{pin}` (troca, e o antigo vale por 24 horas), `GET /ligacoes/avisos/{id}/entregas?cursor`, `POST /ligacoes/entregas/{id}/reenviar`. O segredo (`whsec_...`) aparece uma vez.

Eventos: `horario.marcado`, `horario.mudou`, `horario.confirmado`, `horario.desmarcado`, `paciente.chegou`, `atendimento.encerrado`, `paciente.criado`, `pagamento.recebido`, `pagamento.devolvido`, `contato.criado`, `opiniao.recebida`, `documento.emitido`.

Assinatura no padrão Standard Webhooks: `webhook-id`, `webhook-timestamp`, `webhook-signature: v1,<base64>`, HMAC-SHA256 de `id.timestamp.corpo`. O id é o mesmo em toda tentativa, e a hora é a da tentativa. Corpo: `{type, timestamp, data}`. Espera 10 s pela resposta. Falhou: tenta em 5 s, 5 min, 30 min, 2 h, 5 h, 10 h e 24 h. Cinco dias só com falha: desliga e avisa a gerência. A fila grava na mesma transação da mudança, e um servidor só, o que pegar a vez, entrega.

## Calendário
`GET`, `POST /ligacoes/calendarios` `{profissional_id ou null, mostra: ocupado | iniciais}`, `DELETE`. Devolve um endereço `/calendario/{segredo}.ics` para Google, Apple e Outlook. Nunca leva nome inteiro nem motivo.

## Botão no site
`GET /ligacoes/botao` devolve o trecho para colar: um arquivo nosso, sem rastreio, que abre o agendamento pelo link. Depende de `agendamento_online`.

## O que chega
`POST /chega/{ligacao}/{segredo}`: confirmação de quem está do outro lado (WhatsApp, Asaas). Confere a assinatura ou o segredo, responde 200 na hora, grava e trata depois, uma vez por id do evento.
- **Asaas:** pagamento recebido **propõe** a baixa no caixa, com o lançamento já achado. Quem confirma é gente, a não ser que a clínica ligue `baixa_sozinha`, com PIN.
- **WhatsApp:** entregue, lida, falhou, e a resposta da pessoa vai para a caixa de entrada. "Confirmo" ou "Não vou" vira sugestão na agenda.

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

## Pedir ajuda
`GET`, `POST /ajuda` `{id?, assunto, texto, tela?, codigo?}`, `GET /ajuda/{id}`, `POST /ajuda/{id}/mensagens` `{texto}`, `POST /ajuda/{id}/resolvido` `{nota?: 1 a 5}`. A tela avisa: não escreva nome de paciente. O servidor passa o texto por `diario::limpa` de CPF, telefone e e-mail. Quem abriu e a gerência veem.

# Painel da Silvea: o que soma
Tudo em `/plataforma/...`, com os papéis de `API-GESTAO.md`. Banco na `0074_empresa.sql`.

## Financeiro
| Rota | O que faz |
|---|---|
| `GET /plataforma/financeiro?meses=12` | `{hoje: {recorrente, clinicas, media, a_receber, atrasado}, meses: [{mes, comeco, nova, voltou, cresceu, encolheu, perdida, fim, recebido, gasto, clinicas}], retencao: {liquida, bruta, clinicas}, planos: [{plano, clinicas, valor}], atraso: [{faixa: 1a7 | 8a30 | 31a60 | mais, clinicas, valor}], previsao: [{mes, certo, provavel, conta: "como foi calculado"}], turmas: [{mes, entraram, ficaram: [n]}]}`. Recorrente é a soma do que cada clínica ativa paga por mês |
| `GET /plataforma/financeiro/movimentos?mes&tipo&cursor` | De onde veio cada número: `{quando, clinica, tipo, de, para, motivo}` |
| `GET`, `POST /plataforma/gastos` `{id?, nome, valor, mes, todo_mes, tipo: servidor | ferramenta | gente | imposto | venda | outro}`, `PATCH`, `DELETE` | [financeiro] |
| `POST /plataforma/clinicas/{id}/desconto` `{versao, valor, ate, motivo}`, `DELETE` | [financeiro]. Acaba sozinho no dia |
| `POST /plataforma/cobranca/{clinica}/{mes}/gerar` | [financeiro]. Cria a cobrança com Pix no Asaas da Silvea. Pessoa toca, nunca sozinho. 409 `sem_provedor` |

A tabela `plataforma_receita` guarda cada mudança (entrou, mudou de valor, suspendeu, voltou, saiu) por gatilho em `contratos`: a conta de um mês passado não muda.

## Implantação e chamados
| Rota | O que faz |
|---|---|
| `GET /plataforma/implantacao` | `{etapas: [{id, nome}], itens: [{clinica, etapa, desde, dias, quem, feito: {area, equipe, pacientes, agenda, primeiro_atendimento, primeiro_recebimento}, trava}]}`. `feito` vem do uso, sem abrir dado. `trava` diz o que está parado há mais tempo |
| `PATCH /plataforma/implantacao/{clinica}` `{versao, etapa?, quem?}` | [atendimento] |
| `GET /plataforma/chamados?situacao&quem&busca&cursor`, `GET /plataforma/chamados/{id}` | `Chamado`: `{id, n, clinica, quem, assunto, situacao: novo | andando | espera_clinica | resolvido, prioridade: normal | alta | parou, dono, tela, codigo, registro, erro_id, criado_em, primeira_resposta_min, prazo_em, nota, mensagens: [{quando, de: clinica | silvea | nota, quem, texto}], versao}`. O código leva direto ao pedido que falhou |
| `PATCH /plataforma/chamados/{id}` `{versao, situacao?, prioridade?, dono?}`, `POST /plataforma/chamados/{id}/mensagens` `{texto, interna}` | [atendimento, operacao] |
| `GET /plataforma/saude-das-clinicas` | `{itens: [{clinica, pontos: 0 a 100, antes, partes: [{nome, pontos, de, porque}]}]}`. Uso, gente ativa, recursos usados, chamados, erros, pagamento. Conta aberta, sem número mágico |
| `GET`, `POST /plataforma/tarefas-da-equipe` `{id?, texto, clinica_id?, para?, ate?}`, `PATCH`, `DELETE` | |

## Limites e ligações
| Rota | O que faz |
|---|---|
| `GET`, `PUT /plataforma/planos/{id}/limites` `{versao, limites: {id: n ou null}}` | [financeiro] |
| `GET`, `PUT /plataforma/clinicas/{id}/limites` `{versao, limites: {id: {teto, ate, motivo} ou null}}` | [atendimento, financeiro] |
| `GET /plataforma/limites/perto` | Quem passou de 80%: é conversa de venda, não bloqueio |
| `GET /plataforma/ligacoes` | Cada ligação com quantas clínicas usam, certas e erradas em 24 h, e as que estão com problema |
| `POST /plataforma/ligacoes/{id}/parar` `{motivo}`, `/voltar` | [operacao]. Para em todas |
| `GET`, `PUT /plataforma/provedores/{id}` | [dono]. As nossas: `asaas`, `email` |

## Desenvolvedor e estrutura
| Rota | O que faz |
|---|---|
| `GET /plataforma/dev` | `{versao, migracoes: [{n, nome, em}], filas: [{nome, esperando, mais_velha_s, falhas}], tarefas, banco: {conexoes, travas, consultas}, api: {chamadas_24h, erradas, chaves_ativas, por_rota}, avisos: {certos, errados, esperando}}` |
| `GET /plataforma/dev/entregas?clinica&situacao&cursor` | Sem o corpo |
| `GET /plataforma/estrutura` | `{pecas: [{id, nome, papel, no_ar, desde, texto}], replica: {ligada, atraso_s, atraso_bytes} ou null, copia: {ultima, prova}, espaco: {usado, total, cheio_em_dias}, folga: {pedidos_s, pico, cabem_clinicas, conta}, ia: {ligada, onde, certas, erradas, ms}, ouvido: {ligado, onde}, falta: [{o_que, porque}]}` |
