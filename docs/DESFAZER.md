# Desfazer

O que cada ação da Silvea faz quando a pessoa volta atrás. A especificação está em `docs/PRODUTO.md`; o contrato das rotas, em `docs/API.md`.

## Como funciona
- O banco anota sozinho, linha por linha, o que cada pedido mudou, na mesma transação da mudança (`banco/migracoes/0030_desfazer.sql`). Voltar é aplicar o contrário dessas linhas, também numa transação só: tudo ou nada.
- A prévia não é um palpite. O banco desfaz de verdade, conta o que aconteceu e devolve a transação.
- Nada se apaga. Dinheiro, estoque, recado e chamada ficam guardados como desfeitos, com quem, quando e por quê. O próprio desfazer é um passo, e se refaz.
- O que veio depois sobre a mesma coisa volta junto, com a frase na prévia. Se uma parte não pode voltar, nada volta, e a tela mostra o caminho.
- Prévia velha não executa: volta 409 com a prévia nova.
- O antes e o depois de cada linha ficam guardados por dois anos (`guarda_do_desfazer()`, na migração 0180). Passou disso, o passo continua no Histórico, com quem, quando e o quê, e a prévia diz que o prazo acabou. A auditoria não tem prazo.
- E-mail que já saiu não volta. Desfez o horário depois disso, o paciente recebe outro, dizendo como ficou. Desfez em até dois minutos, não sai nenhum.

## Quem pode
- Quem fez desfaz o próprio passo no mesmo dia, se ainda tem a permissão da ação.
- O que o paciente fez pelo celular, quem cuida daquilo desfaz no mesmo dia.
- Passo de outra pessoa ou de outro dia pede também `DesfazerDosOutros`, que a Gerência tem.
- Se vão passos juntos, a regra vale para cada um deles.

## Pesos
- **Leve**: um toque.
- **Motivo**: pede uma frase.
- **Forte**: pede PIN e motivo. O maior peso do que vai junto vale para o conjunto.

## Agenda e recepção
| Ação | Nome | Peso | O que volta | O que fica | Quando não dá, e o que fazer |
|---|---|---|---|---|---|
| Marcar | `compromisso.marcou` | Leve | O horário sai da agenda, e a pessoa volta para a lista de espera se veio de lá | Mensagem que já saiu | Já há atendimento escrito: leve o texto para a pessoa certa |
| Mudar dia, hora, profissional, sala ou encaixe | `compromisso.mudou_de_lugar` | Leve | O horário volta ao lugar de antes | Mensagem que já saiu | O lugar foi ocupado: oferece os livres mais perto |
| Trocar o tipo | `compromisso.mudou_o_tipo` | Leve | O tipo de antes, e a conta em aberto com o valor de antes. Depois de atendido, também a guia, o crédito e o repasse: se o mês já fechou, a parte conta no primeiro aberto | | |
| Trocar quem paga: convênio, particular desta vez ou o da ficha | `compromisso.mudou_o_convenio` | Leve | Quem pagava antes, e a conta do atendimento como estava | | |
| Passar para vídeo, ou de volta para a clínica | `compromisso.mudou_o_jeito` | Leve | O jeito de antes | Mensagem que já saiu | |
| Mudar a nota | `compromisso.mudou_a_nota` | Leve | A nota de antes | | |
| Confirmar | `compromisso.confirmou` | Leve | Volta para marcado | | |
| Presença pelo celular: vou, não vou, quero outro dia | `compromisso.confirmou`, `cancelou`, `reabriu` | O mesmo da recepção | O horário volta como estava, e o pedido de outro dia sai da lista de espera | | A pessoa muda a própria resposta no celular, enquanto o horário estiver livre |
| Aviso de atraso, pelo celular | `compromisso.avisou_atraso` | Leve | O aviso sai do horário | | A pessoa muda ou tira o próprio aviso no celular |
| Chegada, no balcão ou pelo celular | `compromisso.chegou` | Leve | Volta para marcado ou confirmado. Pagamento e atendimento da chegada aparecem para voltar junto | O dinheiro que a pessoa não marcar para voltar | Evolução encerrada: adendo |
| Chamar na televisão | `compromisso.chamou`, `compromisso.tirou_da_tela` | Leve | A chamada sai da televisão, ou volta | Quem ouviu, ouviu | |
| Começar | `compromisso.comecou` | Leve | Volta para a fila | | Evolução encerrada: adendo |
| Finalizar | `compromisso.finalizou` | Motivo | Volta para atendimento, a sessão gasta volta para o pacote e o repasse dela sai | | Evolução encerrada: adendo, ou "registrada no paciente errado" |
| Falta | `compromisso.faltou` | Leve | O horário volta | O que já entrou por esta visita, ou o que foi devolvido | Lugar ocupado: oferece os livres mais perto |
| Cancelar | `compromisso.cancelou` | Motivo | O horário volta, com tudo o que tinha | Mensagem que já saiu. O que já entrou por esta visita, ou o que foi devolvido | Lugar ocupado: oferece os livres mais perto. Dia que passou: marcar de novo |
| Reabrir | `compromisso.reabriu` | Leve | Volta a ficar cancelado ou com falta | | |
| Dar um passo atrás | `compromisso.voltou` | Leve | A situação de antes | | |
| Trocar dois de lugar | `compromisso.trocou` | Leve | Os dois, juntos | Mensagem que já saiu | Um dos lugares foi ocupado: ver a agenda |
| Pedir retorno | `compromisso.pediu_retorno` | Leve | O prazo de antes | | |
| Dispensar retorno | `compromisso.dispensou_retorno` | Leve | Volta para a lista de quem precisa voltar | | |
| Paciente marcou pelo link | `compromisso.marcou_pelo_link` | Motivo | O horário sai da agenda | O paciente viu a confirmação: avise | Já há atendimento escrito |
| Outro sistema marcou, ou uma IA, sozinha ou com o sim de alguém | `compromisso.marcou_pela_ligacao` | Motivo | O horário sai da agenda, e a ficha que nasceu com ele também | O outro sistema já soube, e recebe o aviso contrário se ouve os avisos | Já há atendimento escrito |
| Outro sistema confirmou | `compromisso.confirmou_pela_ligacao` | Leve | Volta para marcado | O outro sistema já soube, e recebe o aviso contrário se ouve os avisos | |
| Outro sistema desmarcou | `compromisso.cancelou_pela_ligacao` | Motivo | O horário volta para a agenda | O outro sistema já soube, e recebe o aviso contrário se ouve os avisos | O lugar foi ocupado: oferece os livres mais perto |
| Confirmar pela resposta da pessoa | `compromisso.confirmou_pela_resposta` | Leve | Volta para marcado, e a sugestão espera de novo | A resposta continua na caixa de entrada | |
| Desmarcar pela resposta da pessoa | `compromisso.cancelou_pela_resposta` | Motivo | O horário volta para a agenda, e a sugestão espera de novo | A resposta continua na caixa de entrada | O lugar foi ocupado |
| Recusar a sugestão | `resposta.recusou` | Leve | A sugestão espera alguém decidir | | |
| Outro sistema criou paciente | `paciente.criou_pela_ligacao` | Motivo | A ficha sai do cadastro | | Já há algo na ficha |
| Outro sistema mudou o cadastro | `paciente.mudou_pela_ligacao` | Leve | Os dados de antes | | O CPF de antes já está em outro |
| Paciente chegou pelo site | `paciente.criou_pelo_site` | Motivo | A ficha sai do cadastro | | Já marcou horário: desfaça o horário antes |
| Marcar série | `serie.marcou` | Motivo | A série inteira sai | Mensagem que já saiu | Uma das visitas já aconteceu: cancele as próximas |
| Mudar série | `serie.mudou` | Leve | Todas as visitas que mudaram | | Um dos lugares foi ocupado |
| Cancelar série | `serie.cancelou` | Motivo | Todas as visitas canceladas | | Um dos lugares foi ocupado |
| Bloquear | `bloqueio.bloqueou` | Leve | O horário fica livre | | |
| Tirar bloqueio | `bloqueio.tirou_o_bloqueio` | Leve | O bloqueio volta | | Alguém foi marcado ali: remarque antes |
| Entrar na espera | `espera.entrou_na_espera` | Leve | Sai da lista | | |
| Sair da espera | `espera.saiu_da_espera` | Leve | Volta ao mesmo lugar da lista | | |
| Mudar quando a pessoa da espera pode vir | `espera.mudou_a_espera` | Leve | Os dias, o período, o aviso e o recado de antes | | |
| Pedir a confirmação | `confirmacao.pediu` | Leve | O pedido sai da conta, e a pessoa volta para quem falta pedir | Mensagem que já saiu | |
| Pegar, passar ou fechar uma vaga | `vaga.pegou`, `vaga.soltou`, `vaga.fechou` | Leve | A vaga volta para a lista, com quem cuidava dela | | |
| Chamar alguém para a vaga | `vaga.chamou` | Leve | A pessoa sai dos chamados | Quem já foi avisado continua sabendo | |
| Resposta de quem foi chamado | `vaga.respondeu` | Leve | A pessoa volta a esperar resposta | | |
| Cadastrar paciente | `paciente.criou` | Motivo | O cadastro sai da lista | | Já tem história: corrija os dados |
| Mudar cadastro | `paciente.mudou` | Leve | Os dados de antes | | |
| Cadastrar animal | `paciente.criou_animal` | Motivo | O animal sai da lista, e o tutor que nasceu junto também | | Já tem história: corrija os dados |
| Mudar ficha do animal | `paciente.mudou_animal` | Leve | Os dados de antes | | O microchip de antes já está em outro |
| Trocar o tutor | `paciente.trocou_tutor` | Motivo | O tutor de antes, com o contato dele | O que já foi cobrado ou enviado | |
| Cadastrar tutor | `tutor.criou_tutor` | Leve | O tutor sai da lista | | Já tem animal: troque o tutor do animal antes |
| Mudar tutor | `tutor.mudou_tutor` | Leve | Os dados de antes, e o contato em cada animal dele | O recado que já saiu | O CPF de antes já está em outro |
| Sala | `sala.criou`, `sala.mudou` | Leve | Como era antes | | Já tem horário nela: tire de uso |
| Equipamento | `equipamento.criou`, `equipamento.mudou` | Leve | Como era antes | | Já tem horário: tire de uso |
| Tipo de atendimento | `tipo.criou`, `tipo.mudou` | Leve | Como era antes, com quem atende e a especialidade. O serviço que nasceu junto na tabela de preços sai com ele | | Já tem horário: tire de uso |
| Motivo da lista | `motivo.criou`, `motivo.mudou` | Leve | Como era antes | | Já foi usado: tire de uso |

