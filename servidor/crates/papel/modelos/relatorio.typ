#import "base.typ": *

#let barra(t) = {
  let parte = calc.clamp(float(t.replace("%", "").replace(".", "").replace(",", ".").replace("\u{2212}", "-")), 0, 100)
  grid(columns: (12mm, 22mm), align: (right + horizon, left + horizon), column-gutter: 2mm, text(number-width: "tabular", t), pdf.artifact(box(
    width: 22mm, height: 1.8mm, stroke: (bottom: 0.4pt + linha),
    align(left + bottom, rect(width: parte * 1%, height: 1.8mm, fill: tinta)),
  )))
}

#let quadro(q) = {
  if not vazio(q.titulo) { titulo-solto(q.titulo) } else { v(5mm, weak: true) }
  if not vazio(q.nota) { block(sticky: true, below: 2.5mm, text(size: corpo - 1.3pt, fill: cinza, q.nota)) }
  let n = q.colunas.len()
  let letra = if n > 8 { 7.6pt } else if n > 6 { 8.2pt } else { 9pt }
  set text(size: letra)
  set par(leading: 0.5em)
  let celula(c, v) = if c.tipo == "barra" and v != "" { barra(v) } else if c.tipo == "texto" { v } else {
    conta(v)
  }
  table(
    columns: q.colunas.map(c => if c.peso == 0 { auto } else { c.peso * 1fr }),
    stroke: none,
    inset: (x, _) => (left: if x == 0 { 0pt } else { 1.8mm }, right: if x + 1 == n { 0pt } else { 1.8mm }, y: 1.75mm),
    align: (x, _) => if q.colunas.at(x).tipo == "numero" { right + top } else { left + top },
    table.header(
      ..q.colunas.map(c => text(size: letra - 0.4pt, fill: cinza, c.titulo)),
      table.hline(stroke: fio-forte),
    ),
    ..q.linhas.map(l => (..l.enumerate().map(((i, v)) => celula(q.colunas.at(i), v)), table.hline(stroke: 0.4pt + linha))).flatten(),
    ..if q.total != none {
      (table.footer(
        repeat: false,
        table.hline(stroke: fio-forte),
        ..q.total.enumerate().map(((i, v)) => text(weight: 700, celula(q.colunas.at(i), v))),
      ),)
    }
  )
  if q.linhas.len() == 0 { block(above: 2mm, text(size: corpo - 1pt, fill: cinza, "Nada neste período.")) }
}

#let relatorio(r) = {
  abertura(r.titulo, r.periodo, resumo: r.periodo, lado: {
    data-de-hoje()
    if not vazio(r.por) { v(2.2mm, weak: true); fino("por " + r.por) }
  })
  if r.filtros.len() > 0 { faixa("Filtros", pares(r.filtros.map(f => (f.rotulo, f.valor)))) }
  if r.numeros.len() > 0 {
    if r.filtros.len() > 0 { v(2.5mm) }
    let por-linha = if deitado { 6 } else if a5 { 3 } else { 4 }
    // Todos do mesmo tamanho: número menor ao lado de maior parece menos importante.
    let maior = calc.max(..r.numeros.map(n => n.valor.len()))
    grid(
      columns: (1fr,) * calc.min(por-linha, r.numeros.len()),
      column-gutter: 5mm,
      row-gutter: 6mm,
      ..r.numeros.map(n => block(width: 100%, breakable: false, {
        set par(leading: 0.45em)
        risca(fio-forte)
        v(2.8mm, weak: true)
        rotulo(n.rotulo)
        v(3mm, weak: true)
        text(size: if maior > 14 { 13pt } else { 18pt }, weight: 600, tracking: -0.03em, n.valor)
        if not vazio(n.detalhe) { v(2.8mm, weak: true); rotulo(n.detalhe) }
      }))
    )
    v(3mm)
  }
  for q in r.quadros { quadro(q) }
  if r.definicoes.len() > 0 {
    titulo-solto("O que cada número quer dizer")
    set text(size: miudo + 0.2pt)
    set par(leading: 0.5em)
    grid(
      columns: if a5 { (1fr,) } else { (1fr, 1fr) },
      column-gutter: 7mm,
      row-gutter: 2.6mm,
      ..r.definicoes.map(d => block(breakable: false, {
        if d.rotulo != "" { text(weight: 700, d.rotulo + ". ") }
        text(fill: cinza, d.valor)
      }))
    )
  }
}
