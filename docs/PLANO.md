# Plano de construção

| Onda | O que entra | Situação |
|---|---|---|
| 1 | Núcleo, clínicas isoladas, entrada, equipe, módulos, agenda ao vivo, pacientes, atendimento, receita, CI, entrega, carga | pronta. Teste em `CARGA.md` |
| 2 | Financeiro, orçamentos, repasses, direção, estoque, recados, painel, regras, documentos, celular do paciente, arcada, infusão, acessos, plataforma | pronta |
| 3 | Telas da onda 2 no visual de `IDENTIDADE.md` | pronta |
| 4 | Desfazer tudo, papel em PDF, assinatura com certificado A1, relatórios e relatório do dia, opinião do paciente, recibos e notas | pronta. A nota espera o endereço do governo e o certificado da empresa |
| 5 | Cadastro completo, importação, anexos e exames, contatos e campanhas, planos da clínica, IA e consulta falada, sala de espera, presença pelo celular | pronta. IA e voz esperam o fornecedor |
| 6 | Painel da Silvea: recursos por clínica, por plano e aos poucos, cobrança, saúde do sistema, equipe e recados às clínicas | pronta |
| 7 | Console de operação: visão geral, erros agrupados, registros ao vivo, caminhos e versões, alertas com incidente e página de situação, auditoria com selo, acessos, papéis e chaves de leitura | pronta. Falta ligar um canal e um Grafana de verdade |
| 8 | Outras áreas (nutrição, veterinária, psicologia, fisioterapia, estética, vacinas), vigilância em dia, ligações da clínica com API aberta, painel financeiro, administrativo, operacional e de desenvolvedor, segunda máquina com o banco repetido | pronta. As fichas de cada área pedem leitura de profissional |
| 9 | Um sistema para cada profissão, escolhido na venda: menu, Hoje, consulta, documentos e pré-consulta próprios; peças em 3D da nutrição e da veterinária; grupos, empresas, cirurgia, prevenção, relações e para casa | pronta. Fichas, roteiros, peças em 3D e folhas pedem leitura de um profissional de cada área |
| 10 | Separação dura: módulo de uma profissão não existe nas outras, nem ligado; textos, papéis e sugestões de cada uma. Serviços e preços numa tela só, em todas | pronta |
| 11 | A clínica que anda sozinha, com gente no comando: Faz para mim, rotinas com ensaio no passado, extrato conferido, próximos 90 dias, quem deve, pacotes, convênios com glosa e prazo, agenda com série, encaixe e vaga, trazer de outro sistema, abrir a clínica sozinho | pronta. Falta arquivo real de outro sistema e extrato real |
| 12 | Dentro da consulta: exames de imagem do aparelho, consulta por vídeo, contas com fonte, ligar uma IA de fora | pronta e desligada por padrão. Falta aparelho, celular e rede reais, e leitura de profissional de saúde |
| 13 | Tela escura e modelo de documento por frase | pronta. Na escura, falta olhar as peças menos usadas e aparelho real |
| 13a | Assistente: conversa que faz o serviço, responde e entrega o comprovante, em toda profissão. Conversas guardadas por pessoa. Atalhos em sequência, fundo com foto e o jeito de cada um. Apontar com `@`, resumo da pessoa, dúvida de remédio com a fonte, e Pix da consulta na conversa e no celular do paciente | pronta por regras. A leitura por IA está escrita e desligada: falta o contrato e a prova com o fornecedor |
| 13c | Lançamento da clínica médica: da compra ao primeiro mês, receita com um item por remédio e por marca, mês do caixa fechado, Receita Saúde, guia TISS em papel, acesso de cada um, venda só da médica, operação que avisa | pronta. Falta Stripe, certificado, nota, Pix de outros bancos, impressora e e-mail de verdade, e leitura de médico, farmacêutico, contador e advogado |
| 13b | Bula e protocolo com fonte, curvas de crescimento (a OMS pede autorização), folga por tipo e por sala | a fazer |
| 14 | O que depende de contrato: WhatsApp oficial, e-mail, convênio (TISS), SNCR. O banco fica por último, por decisão do cliente | WhatsApp preparado, e-mail pronto, com o do paciente desligado, o resto espera |

## O que depende de contrato ou decisão
- **WhatsApp:** conta oficial. Até lá a mensagem fica pronta e a pessoa abre a conversa com um toque.
- **Pix e cartão:** o QR sai com a chave da clínica. Saber sozinho que o Pix entrou está pronto: a gerência escolhe o banco dela na lista (Mercado Pago, Efí ou outro no padrão do Banco Central) e o código nasce nele. Provado com uma conta de verdade do Mercado Pago em 26/12/2026: um Pix de R$ 1,00 fechou a conta sozinho. Falta provar a Efí e os outros, e pôr mais bancos na lista conforme as clínicas pedirem. Cartão continua à mão.
- **E-mail:** os 19 momentos estão ligados, da senha esquecida ao recibo, pela conta do painel. Os do paciente (horário marcado, mudado e cancelado, lembrete, documento e recibo) nascem desligados em toda clínica, e quem libera é o painel. Falta conferir o desenho no Gmail e no Outlook de verdade.
- **Certificado:** o A1 da pessoa e o da empresa assinam de verdade. Falta conferir com um certificado real no validador do ITI.
- **Nota de serviço:** padrão nacional 1.02, com fila, recusa, troca e cancelamento. Falta emitir uma no ambiente de teste do governo.
- **Convênio (TISS):** sem guia eletrônica por enquanto. A guia sai em papel e se copia campo por campo para o portal. O controle do caminho, da autorização, da glosa, do imposto retido e do prazo está pronto.
- **Consulta por vídeo:** o relé precisa de porta aberta no servidor (3478 e a faixa UDP), e o vídeo só funciona com https.
- **IA e transcrição:** contrato com o fornecedor e com o tratamento dos dados. Desligadas até lá.
- **Hospedagem:** servidor, domínio com `*.` e depósito das cópias em outra empresa. O resto está pronto e ensaiado do zero em `entrega/`: https por clínica, cópia contínua cifrada, troca de versão sem parar e vigia.
- **Conferência clínica e jurídica:** alergias, modelos de documento, termos, contrato do plano, licença dos modelos em 3D e registro da marca.