## Prontuário
Por lei, o que foi encerrado ou assinado não se apaga.

| Ação | Nome | Peso | O que volta | O que fica | Quando não dá, e o que fazer |
|---|---|---|---|---|---|
| Abrir atendimento | `atendimento.abriu_atendimento` | Motivo | O atendimento sai, e a pessoa volta para a fila | | Já há texto: leve para a pessoa certa |
| Levar o rascunho para a pessoa certa | `atendimento.mudou_de_paciente` | Motivo | Texto, marcas, exame, medidas, a parte da arcada marcada nele nas duas bocas, a vacina, a prevenção, o tratamento e a alergia registrados nele, receita em rascunho, orçamento cancelado e os dois horários | As versões das duas arcadas, e a alergia retirada na ficha de antes | Já encerrado |
| Encerrar | `atendimento.encerrou_atendimento` | Forte | Nada | Tudo | Sempre: adendo, ou marcar como registrada no paciente errado |
| Marcar como registrada no paciente errado | `atendimento.marcou_engano` | Forte | Volta para a linha do paciente, sem a marca, o encaixe que nasceu ao encerrar volta ao dia e ao que falta receber, a arcada volta a ter o que foi marcado nele, e a sessão do pacote volta a contar | Texto, assinatura e resumo nunca mudam. Marcar não mexe no dinheiro já recebido. O papel assinado com certificado continua cancelado, e o registro sai para assinar à mão | |
| Registrar alergia | `paciente.registrou_alergia` | Motivo | Sai da ficha | A história de que foi registrada e retirada | |
| Retirar alergia | `paciente.retirou_alergia` | Leve | Volta para a ficha e para os avisos | | Já foi registrada de novo |
| Guardar que perguntou e não tem alergia | `paciente.perguntou_alergia` | Leve | A ficha volta a pedir para perguntar | | |
| Dizer que a alergia do texto não é da pessoa | `atendimento.disse_de_outro` | Leve | A receita volta a perguntar | | |
| Dizer que um trecho do texto não é para a receita | `atendimento.deixou_fora_da_receita` | Leve | A receita volta a perguntar | | |
| Dizer que a alergia de um texto antigo não é da pessoa | `paciente.disse_de_outro` | Leve | A receita volta a perguntar | | |
| Começar receita | `receita.criou_receita` | Leve | O rascunho sai | | |
| Apagar rascunho de receita | `receita.apagou_receita` | Leve | O rascunho volta, com os itens | | |
| Assinar receita | `receita.assinou_receita` | Forte | Nada | Tudo | Sempre: cancelar e refazer, já preenchida |
| Cancelar receita | `receita.cancelou_receita` | Forte | Nada | Tudo | Sempre: fazer outra igual e assinar |
| Arcada | `paciente.mudou_arcada` | Leve | A versão anterior, gravada como nova | Todas as versões | |
| Orçamento da arcada | `orcamento.orcou_arcada` | Leve | O orçamento fica como era, ou é cancelado se nasceu ali | | |
| Começar folha de infusão | `infusao.criou_infusao` | Leve | O rascunho sai | | |
| Assinar folha | `infusao.assinou_infusao` | Forte | Nada | Tudo | Sempre: suspender e fazer outra |
| Checar | `infusao.checou_infusao`, `infusao.corrigiu_checagem` | Leve | Nada | Tudo | Sempre: corrigir a checagem |
| Poltrona | `infusao.mudou_a_poltrona` | Leve | A poltrona de antes | | Já está com outra pessoa |
| Encerrar folha | `infusao.encerrou_infusao` | Forte | A folha volta a correr | As checagens | A poltrona já está com outra pessoa |
| Suspender folha | `infusao.suspendeu_infusao` | Forte | A folha volta a correr | As checagens | A poltrona já está com outra pessoa |
| Frase pronta | `frase.gravou`, `frase.apagou` | Leve | A frase de antes | | |
| Criar alimento ou receita de cozinha | `alimento.criou_alimento`, `receita_de_cozinha.criou_receita_de_cozinha` | Leve | Sai da lista da clínica | O plano que já vale | |
| Mudar ou tirar alimento | `alimento.mudou_alimento`, `alimento.tirou_alimento` | Leve | O nome, os números e as medidas de antes | O plano que já vale | |
| Mudar ou tirar receita de cozinha | `receita_de_cozinha.mudou_receita_de_cozinha`, `receita_de_cozinha.tirou_receita_de_cozinha` | Leve | A receita de antes | O plano que já vale | |
| Começar, copiar ou guardar plano alimentar | `plano_alimentar.criou_plano_alimentar`, `plano_alimentar.copiou_plano_alimentar`, `plano_alimentar.guardou_modelo_alimentar` | Leve | O rascunho ou o modelo sai | | O plano já valeu: encerre |
| Apagar rascunho de plano alimentar | `plano_alimentar.apagou_plano_alimentar` | Leve | O rascunho volta | | |
| Pôr plano alimentar para valer | `plano_alimentar.valeu_plano_alimentar` | Motivo | Nada por aqui | O plano, com o texto do dia | Sempre: copie, mude a cópia e ponha no lugar |
| Encerrar plano alimentar | `plano_alimentar.encerrou_plano_alimentar` | Leve | Volta a valer | | Já há outro valendo: copie este |
| Guardar ou mudar recordatório de 24 horas | `recordatorio.criou_recordatorio`, `recordatorio.mudou_recordatorio` | Leve | O recordatório sai, ou a comida de antes volta | | Passou um dia: faça outro |
| Apagar recordatório | `recordatorio.apagou_recordatorio` | Leve | O recordatório volta | | |
| Criar ou mudar grupo | `grupo.criou_grupo`, `grupo.mudou_grupo` | Leve | O grupo sai, ou o que estava antes | | Já há gente nele: encerre |
| Pôr ou tirar gente do grupo | `grupo.entrou_no_grupo`, `grupo.saiu_do_grupo` | Leve | A pessoa sai ou volta | A ficha e os planos dela | |
| Começar planos para o grupo | `grupo.comecou_planos` | Motivo | Os rascunhos do lote saem, todos de uma vez | | Um deles já valeu |
| Internar | `internacao.internou` | Motivo | A internação sai | | Alguém já anotou um cuidado: dê alta, com o motivo na nota |
| Mudar box, motivo ou cuidados | `internacao.mudou_internacao` | Leve | O que estava antes | O que já foi feito | O box de antes está ocupado |
| Marcar cuidado feito | `internacao.fez_cuidado` | Leve | O cuidado volta a esperar, na hora de antes | A anotação, riscada | |
| Dar alta | `internacao.deu_alta` | Motivo | O paciente volta para o box | | O box já tem outro, ou ele foi internado de novo |
| Registrar prevenção | `paciente.registrou_prevencao` | Motivo | O registro sai | | |
| Apagar prevenção | `paciente.apagou_prevencao` | Leve | O registro volta | | |
| Começar cirurgia | `cirurgia.criou_cirurgia` | Motivo | A cirurgia sai | | Já tem anotação da anestesia: encerre dizendo por que não aconteceu |
| Mudar cirurgia | `cirurgia.mudou_cirurgia` | Leve | Situação, equipe, checagem e textos de antes | A linha da anestesia | A cirurgia já foi encerrada |
| Anotar na linha da anestesia | `cirurgia.anotou_cirurgia` | Leve | O ponto sai | | Passaram 15 minutos da chegada, foi outra pessoa quem anotou, ou já encerrou: anote um evento |
| Tirar ponto da linha | `cirurgia.tirou_ponto_da_cirurgia` | Leve | O ponto volta, na hora de antes | | A cirurgia já foi encerrada |
| Encerrar cirurgia | `cirurgia.encerrou_cirurgia` | Forte | Nada | Tudo | Sempre: escreva na evolução do atendimento |
| Registrar óbito | `paciente.registrou_obito` | Motivo | A ficha volta a ser de quem está vivo, com os horários, a espera, a internação e as mensagens que saíram | | Um horário já foi ocupado: volte pela ficha, que devolve os que ainda estão livres |
| Voltar atrás no óbito | `paciente.voltou_obito` | Motivo | O óbito volta, e os horários saem de novo | | |
| Marcar achado no pé | `paciente.marcou_pe` | Motivo | O achado sai | | O atendimento já encerrou, ou passou um dia: marque como resolvido |
| Mudar achado no pé | `paciente.mudou_pe` | Leve | O que estava antes | | O atendimento já encerrou, ou passou um dia: registre outro |
| Marcar na boca e garganta, ou na casa | `paciente.marcou_no_mapa` | Motivo | O achado sai | | O atendimento já encerrou, ou passou um dia: marque como resolvido |
| Mudar ou resolver o que se marcou | `paciente.mudou_no_mapa` | Leve | O que estava antes | | O atendimento já encerrou, ou passou um dia: registre outro |
| Registrar prova de deglutição | `paciente.provou_consistencia` | Motivo | A prova sai | | O atendimento já encerrou, ou passou um dia: faça outra |
| Fazer avaliação | `paciente.fez_avaliacao` | Motivo | A avaliação sai | | O atendimento já encerrou, ou passou um dia sem atendimento: faça outra |
| Mudar ou apagar avaliação | `paciente.mudou_avaliacao`, `paciente.apagou_avaliacao` | Leve | A avaliação de antes, com as contas | | O atendimento já encerrou, ou passou um dia: faça outra |
| Registrar vacina | `paciente.registrou_vacina` | Motivo | A dose sai da carteira | | |
| Mudar ou apagar vacina | `paciente.mudou_vacina`, `paciente.apagou_vacina` | Leve | A dose de antes | A carteira que já saiu no papel | |
| Abrir tratamento | `paciente.abriu_tratamento` | Leve | O tratamento sai | | Já tem sessão contada: termine em vez de apagar |
| Mudar tratamento | `paciente.mudou_tratamento` | Leve | Nome, total, objetivo e situação de antes | As sessões | |
| Contar ou tirar sessão, anotar falta ou desmarcação | `paciente.contou_sessao`, `paciente.anotou_falta`, `paciente.anotou_desmarque`, `paciente.tirou_sessao` | Leve | A conta de antes | | O atendimento já contou outra |
| Criar meta | `paciente.criou_meta_do_tratamento` | Leve | A meta sai | | Já tem medida: deixe para trás em vez de apagar |
| Mudar meta | `paciente.mudou_meta_do_tratamento` | Leve | Nome, começo, alvo, agora e situação de antes | As medidas já feitas | |
| Medir ou tirar medida da meta | `paciente.mediu_meta_do_tratamento`, `paciente.tirou_medida_do_tratamento` | Leve | As medidas de antes | | O atendimento já encerrou, ou passou um dia: registre outra |
| Passar para casa | `paciente.passou_para_casa` | Leve | O programa sai, e o link do celular para de abrir | | A pessoa já marcou alguma coisa: encerre em vez de apagar |
| Mudar programa para casa | `paciente.mudou_para_casa` | Leve | Itens, datas e recado de antes | O que a pessoa já marcou | |
| Encerrar ou retomar programa para casa | `paciente.encerrou_para_casa`, `paciente.retomou_para_casa` | Leve | A situação e a data de antes | O que a pessoa já marcou | |
| Modelo para casa | `modelo_de_casa.guardou_modelo_de_casa`, `modelo_de_casa.apagou_modelo_de_casa` | Leve | O modelo de antes | O que já foi passado com ele | |
| Guardar anotação sigilosa | `paciente.guardou_sigilosa` | Motivo | A anotação sai | | Quem não escreveu: só o autor volta atrás |
| Mudar ou apagar anotação sigilosa | `paciente.mudou_sigilosa`, `paciente.apagou_sigilosa` | Leve | O texto de antes, que continua cifrado | | Quem não escreveu: só o autor volta atrás |
| Guardar mapa das relações | `paciente.guardou_relacoes` | Motivo | O mapa sai | | Quem não desenhou: só o autor volta atrás |
| Mudar mapa das relações | `paciente.mudou_relacoes` | Leve | O desenho de antes, que continua cifrado, e o do dia acerta junto | Os dias anteriores | Quem não desenhou: só o autor volta atrás |
| Registrar aplicação | `paciente.marcou_aplicacao` | Motivo | A aplicação sai | | O atendimento já encerrou, ou passou um dia: registre outra |
| Mudar aplicação | `paciente.mudou_aplicacao` | Leve | Os pontos de antes | | O atendimento já encerrou, ou passou um dia: registre outra |

