//! A mudança inteira, do arquivo solto até a prova e a volta. Todo nome daqui é inventado.
use std::{
    fmt::Write as _,
    io::{Cursor, Write as _},
    time::Duration,
};

use apoio::{Banca, PIN};
use axum::http::StatusCode as S;
use nucleo::Cargo;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;
use zip::{ZipWriter, write::SimpleFileOptions};

use crate::{E, F, G, P, R, banca, codigo, erro};

const MB: usize = 1 << 20;
const JPG: &[u8] = b"\xff\xd8\xff\xe0 uma foto de mentira";
const PDF: &[u8] = b"%PDF-1.4 um exame de mentira";

pub fn pacote(pecas: &[(&str, &[u8])]) -> Vec<u8> {
    let mut z = ZipWriter::new(Cursor::new(vec![]));
    for (nome, b) in pecas {
        z.start_file(*nome, SimpleFileOptions::default()).unwrap();
        z.write_all(b).unwrap();
    }
    z.finish().unwrap().into_inner()
}
async fn conta(b: &Banca, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(&b.dono).await.unwrap()
}
async fn vai(b: &Banca, metodo: &str, rota: &str, corpo: Option<Value>, st: S) -> Value {
    let (s, v) = b.pede(0, G, metodo, rota, corpo).await;
    assert_eq!(s, st, "{metodo} {rota}: {v}");
    v
}
fn id(v: &Value) -> &str {
    v["id"].as_str().unwrap()
}
async fn ate(b: &Banca, m: &str, situacao: &str) -> Value {
    for i in 0..1500 {
        let v = vai(b, "GET", &format!("/mudancas/{m}"), None, S::OK).await;
        if v["situacao"] == situacao {
            return v;
        }
        tokio::time::sleep(Duration::from_millis(if i < 100 { 20 } else { 500 })).await;
    }
    panic!(
        "não chegou em {situacao}: {}",
        vai(b, "GET", &format!("/mudancas/{m}"), None, S::OK).await["situacao"]
    );
}
/// Solta os arquivos e espera a conferência.
pub async fn solta(b: &Banca, arquivos: &[(&str, &[u8])]) -> Value {
    let m = vai(b, "POST", "/mudancas", Some(json!({ "fonte": "Sistema de Teste" })), S::CREATED).await;
    let m = id(&m).to_owned();
    let l: Vec<Value> = arquivos
        .iter()
        .map(|a| json!({ "id": Uuid::now_v7(), "caminho": a.0, "tamanho": a.1.len() }))
        .collect();
    vai(b, "POST", &format!("/mudancas/{m}/arquivos"), Some(json!({ "arquivos": l })), S::CREATED).await;
    for (a, l) in arquivos.iter().zip(&l) {
        for (n, p) in a.1.chunks(4 * MB).enumerate() {
            let rota = format!("/mudancas/{m}/enviar?arquivo={}&n={}", id(l), n * 4);
            let (st, _, r) = b.pede_arquivo(0, G, "POST", &rota, p.to_vec()).await;
            assert_eq!(st, S::OK, "{}", String::from_utf8_lossy(&r));
        }
    }
    let v = vai(b, "GET", &format!("/mudancas/{m}"), None, S::OK).await;
    vai(b, "POST", &format!("/mudancas/{m}/ler"), Some(json!({ "versao": v["versao"] })), S::ACCEPTED).await;
    ate(b, &m, "conferida").await
}
pub async fn passo(b: &Banca, v: &Value, qual: &str, mut corpo: Value, chega: &str) -> Value {
    corpo["versao"] = v["versao"].clone();
    if qual == "confirmar" && corpo.get("guardar").is_none() {
        corpo["guardar"] = json!(true);
    }
    vai(b, "POST", &format!("/mudancas/{}/{qual}", id(v)), Some(corpo), S::ACCEPTED).await;
    ate(b, id(v), chega).await
}
pub fn parte<'a>(v: &'a Value, tipo: &str) -> &'a Value {
    v["partes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["tipo"] == tipo)
        .unwrap_or_else(|| panic!("sem {tipo}: {}", v["partes"]))
}
async fn porques(b: &Banca, parte: &Value, situacao: &str) -> Vec<String> {
    let l =
        vai(b, "GET", &format!("/importacoes/{}/linhas?situacao={situacao}", id(parte)), None, S::OK).await;
    l["itens"].as_array().unwrap().iter().map(|l| l["porque"].as_str().unwrap_or("").to_owned()).collect()
}
pub fn em(dias: i64) -> String {
    let d = (time::OffsetDateTime::now_utc() + time::Duration::days(dias)).date();
    format!("{:02}/{:02}/{}", d.day(), u8::from(d.month()), d.year())
}

/// O sistema antigo inteiro, com o que costuma dar errado.
fn antigo(mais: bool) -> Vec<u8> {
    let mut pacientes = String::from(
        "Codigo;Nome;CPF;Nascimento;Celular;Convênio;Alergias;Medicamentos em uso;Time do coração;Nome do responsável;Parentesco\n\
        1;Ana Souza;529.982.247-25;01/02/1980;(11) 90000-0001;Plano Aurora;Dipirona, Iodo;Losartana 50 mg;Santos;;\n\
        2;José Dias;;03/04/1970;(11) 90000-0002;;Nega;;;;\n\
        3;José Dias;;05/06/1999;(11) 90000-0003;;;;;;\n\
        4;Caio Lima;;07/08/2019;;;;;;Rosa Lima;Mãe\n\
        5;Nair Coelho;111.444.777-35;;(11) 90000-0005;Plano Aurora;;;;;\n",
    );
    let mut evolucoes = String::from(
        "Codigo do Paciente;Paciente;Data;Hora;Profissional;Evolução\n\
        1;Ana Souza;01/02/2020;14:30;Dr. Rui Prado;\"<p>Dor de cabeça há 2 dias.</p><p>Orientada; volta em 10 dias.</p>\"\n\
        1;Ana Souza;10/02/2020;09:00;Dr. Rui Prado;Sem dor.\n\
        2;José Dias;carnaval de 2019;;Dra. Lia;Consulta de rotina.\n\
        ;José Dias;01/03/2021;;Dra. Lia;De qual deles?\n\
        1;Bia Lima;01/03/2021;;Dra. Lia;Código de um, nome de outro.\n\
        99;;01/03/2021;;Dra. Lia;Ninguém.\n",
    );
    if mais {
        pacientes.push_str("6;Davi Novo;;09/09/1990;(11) 90000-0006;;;;;;\n");
        evolucoes.push_str("6;Davi Novo;01/04/2022;;Dra. Lia;Primeira consulta.\n1;Ana Souza;02/04/2022;08:00;Dr. Rui Prado;Voltou bem.\n");
    }
    let agenda = format!(
        "Data;Hora;Paciente;Codigo do Paciente;Profissional;Tipo;Status\n\
        {};10:00;Ana Souza;1;Dra. Marina;Consulta;Confirmado\n\
        {};11:00;Caio Lima;4;Dr. Rui Prado;Botox;Agendado\n\
        {};12:00;Caio Lima;4;Dra. Marina;Consulta;Cancelado\n\
        05/05/2020;12:00;Ana Souza;1;Dr. Rui Prado;Consulta;Faltou\n",
        em(20),
        em(20),
        em(20)
    );
    let contas = format!(
        "Codigo do Paciente;Paciente;Descrição;Valor;Vencimento;Data de Pagamento;Forma de Pagamento;Situação\n\
        1;Ana Souza;Consulta;R$ 300,00;01/02/2020;01/02/2020;Pix;Pago\n\
        1;Ana Souza;Consulta;R$ 300,00;01/02/2020;01/02/2020;Pix;Pago\n\
        4;Caio Lima;Consulta;250,00;{};{};;{}\n\
        1;Ana Souza;Retorno;100,00;01/02/2021;;;Cancelado\n",
        em(10),
        if mais { em(0) } else { String::new() },
        if mais { "Pago" } else { "Em aberto" }
    );
    pacote(&[
        ("Exporta/Pacientes.csv", pacientes.as_bytes()),
        ("Exporta/Evolucoes.csv", evolucoes.as_bytes()),
        ("Exporta/Agenda.csv", agenda.as_bytes()),
        ("Exporta/Contas a receber.csv", contas.as_bytes()),
        ("Exporta/fotos/1 - Ana Souza/rosto.jpg", JPG),
        ("Exporta/fotos/perdida.jpg", JPG),
        ("Exporta/exames/Caio Lima hemograma.pdf", PDF),
        ("Exporta/exames/2 falso.pdf", b"isto nao e um pdf"),
        ("Exporta/leia.docx", b"nada"),
    ])
}

