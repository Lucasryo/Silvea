# Certificado em nuvem

Assinar receita, documento e evolução com o certificado ICP-Brasil que mora no prestador de serviço de confiança (PSC) da pessoa, como o VIDaaS que o CFM dá. Fica ao lado do A1. Tudo o que vem de fora foi lido em 01/01/2027, no link ao lado.

Estado: pronto contra o padrão, provado com um prestador de mentira que o segue à risca. Nenhum prestador de verdade foi provado ainda, porque cada um exige credencial. Por isso o módulo `certificado_nuvem` nasce sem alcançar clínica nenhuma.

## Como funciona aqui

1. A pessoa escolhe o prestador e por quanto tempo vale: 1, 4 ou 12 horas. Só aparece prestador com credencial no painel da Silvea.
2. Vai à página do prestador, autoriza no aplicativo dele e volta. Uma vez por período.
3. Cada papel continua pedindo o PIN da Silvea. A autorização diz que a chave pode ser usada; o PIN diz que a pessoa quer assinar este papel.
4. O servidor monta a assinatura PAdES, manda só o resumo SHA-256, recebe a assinatura, confere contra o certificado e só então grava.

| Regra | Onde |
|---|---|
| Saem daqui o CPF de quem assina, o resumo e um rótulo `Silvea` com o código do papel. Nunca o papel, o título ou o nome do paciente | `servidor/crates/prestadores/src/padrao.rs` |
| A lista de prestadores, e o que cada um faz diferente num arquivo ao lado | `servidor/crates/prestadores/src/quais.rs`, `birdid.rs`, `serproid.rs` |
| O passe fica fechado no cofre, e o assunto leva clínica, pessoa e sessão: copiado para outra, não abre | `servidor/crates/assinatura/src/nuvem/mod.rs` |
| Acaba no menor entre o tempo escolhido, o que o prestador deu e o fim da sessão. Sair apaga, e avisa o prestador quando ele diz como | tabela `assinatura_nuvem`, migração 0196 |
| O CPF do passe, o do certificado e o do cadastro são o mesmo. Sem CPF no cadastro, não começa | `servidor/crates/assinatura/src/nuvem/rotas.rs` |
| Cadeia até a raiz, validade, uso da chave e lista de revogados (LCR), ao autorizar e ao assinar. A LCR se confere da pessoa e de cada autoridade acima dela, até a raiz. A resposta vale por até uma hora para a pessoa e seis para a autoridade; se o site da raiz cair, vale a última lista da autoridade até o prazo escrito nela. Sem lista em dia, não assina | `servidor/crates/assinatura/src/nuvem/revogado.rs` |
| Prestador fora, recusa ou resposta que não confere: nada é gravado, o texto continua na tela, e a pessoa pode escolher o papel. Todos os papéis do pedido saem, ou nenhum | `servidor/crates/assinatura/src/nuvem/mod.rs` |
| Espera até 12 segundos pelas listas e até 25 pelo prestador, sem segurar conexão do banco nem a vez de ninguém. Passou, a pessoa lê quem não respondeu, e a demora fica no painel, mesmo que ela tenha fechado a tela | o mesmo, e `la_fora` em `servidor/crates/nucleo/src/limites.rs` |
| Vários papéis com um PIN saem em partes: a tela mostra quantos já foram e pede o resto sozinha. O primeiro que o prestador não assina diz pelos outros | `servidor/crates/documentos/src/lote.rs`, `web/src/painel/lote.ts` |
| Clínica só para leitura: encerrar a autorização continua valendo, autorizar não | `servidor/crates/nucleo/src/clinica.rs` |
| Quem só tem o da nuvem e não autorizou ouve isso antes. O papel não sai em branco calado | o mesmo |

O endereço de volta é um só, no domínio principal: `/api/v1/nuvem/volta`. O prestador exige endereço cadastrado, e cadastrar um por clínica não daria. Ele lê no `state` de qual clínica se trata, monta o destino com o que está no banco e repassa. Não tem sessão nem decide nada: quem confere é a clínica, com a sessão da pessoa. O `state` vale uma vez, por dez minutos.

## O padrão