## Documentos e pré-consulta
| Ação | Nome | Peso | O que volta | O que fica | Quando não dá, e o que fazer |
|---|---|---|---|---|---|
| Começar documento | `documento.criou_documento` | Leve | O rascunho sai | | |
| Apagar rascunho | `documento.apagou_rascunho` | Leve | O rascunho volta inteiro | | |
| Emitir | `documento.emitiu_documento` | Forte | Nada | Tudo | Sempre: cancelar e refazer, já preenchido |
| Cancelar | `documento.cancelou_documento` | Forte | Nada | Tudo | Sempre: fazer outro igual e emitir |
| Modelo | `modelo_documento.mudou_modelo` | Leve | O modelo de antes | O que já saiu com ele | |
| Conferir pré-consulta | `compromisso.conferiu_preconsulta` | Leve | Volta a esperar conferência | | |
| Conferir aviso | `aviso.conferiu_aviso` | Leve | Volta para a lista | | |

## Dinheiro
Nenhum lançamento some. Se o mês de quem atendeu já fechou, o passo não volta sozinho: reabra o mês, ou acerte no seguinte. O mês do caixa fechado também segura: o que muda o dinheiro dele pede para reabrir antes.

| Ação | Nome | Peso | O que volta | O que fica | Quando não dá, e o que fazer |
|---|---|---|---|---|---|
| Lançar no caixa | `caixa.lancou` | Motivo | O lançamento fica cancelado | A linha, riscada | Mês fechado |
| Confirmar recebimento | `caixa.confirmou` | Forte | Volta a previsto, e a produção volta a esperar | O Pix que o banco contou continua na conta da clínica, e a prévia avisa | Já devolvido: desfaça a devolução antes. Mês fechado |
| Receber no balcão | `caixa.recebeu` | Forte | O recebimento fica cancelado, e o atendimento volta a esperar | A linha, riscada. Devolva o dinheiro à pessoa | Já devolvido: desfaça a devolução antes. Mês fechado |
| Dizer o saldo das contas | `caixa.disse_saldo` | Leve | O saldo de antes volta a valer | | |
| Mudar o vencimento de uma conta | `caixa.adiou` | Leve | O vencimento de antes | | Já confirmada ou cancelada |
| Trocar contas vencidas por parcelas | `caixa.parcelou` | Motivo | As parcelas ficam canceladas, as contas de antes voltam a ser esperadas e o repasse de quem atendeu volta a elas | | Uma das parcelas já entrou: desfaça o recebimento antes |
| Dizer quanto é um gasto da casa | `custo.mudou` | Leve | Vale de novo o que estava escrito, ou a média do caixa | | |
| Anotar a conversa com quem deve | `cobranca.anotou` | Leve | A anotação, a promessa ou a parada sai da fila | O que foi dito à pessoa | |
| Vender um pacote de sessões | `pacote_vendido.vendeu` | Motivo | O pacote deixa de valer, e as parcelas saem do caixa | | Já tem sessão feita: pare o pacote e devolva a diferença. Parcela já recebida: desfaça o recebimento antes |
| Mudar a validade de um pacote | `pacote_vendido.mudou` | Leve | A validade de antes | | |
| Anotar uma sessão do pacote | `pacote_vendido.usou` | Leve | A sessão volta para o saldo | | |
| Devolver uma sessão ao pacote | `pacote_vendido.devolveu` | Leve | A sessão volta a contar como feita | | |
| Parar um pacote | `pacote_vendido.parou` | Motivo | O pacote volta a valer, as parcelas voltam a ser esperadas e a devolução sai do caixa | O que já foi devolvido à pessoa | A devolução já foi paga: desfaça o pagamento antes |
| Levar o extrato ao caixa | `caixa.conciliou` | Forte | O conjunto inteiro: as contas confirmadas ali voltam a previstas, com o valor de antes, e o que nasceu fica cancelado. As linhas voltam a esperar | | Alguém mudou depois um lançamento que nasceu ali: desfaça a mudança antes. O depósito já paga atendimentos: desfaça o recebimento antes. Algo foi devolvido depois. Mês fechado |
| Trazer extrato ou relatório da maquininha | `extrato.trouxe` | Leve | As linhas daquele arquivo saem, e a conta que nasceu com ele também | O que veio repetido em outro arquivo | Uma linha dele já foi para o caixa: desfaça o fechamento antes |
| Dizer o que é uma linha | `extrato.ensinou` | Leve | A linha, ou todas as iguais, volta a ser pergunta, e a Silvea esquece | | |
| Pôr no caixa a conta que se repete | `extrato.repete` | Leve | Os vencimentos que nasceram saem do caixa, e a pergunta volta | | Um vencimento já foi pago |
| Dizer que a conta não se repete | `extrato.nao_repete` | Leve | A pergunta volta, e os vencimentos que tinham saído também | | |
| Guardar a taxa combinada | `extrato.combinou` | Leve | A taxa de antes | | |
| Conferir a gaveta | `caixa.conferiu_gaveta` | Leve | A conta sai da folha do dia, e a anterior volta | | |
| Cancelar | `caixa.cancelou` | Forte | O lançamento volta como estava, e as próximas que saíram junto também | | Mês fechado |
| Cancelar pagamento de um mês do caixa já fechado | `caixa.acertou` | Forte | As devoluções que nasceram no mês aberto ficam canceladas, e o pagamento volta a valer inteiro | As linhas, riscadas. O mês fechado não muda nem na ida nem na volta | O mês da devolução também já fechou: reabra antes |
| Fechar o mês do caixa | `caixa.fechou_mes` | Forte | O mês reabre, com o motivo, como em Reabrir | O fechamento, na lista dos reabertos | Refazer não há: a conta pode ser outra, e fecha-se de novo |
| Reabrir o mês do caixa | `caixa.reabriu_mes` | Motivo | Nada | Tudo | Sempre: feche de novo, conferindo a sobra |
| Marcar como lançado no Receita Saúde | `receita_saude.lancou` | Leve | Volta a faltar, ou volta a marca de antes | O que foi lançado na Receita: lá, quem cancela é a pessoa | |
| Tirar a marca do Receita Saúde | `receita_saude.tirou` | Leve | A marca volta, com o dia e o valor | | |
| Dizer quem atendeu num pagamento | `caixa.disse_quem_atendeu` | Leve | Quem estava antes, ou ninguém | O recibo que já saiu: cancele e faça outro | |
| Devolver, tudo ou parte | `caixa.devolveu` | Forte | A devolução fica cancelada, e o pagamento volta a valer inteiro, com o atendimento dele | As duas linhas | Mês fechado |
| Corrigir a forma ou a taxa | `caixa.trocou_a_forma` | Motivo | A forma e a taxa de antes | | Mês fechado |
| Dividir em formas | `caixa.dividiu` | Motivo | As partes saem, e fica o pagamento único | | Uma parte já foi devolvida |
| Usar o crédito numa conta | `caixa.usou_credito` | Motivo | A conta volta a ficar aberta, e o crédito volta para a pessoa | | Mês fechado. Já devolvido |
| Dar desconto | `caixa.deu_desconto` | Forte | O valor de antes, na conta e em quem atendeu | | Já recebido: desfaça o recebimento antes, ou devolva a diferença |
| Lançar atendimento | `producao.lancou` | Motivo | O atendimento lançado fica cancelado | A linha, riscada | Mês fechado |
| Levar à conta o que ficou de fora | `producao.contou` | Leve | Os atendimentos voltam para a lista do que ficou fora da conta | As linhas, riscadas. O serviço criado na tabela | Mês fechado |
| Mudar atendimento lançado | `producao.mudou` | Motivo | Como era antes | | Mês fechado |
| Montar orçamento | `orcamento.montou` | Leve | O orçamento fica cancelado | | |
| Mudar orçamento | `orcamento.mudou` | Leve | Itens, desconto e parcelas de antes | | |
| Aprovar o desconto do orçamento | `orcamento.aprovou` | Leve | O desconto volta a esperar aprovação, e o papel não sai | | |
| Enviar orçamento | `orcamento.enviou` | Motivo | Volta a rascunho | O paciente pode já ter visto | |
| Fechou ou recusou | `orcamento.respondeu` | Motivo | Volta a enviado, e as parcelas previstas saem do caixa | | Uma parcela já foi recebida: volte o recebimento antes |
| Pedir autorização | `autorizacao.pediu` | Leve | O pedido fica cancelado | | |
| Mudar autorização | `autorizacao.mudou` | Leve | A situação de antes | | |
| Criar regra de repasse | `repasse.criou_regra` | Motivo | A regra sai, e a anterior volta a valer | | Mês já fechado com ela |
| Encerrar regra de repasse | `repasse.encerrou_regra` | Motivo | A regra volta a valer | | Já há outra no lugar |
| Ajustar repasse | `repasse.ajustou` | Motivo | O ajuste deixa de contar | A linha, riscada | Mês fechado |
| Fechar o mês | `repasse.fechou` | Forte | O mês reabre, e as saídas previstas saem do caixa | O fechamento antigo, como versão | Repasse já pago: volte o pagamento, ou lance um ajuste. O mês seguinte já fechou |
| Reabrir o mês | `repasse.reabriu` | Forte | O fechamento volta a valer | | Algo entrou no mês depois: feche de novo |
| Dar recibo, também o de estorno | `recibo.emitiu` | Forte | Não volta | O recibo pode estar com a pessoa | Cancele e refaça, com PIN e motivo. O número antigo fica na lista, dizendo que não vale |
| Cancelar recibo | `recibo.cancelou` | Forte | Não volta | O recibo riscado | Dê outro para o mesmo pagamento |
| Começar nota, ou mudar o rascunho | `nota.criou`, `nota.mudou` | Leve | O rascunho some, ou volta ao texto de antes | | Está na fila: tire de lá. Já tem número: descarte |
| Mandar emitir | `nota.enfileirou` | Forte | Sai da fila e volta a rascunho | O número, com a mesma nota | Já foi mandada: espere a resposta. Emitida: cancele ou troque. Recusada: corrija. Não se refaz: mande emitir de novo |
| Tirar da fila | `nota.recolheu` | Leve | Não volta | | Mande emitir de novo |
| Descartar nota que não saiu | `nota.descartou` | Leve | O rascunho volta, com o pagamento | | O pagamento já tem outra nota. Foi descartada na fila: faça outra |
| Cancelar nota emitida | `nota.cancelou` | Forte | Não volta | A nota, cancelada no governo | Faça outra para o mesmo pagamento |
| Configurar a nota, com a classificação de IBS e CBS | `nota.configurou` | Leve | As respostas de antes, com quem tinha confirmado | As notas que já saíram | |
| Preço de procedimento | `procedimento.criou`, `procedimento.mudou` | Leve | O preço de antes | O que já foi cobrado | |
| Reajustar vários preços | `clinica.reajustou_precos` | Leve | Todos os preços de antes, de uma vez | O que já foi cobrado e os orçamentos já montados | Um dos preços mudou depois: volte esse antes |
| Convênio | `convenio.criou`, `convenio.mudou` | Leve | Como era antes | O que já foi cobrado | |
| Combinado do convênio | `convenio.combinou` | Leve | Os prazos e a ficha de antes | | |
| O que o convênio pede | `convenio.mudou_o_que_pede` | Leve | O que pedia antes | | |
| Preço combinado com o convênio | `convenio.combinou_precos` | Leve | O preço de antes, também no que foi acertado | O que já foi enviado | |
| Levar visitas à conta do convênio | `convenio.cobrou` | Leve | As linhas saem, e a pergunta volta | | |
| Ligar fichas a um convênio, pelo texto | `convenio.vinculou` | Leve | As fichas voltam ao texto que tinham, sem vínculo, e o convênio esquece o nome aprendido | O que já virou conta | Uma das fichas trocou de convênio depois: volte essa antes |
| Passar fichas a particular, pelo texto | `convenio.fez_particular` | Leve | As fichas voltam ao texto que tinham | | Uma das fichas trocou de convênio depois: volte essa antes |
| Convênio não paga este tipo | `tipo.nao_cobra` | Leve | A pergunta volta | | |
| Guias entregues ao convênio | `convenio.enviou` | Leve | Voltam a esperar envio | O que o convênio já recebeu | |
| Pagamento do convênio | `convenio.recebeu` | Forte | A entrada sai do caixa, com o imposto retido, e os atendimentos voltam a esperar. A que veio do extrato fica | O lançamento, riscado | Mês fechado |
| Guia do convênio: escrever por cima de um campo | `guia.preencheu` | Leve | Os campos de antes | O que já foi digitado no portal e o papel que saiu | |
| Guia digitada no portal da operadora, ou de volta à lista | `guia.digitou`, `guia.nao_digitou` | Leve | A marca de antes | O que já foi digitado no portal | |
| Ocupação (CBO) de quem atende | `guia.disse_ocupacao` | Leve | A de antes | As guias que já saíram | |
| Preencher pela guia o que faltava no convênio, no serviço e em quem atende | `guia.completou` | Leve | Os campos voltam a ficar em branco | As guias que já saíram | |
| Recusa do convênio | `convenio.negou` | Leve | Os atendimentos voltam para onde estavam, e a recusa sai da fila | | |
| Passos da recusa | `glosa.corrigiu`, `glosa.recorreu`, `glosa.perdeu`, `glosa.reabriu` | Leve | O passo de antes | A carta que já saiu | |
| Dinheiro recuperado do convênio | `glosa.recuperou` | Forte | A entrada sai do caixa, e a recusa volta à fila | O lançamento, riscado | Mês fechado |
| Chave Pix | `clinica.trocou_pix` | Forte | A chave de antes, ou nenhuma | O que já foi pago na chave de agora | |
| Pix que caiu e não bateu, conferido | `pix.conferiu_pix` | Leve | Volta para a lista do que falta conferir | O que a pessoa acertou no caixa | |
| Meta | `meta.definiu` | Leve | A meta de antes | | |

