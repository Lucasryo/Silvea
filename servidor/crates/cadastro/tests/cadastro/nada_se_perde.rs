//! A conta que soma: planilhas sorteadas, e cada célula com texto procurada no banco. Ou está num campo, ou está no que veio
//! junto com o nome inteiro da coluna, ou a linha dela estava na lista mostrada antes de confirmar.

use std::collections::{BTreeMap, HashMap};

use apoio::{Banca, PIN};
use axum::http::StatusCode as S;
use serde_json::{Value, json};
use sqlx::{PgPool, types::Json as J};
use uuid::Uuid;

use crate::{
    G, P, R, banca, codigo,
    importar::{ate, conta, envia, linhas, passo},
    mudanca,
};

/// O sorteio se repete igual em toda máquina.
struct Sorte(u64);
impl Sorte {
    fn n(&mut self, ate: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % ate as u64).unwrap()
    }
    fn um<'a>(&mut self, l: &[&'a str]) -> &'a str {
        l[self.n(l.len())]
    }
    fn vez(&mut self, em: usize) -> bool {
        self.n(em) == 0
    }
}

const NOMES: &[&str] =
    &["Ana", "Bia", "Caio", "Davi", "Elisa", "Fábio", "Gertrudes", "Hilda", "Ivo", "Joana", "Lia", "Otto"];
const SOBRENOMES: &[&str] =
    &["Souza", "Lima", "Reis", "Prado", "Falcão", "Tavares", "Moura", "Coelho", "Dias", "Pires"];

/// O nome da coluna e o que se escreve nela.
type Coluna = (&'static [&'static str], fn(&mut Sorte, u32) -> String);
const COLUNAS: &[Coluna] = &[
    (&["Celular", "Telefone", "Telefones", "Fone/Whats", "Tel. 1"], |s, k| match s.n(6) {
        0 => format!("(11) 9{:04}-{:04} / 3322-{:04}", s.n(9999), k % 10_000, s.n(9999)),
        1 => format!("119{:04}{:04} recado com a Tonha", s.n(9999), k % 10_000),
        2 => format!("{:04}-{:04}", 2000 + s.n(7000), k % 10_000),
        _ => format!("(11) 9{:04}-{:04}", s.n(9999), k % 10_000),
    }),
    (&["Nascimento", "Dt Nasc", "Data de nascimento", "Nasc."], |s, _| match s.n(6) {
        0 => "não sabe".into(),
        1 => format!("{:02}/{:02}/{} (confirmar)", 1 + s.n(28), 1 + s.n(12), 1930 + s.n(90)),
        _ => format!("{:02}/{:02}/{}", 1 + s.n(28), 1 + s.n(12), 1930 + s.n(90)),
    }),
    (&["CPF", "C.P.F.", "Documento"], |s, k| if s.vez(3) { format!("{k}.000.1") } else { String::new() }),
    (&["E-mail", "Email"], |s, k| if s.vez(4) { "não tem".into() } else { format!("p{k}@exemplo.com") }),
    (&["Sexo", "Gênero"], |s, _| s.um(&["F", "M", "Feminino", "masculino", "não diz", "F (trans)"]).into()),
    (&["Convênio", "Plano", "Plano de saúde"], |s, _| {
        s.um(&[
            "Particular",
            "Unimed",
            "Unimed Curitiba",
            "particular",
            "Bradesco Top",
            "nenhum",
            "Amil 400",
            "paga quando pode",
        ])
        .into()
    }),
    (&["Carteirinha", "Nº da carteirinha"], |s, k| format!("00{k}{}", s.n(999))),
    (&["Endereço", "Logradouro"], |s, k| {
        format!("{} {k}", s.um(&["Rua das Acácias", "Av. Central", "atrás da igreja"]))
    }),
    (&["Nº", "Número", "No."], |s, k| if s.vez(2) { format!("{k}") } else { format!("{} fundos", s.n(900)) }),
    (&["Bairro"], |s, _| s.um(&["Centro", "Água Verde", "sítio do Zé"]).into()),
    (&["Cidade", "Município"], |s, _| s.um(&["Curitiba", "Manaus", "interior"]).into()),
    (&["UF", "Estado"], |s, _| s.um(&["PR", "AM", "Paraná", "fora do país"]).into()),
    (&["CEP"], |s, _| if s.vez(3) { "80000".into() } else { format!("8{:04}-{:03}", s.n(9999), s.n(999)) }),
    (&["Responsável", "Nome do responsável"], |s, _| format!("{} {}", s.um(NOMES), s.um(SOBRENOMES))),
    (&["Parentesco", "Grau de parentesco"], |s, _| s.um(&["mãe", "pai", "filha", "vizinha"]).into()),
    (&["Indicação", "Como conheceu"], |s, _| {
        s.um(&["Instagram", "Dr. Hélio", "a irmã que tem lúpus"]).into()
    }),
    (&["Alergia", "Alergias", "Alergia a medicamentos"], |s, _| {
        s.um(&["Penicilina", "dipirona, iodo", "não", "nega", "sim", "S", "AAS (empolou)", "não sabe"]).into()
    }),
    (&["Alergia a penicilina", "Alergia: látex?"], |s, _| {
        s.um(&["S", "N", "sim", "não", "x", "leve"]).into()
    }),
    (&["Medicamentos", "Remédios em uso", "Medicação"], |s, _| {
        s.um(&["Losartana 50 mg", "nenhum", "AAS; alérgica a dipirona", "varfarina"]).into()
    }),
    (&["Insulina", "Toma varfarina?", "Empolou com", "MUC", "O que toma", "Parou de tomar"], |s, k| {
        if s.vez(3) { "S".into() } else { format!("item {k}") }
    }),
    (&["Obs", "Observações", "Anotações", "Situação", "Histórico"], |s, k| {
        format!(
            "{} {k}",
            s.um(&["F20 desde", "não chamar pelo nome antigo", "ficou de ver com a filha", "acerta depois"])
        )
    }),
    (&["Código", "Prontuário", "Cód. paciente"], |_, k| format!("{k}")),
    (&["Xyz", "Coluna da Bete", "Faixa", "Ult. contato", "Grupo"], |s, k| {
        format!("{} {k}", s.um(&["azul", "B", "às vezes", "1/2"]))
    }),
    (&["Última consulta", "Cadastro em"], |s, _| format!("{:02}/{:02}/2024", 1 + s.n(28), 1 + s.n(12))),
];
const DE_CIMA: &[&str] = &["Dados pessoais", "Contato", "Ficha", "Informações", "Cadastro"];

