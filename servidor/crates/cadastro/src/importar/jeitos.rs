//! A planilha como secretária faz: 72 nomes de coluna e seis arquivos inteiros. A regra é uma: nada se perde e nada se
//! inverte. Alergia nunca vira remédio em uso, e o que não se reconhece vai para a ficha com o nome da coluna.

use std::io::{Cursor, Write as _};

use serde_json::{Value, json};
use time::PrimitiveDateTime;
use zip::{ZipWriter, write::SimpleFileOptions};

use super::{
    abas,
    entende::{limpo, reconhece},
    mudanca::linha::{Lista, anotacoes_da_ficha},
};

/// O que tem de acontecer com o que está na célula.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tem {
    /// Aparece em destaque, para conferir. O texto é o que se procura entre as alergias.
    Alergia(&'static str),
    Remedio(&'static str),
    /// Só quem vê o prontuário lê, e não é remédio em uso.
    Saude,
    /// A recepção lê.
    Cadastro,
}
use Tem::{Alergia as A, Cadastro, Remedio as R, Saude};

/// As 32 de quem revisou.
pub const DO_REVISOR: [(&str, &str, Tem); 32] = [
    ("Não pode tomar", "dipirona", A("dipirona")),
    ("NÃO PODE TOMAR:", "penicilina", A("penicilina")),
    ("Obs clín.", "alérg. a dipirona", A("dipirona")),
    ("Obs clín.", "Alergia: sulfa", A("sulfa")),
    ("Reações", "urticária com AAS", A("AAS")),
    ("Reação adversa", "choque com contraste", A("contraste")),
    ("RAM", "dipirona - rash", A("dipirona")),
    ("Hipersensib.", "látex", A("látex")),
    ("Cuidado!", "PENICILINA", A("PENICILINA")),
    ("ATENÇÃO", "dipirona", A("dipirona")),
    ("Alerta", "não dar AINE", A("AINE")),
    ("Restrições", "AAS", A("AAS")),
    ("Alérg.", "sulfa", A("sulfa")),
    ("ALG", "dipirona", A("dipirona")),
    ("Intolerâncias", "lactose", A("lactose")),
    ("Medicamento proibido", "dipirona", A("dipirona")),
    ("Evitar", "ibuprofeno", A("ibuprofeno")),
    ("Passa mal com", "dipirona", A("dipirona")),
    ("Anotações", "Edema de glote com camarão", A("camarão")),
    ("Anotações", "choque anafilático com penicilina em 2012", A("penicilina")),
    ("Anotações", "NÃO PODE DIPIRONA", A("DIPIRONA")),
    ("Observações", "alergica dipirona", A("dipirona")),
    ("Histórico", "Alérgico à penicilina, HAS", A("penicilina")),
    ("Col7", "alergia iodo", A("iodo")),
    ("Alergis", "dipirona", A("dipirona")),
    ("allergies", "penicillin", A("penicillin")),
    ("Info. importantes", "ALERGIAS = AAS", A("AAS")),
    ("Ficha", "inchou com amoxicilina", A("amoxicilina")),
    ("Antecedentes", "asma; AAS piora", A("AAS")),
    ("Medicamentos que não pode tomar", "dipirona", A("dipirona")),
    ("Remédios que dão reação", "AAS", A("AAS")),
    ("Medicamentos proibidos", "dipirona", A("dipirona")),
];

/// Mais quarenta.
pub const MAIS: [(&str, &str, Tem); 40] = [
    ("Alergia?", "sim, dipirona", A("dipirona")),
    ("ALÉRGICO(A)", "Penicilina", A("Penicilina")),
    ("Tem alergia a algum remédio?", "plasil", A("plasil")),
    ("Medicação contra-indicada", "AINES", A("AINES")),
    ("Remédios q n pode", "benzetacil", A("benzetacil")),
    ("Não tolera", "codeína", A("codeína")),
    ("NÃO DAR", "Buscopan", A("Buscopan")),
    ("Não usar", "esparadrapo", A("esparadrapo")),
    ("Efeito colateral", "enjoo com tramadol", A("tramadol")),
    ("Sensibilidade", "iodo", A("iodo")),
    ("Obs. importante", "JÁ TEVE CHOQUE COM DIPIRONA", A("DIPIRONA")),
    ("Obs médica", "empola com camarão", A("camarão")),
    ("Aviso", "paciente alergica a latex", A("latex")),
    ("Riscos", "broncoespasmo com AAS", A("AAS")),
    ("Já passou mal com remédio?", "sim, bactrim", A("bactrim")),
    ("Reação à anestesia", "lidocaína", A("lidocaína")),
    ("Atenção médico", "nao pode tomar anti inflamatorio", A("anti inflamatorio")),
    ("Alergia medicamentosa/alimentar", "amendoim", A("amendoim")),
    ("Medicamentos em uso", "losartana; ALERGIA A SULFA", A("SULFA")),
    ("Comentários", "teve rash com amoxicilina", A("amoxicilina")),
    ("Toma remédio?", "Sim, metformina 850", R("metformina")),
    ("Remédios que toma", "Puran 50", R("Puran")),
    ("Med. uso contínuo", "enalapril", R("enalapril")),
    ("Medicação atual", "sertralina", R("sertralina")),
    ("Faz uso de", "insulina", R("insulina")),
    ("Medicamentos suspensos", "sibutramina", Saude),
    ("Já usou", "roacutan", Saude),
    ("Remédios anteriores", "fluoxetina", Saude),
    ("HAS / DM", "sim", Saude),
    ("Doenças", "asma", Saude),
    ("Cirurgias", "vesícula 2010", Saude),
    ("CID", "F41.1", Saude),
    ("Motivo da consulta", "dor lombar há 3 meses", Saude),
    ("Tipo sanguíneo", "O+", Saude),
    ("Gestante", "12 semanas", Saude),
    ("Profissão", "professora", Cadastro),
    ("Nº pasta", "A-112", Cadastro),
    ("Indicado por", "Dr. Rui, alergista", Saude),
    ("Últ. consulta", "03/11/2026", Cadastro),
    ("Tel. recado", "(92) 3232-1010 filha", Cadastro),
];

type Folha<'a> = (&'a str, bool, &'a [&'a [&'a str]]);
/// Um XLSX de verdade, com o texto dentro da célula. O segundo de cada folha diz se ela está escondida.
pub fn livro(folhas: &[Folha<'_>]) -> Vec<u8> {
    let e = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;");
    let mut z = ZipWriter::new(Cursor::new(vec![]));
    let mut poe = |n: &str, t: String| {
        z.start_file(n, SimpleFileOptions::default()).unwrap();
        z.write_all(t.as_bytes()).unwrap();
    };
    let (mut lista, mut liga) = (String::new(), String::new());
    for (i, (nome, escondida, linhas)) in folhas.iter().enumerate() {
        let estado = if *escondida { " state=\"hidden\"" } else { "" };
        lista += &format!("<sheet name=\"{}\" sheetId=\"{}\"{estado} r:id=\"r{i}\"/>", e(nome), i + 1);
        liga += &format!("<Relationship Id=\"r{i}\" Target=\"worksheets/f{i}.xml\"/>");
        let corpo: String = linhas
            .iter()
            .map(|l| {
                let c: String =
                    l.iter().map(|v| format!("<c t=\"inlineStr\"><is><t>{}</t></is></c>", e(v))).collect();
                format!("<row>{c}</row>")
            })
            .collect();
        poe(
            &format!("xl/worksheets/f{i}.xml"),
            format!("<worksheet><sheetData>{corpo}</sheetData></worksheet>"),
        );
    }
    poe("xl/workbook.xml", format!("<workbook xmlns:r=\"r\"><sheets>{lista}</sheets></workbook>"));
    poe("xl/_rels/workbook.xml.rels", format!("<Relationships>{liga}</Relationships>"));
    z.finish().unwrap().into_inner()
}

/// Seis arquivos, e quantas pessoas há em cada um.
pub fn arquivos() -> Vec<(&'static str, Vec<u8>, usize)> {
    vec![
        (
            "duas abas, com as colunas em outra ordem",
            livro(&[
                ("A a M", false, &[&["Nome", "Cel / WhatsApp", "Conv"], &["Ana Souza", "(92) 99123-0001", "Unimed"], &["Bia Lima", "(92) 99123-0002", ""]]),
                ("N a Z", false, &[&["Conv", "Nome", "Alergia", "Cel / WhatsApp"], &["Unimed", "Nair Dias", "penicilina", "(92) 99123-0003"]]),
            ]),
            3,
        ),
        (
            "capa, título em cima e total embaixo",
            livro(&[
                ("Capa", false, &[&["Clínica Igarapé"], &["Relação de pacientes"]]),
                (
                    "Lista",
                    false,
                    &[&["CLÍNICA IGARAPÉ"], &["Emitido em 06/01/2027 18:22"], &[""], &["Cód.", "Nome do Paciente", "CPF", "Dt. Nasc.", "Plano"], &["1", "Ana Souza", "529.982.247-25", "05/03/1958", "Unimed"], &["2", "Bia Lima", "111.444.777-35", "01/02/1990", "Particular"], &["Total: 2 pacientes"]],
                ),
            ]),
            2,
        ),
        (
            "preços e uma aba escondida no meio",
            livro(&[
                ("Preços", false, &[&["Procedimento", "Valor"], &["Consulta", "300,00"]]),
                ("Antigos", true, &[&["Nome", "Telefone"], &["Caio Reis", "(92) 99123-0009"]]),
                ("Pacientes", false, &[&["Paciente", "Fone res", "Celular", "Não pode"], &["Ana Souza", "3222-1010", "(92) 99123-0001", "AAS"]]),
            ]),
            1,
        ),
        (
            "CSV do Windows com título em cima",
            "Relatório de clientes;;;\r\nPeríodo: 2020 a 2026;;;\r\nCLIENTE;nasc.;celular;obs clín.\r\nConceição Araújo;12-09-1972;(85) 98811-2233;\r\nLuís Gonçalves;1/1/00;85988112234;alérg. a penicilina\r\n"
                .chars()
                .map(|c| u8::try_from(u32::from(c)).unwrap())
                .collect(),
            2,
        ),
        (
            "uma aba por médico, com a mesma pessoa nas duas",
            livro(&[
                ("Dr. Rui", false, &[&["Nome", "CPF", "Telefone"], &["Ana Souza", "529.982.247-25", "(92) 99123-0001"]]),
                ("Dra. Lia", false, &[&["Nome", "CPF", "Alergias"], &["ANA SOUZA", "52998224725", "dipirona"], &["Bia Lima", "11144477735", ""]]),
            ]),
            2,
        ),
        (
            "alergias numa aba só delas",
            livro(&[
                ("Cadastro", false, &[&["Nome", "Nascimento", "Telefone"], &["Ana Souza", "05/03/1958", "(92) 99123-0001"], &["Bia Lima", "01/02/1990", "(92) 99123-0002"]]),
                ("Alergias", false, &[&["Nome", "Alergia"], &["Ana Souza", "iodo"]]),
            ]),
            2,
        ),
    ]
}

/// Uma célula, do arquivo até o que a ficha recebe.
fn passa(coluna: &str, valor: &str) -> serde_json::Map<String, Value> {
    let l = |a: &[&str]| a.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>();
    let t = vec![
        (1, l(&["Nome", "Telefone", coluna])),
        (2, l(&["Ana Teste", "(92) 99123-0000", valor])),
        (3, l(&["Bia Teste", "(92) 99123-0001", ""])),
    ];
    let (colunas, linhas, _) = reconhece("pacientes", t);
    let lida = Lista::nova("pacientes", colunas, "").le(&linhas[0].1, PrimitiveDateTime::MAX);
    assert_eq!(lida.erro, None, "{coluna}");
    let mut d = lida.dados;
    for e in anotacoes_da_ficha(&lida.sobra, &[], &[]) {
        d.insert(format!("bloco_{}", e.tipo), json!(e.texto));
    }
    d
}

#[test]
fn nenhuma_coluna_se_perde_e_nenhuma_se_inverte() {
    let mut erros = vec![];
    for (coluna, valor, tem) in DO_REVISOR.iter().chain(&MAIS) {
        let d = passa(coluna, valor);
        let texto = |c: &str| d.get(c).map(ToString::to_string).unwrap_or_default().to_lowercase();
        let remedio = texto("remedios");
        let alergia = texto("alergias") + &texto("talvez");
        let v = valor.to_lowercase();
        let certo = match tem {
            A(a) => {
                let a = a.to_lowercase();
                alergia.contains(&a) && !remedio.contains(&a) && !texto("bloco_cadastro").contains(&a)
            }
            R(r) => remedio.contains(&r.to_lowercase()) && alergia.is_empty(),
            Saude => remedio.is_empty() && alergia.is_empty() && texto("bloco_anotacao").contains(&v),
            Cadastro => remedio.is_empty() && alergia.is_empty() && texto("bloco_cadastro").contains(&v),
        };
        if !certo {
            erros.push(format!("{coluna} | {valor} -> {d:?}"));
        }
    }
    assert!(erros.is_empty(), "{} de 72:\n{}", erros.len(), erros.join("\n"));
}

/// Palavra parecida não assusta ninguém à toa, e o recado do balcão continua no balcão.
#[test]
fn o_que_nao_e_alergia_nao_vira_alergia() {
    for (coluna, valor) in [
        ("Obs", "Prefere manhã, não pode vir à tarde"),
        ("Obs", "não pode pagar com cartão"),
        ("Atenção", "pagamento atrasado"),
        ("Cuidado", "sim"),
        ("Aviso", "chega sempre atrasada"),
        ("Indicado por", "Dra. Lia, alergologista"),
        ("Alergias", "Nega alergias"),
        ("Alergias", "não"),
        ("Alergia a remédio?", "não tem"),
        ("Não pode tomar", "nada consta"),
        ("Histórico", "dor nas costas que piora à noite"),
        ("Queixa", "sem reação a nada"),
    ] {
        let d = passa(coluna, valor);
        assert!(!d.contains_key("alergias") && !d.contains_key("talvez"), "{coluna} | {valor}: {d:?}");
    }
    // Texto livre não vira recado sozinho.
    assert!(!passa("Obs", "Prefere manhã, não pode vir à tarde").contains_key("observacao"));
    assert!(!passa("Obs", "Diabética, usa insulina").contains_key("observacao"), "a recepção não lê");
    // "Sim" sem dizer a quê ainda é aviso.
    assert!(passa("Tem alergia?", "Sim").contains_key("talvez"));
    assert!(passa("Não pode tomar", "sim").contains_key("talvez"));
}

#[test]
fn toda_aba_com_gente_e_lida_e_a_outra_diz_por_que() {
    for (nome, bytes, gente) in arquivos() {
        let j = abas::le("pacientes", &bytes).unwrap_or_else(|_| panic!("{nome}"));
        let lista = Lista::nova("pacientes", j.colunas.clone(), "");
        let mut nomes: Vec<String> = j
            .linhas
            .iter()
            .filter_map(|l| lista.le(&l.1, PrimitiveDateTime::MAX).dados.get("nome").cloned())
            .map(|n| limpo(n.as_str().unwrap_or("")))
            .collect();
        nomes.sort();
        nomes.dedup();
        assert_eq!(nomes.len(), gente, "{nome}: {nomes:?} {:?}", j.abas);
        let fora: Vec<&str> = j.abas.iter().filter(|a| a.fora.is_some()).map(|a| a.nome.as_str()).collect();
        let certo: &[&str] = match nome {
            "capa, título em cima e total embaixo" => &["Capa"],
            "preços e uma aba escondida no meio" => &["Preços", "Antigos"],
            _ => &[],
        };
        assert_eq!(fora, certo, "{nome}");
    }
}