## O dia da clínica
| Ação | Nome | Peso | O que volta | O que fica | Quando não dá, e o que fazer |
|---|---|---|---|---|---|
| Item de estoque | `estoque.criou`, `estoque.mudou` | Leve | Como era antes | | Já teve movimento: tire de uso |
| Entrada | `estoque.entrada` | Motivo | Um movimento contrário, ligado ao original | Os dois movimentos | Parte já foi usada: faça uma contagem |
| Uso, perda e contagem | `estoque.uso`, `estoque.perda`, `estoque.contagem` | Motivo | Volta para o mesmo lote | Os dois movimentos | |
| Canal | `canal.criou`, `canal.mudou` | Leve | O nome e as pessoas de antes | | Já há conversa: tire as pessoas |
| Recado | `recado.enviou` | Leve | Some para todos | A marca de que houve um recado | Passou uma hora, ou é de outra pessoa: escreva corrigindo |
| Tarefa | `tarefa.criou`, `tarefa.fez`, `tarefa.reabriu` | Leve | Como estava antes | | |
| Passar o dia | `passagem.passou_o_dia` | Leve | A passagem sai | | Já recebida: volta junto |
| Receber o dia | `passagem.recebeu_o_dia` | Motivo | As tarefas voltam para quem passou | | |
| Mural | `mural.publicou`, `mural.tirou` | Leve | O aviso sai, ou volta com quem já leu | | |
| Ajuste | `ajuste.mudou` | Leve | O valor de antes | | |
| Horário de funcionamento | `clinica.mudou_o_horario` | Leve | Os dias e horas de antes | | |
| Feriado | `bloqueio.criou_feriado`, `bloqueio.tirou_feriado` | Leve | Como era antes | | Alguém foi marcado no dia: remarque antes |
| Regra | `regra.criou`, `regra.mudou`, `regra.mudou_a_ordem` | Leve | A regra de antes | O que ela já fez | Já há outra rotina ligada para o mesmo assunto |
| O que a rotina fez | `regra.desfez_rotina` | Leve | A mensagem volta para a fila e a tarefa para a lista | A que já saiu | Já saiu, ou alguém mexeu depois: a tela diz quantas foram |
| Mensagem | `mensagem.criou`, `mensagem.aprovou`, `mensagem.cancelou` | Leve | Como estava antes | A que já saiu | Já enviada: mande outra corrigindo |
| Marcar mensagem como enviada | `mensagem.mandou_por_fora` | Leve | Volta para a lista | Se saiu de verdade, não volta | |
| Anotação no dia | `rdo.anotou`, `rdo.tirou`, `rdo.devolveu` | Leve | Sai da folha do dia, ou volta para ela | A linha, com quem escreveu. Os números do dia não mudam | |
| Tratar opinião | `opiniao.tratou` | Leve | Volta a esperar resposta | A nota e o texto do paciente | |

## Vigilância e esterilização
A história é a prova na fiscalização. Leitura de temperatura e lote reprovado não voltam.

| Ação | Nome | Peso | O que volta | O que fica | Quando não dá, e o que fazer |
|---|---|---|---|---|---|
| Criar aparelho | `aparelho.criou` | Leve | O aparelho sai da lista | | Já tem registro: tire de uso |
| Mudar aparelho | `aparelho.mudou` | Leve | Nome, lugar, faixa, turnos e datas de antes | As leituras, com a faixa que valia no dia | |
| Registrar temperatura | `leitura.leu` | Leve | Nada por aqui | A leitura | Sempre: corrija com outra, e as duas ficam na folha |
| Corrigir temperatura | `leitura.corrigiu` | Leve | Nada por aqui | As duas leituras | Sempre: corrija de novo |
| Abrir ocorrência | `ocorrencia.abriu` | Leve | A ocorrência sai da lista | | Já há leitura ligada a ela: escreva o que foi feito |
| Escrever ação, responsável ou prazo | `ocorrencia.mudou` | Leve | O texto, a pessoa e o prazo de antes | | |
| Conferir ocorrência | `ocorrencia.conferiu` | Motivo | Volta a ficar aberta, com a ação e o responsável | | O mesmo aparelho já tem outra aberta |
| Criar roteiro | `roteiro.criou` | Leve | O roteiro sai da lista | | |
| Mudar roteiro | `roteiro.mudou` | Leve | Nome, itens e intervalo de antes | O que já foi respondido | |
| Responder roteiro | `roteiro_respondido.respondeu` | Motivo | A resposta deixa de existir | | Um item já virou ocorrência |
| Registrar validade | `papel_da_casa.guardou` | Leve | O papel sai da lista | | |
| Mudar validade | `papel_da_casa.mudou` | Leve | A data, o número e o lugar de antes | | |
| Abrir lote | `ciclo.abriu` | Motivo | O lote e os pacotes saem da lista | O número do lote, que não se repete. As etiquetas: jogue fora | O lote já foi liberado: reprove, e os pacotes são recolhidos |
| Anotar indicador | `ciclo.anotou` | Motivo | O resultado fica em branco | | |
| Liberar lote | `ciclo.liberou` | Motivo | O lote volta a esperar, e ninguém usa os pacotes | | Já há pacote usado: reprove se há dúvida |
| Reprovar lote | `ciclo.reprovou` | Motivo | Nada por aqui | O recolhimento e a lista de quem usou | Sempre: embale e esterilize de novo |
| Recolher um pacote | `pacote.recolheu` | Motivo | O pacote volta para o armário | | O lote foi reprovado |
| Usar pacote | `uso_de_pacote.usou` | Motivo | O pacote volta a ficar pronto, sem a pessoa | | O lote foi reprovado depois: o registro fica como prova |

