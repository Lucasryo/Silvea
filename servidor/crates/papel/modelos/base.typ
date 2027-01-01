// Papel comum a todas as peças: folha, timbre, rodapé, campos, texto corrido e assinatura.
//
// Tudo se alinha em duas linhas: a borda, onde ficam a marca, a data e os rótulos, e o eixo, onde começa o que se
// lê. O que separa é fio, peso e espaço. Sem caixa, sem ícone e sem cor: a gota da marca é a única.

#let dados = json("dados.json")
#let tinta = rgb("#17181A")
#let cinza = rgb("#54565A")
#let linha = rgb("#C9C9C6")

#let formato = dados.formato
#let bobina = formato == "bobina"
#let a5 = formato == "a5"
#let deitado = formato == "a4_deitado"

// Escala do papel. Bobina é térmica: letra um pouco maior e nada fino demais.
#let corpo = if bobina { 9pt } else if a5 { 9.2pt } else { 10.2pt }
#let miudo = if bobina { 8pt } else if a5 { 7.4pt } else { 8pt }
#let borda = if bobina { 4mm } else if a5 { 11mm } else if deitado { 14mm } else { 18mm }
// Da borda até o eixo.
#let eixo = if bobina { 0mm } else if a5 { 27mm } else { 39mm }

#let fio = 0.4pt + linha
#let fio-forte = 0.9pt + tinta
#let picote = (paint: tinta, thickness: 0.8pt, dash: "dashed")

#let rotulo(t) = text(size: miudo, fill: cinza, t)
#let vazio(v) = v == none or v == "" or v == ()
#let no-eixo(x) = pad(left: eixo, x)
#let risca(traco) = line(length: 100%, stroke: traco)
#let fino(x) = text(size: corpo - 0.9pt, fill: cinza, x)

// Rótulo na borda, conteúdo no eixo. Na bobina, um embaixo do outro.
#let ao-eixo(r, x) = if bobina { r; linebreak(); x } else { grid(columns: (eixo, 1fr), pad(right: 4mm, r), x) }

// Cada folha que começa do zero deixa esta marca. É por ela que o cabeçalho sabe se é continuação, e que a
// contagem de páginas recomeça em cada via.
#let capa(nome) = [#metadata(nome)<capa>]

#let trecho() = {
  let aqui = here().page()
  let capas = query(<capa>).map(m => (pagina: m.location().page(), nome: m.value))
  let antes = capas.filter(c => c.pagina <= aqui)
  let depois = capas.filter(c => c.pagina > aqui)
  let comeco = if antes.len() > 0 { antes.last().pagina } else { 1 }
  let fim = if depois.len() > 0 { depois.first().pagina - 1 } else { counter(page).final().first() }
  (
    nome: if antes.len() > 0 { antes.last().nome },
    pagina: aqui - comeco + 1,
    total: fim - comeco + 1,
  )
}

#let gota(lado) = image("gota.svg", height: lado, alt: "Silvea")
#let marca(lado, letra) = box(grid(
  columns: 2,
  column-gutter: lado * 0.3,
  align: horizon,
  gota(lado),
  text(size: letra, weight: 600, tracking: -0.035em, bottom-edge: "baseline", "silvea"),
))

#let numeros-da-clinica() = {
  let t = dados.timbre
  (if t.cnpj != none { "CNPJ " + t.cnpj }, if t.cnes != none { "CNES " + t.cnes }).filter(x => x != none)
}

#let timbre() = {
  let t = dados.timbre
  if bobina {
    align(center, {
      marca(6mm, 15pt)
      v(3.5mm, weak: true)
      text(size: 11.5pt, weight: 700, t.nome)
      if not vazio(t.subtitulo) { linebreak(); text(size: miudo, t.subtitulo) }
      for l in (t.endereco, t.telefone, ..numeros-da-clinica()).filter(x => not vazio(x)) {
        linebreak()
        text(size: miudo, l)
      }
    })
    v(2.5mm, weak: true)
    risca(picote)
    return
  }
  grid(
    columns: (eixo, 1fr),
    marca(if a5 { 5mm } else { 6.4mm }, if a5 { 13pt } else { 17pt }),
    {
      set par(leading: 0.52em)
      if not a5 { v(0.7mm) }
      text(size: if a5 { 11.5pt } else { 13.5pt }, weight: 700, tracking: -0.012em, t.nome)
      if not vazio(t.subtitulo) { h(2mm); text(size: miudo + 1pt, fill: cinza, t.subtitulo) }
      v(2.5mm, weak: true)
      set text(size: miudo, fill: cinza)
      let uma = (t.endereco, t.telefone).filter(x => not vazio(x)).map(x => box(x)).join(h(3mm, weak: true) + " ")
      let n = numeros-da-clinica()
      if uma != none { uma }
      if n.len() > 0 { if uma != none { linebreak() }; n.map(x => box(x)).join(h(3mm, weak: true) + " ") }
    },
  )
}

