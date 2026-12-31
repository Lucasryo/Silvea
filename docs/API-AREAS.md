# Áreas da saúde: contrato

Médica não é a única clínica. Cada área muda **quatro coisas**: a palavra que a tela usa, a ficha que se preenche, as ferramentas do atendimento e o papel que sai. O resto (agenda, dinheiro, equipe, desfazer) é o mesmo sistema. Vale tudo de `API.md` e `CONSTRUCAO.md`: `clinica_id`, `proteger()`, `App::tx`, vizinho, versão, `x-passo`, histórico.

Servidor em `servidor/crates/areas` (`0071_areas.sql`), `servidor/crates/nutricao` (`0075_nutricao.sql`, `0081_nutricao_fora.sql`) e `servidor/crates/veterinaria` (`0076_veterinaria.sql`), lista fixa em `nucleo::areas`. Telas em `web/src/areas`.

## Quais
`medica`, `odonto`, `nutricao`, `veterinaria`, `psicologia`, `fisioterapia`, `fono`, `terapia_ocupacional`, `estetica`, `podologia`. Quem escolhe é a Silvea, no painel, na hora da venda (`PUT /plataforma/clinicas/{id}/areas`, em `API-GESTAO.md`): a clínica só usa. Junto vai o `jeito` de trabalhar, `sozinho` ou `equipe`. O profissional tem a sua área, pelo conselho (CRM, CRO, CRN, CRMV, CRP, CREFITO, CRFa, CRBM, COREN), e a gerência pode dizer outra, desde que a clínica a tenha. Fora das da clínica, vale a principal.

| Rota | O que faz |
|---|---|
| `GET /areas` | `{itens: [{id, nome, texto, conselho, modulos: [id], escolhida}], ordem: [ids escolhidos, o principal primeiro], palavras: {um, uns, este, novo, responsavel}, minha: id ou null, mais: [id], jeito, versao}`. `palavras` é da área principal, a primeira escolhida: `paciente`, `pacientes`, `este paciente`, `Novo paciente`; em veterinária `animal`, `animais`, `este animal`, `Novo animal` e `responsavel: "tutor"`. `minha` é a do profissional que está na sessão: a que a gerência disse, ou a do conselho; CREFITO serve a duas, e vale a primeira que a clínica tem. Área que a clínica não tem não vale: fica a principal. `mais` são as escolhidas depois da principal. `versao` é 0 para quem nunca escolheu. Quem tem GerenciarUsuarios recebe também `profissionais: [{id, nome, conselho, area, dita}]`, e `dita` é a que a gerência escreveu |
| `PUT /profissionais/{id}/area` [GerenciarUsuarios] `{area ou null}` | 204. Nulo volta ao que o conselho diz. 422 `area_desconhecida`, `fora_da_clinica` |

A clínica nova nasce com os atendimentos da área (`tipos_iniciais`, em `nucleo::areas`), sem preço. Trocar a área depois não mexe neles.

| Área | Nasce com |
|---|---|
| `medica`, `odonto` | Consulta, Retorno, Procedimento |
| `nutricao` | Primeira consulta, Retorno, Medidas |
| `veterinaria` | Consulta, Retorno, Vacina, Cirurgia |
| `psicologia` | Primeira conversa, Sessão, Sessão por vídeo |
| `fisioterapia`, `fono`, `terapia_ocupacional` | Avaliação, a Sessão com o nome da área, Reavaliação |
| `estetica` | Avaliação, Aplicação, Cuidado da pele, Retorno |
| `podologia` | Avaliação, Podologia, Retorno |

## O que é de cada profissão
Agenda, cadastro, documentos, dinheiro, equipe, segurança e cópias são de todas. O resto tem dono: cada módulo diz em `areas` (`nucleo/src/modulos.rs`) as profissões a que serve.
- Módulo de outra profissão não funciona nem ligado: a rota responde 403 `modulo_desligado`, e `/eu` não o lista. Trocar o tipo da clínica guarda as escolhas e o que foi escrito, e elas voltam com a profissão.
- No painel, ligar módulo de outra profissão dá 409 `de_outra_area`, e ele nem aparece na ficha da clínica.
- Receita de remédio é de quem receita: médica, odonto e veterinária. A psicologia usa as mesmas rotas para prescrever cuidado (`cuidado: true`): prática, exercício, orientação e encaminhamento, nunca remédio. Nas outras a tela não abre, e criar ou assinar dá 409 `nao_receita`. A receita que já existia continua lida.
- Clínica com duas profissões soma as duas, e cada pessoa que atende alcança só as ferramentas da própria. Quem não atende, como a enfermagem e a gerência, alcança as da clínica, com o papel que tem. Trocar a profissão de alguém vale no pedido seguinte. Módulo novo de profissão nasce com `.de(...)`.

## Fichas da área (módulo `modelos_especialidade`)
Uma peça só para antropometria, sinais do animal, dor, amplitude, força e escalas. A definição mora no servidor (`areas::fichas`), e a tela desenha pelo que ela diz.

`Ficha`: `{id, area, nome, texto, partes: [{nome, campos: [{id, nome, curto, tipo, unidade, min, max, casas, opcoes: [{v, t}], ajuda}]}], contas: [{id, nome, unidade, casas, formula, fonte}], linhas: [id que vira gráfico]}`. `tipo`: `numero`, `escolha`, `escala` (0 a 10), `lado` (direito e esquerdo no mesmo campo), `texto`. `formula` é o nome da conta em palavras, e `fonte` a referência publicada: a tela sempre mostra as duas.
A `Ficha` traz ainda `areas: [id]`, `credito` (o que a licença da escala manda mostrar, ou null), e o campo pode trazer `comum: [{especie, de, ate, fonte}]`, a faixa publicada. A `Avaliacao` traz `pode_mudar` e `avisos: [texto]`. Conta de faixa volta em texto; as outras, em número.
Medida, linha do gráfico e conta de ficha de outra profissão não saem: não vêm na lista, e pedir por ela dá 422 `outra_area`.
Recusas de todas as ferramentas daqui: 422 `ficha_desconhecida`, `campo_desconhecido`, `fora_da_faixa`, `vazia`, `data_futura`, `texto_longo`; 409 `versao_antiga`. Toda lista anda por `cursor`, de 30 em 30. Mudança avisa ao vivo com `mudou` `{tipo, id do paciente, versao}`, `tipo`: `avaliacao`, `vacina`, `tratamento`, `aplicacao`. A anotação sigilosa não avisa.

| Rota | O que faz |
|---|---|
| `GET /fichas?area` [VerProntuario] | `{itens: [Ficha]}`, só as de quem pede. `enfermagem: true` marca as que a enfermagem também preenche: `sinais`, `antropometria` e `sinais_animal` |
| `GET /pacientes/{id}/avaliacoes?ficha&cursor` [VerProntuario] | `{itens: [{id, ficha, quando, por, valores: {campo: v}, contas: {conta: v}, faltou: {conta: "o que falta para calcular"}, nota, atendimento_id, versao}], cursor}`, da mais nova |
| `POST /pacientes/{id}/avaliacoes` [EditarProntuario, ou ChecarInfusao nas fichas da enfermagem] `{id?, ficha, quando?, valores, nota?, atendimento_id?}` | 201. O servidor confere faixa e faz as contas; a tela só mostra. 422 `fora_da_faixa` diz o campo. Nos sinais de animal, o que nenhum da espécie alcança é 422 `medida_impossivel`, e o que é estranho para a espécie ou muito diferente do último peso é 409 `confira_medida`, que passa com `conferido: true`. As faixas são largas e moram em `nucleo/src/bicho.rs` |
| `PATCH /avaliacoes/{id}`, `DELETE /avaliacoes/{id}` `{versao, ...}` | O `PATCH` também aceita `conferido`, e só confere o número que mudou. Só quem fez, e enquanto o atendimento não encerrou. Sem atendimento, vale por um dia. Depois, faz outra. 409 `ja_encerrado`, `passou_um_dia` |
| `POST /fichas/{id}/conta` [EditarProntuario] `{paciente_id, valores}` | `{contas, faltou, fora: {campo: "o que não vale"}, avisos}`. Não grava: é a conta ao vivo, e um campo pela metade não derruba os outros |
| `GET /pacientes/{id}/avaliacoes/linhas?ficha` [VerProntuario] | `{linhas: [{id, nome, unidade, pontos: [{em, v}]}]}`, até 60 pontos |

Fichas do começo:
- `antropometria` (nutrição, médica): peso, altura, cintura, quadril, braço, panturrilha, dobras (tríceps, bíceps, subescapular, suprailíaca, abdominal, coxa, peitoral, axilar média). Contas: IMC, cintura por altura, cintura por quadril, gordura por dobras (Jackson e Pollock, 3 e 7 dobras, com Siri), massa magra, gasto de repouso (Mifflin e St Jeor), gasto do dia (nível de atividade).
- `sinais_animal` (veterinária): temperatura, frequência cardíaca e respiratória, enchimento capilar, mucosas, hidratação, escore corporal de 1 a 9, peso. Faixa do que é comum por espécie só com fonte publicada; sem fonte, não mostra.
- `dor_e_movimento` (fisioterapia): dor de 0 a 10, articulação, movimento, graus dos dois lados, força de 0 a 5.
- `phq9` e `gad7` (psicologia, médica): as perguntas, a soma e a faixa publicada. A pergunta 9 do PHQ-9 acima de zero mostra um aviso para conversar agora, sem diagnóstico.
- `fala_e_degluticao` (fono), `atividades_do_dia` (terapia ocupacional), `pe` (podologia), `pele` (estética).
Só entra escala de uso livre. Na dúvida, fica fora e vai para a lista do que falta.

- `gestacao` (médica): última menstruação, ultrassom (dia, semanas e dias) e o dia em que terminou. Sem contas na ficha: as semanas saem em Contas da consulta.
`tipo` `dia` é uma data, `2026-12-21`.

## Contas da consulta (módulo `calculos`)
A conta pronta com o que já está na ficha. As fórmulas moram em `areas/src/calculos/formulas.rs`, com a referência de cada uma, e a tela só mostra. Só lê e só faz conta: guardar o número é `POST /pacientes/{id}/avaliacoes`.

