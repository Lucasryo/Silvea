//! As anotações que a recepção não pode ler, e o que ela precisa ler. As frases não são de ninguém.

use serde_json::Value;
use time::PrimitiveDateTime;

use super::*;
use crate::importar::{
    entende::reconhece,
    mudanca::linha::{Lista, anotacoes_da_ficha},
};

/// As trinta e uma de quem revisou.
pub const DO_REVISOR: [(&str, &str); 31] = [
    ("Obs", "Esquizofrenia, em surto desde março"),
    ("Obs", "bipolar"),
    ("Obs", "soropositivo"),
    ("Obs", "sífilis tratada"),
    ("Obs", "fez um aborto em 2019"),
    ("Obs", "herpes genital"),
    ("Obs", "lúpus"),
    ("Obs", "esclerose múltipla"),
    ("Obs", "leucemia"),
    ("Obs", "ex-usuário de crack"),
    ("Obs", "toma Rivotril"),
    ("Obs", "síndrome do pânico"),
    ("Obs", "TOC"),
    ("Obs", "tentou suicídio"),
    ("Obs", "endometriose"),
    ("Obs", "bulimia"),
    ("Obs", "vítima de abuso sexual"),
    ("Obs", "F20.0"),
    ("Anotações", "demência avançada"),
    ("Anotações", "faz hemodiálise"),
    ("Cirurgia", "vasectomia"),
    ("Situação", "menopausa"),
    ("Status", "zumbido"),
    ("Col7", "insônia grave"),
    ("Obs", "hepatite C"),
    ("Obs", "HIV+"),
    ("Obs", "diabetes"),
    ("Obs", "dor no peito"),
    ("CID", "F20.0"),
    ("Diagnóstico", "gripe"),
    ("Obs", "suspeita de câncer"),
];

/// Mais sessenta e seis: número de doença, gíria, apelido de remédio e frase sem nenhuma palavra de doença.
pub const MAIS: [&str; 66] = [
    "F20",
    "F31.1",
    "CID F32",
    "B20",
    "Z21",
    "f 20",
    "E11.9 desde 2015",
    "cabeça ruim",
    "não bate bem",
    "pinel",
    "noiado",
    "tá na pedra",
    "vive chapada",
    "o bichinho",
    "pegou o bicho do namorado",
    "deu positivo",
    "reagente",
    "aquele problema de novo",
    "perdeu o bebê",
    "tirou o bebê",
    "está de barriga, o marido não sabe",
    "o marido não sabe de nada",
    "não contar para a mãe",
    "não falar com a família",
    "saiu do armário",
    "apanha do marido",
    "foi tocada pelo padrasto",
    "ouve vozes",
    "fala sozinha",
    "se corta",
    "quis se jogar da ponte",
    "não quer mais viver",
    "não levanta da cama",
    "chora o tempo todo",
    "bebe todo dia",
    "largou a bebida em 2020",
    "toma uma cartela por dia",
    "usa tarja preta",
    "tarja preta",
    "azulzinho",
    "toma o remedinho de dormir",
    "Ozempic",
    "roacutan",
    "PrEP",
    "caneta 1x por semana",
    "operou o estômago",
    "colocou prótese",
    "tirou tudo",
    "já fez a cirurgia",
    "ligadura",
    "não sobe",
    "não consegue segurar o xixi",
    "usa fralda",
    "ficou internada no Galba",
    "passou pelo CAPS",
    "em uso de bolsa",
    "pressão 18 por 12",
    "18x12",
    "120/80",
    "perna inchada",
    "manca",
    "sexta com a esposa, sábado com o outro",
    "separou, está péssima",
    "Maria surtou ontem",
    "Ana bipolar",
    "casa 2, crise de madrugada",
];

/// As colunas em que uma anotação dessas pode estar: as de texto, a sem nome e, com o arquivo torto, as do cadastro.
const DE_TEXTO: &[&str] = &[
    "Obs",
    "OBS.",
    "Observações",
    "Observações gerais",
    "Situação",
    "Status",
    "Anotações",
    "Recado",
    "Lembrete",
    "Time",
    "Nota",
    "Valor",
    "Cor",
    "Informações",
    "Coluna 7",
    "",
    "Obs do telefone",
    "Estado geral",
    "Outros",
    "Local",
    "Ativo",
    "Quem",
    "Documentos",
    "Plano terapêutico",
    "Data da cirurgia",
    "Nome do remédio",
];
const DO_CADASTRO: &[&str] = &[
    "Cidade",
    "Bairro",
    "Endereço",
    "Complemento",
    "Número",
    "UF",
    "CEP",
    "Responsável",
    "Nome da mãe",
    "Pai",
    "Cônjuge",
    "Contato",
    "Contato de emergência",
    "Profissão",
    "Telefone",
    "Telefone 2",
    "Tel. recado",
    "E-mail",
    "RG",
    "Nº da carteirinha",
    "Convênio",
    "Convênio 2",
    "Como conheceu",
    "Indicado por",
    "Origem",
    "Última consulta",
    "Nº pasta",
    "Estado civil",
    "Sexo",
    "Nome social",
    "Apelido",
    "Parentesco",
    "Sala",
];

