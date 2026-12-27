use apoio::PIN;
use axum::http::StatusCode as S;
use nucleo::{Cargo, novo_id};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{Falso, Mesa, TUDO};

fn hoje(mais: i64) -> String {
    (OffsetDateTime::now_utc().date() + time::Duration::days(mais)).to_string()
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_chave_vale_so_onde_alcanca_e_so_na_clinica_dela(dono: PgPool) {
    let m = Mesa::nova(dono).await;
    let k = m.chave(0, &["agenda.ler"]).await;
    let rota = format!("/aberta/agenda?de={}&ate={}", hoje(0), hoje(7));
    let (st, h, v) = m.fora("lumiar", &k, "GET", "/aberta", Value::Null, &[]).await;
    assert_eq!((st, &v["chave"], &v["alcance"]), (S::OK, &json!("Robô do site"), &json!(["agenda.ler"])));
    assert_eq!(h["x-restam-hoje"], "sem-limite");
    assert_eq!(m.fora("lumiar", &k, "GET", &rota, Value::Null, &[]).await.0, S::OK);

    let codigo = |r: (S, axum::http::HeaderMap, Value)| {
        (r.0, r.2["erro"]["codigo"].as_str().unwrap_or_default().to_owned())
    };
    let invalida = (S::UNAUTHORIZED, "chave_invalida".to_owned());
    assert_eq!(
        codigo(m.fora("aroeira", &k, "GET", &rota, Value::Null, &[]).await),
        invalida,
        "chave da vizinha"
    );
    assert_eq!(codigo(m.fora("lumiar", "slc_nada", "GET", &rota, Value::Null, &[]).await), invalida);
    for (metodo, rota) in [
        ("GET", "/aberta/pacientes?cpf=52998224725"),
        ("POST", "/aberta/contatos"),
        ("GET", "/aberta/opinioes"),
    ] {
        let r = codigo(m.fora("lumiar", &k, metodo, rota, Value::Null, &[]).await);
        assert_eq!(r, (S::FORBIDDEN, "fora_do_alcance".into()), "{rota}");
    }
    // Sessão de gente não abre a porta de outro sistema, nem o contrário.
    assert_eq!(m.b.pede(0, Cargo::Gerencia, "GET", &rota, None).await.0, S::UNAUTHORIZED);
    assert_eq!(
        m.fora("lumiar", &k, "GET", "/ligacoes", Value::Null, &[("x-silvea", "1")]).await.0,
        S::UNAUTHORIZED
    );

    // Do segredo só o resumo fica: o texto não está em tabela nenhuma daqui.
    let guardado: String = sqlx::query_scalar("select string_agg(to_jsonb(k)::text, '') || (select coalesce(string_agg(a.detalhe::text, ''), '') from auditoria a) from ligacoes_chaves k")
        .fetch_one(&m.b.dono)
        .await
        .unwrap();
    assert!(!guardado.contains(&k[4..]));

    m.modulo("api", "desligado").await;
    assert_eq!(
        codigo(m.fora("lumiar", &k, "GET", &rota, Value::Null, &[]).await),
        (S::FORBIDDEN, "modulo_desligado".into())
    );
    assert_eq!(m.b.pede(0, Cargo::Gerencia, "GET", "/ligacoes/chaves", None).await.0, S::FORBIDDEN);
    m.modulo("api", "ligado").await;
    m.faz("insert into ligacoes_paradas (ligacao, motivo) values ('chaves', 'Conferindo um defeito')").await;
    assert_eq!(
        codigo(m.fora("lumiar", &k, "GET", &rota, Value::Null, &[]).await),
        (S::SERVICE_UNAVAILABLE, "ligacao_parada".into())
    );
    m.faz("delete from ligacoes_paradas").await;

    let id = m.gerencia("GET", "/ligacoes/chaves", Value::Null).await["itens"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let rota_chave = format!("/ligacoes/chaves/{id}");
    let motivo = || Some(json!({ "motivo": "Trocamos de site" }));
    assert_eq!(
        m.b.pede(1, Cargo::Gerencia, "DELETE", &rota_chave, motivo()).await.0,
        S::NOT_FOUND,
        "a vizinha não corta"
    );
    assert_eq!(m.b.pede(0, Cargo::Recepcao, "DELETE", &rota_chave, motivo()).await.0, S::FORBIDDEN);
    assert_eq!(m.fora("lumiar", &k, "GET", &rota, Value::Null, &[]).await.0, S::OK);
    assert!(m.b.pede(0, Cargo::Gerencia, "DELETE", &rota_chave, motivo()).await.0.is_success());
    assert_eq!(codigo(m.fora("lumiar", &k, "GET", &rota, Value::Null, &[]).await), invalida, "cortada");
    let velha = m.chave(0, &["agenda.ler"]).await;
    // O banco não deixa mexer na validade: só o dono, com a trava solta, faz o tempo passar.
    m.faz("alter table ligacoes_chaves disable trigger user").await;
    m.faz("update ligacoes_chaves set criada_em = now() - interval '9 days', expira_em = now() - interval '1 second' where cortada_em is null").await;
    assert_eq!(codigo(m.fora("lumiar", &velha, "GET", &rota, Value::Null, &[]).await), invalida, "vencida");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn criar_chave_pede_pin_e_permissao(dono: PgPool) {
    let m = Mesa::nova(dono).await;
    let corpo =
        |pin: &str| Some(json!({ "nome": "Site", "alcance": ["agenda.ler"], "dias": 30, "pin": pin }));
    for (c, pin, certo) in [
        (Cargo::Recepcao, PIN, S::FORBIDDEN),
        (Cargo::Profissional, PIN, S::FORBIDDEN),
        (Cargo::Gerencia, "0000", S::UNPROCESSABLE_ENTITY),
    ] {
        let (st, v) = m.b.pede(0, c, "POST", "/ligacoes/chaves", corpo(pin)).await;
        assert!(st == certo || (pin != PIN && st.is_client_error()), "{c:?}: {st} {v}");
    }
    assert_eq!(m.num("select count(*) from ligacoes_chaves").await, 0);
    for ruim in [
        json!({ "alcance": ["prontuario.ler"] }),
        json!({ "alcance": [] }),
        json!({ "dias": 0 }),
        json!({ "dias": 5000 }),
        json!({ "nome": "" }),
    ] {
        let mut c = corpo(PIN).unwrap();
        for (k, v) in ruim.as_object().unwrap() {
            c[k] = v.clone();
        }
        assert_eq!(
            m.b.pede(0, Cargo::Gerencia, "POST", "/ligacoes/chaves", Some(c)).await.0,
            S::UNPROCESSABLE_ENTITY,
            "{ruim}"
        );
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn marca_uma_vez_so_e_o_banco_barra_o_choque(dono: PgPool) {
    let m = Mesa::nova(dono).await;
    let k = m.chave(0, &["agenda.ler", "agenda.marcar"]).await;
    let c = &m.b.casas[0];
    let (st, _, v) = m
        .fora(
            "lumiar",
            &k,
            "GET",
            &format!("/aberta/horarios?tipo_id={}&de={}&ate={}", m.tipo, hoje(3), hoje(3)),
            Value::Null,
            &[],
        )
        .await;
    assert_eq!(st, S::OK, "{v}");
    let l = v["itens"].as_array().unwrap();
    assert!(l.len() >= 10, "{v}");
    let (um, dois) = (l[0]["comeca_em"].clone(), l[l.len() - 1]["comeca_em"].clone());
    let corpo = |quando: &Value, nome: &str| json!({ "paciente": { "nome": nome, "telefone": "(11) 98888-0007" }, "tipo_id": m.tipo, "profissional_id": c.profissional, "comeca_em": quando });
    let marca = [("idempotency-key", "pedido-1")];
    let a = m.fora("lumiar", &k, "POST", "/aberta/agenda", corpo(&um, "Caio Prado"), &marca).await;
    assert_eq!(a.0, S::CREATED, "{}", a.2);
    // Só grava a agenda: do paciente volta o id, e mais nada.
    assert_eq!(a.2["paciente"].as_object().unwrap().keys().collect::<Vec<_>>(), ["id"]);
    let b = m.fora("lumiar", &k, "POST", "/aberta/agenda", corpo(&um, "Caio Prado"), &marca).await;
    assert_eq!((b.0, &b.2, &b.1["idempotency-replayed"]), (S::CREATED, &a.2, &"true".parse().unwrap()));
    let outro = m.fora("lumiar", &k, "POST", "/aberta/agenda", corpo(&dois, "Caio Prado"), &marca).await;
    assert_eq!((outro.0, &outro.2["erro"]["codigo"]), (S::UNPROCESSABLE_ENTITY, &json!("marca_repetida")));
    assert_eq!(m.num("select count(*) from compromissos").await, 1);
    assert_eq!(m.num("select count(*) from pacientes where nome = 'Caio Prado'").await, 1);

    let cheio = m.fora("lumiar", &k, "POST", "/aberta/agenda", corpo(&um, "Lia Nunes"), &[]).await;
    assert_eq!((cheio.0, &cheio.2["erro"]["codigo"]), (S::CONFLICT, &json!("horario_ocupado")));
    assert_eq!(
        m.num("select count(*) from pacientes where nome = 'Lia Nunes'").await,
        0,
        "recusado não deixa ficha para trás"
    );
    // Dois ao mesmo tempo: a conta de vagas deixa os dois passarem, e só um entra.
    let (x, y) = tokio::join!(
        m.fora("lumiar", &k, "POST", "/aberta/agenda", corpo(&dois, "Rui Teles"), &[]),
        m.fora("lumiar", &k, "POST", "/aberta/agenda", corpo(&dois, "Ana Teles"), &[])
    );
    let mut st = [x.0.as_u16(), y.0.as_u16()];
    st.sort_unstable();
    assert_eq!(st, [201, 409], "{} {}", x.2, y.2);

    let id = a.2["id"].as_str().unwrap();
    let vai = |o: &str| format!("/aberta/agenda/{id}/{o}");
    let vizinha = m.chave(1, &TUDO).await;
    for o in ["confirmar", "desmarcar"] {
        assert_eq!(
            m.fora("aroeira", &vizinha, "POST", &vai(o), json!({ "motivo": "Viajou" }), &[]).await.0,
            if o == "confirmar" { S::UNPROCESSABLE_ENTITY } else { S::NOT_FOUND }
        );
    }
    assert_eq!(
        m.fora("aroeira", &vizinha, "POST", &vai("confirmar"), Value::Null, &[]).await.0,
        S::NOT_FOUND
    );
    let v = m.fora("lumiar", &k, "POST", &vai("confirmar"), Value::Null, &[]).await;
    assert_eq!((v.0, &v.2["situacao"]), (S::OK, &json!("confirmado")), "{}", v.2);
    assert_eq!(
        m.fora("lumiar", &k, "POST", &vai("confirmar"), Value::Null, &[]).await.2["versao"],
        v.2["versao"],
        "repetir não muda nada"
    );
    assert_eq!(
        m.fora("lumiar", &k, "POST", &vai("desmarcar"), json!({}), &[]).await.0,
        S::UNPROCESSABLE_ENTITY
    );
    let v = m.fora("lumiar", &k, "POST", &vai("desmarcar"), json!({ "motivo": "Viajou" }), &[]).await;
    assert_eq!((v.0, &v.2["situacao"]), (S::OK, &json!("cancelado")));
    assert!(!v.2.to_string().contains("Viajou"), "o motivo entra e não sai");
}

/// Desfazer pela tela o que outro sistema marcou leva junto a ficha que nasceu com o horário.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_que_outro_sistema_fez_a_equipe_desfaz(dono: PgPool) {
    let m = Mesa::nova(dono).await;
    let k = m.chave(0, &TUDO).await;
    let c = &m.b.casas[0];
    let antes = m.b.foto(0).await;
    let corpo = json!({ "paciente": { "nome": "Caio Prado", "telefone": "11988880007" }, "tipo_id": m.tipo, "profissional_id": c.profissional, "comeca_em": m.as_(4, 9) });
    let a = m.fora("lumiar", &k, "POST", "/aberta/agenda", corpo, &[]).await;
    assert_eq!(a.0, S::CREATED, "{}", a.2);
    let marcado = m.b.foto(0).await;
    let id = a.2["id"].as_str().unwrap().to_owned();
    m.fora("lumiar", &k, "POST", &format!("/aberta/agenda/{id}/confirmar"), Value::Null, &[]).await;
    m.desfaz().await;
    apoio::igual(&m.b.foto(0).await, &marcado, "desfez o confirmar");
    let desde = (OffsetDateTime::now_utc() - time::Duration::minutes(5))
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap();
    let mudou = format!("/aberta/agenda?mudou_desde={desde}");
    assert_eq!(
        m.fora("lumiar", &k, "GET", &mudou, Value::Null, &[]).await.2["itens"][0]["situacao"],
        "marcado"
    );
    let passo: Uuid = sqlx::query_scalar(
        "select id from passos where acao = 'marcou_pela_ligacao' or acao like '%marcou_pela_ligacao'",
    )
    .fetch_one(&m.b.dono)
    .await
    .unwrap();
    let (st, v) = m.b.volta(0, Cargo::Gerencia, passo, "desfazer").await;
    assert_eq!(st, S::OK, "{v}");
    apoio::igual(&m.b.foto(0).await, &antes, "desfez o marcar");
    // Quem acompanha pelo `mudou_desde` fica sabendo que sumiu.
    let v = m.fora("lumiar", &k, "GET", &mudou, Value::Null, &[]).await.2;
    assert_eq!(v["itens"], json!([{ "id": id, "tirado": true }]));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cadastro_cria_muda_e_nao_atropela(dono: PgPool) {
    let m = Mesa::nova(dono).await;
    let k = m.chave(0, &["pacientes.ler", "pacientes.gravar"]).await;
    let id = novo_id();
    let corpo = json!({ "id": id, "nome": "Caio Prado", "telefone": "(11) 98888-0007", "cpf": "529.982.247-25", "nascimento": "1990-05-04" });
    let a = m.fora("lumiar", &k, "POST", "/aberta/pacientes", corpo.clone(), &[]).await;
    assert_eq!((a.0, &a.2["cpf"]), (S::CREATED, &json!("52998224725")), "{}", a.2);
    let b = m.fora("lumiar", &k, "POST", "/aberta/pacientes", corpo, &[]).await;
    assert_eq!((b.0, &b.2), (S::CREATED, &a.2));
    let igual = m
        .fora(
            "lumiar",
            &k,
            "POST",
            "/aberta/pacientes",
            json!({ "nome": "Outro Nome", "cpf": "52998224725" }),
            &[],
        )
        .await;
    assert_eq!((igual.0, &igual.2["erro"]["codigo"]), (S::CONFLICT, &json!("cpf_repetido")));
    for (campo, v, codigo) in [
        ("cpf", "52998224724", "cpf_invalido"),
        ("telefone", "123", "telefone_invalido"),
        ("nascimento", "2190-01-01", "nascimento_invalido"),
        ("alergia", "x", "campo_desconhecido"),
    ] {
        let r = m
            .fora("lumiar", &k, "POST", "/aberta/pacientes", json!({ "nome": "Zé Bento", campo: v }), &[])
            .await;
        assert_eq!((r.0, r.2["erro"]["codigo"].as_str()), (S::UNPROCESSABLE_ENTITY, Some(codigo)), "{campo}");
    }
    let rota = format!("/aberta/pacientes/{id}");
    let muda = m
        .fora(
            "lumiar",
            &k,
            "PATCH",
            &rota,
            json!({ "versao": 1, "email": "caio@x.exemplo", "telefone": null }),
            &[],
        )
        .await;
    assert_eq!(
        (muda.0, &muda.2["email"], &muda.2["telefone"], &muda.2["nome"]),
        (S::OK, &json!("caio@x.exemplo"), &Value::Null, &json!("Caio Prado")),
        "{}",
        muda.2
    );
    let velha = m.fora("lumiar", &k, "PATCH", &rota, json!({ "versao": 1, "nome": "Caio P." }), &[]).await;
    assert_eq!((velha.0, &velha.2["erro"]["codigo"]), (S::CONFLICT, &json!("versao_antiga")));

    for t in ["11900000001", "%2B55 (11) 90000-0001".replace(' ', "%20").as_str()] {
        let v =
            m.fora("lumiar", &k, "GET", &format!("/aberta/pacientes?telefone={t}"), Value::Null, &[]).await;
        assert_eq!((v.0, &v.2["itens"][0]["nome"]), (S::OK, &json!("Nair Coelho")), "{t}: {}", v.2);
    }
    let vizinha = m.chave(1, &TUDO).await;
    assert_eq!(m.fora("aroeira", &vizinha, "GET", &rota, Value::Null, &[]).await.0, S::NOT_FOUND);
    assert_eq!(
        m.fora("aroeira", &vizinha, "PATCH", &rota, json!({ "versao": 2, "nome": "Invasor" }), &[]).await.0,
        S::NOT_FOUND
    );
    assert_eq!(
        m.fora("aroeira", &vizinha, "GET", "/aberta/pacientes?cpf=52998224725", Value::Null, &[]).await.2["itens"],
        json!([])
    );

    // Ler deixa rastro no histórico da pessoa, com o nome da chave, uma vez por dia.
    m.fora("lumiar", &k, "GET", &rota, Value::Null, &[]).await;
    m.fora("lumiar", &k, "GET", &rota, Value::Null, &[]).await;
    let (n, quem): (i64, String) = sqlx::query_as(
        "select count(*), max(detalhe #>> '{chave,nome}') from auditoria where acao = 'leu_pela_ligacao' and alvo_id = $1",
    )
    .bind(id)
    .fetch_one(&m.b.dono)
    .await
    .unwrap();
    assert_eq!((n, quem.as_str()), (1, "Robô do site"));
    // Quem só grava não lê o que já estava lá.
    let so_grava = m.chave(0, &["pacientes.gravar"]).await;
    let r = m
        .fora(
            "lumiar",
            &so_grava,
            "POST",
            "/aberta/pacientes",
            json!({ "id": id, "nome": "Qualquer Um" }),
            &[],
        )
        .await;
    assert_eq!(r.2.as_object().unwrap().keys().collect::<Vec<_>>(), ["id", "versao"]);
}

/// Confere uma resposta contra o que o contrato diz dela. Campo a mais é erro: é por ele que um dado vaza.
fn cabe(v: &Value, s: &Value, onde: &str) {
    let tipos: Vec<&str> = match &s["type"] {
        Value::String(t) => vec![t],
        Value::Array(l) => l.iter().filter_map(Value::as_str).collect(),
        _ => panic!("{onde}: sem tipo em {s}"),
    };
    let e = match v {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "integer",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    };
    assert!(tipos.contains(&e), "{onde}: veio {e}, o contrato diz {tipos:?}");
    if let Some(l) = s["enum"].as_array() {
        assert!(l.contains(v), "{onde}: {v} fora de {l:?}");
    }
    if let Some(o) = v.as_object() {
        for (k, v) in o {
            assert!(s["properties"].get(k).is_some(), "{onde}: `{k}` não está no contrato");
            cabe(v, &s["properties"][k], &format!("{onde}.{k}"));
        }
        for k in s["required"].as_array().into_iter().flatten() {
            assert!(o.contains_key(k.as_str().unwrap()), "{onde}: falta {k}");
        }
    }
    for i in v.as_array().into_iter().flatten() {
        cabe(i, &s["items"], onde);
    }
}

/// O teste que mais importa: uma clínica cheia de segredo, todas as rotas e todos os avisos, e nenhuma palavra sai.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn nada_do_prontuario_sai_por_rota_nem_por_aviso(dono: PgPool) {
    let m = Mesa::nova(dono).await;
    let f = Falso::novo().await;
    let k = m.chave(0, &TUDO).await;
    let eventos: Vec<String> =
        sqlx::query_scalar("select unnest(eventos_que_existem())").fetch_all(&m.b.dono).await.unwrap();
    m.gerencia("POST", "/ligacoes/avisos", json!({ "nome": "Tudo", "endereco": format!("{}/x", f.url), "eventos": eventos, "leva_contato": true, "pin": PIN })).await;

    let a = m.marca(2, 9).await;
    let a = m.anda(&a, "confirmado").await;
    let b = m.marca(2, 11).await;
    m.anda(&b, "cancelado").await;
    let c = &m.b.casas[0];
    let (gente, prof) = (c.pessoas[&Cargo::Gerencia].id, c.profissional);
    let (at, lanc, doc, op) = (novo_id(), novo_id(), novo_id(), novo_id());
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "insert into alergias (clinica_id, id, paciente_id, substancia, reacao, registrada_por) values ('{0}', gen_random_uuid(), '{1}', 'segredo-da-alergia penicilina', 'segredo-da-reacao', '{2}'); \
         insert into pacientes_ficha (clinica_id, paciente_id, observacao) values ('{0}', '{1}', 'segredo-da-observacao'); \
         insert into atendimentos (clinica_id, id, paciente_id, profissional_id, compromisso_id, texto) values ('{0}', '{at}', '{1}', '{prof}', '{3}', 'segredo-da-evolucao cefaleia'); \
         update atendimentos set situacao = 'encerrado', encerrado_em = now(), encerrado_por = '{2}', resumo_hash = '\\x00' where id = '{at}'; \
         insert into lancamentos (clinica_id, id, tipo, situacao, descricao, valor, forma, vence_em, dia, confirmado_em, confirmado_por, paciente_id, compromisso_id, criado_por) \
           values ('{0}', '{lanc}', 'entrada', 'confirmado', 'segredo-do-procedimento biópsia', 25000, 'pix', current_date, current_date, now(), '{2}', '{1}', '{3}', '{2}'); \
         insert into documentos (clinica_id, id, paciente_id, profissional_id, tipo, assina, titulo, base, texto, situacao, emitido_em, emitido_por, resumo_hash, criado_por) \
           values ('{0}', '{doc}', '{1}', '{prof}', 'atestado', 'profissional', 'segredo-do-titulo', 'segredo-do-documento', 'segredo-do-documento', 'emitido', now(), '{2}', '\\x00', '{2}'); \
         insert into opinioes (clinica_id, id, compromisso_id, paciente_id, profissional_id, nota, texto) values ('{0}', '{op}', '{3}', '{1}', '{prof}', 9, 'segredo-da-opiniao melhorei da depressão')",
        c.id, c.paciente, gente, a["id"].as_str().unwrap()
    )))
    .execute(&m.b.dono)
    .await
    .unwrap();

    let api = ligacoes::aberta::openapi();
    let (de, ate) = (hoje(-1), hoje(20));
    let desde = (OffsetDateTime::now_utc() - time::Duration::hours(1))
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap();
    let hora = a["id"].as_str().unwrap().to_owned();
    let nair = c.paciente.to_string();
    let livre = m.as_(5, 10);
    let caio = novo_id();
    let pedidos: Vec<(&str, &str, String, Value)> = vec![
        ("get", "/aberta", String::new(), Value::Null),
        ("get", "/aberta/agenda", format!("?de={de}&ate={ate}"), Value::Null),
        ("get", "/aberta/agenda", format!("?mudou_desde={desde}"), Value::Null),
        ("get", "/aberta/horarios", format!("?tipo_id={}&de={de}&ate={ate}", m.tipo), Value::Null),
        ("get", "/aberta/profissionais", String::new(), Value::Null),
        ("get", "/aberta/tipos", String::new(), Value::Null),
        ("get", "/aberta/pacientes", "?telefone=11900000001".into(), Value::Null),
        ("get", "/aberta/pacientes/{id}", nair.clone(), Value::Null),
        ("patch", "/aberta/pacientes/{id}", nair, json!({ "versao": 1, "email": "nair@x.exemplo" })),
        ("get", "/aberta/pacientes", format!("?mudou_desde={desde}"), Value::Null),
        (
            "post",
            "/aberta/pacientes",
            String::new(),
            json!({ "id": caio, "nome": "Caio Prado", "telefone": "11988880007" }),
        ),
        (
            "post",
            "/aberta/agenda",
            String::new(),
            json!({ "paciente": { "id": caio }, "tipo_id": m.tipo, "profissional_id": prof, "comeca_em": livre }),
        ),
        ("post", "/aberta/agenda/{id}/confirmar", hora.clone(), Value::Null),
        ("post", "/aberta/agenda/{id}/desmarcar", hora, json!({ "motivo": "segredo-do-motivo novo" })),
        (
            "post",
            "/aberta/contatos",
            String::new(),
            json!({ "nome": "Rosa Lima", "telefone": "11977770001", "origem": "Site", "mensagem": "segredo-da-mensagem sinto dor" }),
        ),
        ("get", "/aberta/recebimentos", format!("?de={de}&ate={ate}"), Value::Null),
        ("get", "/aberta/opinioes", format!("?de={de}&ate={ate}"), Value::Null),
    ];
    let mut vistas = std::collections::BTreeSet::new();
    for (metodo, desenho, resto, corpo) in pedidos {
        let rota = if desenho.contains("{id}") {
            desenho.replace("{id}", &resto)
        } else {
            format!("{desenho}{resto}")
        };
        let (st, _, v) = m.fora("lumiar", &k, &metodo.to_uppercase(), &rota, corpo, &[]).await;
        assert!(st.is_success(), "{metodo} {rota}: {st} {v}");
        let t = v.to_string();
        assert!(!t.contains("segredo"), "{rota}: {t}");
        cabe(
            &v,
            &api["paths"][desenho][metodo]["responses"][st.as_str()]["content"]["application/json"]["schema"],
            &rota,
        );
        if let Some(l) = v["itens"].as_array() {
            assert!(!l.is_empty(), "{rota} veio vazia: não prova nada");
        }
        vistas.insert((desenho.to_owned(), metodo.to_owned()));
    }
    for (rota, p) in api["paths"].as_object().unwrap() {
        for metodo in p.as_object().unwrap().keys() {
            assert!(vistas.contains(&(rota.clone(), metodo.clone())), "{metodo} {rota} ficou sem prova");
        }
    }

    for _ in 0..8 {
        m.passa().await;
    }
    let veio = f.tira();
    let mut tipos = std::collections::BTreeSet::new();
    for c in &veio {
        assert!(!c.corpo.contains("segredo") && !c.corpo.contains("atestado"), "{}", c.corpo);
        tipos.insert(c.json()["type"].as_str().unwrap().to_owned());
    }
    for e in [
        "horario.marcado",
        "horario.confirmado",
        "horario.desmarcado",
        "atendimento.encerrado",
        "paciente.criado",
        "pagamento.recebido",
        "contato.criado",
        "opiniao.recebida",
        "documento.emitido",
    ] {
        assert!(tipos.contains(e), "{e} não saiu: {tipos:?}");
    }
    // Nem o registro da tela guarda corpo.
    let registro: String = sqlx::query_scalar("select coalesce(string_agg(to_jsonb(r)::text, ''), '') || (select string_agg(to_jsonb(e)::text, '') from ligacoes_entregas e) from ligacoes_registro r")
        .fetch_one(&m.b.dono)
        .await
        .unwrap();
    assert!(!registro.contains("segredo-d") && !registro.contains("Nair") && !registro.contains("Caio"));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn sessenta_por_minuto_e_o_teto_do_dia(dono: PgPool) {
    let m = Mesa::nova(dono).await;
    // Só a Rede tem a API aberta.
    m.faz("update planos set limites = limites || '{\"chamadas_dia\": 3}' where id = 'rede'").await;
    m.faz("insert into contratos (clinica_id, plano_id, responsavel) select id, 'rede', 'Sofia Lins' from clinicas where slug = 'lumiar'").await;
    let k = m.chave(0, &TUDO).await;
    for restam in ["2", "1", "0"] {
        let r = m.fora("lumiar", &k, "GET", "/aberta/tipos", Value::Null, &[]).await;
        assert_eq!((r.0, r.1["x-restam-hoje"].to_str().unwrap()), (S::OK, restam));
    }
    let r = m.fora("lumiar", &k, "GET", "/aberta/tipos", Value::Null, &[]).await;
    assert_eq!((r.0, &r.2["erro"]["codigo"]), (S::TOO_MANY_REQUESTS, &json!("teto_do_dia")));
    let espera: i64 = r.1["retry-after"].to_str().unwrap().parse().unwrap();
    assert!((1..=86_400).contains(&espera), "{espera}");

    let k = m.chave(1, &TUDO).await;
    let mut barrou = None;
    for n in 1..=125 {
        let r = m.fora("aroeira", &k, "GET", "/aberta", Value::Null, &[]).await;
        if r.0 == S::TOO_MANY_REQUESTS {
            assert_eq!(r.2["erro"]["codigo"], "muitas_por_minuto");
            assert!(r.1.contains_key("retry-after"));
            barrou = Some(n);
            break;
        }
    }
    // O minuto pode virar no meio: nunca antes de 61, e nunca passa de dois minutos cheios.
    assert!(barrou.is_some_and(|n| n >= 61), "{barrou:?}");
}