| Rota | O que faz |
|---|---|
| `GET /pacientes/{id}/calculos` [VerProntuario] | `{contas: [Conta], fora: {}}`, com o cadastro, a última medida e a última creatinina |
| `POST /pacientes/{id}/calculos` [VerProntuario] `{valores: {campo: v}}` | O mesmo com os números trocados na tela. `null` tira o número da conta. `fora: {campo: "o que não vale"}`. Não grava, e vai no corpo porque é dado de saúde |

`Conta`: `{id, nome, metodo, resultado: {valor, texto, unidade} ou null, mais: [{nome, texto}], usou: [Campo e {valor, texto, de, em, velho}], falta: [Campo e {porque, opcional}], nao_vale, avisos: [texto], regua: {itens: [{nome, curto, diz, de, ate}], em, fonte} ou null, formula, fonte: {texto, url}, ressalva, frase, no_tempo: [{em, v}]}`. `Campo`: `{id, nome, tipo: numero, dia, sexo ou base, unidade, min, max, casas, ficha}`; `ficha` é onde ele se guarda. `de`: `cadastro`, `ficha`, `exame` ou `agora`. `velho` é "há 7 meses" quando passou do prazo de conferir. `nao_vale` diz por que a fórmula não serve para esta pessoa, e aí não sai número.

| Área de quem pede | Contas |
|---|---|
| `medica` | `filtracao` (CKD-EPI 2021 no adulto, Schwartz de 2009 de 1 a 16 anos), `depuracao` (Cockcroft e Gault), `imc`, `superficie` (Mosteller), `gestacao` |
| `nutricao` | `imc`, `gasto_crianca` (FAO, OMS e UNU, 1 a 17 anos) |
| `fisioterapia` | `caminhada` (Britto e outros, 2013), `frequencia` (CDC) |
| `veterinaria` | `superficie_animal`, `repouso_animal`, só cão e gato |

Regras:
- A lista é da área de quem pede. Campo de outra profissão no pedido é ignorado, e profissão sem conta recebe lista vazia.
- Fora de quem o estudo mediu, não sai número. Com gestação andando na ficha, filtração, depuração e a faixa do IMC se calam.
- Creatinina: item de exame com esse nome, sem ser da urina, depuração ou relação, em mg/dL ou µmol/L. Sem unidade não entra, e o exame antigo não passa por atual. A idade é a do dia do exame.
- Prazo de conferir, que é regra nossa e espera leitura de profissional: peso do adulto 180 dias, do menor de 20 anos e do animal 30; altura do adulto 5 anos, do menor 90 dias; creatinina 90. Medida de menor com mais de 180 dias não entra na conta.
- Paciente intersexo, ou sem sexo no cadastro: a fórmula só tem duas versões, e quem atende escolhe qual usar.
- Escala ou tabela só entra com uso livre comprovado. As curvas de crescimento da OMS ficam fora até haver autorização.

## Para casa (módulo `para_casa`)
O que a pessoa faz entre um encontro e outro: exercício, tarefa, diário alimentar, cuidado em casa, remédio do animal. A equipe passa, a pessoa marca no celular, sem senha, e o consultório vê.

`Programa`: `{id, paciente_id, nome, situacao: andando | encerrado, de, ate ou null, itens: [Item], recado, encerrado_em, criado_em, por: {id, nome}, versao, resumo}`.
`Item`: `{id, tipo: fazer | registrar, nome, como, quantas ("3 vezes de 12"), dias: [0 a 6, 0 é domingo] ou vazio para todo dia, vezes_por_dia: 1 a 6, pergunta: null | dor | humor | livre, desde}`. `desde` é do servidor: o dia em que este combinado começou a contar. Mude o texto e ele fica; mude os dias ou as vezes e a conta daquele item recomeça.
`resumo`: `{feitos_7d, esperados_7d, ultimo_em, dor_media_7d ou null, humor_media_7d ou null}`. São os sete dias que terminam hoje, ou no fim do programa. O que ainda dá para fazer hoje não conta como falta.

| Rota | O que faz |
|---|---|
| `GET /pacientes/{id}/para-casa?cursor` [VerProntuario] | `{itens: [Programa], cursor}`, do mais novo |
| `POST /pacientes/{id}/para-casa` [EditarProntuario] `{id?, nome, de?, ate?, itens, recado?}` | 201 `Programa`. Sem `de`, começa hoje. Item sem `id` ganha um |
| `PUT /para-casa/{id}` [EditarProntuario] `{versao, nome, de, ate, itens, recado}` | O programa inteiro. Mande o `id` de cada item que fica. 409 `encerrado` |
| `POST /para-casa/{id}/encerrar` `{versao}`, `POST /para-casa/{id}/retomar` `{versao, ate?}` [EditarProntuario] | Encerrado, o link do celular não abre. Retomar conta de hoje em diante. 409 `encerrado`, `andando`, `data_passou` |
| `GET /para-casa/{id}/registros?cursor` [VerProntuario] | `{itens: [{id, item_id, item, pergunta, dia, quando, vez, nota: 0 a 10 ou null, texto ou null}], cursor}`, do mais novo. O nome é o da hora em que a pessoa marcou |
| `GET /para-casa/modelos?area`, `POST /para-casa/modelos` `{id?, area?, nome, itens, recado?}`, `DELETE /para-casa/modelos/{id}` [EditarProntuario] | Modelos da clínica, sem paciente: `{itens: [{id, area, nome, itens, recado, por, versao}]}`. Com `area`, vêm os dela e os que servem a todas. Até 100 |

422: `sem_item`, `itens_demais` (20), `item_repetido`, `dia_invalido`, `fora_da_faixa`, `texto_longo`, `datas_trocadas`, `data_invalida`, `area_desconhecida`, `modelos_demais`. O mesmo `id` de novo devolve 200 com o que já existe.

No celular do paciente (`/p`), assunto `para_casa`: `POST /links {assunto: "para_casa", assunto_id: o programa}` [VerProntuario], com ele andando (409 `encerrado`). Vale até o programa acabar, no máximo 90 dias. `POST /p/abrir` devolve `para_casa: {nome, recado, de, ate, dia, por: {nome, conselho}, hoje: [{id, tipo, nome, como, quantas, vezes_por_dia, pergunta, marcas: [{id, vez, quando, nota, texto}]}], semana: [{dia, feitos, total}], proximo_dia ou null}`.
- `POST /p/para-casa/marcar` `{id?, item_id, vez?, nota?, texto?, dia?}` e `POST /p/para-casa/desmarcar` `{id}` devolvem esse mesmo `para_casa`, já mudado. Mande `id` da tela: o toque repetido não conta duas vezes. Sem `vez`, é a próxima que falta. Mande `dia`, o que a tela mostrava: 409 `virou_o_dia` quando já é outro.
- `nota` só onde a pergunta é `dor` ou `humor`. Item `registrar` pede texto ou nota (422 `falta_texto`): é o diário alimentar. 422 `sem_nota`, `fora_da_faixa`, `texto_longo` (600); 409 `ja_marcado`, `nao_e_de_hoje`, `marcas_demais`.
- Desmarcar é só no mesmo dia. O consultório deixa de ver, e o banco guarda.
- Cada toque avisa ao vivo com `mudou` `{tipo: "para_casa", id do paciente, versao}`.

## Metas do tratamento (módulo `sessoes_fisio`)
Em clínica de mais de uma profissão, quem atende só alcança tratamento, meta, sessão, programa de casa e modelo da própria área. O da outra não vem na lista e responde 404; criar ou guardar com a área da outra é 422 `outra_area`. O que nasce sem `area` leva a de quem fez. Quem não atende vê os da clínica.

Aonde a pessoa quer chegar, medido. Ficam dentro do tratamento, e cada `Tratamento` traz `metas: {total, alcancadas}`, sem as deixadas para trás.

`Meta`: `{id, tratamento_id, nome, comeco ou null, alvo, agora ou null, unidade ou null, situacao: andando | alcancada | deixada, chegou, passos: [{id, quando, valor, agora ou null, nota, por, atendimento_id}], versao}`. `comeco`, `alvo` e `agora` são todos número ou todos texto curto. `agora` é o da última medida, ou o que a pessoa escreveu depois dela. `chegou` só avisa que o número passou do alvo: quem muda a situação é a pessoa. `passos` são os 60 mais novos, em ordem.

| Rota | O que faz |
|---|---|
| `GET /tratamentos/{id}/metas` [VerProntuario] | `{itens: [Meta]}`, as deixadas no fim |
| `POST /tratamentos/{id}/metas` [EditarProntuario] `{id?, nome, comeco?, alvo, agora?, unidade?}` | 201 `Meta`. Até 8 por tratamento, sem contar as deixadas: 422 `metas_demais`. 409 `terminado` |
| `PATCH /tratamentos/metas/{id}` [EditarProntuario] `{versao, nome?, comeco?, alvo?, agora?, unidade?, situacao?}` | Trocar de número para texto depois de medir: 409 `ja_tem_passo` |
| `POST /tratamentos/metas/{id}/passos` [EditarProntuario] `{id?, valor, agora?, nota?, quando?, atendimento_id?}` | 201 `Meta` inteira. Em meta de número, `valor` é a medida. Em meta de texto, vai de 0 a 10, quanto do caminho já foi, e `agora` diz em palavras. 409 `meta_fechada`, `ja_encerrado`. Atendimento de outra pessoa: 404 |
| `DELETE /tratamentos/metas/{id}/passos/{passo}` [EditarProntuario] | 200 `Meta`. Só quem mediu (403) e no mesmo dia (409 `passou_o_dia`) |

422 `misturado`, `sem_alvo`, `fora_da_faixa`, `texto_longo`, `data_futura`. Aviso ao vivo `tratamento`. O caminho é `/tratamentos/metas` porque `/metas` já é das metas de dinheiro da clínica.

## Nutrição (módulo `nutricao`)
Catálogo aberto em `banco/catalogo/alimentos.tsv`, gravado pelo `silvea migrar`, com a fonte escrita em cada linha. A TBCA da USP pede licença paga para uso em sistema: fica fora. A clínica soma os próprios alimentos.

