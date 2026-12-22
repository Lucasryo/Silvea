# Áreas da saúde: contrato

Médica não é a única clínica. Cada área muda **quatro coisas**: a palavra que a tela usa, a ficha que se preenche, as ferramentas do atendimento e o papel que sai. O resto (agenda, dinheiro, equipe, desfazer) é o mesmo sistema. Vale tudo de `API.md` e `CONSTRUCAO.md`: `clinica_id`, `proteger()`, `App::tx`, vizinho, versão, `x-passo`, histórico.

Servidor em `servidor/crates/areas` (`0071_areas.sql`), `servidor/crates/nutricao` (`0075_nutricao.sql`) e `servidor/crates/veterinaria` (`0076_veterinaria.sql`), lista fixa em `nucleo::areas`. Telas em `web/src/areas`.

## Quais
`medica`, `odonto`, `nutricao`, `veterinaria`, `psicologia`, `fisioterapia`, `fono`, `terapia_ocupacional`, `estetica`, `podologia`. A clínica escolhe uma ou várias. O profissional tem a sua, pelo conselho (CRM, CRO, CRN, CRMV, CRP, CREFITO, CRFa, CRBM, COREN), e a gerência pode dizer outra.

| Rota | O que faz |
|---|---|
| `GET /areas` | `{itens: [{id, nome, texto, conselho, modulos: [id], escolhida}], palavras: {um, uns, este, novo, responsavel}, minha: id ou null, mais: [id]}`. `palavras` é da área principal, a primeira escolhida: `paciente`, `pacientes`, `este paciente`, `Novo paciente`; em veterinária `animal`, `animais`, `este animal`, `Novo animal` e `responsavel: "tutor"`. `minha` é a do profissional que está na sessão |
| `PUT /areas` [ConfigurarModulos] `{areas: [id em ordem], versao}` | Liga os módulos que a área usa e a clínica alcança; nunca desliga. Devolve o mesmo do `GET`, com `ligou: [id]` e `fora: [id]`, o que o plano não leva. 422 `area_desconhecida`, `sem_area` |
| `PUT /profissionais/{id}/area` [GerenciarUsuarios] `{area ou null}` | 204. Nulo volta ao que o conselho diz |

## Fichas da área (módulo `modelos_especialidade`)
Uma peça só para antropometria, sinais do animal, dor, amplitude, força e escalas. A definição mora no servidor (`areas::fichas`), e a tela desenha pelo que ela diz.

`Ficha`: `{id, area, nome, texto, partes: [{nome, campos: [{id, nome, curto, tipo, unidade, min, max, casas, opcoes: [{v, t}], ajuda}]}], contas: [{id, nome, unidade, casas, formula, fonte}], linhas: [id que vira gráfico]}`. `tipo`: `numero`, `escolha`, `escala` (0 a 10), `lado` (direito e esquerdo no mesmo campo), `texto`. `formula` é o nome da conta em palavras, e `fonte` a referência publicada: a tela sempre mostra as duas.

| Rota | O que faz |
|---|---|
| `GET /fichas?area` [VerProntuario] | `{itens: [Ficha]}` |
| `GET /pacientes/{id}/avaliacoes?ficha&cursor` [VerProntuario] | `{itens: [{id, ficha, quando, por, valores: {campo: v}, contas: {conta: v}, faltou: {conta: "o que falta para calcular"}, nota, atendimento_id, versao}], cursor}`, da mais nova |
| `POST /pacientes/{id}/avaliacoes` [EditarProntuario] `{id?, ficha, quando?, valores, nota?, atendimento_id?}` | 201. O servidor confere faixa e faz as contas; a tela só mostra. 422 `fora_da_faixa` diz o campo |
| `PATCH /avaliacoes/{id}`, `DELETE /avaliacoes/{id}` `{versao, ...}` | Só quem fez, e enquanto o atendimento não encerrou. Depois, faz outra. 409 `ja_encerrado` |
| `POST /fichas/{id}/conta` [EditarProntuario] `{paciente_id, valores}` | `{contas, faltou}`. Não grava: é a conta ao vivo |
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

`PlanoAlimentar`: `{id, paciente_id, nome, situacao: rascunho | valendo | encerrado, meta: {kcal, proteina, carbo, gordura} ou null, refeicoes: [{id, nome, hora, itens: [{id, alimento_id, nome, gramas, medida, quantidade, trocas: [{alimento_id, nome, gramas, medida, quantidade}]}], nota}], orientacoes, de, ate, somas: {total, refeicoes: {id: soma}, sem_dado: [nutriente]}, por, versao}`.

| Rota | O que faz |
|---|---|
| `GET /alimentos?busca&grupo&cursor` [VerProntuario] | Pelo começo de qualquer palavra, sem acento. Sem busca: os mais usados pela clínica |
| `POST /alimentos` [EditarProntuario] `{id?, nome, grupo?, por_100g, medidas}`, `PATCH`, `DELETE /alimentos/{id}` | Só os da clínica |
| `GET /alimentos/{id}/trocas?gramas` [VerProntuario] | `{itens: [{alimento, gramas, medida, quantidade, diferenca: {kcal, proteina, carbo, gordura}}]}`. Mesmo grupo, a quantidade que iguala a energia, do mais parecido |
| `GET /pacientes/{id}/planos-alimentares` [VerProntuario], `GET /planos-alimentares/{id}` | |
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

