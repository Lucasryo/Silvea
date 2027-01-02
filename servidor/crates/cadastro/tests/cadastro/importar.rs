use std::time::Duration;

use apoio::{Banca, PIN};
use axum::http::StatusCode as S;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{E, F, G, P, R, banca, codigo, erro};

pub async fn envia(b: &Banca, tipo: &str, csv: &str) -> Value {
    let rota = format!("/importacoes/enviar?tipo={tipo}&nome=lista.csv");
    let (st, _, v) = b.pede_arquivo(0, G, "POST", &rota, csv.as_bytes().to_vec()).await;
    let v: Value = serde_json::from_slice(&v).unwrap();
    assert_eq!(st, S::CREATED, "{v}");
    v
}
/// Espera o trabalho de fundo parar numa situação.
pub async fn ate(b: &Banca, id: &Value, situacao: &str) -> Value {
    // Olhar também conta as linhas: devagar no começo já basta para o teste pequeno, e não atrapalha a medida.
    for i in 0..600 {
        let v = b.pede(0, G, "GET", &format!("/importacoes/{}", id.as_str().unwrap()), None).await.1;
        if v["situacao"] == situacao {
            return v;
        }
        tokio::time::sleep(Duration::from_millis(if i < 50 { 10 } else { 500 })).await;
    }
    panic!("não chegou em {situacao}");
}
pub async fn passo(b: &Banca, v: &Value, qual: &str, mut corpo: Value, ate_: &str) -> Value {
    corpo["versao"] = v["versao"].clone();
    if qual == "confirmar" && corpo.get("guardar").is_none() {
        corpo["guardar"] = json!(true);
    }
    let rota = format!("/importacoes/{}/{qual}", v["id"].as_str().unwrap());
    let (st, r) = b.pede(0, G, "POST", &rota, Some(corpo)).await;
    assert_eq!(st, S::ACCEPTED, "{r}");
    ate(b, &v["id"], ate_).await
}
pub async fn linhas(b: &Banca, v: &Value, situacao: &str) -> Vec<(i64, String)> {
    let rota = format!("/importacoes/{}/linhas?situacao={situacao}", v["id"].as_str().unwrap());
    let l = b.pede(0, G, "GET", &rota, None).await.1;
    l["itens"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| (l["linha"].as_i64().unwrap(), l["porque"].as_str().unwrap_or("").to_owned()))
        .collect()
}
pub async fn conta(b: &Banca, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(&b.dono).await.unwrap()
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn pacientes_do_arquivo_ate_desfazer(dono: PgPool) {
    let b = banca(dono).await;
    let id = b.casas[0].paciente;
    sqlx::query("update pacientes set cpf = '11144477735' where id = $1")
        .bind(id)
        .execute(&b.dono)
        .await
        .unwrap();
    let csv = "Nome;CPF;Nascimento;Celular;Endereço;xyz\n\
        Ana Souza;529.982.247-25;01/02/1980;(11) 90000-0001;Rua A;Instagram\n\
        Nair C.;111.444.777-35;;;;\n\
        ;1;;;;\n\
        Bia Lima;123;03/04/1990;11 90000-0002;Rua B;Google\n\
        bia lima;;03/04/1990;;;\n\
        Ana S.;52998224725;;;;\n";
    let v = envia(&b, "pacientes", csv).await;
    let mapa: Vec<Option<&str>> =
        v["colunas"].as_array().unwrap().iter().map(|c| c["campo"].as_str()).collect();
    assert_eq!(mapa, [Some("nome"), Some("cpf"), Some("nascimento"), Some("telefone"), Some("rua"), None]);
    assert_eq!((&v["situacao"], &v["total"], &v["faltam"]), (&json!("lida"), &json!(6), &json!([])));
    assert_eq!(conta(&b, "select count(*) from pacientes").await, 2, "nada entra antes de confirmar");

    // A pessoa corrige as colunas, e o que não faz sentido é recusado.
    let rota = format!("/importacoes/{}/conferir", v["id"].as_str().unwrap());
    for (c, cod) in [
        (json!([null, "cpf", null, null, null, null]), "falta_coluna"),
        (json!(["nome", "nome", null, null, null, null]), "coluna_repetida"),
        (json!(["nome", "clinica_id", null, null, null, null]), "colunas_erradas"),
        (json!(["nome"]), "colunas_erradas"),
    ] {
        assert_eq!(
            erro(&b, G, "POST", &rota, Some(json!({ "versao": 1, "colunas": c }))).await,
            (S::UNPROCESSABLE_ENTITY, cod.into())
        );
    }
    let v = passo(
        &b,
        &v,
        "conferir",
        json!({ "colunas": ["nome", "cpf", "nascimento", "telefone", "rua", "conheceu"] }),
        "conferida",
    )
    .await;
    let c = &v["contas"];
    assert_eq!(
        (&c["nova"], &c["repete"], &c["erro"], &c["com_aviso"]),
        (&json!(2), &json!(3), &json!(1), &json!(1)),
        "{c}"
    );
    assert_eq!(
        linhas(&b, &v, "repete").await,
        [
            (3, "Já existe ficha com este CPF: Nair Coelho.".to_owned()),
            (6, "Repete a linha 5. O que ela tem a mais vai junto.".into()),
            (7, "Repete a linha 2. O que ela tem a mais vai junto.".into())
        ]
    );
    assert_eq!(linhas(&b, &v, "erro").await, [(4, "Falta nome.".to_owned())]);
    assert_eq!(
        linhas(&b, &v, "nova").await[1],
        (5, "Este CPF não existe. Confira os números. Ficou na ficha como estava, fora do campo.".to_owned())
    );

    let v = passo(&b, &v, "confirmar", json!({}), "pronta").await;
    assert_eq!((&v["contas"]["entrou"], &v["contas"]["repete"]), (&json!(2), &json!(3)));
    let (cpf, rua, conheceu): (String, String, String) = sqlx::query_as(
        "select p.cpf, f.rua, f.conheceu from pacientes p join pacientes_ficha f on f.paciente_id = p.id where p.nome = 'Ana Souza'")
        .fetch_one(&b.dono).await.unwrap();
    assert_eq!((cpf.as_str(), rua.as_str(), conheceu.as_str()), ("52998224725", "Rua A", "Instagram"));
    assert_eq!(conta(&b, "select count(*) from importacao_linhas where situacao = 'entrou' and (dados is not null or celulas is not null)").await, 0,
        "o que entrou não fica copiado");
    assert_eq!(
        erro(
            &b,
            G,
            "POST",
            &format!("/importacoes/{}/confirmar", v["id"].as_str().unwrap()),
            Some(json!({ "versao": v["versao"] }))
        )
        .await
        .1,
        "passo_errado"
    );

    // Alguém mexeu na Ana. A Bia ninguém tocou.
    sqlx::query("update pacientes set versao = 2 where nome = 'Ana Souza'").execute(&b.dono).await.unwrap();
    let rota = format!("/importacoes/{}/desfazer", v["id"].as_str().unwrap());
    let d = |pin: &str, m: &str| Some(json!({ "versao": v["versao"], "pin": pin, "motivo": m }));
    assert_eq!(erro(&b, G, "POST", &rota, d("0000", "lista errada")).await.1, "pin_errado");
    assert_eq!(erro(&b, G, "POST", &rota, d(PIN, "x")).await.1, "falta_motivo");
    let v = passo(&b, &v, "desfazer", json!({ "pin": PIN, "motivo": "lista errada" }), "desfeita").await;
    assert_eq!((&v["contas"]["voltou"], &v["contas"]["ficou"]), (&json!(1), &json!(1)));
    assert_eq!(linhas(&b, &v, "ficou").await, [(2, "mudou depois".to_owned())]);
    assert_eq!(conta(&b, "select count(*) from pacientes where nome = 'Bia Lima'").await, 0);
    assert_eq!(conta(&b, "select count(*) from pacientes where nome = 'Ana Souza'").await, 1);
    let h: String = sqlx::query_scalar(
        "select string_agg(acao || detalhe::text, ' ') from auditoria where alvo = 'importacao'",
    )
    .fetch_one(&b.dono)
    .await
    .unwrap();
    assert!(h.contains("importou") && h.contains("desfez_importacao") && !h.contains("Ana"), "{h}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn so_quem_pode_e_so_na_propria_casa(dono: PgPool) {
    let b = banca(dono).await;
    let v =
        envia(&b, "procedimentos", "Procedimento;Valor\nLimpeza;R$ 1.234,50\nlimpeza;10\nConsulta;x\n").await;
    let id = v["id"].as_str().unwrap();
    for c in [R, P, E, F] {
        let (st, ..) =
            b.pede_arquivo(0, c, "POST", "/importacoes/enviar?tipo=pacientes", b"Nome\nAna".to_vec()).await;
        assert_eq!(st, S::FORBIDDEN);
        for (m, rota) in [
            ("GET", "/importacoes".to_owned()),
            ("GET", format!("/importacoes/{id}")),
            ("GET", format!("/importacoes/{id}/linhas")),
            ("POST", format!("/importacoes/{id}/conferir")),
            ("POST", format!("/importacoes/{id}/confirmar")),
        ] {
            let corpo = (m == "POST").then(|| json!({ "versao": 1 }));
            assert_eq!(b.pede(0, c, m, &rota, corpo).await.0, S::FORBIDDEN, "{rota}");
        }
    }
    // A casa ao lado não vê, não anda e não desfaz.
    assert_eq!(b.pede(1, G, "GET", "/importacoes", None).await.1["itens"], json!([]));
    assert_eq!(b.pede(1, G, "GET", &format!("/importacoes/{id}"), None).await.0, S::NOT_FOUND);
    assert_eq!(b.pede(1, G, "GET", &format!("/importacoes/{id}/linhas"), None).await.1["itens"], json!([]));
    for (r, c) in [
        ("conferir", json!({ "versao": 1 })),
        ("confirmar", json!({ "versao": 1 })),
        ("desfazer", json!({ "versao": 1, "pin": PIN, "motivo": "lista errada" })),
    ] {
        assert_eq!(b.pede(1, G, "POST", &format!("/importacoes/{id}/{r}"), Some(c)).await.0, S::NOT_FOUND);
    }
    let v = passo(&b, &v, "conferir", json!({}), "conferida").await;
    assert_eq!(
        (&v["contas"]["nova"], &v["contas"]["repete"], &v["contas"]["erro"]),
        (&json!(1), &json!(1), &json!(1)),
        "{v}"
    );
    let v = passo(&b, &v, "confirmar", json!({}), "pronta").await;
    assert_eq!(conta(&b, "select preco from procedimentos").await, 123_450);
    passo(&b, &v, "desfazer", json!({ "pin": PIN, "motivo": "tabela velha" }), "desfeita").await;
    assert_eq!(conta(&b, "select count(*) from procedimentos").await, 0);

    for (corpo, cod) in [
        (&b"Nome\n"[..], "planilha_vazia"),
        (b"%PDF-1", "planilha_estragada"),
        (b"PK\x03\x04", "planilha_estragada"),
    ] {
        let (st, _, r) =
            b.pede_arquivo(0, G, "POST", "/importacoes/enviar?tipo=pacientes", corpo.to_vec()).await;
        assert_eq!((st, codigo(&serde_json::from_slice(&r).unwrap())), (S::UNPROCESSABLE_ENTITY, cod));
    }
    // Endereço incompleto também se explica em português.
    for (rota, cod) in [
        ("/importacoes/enviar", "tipo_desconhecido"),
        ("/importacoes/enviar?tipo=pacientes&id=nada", "pedido_invalido"),
    ] {
        let (st, _, r) = b.pede_arquivo(0, G, "POST", rota, b"Nome\nAna".to_vec()).await;
        assert_eq!((st, codigo(&serde_json::from_slice(&r).unwrap())), (S::UNPROCESSABLE_ENTITY, cod));
    }
    let (st, ..) =
        b.pede_arquivo(0, G, "POST", "/importacoes/enviar?tipo=pacientes", vec![b'a'; (10 << 20) + 1]).await;
    assert_eq!(st, S::UNPROCESSABLE_ENTITY);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn agenda_futura(dono: PgPool) {
    let b = banca(dono).await;
    let c = &b.casas[0];
    let tipo = Uuid::now_v7();
    sqlx::query(
        "insert into tipos_atendimento (clinica_id, id, nome, duracao_min) values ($1, $2, 'Retorno', 30)",
    )
    .bind(c.id)
    .bind(tipo)
    .execute(&b.dono)
    .await
    .unwrap();
    sqlx::query("insert into pacientes (clinica_id, id, nome, cpf) values ($1, $2, 'Ana Souza', '52998224725'), ($1, $3, 'Ana Souza', null)")
        .bind(c.id).bind(Uuid::now_v7()).bind(Uuid::now_v7()).execute(&b.dono).await.unwrap();
    let dia = (time::OffsetDateTime::now_utc() + time::Duration::days(20)).date();
    let d = format!("{:02}/{:02}/{}", dia.day(), u8::from(dia.month()), dia.year());
    // O dia seguinte está fechado.
    let depois = dia.next_day().unwrap();
    let d2 = format!("{:02}/{:02}/{}", depois.day(), u8::from(depois.month()), depois.year());
    let csv = format!(
        "Data;Hora;Paciente;CPF;Médico;Tipo;Duração\n\
        {d};09:00;Nair Coelho;;Marina Falcão;retorno;45\n\
        {d};09:30;Ana Souza;529.982.247-25;Dra. Marina;Retorno;\n\
        {d};10h;Ana Souza;;Dra. Marina;Retorno;\n\
        {d};10h;Ana Souza;52998224725;Dra. Marina;Retorno;\n\
        {d};11h;Ninguém Aqui;;Dra. Marina;Retorno;\n\
        01/02/2020;11h;Nair Coelho;;Dra. Marina;Retorno;\n\
        {d};12h;Nair Coelho;;Dr. Outro;Retorno;\n\
        {d};12h;Nair Coelho;;Dra. Marina;Cirurgia;\n\
        {d2};12h;Nair Coelho;;Dra. Marina;Retorno;\n"
    );
    let v = envia(&b, "agenda", &csv).await;
    let v = passo(&b, &v, "conferir", json!({}), "conferida").await;
    let erros = linhas(&b, &v, "erro").await;
    assert_eq!(erros.iter().map(|e| e.0).collect::<Vec<_>>(), [3, 4, 6, 7, 8, 9], "{erros:?}");
    assert!(
        // 09:30 bate com 09:00 de 45 minutos: a prévia já diz, e não promete o que não entra.
        erros[0].1.contains("linha 2")
            && erros[1].1.contains("mais de uma")
            && erros[2].1.contains("Não achei este")
            && erros[3].1.contains("Já passou"),
        "{erros:?}"
    );
    // Entre a prévia e o sim, a clínica fechou o dia seguinte: o banco barra, e só essa linha fica.
    sqlx::query("insert into bloqueios (clinica_id, id, inicio, fim, motivo, criado_por) select $1, $2, $3::date, $3::date + 1, 'Feriado', $4")
        .bind(c.id).bind(Uuid::now_v7()).bind(depois).bind(c.pessoas[&G].id).execute(&b.dono).await.unwrap();
    let v = passo(&b, &v, "confirmar", json!({}), "pronta").await;
    assert_eq!(v["contas"]["entrou"], 2, "{v}");
    let erros = linhas(&b, &v, "erro").await;
    assert!(erros.iter().any(|e| e.0 == 10 && e.1.contains("bloqueado")), "{erros:?}");
    let hora: String = sqlx::query_scalar(
        "select to_char(min(inicio) at time zone 'America/Sao_Paulo', 'HH24:MI') from compromissos",
    )
    .fetch_one(&b.dono)
    .await
    .unwrap();
    assert_eq!(hora, "09:00", "no fuso da clínica");

    // O mesmo arquivo de novo não marca em dobro.
    let w = envia(&b, "agenda", &csv).await;
    let w = passo(&b, &w, "conferir", json!({}), "conferida").await;
    assert_eq!(w["contas"]["repete"], 2, "{w}");

    // Uma pessoa já chegou: esse horário fica, o outro sai.
    sqlx::query("update compromissos set situacao = 'chegou', versao = 2 where inicio = (select min(inicio) from compromissos)")
        .execute(&b.dono).await.unwrap();
    let v = passo(&b, &v, "desfazer", json!({ "pin": PIN, "motivo": "semana errada" }), "desfeita").await;
    assert_eq!((&v["contas"]["voltou"], &v["contas"]["ficou"]), (&json!(1), &json!(1)));
}

/// Quem já está na agenda quando o arquivo chega, a tantos dias de hoje: um plantão de 12 horas que atravessa a noite, um
/// horário cancelado e um da própria Nair. Devolve o arquivo que encosta neles.
pub async fn agenda_cheia(b: &Banca, tipo: Uuid) -> String {
    let c = &b.casas[0];
    let outra = Uuid::now_v7();
    sqlx::query("insert into pacientes (clinica_id, id, nome) values ($1, $2, 'Ana Souza')")
        .bind(c.id)
        .bind(outra)
        .execute(&b.dono)
        .await
        .unwrap();
    for (quem, dia, hora, minutos, situacao) in [
        (outra, 20, "18:00", 720, "marcado"),
        (outra, 21, "08:00", 60, "cancelado"),
        (c.paciente, 21, "12:00", 45, "confirmado"),
    ] {
        sqlx::query(
            "insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, situacao, criado_por) \
             select $1, $2, $3, d.id, $4, i, i + make_interval(mins => $7), $8, $9 from profissionais d, \
               (select ((now() at time zone 'America/Sao_Paulo')::date + $5 + $6::time) at time zone 'America/Sao_Paulo' as i) h \
             where d.clinica_id = $1 and d.nome like '%Marina%'",
        )
        .bind(c.id)
        .bind(Uuid::now_v7())
        .bind(quem)
        .bind(tipo)
        .bind(dia)
        .bind(hora)
        .bind(minutos)
        .bind(situacao)
        .bind(c.pessoas[&R].id)
        .execute(&b.dono)
        .await
        .unwrap();
    }
    let (d, d1): (String, String) = sqlx::query_as(
        "select to_char(h + 20, 'DD/MM/YYYY'), to_char(h + 21, 'DD/MM/YYYY') from (select (now() at time zone 'America/Sao_Paulo')::date as h) x",
    )
    .fetch_one(&b.dono)
    .await
    .unwrap();
    format!(
        "Data;Hora;Paciente;Médico;Tipo;Duração\n\
        {d};17:30;Nair Coelho;Marina Falcão;Consulta;30\n\
        {d};17:45;Nair Coelho;Marina Falcão;Consulta;30\n\
        {d1};05:30;Nair Coelho;Marina Falcão;Consulta;30\n\
        {d1};06:00;Nair Coelho;Marina Falcão;Consulta;30\n\
        {d1};08:00;Nair Coelho;Marina Falcão;Consulta;30\n\
        {d1};08:15;Nair Coelho;Marina Falcão;Consulta;30\n\
        {d1};12:00;Nair Coelho;Marina Falcão;Consulta;30\n"
    )
}

/// Encostar não é bater, o que atravessa a noite ainda ocupa a manhã, e a volta tira só o que entrou.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn agenda_que_encosta_na_que_ja_existe(dono: PgPool) {
    let b = banca(dono).await;
    let tipo = Uuid::now_v7();
    sqlx::query(
        "insert into tipos_atendimento (clinica_id, id, nome, duracao_min) values ($1, $2, 'Consulta', 30)",
    )
    .bind(b.casas[0].id)
    .bind(tipo)
    .execute(&b.dono)
    .await
    .unwrap();
    let csv = agenda_cheia(&b, tipo).await;
    let so_n = |l: Vec<(i64, String)>| l.into_iter().map(|l| l.0).collect::<Vec<_>>();
    let v = passo(&b, &envia(&b, "agenda", &csv).await, "conferir", json!({}), "conferida").await;
    assert_eq!(so_n(linhas(&b, &v, "nova").await), [2, 5, 6]);
    assert_eq!(so_n(linhas(&b, &v, "repete").await), [8]);
    let erros = linhas(&b, &v, "erro").await;
    // 08:15 só bate com 08:00 do próprio arquivo.
    assert!(
        erros[..2].iter().all(|e| e.1.contains("Já há alguém")) && erros[2].1.contains("linha 6"),
        "{erros:?}"
    );
    assert_eq!(so_n(erros), [3, 4, 7]);
    let v = passo(&b, &v, "confirmar", json!({}), "pronta").await;
    assert_eq!((so_n(linhas(&b, &v, "erro").await), &v["contas"]["entrou"]), (vec![3, 4, 7], &json!(3)));

    let w = passo(&b, &envia(&b, "agenda", &csv).await, "conferir", json!({}), "conferida").await;
    assert_eq!(so_n(linhas(&b, &w, "repete").await), [2, 5, 6, 8], "o mesmo arquivo outra vez");
    let v = passo(&b, &v, "desfazer", json!({ "pin": PIN, "motivo": "semana errada" }), "desfeita").await;
    assert_eq!(v["contas"]["voltou"], 3, "{v}");
    assert_eq!(conta(&b, "select count(*) from compromissos").await, 3);
}

/// Paciente importado que já tem horário não some quando a importação é desfeita.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn desfazer_nao_leva_quem_ja_esta_em_uso(dono: PgPool) {
    let b = banca(dono).await;
    let c = &b.casas[0];
    let v = envia(&b, "pacientes", "Nome\nAna Souza\nBia Lima\n").await;
    let v = passo(&b, &v, "conferir", json!({}), "conferida").await;
    let v = passo(&b, &v, "confirmar", json!({}), "pronta").await;
    sqlx::query(
        "insert into alergias (clinica_id, id, paciente_id, substancia, gravidade, registrada_por) \
        select $1, $2, id, 'Dipirona', 'grave', $3 from pacientes where nome = 'Ana Souza'",
    )
    .bind(c.id)
    .bind(Uuid::now_v7())
    .bind(c.pessoas[&P].id)
    .execute(&b.dono)
    .await
    .unwrap();
    let v = passo(&b, &v, "desfazer", json!({ "pin": PIN, "motivo": "lista errada" }), "desfeita").await;
    assert_eq!(linhas(&b, &v, "ficou").await, [(2, "já está em uso".to_owned())]);
    assert_eq!(conta(&b, "select count(*) from pacientes where nome = 'Bia Lima'").await, 0);
}

/// Vinte mil linhas, com os números na tela: `cargo test --release -p cadastro vinte_mil -- --ignored --nocapture`.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
#[ignore = "demora, é para medir"]
async fn vinte_mil_linhas(dono: PgPool) {
    use std::fmt::Write as _;
    let b = banca(dono).await;
    let mut csv = String::from("Nome;Nascimento;Celular;Rua;Cidade;UF\n");
    for i in 0..20_000 {
        writeln!(
            csv,
            "Pessoa {} Sobrenome {i};{:02}/{:02}/19{:02};(11) 9{:04}-{:04};Rua {i};São Paulo;SP",
            i % 97,
            i % 28 + 1,
            i % 12 + 1,
            i % 90 + 10,
            i / 1000,
            i % 1000
        )
        .unwrap();
    }
    let t = std::time::Instant::now();
    let conta_tempo = |o_que: &str| eprintln!("{o_que}: {:.1} s", t.elapsed().as_secs_f32());
    let v = envia(&b, "pacientes", &csv).await;
    conta_tempo("recebida");
    let v = passo(&b, &v, "conferir", json!({}), "conferida").await;
    conta_tempo("conferida");
    // Já passou de dois minutos uma vez, quando o banco errava o plano por falta de estatística.
    assert!(t.elapsed().as_secs() < 45, "conferir ficou lento de novo");
    assert_eq!(v["contas"]["nova"], 20_000, "{}", v["contas"]);
    let v = passo(&b, &v, "confirmar", json!({}), "pronta").await;
    conta_tempo("dentro");
    assert_eq!(v["contas"]["entrou"], 20_000);
    let v = passo(&b, &v, "desfazer", json!({ "pin": PIN, "motivo": "era só medida" }), "desfeita").await;
    conta_tempo("desfeita");
    assert_eq!(v["contas"]["voltou"], 20_000);
}

/// Clínica de animal: o CPF da planilha é do tutor, e o segundo animal dele também entra.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn planilha_com_dois_animais_do_mesmo_tutor(dono: PgPool) {
    let b = banca(dono).await;
    b.atende(&["veterinaria"]).await;
    let csv = "Nome;CPF;Celular\nThor;529.982.247-25;(11) 90000-0001\nLuna;529.982.247-25;(11) 90000-0001\n\
        Thor;529.982.247-25;\n";
    let v = envia(&b, "pacientes", csv).await;
    let campos: Vec<Value> = v["colunas"].as_array().unwrap().iter().map(|c| c["campo"].clone()).collect();
    let v = passo(&b, &v, "conferir", json!({ "colunas": campos }), "conferida").await;
    let novas = linhas(&b, &v, "nova").await;
    assert_eq!(novas.len(), 2, "{novas:?}");
    assert!(novas[1].1.contains("O CPF é do tutor"), "{novas:?}");
    assert_eq!(linhas(&b, &v, "repete").await.len(), 1);
    passo(&b, &v, "confirmar", json!({}), "pronta").await;
    assert_eq!(conta(&b, "select count(*) from pacientes where nome in ('Thor', 'Luna')").await, 2);
}