// O aviso que vale para a folha inteira: barra grossa e letra forte, para não passar por observação.
#let aviso-da-folha(tamanho) = block(
  width: 100%,
  stroke: (left: 2.4pt + tinta),
  inset: (left: 3mm, y: 0.8mm),
  text(size: tamanho, weight: 700, fill: tinta, dados.aviso),
)

#let continuacao() = context {
  let t = trecho()
  if t.pagina == 1 { return }
  if dados.aviso != none { aviso-da-folha(miudo); v(1.6mm, weak: true) }
  set text(size: miudo, fill: cinza)
  grid(
    columns: (eixo, 1fr, auto),
    column-gutter: (0mm, 6mm),
    align: (left + horizon, left + horizon, right + horizon),
    text(fill: tinta, marca(3.6mm, 10pt)),
    dados.titulo + ", continuação",
    if t.nome != none { text(fill: tinta, weight: 600, t.nome) },
  )
  v(2.4mm, weak: true)
  risca(fio)
}

#let conferencia-texto(c) = {
  text(weight: 600, fill: tinta)[Confira este papel]
  linebreak()
  c.endereco
  linebreak()
  [Código secreto: ]
  text(weight: 600, fill: tinta, tracking: 0.04em, c.segredo)
}

#let rodape() = context {
  let t = trecho()
  let c = dados.conferencia
  set text(size: miudo - 0.4pt, fill: cinza)
  set par(leading: 0.52em)
  risca(fio)
  v(2.2mm, weak: true)
  grid(
    columns: (eixo, 1fr, auto),
    align: (left + top, left + top, right + top),
    if c != none { image("qr.svg", width: if a5 { 14mm } else { 17mm }, alt: "QR para conferir este papel") },
    if c != none { conferencia-texto(c) } else if dados.marca != none {
      [Impresso para conferir. Não tem valor como documento.]
    } else { dados.timbre.nome },
    {
      text(fill: tinta, weight: 600)[Página #t.pagina de #t.total]
      linebreak()
      [Emitido em #dados.emitido.data às #dados.emitido.hora]
    },
  )
}

#let folha(corpo-da-folha) = {
  let com-qr = dados.conferencia != none
  let topo = if bobina { 5mm } else if a5 { 18mm } else { 22mm }
  // O aviso comprido ocupa até quatro linhas no alto de cada página.
  if dados.aviso != none and not bobina { topo += 11mm }
  let pe = if bobina { 8mm } else if com-qr { if a5 { 25mm } else { 29mm } } else if a5 { 15mm } else { 18mm }
  let tamanho = if bobina { (width: 80mm, height: auto) } else if a5 { (width: 148mm, height: 210mm) } else if deitado {
    (width: 297mm, height: 210mm)
  } else { (width: 210mm, height: 297mm) }
  set document(
    title: dados.titulo + ", " + dados.timbre.nome,
    author: dados.timbre.nome,
  )
  set page(
    ..tamanho,
    margin: (x: borda, top: topo, bottom: pe),
    header: if not bobina { continuacao() },
    header-ascent: 5mm,
    footer: if not bobina { rodape() },
    footer-descent: 5mm,
    background: if dados.marca != none {
      rotate(if bobina { -90deg } else { -52deg }, text(
        size: if bobina { 34pt } else if a5 { 74pt } else { 104pt },
        weight: 700,
        fill: rgb("#EFEFED"),
        upper(dados.marca),
      ))
    },
  )
  set text(
    font: ("Onest", "Noto Sans", "Noto Sans Math", "Noto Sans Symbols 2"),
    size: corpo,
    fill: tinta,
    lang: "pt",
    region: "br",
    hyphenate: false,
  )
  set par(leading: 0.66em, spacing: 0.9em, linebreaks: "simple", justify: false)
  show heading: it => block(above: 0pt, below: 0pt, it.body)
  corpo-da-folha
  if bobina {
    v(5mm)
    set align(center)
    set text(size: miudo)
    if dados.conferencia != none {
      image("qr.svg", width: 24mm, alt: "QR para conferir este papel")
      v(2mm, weak: true)
      conferencia-texto(dados.conferencia)
      parbreak()
    }
    [Emitido em #dados.emitido.data às #dados.emitido.hora]
  }
}

#let data-de-hoje() = {
  set par(leading: 0.5em)
  text(weight: 600, dados.emitido.data)
  linebreak()
  fino(dados.emitido.hora)
}