struct Planilha {
    csv: String,
    /// Os nomes inteiros, com o de cima.
    nomes: Vec<String>,
    /// Cada linha com gente, com o número dela no arquivo.
    linhas: Vec<(i32, Vec<String>)>,
}

fn sorteia(s: &mut Sorte, k: &mut u32) -> Planilha {
    let mut quais: Vec<usize> = (0..COLUNAS.len()).collect();
    for i in (1..quais.len()).rev() {
        quais.swap(i, s.n(i + 1));
    }
    quais.truncate(3 + s.n(9));
    let mut nomes: Vec<String> = quais.iter().map(|i| s.um(COLUNAS[*i].0).to_owned()).collect();
    let onde = s.n(nomes.len() + 1);
    nomes.insert(onde, s.um(&["Nome", "Paciente", "Nome completo"]).to_owned());
    quais.insert(onde, usize::MAX);
    let mut fora: Vec<Vec<String>> = vec![];
    if s.vez(4) {
        fora.push(vec!["Clínica Exemplo".into()]);
        fora.push(vec![format!("Emitido em 0{}/01/2026", 1 + s.n(8))]);
    }
    if s.vez(3) {
        // Faixa em cima de tudo, só na primeira coluna de cada grupo, como fica a célula mesclada.
        let mut cima = vec![String::new(); nomes.len()];
        let mut faixa = String::new();
        for (i, c) in cima.iter_mut().enumerate() {
            if i == 0 || s.vez(3) {
                faixa = s.um(DE_CIMA).to_owned();
                c.clone_from(&faixa);
            }
            if quais[i] != usize::MAX || !faixa.is_empty() {
                nomes[i] = format!("{faixa} › {}", nomes[i]);
            }
        }
        // Uma faixa só, no começo, é título.
        if cima.iter().filter(|c| !c.is_empty()).count() > 1 {
            fora.push(cima);
        } else {
            for n in &mut nomes {
                *n = n.split(" › ").last().unwrap().to_owned();
            }
            fora.push(cima);
        }
    }
    let baixo: Vec<String> = nomes.iter().map(|n| n.split(" › ").last().unwrap().to_owned()).collect();
    fora.push(baixo.clone());
    let mut linhas = vec![];
    for _ in 0..(3 + s.n(7)) {
        if s.vez(12) {
            fora.push(baixo.clone());
        }
        *k += 1;
        let l: Vec<String> = quais
            .iter()
            .map(|i| match COLUNAS.get(*i) {
                // O nome com um número no meio não existe; o sobrenome do meio faz cada pessoa ser uma só.
                None => format!("{} {} {}", s.um(NOMES), do_numero(*k), s.um(SOBRENOMES)),
                Some(_) if s.vez(5) => String::new(),
                Some(c) => (c.1)(s, *k),
            })
            .collect();
        fora.push(l.clone());
        linhas.push((i32::try_from(fora.len()).unwrap(), l));
    }
    if s.vez(4) {
        fora.push(vec![format!("Total: {} pacientes", linhas.len())]);
    }
    let celula = |c: &String| format!("\"{}\"", c.replace('"', "\"\""));
    let csv = fora.iter().map(|l| l.iter().map(celula).collect::<Vec<_>>().join(";") + "\n").collect();
    Planilha { csv, nomes, linhas }
}
/// Um sobrenome inventado para cada número, só com letras.
fn do_numero(mut k: u32) -> String {
    let mut t = String::from("Z");
    while k > 0 {
        t.push(char::from(b"aeiou"[(k % 5) as usize]));
        t.push(char::from(b"bcdfg"[(k / 5 % 5) as usize]));
        k /= 25;
    }
    t
}

fn junto(t: &str) -> String {
    let sem = |c: char| match c {
        'á' | 'à' | 'ã' | 'â' => 'a',
        'é' | 'ê' => 'e',
        'í' => 'i',
        'ó' | 'ô' | 'õ' => 'o',
        'ú' | 'ü' => 'u',
        'ç' => 'c',
        c => c,
    };
    t.to_lowercase().chars().filter(|c| !c.is_whitespace()).map(sem).collect()
}
fn numeros(t: &str) -> String {
    t.chars().filter(char::is_ascii_digit).collect()
}

