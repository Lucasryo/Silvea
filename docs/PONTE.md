# A Ponte

Um programa pequeno que a clínica instala num computador do consultório. Ele liga os aparelhos dela à Silvea: ultrassom, raio-x, tomógrafo, endoscópio, ECG e o PACS, se houver. O paciente certo aparece no aparelho, e a imagem cai sozinha no prontuário certo.

Mora em `aplicativo/ponte`, em Rust, com `Cargo.lock` e versão do Rust próprios. O outro lado são as rotas `/ponte` do servidor.

## O que faz
| Trabalho | Como |
|---|---|
| Recebe a imagem | O aparelho manda por DICOM (C-STORE). Ela vai para o disco, e só então o aparelho ouve "recebi" |
| Mostra a lista do dia | O aparelho pergunta (Modality Worklist) e recebe os pacientes da agenda, com o número de acesso e o estudo da Silvea. É por eles que a imagem volta casada |
| Copia para o PACS | Cada imagem vai também para o PACS da clínica (C-STORE), com fila própria |
| Olha uma pasta | Aparelho que não fala DICOM salva PDF, JPG ou PNG, e a Ponte manda |
| Diz o que está errado | Testar, na tela ou no terminal, responde em palavras |

## Regras que não mudam
1. **A Ponte só fala para fora**, por https. Nada se abre no roteador. Na rede da clínica ela escuta só a porta do DICOM; a tela dela atende só o próprio computador.
2. **Primeiro o disco, depois o "recebi".** Arquivo inteiro, firmado e com nome trocado. Luz que cai antes disso: o aparelho não ouviu nada e manda de novo.
3. **Só sai do disco depois que a Silvea confirma**, e cada PACS também. Internet que cai é fila que cresce. A espera entre tentativas vai de 5 segundos a 5 minutos, e zera quando a Silvea volta a responder.
4. **O mesmo arquivo é um só.** O nome na fila é o sha256 do conteúdo, e a Silvea reconhece o repetido.
5. **Só entra aparelho aceito**: nome na rede (AE title) e endereço conferem com o cadastro. O desconhecido aparece na Silvea como "aparelho novo quer entrar".
6. **Uma senha da Silvea roubada não abre os arquivos da máquina.** Pasta vigiada só é lida depois que alguém permite no próprio computador, e nunca o disco inteiro.
7. **O registro não leva paciente**: nem nome, nem número de acesso, nem nome de arquivo.

## Instalar
Antes, na Silvea, abra Ligar aparelhos e peça um código. São 8 letras, valem dez minutos e servem uma vez.

### Windows (10 e 11, 64 bits)
1. Copie `ponte.exe` para o computador que fica ligado durante o expediente.
2. Abra o Terminal como administrador, na pasta do arquivo, e rode `.\ponte.exe instalar`.
3. Abra `http://127.0.0.1:11113`, digite o endereço da clínica e o código.

O que o instalar faz: põe o programa em `C:\Program Files\Silvea Ponte`, cria o serviço `SilveaPonte`, que liga com o computador e volta sozinho se cair, fecha a pasta `C:\ProgramData\Silvea Ponte` para todos menos o serviço e os administradores, e libera o programa no firewall só para a rede local, nunca em rede pública. `ponte instalar --mostrar` mostra cada comando sem fazer nada. O serviço usa a conta `NT SERVICE\SilveaPonte`, que não é administradora.

A rede precisa estar marcada como Particular no Windows. Em rede Pública o firewall segura o aparelho.

Pasta vigiada: o serviço tem conta própria e não entra na pasta das pessoas. Use uma pasta fora de `C:\Users`, como `C:\Exames`, ou dê leitura à conta: `icacls C:\Exames /grant "NT SERVICE\SilveaPonte:(OI)(CI)R"`. Unidade de rede com letra (`Z:`) só existe para quem entrou no computador.

### macOS
`sudo ./ponte instalar`. Vira um serviço do launchd (`/Library/LaunchDaemons/br.com.silvea.ponte.plist`) na conta de quem instalou. Dados em `/Library/Application Support/Silvea Ponte`. Pasta vigiada dentro de Documentos ou Mesa pede liberação em Ajustes, Privacidade.

### Linux
`sudo ./ponte instalar`. Vira `silvea-ponte.service` no systemd, com conta própria e o disco do sistema só para leitura. Dados em `/var/lib/silvea-ponte`.

### Atualizar e tirar
Atualizar é rodar `instalar` com o programa novo: a fila e o par ficam. `ponte desinstalar` tira o serviço e **não apaga os dados**, porque pode haver imagem esperando. Confira se a fila está vazia e apague a pasta à mão.

## Cadastrar no aparelho
Reserve no roteador um endereço fixo para este computador. A tela da Ponte mostra em letra grande os três dados que o menu do aparelho pede:

| No aparelho | O que pôr |
|---|---|
| AE title de destino (Called AE, Remote AE) | O nome da Ponte, por padrão `SILVEA` |
| Endereço (IP, Host) | O deste computador, por exemplo `192.168.0.20` |
| Porta | `11112`, se a clínica não trocou |

Faça duas vezes: uma em **Storage** (envio de imagem) e outra em **Worklist** (lista de pacientes). Formato de envio: sem compressão ou JPEG Baseline. Depois mande um teste do próprio aparelho (Verify, Echo ou Ping DICOM). Na primeira vez ele é recusado e aparece na Silvea para alguém aceitar; aceite, espere meio minuto e teste de novo.

No PACS, cadastre a Ponte com o mesmo nome e o endereço deste computador.