/// O nome que o arquivo traz liga a ficha ao convênio da casa. O que não casa entra como veio, para alguém dizer qual é.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_convenio_do_arquivo_se_liga_ao_da_casa(dono: PgPool) {
    let b = banca(dono).await;
    let cedro = Uuid::now_v7();
    sqlx::query("insert into convenios (clinica_id, id, nome, tambem) values ($1, $2, 'Cedro Saúde', '{Cedro}'), ($3, gen_random_uuid(), 'Lavanda', '{}')")
        .bind(b.casas[0].id).bind(cedro).bind(b.casas[1].id).execute(&b.dono).await.unwrap();
    let csv = "Nome;Nascimento;Convênio\nAna Souza;01/02/1980;CEDRO\nBia Lima;03/04/1990;Lavanda\nCaio Reis;05/06/1970;Particular\n";
    let v = envia(&b, "pacientes", csv).await;
    let v = passo(&b, &v, "conferir", json!({ "colunas": ["nome", "nascimento", "convenio"] }), "conferida")
        .await;
    let v = passo(&b, &v, "confirmar", json!({}), "pronta").await;
    assert_eq!(v["contas"]["entrou"], 3, "{v}");
    let l: Vec<(String, Option<String>, Option<Uuid>)> = sqlx::query_as(
        "select nome, convenio, convenio_id from pacientes where nome <> 'Nair Coelho' order by nome",
    )
    .fetch_all(&b.dono)
    .await
    .unwrap();
    assert_eq!(
        l,
        [
            ("Ana Souza".into(), Some("Cedro Saúde".into()), Some(cedro)),
            // Nome que aparece uma vez só e a casa não conhece não se prova convênio: fica escrito, fechado.
            ("Bia Lima".into(), None, None),
            ("Caio Reis".into(), None, None),
        ]
    );
    assert_eq!(
        conta(&b, "select count(*) from trazidos where tipo = 'anotacao' and texto = 'Convênio: Lavanda'")
            .await,
        1
    );
    passo(&b, &v, "desfazer", json!({ "pin": PIN, "motivo": "lista errada" }), "desfeita").await;
    assert_eq!(conta(&b, "select count(*) from pacientes").await, 2);
}