// Na borda, o que identifica a folha: data, número, via. No eixo, o título. O segundo argumento é o nome que vai no
// alto das continuações.
#let abertura(titulo, nome, resumo: none, lado: none) = {
  capa(nome)
  if dados.aviso != none { aviso-da-folha(corpo); v(if bobina { 3mm } else { 14mm }, weak: true) }
  if not bobina { v(if a5 { -8.5mm } else { -8mm }) }
  timbre()
  v(if bobina { 3mm } else if a5 { 8mm } else { 13mm }, weak: true)
  if bobina {
    align(center, {
      { set par(leading: 0.45em); text(size: 12pt, weight: 700, heading(level: 1, titulo)) }
      if resumo != none { v(1.4mm, weak: true); text(size: miudo, resumo) }
    })
    v(3.8mm, weak: true)
    return
  }
  let tamanho = if a5 { if titulo.len() > 19 { 15pt } else { 20pt } } else if titulo.len() > 28 { 18.5pt } else if titulo.len() > 20 { 20pt } else { 25pt }
  grid(
    columns: (eixo, 1fr),
    align: (left + top, left + top),
    // Desce até a primeira linha do título.
    if lado != none { pad(top: tamanho * 0.12, right: 4mm, lado) },
    {
      text(size: tamanho, weight: 600, tracking: -0.028em, { set par(leading: 0.4em); heading(level: 1, titulo) })
      if resumo != none { block(above: 4.2mm, below: 0pt, text(size: corpo, fill: cinza, resumo)) }
    },
  )
  v(if a5 { 6mm } else { 9mm }, weak: true)
}

// Rótulo e valor na mesma linha, um depois do outro, quebrando onde couber.
#let pares(lista) = {
  let l = lista.filter(p => not vazio(p.at(1)))
  if l.len() == 0 { return }
  set text(size: corpo - 0.5pt)
  set par(leading: 0.65em)
  let um(p) = { text(fill: cinza, p.at(0)); h(1.4mm); p.at(1) }
  // Valor comprido precisa poder quebrar, e caixa não quebra: ele ganha a própria linha.
  let curtos = l.filter(p => p.at(1).len() <= 42)
  if curtos.len() > 0 { block(above: 0pt, below: 2.6mm, curtos.map(p => box(um(p))).join(h(5mm, weak: true) + " ")) }
  for p in l.filter(p => p.at(1).len() > 42) { block(above: 0pt, below: 2.6mm, um(p)) }
}

// Uma faixa da folha: fio, rótulo na borda, conteúdo no eixo.
// `desce` põe o rótulo na linha da primeira letra quando ela é grande.
#let faixa(titulo, x, traco: fio, junto: true, desce: 0mm) = block(width: 100%, breakable: not junto, above: 0pt, below: 0pt, {
  risca(traco)
  v(if a5 { 3mm } else { 3.8mm }, weak: true)
  ao-eixo(pad(top: if bobina { 0mm } else { 0.4mm + desce }, rotulo(titulo)), x)
  v(if a5 { 3.4mm } else { 4.6mm }, weak: false)
})

#let anos(p) = if not vazio(p.idade_escrita) { p.idade_escrita } else if p.idade != none { if p.idade == 1 { "1 ano" } else { str(p.idade) + " anos" } }

// Letra muito grande passa da linha de cima: desce o que ela sobe.
#let enorme(tamanho, x) = pad(top: tamanho * 0.12, text(size: tamanho, weight: 600, tracking: -0.04em, x))

#let nome-de-gente(n) = text(size: corpo + 3pt, weight: 600, tracking: -0.012em, n)