async fn com_tipo(b: &Banca) {
    sqlx::query(
        "insert into tipos_atendimento (clinica_id, id, nome, duracao_min) values ($1, $2, 'Consulta', 30)",
    )
    .bind(b.casas[0].id)
    .bind(Uuid::now_v7())
    .execute(&b.dono)
    .await
    .unwrap();
    // A Nair da casa já tem ficha, sem telefone e sem convênio.
    sqlx::query("update pacientes set cpf = '11144477735' where id = $1")
        .bind(b.casas[0].paciente)
        .execute(&b.dono)
        .await
        .unwrap();
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn do_pacote_ate_a_prova_e_a_volta(dono: PgPool) {
    let b = banca(dono).await;
    com_tipo(&b).await;
    // A casa chama de outro jeito o convênio que o arquivo traz.
    sqlx::query("insert into convenios (clinica_id, id, nome, tambem) values ($1, gen_random_uuid(), 'Aurora Saúde', '{Plano Aurora}')")
        .bind(b.casas[0].id)
        .execute(&b.dono)
        .await
        .unwrap();
    let zip = antigo(false);
    let v = solta(&b, &[("tudo.zip", &zip)]).await;

    // Cada lista reconhecida sozinha, com a certeza à vista, e nada entrou ainda.
    for (tipo, total) in
        [("pacientes", 5), ("evolucoes", 6), ("agenda", 4), ("financeiro", 4), ("arquivos", 4)]
    {
        assert_eq!(parte(&v, tipo)["total"], total, "{tipo}");
        assert!(parte(&v, tipo)["certeza"].as_i64().unwrap() >= 60, "{}", parte(&v, tipo));
    }
    assert_eq!(conta(&b, "select count(*) from pacientes").await, 2);
    // Enquanto anda, a tela pede só isto. São os mesmos números, na mesma ordem.
    let a = vai(&b, "GET", &format!("/mudancas/{}?andamento=true", id(&v)), None, S::OK).await;
    let so = |v: &Value, k: &[&str]| k.iter().map(|k| ((*k).to_owned(), v[*k].clone())).collect::<Value>();
    let mut igual = so(&v, &["id", "situacao", "versao"]);
    igual["partes"] = v["partes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| so(p, &["id", "situacao", "total", "andou"]))
        .collect();
    assert_eq!(a, igual);
    let c = |t: &str, s: &str| parte(&v, t)["contas"][s].as_i64().unwrap_or(0);
    assert_eq!((c("pacientes", "nova"), c("pacientes", "completa")), (4, 1));
    assert_eq!((c("evolucoes", "nova"), c("evolucoes", "erro")), (3, 3));
    let p = porques(&b, parte(&v, "evolucoes"), "erro").await;
    assert!(
        p[0].contains("2 pessoas")
            && p[1].contains("O código 1 é de Ana Souza")
            && p[2].contains("código 99"),
        "{p:?}"
    );
    let p = porques(&b, parte(&v, "arquivos"), "erro").await;
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(
        v["arquivos"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["situacao"] == "recusado" && a["caminho"] == "Exporta/leia.docx")
    );
    // Só uma pessoa atende na casa de exemplo: o Dr. Rui vai para ela com aviso, e o tipo que não existe também avisa.
    // Quem não vê prontuário sabe que há um nome, e não lê o que não se prova serviço.
    assert_eq!((&v["sem_dono"]["tipo"], &v["sem_dono"]["fechados"]), (&json!([]), &json!(1)));
    assert_eq!(v["vista"]["horarios"].as_array().unwrap().len(), 2, "{}", v["vista"]);
    assert_eq!(v["vista"]["pacientes"][0], json!({ "nome": "Ana Souza", "entrou": false }));

    let v = passo(&b, &v, "confirmar", json!({}), "pronta").await;
    assert_eq!(conta(&b, "select count(*) from pacientes").await, 6);
    // A evolução guarda data, hora e autor como estavam, e não vira atendimento daqui.
    let (texto, quando, autor, fonte): (String, String, String, String) = sqlx::query_as(
        "select texto, quando_texto, autor, fonte from trazidos where tipo = 'evolucao' and quando_texto = '01/02/2020 14:30'",
    )
    .fetch_one(&b.dono)
    .await
    .unwrap();
    assert_eq!(texto, "Dor de cabeça há 2 dias.\nOrientada; volta em 10 dias.");
    assert_eq!(
        (quando.as_str(), autor.as_str(), fonte.as_str()),
        ("01/02/2020 14:30", "Dr. Rui Prado", "Sistema de Teste")
    );
    assert_eq!(conta(&b, "select count(*) from atendimentos where texto like '%Dor de cabeça%'").await, 0);
    assert!(
        sqlx::query("update trazidos set texto = 'outro'").execute(&b.dono).await.is_err(),
        "ninguém corrige o que veio"
    );
    // A coluna sem lugar virou anotação, e a recepção só lê o que se prova do cadastro.
    assert_eq!(
        conta(
            &b,
            "select count(*) from trazidos where tipo = 'anotacao' and texto like '%Time do coração: Santos%'"
        )
        .await,
        1
    );
    assert_eq!(
        conta(&b, "select count(*) from trazidos where tipo = 'remedio' and texto = 'Losartana 50 mg'").await,
        1
    );
    assert_eq!(
        conta(&b, "select count(*) from alergias where trazida_de is not null and conferida_em is null")
            .await,
        2
    );
    assert_eq!(conta(&b, "select count(*) from trazidos where texto like '%Nega%'").await, 1);
    // A Nair, que já tinha ficha, só ganhou o que faltava.
    assert_eq!(conta(&b, "select count(*) from pacientes where nome = 'Nair Coelho' and convenio = 'Aurora Saúde' and convenio_id is not null and telefone is not null").await, 1);
    let (parentesco, resp): (String, String) = sqlx::query_as(
        "select f.responsavel_parentesco, f.responsavel_nome from pacientes_ficha f join pacientes p on p.id = f.paciente_id where p.nome = 'Caio Lima'",
    )
    .fetch_one(&b.dono)
    .await
    .unwrap();
    assert_eq!((parentesco.as_str(), resp.as_str()), ("Mãe", "Rosa Lima"));
    assert_eq!(conta(&b, "select count(*) from compromissos where situacao = 'marcado'").await, 2);
    assert_eq!(
        conta(&b, "select count(*) from trazidos where tipo = 'horario' and texto like '%Faltou%'").await,
        1
    );
    // Duas consultas iguais no mesmo dia são duas.
    assert_eq!(
        conta(&b, "select sum(valor)::bigint from lancamentos where trazido_de is not null").await,
        85_000
    );
    assert_eq!(
        conta(&b, "select count(*) from lancamentos where trazido_de is not null and situacao = 'previsto'")
            .await,
        1
    );
    assert_eq!(conta(&b, "select count(*) from anexos where situacao = 'pronto'").await, 2);
    assert_eq!(
        conta(&b, "select count(*) from mudanca_pedacos").await
            + conta(&b, "select count(*) from mudanca_pessoas").await,
        0
    );
    assert_eq!(conta(&b, "select count(*) from importacao_linhas l join importacoes i on i.id = l.importacao_id where l.situacao = 'entrou' and i.tipo <> 'arquivos' and l.celulas is not null").await, 0,
        "o que entrou não fica copiado");

    // A prova: tudo que foi guardado foi aberto de novo e bate, e o que ficou de fora está dito.
    let rota = format!("/mudancas/{}/prova", id(&v));
    let prova = vai(&b, "GET", &rota, None, S::OK).await;
    let partes = prova["partes"].as_array().unwrap();
    assert!(partes.iter().all(|p| p["bate"] == true), "{prova}");
    assert!(
        partes.iter().all(|p| p["veio"].as_i64()
            == Some(["entrou", "ja", "completou", "fora"].iter().map(|c| p[c].as_i64().unwrap()).sum())),
        "{prova}"
    );
    let de = |t: &str| partes.iter().find(|p| p["tipo"] == t).unwrap();
    assert_eq!((&de("evolucoes")["entrou"], &de("evolucoes")["fora"]), (&json!(3), &json!(3)));
    assert_eq!(
        (
            &de("financeiro")["valor"]["entrou"],
            &de("financeiro")["no_caixa"],
            &de("financeiro")["valor"]["erro"]
        ),
        (&json!(85_000), &json!(85_000), &json!(10_000))
    );
    assert_eq!(de("arquivos")["fora"], 2);
    let (st, t) = b.papel(0, G, &format!("{rota}/papel")).await;
    assert_eq!(st, S::OK, "{t}");
    for f in [
        "Prova da mudança",
        "Sistema de Teste",
        "O código e o nome não combinam",
        "Mais de uma pessoa com o mesmo nome",
        "850,00",
        "leia.docx",
    ] {
        assert!(t.contains(f), "falta {f}: {t}");
    }

    // A amostra põe o arquivo e a ficha lado a lado. A gerência não abre prontuário: o texto fica de fora.
    let rota = format!("/mudancas/{}/amostra", id(&v));
    let a = vai(&b, "GET", &rota, None, S::OK).await;
    let l = a["itens"].as_array().unwrap();
    assert_eq!(l.len(), 5);
    let ana = l.iter().find(|x| x["nome"] == "Ana Souza").unwrap();
    assert!(ana["linhas"].as_array().unwrap().iter().all(|x| x["igual"] == true), "{ana}");
    assert!(!a.to_string().contains("Dor de cabeça") && !a.to_string().contains("Dipirona"), "{a}");
    assert_eq!((&ana["numeros"]["evolucoes"], &ana["agora"]["evolucoes"]), (&json!(2), &json!(2)));
    vai(&b, "POST", &rota, Some(json!({ "n": ana["n"], "resposta": "certo" })), S::OK).await;
    assert_eq!(
        erro(&b, G, "POST", &rota, Some(json!({ "n": 99, "resposta": "certo" }))).await.0,
        S::NOT_FOUND
    );

    // Desfaz tudo num passo. A Ana, que alguém já mexeu, fica com o que é dela.
    sqlx::query("update pacientes set versao = 2 where nome = 'Ana Souza'").execute(&b.dono).await.unwrap();
    let v = vai(&b, "GET", &format!("/mudancas/{}", id(&v)), None, S::OK).await;
    let rota = format!("/mudancas/{}/desfazer", id(&v));
    let d = |pin: &str| Some(json!({ "versao": v["versao"], "pin": pin, "motivo": "era só um ensaio" }));
    assert_eq!(erro(&b, G, "POST", &rota, d("0000")).await.1, "pin_errado");
    passo(&b, &v, "desfazer", json!({ "pin": PIN, "motivo": "era só um ensaio" }), "desfeita").await;
    assert_eq!(conta(&b, "select count(*) from pacientes").await, 3, "as duas de antes e a Ana");
    assert_eq!(conta(&b, "select count(*) from pacientes where nome = 'Nair Coelho' and convenio is null and convenio_id is null and telefone is null").await, 2, "a da casa volta ao que era, e a da vizinha nem mudou");
    assert_eq!(
        conta(&b, "select count(*) from alergias where trazida_de is not null").await,
        2,
        "alergia não some de quem ficou"
    );
    for t in [
        "select count(*) from compromissos",
        "select count(*) from lancamentos where trazido_de is not null",
        "select count(*) from anexos",
        "select count(*) from trazidos where tipo in ('evolucao','horario')",
    ] {
        assert_eq!(conta(&b, t).await, 0, "{t}");
    }
}

/// O arquivo de amanhã traz só o que mudou.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn mandar_de_novo_so_acrescenta(dono: PgPool) {
    let b = banca(dono).await;
    com_tipo(&b).await;
    let v = solta(&b, &[("tudo.zip", &antigo(false))]).await;
    passo(&b, &v, "confirmar", json!({}), "pronta").await;
    let antes = conta(&b, "select count(*) from trazidos").await;
    let fotos = conta(&b, "select count(*) from anexos").await;
    assert!(fotos > 0);
    let v = solta(&b, &[("tudo.zip", &antigo(true))]).await;
    let c = |t: &str, s: &str| parte(&v, t)["contas"][s].as_i64().unwrap_or(0);
    assert_eq!((c("evolucoes", "nova"), c("evolucoes", "repete")), (2, 3));
    assert_eq!((c("financeiro", "repete"), c("financeiro", "completa"), c("financeiro", "nova")), (2, 1, 0));
    let v = passo(&b, &v, "confirmar", json!({}), "pronta").await;
    assert_eq!(conta(&b, "select count(*) from pacientes").await, 7, "só o Davi é novo");
    assert_eq!(conta(&b, "select count(*) from anexos").await, fotos, "a mesma foto não entra duas vezes");
    assert_eq!(conta(&b, "select count(*) from trazidos").await, antes + 2);
    assert_eq!(conta(&b, "select count(*) from alergias where trazida_de is not null").await, 2);
    assert_eq!(conta(&b, "select count(*) from compromissos").await, 2);
    assert_eq!(
        conta(
            &b,
            "select count(*) from lancamentos where trazido_de is not null and situacao = 'confirmado'"
        )
        .await,
        3,
        "a conta em aberto agora está paga"
    );
    assert_eq!(conta(&b, "select count(*) from paciente_codigos").await, 6);
    let prova = vai(&b, "GET", &format!("/mudancas/{}/prova", id(&v)), None, S::OK).await;
    let p = prova["partes"].as_array().unwrap().iter().find(|p| p["tipo"] == "pacientes").unwrap();
    assert_eq!((&p["entrou"], &p["completou"], &p["ja"]), (&json!(1), &json!(0), &json!(5)), "{p}");
    // A volta da segunda devolve a conta para em aberto, e a primeira continua inteira.
    passo(&b, &v, "desfazer", json!({ "pin": PIN, "motivo": "arquivo errado" }), "desfeita").await;
    assert_eq!(
        conta(&b, "select count(*) from lancamentos where trazido_de is not null and situacao = 'previsto'")
            .await,
        1
    );
    assert_eq!(
        (conta(&b, "select count(*) from pacientes").await, conta(&b, "select count(*) from trazidos").await),
        (6, antes)
    );
}

/// Na mudança o horário que bate entra como encaixe. Encostar não é bater, e o que atravessa a noite ainda ocupa a manhã.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_agenda_encosta_na_que_ja_existe(dono: PgPool) {
    let b = banca(dono).await;
    com_tipo(&b).await;
    let tipo: Uuid = sqlx::query_scalar("select id from tipos_atendimento where clinica_id = $1")
        .bind(b.casas[0].id)
        .fetch_one(&b.dono)
        .await
        .unwrap();
    let csv = crate::importar::agenda_cheia(&b, tipo).await;
    let linhas = async |v: &Value| {
        let l = vai(&b, "GET", &format!("/importacoes/{}/linhas", id(parte(v, "agenda"))), None, S::OK).await;
        l["itens"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| {
                let encaixe = l["porque"].as_str().is_some_and(|p| p.contains("encaixe"));
                (l["linha"].as_i64().unwrap(), l["situacao"].as_str().unwrap().to_owned(), encaixe)
            })
            .collect::<Vec<_>>()
    };
    let espera = |nova: &str, oito_e_quinze: bool| {
        [(2, nova, false), (3, nova, true), (4, nova, true), (5, nova, false), (6, nova, false)]
            .into_iter()
            .chain([(7, nova, oito_e_quinze), (8, "repete", false)])
            .map(|(n, s, e)| (n, s.to_owned(), e))
            .collect::<Vec<_>>()
    };
    let v = solta(&b, &[("agenda.csv", csv.as_bytes())]).await;
    assert_eq!(linhas(&v).await, espera("nova", false));
    // 08:15 só bate com 08:00 do próprio arquivo: vira encaixe na hora de entrar.
    let v = passo(&b, &v, "confirmar", json!({}), "pronta").await;
    assert_eq!(linhas(&v).await, espera("entrou", true));

    let w = solta(&b, &[("agenda.csv", csv.as_bytes())]).await;
    assert_eq!(parte(&w, "agenda")["contas"]["repete"], 7, "o mesmo arquivo outra vez");
    // Uma mudança aberta por vez: a segunda sai antes de a primeira voltar.
    vai(&b, "DELETE", &format!("/mudancas/{}", id(&w)), None, S::NO_CONTENT).await;
    passo(&b, &v, "desfazer", json!({ "pin": PIN, "motivo": "semana errada" }), "desfeita").await;
    assert_eq!(conta(&b, "select count(*) from compromissos").await, 3);
}

