# Plano de construção

| Onda | O que entra | Situação |
|---|---|---|
| 1 | Núcleo, clínicas isoladas, entrada, equipe, módulos, agenda ao vivo, pacientes, atendimento, receita, CI, entrega, carga | pronta. Teste em `docs/CARGA.md` |
| 2 | Financeiro, orçamentos, repasses, direção, estoque, recados, painel, regras, documentos, celular do paciente, arcada, infusão, acessos, marca, plataforma | documentos, celular do paciente, arcada, infusão e financeiro prontos no servidor; operação, acessos, marca e plataforma em construção |
| 3 | Telas da onda 2, na mesma ordem | arcada, documentos, celular do paciente, infusão, orçamentos, caixa, repasses e direção em construção |
| 4 | Ligações com fora: WhatsApp, Pix, assinatura ICP-Brasil, guias de convênio, anexos | espera contratos |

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
