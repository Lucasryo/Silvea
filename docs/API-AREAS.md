# Áreas da saúde: contrato

Médica não é a única clínica. Cada área muda **quatro coisas**: a palavra que a tela usa, a ficha que se preenche, as ferramentas do atendimento e o papel que sai. O resto (agenda, dinheiro, equipe, desfazer) é o mesmo sistema. Vale tudo de `API.md` e `CONSTRUCAO.md`: `clinica_id`, `proteger()`, `App::tx`, vizinho, versão, `x-passo`, histórico.

Servidor em `servidor/crates/areas` (`0071_areas.sql`), `servidor/crates/nutricao` (`0075_nutricao.sql`) e `servidor/crates/veterinaria` (`0076_veterinaria.sql`), lista fixa em `nucleo::areas`. Telas em `web/src/areas`.

## Quais
`medica`, `odonto`, `nutricao`, `veterinaria`, `psicologia`, `fisioterapia`, `fono`, `terapia_ocupacional`, `estetica`, `podologia`. A clínica escolhe uma ou várias. O profissional tem a sua, pelo conselho (CRM, CRO, CRN, CRMV, CRP, CREFITO, CRFa, CRBM, COREN), e a gerência pode dizer outra.

| Rota | O que faz |
|---|---|
| `GET /areas` | `{itens: [{id, nome, texto, conselho, modulos: [id], escolhida}], ordem: [ids escolhidos, o principal primeiro], palavras: {um, uns, este, novo, responsavel}, minha: id ou null, mais: [id], versao}`. `palavras` é da área principal, a primeira escolhida: `paciente`, `pacientes`, `este paciente`, `Novo paciente`; em veterinária `animal`, `animais`, `este animal`, `Novo animal` e `responsavel: "tutor"`. `minha` é a do profissional que está na sessão: a que a gerência disse, ou a do conselho; CREFITO serve a duas, e vale a que a clínica escolheu. `mais` são as escolhidas depois da principal. `versao` é 0 para quem nunca escolheu. Quem tem GerenciarUsuarios recebe também `profissionais: [{id, nome, conselho, area, dita}]`, e `dita` é a que a gerência escreveu |
| `PUT /areas` [ConfigurarModulos] `{areas: [id em ordem], versao}` | Liga os módulos que a área usa e a clínica alcança; nunca desliga. Devolve o mesmo do `GET`, com `ligou: [id]` e `fora: [id]`, o que o plano não leva. 422 `area_desconhecida`, `sem_area` |
| `PUT /profissionais/{id}/area` [GerenciarUsuarios] `{area ou null}` | 204. Nulo volta ao que o conselho diz |

## Fichas da área (módulo `modelos_especialidade`)
Uma peça só para antropometria, sinais do animal, dor, amplitude, força e escalas. A definição mora no servidor (`areas::fichas`), e a tela desenha pelo que ela diz.

`Ficha`: `{id, area, nome, texto, partes: [{nome, campos: [{id, nome, curto, tipo, unidade, min, max, casas, opcoes: [{v, t}], ajuda}]}], contas: [{id, nome, unidade, casas, formula, fonte}], linhas: [id que vira gráfico]}`. `tipo`: `numero`, `escolha`, `escala` (0 a 10), `lado` (direito e esquerdo no mesmo campo), `texto`. `formula` é o nome da conta em palavras, e `fonte` a referência publicada: a tela sempre mostra as duas.
A `Ficha` traz ainda `areas: [id]`, `credito` (o que a licença da escala manda mostrar, ou null), e o campo pode trazer `comum: [{especie, de, ate, fonte}]`, a faixa publicada. A `Avaliacao` traz `pode_mudar` e `avisos: [texto]`. Conta de faixa volta em texto; as outras, em número.
Recusas de todas as ferramentas daqui: 422 `ficha_desconhecida`, `campo_desconhecido`, `fora_da_faixa`, `vazia`, `data_futura`, `texto_longo`; 409 `versao_antiga`. Toda lista anda por `cursor`, de 30 em 30. Mudança avisa ao vivo com `mudou` `{tipo, id do paciente, versao}`, `tipo`: `avaliacao`, `vacina`, `tratamento`, `aplicacao`. A anotação sigilosa não avisa.