`Alimento`: `{id, nome, grupo, fonte, por_100g: {kcal, proteina, carbo, gordura, fibra, sodio, ...}, medidas: [{nome, gramas}], proprio}`. Nutriente que a fonte não mediu vem ausente, nunca zero.

`PlanoAlimentar`: `{id, paciente_id, nome, situacao: rascunho | valendo | encerrado, meta: {kcal, proteina, carbo, gordura} ou null, refeicoes: [{id, nome, hora, itens: [{id, alimento_id, nome, gramas, medida, quantidade, trocas: [{alimento_id, nome, gramas, medida, quantidade}]}], nota}], orientacoes, de, ate, somas: {total, refeicoes: {id: soma}, sem_dado: [nutriente]}, alimentos: [Alimento], avisos: [{refeicao_id, item_id, alimento, por, alergia}], por, versao}`. `alimentos` são os que o plano cita, uma vez cada um, para a tela somar linha a linha enquanto a pessoa muda; no plano que já vale, com os números congelados.

| Rota | O que faz |
|---|---|
| `GET /alimentos?busca&grupo&cursor` [VerProntuario] | Pelo começo de qualquer palavra, sem acento. O nome mais simples vem primeiro. Sem busca: os mais usados pela clínica |
| `POST /alimentos` [EditarProntuario] `{id?, nome, grupo?, por_100g, medidas}`, `PATCH`, `DELETE /alimentos/{id}` | Só os da clínica |
| `GET /alimentos/{id}/trocas?gramas` [VerProntuario] | `{itens: [{alimento, gramas, medida, quantidade, diferenca: {kcal, proteina, carbo, gordura}}]}`. Mesmo grupo, a quantidade que iguala a energia, do mais parecido |
| `GET /pacientes/{id}/planos-alimentares` [VerProntuario], `GET /planos-alimentares/{id}` | |
| `GET /planos-alimentares` [VerProntuario] | Os que a clínica está usando: `{itens: [{id, nome, situacao, ate, criado_em, paciente: {id, nome}, por}]}`, rascunho primeiro, depois o que vence antes. Até 100, sem a comida |
| `POST /pacientes/{id}/planos-alimentares` [EditarProntuario] `{id?, nome, a_partir_de?}` | Rascunho. `a_partir_de` copia outro, do mesmo paciente ou de um modelo da clínica |
| `PUT /planos-alimentares/{id}` `{versao, nome, meta, refeicoes, orientacoes, de, ate}` | O rascunho inteiro. A soma volta pronta. 409 `ja_vale` |
| `POST /planos-alimentares/{id}/valer` `{versao}` | Congela o texto e encerra o anterior. Só quem tem conselho. 409 `sem_conselho`, `vazio` |
| `POST /planos-alimentares/{id}/encerrar`, `/copiar`, `/modelo` | `modelo` guarda sem o nome do paciente |
| `GET /planos-alimentares/{id}/compras?dias` [VerProntuario] | `{grupos: [{nome, itens: [{nome, gramas, medida, quantidade}]}]}` |
| `GET /planos-alimentares/{id}/papel` [VerProntuario] | PDF pela `papel` |

### Receitas
`ReceitaDeCozinha`: `{id, nome, rende: {porcoes, gramas ou null}, ingredientes: [{alimento_id, nome, gramas, medida, quantidade}], alimentos: [Alimento], preparo, minutos, alergenos: [..], por_porcao: {kcal, ...}, sem_dado: [nutriente], versao}`. `alimentos` são os dos ingredientes, uma vez cada um, para a tela somar enquanto a pessoa muda; a lista não os traz. `GET`, `POST /receitas-de-cozinha`, `GET`, `PUT`, `DELETE /receitas-de-cozinha/{id}`. São da clínica, sem paciente. Entram na refeição como um alimento, na busca e nas trocas, e a lista de compras abre os ingredientes. `gramas` é o peso pronto: sem ele, a porção é a conta do que entrou, e a tela diz. Alérgeno que bate com o que está no prontuário do paciente aparece como aviso, nunca bloqueia.
Na busca de alimentos, a receita vem como `Alimento` com o `id` dela, `grupo` "Receitas da clínica", `por_100g`, a medida `porção` e `receita: {minutos, alergenos}`. No item da refeição, `alimento_id` é esse mesmo `id`, e o servidor sabe qual é qual. Lista: `{itens: [{id, nome, rende, minutos, alergenos, por_porcao, versao}]}`. Criar e guardar: `{id?, versao (no PUT), nome, rende, ingredientes: [{alimento_id, gramas, medida, quantidade}], preparo, minutos, alergenos}`. Receita dentro de receita não entra.

No celular do paciente (`/p`), assunto `plano_alimentar`: as refeições do dia, as trocas e a lista de compras, só leitura. `POST /links {assunto: "plano_alimentar", assunto_id}` com o plano valendo (409 `rascunho` se não vale). `POST /p/abrir` devolve `plano_alimentar: {nome, por: {nome, conselho}, de, ate, orientacoes, refeicoes: [as do plano, com as trocas], compras: {grupos}, compras_dias: 7, receitas: [{id, nome, rende, ingredientes, preparo, minutos}]}`, sem meta nem soma: o paciente vê comida, não caloria.
A lista de planos vem curta: `{itens: [{id, nome, situacao, de, ate, kcal, por, versao}]}`; `GET /modelos-alimentares` [EditarProntuario] traz os guardados da clínica no mesmo formato.

Detalhes que valem para as três:
- A primeira página de `GET /alimentos` traz `grupos: [nome]`. O alimento da clínica e a receita trazem `versao`; a receita, `sem_dado` e `rende_g`. O catálogo vem sem medida caseira: a clínica ensina, e a medida que ela escreveu num plano volta em `medidas` da próxima vez.
- Alimento: 409 `do_catalogo` (não é da clínica), 422 `sem_nutriente`, `fora_da_faixa`, `gramas_invalidas`. Troca de alimento sem energia medida: 409 `sem_energia`. Em `diferenca`, o que um dos dois não tem fica de fora.
- Receita: aceita `grupo`, para trocar com alimentos do mesmo grupo; sem ele, "Receitas da clínica". Traz `porcao_g`. 422 `receita_na_receita`, `alimento_desconhecido`. `PUT` e `PATCH` levam `versao`; `DELETE` só tira da busca.
- `situacao` de um modelo é `modelo`. O plano traz `avisos: [{refeicao_id, item_id, alimento, por, alergia}]`, o que bate com uma alergia da ficha, pelo nome ou pela família da comida: lactose acha queijo, glúten acha pão, fruto do mar acha camarão. `DELETE /planos-alimentares/{id}` apaga rascunho e modelo. O nome do alimento é sempre o do servidor. 422 `hora_invalida`, `datas_trocadas`, `meta_invalida`, `plano_grande`; 409 `e_modelo`, `nao_vale`.
- `/copiar` e `/modelo` aceitam `{id?, nome?}`. O link do celular vale até o plano acabar, no máximo 90 dias, e fecha quando ele encerra.

### Recordatório de 24 horas (módulo `nutricao`, `0081_nutricao_fora.sql`)
O que a pessoa comeu num dia, na mesma mesa do plano: `refeicoes`, `somas` e `alimentos` têm a forma do `PlanoAlimentar`. Sem meta e sem avisos. É prontuário: só quem escreveu muda ou apaga, e só por um dia.

`Recordatorio`: `{id, paciente_id, dia, refeicoes, nota ou null, somas: {total, refeicoes, sem_dado}, alimentos: [Alimento], por, pode_mudar, versao}`. Os alimentos ficam como eram no dia em que foi guardado.

| Rota | O que faz |
|---|---|
| `GET /pacientes/{id}/recordatorios?cursor` [VerProntuario] | `{itens: [{id, dia, kcal ou null, refeicoes: número, por, pode_mudar, versao}], cursor ou null}`, o dia mais novo primeiro, 30 por vez |
| `POST /pacientes/{id}/recordatorios` [EditarProntuario] | `{id?, dia?, refeicoes, nota?}`: 201 `Recordatorio`. Sem `dia`, é ontem |
| `GET /recordatorios/{id}` [VerProntuario] | `Recordatorio` |
| `PUT /recordatorios/{id}` [EditarProntuario] | `{versao, dia, refeicoes, nota}`, inteiro. Grava no botão, não a cada pausa: cada gravação volta pelo desfazer |
| `DELETE /recordatorios/{id}` [EditarProntuario] | `{versao}`: 204 |

- 422 `data_futura`, `hora_invalida`, `gramas_invalidas`, `plano_grande`, `alimento_desconhecido`, `texto_invalido`. 409 `versao_antiga`, `passou_um_dia` (faça outro). 403 quando é de outra pessoa.
- `POST /pacientes/{id}/planos-alimentares` aceita `a_partir_de_recordatorio`: a comida vira o começo do plano, e as notas das refeições não vão, porque o plano vai ao celular. É do mesmo paciente (senão 404) e não vem junto de `a_partir_de` (422 `uma_base`).

### Grupos (módulo `grupos`, precisa de `nutricao`)
A academia, o box, a turma. `Grupo`: `{id, nome, onde, contato, telefone, situacao: ativo | encerrado, versao, pessoas: número}`; `onde`, `contato` e `telefone` podem ser null.

| Rota | O que faz |
|---|---|
| `GET /grupos?situacao` [VerFichaPaciente] | `{itens: [Grupo]}`, os ativos primeiro, em ordem de nome. Até 200 |
| `POST /grupos` [EditarProntuario] | `{id?, nome, onde?, contato?, telefone?}`: 201, como em `GET /grupos/{id}`. Telefone que não disca: 422 `telefone_invalido`, aqui e na empresa |
| `GET /grupos/{id}` [VerFichaPaciente] | O `Grupo` com `pessoas: [{paciente: {id, nome, nascimento}, entrou_em, ultima_avaliacao: {quando, peso} ou null, plano: {id, situacao, kcal} ou null, rascunho: {id, kcal} ou null}]` no lugar do número. `plano` é o que vale; sem ele, o rascunho mais novo. As três últimas chaves só vêm para quem tem `VerProntuario`, e a leitura fica no histórico de cada pessoa |
| `PATCH /grupos/{id}` [EditarProntuario] | `{versao, nome?, onde?, contato?, telefone?, situacao?}`. Volta como em `GET` |
| `POST /grupos/{id}/pessoas` [EditarProntuario] | `{paciente_id}` ou `{ids: [..]}`. Quem já está continua. Até 200 no grupo. Volta como em `GET` |
| `DELETE /grupos/{id}/pessoas/{paciente_id}` [EditarProntuario] | 204. Tira do grupo; o prontuário fica |
| `GET /grupos/{id}/metas-sugeridas` [VerProntuario] | `{itens: [{paciente: {id, nome}, quando, kcal ou null, repouso ou null, falta: texto ou null}], formula, fonte}`: o gasto do dia que a última antropometria já calculou. É conta publicada, não conselho: mostre a fonte junto. Sem conta, `falta` diz o motivo |
| `POST /grupos/{id}/planos` [EditarProntuario] | `{modelo_id, pessoas: [{paciente_id, plano_id, kcal ou null}]}`: 201 `{pessoas: [{paciente: {id, nome}, plano_id, kcal ou null, avisos: [os do plano]}]}` |

