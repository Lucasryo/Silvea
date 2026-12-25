//! A lista de trabalho (Modality Worklist): o aparelho pergunta quem vem hoje e recebe os pacientes da agenda, já com o
//! número de acesso e o estudo nossos. É por eles que a imagem volta para a pessoa certa sem ninguém digitar.

use chrono::{DateTime, Local, NaiveDate, NaiveTime};
use dicom_core::header::HasLength;
use dicom_core::value::DataSetSequence;
use dicom_core::{DataElement, PrimitiveValue, Tag, VR};
use dicom_object::InMemDicomObject;
use dicom_object::mem::InMemElement;

use crate::nuvem::ItemLista;

const CHARSET: Tag = Tag(0x0008, 0x0005);
const ACESSO: Tag = Tag(0x0008, 0x0050);
const MODALIDADE: Tag = Tag(0x0008, 0x0060);
const NOME: Tag = Tag(0x0010, 0x0010);
const CODIGO: Tag = Tag(0x0010, 0x0020);
const NASCEU: Tag = Tag(0x0010, 0x0030);
const SEXO: Tag = Tag(0x0010, 0x0040);
const ESTUDO: Tag = Tag(0x0020, 0x000d);
const PEDIU: Tag = Tag(0x0032, 0x1032);
const PROCEDIMENTO: Tag = Tag(0x0032, 0x1060);
const PASSOS: Tag = Tag(0x0040, 0x0100);
const PEDIDO: Tag = Tag(0x0040, 0x1001);
const P_ESTACAO: Tag = Tag(0x0040, 0x0001);
const P_DIA: Tag = Tag(0x0040, 0x0002);
const P_HORA: Tag = Tag(0x0040, 0x0003);
const P_QUEM: Tag = Tag(0x0040, 0x0006);
const P_TEXTO: Tag = Tag(0x0040, 0x0007);
const P_ID: Tag = Tag(0x0040, 0x0009);
const P_NOTA: Tag = Tag(0x0040, 0x0400);

/// Nenhum aparelho mostra mais do que isto, e o erro de quem pergunta sem data não vira uma lista infinita.
const TETO: usize = 300;

/// Quem está perguntando, e de quando é a lista que temos.
#[derive(Debug, Clone, Default)]
pub struct Quem<'a> {
    pub ae: &'a str,
    pub modalidade: Option<&'a str>,
    /// A hora da lista, quando ela já não é de agora. Vai no campo de observação, se o aparelho pedir.
    pub lista_das: Option<DateTime<Local>>,
}

/// Letras que cabem no aparelho.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Letras {
    Utf8,
    Latinas,
}

impl Letras {
    /// Aparelho que diz falar UTF-8 recebe UTF-8. O que diz falar só latino, ou não diz nada, recebe ISO_IR 100: todo
    /// acento do português cabe ali, e é o que aparelho antigo sabe ler. UTF-8 num aparelho desses sai como "JosÃ©".
    fn do_aparelho(q: &InMemDicomObject) -> Self {
        if texto(q, CHARSET).contains("ISO_IR 192") { Self::Utf8 } else { Self::Latinas }
    }
    fn ajusta(self, t: &str) -> String {
        let latino = |c: char| if self == Self::Utf8 || c <= '\u{ff}' { c } else { sem_acento(c) };
        // Estes sinais separam partes do nome e valores no DICOM.
        t.chars().map(|c| if "^=\\".contains(c) || c.is_control() { ' ' } else { latino(c) }).collect()
    }
}

/// As respostas para uma pergunta. Volta só o que o aparelho pediu, como manda a norma.
pub fn responde(q: &InMemDicomObject, itens: &[ItemLista], quem: &Quem<'_>) -> Vec<InMemDicomObject> {
    let letras = Letras::do_aparelho(q);
    let passo = q.get(PASSOS).and_then(|e| e.items()).and_then(<[_]>::first).cloned();
    let passo = passo.unwrap_or_else(InMemDicomObject::new_empty);
    itens
        .iter()
        .filter(|i| serve(q, &passo, i, quem))
        .take(TETO)
        .map(|i| monta(q, &passo, i, quem, letras))
        .collect()
}

