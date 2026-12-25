//! A DPS, a declaração que a clínica manda para virar nota, e o pedido de cancelamento. Leiaute 1.02 do sistema nacional,
//! dos esquemas publicados em gov.br/nfse em 08/12/2026.
//!
//! O texto já sai na forma canônica, que é a que se assina: ver [`crate::assina`].

use std::fmt::Write as _;

use nucleo::{Erro, Resposta};
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};

use crate::reforma::Declara;

const ESPACO: &str = "http://www.sped.fazenda.gov.br/nfse";
const VERSAO: &str = "1.02";
const PROGRAMA: &str = "Silvea";

/// Quem recebe a nota. Mora na nota: se o cadastro mudar depois, o que foi declarado continua escrito.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tomador {
    pub nome: String,
    /// CPF ou CNPJ, só letras e números.
    pub documento: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub telefone: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endereco: Option<Endereco>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Endereco {
    pub ibge: String,
    pub cep: String,
    pub rua: String,
    pub numero: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub complemento: Option<String>,
    pub bairro: String,
}

/// O que o contador respondeu, mais o que a ficha da clínica diz.
pub struct Clinica {
    pub cnpj: String,
    pub ibge: String,
    /// Só quando a configuração manda levar.
    pub inscricao: Option<String>,
    pub simples: String,
    pub simples_apuracao: Option<i16>,
    pub regime_especial: i16,
    pub servico: String,
    pub servico_municipal: Option<String>,
    pub aliquota: Option<i32>,
    /// Federal, estadual e municipal, em centésimos de por cento.
    pub tributos: [i32; 3],
}

pub struct Nota<'a> {
    pub ambiente: i16,
    pub serie: i32,
    pub numero: i64,
    /// Na hora da clínica.
    pub agora: OffsetDateTime,
    pub competencia: Date,
    pub tomador: &'a Tomador,
    pub descricao: &'a str,
    pub valor: i64,
    /// A empresa que paga retém o ISS e recolhe no lugar da clínica.
    pub iss_retido: bool,
    /// O IBS e a CBS, quando já entram: ver [`crate::reforma`].
    pub declara: Option<&'a Declara>,
    /// A chave da nota que esta troca, o motivo pelo código e por escrito.
    pub troca: Option<(&'a str, &'a str, Option<&'a str>)>,
}