- O lote faz um rascunho por pessoa e nunca põe para valer. Até 60 de uma vez. `plano_id` é um uuid da tela: repetir o pedido não faz dois. Com `kcal`, o peso de tudo segue a proporção, em passos de 5 g (o que pesa menos de 5 g vai de 1 em 1, a pitada fica igual), e a meta também; por isso o `kcal` que volta pode ficar perto do pedido, não igual. Sem `kcal`, é igual ao modelo. O nome do plano é o do modelo. Desfazer volta o lote inteiro. Cada rascunho novo avisa ao vivo com `mudou` `{tipo: "plano_alimentar", id do plano, versao}`.
- 422 `sem_pessoas`, `pessoas_demais`, `pessoa_repetida`, `fora_do_grupo`, `kcal_invalida` (de 500 a 8.000), `situacao_invalida`, `texto_invalido`. 409 `versao_antiga`, `grupo_encerrado`, `grupo_cheio`, `nao_e_modelo`, `modelo_sem_energia`, `plano_repetido`. Duas fichas no mesmo grupo não se juntam: tire uma antes.
- O dia de avaliação usa `POST /pacientes/{id}/avaliacoes`, uma por pessoa.

### Empresas (módulo `empresas`)
Restaurante, indústria e cozinha que a profissional visita. Só a visita técnica e o que ela deixou para acertar: temperatura, planilha e escala de limpeza do dia a dia da cozinha não entram aqui. Tudo com `RegistrarRotina`; fechar visita pede registro no conselho.

`Empresa`: `{id, nome, cnpj ou null, tipo: restaurante | industria | escola | hospital | outro, endereco, contato, telefone, email, horas_mes ou null, responsavel_tecnica, situacao: ativa | encerrada, versao, ultima_visita: {id, dia, situacao, conforme_pct ou null, sem_resposta} ou null, abertas, vencidas}`. As duas últimas são quantas pendências. `cnpj` volta sem ponto nem barra e pode ter letra.

`Roteiro`: `{id: servico_de_alimentacao | industria_de_alimentos, nome, vale, tipos: [tipo de empresa], norma: {id, nome, assunto, situacao, conferida_em, endereco}, grupos: [{id, nome, itens: [{id, texto, onde}]}]}`. `texto` é o item escrito como fica quando está certo; `onde` é o item da norma.

`Visita`: `{id, empresa: {id, nome}, dia, roteiro: Roteiro, situacao: rascunho | fechada, respostas: [{item_id, vale: sim | nao | nao_se_aplica, nota ou null, quem ou null, ate ou null}], texto, conta, anterior: {id, dia, conforme_pct, melhoraram: [item_id], pioraram: [item_id]} ou null, pendencias: [Pendencia], por: {nome, conselho ou null}, fechada_em ou null, versao}`. `pendencias` são as abertas da empresa e as que esta visita fez. `anterior` é a última fechada com o mesmo roteiro.

`conta`: `{conforme_pct ou null, sim, nao, nao_se_aplica, sem_resposta, por_grupo: [{id, nome, conforme_pct ou null, sim, nao, nao_se_aplica, sem_resposta}]}`. A porcentagem é `sim` sobre `sim` mais `nao`: o que não se aplica e o que não foi visto ficam de fora, e a tela diz quantos.

`Pendencia`: `{id, empresa: {id, nome}, visita_id ou null, item_id ou null, onde ou null, texto, quem, ate, situacao: aberta | resolvida, vencida, resolvida_em ou null, versao}`.

| Rota | O que faz |
|---|---|
| `GET /empresas?situacao` | `{itens: [Empresa]}`, as ativas primeiro, em ordem de nome. Até 200 |
| `POST /empresas` | `{id?, nome, tipo, cnpj?, endereco?, contato?, telefone?, email?, horas_mes?, responsavel_tecnica?}`: 201 `Empresa` |
| `GET /empresas/{id}`, `PATCH /empresas/{id}` | `PATCH {versao, ...o que mudou, situacao?}`. Devolvem `Empresa` |
| `GET /empresas/roteiros` | `{itens: [Roteiro]}` |
| `GET /empresas/{id}/visitas?cursor` | `{itens: [{id, dia, roteiro: id, situacao, conforme_pct ou null, sem_resposta, por, versao}], cursor ou null}`, a mais nova primeiro, 30 por vez. `sem_resposta` é quantos itens não foram vistos: mostre junto da porcentagem |
| `POST /empresas/{id}/visitas` | `{id?, dia?, roteiro?}`: 201 `Visita`, em rascunho. Sem `dia`, é hoje; sem `roteiro`, o do tipo da empresa |
| `GET /visitas-tecnicas/{id}` | `Visita` |
| `PUT /visitas-tecnicas/{id}` | `{versao, dia, respostas, texto}`, o rascunho inteiro, a cada pausa. A conta volta pronta |
| `DELETE /visitas-tecnicas/{id}` | `{versao}`: 204. Só rascunho |
| `POST /visitas-tecnicas/{id}/fechar` | `{versao, pin}`, porque não tem volta: `Visita` congelada, com quem assina. Cada `nao` vira pendência; se o item já tinha uma aberta, ela continua, com o prazo e o responsável novos. Não volta atrás: o certo é abrir outra visita |
| `GET /visitas-tecnicas/{id}/papel` | PDF: o que falta com quem e até quando, o que está certo, a comparação com a visita anterior e a assinatura. O rascunho sai marcado |
| `GET /empresas/pendencias?situacao&empresa_id&cursor` | `{itens: [Pendencia], cursor ou null}`, de todas as empresas, 30 por vez. `situacao` sem dizer é `aberta`, a vencida há mais tempo primeiro; `resolvida` vem da mais nova |
| `POST /empresas/{id}/pendencias` | `{id?, texto, quem, ate}`: 201 `Pendencia`, anotada fora de visita |
| `PATCH /empresas/pendencias/{id}` | `{versao, texto?, quem?, ate?, situacao?}`. `Pendencia` |

- 422 `cnpj_invalido`, `email_invalido`, `horas_invalidas`, `tipo_desconhecido`, `situacao_invalida`, `roteiro_desconhecido`, `item_desconhecido`, `item_repetido`, `data_futura`, `falta_prazo` (cada `nao` pede quem e até quando para fechar), `prazo_antes` (prazo antes do dia da visita), `texto_invalido`; ao fechar, `sem_pin` e `pin_errado`, e 429 `muitas_tentativas` por cinco minutos depois de cinco erros. O PIN é conferido antes da versão e dos itens. 409 `versao_antiga`, `cnpj_repetido`, `empresa_encerrada`, `ja_fechada`, `vazia`, `sem_conselho`, `ja_tem_pendencia` (reabrir um item que já tem outra aberta).
- Resposta `sim` num item com pendência aberta não resolve a pendência sozinha: a tela oferece, e a pessoa decide.

Avisos ao vivo novos em `mudou`: `recordatorio` com o id do paciente, `grupo` com o id do grupo e `empresa` com o id da empresa (cadastro, visita e pendência). O rascunho da visita não avisa a cada pausa.

## Veterinária (módulo `veterinaria`)
O animal é o paciente. O tutor é uma pessoa à parte, com um ou mais animais. O telefone e o e-mail do tutor são copiados para o cadastro do animal, e por isso confirmação, cobrança e recado já funcionam. Mudou no tutor, muda em todos os animais dele, na mesma transação.

`Tutor`: `{id, nome, cpf, telefone, email, endereco, animais: [{id, nome, especie}], versao}`. `Animal`: `{paciente_id, tutor: {id, nome, telefone}, especie, raca, sexo: macho | femea | null, castrado, pelagem, microchip, porte, nascimento, nascimento_estimado, peso: {kg, em}, versao}`. `especie`: `cao`, `gato`, `ave`, `roedor`, `coelho`, `reptil`, `cavalo`, `bovino`, `outro`.

| Rota | O que faz |
|---|---|
| `GET /tutores?busca&cursor` [VerFichaPaciente], `POST /tutores` [EditarPaciente], `GET`, `PATCH /tutores/{id}` | A busca acha pelo nome, CPF e telefone do tutor e pelo nome de qualquer animal dele, pelo começo da palavra e em qualquer ordem: `thor joana` traz a Joana do Thor. Vem na ordem da palavra achada e depois do nome do tutor; sem busca, por nome |
| `POST /animais` [EditarPaciente] `{id?, tutor_id ou tutor: {...}, nome, especie, raca?, sexo?, castrado?, pelagem?, microchip?, porte?, nascimento?, nascimento_estimado?}` | Cria o paciente, o animal e, se vier, o tutor, juntos. Se `id` já é de uma ficha sem dados de animal (lista importada, ou clínica que ligou a veterinária depois), completa aquela ficha em vez de criar outra: o CPF, o telefone e o e-mail que estavam nela passam para o tutor, no que ele não tiver, e o nascimento só muda se vier. 409 `microchip_repetido`, `cpf_repetido` quando o CPF da ficha já é de outro tutor. A ficha da clínica ao lado nem se vê: o `id` dela aqui conta como novo |
| `GET`, `PATCH /pacientes/{id}/animal` | |
| `POST /pacientes/{id}/animal/tutor` [EditarPaciente] `{tutor_id, motivo, versao?}` | Trocou de tutor. O histórico guarda |
| `GET /animais?ids` [VerFichaPaciente] | Até 60 ids de paciente, para a agenda e o dia dizerem de quem é: `{itens: [{paciente_id, especie, raca, tutor: {id, nome, telefone}}]}` |
| `GET /racas?especie&busca` | Lista curta e fixa. Raça fora dela entra como texto |
| `POST /doses` [Prescrever] `{peso_kg, dose_mg_kg, concentracao_mg_ml?, mg_por_comprimido?, vezes_ao_dia?, dias?}` | `{mg, ml?, comprimidos?, total?, conta: "12 kg x 10 mg/kg = 120 mg"}`. Só faz a conta do que a pessoa digitou. Não sugere dose. `total: {vezes, mg, ml?, comprimidos?}` sai do número exato, e `arredondado` diz que algum resultado não termina: a conta escreve "cerca de" |

