//! O que o Typst enxerga: fontes e modelos daqui, e os dados de um papel. Nem disco, nem rede, nem relógio.

use std::sync::OnceLock;

use qrcodegen::{QrCode, QrCodeEcc};
use serde_json::json;
use typst::{
    Library, LibraryExt, World, WorldExt,
    diag::{FileError, FileResult, SourceDiagnostic},
    foundations::{Bytes, Datetime, Duration, Smart},
    syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot},
    text::{Font, FontBook},
    utils::LazyHash,
};
use typst_layout::PagedDocument;
use typst_pdf::{PdfOptions, PdfStandard, PdfStandards, Timestamp};

use crate::{Erro, Folha, MAIOR, Peca, limpeza};

pub const FONTES: [&[u8]; 4] = [
    include_bytes!("../fontes/onest.ttf"),
    include_bytes!("../fontes/noto-sans.ttf"),
    include_bytes!("../fontes/noto-math.ttf"),
    include_bytes!("../fontes/noto-simbolos.ttf"),
];

/// A gota com o canal em S, igual à da tela (`web/src/pecas/Gota.svelte`). Única cor do papel.
const GOTA: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="3 6.4 40 40"><g transform="rotate(42 24 26)"><path d="M24 2C24 2 41 17.5 41 29.5A17 17 0 0 1 7 29.5C7 17.5 24 2 24 2Z" fill="#F9B52B"/><path d="M24 0C24 11 14.5 14 16 22.5S31 29 31.5 37C31.8 41.5 28 45 25 48" fill="none" stroke="#fff" stroke-width="4.4"/></g></svg>"##;

const MODELOS: [(&str, &str); 9] = [
    ("papel.typ", include_str!("../modelos/papel.typ")),
    ("base.typ", include_str!("../modelos/base.typ")),
    ("clinico.typ", include_str!("../modelos/clinico.typ")),
    ("recepcao.typ", include_str!("../modelos/recepcao.typ")),
    ("dinheiro.typ", include_str!("../modelos/dinheiro.typ")),
    ("relatorio.typ", include_str!("../modelos/relatorio.typ")),
    ("etiqueta.typ", include_str!("../modelos/etiqueta.typ")),
    ("anestesia.typ", include_str!("../modelos/anestesia.typ")),
    ("guia.typ", include_str!("../modelos/guia.typ")),
];

struct Casa {
    biblioteca: LazyHash<Library>,
    livro: LazyHash<FontBook>,
    fontes: Vec<Font>,
    modelos: Vec<Source>,
    dados: FileId,
    gota: (FileId, Bytes),
    qr: FileId,
}

/// Os nomes são fixos: o Typst guarda cada nome de arquivo para sempre.
fn arquivo(nome: &str) -> Result<FileId, Erro> {
    let v = VirtualPath::new(nome).map_err(|e| Erro::Modelo(format!("{nome}: {e:?}")))?;
    Ok(RootedPath::new(VirtualRoot::Project, v).intern())
}

fn monta() -> Result<Casa, Erro> {
    let fontes: Vec<Font> = FONTES.iter().flat_map(|f| Font::iter(Bytes::new(*f))).collect();
    let modelos = MODELOS
        .iter()
        .map(|(nome, texto)| Ok(Source::new(arquivo(nome)?, (*texto).to_owned())))
        .collect::<Result<_, Erro>>()?;
    Ok(Casa {
        biblioteca: LazyHash::new(Library::default()),
        livro: LazyHash::new(FontBook::from_fonts(&fontes)),
        fontes,
        modelos,
        dados: arquivo("dados.json")?,
        gota: (arquivo("gota.svg")?, Bytes::new(GOTA)),
        qr: arquivo("qr.svg")?,
    })
}

fn casa() -> Result<&'static Casa, Erro> {
    static CASA: OnceLock<Result<Casa, Erro>> = OnceLock::new();
    CASA.get_or_init(monta).as_ref().map_err(|e| Erro::Modelo(e.to_string()))
}

struct Mesa {
    casa: &'static Casa,
    dados: Bytes,
    qr: Option<Bytes>,
}

impl World for Mesa {
    fn library(&self) -> &LazyHash<Library> {
        &self.casa.biblioteca
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &self.casa.livro
    }