## Empresas e visita técnica
| Ação | Nome | Peso | O que volta | O que fica | Quando não dá, e o que fazer |
|---|---|---|---|---|---|
| Cadastrar ou mudar empresa | `empresa.criou_empresa`, `empresa.mudou_empresa` | Leve | A empresa sai, ou o que estava antes | | Já tem visita ou pendência: encerre. Outra empresa já usa o CNPJ de antes |
| Começar ou apagar visita | `visita_tecnica.comecou_visita`, `visita_tecnica.apagou_visita` | Leve | O rascunho sai ou volta | | Já foi fechada |
| Fechar visita | `visita_tecnica.fechou_visita` | Forte | Nada por aqui | A visita assinada e as pendências dela | Sempre: abra outra visita |
| Anotar, mudar ou resolver pendência | `pendencia.criou_pendencia`, `pendencia.mudou_pendencia`, `pendencia.resolveu_pendencia` | Leve | Sai da lista, ou volta o que era | | O item já tem outra pendência aberta |

## Equipe e clínica
| Ação | Nome | Peso | O que volta | O que fica | Quando não dá, e o que fazer |
|---|---|---|---|---|---|
| Incluir pessoa | `usuario.criou_pessoa` | Motivo | Perde o acesso na hora | O cadastro e o que ela já fez | |
| Mudar cargo, permissão, ou desligar | `usuario.mudou_acesso` | Forte | O acesso de antes, com a mesma senha | Ela entra de novo. Chave, IA, calendário, aviso para fora e Ponte que pararam com a saída não voltam: faça outros | O próprio acesso, ou o de quem manda sem ser gerente: peça a outra pessoa |
| Mudar o nome | `usuario.mudou_nome` | Leve | O nome de antes | | |
| Módulo | `modulo.mudou_modulo` | Leve | Ligado, desligado ou em teste, como antes | O que foi feito com ele | Outro módulo depende: mude aquele antes |
| Área do profissional | `profissional.mudou_area` | Leve | A área de antes | | |
| Dados da clínica | `clinica.mudou_dados` | Leve | Nome, endereço, CNPJ, CPF, CNES e contato de antes. Do CPF, a prévia diz que volta, sem o número | O papel que já saiu | |
| Quem atende, também o registro que a própria pessoa põe ao entrar | `profissional.criou`, `profissional.mudou`, `profissional.desligou`, `profissional.religou` | Leve | O cadastro, a agenda e a ficha de antes | O papel que já saiu | Já há horário marcado: remarque antes |
| Conta de quem atende | `profissional.mudou_conta` | Forte | A conta de antes na ficha, com aviso à dona e a quem atende | O papel que já saiu | A ficha já escreveu no prontuário com a conta de agora |
| Juntar cadastros | `paciente.juntou_fichas` | Forte | Nada por aqui | Tudo | Sempre: abra os cadastros juntados e separe. Cada coisa volta para quem era |
| Separar cadastros | `paciente.separou_fichas` | Forte | Nada | Tudo | Sempre: junte de novo |

## Exames de imagem
Imagem que chegou não se apaga nem se troca. O que volta é de quem ela é, o que se pediu e o que se mediu em cima.

| Ação | Nome | Peso | O que volta | O que fica | Quando não dá, e o que fazer |
|---|---|---|---|---|---|
| Dizer de quem é o exame | `imagem.ligou` | Leve | O exame volta a esperar em Chegou sem dono | | |
| Trocar de ficha | `imagem.trocou` | Motivo | O exame volta para a pessoa de antes | | |
| Soltar o exame | `imagem.soltou` | Leve | Volta para a pessoa e para o pedido | | |
| Tirar da ficha | `imagem.tirou` | Leve | O exame volta para a ficha | | |
| Medir | `imagem.mediu` | Leve | A medida sai da imagem | | É de outra pessoa: só quem mediu volta |
| Dar outro nome à medida | `imagem.mudou_medida` | Leve | O nome de antes | | É de outra pessoa |
| Apagar a medida | `imagem.apagou_medida` | Leve | A medida volta | | É de outra pessoa |
| Pedir o exame | `paciente.pediu_imagem` | Leve | O pedido sai da lista do aparelho | O nome pode continuar no aparelho que já leu a lista | O exame já chegou: abra e troque |
| Cancelar o pedido | `paciente.cancelou_pedido_de_imagem` | Leve | O pedido volta à lista | | |
| Cadastrar aparelho | `aparelho_de_imagem.cadastrou` | Leve | O aparelho sai da lista | A Ponte sabe em até meio minuto | |
| Aceitar aparelho | `aparelho_de_imagem.aceitou` | Leve | O aparelho volta a esperar um sim, sem o endereço preso | As imagens que já mandou | |
| Recusar aparelho | `aparelho_de_imagem.recusou` | Leve | A situação de antes | | |
| Mudar aparelho | `aparelho_de_imagem.mudou` | Leve | Nome, tipo, endereço e sala | | |
| Tirar aparelho | `aparelho_de_imagem.tirou` | Leve | O aparelho volta à lista | | Já há outro com o mesmo nome na rede |
| Guardar PACS | `pacs.guardou` | Leve | O PACS sai ou volta a ser como era | | |
| Tirar PACS | `pacs.tirou` | Leve | O PACS volta à lista | | |
| Guardar pasta vigiada | `pasta.guardou` | Leve | A pasta sai ou volta a ser como era | | |
| Tirar pasta vigiada | `pasta.tirou` | Leve | A pasta volta à lista | | |
| Mudar os ajustes da Ponte | `ponte.ajustou` | Leve | Nome na rede, porta e dias guardados | | |

## O que não vira passo
Nas quatro rotas que se repetem a cada pausa ou a cada número trocado (`Calada`, no motor), o servidor nem pergunta ao banco pelo passo depois de gravar: receita, documento e plano alimentar em rascunho, e as contas da consulta.

