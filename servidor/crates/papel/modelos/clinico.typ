#import "base.typ": *

// Receita

// Letras a partir das quais um item pode quebrar no meio: passou disto, não cabe inteiro numa folha.
#let cabe-inteiro = 1500

// Número pendurado na borda, à direita da coluna, encostado no eixo.
#let com-numero(n, x) = grid(
  columns: (eixo, 1fr),
  pad(right: if a5 { 4mm } else { 6mm }, align(right, text(size: corpo + 2pt, fill: cinza, str(n)))),
  x,
)

#let item-receita(n, i, fecho: none) = {
  let nome = grid(
    columns: (1fr, auto),
    column-gutter: 6mm,
    { set par(leading: 0.5em); text(size: corpo + 2pt, weight: 700, tracking: -0.008em, i.nome) },
    if not vazio(i.quantidade) { text(size: corpo + 0.5pt, weight: 500, i.quantidade) },
  )
  let nota = if not vazio(i.nota) { block(above: 2.4mm, below: 0pt, fino(i.nota)) }
  let curto = i.instrucao.len() + if i.nota != none { i.nota.len() } else { 0 } < cabe-inteiro
  if curto {
    block(breakable: false, width: 100%, above: 0pt, below: 0pt, {
      com-numero(n, {
        nome
        for l in linhas-de(i.instrucao) { block(above: 2.8mm, below: 0pt, text(size: corpo + 0.3pt, desenha-linha(l))) }
        nota
      })
      fecho
    })
  } else {
    block(sticky: true, above: 0pt, below: 1.9mm, com-numero(n, nome))
    no-eixo(corrido(i.instrucao, fecho: if fecho == none and nota == none { none } else { nota + h(0pt) }))
    if fecho != none { block(breakable: false, fecho) }
  }
}

#let campos-de-anotar(titulo, campos) = {
  risca(fio-forte)
  v(2.6mm, weak: true)
  text(size: miudo + 0.7pt, weight: 700, titulo)
  for c in campos {
    v(if a5 { 5.2mm } else { 6.6mm }, weak: true)
    grid(columns: (auto, 1fr), column-gutter: 1.5mm, align: bottom, rotulo(c), risca(0.4pt + tinta))
  }
}

#let para-a-farmacia(tipo) = if tipo == "controle_especial" {
  grid(
    columns: (1fr, 1fr),
    column-gutter: if a5 { 6mm } else { 9mm },
    campos-de-anotar("Identificação do comprador", ("Nome", "Identidade e órgão emissor", "CPF", "Endereço", "Cidade e UF", "Telefone")),
    campos-de-anotar("Identificação do fornecedor", ("Farmácia", "CNPJ", "Endereço", "Farmacêutico e CRF", "Data", "Assinatura")),
  )
} else if tipo == "antimicrobiano" {
  campos-de-anotar("Anotação da farmácia", ("Data, quantidade entregue e lote", "Farmacêutico, CRF e assinatura"))
}