## Veterinária (módulo `veterinaria`)
O animal é o paciente. O tutor é uma pessoa à parte, com um ou mais animais. O telefone e o e-mail do tutor são copiados para o cadastro do animal, e por isso confirmação, cobrança e recado já funcionam. Mudou no tutor, muda em todos os animais dele, na mesma transação.

`Tutor`: `{id, nome, cpf, telefone, email, endereco, animais: [{id, nome, especie}], versao}`. `Animal`: `{paciente_id, tutor: {id, nome, telefone}, especie, raca, sexo: macho | femea | null, castrado, pelagem, microchip, porte, nascimento, nascimento_estimado, peso: {kg, em}, versao}`. `especie`: `cao`, `gato`, `ave`, `roedor`, `coelho`, `reptil`, `cavalo`, `bovino`, `outro`.

| Rota | O que faz |
|---|---|
| `GET /tutores?busca&cursor` [VerFichaPaciente], `POST /tutores` [EditarPaciente], `GET`, `PATCH /tutores/{id}` | |
| `POST /animais` [EditarPaciente] `{id?, tutor_id ou tutor: {...}, nome, especie, raca?, sexo?, castrado?, pelagem?, microchip?, porte?, nascimento?, nascimento_estimado?}` | Cria o paciente, o animal e, se vier, o tutor, juntos. 409 `microchip_repetido` |
| `GET`, `PATCH /pacientes/{id}/animal` | |
| `POST /pacientes/{id}/animal/tutor` [EditarPaciente] `{tutor_id, motivo}` | Trocou de tutor. O histórico guarda |
| `GET /animais?ids` [VerFichaPaciente] | Até 60 ids de paciente, para a agenda e o dia dizerem de quem é: `{itens: [{paciente_id, especie, raca, tutor: {id, nome, telefone}}]}` |
| `GET /racas?especie&busca` | Lista curta e fixa. Raça fora dela entra como texto |
| `POST /doses` [Prescrever] `{peso_kg, dose_mg_kg, concentracao_mg_ml?, mg_por_comprimido?, vezes_ao_dia?, dias?}` | `{mg, ml?, comprimidos?, total?, conta: "12 kg x 10 mg/kg = 120 mg"}`. Só faz a conta do que a pessoa digitou. Não sugere dose |

### Internação (módulo `internacao`)
`Internado`: `{id, paciente: {id, nome, especie, tutor}, box, desde, motivo, por, cuidados: [{id, texto, a_cada_h, ultimo: {quando, por, nota}, proximo}], alta: null ou {quando, por, nota}, versao}`.
`GET /internacao` [VerProntuario], `POST /internacao` [EditarProntuario] `{id?, paciente_id, box, motivo, cuidados: [{texto, a_cada_h}]}` (409 `box_ocupado`, `ja_internado`), `PATCH /internacao/{id}`, `POST /internacao/{id}/cuidados/{cuidado}/fiz` `{nota?, valores?}`, `POST /internacao/{id}/alta` `{versao, nota}`. Cuidado atrasado aparece primeiro. `GET /internacao` devolve `{agora, itens, boxes: [nome dos que já foram usados]}`. `PATCH` recebe `{versao, box?, motivo?, cuidados?: [{id?, texto, a_cada_h}]}`: cuidado com `id` muda, sem `id` entra, e o que não veio sai. `fiz` devolve o `Internado` inteiro. Mudança avisa ao vivo com `mudou` `{tipo: "internacao"}`.

## Vacinas (módulo `vacinas`), para gente e para animal
`Dose`: `{id, vacina, dose, aplicada_em, lote, fabricante, validade, local, por, fora: bool, proxima_em, versao}`. `fora` é a que foi tomada em outro lugar.
`GET`, `POST /pacientes/{id}/vacinas`, `PATCH`, `DELETE /vacinas/{id}` [EditarProntuario]; `GET /vacinas/vencendo?ate&cursor` [VerFichaPaciente]: quem tem dose para tomar, com telefone e a mensagem pronta; `GET /pacientes/{id}/vacinas/papel`: a carteira. A data da próxima é a pessoa quem diz; o sistema não inventa calendário.