| Rota | O que faz |
|---|---|
| `GET /fichas?area` [VerProntuario] | `{itens: [Ficha]}` |
| `GET /pacientes/{id}/avaliacoes?ficha&cursor` [VerProntuario] | `{itens: [{id, ficha, quando, por, valores: {campo: v}, contas: {conta: v}, faltou: {conta: "o que falta para calcular"}, nota, atendimento_id, versao}], cursor}`, da mais nova |
| `POST /pacientes/{id}/avaliacoes` [EditarProntuario] `{id?, ficha, quando?, valores, nota?, atendimento_id?}` | 201. O servidor confere faixa e faz as contas; a tela só mostra. 422 `fora_da_faixa` diz o campo |
| `PATCH /avaliacoes/{id}`, `DELETE /avaliacoes/{id}` `{versao, ...}` | Só quem fez, e enquanto o atendimento não encerrou. Sem atendimento, vale por um dia. Depois, faz outra. 409 `ja_encerrado`, `passou_um_dia` |
| `POST /fichas/{id}/conta` [EditarProntuario] `{paciente_id, valores}` | `{contas, faltou, fora: {campo: "o que não vale"}, avisos}`. Não grava: é a conta ao vivo, e um campo pela metade não derruba os outros |
| `GET /pacientes/{id}/avaliacoes/linhas?ficha` [VerProntuario] | `{linhas: [{id, nome, unidade, pontos: [{em, v}]}]}`, até 60 pontos |

Fichas do começo:
- `antropometria` (nutrição, médica): peso, altura, cintura, quadril, braço, panturrilha, dobras (tríceps, bíceps, subescapular, suprailíaca, abdominal, coxa, peitoral, axilar média). Contas: IMC, cintura por altura, cintura por quadril, gordura por dobras (Jackson e Pollock, 3 e 7 dobras, com Siri), massa magra, gasto de repouso (Mifflin e St Jeor), gasto do dia (nível de atividade).
- `sinais_animal` (veterinária): temperatura, frequência cardíaca e respiratória, enchimento capilar, mucosas, hidratação, escore corporal de 1 a 9, peso. Faixa do que é comum por espécie só com fonte publicada; sem fonte, não mostra.
- `dor_e_movimento` (fisioterapia): dor de 0 a 10, articulação, movimento, graus dos dois lados, força de 0 a 5.
- `phq9` e `gad7` (psicologia, médica): as perguntas, a soma e a faixa publicada. A pergunta 9 do PHQ-9 acima de zero mostra um aviso para conversar agora, sem diagnóstico.
- `fala_e_degluticao` (fono), `atividades_do_dia` (terapia ocupacional), `pe` (podologia), `pele` (estética).
Só entra escala de uso livre. Na dúvida, fica fora e vai para a lista do que falta.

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
| `GET /planos-alimentares` [VerProntuario] | Os que a clínica está usando: `{itens: [{id, nome, situacao, ate, paciente: {id, nome}, por}]}`, rascunho primeiro, depois o que vence antes. Até 100, sem a comida |
| `POST /pacientes/{id}/planos-alimentares` [EditarProntuario] `{id?, nome, a_partir_de?}` | Rascunho. `a_partir_de` copia outro, do mesmo paciente ou de um modelo da clínica |
| `PUT /planos-alimentares/{id}` `{versao, nome, meta, refeicoes, orientacoes, de, ate}` | O rascunho inteiro. A soma volta pronta. 409 `ja_vale` |
| `POST /planos-alimentares/{id}/valer` `{versao}` | Congela o texto e encerra o anterior. Só quem tem conselho. 409 `sem_conselho`, `vazio` |
| `POST /planos-alimentares/{id}/encerrar`, `/copiar`, `/modelo` | `modelo` guarda sem o nome do paciente |
| `GET /planos-alimentares/{id}/compras?dias` [VerProntuario] | `{grupos: [{nome, itens: [{nome, gramas, medida, quantidade}]}]}` |
| `GET /planos-alimentares/{id}/papel` [VerProntuario] | PDF pela `papel` |