/// Uma planilha como outro sistema exporta: Windows-1252, ponto e vírgula, nomes de coluna próprios, DDD à parte e datas em
/// dois formatos. Nada do que serve se perde.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_exportacao_de_outro_sistema_entra_inteira(dono: PgPool) {
    let b = banca(dono).await;
    sqlx::query("insert into clinica_ficha (clinica_id, telefone) values ($1, '(67) 3000-0000')")
        .bind(b.casas[0].id)
        .execute(&b.dono)
        .await
        .unwrap();
    let csv = "NOME DO PACIENTE;DT. NASC.;DDD;CELULAR;CONVÊNIO;Nº CARTEIRINHA;VALIDADE CARTEIRINHA;OBSERVAÇÕES\r\n\
        José Conceição;01/02/1980;011;90000-0001;Particular;;;Prefere manhã\r\n\
        Lúcia Brandão;1990-04-03;21;90000-0002;Amparo;000123-45;2099-12-31;\r\n\
        Íris Falcão;05-06-70;;90000-0003;Amparo;778;31/12/2099;\r\n\
        Otávio Leão;07/08/1966;31;(11) 90000-0004;;;;\r\n";
    // Cada letra com acento em um byte só, como o Windows antigo escreve.
    let velho: Vec<u8> = csv.chars().map(|c| u8::try_from(u32::from(c)).unwrap()).collect();
    let (st, _, v) =
        b.pede_arquivo(0, G, "POST", "/importacoes/enviar?tipo=pacientes&nome=Exportacao.csv", velho).await;
    let v: Value = serde_json::from_slice(&v).unwrap();
    assert_eq!(st, S::CREATED, "{v}");
    let mapa: Vec<Option<&str>> =
        v["colunas"].as_array().unwrap().iter().map(|c| c["campo"].as_str()).collect();
    assert_eq!(
        mapa,
        ["nome", "nascimento", "ddd", "telefone", "convenio", "carteirinha", "convenio_validade", "",]
            .map(|c| (!c.is_empty()).then_some(c))
    );
    let v = passo(&b, &v, "conferir", json!({}), "conferida").await;
    assert_eq!(
        (&v["contas"]["nova"], &v["contas"]["com_aviso"]),
        (&json!(4), &json!(2)),
        "{:?}",
        linhas(&b, &v, "nova").await
    );
    assert!(linhas(&b, &v, "nova").await[2].1.contains("sem DDD e entra com o da clínica, 67"));
    passo(&b, &v, "confirmar", json!({}), "pronta").await;
    let l: Vec<(String, String, String, Option<String>)> = sqlx::query_as(
        "select p.nome, p.nascimento::text, p.telefone, f.carteirinha from pacientes p left join pacientes_ficha f on f.paciente_id = p.id \
         where p.nome <> 'Nair Coelho' order by p.nascimento",
    )
    .fetch_all(&b.dono)
    .await
    .unwrap();
    let certo = |n: &str, d: &str, t: &str, c: Option<&str>| {
        (n.to_owned(), d.to_owned(), t.to_owned(), c.map(str::to_owned))
    };
    assert_eq!(
        l,
        [
            certo("Otávio Leão", "1966-08-07", "(11) 90000-0004", None),
            certo("Íris Falcão", "1970-06-05", "(67) 90000-0003", Some("778")),
            certo("José Conceição", "1980-02-01", "(11) 90000-0001", None),
            certo("Lúcia Brandão", "1990-04-03", "(21) 90000-0002", Some("000123-45")),
        ]
    );
}