## Sessões (módulo `sessoes_fisio`, nome na tela "Sessões contadas")
Para fisioterapia, fono, psicologia, estética. `Tratamento`: `{id, paciente_id, nome, area, total, feitas, faltas, objetivo, profissional, situacao: andando | terminado | parado, sessoes: [{n, quando, atendimento_id, como: feita | faltou | desmarcou, nota}], versao}`.
`GET`, `POST /pacientes/{id}/tratamentos`, `PATCH /tratamentos/{id}`, `POST /tratamentos/{id}/sessoes` `{id?, como, atendimento_id?, nota?}`, `DELETE /tratamentos/{id}/sessoes/{sessao}`, `GET /tratamentos/acabando` [VerFichaPaciente]: quem está na última ou na penúltima.
Criar: `{id?, nome, total, area?, objetivo?, profissional_id?}`. `GET /tratamentos/na-agenda?de&ate` [VerAgenda]: `{itens: [{compromisso_id, tratamento_id, nome, n, total}]}`, a sessão que cada horário é ou vai ser, contando os de antes do mesmo paciente com o mesmo profissional. Uma consulta só, e só com o módulo ligado.

## Anotação sigilosa (módulo `nota_sigilosa`)
Registro à parte do prontuário (Resolução CFP 1/2009). Só o autor abre: nem gerência, nem a Silvea. O texto fica cifrado pelo cofre, com o autor no assunto. Aparece para os outros só que existe, de quem é e a data: a lista é `{itens: [{id, de: {id, nome}, minha, quando, versao}]}`, e o texto só vem em `GET /sigilosas/{id}`.
`GET`, `POST /pacientes/{id}/sigilosas`, `GET /sigilosas/{id}` (outro autor: 403 `so_o_autor`), `PUT /sigilosas/{id}` `{versao, texto}`, `DELETE`. Fora do resumo, da IA, do papel, da busca e do registro. No arquivo de levar embora vai cifrada, com aviso.

## Mapa de aplicação (módulo `mapa_aplicacao`)
`Aplicacao`: `{id, quando, por, desenho: rosto | corpo, pontos: [{id, x, y, produto, lote, validade, quantidade, unidade: U | ml, plano, nota}], somas: [{produto, unidade, total}], atendimento_id, versao}`. `x` e `y` de 0 a 1. `limites: [{produto, maximo}]` guarda o que a pessoa escreveu como limite dela, e volta com a aplicação.
`GET`, `POST /pacientes/{id}/aplicacoes`, `PUT /aplicacoes/{id}`, `POST /aplicacoes/{id}/repetir`: rascunho igual ao de antes, sem lote. Lote vencido não grava: 422 `lote_vencido`. Avisa quando a soma passa do que a pessoa escreveu como limite dela.

# Vigilância em dia (módulo `vigilancia`, `servidor/crates/vigilancia`, `0078_vigilancia.sql`)
Toda clínica recebe a vigilância sanitária. Os registros nascem na rotina e ficam prontos para mostrar. Permissão nova: `RegistrarRotina`, de todos menos o Financeiro. Quem configura é `ConfigurarModulos`.

- **Aparelhos e temperatura.** `Aparelho`: `{id, nome, onde, tipo, faixa: {de, ate} ou null, turnos: [manha, tarde, noite], calibrado_ate, revisado_ate, ativo, hoje: [{turno, leitura ou null, falta: bool}], versao}`. `GET`, `POST /aparelhos`, `PATCH /aparelhos/{id}`, `POST /aparelhos/{id}/leituras` `{id?, atual, minima?, maxima?, nota?}`, `GET /aparelhos/{id}/leituras?de&ate`. A da manhã não dispensa a da tarde, e turno sem leitura aparece como falta. Leitura não se apaga: corrige com outra, com motivo. Fora da faixa abre uma ocorrência sozinha.
- **Ocorrências.** `{id, o_que, origem: leitura | lista | pessoa, aparelho_id, aberta_em, por, acao, responsavel, prazo, conferida: null ou {por, quando, como_ficou}, situacao, versao}`. `GET`, `POST /ocorrencias`, `PATCH`, `POST /ocorrencias/{id}/conferir`. Só fecha com ação, responsável e a conferência do resultado.
- **Listas.** Roteiro que a clínica responde: `sim`, `nao`, `nao_se_aplica` (sai da conta). `GET /listas`, `POST /listas/{id}/respostas`, `GET /listas/respostas`. Item com não vira ocorrência com um toque. Só entra roteiro com a norma aberta e citada; a clínica cria os dela.
- **Papéis com validade.** Alvará, licença, manutenção, dedetização, caixa d'água, treinamento: `GET`, `POST /papeis-da-casa` `{nome, tipo, vence_em, arquivo_id?}`, `PATCH`. Avisa 60, 30 e 7 dias antes.
- **Etiquetas e esterilização** (módulo `esterilizacao`). Ciclo: `{id, aparelho_id, quando, por, metodo, indicador: {quimico, biologico}, liberado_por, pacotes: [{id, codigo, o_que, vence_em, situacao: pronto | usado | vencido | recolhido, usado: {paciente_id, atendimento_id, quando}}]}`. Cada pacote tem etiqueta com QR. Usado no atendimento, fica ligado ao paciente. Ciclo reprovado recolhe os pacotes e lista em quem já foi usado. Pacote vencido ou recolhido não registra uso.
- **Hoje e a pasta.** `GET /vigilancia/hoje`: o que falta agora, com o porquê. `GET /vigilancia/pasta?de&ate`: PDF para mostrar ao fiscal, sem nome de paciente.