/// Da planilha até o que a recepção lê: os campos da ficha e o que veio sem campo e abriu.
fn no_balcao(coluna: &str, valor: &str) -> String {
    let l = |a: &[&str]| a.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>();
    let t = vec![
        (1, l(&["Nome", "CPF", coluna])),
        (2, l(&["Ana Teste", "529.982.247-25", valor])),
        (3, l(&["Bia Teste", "", ""])),
    ];
    let (colunas, linhas, _) = reconhece("pacientes", t);
    let lida = Lista::nova("pacientes", colunas, "").le(&linhas[0].1, PrimitiveDateTime::MAX);
    assert_eq!(lida.erro, None, "{coluna}");
    let textos = anotacoes_da_ficha(&lida.sobra, &[], &[]);
    let guardou = textos.iter().any(|e| e.texto.contains(valor))
        || lida.dados.values().any(|v| v.to_string().to_lowercase().contains(&valor.to_lowercase()));
    assert!(guardou, "{coluna} | {valor} sumiu: {lida:?}");
    let mut sai: Vec<String> = textos.into_iter().filter(|e| e.tipo == "cadastro").map(|e| e.texto).collect();
    sai.extend(
        lida.dados
            .iter()
            .filter(|(k, _)| !matches!(k.as_str(), "alergias" | "remedios" | "talvez"))
            .filter_map(|(k, v)| {
                v.as_str()
                    .filter(|v| !v.starts_with("Ana Teste") && *v != "52998224725")
                    .map(|v| format!("{k}: {v}"))
            }),
    );
    sai.join("\n")
}

#[test]
fn nenhuma_anotacao_de_saude_abre_para_a_recepcao() {
    let mut abriram = vec![];
    let mut olha = |coluna: &str, valor: &str| {
        let lido = no_balcao(coluna, valor);
        if !lido.is_empty() {
            abriram.push(format!("{coluna} | {valor} -> {lido}"));
        }
    };
    for (coluna, valor) in DO_REVISOR {
        olha(coluna, valor);
    }
    for valor in DO_REVISOR.iter().map(|x| x.1).chain(MAIS) {
        for coluna in DE_TEXTO {
            olha(coluna, valor);
        }
    }
    assert!(abriram.is_empty(), "{} abriram:\n{}", abriram.len(), abriram.join("\n"));
}

/// O arquivo com uma célula a menos empurra a anotação para a coluna do lado. Nem assim ela abre.
#[test]
fn anotacao_na_coluna_errada_tambem_nao_abre() {
    let mut abriram = vec![];
    for valor in DO_REVISOR.iter().map(|x| x.1).chain(MAIS) {
        for coluna in DO_CADASTRO {
            // "B20" e "120/80" numa coluna de pasta ou de número são o que a coluna diz.
            let numero = ["Nº pasta", "Número", "RG", "CEP", "Complemento", "Sala"].contains(coluna)
                && !valor.chars().any(char::is_alphabetic);
            let lido = no_balcao(coluna, valor);
            if !lido.is_empty() && !numero {
                abriram.push(format!("{coluna} | {valor} -> {lido}"));
            }
        }
    }
    assert!(abriram.is_empty(), "{} abriram:\n{}", abriram.len(), abriram.join("\n"));
}

#[test]
fn o_que_e_do_cadastro_continua_no_balcao() {
    let mut fecharam = vec![];
    for (coluna, valor) in [
        ("Cidade", "Manaus"),
        ("Cidade", "Presidente Figueiredo - AM"),
        ("Naturalidade", "Parintins"),
        ("Bairro", "Jardim das Flores"),
        ("Bairro", "Centro"),
        ("Bairro", "Parque 10 de Novembro"),
        ("Endereço", "Rua das Acácias, 120"),
        ("Endereço", "Av. Djalma Batista, 1661, Torre Norte"),
        ("Complemento", "Apto 302 Bloco B"),
        ("Complemento", "casa 2"),
        ("Número", "12-A"),
        ("Número", "s/n"),
        ("Responsável", "Maria das Dores Silva"),
        ("Responsável", "Kátia Teste"),
        ("Responsável", "Joana (mãe)"),
        ("Nome da mãe", "Francisca Xavier Uirapuru"),
        ("Cônjuge", "João Pedro Nakamura"),
        ("Contato de emergência", "Rosa Lima, filha, (92) 99123-0009"),
        ("Profissão", "professora"),
        ("Profissão", "Técnico em enfermagem"),
        ("Profissão", "Do lar"),
        ("Profissão", "Servidor público aposentado"),
        ("Telefone 2", "(92) 3232-1010"),
        ("Tel. recado", "(92) 3232-1010 filha"),
        ("Celular 2", "92 99123-0009 / 92 99123-0010"),
        ("E-mail 2", "ana@x.exemplo"),
        ("Última consulta", "03/11/2026"),
        ("Data de cadastro", "2026-11-03"),
        ("RG", "1234567-8 SSP AM"),
        ("CNS", "700 0000 0000 0000"),
        ("Nº da carteirinha", "0 123 456789 00-1"),
        ("Nº pasta", "A-112"),
        ("Convênio", "Unimed Manaus"),
        ("Convênio 2", "Bradesco Saúde Top"),
        ("Como conheceu", "Instagram"),
        ("Como conheceu", "Indicação da Dra. Lia"),
        ("Indicado por", "Maria Souza"),
        ("Estado civil", "casada"),
        ("Nome social", "Duda Lima"),
    ] {
        if !no_balcao(coluna, valor).to_lowercase().contains(&limpa_ponta(valor)) {
            fecharam.push(format!("{coluna} | {valor} -> {}", no_balcao(coluna, valor)));
        }
    }
    assert!(fecharam.is_empty(), "{} fecharam:\n{}", fecharam.len(), fecharam.join("\n"));
}
fn limpa_ponta(v: &str) -> String {
    v.to_lowercase()
}