// `lugar` leva o endereço: a receita pede por lei. Atestado não leva, porque vai para o patrão.
#let quem(p, tudo: false, lugar: false, titulo: "Paciente", mais: ()) = faixa(titulo, traco: fio-forte, desce: 0.9mm, {
  nome-de-gente(p.nome)
  v(2.7mm, weak: true)
  pares((
    ("Espécie", p.especie),
    ("Idade", anos(p)),
    ("Nascimento", p.nascimento),
    ("Sexo", p.sexo),
    ("Peso", p.peso),
    ("CPF", p.cpf),
    ("Tutor", p.tutor),
    ..if tudo or lugar { (("CPF do tutor", p.tutor_cpf), ("Endereço", p.endereco)) },
    ..if tudo { (("Telefone", p.telefone),) },
    ..mais,
  ))
})

// O que não pode passar batido: tarja de tinta cheia, letra vazada. Lê de longe e em qualquer impressora.
#let aviso(titulo, texto: none) = block(
  width: 100%,
  fill: tinta,
  inset: (x: 0mm, y: if a5 { 2.6mm } else { 3.2mm }),
  breakable: false,
  no-eixo({
    set text(fill: white)
    text(size: corpo + 2.3pt, weight: 700, tracking: -0.005em, titulo)
    if not vazio(texto) { linebreak(); text(size: corpo - 0.5pt, texto) }
  }),
)

// Texto corrido

#let item-de-lista(t) = t.starts-with("- ") or t.starts-with("• ")
#let desenha-linha(t) = if item-de-lista(t) {
  let miolo = t.replace(regex("^[-•] +"), "")
  grid(columns: (4mm, 1fr), text(fill: cinza, "\u{2013}"), miolo)
} else { t }

// Corta um parágrafo comprido três linhas antes do fim, exatamente onde a linha já quebrava. As três linhas ficam
// presas à assinatura, que assim nunca vai sozinha para a outra folha.
#let divide(t, largura) = {
  let alto(x) = measure(width: largura, block(par(x))).height
  let uma = alto("Ág")
  let passo = measure(width: largura, block(par("Ág" + linebreak() + "Ág"))).height - uma
  let linhas = calc.round((alto(t) - uma) / passo) + 1
  if linhas <= 7 { return (none, t) }
  let pedacos = t.matches(regex("[^ \u{200b}]*[ \u{200b}]*")).map(m => m.text).filter(p => p != "")
  let limite = uma + passo * (linhas - 4 + 0.5)
  let (menos, mais) = (1, pedacos.len())
  while menos < mais {
    let meio = calc.ceil((menos + mais) / 2)
    if alto(pedacos.slice(0, meio).join()) <= limite { menos = meio } else { mais = meio - 1 }
  }
  if menos >= pedacos.len() { return (none, t) }
  (pedacos.slice(0, menos).join().trim(at: end), pedacos.slice(menos).join())
}

#let com-fecho(t, fecho, folga: 0mm) = if item-de-lista(t) or t.len() < 240 {
  block(breakable: false, width: 100%, { desenha-linha(t); fecho })
} else {
  layout(tamanho => {
    let (cabeca, cauda) = divide(t, tamanho.width)
    if cabeca != none { block(below: 0.62em, par(cabeca)) }
    block(breakable: false, width: 100%, { par(cauda); fecho })
  })
}

#let linhas-de(t) = if t == none { () } else {
  let l = t.trim().split("\n").map(x => x.trim())
  // Uma linha vazia separa; várias são o mesmo que uma.
  let sai = ()
  for x in l { if x != "" or (sai.len() > 0 and sai.last() != "") { sai.push(x) } }
  sai
}

// `fecho` é o que não pode ficar sozinho: a assinatura.
#let corrido(t, fecho: none) = {
  let l = linhas-de(t)
  if l.len() == 0 { return fecho }
  for (i, x) in l.enumerate() {
    if x == "" { v(1.5em, weak: true) } else if i + 1 == l.len() and fecho != none { com-fecho(x, fecho) } else {
      block(above: 0.75em, below: 0.75em, desenha-linha(x))
    }
  }
}

// Título que começa na borda, para o que ocupa a folha inteira, como tabela.
#let titulo-solto(t) = block(above: 7mm, below: 2.6mm, sticky: true, text(size: corpo + 1.2pt, weight: 700, heading(level: 2, t)))