/// O governo aceita só as letras do Latim-1. Aspas e traços de editor de texto viram os do teclado; o resto cai.
#[must_use]
pub fn latim(t: &str) -> String {
    let mut s = String::with_capacity(t.len());
    for c in t.chars() {
        match c {
            '\u{2018}' | '\u{2019}' => s.push('\''),
            '\u{201c}' | '\u{201d}' => s.push('"'),
            '\u{2010}'..='\u{2015}' => s.push('-'),
            '\u{2026}' => s.push_str("..."),
            '\u{2022}' => s.push('-'),
            c if c.is_whitespace() || c.is_control() => s.push(' '),
            c if u32::from(c) <= 0xff => s.push(c),
            _ => {}
        }
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Etiquetas uma depois da outra, com o texto protegido.
#[derive(Default)]
struct Xml(String);

impl Xml {
    fn abre(&mut self, n: &str) -> &mut Self {
        let _ = write!(self.0, "<{n}>");
        self
    }
    fn fecha(&mut self, n: &str) -> &mut Self {
        let _ = write!(self.0, "</{n}>");
        self
    }
    fn poe(&mut self, n: &str, v: impl AsRef<str>) -> &mut Self {
        self.abre(n);
        for c in v.as_ref().chars() {
            match c {
                '&' => self.0.push_str("&amp;"),
                '<' => self.0.push_str("&lt;"),
                '>' => self.0.push_str("&gt;"),
                c => self.0.push(c),
            }
        }
        self.fecha(n)
    }
    /// Vazio não vai: etiqueta vazia o governo recusa.
    fn talvez(&mut self, n: &str, v: Option<&str>, limite: usize) -> &mut Self {
        let v = v.map(|v| corta(&latim(v), limite)).unwrap_or_default();
        if v.is_empty() { self } else { self.poe(n, v) }
    }
}

fn corta(t: &str, limite: usize) -> String {
    t.chars().take(limite).collect::<String>().trim_end().to_owned()
}

/// Centavos ou centésimos com duas casas: `48000` vira `480.00`.
fn duas_casas(v: i64) -> String {
    format!("{}.{:02}", v / 100, v % 100)
}

/// Dia e hora com o fuso, sem fração: `2026-12-21T10:20:00-03:00`.
fn momento(t: OffsetDateTime) -> String {
    let o = t.offset().whole_minutes();
    format!(
        "{}T{:02}:{:02}:{:02}{}{:02}:{:02}",
        dia(t.date()),
        t.hour(),
        t.minute(),
        t.second(),
        if o < 0 { '-' } else { '+' },
        o.abs() / 60,
        o.abs() % 60
    )
}

fn dia(d: Date) -> String {
    format!("{:04}-{:02}-{:02}", d.year(), u8::from(d.month()), d.day())
}

fn dono(cnpj: &str) -> Resposta<&str> {
    if cnpj.len() == 14 {
        Ok(cnpj)
    } else {
        Err(Erro::conflito("falta_cadastro", "Falta o CNPJ na ficha da clínica."))
    }
}

/// `DPS`, município, tipo de inscrição, CNPJ, série e número: 45 posições.
pub fn id(c: &Clinica, serie: i32, numero: i64) -> Resposta<String> {
    Ok(format!("DPS{}2{}{serie:05}{numero:015}", c.ibge, dono(&c.cnpj)?))
}

/// A alíquota do ISS, só quando o leiaute deixa. Com o ISS na guia do Simples, ela vai se quem paga retém, e nunca se não
/// retém (regras E0621, E0625, E0628 e E0631 do Anexo I). Retenção não cabe a MEI nem a regime especial (E0583 e E0588).
fn aliquota(c: &Clinica, retido: bool) -> Resposta<Option<i32>> {
    if c.simples == "mei" || c.regime_especial != 0 {
        return if retido {
            Err(Erro::conflito(
                "nao_retem",
                "MEI e regime especial não têm ISS retido. Tire a retenção da nota.",
            ))
        } else {
            Ok(None)
        };
    }
    if c.simples_apuracao != Some(1) {
        return Ok(c.aliquota);
    }
    match (retido, c.aliquota) {
        (false, _) => Ok(None),
        (true, Some(a)) if a >= 180 => Ok(Some(a)),
        (true, _) => Err(Erro::conflito(
            "falta_aliquota",
            "Para a empresa reter o ISS, a nota diz a alíquota, de 1,8% a 5%. Ela fica em Como a nota sai.",
        )),
    }
}

/// O corpo da DPS, canônico, e o `Id` dele. [`fecha`] põe a assinatura e a capa.
pub fn monta(c: &Clinica, n: &Nota<'_>) -> Resposta<(String, String)> {
    let id = id(c, n.serie, n.numero)?;
    let mut x = Xml::default();
    x.poe("tpAmb", n.ambiente.to_string())
        .poe("dhEmi", momento(n.agora))
        .poe("verAplic", PROGRAMA)
        .poe("serie", n.serie.to_string())
        .poe("nDPS", n.numero.to_string())
        .poe("dCompet", dia(n.competencia))
        // A clínica emite, nota comum.
        .poe("tpEmit", "1")
        .poe("finNFSe", "0")
        .poe("cLocEmi", &c.ibge);
    if let Some((chave, codigo, motivo)) = n.troca {
        x.abre("subst").poe("chSubstda", chave).poe("cMotivo", codigo).talvez("xMotivo", motivo, 255);
        x.fecha("subst");
    }
    // Nome e endereço de quem emite não vão: o governo já sabe, e recusa.
    x.abre("prest").poe("CNPJ", dono(&c.cnpj)?).talvez("IM", c.inscricao.as_deref(), 15);
    x.abre("regTrib").poe(
        "opSimpNac",
        match &*c.simples {
            "mei" => "2",
            "me_epp" => "3",
            _ => "1",
        },
    );
    if let Some(r) = c.simples_apuracao {
        x.poe("regApTribSN", r.to_string());
    }
    x.poe("regEspTrib", c.regime_especial.to_string()).fecha("regTrib").fecha("prest");
    let t = n.tomador;
    x.abre("toma").poe(if t.documento.len() == 14 { "CNPJ" } else { "CPF" }, &t.documento).talvez(
        "xNome",
        Some(&t.nome),
        300,
    );
    if let Some(e) = &t.endereco {
        x.abre("end").abre("endNac").poe("cMun", &e.ibge).poe("CEP", &e.cep).fecha("endNac");
        x.talvez("xLgr", Some(&e.rua), 255)
            .talvez("nro", Some(&e.numero), 60)
            .talvez("xCpl", e.complemento.as_deref(), 156)
            .talvez("xBairro", Some(&e.bairro), 60)
            .fecha("end");
    }
    x.talvez("fone", t.telefone.as_deref(), 20).talvez("email", t.email.as_deref(), 80).fecha("toma");
    x.poe("indDest", "0");
    x.abre("serv").abre("locPrest").poe("cLocPrestacao", &c.ibge).fecha("locPrest");
    x.abre("cServ").poe("cTribNac", &c.servico);
    if let Some(m) = &c.servico_municipal {
        x.poe("cTribMun", m);
    }
    if let Some(d) = n.declara {
        x.poe("cNBS", &d.nbs);
    }
    x.talvez("xDescServ", Some(n.descricao), 2000).fecha("cServ").fecha("serv");
    x.abre("valores").abre("vServPrest").poe("vServ", duas_casas(n.valor)).fecha("vServPrest");
    x.abre("trib").abre("tribMun").poe("tribISSQN", "1");
    x.poe("tpRetISSQN", if n.iss_retido { "2" } else { "1" });
    if let Some(a) = aliquota(c, n.iss_retido)? {
        x.poe("pAliq", duas_casas(a.into()));
    }
    x.fecha("tribMun").abre("totTrib");
    let [federal, estadual, municipal] = c.tributos.map(i64::from);
    match &*c.simples {
        "mei" => x.poe("indTotTrib", "0"),
        "me_epp" => x.poe("pTotTribSN", duas_casas(federal)),
        _ => x
            .abre("pTotTrib")
            .poe("pTotTribFed", duas_casas(federal))
            .poe("pTotTribEst", duas_casas(estadual))
            .poe("pTotTribMun", duas_casas(municipal))
            .fecha("pTotTrib"),
    };
    x.fecha("totTrib").fecha("trib").fecha("valores");
    // Só a classificação: quem calcula o IBS e a CBS é o governo, e devolve na nota.
    if let Some(d) = n.declara {
        x.abre("IBSCBS").poe("cIndOp", d.indicador).abre("valores").abre("trib");
        x.poe("CST", d.classe.get(..3).unwrap_or_default()).poe("cClassTrib", &d.classe);
        x.fecha("trib").fecha("valores").fecha("IBSCBS");
    }
    Ok((format!("<infDPS xmlns=\"{ESPACO}\" Id=\"{id}\">{}</infDPS>", x.0), id))
}

/// O pedido de cancelamento. O código: 1 erro na emissão, 2 serviço não prestado, 9 outros.
pub fn cancela(
    cnpj: &str,
    ambiente: i16,
    agora: OffsetDateTime,
    chave: &str,
    codigo: &str,
    motivo: &str,
) -> Resposta<(String, String)> {
    let id = format!("PRE{chave}101101");
    let mut x = Xml::default();
    x.poe("tpAmb", ambiente.to_string())
        .poe("verAplic", PROGRAMA)
        .poe("dhEvento", momento(agora))
        .poe("CNPJAutor", dono(cnpj)?)
        .poe("chNFSe", chave)
        .abre("e101101")
        .poe("xDesc", "Cancelamento de NFS-e")
        .poe("cMotivo", codigo)
        .talvez("xMotivo", Some(motivo), 255)
        .fecha("e101101");
    Ok((format!("<infPedReg xmlns=\"{ESPACO}\" Id=\"{id}\">{}</infPedReg>", x.0), id))
}

/// A capa: `DPS` ou `pedRegEvento`, com a assinatura ao lado do corpo quando há.
pub fn fecha(capa: &str, corpo: &str, assinatura: Option<&str>) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><{capa} xmlns=\"{ESPACO}\" versao=\"{VERSAO}\">{}{}</{capa}>",
        // A capa já diz o espaço de nomes. Na forma canônica do corpo sozinho ele volta a aparecer.
        corpo.replacen(&format!(" xmlns=\"{ESPACO}\""), "", 1),
        assinatura.unwrap_or_default()
    )
}