#[derive(sqlx::FromRow)]
struct Tem {
    n: i32,
    codigos: Vec<String>,
    ficha: J<serde_json::Map<String, Value>>,
    textos: Vec<String>,
    alergias: Vec<String>,
}

/// Onde a célula está. `None` é célula perdida.
fn esta(t: &Tem, coluna: &str, v: &str) -> Option<&'static str> {
    let par = format!("{coluna}: {v}");
    if t.textos.iter().any(|x| x.contains(&par)) {
        return Some("junto");
    }
    if t.codigos.iter().any(|c| c == v) {
        return Some("código");
    }
    let letras = v.chars().any(char::is_alphabetic);
    let dia = |v: &str| {
        let p: Vec<&str> = v.split('/').collect();
        (p.len() == 3).then(|| format!("{}-{:0>2}-{:0>2}", p[2], p[1], p[0]))
    };
    for (campo, x) in &t.ficha.0 {
        let Some(x) = x.as_str() else { continue };
        let igual = match campo.as_str() {
            "nome" | "nome_social" | "mae" | "responsavel_nome" | "emergencia_nome" => junto(x) == junto(v),
            "telefone" | "responsavel_telefone" | "emergencia_telefone" => {
                !letras && numeros(v).len() >= 8 && numeros(x).ends_with(&numeros(v))
            }
            "nascimento" | "convenio_validade" => dia(v).as_deref() == Some(x),
            "sexo" => !v.contains(' ') && junto(x).starts_with(&junto(v)[..1]) && v.len() < 10,
            _ => junto(x) == junto(v) || !letras && numeros(v).len() >= 8 && numeros(x) == numeros(v),
        };
        if igual {
            return Some("campo");
        }
    }
    let partes: Vec<&str> = v.split([',', ';']).map(str::trim).collect();
    if partes.iter().all(|p| t.alergias.iter().any(|a| junto(a) == junto(p))) {
        return Some("alergia");
    }
    // Remédio em uso tem lugar próprio, com o texto inteiro.
    t.textos.iter().any(|x| x.starts_with("remedio|") && x.contains(v)).then_some("remedio")
}

