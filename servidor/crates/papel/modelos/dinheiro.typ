#import "base.typ": *

#let numero-e-data(n, extra: none) = {
  set par(leading: 0.5em)
  text(weight: 700, n)
  linebreak()
  fino(dados.emitido.data)
  if extra != none { linebreak(); text(weight: 700, extra) }
}

// O número que a pessoa procura no papel: grande, sozinho, sem moldura.
#let valor-grande(t, v-texto, extenso) = if bobina {
  risca(1.2pt + tinta)
  v(3mm, weak: true)
  rotulo(t)
  v(2.6mm, weak: true)
  text(size: 21pt, weight: 700, tracking: -0.02em, v-texto)
  v(3mm, weak: true)
  text(size: corpo - 0.5pt, extenso)
  v(3mm, weak: true)
  risca(1.2pt + tinta)
  v(3mm, weak: true)
} else {
  faixa(t, traco: fio-forte, desce: if a5 { 5mm } else { 7mm }, {
    enorme(if a5 { 26pt } else { 32pt }, v-texto)
    v(3.6mm, weak: true)
    fino(extenso)
  })
}

#let lista-de-valores(titulo, itens) = if itens.len() > 0 {
  let l = table(
    columns: (1fr, auto),
    column-gutter: 4mm,
    stroke: none,
    inset: (x, y) => (x: 0pt, top: if y == 0 and not bobina { 0pt } else if bobina { 1.1mm } else { 2mm }, bottom: if bobina { 1.1mm } else { 2mm }),
    align: (x, _) => if x == 1 { right } else { left },
    ..itens.map(i => (i.nome, conta(text(weight: 500, i.valor.texto)))).intersperse(table.hline(stroke: fio)).flatten()
  )
  if bobina {
    v(3mm)
    text(weight: 700, titulo)
    v(1.6mm, weak: true)
    risca(0.8pt + tinta)
    v(0.4mm, weak: true)
    l
  } else { faixa(titulo, l, junto: false) }
}

// Soma no pé da conta: do eixo para a direita, alinhada com a coluna de valores.
#let soma(linhas, nome, total) = no-eixo({
  for x in linhas { grid(columns: (1fr, auto), column-gutter: 4mm, x.at(0), conta(x.at(1))); v(2.4mm, weak: true) }
  risca(fio-forte)
  v(3mm, weak: true)
  text(size: corpo + 5pt, weight: 700, tracking: -0.02em, grid(columns: (1fr, auto), nome, conta(total)))
})

#let borda-da-tabela(n, lado: 2mm, y: 2.2mm) = (x, r) => (
  left: if x == 0 { 0pt } else { lado }, right: if x + 1 == n { 0pt } else { lado }, y: if r == 0 { 1.7mm } else { y },
)

#let emissor() = {
  let t = dados.timbre
  t.nome + if t.cnpj != none { ", CNPJ " + t.cnpj } else { "" }
}

// No CPF, quem recebe é uma pessoa: o recibo leva o nome, o CPF e o registro dela, e quem assina é ela. Duas atenderam no
// mesmo pagamento, e cada uma leva a parte dela.
#let documentos(p) = (if not vazio(p.cpf) { "CPF " + p.cpf }, p.registro).filter(x => not vazio(x)).join(", ")
#let quem-recebeu(deles, titulo: "Quem recebeu") = if deles.len() > 0 {
  let dele = deles.map(p => { strong(p.nome + if vazio(p.valor) { "" } else { ", " + p.valor }); linebreak(); fino(documentos(p)) }).join(parbreak())
  if bobina { v(4mm); rotulo(titulo); v(1.6mm, weak: true); dele } else { faixa(titulo, par(leading: 0.55em, dele)) }
}
#let recebe-e-assina(por, deles, largura: 100%) = if deles.len() == 0 { linha-para-assinar(por, emissor(), largura: largura) } else {
  for p in deles { linha-para-assinar(p.nome, documentos(p), largura: largura) }
}