### Receitas
`ReceitaDeCozinha`: `{id, nome, rende: {porcoes, gramas ou null}, ingredientes: [{alimento_id, nome, gramas, medida, quantidade}], preparo, minutos, alergenos: [..], por_porcao: {kcal, ...}, sem_dado: [nutriente], versao}`. `GET`, `POST /receitas-de-cozinha`, `GET`, `PUT`, `DELETE /receitas-de-cozinha/{id}`. São da clínica, sem paciente. Entram na refeição como um alimento, na busca e nas trocas, e a lista de compras abre os ingredientes. `gramas` é o peso pronto: sem ele, a porção é a conta do que entrou, e a tela diz. Alérgeno que bate com o que está no prontuário do paciente aparece como aviso, nunca bloqueia.
Na busca de alimentos, a receita vem como `Alimento` com o `id` dela, `grupo` "Receitas da clínica", `por_100g`, a medida `porção` e `receita: {minutos, alergenos}`. No item da refeição, `alimento_id` é esse mesmo `id`, e o servidor sabe qual é qual. Lista: `{itens: [{id, nome, rende, minutos, alergenos, por_porcao, versao}]}`. Criar e guardar: `{id?, versao (no PUT), nome, rende, ingredientes: [{alimento_id, gramas, medida, quantidade}], preparo, minutos, alergenos}`. Receita dentro de receita não entra.

No celular do paciente (`/p`), assunto `plano_alimentar`: as refeições do dia, as trocas e a lista de compras, só leitura. `POST /links {assunto: "plano_alimentar", assunto_id}` com o plano valendo (409 `rascunho` se não vale). `POST /p/abrir` devolve `plano_alimentar: {nome, por: {nome, conselho}, de, ate, orientacoes, refeicoes: [as do plano, com as trocas], compras: {grupos}, compras_dias: 7, receitas: [{id, nome, rende, ingredientes, preparo, minutos}]}`, sem meta nem soma: o paciente vê comida, não caloria.
A lista de planos vem curta: `{itens: [{id, nome, situacao, de, ate, kcal, por, versao}]}`; `GET /modelos-alimentares` [EditarProntuario] traz os guardados da clínica no mesmo formato.

Detalhes que valem para as três:
- A primeira página de `GET /alimentos` traz `grupos: [nome]`. O alimento da clínica e a receita trazem `versao`; a receita, `sem_dado` e `rende_g`. O catálogo vem sem medida caseira: a clínica ensina, e a medida que ela escreveu num plano volta em `medidas` da próxima vez.
- Alimento: 409 `do_catalogo` (não é da clínica), 422 `sem_nutriente`, `fora_da_faixa`, `gramas_invalidas`. Troca de alimento sem energia medida: 409 `sem_energia`. Em `diferenca`, o que um dos dois não tem fica de fora.
- Receita: aceita `grupo`, para trocar com alimentos do mesmo grupo; sem ele, "Receitas da clínica". Traz `porcao_g`. 422 `receita_na_receita`, `alimento_desconhecido`. `PUT` e `PATCH` levam `versao`; `DELETE` só tira da busca.
- `situacao` de um modelo é `modelo`. O plano traz `avisos: [{refeicao_id, item_id, alimento, por, alergia}]`, o que bate com uma alergia da ficha. `DELETE /planos-alimentares/{id}` apaga rascunho e modelo. O nome do alimento é sempre o do servidor. 422 `hora_invalida`, `datas_trocadas`, `meta_invalida`, `plano_grande`; 409 `e_modelo`, `nao_vale`.
- `/copiar` e `/modelo` aceitam `{id?, nome?}`. O link do celular vale até o plano acabar, no máximo 90 dias, e fecha quando ele encerra.

## Veterinária (módulo `veterinaria`)
O animal é o paciente. O tutor é uma pessoa à parte, com um ou mais animais. O telefone e o e-mail do tutor são copiados para o cadastro do animal, e por isso confirmação, cobrança e recado já funcionam. Mudou no tutor, muda em todos os animais dele, na mesma transação.

`Tutor`: `{id, nome, cpf, telefone, email, endereco, animais: [{id, nome, especie}], versao}`. `Animal`: `{paciente_id, tutor: {id, nome, telefone}, especie, raca, sexo: macho | femea | null, castrado, pelagem, microchip, porte, nascimento, nascimento_estimado, peso: {kg, em}, versao}`. `especie`: `cao`, `gato`, `ave`, `roedor`, `coelho`, `reptil`, `cavalo`, `bovino`, `outro`.