| Rota | Por quê |
|---|---|
| `POST /agenda/series/ver` | Só confere os horários, não grava nada. |
| `POST /pacientes/parecidas` | Só procura ficha da mesma pessoa, não grava nada. |
| `PUT /atendimentos/{id}/rascunho` | Grava a cada pausa de quem escreve. A volta é o desfazer do próprio texto, na tela. |
| `POST /atendimentos/{id}/adendos` | Complemento é parte do prontuário e não se apaga. Errou, escreva outro. |
| `POST /receitas/como-sai` | Só mostra a frase do papel. Nada é gravado. |
| `PUT /receitas/{id}` | Rascunho: a volta é o desfazer da própria tela, antes de assinar. |
| `PUT /infusoes/{id}` | Rascunho: a volta é o desfazer da própria tela, antes de assinar. |
| `PUT /documentos/{id}` | Rascunho: a volta é o desfazer da própria tela, antes de emitir. |
| `POST /links` | Criar outro link já fecha o de antes. O link fecha sozinho no prazo. |
| `POST /pacientes/{id}/consentimentos` | Cada resposta fica guardada com a data. Errou, registre a certa: vale a última. |
| `POST /p/abrir` | Só abre o link no celular do paciente. |
| `PUT /p/preconsulta` | O paciente muda as próprias respostas quantas vezes quiser, até alguém conferir. |
| `POST /p/preconsulta/enviar` | É a palavra do paciente, e a equipe não a desfaz. |
| `POST /p/documento/assinar` | Assinatura do paciente não se desfaz. A equipe cancela o documento e faz outro. |
| `PUT /pix/banco` | O segredo antigo não volta: ninguém o tem. Troque de novo ou desligue na própria tela. A baixa que o banco fez volta como a de uma pessoa, e o mesmo Pix não fecha a conta outra vez. |
| `POST /pix/banco/olhar` | Só pergunta ao banco. O que ele contar volta como qualquer recebimento. |
| `POST /pix/banco/desligar` | O segredo antigo não volta: ninguém o tem. Ligue de novo. O código cancelado no banco não volta: abrir a conta faz nascer outro. |
| `POST /p/pagar` | A cobrança nasce a receber. A equipe cancela no caixa, com o motivo. |
| `POST /p/opiniao` | É a palavra do paciente, e a equipe não a desfaz. |
| `POST /p/para-casa/marcar` | É a palavra do paciente. Ele mesmo desmarca, no mesmo dia. |
| `POST /p/para-casa/desmarcar` | O paciente marca de novo. O que ele tinha escrito fica guardado. |
| `POST /p/orcamento/resposta` | Vira aviso, e quem confirma é a equipe. O que ela confirmar se desfaz. |
| `POST /recados/direta` | Abre a conversa entre duas pessoas, sempre a mesma. Não há o que voltar. |
| `POST /recados/{id}/lido` | Só marca até onde a pessoa leu. |
| `PUT /recados/{id}/resposta` | Tocar na mesma resposta de novo já tira. |
| `POST /mural/{id}/lido` | Só marca que a pessoa leu. |
| `POST /regras/testar` | Só simula, não grava nada. |
| `POST /regras/entender` | Só lê a frase, não grava nada. |
| `POST /regras/provar` | Só conta o que teria acontecido, não grava nada. |
| `POST /entrar` | Entrar não muda nada da clínica. |
| `POST /entrar/chegada` | Entrar não muda nada da clínica. O bilhete vale uma vez. |
| `POST /entrar/esqueci` | Só manda um link para o e-mail da pessoa. Nada muda até ela usar. |
| `POST /entrar/nova-senha` | Segredo não se guarda para voltar. Peça outro link e troque de novo. |
| `POST /teste/visto` | Só guarda que a gerência viu o prazo do teste. |
| `PUT /primeiros-passos` | São as três respostas do primeiro dia. Responda de novo na mesma tela. |
| `POST /primeiros-passos/visto` | Só tira o cartão da tela de quem tocou. |
| `POST /cartas/parar` | Só para as cartas dos primeiros dias. Os avisos da conta continuam. |
| `POST /sair` | Para voltar, entre de novo. |
| `POST /eu/prova` | É a pessoa dizendo que é ela. Vale quinze minutos na tela e acaba sozinho. |
| `POST /eu/prova/esperar` | A espera acaba sozinha em até três dias. Quem acha o PIN antigo cancela na hora, ao confirmar. |
| `POST /eu/avisos/vistos` | Só marca que a pessoa leu. O aviso continua na lista por sessenta dias. |
| `PUT /eu/pin` | Segredo não se guarda para voltar. Troque de novo. |
| `PUT /eu/senha` | Segredo não se guarda para voltar. Troque de novo. |
| `POST /eu/conferir` | Só destrava a tela. Não muda nada da clínica. |
| `POST /eu/email/codigo` | Só manda o código para o e-mail da pessoa. |
| `POST /eu/email/confirmar` | Diz que o e-mail é da pessoa. Mudou o e-mail, confirma o novo. |
| `POST /eu/email/link` | Diz que o e-mail é da pessoa. Mudou o e-mail, confirma o novo. |
| `POST /eu/aparelhos/encerrar` | Para voltar naquele aparelho, entre de novo. |
| `POST /equipe/{id}/senha` | Segredo não se guarda para voltar. Dê outra senha, ou a pessoa troca na conta dela. |
| `POST /acessos/encerrar` | A pessoa entra de novo com a senha dela. |
| `POST /p/vagas` | Só mostra os horários livres. |
| `PUT /ia/acordo` | A própria tela liga e desliga, com PIN. O que já saiu não volta. |
| `POST /ia/perguntas` | Só responde. Não muda nada da clínica. |
| `POST /ia/conversa` | Só lê a frase. Quem faz é a Silvea, e cada coisa feita tem a própria volta. |
| `PUT /assistente/jeito` | Fundo e atalhos de quem mudou. A tela oferece Desfazer na hora, e muda de novo quando quiser. |
| `POST /assistente/conversas/{id}/falas` | Só guarda a conversa. O que foi feito tem a própria volta. |
| `DELETE /assistente/conversas/{id}` | Traga de volta na própria tela, por 7 dias. |
| `POST /assistente/conversas/{id}/voltar` | Apague de novo na própria tela. |
| `POST /ia/pedidos/{id}/decidir` | Só anota o que foi aceito, no pedido e no atendimento. O texto muda na evolução. Mandar zero tira a marca, enquanto o atendimento está aberto. Encerrou, a marca de que a IA ajudou fica para sempre. |
| `POST /atendimentos/{id}/organizar` | Só sugere. O texto muda quando a pessoa aceita. |
| `PUT /atendimentos/{id}/ajuda-ia` | Quem foi atendido soube que a IA ajudou. Toque de novo e desmarca, enquanto aberto. Encerrou, fica como está, e o que faltou se conta num complemento. |
| `POST /atendimentos/{id}/gravacoes` | Pare ou apague a conversa. O sim do paciente muda na ficha. |
| `PUT /gravacoes/{id}/pedacos/{n}` | Vai com a conversa, que se apaga inteira. |
| `POST /gravacoes/{id}/parar` | Comece a ouvir de novo quando quiser. |
| `DELETE /gravacoes/{id}` | A conversa apagada não volta: foi o que o paciente pediu. |
| `POST /plataforma/entrar` | É do painel da Silvea, fora de qualquer clínica. Fica no histórico de lá. |
| `POST /plataforma/sair` | É do painel da Silvea, fora de qualquer clínica. Fica no histórico de lá. |
| `POST /plataforma/clinicas` | É do painel da Silvea, fora de qualquer clínica. Fica no histórico de lá. |
| `PATCH /plataforma/clinicas/{id}` | É do painel da Silvea, fora de qualquer clínica. Fica no histórico de lá. |
| `PUT /plataforma/planos/{id}` | É do painel da Silvea, fora de qualquer clínica. A própria tela muda de novo, e fica no histórico de lá. |
| `PUT /plataforma/dados` | É do painel da Silvea, fora de qualquer clínica. A própria tela volta ao que era, e fica no histórico de lá. |
| `PUT /plataforma/site/planos` | É do painel da Silvea, fora de qualquer clínica. A própria tela volta ao que era, e fica no histórico de lá. |
| `PUT /plataforma/clinicas/{id}/areas` | É do painel da Silvea, fora de qualquer clínica. A própria tela muda de novo, e fica no histórico de lá. Nada se desliga na clínica. |
| `POST /plataforma/clinicas/{id}/anotar` | É do painel da Silvea, fora de qualquer clínica. A própria tela muda de novo, e fica no histórico de lá. |
| `PUT /plataforma/clinicas/{id}/recursos/{modulo}` | É do painel da Silvea, fora de qualquer clínica. A própria tela muda de novo, e fica no histórico de lá. |
| `PUT /plataforma/recursos/{id}` | É do painel da Silvea, fora de qualquer clínica. A própria tela muda de novo, e fica no histórico de lá. |
| `PUT /plataforma/cobranca/{clinica}/{mes}` | É do painel da Silvea, fora de qualquer clínica. A própria tela muda de novo, e fica no histórico de lá. |
| `POST /plataforma/equipe` | É do painel da Silvea, fora de qualquer clínica. A própria tela muda de novo, e fica no histórico de lá. |
| `PATCH /plataforma/equipe/{id}` | É do painel da Silvea, fora de qualquer clínica. A própria tela muda de novo, e fica no histórico de lá. |
| `POST /plataforma/comunicados` | É do painel da Silvea, fora de qualquer clínica. A própria tela muda de novo, e fica no histórico de lá. |
| `POST /plataforma/comunicados/{id}/recolher` | É do painel da Silvea, fora de qualquer clínica. A própria tela muda de novo, e fica no histórico de lá. |
| `PATCH /plataforma/erros/{id}` | É do painel da Silvea, fora de qualquer clínica. A própria tela muda de novo, e fica no histórico de lá. |
| `PATCH /plataforma/regras/{id}` | É do painel da Silvea, fora de qualquer clínica. A própria tela muda de novo, e fica no histórico de lá. |
| `POST /plataforma/incidentes` | É do painel da Silvea, fora de qualquer clínica. Fecha com uma anotação de resolvido, e fica no histórico de lá. |
| `PATCH /plataforma/incidentes/{id}` | É do painel da Silvea, fora de qualquer clínica. A própria tela muda de novo, e fica no histórico de lá. |
| `POST /plataforma/incidentes/{id}/notas` | É do painel da Silvea, fora de qualquer clínica. Anotação não se apaga: errou, escreve outra. |
| `POST /plataforma/canais` | É do painel da Silvea, fora de qualquer clínica. A própria tela muda de novo, e fica no histórico de lá. |
| `PATCH /plataforma/canais/{id}` | É do painel da Silvea, fora de qualquer clínica. A própria tela muda de novo, e fica no histórico de lá. |
| `DELETE /plataforma/canais/{id}` | É do painel da Silvea, fora de qualquer clínica. Põe o canal de novo. Fica no histórico de lá. |
| `POST /plataforma/canais/{id}/provar` | É do painel da Silvea, fora de qualquer clínica. Só manda um aviso de teste. |
| `POST /plataforma/exportar` | É do painel da Silvea, fora de qualquer clínica. Não muda nada, e fica escrito quem levou o quê. |
| `POST /plataforma/registros-de-conselho/{clinica}/{id}` | É do painel da Silvea, fora de qualquer clínica. A própria tela marca de novo, e fica no histórico de lá. |
| `POST /plataforma/esperas/{clinica}/{id}/cancelar` | É do painel da Silvea, fora de qualquer clínica. A pessoa entra e pede a espera de novo, e fica no histórico de lá. |
| `DELETE /plataforma/sessoes/outras` | É do painel da Silvea, fora de qualquer clínica. Quem caiu entra de novo. |
| `DELETE /plataforma/sessoes/{id}` | É do painel da Silvea, fora de qualquer clínica. Quem caiu entra de novo. |
| `POST /plataforma/chaves` | É do painel da Silvea, fora de qualquer clínica. Cortar a chave é a volta. |
| `DELETE /plataforma/chaves/{id}` | É do painel da Silvea, fora de qualquer clínica. Cortada não volta: cria outra. A tela pede confirmação. |
| `POST /plataforma/clinicas/{id}/desconto` | É do painel da Silvea, fora de qualquer clínica. A própria tela muda de novo ou tira, e fica no histórico de lá. |
| `DELETE /plataforma/clinicas/{id}/desconto` | É do painel da Silvea, fora de qualquer clínica. Dá o desconto de novo, e fica no histórico de lá. |
| `PUT /plataforma/clinicas/{id}/limites` | É do painel da Silvea, fora de qualquer clínica. A própria tela muda de novo, e fica no histórico de lá. |
| `PUT /plataforma/planos/{id}/limites` | É do painel da Silvea, fora de qualquer clínica. A própria tela muda de novo, e fica no histórico de lá. |
| `POST /plataforma/gastos` | É do painel da Silvea, fora de qualquer clínica. Tirar o gasto é a volta. Fica no histórico de lá. |
| `PATCH /plataforma/gastos/{id}` | É do painel da Silvea, fora de qualquer clínica. A própria tela muda de novo, e o que já passou não muda. Fica no histórico de lá. |
| `DELETE /plataforma/gastos/{id}` | É do painel da Silvea, fora de qualquer clínica. Põe o gasto de novo. O que se repetia para, e os meses passados ficam. Fica no histórico de lá. |
| `PATCH /plataforma/implantacao/{clinica}` | É do painel da Silvea, fora de qualquer clínica. A própria tela muda de novo, e fica no histórico de lá. |
| `PATCH /plataforma/chamados/{id}` | É do painel da Silvea, fora de qualquer clínica. A própria tela muda de novo, e fica no histórico de lá. |
| `POST /plataforma/chamados/{id}/mensagens` | É do painel da Silvea, fora de qualquer clínica. A clínica já leu. Errou, escreve outra. Fica no histórico de lá. |
| `POST /plataforma/tarefas-da-equipe` | É do painel da Silvea, fora de qualquer clínica. Tirar a tarefa é a volta. Fica no histórico de lá. |
| `PATCH /plataforma/tarefas-da-equipe/{id}` | É do painel da Silvea, fora de qualquer clínica. A própria tela muda de novo, e fica no histórico de lá. |
| `DELETE /plataforma/tarefas-da-equipe/{id}` | É do painel da Silvea, fora de qualquer clínica. Põe a tarefa de novo. Fica no histórico de lá. |
| `POST /plataforma/provedores/{id}/provar` | É do painel da Silvea, fora de qualquer clínica. Só manda uma mensagem de teste a quem pediu. |
| `PUT /plataforma/provedores/{id}` | É do painel da Silvea, fora de qualquer clínica. A própria tela muda de novo. A senha apagada se cola outra vez. Fica no histórico de lá. |
| `PUT /plataforma/provedores/cobranca` | É do painel da Silvea, fora de qualquer clínica. A própria tela muda de novo. A chave apagada se cola outra vez. Fica no histórico de lá. |
| `POST /plataforma/provedores/cobranca/provar` | É do painel da Silvea, fora de qualquer clínica. Só pergunta se a chave serve. |
| `PUT /plataforma/provedores/nuvem/{id}` | É do painel da Silvea, fora de qualquer clínica. A própria tela muda de novo. O segredo apagado se cola outra vez. Fica no histórico de lá. |
| `POST /plataforma/provedores/nuvem/{id}/provar` | É do painel da Silvea, fora de qualquer clínica. Só pergunta se a credencial serve. |
| `POST /plataforma/clinicas/{id}/assinatura` | É do painel da Silvea, fora de qualquer clínica. Marcar leitura se desfaz na mesma tela, e o valor se muda de novo. Parar de cobrar não volta: a clínica assina outra vez. Devolver também não volta, e por isso pede o código e o motivo. Desistir do aumento é na mesma tela. Fica no histórico de lá. |
| `POST /plataforma/cupons` | É do painel da Silvea, fora de qualquer clínica. Parar o cupom é a volta: quem já digitou continua com ele. Fica no histórico de lá. |
| `PUT /plataforma/cupons/{id}` | É do painel da Silvea, fora de qualquer clínica. A própria tela muda de novo, e fica no histórico de lá. |
| `PUT /plataforma/banners/{lugar}` | É do painel da Silvea, fora de qualquer clínica. Desligar é a volta. Fica no histórico de lá. |
| `POST /plataforma/ligacoes/{id}/parar` | É do painel da Silvea, fora de qualquer clínica. Voltar é a volta, e a fila anda de onde parou. Fica no histórico de lá. |
| `POST /plataforma/ligacoes/{id}/voltar` | É do painel da Silvea, fora de qualquer clínica. Parar é a volta. Fica no histórico de lá. |
| `PUT /plataforma/clinicas/{id}/email` | É do painel da Silvea, fora de qualquer clínica. A mesma tela corrige de novo, com outro código. Os dois endereços recebem o aviso, e fica no histórico de lá. |
| `PUT /plataforma/notas/{clinica}/{mes}` | É do painel da Silvea, fora de qualquer clínica. A mesma tela troca ou tira o número. Fica no histórico de lá. |
| `DELETE /plataforma/abertura/interesses/{id}` | É do painel da Silvea, fora de qualquer clínica. Não volta: a pessoa deixa o e-mail no site outra vez. |
| `POST /interesse` | Só guarda um e-mail para avisar. Quem quiser sair pede à Silvea, que tira no painel. |
| `PUT /plataforma/abertura/porta` | É do painel da Silvea, fora de qualquer clínica. A própria tela fecha e abre de novo, e fica no histórico de lá. |
| `POST /plataforma/abertura/convites` | É do painel da Silvea, fora de qualquer clínica. Cortar o convite é a volta. Fica no histórico de lá. |
| `DELETE /plataforma/abertura/convites/{id}` | É do painel da Silvea, fora de qualquer clínica. Cortado não volta: cria outro. A clínica que já nasceu dele continua. |
| `POST /plataforma/abertura/pedidos/{id}/aprovar` | É do painel da Silvea, fora de qualquer clínica. Vira um convite, e cortar o convite é a volta. |
| `POST /plataforma/abertura/pedidos/{id}/recusar` | É do painel da Silvea, fora de qualquer clínica. A pessoa pede de novo, ou recebe um convite. Fica no histórico de lá. |
| `POST /plataforma/clinicas/{id}/teste` | É do painel da Silvea, fora de qualquer clínica. A própria tela muda de novo: estender o prazo devolve a clínica que ficou só leitura. Fica no histórico de lá. |
| `POST /abertura/comeco` | Abrir o link só conta a visita. Não há clínica ainda. |
| `POST /abertura/passo` | Só diz em que passo a pessoa está. Não há clínica ainda. |
| `POST /abertura/endereco` | Só confere se o endereço está livre. Não guarda nada. |
| `POST /abertura/cupom` | Só confere o código e mostra quanto fica. Não guarda nada. |
| `POST /abertura/criar` | A clínica nasce. O painel suspende ou encerra, e o histórico dela começa ali. |
| `POST /abertura/achar` | Só manda um e-mail a quem já entra na clínica. |
| `POST /abertura/pedido` | Só avisa a Silvea. Recusar tira da fila. |
| `PUT /assinatura/nota` | A própria tela troca de novo, e fica no histórico. |
| `PUT /assinatura/email` | Corrigir de novo é na mesma tela, enquanto ninguém confirmou. Depois, a Silvea corrige pelo painel. |
| `POST /assinatura/pagar` | Só abre a página de pagamento. Saiu sem pagar, nada acontece. |
| `POST /assinatura/conferir` | Só pergunta se o pagamento entrou. |
| `POST /assinatura/mudar/conta` | Só faz a conta da troca de plano. |
| `POST /assinatura/mudar` | A marcada se desiste na mesma tela. A que subiu já foi paga: mudar de novo é outra troca. |
| `DELETE /assinatura/mudar` | Mudar outra vez marca de novo. |
| `POST /termos/aceitar` | O aceite é prova, com a versão, a hora e quem aceitou. |
| `POST /assinatura/cupom` | Só guarda o cupom para quando assinar, e tirar é na mesma tela. |
| `DELETE /assinatura/cupom` | Digitar de novo guarda outra vez. |
| `POST /assinatura/portal` | Só abre a página do cartão e dos recibos. |
| `POST /chega/cobranca/stripe` | Quem avisa é o serviço de cobrança. Só apressa a conferência. |
| `POST /ajuda` | A Silvea já recebeu. Quem abriu marca como resolvido. |
| `POST /ajuda/{id}/mensagens` | A Silvea já leu. Errou, escreve outra. |
| `POST /ajuda/{id}/resolvido` | Escrever de novo abre outra vez. |
| `POST /plataforma/tropeco` | Só conta que a tela quebrou. Não muda nada de ninguém. |
| `POST /tropeco` | Só conta que a tela quebrou. Não muda nada da clínica. |
| `POST /modulos/{id}/pedir` | Só avisa a Silvea que a clínica quer usar. Nada muda até a resposta. |
| `POST /repetidos/recusar` | Dizer que são a mesma pessoa volta a comparar os dois. |
| `POST /pacientes/{id}/anexos/enviar` | Tem volta própria: excluir traz de volta, com quem e quando. |
| `PATCH /anexos/{id}` | O nome e o tipo do arquivo mudam de novo quando quiser. O arquivo não muda. |
| `POST /anexos/{id}/excluir` | Tem volta própria: excluir traz de volta, com quem e quando. |
| `POST /anexos/{id}/voltar` | Tem volta própria: excluir traz de volta, com quem e quando. |
| `POST /pacientes/{id}/exames` | Resultado não se apaga: retire com motivo e registre o certo. |
| `POST /exames/{id}/retirar` | Tem volta própria: o resultado retirado volta para a ficha. |
| `POST /exames/{id}/voltar` | Tem volta própria: retire de novo. |
| `POST /importacoes/enviar` | Só lê a planilha. Nada entra antes de confirmar. |
| `POST /importacoes/{id}/conferir` | Só confere a planilha. Nada entra antes de confirmar. |
| `POST /importacoes/{id}/confirmar` | A planilha inteira volta em /importacoes/{id}/desfazer. |
| `POST /importacoes/{id}/desfazer` | Já é a volta. Para trazer de novo, envie a planilha. |
| `POST /mudancas` | Só abre um lugar para os arquivos. Nada entra antes de confirmar. |
| `DELETE /mudancas/{id}` | Apaga os arquivos antes de entrarem. Para trazer, envie de novo. |
| `POST /mudancas/{id}/arquivos` | Só recebe os arquivos. Nada entra antes de confirmar. |
| `DELETE /mudancas/{id}/arquivos/{arquivo}` | O arquivo ainda não entrou: envie de novo. |
| `POST /mudancas/{id}/enviar` | Só recebe os arquivos. Nada entra antes de confirmar. |
| `POST /mudancas/{id}/ler` | Só lê e confere. Nada entra antes de confirmar. |
| `PATCH /mudancas/{id}/partes/{parte}` | Muda de novo quando quiser, antes de confirmar. |
| `POST /mudancas/{id}/nomes` | Muda de novo quando quiser, antes de confirmar. |
| `POST /mudancas/{id}/confirmar` | A mudança inteira volta em /mudancas/{id}/desfazer. |
| `POST /mudancas/{id}/desfazer` | Já é a volta. Para trazer de novo, envie os arquivos. |
| `POST /mudancas/{id}/amostra` | A própria tela muda ou apaga a resposta. |
| `POST /trazidos/{id}/conferir` | A própria tela liga e desliga. |
| `POST /alergias/{id}/conferir` | A própria tela liga e desliga. |
| `POST /pacientes/{id}/levar` | Só copia para um arquivo. Fica no histórico quem levou. |
| `POST /levar` | Só copia para um arquivo. Fica no histórico quem levou. |
| `POST /levar/senhas/{id}` | Só mostra a senha. Fica no histórico quem viu. |
| `PUT /clinica/fuso` | Escolha a hora de antes na mesma tela: o que está marcado volta junto. |
| `POST /contador` | Só copia para um arquivo. Fica no histórico quem levou. |
| `POST /entrar/ligar` | Segredo não se guarda para voltar. A pessoa liga e desliga na conta dela. |
| `POST /entrar/codigo` | Entrar não muda nada da clínica. |
| `POST /eu/fator` | Segredo não se guarda para voltar. A pessoa liga e desliga na conta dela. |
| `POST /eu/fator/confirmar` | Segredo não se guarda para voltar. A pessoa liga e desliga na conta dela. |
| `POST /eu/fator/desligar` | Segredo não se guarda para voltar. A pessoa liga e desliga na conta dela. |
| `POST /eu/fator/reservas` | Os códigos de antes deixam de valer. Peça outros quando quiser. |
| `POST /eu/aparelhos/esquecer` | O aparelho volta a ser lembrado no próximo acesso. |
| `POST /equipe/{id}/fator/zerar` | A pessoa liga de novo no próximo acesso, no aparelho dela. |
| `PUT /acessos/fator` | A própria tela liga e desliga a exigência, por cargo. |
| `POST /plataforma/entrar/ligar` | É do painel da Silvea, fora de qualquer clínica. Fica no histórico de lá. |
| `POST /plataforma/entrar/codigo` | É do painel da Silvea, fora de qualquer clínica. Fica no histórico de lá. |
| `POST /eu/certificado` | Só confere o arquivo. Nada muda antes de confirmar. |
| `POST /clinica/certificado` | Só confere o arquivo. Nada muda antes de confirmar. |
| `POST /eu/certificado/confirmar` | A chave não se guarda para voltar. Envie o arquivo de novo. |
| `POST /clinica/certificado/confirmar` | A chave não se guarda para voltar. Envie o arquivo de novo. |
| `DELETE /eu/certificado` | A chave não se guarda para voltar. Envie o arquivo de novo. |
| `DELETE /clinica/certificado` | A chave não se guarda para voltar. Envie o arquivo de novo. |
| `POST /eu/nuvem` | A autorização acaba sozinha no prazo, ou ao sair. Encerrar e autorizar de novo são na mesma tela. |
| `DELETE /eu/nuvem` | A autorização acaba sozinha no prazo, ou ao sair. Encerrar e autorizar de novo são na mesma tela. |
| `POST /eu/nuvem/papel` | Autorize de novo no celular: o próximo papel já sai assinado. |
| `POST /c/{codigo}` | Só confere o papel. Não muda nada da clínica. |
| `POST /contatos` | Entrou por engano: apague, com o motivo. |
| `PUT /contatos/{id}` | O contato volta de etapa, de texto e de responsável na própria ficha. A história dele fica. |
| `POST /contatos/{id}/etapa` | O contato volta de etapa, de texto e de responsável na própria ficha. A história dele fica. |
| `POST /contatos/{id}/passos` | A anotação faz parte da história. Errou, escreva outra. |
| `POST /contatos/{id}/paciente` | Tem volta própria: soltar separa o contato do paciente. |
| `POST /contatos/{id}/soltar` | Ligue de novo ao mesmo paciente. |
| `POST /contatos/{id}/apagar` | A pessoa pediu para sair: os dados dela somem de vez. |
| `PUT /origens/{id}` | O nome e o uso mudam de novo quando quiser. |
| `PUT /origens/{id}/gastos/{mes}` | O valor do mês muda de novo quando quiser. |
| `PUT /campanhas/{id}` | Rascunho: muda de novo até preparar. |
| `POST /campanhas/{id}/preparar` | Recolher tira da fila o que ainda não saiu. O que já saiu não volta. |
| `POST /campanhas/{id}/recolher` | Prepare de novo. |
| `PUT /clube/planos/{id}` | O plano muda de novo quando quiser. Quem já entrou fica com o preço que assinou. |
| `POST /clube/adesoes` | Tem volta própria, que cuida das mensalidades: cancelar e reabrir. |
| `PUT /clube/adesoes/{id}/pessoas/{paciente_id}` | Tire ou ponha a pessoa de novo. |
| `POST /clube/adesoes/{id}/renovar` | Tem volta própria, que cuida das mensalidades: cancelar e reabrir. |
| `POST /clube/adesoes/{id}/cancelar` | Tem volta própria, que cuida das mensalidades: cancelar e reabrir. |
| `POST /clube/adesoes/{id}/reabrir` | Tem volta própria, que cuida das mensalidades: cancelar e reabrir. |
| `POST /clube/adesoes/{id}/usos` | Tem volta própria: o uso desfeito volta para o saldo. |
| `POST /clube/usos/{id}/desfazer` | Já é a volta. Registre o uso de novo. |
| `POST /telas/ligar` | Desligue ou ligue de novo na lista de televisões. |
| `PATCH /telas/{id}` | O nome e o recado mudam de novo quando quiser. |
| `POST /telas/{id}/desligar` | Desligue ou ligue de novo na lista de televisões. |
| `POST /tv` | Só mostra o código na televisão. Nada muda antes de alguém ligar. |
| `POST /p/aqui` | Só abre o link de chegada. A chegada volta na agenda. |
| `PUT /planos-alimentares/{id}` | Rascunho: a volta é o desfazer da própria tela, antes de valer. |
| `PUT /visitas-tecnicas/{id}` | Rascunho: a volta é na própria tela, antes de fechar. |
| `POST /doses` | Só faz a conta. Nada fica gravado. |
| `POST /fichas/{id}/conta` | Só faz a conta na tela. Nada é gravado. |
| `POST /pacientes/{id}/calculos` | Só refaz as contas na tela. Nada é gravado. |
| `POST /aplicacoes/{id}/repetir` | Só monta o rascunho na tela. Nada é gravado. |
| `PUT /ligacoes/{id}` | Troque de novo ou desligue na própria tela. |
| `POST /ligacoes/{id}/testar` | Só prova. Não muda nada. |
| `POST /ligacoes/{id}/desligar` | O segredo antigo não volta: ninguém o tem. Faça outro. |
| `POST /ligacoes/chaves` | Corte a chave na própria lista. |
| `DELETE /ligacoes/chaves/{id}` | Chave cortada não volta: outro sistema pode já ter parado. Faça outra. |
| `POST /ligacoes/avisos` | Desligue ou apague na própria lista. |
| `PATCH /ligacoes/avisos/{id}` | Mude de novo na própria tela. |
| `DELETE /ligacoes/avisos/{id}` | O endereço e o segredo saem junto. Faça outro. |
| `POST /ligacoes/avisos/{id}/testar` | Só prova. Não muda nada. |
| `POST /ligacoes/avisos/{id}/segredo` | O antigo ainda vale por 24 horas. Depois, só o novo. |
| `POST /ligacoes/entregas/{id}/reenviar` | O que já saiu não volta. Quem recebe reconhece pelo número do aviso. |
| `POST /ligacoes/calendarios` | Apague o endereço na própria lista. |
| `DELETE /ligacoes/calendarios/{id}` | O endereço apagado não volta. Faça outro. |
| `POST /ligacoes/entrada/{id}/lida` | Só marca que alguém leu. |
| `POST /chega/{ligacao}/{segredo}` | É notícia de fora. O que ela muda na agenda espera uma pessoa decidir. |
| `POST /ligacoes/ia` | Desligue a IA na própria lista. |
| `POST /ligacoes/ia/entrada` | Desligue a IA na própria lista. |
| `POST /ligacoes/ia/pedidos/{id}/recusar` | Nada mudou. Se ainda precisar, a IA pede de novo. |
| `POST /oauth/passe` | É a IA renovando a entrada. Quem corta é a clínica, na lista. |
| `POST /oauth/sair` | A IA saiu por conta própria. Para voltar, ligue de novo. |
| `POST /aberta/contatos` | Apague na ficha do contato. |
| `POST /ponte/parear` | Corte a Ponte na tela Ligar aparelhos. |
| `POST /ponte/batida` | É o programa da clínica falando, sem ninguém da equipe no pedido. |
| `POST /ponte/pedidos/{id}` | É o programa da clínica falando, sem ninguém da equipe no pedido. |
| `PUT /ponte/instancias/{sha256}` | O exame que chega pode mudar de dono ou sair da ficha, na própria tela. |
| `POST /imagens/pontes/codigo` | O código vale dez minutos e uma vez só. |
| `POST /imagens/pontes/{id}/cortar` | Chave cortada não volta. Pareie de novo com outro código. |
| `POST /imagens/testar` | Só prova. Não muda nada. |
| `POST /atendimentos/{id}/video` | Encerre o vídeo. O atendimento continua aberto. |
| `POST /videos/{id}/sinais` | É o acerto entre os dois aparelhos, que se apaga sozinho. |
| `POST /videos/{id}/ouvir` | Só espera o recado do outro aparelho. |
| `POST /videos/{id}/comecou` | Anota a hora em que os dois se viram, e essa hora é do prontuário. |
| `POST /videos/{id}/encerrar` | Abra o vídeo de novo enquanto o atendimento estiver aberto. As duas conversas ficam na história. |
| `POST /p/video` | Só mostra quando a sala abre e o que se lê antes. |
| `POST /p/video/entrar` | O sim fica no prontuário, com o texto lido e a hora. A pessoa sai quando quiser. |
| `POST /p/video/sinais` | É o acerto entre os dois aparelhos, que se apaga sozinho. |
| `POST /p/video/ouvir` | Só espera o recado do outro aparelho. |
| `POST /p/video/foto` | O sim a uma foto fica anotado. O arquivo sai da ficha pela volta do próprio anexo. |
| `POST /p/video/sair` | Entre de novo enquanto a sala estiver aberta. |

## Rota nova
1. A escrita passa por `App::tx` e deixa uma linha em `auditoria`. Sem histórico, o banco recusa a mudança (`sem_historico`).
2. Tabela nova com dado de clínica: `select captura('tabela', ...)` na migração, ou uma linha com o porquê em `FORA_DO_DIARIO`.
3. Na `Area` da sua área: a ação com nome e peso, a frase da tabela e a rota.
4. Uma linha aqui e um `vai_e_volta` no teste.

O teste em `servidor/silvea/src/cobertura.rs` lê o código, o banco e este arquivo, e falha se faltar uma dessas partes.
