//! A ficha ligada ao convênio, o extrato dele e os números.

use apoio::igual;
use nucleo::{
    Cargo::{Enfermagem, Financeiro, Gerencia, Profissional, Recepcao},
    novo_id,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::Duration;
use uuid::Uuid;

use crate::comum::{Palco, com, e, palco};

async fn paciente(p: &Palco, casa: usize, nome: &str, convenio: Option<&str>) -> Uuid {
    let id = novo_id();
    sqlx::query("insert into pacientes (clinica_id, id, nome, convenio) values ($1, $2, $3, $4)")
        .bind(p.b.casas[casa].id)
        .bind(id)
        .bind(nome)
        .bind(convenio)
        .execute(&p.b.dono)
        .await
        .unwrap();
    id
}
async fn quem_paga(p: &Palco, id: Uuid) -> (Option<String>, Option<Uuid>) {
    sqlx::query_as("select convenio, convenio_id from pacientes where id = $1")
        .bind(id)
        .fetch_one(&p.b.dono)
        .await
        .unwrap()
}
async fn convenio(p: &Palco, casa: usize, nome: &str, tambem: &[&str], ativo: bool) -> Uuid {
    let id = novo_id();
    sqlx::query("insert into convenios (clinica_id, id, nome, tambem, ativo) values ($1, $2, $3, $4, $5)")
        .bind(p.b.casas[casa].id)
        .bind(id)
        .bind(nome)
        .bind(tambem)
        .bind(ativo)
        .execute(&p.b.dono)
        .await
        .unwrap();
    id
}
/// Uma visita de tantos dias atrás, já com a situação em que terminou.
async fn visita(p: &Palco, quem: Uuid, tipo: Uuid, dias: i32, situacao: &str) -> Uuid {
    let (id, c) = (novo_id(), &p.b.casas[0]);
    let r = "insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, situacao, encaixe, criado_por) \
         select $1, $2, $3, $4, $5, d, d + interval '30 minutes', 'atendimento', true, $7 \
         from (select ((now() at time zone 'America/Sao_Paulo')::date - $6 + time '10:00') at time zone 'America/Sao_Paulo' as d) x";
    sqlx::query(r)
        .bind(c.id)
        .bind(id)
        .bind(quem)
        .bind(c.profissional)
        .bind(tipo)
        .bind(dias)
        .bind(c.pessoas[&Recepcao].id)
        .execute(&p.b.dono)
        .await
        .unwrap();
    sqlx::query("update compromissos set situacao = $2 where id = $1")
        .bind(id)
        .bind(situacao)
        .execute(&p.b.dono)
        .await
        .unwrap();
    id
}
async fn tipo(p: &Palco) -> Uuid {
    let id = novo_id();
    sqlx::query("insert into tipos_atendimento (clinica_id, id, nome, duracao_min, preco) values ($1, $2, 'Consulta', 30, 35000)")
        .bind(p.b.casas[0].id)
        .bind(id)
        .execute(&p.b.dono)
        .await
        .unwrap();
    id
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_nome_que_casa_liga_sozinho_e_segue_o_convenio(dono: PgPool) {
    let p = palco(dono).await;
    // "Cedro" sozinho também é de outro convênio, mais novo e com nome igual: o nome igual ganha do apelido.
    let vida = convenio(&p, 0, "Cedro Vida", &["Cedro", "Cedro V."], true).await;
    let so = convenio(&p, 0, "Cedro", &[], true).await;
    let velho = convenio(&p, 0, "Plano Orvalho", &[], false).await;
    convenio(&p, 1, "Nevoeiro", &[], true).await;
    for (escrito, nome, qual) in [
        (Some("convênio cedro saude"), Some("Cedro Saúde"), Some(p.cedro)),
        (Some("Cedro"), Some("Cedro"), Some(so)),
        (Some("cedro v."), Some("Cedro Vida"), Some(vida)),
        // Fora de uso, de outra clínica ou desconhecido: o texto fica, para alguém dizer qual é.
        (Some("Plano Orvalho"), Some("Plano Orvalho"), None),
        (Some("Nevoeiro"), Some("Nevoeiro"), None),
        (Some(" particular "), None, None),
        (None, None, None),
    ] {
        let id = paciente(&p, 0, "Ana Souza", escrito).await;
        assert_eq!(quem_paga(&p, id).await, (nome.map(Into::into), qual), "{escrito:?}");
    }
    // A chave não aceita o convênio da vizinha, nem por fora da rota.
    let alheio: Uuid = sqlx::query_scalar("select id from convenios where nome = 'Nevoeiro'")
        .fetch_one(&p.b.dono)
        .await
        .unwrap();
    let ana = paciente(&p, 0, "Ana Lima", None).await;
    let troca = sqlx::query("update pacientes set convenio_id = $2 where id = $1").bind(ana).bind(alheio);
    assert!(troca.execute(&p.b.dono).await.is_err());

    // Trocou o nome do convênio: as fichas acompanham, a versão delas não muda, e a volta traz o nome de antes.
    let bia = paciente(&p, 0, "Bia Lima", Some("Cedro Saúde")).await;
    sqlx::query("update pacientes set convenio_id = $2 where id = $1")
        .bind(ana)
        .bind(velho)
        .execute(&p.b.dono)
        .await
        .unwrap();
    let r = format!("/convenios/{}", p.cedro);
    p.b.vai_e_volta(Gerencia, "PUT", &r, json!({ "versao": 1, "nome": "Cedro Mais" })).await;
    let v = p.conta("select max(versao)::bigint from convenios").await;
    p.certo(Gerencia, "PUT", &r, json!({ "versao": v, "nome": "Cedro Mais" })).await;
    assert_eq!(quem_paga(&p, bia).await, (Some("Cedro Mais".into()), Some(p.cedro)));
    assert_eq!(p.conta("select max(versao)::bigint from pacientes").await, 1);
    // Também a ficha de um convênio fora de uso, que não perde o vínculo por isso.
    p.certo(
        Gerencia,
        "PUT",
        &format!("/convenios/{velho}"),
        json!({ "versao": 1, "nome": "Orvalho Antigo", "ativo": false }),
    )
    .await;
    assert_eq!(quem_paga(&p, ana).await, (Some("Orvalho Antigo".into()), Some(velho)));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_visita_segue_o_vinculo_e_nao_o_nome_parecido(dono: PgPool) {
    let p = palco(dono).await;
    let tipo = tipo(&p).await;
    // Pelo nome, "Convênio Cedro Saúde" e "Cedro Saúde" são o mesmo: só o vínculo separa.
    let outro = convenio(&p, 0, "Convênio Cedro Saúde", &[], true).await;
    let ana = paciente(&p, 0, "Ana Souza", Some("Convênio Cedro Saúde")).await;
    assert_eq!(quem_paga(&p, ana).await.1, Some(outro));
    let conta = async |visita: Uuid| -> Option<Uuid> {
        sqlx::query_scalar(
            "select convenio_id from producao where compromisso_id = $1 and situacao <> 'cancelado'",
        )
        .bind(visita)
        .fetch_optional(&p.b.dono)
        .await
        .unwrap()
        .flatten()
    };
    assert_eq!(conta(visita(&p, ana, tipo, 0, "finalizado").await).await, Some(outro));
    sqlx::query("update pacientes set convenio_id = $2 where id = $1")
        .bind(ana)
        .bind(p.cedro)
        .execute(&p.b.dono)
        .await
        .unwrap();
    assert_eq!(conta(visita(&p, ana, tipo, 1, "finalizado").await).await, Some(p.cedro));
    let q = format!("/convenios/aviso?paciente_id={ana}&tipo_id={tipo}&dia={}", p.hoje);
    assert_eq!(p.certo(Recepcao, "GET", &q, Value::Null).await["convenio_id"], json!(p.cedro));
    // Saiu de uso: a visita não vira conta sozinha, e aparece para alguém dizer quem paga.
    p.sql("update convenios set ativo = false").await;
    assert_eq!(conta(visita(&p, ana, tipo, 2, "finalizado").await).await, None);
    let c = p.certo(Gerencia, "GET", "/convenios/caminho", Value::Null).await;
    assert_eq!(
        (&c["soltas"][0]["texto"], &c["soltas"][0]["convenio_id"]),
        (&json!("Cedro Saúde"), &Value::Null)
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_seletor_so_tem_o_nome_dos_que_estao_em_uso(dono: PgPool) {
    let p = palco(dono).await;
    convenio(&p, 0, "Orvalho", &[], false).await;
    let lavanda = convenio(&p, 0, "Lavanda", &[], true).await;
    // Sem agenda e sem cadastro, não há o que escolher.
    sqlx::query("update usuarios set permissoes_menos = (1 << 0) | (1 << 4) where id = $1")
        .bind(p.b.casas[0].pessoas[&Enfermagem].id)
        .execute(&p.b.dono)
        .await
        .unwrap();
    p.barrados(&[Enfermagem], "GET", "/convenios/opcoes", Value::Null).await;
    let certa = json!([{ "id": p.cedro, "nome": "Cedro Saúde" }, { "id": lavanda, "nome": "Lavanda" }]);
    for quem in [Recepcao, Profissional, Financeiro, Gerencia] {
        assert_eq!(p.certo(quem, "GET", "/convenios/opcoes", Value::Null).await["itens"], certa);
    }
    assert_eq!(p.b.pede(1, Gerencia, "GET", "/convenios/opcoes", None).await.1["itens"], json!([]));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn os_nomes_soltos_se_ligam_de_uma_vez(dono: PgPool) {
    let p = palco(dono).await;
    let mut ids = vec![];
    for (nome, escrito) in [
        ("Ana Souza", "Plano Aurora"),
        ("Bia Lima", "Plano Aurora"),
        ("Caio Reis", "aurora"),
        ("Davi Melo", "Bruma"),
    ] {
        ids.push(paciente(&p, 0, nome, Some(escrito)).await);
    }
    paciente(&p, 1, "Vizinha Reis", Some("Plano Aurora")).await;
    let soltos = async || p.certo(Gerencia, "GET", "/convenios/a-vincular", Value::Null).await;
    assert_eq!(
        soltos().await,
        json!({ "fichas": 4, "itens": [{ "texto": "Plano Aurora", "fichas": 3, "sugestao": null }, { "texto": "Bruma", "fichas": 1, "sugestao": null }] })
    );
    // Cadastrou o convênio depois: a lista já diz qual é, e quem confirma é gente.
    let bruma = convenio(&p, 0, "Bruma Saúde", &["Bruma"], true).await;
    assert_eq!(soltos().await["itens"][1]["sugestao"], json!({ "id": bruma, "nome": "Bruma Saúde" }));

    let corpo = json!({ "texto": "Plano Aurora", "convenio_id": p.cedro });
    p.barrados(
        &[Recepcao, Financeiro, Profissional, Enfermagem],
        "GET",
        "/convenios/a-vincular",
        Value::Null,
    )
    .await;
    p.barrados(
        &[Recepcao, Financeiro, Profissional, Enfermagem],
        "POST",
        "/convenios/vincular",
        corpo.clone(),
    )
    .await;
    p.vizinho("POST", "/convenios/vincular", corpo.clone()).await;
    p.vizinho("POST", "/convenios/vincular", json!({ "texto": "Bruma", "convenio_id": null })).await;
    let velho = convenio(&p, 0, "Orvalho", &[], false).await;
    for (c, certo) in [
        (json!({ "texto": "Bruma" }), e(422, "falta_escolher")),
        (json!({ "texto": "  ", "convenio_id": null }), e(422, "falta_escolher")),
        (json!({ "texto": "Bruma", "convenio_id": velho }), e(422, "convenio_desativado")),
        (json!({ "texto": "Bruma", "convenio_id": novo_id() }), e(404, "nao_encontrado")),
        (json!({ "texto": "Ninguém escreveu", "convenio_id": p.cedro }), e(404, "nao_encontrado")),
    ] {
        assert_eq!(p.erro(Gerencia, "POST", "/convenios/vincular", c.clone()).await, certo, "{c}");
    }

    // A frase da ficha é da agenda, dona do paciente. Aqui se confere que tudo volta, e o nome aprendido também.
    let antes = p.b.foto(0).await;
    let r = p.certo(Gerencia, "POST", "/convenios/vincular", corpo.clone()).await;
    assert_eq!(r, json!({ "quantas": 3, "faltam": 0 }));
    for id in &ids[..3] {
        assert_eq!(quem_paga(&p, *id).await, (Some("Cedro Saúde".into()), Some(p.cedro)));
    }
    let outra = paciente(&p, 0, "Elis Nunes", Some("Aurora")).await;
    assert_eq!(quem_paga(&p, outra).await.1, Some(p.cedro), "o nome ficou aprendido");
    assert_eq!(
        p.conta("select count(*) from pacientes where convenio = 'Plano Aurora'").await,
        1,
        "a da vizinha não muda"
    );
    sqlx::query("delete from pacientes where id = $1").bind(outra).execute(&p.b.dono).await.unwrap();
    let passo = p.b.passo(0).await;
    // Renomear depois não segura a volta: o nome na ficha vem do convênio.
    p.sql("update convenios set nome = 'Cedro Mais' where nome = 'Cedro Saúde'").await;
    let (st, r) = p.b.volta(0, Gerencia, passo, "desfazer").await;
    assert!(st.is_success(), "{r}");
    p.sql("update convenios set nome = 'Cedro Saúde' where nome = 'Cedro Mais'").await;
    igual(&p.b.foto(0).await, &antes, "desfazer vincular");

    let r = p
        .certo(Gerencia, "POST", "/convenios/vincular", json!({ "texto": "bruma", "convenio_id": null }))
        .await;
    assert_eq!(r["quantas"], 1);
    assert_eq!(quem_paga(&p, ids[3]).await, (None, None));
    let passo = p.b.passo(0).await;
    assert!(p.b.volta(0, Gerencia, passo, "desfazer").await.0.is_success());
    igual(&p.b.foto(0).await, &antes, "desfazer particular");
    assert_eq!(
        p.conta("select count(*) from auditoria where detalhe::text ilike '%aurora%' or detalhe::text ilike '%bruma%'").await,
        0,
        "o que se escreveu na ficha não vai para o histórico"
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn responder_a_visita_solta_tambem_liga_as_fichas(dono: PgPool) {
    let p = palco(dono).await;
    let tipo = tipo(&p).await;
    let ana = paciente(&p, 0, "Ana Souza", Some("Plano Aurora")).await;
    let bia = paciente(&p, 0, "Bia Lima", Some("Aurora")).await;
    visita(&p, ana, tipo, 1, "finalizado").await;
    let corpo = json!({ "texto": "Plano Aurora", "tipo_id": tipo, "convenio_id": p.cedro, "procedimento_id": p.consulta });
    p.b.vai_e_volta(Gerencia, "POST", "/convenios/cobrar", corpo.clone()).await;
    assert_eq!(quem_paga(&p, ana).await, (Some("Plano Aurora".into()), None));
    assert_eq!(p.certo(Gerencia, "POST", "/convenios/cobrar", corpo).await["quantos"], 1);
    for id in [ana, bia] {
        assert_eq!(quem_paga(&p, id).await.1, Some(p.cedro));
    }
    assert_eq!(p.certo(Gerencia, "GET", "/convenios/a-vincular", Value::Null).await["fichas"], 0);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_extrato_e_os_numeros_contam_a_mesma_historia(dono: PgPool) {
    let p = palco(dono).await;
    let tipo = tipo(&p).await;
    let ana = paciente(&p, 0, "Ana Souza", Some("Cedro Saúde")).await;
    let bia = paciente(&p, 0, "Bia Lima", Some("Cedro Saúde")).await;
    let so = paciente(&p, 0, "Caio Reis", None).await;
    let mut contas = vec![];
    for (quem, dias) in [(ana, 9), (bia, 8), (ana, 7), (bia, 6), (ana, 5)] {
        let v = visita(&p, quem, tipo, dias, "finalizado").await;
        let id: Uuid = sqlx::query_scalar("select id from producao where compromisso_id = $1")
            .bind(v)
            .fetch_one(&p.b.dono)
            .await
            .unwrap();
        contas.push(id);
    }
    // Faltou, pagou do bolso e o retorno que não se cobra.
    visita(&p, ana, tipo, 4, "faltou").await;
    visita(&p, so, tipo, 4, "finalizado").await;
    // Quem é do convênio e pagou do bolso só desta vez não conta para ele, nem fica perguntando quem paga.
    let desta_vez = visita(&p, ana, tipo, 2, "faltou").await;
    sqlx::query("update compromissos set particular = true where id = $1")
        .bind(desta_vez)
        .execute(&p.b.dono)
        .await
        .unwrap();
    let retorno = novo_id();
    sqlx::query("insert into tipos_atendimento (clinica_id, id, nome, duracao_min, fora_do_convenio) values ($1, $2, 'Retorno', 15, true)")
        .bind(p.b.casas[0].id).bind(retorno).execute(&p.b.dono).await.unwrap();
    visita(&p, ana, retorno, 3, "finalizado").await;

    let dia = |n: i64| (p.hoje - Duration::days(n)).to_string();
    let r = |fim: &str| format!("/convenios/{}{fim}", p.cedro);
    p.certo(
        Financeiro,
        "POST",
        &r("/enviar"),
        json!({ "producao": &contas[..4], "protocolo": "P-1", "enviada_em": dia(4) }),
    )
    .await;
    // A primeira veio inteira, a segunda curta e a terceira negada. A quarta espera, e a quinta nem foi.
    p.certo(
        Financeiro, "POST", &r("/receber"),
        json!({ "dia": dia(1), "linhas": [{ "id": contas[0], "pago": 40_000 }, { "id": contas[1], "pago": 30_000 }] }),
    ).await;
    p.certo(Financeiro, "POST", &r("/negar"), json!({ "producao": [contas[2]], "motivo": "papel" })).await;

    let q = format!("?de={}&ate={}", dia(20), dia(0));
    for f in ["/extrato", "/numeros"] {
        let f = r(&format!("{f}{q}"));
        p.barrados(&[Recepcao, Profissional, Enfermagem], "GET", &f, Value::Null).await;
        p.vizinho("GET", &f, Value::Null).await;
        assert_eq!(
            p.erro(Financeiro, "GET", &f.replace(&dia(20), "2020-01-01"), Value::Null).await,
            e(422, "periodo_invalido")
        );
        assert_eq!(p.erro(Financeiro, "GET", &f.replace(&dia(20), "2090-01-01"), Value::Null).await.0, 422);
        // Sem período, é o mês de agora.
        p.certo(Financeiro, "GET", f.split('?').next().unwrap(), Value::Null).await;
    }
    let l = p.certo(Financeiro, "GET", &r(&format!("/extrato{q}")), Value::Null).await;
    let resumo: Vec<Value> = l["itens"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| json!([x["id"], x["situacao"], x["valor"], x["recebido"], x["negado"]]))
        .collect();
    assert_eq!(
        json!(resumo),
        json!([
            [contas[4], "feito", 40_000, 0, 0],
            [contas[3], "enviado", 40_000, 0, 0],
            [contas[2], "negado", 40_000, 0, 40_000],
            [contas[1], "pago", 40_000, 30_000, 10_000],
            [contas[0], "pago", 40_000, 40_000, 0],
        ])
    );
    // Em páginas ou de uma vez, as mesmas linhas na mesma ordem. Pedido torto não estoura.
    let mut em_partes = vec![];
    let mut cursor = String::new();
    loop {
        let v = p.certo(Financeiro, "GET", &r(&format!("/extrato{q}&limite=2{cursor}")), Value::Null).await;
        em_partes.extend(v["itens"].as_array().unwrap().clone());
        let Some(c) = v["cursor"].as_str() else { break };
        cursor = format!("&cursor={c}");
    }
    assert_eq!(json!(em_partes), l["itens"]);
    for (limite, vem) in [(0, 1), (3, 3), (3_000, 5), (65_535, 5)] {
        let v = p.certo(Financeiro, "GET", &r(&format!("/extrato{q}&limite={limite}")), Value::Null).await;
        assert_eq!(v["itens"].as_array().unwrap().len(), vem, "limite {limite}");
    }
    let u = &l["itens"][4];
    assert_eq!(
        (&u["paciente"], &u["servico"], &u["protocolo"], &u["enviada_em"], &u["recebido_em"], &u["dia"]),
        (
            &json!({ "id": ana, "nome": "Ana Souza" }),
            &json!("Consulta"),
            &json!("P-1"),
            &json!(dia(4)),
            &json!(dia(1)),
            &json!(dia(9))
        )
    );
    // Página por página, sem repetir nem pular. O cursor é a última linha vista.
    let depois =
        p.certo(Financeiro, "GET", &r(&format!("/extrato{q}&cursor={}", contas[2])), Value::Null).await;
    assert_eq!(
        depois["itens"].as_array().unwrap().iter().map(|x| x["id"].clone()).collect::<Vec<_>>(),
        [json!(contas[1]), json!(contas[0])]
    );

    let n = p.certo(Gerencia, "GET", &r(&format!("/numeros{q}")), Value::Null).await;
    let certo = json!({ "de": dia(20), "ate": dia(0), "consultas": 6, "pacientes": 2, "faltas": 1, "atendimentos": 5, "faturado": 200_000,
        "recebido": 70_000, "em_aberto": 80_000, "negado": 50_000, "ticket_medio": 40_000, "dias_ate_pagar": 3, "dias_do_atendimento": 8, "fichas": 2 });
    assert_eq!(n, certo);
    // O que voltou deixa de ser negado, também quando volta só um pedaço.
    let g = p.certo(Gerencia, "GET", "/glosas", Value::Null).await;
    for (motivo, volta) in [("papel", 25_000), ("pagou_menos", 10_000)] {
        let g = g["itens"].as_array().unwrap().iter().find(|g| g["motivo"] == motivo).unwrap();
        p.certo(
            Gerencia,
            "PATCH",
            &format!("/glosas/{}", g["id"].as_str().unwrap()),
            json!({ "versao": g["versao"], "acao": "recuperar", "valor": volta }),
        )
        .await;
    }
    let n = p.certo(Gerencia, "GET", &r(&format!("/numeros{q}")), Value::Null).await;
    assert_eq!(
        (&n["recebido"], &n["negado"], &n["em_aberto"]),
        (&json!(105_000), &json!(15_000), &json!(80_000))
    );

    // Mudou o convênio da ficha: o que foi feito continua de quem pagou. Convênio sem nada tem números zerados.
    let vazio = convenio(&p, 0, "Lavanda", &[], true).await;
    sqlx::query("update pacientes set convenio_id = $2 where id = $1")
        .bind(bia)
        .bind(vazio)
        .execute(&p.b.dono)
        .await
        .unwrap();
    let n = p.certo(Gerencia, "GET", &r(&format!("/numeros{q}")), Value::Null).await;
    assert_eq!((&n["consultas"], &n["pacientes"], &n["fichas"]), (&json!(6), &json!(2), &json!(1)));
    let n = p.certo(Gerencia, "GET", &format!("/convenios/{vazio}/numeros{q}"), Value::Null).await;
    assert_eq!(
        com(n, json!({ "de": null, "ate": null })),
        json!({ "de": null, "ate": null, "consultas": 0, "pacientes": 0, "faltas": 0, "atendimentos": 0,
        "faturado": 0, "recebido": 0, "em_aberto": 0, "negado": 0, "ticket_medio": null, "dias_ate_pagar": null, "dias_do_atendimento": null, "fichas": 1 })
    );
}

/// Tem convênio e desta vez paga do bolso: o convênio não deve nada, e ninguém é lembrado de cobrar dele.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn particular_desta_vez_nao_fica_solta_nem_pede_carteirinha(dono: PgPool) {
    let p = palco(dono).await;
    let quem = paciente(&p, 0, "Ana Souza", Some("Cedro Saúde")).await;
    let v = visita(&p, quem, tipo(&p).await, 2, "finalizado").await;
    let soltas = async || {
        p.certo(Gerencia, "GET", "/convenios/caminho", Value::Null).await["soltas"].as_array().unwrap().len()
    };
    let aviso = format!("/convenios/aviso?compromisso_id={v}");
    sqlx::query("update producao set situacao = 'cancelado' where compromisso_id = $1")
        .bind(v)
        .execute(&p.b.dono)
        .await
        .unwrap();
    assert_eq!(soltas().await, 1);
    assert_eq!(p.certo(Recepcao, "GET", &aviso, Value::Null).await["convenio"], "Cedro Saúde");
    sqlx::query("update compromissos set particular = true where id = $1")
        .bind(v)
        .execute(&p.b.dono)
        .await
        .unwrap();
    assert_eq!(soltas().await, 0);
    assert_eq!(p.certo(Recepcao, "GET", &aviso, Value::Null).await, Value::Null);
}
