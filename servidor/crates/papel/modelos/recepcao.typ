#import "base.typ": *

#let comprovante(c) = {
  abertura("Comprovante de agendamento", c.paciente, lado: if not bobina { data-de-hoje() })
  if bobina {
    set align(center)
    text(size: corpo + 3pt, weight: 600, c.paciente)
    v(3mm, weak: true)
    risca(1.2pt + tinta)
    v(3mm, weak: true)
    text(size: 10pt, weight: 600, c.dia.semana)
    linebreak()
    text(size: 10pt, c.dia.extenso)
    v(2.4mm, weak: true)
    text(size: 32pt, weight: 700, tracking: -0.03em, c.hora)
    v(3mm, weak: true)
    risca(1.2pt + tinta)
    v(3mm, weak: true)
    text(weight: 600, c.atendimento)
    linebreak()
    c.profissional
    if not vazio(c.local) { linebreak(); c.local }
  } else {
    faixa("Paciente", traco: fio-forte, desce: 0.9mm, nome-de-gente(c.paciente))
    // Dia e hora são o papel inteiro: lidos de pé, na porta da geladeira.
    faixa("Quando", traco: fio-forte, desce: 13mm, {
      enorme(54pt, c.hora)
      v(4.5mm, weak: true)
      text(size: corpo + 7pt, weight: 600, tracking: -0.02em, c.dia.extenso)
      v(2.8mm, weak: true)
      text(size: corpo + 1pt, fill: cinza, c.dia.semana)
    })
    for x in (("Atendimento", c.atendimento), ("Com", c.profissional), ("Onde", c.local)) {
      if not vazio(x.at(1)) { faixa(x.at(0), text(size: corpo + 0.8pt, weight: 600, x.at(1))) }
    }
  }
  if c.preparo.len() > 0 {
    set align(left)
    let l = for x in c.preparo { block(above: 0pt, below: 2.6mm, desenha-linha("- " + x)) }
    if bobina { v(4mm); text(weight: 700, "Antes de vir"); v(2.6mm, weak: true); l } else { secao("Antes de vir", l) }
  }
  if not vazio(c.recado) {
    if bobina { v(3.5mm); align(center, text(size: corpo - 0.5pt, c.recado)) } else { risca(fio); v(4mm, weak: true); no-eixo(fino(c.recado)) }
  }
}

#let agenda-dia(a) = for (n, g) in a.agendas.enumerate() {
  if n > 0 { pagebreak() }
  let gente = g.marcados.filter(m => not m.apagado).len()
  abertura(
    g.profissional,
    a.dia.data + ", " + g.profissional,
    resumo: a.dia.semana + ", " + a.dia.extenso,
    lado: {
      set par(leading: 0.5em)
      text(weight: 700, str(gente) + if gente == 1 { " marcado" } else { " marcados" })
      if not vazio(g.sala) { linebreak(); fino(g.sala) }
    },
  )
  let c = coluna
  if not vazio(g.recado) { block(below: 5mm, text(size: corpo + 1pt, weight: 700, g.recado)) }
  if g.marcados.len() == 0 { if vazio(g.recado) { text(fill: cinza, "Nada marcado neste dia.") }; continue }
  set text(size: corpo - 0.5pt)
  set par(leading: 0.5em)
  table(
    columns: (eixo, 1.6fr, 1fr, auto, 1fr),
    stroke: none,
    inset: (x, y) => (left: if x <= 1 { 0pt } else { 2.5mm }, right: if x == 4 { 0pt } else { 2.5mm }, y: if y == 0 { 1.7mm } else { 2.3mm }),
    align: left + horizon,
    table.header(c("Hora"), c("Paciente"), c("Atendimento"), c("Situação"), c("Anotações"), table.hline(stroke: fio-forte)),
    ..g.marcados.map(m => {
      let tom = if m.apagado { cinza } else { tinta }
      let t(x) = text(fill: tom, x)
      (
        {
          text(size: corpo + 1pt, weight: if m.apagado { 500 } else { 700 }, fill: tom, number-width: "tabular", m.hora)
          if m.fim != none { linebreak(); text(size: miudo, fill: cinza, number-width: "tabular", m.fim) }
        },
        {
          text(weight: if m.apagado { 400 } else { 600 }, fill: tom, m.nome)
          if not vazio(m.detalhe) { linebreak(); text(size: miudo, fill: cinza, m.detalhe) }
        },
        t(if m.tipo == none { "" } else { m.tipo }),
        t(if m.situacao == none { "" } else { m.situacao }),
        if vazio(m.nota) { [] } else { text(size: miudo, m.nota) },
        table.hline(stroke: fio),
      )
    }).flatten()
  )
}

