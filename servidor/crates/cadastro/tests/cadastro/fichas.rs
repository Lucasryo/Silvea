use apoio::Banca;
use axum::http::StatusCode as S;
use nucleo::{
    desfazer::{Acao, Area, Peso},
    sessao::Quem,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{E, F, G, P, R, banca, codigo, erro};

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn ficha_do_paciente(dono: PgPool) {
    let b = banca(dono).await;
    let rota = format!("/pacientes/{}/ficha", b.casas[0].paciente);
    let (st, f) = b.pede(0, R, "GET", &rota, None).await;
    assert_eq!(
        (st, &f["versao"], &f["ativo"], &f["cep"]),
        (S::OK, &json!(0), &json!(true), &Value::Null),
        "{f}"
    );
    assert_eq!(f["faltam"]["documento"], json!(["cpf"]));

    let m = json!({ "versao": 0, "cep": "01310-100", "rua": "Avenida Paulista", "numero": 1000, "bairro": "Bela Vista",
        "cidade": "São Paulo", "uf": "sp", "ibge": "3550308", "mae": "Rosa Coelho", "sexo": "feminino",
        "tratamento": "Dona Nair", "emergencia_nome": "Lia Coelho", "emergencia_telefone": "(11) 90000-0000" });
    let (st, f) = b.pede(0, R, "PATCH", &rota, Some(m.clone())).await;
    assert_eq!(
        (st, &f["versao"], &f["cep"], &f["uf"]),
        (S::OK, &json!(1), &json!("01310100"), &json!("SP")),
        "{f}"
    );
    assert_eq!(b.pede(0, R, "PATCH", &rota, Some(m)).await.0, S::CONFLICT, "repetido com a versão velha");
    let (st, f) =
        b.pede(0, R, "PATCH", &rota, Some(json!({ "versao": 1, "tratamento": "", "ativo": false }))).await;
    assert_eq!(
        (st, &f["tratamento"], &f["cep"], &f["ativo"]),
        (S::OK, &Value::Null, &json!("01310100"), &json!(false))
    );

    for (c, cod) in [
        (json!({ "versao": 2, "uf": "RJ" }), "municipio_de_outro_estado"),
        (json!({ "versao": 2, "responsavel_cpf": "111.111.111-11" }), "cpf_invalido"),
        (json!({ "versao": 2, "clinica_id": "x" }), "pedido_invalido"),
        (json!({ "versao": 2 }), "pedido_invalido"),
        (json!({ "versao": 2, "falecido_em": "2999-01-01" }), "campo_invalido"),
    ] {
        assert_eq!(erro(&b, R, "PATCH", &rota, Some(c)).await, (S::UNPROCESSABLE_ENTITY, cod.into()));
    }
    // O histórico diz que campos mudaram, e nunca o que estava escrito.
    let h: Vec<Value> = sqlx::query_scalar("select detalhe from auditoria where acao = 'mudou' order by id")
        .fetch_all(&b.dono)
        .await
        .unwrap();
    assert_eq!(h.len(), 2);
    assert_eq!(h[1]["campos"], json!(["tratamento", "ativo"]));
    assert!(!json!(h).to_string().contains("Paulista") && !json!(h).to_string().contains("Rosa"));

    // Financeiro vê ou não vê conforme o cargo; quem não edita não edita.
    assert_eq!(b.pede(0, F, "PATCH", &rota, Some(json!({ "versao": 2, "rua": "x" }))).await.0, S::FORBIDDEN);
    // O vizinho não alcança, nem para ler nem para escrever, nem na primeira vez.
    let do_lado = format!("/pacientes/{}/ficha", b.casas[1].paciente);
    assert_eq!(b.pede(0, R, "GET", &do_lado, None).await.0, S::NOT_FOUND);
    for v in [0, 1] {
        assert_eq!(
            b.pede(0, R, "PATCH", &do_lado, Some(json!({ "versao": v, "rua": "x" }))).await.0,
            S::NOT_FOUND
        );
    }
    let n: i64 = sqlx::query_scalar("select count(*) from pacientes_ficha").fetch_one(&b.dono).await.unwrap();
    assert_eq!(n, 1);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn ficha_de_quem_assina(dono: PgPool) {
    let b = banca(dono).await;
    let id = b.casas[0].profissional;
    sqlx::query("update profissionais set conselho = 'CRM 123456 SP' where id = $1")
        .bind(id)
        .execute(&b.dono)
        .await
        .unwrap();
    let rota = format!("/profissionais/{id}/ficha");
    let (st, f) = b.pede(0, P, "GET", &rota, None).await;
    assert_eq!(
        (st, &f["conselho"], &f["numero"], &f["uf"], &f["versao"]),
        (S::OK, &json!("CRM"), &json!("123456"), &json!("SP"), &json!(0)),
        "{f}"
    );
    assert_eq!(f["faltam"]["documento"], json!(["cpf", "telefone", "endereco"]));

    let m = json!({ "versao": 0, "numero": "654321", "cpf": "529.982.247-25", "telefone": "(11) 4000-0000",
        "especialidades": [{ "nome": "Cardiologia", "rqe": "45678" }, { "nome": "Clínica médica", "rqe": null }] });
    let (st, f) = b.pede(0, P, "PATCH", &rota, Some(m)).await;
    assert_eq!(
        (st, &f["versao"], &f["especialidades"][0]["rqe"]),
        (S::OK, &json!(1), &json!("45678")),
        "{f}"
    );
    let c: String = sqlx::query_scalar("select conselho from profissionais where id = $1")
        .bind(id)
        .fetch_one(&b.dono)
        .await
        .unwrap();
    assert_eq!(c, "CRM 654321 SP", "o texto pronto acompanha");
    let (_, f) = b.pede(0, P, "PATCH", &rota, Some(json!({ "versao": 1, "telefone": null }))).await;
    assert_eq!((&f["numero"], &f["telefone"], &f["versao"]), (&json!("654321"), &Value::Null, &json!(2)));

    for (c, cod) in [
        (json!({ "versao": 2, "conselho": "ABC" }), "campo_invalido"),
        (
            json!({ "versao": 2, "especialidades": [{ "nome": "Cardiologia", "rqe": "12a" }] }),
            "especialidade_invalida",
        ),
        (json!({ "versao": 2, "especialidades": "x" }), "especialidade_invalida"),
        (json!({ "versao": 2, "numero": "12 34;" }), "registro_invalido"),
    ] {
        assert_eq!(erro(&b, P, "PATCH", &rota, Some(c)).await, (S::UNPROCESSABLE_ENTITY, cod.into()));
    }
    assert_eq!(
        erro(&b, P, "PATCH", &rota, Some(json!({ "versao": 1, "uf": "RJ" }))).await.1,
        "versao_antiga"
    );
    assert_eq!(
        erro(&b, P, "PATCH", &rota, Some(json!({ "versao": 0, "uf": "RJ" }))).await.1,
        "versao_antiga"
    );
    // Quem cuida da equipe mexe; quem não cuida e não é a pessoa, não.
    assert_eq!(b.pede(0, G, "GET", &rota, None).await.0, S::OK);
    for c in [R, E, F] {
        assert_eq!(b.pede(0, c, "GET", &rota, None).await.0, S::FORBIDDEN);
        assert_eq!(
            b.pede(0, c, "PATCH", &rota, Some(json!({ "versao": 2, "uf": "RJ" }))).await.0,
            S::FORBIDDEN
        );
    }
    let do_lado = format!("/profissionais/{}/ficha", b.casas[1].profissional);
    assert_eq!(b.pede(0, G, "GET", &do_lado, None).await.0, S::NOT_FOUND);
    assert_eq!(
        b.pede(0, G, "PATCH", &do_lado, Some(json!({ "versao": 0, "uf": "RJ" }))).await.0,
        S::NOT_FOUND
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn dados_da_clinica(dono: PgPool) {
    let b = banca(dono).await;
    let (st, f) = b.pede(0, G, "GET", "/clinica/dados", None).await;
    assert_eq!((st, &f["versao"], &f["nome"]), (S::OK, &json!(1), &json!("lumiar")), "{f}");
    let m = json!({ "versao": 1, "razao_social": "Lumiar Saúde Ltda", "cnpj": "11.222.333/0001-81", "cep": "01310100",
        "rua": "Rua das Acácias", "numero": "120", "cidade": "São Paulo", "uf": "SP", "ibge": "3550308",
        "responsavel_nome": "Dra. Marina Falcão", "responsavel_registro": "CRM 123456 SP" });
    let (st, f) = b.pede(0, G, "PATCH", "/clinica/dados", Some(m)).await;
    assert_eq!(
        (st, &f["cnpj"], &f["endereco"]),
        (S::OK, &json!("11222333000181"), &json!("Rua das Acácias, 120, São Paulo SP, CEP 01310-100")),
        "{f}"
    );
    assert_eq!(f["faltam"]["documento"], json!(["telefone"]));
    let so = |v: i32, t: Value| Some(json!({ "versao": v, "telefone": t }));
    assert_eq!(b.pede(0, G, "PATCH", "/clinica/dados", so(2, json!("11 4000-0000"))).await.0, S::OK);
    for (c, cod) in [
        (json!({ "versao": 3, "cnpj": "11222333000182" }), "cnpj_invalido"),
        (json!({ "versao": 3, "uf": "RJ" }), "municipio_de_outro_estado"),
    ] {
        assert_eq!(
            erro(&b, G, "PATCH", "/clinica/dados", Some(c)).await,
            (S::UNPROCESSABLE_ENTITY, cod.into())
        );
    }
    assert_eq!(codigo(&b.pede(0, G, "PATCH", "/clinica/dados", so(1, Value::Null)).await.1), "versao_antiga");
    for c in [R, P, E] {
        assert_eq!(b.pede(0, c, "GET", "/clinica/dados", None).await.0, S::FORBIDDEN);
        assert_eq!(b.pede(0, c, "PATCH", "/clinica/dados", so(3, Value::Null)).await.0, S::FORBIDDEN);
    }

    // O que sai no papel, inteiro e de uma vez. O resto da ficha não se mexe.
    let papel = |v: i32| {
        json!({ "versao": v, "nome": "Lumiar Clínica", "subtitulo": "Dermatologia", "endereco": "Rua Nova, 1",
            "cnpj": "12.ABC.345/01DE-35", "cnes": "", "telefone": "(11) 90000-0100" })
    };
    let (st, f) = b.pede(0, G, "PUT", "/clinica/dados", Some(papel(3))).await;
    assert_eq!(
        (st, &f["versao"], &f["cnpj"], &f["cnes"]),
        (S::OK, &json!(4), &json!("12ABC34501DE35"), &Value::Null),
        "{f}"
    );
    assert_eq!((&f["endereco"], &f["rua"]), (&json!("Rua Nova, 1"), &json!("Rua das Acácias")));
    assert_eq!(f, b.pede(0, G, "GET", "/clinica/dados", None).await.1);
    assert_eq!(erro(&b, G, "PUT", "/clinica/dados", Some(papel(3))).await.1, "versao_antiga");
    for (campo, x, cod) in [
        ("cnpj", json!("11222333000182"), "cnpj_invalido"),
        ("cnes", json!("12"), "campo_invalido"),
        ("nome", json!(" "), "nome_invalido"),
        ("nome", Value::Null, "nome_invalido"),
        ("telefone", json!("ligue já"), "campo_invalido"),
        ("subtitulo", json!("x".repeat(81)), "campo_invalido"),
        ("cor", json!("#0F6478"), "pedido_invalido"),
    ] {
        let mut m = papel(4);
        m[campo] = x;
        assert_eq!(
            erro(&b, G, "PUT", "/clinica/dados", Some(m)).await,
            (S::UNPROCESSABLE_ENTITY, cod.into()),
            "{campo}"
        );
    }
    for c in [R, P, E] {
        assert_eq!(b.pede(0, c, "PUT", "/clinica/dados", Some(papel(4))).await.0, S::FORBIDDEN);
    }
    let (_, f) = b.pede(1, G, "GET", "/clinica/dados", None).await;
    assert_eq!((&f["nome"], &f["razao_social"]), (&json!("aroeira"), &Value::Null), "cada casa vê a sua");
    let l: Vec<Uuid> =
        sqlx::query_scalar("select clinica_id from clinica_ficha").fetch_all(&b.dono).await.unwrap();
    assert_eq!(l, [b.casas[0].id]);
}

/// Quem atende sozinho com CPF: a ficha fica completa, a nota continua pedindo CNPJ e só a gerência lê.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn clinica_sem_cnpj_usa_o_cpf(dono: PgPool) {
    let b = banca(dono).await;
    let manda = |v: i32, cpf: Value| Some(json!({ "versao": v, "cpf": cpf }));
    for errado in ["529.982.247-24", "111.111.111-11", "5299822472", "ligue"] {
        assert_eq!(
            erro(&b, G, "PATCH", "/clinica/dados", manda(1, json!(errado))).await,
            (S::UNPROCESSABLE_ENTITY, "cpf_invalido".into()),
            "{errado}"
        );
    }
    let (st, f) = b.pede(0, G, "PATCH", "/clinica/dados", manda(1, json!("529.982.247-25"))).await;
    assert_eq!((st, &f["cpf"], &f["versao"]), (S::OK, &json!("52998224725"), &json!(2)), "{f}");
    let tem = |f: &Value, onde: &str| f["faltam"][onde].as_array().unwrap().contains(&json!("cnpj"));
    assert!(!tem(&f, "documento") && tem(&f, "nota"), "{f}");
    assert_eq!(f, b.pede(0, G, "GET", "/clinica/dados", None).await.1);

    // Mudar outra coisa, ou o que sai no papel, não apaga nem leva o CPF.
    let m = json!({ "versao": 2, "nome": "Lumiar", "telefone": "(11) 90000-0100" });
    let f = b.pede(0, G, "PUT", "/clinica/dados", Some(m)).await.1;
    assert_eq!((&f["cpf"], &f["versao"]), (&json!("52998224725"), &json!(3)), "{f}");
    let m = json!({ "versao": 3, "nome": "Lumiar", "cpf": "52998224725" });
    assert_eq!(erro(&b, G, "PUT", "/clinica/dados", Some(m)).await.1, "pedido_invalido");

    for c in [R, P, E] {
        assert_eq!(b.pede(0, c, "GET", "/clinica/dados", None).await.0, S::FORBIDDEN);
        assert_eq!(b.pede(0, c, "PATCH", "/clinica/dados", manda(3, Value::Null)).await.0, S::FORBIDDEN);
    }
    // A casa ao lado não vê, e guardar lá não encosta na daqui.
    let f = b.pede(1, G, "GET", "/clinica/dados", None).await.1;
    assert!(f["cpf"].is_null() && tem(&f, "documento"), "{f}");
    let f = b.pede(1, G, "PATCH", "/clinica/dados", manda(1, json!("111.444.777-35"))).await.1;
    assert_eq!(f["cpf"], "11144477735", "{f}");
    let f = b.pede(0, G, "GET", "/clinica/dados", None).await.1;
    assert_eq!(f["cpf"], "52998224725");

    // O histórico diz que mudou, nunca o número.
    let h: Vec<Value> = sqlx::query_scalar("select detalhe from auditoria where acao = 'mudou_dados'")
        .fetch_all(&b.dono)
        .await
        .unwrap();
    assert!(h.iter().any(|d| d["campos"] == json!(["cpf"])), "{h:?}");
    assert!(!json!(h).to_string().contains("52998224725"));

    // Vazio limpa, e o CNPJ volta a faltar.
    let f = b.pede(0, G, "PATCH", "/clinica/dados", manda(3, json!(""))).await.1;
    assert!(f["cpf"].is_null() && tem(&f, "documento"), "{f}");
}

/// Com dinheiro já recebido, trocar o CNPJ pergunta o dia: o que entrou antes fica no documento de antes.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn trocar_o_cnpj_pergunta_desde_quando(dono: PgPool) {
    let b = banca(dono).await;
    let manda = |v: i32, mut m: Value| {
        m["versao"] = json!(v);
        Some(m)
    };
    let dados = |casa: usize| {
        let b = &b;
        async move { b.pede(casa, G, "GET", "/clinica/dados", None).await.1 }
    };
    let recebe = || async {
        sqlx::query_scalar::<_, Value>("select recebe from clinica_ficha where clinica_id = $1")
            .bind(b.casas[0].id)
            .fetch_one(&b.dono)
            .await
            .unwrap()
    };
    // Sem ninguém ter pago, não há o que perguntar.
    let m = json!({ "cpf": "529.982.247-25", "cnpj": "11.222.333/0001-81" });
    let (st, f) = b.pede(0, G, "PATCH", "/clinica/dados", manda(1, m)).await;
    assert_eq!((st, &f["cnpj_sem_dia"], &f["cnpj_desde"]), (S::OK, &json!(false), &Value::Null), "{f}");
    assert!(f.get("recebe").is_none(), "{f}");

    for casa in [&b.casas[0], &b.casas[1]] {
        sqlx::query(
            "insert into lancamentos (clinica_id, id, tipo, categoria, descricao, valor, dia, vence_em, situacao, forma, paciente_id, confirmado_em, criado_por, confirmado_por) \
             select $1, gen_random_uuid(), 'entrada', 'consulta', 'Consulta', 30000, current_date - 40, current_date - 40, 'confirmado', 'pix', p.id, now(), u.id, u.id \
               from pacientes p join usuarios u on u.clinica_id = p.clinica_id where p.clinica_id = $1 limit 1",
        )
        .bind(casa.id)
        .execute(&b.dono)
        .await
        .unwrap();
    }
    assert_eq!(dados(0).await["cnpj_sem_dia"], true, "tem os dois e nunca disse o dia");
    assert_eq!(dados(1).await["cnpj_sem_dia"], false);
    let troca = json!({ "cnpj": "12.ABC.345/01DE-35" });
    let e = erro(&b, G, "PATCH", "/clinica/dados", manda(2, troca.clone())).await;
    assert_eq!(e, (S::CONFLICT, "falta_cnpj_desde".into()));
    for (dia, cod) in [("2999-01-01", "dia_invalido"), ("ontem", "dia_invalido")] {
        let m = json!({ "cnpj": "12ABC34501DE35", "cnpj_desde": dia });
        assert_eq!(erro(&b, G, "PATCH", "/clinica/dados", manda(2, m)).await.1, cod);
    }
    assert_eq!(
        (recebe().await, &dados(0).await["cnpj"]),
        (json!([]), &json!("11222333000181")),
        "recusado, nada muda"
    );

    // Só o dia, sem trocar o número. Depois outra empresa, e a volta do Desfazer da tela.
    let m = json!({ "cnpj_desde": "2026-07-01" });
    let (st, f) = b.pede(0, G, "PATCH", "/clinica/dados", manda(2, m)).await;
    assert_eq!(
        (st, &f["cnpj_desde"], &f["cnpj_sem_dia"]),
        (S::OK, &json!("2026-07-01"), &json!(false)),
        "{f}"
    );
    let um = json!([{ "desde": null, "cnpj": null }, { "desde": "2026-07-01", "cnpj": "11222333000181" }]);
    assert_eq!(recebe().await, um);
    let m = json!({ "cnpj": "12ABC34501DE35", "cnpj_desde": "2026-09-10" });
    let f = b.pede(0, G, "PATCH", "/clinica/dados", manda(3, m)).await.1;
    assert_eq!((&f["cnpj"], &f["cnpj_desde"]), (&json!("12ABC34501DE35"), &json!("2026-09-10")), "{f}");
    assert_eq!(recebe().await.as_array().unwrap().len(), 3);
    let m = json!({ "cnpj": "11222333000181", "cnpj_desde": "sempre" });
    assert_eq!(b.pede(0, G, "PATCH", "/clinica/dados", manda(4, m)).await.1["cnpj_desde"], "2026-07-01");
    assert_eq!(recebe().await, um);
    // Mudar outra coisa não mexe no dia, e a casa ao lado não muda.
    let m = json!({ "telefone": "(11) 90000-0100" });
    assert_eq!(b.pede(0, G, "PATCH", "/clinica/dados", manda(5, m)).await.1["cnpj_desde"], "2026-07-01");
    assert_eq!(dados(1).await["cnpj_desde"], Value::Null);
    let h: Vec<Value> = sqlx::query_scalar("select detalhe from auditoria where acao = 'mudou_dados'")
        .fetch_all(&b.dono)
        .await
        .unwrap();
    assert!(h.iter().any(|d| d["campos"] == json!(["cnpj_desde"])), "{h:?}");
}

/// A profissão vem do conselho e vai na sessão: trocou, vale no pedido seguinte.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn trocar_o_conselho_troca_a_profissao_na_hora(dono: PgPool) {
    let area = axum::routing::get(|Quem(s): Quem| async move { axum::Json(json!(s.area)) });
    let b = Banca::nova(dono, cadastro::rotas().route("/area", area)).await;
    b.atende(&["psicologia", "fisioterapia"]).await;
    let rota = format!("/profissionais/{}/ficha", b.casas[0].profissional);
    for (versao, conselho, area) in [(0, "CRP", "psicologia"), (1, "CREFITO", "fisioterapia")] {
        let ficha = json!({ "versao": versao, "conselho": conselho, "numero": "123456", "uf": "SP", "pin": apoio::PIN, "motivo": "acerto do registro" });
        let (st, v) = b.pede(0, G, "PATCH", &rota, Some(ficha)).await;
        assert_eq!(st, S::OK, "{v}");
        assert_eq!(b.pede(0, P, "GET", "/area", None).await.1, area);
    }
}

/// O mesmo na volta: desfeito ou refeito, o conselho e a área valem no pedido seguinte.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn desfazer_o_conselho_ou_a_area_troca_a_profissao_na_hora(dono: PgPool) {
    const FAZ: &[Acao] = &[
        Acao::nova("profissional", "mudou", "Ficha de quem atende", Peso::Leve, &[]),
        Acao::nova("profissional", "mudou_area", "Área do profissional", Peso::Leve, &[]),
    ];
    let area = axum::routing::get(|Quem(s): Quem| async move { axum::Json(json!(s.area)) });
    let rotas = cadastro::rotas().merge(areas::rotas()).route("/area", area);
    let b = Banca::com_motor(dono, rotas, Area::nova("teste", FAZ, &[], &[])).await;
    b.atende(&["psicologia", "fisioterapia"]).await;
    let p = b.casas[0].profissional;
    sqlx::query("update profissionais set conselho = 'CRP 123456 SP' where id = $1")
        .bind(p)
        .execute(&b.dono)
        .await
        .unwrap();
    let ficha = json!({ "versao": 0, "conselho": "CREFITO", "numero": "123456", "uf": "SP", "pin": apoio::PIN, "motivo": "acerto do registro" });
    for (metodo, rota, corpo) in [
        ("PATCH", format!("/profissionais/{p}/ficha"), ficha),
        ("PUT", format!("/profissionais/{p}/area"), json!({ "area": "fisioterapia" })),
    ] {
        assert_eq!(b.pede(0, P, "GET", "/area", None).await.1, "psicologia", "{rota}");
        let (st, v) = b.pede(0, G, metodo, &rota, Some(corpo)).await;
        assert!(st.is_success(), "{rota}: {v}");
        assert_eq!(b.pede(0, P, "GET", "/area", None).await.1, "fisioterapia", "{rota}");
        let passo = b.passo(0).await;
        let versao = async || -> i32 {
            let q = sqlx::query_scalar("select versao from profissionais where id = $1").bind(p);
            q.fetch_one(&b.dono).await.unwrap()
        };
        for (ida, certa) in
            [("desfazer", "psicologia"), ("refazer", "fisioterapia"), ("desfazer", "psicologia")]
        {
            let aberta = versao().await;
            let (st, v) = b.volta(0, G, passo, ida).await;
            assert_eq!(st, S::OK, "{ida} {rota}: {v}");
            assert_eq!(b.pede(0, P, "GET", "/area", None).await.1, certa, "{ida} {rota}");
            assert!(versao().await > aberta, "a tela aberta antes gravaria por cima: {ida} {rota}");
        }
    }
}