#let uma-via(r, via) = {
  let especial = r.receita == "controle_especial"
  let p = r.profissional
  abertura(
    if especial { "Receita de Controle Especial" } else if r.receita == "cuidado" { "Prescrição" } else { "Receita" },
    r.paciente.nome,
    resumo: if not vazio(r.validade) { r.validade } else if r.receita == "antimicrobiano" { "Antimicrobiano" },
    lado: {
      data-de-hoje()
      if via != none { v(2.2mm, weak: true); text(weight: 700, via) }
    },
  )
  if especial {
    faixa("Emitente", traco: fio-forte, {
      text(weight: 600, p.nome)
      if quem-assina(p) != none { h(2.5mm); quem-assina(p) }
      v(2.6mm, weak: true)
      let onde = if not vazio(p.endereco) { p.endereco } else { dados.timbre.endereco }
      pares((("Endereço", onde), ("Contato", if not vazio(p.contato) { p.contato } else { dados.timbre.telefone })))
    })
  }
  quem(r.paciente, tudo: especial, lugar: true)
  risca(fio-forte)
  v(if a5 { 5mm } else { 7mm }, weak: true)
  let final = {
    if not vazio(r.orientacao) and r.orientacao.len() < 600 {
      v(if a5 { 6mm } else { 8mm })
      ao-eixo(rotulo("Orientações"), corrido(r.orientacao))
    }
    no-eixo(assinatura(r.assinatura, p))
    if r.receita not in ("simples", "cuidado") { v(if a5 { 7mm } else { 11mm }); para-a-farmacia(r.receita) }
  }
  for (n, i) in r.itens.enumerate() {
    if n > 0 { v(if a5 { 5.5mm } else { 7.5mm }, weak: true) }
    item-receita(n + 1, i, fecho: if n + 1 == r.itens.len() and (vazio(r.orientacao) or r.orientacao.len() < 600) { final })
  }
  if not vazio(r.orientacao) and r.orientacao.len() >= 600 {
    v(6mm, weak: true)
    // `final` é desenhado da borda, e aqui ele já está no eixo.
    secao("Orientações", corrido(r.orientacao, fecho: pad(left: -eixo, final)))
  }
}

#let receita(r) = {
  let vias = if r.vias.len() == 0 { (none,) } else { r.vias }
  for (n, via) in vias.enumerate() {
    if n > 0 { pagebreak() }
    uma-via(r, via)
  }
}

// Atestado

#let destaques(lista) = {
  let l = lista.filter(x => not vazio(x.at(1)))
  grid(
    columns: l.map(_ => 1fr),
    column-gutter: 5mm,
    ..l.map(x => {
      risca(0.6pt + tinta)
      v(2.4mm, weak: true)
      rotulo(x.at(0))
      v(2.2mm, weak: true)
      text(size: corpo + 1.6pt, weight: 600, x.at(1))
    })
  )
}

