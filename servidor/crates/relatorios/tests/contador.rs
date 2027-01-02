#![allow(clippy::unwrap_used)]
use std::{collections::HashMap, io::Read as _};

use apoio::{Banca, CARGOS, PIN};
use axum::http::{StatusCode as S, header};
use nucleo::{Cargo, novo_id};
use serde_json::{Value, json};
use sqlx::PgPool;

const MES: &str = "2026-11";
const CHAVE: &str = "35503082212345678000195000000000000012611000000001";

async fn banca(dono: PgPool) -> Banca {
    Banca::nova(dono, relatorios::rotas().merge(financeiro::rotas())).await
}

async fn roda(b: &Banca, n: usize, sql: &'static str) {
    let c = &b.casas[n];
    sqlx::query(sql)
        .bind(c.id)
        .bind(c.paciente)
        .bind(c.pessoas[&Cargo::Financeiro].id)
        .bind(c.profissional)
        .execute(&b.dono)
        .await
        .unwrap();
}

/// Novembro fechado: Pix, cartão com taxa, aluguel, uma devolução, um pagamento cancelado, contas em aberto, dois
/// recibos, notas e um repasse. As bordas do mês ficam de fora.
async fn mes_cheio(b: &Banca, n: usize) {
    for sql in [
        "insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, taxa, forma, vence_em, dia, confirmado_em, \
           confirmado_por, paciente_id, criado_por) \
         select $1, gen_random_uuid(), t, s, d, k, v, x, f, q::date, q::date, case when s = 'confirmado' then q::timestamptz end, \
           case when s = 'confirmado' then $3 end, case when t = 'entrada' then $2 end, $3 \
         from (values ('entrada', 'confirmado', '=1+1;Consulta', 'atendimentos', 30000, 0, 'pix', '2026-11-01'), \
           ('entrada', 'confirmado', 'Fisioterapia', 'atendimentos', 20000, 600, 'credito', '2026-11-30'), \
           ('saida', 'confirmado', 'Aluguel', 'aluguel', 15000, 0, 'pix', '2026-11-10'), \
           ('entrada', 'previsto', 'Retorno', 'atendimentos', 7000, 0, null, '2026-11-20'), \
           ('saida', 'previsto', 'Luz', 'contas', 900, 0, null, '2026-11-21'), \
           ('entrada', 'confirmado', 'Fora', 'outros', 1, 0, 'pix', '2026-10-31'), \
           ('entrada', 'confirmado', 'Fora', 'outros', 1, 0, 'pix', '2026-12-01')) y(t, s, d, k, v, x, f, q) \
         where $4::uuid is not null",
        "insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, forma, vence_em, dia, confirmado_em, \
           confirmado_por, paciente_id, criado_por, estorno_de) \
         select $1, gen_random_uuid(), 'saida', 'confirmado', 'Devolução: Consulta', 'devolucoes', 4000, 'pix', '2026-11-05', \
           '2026-11-05', '2026-11-05 12:00-03', $3, $2, $3, id from lancamentos where clinica_id = $1 and valor = 30000 and $4::uuid is not null",
        "insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, forma, vence_em, dia, confirmado_em, \
           confirmado_por, cancelado_em, cancelado_por, cancelado_motivo, paciente_id, criado_por) \
         select $1, gen_random_uuid(), 'entrada', 'cancelado', 'Consulta em dobro', 'atendimentos', 30000, 'pix', '2026-11-03', \
           '2026-11-03', '2026-11-03 12:00-03', $3, '2026-11-04 12:00-03', $3, 'Lançado duas vezes', $2, $3 where $4::uuid is not null",
        "insert into recibos (clinica_id, id, tipo, ano, numero, paciente_id, pagador, pagador_cpf, valor, pago_em, dados, emitido_por) \
         select $1, gen_random_uuid(), 'recibo', 2026, 1, $2, 'Nair Coelho', '01234567890', 30000, '2026-11-01', '{}', $3 where $4::uuid is not null",
        "insert into recibo_lancamentos (clinica_id, recibo_id, lancamento_id, valor) \
         select $1, r.id, l.id, 30000 from recibos r, lancamentos l where r.clinica_id = $1 and l.clinica_id = $1 and l.valor = 30000 \
           and l.situacao = 'confirmado' and $2::uuid is not null and $3::uuid is not null and $4::uuid is not null",
        "insert into repasse_fechamentos (clinica_id, id, profissional_id, mes, total, resumo, resumo_hash, fechado_por) \
         select $1, gen_random_uuid(), $4, '2026-11-01', 12000, '{\"produzido\": 50000, \"nao_entrou\": 0, \"retido\": 0, \"descontos\": 600, \
           \"base\": 49400, \"repasse\": 12000, \"fica\": 37400, \"ajuste\": 0, \"a_receber\": 12000, \"linhas\": 2}', '\\x01', $3 \
         where $2::uuid is not null",
    ] {
        roda(b, n, sql).await;
    }
}