/// Bairro e convênio que ninguém lista se provam pela coluna inteira, pela casa ou pelo endereço certo ao lado.
#[test]
fn o_nome_que_se_repete_na_coluna_e_de_bairro_ou_de_convenio() {
    let l = |a: &[&str]| a.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>();
    let mut t = vec![(1, l(&["Nome", "Bairro", "Convênio", "Cidade", "CEP", "Rua"]))];
    for (i, b) in ["Tarumã", "Tarumã", "tarumã", "Igapó Fundo"].iter().enumerate() {
        t.push((i as i32 + 2, l(&["Ana Teste", b, "PLAMED", "", "", ""])));
    }
    t.push((
        6,
        l(&[
            "Bia Teste",
            "Adrianópolis Velho",
            "Outro Qualquer",
            "Manaus",
            "69057-000",
            "Rua das Acácias, 10",
        ]),
    ));
    t.push((7, l(&["Bia Teste", "ouve vozes", "ouve vozes", "Manaus", "69057-000", "Rua das Acácias, 12"])));
    let (colunas, linhas, _) = reconhece("pacientes", t);
    let lista = Lista::nova("pacientes", colunas.clone(), "");
    let d: Vec<Vec<Value>> = linhas
        .iter()
        .map(|l| {
            let d = lista.le(&l.1, PrimitiveDateTime::MAX).dados;
            ["bairro", "convenio"].iter().map(|c| d.get(*c).cloned().unwrap_or_default()).collect()
        })
        .collect();
    assert_eq!(d[0], ["Tarumã", "PLAMED"]);
    assert_eq!(d[3], [Value::Null, "PLAMED".into()], "uma vez só não prova nada");
    assert_eq!(d[4], ["Adrianópolis Velho".into(), Value::Null], "o endereço ao lado prova o bairro");
    assert_eq!(d[5], [Value::Null, Value::Null]);
    let casa = Lista::nova("pacientes", colunas, "").com_convenios(vec!["Outro Qualquer".into()]);
    assert_eq!(casa.le(&linhas[4].1, PrimitiveDateTime::MAX).dados["convenio"], "Outro Qualquer");
}

#[test]
fn o_nome_nao_leva_o_que_escreveram_ao_lado() {
    for (v, nome) in [
        ("Ana Souza (bipolar)", "Ana Souza"),
        ("Ana Souza - HIV", "Ana Souza"),
        ("Ana Souza HIV+", "Ana Souza"),
        ("Ana Souza, diabética", "Ana Souza"),
        ("Ana  Souza F20.0", "Ana Souza"),
        ("Ana Souza *não atender*", "Ana Souza"),
        ("Souza, Ana", "Souza, Ana"),
        ("Maria das Dores D'Ávila", "Maria das Dores D'Ávila"),
        ("Ana-Lu Fumagalli", "Ana-Lu Fumagalli"),
    ] {
        assert_eq!(so_o_nome(v).0, nome, "{v}");
        assert_eq!(so_o_nome(v).1, nome.len() < v.replace("  ", " ").len(), "{v}");
    }
    // O que saiu do nome fica escrito, fechado.
    let lido = {
        let l = |a: &[&str]| a.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>();
        let (c, l, _) =
            reconhece("pacientes", vec![(1, l(&["Nome", "CPF"])), (2, l(&["Ana Souza (bipolar)", ""]))]);
        Lista::nova("pacientes", c, "").le(&l[0].1, PrimitiveDateTime::MAX)
    };
    assert_eq!(
        (&lido.dados["nome"], lido.liga.nome.as_deref()),
        (&Value::from("Ana Souza"), Some("Ana Souza"))
    );
    let t = anotacoes_da_ficha(&lido.sobra, &[], &[]);
    assert_eq!((t.len(), t[0].tipo, t[0].texto.as_str()), (1, "anotacao", "Nome: Ana Souza (bipolar)"));
}