| Rota | O que faz |
|---|---|
| `GET /tutores?busca&cursor` [VerFichaPaciente], `POST /tutores` [EditarPaciente], `GET`, `PATCH /tutores/{id}` | |
| `POST /animais` [EditarPaciente] `{id?, tutor_id ou tutor: {...}, nome, especie, raca?, sexo?, castrado?, pelagem?, microchip?, porte?, nascimento?, nascimento_estimado?}` | Cria o paciente, o animal e, se vier, o tutor, juntos. Se `id` já é de uma ficha sem dados de animal (lista importada, ou clínica que ligou a veterinária depois), completa aquela ficha em vez de criar outra: o CPF, o telefone e o e-mail que estavam nela passam para o tutor, no que ele não tiver, e o nascimento só muda se vier. 409 `microchip_repetido`, `cpf_repetido` quando o CPF da ficha já é de outro tutor. A ficha da clínica ao lado nem se vê: o `id` dela aqui conta como novo |
| `GET`, `PATCH /pacientes/{id}/animal` | |
| `POST /pacientes/{id}/animal/tutor` [EditarPaciente] `{tutor_id, motivo, versao?}` | Trocou de tutor. O histórico guarda |
| `GET /animais?ids` [VerFichaPaciente] | Até 60 ids de paciente, para a agenda e o dia dizerem de quem é: `{itens: [{paciente_id, especie, raca, tutor: {id, nome, telefone}}]}` |
| `GET /racas?especie&busca` | Lista curta e fixa. Raça fora dela entra como texto |
| `POST /doses` [Prescrever] `{peso_kg, dose_mg_kg, concentracao_mg_ml?, mg_por_comprimido?, vezes_ao_dia?, dias?}` | `{mg, ml?, comprimidos?, total?, conta: "12 kg x 10 mg/kg = 120 mg"}`. Só faz a conta do que a pessoa digitou. Não sugere dose. `total: {vezes, mg, ml?, comprimidos?}` sai do número exato, e `arredondado` diz que algum resultado não termina: a conta escreve "cerca de" |

O contato e o CPF do animal são do tutor: `PATCH /pacientes/{id}` em telefone, e-mail ou CPF de um animal não pega, o banco repõe os do tutor. A busca de paciente acha o animal pelo nome, telefone e CPF do tutor. O `Animal` traz também `nome`, que se muda em `PATCH /pacientes/{id}`. 409 `cpf_repetido` (outro tutor); 422 `sem_tutor`, `especie_invalida`, `microchip_invalido`, `nascimento_invalido`. Juntar fichas: 409 `tutor_diferente`, `dois_internados`, `dois_planos_alimentares`.

### Internação (módulo `internacao`)
`Internado`: `{id, paciente: {id, nome, especie, tutor}, box, desde, motivo, por, cuidados: [{id, texto, a_cada_h, ultimo: {quando, por, nota}, proximo}], alta: null ou {quando, por, nota}, versao}`.
`GET /internacao` [VerProntuario], `POST /internacao` [EditarProntuario] `{id?, paciente_id, box, motivo, cuidados: [{texto, a_cada_h}]}` (409 `box_ocupado`, `ja_internado`), `PATCH /internacao/{id}`, `POST /internacao/{id}/cuidados/{cuidado}/fiz` `{nota?, valores?}`, `POST /internacao/{id}/alta` `{versao, nota}`. Cuidado atrasado aparece primeiro. `GET /internacao` devolve `{agora, itens, boxes: [nome dos que já foram usados]}`. `PATCH` recebe `{versao, box?, motivo?, cuidados?: [{id?, texto, a_cada_h}]}`: cuidado com `id` muda, sem `id` entra, e o que não veio sai. `fiz` devolve o `Internado` inteiro. Mudança avisa ao vivo com `mudou` `{tipo: "internacao"}`.
`GET /internacao/{id}` traz o `Internado` com `feitos: [{id, cuidado_id, texto, quando, por, nota, valores}]`, e `GET /pacientes/{id}/internacoes`, todas dele, também as encerradas. O texto de cada feito é o do cuidado na hora. `fiz` aceita `id`, para o toque repetido contar uma vez, e vale também para quem tem ChecarInfusao: é a enfermagem que cuida do box. Depois da alta, 409 `ja_teve_alta`.

