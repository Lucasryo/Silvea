#![allow(clippy::unwrap_used)]
use apoio::{Banca, CARGOS};
use axum::http::StatusCode as S;
use nucleo::{Cargo, novo_id};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

fn codigo(r: &(S, Value)) -> (S, &str) {
    (r.0, r.1["erro"]["codigo"].as_str().unwrap_or(""))
}

/// Põe a clínica num fuso em que agora é meio-dia: o teste vale a qualquer hora.
async fn meio_dia(b: &Banca) {
    sqlx::query(
        "update clinicas set fuso = 'Etc/GMT' || case when h > 12 then '+' || h - 12 else '-' || 12 - h end \
         from (select extract(hour from now() at time zone 'UTC')::int h) x",
    )
    .execute(&b.dono)
    .await
    .unwrap();
    for c in &b.casas {
        b.app.esquece(c.id).await;
    }
}

async fn tipo(b: &Banca, casa: usize) {
    sqlx::query("insert into tipos_atendimento (clinica_id, id, nome, duracao_min) values ($1, $1, 'Consulta', 45) on conflict do nothing")
        .bind(b.casas[casa].id).execute(&b.dono).await.unwrap();
}

/// Um compromisso que começa daqui a tantos minutos.
async fn marca(b: &Banca, casa: usize, em: i32, situacao: &str, encaixe: bool) -> Uuid {
    let (c, id) = (&b.casas[casa], novo_id());
    tipo(b, casa).await;
    sqlx::query(
        "insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, situacao, encaixe, \
           chegou_em, comecou_em, criado_por) \
         select $1, $2, $3, $4, $1, i, i + interval '45 minutes', $6, $7, \
           case when $6 in ('chegou','atendimento','finalizado') then least(i, now()) end, \
           case when $6 in ('atendimento','finalizado') then least(i, now()) end, $8 \
         from (select now() + make_interval(mins => $5) as i) x",
    )
    .bind(c.id)
    .bind(id)
    .bind(c.paciente)
    .bind(c.profissional)
    .bind(em)
    .bind(situacao)
    .bind(encaixe)
    .bind(c.pessoas[&Cargo::Recepcao].id)
    .execute(&b.dono)
    .await
    .unwrap();
    id
}