// Título na borda e texto no eixo, com um fio em cima. `fecho` não pode ficar sozinho: vai preso ao fim do último texto.
#let secao(titulo, x, traco: fio) = {
  if bobina { titulo-solto(titulo); x; return }
  risca(traco)
  v(if a5 { 3mm } else { 3.8mm }, weak: true)
  grid(
    columns: (eixo, 1fr),
    pad(right: 4mm, { set par(leading: 0.5em); text(size: corpo - 0.7pt, weight: 700, heading(level: 2, titulo)) }),
    x,
  )
  v(if a5 { 4mm } else { 5.5mm }, weak: true)
}

#let secoes(lista, fecho: none) = {
  if lista.len() == 0 { return if fecho != none { block(breakable: false, no-eixo(fecho)) } }
  for (i, s) in lista.enumerate() { secao(s.titulo, corrido(s.texto, fecho: if i + 1 == lista.len() { fecho })) }
}

// Assinatura. Sempre desenhada já no eixo: quem chama da borda põe `no-eixo`.

#let linha-para-assinar(nome, papel, largura: 100%) = block(width: largura, breakable: false, {
  v(if bobina { 11mm } else if a5 { 12mm } else { 15mm })
  line(length: 100%, stroke: 0.6pt + tinta)
  v(2.3mm, weak: true)
  set par(leading: 0.5em)
  if not vazio(nome) { text(weight: 600, nome); linebreak() }
  if not vazio(papel) { fino(papel) }
})

#let quem-assina(p) = (p.conselho, p.especialidade).filter(x => not vazio(x)).map(x => x.replace(regex("(CRM|CRO|COREN|RQE|CRP|CREFITO|CRN) "), m => m.captures.first() + "\u{a0}")).join(", ")

// O texto pode terminar com o nome e o registro, e a assinatura escreve os dois de novo logo abaixo. No papel fica um.
#let sem-repetir(texto, a, p) = {
  if a.modo == "nenhuma" or p == none { return texto }
  let linhas = texto.trim(at: end).split("\n")
  let dele = (p.nome, p.conselho).filter(x => not vazio(x)).join(", ")
  if linhas.len() > 1 and linhas.last().trim().trim(".", at: end) == dele { linhas.slice(0, -1).join("\n").trim(at: end) } else { texto }
}

// `ao-lado` troca o contato por outra coisa, como a linha de quem executa.
#let assinatura(a, p, mais: (), ao-lado: none) = {
  set par(leading: 0.55em)
  // Rascunho nunca diz que está assinado.
  let digital = a.modo == "digital" and dados.marca == none
  let antes = if ao-lado != none { 15mm } else if a5 { 7mm } else { 10mm }
  let dela = if digital {
    v(antes)
    risca(fio-forte)
    v(2.8mm, weak: true)
    text(size: corpo + 1pt, weight: 700, if p != none { p.nome } else { a.titular })
    if p != none and quem-assina(p) != none { linebreak(); text(size: corpo - 0.5pt, quem-assina(p)) }
    v(2.6mm, weak: true)
    text(size: miudo, fill: cinza)[
      Assinado digitalmente com certificado #box[ICP-Brasil] em #a.em. O arquivo se confere em validar.iti.gov.br.
    ]
  } else if a.modo != "nenhuma" and p != none { linha-para-assinar(p.nome, quem-assina(p)) }
  let contato = if p != none { (p.contato, p.endereco).filter(x => not vazio(x)) } else { () }
  let lado = if ao-lado != none { ao-lado } else if contato.len() > 0 {
    // Na altura do nome de quem assina, dos dois jeitos.
    if digital { v(if a5 { 7mm } else { 10mm }); risca(fio-forte); v(2.8mm, weak: true) } else {
      v(if a5 { 12mm } else { 15mm })
      v(2.3mm)
    }
    set par(leading: 0.52em)
    text(size: miudo + 0.3pt, fill: cinza, contato.join(linebreak()))
  }
  if dela != none {
    if bobina { dela } else { grid(columns: (1.35fr, 1fr), column-gutter: 7mm, align: top, dela, lado) }
  }
  if mais.len() > 0 {
    grid(
      columns: if bobina { (1fr,) } else { (1.35fr, 1fr) },
      column-gutter: 7mm,
      row-gutter: 2mm,
      ..mais.map(m => linha-para-assinar(m.nome, m.papel))
    )
  }
}

// Tabelas: fio forte embaixo do cabeçalho, fio claro entre linhas, nada de lado.

#let coluna(t) = text(size: miudo, fill: cinza, t)
#let conta(x) = text(number-width: "tabular", x)