async fn o_que_tem(b: &Banca, id: &Value) -> HashMap<i32, Tem> {
    sqlx::query_as::<_, Tem>(
        "select l.n, to_jsonb(p) || coalesce(to_jsonb(f), '{}') as ficha, \
           array(select t.tipo || '|' || t.texto from trazidos t where t.paciente_id = p.id) as textos, \
           array(select a.substancia from alergias a where a.paciente_id = p.id) as alergias, \
           array(select k.codigo from paciente_codigos k where k.paciente_id = p.id) as codigos \
         from importacao_linhas l join pacientes p on p.id = l.alvo_id left join pacientes_ficha f on f.paciente_id = p.id \
         where l.importacao_id = $1 and l.situacao in ('entrou','completou')",
    )
    .bind(id.as_str().unwrap().parse::<Uuid>().unwrap())
    .fetch_all(&b.dono)
    .await
    .unwrap()
    .into_iter()
    .map(|t| (t.n, t))
    .collect()
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cada_celula_de_planilhas_sorteadas_esta_em_algum_lugar(dono: PgPool) {
    let b = banca(dono).await;
    sqlx::query("insert into convenios (clinica_id, id, nome) values ($1, $2, 'Unimed')")
        .bind(b.casas[0].id)
        .bind(Uuid::now_v7())
        .execute(&b.dono)
        .await
        .unwrap();
    let quantas: usize = std::env::var("PLANILHAS").ok().and_then(|n| n.parse().ok()).unwrap_or(200);
    let mut s = Sorte(0x51_1FEA);
    let mut k = 0;
    let (mut celulas, mut perdidas) = (0usize, vec![]);
    let mut onde: BTreeMap<&str, usize> = BTreeMap::new();
    for qual in 0..quantas {
        let p = sorteia(&mut s, &mut k);
        let v = envia(&b, "pacientes", &p.csv).await;
        assert_eq!(v["faltam"], json!([]), "{qual}: {}\n{v}", p.csv);
        let v = passo(&b, &v, "conferir", json!({}), "conferida").await;
        // O que a pessoa vê antes de dizer sim: as linhas que ficam e o que estava acima do cabeçalho.
        let mut fora: Vec<i64> = vec![];
        for s in ["erro", "repete"] {
            fora.extend(linhas(&b, &v, s).await.into_iter().map(|l| l.0));
        }
        let v = passo(&b, &v, "confirmar", json!({ "outras": true }), "pronta").await;
        let tem = o_que_tem(&b, &v["id"]).await;
        for (n, l) in &p.linhas {
            if fora.contains(&i64::from(*n)) {
                *onde.entry("lista").or_default() += l.iter().filter(|v| !v.is_empty()).count();
                continue;
            }
            for (c, v) in p.nomes.iter().zip(l).filter(|x| !x.1.is_empty()) {
                celulas += 1;
                match tem.get(n).and_then(|t| esta(t, c, v)) {
                    Some(o) => *onde.entry(o).or_default() += 1,
                    None => perdidas.push(format!(
                        "planilha {qual}, linha {n}, {c}: {v}, e há {:?}",
                        tem.get(n).map(|t| &t.textos)
                    )),
                }
            }
        }
    }
    assert!(celulas > 1000, "pouca célula para provar: {celulas}");
    assert!(
        perdidas.is_empty(),
        "{} de {celulas} perdidas:\n{}",
        perdidas.len(),
        perdidas[..perdidas.len().min(40)].join("\n")
    );
    assert!(onde.get("lista").copied().unwrap_or(0) * 20 < celulas, "quase tudo entra: {onde:?}");
    // O rodapé e o cabeçalho repetido não são gente.
    assert_eq!(
        conta(&b, "select count(*) from pacientes where nome ~ '^(Total|Nome|Paciente|Clínica)'").await,
        0
    );
}

async fn tem_consulta(b: &Banca) {
    sqlx::query(
        "insert into tipos_atendimento (clinica_id, id, nome, duracao_min) values ($1, $2, 'Consulta', 30)",
    )
    .bind(b.casas[0].id)
    .bind(Uuid::now_v7())
    .execute(&b.dono)
    .await
    .unwrap();
}

/// O banco da clínica escrito inteiro, para procurar nele.
async fn tudo(b: &Banca) -> String {
    sqlx::query_scalar(
        "select string_agg(t, E'\\n') from (select to_jsonb(p)::text as t from pacientes p union all select to_jsonb(f)::text from pacientes_ficha f \
         union all select to_jsonb(t)::text from trazidos t union all select to_jsonb(a)::text from alergias a \
         union all select to_jsonb(c)::text from compromissos c union all select to_jsonb(l)::text from lancamentos l) x",
    )
    .fetch_one(&b.dono)
    .await
    .unwrap()
}

/// Cada lista da mudança com colunas que ninguém conhece, e um número só dela em cada célula de texto: depois de entrar,
/// todos os números estão no banco, com o nome inteiro da coluna ao lado quando ela não tem campo.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_mudanca_inteira_nao_perde_celula(dono: PgPool) {
    let b = banca(dono).await;
    tem_consulta(&b).await;
    let mut s = Sorte(0x0A_11CE);
    let mut k = 100_000;
    // O que cada lista precisa ter, e o que ela costuma ter. O resto são colunas da casa de cada um.
    let listas: &[(&str, &[&str], &[&str])] = &[
        ("evolucoes", &["Data", "Evolução"], &["Profissional", "Hora", "CID", "Queixa"]),
        (
            "agenda",
            &["Data", "Hora", "Tipo"],
            &["Status", "Profissional", "Observação", "Telefone", "Convênio"],
        ),
        ("financeiro", &["Data", "Valor"], &["Descrição", "Forma", "Situação", "Nota fiscal"]),
        ("remedios", &["Medicamento"], &["Posologia", "Início"]),
        ("alergias", &["Alergia"], &["Reação", "Gravidade"]),
    ];
    let estranhas = ["Coluna da Bete", "Xyz", "Marcador azul", "Quem viu", "Lado", "2ª via", "Reserva"];
    let (mut celulas, mut perdidas) = (0, vec![]);
    for qual in 0..25 {
        let gente: Vec<(u32, String)> = (0..4)
            .map(|_| {
                k += 1;
                (k, format!("{} {} {}", s.um(NOMES), do_numero(k), s.um(SOBRENOMES)))
            })
            .collect();
        let mut fichas = String::from("Codigo;Nome;Celular;Coluna do Zeca\n");
        let mut espera: Vec<(String, Vec<String>)> = vec![];
        for (c, n) in &gente {
            k += 1;
            fichas += &format!("{c};{n};(11) 9{:04}-{:04};zeca {k}\n", 1000 + s.n(8999), k % 10_000);
            espera.push((format!("pacientes, {n}"), vec![format!("Coluna do Zeca: zeca {k}")]));
        }
        let mut arquivos: Vec<(String, String)> = vec![("pacientes.csv".into(), fichas)];
        for (nome, tem, talvez) in listas {
            let mut colunas: Vec<&str> = vec!["Codigo do Paciente", "Paciente"];
            colunas.extend(*tem);
            colunas.extend(talvez.iter().filter(|_| s.vez(2)));
            for _ in 0..=s.n(3) {
                let c = s.um(&estranhas);
                if !colunas.contains(&c) {
                    colunas.insert(2 + s.n(colunas.len() - 1), c);
                }
            }
            let mut csv = colunas.join(";") + "\n";
            for (i, (codigo, pessoa)) in gente.iter().enumerate() {
                let l: Vec<String> = colunas
                    .iter()
                    .map(|c| {
                        k += 1;
                        let (valor, acha) = match *c {
                            "Codigo do Paciente" => return codigo.to_string(),
                            "Paciente" => return pessoa.clone(),
                            "Data" if *nome == "agenda" => return mudanca::em(30 + qual),
                            "Data" | "Início" => return format!("{:02}/03/2021", 1 + s.n(28)),
                            "Hora" => return format!("{:02}:00", 8 + i * 2),
                            "Tipo" => return "Consulta".into(),
                            "Profissional" if *nome == "agenda" => return "Dra. Marina".into(),
                            "Valor" => return format!("{},50", 100 + s.n(900)),
                            "Status" => return "Confirmado".into(),
                            "Situação" => return "Pago".into(),
                            "Forma" => return "Pix".into(),
                            "Telefone" => {
                                let t = format!("9{:04}-{:04}", 1000 + s.n(8999), k % 10_000);
                                (format!("(11) {t}"), vec![t])
                            }
                            "Alergia" => (format!("substância {k}"), vec![k.to_string()]),
                            c if estranhas.contains(&c) => {
                                (format!("nota {k}"), vec![format!("{c}: nota {k}")])
                            }
                            _ => (format!("dito {k}"), vec![format!("dito {k}")]),
                        };
                        espera.push((format!("{nome}, {c}, {pessoa}"), acha));
                        valor
                    })
                    .collect();
                csv += &(l.join(";") + "\n");
            }
            arquivos.push((format!("{nome}.csv"), csv));
        }
        let pecas: Vec<(&str, &[u8])> = arquivos.iter().map(|a| (a.0.as_str(), a.1.as_bytes())).collect();
        let v = mudanca::solta(&b, &[("tudo.zip", &mudanca::pacote(&pecas))]).await;
        for p in v["partes"].as_array().unwrap() {
            assert_eq!(
                (p["contas"]["erro"].as_i64().unwrap_or(0), &p["faltam"]),
                (0, &json!([])),
                "{qual}: {p}\n{arquivos:?}"
            );
        }
        mudanca::passo(&b, &v, "confirmar", json!({ "outras": true }), "pronta").await;
        let t = tudo(&b).await;
        for (onde, acha) in espera {
            celulas += 1;
            if !acha.iter().all(|a| t.contains(a)) {
                perdidas.push(format!("{qual}, {onde}: {acha:?}"));
            }
        }
    }
    assert!(
        perdidas.is_empty(),
        "{} de {celulas} perdidas:\n{}",
        perdidas.len(),
        perdidas[..perdidas.len().min(40)].join("\n")
    );
}

