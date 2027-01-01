// Escolhe a peça. Tudo que a pessoa escreveu chega em `dados`, como texto: aqui ninguém usa `eval`.
#import "base.typ": *
#import "clinico.typ"
#import "recepcao.typ"
#import "dinheiro.typ"
#import "relatorio.typ"
#import "etiqueta.typ"
#import "anestesia.typ"
#import "guia.typ"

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
  etiquetas: etiqueta.etiquetas,
  anestesia: anestesia.anestesia,
  guias: guia.guias,
)

// Etiqueta não tem timbre nem rodapé: a folha dela é outra.
#show: if dados.peca.tipo == "etiquetas" { etiqueta.folha } else if dados.peca.tipo == "guias" { guia.folha } else { folha }
#(pecas.at(dados.peca.tipo))(dados.peca)