#let semana(a) = {
  let dias = a.dias
  let de-ate = if dias.len() > 0 { "De " + dias.first().dia.data + " a " + dias.last().dia.data } else { "" }
  let total = dias.map(d => d.marcados.filter(m => not m.apagado).len()).sum(default: 0)
  abertura(a.profissional, a.profissional, resumo: "Agenda. " + de-ate, lado: {
    set par(leading: 0.5em)
    text(weight: 700, str(total) + if total == 1 { " marcado" } else { " marcados" })
    if not vazio(a.sala) { linebreak(); fino(a.sala) }
  })
  if dias.len() == 0 { return }
  set text(size: 8.3pt)
  set par(leading: 0.45em)
  table(
    columns: dias.map(_ => 1fr),
    column-gutter: 2.5mm,
    stroke: none,
    inset: 0pt,
    align: top,
    table.header(..dias.map(d => block(width: 100%, stroke: (bottom: fio-forte), inset: (bottom: 1.6mm), {
      text(size: 9.5pt, weight: 700, d.dia.semana)
      h(1fr)
      text(size: 9pt, fill: cinza, d.dia.data)
    }))),
    ..dias.map(d => {
      if not vazio(d.recado) { v(1.6mm); block(width: 100%, below: 1mm, strong(d.recado)) }
      for m in d.marcados {
        block(breakable: false, width: 100%, above: 0pt, below: 0pt, stroke: (bottom: fio), inset: (y: 1.7mm), grid(
          columns: (11mm, 1fr),
          text(weight: if m.apagado { 500 } else { 700 }, fill: if m.apagado { cinza } else { tinta }, number-width: "tabular", m.hora),
          {
            text(weight: if m.apagado { 400 } else { 600 }, fill: if m.apagado { cinza } else { tinta }, m.nome)
            if not vazio(m.tipo) { linebreak(); text(size: 7.3pt, fill: cinza, m.tipo) }
            if not vazio(m.nota) { linebreak(); text(size: 7.3pt, m.nota) }
          },
        ))
      }
      if d.marcados.len() == 0 and vazio(d.recado) { v(1.6mm); text(fill: cinza, "Livre") }
    })
  )
}

#let agenda-semana(a) = for (n, g) in a.agendas.enumerate() {
  if n > 0 { pagebreak() }
  semana(g)
}

// Em branco, para a sala de espera: o que a tela pede, com espaço para letra de gente.
#let ficha-em-branco() = {
  abertura("Ficha do paciente", none, resumo: "Preencha com letra de forma. O que não souber, deixe em branco.")
  let vago(t) = { v(7.2mm); risca(0.4pt + cinza); v(1.4mm, weak: true); rotulo(t) }
  let grupo(titulo, traco: fio, colunas: (1fr, 1fr), ..campos) = secao(titulo, traco: traco, {
    v(-4mm)
    grid(columns: colunas, column-gutter: 6mm, row-gutter: 1.5mm, ..campos.pos())
  })
  let largo(t) = grid.cell(colspan: 2, vago(t))
  grupo("Paciente", traco: fio-forte, largo("Nome completo, como no documento"), largo("Como prefere ser chamado"), vago("Nascimento"), vago("CPF"), vago("Sexo"), vago("Profissão"))
  grupo("Contato", vago("Telefone com DDD"), vago("E-mail"), largo("Rua, número e complemento"), vago("Bairro e CEP"), vago("Cidade e estado"))
  grupo("Convênio", vago("Qual convênio"), vago("Número da carteirinha"))
  grupo("Emergência", vago("Quem avisar e o que é seu"), vago("Telefone"))
  grupo("Saúde", largo("Alergia a remédio, alimento ou látex"), largo("Remédios que toma"), largo("Doença ou cirurgia que precisamos saber"))
  v(1fr)
  no-eixo(grid(columns: (1.6fr, 1fr), column-gutter: 7mm, linha-para-assinar(none, "Paciente ou responsável"), linha-para-assinar(none, "Data")))
}

// Negar e não estar na ficha são duas coisas: o papel diz qual.
#let sem-alergia(negada) = if vazio(negada) { "Nenhuma alergia na ficha. Pergunte." } else { "Nega alergia. Perguntado em " + negada + "." }