    fn main(&self) -> FileId {
        self.casa.modelos.first().map_or(self.casa.dados, Source::id)
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        self.casa.modelos.iter().find(|m| m.id() == id).cloned().ok_or(FileError::AccessDenied)
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        let achado = if id == self.casa.dados {
            Some(&self.dados)
        } else if id == self.casa.gota.0 {
            Some(&self.casa.gota.1)
        } else if id == self.casa.qr {
            self.qr.as_ref()
        } else {
            None
        };
        achado.cloned().ok_or(FileError::AccessDenied)
    }

    fn font(&self, i: usize) -> Option<Font> {
        self.casa.fontes.get(i).cloned()
    }

    fn today(&self, _: Option<Duration>) -> Option<Datetime> {
        None
    }
}

fn desenha_qr(texto: &str) -> Result<Vec<u8>, Erro> {
    let qr = QrCode::encode_text(texto, QrCodeEcc::Medium).map_err(|_| Erro::Grande)?;
    let n = qr.size();
    let mut d = String::new();
    for y in 0..n {
        for x in 0..n {
            if qr.get_module(x, y) {
                d.push_str(&format!("M{x} {y}h1v1h-1z"));
            }
        }
    }
    Ok(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {n} {n}\" shape-rendering=\"crispEdges\"><path d=\"{d}\"/></svg>"
    )
    .into_bytes())
}

fn titulo(p: &Peca) -> String {
    match p {
        Peca::Receita(r) if r.receita == crate::TipoReceita::ControleEspecial => {
            "Receita de Controle Especial".into()
        }
        Peca::Receita(r) if r.receita == crate::TipoReceita::Cuidado => "Prescrição".into(),
        Peca::Receita(_) => "Receita".into(),
        Peca::Atestado(_) => "Atestado".into(),
        Peca::Laudo(l) => l.titulo.clone(),
        Peca::PedidoExame(_) => "Pedido de exame".into(),
        Peca::Encaminhamento(_) => "Encaminhamento".into(),
        Peca::Orientacoes(o) => o.titulo.clone(),
        Peca::Texto(t) => t.titulo.clone(),
        Peca::Infusao(_) => "Prescrição de execução interna".into(),
        Peca::Comprovante(_) => "Comprovante de agendamento".into(),
        Peca::AgendaDia(_) => "Agenda do dia".into(),
        Peca::AgendaSemana(_) => "Agenda da semana".into(),
        Peca::FichaPaciente(_) => "Ficha do paciente".into(),
        Peca::FichaAtendimento(_) => "Ficha de atendimento".into(),
        Peca::Recibo(_) => "Recibo".into(),
        Peca::ReciboAnual(r) => format!("Recibo anual {}", r.ano),
        Peca::Orcamento(_) => "Orçamento".into(),
        Peca::Repasse(_) => "Demonstrativo de repasse".into(),
        Peca::Estorno(_) => "Comprovante de estorno".into(),
        Peca::Relatorio(r) => r.titulo.clone(),
        Peca::Etiquetas(_) => "Etiquetas".into(),
        Peca::Anestesia(_) => "Ficha anestésica".into(),
        Peca::Guias(g) => match &g.guias[..] {
            [uma] => uma.titulo.clone(),
            _ => "Guias do convênio".into(),
        },
    }
}

/// Peça de lista e relatório não é documento para guardar por décadas: sai sem o peso do formato de arquivo.
fn para_guardar(p: &Peca) -> bool {
    !matches!(
        p,
        Peca::AgendaDia(_) | Peca::AgendaSemana(_) | Peca::Relatorio(_) | Peca::Etiquetas(_) | Peca::Guias(_)
    )
}

/// Só a mensagem do modelo: ela fala do nosso código, não do que a pessoa escreveu.
fn erro_do_modelo(mesa: &Mesa, e: &[SourceDiagnostic]) -> Erro {
    let onde = |d: &SourceDiagnostic| {
        let m = mesa.casa.modelos.iter().find(|m| Some(m.id()) == d.span.id())?;
        let linha = m.lines().byte_to_line(mesa.range(d.span)?.start)? + 1;
        Some(format!("{}:{linha} {}", m.id().get().vpath().get_without_slash(), d.message))
    };
    Erro::Modelo(
        e.iter().map(|d| onde(d).unwrap_or_else(|| d.message.to_string())).collect::<Vec<_>>().join("; "),
    )
}

