# Auditoria

Aqui só entra o que está certo ou já foi consertado. Achado só conta com prova: um teste que falhava, ou a medida. Foram duas passadas em 25/12/2026, com as skills de `.claude/skills`: esta, no sistema inteiro até a migração 0110, e a primeira, até a 0088, mais abaixo.

## Assinatura e painel, até a migração 0168
| O que acontecia | Prova |
|---|---|
| A clínica em dia no cartão aparecia atrasada no painel entre o dia combinado e o dia da cobrança. | `0166_mensalidade_de_quem_assina.sql`; `plataforma`: `quem_paga_no_cartao_vence_no_dia_do_cartao` |
| O que a Silvea devolveu, ou o banco do cliente contestou, continuava como recebido no painel. | `plataforma`: `dinheiro_que_volta_sai_do_recebido` |
| Quem cancelava e assinava de novo no mesmo mês pagava duas vezes, e o painel contava uma. | `plataforma`: `duas_assinaturas_no_mesmo_mes_somam` |
| Encerrar a clínica no painel não parava a cobrança do cartão. Agora recusa e diz o que fazer antes. | `plataforma`: `nao_encerra_com_o_cartao_sendo_cobrado` |
| Dois aparelhos pedindo a primeira página juntos: um deles ouvia que não abriu. O fornecedor de mentira esperava, e o de verdade recusa. | `plataforma`: `dois_cliques_uma_pagina_so`, com o de mentira igual ao de verdade |
| Trocada a chave da cobrança por uma de outra conta, a clínica com cadastro na antiga não abria mais a página. | `plataforma`: `chave_de_outra_conta_nao_tranca_quem_ia_assinar` |
| A foto do sistema lia o dia inteiro de pulsos para dizer desde quando cada servidor está na versão. Com um mês guardado, de 750 ms para 2 ms. | `plataforma`: `a_foto_le_o_dia_poucas_vezes` |
| Uma página de pagamento sendo guardada e outra sendo pedida seguravam as duas tabelas em ordem trocada, e o banco derrubava uma. | `plataforma`: `dois_aparelhos_nao_se_trancam` |
| O painel mudava o valor no fornecedor, um aviso chegava no meio, e o que mudou não ficava escrito aqui. | `plataforma`: `o_que_o_painel_mudou_la_fica_escrito_aqui` |
| Com o banco fora do ar, o site não descansava depois da primeira falha: cada visita esperava até um segundo e meio, uma atrás da outra, em vez de mostrar logo o que já sabia | `a_pagina_sai_com_o_que_esta_no_painel` |
| Um caractere que o banco não guarda, num aviso de erro da tela, derrubava os outros erros do mesmo instante, e a lista de erros do painel ficava sem eles. Com o banco fora do ar por um momento, também se perdiam. | `nucleo`: `nada_de_ninguem_passa`; `plataforma`: `tela_conta_que_quebrou_sem_levar_ninguem`, `sem_o_banco_o_que_deu_errado_espera` |
| Os pedidos e as falhas do minuto em que o banco saía do ar sumiam da tela do sistema, que mostrava calma na hora do problema. | `plataforma`: `sem_o_banco_o_minuto_volta_para_a_conta` |
| Devolver ou contestar o cartão tirava do recebido o mês que a clínica tinha pago por fora, antes de assinar. Cada mês agora guarda quanto veio da cobrança automática, e só isso sai. | `0168_dinheiro_do_fornecedor.sql`; `plataforma`: `devolver_o_cartao_nao_tira_o_que_se_anotou_a_mao`, `a_marca_chega_ao_que_ja_estava_gravado` |

## Clínica, até a migração 0167