async fn painel(b: &Banca, casa: usize, c: Cargo) -> Value {
    let (st, p) = b.pede(casa, c, "GET", "/painel", None).await;
    assert_eq!(st, S::OK, "{p}");
    p
}
fn tipos(p: &Value) -> Vec<&str> {
    p["decisoes"].as_array().unwrap().iter().map(|d| d["tipo"].as_str().unwrap()).collect()
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn painel_mostra_o_que_e_verdade_e_so_para_quem_pode(dono: PgPool) {
    use Cargo::{Enfermagem, Financeiro, Gerencia, Profissional, Recepcao};
    let b = Banca::com_motor(dono, operacao::rotas(), operacao::area()).await;
    meio_dia(&b).await;
    let vazio = painel(&b, 0, Recepcao).await;
    assert_eq!((&vazio["frase"], &vazio["decisoes"]), (&json!("Ninguém marcado para hoje."), &json!([])));

    marca(&b, 0, -70, "atendimento", false).await;
    let espera = marca(&b, 0, -25, "chegou", true).await;
    let falta = marca(&b, 0, -20, "marcado", true).await;
    let conf = marca(&b, 0, 40, "marcado", false).await;
    marca(&b, 0, 100, "marcado", false).await;
    let c = &b.casas[0];
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "insert into orcamentos (clinica_id, id, paciente_id, titulo, situacao, total, valido_ate, chamar_em, enviado_em, criado_por) \
           values ('{0}', gen_random_uuid(), '{1}', 'Plano', 'enviado', 1000, current_date + 9, current_date - 2, now() - interval '3 days', '{2}'); \
         insert into receitas (clinica_id, id, paciente_id, profissional_id, criada_em) \
           values ('{0}', gen_random_uuid(), '{1}', '{3}', now() - interval '90 minutes'); \
         insert into avisos_paciente (clinica_id, id, paciente_id, assunto_id, tipo, dados) values \
           ('{0}', gen_random_uuid(), '{1}', '{1}', 'alergia', '{{}}'), ('{0}', gen_random_uuid(), '{1}', '{1}', 'cadastro', '{{}}'); \
         insert into tarefas (clinica_id, id, texto, para, de, prazo) \
           values ('{0}', gen_random_uuid(), 'Ligar para a Teresa', '{2}', '{2}', now() + interval '10 minutes'); \
         insert into mensagens (clinica_id, id, paciente_id, texto, assunto) \
           values ('{0}', gen_random_uuid(), '{1}', 'Oi', 'aviso');",
        c.id, c.paciente, c.pessoas[&Recepcao].id, c.profissional
    )))
    .execute(&b.dono)
    .await
    .unwrap();
    let i = json!({ "nome": "Luva M", "unidade": "caixa", "unidades": "caixas" });
    b.pede(0, Gerencia, "POST", "/estoque/itens", Some(i)).await;

    let p = painel(&b, 0, Recepcao).await;
    let t = tipos(&p);
    for tipo in ["espera", "atraso", "confirmar", "nao_chegou", "aviso", "orcamento", "tarefa", "mensagem"] {
        assert!(t.contains(&tipo), "falta {tipo}: {t:?}");
    }
    assert!(!t.contains(&"receita") && !t.contains(&"estoque"), "{t:?}");
    let acha =
        |tipo: &str| p["decisoes"].as_array().unwrap().iter().find(|d| d["tipo"] == tipo).unwrap().clone();
    assert_eq!(acha("espera")["acao"]["id"], json!(espera));
    assert_eq!(acha("confirmar")["acao"]["id"], json!(conf));
    assert_eq!(acha("nao_chegou")["acao"]["id"], json!(falta));
    assert_eq!(acha("espera")["titulo"], "Nair Coelho espera há 25 minutos");
    // O aviso de alergia é dado de saúde: quem não abre prontuário nem fica sabendo que existe.
    assert!(!p.to_string().contains("alergia"), "{p}");
    assert_eq!((p["na_clinica"].as_array().unwrap().len(), &p["resumo"]["por_vir"]), (2, &json!(3)));
    assert!(p["decisoes"].as_array().unwrap().iter().all(|d| !d["texto"].as_str().unwrap().is_empty()));

    let p = painel(&b, 0, Profissional).await;
    let t = tipos(&p);
    assert!(t.contains(&"receita") && !t.contains(&"orcamento") && !t.contains(&"tarefa"), "{t:?}");
    assert!(p.to_string().contains("aviso de alergia para conferir"));
    assert!(tipos(&painel(&b, 0, Enfermagem).await).contains(&"estoque"));
    assert!(!tipos(&painel(&b, 0, Financeiro).await).contains(&"receita"));
    // O vizinho não vê nada disto.
    assert_eq!(painel(&b, 1, Gerencia).await["na_clinica"], json!([]));

    // Desligar a regra cala o aviso; exceção para encaixe também.
    let nova =
        |quando: &str, acao: &str, exceto: Value| json!({ "quando": quando, "acao": acao, "exceto": exceto });
    b.pede(0, Gerencia, "POST", "/regras", Some(nova("espera", "quem", json!("encaixe")))).await;
    let r = b.pede(0, Gerencia, "POST", "/regras", Some(nova("conf", "ligar", Value::Null))).await.1;
    let rota = format!("/regras/{}", r["id"].as_str().unwrap());
    assert_eq!(
        b.pede(0, Gerencia, "PATCH", &rota, Some(json!({ "versao": 1, "ligada": false }))).await.0,
        S::OK
    );
    b.pede(0, Gerencia, "PUT", "/ajustes/falta_min", Some(json!({ "valor": 25, "versao": 0 }))).await;
    let p = painel(&b, 0, Recepcao).await;
    let t = tipos(&p);
    assert!(!t.contains(&"espera") && !t.contains(&"confirmar") && !t.contains(&"nao_chegou"), "{t:?}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn regra_nasce_muda_e_testa_sem_fazer(dono: PgPool) {
    use Cargo::{Gerencia, Recepcao};
    let b = Banca::com_motor(dono, operacao::rotas(), operacao::area()).await;
    meio_dia(&b).await;
    let nova = json!({ "id": novo_id(), "quando": "cart", "acao": "naomarca", "exceto": "partic" });
    let (st, a) = b.pede(0, Gerencia, "POST", "/regras", Some(nova.clone())).await;
    assert_eq!(st, S::CREATED, "{a}");
    assert_eq!(
        a["frase"],
        "Quando a carteirinha do convênio está vencida, não deixar marcar, exceto se o atendimento for particular."
    );
    assert_eq!(b.pede(0, Gerencia, "POST", "/regras", Some(nova)).await.1, a);
    let contra = json!({ "quando": "cart", "acao": "deixa", "profissional_id": b.casas[0].profissional, "nota": "Pedido da Sofia" });
    let c = b.pede(0, Gerencia, "POST", "/regras", Some(contra)).await.1;
    assert_eq!(c["vencida_por"], a["id"]);
    assert!(c["frase"].as_str().unwrap().ends_with("para os pacientes da Dra. Marina."));

    let l = b.pede(0, Gerencia, "GET", "/regras", None).await.1;
    assert_eq!(
        (l["itens"].as_array().unwrap().len(), l["pecas"]["quando"].as_array().unwrap().len()),
        (2, 13)
    );
    let fixas = l["fixas"].as_array().unwrap();
    assert!(fixas.len() == 4 && fixas.iter().all(|f| f["fixa"] == true));
    for f in fixas {
        let rota = format!("/regras/{}", f["id"].as_str().unwrap());
        let r = b.pede(0, Gerencia, "PATCH", &rota, Some(json!({ "versao": 1, "ligada": false }))).await;
        assert_eq!(codigo(&r), (S::CONFLICT, "fixa"));
    }

    let (ida, idc) = (a["id"].clone(), c["id"].clone());
    let o = b.pede(0, Gerencia, "PUT", "/regras/ordem", Some(json!({ "ids": [idc, ida] }))).await;
    assert_eq!((o.0, &o.1[1]["vencida_por"]), (S::OK, &idc));
    let falta = b.pede(0, Gerencia, "PUT", "/regras/ordem", Some(json!({ "ids": [idc] }))).await;
    assert_eq!(codigo(&falta), (S::CONFLICT, "versao_antiga"));

    let rota = format!("/regras/{}", a["id"].as_str().unwrap());
    let troca = json!({ "versao": 1, "quando": "espera", "limite": 30, "acao": "quem", "exceto": null });
    let (st, m) = b.pede(0, Gerencia, "PATCH", &rota, Some(troca.clone())).await;
    assert_eq!(
        (st, &m["versao"], &m["limite"], m["historico"].as_array().unwrap().len()),
        (S::OK, &json!(2), &json!(30), 2)
    );
    assert_eq!(
        codigo(&b.pede(0, Gerencia, "PATCH", &rota, Some(troca.clone())).await),
        (S::CONFLICT, "versao_antiga")
    );
    assert_eq!(b.pede(1, Gerencia, "PATCH", &rota, Some(troca.clone())).await.0, S::NOT_FOUND);
    for (corpo, cod) in [
        (json!({ "quando": "rm -rf", "acao": "quem" }), "regra_desconhecida"),
        (json!({ "quando": "espera", "acao": "barra" }), "acao_nao_serve"),
        (json!({ "quando": "espera", "acao": "quem", "exceto": "cedo" }), "excecao_nao_serve"),
        (json!({ "quando": "espera", "acao": "quem", "limite": 500 }), "fora_do_limite"),
        (json!({ "quando": "cart", "acao": "deixa", "limite": 5 }), "fora_do_limite"),
    ] {
        let r = b.pede(0, Gerencia, "POST", "/regras", Some(corpo)).await;
        assert_eq!(codigo(&r), (S::UNPROCESSABLE_ENTITY, cod));
    }
    let alheio = json!({ "quando": "espera", "acao": "quem", "profissional_id": b.casas[1].profissional });
    assert_eq!(b.pede(0, Gerencia, "POST", "/regras", Some(alheio.clone())).await.0, S::NOT_FOUND);
    assert_eq!(b.pede(0, Gerencia, "POST", "/regras/testar", Some(alheio)).await.0, S::NOT_FOUND);

    marca(&b, 0, -25, "chegou", false).await;
    marca(&b, 0, -10, "chegou", true).await;
    marca(&b, 1, -90, "chegou", true).await;
    let conta = async || -> (i64, i64, i64) {
        sqlx::query_as("select (select count(*) from regra_versoes), (select count(*) from auditoria), (select count(*) from mensagens)")
            .fetch_one(&b.dono).await.unwrap()
    };
    let antes = conta().await;
    let t = json!({ "quando": "espera", "limite": 20, "acao": "quem" });
    let r = b.pede(0, Gerencia, "POST", "/regras/testar", Some(t)).await.1;
    let casos: Vec<bool> =
        r["casos"].as_array().unwrap().iter().map(|c| c["acontece"].as_bool().unwrap()).collect();
    assert_eq!(
        (casos, &r["fez_algo"], &r["de_hoje"]),
        (vec![true, false], &json!(false), &json!(true)),
        "{r}"
    );
    let t = json!({ "quando": "noite", "acao": "manha", "exceto": "cedo", "caso": { "valor": 1200, "excecao": true } });
    let r = b.pede(0, Gerencia, "POST", "/regras/testar", Some(t)).await.1;
    assert_eq!(r["casos"][0]["porque"], "O horário é amanhã cedo. A exceção vale, e nada acontece.");
    assert_eq!(conta().await, antes, "testar não grava nada");

    for c in CARGOS.into_iter().filter(|c| *c != Gerencia) {
        assert_eq!(b.pede(0, c, "GET", "/regras", None).await.0, S::FORBIDDEN);
        assert_eq!(b.pede(0, c, "PATCH", &rota, Some(troca.clone())).await.0, S::FORBIDDEN);
    }
    let r = b
        .pede(0, Recepcao, "POST", "/regras/testar", Some(json!({ "quando": "cart", "acao": "deixa" })))
        .await;
    assert_eq!(r.0, S::FORBIDDEN);
    assert_eq!(b.pede(1, Gerencia, "GET", "/regras", None).await.1["itens"], json!([]));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn ajuste_de_lista_fechada(dono: PgPool) {
    let b = Banca::com_motor(dono, operacao::rotas(), operacao::area()).await;
    let muda = async |casa, c, chave: &str, valor: Value, versao: i32| {
        b.pede(
            casa,
            c,
            "PUT",
            &format!("/ajustes/{chave}"),
            Some(json!({ "valor": valor, "versao": versao })),
        )
        .await
    };
    let g = Cargo::Gerencia;
    let l = b.pede(0, Cargo::Recepcao, "GET", "/ajustes", None).await.1;
    assert_eq!((&l["itens"][0]["valor"], &l["itens"][0]["versao"]), (&json!(1000), &json!(0)));
    assert_eq!(muda(0, Cargo::Recepcao, "papel", json!("a5"), 0).await.0, S::FORBIDDEN);
    assert_eq!(muda(0, g, "inventado", json!(1), 0).await.0, S::NOT_FOUND);
    assert_eq!(
        codigo(&muda(0, g, "papel", json!("a3"), 0).await),
        (S::UNPROCESSABLE_ENTITY, "fora_do_limite")
    );
    assert_eq!(muda(0, g, "papel", json!("a5"), 3).await.0, S::CONFLICT);
    assert_eq!(muda(0, g, "papel", json!("a5"), 0).await.1["versao"], 1);
    assert_eq!(codigo(&muda(0, g, "papel", json!("a4"), 0).await), (S::CONFLICT, "versao_antiga"));
    assert_eq!(muda(0, g, "papel", json!("a4"), 1).await.1["versao"], 2);
    let vizinha = b.pede(1, g, "GET", "/ajustes", None).await.1;
    assert!(vizinha["itens"].as_array().unwrap().iter().all(|i| i["versao"] == 0));
    let d: Value =
        sqlx::query_scalar("select detalhe from auditoria where alvo = 'ajuste' order by id desc limit 1")
            .fetch_one(&b.dono)
            .await
            .unwrap();
    assert_eq!(d, json!({ "chave": "papel", "de": "a5", "para": "a4" }));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn feriado_fecha_a_agenda(dono: PgPool) {
    let b = Banca::com_motor(dono, operacao::rotas(), operacao::area()).await;
    let g = Cargo::Gerencia;
    let dias = json!({ "dias": [{ "dia": 1, "de_min": 480, "ate_min": 1080 }, { "dia": 6, "de_min": 480, "ate_min": 720 }] });
    assert_eq!(b.pede(0, Cargo::Recepcao, "PUT", "/horarios", Some(dias.clone())).await.0, S::FORBIDDEN);
    assert_eq!(b.pede(0, g, "PUT", "/horarios", Some(dias.clone())).await.0, S::NO_CONTENT);
    for ruim in [
        json!([{ "dia": 7, "de_min": 1, "ate_min": 2 }]),
        json!([{ "dia": 1, "de_min": 9, "ate_min": 9 }]),
        json!([{ "dia": 1, "de_min": 1, "ate_min": 9 }, { "dia": 1, "de_min": 10, "ate_min": 19 }]),
    ] {
        assert_eq!(
            b.pede(0, g, "PUT", "/horarios", Some(json!({ "dias": ruim }))).await.0,
            S::UNPROCESSABLE_ENTITY
        );
    }
    let h = b.pede(0, Cargo::Recepcao, "GET", "/horarios", None).await.1;
    assert_eq!((&h["dias"], &h["feriados"]), (&dias["dias"], &json!([])));
    assert_eq!(b.pede(1, g, "GET", "/horarios", None).await.1["dias"], json!([]));

    let natal = json!({ "nome": "Natal" });
    assert_eq!(
        b.pede(0, Cargo::Recepcao, "PUT", "/feriados/2036-12-25", Some(natal.clone())).await.0,
        S::FORBIDDEN
    );
    tipo(&b, 0).await;
    sqlx::query("insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, criado_por) \
        values ($1, gen_random_uuid(), $2, $3, $1, '2036-12-25 10:00-03', '2036-12-25 11:00-03', $4)")
        .bind(b.casas[0].id).bind(b.casas[0].paciente).bind(b.casas[0].profissional).bind(b.casas[0].pessoas[&g].id)
        .execute(&b.dono).await.unwrap();
    let r = b.pede(0, g, "PUT", "/feriados/2036-12-25", Some(natal)).await;
    assert_eq!(codigo(&r), (S::CONFLICT, "tem_compromisso"));
    for nome in ["Natal", "Natal da equipe"] {
        let c = json!({ "nome": nome, "manter": true });
        assert_eq!(b.pede(0, g, "PUT", "/feriados/2036-12-25", Some(c)).await.0, S::OK);
    }
    let l: Vec<(String, i32)> =
        sqlx::query_as("select motivo, (extract(epoch from fim - inicio) / 3600)::int from bloqueios")
            .fetch_all(&b.dono)
            .await
            .unwrap();
    assert_eq!(l, [("Natal da equipe".to_owned(), 24)]);
    assert_eq!(b.pede(1, g, "DELETE", "/feriados/2036-12-25", None).await.0, S::NOT_FOUND);
    assert_eq!(b.pede(0, g, "DELETE", "/feriados/2036-12-25", None).await.0, S::NO_CONTENT);
    let n: i64 =
        sqlx::query_scalar("select (select count(*) from bloqueios) + (select count(*) from feriados)")
            .fetch_one(&b.dono)
            .await
            .unwrap();
    assert_eq!(n, 0);
    assert_eq!(b.pede(0, g, "DELETE", "/feriados/2036-12-25", None).await.0, S::NOT_FOUND);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn mensagem_fica_pronta_e_nao_sai(dono: PgPool) {
    use Cargo::{Enfermagem, Gerencia, Recepcao};
    let b = Banca::com_motor(dono, operacao::rotas(), operacao::area()).await;
    let c = json!({ "id": novo_id(), "paciente_id": b.casas[0].paciente, "texto": "Sua consulta é amanhã.", "assunto": "confirmacao" });
    assert_eq!(b.pede(0, Enfermagem, "POST", "/mensagens", Some(c.clone())).await.0, S::FORBIDDEN);
    let (st, m) = b.pede(0, Recepcao, "POST", "/mensagens", Some(c.clone())).await;
    assert_eq!((st, &m["situacao"], &m["sai_sozinha"]), (S::CREATED, &json!("pronta"), &json!(false)), "{m}");
    assert!(m["aviso"].as_str().unwrap().starts_with("Nada foi enviado."));
    // Com o WhatsApp oficial de pé, a tela diz que sai. Só na clínica que ligou, e não quando a Silvea parou em todas.
    let liga = "insert into ligacoes (clinica_id, ligacao, ligada, segredos) values ($1, 'whatsapp_oficial', true, '\\x01')";
    sqlx::query(liga).bind(b.casas[1].id).execute(&b.dono).await.unwrap();
    let ve =
        async || b.pede(0, Recepcao, "GET", "/mensagens", None).await.1["itens"][0]["sai_sozinha"].clone();
    assert_eq!(ve().await, json!(false));
    sqlx::query(liga).bind(b.casas[0].id).execute(&b.dono).await.unwrap();
    assert_eq!(ve().await, json!(true));
    sqlx::query("insert into ligacoes_paradas (ligacao, motivo) values ('whatsapp_oficial', 'instável')")
        .execute(&b.dono)
        .await
        .unwrap();
    assert_eq!(ve().await, json!(false));
    let mut alheia = c.clone();
    alheia["id"] = json!(novo_id());
    alheia["paciente_id"] = json!(b.casas[1].paciente);
    assert_eq!(b.pede(0, Recepcao, "POST", "/mensagens", Some(alheia)).await.0, S::NOT_FOUND);
    let rota = |x: &str| format!("/mensagens/{}/{x}", m["id"].as_str().unwrap());
    let v = |n: i32| Some(json!({ "versao": n }));
    for x in ["aprovar", "enviada", "cancelar"] {
        assert_eq!(b.pede(1, Gerencia, "POST", &rota(x), v(1)).await.0, S::NOT_FOUND);
        assert_eq!(b.pede(0, Enfermagem, "POST", &rota(x), v(1)).await.0, S::FORBIDDEN);
    }
    // Quem pediu para não receber não recebe, mesmo que alguém esqueça.
    let quer = async |sim: bool| {
        sqlx::query(
            "insert into consentimentos (clinica_id, id, paciente_id, finalidade, aceita, origem, quando) \
            values ($1, gen_random_uuid(), $2, 'mensagens', $3, 'presencial', now())",
        )
        .bind(b.casas[0].id)
        .bind(b.casas[0].paciente)
        .bind(sim)
        .execute(&b.dono)
        .await
        .unwrap();
    };
    quer(false).await;
    assert_eq!(
        codigo(&b.pede(0, Recepcao, "POST", &rota("aprovar"), v(1)).await),
        (S::CONFLICT, "paciente_nao_quer")
    );
    quer(true).await;
    assert_eq!(
        codigo(&b.pede(0, Recepcao, "POST", &rota("enviada"), v(1)).await),
        (S::CONFLICT, "fora_de_hora")
    );
    let a = b.pede(0, Recepcao, "POST", &rota("aprovar"), v(1)).await.1;
    assert_eq!(
        (&a["situacao"], &a["enviada_em"], &a["aprovada_por"]),
        (&json!("aprovada"), &Value::Null, &json!("Recepcao"))
    );
    assert_eq!(
        codigo(&b.pede(0, Recepcao, "POST", &rota("aprovar"), v(1)).await),
        (S::CONFLICT, "versao_antiga")
    );
    let e = b.pede(0, Recepcao, "POST", &rota("enviada"), v(2)).await.1;
    assert!(e["situacao"] == "enviada" && e["enviada_em"].is_string());
    assert_eq!(
        b.pede(0, Recepcao, "GET", "/mensagens?situacao=enviada", None).await.1["itens"][0]["id"],
        m["id"]
    );
    assert_eq!(b.pede(1, Gerencia, "GET", "/mensagens?situacao=enviada", None).await.1["itens"], json!([]));
    assert_eq!(b.pede(0, Recepcao, "GET", "/mensagens?situacao=x", None).await.0, S::UNPROCESSABLE_ENTITY);
}

/// A ficha ganhou a data depois de a mensagem entrar na fila. O que chama a pessoa não passa; o que a equipe escreve passa.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_faleceu_nao_e_chamado(dono: PgPool) {
    use Cargo::Recepcao;
    let b = Banca::com_motor(dono, operacao::rotas(), operacao::area()).await;
    let nova = async |assunto: &str| {
        let c = json!({ "paciente_id": b.casas[0].paciente, "texto": "Sua consulta é amanhã.", "assunto": assunto });
        let m = b.pede(0, Recepcao, "POST", "/mensagens", Some(c)).await.1;
        format!("/mensagens/{}", m["id"].as_str().unwrap())
    };
    let (chama, recado) = (nova("confirmacao").await, nova("aviso").await);
    sqlx::query("insert into pacientes_ficha (clinica_id, paciente_id, falecido_em) values ($1, $2, current_date - 1)")
        .bind(b.casas[0].id)
        .bind(b.casas[0].paciente)
        .execute(&b.dono)
        .await
        .unwrap();
    let v = || Some(json!({ "versao": 1 }));
    let r = b.pede(0, Recepcao, "POST", &format!("{chama}/aprovar"), v()).await;
    assert_eq!(codigo(&r), (S::CONFLICT, "pessoa_faleceu"));
    assert_eq!(b.pede(0, Recepcao, "POST", &format!("{chama}/cancelar"), v()).await.0, S::OK);
    assert_eq!(b.pede(0, Recepcao, "POST", &format!("{recado}/aprovar"), v()).await.0, S::OK);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn suspensa_le_e_nao_escreve(dono: PgPool) {
    let b = Banca::com_motor(dono, operacao::rotas(), operacao::area()).await;
    sqlx::query("insert into contratos (clinica_id, plano_id, situacao, aviso, responsavel) values ($1, 'clinica', 'suspensa', 'Falta o pagamento.', 'Sofia Lins')")
        .bind(b.casas[0].id).execute(&b.dono).await.unwrap();
    b.app.esquece(b.casas[0].id).await;
    let c = json!({ "texto": "Ligar para o contador" });
    let g = Cargo::Gerencia;
    assert_eq!(
        codigo(&b.pede(0, g, "POST", "/tarefas", Some(c.clone())).await),
        (S::CONFLICT, "clinica_suspensa")
    );
    for rota in [
        "/tarefas",
        "/estoque",
        "/recados",
        "/mural",
        "/regras",
        "/horarios",
        "/mensagens",
        "/passagem",
        "/ajustes",
    ] {
        assert_eq!(b.pede(0, g, "GET", rota, None).await.0, S::OK, "{rota}");
    }
    let p = painel(&b, 0, g).await;
    assert_eq!(
        (&p["decisoes"][0]["tipo"], &p["decisoes"][0]["texto"]),
        (&json!("contrato"), &json!("Falta o pagamento."))
    );
    assert!(!tipos(&painel(&b, 0, Cargo::Recepcao).await).contains(&"contrato"));
    assert_eq!(b.pede(1, g, "POST", "/tarefas", Some(c)).await.0, S::CREATED, "a outra clínica segue normal");
}

/// Aprovar de noite não acorda ninguém: a mensagem espera a hora que a clínica escolheu.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn mensagem_espera_a_hora_da_clinica(dono: PgPool) {
    let b = Banca::com_motor(dono, operacao::rotas(), operacao::area()).await;
    let g = Cargo::Gerencia;
    let hora = async |casa: usize, quando: &str| -> String {
        sqlx::query_scalar(
            "select to_char(hora_de_mandar(c.id, $2::text::timestamp at time zone c.fuso) at time zone c.fuso, 'DD HH24:MI') \
             from clinicas c where c.id = $1",
        )
        .bind(b.casas[casa].id)
        .bind(quando)
        .fetch_one(&b.dono)
        .await
        .unwrap()
    };
    for (entra, sai) in
        [("06:10", "21 08:00"), ("08:00", "21 08:00"), ("17:59", "21 17:59"), ("18:00", "22 08:00")]
    {
        assert_eq!(hora(0, &format!("2036-12-21 {entra}")).await, sai);
    }
    let l = b.pede(0, g, "GET", "/ajustes", None).await.1;
    let a =
        l["itens"].as_array().unwrap().iter().find(|a| a["chave"] == "horario_mensagens").unwrap().clone();
    assert_eq!(a["cumpre"], true, "{a}");
    let muda = json!({ "valor": "8a20", "versao": a["versao"] });
    let (st, v) = b.pede(0, g, "PUT", "/ajustes/horario_mensagens", Some(muda)).await;
    assert!(st.is_success(), "{v}");
    assert_eq!(hora(0, "2036-12-21 19:30").await, "21 19:30");
    assert_eq!(hora(1, "2036-12-21 19:30").await, "22 08:00", "a vizinha não mudou");

    // De ponta a ponta: marcada para as 23h, aprovada, fica para as 8h do outro dia.
    let c = json!({ "id": novo_id(), "paciente_id": b.casas[0].paciente, "texto": "Sua consulta é amanhã.",
        "assunto": "confirmacao", "sair_em": "2036-12-22T02:00:00Z" });
    let (_, m) = b.pede(0, Cargo::Recepcao, "POST", "/mensagens", Some(c)).await;
    let rota = format!("/mensagens/{}/aprovar", m["id"].as_str().unwrap());
    let (st, m) = b.pede(0, Cargo::Recepcao, "POST", &rota, Some(json!({ "versao": 1 }))).await;
    assert_eq!((st, m["sair_em"].as_str().unwrap().get(..16)), (S::OK, Some("2036-12-22T11:00")), "{m}");
    // Um ano que não existe na agenda não entra: guardado, a lista não abria mais para ninguém.
    for longe in ["0000-01-01T00:00:00+23:59", "9999-12-31T23:59:59-23:59"] {
        let c = json!({ "paciente_id": b.casas[0].paciente, "texto": "Oi.", "assunto": "confirmacao", "sair_em": longe });
        let (st, v) = b.pede(0, Cargo::Recepcao, "POST", "/mensagens", Some(c)).await;
        assert_eq!((st, &v["erro"]["codigo"]), (S::UNPROCESSABLE_ENTITY, &json!("pedido_invalido")), "{v}");
        assert_eq!(b.pede(0, Cargo::Recepcao, "GET", "/mensagens", None).await.0, S::OK);
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_saiu_sem_pagar_aparece_para_quem_recebe(dono: PgPool) {
    use Cargo::{Gerencia, Profissional, Recepcao};
    let b = Banca::com_motor(dono, operacao::rotas(), operacao::area()).await;
    meio_dia(&b).await;
    let feito = marca(&b, 0, -90, "finalizado", false).await;
    let falta = |p: &Value| p["decisoes"].as_array().unwrap().iter().find(|d| d["tipo"] == "pagar").cloned();

    // Sem preço, como um retorno, não há o que cobrar.
    assert_eq!(falta(&painel(&b, 0, Recepcao).await), None);
    sqlx::query("update tipos_atendimento set preco = 30000").execute(&b.dono).await.unwrap();
    let d = falta(&painel(&b, 0, Recepcao).await).unwrap();
    assert_eq!(d["acao"]["id"], json!(feito));
    assert!(d["titulo"].as_str().unwrap().starts_with("Falta receber de "));
    // Quem não mexe em dinheiro não vê, e o vizinho também não.
    assert_eq!(falta(&painel(&b, 0, Profissional).await), None);
    assert_eq!(falta(&painel(&b, 1, Gerencia).await), None);

    // Quem fechou um pacote já tem a cobrança dele: não é esquecimento.
    sqlx::query(
        "with o as (insert into orcamentos (clinica_id, id, paciente_id, titulo, situacao, total, respondido_em, criado_por) \
             select clinica_id, $1, paciente_id, 'Dez sessões', 'fechado', 90000, now(), criado_por from compromissos where id = $2 \
             returning *) \
         insert into lancamentos (clinica_id, id, tipo, descricao, categoria, valor, vence_em, dia, paciente_id, orcamento_id, criado_por) \
         select clinica_id, gen_random_uuid(), 'entrada', 'Dez sessões', 'atendimentos', 90000, current_date - 9, current_date - 9, \
             paciente_id, id, criado_por from o",
    )
    .bind(novo_id())
    .bind(feito)
    .execute(&b.dono)
    .await
    .unwrap();
    assert_eq!(falta(&painel(&b, 0, Recepcao).await), None, "pacote fechado");
    sqlx::query("update orcamentos set situacao = 'recusado', motivo = 'preco'")
        .execute(&b.dono)
        .await
        .unwrap();
    assert!(falta(&painel(&b, 0, Recepcao).await).is_some());

    sqlx::query(
        "insert into lancamentos (clinica_id, id, tipo, descricao, categoria, valor, vence_em, dia, paciente_id, compromisso_id, criado_por) \
         select clinica_id, $1, 'entrada', 'Consulta', 'atendimentos', 30000, inicio::date, inicio::date, paciente_id, id, criado_por \
         from compromissos where id = $2",
    )
    .bind(novo_id())
    .bind(feito)
    .execute(&b.dono)
    .await
    .unwrap();
    assert_eq!(falta(&painel(&b, 0, Recepcao).await), None, "ficou a receber, já tem dono");
}

/// Fechar o dia e Hoje leem a mesma conta: consulta sem horário, aberta ou sem cobrança, não deixa dizer que acabou.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_dia_so_fecha_quando_nada_ficou_aberto_nem_sem_cobranca(dono: PgPool) {
    use Cargo::{Enfermagem, Financeiro, Gerencia, Profissional, Recepcao};
    let b = Banca::com_motor(dono, operacao::rotas(), operacao::area()).await;
    meio_dia(&b).await;
    let fim = async |casa, q| {
        let (st, v) = b.pede(casa, q, "GET", "/painel/fim", None).await;
        assert_eq!(st, S::OK, "{v}");
        v
    };
    let conta = |v: &Value, k: &str| v[k].as_array().map(Vec::len);
    marca(&b, 0, -90, "finalizado", false).await;
    assert_eq!(
        painel(&b, 0, Gerencia).await["frase"],
        json!("Ninguém mais marcado por enquanto. Todos foram atendidos.")
    );
    assert_eq!(fim(0, Gerencia).await, json!({ "soltos": [], "abertas": [], "sem_cobranca": [] }));

    // Atendida sem horário há três horas, e ninguém encerrou.
    let c = &b.casas[0];
    let (a, outra) = (novo_id(), novo_id());
    sqlx::query("insert into pacientes (clinica_id, id, nome) values ($1, $2, 'Rosa Antunes')")
        .bind(c.id)
        .bind(outra)
        .execute(&b.dono)
        .await
        .unwrap();
    sqlx::query("insert into atendimentos (clinica_id, id, paciente_id, profissional_id, comecou_em) values ($1, $2, $3, $4, now() - interval '3 hours')")
        .bind(c.id).bind(a).bind(outra).bind(c.profissional).execute(&b.dono).await.unwrap();
    let p = painel(&b, 0, Recepcao).await;
    assert_eq!(p["frase"], json!("Ninguém mais marcado por enquanto. Uma consulta ainda está aberta."));
    let d = p["decisoes"].as_array().unwrap().iter().find(|d| d["tipo"] == "aberta").cloned().unwrap();
    assert_eq!(
        (&d["titulo"], &d["acao"]["tela"]),
        (&json!("A consulta de Rosa Antunes ficou aberta"), &json!("fechar"))
    );
    let d = painel(&b, 0, Profissional).await["decisoes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["tipo"] == "aberta")
        .cloned()
        .unwrap();
    assert_eq!(
        d["acao"],
        json!({ "texto": "Continuar", "tela": "atendimento", "id": a }),
        "quem abriu continua"
    );
    let f = fim(0, Recepcao).await;
    assert_eq!((&f["abertas"][0]["id"], &f["abertas"][0]["dia"]), (&json!(a), &Value::Null));
    // A vizinha não vê, nem quem a clínica não deixa ver dinheiro.
    assert_eq!(fim(1, Gerencia).await, json!({ "soltos": [], "abertas": [], "sem_cobranca": [] }));
    assert_eq!(fim(0, Enfermagem).await["sem_cobranca"], Value::Null);

    // Encerrou, e nada entrou no caixa. Sem preço nenhum na clínica, não há o que cobrar.
    sqlx::query("update atendimentos set situacao = 'encerrado', encerrado_em = now(), encerrado_por = $2, resumo_hash = '\\x00' where id = $1")
        .bind(a).bind(c.pessoas[&Profissional].id).execute(&b.dono).await.unwrap();
    assert_eq!(conta(&fim(0, Recepcao).await, "sem_cobranca"), Some(0));
    sqlx::query("update tipos_atendimento set preco = 30000").execute(&b.dono).await.unwrap();
    for q in [Recepcao, Financeiro, Gerencia] {
        assert_eq!(conta(&fim(0, q).await, "sem_cobranca"), Some(2), "a marcada e a sem horário");
    }
    let p = painel(&b, 0, Recepcao).await;
    assert_eq!(p["frase"], json!("Ninguém mais marcado por enquanto. Falta cobrar 2 atendimentos."));
    let d = p["decisoes"].as_array().unwrap().iter().find(|d| d["tipo"] == "cobrar").cloned().unwrap();
    assert_eq!(d["acao"], json!({ "texto": "Receber", "tela": "receber", "id": outra }));

    // Cada um com a sua cobrança, e o dia fecha.
    sqlx::query(
        "insert into lancamentos (clinica_id, id, tipo, descricao, categoria, valor, vence_em, dia, paciente_id, criado_por) \
         select $1, gen_random_uuid(), 'entrada', 'Consulta', 'atendimentos', 30000, d, d, p, $2 \
         from unnest($3::uuid[]) p, (select (now() at time zone fuso)::date as d from clinicas where id = $1) h",
    )
    .bind(c.id).bind(c.pessoas[&Recepcao].id).bind(vec![outra, c.paciente]).execute(&b.dono).await.unwrap();
    assert_eq!(
        painel(&b, 0, Gerencia).await["frase"],
        json!("Ninguém mais marcado por enquanto. Todos foram atendidos.")
    );
    assert_eq!(fim(0, Gerencia).await, json!({ "soltos": [], "abertas": [], "sem_cobranca": [] }));
}

/// O paciente desmarca pelo celular depois de pagar: ninguém da equipe viu, e o dinheiro ficaria esquecido no caixa.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_pagou_e_desmarcou_aparece_para_quem_devolve(dono: PgPool) {
    use Cargo::{Financeiro, Gerencia, Recepcao};
    let b = Banca::com_motor(dono, operacao::rotas(), operacao::area()).await;
    meio_dia(&b).await;
    // A visita de três dias atrás não é remarcação desta.
    marca(&b, 0, -4320, "finalizado", false).await;
    let c = marca(&b, 0, 120, "cancelado", false).await;
    let volta =
        |p: &Value| p["decisoes"].as_array().unwrap().iter().find(|d| d["tipo"] == "devolver").cloned();
    assert_eq!(volta(&painel(&b, 0, Financeiro).await), None, "não pagou, não há o que devolver");

    let pago = novo_id();
    sqlx::query(
        "insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, forma, vence_em, dia, confirmado_em, \
             confirmado_por, paciente_id, compromisso_id, criado_por) \
         select clinica_id, $1, 'entrada', 'confirmado', 'Consulta', 'atendimentos', 35000, 'pix', inicio::date, inicio::date, now(), \
             criado_por, paciente_id, id, criado_por from compromissos where id = $2",
    )
    .bind(pago)
    .bind(c)
    .execute(&b.dono)
    .await
    .unwrap();
    let d = volta(&painel(&b, 0, Financeiro).await).unwrap();
    assert_eq!((&d["acao"]["id"], &d["acao"]["tela"]), (&json!(pago), &json!("caixa")));
    assert!(d["texto"].as_str().unwrap().contains("R$ 350"), "{d}");
    // Só quem pode devolver recebe a decisão, e o vizinho não vê nada.
    assert_eq!(volta(&painel(&b, 0, Recepcao).await), None);
    assert_eq!(volta(&painel(&b, 1, Gerencia).await), None);

    // Remarcou: o dinheiro já tem destino. Desmarcou a nova também: volta a aparecer.
    let outra = marca(&b, 0, 2880, "confirmado", false).await;
    assert_eq!(volta(&painel(&b, 0, Financeiro).await), None);
    sqlx::query("update compromissos set situacao = 'cancelado' where id = $1")
        .bind(outra)
        .execute(&b.dono)
        .await
        .unwrap();
    assert!(volta(&painel(&b, 0, Financeiro).await).is_some());

    // Devolveu parte: falta o resto. Devolveu tudo: acabou.
    for (valor, resta) in [(5000, Some("R$ 300")), (30000, None)] {
        sqlx::query(
            "insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, forma, vence_em, dia, confirmado_em, \
                 confirmado_por, estorno_de, criado_por) \
             select clinica_id, $1, 'saida', 'confirmado', 'Devolução', 'atendimentos', $3, 'pix', dia, dia, now(), criado_por, id, criado_por \
             from lancamentos where id = $2",
        )
        .bind(novo_id())
        .bind(pago)
        .bind(i64::from(valor))
        .execute(&b.dono)
        .await
        .unwrap();
        let d = volta(&painel(&b, 0, Financeiro).await);
        assert_eq!(d.is_some(), resta.is_some());
        assert!(resta.is_none_or(|r| d.unwrap()["texto"].as_str().unwrap().contains(r)));
    }
}

/// A frase do primeiro dia muda a clínica e, junto, quem atende no horário dela. Quem tem horário próprio fica.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_acompanha_a_clinica_muda_junto(dono: PgPool) {
    let b = Banca::nova(dono, operacao::rotas()).await;
    let g = Cargo::Gerencia;
    let casa = &b.casas[0];
    let (acompanha, proprio) = (casa.profissional, novo_id());
    sqlx::query(
        "insert into profissionais (clinica_id, id, nome, curto) values ($1, $2, 'Davi Arantes', 'Davi')",
    )
    .bind(casa.id)
    .bind(proprio)
    .execute(&b.dono)
    .await
    .unwrap();
    sqlx::query("delete from expedientes").execute(&b.dono).await.unwrap();
    for (quem, de) in [(acompanha, 480i16), (proprio, 600)] {
        sqlx::query("insert into expedientes (clinica_id, id, profissional_id, dia, de_min, ate_min) values ($1, $2, $3, 1, $4, 1080)")
            .bind(casa.id)
            .bind(novo_id())
            .bind(quem)
            .bind(de)
            .execute(&b.dono)
            .await
            .unwrap();
    }
    let turnos = async |quem: Uuid| -> Vec<(i16, i16, i16)> {
        sqlx::query_as(
            "select dia, de_min, ate_min from expedientes where profissional_id = $1 order by 1, 2",
        )
        .bind(quem)
        .fetch_all(&b.dono)
        .await
        .unwrap()
    };
    let grava = async |c: Value| b.pede(0, g, "PUT", "/horarios", Some(c)).await;
    let um = json!([{ "dia": 1, "de_min": 480, "ate_min": 1080 }]);
    assert_eq!(grava(json!({ "dias": um })).await.0, S::NO_CONTENT);
    assert_eq!(turnos(acompanha).await, [(1, 480, 1080)], "sem dizer nada, o expediente não muda");
    let h = b.pede(0, g, "GET", "/horarios", None).await.1;
    assert_eq!((&h["pausa"], &h["proprios"]), (&Value::Null, &json!(1)));

    // Dois dias, com almoço. No sábado a parada não cabe, e o dia fica inteiro.
    let dias =
        json!([{ "dia": 1, "de_min": 540, "ate_min": 1080 }, { "dia": 6, "de_min": 480, "ate_min": 720 }]);
    let almoco = json!({ "pausa": { "de_min": 720, "ate_min": 780 } });
    let (st, r) = grava(json!({ "dias": dias, "quem_atende": almoco })).await;
    assert_eq!(st, S::NO_CONTENT, "{r}");
    assert_eq!(turnos(acompanha).await, [(1, 540, 720), (1, 780, 1080), (6, 480, 720)]);
    assert_eq!(turnos(proprio).await, [(1, 600, 1080)], "quem tem o próprio horário não perde nada");
    let h = b.pede(0, g, "GET", "/horarios", None).await.1;
    assert_eq!((&h["pausa"], &h["proprios"]), (&json!({ "de_min": 720, "ate_min": 780 }), &json!(1)));
    // Quem tem a parada continua acompanhando: tirar o almoço junta o dia de novo.
    assert_eq!(grava(json!({ "dias": um, "quem_atende": { "pausa": null } })).await.0, S::NO_CONTENT);
    assert_eq!(turnos(acompanha).await, [(1, 480, 1080)]);
    // Cada um com a sua: quem para ao meio-dia continua parando, também no dia que abriu agora.
    assert_eq!(grava(json!({ "dias": um, "quem_atende": almoco })).await.0, S::NO_CONTENT);
    let mais =
        json!([{ "dia": 1, "de_min": 540, "ate_min": 1140 }, { "dia": 2, "de_min": 480, "ate_min": 1080 }]);
    assert_eq!(grava(json!({ "dias": mais, "quem_atende": { "cada_um": true } })).await.0, S::NO_CONTENT);
    assert_eq!(turnos(acompanha).await, [(1, 540, 720), (1, 780, 1140), (2, 480, 720), (2, 780, 1080)]);
    assert_eq!(turnos(proprio).await, [(1, 600, 1080)]);
    let torta = json!({ "dias": um, "quem_atende": { "pausa": { "de_min": 800, "ate_min": 700 } } });
    assert_eq!(grava(torta).await.0, S::UNPROCESSABLE_ENTITY);
    let vizinho: i64 = sqlx::query_scalar("select count(*) from horarios_clinica where clinica_id = $1")
        .bind(b.casas[1].id)
        .fetch_one(&b.dono)
        .await
        .unwrap();
    assert_eq!(vizinho, 0);
}

/// Nota sem classificação, papel e certificado que vencem: só a gerência vê, e cada um some quando é resolvido.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_que_muda_por_lei_espera_pela_gerencia(dono: PgPool) {
    use Cargo::{Gerencia, Recepcao};
    let b = Banca::com_motor(dono, operacao::rotas(), operacao::area()).await;
    let c = &b.casas[0];
    let prazos = |p: &Value| -> Vec<String> {
        let l = p["decisoes"].as_array().unwrap().iter();
        l.filter(|d| d["tipo"] == "prazo").map(|d| d["acao"]["tela"].as_str().unwrap().to_owned()).collect()
    };
    assert!(prazos(&painel(&b, 0, Gerencia).await).is_empty());
    sqlx::raw_sql(
        "insert into modulos_clinica (clinica_id, modulo, estado) select id, m, 'ligado' from clinicas, unnest('{nota_fiscal,vigilancia}'::text[]) m \
           on conflict (clinica_id, modulo) do update set estado = 'ligado'; \
         insert into nota_config (clinica_id, ambiente, serie, simples, regime_especial, servico, tributos_federais, tributos_estaduais, \
           tributos_municipais, leva_inscricao) \
           select id, 2, 1, 'nao', 0, '040101', 0, 0, 0, false from clinicas where slug = 'lumiar'",
    )
    .execute(&b.dono)
    .await
    .unwrap();
    for c in &b.casas {
        b.app.esquece_modulos(c.id).await;
    }
    let papel = novo_id();
    sqlx::query(
        "insert into vig_papeis (clinica_id, id, nome, tipo, vence_em) values ($1, $2, 'CNES', 'cnes', current_date + 10), \
           ($1, $3, 'Alvará', 'alvara', current_date + 200)",
    )
    .bind(c.id)
    .bind(papel)
    .bind(novo_id())
    .execute(&b.dono)
    .await
    .unwrap();
    let p = painel(&b, 0, Gerencia).await;
    assert_eq!(prazos(&p), ["notas", "validades"], "a que já impede vem antes: {p}");
    assert!(prazos(&painel(&b, 0, Recepcao).await).is_empty(), "só para a gerência");
    assert!(prazos(&painel(&b, 1, Gerencia).await).is_empty(), "a vizinha não vê");
    sqlx::query(
        "update nota_config set nbs = '123012100', classe = '200029', classe_por = $1, classe_em = now() where clinica_id = $2",
    )
    .bind(c.pessoas[&Gerencia].id)
    .bind(c.id)
    .execute(&b.dono)
    .await
    .unwrap();
    sqlx::query("update vig_papeis set vence_em = current_date + 400 where id = $1")
        .bind(papel)
        .execute(&b.dono)
        .await
        .unwrap();
    assert!(prazos(&painel(&b, 0, Gerencia).await).is_empty(), "resolveu, sumiu");
}

/// Fechar um horário com gente dentro não avisa ninguém sozinho: a pendência fica no Hoje até cada um ter outra hora.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_ficou_no_horario_fechado_aparece_ate_remarcar(dono: PgPool) {
    use Cargo::{Enfermagem, Recepcao};
    let b = Banca::com_motor(dono, operacao::rotas(), operacao::area()).await;
    meio_dia(&b).await;
    let c = marca(&b, 0, 48 * 60, "confirmado", false).await;
    let acha = |p: &Value| p["decisoes"].as_array().unwrap().iter().find(|d| d["tipo"] == "fechado").cloned();
    assert_eq!(acha(&painel(&b, 0, Recepcao).await), None);
    sqlx::query(
        "insert into bloqueios (clinica_id, id, inicio, fim, motivo, sobre_marcados, criado_por) \
         select clinica_id, $2, inicio - interval '1 hour', fim + interval '1 hour', 'Dedetização', true, criado_por from compromissos where id = $1",
    )
    .bind(c)
    .bind(novo_id())
    .execute(&b.dono)
    .await
    .unwrap();
    let d = acha(&painel(&b, 0, Recepcao).await).expect("aparece para quem marca");
    assert_eq!(d["acao"]["id"], json!(c));
    assert!(d["texto"].as_str().unwrap().contains("Dedetização"), "{d}");
    assert_eq!(acha(&painel(&b, 0, Enfermagem).await), None, "só para quem pode remarcar");
    assert_eq!(acha(&painel(&b, 1, Recepcao).await), None);
    sqlx::query("update compromissos set situacao = 'cancelado', motivo = 'Remarcou' where id = $1")
        .bind(c)
        .execute(&b.dono)
        .await
        .unwrap();
    assert_eq!(acha(&painel(&b, 0, Recepcao).await), None);
}