/// Tem a assinatura digital dentro. Sem ela, o governo recusa.
pub fn assinado(xml: &str) -> bool {
    xml.contains("<Signature ")
}

/// O corpo que se assina, de volta de um arquivo guardado sem assinatura, com o `Id` dele.
pub fn corpo_da_dps(xml: &str) -> Option<(String, String)> {
    let inicio = xml.find("<infDPS")?;
    let corpo = &xml[inicio..xml.find("</infDPS>")? + "</infDPS>".len()];
    let id = corpo.split_once(" Id=\"")?.1.split_once('"')?.0.to_owned();
    Some((corpo.replacen("<infDPS", &format!("<infDPS xmlns=\"{ESPACO}\""), 1), id))
}

#[cfg(test)]
mod testes {
    use time::macros::{date, datetime};

    use super::*;

    fn clinica(simples: &str) -> Clinica {
        Clinica {
            cnpj: "11222333000181".into(),
            ibge: "3550308".into(),
            inscricao: None,
            simples: simples.into(),
            simples_apuracao: (simples == "me_epp").then_some(1),
            regime_especial: 0,
            servico: "040303".into(),
            servico_municipal: None,
            aliquota: None,
            tributos: [1345, 0, 200],
        }
    }

    fn uma(c: &Clinica) -> (String, String) {
        let tomador = Tomador {
            nome: "Nair Coelho & Filhos".into(),
            documento: "11144477735".into(),
            ..Default::default()
        };
        let n = Nota {
            ambiente: 2,
            serie: 1,
            numero: 17,
            agora: datetime!(2026-12-21 10:20:05 -3),
            competencia: date!(2026 - 12 - 21),
            tomador: &tomador,
            descricao: "Consulta \u{201c}retorno\u{201d} \u{2013} 21/12",
            valor: 48_005,
            iss_retido: false,
            declara: None,
            troca: None,
        };
        monta(c, &n).unwrap()
    }