| O que acontecia | Prova |
|---|---|
| Dois aparelhos recebendo ao mesmo tempo o resto de uma conta que o convênio pagou a menos: o mesmo dinheiro entrava duas vezes no caixa | `dois_aparelhos_recebem_o_resto_uma_vez_so` |
| Convite, confirmação e retorno saíam para o telefone de quem a ficha diz que faleceu: a pergunta só existia na hora de criar a mensagem, e não na de aprovar nem na de mandar | `quem_faleceu_nao_e_chamado`, `quem_faleceu_nao_recebe_convite` |
| Dois aparelhos ligavam ao mesmo tempo duas rotinas para o mesmo assunto, ou o desfazer de um desligar trazia a segunda de volta, e o paciente recebia toda mensagem em dobro. O banco agora guarda uma só. | `duas_rotinas_iguais_nao_ligam_juntas`, `desfazer_nao_liga_duas_rotinas_iguais` |
| A pasta da vigilância não fechava nunca quando um paciente tinha "Paciente" no nome: a troca do nome andava em volta de si mesma até acabar a memória do servidor | `ficha_chamada_paciente_nao_prende_a_pasta` |
| Geladeira trocada por outra de mesmo nome entrava na pasta da vigilância no quadro da antiga, com a faixa de temperatura errada | `geladeira_trocada_por_outra_de_mesmo_nome_tem_o_seu_quadro` |
| Paciente com duas visitas no mesmo dia aparecia com as contas abertas nas duas linhas da saída, e a soma do que falta receber dobrava | `duas_visitas_no_dia_nao_dobram_o_que_falta` |
| O mesmo serviço duas vezes na ficha ou na tabela de preços do convênio dava erro interno, sem dizer o que corrigir | `financeiro`: `convenios.rs` |
| "Ok" no campo O que foi feito de uma ocorrência dava erro interno. Agora a tela diz que falta contar o que foi feito. | `vigilancia`: `vigilancia.rs` |
| O mesmo pedido enviado duas vezes ao mesmo tempo, ou duas gravações que se travaram, dizia "Nada foi salvo", mesmo com um dos dois guardado. Agora a tela tenta de novo sozinha, e a resposta é o que ficou. | `imagens`: `dois_toques_juntos_fazem_um_pedido_so` |
| Uma mensagem com o ano errado se guardava, e a lista de mensagens não abria mais para a clínica inteira. Na agenda, o último dia do calendário dava erro interno. | `operacao`: `mensagem_espera_a_hora_da_clinica`; `agenda`: `encaixe_diz_quem_atrasa` |
| A folha de infusão se assinava sem registro no conselho, que a receita e o documento já exigiam | `clinico`: `folha_sem_registro_no_conselho_nao_se_assina` |

## Sistema inteiro, até a migração 0110

### Cuidado
| O que acontecia | Prova |
|---|---|
| O aviso de alergia a remédio só comparava o nome. Agora conhece família, marca e jeito de escrever. As listas pedem leitura de um profissional de saúde. | `clinico`: testes de `avisos.rs` |
| O aviso de alergia a comida só via a mesma palavra: lactose não avisava queijo. | `nutricao`: testes de `avisos.rs` |
| Peso escrito na ficha errada, já marcado como engano, ainda ia para a conta da anestesia do animal. O mesmo engano contava na meta, na escala entre sessões e nos desenhos. | `0110_peso_da_ficha_certa.sql`; `veterinaria`, `areas` e `nutricao` |
| O papel da infusão saía com 0 gotas por minuto em volume pequeno. Agora sai em mL por hora. | `clinico` |
| A fórmula de energia da criança era usada fora do peso em que vale. | `nutricao` |

### Dinheiro, clube e campanhas
| O que acontecia | Prova |
|---|---|
| O Pix que entrou pelo extrato contava de novo quando a visita era recebida no balcão. | `financeiro`: `pix_do_paciente_que_ja_entrou_pelo_extrato_nao_entra_de_novo` |
| Recibo, papel do imposto de renda e nota de animal saíam em nome do animal. Agora é o tutor. | `recibos`: `do_animal_quem_paga_e_o_tutor` |
| A previsão de 90 dias não via as guias já entregues ao convênio. | `financeiro`: `guia_entregue_entra_na_previsao_no_dia_em_que_o_convenio_paga` |
| Plano mensal marcado depois da visita não tirava a cobrança dela. | `comercial`: `o_plano_marcado_depois_da_visita_tira_a_cobranca` |
| Sessão de pacote reaberta perdia o centavo que sobra da divisão, e o total da casa somava só 500 pacotes. | `financeiro`: `sessao_reaberta_nao_perde_o_centavo_que_sobra`, `a_soma_da_casa_conta_todos_os_pacotes` |
| O material do atendimento abaixava a conta do paciente no balcão. | `financeiro`: `material_do_atendimento_nao_abaixa_a_conta_do_paciente` |
| Quem nasceu em 29 de fevereiro não entrava na campanha de aniversário em ano comum. | `comercial`: `quem_nasceu_em_29_de_fevereiro_tambem_faz_anos` |