[DOC-ICP-17.01 versão 3.0](https://www.gov.br/iti/pt-br/assuntos/legislacao/instrucoes-normativas/IN_20_2020_DOC_17.01_assinada.pdf), da Instrução Normativa ITI 20, de 23/11/2020, seção 6.4. Não achamos versão posterior, o que não prova que não exista: confira com o ITI antes de ir ao ar.

| Passo | Pedido |
|---|---|
| Autorizar | `GET /v0/oauth/authorize` com `response_type=code`, `client_id`, `redirect_uri` cadastrada, `state`, `lifetime` em segundos, `scope`, `code_challenge`, `code_challenge_method=S256`, `login_hint` com o CPF |
| Passe | `POST /v0/oauth/token`, formulário, com `code_verifier` e `client_secret`. Volta `access_token`, `expires_in` (até 7 dias para pessoa física) e o CPF autorizado. Não há renovação |
| Certificado | `GET /v0/oauth/certificate-discovery` |
| Assinar | `POST /v0/oauth/signature` com o resumo em Base64, o algoritmo e `signature_format` `RAW` ou `CMS`. Usamos `RAW`: a política e os atributos da assinatura são montados aqui |

- Escopo: `single_signature`, `multi_signature`, `signature_session` e `authentication_session`. O último só diz quem é. Usamos `signature_session`, que é o de assinar várias vezes num período.
- A aplicação não recolhe o fator de autenticação da pessoa. Por isso ela digita o código no prestador, nunca na Silvea.
- Cadastro da aplicação: `POST /v0/oauth/application_cert`, obrigatório no prestador, para quem tem certificado SSL da ICP-Brasil no domínio. Sem ele, cada prestador atende do seu jeito.
- A norma não descreve como se devolve a autorização antes da hora.

Quem é credenciado, e onde cada um atende, está na [lista do ITI, a LPSC](http://acraiz.icpbrasil.gov.br/tsl/LPSC.pdf).

## Cada prestador

| | Endereço | O que muda | O que não está publicado |
|---|---|---|---|
| **VIDaaS**, Valid | `https://certificado.vidaas.com.br`, da LPSC | Nada conhecido. Fazemos o caminho do padrão | Quase tudo. A [página de integração](https://validcertificadora.com.br/pages/psc-integracao-via-api) leva ao comercial e a um serviço intermediário, o IntegraICP, com API própria. O manual antigo está fechado. Falta confirmar: o caminho `/v0/oauth`, o tempo máximo, o limite de resumos por pedido e como se encerra a sessão |
| **BirdID**, Soluti | `https://api.birdid.com.br/v0/oauth`, ensaio em `https://apihom.birdid.com.br` | [A documentação](https://docs.vaultid.com.br/workspace) pede o passe em JSON e o resumo em hexadecimal, e a norma diz Base64. Encerra em `POST /v0/oauth/revoke`. Diz que não confere a validade do certificado: conferimos nós | Se o Base64 da norma também é aceito. Usuário antigo mora em outro endereço, que não atendemos |
| **SafeID**, Safeweb | `https://pscsafeweb.safewebpss.com.br/Service/Microservice/OAuth/api/v0/oauth` | Nada. [Segue a norma](https://pscsafeweb.safewebpss.com.br/Docs/) | Como se encerra a sessão antes da hora |
| **SerproID**, Serpro | `https://serproid.serpro.gov.br/oauth/v0/oauth`, ensaio em `https://hom.serproid.serpro.gov.br/oauth/v0/oauth` | [O manual](https://serproid.serpro.gov.br/manual-integracao/) limita a 5 resumos por pedido, encerra com `DELETE /signature-session-authorization`, e quem escolhe o tempo é a pessoa, no aplicativo dele | Se o `lifetime` que mandamos é ignorado ou recusado |
| **Syngular ID** | `https://psc.syngularid.com.br/v0/oauth`, da LPSC | Nada conhecido | A documentação toda |
| **RemoteID**, Certisign | `https://remoteidcertisign.com.br/api/`, da LPSC, sem o caminho do padrão | Não sabemos. O endereço se cola no painel | A documentação toda |

O do médico: o CFM dá, [segundo as perguntas frequentes dele](https://certificadodigital.cfm.org.br/perguntas-frequentes/), um certificado em nuvem emitido com a Valid e usado no aplicativo VIDaaS, para quem está inscrito, em dia e com a biometria no CRM. O uso vale um ano e se renova. O médico pode usar qualquer outro da ICP-Brasil.

## O que a Silvea precisa pedir

Ninguém foi contatado e nenhum cadastro foi feito. A ordem é a do que mais serve ao médico.

| A quem | O que pedir |
|---|---|
| **Valid**, comercial de saúde, pela página de integração acima | Credencial de aplicação direta no PSC VIDaaS, pelo padrão do DOC-ICP-17.01, com `signature_session`. Perguntar se a direta existe ou se só vendem pelo IntegraICP, o custo, o manual atual, o ambiente de ensaio, o tempo máximo e o limite de resumos |
| **Soluti**, pela documentação do BirdID | Cadastro de aplicação, primeiro no ensaio, e uma conta de teste com certificado |
| **Safeweb**, no [painel do SafeID](https://admin-safeid.safeweb.com.br/) | Cadastro de aplicação e certificado de teste |
| **Serpro**, no [formulário do manual](https://serproid.serpro.gov.br/manual-integracao/manutencao/formulario-cadastro-aplicacao/) | Cadastro de aplicação. O certificado de ensaio se pede à parte |
| **Uma autoridade da ICP-Brasil** | Certificado SSL ICP-Brasil do domínio principal. Com ele a Silvea pode se cadastrar sozinha em qualquer prestador, pelo `application_cert`. Essa chamada ainda não está escrita: só vale a pena se algum prestador exigir |

Em todos: nome da aplicação `Silvea`, e o endereço de volta que aparece no painel, em Stripe e e-mail, no cartão Certificado em nuvem. É preciso ter o domínio definitivo antes.

## Antes de ligar para uma clínica

1. Cole a credencial no painel e toque em Provar. Isso confere só se o prestador reconhece a Silvea.
2. Solte o módulo para uma clínica da casa, em Recursos.
3. Autorize com um certificado de verdade, assine uma receita, um atestado e uma evolução, e passe os três no [validador do ITI](https://validar.iti.gov.br).
4. Repita com o celular desligado, com a autorização cancelada no aplicativo e depois de sair.
5. Só então solte aos poucos. Um prestador que não passou fica sem credencial.

Autorizar dentro do aplicativo do Android ainda não funciona: a página do prestador abre no navegador do aparelho, que não tem a sessão. A tela diz isso e manda usar o navegador.