/// A agenda da planilha simples: o que não é do horário vai na nota, ou fica fechado na ficha de quem vem.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_agenda_da_planilha_nao_perde_celula(dono: PgPool) {
    let b = banca(dono).await;
    tem_consulta(&b).await;
    for nome in ["Hilda Prado", "Ivo Lima", "Lia Reis"] {
        sqlx::query("insert into pacientes (clinica_id, id, nome) values ($1, $2, $3)")
            .bind(b.casas[0].id)
            .bind(Uuid::now_v7())
            .bind(nome)
            .execute(&b.dono)
            .await
            .unwrap();
    }
    let d = mudanca::em(15);
    let csv = format!(
        "Data;Hora;Paciente;Celular;Tipo;Profissional;Duração;Sala;Obs;Coluna da Bete;Motivo\n\
         {d};08:00;Hilda Prado;(41) 99999-0001;Consulta;Dra. Marina;00:30;2;não chamar pelo nome antigo;azul 7;F20\n\
         {d};08:15;Ivo Lima;(41) 99999-0003;Consulta;Dra. Marina;30;;;;\n\
         {d};09:00;Lia Reis;(41) 99999-0004;Consulta;Dra. Marina;meia hora;;;verde 8;retorno\n"
    );
    let v = envia(&b, "agenda", &csv).await;
    assert!(!v.to_string().contains("F20") && !v.to_string().contains("nome antigo"), "{v}");
    let v = passo(&b, &v, "conferir", json!({}), "conferida").await;
    let l = linhas(&b, &v, "erro").await;
    assert_eq!(l.iter().map(|l| l.0).collect::<Vec<_>>(), [3], "a prévia já diz qual horário bate: {l:?}");
    let v = passo(&b, &v, "confirmar", json!({ "outras": true }), "pronta").await;
    assert_eq!(v["contas"]["entrou"], 2, "promete o que entra: {v}");
    let t = tudo(&b).await;
    for x in [
        "não chamar pelo nome antigo",
        "Coluna da Bete: azul 7",
        "F20",
        "Coluna da Bete: verde 8",
        "meia hora",
        "99999-0001",
    ] {
        assert!(t.contains(x), "{x}: {t}");
    }
    let notas: Option<String> = sqlx::query_scalar("select string_agg(nota, ' ') from compromissos")
        .fetch_one(&b.dono)
        .await
        .unwrap();
    let notas = notas.unwrap_or_default();
    assert!(
        !notas.contains("F20") && !notas.contains("nome antigo") && !notas.contains("azul"),
        "a recepção lê a nota: {notas}"
    );
}