/// Só o nome igual não diz se é a mesma pessoa. A planilha espera a resposta, e o que fica de fora sai num arquivo só.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn mesmo_nome_pergunta_e_o_que_ficou_de_fora_volta_num_arquivo(dono: PgPool) {
    let b = banca(dono).await;
    sqlx::query("insert into pacientes (clinica_id, id, nome, nascimento, telefone) values \
         ($1, gen_random_uuid(), 'Ana Souza', '1980-02-01', '(11) 90000-0001'), ($1, gen_random_uuid(), 'Bia Lima', '1990-04-03', null), \
         ($2, gen_random_uuid(), 'Caio Reis', null, null)")
        .bind(b.casas[0].id).bind(b.casas[1].id).execute(&b.dono).await.unwrap();
    let csv = "Nome;Nascimento;Celular;Obs\n\
        Ana Souza;;;primeira\n\
        Bia Lima;05/05/1985;;outra data, outra pessoa\n\
        Caio Reis;;;da casa ao lado\n\
        ANA SOUZA;;(21) 90000-0009;=1+1\n\
        ;01/01/1990;+55 11 90000-0005;\"sem nome; com ponto e vírgula\"\n";
    let v = envia(&b, "pacientes", csv).await;
    let v = passo(&b, &v, "conferir", json!({}), "conferida").await;
    let c = &v["contas"];
    assert_eq!((&c["nova"], &c["mesmo_nome"], &c["com_aviso"]), (&json!(4), &json!(2), &json!(0)), "{c}");
    let l = linhas(&b, &v, "nova").await;
    assert_eq!(
        l[0].1,
        "Já existe ficha com este nome: nascimento 01/02/1980, telefone com final 0001, nunca veio."
    );
    assert!(l[1].1.is_empty() && l[2].1.is_empty(), "{l:?}");

    let rota = format!("/importacoes/{}", v["id"].as_str().unwrap());
    let sem = Some(json!({ "versao": v["versao"] }));
    assert_eq!(
        erro(&b, G, "POST", &format!("{rota}/confirmar"), sem).await,
        (S::CONFLICT, "mesmo_nome".into())
    );
    // A da linha 5 é outra pessoa. A da linha 2 é a mesma.
    let v = passo(&b, &v, "confirmar", json!({ "outras": [5] }), "pronta").await;
    assert_eq!((&v["contas"]["entrou"], &v["contas"]["completou"]), (&json!(3), &json!(1)), "{v}");
    assert_eq!(conta(&b, "select count(*) from pacientes where nome ilike 'ana souza'").await, 2);
    // "Obs" é texto livre: fica na ficha, e a recepção não lê.
    assert_eq!(conta(&b, "select count(*) from pacientes_ficha where observacao is not null").await, 0);
    assert_eq!(
        conta(&b, "select count(*) from trazidos where tipo = 'anotacao' and texto = 'Obs: primeira'").await,
        1
    );

    let (st, h, t) = b.pede_arquivo(0, G, "GET", &format!("{rota}/fora"), vec![]).await;
    assert_eq!(st, S::OK);
    assert!(h["content-disposition"].to_str().unwrap().contains("ficou-de-fora-lista.csv"));
    assert_eq!(
        String::from_utf8(t.clone()).unwrap(),
        "\u{feff}Nome;Nascimento;Celular;Obs;Linha no arquivo;Por que ficou de fora\r\n\
         ;01/01/1990;+55 11 90000-0005;;6;Falta nome. Há texto que só quem vê prontuário lê: conserte esta linha no arquivo que você mandou.\r\n"
    );
    // Consertado, o mesmo arquivo volta a entrar: as duas colunas do fim não atrapalham.
    let certo = String::from_utf8(t).unwrap().replace("\n;01/01/1990", "\nRosa Dias;01/01/1990");
    let v = envia(&b, "pacientes", &certo).await;
    let v = passo(&b, &v, "conferir", json!({}), "conferida").await;
    assert_eq!((&v["contas"]["nova"], &v["contas"]["mesmo_nome"]), (&json!(1), &json!(0)), "{v}");

    assert_eq!(b.pede(1, G, "GET", &format!("{rota}/fora"), None).await.0, S::NOT_FOUND);
    for cargo in [R, P, E, F] {
        assert_eq!(b.pede(0, cargo, "GET", &format!("{rota}/fora"), None).await.0, S::FORBIDDEN);
    }
}

