//! Uma profissão não vê nada da outra, mesmo com tudo ligado: a tabela de quem usa cada ferramenta, provada rota a rota.
#![allow(clippy::unwrap_used, clippy::panic)]
mod comum;
use apoio::Banca;
use comum::*;
use nucleo::{areas::AREAS, novo_id};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

/// Duas profissões na casa 0: quem já estava nela e uma colega, cada uma com a sua. Devolve o token da colega.
async fn duas(b: &Banca, areas: [&str; 2]) -> String {
    let casa = &b.casas[0];
    areas_da(b, casa.id, &areas).await;
    let (colega, token) = colega(b).await;
    for (id, area) in [(casa.profissional, areas[0]), (colega, areas[1])] {
        da_area(b, id, area).await;
    }
    b.app.esquece(casa.id).await;
    token
}

async fn da_area(b: &Banca, profissional: Uuid, area: &str) {
    sqlx::query("update profissionais set area = $2 where id = $1")
        .bind(profissional)
        .bind(area)
        .execute(&b.dono)
        .await
        .unwrap();
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cada_ferramenta_so_abre_para_a_profissao_dela(dono: PgPool) {
    let b = banca(dono).await;
    let casa = &b.casas[0];
    let todas: Vec<&str> = AREAS.iter().map(|a| a.id).collect();
    areas_da(&b, casa.id, &todas).await;
    let p = casa.paciente;
    let hoje = dia(&b, 0).await;
    let sessao = ["psicologia", "fisioterapia", "fono", "terapia_ocupacional", "estetica", "podologia"];
    let em_casa = [&sessao[..], &["nutricao", "veterinaria"]].concat();
    let (vacina, conta) = (["medica", "veterinaria"], ["medica", "nutricao", "veterinaria", "fisioterapia"]);
    let ferramentas: [(String, &[&str]); 16] = [
        (format!("/pacientes/{p}/vacinas"), &vacina),
        ("/vacinas/vencendo".into(), &vacina),
        (format!("/pacientes/{p}/vacinas/papel"), &vacina),
        (format!("/pacientes/{p}/calculos"), &conta),
        (format!("/pacientes/{p}/tratamentos"), &sessao),
        ("/tratamentos".into(), &sessao),
        ("/tratamentos/acabando".into(), &sessao),
        (format!("/tratamentos/na-agenda?de={hoje}&ate={hoje}"), &sessao),
        (format!("/pacientes/{p}/para-casa"), &em_casa),
        ("/para-casa/modelos".into(), &em_casa),
        (format!("/pacientes/{p}/sigilosas"), &["psicologia"]),
        (format!("/pacientes/{p}/relacoes"), &["psicologia"]),
        (format!("/pacientes/{p}/mapas/garganta"), &["fono"]),
        (format!("/pacientes/{p}/mapas/casa"), &["terapia_ocupacional"]),
        (format!("/pacientes/{p}/aplicacoes"), &["estetica"]),
        (format!("/pacientes/{p}/avaliacoes"), &todas),
    ];
    for area in &todas {
        da_area(&b, casa.profissional, area).await;
        b.app.esquece(casa.id).await;
        for (rota, de) in &ferramentas {
            let (st, h, _) = b.pede_arquivo(0, Profissional, "GET", rota, vec![]).await;
            let certo = if de.contains(area) { S::OK } else { S::FORBIDDEN };
            assert_eq!(st, certo, "{area} em {rota}: {h:?}");
        }
    }
    // Quem não atende não tem profissão: a gerência e a enfermagem alcançam as da clínica.
    for (rota, _) in &ferramentas {
        for c in [Gerencia, Enfermagem] {
            let (st, _, corpo) = b.pede_arquivo(0, c, "GET", rota, vec![]).await;
            let corpo = String::from_utf8_lossy(&corpo);
            assert!(st == S::OK || corpo.contains("sem_acesso"), "{c:?} em {rota}: {st} {corpo}");
        }
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_medida_de_uma_profissao_nao_aparece_na_outra(dono: PgPool) {
    let b = banca(dono).await;
    let token = duas(&b, ["psicologia", "fisioterapia"]).await;
    let p = b.casas[0].paciente;
    let feitas = format!("/pacientes/{p}/avaliacoes");
    let phq = json!({ "ficha": "phq9", "valores": (1..=9).map(|n| (format!("p{n}"), json!(1))).collect::<serde_json::Map<_, _>>() });
    let escala = certo(&b, "POST", &feitas, phq.clone()).await;
    let ela = async |metodo: &str, rota: String, corpo: Option<Value>| {
        b.pede_com("lumiar", Some(&token), metodo, &rota, corpo).await
    };
    let dor = json!({ "ficha": "dor_e_movimento", "valores": { "dor": 6 } });
    let (st, v) = ela("POST", feitas.clone(), Some(dor)).await;
    assert_eq!(st, S::CREATED, "{v}");
    // Cada uma vê só a sua, na lista, no gráfico e entre as sessões.
    let fichas = |v: &Value| -> Vec<String> {
        v["itens"].as_array().unwrap().iter().map(|x| x["ficha"].as_str().unwrap().to_owned()).collect()
    };
    assert_eq!(fichas(&ela("GET", feitas.clone(), None).await.1), ["dor_e_movimento"]);
    assert_eq!(fichas(&certo(&b, "GET", &feitas, json!({})).await), ["phq9"]);
    let (_, v) = ela("GET", "/fichas".into(), None).await;
    let ids: Vec<&str> = v["itens"].as_array().unwrap().iter().map(|f| f["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["sinais", "dor_e_movimento", "atividades_do_dia"]);
    let entre = format!("/pacientes/{p}/entre-sessoes");
    assert_eq!(ela("GET", entre.clone(), None).await.1["escalas"], json!(null));
    assert_eq!(certo(&b, "GET", &entre, json!({})).await["escalas"][0]["itens"][0]["total"], 9);
    for (m, r, corpo) in [
        ("GET", format!("{feitas}/linhas?ficha=phq9"), None),
        ("POST", "/fichas/phq9/conta".into(), Some(json!({ "paciente_id": p, "valores": {} }))),
        ("POST", feitas.clone(), Some(phq)),
    ] {
        let r2 = ela(m, r.clone(), corpo).await;
        assert_eq!(codigo(&r2), (422, "outra_area"), "{m} {r}: {}", r2.1);
    }
    let r = ela("DELETE", format!("/avaliacoes/{}", id(&escala)), Some(json!({ "versao": 1 }))).await;
    assert_eq!(r.0, S::FORBIDDEN);
    // A enfermagem não tem profissão própria aqui: vê as duas.
    let (_, v) = b.pede(0, Enfermagem, "GET", &feitas, None).await;
    assert_eq!(fichas(&v).len(), 2, "{v}");
}

/// A mesma escala em duas profissões: cada uma lê a que ela aplicou, e o que a enfermagem mediu serve às duas.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_mesma_ficha_em_duas_profissoes_nao_se_mistura(dono: PgPool) {
    let b = banca(dono).await;
    let token = duas(&b, ["medica", "nutricao"]).await;
    let p = b.casas[0].paciente;
    let feitas = format!("/pacientes/{p}/avaliacoes");
    let peso = |kg: i32| json!({ "ficha": "antropometria", "valores": { "peso": kg } });
    certo(&b, "POST", &feitas, peso(70)).await;
    let (st, v) = b.pede_com("lumiar", Some(&token), "POST", &feitas, Some(peso(71))).await;
    assert_eq!(st, S::CREATED, "{v}");
    let (st, v) = b.pede(0, Enfermagem, "POST", &feitas, Some(peso(72))).await;
    assert_eq!(st, S::CREATED, "{v}");
    let pesos = |v: &Value| -> Vec<i64> {
        v["itens"].as_array().unwrap().iter().map(|x| x["valores"]["peso"].as_f64().unwrap() as i64).collect()
    };
    assert_eq!(pesos(&certo(&b, "GET", &feitas, json!({})).await), [72, 70]);
    let (_, v) = b.pede_com("lumiar", Some(&token), "GET", &feitas, None).await;
    assert_eq!(pesos(&v), [72, 71]);
    let linhas = format!("{feitas}/linhas?ficha=antropometria");
    let (_, v) = b.pede_com("lumiar", Some(&token), "GET", &linhas, None).await;
    assert_eq!(v["linhas"][0]["pontos"].as_array().unwrap().len(), 2, "{v}");
}

/// Sinais, peso e triagem são também de quem checa infusão. O resto da ficha, não, e a medida é de quem fez.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_enfermagem_registra_sinais_peso_e_triagem(dono: PgPool) {
    let b = banca(dono).await;
    areas_da(&b, b.casas[0].id, &["medica"]).await;
    let feitas = format!("/pacientes/{}/avaliacoes", b.casas[0].paciente);
    let sinais = json!({ "ficha": "sinais", "valores": { "maxima": 120, "minima": 80, "fc": 72, "peso": 70.5, "queixa": "Dor de cabeça" } });
    let dela = async |m: &str, r: String, corpo: Value| {
        b.pede(0, Enfermagem, m, &r, (m != "GET").then_some(corpo)).await
    };
    let (_, l) = dela("GET", "/fichas".into(), json!({})).await;
    let libera: Vec<&str> = l["itens"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["enfermagem"] == true)
        .map(|f| f["id"].as_str().unwrap())
        .collect();
    assert!(
        libera.contains(&"sinais") && libera.contains(&"antropometria") && !libera.contains(&"phq9"),
        "{libera:?}"
    );
    let (st, v) = dela("POST", feitas.clone(), sinais.clone()).await;
    assert_eq!((st, &v["pode_mudar"]), (S::CREATED, &json!(true)), "{v}");
    let uma = format!("/avaliacoes/{}", id(&v));
    let r =
        dela("PATCH", uma.clone(), json!({ "versao": 1, "valores": { "maxima": 130, "minima": 80 } })).await;
    assert_eq!(r.0, S::OK, "{}", r.1);
    assert_eq!(dela("DELETE", uma, json!({ "versao": 2 })).await.0, S::NO_CONTENT);
    let phq = json!({ "ficha": "phq9", "valores": { "p1": 1 } });
    assert_eq!(codigo(&dela("POST", feitas.clone(), phq).await), (403, "sem_acesso"));
    // Ficha de animal só existe onde se atende animal.
    let bicho = json!({ "ficha": "sinais_animal", "valores": { "peso": 4 }, "conferido": true });
    assert_eq!(codigo(&dela("POST", feitas.clone(), bicho).await), (422, "outra_area"));
    for c in [Recepcao, Financeiro] {
        assert_eq!(codigo(&b.pede(0, c, "POST", &feitas, Some(sinais.clone())).await), (403, "sem_acesso"));
    }
    // E o que a enfermagem mediu, quem atende lê.
    assert_eq!(dela("POST", feitas.clone(), sinais).await.0, S::CREATED);
    let v = certo(&b, "GET", &feitas, json!({})).await;
    assert_eq!(v["itens"][0]["ficha"], "sinais", "{v}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_modelo_de_uma_profissao_so_ela_apaga(dono: PgPool) {
    let b = banca(dono).await;
    let token = duas(&b, ["fisioterapia", "fono"]).await;
    let modelo = json!({ "nome": "Em casa", "itens": [{ "tipo": "fazer", "nome": "Agachar" }] });
    let m = format!("/para-casa/modelos/{}", id(&certo(&b, "POST", "/para-casa/modelos", modelo).await));
    let r = b.pede_com("lumiar", Some(&token), "DELETE", &m, None).await;
    assert_eq!(codigo(&r), (404, "nao_encontrado"));
    certo(&b, "DELETE", &m, json!({})).await;
}

/// O nome do tratamento é prontuário: na agenda, cada profissão lê só os dela.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_agenda_nao_conta_o_tratamento_da_outra(dono: PgPool) {
    let b = banca(dono).await;
    let token = duas(&b, ["psicologia", "fisioterapia"]).await;
    let casa = &b.casas[0];
    certo(
        &b,
        "POST",
        &format!("/pacientes/{}/tratamentos", casa.paciente),
        json!({ "nome": "Luto", "total": 8 }),
    )
    .await;
    sqlx::query(
        "insert into tipos_atendimento (clinica_id, id, nome, duracao_min) values ($1, $2, 'Sessão', 50)",
    )
    .bind(casa.id)
    .bind(novo_id())
    .execute(&b.dono)
    .await
    .unwrap();
    sqlx::query(
        "insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, criado_por) \
         select $1, $2, $3, $4, t.id, now() + interval '1 hour', now() + interval '2 hours', $5 from tipos_atendimento t \
         where t.clinica_id = $1 limit 1",
    )
    .bind(casa.id)
    .bind(novo_id())
    .bind(casa.paciente)
    .bind(casa.profissional)
    .bind(casa.pessoas[&Recepcao].id)
    .execute(&b.dono)
    .await
    .unwrap();
    let rota = format!("/tratamentos/na-agenda?de={}&ate={}", dia(&b, 0).await, dia(&b, 1).await);
    assert_eq!(certo(&b, "GET", &rota, json!({})).await["itens"][0]["nome"], "Luto");
    let (st, v) = b.pede_com("lumiar", Some(&token), "GET", &rota, None).await;
    assert_eq!((st, &v["itens"]), (S::OK, &json!([])));
    let (_, v) = b.pede(0, Recepcao, "GET", &rota, None).await;
    // A recepção não atende: vê os da clínica, com a conta. O nome é de quem lê prontuário.
    let um = &v["itens"][0];
    assert_eq!((&um["n"], &um["total"], &um["nome"]), (&json!(1), &json!(8), &Value::Null), "{v}");
}

/// Escrito no prontuário errado, o achado sai do desenho junto com o atendimento.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_achado_do_prontuario_errado_sai_do_desenho(dono: PgPool) {
    let b = banca(dono).await;
    let p = b.casas[0].paciente;
    let a = atendimento(&b, p).await;
    let boca = format!("/pacientes/{p}/mapas/garganta");
    let achado = json!({ "lugar": "labios", "tipo": "forca", "atendimento_id": a });
    certo(&b, "POST", &boca, achado).await;
    let prova = json!({ "nivel": 4, "libera": "nao", "atendimento_id": a });
    certo(&b, "POST", &format!("/pacientes/{p}/degluticoes"), prova).await;
    // A meta também não anda com a medida que era de outra pessoa.
    let t =
        id(&certo(&b, "POST", &format!("/pacientes/{p}/tratamentos"), json!({ "nome": "Voz", "total": 8 }))
            .await)
        .to_owned();
    let meta = json!({ "nome": "Tempo de fala", "comeco": 5, "alvo": 20, "unidade": "s" });
    let meta = id(&certo(&b, "POST", &format!("/tratamentos/{t}/metas"), meta).await).to_owned();
    let passos = format!("/tratamentos/metas/{meta}/passos");
    certo(&b, "POST", &passos, json!({ "valor": 8 })).await;
    let v = certo(&b, "POST", &passos, json!({ "valor": 30, "atendimento_id": a })).await;
    assert_eq!((&v["agora"], &v["chegou"]), (&json!(30), &json!(true)), "{v}");
    encerra(&b, a).await;
    sqlx::query("update atendimentos set enganado_em = now(), enganado_por = $2, enganado_motivo = 'Pessoa errada' where id = $1")
        .bind(a)
        .bind(b.casas[0].pessoas[&Profissional].id)
        .execute(&b.dono)
        .await
        .unwrap();
    let v = certo(&b, "GET", &boca, json!({})).await;
    assert_eq!((&v["itens"], &v["provas"]), (&json!([]), &json!([])), "{v}");
    let v = &certo(&b, "GET", &format!("/tratamentos/{t}/metas"), json!({})).await["itens"][0];
    assert_eq!(
        (&v["agora"], &v["chegou"], &v["passos"].as_array().unwrap().len()),
        (&json!(8), &json!(false), &1),
        "{v}"
    );
    certo(&b, "POST", &boca, json!({ "lugar": "labios", "tipo": "forca" })).await;
}