fn poe_na_mesa(f: &Folha) -> Result<Mesa, Erro> {
    let casa = casa()?;
    let em = f.emitido_em;
    let mut dados = json!({
        "timbre": f.timbre,
        "formato": f.formato,
        "marca": f.marca,
        "aviso": f.aviso,
        "conferencia": f.conferencia,
        "emitido": { "data": crate::escrita::em_data(em.date()), "hora": crate::escrita::em_hora(em.time()),
                     "extenso": crate::escrita::por_extenso(em.date()) },
        "titulo": titulo(&f.peca),
        "peca": f.peca,
    });
    limpeza::arruma(&mut dados)?;
    if let Some(c) = &f.conferencia {
        // Depois da arrumação, para o endereço não ganhar lugar de quebra: quem copia tem de copiar certo.
        dados["conferencia"]["endereco"] = c.endereco.trim_start_matches("https://").into();
    }
    if let Peca::Etiquetas(e) = &f.peca {
        // Também depois da arrumação: o desenho é nosso, e cada etiqueta tem o seu.
        for (i, x) in e.itens.iter().enumerate() {
            let svg = desenha_qr(&x.endereco)?;
            dados["peca"]["itens"][i]["qr"] = String::from_utf8_lossy(&svg).into();
        }
    }
    let dados = dados.to_string();
    if dados.len() > MAIOR {
        return Err(Erro::Grande);
    }
    Ok(Mesa {
        casa,
        dados: Bytes::from_string(dados),
        qr: f.conferencia.as_ref().map(|c| desenha_qr(&c.endereco)).transpose()?.map(Bytes::new),
    })
}

fn compoe(mesa: &Mesa) -> Result<PagedDocument, Erro> {
    typst::compile::<PagedDocument>(mesa).output.map_err(|e| erro_do_modelo(mesa, &e))
}

pub fn desenha(f: &Folha) -> Result<Vec<u8>, Erro> {
    let em = f.emitido_em;
    let mesa = poe_na_mesa(f)?;
    let doc = compoe(&mesa)?;
    let normas: &[PdfStandard] =
        if para_guardar(&f.peca) { &[PdfStandard::A_2a, PdfStandard::Ua_1] } else { &[PdfStandard::Ua_1] };
    let quando =
        Datetime::from_ymd_hms(em.year(), em.month().into(), em.day(), em.hour(), em.minute(), em.second());
    let opcoes = PdfOptions {
        ident: f.conferencia.as_ref().map_or(Smart::Auto, |c| Smart::Custom(c.endereco.clone())),
        creator: Smart::Custom(Some("Silvea".into())),
        timestamp: quando.and_then(|q| Timestamp::new_local(q, em.offset().whole_minutes().into())),
        standards: PdfStandards::new(normas).map_err(|e| Erro::Modelo(format!("{e:?}")))?,
        ..PdfOptions::default()
    };
    typst_pdf::pdf(&doc, &opcoes).map_err(|e| erro_do_modelo(&mesa, &e))
}

#[cfg(test)]
mod testes {
    use typst::layout::{Frame, FrameItem};

    use super::*;
    use crate::{Assinatura, ItemReceita, Receita, exemplos};

    /// Junta o texto e confere que nada passa da borda direita nem do pé da folha.
    fn junta(f: &Frame, (x, y): (f64, f64), (largura, altura): (f64, f64), t: &mut String) {
        for (onde, i) in f.items() {
            let (x, y) = (x + onde.x.to_mm(), y + onde.y.to_mm());
            match i {
                FrameItem::Group(g) => junta(&g.frame, (x, y), (largura, altura), t),
                FrameItem::Text(l) => {
                    let fim = x + l.width().to_mm();
                    // A marca atravessada é girada, e a conta aqui não gira.
                    assert!(
                        &l.text == "RASCUNHO" || fim < largura - 3.0 && y < altura - 3.0,
                        "saiu da folha: {} {fim} {y}",
                        l.text
                    );
                    t.push_str(&l.text);
                }
                _ => {}
            }
        }
    }

