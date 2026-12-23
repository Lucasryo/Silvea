#import "base.typ": *
#import "relatorio.typ": quadro

// Uma faixa por medida, com a escala dela. O desenho é enfeite para o leitor de tela: os números estão no quadro.
#let altura = 13mm
#let traco(f, marcas, ultima) = pdf.artifact(box(width: 100%, height: altura, {
  place(line(start: (0%, 0%), end: (100%, 0%), stroke: fio))
  place(line(start: (0%, 100%), end: (100%, 100%), stroke: if ultima { fio-forte } else { fio }))
  for m in marcas { place(line(start: (m.at(0) * 100%, 0%), end: (m.at(0) * 100%, 100%), stroke: (paint: linha, thickness: 0.5pt, dash: "dashed"))) }
  // Folga de 12% em cima e embaixo: ponto no extremo não encosta no fio.
  let onde(p) = (p.at(0) * 100%, (0.88 - p.at(1) * 0.76) * 100%)
  for (i, p) in f.pontos.enumerate() {
    if i > 0 { place(line(start: onde(f.pontos.at(i - 1)), end: onde(p), stroke: 1pt + tinta)) }
  }
  if f.pontos.len() <= 60 {
    for p in f.pontos {
      let (x, y) = onde(p)
      place(dx: x - 0.7mm, dy: y - 0.7mm, circle(radius: 0.7mm, fill: tinta, stroke: none))
    }
  }
}))

#let desenho(g) = block(width: 100%, above: 6mm, breakable: false, {
  titulo-solto("A linha da anestesia")
  let lado = if a5 { 27mm } else { 33mm }
  // Na escala, dentro da mesma folga do desenho.
  let escala(f) = block(height: altura, {
    place(top + right, dy: 0.6mm, conta(text(size: miudo - 0.6pt, fill: cinza, f.maior)))
    place(bottom + right, dy: -0.6mm, conta(text(size: miudo - 0.6pt, fill: cinza, f.menor)))
  })
  grid(
    columns: (lado, 9mm, 1fr),
    column-gutter: (0mm, 2mm),
    align: (left + horizon, right, left),
    ..for (i, f) in g.faixas.enumerate() {
      (
        { set par(leading: 0.45em); text(size: corpo - 1.3pt, weight: 600, f.nome); linebreak(); rotulo(f.unidade) },
        escala(f),
        traco(f, g.marcas, i + 1 == g.faixas.len()),
      )
    }
  )
  pad(left: lado + 11mm, block(above: 1.4mm, height: 4mm, width: 100%, {
    // As das pontas ficam por dentro da margem.
    for h in g.horas {
      let (volta, lado) = if h.at(0) < 0.02 { (0mm, left) } else if h.at(0) > 0.98 { (12mm, right) } else { (6mm, center) }
      place(dx: h.at(0) * 100% - volta, box(width: 12mm, align(lado, conta(rotulo(h.at(1))))))
    }
  }))
  if g.marcas.len() > 0 {
    pad(left: lado + 11mm, block(above: 0mm, height: 3mm, width: 100%, {
      for m in g.marcas { place(dx: m.at(0) * 100% - 4mm, box(width: 8mm, align(center, conta(text(size: miudo - 0.4pt, weight: 700, m.at(1)))))) }
    }))
    pad(left: lado + 11mm, block(above: 1mm, rotulo("O tracejado é a hora de cada remédio, com o número dele no quadro.")))
  }
})

#let anestesia(a) = {
  abertura("Ficha anestésica", a.nome, resumo: a.procedimento, lado: data-de-hoje())
  faixa("Paciente", traco: fio-forte, desce: 0.9mm, {
    nome-de-gente(a.nome)
    v(2.7mm, weak: true)
    pares(a.dados.map(d => (d.rotulo, d.valor)))
  })
  if a.alergias.len() > 0 { aviso("Alergia: " + a.alergias.join(", ")) }
  if a.grafico != none { desenho(a.grafico) }
  for q in a.quadros { quadro(q) }
  let fecho = if a.assina != none { linha-para-assinar(a.assina.nome, quem-assina(a.assina), largura: 60%) }
  v(7mm, weak: true)
  if vazio(a.descricao) { if fecho != none { no-eixo(fecho) } } else { secao("Descrição", corrido(a.descricao, fecho: fecho)) }
}