## Vacinas (módulo `vacinas`), para gente e para animal
`Dose`: `{id, vacina, dose, aplicada_em, lote, fabricante, validade, local, por, fora: bool, proxima_em, versao}`. `fora` é a que foi tomada em outro lugar.
`GET`, `POST /pacientes/{id}/vacinas`, `PATCH`, `DELETE /vacinas/{id}` [EditarProntuario ou ChecarInfusao: a enfermagem dá a vacina e escreve na carteira]; `GET /vacinas/vencendo?ate&cursor` [VerFichaPaciente]: quem tem dose para tomar, com telefone e a mensagem pronta; `GET /pacientes/{id}/vacinas/papel`: a carteira. A data da próxima é a pessoa quem diz; o sistema não inventa calendário.
`vencendo` devolve `{itens: [{id, paciente: {id, nome}, tutor: {id, nome, telefone} ou null, telefone, vacina, dose, proxima_em, atrasada, mensagem}], cursor}`, até 30 dias à frente quando não vem `ate`. Do animal, o telefone é o do tutor e a mensagem fala com ele. Sai da lista quem já tomou outra dose da mesma vacina. 422 `lote_vencido` (menos a de fora), `proxima_antes`.

## Sessões (módulo `sessoes_fisio`, nome na tela "Sessões contadas")
Para fisioterapia, fono, psicologia, estética. `Tratamento`: `{id, paciente_id, nome, area, total, feitas, faltas, objetivo, profissional, situacao: andando | terminado | parado, sessoes: [{n, quando, atendimento_id, como: feita | faltou | desmarcou, nota}], versao}`.
`GET`, `POST /pacientes/{id}/tratamentos`, `PATCH /tratamentos/{id}`, `POST /tratamentos/{id}/sessoes` `{id?, como, atendimento_id?, nota?}`, `DELETE /tratamentos/{id}/sessoes/{sessao}`, `GET /tratamentos/acabando` [VerFichaPaciente]: quem está na última ou na penúltima.
Criar: `{id?, nome, total, area?, objetivo?, profissional_id?}`. `GET /tratamentos/na-agenda?de&ate` [VerAgenda]: `{itens: [{compromisso_id, tratamento_id, nome, n, total}]}`, a sessão que cada horário é ou vai ser, contando os de antes do mesmo paciente com o mesmo profissional. Uma consulta só, até 45 dias, e só com o módulo ligado.
A sessão traz também `id`, e `n` é nulo na que não aconteceu: falta e desmarcada não contam. `POST` da sessão aceita `quando` e devolve o `Tratamento` inteiro, como o `DELETE`. 409 `ja_contada` (o mesmo atendimento duas vezes), `completo`, `parado`, `terminado`; diminuir o total abaixo do que já fez, 409 `ja_fez_mais`. `acabando`: `{itens: [{id, paciente: {id, nome}, telefone, nome, profissional, total, feitas, restam, versao}], cursor}`, sem o objetivo.

## Anotação sigilosa (módulo `nota_sigilosa`)
Registro à parte do prontuário (Resolução CFP 1/2009). O sistema só abre para o autor: nem gerência, nem painel. O texto fica cifrado pelo cofre, com o autor no assunto. Aparece para os outros só que existe, de quem é e a data: a lista é `{itens: [{id, de: {id, nome}, minha, quando, versao}]}`, e o texto só vem em `GET /sigilosas/{id}`.
`GET`, `POST /pacientes/{id}/sigilosas`, `GET /sigilosas/{id}` (outro autor: 403 `so_o_autor`), `PUT /sigilosas/{id}` `{versao, texto}`, `DELETE`. Fora do resumo, da IA, do papel, da busca e do registro. No arquivo de levar embora vai cifrada, com aviso.
Cabem perto de 16 mil letras (422 `texto_longo`), e tudo ocupa o mesmo tamanho no banco, para nem o quanto foi escrito aparecer. `POST` e `PUT` devolvem o cartão sem o texto. Cada `PUT` é um passo do histórico: a tela grava no botão, não a cada pausa. Só quem escreveu desfaz.