/// Cabeçalho em duas linhas, com a alergia embaixo da faixa. E a coluna que já diz de quê.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn faixa_em_cima_e_remedio_no_nome_nao_perdem_a_alergia(dono: PgPool) {
    let b = banca(dono).await;
    let csv = "Clínica Exemplo;;;;;;\n\
        Paciente;;Dados de saúde;;;Responsável;\n\
        Nome;Celular;Alergia;Medicamento;Alergia a látex;Nome;Telefone\n\
        Hilda Prado;(41) 99999-0001;Penicilina;Losartana;S;Otto Prado;(41) 99999-0002\n\
        Ivo Lima;(41) 99999-0003;mãe alérgica a dipirona, ele não;;N;;\n";
    let v = envia(&b, "pacientes", csv).await;
    assert_eq!(
        v["acima"],
        json!({ "linhas": 1, "textos": [] }),
        "a gerência sem prontuário só sabe quantas: {v}"
    );
    let v = passo(&b, &v, "conferir", json!({}), "conferida").await;
    passo(&b, &v, "confirmar", json!({}), "pronta").await;
    let l: Vec<(String, String)> = sqlx::query_as(
        "select p.nome, a.substancia from alergias a join pacientes p on p.id = a.paciente_id where a.trazida_de is not null order by 1, 2",
    )
    .fetch_all(&b.dono)
    .await
    .unwrap();
    assert_eq!(
        l,
        [("Hilda Prado", "Penicilina"), ("Hilda Prado", "látex")].map(|(a, b)| (a.to_owned(), b.to_owned()))
    );
    assert_eq!(conta(&b, "select count(*) from pacientes_ficha where responsavel_nome = 'Otto Prado' and responsavel_telefone = '(41) 99999-0002'").await, 1);
    assert_eq!(conta(&b, "select count(*) from trazidos where tipo = 'anotacao' and texto like '%Dados de saúde › Alergia a látex: N%'").await, 1);
    assert_eq!(conta(&b, "select count(*) from trazidos where tipo = 'anotacao' and texto like '%mãe alérgica a dipirona, ele não%'").await, 1);
    assert_eq!(conta(&b, "select count(*) from pacientes where nome = 'Paciente'").await, 0);
}

/// Pai e filho de mesmo nome e mesmo celular são duas fichas, e a alergia de um não vai para o outro. Sem o nascimento de um
/// deles, quem sabe é gente.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn pai_e_filho_de_mesmo_nome_sao_dois(dono: PgPool) {
    let b = banca(dono).await;
    let csv = "Nome;Nascimento;Celular;Alergia;Remédios\n\
        João Batista Prado;03/03/1950;(41) 99999-0001;;Varfarina\n\
        João Batista Prado;03/03/1982;(41) 99999-0001;AAS;\n\
        Lia Reis;;(41) 99999-0005;;\n\
        Lia Reis;05/05/1990;(41) 99999-0005;iodo;\n";
    let v = envia(&b, "pacientes", csv).await;
    let v = passo(&b, &v, "conferir", json!({}), "conferida").await;
    assert_eq!((&v["contas"]["nova"], &v["contas"]["mesmo_nome"]), (&json!(4), &json!(1)), "{v}");
    let v = passo(&b, &v, "confirmar", json!({ "outras": false }), "pronta").await;
    assert_eq!(v["contas"]["entrou"], 3, "{v}");
    let l: Vec<(String, Option<String>)> = sqlx::query_as(
        "select to_char(p.nascimento, 'YYYY'), string_agg(a.substancia, ',') from pacientes p left join alergias a on a.paciente_id = p.id \
         where p.nome = 'João Batista Prado' group by 1 order by 1",
    )
    .fetch_all(&b.dono)
    .await
    .unwrap();
    assert_eq!(l, [("1950".to_owned(), None), ("1982".to_owned(), Some("AAS".to_owned()))]);
    // O mesmo arquivo outra vez não troca um pelo outro.
    let v = envia(&b, "pacientes", csv).await;
    let v = passo(&b, &v, "conferir", json!({}), "conferida").await;
    passo(&b, &v, "confirmar", json!({ "outras": false }), "pronta").await;
    assert_eq!(conta(&b, "select count(*) from alergias a join pacientes p on p.id = a.paciente_id where extract(year from p.nascimento) = 1950").await, 0);
    assert_eq!(conta(&b, "select count(*) from pacientes where nome = 'João Batista Prado'").await, 2);
}

/// O que não é gente, o que é mais de uma pessoa, e a contagem que não é o número da casa.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn linha_de_relatorio_nao_vira_paciente(dono: PgPool) {
    let b = banca(dono).await;
    let csv = "Nº;Nome;Endereço;Celular;Grau de parentesco\n\
        1;Hilda Prado;Rua dos Goitacazes;(41) 99999-0001;filha\n\
        Nº;Nome;Endereço;Celular;Grau de parentesco\n\
        ;Médico: Dr. Hélio;;;\n\
        2;João, Maria e Pedro Tavares;Rua B, 7;(41) 99999-0002;\n\
        3;José da Costa e Silva;Rua C, 9;(41) 99999-0003;\n\
        ;Total de pacientes: 3;;;\n";
    let v = envia(&b, "pacientes", csv).await;
    let v = passo(&b, &v, "conferir", json!({}), "conferida").await;
    let fora: Vec<i64> = linhas(&b, &v, "erro").await.into_iter().map(|l| l.0).collect();
    assert_eq!(fora, [3, 4, 5, 7], "ficam na lista, com o motivo");
    passo(&b, &v, "confirmar", json!({}), "pronta").await;
    let l: Vec<(String, Option<String>)> = sqlx::query_as(
        "select p.nome, f.numero from pacientes p left join pacientes_ficha f on f.paciente_id = p.id where p.nome like 'Hilda%' or p.nome like 'José%' order by 1",
    )
    .fetch_all(&b.dono)
    .await
    .unwrap();
    assert_eq!(l, [("Hilda Prado".to_owned(), None), ("José da Costa e Silva".to_owned(), None)]);
    assert_eq!(
        conta(&b, "select count(*) from pacientes_ficha where responsavel_parentesco ilike 'filha'").await
            + conta(&b, "select count(*) from trazidos where texto like '%Grau de parentesco: filha%'").await,
        1
    );
}