/// A guia tem prazo para chegar ao convênio. Quem digita e quem cuida do dinheiro sabem uma semana antes, no dia e depois.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_guia_por_enviar_avisa_antes_de_vencer_e_depois(dono: PgPool) {
    use Cargo::{Enfermagem, Financeiro, Gerencia, Recepcao};
    let b = Banca::com_motor(dono, operacao::rotas(), operacao::area()).await;
    let c = &b.casas[0];
    let faz = async |sql: &'static str| {
        sqlx::query(sql)
            .bind(c.id)
            .bind(c.paciente)
            .bind(c.profissional)
            .bind(c.pessoas[&Gerencia].id)
            .execute(&b.dono)
            .await
            .unwrap();
    };
    faz("with v as (insert into convenios (clinica_id, id, nome, enviar_em, cai_no_util) values ($1, $2, 'Cedro Saúde', 30, false)), \
           w as (insert into convenios (clinica_id, id, nome) values ($1, $3, 'Lavanda')) \
         insert into procedimentos (clinica_id, id, nome, preco) values ($1, $2, 'Consulta', 30000), ($1, $4, 'Retorno', 0)")
    .await;
    let guias = async || -> Vec<(String, String)> {
        let p = painel(&b, 0, Recepcao).await;
        let l = p["decisoes"].as_array().unwrap().iter().filter(|d| d["tipo"] == "guia");
        l.map(|d| (d["titulo"].as_str().unwrap().into(), d["texto"].as_str().unwrap().into())).collect()
    };
    let atende = async |ha: i32, convenio: uuid::Uuid| {
        sqlx::query(
            "insert into producao (clinica_id, id, profissional_id, paciente_id, procedimento_id, convenio_id, dia, valor) \
             values ($1, gen_random_uuid(), $2, $3, $3, $4, (now() at time zone 'America/Sao_Paulo')::date - $5, 30000)",
        )
        .bind(c.id)
        .bind(c.profissional)
        .bind(c.paciente)
        .bind(convenio)
        .bind(ha)
        .execute(&b.dono)
        .await
        .unwrap();
    };
    // Falta mais de uma semana, ou o convênio não tem prazo combinado: nada a dizer.
    atende(22, c.paciente).await;
    atende(300, c.profissional).await;
    assert_eq!(guias().await, []);
    atende(23, c.paciente).await;
    let um = |a: &str, b: &str| (a.to_owned(), b.to_owned());
    assert_eq!(guias().await, [um("1 guia para enviar ao convênio", "Cedro Saúde: vence em 7 dias.")]);
    atende(30, c.paciente).await;
    assert_eq!(guias().await, [um("2 guias para enviar ao convênio", "Cedro Saúde: 1 vence hoje.")]);
    atende(31, c.paciente).await;
    atende(40, c.paciente).await;
    let passou = um(
        "2 guias passaram do prazo do convênio",
        "Cedro Saúde: o prazo mais antigo acabou há 10 dias. Veja com a operadora se ela ainda aceita.",
    );
    assert_eq!(guias().await, [passou, um("2 guias para enviar ao convênio", "Cedro Saúde: 1 vence hoje.")]);

    let ve = async |casa, q| tipos(&painel(&b, casa, q).await).contains(&"guia");
    assert!(ve(0, Financeiro).await && ve(0, Gerencia).await);
    assert!(!ve(0, Enfermagem).await, "quem não mexe na guia não vê");
    assert!(!ve(1, Gerencia).await, "a vizinha não vê");
    let p = painel(&b, 0, Gerencia).await;
    let d = p["decisoes"].as_array().unwrap().iter().find(|d| d["tipo"] == "guia").unwrap();
    assert_eq!((&d["acao"]["tela"], &d["acao"]["id"]), (&json!("guias"), &json!(c.paciente)));
    faz("update producao set situacao = 'cancelado' where clinica_id = $1 and $2::uuid is not null and $3::uuid is not null and $4::uuid is not null").await;
    assert_eq!(guias().await, []);
}