fn serve(q: &InMemDicomObject, passo: &InMemDicomObject, i: &ItemLista, quem: &Quem<'_>) -> bool {
    let hora = i.comeca_em.with_timezone(&Local);
    let quer = texto(passo, MODALIDADE);
    let quer = if quer.is_empty() || quer == "*" { quem.modalidade.unwrap_or_default() } else { &quer };
    let modalidade = i.modalidade.as_deref().unwrap_or_default();
    (quer.is_empty() || modalidade.is_empty() || mesma(quer, modalidade))
        && no_dia(&texto(passo, P_DIA), hora.date_naive())
        && na_hora(&texto(passo, P_HORA), hora.time())
        && parecido(&texto(q, NOME), &i.paciente.nome)
        && curinga(&texto(q, CODIGO), &i.paciente.codigo)
        && curinga(&texto(q, ACESSO), &i.acesso)
        && curinga(&texto(q, PEDIDO), &i.acesso)
        && curinga(&texto(q, ESTUDO), &i.estudo_uid)
}

fn monta(
    q: &InMemDicomObject,
    passo: &InMemDicomObject,
    i: &ItemLista,
    quem: &Quem<'_>,
    letras: Letras,
) -> InMemDicomObject {
    let hora = i.comeca_em.with_timezone(&Local);
    let t = |s: &str, ate: usize| corta(&letras.ajusta(s), ate);
    let quer = texto(passo, MODALIDADE);
    let modalidade =
        [quer.as_str(), i.modalidade.as_deref().unwrap_or_default(), quem.modalidade.unwrap_or_default()];
    let modalidade = modalidade.into_iter().find(|m| !m.is_empty() && *m != "*").unwrap_or("OT").to_owned();
    let nota = quem.lista_das.map(|h| format!("Lista das {}, sem internet desde entao", h.format("%H:%M")));

    // Nome, código, estudo e hora são obrigatórios para quem responde; os outros, só se tivermos.
    let do_passo: Vec<(Tag, VR, String)> = vec![
        (MODALIDADE, VR::CS, modalidade),
        (P_ESTACAO, VR::AE, quem.ae.to_owned()),
        (P_DIA, VR::DA, hora.format("%Y%m%d").to_string()),
        (P_HORA, VR::TM, hora.format("%H%M%S").to_string()),
        (P_QUEM, VR::PN, t(&i.profissional, 64)),
        (P_TEXTO, VR::LO, t(&i.descricao, 64)),
        (P_ID, VR::SH, t(&i.acesso, 16)),
        (P_NOTA, VR::LT, nota.unwrap_or_default()),
    ];
    // O nome vai inteiro na ordem em que a pessoa fala, sem partir em sobrenome e nome: "da Silva Santos" partido
    // errado no visor é jeito de examinar a pessoa errada.
    let da_pessoa: Vec<(Tag, VR, String)> = vec![
        (ACESSO, VR::SH, t(&i.acesso, 16)),
        (NOME, VR::PN, t(&i.paciente.nome, 64)),
        (CODIGO, VR::LO, t(&i.paciente.codigo, 64)),
        (NASCEU, VR::DA, i.paciente.nascimento.map(|d| d.format("%Y%m%d").to_string()).unwrap_or_default()),
        (SEXO, VR::CS, i.paciente.sexo.clone().unwrap_or_default()),
        (ESTUDO, VR::UI, i.estudo_uid.clone()),
        (PEDIU, VR::PN, t(&i.profissional, 64)),
        (PROCEDIMENTO, VR::LO, t(&i.descricao, 64)),
        (PEDIDO, VR::SH, t(&i.acesso, 16)),
    ];

    let mut r = preenche(q, da_pessoa);
    // Passo pedido vazio quer dizer "tudo o que houver".
    if q.get(PASSOS).is_some() || q.iter().next().is_none() {
        let p = preenche(passo, do_passo);
        r.put(DataElement::new(PASSOS, VR::SQ, DataSetSequence::from(vec![p])));
    }
    let charset = if letras == Letras::Utf8 { "ISO_IR 192" } else { "ISO_IR 100" };
    r.put(DataElement::new(CHARSET, VR::CS, PrimitiveValue::from(charset)));
    r
}