#let ficha-paciente(f) = {
  if f.paciente == none { return ficha-em-branco() }
  let p = f.paciente
  let alergias = if f.saude != none { f.saude.alergias } else { () }
  abertura("Ficha do paciente", p.nome, lado: data-de-hoje())
  if alergias.len() > 0 { aviso("Alergia a " + alergias.join(", ", last: " e ")); v(5mm, weak: true) }
  let nascido = if p.nascimento != none { p.nascimento + if p.idade != none { " (" + anos(p) + ")" } else { "" } }
  faixa("Paciente", traco: fio-forte, desce: 1.9mm, text(size: corpo + 6pt, weight: 600, tracking: -0.02em, p.nome))
  let campo(x) = {
    rotulo(x.at(0))
    v(2mm, weak: true)
    if vazio(x.at(1)) { text(fill: cinza, "Não informado") } else { text(weight: 500, x.at(1)) }
  }
  let grupo(titulo, lista) = secao(titulo, grid(columns: (1fr, 1fr), column-gutter: 6mm, row-gutter: 4.4mm, ..lista.map(campo)))
  grupo("Dados", (("Nascimento", nascido), ("CPF", p.cpf), ("Sexo", p.sexo), ("Convênio", f.convenio)))
  grupo("Contato", (("Telefone", p.telefone), ("E-mail", f.email), ("Endereço", p.endereco), ("Avisar em emergência", f.contato)))
  if f.outros.len() > 0 { grupo("Outros", f.outros.map(o => (o.rotulo, o.valor))) }
  let listinha(titulo, itens, nada) = secao(titulo, if itens.len() == 0 { text(fill: cinza, nada) } else {
    for x in itens { block(above: 0pt, below: 2.5mm, desenha-linha("- " + x)) }
  })
  if f.saude != none {
    if alergias.len() == 0 { listinha("Alergias", (), sem-alergia(f.saude.alergia_negada)) }
    listinha("Receitado aqui, em uso", f.saude.remedios, "Nenhum registrado.")
  }
  block(breakable: false, width: 100%, no-eixo({
    fino[Confira os dados. Se algo mudou, corrija aqui à mão e avise a recepção.]
    grid(columns: (1.6fr, 1fr), column-gutter: 7mm, linha-para-assinar(p.nome, "Paciente ou responsável"), linha-para-assinar(none, "Data"))
  }))
}

#let ficha-atendimento(f) = {
  let p = f.paciente
  abertura("Ficha de atendimento", if p != none { p.nome }, lado: if p != none { data-de-hoje() })
  if f.alergias.len() > 0 { aviso("Alergia a " + f.alergias.join(", ", last: " e ")); v(4.5mm, weak: true) }
  let caneta = 0.4pt + cinza
  if p != none { quem(p, mais: (("Convênio", f.convenio), ("Atendimento com", f.profissional))) } else {
    let vago(t) = grid(columns: (auto, 1fr), column-gutter: 2mm, align: bottom, rotulo(t), risca(caneta))
    risca(fio-forte)
    v(7mm, weak: true)
    vago("Paciente")
    v(7mm, weak: true)
    grid(columns: (1fr, 1fr, 1fr), column-gutter: 5mm, row-gutter: 7mm, vago("Nascimento"), vago("Data"), vago("Hora"), vago("Convênio"), grid.cell(colspan: 2, vago("Atendimento com")))
    v(6mm, weak: true)
  }
  if f.alergias.len() == 0 {
    risca(fio)
    v(6mm, weak: true)
    ao-eixo(text(size: corpo - 0.4pt, weight: 700, "Alergias"), if f.alergias_fora { text(size: corpo - 0.4pt, "Confira na ficha do sistema antes de atender. Quem imprimiu esta folha não vê alergias.") } else {
      if p != none { text(size: corpo - 0.4pt, sem-alergia(f.alergia_negada)) }
      v(3mm)
      risca(caneta)
    })
    v(5mm, weak: true)
  }
  if f.medidas.len() > 0 {
    let n = calc.min(f.medidas.len(), 6)
    risca(fio-forte)
    grid(
      columns: (1fr,) * n,
      stroke: (x, _) => (left: if x > 0 { caneta }, bottom: caneta),
      inset: (x, _) => (left: if x == 0 { 0pt } else { 2mm }, y: 2mm),
      ..f.medidas.map(m => block(height: 10mm, rotulo(m)))
    )
    v(4mm, weak: true)
  }
  // Uma folha só para escrever, com linha a cada 7,5 mm: cabe letra de quem está com pressa.
  ao-eixo({ v(3.4mm); text(size: corpo - 0.4pt, weight: 700, "Evolução") }, for _ in range(12) { v(7.5mm, weak: false); risca(caneta) })
  v(1fr)
  no-eixo(grid(columns: (1.6fr, 1fr), column-gutter: 7mm, linha-para-assinar(f.profissional, "Assinatura e conselho"), linha-para-assinar(none, "Data e hora")))
}