/// A nota nasce rascunho e anda: o banco não aceita que ela pule.
async fn nota(b: &Banca, ambiente: i16, chave: Option<&str>, situacao: &str) {
    let c = &b.casas[0];
    let id = novo_id();
    let mut tx = b.dono.begin().await.unwrap();
    sqlx::query("set local session_replication_role = replica").execute(&mut *tx).await.unwrap();
    sqlx::query(
        "insert into notas (clinica_id, id, situacao, ambiente, serie, numero, paciente_id, tomador, valor, competencia, descricao, \
           chave, numero_nfse, emitida_em, criada_por) \
         values ($1, $2, $3, $4, 1, (select count(*) + 1 from notas), $5, '{\"nome\": \"Nair Coelho\", \"documento\": \"01234567890\"}', \
           20000, '2026-11-30', 'Serviços de saúde', $6, case when $6::text is not null then '77' end, \
           case when $6::text is not null then '2026-11-30 15:00-03'::timestamptz end, $7)",
    )
    .bind(c.id)
    .bind(id)
    .bind(situacao)
    .bind(ambiente)
    .bind(c.paciente)
    .bind(chave)
    .bind(c.pessoas[&Cargo::Financeiro].id)
    .execute(&mut *tx)
    .await
    .unwrap();
    if chave.is_some() {
        sqlx::query("insert into nota_arquivos (clinica_id, nota_id, tipo, xml) values ($1, $2, 'nfse', $3)")
            .bind(c.id)
            .bind(id)
            .bind(format!(
                "<NFSe><ambiente>{ambiente}</ambiente><valores><vISSQN>10.00</vISSQN></valores><IBSCBS><totCIBS>\
                 <gIBS><vIBSTot>0.20</vIBSTot></gIBS><gCBS><vCBS>1.80</vCBS></gCBS></totCIBS></IBSCBS><DPS/></NFSe>"
            ))
            .execute(&mut *tx)
            .await
            .unwrap();
    }
    tx.commit().await.unwrap();
}

async fn baixa(b: &Banca, n: usize, c: Cargo, mes: &str) -> (String, HashMap<String, Vec<u8>>) {
    let corpo = json!({ "mes": mes, "pin": PIN }).to_string().into_bytes();
    let (st, h, bytes) = b.pede_arquivo(n, c, "POST", "/contador", corpo).await;
    assert_eq!(st, S::OK, "{}", String::from_utf8_lossy(&bytes));
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut v = HashMap::new();
    for i in 0..z.len() {
        let mut f = z.by_index(i).unwrap();
        let mut t = vec![];
        f.read_to_end(&mut t).unwrap();
        v.insert(f.name().unwrap().into_owned(), t);
    }
    (h[header::CONTENT_DISPOSITION].to_str().unwrap().to_owned(), v)
}

fn texto(z: &HashMap<String, Vec<u8>>, nome: &str) -> String {
    String::from_utf8(z[nome].clone()).unwrap()
}

/// Uma coluna do arquivo, linha a linha.
fn coluna(csv: &str, nome: &str) -> Vec<String> {
    let mut l = csv.trim_start_matches('\u{feff}').lines();
    let i = l.next().unwrap().split(';').position(|c| c == nome).unwrap();
    // Campo entre aspas tem ponto e vírgula por dentro.
    let campos = |l: &str| {
        let (mut v, mut aspas) = (vec![String::new()], false);
        for c in l.chars() {
            match c {
                '"' => aspas = !aspas,
                ';' if !aspas => v.push(String::new()),
                c => v.last_mut().unwrap().push(c),
            }
        }
        v
    };
    l.map(|l| campos(l).swap_remove(i)).collect()
}

