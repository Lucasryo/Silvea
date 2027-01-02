#import "base.typ": *

// Guia de consulta e guia de serviço, com os campos e a ordem do Padrão TISS. Folha deitada, uma guia em cada.
#let caixa = 0.5pt + tinta

#let campo(c) = {
  let alto = if c.assina { 9.4mm } else { 6.5mm }
  block(width: 100%, height: alto, inset: (x: 1mm, top: 0.7mm, bottom: 0.3mm), stroke: caixa, clip: true, {
    set par(leading: 0.3em, spacing: 0pt)
    place(top + left, text(size: 4.8pt, fill: cinza, if c.n == "" { c.nome } else { c.n + " - " + c.nome }))
    // Nome comprido encolhe antes de cortar.
    let n = c.valor.clusters().len()
    let cabe = c.largura * 1.25
    place(bottom + left, text(size: if n > cabe * 1.5 { 5.6pt } else if n > cabe { 6.8pt } else { 8pt }, weight: 600, bottom-edge: "descender", number-width: "tabular", if n == 0 { sym.space.nobreak } else { c.valor }))
    if c.falta { place(bottom + right, text(size: 4.8pt, fill: cinza, bottom-edge: "descender", "falta")) }
  })
}

#let linha-de(l) = grid(columns: l.map(c => c.largura * 1fr), column-gutter: 0.7mm, ..l.map(campo))

// As linhas que a guia deixa para outros serviços: só o lugar, sem repetir o rótulo.
#let vazia(l) = grid(
  columns: l.map(c => c.largura * 1fr),
  column-gutter: 0.7mm,
  ..l.map(c => block(width: 100%, height: 3.1mm, stroke: 0.35pt + linha)),
)

#let secao(s) = {
  if s.titulo != "" {
    v(0.7mm, weak: true)
    block(width: 100%, fill: rgb("#ECECEA"), inset: (x: 1mm, y: 0.7mm), heading(level: 2, text(size: 6pt, weight: 700, s.titulo)))
    v(0.5mm, weak: true)
  }
  stack(spacing: 0.5mm, ..s.linhas.map(linha-de), ..range(s.repete).map(_ => vazia(s.linhas.last())))
}

#let uma(g, operadora) = {
  capa(g.titulo)
  grid(
    columns: (1fr, auto, 1fr),
    align: (left + horizon, center + horizon, right + horizon),
    text(size: 9pt, weight: 600, operadora),
    heading(level: 1, text(size: 10.5pt, weight: 700, upper(g.titulo))),
    text(size: 9pt, [#text(size: 6pt, fill: cinza, "2 - Nº da guia no prestador") #h(1mm) #text(weight: 700, g.numero)]),
  )
  v(1.4mm, weak: true)
  for s in g.secoes { secao(s) }
}

#let rosto(p) = {
  let r = p.rosto
  capa("Folha de rosto")
  set text(size: 9pt)
  heading(level: 1, text(size: 15pt, weight: 700, "Guias para " + p.operadora))
  v(1.5mm, weak: true)
  text(fill: cinza, dados.timbre.nome + ". " + r.resumo)
  v(5mm, weak: true)
  let n = r.linhas.len()
  table(
    columns: (auto, 1.5fr, 1fr, auto, 1.4fr, auto),
    stroke: (x, y) => (bottom: if y == 0 { fio-forte } else { fio }),
    inset: (x: 1.4mm, y: 1.5mm),
    align: (x, _) => if x == 5 { right } else { left },
    table.header(..("Guia", "Paciente", "Carteira", "Dia", "Serviço", "Valor").map(t => text(size: 7.4pt, fill: cinza, t))),
    ..r.linhas.map(l => (l.numero, l.paciente, l.carteira, l.dia, l.servico, l.valor)).flatten(),
  )
  v(3mm, weak: true)
  align(right, text(size: 11pt, weight: 700, (if n == 1 { "1 guia, " } else { str(n) + " guias, " }) + r.total))
  v(14mm, weak: true)
  grid(
    columns: (1fr, 1fr),
    column-gutter: 14mm,
    ..("Entregue por, com data", "Recebido pela operadora, com data").map(t => { risca(0.5pt + tinta); v(1.2mm, weak: true); rotulo(t) }),
  )
}

#let guias(p) = {
  let folhas = ()
  if p.rosto != none { folhas.push(rosto(p)) }
  for g in p.guias { folhas.push(uma(g, p.operadora)) }
  for (i, f) in folhas.enumerate() {
    if i > 0 { pagebreak() }
    f
  }
}

#let folha(corpo-da-folha) = {
  set document(title: dados.titulo + ", " + dados.timbre.nome, author: dados.timbre.nome)
  set page(
    width: 297mm,
    height: 210mm,
    margin: (x: 9mm, top: 7mm, bottom: 9mm),
    footer-descent: 1.5mm,
    footer: text(size: 5.4pt, fill: cinza, {
      "Campos do Padrão TISS, Conteúdo e Estrutura 202511, da ANS. Preenchida pela Silvea para conferir, assinar e digitar no portal da operadora. Este papel não é a guia eletrônica."
    }),
  )
  set text(font: ("Onest", "Noto Sans", "Noto Sans Math", "Noto Sans Symbols 2"), size: 8pt, fill: tinta, lang: "pt", region: "br", hyphenate: false)
  show heading: set block(spacing: 0pt)
  corpo-da-folha
}