/// Cada campo pedido volta: com valor, se sabemos, ou vazio. Pergunta sem campo nenhum recebe todos.
fn preenche(pedido: &InMemDicomObject, sabemos: Vec<(Tag, VR, String)>) -> InMemDicomObject {
    let tudo = pedido.iter().next().is_none();
    let mut r = InMemDicomObject::new_empty();
    for e in pedido.iter() {
        let tag = e.header().tag;
        if tag == CHARSET || tag == PASSOS || tag.element() == 0 {
            continue;
        }
        r.put(vazio(tag, e.vr()));
    }
    for (tag, vr, valor) in sabemos {
        if (tudo || pedido.get(tag).is_some()) && !valor.is_empty() {
            r.put(DataElement::new(tag, vr, PrimitiveValue::from(valor)));
        }
    }
    r
}

fn vazio(tag: Tag, vr: VR) -> InMemElement {
    if vr == VR::SQ {
        return DataElement::new(tag, vr, DataSetSequence::empty());
    }
    DataElement::new(tag, vr, PrimitiveValue::Empty)
}

fn texto(o: &InMemDicomObject, tag: Tag) -> String {
    let e = o.get(tag).filter(|e| !e.header().is_empty());
    e.and_then(|e| e.to_str().ok()).map(|t| t.trim_matches(['\0', ' ']).to_owned()).unwrap_or_default()
}

fn corta(t: &str, ate: usize) -> String {
    let t = t.trim();
    if t.chars().count() <= ate {
        return t.to_owned();
    }
    let curto: String = t.chars().take(ate).collect();
    // Nome comprido perde a última palavra inteira, nunca meia.
    curto.rsplit_once(' ').map_or(curto.clone(), |(a, _)| a.to_owned())
}

/// Raio-x digital tem três nomes na norma, e o aparelho usa o dele.
fn mesma(a: &str, b: &str) -> bool {
    let familia = |m: &str| match m {
        "CR" | "DX" | "RG" => "raio-x".to_owned(),
        "IO" | "PX" => "dente".to_owned(),
        _ => m.to_uppercase(),
    };
    familia(a) == familia(b)
}

fn no_dia(quer: &str, dia: NaiveDate) -> bool {
    dentro(quer, &dia.format("%Y%m%d").to_string(), |t| t.replace(['.', ':'], ""))
}

fn na_hora(quer: &str, hora: NaiveTime) -> bool {
    // Hora solta não filtra: o aparelho manda "agora", e ninguém é atendido no segundo exato.
    if !quer.contains('-') {
        return true;
    }
    dentro(quer, &hora.format("%H%M%S").to_string(), |t| t.replace(':', "").chars().take(6).collect())
}

/// `a-b`, `a-`, `-b` ou `a`. Vazio serve a todos. Parte incompleta (`08`) compara só o que tem.
fn dentro(quer: &str, valor: &str, limpa: impl Fn(&str) -> String) -> bool {
    if quer.is_empty() || quer == "*" {
        return true;
    }
    let (de, ate) = quer.split_once('-').map_or((quer, quer), |(a, b)| (a, b));
    let (de, ate) = (limpa(de.trim()), limpa(ate.trim()));
    let ate_onde = |t: &str| valor.get(..t.len()).unwrap_or(valor).to_owned();
    (de.is_empty() || ate_onde(&de) >= de) && (ate.is_empty() || ate_onde(&ate) <= ate)
}