#let atestado(a) = {
  let q = a.atestado
  let p = a.paciente
  let nome = strong(p.nome)
  let com-cpf = if p.cpf != none { [, CPF #p.cpf,] } else { [] }
  let (titulo, corpo-do-texto, resumo) = if q.qual == "afastamento" {
    (
      "Atestado médico",
      [Atesto que, em #dados.emitido.data, atendi #nome#com-cpf e que há necessidade de afastamento das suas atividades por #strong(q.dias), de #q.desde a #q.ate.],
      (("Afastamento", q.dias), ("De", q.desde), ("Até", q.ate), ("CID", a.cid)),
    )
  } else if q.qual == "comparecimento" {
    (
      "Declaração de comparecimento",
      [Declaro que #nome#com-cpf esteve nesta clínica em #strong(q.dia) para #q.para#if q.saiu != none [, das #q.chegou às #q.saiu] else [, a partir das #q.chegou].],
      (("Dia", q.dia), ("Chegou", q.chegou), ("Saiu", q.saiu)),
    )
  } else if q.qual == "acompanhante" {
    let quem-foi = [#strong(q.nome)#if q.cpf != none [, CPF #q.cpf]]
    (
      "Declaração de acompanhante",
      [Declaro que #quem-foi, esteve nesta clínica em #strong(q.dia)#if q.saiu != none [, das #q.chegou às #q.saiu] else [, a partir das #q.chegou], acompanhando #nome#if not vazio(q.relacao) [, de quem é #q.relacao].],
      (("Dia", q.dia), ("Chegou", q.chegou), ("Saiu", q.saiu)),
    )
  } else {
    (
      "Atestado de aptidão",
      [Atesto que examinei #nome#com-cpf em #dados.emitido.data e que, nesta data, tem aptidão para #strong(q.para)#if vazio(q.restricoes) [, sem restrições] else [, com as restrições abaixo].],
      (("Examinado em", dados.emitido.data), ("Vale até", q.vale_ate)),
    )
  }
  abertura(titulo, p.nome, lado: data-de-hoje())
  quem(p)
  risca(fio-forte)
  v(if a5 { 7mm } else { 11mm }, weak: true)
  no-eixo({
    set text(size: corpo + 2.3pt)
    set par(leading: 0.82em)
    corpo-do-texto
  })
  v(if a5 { 8mm } else { 12mm }, weak: true)
  no-eixo(destaques(resumo))
  let notas = (
    if q.qual == "aptidao" and not vazio(q.restricoes) { (titulo: "Restrições", texto: q.restricoes) },
    if not vazio(a.observacao) { (titulo: "Observação", texto: a.observacao) },
  ).filter(x => x != none)
  if q.qual == "afastamento" and a.cid != none {
    v(4mm, weak: true)
    no-eixo(text(size: miudo, fill: cinza, "O CID está aqui com a autorização do paciente."))
  }
  if notas.len() > 0 { v(if a5 { 7mm } else { 10mm }, weak: true) }
  secoes(notas, fecho: assinatura(a.assinatura, a.profissional))
}

// Laudo e relatório

#let laudo(l) = {
  abertura(l.titulo, l.paciente.nome, lado: data-de-hoje())
  quem(l.paciente, mais: l.dados.map(d => (d.rotulo, d.valor)))
  let final = assinatura(l.assinatura, l.profissional)
  if l.medidas.len() > 0 {
    let com-ref = l.medidas.any(m => m.referencia != none)
    secao("Medidas", traco: fio-forte, table(
      columns: if com-ref { (1fr, auto, auto) } else { (1fr, auto) },
      stroke: none,
      inset: (x, y) => (left: if x == 0 { 0pt } else { 4mm }, right: 0pt, top: if y == 0 { 0pt } else { 2.1mm }, bottom: 2.1mm),
      align: (x, _) => if x == 0 { left } else { right },
      table.header(coluna("Medida"), coluna("Resultado"), ..if com-ref { (coluna("Referência"),) }),
      table.hline(stroke: 0.6pt + tinta),
      ..l.medidas.map(m => {
        (
          m.nome,
          if m.fora { strong(conta(m.valor) + " (fora)") } else { conta(m.valor) },
          ..if com-ref { (text(fill: cinza, if m.referencia == none { "" } else { m.referencia }),) },
        )
      }).intersperse(table.hline(stroke: fio)).flatten(),
    ))
  }
  secoes(l.secoes, fecho: if l.conclusao == none { final })
  if l.conclusao == none { return }
  // A conclusão é o que o outro médico procura primeiro: letra maior e fio forte.
  let dela = {
    set text(size: corpo + 1.8pt, weight: 600)
    set par(leading: 0.6em)
    corrido(l.conclusao)
  }
  if l.conclusao.len() < 900 {
    block(breakable: false, width: 100%, secao("Conclusão", traco: fio-forte, { dela; set text(size: corpo, weight: 400); final }))
  } else { secao("Conclusão", traco: fio-forte, corrido(l.conclusao, fecho: final)) }
}

#let pedido-exame(e) = {
  abertura("Pedido de exame", e.paciente.nome, lado: data-de-hoje())
  if e.urgente { aviso("Urgente"); v(if a5 { 5mm } else { 7mm }, weak: true) }
  quem(e.paciente)
  if not vazio(e.indicacao) or not vazio(e.cid) {
    faixa("Indicação clínica", junto: false, {
      if not vazio(e.indicacao) { corrido(e.indicacao) }
      if not vazio(e.cid) { block(above: 2.7mm, pares((("CID", e.cid),))) }
    })
  }
  risca(fio-forte)
  v(if a5 { 4mm } else { 5.5mm }, weak: true)
  let final = {
    if e.preparo.len() > 0 {
      v(if a5 { 6mm } else { 9mm })
      secao("Como se preparar", for x in e.preparo { block(above: 0pt, below: 2.5mm, desenha-linha("- " + x)) })
    }
    no-eixo(assinatura(e.assinatura, e.profissional))
  }
  for (n, i) in e.itens.enumerate() {
    block(breakable: false, width: 100%, above: 0pt, below: 0pt, {
      if n > 0 { no-eixo(risca(fio)); v(3.4mm, weak: true) }
      com-numero(n + 1, grid(
        columns: (1fr, auto),
        column-gutter: 6mm,
        {
          text(size: corpo + 1.4pt, weight: 600, i.nome)
          if not vazio(i.nota) { block(above: 2.4mm, below: 0pt, fino(i.nota)) }
        },
        if not vazio(i.codigo) { fino(i.codigo) },
      ))
      v(3.4mm, weak: false)
      if n + 1 == e.itens.len() { final }
    })
  }
}

#let encaminhamento(e) = {
  abertura("Encaminhamento", e.paciente.nome, lado: data-de-hoje())
  faixa("Para", traco: fio-forte, desce: 1.6mm, grid(
    columns: (1fr, auto),
    column-gutter: 6mm,
    align: bottom,
    text(size: corpo + 5pt, weight: 700, tracking: -0.015em, e.para),
    if not vazio(e.prioridade) { text(fill: cinza)[Prioridade ] + text(weight: 600, e.prioridade) },
  ))
  quem(e.paciente)
  let motivo = (titulo: "Motivo", texto: e.motivo + if vazio(e.cid) { "" } else { "\nCID " + e.cid })
  secoes((motivo, ..e.secoes), fecho: assinatura(e.assinatura, e.profissional))
}

#let orientacoes(o) = {
  abertura(o.titulo, o.paciente.nome, lado: data-de-hoje())
  quem(o.paciente)
  risca(fio-forte)
  v(if a5 { 5mm } else { 7mm }, weak: true)
  let final = {
    if o.alerta.len() > 0 {
      v(if a5 { 5mm } else { 7mm })
      block(width: 100%, breakable: false, {
        aviso("Procure ajuda na hora se tiver")
        v(4mm, weak: true)
        no-eixo({
          for x in o.alerta { block(above: 0pt, below: 2.6mm, text(size: corpo + 0.6pt, weight: 500, desenha-linha("- " + x))) }
          if not vazio(o.contato) { block(above: 4mm, below: 0pt, strong(o.contato)) }
        })
      })
    }
    no-eixo(assinatura(o.assinatura, o.profissional))
  }
  for (n, s) in o.passos.enumerate() {
    let ultimo = n + 1 == o.passos.len()
    block(breakable: s.texto.len() > 900, width: 100%, above: 0pt, below: if a5 { 5mm } else { 6.5mm }, {
      com-numero(n + 1, {
        text(size: corpo + 1.6pt, weight: 700, s.titulo)
        v(2.8mm, weak: true)
        corrido(s.texto)
      })
      if ultimo and s.texto.len() <= 900 { final }
    })
    if ultimo and s.texto.len() > 900 { block(breakable: false, final) }
  }
  if o.passos.len() == 0 { final }
}

#let texto-livre(t) = {
  abertura(t.titulo, if t.paciente != none { t.paciente.nome }, resumo: t.resumo, lado: data-de-hoje())
  if t.paciente != none { quem(t.paciente) }
  risca(fio-forte)
  v(if a5 { 5mm } else { 7mm }, weak: true)
  let final = assinatura(t.assinatura, t.profissional, mais: t.assinam)
  let limpo(x) = sem-repetir(x, t.assinatura, t.profissional)
  let sem-secao = t.secoes.len() == 0
  no-eixo(corrido(if sem-secao { limpo(t.texto) } else { t.texto }, fecho: if sem-secao { final }))
  if not sem-secao {
    let ultima = t.secoes.last()
    v(7mm, weak: true)
    secoes((..t.secoes.slice(0, -1), (..ultima, texto: limpo(ultima.texto))), fecho: final)
  }
}

// Folha de infusão

#let infusao(f) = {
  abertura(
    "Prescrição de execução interna",
    f.paciente.nome,
    resumo: "Uso interno. Feita aqui na clínica, pela equipe. Não vale na farmácia.",
    lado: { if not vazio(f.numero) { text(weight: 700, f.numero); linebreak() }; data-de-hoje() },
  )
  if not vazio(f.suspensa) { aviso("Suspensa", texto: f.suspensa); v(3mm, weak: true) }
  if f.alergias.len() > 0 {
    aviso("Alergia a " + f.alergias.join(", ", last: " e "), texto: "Confira com o paciente antes de cada item.")
    v(5mm, weak: true)
  }
  quem(f.paciente, mais: if f.alergias.len() > 0 { () } else { (("Alergias", if vazio(f.alergia_negada) { "ninguém perguntou, pergunte antes de começar" } else { "nega alergia, perguntado em " + f.alergia_negada + ", confirme com o paciente" }),) })
  if not vazio(f.indicacao) { faixa("Indicação", f.indicacao) }
  if not vazio(f.orientacao) { faixa("Orientações gerais", f.orientacao, junto: false) }
  v(2mm)
  table(
    columns: (8mm, 1fr, auto, auto, 23mm, 25mm),
    stroke: (x, y) => if y > 0 { (bottom: fio, left: if x >= 4 { 0.4pt + tinta }) },
    inset: (x, y) => (left: if x == 0 { 0pt } else { 2.6mm }, right: if x == 5 { 0pt } else { 2mm }, y: if y == 0 { 1.8mm } else { 3.3mm }),
    align: (x, y) => if y > 0 and x == 4 { center + horizon } else { left + horizon },
    table.header(coluna("Nº"), coluna("Medicamento e preparo"), coluna("Via e tempo"), coluna("Previsto"), coluna("Feito às"), coluna("Visto")),
    table.hline(stroke: fio-forte),
    ..f.itens.enumerate().map(((n, i)) => (
      text(size: corpo + 1pt, fill: cinza, str(n + 1)),
      {
        set par(leading: 0.55em)
        text(size: corpo + 0.8pt, weight: 700, i.nome)
        if not vazio(i.preparo) { linebreak(); text(size: corpo - 0.7pt, i.preparo) }
      },
      { set par(leading: 0.55em); text(weight: 600, i.via); if not vazio(i.ritmo) { linebreak(); text(size: corpo - 0.7pt, i.ritmo) } },
      if i.previsto != none { text(size: corpo + 1.8pt, weight: 700, conta(i.previsto)) } else { text(weight: 600, "Se precisar") },
      if i.feito != none { text(weight: 600, i.feito.quando) } else { text(size: corpo + 2pt, fill: cinza, ":") },
      if i.feito != none { text(size: miudo + 0.5pt, i.feito.quem) },
    )).flatten(),
    table.hline(stroke: 0.6pt + tinta),
  )
  if not vazio(f.tempo) { v(3mm, weak: true); fino[Tempo previsto de poltrona: #f.tempo] }
  block(breakable: false, width: 100%, {
    v(4mm)
    set text(size: corpo - 1.2pt)
    grid(
      columns: (0.8fr, 1.35fr, 1fr),
      column-gutter: 5mm,
      [*Foi feito:* anote a hora e vise.],
      [*Não foi feito:* circule a hora prevista e escreva o motivo abaixo.],
      [*Se precisar e não usou:* deixe em branco.],
    )
    v(4mm)
    text(weight: 600, "Motivo do que não foi feito")
    if f.nao_feitos.len() > 0 {
      for m in f.nao_feitos { v(2.4mm, weak: true); text(m) }
      if f.itens.any(i => i.feito == none) { v(7mm); risca(0.4pt + cinza) }
      v(3mm)
    } else {
      text(fill: cinza)[ (número do item, hora e motivo)]
      for _ in range(3) { v(7mm); risca(0.4pt + cinza) }
    }
    set text(size: corpo)
    assinatura(f.assinatura, f.profissional, ao-lado: linha-para-assinar("Enfermagem", "Nome, COREN e assinatura"))
  })
}
