# Auditoria

O que foi conferido com as skills de `.claude/skills` em 25/12/2026, no código até a migração 0088. Aqui só entra o que está certo ou já foi consertado. Achado só conta com prova: um teste que falhava, ou a medida.

## Consertado

| O que acontecia | Prova |
|---|---|
| Pedaço de som que chegava junto do apagar deixava o texto da conversa guardado. Agora um espera o outro. | `ia`: `pedaco_que_chega_junto_do_apagar_nao_fica` |
| Depois de devolver parte de um pagamento, a nota pelo que ficou não saía, e o rascunho antigo saía pelo valor cheio. | `recibos`: `nota_de_pagamento_devolvido_em_parte_sai_pelo_que_ficou` |
| No clube, quem entrou no dia 29, 30 ou 31 não tinha o uso contado no último dia de mês curto. | `comercial`: `o_dia_de_hoje_esta_sempre_no_periodo_contado` |
| Evolução marcada como engano ainda contava como presença entre as sessões, e tirava o horário da história do paciente. | `areas`: `entre_sessoes_nao_conta_a_evolucao_marcada_como_engano`; `agenda`: `horario_volta_a_historia_quando_a_evolucao_foi_engano` |
| As mesmas duas consultas liam todos os atendimentos da clínica. Com 132 mil, a parte dos horários foi de 225 ms para 7 ms. | `explain analyze` como `silvea_app` |

## Conferido e certo

- **Quem pode o quê.** Toda tabela com `clinica_id` tem a trava de linha, forçada. Função do banco que roda como dono fixa o caminho e olha a clínica. No painel, pedido que grava pede o papel certo, menos o que só mexe na sessão da própria pessoa. A anotação sigilosa e o mapa das relações só abrem para quem escreveu, também ao desfazer.
- **Duas pessoas ao mesmo tempo.** Caixa, repasse, orçamento, estoque, clube, agenda, atendimento e receita: versão no `where`, trava na linha ou regra no banco.
- **Pedido repetido.** O id vem de quem cria, e repetir devolve o que já foi feito.
- **Avisos.** Saem dentro da transação: se ela volta, o aviso não sai.
- **Conversa com serviço de fora.** Toda chamada tem prazo, e nenhuma acontece com transação aberta. Nota sem resposta fica como incerta até o governo responder.
- **Registro do servidor.** Erro do banco vai com o código e a regra, sem o valor. Rota vai com o desenho, sem o id.
- **Dia e hora.** As consultas usam o fuso da clínica.
- **Listas.** As que têm página seguem por cursor e desempatam pelo id.
- **Migrações.** São só acréscimo, e o CI sobe as novas por cima do banco de antes.
- **Contas de dinheiro.** Em `financeiro/src/dinheiro.rs`, trocar um sinal de cada vez (49 trocas) mostrou 10 que nenhum teste da conta pegava. Com os testes novos sobram duas, que não mudam o resultado.
- **Certificado e assinatura.** Tirar uma regra de cada vez (10, em `certificado.rs` e `cms.rs`) mostrou 8 que nenhum teste pegava. O código estava certo; com os testes novos, as 10 são acusadas.

## Medida
Um banco com 20 mil pacientes, 150 mil horários e 132 mil atendimentos numa clínica só, com o programa sem otimizar e a máquina dividida com outros trabalhos. Das 90 consultas que a gerência abre, 83 responderam em até 60 ms, na pior de três voltas. As mais lentas ficaram entre 270 e 370 ms: o papel da agenda, a pasta da Vigilância e o relatório do dia.