/// A conta que deu erro no Excel fica escrita, e nunca é o nome de alguém. Nome em duas colunas é um nome só.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn erro_do_excel_fica_escrito_e_nome_em_duas_colunas_e_um(dono: PgPool) {
    let b = banca(dono).await;
    let csv = "Primeiro nome|Sobrenome|Nasc.|Celular\n\
        Hilda|Prado Zigue|02/03/1950|#REF!\n\
        #REF!||05/06/1960|(41) 99999-0002\n";
    let v = envia(&b, "pacientes", csv).await;
    let v = passo(&b, &v, "conferir", json!({}), "conferida").await;
    let fora = linhas(&b, &v, "erro").await;
    assert!(fora.len() == 1 && fora[0].1.contains("erro do Excel"), "{fora:?}");
    passo(&b, &v, "confirmar", json!({}), "pronta").await;
    let q = "select count(*) from pacientes p join trazidos t on t.paciente_id = p.id \
         where p.nome = 'Hilda Prado Zigue' and t.texto like '%Celular: #REF!%'";
    assert_eq!(conta(&b, q).await, 1);
}

/// Coluna de "S" e "N" não faz da linha de alguém o cabeçalho, e o que é da mãe ou da cuidadora não vira alergia da pessoa.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn linha_de_sim_e_nao_e_gente_e_a_alergia_da_mae_e_da_mae(dono: PgPool) {
    let b = banca(dono).await;
    let csv = "Nome;Diabetes;Asma;AIDS;Mãe alérgica?;Cuidadora\n\
        Hilda Prado;S;;N;sim, penicilina;Tonha Reis Lima\n\
        Ivo Lima;;S;;não;\n\
        Joana Moura;N;S;N;;\n\
        Otto Reis;N;N;N;;\n";
    let v = envia(&b, "pacientes", csv).await;
    assert_eq!(v["acima"]["linhas"], 0, "{v}");
    let v = passo(&b, &v, "conferir", json!({}), "conferida").await;
    assert_eq!(v["contas"]["nova"], 4, "{v}");
    passo(&b, &v, "confirmar", json!({}), "pronta").await;
    assert_eq!(conta(&b, "select count(*) from alergias where trazida_de is not null").await, 0);
    let q = "select count(*) from trazidos where tipo = 'anotacao' and texto like '%Diabetes: S%' \
         and texto like '%Mãe alérgica?: sim, penicilina%' and texto like '%Cuidadora: Tonha Reis Lima%'";
    assert_eq!(conta(&b, q).await, 1);
}

/// Cinco mil pessoas com CPF, e duzentas com o de outra: a conta do CPF repetido cabe no tempo do banco.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cinco_mil_com_cpf_entram_sem_passar_do_tempo(dono: PgPool) {
    let b = banca(dono).await;
    let cpf = |n: u32| {
        let mut d: Vec<u32> =
            format!("{:09}", 100_000_000 + n).bytes().map(|b| u32::from(b - b'0')).collect();
        for _ in 0..2 {
            let soma: u32 = d.iter().rev().zip(2..).map(|(x, p)| x * p).sum();
            d.push(match soma % 11 {
                0 | 1 => 0,
                r => 11 - r,
            });
        }
        d.iter().map(u32::to_string).collect::<String>()
    };
    let linhas_: String = (0..5000)
        .map(|i| {
            let (d, m) = (i % 28 + 1, i % 12 + 1);
            format!(
                "Hilda {};{d:02}/{m:02}/1960;{}\n",
                do_numero(i + 1),
                cpf(if i < 4800 { i } else { i - 4800 })
            )
        })
        .collect();
    let v = envia(&b, "pacientes", &format!("Nome;Nascimento;CPF\n{linhas_}")).await;
    let v = passo(&b, &v, "conferir", json!({}), "conferida").await;
    assert_eq!(
        (&v["contas"]["nova"], &v["contas"]["mesmo_nome"]),
        (&json!(5000), &json!(200)),
        "{}",
        v["contas"]
    );
}