/// A pessoa corrige o que a Silvea não reconheceu, e o que muda se confere de novo.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_pessoa_corrige_com_um_toque(dono: PgPool) {
    let b = banca(dono).await;
    com_tipo(&b).await;
    let c = &b.casas[0];
    let outro = Uuid::now_v7();
    sqlx::query("insert into profissionais (clinica_id, id, nome, curto, sala_id) select $1, $2, 'Dra. Olga Reis', 'Dra. Olga', sala_id from profissionais where clinica_id = $1 limit 1")
        .bind(c.id).bind(outro).execute(&b.dono).await.unwrap();
    let agenda = format!(
        "Data;Hora;Paciente;Telefone;Profissional;Tipo\n{};10:00;Zeca Prado;11900000009;Rui;Consulta\n",
        em(5)
    );
    let lista = "Campo A;Campo B\nNair Coelho;Gosta de vir cedo\n";
    let v = solta(&b, &[("agenda.csv", agenda.as_bytes()), ("coisas.csv", lista.as_bytes())]).await;
    // Com duas pessoas atendendo, "Rui" não é de ninguém até alguém dizer.
    assert_eq!(v["sem_dono"]["profissional"], json!([{ "nome": "Rui", "quantas": 1 }]));
    let rota = format!("/mudancas/{}/nomes", id(&v));
    let corpo = |q: Uuid| Some(json!({ "versao": v["versao"], "profissional": { "Rui": q } }));
    assert_eq!(erro(&b, G, "POST", &rota, corpo(Uuid::now_v7())).await.0, S::NOT_FOUND);
    vai(&b, "POST", &rota, corpo(outro), S::ACCEPTED).await;
    let v = ate(&b, id(&v), "conferida").await;
    let l = b.pede(0, G, "GET", &format!("/importacoes/{}/linhas", id(parte(&v, "agenda"))), None).await.1;
    assert_eq!(l["itens"][0]["situacao"], "nova", "{l}");
    assert_eq!(parte(&v, "agenda")["contas"]["nova"], 1);
    // Quem só estava na agenda ganha ficha, à parte.
    assert_eq!(v["partes"].as_array().unwrap().iter().filter(|p| p["folha"] == "agenda").count(), 1);

    let f = parte(&v, "fora").clone();
    let rota = format!("/mudancas/{}/partes/{}", id(&v), id(&f));
    for (corpo, cod) in [
        (json!({ "tipo": "nada" }), "tipo_desconhecido"),
        (json!({ "tipo": "anotacoes", "colunas": ["paciente"] }), "colunas_erradas"),
        (json!({ "tipo": "anotacoes", "colunas": ["paciente", "paciente"] }), "coluna_repetida"),
        (json!({ "tipo": "anotacoes", "colunas": ["paciente", "clinica_id"] }), "colunas_erradas"),
    ] {
        let mut corpo = corpo;
        corpo["versao"] = v["versao"].clone();
        assert_eq!(erro(&b, G, "PATCH", &rota, Some(corpo)).await, (S::UNPROCESSABLE_ENTITY, cod.to_owned()));
    }
    vai(
        &b,
        "PATCH",
        &rota,
        Some(json!({ "versao": v["versao"], "tipo": "anotacoes", "colunas": ["paciente", null] })),
        S::ACCEPTED,
    )
    .await;
    let v = ate(&b, id(&v), "conferida").await;
    assert_eq!(parte(&v, "anotacoes")["contas"]["nova"], 1, "{}", v["partes"]);
    // Mudou de ideia: a lista fica de fora, e o que se achava dela some.
    let muda = |v: &Value, corpo: Value| {
        let mut corpo = corpo;
        corpo["versao"] = v["versao"].clone();
        Some(corpo)
    };
    vai(&b, "PATCH", &rota, muda(&v, json!({ "tipo": "fora" })), S::ACCEPTED).await;
    let v = ate(&b, id(&v), "conferida").await;
    assert_eq!(parte(&v, "fora")["contas"], json!({ "com_aviso": 0, "lida": 1 }));
    let volta = json!({ "tipo": "anotacoes", "colunas": ["paciente", null] });
    vai(&b, "PATCH", &rota, muda(&v, volta), S::ACCEPTED).await;
    let v = ate(&b, id(&v), "conferida").await;
    passo(&b, &v, "confirmar", json!({}), "pronta").await;
    assert_eq!(
        conta(
            &b,
            "select count(*) from trazidos where tipo = 'anotacao' and texto = 'Campo B: Gosta de vir cedo'"
        )
        .await,
        1
    );
    assert_eq!(conta(&b, "select count(*) from compromissos c join profissionais p on p.id = c.profissional_id where p.nome = 'Dra. Olga Reis'").await, 1);
}

