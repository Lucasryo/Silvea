# API dos exames de imagem
Do aparelho ao prontuário certo. O módulo é `imagens`, nasce desligado e serve a médica, odonto, veterinária e fisioterapia. A crate é `servidor/crates/imagens`, a tela é `web/src/imagens`, a migração é a 0090.

Base `/api/v1`. Erro sempre `{erro: {codigo, mensagem}}`.

## Regras que não mudam
- **Ninguém adivinha.** Só casa sozinho o que traz o número de um pedido nosso (AccessionNumber ou StudyInstanceUID). Se o nome não tem uma palavra em comum com a ficha, ou o nascimento é outro, não casa e diz por quê. O resto espera em "Chegou sem dono".
- Imagem guardada não se troca nem se apaga. Tirar da ficha é do exame inteiro, com motivo, e volta.
- Do arquivo só se lê o necessário, enquanto ele passa: campo de até 64 KB, tabela de cor de até 512 KB, 12 níveis de profundidade, 300 mil campos. O que passar disso é recusado. Nada do DICOM vai para o registro do servidor.
- O espaço conta no plano da clínica e nunca barra exame.
- O leitor de DICOM é nosso (`dicom.rs`): os que existem prontos leem o arquivo inteiro para a memória, e aqui ele pode ter 512 MB. O nosso lê em fluxo, guarda onde está cada quadro, e o navegador pede só o que vai mostrar.

## A Ponte
O programa que fica no computador da clínica. Fora `parear`, todo pedido leva `Authorization: Bearer slp_...`. 401 `chave_invalida` quer dizer parear de novo. O banco guarda só o resumo da chave, e cortar vale no pedido seguinte.

| Rota | Corpo e resposta |
|---|---|
| `POST /ponte/parear` | `{codigo, maquina, versao}`, sem sessão. 201 `{chave, clinica: {nome}, ponte_id}`. 422 `codigo_invalido`, 429 por rede: quem erra em outro lugar não gasta as tentativas da clínica. |
| `POST /ponte/batida` | A cada 30 s: `{versao, maquina, fila, mais_velha_em, escuta: {ae, porta, ip}, aparelhos: [{ae, ip, visto_em, recebidos, erro}], pacs: [{id, certo, erro}]}`. Volta `{agora, config: {ae, porta, aparelhos: [{id, ae, ip, nome, modalidade, aceito}], pacs: [{id, nome, ae, endereco, porta}], pastas: [{id, caminho, modalidade}], guarda_dias}, lista_versao, pedidos: [{id, tipo, alvo_id}]}`. `tipo` é `testar_aparelho` ou `testar_pacs`. Aparelho que ninguém conhece entra esperando o sim da clínica. |
| `POST /ponte/pedidos/{id}` | `{certo, texto}`. 204. Só a primeira resposta vale. |
| `GET /ponte/lista?dia=AAAA-MM-DD` | A lista de trabalho: `{versao, itens: [{acesso, estudo_uid, pedido_id, paciente: {codigo, nome, nascimento, sexo}, comeca_em, modalidade, descricao, profissional}]}`. A indicação não vai: é do prontuário. |
| `PUT /ponte/instancias/{sha256}?origem=dicom\|pasta&aparelho&nome&pasta` | O arquivo cru, até 512 MB, com `content-length`. 201 `{id, casou}`, 200 se já existia. 422 `arquivo_recusado` e 413 são definitivos. 400 `envio_errado` ou `envio_cortado` pedem mandar de novo. 503 com `retry-after` quando há muitas chegando: 4 por clínica, 16 no servidor. O que vale é não ficar 60 s parado, não o total. |

`lista_versao` muda quando muda a lista de hoje ou de amanhã, até quando o balcão corrige o nome de alguém.

## A equipe
Ver imagem pede `VerProntuario`. Escrever pede `EditarProntuario`. Dizer de quem é o exame sem dono, `EditarProntuario` ou `EditarPaciente`: a recepção liga, mas não vê a imagem. Aparelhos pedem `GerenciarLigacoes`.