/// A planilha do primeiro dia traz a alergia para a ficha, e nenhuma coluna some nem se inverte.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn alergia_da_planilha_entra_na_ficha_e_coluna_importante_nao_some(dono: PgPool) {
    let b = banca(dono).await;
    let longo = "Losartana 50 mg de manhã. ".repeat(60);
    let csv = format!(
        "Nome;Nascimento;Alergias;Medicamentos em uso;Alergia antiga;Não pode tomar;Time;Obs\n\
         Ana Souza;01/02/1980;Penicilina, dipirona;{longo};Látex;AAS;Azul;Prefere manhã\n\
         Bia Lima;;;;;;;Alérgica a iodo\n\
         Caio Reis;;Nega alergias;nenhum;;;;\n\
         Ana Souza;01/02/1980;Iodo;;;;;\n"
    );
    let v = envia(&b, "pacientes", &csv).await;
    let achadas: Vec<(Option<&str>, Option<&str>)> = v["colunas"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| (c["campo"].as_str(), c["cuidado"].as_str()))
        .collect();
    assert_eq!(
        achadas,
        [
            (Some("nome"), None),
            (Some("nascimento"), None),
            (Some("alergias"), Some("alergia")),
            (Some("remedios"), Some("remedio")),
            (Some("alergias"), Some("alergia")),
            (None, Some("alergia")),
            (None, None),
            (None, Some("alergia")),
        ]
    );
    let v = passo(&b, &v, "conferir", json!({}), "conferida").await;
    assert_eq!((&v["com_alergia"], &v["contas"]["repete"]), (&json!(2), &json!(1)), "{v}");
    // Nos outros campos, duas colunas são recusadas.
    let duas = json!({ "versao": v["versao"], "colunas": ["nome", "nome", "alergias", "remedios", "alergias", null, null, null] });
    let conferir = format!("/importacoes/{}/conferir", v["id"].as_str().unwrap());
    assert_eq!(erro(&b, G, "POST", &conferir, Some(duas)).await.1, "coluna_repetida");
    let v = passo(&b, &v, "confirmar", json!({}), "pronta").await;
    assert_eq!((&v["contas"]["entrou"], &v["com_alergia"]), (&json!(3), &json!(2)), "{v}");

    let l: Vec<(String, String, bool, bool)> = sqlx::query_as(
        "select p.nome, a.substancia, a.conferida_em is null, coalesce(a.reacao, '') like 'Pode ser alergia, confira.%' \
         from alergias a join pacientes p on p.id = a.paciente_id where a.trazida_de is not null order by p.nome, a.substancia collate \"C\"",
    )
    .fetch_all(&b.dono)
    .await
    .unwrap();
    assert_eq!(
        l,
        [
            ("Ana Souza", "AAS", true),
            ("Ana Souza", "Iodo", false),
            ("Ana Souza", "Látex", false),
            ("Ana Souza", "Penicilina", false),
            ("Ana Souza", "dipirona", false),
            ("Bia Lima", "iodo", true),
        ]
        .map(|(p, a, talvez)| (p.to_owned(), a.to_owned(), true, talvez))
    );
    let t: Vec<(String, String, String)> = sqlx::query_as(
        "select p.nome, t.tipo, t.texto from trazidos t join pacientes p on p.id = t.paciente_id order by 1, 2",
    )
    .fetch_all(&b.dono)
    .await
    .unwrap();
    let tem = |p: &str, tipo: &str, x: &str| t.iter().any(|t| t.0 == p && t.1 == tipo && t.2.contains(x));
    assert!(
        tem("Ana Souza", "remedio", longo.trim()) && tem("Ana Souza", "anotacao", "Não pode tomar: AAS"),
        "{t:?}"
    );
    assert!(
        tem("Ana Souza", "anotacao", "Time: Azul") && tem("Caio Reis", "anotacao", "Nega alergias"),
        "{t:?}"
    );
    // O recado que fala de alergia não fica no balcão.
    assert!(tem("Bia Lima", "anotacao", "Obs: Alérgica a iodo"), "{t:?}");
    assert_eq!(conta(&b, "select count(*) from pacientes_ficha where observacao is not null").await, 0);
    // Célula vazia e "nega" não viram resposta: ninguém perguntou ainda.
    assert_eq!(conta(&b, "select count(*) from pacientes where alergia_perguntada_em is not null").await, 0);

    // Desfazer leva a alergia junto da ficha que ninguém tocou.
    passo(&b, &v, "desfazer", json!({ "pin": PIN, "motivo": "lista errada" }), "desfeita").await;
    assert_eq!(conta(&b, "select count(*) from alergias where trazida_de is not null").await, 0);
    assert_eq!(conta(&b, "select count(*) from trazidos").await, 0);
}