#let recibo(r) = {
  let via = if r.segunda_via { "Segunda via" }
  abertura("Recibo", r.de, lado: numero-e-data(r.numero, extra: via), resumo: if bobina { r.numero + if via != none { ", segunda via" } else { "" } })
  valor-grande("Valor recebido", r.valor.texto, r.valor.extenso)
  let frase = par(leading: 0.75em)[
    Recebemos de #strong(r.de)#if r.cpf != none [, CPF #r.cpf,] a quantia acima#if r.paciente != none [, pelo atendimento de #strong(r.paciente)], em #r.pago_em.
  ]
  if bobina { frase } else { faixa("De quem", frase) }
  lista-de-valores("Pelo quê", r.itens)
  lista-de-valores("Como pagou", r.formas)
  quem-recebeu(r.recebedores)
  // Quem recebeu e quem atendeu quase sempre é a mesma pessoa, e uma vez basta.
  if r.profissional != none and not r.recebedores.any(p => p.nome == r.profissional.nome) {
    let p = r.profissional
    let dele = p.nome + if vazio(p.conselho) { "" } else { ", " + p.conselho }
    if bobina { v(4mm); [Atendimento com #dele] } else { faixa("Atendimento com", dele) }
  }
  no-eixo(block(breakable: false, width: if bobina { 100% } else { 74% }, recebe-e-assina(r.por, r.recebedores)))
}

// O que entrou num CNPJ ou no CPF de uma pessoa: a lista, a soma e a declaração, que se leem sozinhas.
#let parte-do-ano(por, x, qual) = {
  let deles = if x.recebedor == none { () } else { (x.recebedor,) }
  let empresa = dados.timbre.nome + if vazio(x.cnpj) { "" } else { ", CNPJ " + x.cnpj }
  let quem = if deles.len() == 0 { empresa } else { x.recebedor.nome + ", " + documentos(x.recebedor) }
  v(3mm)
  if qual != none { faixa(qual, traco: fio-forte, { strong("Recebido " + if deles.len() == 0 { "no CNPJ" } else { "no CPF" } + ", " + x.total.texto); linebreak(); fino(quem) }) } else { quem-recebeu(deles) }
  v(3mm)
  let c = coluna
  {
    set text(size: corpo - 1pt)
    set par(leading: 0.5em)
    table(
      columns: (auto, 1.1fr, 1.4fr, 1.1fr, auto, auto),
      stroke: none,
      inset: borda-da-tabela(6, lado: 1.8mm),
      align: (x, _) => if x == 5 { right } else { left },
      table.header(c("Dia"), c("Paciente"), c("O que foi"), c("Com"), c("Recibo"), c("Valor"), table.hline(stroke: fio-forte)),
      ..x.pagamentos.map(p => (
        text(number-width: "tabular", p.dia), p.paciente, p.o_que,
        if p.profissional == none { "" } else { p.profissional },
        if p.recibo == none { "" } else { p.recibo },
        text(number-width: "tabular", weight: 500, p.valor.texto),
        table.hline(stroke: fio),
      )).flatten(),
      table.footer(repeat: false, table.hline(stroke: fio-forte), table.cell(colspan: 5, strong("Total")), strong(x.total.texto)),
    )
  }
  block(breakable: false, width: 100%, {
    v(7mm)
    no-eixo({
      [Declaramos ter recebido os valores acima por serviços de saúde prestados por #strong(quem).]
      block(width: 74%, if deles.len() == 0 { linha-para-assinar(por, empresa) } else { recebe-e-assina(por, deles) })
    })
  })
}

#let recibo-anual(r) = {
  abertura("Recibo anual " + str(r.ano), r.de, resumo: "Para a declaração do imposto de renda", lado: data-de-hoje())
  valor-grande("Total pago em " + str(r.ano), r.total.texto, r.total.extenso)
  faixa("Quem pagou", desce: 0.9mm, { nome-de-gente(r.de); if r.cpf != none { v(2.6mm, weak: true); pares((("CPF", r.cpf),)) } })
  let varias = r.partes.len() > 1
  if varias { faixa("Como declarar", [O dinheiro deste ano entrou em #r.partes.len() documentos. Na declaração, cada parte é um pagamento separado, com o CPF ou o CNPJ e o total dela.]) }
  for (i, x) in r.partes.enumerate() { parte-do-ano(r.por, x, if varias { "Parte " + str(i + 1) + " de " + str(r.partes.len()) }) }
}

#let orcamento(o) = {
  abertura("Orçamento", o.paciente.nome, resumo: o.situacao, lado: if vazio(o.numero) { data-de-hoje() } else { numero-e-data(o.numero) })
  quem(o.paciente)
  if not vazio(o.profissional) { faixa("Plano feito por", o.profissional) }
  v(3mm)
  let c = coluna
  let n = conta
  table(
    columns: (1fr, auto, auto, auto),
    stroke: none,
    inset: borda-da-tabela(4, lado: 2.5mm, y: 2.9mm),
    align: (x, _) => if x == 0 { left } else { right },
    table.header(c("O que será feito"), c("Vezes"), c("Cada"), c("Total"), table.hline(stroke: fio-forte)),
    ..o.itens.map(i => (
      { text(weight: 600, i.nome); if not vazio(i.detalhe) { linebreak(); fino(i.detalhe) } },
      n(str(i.vezes)), n(i.valor.texto), n(text(weight: 600, i.total.texto)),
      table.hline(stroke: fio),
    )).flatten()
  )
  block(breakable: false, width: 100%, {
    v(4mm)
    let antes = if o.desconto.centavos == 0 { () } else { (("Soma", o.soma.texto), ("Desconto", "\u{2212} " + o.desconto.texto)) }
    soma(antes, "Total", o.total.texto)
    v(if a5 { 7mm } else { 10mm })
    if o.formas.len() > 0 { secao("Como pagar", for x in o.formas { block(above: 0pt, below: 2.5mm, desenha-linha("- " + x)) }) }
    if not vazio(o.observacao) { secao("Observação", corrido(o.observacao)) }
    no-eixo({
      fino[#if o.vale_ate != none [Vale até #o.vale_ate. ]Este papel não é recibo nem nota fiscal.]
      grid(columns: (1.6fr, 1fr), column-gutter: 7mm, linha-para-assinar(o.paciente.nome, "Aprovo este orçamento"), linha-para-assinar(none, "Data"))
    })
  })
}

#let repasse(r) = {
  abertura("Demonstrativo de repasse", r.profissional.nome, resumo: r.periodo, lado: data-de-hoje())
  valor-grande("A receber", r.total.texto, if vazio(r.situacao) { r.total.extenso } else { r.situacao })
  faixa("Profissional", desce: 0.9mm, {
    nome-de-gente(r.profissional.nome)
    if quem-assina(r.profissional) != none { v(2.6mm, weak: true); quem-assina(r.profissional) }
    if not vazio(r.regra) { v(2.4mm, weak: true); fino(r.regra) }
  })
  v(3mm)
  let c = coluna
  let n = conta
  set text(size: corpo - 1pt)
  set par(leading: 0.5em)
  table(
    columns: (auto, 1.2fr, 1.3fr, auto, auto, auto),
    stroke: none,
    inset: borda-da-tabela(6),
    align: (x, _) => if x >= 3 { right } else { left },
    table.header(c("Dia"), c("Paciente"), c("Atendimento"), c("Recebido"), c("Parte"), c("Repasse"), table.hline(stroke: fio-forte)),
    ..if r.linhas.len() == 0 { (table.cell(colspan: 6, fino("Nada neste mês.")),) },
    ..r.linhas.map(l => (n(l.dia), l.paciente, l.o_que, n(l.recebido.texto), n(l.parte), n(text(weight: 600, l.valor.texto)), table.hline(stroke: fio))).flatten()
  )
  set text(size: corpo)
  block(breakable: false, width: 100%, {
    v(4mm)
    soma((("Soma dos repasses", r.produzido.texto), ..r.ajustes.map(x => (x.nome, x.valor.texto))), "A receber", r.total.texto)
    if r.notas.len() > 0 {
      v(7mm)
      secao("Vale saber", for x in r.notas { block(above: 0pt, below: 2.5mm, desenha-linha("- " + x)) })
    }
  })
}

#let estorno(e) = {
  abertura("Comprovante de estorno", e.para, lado: numero-e-data(e.numero), resumo: if bobina { e.numero })
  valor-grande("Valor devolvido", e.valor.texto, e.valor.extenso)
  let frase = par(leading: 0.75em)[Devolvemos a #strong(e.para)#if e.cpf != none [, CPF #e.cpf], a quantia acima, referente #e.de_que.]
  let l = (("Motivo", e.motivo), ("Como volta", e.forma), ("Prazo", e.prazo), ("Pedido por", e.pedido_por), ("Autorizado por", e.autorizado_por))
  let l = l.filter(x => not vazio(x.at(1)))
  if bobina {
    frase
    v(3mm, weak: true)
    grid(columns: (22mm, 1fr), row-gutter: 2mm, ..l.map(x => (text(fill: cinza, x.at(0)), x.at(1))).flatten())
    quem-recebeu(e.recebedores, titulo: "Quem devolveu")
    linha-para-assinar(e.para, "Recebi o comprovante")
  } else {
    faixa("Para quem", frase)
    for x in l { faixa(x.at(0), x.at(1)) }
    no-eixo(grid(columns: (1fr, 1fr), column-gutter: 7mm, recebe-e-assina(e.pedido_por, e.recebedores), linha-para-assinar(e.para, "Recebi o comprovante")))
  }
}