| Rota | O que faz |
|---|---|
| `GET /pacientes/{id}/imagens` | `{estudos: [curto], pedidos}`. Cada exame com a miniatura (`capa.dados.mini`, cinza de 8 bits em base64). |
| `POST /pacientes/{id}/imagens/pedidos` | `{id, atendimento_id, modalidade, descricao, indicacao, comeca_em}`. Vira linha na lista de trabalho. Descrição de até 64 letras, que é o que o aparelho aceita. |
| `POST /imagens/pedidos/{id}/cancelar` | `{versao}`. O exame que chegar mesmo assim ainda acha a ficha. |
| `GET /pacientes/{id}/imagens/medidas` | A mesma medida, visita a visita: `{itens: [{nome, unidade, pontos: [{estudo_id, feito_em, valor, ...}]}]}`. O nome é que junta, sem ligar para acento. |
| `GET /imagens/sem-dono` | Até 20, com até 4 sugestões cada: `{paciente, pedido_id, porque: [frases], certeza: alta\|media\|baixa}`. `?so_total=true` só conta. |
| `GET /imagens/estudos/{id}` | O exame inteiro: séries, imagens com `dados`, marcas. Anota a leitura do prontuário. |
| `POST /imagens/estudos/{id}/ligar` | `{versao, paciente_id, pedido_id, motivo, confere}`. Trocar de pessoa pede `EditarProntuario` e motivo. Se o nome ou o nascimento que o aparelho disse não é o da ficha, responde 409 `outra_pessoa` com a frase, e só liga com `confere: true`. |
| `POST /imagens/estudos/{id}/soltar` e `/tirar` | `{versao, motivo}`. |
| `GET /imagens/instancias/{id}/arquivo?de&n` | Os bytes. Com `de` e `n`, só aquele pedaço: é assim que o visor pega um quadro. |
| `POST /imagens/estudos/{id}/marcas` | `{id, instancia_id, quadro, tipo, pontos, nome, media, desvio}`. `tipo` é `distancia`, `angulo`, `elipse` ou `nota`, e os pontos são da imagem, do canto de cima à esquerda. A conta é do servidor. |
| `PATCH` e `DELETE /imagens/marcas/{id}` | `{versao, nome}`. Só quem mediu. |
| `GET /imagens/aparelhos` | A tela inteira: `{ajustes, pontes, aparelhos, pacs, pastas, sem_dono}`. Toda escrita de aparelho, PACS, pasta e ajuste devolve o mesmo. |
| `POST /imagens/aparelhos`, `PATCH` e `DELETE /{id}` | `{ae, ip, nome, modalidade, sala_id, situacao}`. Cadastrado à mão já nasce aceito. Aceitar prende o aparelho ao `ip` enviado ou, sem ele, ao último visto na batida. Sem endereço nenhum é 422 `sem_endereco`, a não ser que venha `qualquer_endereco: true`: o nome na rede qualquer máquina copia. |
| `PUT` e `DELETE /imagens/pacs/{id}`, `/imagens/pastas/{id}` | `versao` 0 no que ainda não existe. |
| `PATCH /imagens/ajustes` | `{versao, ae, porta, guarda_dias}`. Zero dias não deixa cópia no computador da Ponte. |
| `POST /imagens/testar` | `{tipo: aparelho\|pacs, alvo_id}`. 202. A Ponte leva na batida seguinte e a resposta aparece em `teste`. 409 `ponte_fora` se ela não está no ar. |
| `POST /imagens/pontes/codigo` | `{pin}`. 201 `{codigo, expira_em}`: oito letras, dez minutos, uma vez só. O novo derruba o que não foi usado. |
| `POST /imagens/pontes/{id}/cortar` | `{motivo}`. |

Ao vivo: `mudou` com `tipo` `imagem` (exame, pedido ou medida) e `aparelho` (a tela Ligar aparelhos).

## O campo `dados`
O que o visor precisa para desenhar sem ler DICOM no navegador: `linhas, colunas, amostras, bits, guardados, alto, sinal, foto, planar, sintaxe, quadros`; `pixels: [começo, bytes por quadro]` ou `partes: [[[começo, tamanho]]]` por quadro; `regioes` (ultrassom, com a unidade e o tamanho do ponto), `espaco: [altura, largura]` em mm, `no_detector` quando o raio-x não diz o aumento; `janelas`, `vezes`, `mais`, `avesso`; `ms` por quadro; `paleta`; `mini`.

## O que o visor abre
Sem compressão, RLE, JPEG Baseline e JPEG sem perda, em 8 e 16 bits, com e sem sinal: MONOCHROME1 e 2, RGB, YBR_FULL, YBR_FULL_422 e PALETTE COLOR. JPEG 2000, JPEG-LS e vídeo ficam guardados e a tela diz que não abre, com o botão de baixar. O visor é para consulta, não é estação de laudo certificada, e a tela diz isso.

## Exemplos
`python3 ferramentas/dicom_exemplo.py <pasta>` gera o ultrassom com filme, dois raios-x de 16 bits e os casos difíceis, todos de Nair Coelho. `node ferramentas/imagens.js` faz o caminho inteiro com a Ponte de verdade e o dcmtk no papel do aparelho: parear, lista do dia, envio, casar, sem dono, visor, medida e cortar. As imagens aparecem na tela pela placa de vídeo e sem ela, e as duas têm de ser iguais.