### O que o Testar costuma dizer
| Mensagem | O que fazer |
|---|---|
| Achou a Ponte, mas chama por outro nome | O AE title de destino está errado no aparelho |
| Se apresenta com outro nome | O AE title do próprio aparelho difere do cadastro na Silvea |
| Bateu vindo de outro endereço | O endereço do aparelho mudou. Fixe no roteador ou acerte na Silvea |
| Está ligado, mas ainda não procurou a Ponte | O destino não foi salvo, ou o firewall deste computador segurou |
| Só oferece a imagem em JPEG 2000 | Troque a compressão no menu de envio |
| Relógio adiantado ou atrasado | Acerte a hora do computador: a lista do dia depende dela |

## DICOM, para quem instala
- **Recebe** toda classe de armazenamento da norma (`1.2.840.10008.5.1.4.1.1.*`), também as antigas de ultrassom. Classe própria de fabricante não entra, e o aparelho costuma mandar a versão comum no lugar.
- **Formatos**: Explicit e Implicit VR Little Endian, RLE e JPEG Baseline de 8 bits. São os que o navegador e o servidor leem. Entre dois oferecidos fica o sem perda; em vídeo de ultrassom e de endoscópio fica o JPEG, porque sem compressão ele passa de 512 MB, que é o teto.
- **O conjunto de dados vai como o aparelho mandou**, byte por byte. A Ponte só põe o cabeçalho de arquivo (grupo 0002).
- **Lista de trabalho**: filtra por dia, hora, modalidade, nome, código e número de acesso. O nome vai inteiro na ordem em que se fala, sem partir em sobrenome. CR, DX e RG contam como o mesmo raio-x. Horário sem modalidade aparece em todos os aparelhos.
- **Acentos**: aparelho que declara `ISO_IR 192` na pergunta recebe UTF-8; os outros, `ISO_IR 100`, onde cabe todo o português.
- **Sem internet** a lista de hoje e a de amanhã continuam valendo, e a tela diz de que hora elas são. Se o aparelho pede o campo de observação do passo, a hora vai ali também. Se a lista nunca chegou, o aparelho recebe erro, e não uma lista vazia.
- **PACS que só aceita Implicit** recebe a imagem com as etiquetas trocadas e os mesmos pixels. Recusa definitiva do PACS não segura a fila: a imagem já está na Silvea, e o motivo aparece na tela.

## Terminal
`ponte status`, `ponte testar`, `ponte parear ENDERECO CODIGO`, `ponte pasta permitir CAMINHO`, `ponte recusados` (tenta de novo o que a Silvea recusou), `ponte reenviar AAAA-MM-DD` (com o serviço parado, manda de novo o que a clínica pediu para guardar). `ponte ajuda` lista tudo.

## O que fica no computador
| Pasta ou arquivo | O que é | Até quando |
|---|---|---|
| `fila` | Imagens esperando a Silvea ou o PACS | Até confirmarem |
| `enviados` | Cópia do que já foi | O prazo que a clínica escolheu. Zero não guarda nada |
| `recusados` | O que a Silvea não leu, com o motivo | Até uma pessoa decidir |
| `lista.json` | Os pacientes de hoje e de amanhã | Dois dias |
| `chave` | A chave desta Ponte | Até parear de novo. Para cortar, desligue a Ponte na Silvea |
| `registro` | O que aconteceu, sem paciente | 14 dias |

**A fila não é cifrada, e isto é uma escolha.** O serviço liga sem ninguém digitar senha, então a chave teria de morar ao lado do arquivo cifrado: quem lê um lê o outro. Seria um cadeado com a chave pendurada. O que protege é a pasta fechada a outras contas e a cifra do disco inteiro: ligue o **BitLocker** no Windows ou o **FileVault** no macOS. O cofre do sistema também não entrou, porque é da pessoa que entra no computador, e o serviço trabalha sem ninguém entrar.

## Limites, com honestidade
- **Nunca falou com um aparelho físico.** Foi testada com o dcmtk, o programa de referência do DICOM, no papel de aparelho e de PACS. Fabricante tem mania própria: reserve uma hora para o primeiro de cada modelo.
- **Nunca rodou num Windows nem num macOS de verdade.** O programa do Windows foi montado e rodou no Wine, que imita o Windows: instalou, atualizou e tirou o serviço, pareou, recebeu imagem e entregou. O firewall e as permissões de pasta o Wine não prova. O do macOS nunca foi montado. No Linux, o arquivo do systemd passou na conferência do sistema.
- `ponte.exe` ainda não tem assinatura de código. O Windows vai avisar. Assinar pede um certificado da empresa.
- Não se atualiza sozinha. A Silvea vê a versão de cada uma na batida.
- Não busca exame antigo no PACS (C-FIND, C-MOVE), não responde a Storage Commitment nem a MPPS, e não fala DICOM com TLS. A conversa com o aparelho fica na rede da clínica, sem cifra, como em quase todo consultório: não deixe o Wi-Fi dos pacientes na mesma rede.
- Pasta vigiada olha até quatro subpastas para dentro. Na primeira vez manda só o que mudou no último dia.
- Uma Ponte por computador, e uma clínica por Ponte.

## Montar e testar
```bash
cd aplicativo/ponte && cargo clippy --all-targets -- -D warnings && cargo test
```
Os testes de ponta a ponta usam o dcmtk: `apt-get install dcmtk`. Eles ligam o programa de verdade contra uma Silvea de mentira, cortam a internet e matam o processo no meio.

```bash
cd aplicativo/ponte && cargo build --release --target x86_64-pc-windows-gnu
```
Monta para Windows a partir do Linux: `apt-get install gcc-mingw-w64-x86-64`. No GitHub, `ponte.yml` faz os dois.

As cores da tela são cópia das de `web/src/app.css`, e um teste acusa se uma mudar.
