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

# Clínica médica, da compra ao dia a dia, 01/01/2027

O que vale agora, e o teste que prova.

| Regra | Prova |
|---|---|
| Nenhum teste depende do dia em que roda, e uma rodada à noite repete tudo em datas difíceis. | `datas.yml`, `ferramentas/ci/noutra-data.sh` |
| A clínica nasce no dia de Brasília, mesmo à noite, e o dinheiro é do dia da clínica, no fuso dela. | `plataforma`: `clinica_criada_a_noite_e_do_dia_de_brasilia`; `financeiro`: `o_dia_do_caixa_e_o_da_clinica_tarde_da_noite` |
| Escolher o dia funciona no dia 1º e no último do mês, e a pergunta com dia escrito lê o ano certo. | `web`: `dinheiro/quando.svelte.test.ts`, `pergunta/entende.test.ts` |
| Dia fechado se diz antes do toque em Marcar. | `web`: `agenda/curto.svelte.test.ts` |
| Da marcação ao caixa, gravando, no navegador. | `ferramentas/jornada.js` |
| Controlado, antibiótico e GLP-1 escritos pela marca saem na folha certa. Nome que o sistema não conhece só se assina com o tipo dito. | `clinico`: `marca_cai_na_folha_da_substancia`, `nome_desconhecido_so_se_assina_com_o_tipo_dito` |
| A receita leva um item por remédio, mesmo com dois na mesma frase. Remédio que sobra no jeito de tomar de outro não assina. | `web`: `receita/separa.test.ts`, `receita/receituario.svelte.test.ts` |
| Um PIN encerra e assina, com a lista do que sai. Recado não cobre os botões no celular. | `web`: `atendimento/saida.test.ts`, `nucleo/avisos.test.ts` |
| Alergia avisa por grafia, marca, família e associação. O que não se conhece é dito, e par sem parentesco fica quieto. | `clinico`: `as_trinta_e_oito_combinacoes_de_alergia_avisam`, `alergia_desconhecida_volta_marcada`, `trinta_pares_sem_parentesco_ficam_quietos` |
| Registro no paciente errado diz isso em cada página do papel. | `papel_do_registro_enganado_diz_em_cada_pagina` |
| O selo do prontuário é conferido sozinho, e nome e registro de quem encerrou ficam como eram no dia. | `clinico`: `selo_confere_e_acusa_o_que_mudou_por_fora`, `papel_antigo_guarda_o_nome_do_dia` |
| Evolução encerrada com certificado sai assinada. | `documentos`: `evolucao_encerrada_com_certificado` |
| Quem recebe no CPF aparece em recibo, segunda via, anual e estorno, e em nenhum outro papel. | `recibos`: `o_recibo_diz_quem_recebeu_e_os_outros_papeis_nao_levam_o_cpf` |
| A lista para o Receita Saúde parte do pagamento, menos a devolução. | `recibos`: `receita_saude_parte_do_que_entrou_menos_o_que_voltou` |
| Mês fechado do caixa não muda, e o acerto cai no mês aberto. Devolução depois do repasse sai de Já entrou. | `relatorios`: `cancelar_pagamento_de_mes_fechado_acerta_no_mes_aberto`, `devolucao_depois_do_repasse_sai_do_que_ja_entrou` |
| Desconto já recebido não se desfaz, e a recusa diz o caminho. | `financeiro`: `desconto_ja_recebido_diz_o_caminho` |
| Imposto retido pelo convênio é parte do pagamento: não é recusa nem baixa o repasse. | `financeiro`: `guias.rs` e testes do lote |
| Devolvida a primeira mensalidade, nada mais se cobra. Encerrar a clínica fecha a página de pagamento. | `plataforma`: `devolvida_a_primeira_nada_mais_se_cobra`, `encerrar_fecha_a_pagina_de_pagamento`, `pagamento_de_encerrada_para_e_alerta` |
| Quem não paga não gasta o limite de aberturas do dia, e preço que sobe espera trinta dias. | `plataforma`: `quem_nao_paga_nao_gasta_o_limite_do_dia`, `preco_de_quem_assina_sobe_com_trinta_dias` |
| O e-mail da compra se corrige, e só o de quem comprou. | `plataforma`: `o_email_da_compra_se_corrige_ate_confirmar`, `so_o_email_de_quem_comprou_se_troca_por_fora` |
| O total montado de uma planilha tem teto. | `planilha`: `o_total_montado_tem_teto` |
| A clínica leva o prontuário inteiro, fechado para quem não o lê. A resposta da pré-consulta só volta a quem pode ler. | `cadastro`: `o_prontuario_sai_fechado_para_quem_nao_o_le`; `documentos`: `a_resposta_do_paciente_nao_volta_por_um_link_da_recepcao` |
| O limite do botão do site é por rede e por clínica. Trocar o fuso não muda a hora combinada. | `ligacoes`: `uma_rede_insistindo_nao_fecha_a_pagina_das_outras`; `cadastro`: `trocar_a_hora_guarda_o_combinado` |
| Remédio no jeito de tomar de outro não se assina: folha, lote de Hoje e encerrar. O duvidoso pede confirmação, que fica guardada. | `clinico`: `remedio_no_jeito_de_tomar_de_outro_nao_se_assina`; `documentos`: `lote_nao_assina_remedio_no_jeito_de_tomar_de_outro` |
| Senha dada por outra pessoa não assina nem abre anotação sigilosa: a própria pessoa prova quem é. Registro de conselho pede PIN e motivo, e avisa quem atende. | `identidade`: `prova.rs`; `cadastro`: `dar_registro_a_alguem_pede_pin_e_motivo_e_avisa_quem_atende` |
| Ficha que já escreveu no prontuário é sempre da mesma conta, também no desfazer, e quem assina é quem está na ficha. Ligar ficha sem conta pede PIN, motivo e avisa. | `cadastro`: `ficha_que_ja_escreveu_nao_muda_de_conta`, `ligar_ficha_sem_conta_pede_pin_e_avisa_quem_atende`, `so_assina_quem_esta_na_ficha_agora` |
| Com a prova pendente, o prontuário fica fechado e a agenda segue. Sem nenhum meio, são três dias, com aviso a quem atende e Cancelar no painel. | `identidade`: `o_prontuario_abre_na_hora_com_o_pin_de_antes`, `sem_nenhum_meio_espera_tres_dias_com_aviso_a_todos`; `plataforma`: `a_silvea_ve_e_para_a_espera_de_um_pin` |
| A leitura de um arquivo tem teto por registro, linha e total, e a que não chega ao fim não recomeça para sempre. | `planilha`: `uma_linha_so_tem_teto_e_a_lista_repetida_tambem`; `cadastro`: `leitura_que_nao_chega_ao_fim_nao_recomeca_para_sempre` |
| Encerrar o acesso de alguém corta o que ele criou: chaves, IAs, calendários e aparelhos. | `identidade`: `deixou.rs`; `ligacoes`: `chave_de_quem_saiu_nao_abre` |
| A regra da senha é uma só na tela e no servidor. A espera cresce por conta e por rede, e aparelho conhecido passa. | `nucleo`: `senha`; `web`: `acesso/senha.test.ts`; `identidade`: `entrar.rs` |
| A prévia do desfazer pede a permissão do passo. A permissão de cada rota está escrita, e mudança aparece no teste. | `a_volta_de_um_passo_pede_a_permissao_do_primeiro`; `silvea`: `a_permissao_de_cada_rota_e_a_escrita` |
| Depósito de cópias fora não derruba o banco, e a vigia avisa. Voltar de versão e restaurar funciona. | `entrega/ensaio.sh` |
| Uma clínica não atrasa as outras nem gasta os e-mails delas. | `nucleo`: `quem_pede_demais_espera_na_propria_fila`; `plataforma`: `uma_clinica_nao_gasta_os_emails_das_outras` |
| Tarefa de fundo roda com o papel do painel. | `entrega/ensaio.sh` |
| O que o leitor da receita não entende aparece, e nunca vira número inventado: data, pressão, fração e dose por peso não são horário. O Assistente lê igual. | `clinico`: `so_preenche_o_que_entendeu_inteiro`, `ritmo_que_ninguem_segue_e_ritmo_que_parece_outro`; `web`: `receita/nada-some.test.ts`, `faz/mesmaleitura.test.ts` |
| O papel da receita leva a frase escrita letra por letra, e a dos campos é a que a tela mostrou. O total da caixa não vira dose. | `clinico`: `o_papel_leva_a_frase_da_pessoa_letra_por_letra`, `a_frase_dos_campos_e_a_do_papel_e_a_observacao_vai_embaixo`, `como_sai_diz_a_frase_e_o_que_falta_sem_gravar`, `o_total_e_o_que_a_frase_da_ou_nenhum` |
| O texto mudou: a receita se solta dele, e nem a folha, nem o encerrar, nem o lote assinam antes da escolha. | `clinico`: `o_item_se_solta_quando_a_frase_dele_muda`, `a_receita_se_solta_do_texto_que_mudou`; `documentos`: `lote_nao_assina_a_receita_que_o_texto_nao_diz_mais` |
| Remédio de uso semanal escrito para todo dia segura até o motivo. Reação contada em jeito comum segura, e a negada não. | `clinico`: `remedio_da_semana_todo_dia_segura`, `a_reacao_contada_segura_e_a_negada_nao` |
| Potássio rápido, dose muito alta e ferro em quem reagiu seguram na infusão. | `clinico`: `potassio_rapido_dose_de_cem_gramas_e_ferro_em_quem_reagiu_seguram` |
| O trecho do prontuário não sai no link da receita. Exame pedido sem "solicito" liga, e o já feito não. | `documentos`: `o_trecho_da_consulta_nao_sai_no_link_da_receita`; `web`: `atendimento/evolucao.test.ts` |
| Alergia escrita na consulta segura o PIN até ir para a ficha ou a pessoa dizer que não é dela. Negou e ninguém perguntou são duas coisas. | `web`: `atendimento/toque.svelte.test.ts`, `pecas/assina.svelte.test.ts`, `atendimento/alergia.test.ts` |
| Receita com ritmo que não existe pede justificativa escrita. Dois remédios num item, remédio abreviado ou mal escrito no texto de outro e rascunho do paciente errado não se assinam. | `clinico`: `intervalo_que_nao_existe_e_texto_que_nao_bate`, `remedio_abreviado_ou_mal_escrito_tambem_nao_passa`; `documentos`: `termo_do_paciente_errado_nao_recebe_assinatura` |
| O servidor relê a evolução antes de assinar: remédio citado que ficou fora da receita segura até a resposta, e alergia fora da ficha segura a assinatura até registrar ou dizer que é de outra pessoa. | `clinico`: `o_remedio_do_texto_que_ficou_sem_receita_e_perguntado`, `a_alergia_do_texto_segura_ate_registrar`, `a_alergia_de_outra_pessoa_se_responde_uma_vez` |
| Papel cancelado não sai limpo, e a folha de infusão suspensa diz que foi suspensa. | `cancelado_nao_sai_em_papel_limpo`, `infusao_suspensa_nao_sai_limpa` |
| Alergia da planilha entra na ficha, marcada para conferir, e coluna que faz falta não some calada. Célula vazia é "ninguém perguntou". | `cadastro`: `alergia_da_planilha_entra_na_ficha_e_coluna_importante_nao_some` |
| Problema novo ou mais grave avisa de novo, mesmo depois do "Já vi". | `plataforma`: `quem_ja_viu_sabe_quando_piora` |
| Restaurar prova a cópia com a versão antes de parar qualquer coisa. Batida que não chega tira o "Tudo certo". | `entrega/ensaio.sh` |
| Uma clínica nunca ocupa todas as conexões, e rota que lê muito está na lista. | `silvea`: `quem_le_muito_espera_a_vez` |
| Todo ano começa com os feriados nacionais fechados, e o que a clínica reabriu fica aberto. | `cadastro`: `todo_ano_comeca_com_os_feriados_fechados` |
| O desfazer dura dois anos. | `o_desfazer_dura_dois_anos` |
| A lista do Receita Saúde vem em páginas, e o arquivo leva só o que falta lançar. | `recibos`: `a_lista_do_receita_saude_vem_em_paginas`, `o_arquivo_da_receita_leva_o_que_falta_lancar` |
| Clínica que pagou aparece em Chegada com o passo em que parou, e vira alerta em três dias. O painel não lê paciente. | `plataforma`: `quem_pagou_pelo_site_aparece_na_chegada_e_avisa_se_parar`, `papel_da_plataforma_nao_le_a_clinica` |
| Quem recebeu é fato do dia do pagamento: adotar CNPJ no meio do ano não muda o que entrou no CPF, e o recibo anual se divide. | `0191_quem_recebeu.sql`; `recibos`: `o_que_entrou_no_cpf_continua_no_cpf_depois_do_cnpj`; `papel`: `o_ano_se_divide_por_quem_recebeu`; `cadastro`: `trocar_o_cnpj_pergunta_desde_quando` |
| Sem CNPJ, com dois médicos, recebe quem atendeu, com o CPF dele, em todo papel. Recibo antigo no nome de outro aparece, com o caminho. | `recibos`: `com_dois_medicos_recebe_quem_atendeu`, `recibo_no_nome_de_outro_aparece_e_se_refaz` |
| O resto do sinal vence no dia da consulta e anda com ela. Conta devolvida por inteiro não volta a cobrar sozinha. | `financeiro`: `o_resto_do_sinal_vence_no_dia_da_consulta`, `devolvida_por_inteiro_nao_volta_a_cobrar_sozinha` |
| Convênio sem preço combinado é falta, na tela e na guia, e nunca o preço do particular. | `financeiro`: `convenio_sem_preco_e_falta_e_nunca_o_do_particular`, `sem_valor_combinado_o_campo_sai_vazio_e_acusado` |
| O que o convênio pagou depois do repasse conta no convênio. Ocupação que não existe não vai na guia. | `o_que_voltou_depois_do_repasse_conta_no_convenio`, `so_vale_ocupacao_que_existe` |
| Cobrança da Silvea avisa por e-mail quem paga, uma vez por fato, e devolução que não passou nunca diz que o dinheiro volta. | `plataforma`: `a_cobranca_avisa_quem_paga_uma_vez_por_fato`, `devolucao_recusada_nao_diz_que_o_dinheiro_volta`, `o_plano_marcado_por_ultimo_fica` |
| O dia só fecha quando nada ficou aberto nem sem cobrança, com uma conta só para Hoje, Fechar o dia e Assistente. | `operacao`: `o_dia_so_fecha_quando_nada_ficou_aberto_nem_sem_cobranca` |
| O Assistente lê cem frases escritas antes, e o que só afirma vira cartão para conferir. O dia da semana é o próximo, por extenso. | `web`: `assistente/cem.test.ts`, `faz/conta.test.ts` |
| A busca de paciente acha com letra dobrada e pela data de nascimento, por índice. | `agenda`: `busca_com_letra_dobrada_e_data_de_nascimento` |
| Sem internet, o que foi escrito fica na tela. | `web`: `nucleo/fica.test.ts` |
| O registro do conselho fica inteiro, com traço, ponto e letra, na ficha, no papel e na assinatura. O que não se lê pergunta. | `web`: `cadastro/registro.test.ts`; `cadastro`: `o_registro_do_rio_fica_inteiro`; `nucleo`: `registro_escrito_numa_linha_nao_perde_pedaco` |
| Nada da planilha some nem se inverte: aba de fora diz o motivo, coluna sem nome conhecido vai para a ficha, e proibição nunca vira remédio em uso. Ficha parecida pergunta antes. | `web`: `importar/regra.test.ts`, `pacientes/trouxe.test.ts`; `cadastro`: `linha_parecida_pergunta_antes` |
| Clínica só para leitura, ou que ainda não pagou, destrava a tela e continua sem gravar. | `identidade`: `acessos.rs`; `plataforma`: `abertura.rs` |
| Os marcos dos dias 7, 14 e 30 dizem coisas diferentes, e o recusado não volta. | `web`: `primeiro/vez.test.ts` |
| Certificado em nuvem só assina com o da própria pessoa, em dia e não revogado, até o prazo ou a saída, e resposta adulterada não vira papel. | `documentos`: `so_serve_o_certificado_da_propria_pessoa_em_dia`, `resposta_adulterada_nao_vira_papel`, `acaba_no_prazo_ao_sair_e_nao_passa_para_outra_conta`; `web`: `certificado/pinNuvem.tela.test.ts` |
| Nenhum trecho que fala de tomar remédio se assina sem resposta: vai ao papel como foi escrito, ou a pessoa diz que não é para a receita. A tela e o servidor cortam o texto igual. | `clinico`: `nada_do_sorteio_some_nem_se_assina_sem_resposta`, `a_tela_e_o_servidor_cortam_igual` |
| Alergia escrita em qualquer texto da pessoa, daqui ou do outro sistema, segura receita, prescrição, infusão, renovação e lote até registrar ou dizer que não é dela. | `clinico`: `o_bloco_de_outro_sistema_se_le_linha_a_linha`, `a_renovacao_tambem_para_e_o_trocado_vira_linha`; `documentos`: `lote_nao_assina_com_alergia_escrita_fora_da_ficha` |
| A folha de veia confere o eletrólito por hora e por litro, em qualquer campo. | `clinico`: `folha_de_veia_confere_o_eletrolito_de_qualquer_campo` |
| A parte do médico bate com o que está recebido em qualquer ordem de receber, cancelar, devolver e fechar, com e sem CNPJ. | `financeiro`: `em_qualquer_ordem_a_soma_bate_com_cnpj`, `em_qualquer_ordem_a_soma_bate_sem_cnpj` |
| Trocar serviço, convênio ou quem atendeu depois de atendido refaz conta, guia e repasse, e diz antes o que muda. Com evolução de outra pessoa, quem atendeu não muda. | `agenda`: `convenio_trocado_depois_de_feito`, `a_previa_diz_antes_e_nao_grava`, `quem_atendeu_so_muda_sem_evolucao_de_outro` |
| Nota fiscal só do que entrou no CNPJ. | `recibos`: `rascunho_do_que_entrou_no_cpf_nao_sai` |
| Cada célula da planilha está num campo, no bloco trazido com o nome da coluna ou na lista mostrada antes. Duas pessoas parecidas nunca se juntam sozinhas. | `cadastro`: `cada_celula_de_planilhas_sorteadas_esta_em_algum_lugar`, `a_mudanca_inteira_nao_perde_celula`, `pai_e_filho_de_mesmo_nome_sao_dois` |
| O Assistente grava só o dia e a hora ditos; ocupado, pergunta. | `web`: `assistente/diadito.test.ts` |
| Quem foi convidado para atender põe o próprio registro, e a gerência vê de quem falta. | `cadastro`: `quem_foi_convidado_poe_o_proprio_registro`; `operacao`: `painel_diz_de_quem_falta_o_registro` |
| O primeiro dia acaba pelo que a clínica fez, e não pelo aparelho. | `identidade`: `o_primeiro_dia_acaba_pelo_que_a_clinica_fez` |
| Telefone com 0, operadora ou +55 na frente se lê de um jeito só. | `nucleo`: `telefone_se_le_de_um_jeito_so` |
| Atualização do banco interrompida no meio se repete sozinha e acaba num índice que vale. | `nucleo`: `indice_interrompido_e_refeito`, `toda_migracao_sem_transacao_diz_o_seu_indice` |