/// A linha que pode ser a mesma pessoa de outra pergunta antes, e a resposta vale: a mesma soma, a outra ganha ficha. O CPF
/// da mãe na linha do filho não apaga o filho.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn linha_parecida_pergunta_antes(dono: PgPool) {
    let b = banca(dono).await;
    let csv = "Nome;CPF;Nascimento;Celular;Alergia\n\
        Ana Souza;529.982.247-25;01/02/1980;(92) 99123-0001;\n\
        Téo Souza;529.982.247-25;;;\n\
        Bia Lima;;;(92) 99123-0002;\n\
        Bia Lima;;;;dipirona\n\
        Caio Reis;;;(92) 99123-0003;\n\
        Caio R. Filho;;;92 99123 0003;iodo\n\
        Davi Dias;;01/01/1970;;\n\
        Davi Dias;;02/02/1999;;\n\
        Lia Souza;529.982.247-25;03/04/2019;;\n";
    let v = envia(&b, "pacientes", csv).await;
    let v = passo(&b, &v, "conferir", json!({}), "conferida").await;
    let nova = linhas(&b, &v, "nova").await;
    assert_eq!((&v["contas"]["nova"], &v["contas"]["mesmo_nome"]), (&json!(9), &json!(4)), "{nova:?}");
    assert_eq!(nova[1].1, "Tem o mesmo CPF da linha 2, e o nome ou o nascimento é outro.");
    assert_eq!(nova[3].1, "Tem o mesmo nome da linha 4.");
    assert_eq!(nova[5].1, "Tem o mesmo telefone e o mesmo primeiro nome da linha 6.");
    let rota = format!("/importacoes/{}/confirmar", v["id"].as_str().unwrap());
    assert_eq!(
        erro(&b, G, "POST", &rota, Some(json!({ "versao": v["versao"], "guardar": true }))).await.1,
        "mesmo_nome"
    );
    assert!(
        nova[8].1.starts_with("Tem o mesmo CPF da linha 3"),
        "não é a mãe, que nasceu noutro dia; do irmão, ninguém sabe: {nova:?}"
    );
    // O filho é outra pessoa, a Bia é a mesma, e o Caio Filho é outro.
    let v = passo(&b, &v, "confirmar", json!({ "outras": [3, 7, 10] }), "pronta").await;
    assert_eq!((&v["contas"]["entrou"], &v["contas"]["repete"]), (&json!(8), &json!(1)), "{v}");
    assert_eq!(conta(&b, "select count(*) from alergias a join pacientes p on p.id = a.paciente_id where p.nome = 'Bia Lima' and a.substancia = 'dipirona'").await, 1);
    assert_eq!(
        conta(&b, "select count(*) from pacientes where nome in ('Téo Souza', 'Lia Souza') and cpf is null")
            .await,
        2
    );
    assert_eq!(
        conta(&b, "select count(*) from trazidos where texto like '%529%'").await,
        2,
        "o número não some"
    );

    // A aba só de alergias, mandada depois, chega às fichas que já existem, e desfazer tira só ela.
    let v = envia(&b, "pacientes", "Nome;CPF;Alergia;Celular\nAna Souza;52998224725;látex;(92) 99999-8888\n")
        .await;
    let v = passo(&b, &v, "conferir", json!({}), "conferida").await;
    assert_eq!((&v["contas"]["completa"], &v["com_alergia"]), (&json!(1), &json!(1)), "{v}");
    let v = passo(&b, &v, "confirmar", json!({}), "pronta").await;
    assert_eq!(v["contas"]["completou"], 1, "{v}");
    assert_eq!(conta(&b, "select count(*) from alergias where substancia = 'látex'").await, 1);
    // O telefone de antes fica, e o novo fica escrito.
    assert_eq!(conta(&b, "select count(*) from pacientes where telefone = '(92) 99123-0001'").await, 1);
    assert_eq!(conta(&b, "select count(*) from trazidos where texto like '%99999-8888%'").await, 1);
    passo(&b, &v, "desfazer", json!({ "pin": PIN, "motivo": "lista errada" }), "desfeita").await;
    assert_eq!(conta(&b, "select count(*) from alergias where substancia = 'látex'").await, 0);
    assert_eq!(conta(&b, "select count(*) from pacientes where nome = 'Ana Souza'").await, 1);
}