/// Dinheiro do arquivo em centavos.
fn centavos(csv: &str, nome: &str) -> Vec<i64> {
    coluna(csv, nome).iter().map(|v| v.replace(',', "").parse().unwrap_or(0)).collect()
}

/// Soma uma coluna de dinheiro do arquivo, como o contador faria.
fn soma(csv: &str, nome: &str) -> i64 {
    centavos(csv, nome).iter().sum()
}

/// O arquivo do caixa junto por uma coluna, do jeito que a tela mostra: a maior primeiro.
fn junta(csv: &str, nome: &str) -> Value {
    let mut v: HashMap<String, (i64, i64, i64)> = HashMap::new();
    let (e, s) = (centavos(csv, "Entrou"), centavos(csv, "Saiu"));
    for (i, k) in coluna(csv, nome).into_iter().enumerate() {
        let x = v.entry(k).or_default();
        *x = (x.0 + 1, x.1 + e[i], x.2 + s[i]);
    }
    let mut v: Vec<_> = v.into_iter().collect();
    v.sort_by_key(|(k, x)| (-(x.1 + x.2), k.clone()));
    v.into_iter()
        .map(|(nome, (quantos, entrou, saiu))| {
            json!({ "nome": nome, "quantos": quantos, "entrou": entrou, "saiu": saiu })
        })
        .collect()
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn os_totais_da_pasta_sao_os_do_caixa(dono: PgPool) {
    let b = banca(dono).await;
    mes_cheio(&b, 0).await;
    mes_cheio(&b, 1).await;
    let (st, p) = b.pede(0, Cargo::Financeiro, "GET", &format!("/contador?mes={MES}"), None).await;
    assert_eq!(st, S::OK, "{p}");
    let caixa = b.pede(0, Cargo::Financeiro, "GET", "/caixa?de=2026-11-01&ate=2026-11-30", None).await.1;
    let s = &caixa["somas"];
    assert_eq!((&s["entrou"], &s["saiu"]), (&json!(50000), &json!(19000)), "{caixa}");
    for k in ["entrou", "saiu", "taxas", "a_entrar", "a_sair"] {
        assert_eq!(p[k], s[k], "{k}");
    }
    assert_eq!((&p["sobra"], &p["corre"]), (&json!(30400), &json!(false)));
    // Cada quebra soma o mesmo todo.
    for q in ["formas", "categorias"] {
        for k in ["entrou", "saiu"] {
            let t: i64 = p[q].as_array().unwrap().iter().map(|f| f[k].as_i64().unwrap()).sum();
            assert_eq!(json!(t), s[k], "{q} {k}");
        }
    }
    let (_, z) = baixa(&b, 0, Cargo::Financeiro, MES).await;
    let c = texto(&z, "caixa.csv");
    for (coluna, k) in [("Entrou", "entrou"), ("Saiu", "saiu"), ("Taxa", "taxas")] {
        assert_eq!(json!(soma(&c, coluna)), s[k], "{coluna}: {c}");
    }
    // O banco soma para a tela, e o arquivo leva as linhas: forma a forma, os dois dizem o mesmo.
    assert_eq!((&p["formas"], &p["categorias"]), (&junta(&c, "Forma"), &junta(&c, "Categoria")), "{c}");
    let a = texto(&z, "em-aberto.csv");
    assert_eq!((soma(&a, "Falta entrar"), soma(&a, "Falta sair")), (7000, 900));
    let falta: Vec<(&str, i64, &Value)> = p["falta"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| (f["id"].as_str().unwrap(), f["quantos"].as_i64().unwrap(), &f["valor"]))
        .collect();
    assert_eq!(
        falta,
        [
            ("sem_confirmar_entrada", 1, &json!(7000)),
            ("sem_confirmar_saida", 1, &json!(900)),
            ("sem_papel", 1, &json!(20000)),
        ]
    );
}

/// O CNPJ passou a valer no meio do mês: cada linha diz onde o dinheiro entrou, e o resumo soma os dois.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_pasta_separa_o_que_entrou_no_cpf_do_cnpj(dono: PgPool) {
    let b = banca(dono).await;
    mes_cheio(&b, 0).await;
    let p = b.pede(0, Cargo::Financeiro, "GET", &format!("/contador?mes={MES}"), None).await.1;
    assert_eq!(p["documentos"], json!([]), "um documento só não se separa");
    sqlx::query("update clinicas set cnpj = '11222333000181' where id = $1")
        .bind(b.casas[0].id)
        .execute(&b.dono)
        .await
        .unwrap();
    sqlx::query(
        "insert into clinica_ficha (clinica_id, recebe) values ($1, '[{\"desde\": null, \"cnpj\": null}, \
           {\"desde\": \"2026-11-15\", \"cnpj\": \"11222333000181\"}]') \
         on conflict (clinica_id) do update set recebe = excluded.recebe",
    )
    .bind(b.casas[0].id)
    .execute(&b.dono)
    .await
    .unwrap();
    let p = b.pede(0, Cargo::Financeiro, "GET", &format!("/contador?mes={MES}"), None).await.1;
    // A devolução do dia 5 é do pagamento no CPF. O aluguel não entrou em lugar nenhum.
    assert_eq!(
        p["documentos"],
        json!([{ "nome": "CPF", "quantos": 2, "entrou": 30000, "saiu": 4000 },
            { "nome": "CNPJ 11.222.333/0001-81", "quantos": 1, "entrou": 20000, "saiu": 0 }])
    );
    let (_, z) = baixa(&b, 0, Cargo::Financeiro, MES).await;
    let c = texto(&z, "caixa.csv");
    let fim = |t: &str| c.lines().find(|l| l.contains(t)).unwrap().rsplit(';').next().unwrap().to_owned();
    assert!(c.lines().next().unwrap().ends_with(";CPF ou CNPJ em que entrou"), "{c}");
    assert_eq!(fim("Fisioterapia"), "CNPJ 11.222.333/0001-81");
    assert!(fim(";Consulta").starts_with("CPF de ") && !fim(";Consulta").contains("000."), "{c}");
    assert_eq!(fim("Aluguel"), "");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_pasta_abre_na_planilha_e_leva_so_nota_de_verdade(dono: PgPool) {
    let b = banca(dono).await;
    mes_cheio(&b, 0).await;
    nota(&b, 1, Some(CHAVE), "emitida").await;
    nota(&b, 2, Some(&CHAVE.replace("0000000001", "0000000002")), "emitida").await;
    nota(&b, 1, None, "recusada").await;
    let (nome, z) = baixa(&b, 0, Cargo::Gerencia, MES).await;
    assert_eq!(nome, "attachment; filename=\"pasta-do-contador-lumiar-2026-11.zip\"");
    let mut nomes: Vec<&str> = z.keys().map(String::as_str).collect();
    nomes.sort_unstable();
    let xml = format!("notas/{CHAVE}.xml");
    assert_eq!(
        nomes,
        [
            "LEIA-ME.txt",
            "caixa.csv",
            "em-aberto.csv",
            "estornos.csv",
            "notas.csv",
            &xml,
            "recibos.csv",
            "repasses.csv",
            "resumo.pdf"
        ]
    );
    assert!(z["resumo.pdf"].starts_with(b"%PDF-"));
    assert!(texto(&z, &xml).contains("<ambiente>1<"));
    let c = texto(&z, "caixa.csv");
    assert!(c.starts_with("\u{feff}Dia;Entrada ou saída;"), "{c}");
    assert!(
        c.contains("01/11/2026;Entrada;\"'=1+1;Consulta\";Atendimentos;Nair Coelho;"),
        "fórmula desarmada: {c}"
    );
    // O ano do recibo é o do dia em que ele saiu, no fuso da clínica, e não o do pagamento.
    let ano: i32 = sqlx::query_scalar(
        "select extract(year from emitido_em at time zone 'America/Sao_Paulo')::int from recibos where clinica_id = $1",
    )
    .bind(b.casas[0].id)
    .fetch_one(&b.dono)
    .await
    .unwrap();
    assert!(c.contains(&format!(";300,00;;0,00;1 de {ano};;")), "{c}");
    let r = texto(&z, "recibos.csv");
    assert!(r.contains("012.345.678-90") && r.contains(";300,00;Vale;"), "{r}");
    let n = texto(&z, "notas.csv");
    assert_eq!(n.lines().count(), 2, "a de teste e a recusada ficam de fora: {n}");
    assert!(n.contains("3550 3082"), "a chave não vira número: {n}");
    assert!(n.contains(";CBS;IBS;ISS retido pela empresa") && n.contains(";1,80;0,20;"), "{n}");
    let e = texto(&z, "estornos.csv");
    assert!(
        e.contains("Devolução;") && e.contains("Entrada cancelada;") && e.contains("Lançado duas vezes"),
        "{e}"
    );
    assert!(
        texto(&z, "repasses.csv").contains("Dra. Marina Falcão;500,00;0,00;6,00;494,00;120,00;0,00;120,00")
    );
    let p = b.pede(0, Cargo::Gerencia, "GET", &format!("/contador?mes={MES}"), None).await.1;
    assert!(p["falta"].to_string().contains("nota_recusada"), "{p}");
    // Quantas linhas a tela promete é quantas o arquivo leva.
    for (id, linhas) in p["arquivos"].as_array().unwrap().iter().map(|a| (&a["id"], &a["linhas"])) {
        assert_eq!(*linhas, texto(&z, &format!("{}.csv", id.as_str().unwrap())).lines().count() - 1, "{id}");
    }
    // Ler não fica no histórico; levar embora fica.
    let d: Vec<Value> = sqlx::query_scalar("select detalhe from auditoria where acao = 'baixou_pasta'")
        .fetch_all(&b.dono)
        .await
        .unwrap();
    assert_eq!(d, [json!({ "mes": MES, "linhas": 4 + 2 + 1 + 2 + 1 + 1 })]);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn so_quem_cuida_do_dinheiro_e_com_o_pin(dono: PgPool) {
    let b = banca(dono).await;
    let ver = format!("/contador?mes={MES}");
    let pede = async |c: Cargo, corpo: Value| {
        let (st, r) = b.pede(0, c, "POST", "/contador", Some(corpo)).await;
        (st, r["erro"]["codigo"].as_str().unwrap_or_default().to_owned())
    };
    for c in CARGOS {
        let pode = matches!(c, Cargo::Financeiro | Cargo::Gerencia);
        let espera = if pode { S::OK } else { S::FORBIDDEN };
        assert_eq!(b.pede(0, c, "GET", &ver, None).await.0, espera, "{c:?}");
        assert_eq!(pede(c, json!({ "mes": MES, "pin": PIN })).await.0, espera, "{c:?}");
    }
    let f = Cargo::Financeiro;
    assert_eq!(pede(f, json!({ "mes": MES, "pin": "0000" })).await.1, "pin_errado");
    for mau in ["2026-13", "x", "2099-01"] {
        assert_eq!(
            b.pede(0, f, "GET", &format!("/contador?mes={mau}"), None).await.0,
            S::UNPROCESSABLE_ENTITY,
            "{mau}"
        );
        assert_eq!(pede(f, json!({ "mes": mau, "pin": PIN })).await.1, "periodo_invalido", "{mau}");
    }
    sqlx::query(
        "insert into modulos_clinica (clinica_id, modulo, estado) values ($1, 'pasta_contador', 'desligado')",
    )
    .bind(b.casas[0].id)
    .execute(&b.dono)
    .await
    .unwrap();
    b.app.esquece(b.casas[0].id).await;
    assert_eq!(pede(f, json!({ "mes": MES, "pin": PIN })).await, (S::FORBIDDEN, "modulo_desligado".into()));
    assert_eq!(b.pede(0, f, "GET", &ver, None).await.0, S::FORBIDDEN);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn nada_do_vizinho_entra_na_pasta(dono: PgPool) {
    let b = banca(dono).await;
    mes_cheio(&b, 1).await;
    let p = b.pede(0, Cargo::Gerencia, "GET", &format!("/contador?mes={MES}"), None).await.1;
    assert_eq!((&p["entrou"], &p["saiu"], &p["falta"]), (&json!(0), &json!(0), &json!([])), "{p}");
    let (_, z) = baixa(&b, 0, Cargo::Gerencia, MES).await;
    let mut nomes: Vec<&str> = z.keys().map(String::as_str).collect();
    nomes.sort_unstable();
    assert_eq!(nomes, ["LEIA-ME.txt", "resumo.pdf"], "mês vazio não leva planilha em branco");
    assert!(texto(&z, "LEIA-ME.txt").contains("Sem nada neste mês"));
    // O token de uma casa não abre a outra.
    let t = &b.casas[1].pessoas[&Cargo::Gerencia].token;
    assert_eq!(
        b.pede_com("lumiar", Some(t), "GET", &format!("/contador?mes={MES}"), None).await.0,
        S::UNAUTHORIZED
    );
}

/// Só fica fora o que já veio pago do sistema de antes. O que chegou em aberto e se pagou aqui pede papel como os outros.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_conta_trazida_e_paga_aqui_pede_papel(dono: PgPool) {
    let b = banca(dono).await;
    mes_cheio(&b, 0).await;
    roda(
        &b,
        0,
        "with i as (insert into importacoes (clinica_id, id, tipo, arquivo, colunas, total, criada_por) \
             values ($1, gen_random_uuid(), 'pacientes', 'contas.csv', '[]', 2, $3) returning id) \
         insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, forma, vence_em, dia, confirmado_em, \
             confirmado_por, paciente_id, criado_por, trazido_de, trazida_linha) \
         select $1, gen_random_uuid(), 'entrada', 'confirmado', 'Trazida', 'atendimentos', v, 'pix', '2026-11-12', '2026-11-12', q, $3, $2, $3, i.id, n \
         from i, (values (1, 11000, '2026-11-12 12:00-03'::timestamptz), (2, 13000, '2026-11-12 12:34:56-03')) y(n, v, q) \
         where $4::uuid is not null",
    )
    .await;
    assert_eq!(sem_papel(&b).await, (2, 33_000));
}

/// O crédito que já estava num recibo paga outra conta, e o recibo dele é o dela.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_conta_paga_com_credito_que_tem_recibo_nao_pede_outro(dono: PgPool) {
    let b = banca(dono).await;
    mes_cheio(&b, 0).await;
    roda(
        &b,
        0,
        "insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, forma, vence_em, dia, confirmado_em, \
             confirmado_por, paciente_id, criado_por, veio_de, recibo_de) \
         select $1, gen_random_uuid(), 'entrada', 'confirmado', 'Retorno', 'atendimentos', 5000, 'pix', '2026-11-20', '2026-11-20', \
             '2026-11-20 12:00-03', $3, $2, $3, k.lancamento_id, k.recibo_id \
         from recibo_lancamentos k where k.clinica_id = $1 and $4::uuid is not null",
    )
    .await;
    assert_eq!(sem_papel(&b).await, (1, 20_000));
    let (_, z) = baixa(&b, 0, Cargo::Gerencia, MES).await;
    let c = texto(&z, "caixa.csv");
    let (oque, recibo) = (coluna(&c, "Descrição"), coluna(&c, "Recibo"));
    let i = oque.iter().position(|x| x == "Retorno").unwrap();
    assert!(!recibo[i].is_empty(), "{c}");
}

/// O que voltou inteiro não pede papel, e o que voltou em parte pede só o que ficou.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_que_foi_devolvido_nao_pede_papel(dono: PgPool) {
    let b = banca(dono).await;
    mes_cheio(&b, 0).await;
    let antes = sem_papel(&b).await;
    roda(
        &b,
        0,
        "with l as (insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, forma, vence_em, dia, confirmado_em, \
             confirmado_por, paciente_id, criado_por) \
           select $1, gen_random_uuid(), 'entrada', 'confirmado', 'Consulta', 'atendimentos', v, 'pix', '2026-11-18', '2026-11-18', '2026-11-18 12:00-03', $3, $2, $3 \
           from (values (30000), (40000)) x(v) where $4::uuid is not null returning *) \
         insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, forma, vence_em, dia, confirmado_em, \
             confirmado_por, paciente_id, criado_por, estorno_de) \
         select clinica_id, gen_random_uuid(), 'saida', 'confirmado', 'Devolução', categoria, 30000, forma, dia, dia, confirmado_em, confirmado_por, \
             paciente_id, criado_por, id from l",
    )
    .await;
    assert_eq!(sem_papel(&b).await, (antes.0 + 1, antes.1 + 10_000));
}

async fn sem_papel(b: &Banca) -> (i64, i64) {
    let (_, v) = b.pede(0, Cargo::Gerencia, "GET", &format!("/contador?mes={MES}"), None).await;
    let f = v["falta"].as_array().unwrap().iter().find(|f| f["id"] == "sem_papel").unwrap();
    (f["quantos"].as_i64().unwrap(), f["valor"].as_i64().unwrap())
}