### Agenda, cadastro e mensagens
| O que acontecia | Prova |
|---|---|
| Na lista de outro sistema, o segundo animal do mesmo tutor era tomado pelo primeiro. | `cadastro`: `dois_animais_do_mesmo_tutor_entram_separados` |
| Parar ou mudar a série mexia em dias que já passaram. | `agenda`: `parar_a_serie_nao_mexe_no_que_ja_passou` |
| Trocar um encaixe com um horário normal podia ser recusado pelo teto do dia. | `agenda`: `a_troca_respeita_o_teto_e_a_chegada` |
| Quem respondia SAIR no WhatsApp seguia na campanha, e o sim retirado depois de aprovar não valia. | `ligacoes` |
| Uma clínica com a ligação parada segurava a fila de mensagens das outras. | `ligacoes` |
| Muitas mensagens saindo juntas prendiam, cada uma, uma conexão do banco à espera de outra: até 2 segundos parados. Agora o módulo é conferido antes de abrir a transação. | `ligacoes`: `clinica_parada_nao_segura_a_fila_das_outras`, de 1 falha em 3 para 15 certas seguidas |
| Passos atrasados de uma rotina viravam duas mensagens seguidas. | `operacao` |
| O nginx recusava o extrato e a imagem de exame pelo tamanho. | `silvea`: `entrega.rs`, e um nginx de verdade |

### Telas de cada profissão
| O que acontecia | Prova |
|---|---|
| Os modelos e as frases da consulta eram os do médico em todas as profissões. Agora cada uma tem os seus, que pedem leitura de alguém da área. | `web`: `atendimento/modelos.test.ts` |
| "Paciente", "consulta" e "recepção" estavam fixos em cerca de 90 lugares. | `ferramentas/volta.js`, em 15 pessoas |
| Sessão que vencia podia levar o texto não salvo. Agora ele fica guardado para quem escreveu, e a tela trava coberta. | `web`: `nucleo/sessao.test.ts` |
| O recado preto cobria o botão da janela aberta dentro da consulta. | medido no navegador, antes e depois |

### Conferido e certo
- **Uma clínica não alcança a outra.** `silvea/src/muros.rs` percorre as rotas do sistema: sem sessão e com a clínica vizinha, recusa; sem papel, só o que é da própria pessoa ou comum a todos.
- **Uma profissão não alcança a outra.** `areas/tests/profissoes.rs` cruza 16 ferramentas com todas as profissões, também na clínica que tem duas.
- **Acesso.** Só a Gerência dá um acesso que quem pede não tem. A espera do PIN cresce como a do segundo fator.
- **Dado de saúde por papel.** Recepção e financeiro não recebem evolução, alergia, exame, receita, vacina de gente nem nome de tratamento.
- **Regra que a máquina cobra.** 20 regras em `ferramentas/ci`, a cada envio, cada uma com a prova de que pega.

### Medida
Com 100 mil lançamentos: guias entregues na previsão, de 1198 para 9 ms; contas em aberto, de 47 para 8 ms; lista de 804 pacotes em 13 ms. Com 264 mil mensagens, a consulta da rotina foi de 209 para 10 ms. Trazer um arquivo de 62 MB usa 299 MB de memória, contra 643.

# Primeira passada, até a migração 0088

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

# Tela e operação, noite de 31/12/2026