/// `*` e `?` da norma.
fn curinga(quer: &str, valor: &str) -> bool {
    if quer.is_empty() {
        return true;
    }
    fn anda(q: &[u8], v: &[u8]) -> bool {
        match (q.split_first(), v.split_first()) {
            (None, None) => true,
            (Some((b'*', resto)), _) => anda(resto, v) || v.split_first().is_some_and(|(_, v)| anda(q, v)),
            (Some((b'?', q)), Some((_, v))) => anda(q, v),
            (Some((a, q)), Some((b, v))) if a.eq_ignore_ascii_case(b) => anda(q, v),
            _ => false,
        }
    }
    // Mais de três curingas não é pergunta de aparelho, e custaria caro responder.
    quer.matches('*').count() <= 3 && anda(quer.as_bytes(), valor.as_bytes())
}

/// Procura pelo nome como gente procura: cada pedaço em qualquer lugar, sem acento e sem maiúscula. O técnico digita
/// "coelho" ou "COELHO^NAIR", e a Silvea escreve "Nair Coelho".
fn parecido(quer: &str, nome: &str) -> bool {
    let chao = |t: &str| t.chars().map(sem_acento).collect::<String>().to_lowercase();
    let nome = chao(nome);
    chao(quer).split(['^', ' ', '*', '?', '=']).all(|p| nome.contains(p))
}