/// Na ficha: aparece dizendo de onde veio, some para quem não abre prontuário, e só se marca que foi conferido.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn na_ficha_diz_que_veio_de_fora(dono: PgPool) {
    let b = banca(dono).await;
    com_tipo(&b).await;
    let v = solta(&b, &[("tudo.zip", &antigo(false))]).await;
    let v = passo(&b, &v, "confirmar", json!({}), "pronta").await;
    let ana: Uuid = sqlx::query_scalar("select id from pacientes where nome = 'Ana Souza'")
        .fetch_one(&b.dono)
        .await
        .unwrap();
    let rota = format!("/pacientes/{ana}/trazidos");
    let l = b.pede(0, P, "GET", &rota, None).await.1;
    assert_eq!(l["codigos"], json!([{ "fonte": "Sistema de Teste", "codigo": "1" }]));
    assert_eq!(l["itens"].as_array().unwrap().len(), 5, "{l}");
    let so = b.pede(0, R, "GET", &rota, None).await.1;
    assert!(
        so["itens"].as_array().unwrap().iter().all(|t| t["tipo"] == "cadastro")
            && !so.to_string().contains("Dor de"),
        "{so}"
    );
    let t = l["itens"].as_array().unwrap().iter().find(|t| t["tipo"] == "evolucao").unwrap();
    let um = format!("/trazidos/{}", id(t));
    assert_eq!(b.pede(0, R, "GET", &um, None).await.0, S::NOT_FOUND);
    assert_eq!(b.pede(0, P, "GET", &um, None).await.1["fonte"], "Sistema de Teste");
    let confere = format!("{um}/conferir");
    assert_eq!(b.pede(0, R, "POST", &confere, Some(json!({ "conferido": true }))).await.0, S::FORBIDDEN);
    assert_eq!(b.pede(0, P, "POST", &confere, Some(json!({ "conferido": true }))).await.0, S::OK);
    let alergia: Uuid = sqlx::query_scalar("select id from alergias where trazida_de is not null limit 1")
        .fetch_one(&b.dono)
        .await
        .unwrap();
    let ca = format!("/alergias/{alergia}/conferir");
    assert_eq!(b.pede(0, R, "POST", &ca, Some(json!({ "conferido": true }))).await.0, S::FORBIDDEN);
    assert_eq!(b.pede(0, P, "POST", &ca, Some(json!({ "conferido": true }))).await.0, S::OK);
    for r in [&rota, &um] {
        assert_eq!(b.pede(1, P, "GET", r, None).await.0, S::NOT_FOUND);
    }
    for r in [&confere, &ca] {
        assert_eq!(b.pede(1, P, "POST", r, Some(json!({ "conferido": true }))).await.0, S::NOT_FOUND);
    }
    // O que alguém conferiu fica quando a mudança se desfaz.
    passo(&b, &v, "desfazer", json!({ "pin": PIN, "motivo": "era só um ensaio" }), "desfeita").await;
    assert_eq!(conta(&b, "select count(*) from trazidos where conferido_em is not null").await, 1);
    assert_eq!(conta(&b, "select count(*) from pacientes where nome = 'Ana Souza'").await, 1);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn so_a_gerencia_e_so_a_propria_clinica(dono: PgPool) {
    let b = banca(dono).await;
    com_tipo(&b).await;
    let v = solta(&b, &[("tudo.zip", &antigo(false))]).await;
    let (m, p) = (id(&v), id(parte(&v, "pacientes")));
    let x = Uuid::now_v7();
    let versao = || Some(json!({ "versao": v["versao"] }));
    let rotas: Vec<(&str, String, Option<Value>)> = vec![
        ("GET", format!("/mudancas/{m}"), None),
        ("GET", format!("/mudancas/{m}?andamento=true"), None),
        ("DELETE", format!("/mudancas/{m}"), None),
        (
            "POST",
            format!("/mudancas/{m}/arquivos"),
            Some(json!({ "arquivos": [{ "id": x, "caminho": "a.csv", "tamanho": 3 }] })),
        ),
        ("DELETE", format!("/mudancas/{m}/arquivos/{x}"), None),
        ("POST", format!("/mudancas/{m}/ler"), versao()),
        (
            "PATCH",
            format!("/mudancas/{m}/partes/{p}"),
            Some(json!({ "versao": v["versao"], "tipo": "fora" })),
        ),
        ("POST", format!("/mudancas/{m}/nomes"), versao()),
        ("POST", format!("/mudancas/{m}/confirmar"), versao()),
        (
            "POST",
            format!("/mudancas/{m}/desfazer"),
            Some(json!({ "versao": v["versao"], "pin": PIN, "motivo": "curiosidade" })),
        ),
        ("GET", format!("/mudancas/{m}/prova"), None),
        ("GET", format!("/mudancas/{m}/prova/papel"), None),
        ("GET", format!("/mudancas/{m}/amostra"), None),
        ("POST", format!("/mudancas/{m}/amostra"), Some(json!({ "n": 1, "resposta": "certo" }))),
    ];
    for c in [R, P, E, F] {
        for (metodo, rota, corpo) in rotas.iter().chain(&[
            ("GET", "/mudancas".to_owned(), None),
            ("GET", "/mudancas/carta".to_owned(), None),
            ("POST", "/mudancas".to_owned(), Some(json!({}))),
        ]) {
            assert_eq!(
                b.pede(0, c, metodo, rota, corpo.clone()).await.0,
                S::FORBIDDEN,
                "{c:?} {metodo} {rota}"
            );
        }
        let (st, ..) =
            b.pede_arquivo(0, c, "POST", &format!("/mudancas/{m}/enviar?arquivo={x}&n=0"), vec![1]).await;
        assert_eq!(st, S::FORBIDDEN);
    }
    for (metodo, rota, corpo) in &rotas {
        assert_eq!(
            b.pede(1, G, metodo, rota, corpo.clone()).await.0,
            S::NOT_FOUND,
            "vizinho {metodo} {rota}"
        );
    }
    let (st, ..) =
        b.pede_arquivo(1, G, "POST", &format!("/mudancas/{m}/enviar?arquivo={x}&n=0"), vec![1]).await;
    assert_eq!(st, S::NOT_FOUND);
    assert_eq!(b.pede(1, G, "GET", "/mudancas", None).await.1["itens"], json!([]));
    // A lista de dentro da mudança não anda pelas rotas da planilha solta.
    assert_eq!(
        erro(&b, G, "POST", &format!("/importacoes/{p}/confirmar"), Some(json!({ "versao": 1 }))).await.0,
        S::NOT_FOUND
    );
    assert_eq!(b.pede(0, G, "GET", "/importacoes", None).await.1["itens"], json!([]));
    // A gerência mexe na lista clínica sem ler o que está escrito nela.
    let e = parte(&v, "evolucoes");
    assert!(
        e["escondida"] == true && e["colunas"].as_array().unwrap().iter().all(|c| c["exemplos"] == json!([]))
    );
    let l = vai(&b, "GET", &format!("/importacoes/{}/linhas", id(e)), None, S::OK).await;
    assert!(l["itens"].as_array().unwrap().iter().all(|l| l["celulas"].is_null()), "{l}");
    // A outra clínica pode ter a própria mudança ao mesmo tempo.
    assert_eq!(b.pede(1, G, "POST", "/mudancas", Some(json!({}))).await.0, S::CREATED);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn arquivo_que_nao_chega_inteiro_ou_quer_derrubar(dono: PgPool) {
    let b = banca(dono).await;
    let m = vai(&b, "POST", "/mudancas", Some(json!({})), S::CREATED).await;
    let m = id(&m).to_owned();
    // Pedir de novo devolve a mesma, e não abre outra.
    assert_eq!(id(&vai(&b, "POST", "/mudancas", Some(json!({})), S::CREATED).await), m);
    let a = Uuid::now_v7();
    let rota = format!("/mudancas/{m}/arquivos");
    for (corpo, cod) in [
        (json!({ "arquivos": [] }), "arquivos_demais"),
        (json!({ "arquivos": [{ "id": a, "caminho": " ", "tamanho": 3 }] }), "sem_nome"),
        (
            json!({ "arquivos": [{ "id": a, "caminho": "a.zip", "tamanho": 3_000_000_000_i64 }] }),
            "arquivo_grande",
        ),
        (json!({ "arquivos": [{ "id": a, "caminho": "a.zip", "tamanho": 0 }] }), "arquivo_grande"),
    ] {
        assert_eq!(erro(&b, G, "POST", &rota, Some(corpo)).await.1, cod);
    }
    let lista = json!({ "arquivos": [{ "id": a, "caminho": "a.csv", "tamanho": MB + 5 }] });
    vai(&b, "POST", &rota, Some(lista.clone()), S::CREATED).await;
    let manda = async |n: i32, k: usize| {
        b.pede_arquivo(0, G, "POST", &format!("/mudancas/{m}/enviar?arquivo={a}&n={n}"), vec![b'a'; k])
            .await
            .0
    };
    assert_eq!(manda(0, 10).await, S::UNPROCESSABLE_ENTITY, "pela metade");
    assert_eq!(manda(1, 6).await, S::UNPROCESSABLE_ENTITY, "passa do tamanho");
    assert_eq!(manda(-1, 5).await, S::UNPROCESSABLE_ENTITY);
    assert_eq!(manda(0, MB).await, S::OK);
    assert_eq!(
        erro(&b, G, "POST", &format!("/mudancas/{m}/ler"), Some(json!({ "versao": 1 }))).await.1,
        "falta_arquivo"
    );
    // Fechou a janela e voltou: a mesma lista diz o que já chegou.
    assert_eq!(vai(&b, "POST", &rota, Some(lista), S::CREATED).await["arquivos"][0]["pedacos"], 1);
    vai(&b, "DELETE", &format!("/mudancas/{m}/arquivos/{a}"), None, S::NO_CONTENT).await;
    assert_eq!(
        erro(&b, G, "POST", &format!("/mudancas/{m}/ler"), Some(json!({ "versao": 1 }))).await.1,
        "sem_arquivo"
    );

    let foge =
        pacote(&[("../../fora.csv", b"Nome\nAna"), ("dentro.csv", b"Nome;CPF\nAna Souza;529.982.247-25\n")]);
    let mut cheio = vec![b' '; 70 << 20];
    cheio[0] = b'[';
    let bomba = pacote(&[("a.json", &cheio)]);
    let v = solta(
        &b,
        &[
            ("foge.zip", &foge),
            ("bomba.zip", &bomba),
            ("quebrado.zip", b"PK\x03\x04 nada"),
            ("a.xls", &[0xD0, 0xCF, 0x11, 0xE0, 1]),
        ],
    )
    .await;
    let r: Vec<String> = v["arquivos"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|a| a["situacao"] == "recusado")
        .map(|a| a["porque"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(r.len(), 4, "{r:?}");
    for f in ["aponta para fora", "Passa de 64 MB", "quebrado ou pela metade", "Excel antigo"] {
        assert!(r.iter().any(|r| r.contains(f)), "falta {f}: {r:?}");
    }
    assert_eq!(parte(&v, "pacientes")["total"], 1);
    // Largar apaga tudo antes de entrar.
    vai(&b, "DELETE", &format!("/mudancas/{m}"), None, S::NO_CONTENT).await;
    for t in [
        "select count(*) from mudancas",
        "select count(*) from importacoes",
        "select count(*) from importacao_linhas",
        "select count(*) from mudanca_pedacos",
        "select count(*) from mudanca_pessoas",
    ] {
        assert_eq!(conta(&b, t).await, 0, "{t}");
    }
    assert_eq!(conta(&b, "select count(*) from pacientes").await, 2);
}

/// A leitura que não chegou ao fim recomeça, mas não para sempre: na terceira o arquivo fica de fora, com o porquê.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn leitura_que_nao_chega_ao_fim_nao_recomeca_para_sempre(dono: PgPool) {
    let b = banca(dono).await;
    let m = vai(&b, "POST", "/mudancas", Some(json!({})), S::CREATED).await;
    let m = id(&m).to_owned();
    let csv = b"Nome;CPF\nAna Souza;529.982.247-25\n";
    let (uma, duas) = (Uuid::now_v7(), Uuid::now_v7());
    let l = json!({ "arquivos": [
        { "id": uma, "caminho": "uma.csv", "tamanho": csv.len() },
        { "id": duas, "caminho": "duas.csv", "tamanho": csv.len() },
    ] });
    vai(&b, "POST", &format!("/mudancas/{m}/arquivos"), Some(l), S::CREATED).await;
    for a in [uma, duas] {
        let rota = format!("/mudancas/{m}/enviar?arquivo={a}&n=0");
        assert_eq!(b.pede_arquivo(0, G, "POST", &rota, csv.to_vec()).await.0, S::OK);
    }
    // O servidor caiu uma vez no primeiro, e duas no segundo.
    sqlx::query("update mudanca_arquivos set leituras = case when id = $1 then 1 else 2 end")
        .bind(uma)
        .execute(&b.dono)
        .await
        .unwrap();
    let v = vai(&b, "GET", &format!("/mudancas/{m}"), None, S::OK).await;
    vai(&b, "POST", &format!("/mudancas/{m}/ler"), Some(json!({ "versao": v["versao"] })), S::ACCEPTED).await;
    let v = ate(&b, &m, "conferida").await;
    let de =
        |a: Uuid| v["arquivos"].as_array().unwrap().iter().find(|x| x["id"] == json!(a)).unwrap().clone();
    assert_eq!(de(uma)["situacao"], "lido", "{v}");
    assert_eq!(de(duas)["situacao"], "recusado", "{v}");
    assert!(de(duas)["porque"].as_str().unwrap().contains("Divida em partes menores"), "{v}");
}

/// Só uma mudança anda por vez. A vazia, que "Trazer mais" abre, sai do caminho; a que tem arquivo fica, e a pessoa lê por quê.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn desfazer_com_outra_aberta(dono: PgPool) {
    let b = banca(dono).await;
    com_tipo(&b).await;
    let v = solta(&b, &[("tudo.zip", &antigo(false))]).await;
    let v = passo(&b, &v, "confirmar", json!({}), "pronta").await;
    let outra = solta(&b, &[("tudo.zip", &antigo(true))]).await;
    let rota = format!("/mudancas/{}/desfazer", id(&v));
    let d = || Some(json!({ "versao": v["versao"], "pin": PIN, "motivo": "arquivo errado" }));
    for (situacao, diz) in [("conferida", "desista"), ("entrando", "Espere")] {
        sqlx::query("update mudancas set situacao = $2 where id = $1::uuid")
            .bind(id(&outra))
            .bind(situacao)
            .execute(&b.dono)
            .await
            .unwrap();
        let (st, r) = b.pede(0, G, "POST", &rota, d()).await;
        assert_eq!((st, r["erro"]["codigo"].as_str()), (S::CONFLICT, Some("outra_aberta")), "{r}");
        assert!(r["erro"]["mensagem"].as_str().unwrap().contains(diz), "{r}");
    }
    sqlx::query("update mudancas set situacao = 'conferida' where id = $1::uuid")
        .bind(id(&outra))
        .execute(&b.dono)
        .await
        .unwrap();
    // A que não existe continua não existindo, com ou sem outra aberta.
    let nada = format!("/mudancas/{}/desfazer", Uuid::now_v7());
    assert_eq!(erro(&b, G, "POST", &nada, d()).await.0, S::NOT_FOUND);
    let agora = vai(&b, "GET", &format!("/mudancas/{}", id(&v)), None, S::OK).await;
    assert_eq!((&agora["situacao"], &agora["versao"]), (&json!("pronta"), &v["versao"]), "nada andou");
    vai(&b, "DELETE", &format!("/mudancas/{}", id(&outra)), None, S::NO_CONTENT).await;

    let vazia = vai(&b, "POST", "/mudancas", Some(json!({})), S::CREATED).await;
    passo(&b, &v, "desfazer", json!({ "pin": PIN, "motivo": "arquivo errado" }), "desfeita").await;
    vai(&b, "GET", &format!("/mudancas/{}", id(&vazia)), None, S::NOT_FOUND).await;
    assert_eq!(conta(&b, "select count(*) from trazidos").await, 0);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_carta_nao_promete_o_que_a_lei_nao_da(dono: PgPool) {
    let b = banca(dono).await;
    let (st, t) = b.papel(0, G, "/mudancas/carta?fonte=Sistema%20Velho").await;
    assert_eq!(st, S::OK, "{t}");
    for f in ["Sistema Velho", "controladora", "13.709/2018", "13.787/2018", "código do paciente"] {
        assert!(t.contains(f), "falta {f}: {t}");
    }
    assert!(!t.to_lowercase().contains("portabilidade"), "a portabilidade é do paciente: {t}");
    let (st, v) =
        b.pede(0, Cargo::Gerencia, "GET", "/mudancas/00000000-0000-0000-0000-000000000000/prova", None).await;
    assert_eq!((st, codigo(&v)), (S::NOT_FOUND, "nao_encontrado"));
}

/// Vinte mil pacientes e duzentas mil evoluções, com alguém atendendo ao mesmo tempo:
/// `cargo test -p cadastro --test cadastro mudanca_grande -- --ignored --nocapture`.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
#[ignore = "demora, é para medir"]
async fn mudanca_grande(dono: PgPool) {
    let b = banca(dono).await;
    com_tipo(&b).await;
    let mut p = String::from("Codigo;Nome;Nascimento;Celular;Cidade;Time\n");
    for i in 0..20_000 {
        writeln!(
            p,
            "{i};Pessoa {} Sobrenome {i};{:02}/{:02}/19{:02};(11) 9{:04}-{:04};São Paulo;Time {}",
            i % 97,
            i % 28 + 1,
            i % 12 + 1,
            i % 90 + 10,
            i / 1000,
            i % 1000,
            i % 20
        )
        .unwrap();
    }
    let mut e = String::from("Codigo do Paciente;Paciente;Data;Hora;Profissional;Evolução\n");
    for i in 0..200_000 {
        let q = i % 20_000;
        writeln!(
            e,
            "{q};Pessoa {} Sobrenome {q};{:02}/{:02}/20{:02};{:02}:15;Dr. Rui Prado;{}",
            q % 97,
            i % 28 + 1,
            i % 12 + 1,
            i / 20_000 + 10,
            i % 10 + 8,
            format!("Retorno {i}. Refere melhora do quadro, sem queixas novas. Mantida a conduta. ")
                .repeat(8)
        )
        .unwrap();
    }
    let zip = pacote(&[("Pacientes.csv", p.as_bytes()), ("Evolucoes.csv", e.as_bytes())]);
    eprintln!("texto: {} MB, pacote: {} MB", (p.len() + e.len()) / MB, zip.len() / MB);
    // Alguém atende enquanto isso: abre a lista de pacientes o tempo todo, e o pior tempo é o que conta.
    let espia = async {
        let mut t = vec![];
        loop {
            let i = std::time::Instant::now();
            let mut tx = b.app.tx_da_clinica(b.casas[0].id).await.unwrap();
            let _: Vec<Uuid> = sqlx::query_scalar(
                "select paciente_id from paciente_palavras where palavra like 'nair%' limit 20",
            )
            .fetch_all(&mut *tx)
            .await
            .unwrap();
            sqlx::query("update pacientes set versao = versao where id = $1")
                .bind(b.casas[0].paciente)
                .execute(&mut *tx)
                .await
                .unwrap();
            tx.commit().await.unwrap();
            t.push(i.elapsed().as_millis());
            if t.len() % 200 == 0 {
                let mut o = t.clone();
                o.sort_unstable();
                eprintln!(
                    "  quem atende: metade em {} ms, 99 em 100 até {} ms, pior {} ms",
                    o[o.len() / 2],
                    o[o.len() * 99 / 100],
                    o[o.len() - 1]
                );
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    };
    let mede = async {
        let t = std::time::Instant::now();
        let v = solta(&b, &[("tudo.zip", &zip)]).await;
        eprintln!("lida e conferida: {:.0} s", t.elapsed().as_secs_f32());
        assert_eq!(parte(&v, "evolucoes")["contas"]["nova"], 200_000, "{}", v["partes"]);
        let t = std::time::Instant::now();
        let v = passo(&b, &v, "confirmar", json!({}), "pronta").await;
        eprintln!("dentro e provada: {:.0} s", t.elapsed().as_secs_f32());
        let prova = vai(&b, "GET", &format!("/mudancas/{}/prova", id(&v)), None, S::OK).await;
        assert!(
            prova["partes"].as_array().unwrap().iter().all(|p| p["bate"] == true && p["fora"] == 0),
            "{prova}"
        );
        let t = std::time::Instant::now();
        passo(&b, &v, "desfazer", json!({ "pin": PIN, "motivo": "era só medida" }), "desfeita").await;
        eprintln!("desfeita: {:.0} s", t.elapsed().as_secs_f32());
        assert_eq!(conta(&b, "select count(*) from trazidos").await, 0);
    };
    tokio::select! { () = mede => {}, () = espia => {} }
}

/// Clínica de animal: o CPF da lista é do tutor. Dois animais dele são duas fichas, cada um com a sua história.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn dois_animais_do_mesmo_tutor_entram_separados(dono: PgPool) {
    let b = banca(dono).await;
    b.atende(&["veterinaria"]).await;
    let pacientes = "Codigo;Nome;CPF;Celular\n7;Thor;529.982.247-25;(11) 90000-0001\n8;Luna;529.982.247-25;(11) 90000-0001\n";
    let evolucoes = "Codigo do Paciente;Paciente;Data;Hora;Profissional;Evolução\n\
        8;Luna;01/02/2020;14:30;Dra. Lia;Castração sem intercorrência.\n";
    let v =
        solta(&b, &[("pacientes.csv", pacientes.as_bytes()), ("evolucoes.csv", evolucoes.as_bytes())]).await;
    let l = porques(&b, parte(&v, "pacientes"), "nova").await;
    assert_eq!(l.len(), 2, "{l:?}");
    assert!(l[1].contains("O CPF é do tutor e já está na ficha de Thor"), "{l:?}");
    passo(&b, &v, "confirmar", json!({}), "pronta").await;
    let r: Vec<(String, Option<String>, i64)> = sqlx::query_as(
        "select p.nome, p.cpf, (select count(*) from trazidos t where t.paciente_id = p.id and t.tipo = 'evolucao') \
         from pacientes p where p.nome in ('Thor', 'Luna') order by p.nome desc",
    )
    .fetch_all(&b.dono)
    .await
    .unwrap();
    assert_eq!(r, [("Thor".into(), Some("52998224725".into()), 0), ("Luna".into(), None, 1)]);
}

/// Quem pode ser a mesma pessoa é pergunta, e a resposta leva a agenda e a evolução junto. Nada entra antes dela.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn ficha_parecida_pergunta_antes_de_entrar(dono: PgPool) {
    let b = banca(dono).await;
    let tinha = conta(&b, "select count(*) from pacientes").await;
    let gente = "Codigo;Nome;CPF;Nascimento;Celular;Alergia\n\
        1;Ana Souza;529.982.247-25;01/02/1980;(92) 99123-0001;\n\
        2;Téo Souza;529.982.247-25;;;\n\
        3;Bia Lima;;;(92) 99123-0002;\n\
        4;Bia Lima;;;;dipirona\n\
        5;Caio Reis;;;(92) 99123-0003;\n\
        6;Caio R. Filho;;;92 99123 0003;iodo\n";
    let evolucoes = "Codigo Paciente;Paciente;Data;Evolucao\n\
        4;Bia Lima;10/03/2025;Retorno da segunda linha, sem queixas\n\
        6;Caio R. Filho;11/03/2025;Primeira consulta do filho\n";
    let v = solta(&b, &[("pacientes.csv", gente.as_bytes()), ("evolucoes.csv", evolucoes.as_bytes())]).await;
    assert_eq!(v["parecidas"]["quantas"], 3, "{}", v["parecidas"]);
    let l = v["parecidas"]["itens"].as_array().unwrap();
    let tem = |nome: &str, que: &str| {
        l.iter().any(|x| x["nome"] == nome && x["porque"].as_str().unwrap().contains(que))
    };
    assert!(tem("Téo Souza", "o mesmo CPF, e o nome ou o nascimento é outro de Ana Souza"), "{l:?}");
    assert!(tem("Bia Lima", "o mesmo nome de Bia Lima"), "{l:?}");
    assert!(tem("Caio R. Filho", "o mesmo telefone"), "{l:?}");
    let rota = format!("/mudancas/{}/confirmar", id(&v));
    let sem = json!({ "versao": v["versao"] });
    assert_eq!(erro(&b, G, "POST", &rota, Some(sem)).await.1, "parecidas");
    let outras: Vec<Value> = l
        .iter()
        .filter(|x| x["nome"] != "Bia Lima")
        .map(|x| json!({ "parte": x["parte"], "linha": x["linha"] }))
        .collect();
    let v = passo(&b, &v, "confirmar", json!({ "outras": outras }), "pronta").await;
    assert_eq!(conta(&b, "select count(*) from pacientes").await, tinha + 5);
    assert_eq!(
        conta(
            &b,
            "select count(*) from pacientes p where nome = 'Bia Lima' and telefone is not null \
               and exists (select 1 from alergias a where a.paciente_id = p.id and a.substancia = 'dipirona') \
               and exists (select 1 from trazidos t where t.paciente_id = p.id and t.texto like 'Retorno da segunda%')"
        )
        .await,
        1,
        "a alergia e a evolução da segunda linha ficaram com a pessoa"
    );
    assert_eq!(conta(&b, "select count(*) from pacientes where nome = 'Téo Souza' and cpf is null").await, 1);
    assert_eq!(
        conta(
            &b,
            "select count(*) from trazidos where texto like '%529.982.247-25%' or texto like '%52998224725%'"
        )
        .await,
        1
    );

    // O arquivo de novo não pergunta outra vez: o código do sistema antigo já diz quem é.
    let v2 = solta(&b, &[("pacientes.csv", gente.as_bytes())]).await;
    assert_eq!(v2["parecidas"]["quantas"], 0, "{}", v2["parecidas"]);
    let v2 = vai(&b, "DELETE", &format!("/mudancas/{}", id(&v2)), None, S::NO_CONTENT).await;
    assert!(v2.is_null());
    passo(&b, &v, "desfazer", json!({ "pin": PIN, "motivo": "lista errada" }), "desfeita").await;
    assert_eq!(conta(&b, "select count(*) from pacientes").await, tinha);
}