/// Convidou uma médica e o registro ficou para ela: quem cuida da equipe vê o nome, e não "tudo em dia".
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn painel_diz_de_quem_falta_o_registro(dono: PgPool) {
    use Cargo::{Gerencia, Recepcao};
    let b = Banca::com_motor(dono, operacao::rotas(), operacao::area()).await;
    meio_dia(&b).await;
    let sql = async |q: String| sqlx::raw_sql(sqlx::AssertSqlSafe(q)).execute(&b.dono).await.unwrap();
    let falta = async |casa, c| {
        let p = painel(&b, casa, c).await;
        let l = p["decisoes"].as_array().unwrap().iter().filter(|d| d["tipo"] == "registro");
        l.map(|d| (d["titulo"].as_str().unwrap().to_owned(), d["acao"]["id"].clone())).collect::<Vec<_>>()
    };
    sql("update profissionais set conselho = 'CRM 123456 SP'".into()).await;
    assert_eq!(falta(0, Gerencia).await, []);
    let sonia = b.casas[0].pessoas[&Cargo::Enfermagem].id;
    let chama = async |nome: &str| {
        sql(format!("update usuarios set cargo = 'Profissional', nome = '{nome}' where id = '{sonia}'")).await
    };
    for (nome, diz) in [
        ("Dra. Sônia Melo", "Falta o registro da Dra. Sônia"),
        ("dr otavio lins", "Falta o registro do Dr. Otavio"),
        ("Cleide Moraes", "Falta o registro de Cleide"),
    ] {
        chama(nome).await;
        assert_eq!(falta(0, Gerencia).await, [(diz.to_owned(), json!(sonia))]);
    }
    assert_eq!(falta(0, Recepcao).await, [], "só para quem cuida da equipe");
    assert_eq!(falta(1, Gerencia).await, [], "nada da vizinha");
    // Profissão sem conselho próprio assina com o nome: não falta nada.
    sql(format!(
        "insert into clinica_areas (clinica_id, areas) values ('{}', '{{podologia}}')",
        b.casas[0].id
    ))
    .await;
    assert_eq!(falta(0, Gerencia).await, []);
}