    /// O que está escrito em cada página, sem espaço nenhum: a quebra de linha come os espaços.
    fn paginas(f: &Folha) -> Vec<String> {
        let doc = compoe(&poe_na_mesa(f).unwrap()).unwrap();
        doc.pages()
            .iter()
            .map(|p| {
                let mut t = String::new();
                let s = p.frame.size();
                junta(&p.frame, (0.0, 0.0), (s.x.to_mm(), s.y.to_mm()), &mut t);
                t.chars().filter(|c| !c.is_whitespace() && *c != '\u{200b}').collect()
            })
            .collect()
    }

    fn sem_espaco(t: &str) -> String {
        t.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn receita(muda: impl FnOnce(&mut Receita)) -> Folha {
        let mut f = exemplos::receita();
        if let Peca::Receita(r) = &mut f.peca {
            muda(r);
        }
        f
    }

    fn item(n: usize, instrucao: String) -> ItemReceita {
        ItemReceita {
            nome: format!("Remédio{n}"), quantidade: Some("1 caixa".into()), instrucao, nota: None
        }
    }

    #[test]
    fn todas_as_pecas_saem_marcadas_e_com_as_paginas_certas() {
        for (nome, f) in exemplos::todas() {
            let pdf = desenha(&f).unwrap_or_else(|e| panic!("{nome}: {e}"));
            assert!(pdf.starts_with(b"%PDF-1.") && pdf.windows(12).any(|j| j == b"/StructTreeR"), "{nome}");
            let paginas = paginas(&f).len();
            let esperado = match nome {
                "receita-antimicrobiano" | "receita-controle-especial" => 2,
                "relatorio-deitado" => 3,
                _ => 1,
            };
            assert_eq!(paginas, esperado, "{nome}");
        }
    }

    #[test]
    fn guia_sai_uma_por_folha_com_a_soma_na_frente() {
        let p = paginas(&exemplos::guias());
        assert_eq!(p.len(), 3, "cada guia cabe na sua folha");
        assert!(p[0].contains("2guias,R$\u{a0}420,00") || p[0].contains("2guias,R$420,00"), "{}", p[0]);
        assert!(p[1].contains("GUIADECONSULTA") && p[1].contains("nãoéaguiaeletrônica"), "{}", p[1]);
        assert!(p[2].contains("GUIADESERVIÇO,SP/SADT"), "{}", p[2]);
        assert!(desenha(&exemplos::guias()).unwrap().starts_with(b"%PDF-1."));
    }

    #[test]
    fn recibo_sem_cpf_nao_leva_virgula_solta() {
        let mut f = exemplos::recibo();
        assert!(paginas(&f)[0].contains("NairCoelho,CPF111.444.777-35,aquantia"), "{:?}", paginas(&f));
        if let Peca::Recibo(r) = &mut f.peca {
            r.cpf = None;
        }
        assert!(paginas(&f)[0].contains("RecebemosdeNairCoelhoaquantiaacima"), "{:?}", paginas(&f));
    }

    /// Quem trabalha sem CNPJ: recibo, recibo anual e estorno dizem quem recebeu, com CPF e registro, nos dois tamanhos.
    #[test]
    fn sem_cnpj_o_papel_do_dinheiro_diz_quem_recebeu() {
        let quem = || {
            let registro = Some("CRM 123456 SP".into());
            crate::Recebedor {
                nome: "Marina Falcão".into(),
                cpf: Some("52998224725".into()),
                registro,
                valor: None,
            }
        };
        for mut f in
            [exemplos::recibo(), exemplos::recibo_bobina(), exemplos::recibo_anual(), exemplos::estorno()]
        {
            f.timbre.cnpj = None;
            assert!(!paginas(&f).concat().contains("529.982.247-25,CRM"), "{:?}", f.formato);
            match &mut f.peca {
                Peca::Recibo(r) => r.recebedores = vec![quem()],
                Peca::ReciboAnual(r) => r.partes[0].recebedor = Some(quem()),
                Peca::Estorno(e) => e.recebedores = vec![quem()],
                _ => panic!("não é recibo"),
            }
            let p = paginas(&f);
            assert_eq!(p.len(), 1, "{:?}", f.formato);
            assert!(p[0].contains("MarinaFalcãoCPF529.982.247-25,CRM123456SP"), "{p:?}");
        }
    }

    /// No mesmo ano, parte no CPF e parte no CNPJ: cada uma com o documento, o total e a declaração dela.
    #[test]
    fn o_ano_se_divide_por_quem_recebeu() {
        let mut f = exemplos::recibo_anual();
        f.timbre.cnpj = None;
        let Peca::ReciboAnual(r) = &mut f.peca else { panic!("não é o anual") };
        let mut no_cpf = r.partes[0].clone();
        let depois = no_cpf.pagamentos.split_off(2);
        no_cpf.total = no_cpf.pagamentos.iter().map(|p| p.valor).sum();
        no_cpf.cnpj = None;
        no_cpf.recebedor = Some(crate::Recebedor {
            nome: "Marina Falcão".into(),
            cpf: Some("52998224725".into()),
            registro: Some("CRM 123456 SP".into()),
            valor: None,
        });
        r.partes[0].total = depois.iter().map(|p| p.valor).sum();
        r.partes[0].pagamentos = depois;
        r.partes.insert(0, no_cpf);
        let p = paginas(&f).concat();
        for tem in [
            "Parte1de2",
            "RecebidonoCPF,R$630,00",
            "MarinaFalcão,CPF529.982.247-25,CRM123456SP",
            "Parte2de2",
            "RecebidonoCNPJ,R$941,00",
            "CNPJ12.345.678/0001-95",
        ] {
            assert!(p.contains(tem), "falta {tem}: {p}");
        }
    }

    /// O modelo da pessoa pode terminar com o nome e o registro dela. A assinatura já escreve os dois.
    #[test]
    fn nome_de_quem_assina_sai_uma_vez_so() {
        let conta = |fim: &str, secao: bool| {
            let mut f = exemplos::termo();
            let Peca::Texto(t) = &mut f.peca else { panic!("não é texto") };
            t.assinam = vec![];
            t.texto = "Declaro que Nair Coelho faz acompanhamento.".into();
            t.secoes.truncate(usize::from(secao));
            let onde = if secao { &mut t.secoes[0].texto } else { &mut t.texto };
            onde.push_str(fim);
            let p = exemplos::profissional();
            (paginas(&f).concat().matches(&sem_espaco(&p.nome)).count(), p)
        };
        let p = conta("", false).1;
        let dele = format!("\n\n{}, {}", p.nome, p.conselho.unwrap());
        for secao in [false, true] {
            assert_eq!(conta(&dele, secao).0, conta("", secao).0, "seção: {secao}");
            // Citada no meio da frase, continua no texto.
            let citada = format!("\nQuem atende é {}.", p.nome);
            assert_eq!(conta(&citada, secao).0, conta("", secao).0 + 1, "seção: {secao}");
        }
    }

    #[test]
    fn texto_de_pessoa_nunca_vira_codigo() {
        let mau = "#let x = 1 #panic(\"oi\") $x^2$ @fulano <capa> \\ \\u{41} *a* _b_ `c` // d /* e */ = f \"g\" 'h' [i] {j} ~ -- ... https://x.exemplo ${k} </script>";
        let f = receita(|r| {
            r.paciente.nome = mau.into();
            r.profissional.nome = mau.into();
            r.itens = vec![item(1, mau.into())];
            r.orientacao = Some(mau.into());
        });
        let t = paginas(&f).concat();
        assert_eq!(t.matches(&sem_espaco(mau)).count(), 4, "{t}");
    }

    #[test]
    fn texto_comprido_sai_inteiro_e_dentro_da_folha() {
        let longo = "Tome com água. ".repeat(340);
        let colado = "ø".repeat(900);
        let nome = "Maria Aparecida das Graças de Albuquerque Figueiredo e Vasconcelos ".repeat(3);
        let f = receita(|r| {
            r.paciente.nome.clone_from(&nome);
            r.itens = vec![item(1, longo.clone()), item(2, colado.clone())];
            r.orientacao = Some(longo.clone());
        });
        let t = paginas(&f).concat();
        // Palavra por palavra: a virada de página pode cair no meio da frase.
        assert_eq!((t.matches("Tome").count(), t.matches("água.").count()), (680, 680));
        assert_eq!(t.matches('ø').count(), 900);
        assert!(t.contains(&sem_espaco(&nome)));
    }

    #[test]
    fn item_nao_parte_e_assinatura_nao_fica_sozinha() {
        // De um a quarenta itens, a virada de página cai em todos os lugares possíveis.
        for n in 1..40 {
            let f = receita(|r| {
                r.itens = (1..=n)
                    .map(|i| item(i, format!("Começo{i} do item, {} fim{i}.", "tome assim ".repeat(14))))
                    .collect();
                r.orientacao = None;
            });
            let p = paginas(&f);
            for i in 1..=n {
                let inteiro =
                    p.iter().any(|t| t.contains(&format!("Começo{i}do")) && t.contains(&format!("fim{i}.")));
                assert!(inteiro, "item {i} de {n} partiu");
            }
            let ultima = p.last().unwrap();
            assert!(
                ultima.contains("Assinadodigitalmente") && ultima.contains(&format!("fim{n}.")),
                "{n} itens"
            );
        }
    }

    #[test]
    fn assinatura_leva_junto_o_fim_de_um_texto_comprido() {
        for n in (10..420).step_by(23) {
            let mut f = exemplos::relatorio_medico();
            if let Peca::Laudo(l) = &mut f.peca {
                l.secoes.truncate(1);
                l.secoes[0].texto = format!("{} acabou.", "palavra ".repeat(n * 3));
            }
            let p = paginas(&f);
            let ultima = p.last().unwrap();
            assert!(ultima.contains("palavraacabou.") && ultima.contains("Assinado"), "{n}");
            assert_eq!(p.concat().matches("palavra").count(), n * 3);
        }
    }

    #[test]
    fn etiqueta_leva_tudo_o_que_o_rotulo_pede() {
        let rolo = paginas(&exemplos::etiquetas());
        assert_eq!(rolo.len(), 24);
        for (i, t) in rolo.iter().enumerate() {
            assert!(t.contains(&format!("214-{:02}", i + 1)), "{t}");
            for x in ["21/12/2026", "20/01/2027", "Vapor134°C", "PaulaReis"] {
                assert!(t.contains(x), "{x} em {t}");
            }
        }
        let a4 = paginas(&Folha { formato: crate::Formato::A4, ..exemplos::etiquetas() });
        assert_eq!(a4.len(), 2);
        assert!(desenha(&exemplos::etiquetas()).unwrap().starts_with(b"%PDF-1."));
    }

    #[test]
    fn rascunho_nunca_diz_que_esta_assinado() {
        let mut f = exemplos::receita();
        assert!(paginas(&f).concat().contains("Assinadodigitalmente"));
        f.marca = Some("rascunho".into());
        assert!(!paginas(&f).concat().contains("Assinadodigitalmente"));
        f.marca = None;
        if let Peca::Receita(r) = &mut f.peca {
            r.assinatura = Assinatura::AMao;
        }
        assert!(!paginas(&f).concat().contains("Assinadodigitalmente"));
    }

    #[test]
    fn a_marca_e_a_do_silvea_e_a_clinica_vai_em_texto() {
        for (nome, f) in exemplos::todas() {
            let p = paginas(&f);
            assert!(p[0].contains("silvea") && p[0].contains("LumiarClínicaintegrada"), "{nome}");
            assert!(p[0].contains("CNPJ12.345.678/0001-95"), "{nome}");
        }
    }

    /// Fora a gota, tudo é tinta ou cinza: sai igual em qualquer impressora.
    #[test]
    fn nenhum_modelo_usa_cor() {
        for (nome, texto) in MODELOS {
            for (i, _) in texto.match_indices("rgb(\"#") {
                let c = &texto[i + 6..i + 12];
                let v: Vec<i32> =
                    (0..3).map(|k| i32::from_str_radix(&c[k * 2..k * 2 + 2], 16).unwrap()).collect();
                assert!(v.iter().max().unwrap() - v.iter().min().unwrap() <= 12, "{nome}: #{c}");
            }
        }
    }
}
