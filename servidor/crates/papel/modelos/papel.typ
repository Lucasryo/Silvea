// Escolhe a peça. Tudo que a pessoa escreveu chega em `dados`, como texto: aqui ninguém usa `eval`.
#import "base.typ": *
#import "clinico.typ"
#import "recepcao.typ"
#import "dinheiro.typ"
#import "relatorio.typ"

#let pecas = (
  receita: clinico.receita,
  atestado: clinico.atestado,
  laudo: clinico.laudo,
  pedido_exame: clinico.pedido-exame,
  encaminhamento: clinico.encaminhamento,
  orientacoes: clinico.orientacoes,
  texto: clinico.texto-livre,
  infusao: clinico.infusao,
  comprovante: recepcao.comprovante,
  agenda_dia: recepcao.agenda-dia,
  agenda_semana: recepcao.agenda-semana,
  ficha_paciente: recepcao.ficha-paciente,
  ficha_atendimento: recepcao.ficha-atendimento,
  recibo: dinheiro.recibo,
  recibo_anual: dinheiro.recibo-anual,
  orcamento: dinheiro.orcamento,
  repasse: dinheiro.repasse,
  estorno: dinheiro.estorno,
  relatorio: relatorio.relatorio,
)

#show: folha
#(pecas.at(dados.peca.tipo))(dados.peca)