/// A resposta da coluna estranha vale: alergia pergunta na receita, saúde fica fechada, cadastro abre, e o que tem cara de
/// saúde não abre nem dito cadastro. Sem resposta, não entra.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn coluna_estranha_pergunta_e_a_resposta_vale(dono: PgPool) {
    let b = banca(dono).await;
    let csv = "Nome;Empolou com;MUC;Prefere ser chamada;Ficha azul;Conversa\n\
        Hilda Prado;penicilina;Losartana 50;Dona Hilda;gosta de café;faz acompanhamento no CAPS\n";
    let v = envia(&b, "pacientes", csv).await;
    let c = v["colunas"].as_array().unwrap();
    let estranhas: Vec<&str> =
        c.iter().filter(|c| c["pergunta"] == true).map(|c| c["nome"].as_str().unwrap()).collect();
    assert!(estranhas.contains(&"Conversa") && estranhas.contains(&"Ficha azul"), "{v}");
    assert!(!v.to_string().contains("CAPS"), "quem não vê prontuário não lê o texto: {v}");
    let v = passo(&b, &v, "conferir", json!({}), "conferida").await;
    let rota = format!("/importacoes/{}/confirmar", v["id"].as_str().unwrap());
    let (st, r) = b.pede(0, G, "POST", &rota, Some(json!({ "versao": v["versao"] }))).await;
    assert_eq!((st, codigo(&r)), (S::CONFLICT, "coluna_sem_resposta"));
    let colunas = json!(["nome", "alergias", "remedios", "cadastro", "saude", "cadastro"]);
    let v = passo(&b, &v, "conferir", json!({ "colunas": colunas }), "conferida").await;
    let (st, r) = b.pede(0, G, "POST", &rota, Some(json!({ "versao": v["versao"] }))).await;
    assert_eq!(st, S::ACCEPTED, "{r}");
    ate(&b, &v["id"], "pronta").await;
    assert_eq!(conta(&b, "select count(*) from alergias where substancia = 'penicilina'").await, 1);
    let l: Vec<(String, String)> = sqlx::query_as("select tipo, texto from trazidos order by tipo, texto")
        .fetch_all(&b.dono)
        .await
        .unwrap();
    let acha = |tipo: &str, x: &str| l.iter().any(|l| l.0 == tipo && l.1.contains(x));
    assert!(acha("remedio", "Losartana 50") && acha("anotacao", "Ficha azul: gosta de café"), "{l:?}");
    assert!(acha("cadastro", "Prefere ser chamada: Dona Hilda"), "{l:?}");
    assert!(acha("anotacao", "Conversa: faz acompanhamento no CAPS") && !acha("cadastro", "CAPS"), "{l:?}");
    // A recepção abre a ficha e lê só o do cadastro.
    let p: Uuid = sqlx::query_scalar("select id from pacientes where nome = 'Hilda Prado'")
        .fetch_one(&b.dono)
        .await
        .unwrap();
    for rota in
        ["ficha", "trazidos", "trazidos?tipo=cadastro", "trazidos?tipo=anotacao", "trazidos?tipo=remedio"]
    {
        for cargo in [R, P] {
            let (st, v) = b.pede(0, cargo, "GET", &format!("/pacientes/{p}/{rota}"), None).await;
            let t = v.to_string();
            let de_saude = ["CAPS", "café", "Losartana", "penicilina"].iter().any(|x| t.contains(x));
            assert!(cargo == P && st == S::OK || cargo == R && !de_saude, "{rota} {st}: {v}");
            if cargo == P && rota == "trazidos" {
                assert!(de_saude, "quem vê prontuário lê tudo: {v}");
            }
        }
    }
}

/// Planilha de um mês por aba: mais de cem abas entram todas.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn mais_de_cem_abas_entram_todas(dono: PgPool) {
    let b = banca(dono).await;
    let mut pecas: Vec<(String, String)> = vec![];
    let (mut abas, mut rels) = (String::new(), String::new());
    for i in 1..=300 {
        abas += &format!("<sheet name=\"M{i}\" sheetId=\"{i}\" r:id=\"r{i}\"/>");
        rels += &format!("<Relationship Id=\"r{i}\" Target=\"worksheets/sheet{i}.xml\"/>");
        let c = |t: &str| format!("<c t=\"inlineStr\"><is><t>{t}</t></is></c>");
        pecas.push((
            format!("xl/worksheets/sheet{i}.xml"),
            format!(
                "<worksheet><sheetData><row>{}{}</row><row>{}{}</row></sheetData></worksheet>",
                c("Nome"),
                c("Celular"),
                c(&format!("Ana {} Souza", do_numero(i))),
                c(&format!("(11) 90000-{i:04}"))
            ),
        ));
    }
    pecas.push((
        "xl/workbook.xml".into(),
        format!("<workbook xmlns:r=\"r\"><sheets>{abas}</sheets></workbook>"),
    ));
    pecas.push(("xl/_rels/workbook.xml.rels".into(), format!("<Relationships>{rels}</Relationships>")));
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    for (nome, texto) in &pecas {
        z.start_file(nome, zip::write::SimpleFileOptions::default()).unwrap();
        std::io::Write::write_all(&mut z, texto.as_bytes()).unwrap();
    }
    let (st, _, v) = b
        .pede_arquivo(
            0,
            G,
            "POST",
            "/importacoes/enviar?tipo=pacientes&nome=meses.xlsx",
            z.finish().unwrap().into_inner(),
        )
        .await;
    let v: Value = serde_json::from_slice(&v).unwrap();
    assert_eq!((st, &v["total"]), (S::CREATED, &json!(300)), "{v}");
    assert!(v["abas"].as_array().unwrap().iter().all(|a| a["fora"].is_null()), "{v}");
    let v = passo(&b, &v, "conferir", json!({}), "conferida").await;
    let v = passo(&b, &v, "confirmar", json!({}), "pronta").await;
    assert_eq!(v["contas"]["entrou"], 300);
    passo(&b, &v, "desfazer", json!({ "pin": PIN, "motivo": "lista errada" }), "desfeita").await;
}
