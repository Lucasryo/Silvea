# Plano de construção

| Onda | O que entra | Situação |
|---|---|---|
| 1 | Núcleo, clínicas isoladas, entrada, equipe, módulos, agenda ao vivo, pacientes, atendimento, receita, CI, entrega, carga | pronta. Teste em `docs/CARGA.md` |
| 2 | Financeiro, orçamentos, repasses, direção, estoque, recados, painel, regras, documentos, celular do paciente, arcada, infusão, acessos, marca, plataforma | pronta no servidor |
| 3 | Telas da onda 2 | arcada, documentos, celular do paciente, infusão, dinheiro e relatórios prontas; painel, prontuário, gestão e plataforma em acabamento |
| 4 | Desfazer tudo, papel em PDF, assinatura com certificado A1, relatórios e RDO, opinião do paciente, recibos e notas | relatórios, RDO e opinião prontos (0033 e 0038); o resto em construção. Decisões em `PRODUTO.md` |
| 5 | Cadastro completo, importação, anexos e exames, comercial, plano da clínica, IA e consulta falada | depois da 4 |
| 6 | Ligações com fora: WhatsApp oficial, Pix e boleto, convênio (TISS), SNCR | preparadas, esperam contrato |

## Quem faz a onda 2
- `alicerce`: acessos, marca, plataforma, operação (estoque, recados, painel, regras).
- `agenda`: financeiro e direção.
- `clinico`: documentos, celular do paciente, arcada e infusão.
- `telas`: Painel, Prontuário, Orçamentos, Documentos, celular do paciente, e as outras em seguida.

## O que depende de contrato ou decisão
- **WhatsApp:** conta oficial. Até lá a mensagem fica pronta para a pessoa copiar.
- **Pix e cartão:** provedor de pagamento. Até lá a confirmação é à mão, como já é regra.
- **ICP-Brasil:** provedor de certificado. Até lá a folha sai impressa para assinar.
- **Convênio (TISS):** sem guia eletrônica por enquanto, só o controle de autorizações.
- **Anexos (exames, fotos):** onde guardar arquivo, junto com a hospedagem.
- **Preço dos planos:** está zerado de propósito.