## Mapa de aplicação (módulo `mapa_aplicacao`)
`Aplicacao`: `{id, quando, por, desenho: rosto | corpo, pontos: [{id, x, y, produto, lote, validade, quantidade, unidade: U | ml, plano, nota}], somas: [{produto, unidade, total}], atendimento_id, versao}`. `x` e `y` de 0 a 1. `limites: [{produto, maximo}]` guarda o que a pessoa escreveu como limite dela, e volta com a aplicação.
`GET`, `POST /pacientes/{id}/aplicacoes`, `PUT /aplicacoes/{id}`, `POST /aplicacoes/{id}/repetir`: rascunho igual ao de antes, sem lote. Lote vencido não grava: 422 `lote_vencido`. Avisa quando a soma passa do que a pessoa escreveu como limite dela.
`repetir` não grava: devolve `{de, paciente_id, desenho, pontos, limites, somas, avisos}`, com ids novos e sem lote nem validade, para a tela mostrar e a pessoa guardar pelo `POST`. O limite aceita `unidade`; sem ela, vale para as duas. A `Aplicacao` traz `avisos` e `pode_mudar`. Só quem fez muda, até encerrar ou por um dia. Quantidade é obrigatória e maior que zero. 422 `mapa_invalido`.

# Vigilância em dia (módulo `vigilancia`, `servidor/crates/vigilancia`, `0078_vigilancia.sql`)
Toda clínica recebe a vigilância sanitária. Os registros nascem na rotina e ficam prontos para mostrar. Permissão: `RegistrarRotina`, de todos menos o Financeiro. Quem configura (criar e mudar aparelho e roteiro) é `ConfigurarModulos`.

Todo `POST` que cria aceita `id`, e o mesmo pedido duas vezes grava uma só. Todo `PATCH` leva `versao` (409 `versao_antiga`); campo com `null` limpa. `norma` é sempre `{id, nome, assunto, situacao, conferida_em, endereco}`.