fn sem_acento(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' | 'ā' => 'a',
        'Á' | 'À' | 'Â' | 'Ã' | 'Ä' | 'Å' | 'Ā' => 'A',
        'é' | 'è' | 'ê' | 'ë' | 'ē' | 'ě' => 'e',
        'É' | 'È' | 'Ê' | 'Ë' | 'Ē' => 'E',
        'í' | 'ì' | 'î' | 'ï' | 'ī' => 'i',
        'Í' | 'Ì' | 'Î' | 'Ï' | 'Ī' => 'I',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ő' => 'o',
        'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' | 'Ø' | 'Ō' => 'O',
        'ú' | 'ù' | 'û' | 'ü' | 'ū' | 'ű' | 'ů' => 'u',
        'Ú' | 'Ù' | 'Û' | 'Ü' | 'Ū' => 'U',
        'ç' | 'ć' | 'č' => 'c',
        'Ç' | 'Ć' | 'Č' => 'C',
        'ñ' | 'ń' | 'ň' => 'n',
        'Ñ' | 'Ń' => 'N',
        'ł' => 'l',
        'Ł' => 'L',
        'š' | 'ś' | 'ş' | 'ș' => 's',
        'Š' | 'Ś' | 'Ş' | 'Ș' => 'S',
        'ž' | 'ź' | 'ż' => 'z',
        'Ž' | 'Ź' | 'Ż' => 'Z',
        'ř' => 'r',
        'ğ' => 'g',
        '’' | '‘' => '\'',
        '–' | '—' => '-',
        c if c <= '\u{ff}' => c,
        _ => '?',
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::nuvem::PacienteLista;
    use chrono::{TimeZone, Utc};

    fn item(nome: &str, hora: u32, modalidade: Option<&str>) -> ItemLista {
        let quando = Local.with_ymd_and_hms(2026, 12, 21, hora, 15, 0).unwrap();
        ItemLista {
            acesso: format!("A{hora}"),
            estudo_uid: format!("2.25.{hora}"),
            paciente: PacienteLista {
                codigo: "77".into(),
                nome: nome.into(),
                nascimento: NaiveDate::from_ymd_opt(1968, 3, 2),
                sexo: Some("F".into()),
            },
            comeca_em: quando.with_timezone(&Utc),
            modalidade: modalidade.map(Into::into),
            descricao: "Ultrassom de abdômen".into(),
            profissional: "Dra. Marina Falcão".into(),
        }
    }
    fn pergunta(passo: &[(Tag, VR, &str)], fora: &[(Tag, VR, &str)]) -> InMemDicomObject {
        let faz = |v: &[(Tag, VR, &str)]| {
            InMemDicomObject::from_element_iter(
                v.iter().map(|(t, vr, s)| DataElement::new(*t, *vr, PrimitiveValue::from(*s))),
            )
        };
        let mut q = faz(fora);
        q.put(DataElement::new(PASSOS, VR::SQ, DataSetSequence::from(vec![faz(passo)])));
        q
    }

    #[test]
    fn dia_modalidade_e_nome() {
        let itens = [
            item("Nair Coelho", 9, Some("US")),
            item("José da Conceição", 14, Some("DX")),
            item("Raul", 15, None),
        ];
        let quem = Quem { ae: "US1", ..Quem::default() };
        let conta = |q: &InMemDicomObject, quem: &Quem<'_>| responde(q, &itens, quem).len();
        let q = |m: &str, d: &str, h: &str| {
            pergunta(&[(MODALIDADE, VR::CS, m), (P_DIA, VR::DA, d), (P_HORA, VR::TM, h)], &[])
        };
        assert_eq!(conta(&q("US", "20261221", ""), &quem), 2, "sem modalidade serve a todos");
        assert_eq!(conta(&q("CR", "20261220-20261222", ""), &quem), 2);
        assert_eq!(conta(&q("", "20261222", ""), &quem), 0);
        assert_eq!(conta(&q("", "-20261221", "08-12"), &quem), 1);
        assert_eq!(conta(&q("", "20261221-", "140000.000-"), &quem), 2);
        assert_eq!(conta(&q("", "", ""), &Quem { ae: "X", modalidade: Some("CR"), lista_das: None }), 2);
        for (nome, n) in [("CONCEICAO^JOSE", 1), ("coelho*", 1), ("*", 3), ("Maria", 0)] {
            assert_eq!(conta(&pergunta(&[], &[(NOME, VR::PN, nome)]), &quem), n, "{nome}");
        }
        assert_eq!(conta(&pergunta(&[], &[(ACESSO, VR::SH, "a1?")]), &quem), 2);
    }

    #[test]
    fn volta_so_o_que_pediu_e_com_letra_que_o_aparelho_le() {
        let itens = [item("Zoë Şahin^Conceição", 9, None)];
        let quem = Quem { ae: "US1", modalidade: Some("US"), lista_das: None };
        let q = pergunta(
            &[(P_ESTACAO, VR::AE, ""), (MODALIDADE, VR::CS, ""), (P_NOTA, VR::LT, "")],
            &[(NOME, VR::PN, "")],
        );
        let r = responde(&q, &itens, &quem).remove(0);
        assert_eq!(texto(&r, NOME), "Zoë Sahin Conceição");
        assert_eq!(texto(&r, CHARSET), "ISO_IR 100");
        assert!(r.get(ESTUDO).is_none());
        let p = &r.get(PASSOS).unwrap().items().unwrap()[0];
        assert_eq!((texto(p, P_ESTACAO), texto(p, MODALIDADE)), ("US1".into(), "US".into()));
        assert!(p.get(P_NOTA).is_some() && texto(p, P_NOTA).is_empty());

        let mut q = pergunta(&[], &[(NOME, VR::PN, "")]);
        q.put(DataElement::new(CHARSET, VR::CS, PrimitiveValue::from("ISO_IR 192")));
        let velha = Quem { lista_das: Some(Local.with_ymd_and_hms(2026, 12, 21, 8, 10, 0).unwrap()), ..quem };
        let r = responde(&q, &itens, &velha).remove(0);
        assert_eq!(
            (texto(&r, NOME), texto(&r, CHARSET)),
            ("Zoë Şahin Conceição".into(), "ISO_IR 192".into())
        );
        let p = &r.get(PASSOS).unwrap().items().unwrap()[0];
        assert_eq!((texto(p, P_DIA), texto(p, P_HORA)), ("20261221".into(), "091500".into()));
        assert!(texto(p, P_NOTA).starts_with("Lista das 08:10"));
    }

    #[test]
    fn nome_comprido_nao_termina_em_meia_palavra() {
        let n = "Maria Aparecida ".repeat(6);
        assert!(corta(&n, 64).ends_with("Maria") || corta(&n, 64).ends_with("Aparecida"));
        assert!(corta(&n, 64).chars().count() <= 64);
    }
}