O contato e o CPF do animal são do tutor: `PATCH /pacientes/{id}` em telefone, e-mail ou CPF de um animal não pega, o banco repõe os do tutor. A busca de paciente acha o animal pelo nome, telefone e CPF do tutor. O `Animal` traz também `nome`, que se muda em `PATCH /pacientes/{id}`. 409 `cpf_repetido` (outro tutor); 422 `sem_tutor`, `especie_invalida`, `microchip_invalido`, `nascimento_invalido`. Juntar fichas: 409 `tutor_diferente`, `dois_internados`, `dois_planos_alimentares`.

### Internação (módulo `internacao`)
`Internado`: `{id, paciente: {id, nome, especie, tutor, alergias: [texto]}, box, desde, motivo, por, cuidados: [{id, texto, a_cada_h, ultimo: {quando, por, nota}, proximo, alergia?: [texto]}], alta: null ou {quando, por, nota}, versao}`.
`GET /internacao` [VerProntuario], `POST /internacao` [EditarProntuario] `{id?, paciente_id, box, motivo, cuidados: [{texto, a_cada_h}]}` (409 `box_ocupado`, `ja_internado`), `PATCH /internacao/{id}`, `POST /internacao/{id}/cuidados/{cuidado}/fiz` `{nota?, valores?}`, `POST /internacao/{id}/alta` `{versao, nota}`. Cuidado atrasado aparece primeiro. `GET /internacao` devolve `{agora, itens, boxes: [nome dos que já foram usados]}`. `PATCH` recebe `{versao, box?, motivo?, cuidados?: [{id?, texto, a_cada_h}]}`: cuidado com `id` muda, sem `id` entra, e o que não veio sai. `fiz` devolve o `Internado` inteiro. Mudança avisa ao vivo com `mudou` `{tipo: "internacao"}`.
`GET /internacao/{id}` traz o `Internado` com `feitos: [{id, cuidado_id, texto, quando, por, nota, valores}]`, e `GET /pacientes/{id}/internacoes`, todas dele, também as encerradas. O texto de cada feito é o do cuidado na hora. `fiz` aceita `id`, para o toque repetido contar uma vez, e vale também para quem tem ChecarInfusao: é a enfermagem que cuida do box. O mesmo cuidado, da mesma pessoa, com a mesma anotação e em menos de um minuto, também conta uma vez. `alergia` no cuidado diz quais alergias do animal o texto dele cita, pelo nome, pela marca ou pela família: é destaque, não trava. Depois da alta, 409 `ja_teve_alta`.

### Prevenção (módulo `veterinaria`)
Vermífugo, pulga, carrapato e coleira. `Prevencao`: `{id, paciente_id, tipo: vermifugo | pulgas | carrapato | outro, produto, dado_em, peso_kg, proxima_em, por, em_casa, pode_apagar, versao}`. `por` é o nome de quem anotou. `em_casa` é a que o tutor deu e contou.
`GET /pacientes/{id}/prevencoes?cursor` [VerProntuario] → `{itens, cursor}`, da mais nova. `POST` [EditarProntuario ou ChecarInfusao] `{id?, tipo, produto, dado_em, peso_kg?, proxima_em?, em_casa?}` → 201. A data da próxima é sempre a pessoa quem diz. `DELETE /prevencoes/{id}` `{versao}` só no dia em que foi anotada: depois, 409 `passou_o_dia`. O mesmo produto no mesmo dia é 409 `ja_anotada`, com quem anotou, e entra com `outra: true`. O peso segue `confira_medida` e `medida_impossivel`, com `conferido`. 422 `antes_do_nascimento`, `tipo_invalido`, `data_futura`, `data_invalida`, `proxima_antes`, `peso_invalido`.
`GET /prevencoes/vencendo?ate&cursor` [VerFichaPaciente] → `{itens: [{id, paciente: {id, nome}, tutor: {id, nome, telefone} ou null, telefone, tipo, produto, proxima_em, atrasada, mensagem}], cursor}`, até 30 dias à frente quando não vem `ate`. Sai da lista quem já recebeu outra do mesmo tipo depois (em `outro`, do mesmo produto), quem morreu e quem está inativo. Aviso ao vivo `prevencao`, com o id do paciente.

### Cirurgia e anestesia (módulo `cirurgia_animal`)
`Cirurgia`: `{id, paciente: {id, nome, especie, raca, tutor, peso: {kg, em} ou null, alergias: [texto]}, atendimento_id, procedimento, situacao: preparo | andando | recuperacao | encerrada, marcada_para, jejum_desde, risco: 1 a 5 ou null, equipe: [{papel, nome}], checagem: {antes: [ids], pausa: [ids], fim: [ids]}, comecou_em, terminou_em, descricao, encerrada: null ou {quando, por, conselho}, pontos, versao}`. `risco` é a classificação ASA, dita por quem anestesia: a Silvea não sugere. `papel` da equipe: `cirurgia`, `anestesia`, `auxiliar`, `instrumentacao`, `apoio`.
`Ponto`: `{id, quando, chegou_em, tipo: medida | remedio | evento, fc, fr, spo2, temp, pas, etco2, nota, remedio, dose, por, pode_tirar}`. `medida` leva pelo menos um número; `remedio` leva `remedio`, com `dose` em texto; `evento` leva `nota`. A hora é sempre a do servidor. O ponto que esperou a internet vai com `ha_s`, os segundos desde a medida, contados pelo relógio do aparelho que não anda para trás: `quando` é a hora da chegada menos isso, e nunca antes de a cirurgia começar (ou de ser aberta, enquanto está no preparo). `chegou_em` guarda a chegada.

| Rota | O que faz |
|---|---|
| `GET /cirurgias?dia&situacao` [VerProntuario] | `{agora, itens: [Cirurgia]}`. Sem `dia`, as abertas e as de hoje. O dia é o de `comecou_em`, senão `marcada_para`, senão o de quando foi criada, na hora da clínica |
| `GET /cirurgias/usados` [VerProntuario] | `{remedios: [texto], eventos: [texto]}`, até 12 de cada, os mais anotados pela clínica em seis meses. Só o nome, sem dose nem paciente, e não conta como leitura de prontuário. Evento só entra quando é curto (até 60 letras) e apareceu em mais de uma cirurgia, porque o texto é livre |
| `GET`, `POST /pacientes/{id}/cirurgias` | `POST` [EditarProntuario] `{id?, procedimento, atendimento_id?, marcada_para?, jejum_desde?, risco?, equipe?}` → 201 com a cirurgia inteira |
| `GET /cirurgias/{id}` [VerProntuario] | A `Cirurgia` com `linha: [Ponto]`, da primeira à última, e `roteiro: [{id: antes, pausa ou fim, titulo, quando, itens: [{id, texto}]}]`, fixo no servidor. `faixas: {peso, fc, fr, temp: {de, ate, max}}` são as da espécie, ou nulo, para a tela perguntar na hora mesmo sem internet |
| `PATCH /cirurgias/{id}` `{versao, ...}` | [EditarProntuario] `procedimento`, `atendimento_id`, `marcada_para`, `risco`, `descricao`. [também ChecarInfusao] `jejum_desde`, `equipe`, `checagem`, `situacao`. `null` limpa. `situacao` anda ou volta um passo de cada vez (409 `fora_de_ordem`); `andando` grava `comecou_em` e `recuperacao` grava `terminou_em`. Encerrar não é por aqui. Marcar `peso` em `antes` pede o peso de hoje na ficha: sem ele, 409 `falta_o_peso` |
| `POST /cirurgias/{id}/linha` [EditarProntuario ou ChecarInfusao] | Um `Ponto` com `id` da tela: o mesmo `id` de novo não duplica, e vale a hora do primeiro envio. Aceita `ha_s`, inteiro de 0 a 7200 (422 `fora_da_faixa`). Sinal estranho para a espécie é 409 `confira_medida` e passa com `conferido: true`; o que não existe é 422 `medida_impossivel`. Devolve `{ponto, versao}`. Não muda a `versao` da cirurgia: anotar não atrapalha quem está escrevendo |
| `DELETE /cirurgias/{id}/linha/{ponto}` | Só quem anotou (409 `ponto_de_outro`), e só nos primeiros 15 minutos depois de `chegou_em` (409 `ponto_antigo`): depois, anote um evento dizendo o que estava errado |
| `POST /cirurgias/{id}/encerrar` [EditarProntuario] `{versao, descricao?}` | Só quem tem conselho (409 `sem_conselho`). Precisa de descrição (422 `falta_descricao`). Congela: depois, 409 `cirurgia_encerrada`. Do preparo também encerra, para a que não aconteceu |
| `GET /cirurgias/{id}/papel` [VerProntuario] | A ficha anestésica em PDF, com o gráfico da linha, os remédios, os eventos e o roteiro |

A lista não traz `linha`: `pontos` diz quantos são. Roteiro sem marcar não impede nada; a tela mostra o que falta. 422 `risco_invalido`, `equipe_invalida`, `checagem_invalida`, `ponto_vazio`, `medida_invalida`. Aviso ao vivo `cirurgia`, com o id dela, a cada mudança e a cada ponto.