    #[test]
    fn diz_o_que_a_norma_pede() {
        let (x, id) = uma(&clinica("nao"));
        assert_eq!(id, "DPS355030821122233300018100001000000000000017");
        assert_eq!(id.len(), 45);
        for tem in [
            "<dhEmi>2026-12-21T10:20:05-03:00</dhEmi>",
            "<xNome>Nair Coelho &amp; Filhos</xNome>",
            "<xDescServ>Consulta \"retorno\" - 21/12</xDescServ>",
            "<vServ>480.05</vServ>",
            "<pTotTribFed>13.45</pTotTribFed>",
        ] {
            assert!(x.contains(tem), "{tem}\n{x}");
        }
        // No Simples a soma vai num campo só; o MEI não diz nada.
        assert!(uma(&clinica("me_epp")).0.contains("<regApTribSN>1</regApTribSN>"));
        assert!(uma(&clinica("me_epp")).0.contains("<pTotTribSN>13.45</pTotTribSN>"));
        assert!(uma(&clinica("mei")).0.contains("<indTotTrib>0</indTotTrib>"));
    }

    #[test]
    fn iss_retido_so_leva_aliquota_quando_o_leiaute_deixa() {
        let so = |simples: &str, ap: Option<i16>, al: Option<i32>, retido: bool| {
            let c = Clinica { simples_apuracao: ap, aliquota: al, ..clinica(simples) };
            aliquota(&c, retido)
        };
        // Guia única: a alíquota só vai quando a empresa retém, e nunca abaixo de 1,8%.
        assert_eq!(so("me_epp", Some(1), Some(200), false).unwrap(), None);
        assert_eq!(so("me_epp", Some(1), Some(200), true).unwrap(), Some(200));
        assert!(so("me_epp", Some(1), Some(179), true).is_err());
        assert!(so("me_epp", Some(1), None, true).is_err());
        // Fora dela, é o contador quem diz se a cidade pede.
        assert_eq!(so("nao", None, None, true).unwrap(), None);
        assert_eq!(so("me_epp", Some(2), Some(300), false).unwrap(), Some(300));
        assert!(so("mei", None, None, true).is_err());
    }

    #[test]
    fn ibs_e_cbs_vao_depois_dos_valores() {
        let c = clinica("nao");
        let tomador =
            Tomador { nome: "Nair Coelho".into(), documento: "11144477735".into(), ..Default::default() };
        let d = crate::reforma::declara(
            ("nao", false),
            "040303",
            Some(("123012100", "200029")),
            date!(2026 - 12 - 21),
            "clinica",
        )
        .unwrap();
        let n = Nota {
            ambiente: 2,
            serie: 1,
            numero: 1,
            agora: datetime!(2026-12-21 10:20:05 -3),
            competencia: date!(2026 - 12 - 21),
            tomador: &tomador,
            descricao: "Consulta",
            valor: 48_000,
            iss_retido: false,
            declara: d.as_ref(),
            troca: None,
        };
        let x = monta(&c, &n).unwrap().0;
        assert!(x.contains("<cNBS>123012100</cNBS><xDescServ>"), "{x}");
        assert!(
            x.ends_with(
                "</valores><IBSCBS><cIndOp>030101</cIndOp><valores><trib><CST>200</CST><cClassTrib>200029</cClassTrib>\
                 </trib></valores></IBSCBS></infDPS>"
            ),
            "{x}"
        );
        assert!(!uma(&c).0.contains("IBSCBS"));
    }

    #[test]
    fn letra_de_fora_do_latim_nao_vai() {
        assert_eq!(latim("  Ação\n\t\u{2014} ok\u{2026} \u{1f600}ß "), "Ação - ok... ß");
        assert_eq!(duas_casas(7), "0.07");
    }
}