| O que acontecia | Prova |
|---|---|
| Versão nova no ar com a aba aberta: no painel, na abertura e no celular do paciente a parte que faltava ficava em branco. Na clínica, a página recarregava sozinha mesmo com formulário preenchido. Agora se atualiza quando nada se perde, e avisa, com o botão, quando há texto. | `web`: `nucleo/pecaVelha.tela.test.ts`, e no navegador, com as peças retiradas do ar |
| Se a primeira peça da página não chegava, a tela ficava branca para sempre. Agora tenta de novo e, se não der, diz. | o mesmo teste, em `public/chega.js` |
| Internet que parava sem cair deixava o botão girando por minutos. Agora a leitura desiste em 20 segundos e tenta de novo, a escrita desiste em 60 e diz que pode ter valido. Resposta cortada no meio aparecia como falha nossa. | `web`: `nucleo/nucleo.test.ts` |
| Encerrar a consulta valia, a resposta se perdia e a janela ficava presa em "já foi encerrado". Agora mostra a consulta encerrada. | `web`: `atendimento/perdida.svelte.test.ts`, e no navegador, com a resposta cortada no caminho |
| Assinar de novo o adendo que tinha valido criava outro, que não sai do prontuário. | `web`: `atendimento/adendo.svelte.test.ts` |
| Um toque fora da janela, ou Esc, levava embora a ficha inteira que a pessoa tinha escrito. Agora pergunta uma vez. | `web`: `pecas/escrito.test.ts` |
| O acesso vence 12 horas depois de entrar. No meio de um formulário, a página trocava pela porta e o texto se perdia. Agora a tela se cobre, pede a senha e continua. O painel faz o mesmo. | `web`: `nucleo/sessao.test.ts`, e no navegador |
| Com o acesso vencido durante a consulta gravada, cada trecho de som seguinte ia para o lixo. Agora espera e sobe depois. | `web`: `nucleo/envio.test.ts` |
| Assinar de novo a receita ou a folha de infusão, e emitir de novo o documento, depois de uma resposta perdida, prendia a janela em "já foi assinada". A opinião do paciente também. | `web`: `receita/perdida.svelte.test.ts` |
| Envio de arquivo parava para sempre se a internet travasse ou se a resposta viesse cortada. | `web`: `nucleo/envio.test.ts` |
| Voltar do navegador com uma janela aberta trocava a tela por baixo e levava o texto. Agora fecha a janela, como em Esc. | `web`: `nucleo/rota.tela.test.ts`, e no navegador |
| Quem não fechou a tela durante uma troca de versão pedia peça que não existia mais. As da versão que sai ficam 15 dias em `pecas-de-antes`. | `silvea`: `site::a_troca_de_versao_nao_deixa_a_tela_em_branco`, e o ensaio |
| Voltar para a versão de antes: o servidor respondia "não mudou" para a página, pela data, e o navegador ficava com a página da versão que saiu. | `silvea`: o mesmo teste |
| Cada versão baixada ficava no disco do servidor para sempre. O `troca.sh` tira as de mais de 7 dias, menos a do ar e a de voltar. | `troca.sh` com Docker de mentira |
| O computador dormia, ou a rede mudava, e a Agenda ficava parada com cara de ao vivo. O sinal de vida agora chega à tela, que troca o fio sozinha e busca de novo. | `agenda`: `vivo::o_sinal_de_vida_chega_a_tela`; `web`: `nucleo/nucleo.test.ts` |
| O servidor saía do ar no meio de uma gravação, e a tela mandava de novo sem saber se já tinha valido. Agora só repete o que não duplica, e o resto pede para conferir. | `web`: `nucleo/nucleo.test.ts` |
| No painel, voltar do navegador com a janela escrita levava o texto embora. Agora fecha a janela, que pergunta antes. | `web`: `plataforma/voltar.tela.test.ts` |
| Virava a semana com a agenda aberta, e segunda-feira aparecia vazia; a tela do dia ficava em ontem. A semana nova vem sozinha, e quem estava em hoje continua em hoje. | `web`: `agenda/segue.svelte.test.ts` |
| Depois de sair, o botão de voltar de alguns navegadores devolve a página como estava, com a ficha na tela. A página percebe que ninguém está dentro e vai para a porta. | `web`: `nucleo/sessao.test.ts` |
| Em Receitas, em tela de 1280, todo nome da lista aparecia cortado, mesmo o curto. Em Contatos, o valor cortava o nome no cartão. Na Agenda, a hora cortava o nome na consulta de meia hora. O nome agora é o último a encolher. | `ferramentas/responsivo.js` acusa nome curto cortado, e foto em 1280 |
| Na tela escura, o botão do alto de uma tela ainda vazia tinha a letra da cor do fundo: não se lia "Nova ficha". | `ferramentas/robo.js --escura`, e contraste medido nas dez profissões |
| Nome comprido no celular: a idade sumia da lista de pacientes, e o nome passava por cima do botão ou da quantidade em Repasses, Estoque, Contatos, Planos, Tutores e Internação. | `ferramentas/responsivo.js` com um banco só de nomes compridos |