### Óbito (módulo `veterinaria`)
`POST /pacientes/{id}/obito` [EditarProntuario] `{quando: dia, como: natural | eutanasia | outro, nota?}` → `{obito, desmarcados: [compromisso_id], alta: bool}`. Na mesma transação: os horários futuros são desmarcados, a espera e as mensagens que ainda não saíram são canceladas, e a internação aberta recebe alta. `POST /pacientes/{id}/obito/voltar` `{versao}` → `{voltaram: [{id, inicio}], nao_voltaram: [{id, inicio}]}`: reabre um por um os horários que ainda estão livres; a alta e as mensagens não voltam por aqui, só pelo desfazer do passo.
O `Animal`, a lista `GET /animais?ids`, os animais do `Tutor` e o `Internado` não mudam de rota: o animal traz `obito: {quando, como, nota, por, versao}` ou `null` (na lista e no tutor, só `{quando, como}`). 409 `ja_registrado`; 422 `data_futura`, `data_invalida`, `como_invalido`.
A ficha fica para leitura: horário, espera, atendimento, receita, vacina, prevenção, avaliação, sessão, internação e cirurgia novos recebem 409 `paciente_faleceu` em qualquer rota. Exame, arquivo e documento continuam entrando, porque o laudo e a declaração vêm depois. Quem morreu sai de vacina e prevenção a vencer, retorno, campanha, orçamento a chamar e "quem não voltou", e aparece na busca depois dos vivos: `GET /pacientes` traz `falecido_em`.

## Vacinas (módulo `vacinas`), para gente e para animal
`Dose`: `{id, vacina, dose, aplicada_em, lote, fabricante, validade, local, por, fora: bool, proxima_em, versao}`. `fora` é a que foi tomada em outro lugar.
`GET`, `POST /pacientes/{id}/vacinas`, `PATCH`, `DELETE /vacinas/{id}` [EditarProntuario ou ChecarInfusao: a enfermagem dá a vacina e escreve na carteira]; `GET /vacinas/vencendo?de&ate&cursor` [VerFichaPaciente]: quem tem dose para tomar, com telefone e a mensagem pronta; `GET /pacientes/{id}/vacinas/papel`: a carteira. A data da próxima é a pessoa quem diz; o sistema não inventa calendário. Dose antes do nascimento é 422 `antes_do_nascimento`. A mesma vacina no mesmo dia é 409 `ja_anotada`, com quem anotou, e entra com `outra: true`. `pode_apagar` diz se ainda é o dia em que foi anotada: depois dele, 409 `passou_o_dia`.
`vencendo` devolve `{itens: [{id, paciente: {id, nome}, tutor: {id, nome, telefone} ou null, telefone, vacina, dose, proxima_em, atrasada, mensagem}], cursor}`, até 30 dias à frente quando não vem `ate`. De gente, sem VerProntuario, `vacina` e `dose` vêm `null` e a mensagem fala só da próxima visita; do animal, vêm sempre. Com `de` (dia, e ele entra), a lista começa nesse dia e pula os atrasados de antes; sem ele, os atrasados vêm na frente. Do animal, o telefone é o do tutor e a mensagem fala com ele. Sai da lista quem já tomou outra dose da mesma vacina. 422 `lote_vencido` (menos a de fora), `proxima_antes`.

## Sessões (módulo `sessoes_fisio`, nome na tela "Sessões contadas")
Para fisioterapia, fono, psicologia, estética. `Tratamento`: `{id, paciente_id, nome, area, total, feitas, faltas, objetivo, profissional, situacao: andando | terminado | parado, sessoes: [{n, quando, atendimento_id, como: feita | faltou | desmarcou, nota}], versao}`.
`GET`, `POST /pacientes/{id}/tratamentos`, `PATCH /tratamentos/{id}`, `POST /tratamentos/{id}/sessoes` `{id?, como, atendimento_id?, nota?}`, `DELETE /tratamentos/{id}/sessoes/{sessao}` (409 `ja_atendido` ao anotar falta ou desmarque num dia em que a pessoa foi atendida), `GET /tratamentos/acabando` [VerFichaPaciente]: quem está na última ou na penúltima. `nome` do tratamento é escrito por quem atende: aqui, na lista da clínica e em `na-agenda`, quem não tem VerProntuario recebe `null`, com a `area` nas duas primeiras.
`GET /tratamentos?situacao&meus&cursor` [VerFichaPaciente]: a clínica inteira, 30 por vez. `situacao`: `andando` (de saída), `parado`, `terminado`; `meus=true` traz só os de quem está na sessão. `{itens: [{id, paciente: {id, nome}, telefone, nome, area, profissional, total, feitas, faltas, restam, ultima (instante da última feita, ou null), situacao, versao, meu}], cursor}`, do que tem menos sessões pela frente para o que tem mais. `meu` só vem para quem atende. O objetivo não vem: é do prontuário. Em `andando`, paciente falecido ou inativo não entra.
Criar: `{id?, nome, total, area?, objetivo?, profissional_id?}`. `GET /tratamentos/na-agenda?de&ate` [VerAgenda]: `{itens: [{compromisso_id, tratamento_id, nome, n, total}]}`, a sessão que cada horário é ou vai ser, contando os de antes do mesmo paciente com o mesmo profissional. Uma consulta só, até 45 dias, e só com o módulo ligado.
A sessão traz também `id`, e `n` é nulo na que não aconteceu: falta e desmarcada não contam. `POST` da sessão aceita `quando` e devolve o `Tratamento` inteiro, como o `DELETE`. 409 `ja_contada` (o mesmo atendimento duas vezes), `completo`, `parado`, `terminado`; diminuir o total abaixo do que já fez, 409 `ja_fez_mais`. `acabando`: `{itens: [{id, paciente: {id, nome}, telefone, nome, profissional, total, feitas, restam, versao}], cursor}`, sem o objetivo.

## Anotação sigilosa (módulo `nota_sigilosa`)
Registro à parte do prontuário (Resolução CFP 1/2009). O sistema só abre para o autor: nem gerência, nem painel. O texto fica cifrado pelo cofre, com o autor no assunto. Aparece para os outros só que existe, de quem é e a data: a lista é `{itens: [{id, de: {id, nome}, minha, quando, versao}]}`, e o texto só vem em `GET /sigilosas/{id}`.
`GET`, `POST /pacientes/{id}/sigilosas`, `GET /sigilosas/{id}` (outro autor: 403 `so_o_autor`), `PUT /sigilosas/{id}` `{versao, texto}`, `DELETE`. Fora do resumo, da IA, do papel, da busca e do registro. No arquivo de levar embora vai cifrada, com aviso.
Cabem perto de 16 mil letras (422 `texto_longo`), e tudo ocupa o mesmo tamanho no banco, para nem o quanto foi escrito aparecer. `POST` e `PUT` devolvem o cartão sem o texto. Cada `PUT` é um passo do histórico: a tela grava no botão, não a cada pausa. Só quem escreveu desfaz.

## Mapa das relações (módulo `mapa_relacoes`)
Genograma e rede de apoio num desenho só, para a psicologia. É material de trabalho de quem atende, com a mesma guarda da anotação sigilosa: cifrado pelo cofre, sempre do mesmo tamanho, e só o autor abre. Colega vê que existe, de quem é e a data. Fora do resumo, da IA, do papel e da busca. No arquivo de levar embora vai cifrado. Não há aviso ao vivo.

`Mapa`: `{id ou null, versao, quando ou null, pessoas: [Pessoa], lacos: [Laco], nota ou null, mapas: [{id, de: {id, nome}, minha, quando, versao}]}`. Sem mapa ainda, vem `id: null`, `versao: 0` e as listas vazias. `mapas` são todos os deste paciente, os dos colegas também, sem conteúdo.
`Pessoa`: `{id, nome, papel ou null, geracao: -2 a 2, idade: 0 a 130 ou null, falecida, x, y}`. `x` e `y` de 0 a 1, com a origem no alto, à esquerda. `id` é da tela, até 40 letras, números, `-` ou `_`. `nome` até 40 letras: basta o primeiro nome ou uma inicial. `papel` até 40 ("mãe", "vizinha"). `geracao` 0 é a da pessoa atendida, negativa é mais velha.
`Laco`: `{de, para, tipo: proximo | distante | conflito | rompido | casal | separado | filho | cuida, nota ou null}`. `de` e `para` são ids de pessoas do mapa. Em `filho`, `de` é pai ou mãe e `para` é o filho; em `cuida`, `de` cuida de `para`; nos outros a ordem não conta. Dois laços do mesmo tipo no mesmo par não entram.

| Rota | O que faz |
|---|---|
| `GET /pacientes/{id}/relacoes` [VerProntuario] | `Mapa`, o de quem está na sessão |
| `PUT /pacientes/{id}/relacoes` [EditarProntuario] `{versao, pessoas, lacos, nota?}` | O desenho inteiro. `versao` 0 na primeira vez. Devolve `Mapa`. 409 `versao_antiga`. O mesmo pedido de novo, por queda de rede, devolve 200 |
| `GET /pacientes/{id}/relacoes/versoes` [VerProntuario] | `{itens: [{dia, quando, versao, pessoas: n, lacos: n}]}`: como o mapa terminou cada dia em que mudou, do mais novo ao mais velho, até 20. `pessoas` e `lacos` são quantos |
| `GET /pacientes/{id}/relacoes/versoes/{dia}` [VerProntuario] | `{dia, quando, versao, pessoas: [Pessoa], lacos: [Laco], nota}` daquele dia, só para ler. 404 quando não há |

Até 60 pessoas e 120 laços; nota do laço até 200 letras e a do mapa até 2000. 422 `pessoas_demais`, `lacos_demais`, `pessoa_repetida`, `laco_repetido`, `laco_solto` (aponta para quem não está no mapa, ou para a mesma pessoa), `fora_da_faixa`, `falta_nome`, `texto_longo`, `pedido_invalido`. Depois de juntar dois cadastros pode haver dois mapas do mesmo autor: vale o mexido por último, e o outro abre com `?mapa=id` em qualquer das quatro rotas. Mapa de outra pessoa: 403 `so_o_autor`.