- **Aparelhos.** `Aparelho`: `{id, nome, onde, tipo, faixa: {de, ate} ou null, turnos: [manha, tarde, noite], todo_dia, calibrado_ate, revisado_ate, ativo, hoje: [{turno, comecou, falta, leitura ou null}], versao}`. `tipo`: `geladeira_vacina`, `geladeira_medicamento`, `freezer`, `ambiente`, `autoclave`, `outro`. `todo_dia` pede leitura também com a clínica fechada. `GET /aparelhos` → `{itens, turno, sugestoes: [{tipo, faixa, turnos, porque, normas, onde}]}`: só tem sugestão o que tem norma. `POST /aparelhos`, `PATCH /aparelhos/{id}`.
- **Temperatura.** `POST /aparelhos/{id}/leituras` `{id?, atual, minima?, maxima?, nota?, corrige?, motivo?}` → `{leitura, aparelho, ocorrencia ou null}`. `GET /aparelhos/{id}/leituras?de&ate` → `{de, ate, itens, faltas: [{dia, turno}]}`, até 100 dias. `Leitura`: `{id, aparelho_id, quando, dia, turno, atual, minima, maxima, faixa, fora, nota, por, corrige, motivo, corrigida_por, ocorrencia_id}`. Manhã até 12h, tarde até 18h, no fuso da clínica. A da manhã não dispensa a da tarde, e turno sem leitura aparece como falta. Leitura não se apaga: corrige com outra, com motivo (422 `falta_motivo`, 409 `ja_corrigida`), e a correção vale para o turno da errada. Fora da faixa abre uma ocorrência sozinha; enquanto ela está aberta, a próxima fora da faixa entra nela.
- **Ocorrências.** `{id, o_que, origem: leitura | lista | ciclo | pessoa, aparelho_id, aparelho (nome), resposta_id, item, ciclo_id, lote, aberta_em, por, acao, responsavel, prazo, atrasada, conferida: null ou {por, quando, como_ficou}, situacao: aberta | andando | fechada, leituras, versao}`. `GET /ocorrencias?situacao=abertas|fechadas&cursor` → `{itens, cursor, equipe: [{id, nome}]}`. `POST /ocorrencias` `{id?, o_que, aparelho_id?, acao?, responsavel_id?, prazo?}`, ou `{resposta_id, item}` para o item respondido com não. `PATCH /ocorrencias/{id}` `{versao, acao?, responsavel_id?, prazo?}`. `POST /ocorrencias/{id}/conferir` `{versao, como_ficou}`: 409 `falta_acao` ou `falta_responsavel`, e o banco cobra o mesmo.
- **Roteiros.** `GET /listas` → `{itens: [{id, nome, da_casa, vale, norma, cada_dias, itens: [{id, texto, onde}], ativo, versao, ultima}]}`. Os da norma moram no código, com o artigo em `onde`, e têm nome como id (`funcionamento`, `vacina`, `geladeira`, `residuos`, `esterilizacao`). A clínica cria os dela: `POST /listas` `{id?, nome, itens: [{id?, texto}], cada_dias?}`, `PATCH /listas/{id}`. `POST /listas/{id}/respostas` `{id?, respostas: {item: sim | nao | nao_se_aplica}, notas?: {item: texto}}`: todos os itens (422 `falta_item`), e o que não se aplica sai da conta. `GET /listas/respostas?lista&cursor` → `{id, lista, nome, quando, por, sim, nao, por_cento, itens: [{id, texto, onde, resposta, nota, ocorrencia_id}]}`. A resposta guarda o roteiro como estava no dia.
- **Papéis com validade.** `GET /papeis-da-casa` → `{itens: [{id, nome, tipo, numero, onde, vence_em, faltam, aviso: vencido | 7 | 30 | 60 | null, ativo, versao}], ajuda: [{tipo, texto, norma, onde, meses?}]}`. `POST /papeis-da-casa` `{id?, nome, tipo, numero?, onde?, vence_em}`, `PATCH /papeis-da-casa/{id}`. `tipo`: `alvara`, `licenca`, `contrato`, `manutencao`, `pragas`, `agua`, `residuos`, `treinamento`, `outro`. O arquivo do papel ainda não se anexa: `anexos` pede paciente.
- **Esterilização** (módulo `esterilizacao`). `Ciclo`, que na tela se chama lote: `{id, numero, aparelho_id, aparelho (nome), quando, por, metodo, implante, indicador: {quimico: passou | falhou | null, biologico: incubando | negativo | positivo | null}, situacao: esperando | liberado | reprovado, liberado: {por, quando}, reprovado: {por, quando, motivo}, conta: {total, pronto, esperando, usado, vencido, recolhido}, versao}`. `GET /ciclos?cursor` → `{itens, cursor, antes: [{o_que, dias, quantos}], metodos}`. `GET /ciclos/{id}` traz também `pacotes`. `POST /ciclos` `{id?, aparelho_id, metodo, implante?, biologico?, pacotes: [{o_que, vence_em, quantos?}]}` (implante exige biológico). `POST /ciclos/{id}/resultado` `{versao, quimico?, biologico?}`: `falhou` ou `positivo` reprova na hora. `POST /ciclos/{id}/liberar` `{versao}` (409 `falta_indicador`), `POST /ciclos/{id}/reprovar` `{versao, motivo}`. Reprovado não volta, recolhe os pacotes e abre uma ocorrência. `GET /ciclos/{id}/etiquetas?papel=rolo|a4&pacote` é PDF.
- **Pacotes.** `{id, codigo: "214-03", o_que, vence_em, ciclo_id, situacao: pronto | esperando | usado | vencido | recolhido, recolhido: {quando, motivo}, usado: {id, quando, por, paciente_id, paciente, atendimento_id}, versao}`. Usado que depois foi recolhido continua `usado`, com `recolhido` preenchido. Sem `VerFichaPaciente`, `paciente` vem `{oculto: true}`. `GET /pacotes/{codigo}` traz também `lote`, `metodo` e `esterilizado_em`, e aceita o código sem traço. `POST /pacotes/{codigo}/usar` `{id?, paciente_id ou atendimento_id}` pede também `VerFichaPaciente`; recusas `pacote_usado`, `pacote_vencido`, `pacote_recolhido`, `pacote_esperando`. `POST /pacotes/{codigo}/recolher` `{versao, motivo}`. `GET /pacientes/{id}/pacotes`. Toda vez que o nome de um paciente sai daqui, fica no histórico de leitura do prontuário dele.
- **Hoje e a pasta.** `GET /vigilancia/hoje` → `{dia, turno, itens: [{tipo: leitura | extremos | ocorrencia | lote | papel | aparelho | roteiro | pacotes, urgencia: agora | atrasado | hoje | logo, titulo, porque, id, turno?, onde?}], leituras: {feitas, pedidas}, perdidas: [{id, nome, turno}]}`. `GET /vigilancia/pasta?de&ate`: PDF de até 186 dias, sem nome de paciente: o que alguém escreveu com o nome sai como "um paciente".
- O aviso ao vivo é `vigilancia`.
