#import "base.typ": *

// Etiqueta de pacote esterilizado: lida de luva, de longe e depois do calor. O que manda é o nome, o código e até
// quando vale. Numa folha de rolo, uma por página; em A4, para recortar.
#let em-folha = formato != "etiqueta"
#let largo = if em-folha { 64mm } else { 60mm }
#let alto = if em-folha { 39mm } else { 40mm }

#let par-de(r, v, forte: false) = {
  // Impressora de calor só sabe preto: cinza sai pontilhado e some.
  text(size: 6pt, fill: if em-folha { cinza } else { tinta }, r)
  linebreak()
  text(size: if forte { 10pt } else { 7.6pt }, weight: if forte { 700 } else { 500 }, v)
}

#let uma(e) = block(width: largo, height: alto, inset: (x: 3.4mm, y: 3mm), breakable: false, clip: true, {
  set par(leading: 0.42em, spacing: 0.5em)
  grid(
    columns: (1fr, 17mm),
    column-gutter: 2mm,
    {
      // Nome comprido encolhe antes de cortar: o rótulo sem o nome inteiro não serve.
      let n = e.nome.clusters().len()
      block(height: 9.6mm, below: 1.6mm, clip: true, text(top-edge: "ascender", size: if n > 44 { 7pt } else if n > 26 { 8.6pt } else { 10.6pt }, weight: 700, tracking: -0.01em, e.nome))
      text(size: 14pt, weight: 700, tracking: -0.02em, number-width: "tabular", e.codigo)
    },
    image(bytes(e.qr), format: "svg", width: 17mm, alt: "QR do pacote " + e.codigo),
  )
  v(1.6mm, weak: true)
  risca(0.6pt + tinta)
  v(1.5mm, weak: true)
  grid(
    columns: (1fr, 1fr),
    row-gutter: 1.3mm,
    column-gutter: 2mm,
    par-de("Usar até", e.limite, forte: true),
    par-de("Esterilizado em", e.data, forte: true),
    par-de("Método", e.metodo),
    par-de("Preparado por", e.por),
  )
})

#let etiquetas(p) = {
  capa("Etiquetas")
  if em-folha {
    let borda = (paint: linha, thickness: 0.4pt, dash: "dashed")
    grid(columns: (largo,) * 3, stroke: borda, ..p.itens.map(uma))
  } else {
    for (i, e) in p.itens.enumerate() {
      if i > 0 { pagebreak() }
      uma(e)
    }
  }
}

#let folha(corpo-da-folha) = {
  set document(title: dados.titulo + ", " + dados.timbre.nome, author: dados.timbre.nome)
  set page(
    width: if em-folha { 210mm } else { largo },
    height: if em-folha { 297mm } else { alto },
    margin: if em-folha { (x: 9mm, y: 12mm) } else { 0mm },
  )
  set text(
    font: ("Onest", "Noto Sans", "Noto Sans Math", "Noto Sans Symbols 2"),
    size: 8pt,
    fill: tinta,
    lang: "pt",
    region: "br",
    hyphenate: false,
  )
  corpo-da-folha
}