## Entre sessões
`GET /pacientes/{id}/entre-sessoes?dias=90` [VerProntuario] junta no tempo o que já existe. Não grava nada, e não conclui nada: é para olhar junto com a pessoa. `dias` de 7 a 730.
`{de, ate, sessoes: [{quando, como: veio | faltou | desmarcou, com: {id, nome}, atendimento_id ou null}], escalas: [{ficha: phq9 | gad7, nome, maximo, itens: [{id, quando, total, faixa}]}], humor: [{dia, media, vezes}]}`. Tudo do mais velho ao mais novo. `de` e `ate` são dias, na hora da clínica. `media` é de 0 a 10, com uma casa, das marcas de humor do para casa naquele dia, sem as desmarcadas.
`escalas` só com o módulo `modelos_especialidade`, e `humor` só com o `para_casa`: sem ele, `null`, que é diferente de lista vazia. Escala sem todas as respostas não tem soma e não entra. Até 500 sessões, 200 de cada escala.

## O link de chegada fala como a área
`POST /p/abrir` (`chegada` e `preconsulta`), `POST /p/chegada`, `/p/atraso` e `/p/presenca` (com esses links) trazem:
- `area`: id da área de quem vai atender, ou a principal da clínica. Diz se é consulta ou sessão (`ato`, em `web/src/areas/sistemas.ts`).
- `jeito`: `sozinho` ou `equipe`. Sozinho, não há recepção para avisar.
- `por_video`: `true` quando o tipo de atendimento é por vídeo (`tipos_atendimento.por_video`). Aí ninguém precisa ir à clínica.
- `tutor`: só o primeiro nome de quem responde pelo animal, ou `null`. `paciente`, no alto da resposta, continua sendo o nome do animal: a saudação é com o tutor.

## Folhas por profissão (`0083_folhas_por_area.sql`, `documentos/src/prontos.rs`)
Os modelos da casa têm `areas`, e cada um vê os da sua (`GET /documentos/modelos`, em `API-GESTAO.md`). A declaração de comparecimento serve a todas, menos psicologia e veterinária, que têm as próprias: na veterinária é a declaração de presença do responsável. Texto de norma não se copia: o modelo é nosso, com a estrutura que ela pede. `normas` traz o link, e só a do conselho de quem vai usar a folha: numa casa de duas profissões, a de uma não aparece na folha da outra. Folha que só tem norma de outro conselho vem com `normas` vazia. `conferir: true` marca o que ainda precisa da leitura de um profissional ou de um advogado antes de valer.

| Área | Folhas | Norma conferida na fonte |
|---|---|---|
| Nutrição | Relatório nutricional, pedido de exame laboratorial, orientação nutricional, termo de avaliação física | Só o pedido de exame: [CFN 306/2003](https://cfn.org.br/wp-content/uploads/resolucoes/Res_306_2003.htm). As outras a conferir |
| Veterinária | Atestado sanitário, atestado de vacinação, termo de internação, termo de cirurgia e anestesia, termo de eutanásia, atestado de óbito, termo de saída sem alta, encaminhamento, declaração de presença do responsável | [CFMV 1321/2020](https://manual.cfmv.gov.br/arquivos/resolucao/1321.pdf), mudada pela [CFMV 1653/2025](https://manual.cfmv.gov.br/arquivos/resolucao/1653.pdf). A conferir: os quatro termos, porque o anexo oficial tem uma frase que livra o profissional de responsabilidade e o nosso texto não a traz, e o encaminhamento e a declaração, que não têm modelo oficial |
| Psicologia | Declaração, atestado, relatório, relatório multiprofissional, laudo, parecer, contrato terapêutico | [CFP 6/2019](https://site.cfp.org.br/wp-content/uploads/2019/09/Resolu%C3%A7%C3%A3o-CFP-n-06-2019-comentada.pdf), artigos 9 a 14; o contrato pela [CFP 13/2022](https://site.cfp.org.br/resolucao-sobre-psicoterapia-e-publicada-no-diario-oficial-da-uniao/), artigo 3 |
| Fisioterapia, fono e terapia ocupacional | Relatório de evolução, plano de tratamento, orientação para casa, e o encaminhamento de todas | Fisioterapia: COFFITO [414/2012](https://www.coffito.gov.br/nsite/?p=3177) e [464/2016](https://coffito.gov.br/nsite/wp-content/uploads/2016/08/DOU-25-5-2016-Res.-464-e-465-p-83.pdf). Terapia ocupacional: COFFITO [415/2012](https://www.coffito.gov.br/nsite/?p=3178). Fono: [CFFa 645/2021](https://fonoaudiologia.org.br/resolucoes/resolucoes_html/CFFa_N_645_21.htm), só no relatório. A conferir: a orientação para casa e, na fono, o plano de tratamento |
| Estética | Termo de consentimento do procedimento, cuidados depois, uso de imagem | Dever de informar da [Lei 13.643/2018](https://www.planalto.gov.br/ccivil_03/_ato2015-2018/2018/lei/l13643.htm), artigo 7; imagem pelo [Código Civil](https://www.planalto.gov.br/ccivil_03/leis/2002/l10406compilada.htm), artigo 20, e, em fisioterapia, [COFFITO 424/2013](https://www.coffito.gov.br/nsite/?p=3187). Todas a conferir |
| Podologia | Termo de consentimento podológico, cuidados em casa, encaminhamento do pé de risco, uso de imagem | Não achamos norma federal. Todas a conferir |

Documento de animal: além dos campos de sempre, o sistema preenche `nome do animal`, `especie`, `raca`, `sexo do animal`, `idade do animal`, `pelagem`, `microchip`, `peso do animal` (o último medido), `nome do tutor`, `cpf do tutor`, `endereco do tutor`, `telefone do tutor` e `dia do obito`. Quem assina é o tutor, e o papel diz "Responsável pelo animal". A norma pede duas vias, e duas testemunhas quando ele se recusa a assinar: isso é no papel, a Silvea não colhe testemunha.

## Mapa de aplicação (módulo `mapa_aplicacao`)
`Aplicacao`: `{id, quando, por, desenho: rosto | corpo, pontos: [{id, x, y, produto, lote, validade, quantidade, unidade: U | ml, plano, nota}], somas: [{produto, unidade, total}], atendimento_id, versao}`. `x` e `y` de 0 a 1. `limites: [{produto, maximo}]` guarda o que a pessoa escreveu como limite dela, e volta com a aplicação.
`GET`, `POST /pacientes/{id}/aplicacoes`, `PUT /aplicacoes/{id}`, `POST /aplicacoes/{id}/repetir`: rascunho igual ao de antes, sem lote. Lote vencido não grava: 422 `lote_vencido`. Avisa quando a soma passa do que a pessoa escreveu como limite dela.
`repetir` não grava: devolve `{de, paciente_id, desenho, pontos, limites, somas, avisos}`, com ids novos e sem lote nem validade, para a tela mostrar e a pessoa guardar pelo `POST`. O limite aceita `unidade`; sem ela, vale para as duas. A `Aplicacao` traz `avisos` e `pode_mudar`. Só quem fez muda, até encerrar ou por um dia. Quantidade é obrigatória e maior que zero. 422 `mapa_invalido`.

## Fotos comparadas (módulo `fotos_comparadas`)
Para estética, podologia, veterinária, nutrição e fisioterapia. O anexo de tipo `foto` ganha `serie` (texto curto, "Rosto de frente") e `atendimento_id`, os dois ou `null`. Entram no envio (`?serie&atendimento_id`) e `PATCH /anexos/{id}` aceita `serie` (`null` tira da série). Série em arquivo que não é foto: 422 `serie_so_de_foto`; a foto que vira exame ou documento sai da série. Atendimento de outro paciente: 404.
`GET /pacientes/{id}/fotos/series` [VerProntuario] → `{itens: [{serie, fotos: [{anexo_id, feito_em, titulo, atendimento_id}]}]}`, da mais antiga para a mais nova, a série mexida por último na frente. "Rosto de frente" e "rosto de frente" são a mesma. Sem `feito_em`, vale o dia do envio.

## Mapa do pé (módulo `mapa_pe`)
Para podologia. `Achado`: `{id, paciente_id, atendimento_id, lado: direito | esquerdo, vista: planta | dorso, x, y, tipo: calo | calosidade | fissura | unha_encravada | micose | verruga | ferida | outro, tamanho_mm, nota, situacao: aberto | resolvido, quando, resolvido_em, por, pode_mudar, versao}`. `x` e `y` de 0 a 1, com a origem no alto, à esquerda, dedos para cima. A `planta` é a sola vista por baixo: no pé direito, o dedão fica à direita. O `dorso` é visto de cima: no pé direito, o dedão fica à esquerda.
`GET /pacientes/{id}/pes` [VerProntuario] → `{itens}`, os abertos na frente. `POST /pacientes/{id}/pes` [EditarProntuario] `{id?, atendimento_id?, lado, vista, x, y, tipo, tamanho_mm?, nota?}` → 201. `PATCH /pes/{id}` `{versao, ...}` muda qualquer campo até encerrar o atendimento, ou por um dia sem ele (409 `ja_encerrado`, `passou_um_dia`); `situacao` muda em qualquer dia, porque é outra consulta quem diz que sarou. 422 `achado_invalido`. Aviso ao vivo `pe`, com o id do paciente.

## Boca e garganta (módulo `boca_garganta`) e a casa por cômodos (módulo `casa_comodos`)
A primeira é da fono, a segunda da terapia ocupacional. As duas marcam num lugar com nome. `mapa` é `garganta` ou `casa`. `Achado`: `{id, paciente_id, atendimento_id, mapa, lugar, tipo, grau: 1 | 2 | 3 | null, nota, combinado, situacao: aberto | resolvido, quando, resolvido_em, por, pode_mudar, versao}`.
- `garganta`. `lugar`: `nariz`, `labios`, `dentes`, `bochecha`, `mandibula`, `lingua_ponta`, `lingua_dorso`, `lingua_base`, `palato_duro`, `palato_mole`, `faringe`, `epiglote`, `laringe`, `esofago`. `tipo`: `forca`, `movimento`, `coordenacao`, `sensibilidade`, `postura`, `tamanho`, `sobra`, `lesao`, `dor`, `outro`.
- `casa`. `lugar`: `entrada`, `sala`, `corredor`, `escada`, `cozinha`, `quarto`, `banheiro`, `quintal`. `tipo`: `tapete`, `escuro`, `sem_apoio`, `molhado`, `degrau`, `fio`, `passagem`, `alcance`, `assento`, `porta`, `calor`, `ajuda`, `outro`.

`GET /pacientes/{id}/mapas/{mapa}` [VerProntuario] → `{itens, provas}`, os abertos na frente; `provas` só na garganta. `POST /pacientes/{id}/mapas/{mapa}` [EditarProntuario] `{id?, atendimento_id?, lugar, tipo, grau?, nota?, combinado?}` → 201. 409 `ja_aberto` para o mesmo tipo no mesmo lugar, 422 `achado_invalido`, e `falta_nota` em `outro`. `PATCH /mapas/{mapa}/{id}` `{versao, tipo?, grau?, nota?, combinado?, situacao?}`: `combinado` e `situacao` mudam em qualquer dia; o resto, até encerrar o atendimento ou por um dia sem ele (409 `ja_encerrado`, `passou_um_dia`).

`Prova` de deglutição: `{id, atendimento_id, nivel: 0 a 7, libera: sim | cuidado | nao, sinais, parou_em, manobra, nota, quando, por, versao}`. `nivel` segue o quadro da IDDSI (iddsi.org), que não pode ser alterado e tem crédito na tela. `sinais`: `tosse`, `pigarro`, `voz_molhada`, `engasgo`, `falta_de_ar`, `demora`, `escapa_labios`, `escapa_nariz`, `sobra_boca`, `varios_goles`. `POST /pacientes/{id}/degluticoes` [EditarProntuario] → 201, 422 `prova_invalida`. A prova não muda: a mais nova de cada consistência é a que vale. Quem libera é a pessoa; o sistema não conclui nada dos sinais. Aviso ao vivo `mapa`, com o id do paciente.

# Vigilância em dia (módulo `vigilancia`, `servidor/crates/vigilancia`, `0078_vigilancia.sql`)
Toda clínica recebe a vigilância sanitária. Os registros nascem na rotina e ficam prontos para mostrar. Permissão: `RegistrarRotina`, de todos menos o Financeiro. Quem configura (criar e mudar aparelho e roteiro) é `ConfigurarModulos`.

Todo `POST` que cria aceita `id`, e o mesmo pedido duas vezes grava uma só. Todo `PATCH` leva `versao` (409 `versao_antiga`); campo com `null` limpa. `norma` é sempre `{id, nome, assunto, situacao, conferida_em, endereco}`.

- **Aparelhos.** `Aparelho`: `{id, nome, onde, tipo, faixa: {de, ate} ou null, turnos: [manha, tarde, noite], todo_dia, calibrado_ate, revisado_ate, ativo, hoje: [{turno, comecou, falta, leitura ou null}], versao}`. `tipo`: `geladeira_vacina`, `geladeira_medicamento`, `freezer`, `ambiente`, `autoclave`, `outro`. `todo_dia` pede leitura também com a clínica fechada. `GET /aparelhos` → `{itens, turno, sugestoes: [{tipo, faixa, turnos, porque, normas, onde}]}`: só tem sugestão o que tem norma. `POST /aparelhos`, `PATCH /aparelhos/{id}`.
- **Temperatura.** `POST /aparelhos/{id}/leituras` `{id?, atual, minima?, maxima?, nota?, corrige?, motivo?, confirmo?}` → `{leitura, aparelho, ocorrencia ou null}`. Longe demais da faixa (mais de três vezes a largura dela, e nunca menos de 10 graus) responde 409 `confirme_a_temperatura`: a pessoa olha de novo o visor e manda com `confirmo: true`. `GET /aparelhos/{id}/leituras?de&ate` → `{de, ate, itens, faltas: [{dia, turno}]}`, até 100 dias. `Leitura`: `{id, aparelho_id, quando, dia, turno, atual, minima, maxima, faixa, fora, nota, por, corrige, motivo, corrigida_por, ocorrencia_id}`. Manhã até 12h, tarde até 18h, no fuso da clínica. A da manhã não dispensa a da tarde, e turno sem leitura aparece como falta. Leitura não se apaga: corrige com outra, com motivo (422 `falta_motivo`, 409 `ja_corrigida`), e a correção vale para o turno da errada. Fora da faixa abre uma ocorrência sozinha; enquanto ela está aberta, a próxima fora da faixa entra nela.
- **Ocorrências.** `{id, o_que, origem: leitura | lista | ciclo | pessoa, aparelho_id, aparelho (nome), resposta_id, item, ciclo_id, lote, aberta_em, por, acao, responsavel, prazo, atrasada, conferida: null ou {por, quando, como_ficou}, situacao: aberta | andando | fechada, leituras, ultima, corrigida, versao}`. `ultima` é a leitura que vale agora naquele aparelho (na fechada, a que valia ao fechar) e `corrigida`, `{atual, motivo}`, aparece quando a leitura que abriu a ocorrência estava errada. `GET /ocorrencias?situacao=abertas|fechadas&cursor` → `{itens, cursor, equipe: [{id, nome}]}`. `POST /ocorrencias` `{id?, o_que, aparelho_id?, acao?, responsavel_id?, prazo?}`, ou `{resposta_id, item}` para o item respondido com não. `PATCH /ocorrencias/{id}` `{versao, acao?, responsavel_id?, prazo?}`. `POST /ocorrencias/{id}/conferir` `{versao, como_ficou}`: 409 `falta_acao` ou `falta_responsavel`, e o banco cobra o mesmo.
- **Roteiros.** `GET /listas` → `{itens: [{id, nome, da_casa, vale, norma, cada_dias, itens: [{id, texto, onde}], ativo, versao, ultima}]}`. Os da norma moram no código, com o artigo em `onde`, e têm nome como id (`funcionamento`, `vacina`, `geladeira`, `residuos`, `esterilizacao`). A clínica cria os dela: `POST /listas` `{id?, nome, itens: [{id?, texto}], cada_dias?}`, `PATCH /listas/{id}`. `POST /listas/{id}/respostas` `{id?, respostas: {item: sim | nao | nao_se_aplica}, notas?: {item: texto}}`: todos os itens (422 `falta_item`), e o que não se aplica sai da conta. `GET /listas/respostas?lista&cursor` → `{id, lista, nome, quando, por, sim, nao, por_cento, itens: [{id, texto, onde, resposta, nota, ocorrencia_id}]}`. A resposta guarda o roteiro como estava no dia.
- **Papéis com validade.** `GET /papeis-da-casa` → `{itens: [{id, nome, tipo, numero, onde, vence_em, faltam, aviso: vencido | 7 | 30 | 60 | null, ativo, versao}], ajuda: [{tipo, texto, norma, onde, meses?}], tipos}`, com `tipos` na ordem em que a tela oferece. O módulo `papeis_em_dia` dá só estas rotas a nutrição, psicologia, fono e terapia ocupacional, sem as normas de sala. O que vence em até 30 dias aparece no Hoje da gerência. `POST /papeis-da-casa` `{id?, nome, tipo, numero?, onde?, vence_em}`, `PATCH /papeis-da-casa/{id}`. `tipo`: `alvara`, `licenca`, `conselho`, `cnes`, `seguro`, `certificado`, `contrato`, `manutencao`, `pragas`, `agua`, `residuos`, `treinamento`, `outro`. O arquivo do papel ainda não se anexa: `anexos` pede paciente.
- **Esterilização** (módulo `esterilizacao`). `Ciclo`, que na tela se chama lote: `{id, numero, aparelho_id, aparelho (nome), quando, por, metodo, implante, indicador: {quimico: passou | falhou | null, biologico: incubando | negativo | positivo | null}, situacao: esperando | liberado | reprovado, liberado: {por, quando}, reprovado: {por, quando, motivo}, conta: {total, pronto, esperando, usado, vencido, recolhido}, versao}`. `GET /ciclos?cursor` → `{itens, cursor, antes: [{o_que, dias, quantos}], metodos}`. `GET /ciclos/{id}` traz também `pacotes`. `POST /ciclos` `{id?, aparelho_id, metodo, implante?, biologico?, pacotes: [{o_que, vence_em, quantos?}]}` (implante exige biológico). `POST /ciclos/{id}/resultado` `{versao, quimico?, biologico?}`: `falhou` ou `positivo` reprova na hora. `POST /ciclos/{id}/liberar` `{versao}` (409 `falta_indicador`), `POST /ciclos/{id}/reprovar` `{versao, motivo}`. Reprovado não volta, recolhe os pacotes e abre uma ocorrência. `GET /ciclos/{id}/etiquetas?papel=rolo|a4&pacote` é PDF.
- **Pacotes.** `{id, codigo: "214-03", o_que, vence_em, ciclo_id, situacao: pronto | esperando | usado | vencido | recolhido, recolhido: {quando, motivo}, usado: {id, quando, por, paciente_id, paciente, atendimento_id}, versao}`. Usado que depois foi recolhido continua `usado`, com `recolhido` preenchido. Sem `VerFichaPaciente`, `paciente` vem `{oculto: true}`. `GET /pacotes/{codigo}` traz também `lote`, `metodo` e `esterilizado_em`, e aceita o código sem traço; número que não existe volta 404 `etiqueta_nao_achada`, que pede para conferir e não usar o pacote. `POST /pacotes/{codigo}/usar` `{id?, paciente_id ou atendimento_id}` pede também `VerFichaPaciente`; recusas `pacote_usado`, `pacote_vencido`, `pacote_recolhido`, `pacote_esperando`. `POST /pacotes/{codigo}/recolher` `{versao, motivo}`. `GET /pacientes/{id}/pacotes`. Toda vez que o nome de um paciente sai daqui, fica no histórico de leitura do prontuário dele.
- **Hoje e a pasta.** `GET /vigilancia/hoje` → `{dia, turno, itens: [{tipo: leitura | extremos | ocorrencia | lote | papel | aparelho | roteiro | pacotes, urgencia: agora | atrasado | hoje | logo, titulo, porque, id, turno?, onde?}], leituras: {feitas, pedidas}, perdidas: [{id, nome, turno}]}`. `GET /vigilancia/pasta?de&ate`: PDF de até 186 dias, sem nome de paciente: o que alguém escreveu com o nome sai como "um paciente".
- O aviso ao vivo é `vigilancia`.
