#![allow(clippy::unwrap_used)]
mod comum;

use axum::http::StatusCode;
use comum::{Palco, codigo, com, palco};
use nucleo::{Cargo, novo_id};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

async fn cria(p: &Palco, corpo: Value) -> (StatusCode, Value) {
    p.b.pede(0, Cargo::Recepcao, "POST", "/pacientes", Some(corpo)).await
}

async fn acha(p: &Palco, casa: usize, busca: &str) -> Vec<String> {
    let rota = format!("/pacientes?busca={}", busca.replace(' ', "%20"));
    let (st, l) = p.b.pede(casa, Cargo::Recepcao, "GET", &rota, None).await;
    assert_eq!(st, StatusCode::OK, "{l}");
    l["itens"].as_array().unwrap().iter().map(|i| i["nome"].as_str().unwrap().to_owned()).collect()
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn ficha_nasce_muda_e_mostra_o_proximo_horario(dono: PgPool) {
    let p = palco(dono).await;
    let nova = json!({ "id": novo_id(), "nome": "  Raul   Pimenta ", "cpf": "529.982.247-25", "nascimento": "1985-08-02",
        "telefone": "(11) 90000-0001", "email": "Raul@Exemplo.com" });
    let (st, r) = cria(&p, nova.clone()).await;
    assert_eq!(st, StatusCode::CREATED, "{r}");
    assert_eq!(
        (&r["nome"], &r["cpf"], &r["email"]),
        (&json!("Raul Pimenta"), &json!("52998224725"), &json!("raul@exemplo.com"))
    );
    assert_eq!(
        (&r["nascimento"], &r["versao"], &r["proximo"]),
        (&json!("1985-08-02"), &json!(1), &Value::Null)
    );
    assert_eq!(cria(&p, nova.clone()).await, (StatusCode::CREATED, r.clone()), "repetir devolve o mesmo");
    assert_eq!(codigo(&cria(&p, com(nova.clone(), json!({ "id": novo_id() }))).await), "cpf_repetido");

    let rota = format!("/pacientes/{}", r["id"].as_str().unwrap());
    let marca = com(p.pedido("2036-12-22T13:00:00Z"), json!({ "paciente_id": r["id"] }));
    let c = p.marca(marca).await.1;
    let muda = async |m: Value| p.b.pede(0, Cargo::Recepcao, "PATCH", &rota, Some(m)).await;
    let (st, m) = muda(json!({ "versao": 1, "telefone": null, "convenio": "Convênio Exemplo", "convenio_validade": "2027-01-31" })).await;
    assert_eq!(st, StatusCode::OK, "{m}");
    assert_eq!((&m["telefone"], &m["cpf"], &m["versao"]), (&Value::Null, &r["cpf"], &json!(2)));
    assert_eq!(m["proximo"]["id"], c["id"]);
    assert_eq!(p.b.pede(0, Cargo::Financeiro, "GET", &rota, None).await.1, m);
    let velha = muda(json!({ "versao": 1, "nome": "Outro Nome" })).await;
    assert_eq!((velha.0, codigo(&velha)), (StatusCode::CONFLICT, "versao_antiga"));
    // O histórico diz quais campos mudaram, nunca o valor.
    let d: Value =
        sqlx::query_scalar("select detalhe from auditoria where alvo = 'paciente' and acao = 'mudou'")
            .fetch_one(&p.b.dono)
            .await
            .unwrap();
    assert_eq!(d["campos"], json!(["convenio", "convenio_validade", "telefone"]));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn campo_errado_tem_recado_claro(dono: PgPool) {
    let p = palco(dono).await;
    for (campo, certo) in [
        (json!({ "nome": "A" }), "nome_invalido"),
        (json!({}), "nome_invalido"),
        (json!({ "nome": "Ana Lima", "cpf": "52998224724" }), "cpf_invalido"),
        (json!({ "nome": "Ana Lima", "cpf": "5299822472é" }), "cpf_invalido"),
        (json!({ "nome": "Ana Lima", "email": "ana" }), "email_invalido"),
        (json!({ "nome": "Ana Lima", "nascimento": "2999-01-01" }), "nascimento_invalido"),
        (json!({ "nome": "Ana Lima", "nascimento": "31/12/1980" }), "pedido_invalido"),
        (json!({ "nome": "Ana Lima", "convenio": "x".repeat(81) }), "texto_longo"),
    ] {
        let r = cria(&p, campo.clone()).await;
        assert_eq!((r.0, codigo(&r)), (StatusCode::UNPROCESSABLE_ENTITY, certo), "{campo}");
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn busca_por_comeco_de_palavra_telefone_e_cpf(dono: PgPool) {
    let p = palco(dono).await;
    for (nome, social, tel, cpf) in [
        ("Maria Marta Souza", None, Some("(11) 98888-1234"), None),
        ("Ângela Moura", None, Some("+55 21 97777-5678"), None),
        ("José da Silva", Some("Márcia Silva"), None, None),
        ("Ana Maria Ávila", None, None, Some("52998224725")),
    ] {
        let r = cria(&p, json!({ "nome": nome, "nome_social": social, "telefone": tel, "cpf": cpf })).await;
        assert_eq!(r.0, StatusCode::CREATED, "{}", r.1);
    }
    assert_eq!(
        acha(&p, 0, "").await,
        ["Ana Maria Ávila", "Ângela Moura", "José da Silva", "Maria Marta Souza", "Nair Coelho"]
    );
    assert_eq!(
        acha(&p, 0, "mar").await,
        ["José da Silva", "Ana Maria Ávila", "Maria Marta Souza"],
        "uma vez cada"
    );
    assert_eq!(acha(&p, 0, "MARIA").await, ["Ana Maria Ávila", "Maria Marta Souza"]);
    assert_eq!(acha(&p, 0, "mar sil").await, ["José da Silva"]);
    assert_eq!(acha(&p, 0, "maria zzz").await, [""; 0]);
    assert_eq!(acha(&p, 0, "avila ana").await, ["Ana Maria Ávila"]);
    assert_eq!(acha(&p, 0, "arta").await, [""; 0], "meio de palavra não conta");
    assert_eq!(acha(&p, 0, "%25").await, [""; 0]);
    for numero in ["11988881234", "988881234", "(11) 9888", "1234"] {
        assert_eq!(acha(&p, 0, numero).await, ["Maria Marta Souza"], "{numero}");
    }
    assert_eq!(acha(&p, 0, "21977775678").await, ["Ângela Moura"]);
    assert_eq!(acha(&p, 0, "529.982.247-25").await, ["Ana Maria Ávila"]);
    let l = p.b.pede(0, Cargo::Recepcao, "GET", "/pacientes?busca=avila", None).await.1;
    assert!(
        l["itens"][0].get("cpf").is_none() && l["itens"][0].get("email").is_none(),
        "CPF não sai em lista"
    );
    // Mudou o nome, o telefone sai junto da busca velha.
    let id = l["itens"][0]["id"].as_str().unwrap();
    p.b.pede(
        0,
        Cargo::Recepcao,
        "PATCH",
        &format!("/pacientes/{id}"),
        Some(json!({ "versao": 1, "nome": "Beatriz Lima", "cpf": null })),
    )
    .await;
    assert!(acha(&p, 0, "avila").await.is_empty() && acha(&p, 0, "52998224725").await.is_empty());
    assert_eq!(acha(&p, 0, "bea li").await, ["Beatriz Lima"]);
    assert_eq!(acha(&p, 1, "").await, ["Nair Coelho"], "a clínica do lado só vê a dela");
}

/// No balcão se ouve "Zaneti" e se escreve Zanetti. Pela data de nascimento também se acha, como a pessoa diz.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn busca_com_letra_dobrada_e_data_de_nascimento(dono: PgPool) {
    let p = palco(dono).await;
    for (nome, nasceu, tel) in [
        ("Júlia Zanetti", "1970-05-10", None),
        ("Carlos Matos", "1988-11-02", None),
        ("Carla Mattos", "2001-05-10", Some("(11) 91002-1988")),
        ("Anna Prado", "1970-05-10", None),
    ] {
        let r = cria(&p, json!({ "nome": nome, "nascimento": nasceu, "telefone": tel })).await;
        assert_eq!(r.0, StatusCode::CREATED, "{}", r.1);
    }
    for b in ["zaneti", "Zanetti", "zanet", "zannetti", "julia zaneti", "ZANÉTI"] {
        assert_eq!(acha(&p, 0, b).await, ["Júlia Zanetti"], "{b}");
    }
    assert_eq!(acha(&p, 0, "matos").await, ["Carla Mattos", "Carlos Matos"]);
    assert_eq!(
        acha(&p, 0, "mattos").await,
        ["Carla Mattos", "Carlos Matos"],
        "o que bate letra por letra vem antes"
    );
    assert_eq!(acha(&p, 0, "ana prado").await, ["Anna Prado"]);
    for b in ["10/05/1970", "10/5/1970", "10/05/70", "10-05-1970", "10.05.1970", "10051970"] {
        assert_eq!(acha(&p, 0, b).await, ["Anna Prado", "Júlia Zanetti"], "{b}");
    }
    assert_eq!(acha(&p, 0, "10/05/01").await, ["Carla Mattos"]);
    assert_eq!(acha(&p, 0, "1988").await, ["Carla Mattos"], "quatro números continuam sendo telefone");
    for nada in ["31/02/1970", "10/05/2999", "10/05", "11/05/1970"] {
        assert_eq!(acha(&p, 0, nada).await, [""; 0], "{nada}");
    }
    assert_eq!(acha(&p, 1, "zaneti").await, [""; 0], "a vizinha não acha");
    assert_eq!(acha(&p, 1, "10/05/1970").await, [""; 0], "nem pela data");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn busca_perdoa_uma_letra_e_o_tratamento(dono: PgPool) {
    let p = palco(dono).await;
    for nome in [
        "Olga Coelho",
        "Caio Bandeira",
        "Bruno Lessa",
        "Bruna Lemos",
        "Donato Lessa",
        "Joana Coelho",
        "Rui Seabra",
    ] {
        assert_eq!(cria(&p, json!({ "nome": nome })).await.0, StatusCode::CREATED);
    }
    for (b, quem) in [
        ("olga coelo", vec!["Olga Coelho"]),
        ("coelo", vec!["Joana Coelho", "Nair Coelho", "Olga Coelho"]),
        ("bandera", vec!["Caio Bandeira"]),
        ("caio bandera", vec!["Caio Bandeira"]),
        ("Ogla Coelho", vec!["Olga Coelho"]),
        ("lesa", vec!["Bruno Lessa", "Donato Lessa"]),
        ("seu Bruno", vec!["Bruno Lessa"]),
        ("dona olga", vec!["Olga Coelho"]),
        ("Dra. Bruna", vec!["Bruna Lemos"]),
        ("dona", vec!["Donato Lessa"]),
        ("dona olga coelo", vec!["Olga Coelho"]),
    ] {
        assert_eq!(acha(&p, 0, b).await, quem, "{b}");
    }
    // Quem se escreve assim vem sozinho, sem os parecidos. Duas palavras erradas, ou nome curto trocado, já é outra pessoa.
    for (b, quem) in [
        ("bruno", vec!["Bruno Lessa"]),
        ("alga coelo", vec![]),
        ("cato", vec![]),
        ("rua", vec![]),
        ("carlos coelho", vec![]),
    ] {
        assert_eq!(acha(&p, 0, b).await, quem, "{b}");
    }
    assert_eq!(acha(&p, 1, "olga coelo").await, [""; 0], "a vizinha não acha");
    sqlx::query("insert into pacientes (clinica_id, id, nome) select $1, gen_random_uuid(), 'Zuleica Figueira ' || i from generate_series(1, 40) i")
        .bind(p.b.casas[0].id).execute(&p.b.dono).await.unwrap();
    assert_eq!(acha(&p, 0, "zuleika figueira").await.len(), 8, "palpite não enche a tela");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn paginas_nao_repetem_nem_pulam(dono: PgPool) {
    let p = palco(dono).await;
    sqlx::query("insert into pacientes (clinica_id, id, nome) select $1, gen_random_uuid(), 'Maria Marta ' || chr(65 + i % 7) || i from generate_series(1, 75) i")
        .bind(p.b.casas[0].id).execute(&p.b.dono).await.unwrap();
    for (busca, total) in [("mar", 75), ("", 76), ("mar mart", 75)] {
        let (mut nomes, mut cursor, mut paginas) = (vec![], String::new(), 0);
        loop {
            let rota = format!("/pacientes?busca={}{cursor}", busca.replace(' ', "+"));
            let l = p.b.pede(0, Cargo::Recepcao, "GET", &rota, None).await.1;
            nomes.extend(
                l["itens"].as_array().unwrap().iter().map(|i| i["nome"].as_str().unwrap().to_lowercase()),
            );
            paginas += 1;
            let Some(c) = l["cursor"].as_str() else { break };
            cursor = format!("&cursor={c}");
        }
        assert_eq!((nomes.len(), paginas), (total, 3), "{busca}");
        assert!(nomes.windows(2).all(|n| n[0] < n[1]), "em ordem e sem repetir");
    }
}

/// Quem morreu vem depois de todos os vivos, em qualquer página, e volta para o lugar se foi engano.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_morreu_vem_depois(dono: PgPool) {
    let p = palco(dono).await;
    let casa = p.b.casas[0].id;
    sqlx::query("insert into pacientes (clinica_id, id, nome) select $1, gen_random_uuid(), 'Maria Marta ' || lpad(i::text, 3, '0') from generate_series(1, 75) i")
        .bind(casa).execute(&p.b.dono).await.unwrap();
    // Um em cada dois, começando pelo primeiro da lista.
    sqlx::query("insert into pacientes_ficha (clinica_id, paciente_id, falecido_em) select clinica_id, id, date '2026-01-10' from pacientes \
                 where nome like 'Maria%' and right(nome, 3)::int % 2 = 1")
        .execute(&p.b.dono).await.unwrap();
    for (busca, vivos, mortos) in [("mar", 37, 38), ("", 38, 38), ("mar mart", 37, 38)] {
        let (mut l, mut cursor) = (vec![], String::new());
        loop {
            let rota = format!("/pacientes?busca={}{cursor}", busca.replace(' ', "+"));
            let r = p.b.pede(0, Cargo::Recepcao, "GET", &rota, None).await.1;
            l.extend(r["itens"].as_array().unwrap().clone());
            let Some(c) = r["cursor"].as_str() else { break };
            cursor = format!("&cursor={c}");
        }
        let morto = |i: &Value| i["falecido_em"].is_string();
        assert_eq!(l.iter().position(morto), Some(vivos), "{busca}");
        assert_eq!((l.len(), l.iter().filter(|i| morto(i)).count()), (vivos + mortos, mortos), "{busca}");
        let nomes = |m: bool| {
            l.iter()
                .filter(|i| morto(i) == m)
                .map(|i| i["nome"].as_str().unwrap().to_lowercase())
                .collect::<Vec<_>>()
        };
        assert!(
            [true, false].iter().all(|m| nomes(*m).windows(2).all(|n| n[0] < n[1])),
            "em ordem, sem repetir"
        );
    }
    // Trocar o nome não perde a marca, e voltar atrás tira.
    sqlx::query("update pacientes set nome = 'Alma Marta' where nome = 'Maria Marta 001'")
        .execute(&p.b.dono)
        .await
        .unwrap();
    assert_eq!(
        acha(&p, 0, "").await.iter().position(|n| n == "Alma Marta"),
        None,
        "não está na primeira página"
    );
    sqlx::query("update pacientes_ficha set falecido_em = null").execute(&p.b.dono).await.unwrap();
    assert_eq!(acha(&p, 0, "").await[0], "Alma Marta");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn permissao_e_vizinho(dono: PgPool) {
    let p = palco(dono).await;
    let rota = format!("/pacientes/{}", p.b.casas[0].paciente);
    assert_eq!(p.b.pede(1, Cargo::Gerencia, "GET", &rota, None).await.0, StatusCode::NOT_FOUND);
    let m = json!({ "versao": 1, "nome": "Trocado" });
    assert_eq!(p.b.pede(1, Cargo::Gerencia, "PATCH", &rota, Some(m.clone())).await.0, StatusCode::NOT_FOUND);
    for quem in [Cargo::Profissional, Cargo::Enfermagem, Cargo::Financeiro] {
        assert_eq!(p.b.pede(0, quem, "PATCH", &rota, Some(m.clone())).await.0, StatusCode::FORBIDDEN);
        assert_eq!(p.b.pede(0, quem, "POST", "/pacientes", Some(m.clone())).await.0, StatusCode::FORBIDDEN);
        assert_eq!(p.b.pede(0, quem, "GET", &rota, None).await.0, StatusCode::OK);
    }
    sqlx::query("update usuarios set permissoes_menos = 8").execute(&p.b.dono).await.unwrap();
    for r in ["/pacientes", rota.as_str()] {
        assert_eq!(p.b.pede(1, Cargo::Recepcao, "GET", r, None).await.0, StatusCode::FORBIDDEN);
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn historia_do_paciente_segue_o_cargo(dono: PgPool) {
    let p = palco(dono).await;
    let c = p.marcado("2036-12-22T13:00:00Z").await;
    let paciente = c["paciente"]["id"].as_str().unwrap();
    let casa = p.b.casas[0].id;
    sqlx::query(
        "insert into lancamentos (clinica_id, id, tipo, descricao, categoria, valor, vence_em, dia, paciente_id, criado_por) \
         select $1, gen_random_uuid(), 'entrada', 'Consulta', 'atendimentos', 35000, d, d, $2::text::uuid, $3 \
         from unnest('{2026-01-05,2026-02-05,2099-01-01}'::date[]) d",
    )
    .bind(casa)
    .bind(paciente)
    .bind(novo_id())
    .execute(&p.b.dono)
    .await
    .unwrap();
    let rota = format!("/pacientes/{paciente}/movimentos");
    let tipos = async |quem| {
        let (st, l) = p.b.pede(0, quem, "GET", &rota, None).await;
        assert_eq!(st, StatusCode::OK, "{l}");
        l["itens"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["tipo"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(tipos(Cargo::Recepcao).await, ["horario"]);
    assert_eq!(
        tipos(Cargo::Gerencia).await,
        ["horario", "dinheiro", "dinheiro"],
        "o de 2099 ainda não é história"
    );
    assert_eq!(p.b.pede(1, Cargo::Gerencia, "GET", &rota, None).await.0, StatusCode::NOT_FOUND, "vizinho");
    let r = p.b.pede(0, Cargo::Gerencia, "GET", &format!("{rota}?cursor=torto"), None).await;
    assert_eq!(codigo(&r), "pedido_invalido");
}

/// Quem lê prontuário vê a evolução no lugar do horário. Se ela foi marcada como engano, sai da linha, e o horário
/// volta a aparecer: a pessoa esteve lá.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn horario_volta_a_historia_quando_a_evolucao_foi_engano(dono: PgPool) {
    let p = palco(dono).await;
    let c = p.marcado("2036-12-22T13:00:00Z").await;
    let paciente = c["paciente"]["id"].as_str().unwrap();
    let rota = format!("/pacientes/{paciente}/movimentos");
    for (engano, quantos) in [(true, 1), (false, 0)] {
        sqlx::query(
            "insert into atendimentos (clinica_id, id, paciente_id, profissional_id, compromisso_id, situacao, texto, \
                 encerrado_em, encerrado_por, resumo_hash, enganado_em, enganado_por, enganado_motivo) \
             values ($1, $2, $3::text::uuid, $4, $5::text::uuid, 'encerrado', 'Texto', now(), $2, '\\x00', \
                 case when $6 then now() end, case when $6 then $2 end, case when $6 then 'Era de outra pessoa' end)",
        )
        .bind(p.b.casas[0].id)
        .bind(novo_id())
        .bind(paciente)
        .bind(p.b.casas[0].profissional)
        .bind(c["id"].as_str())
        .bind(engano)
        .execute(&p.b.dono)
        .await
        .unwrap();
        let (_, l) = p.b.pede(0, Cargo::Profissional, "GET", &rota, None).await;
        let horarios = l["itens"].as_array().unwrap().iter().filter(|i| i["tipo"] == "horario").count();
        assert_eq!(horarios, quantos, "engano: {engano}: {l}");
    }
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

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_paga_se_escolhe_na_lista(dono: PgPool) {
    let p = palco(dono).await;
    let cedro = convenio(&p, 0, "Cedro Saúde", &["Cedro"], true).await;
    let lavanda = convenio(&p, 0, "Lavanda", &[], true).await;
    let velho = convenio(&p, 0, "Orvalho", &[], false).await;
    let longe = convenio(&p, 1, "Nevoeiro", &[], true).await;
    let paga = |v: &Value| (v["convenio"].clone(), v["convenio_id"].clone());
    // Pelo vínculo, o nome é o do cadastro, mesmo que venha outro escrito. Só escrito, o que casa se liga sozinho.
    for (i, (pede, certo)) in [
        (json!({ "convenio_id": cedro }), (json!("Cedro Saúde"), json!(cedro))),
        (json!({ "convenio_id": cedro, "convenio": "Lavanda" }), (json!("Cedro Saúde"), json!(cedro))),
        (json!({ "convenio": "convenio cedro" }), (json!("Cedro Saúde"), json!(cedro))),
        (json!({ "convenio": "Plano Aurora" }), (json!("Plano Aurora"), Value::Null)),
        (json!({ "convenio": "Orvalho" }), (json!("Orvalho"), Value::Null)),
        (json!({ "convenio": "Nevoeiro" }), (json!("Nevoeiro"), Value::Null)),
        (json!({ "convenio": "Particular" }), (Value::Null, Value::Null)),
        (json!({ "convenio_id": null }), (Value::Null, Value::Null)),
        (json!({}), (Value::Null, Value::Null)),
    ]
    .into_iter()
    .enumerate()
    {
        let (st, r) = cria(&p, com(json!({ "nome": format!("Ana Souza {i}") }), pede.clone())).await;
        assert_eq!((st, paga(&r)), (StatusCode::CREATED, certo), "{pede}");
    }
    for (c, certo) in [
        (longe, (StatusCode::NOT_FOUND, "nao_encontrado")),
        (novo_id(), (StatusCode::NOT_FOUND, "nao_encontrado")),
        (velho, (StatusCode::UNPROCESSABLE_ENTITY, "convenio_desativado")),
    ] {
        let r = cria(&p, json!({ "nome": "Bia Lima", "convenio_id": c })).await;
        assert_eq!((r.0, codigo(&r)), certo);
    }
    assert!(acha(&p, 0, "Bia Lima").await.is_empty(), "recusado, não cria a ficha");

    let nair = p.b.casas[0].paciente;
    let rota = format!("/pacientes/{nair}");
    let le = async || p.b.pede(0, Cargo::Recepcao, "GET", &rota, None).await.1;
    let muda = async |m: Value| {
        let versao = le().await["versao"].clone();
        p.b.pede(0, Cargo::Recepcao, "PATCH", &rota, Some(com(m, json!({ "versao": versao })))).await
    };
    // Cada troca vai, volta e vai de novo, com o nome e o vínculo sempre juntos.
    for (pede, certo) in [
        (json!({ "convenio_id": cedro }), (json!("Cedro Saúde"), json!(cedro))),
        (json!({ "convenio_id": lavanda }), (json!("Lavanda"), json!(lavanda))),
        (json!({ "convenio": "Plano Aurora" }), (json!("Plano Aurora"), Value::Null)),
        (json!({ "convenio": "Cedro" }), (json!("Cedro Saúde"), json!(cedro))),
        (json!({ "convenio": "Outro Plano" }), (json!("Outro Plano"), Value::Null)),
        (json!({ "convenio_id": null }), (Value::Null, Value::Null)),
        (json!({ "convenio_id": lavanda }), (json!("Lavanda"), json!(lavanda))),
        (json!({ "convenio": null }), (Value::Null, Value::Null)),
    ] {
        let versao = le().await["versao"].clone();
        let corpo = com(pede.clone(), json!({ "versao": versao }));
        p.b.vai_e_volta(Cargo::Recepcao, "PATCH", &rota, corpo).await;
        let (st, r) = muda(pede.clone()).await;
        assert_eq!((st, paga(&r)), (StatusCode::OK, certo.clone()), "{pede}");
        let l = p.b.pede(0, Cargo::Recepcao, "GET", "/pacientes?busca=nair", None).await.1;
        assert_eq!(paga(&l["itens"][0]), certo, "a lista diz o mesmo");
    }
    assert_eq!(muda(json!({ "convenio_id": longe })).await.0, StatusCode::NOT_FOUND);
    assert_eq!(codigo(&muda(json!({ "convenio_id": velho })).await), "convenio_desativado");
    // O vínculo se guarda pelo nome do campo, e o valor não vai para o histórico.
    let l = le().await;
    let c =
        p.b.pede(
            0,
            Cargo::Recepcao,
            "PATCH",
            &rota,
            Some(json!({ "versao": l["versao"], "convenio_id": cedro })),
        )
        .await;
    assert_eq!(c.0, StatusCode::OK);
    let v = p.b.passo(0).await;
    let (st, d) = p.b.pede(0, Cargo::Recepcao, "GET", &format!("/passos/{v}/desfazer"), None).await;
    assert_eq!(st, StatusCode::OK, "{d}");
    assert!(d.to_string().contains("O convênio de Nair Coelho volta de Cedro Saúde para particular."), "{d}");

    // Parou de aceitar: a ficha fica com ele, e dá para corrigir o resto sem mexer nisso.
    sqlx::query("update convenios set ativo = false where id = $1")
        .bind(cedro)
        .execute(&p.b.dono)
        .await
        .unwrap();
    let (st, r) = muda(json!({ "telefone": "11 90000-0001", "convenio_id": cedro })).await;
    assert_eq!((st, paga(&r)), (StatusCode::OK, (json!("Cedro Saúde"), json!(cedro))));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn telefone_pede_ddd_e_nao_trava_ficha_antiga(dono: PgPool) {
    let p = palco(dono).await;
    for ruim in ["90000-0001", "123", "(11) 1234"] {
        let r = cria(&p, json!({ "nome": "Raul Pimenta", "telefone": ruim })).await;
        assert_eq!((r.0, codigo(&r)), (StatusCode::UNPROCESSABLE_ENTITY, "telefone_invalido"), "{ruim}");
    }
    for bom in ["(11) 90000-0001", "11 4000-0000", "+351 912 345 678", ""] {
        let (st, r) = cria(&p, json!({ "nome": "Raul Pimenta", "telefone": bom })).await;
        assert_eq!(st, StatusCode::CREATED, "{bom}: {r}");
    }
    // O zero da operadora e o 55 do país não são do número: por qualquer caminho, é o mesmo telefone.
    for t in ["021 98877-6655", "+55 21 98877-6655", "5521988776655"] {
        let (_, r) = cria(&p, json!({ "nome": "Raul Pimenta", "telefone": t })).await;
        assert_eq!(r["telefone"], "21988776655", "{t}");
    }
    let casa = &p.b.casas[0];
    sqlx::query("update pacientes set telefone = '90000-0001' where id = $1")
        .bind(casa.paciente)
        .execute(&p.b.dono)
        .await
        .unwrap();
    let rota = format!("/pacientes/{}", casa.paciente);
    let muda = |corpo: Value| p.b.pede(0, Cargo::Recepcao, "PATCH", &rota, Some(corpo));
    let v: i32 = sqlx::query_scalar("select versao from pacientes where id = $1")
        .bind(casa.paciente)
        .fetch_one(&p.b.dono)
        .await
        .unwrap();
    let (st, r) = muda(json!({ "versao": v, "telefone": "90000-0001", "email": "nair@exemplo.com" })).await;
    assert_eq!(st, StatusCode::OK, "o número que já estava lá não trava: {r}");
    let r = muda(json!({ "versao": v + 1, "telefone": "90000-0002" })).await;
    assert_eq!(codigo(&r), "telefone_invalido");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn antes_de_criar_pergunta_se_e_a_mesma_pessoa(dono: PgPool) {
    let p = palco(dono).await;
    let raul = json!({ "nome": "Raul Pimenta", "telefone": "(11) 90000-0001", "nascimento": "1985-08-02", "cpf": "52998224725" });
    let (_, feito) = cria(&p, raul).await;
    let acha = async |corpo: Value| {
        let (st, r) = p.b.pede(0, Cargo::Recepcao, "POST", "/pacientes/parecidas", Some(corpo)).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        r["itens"].as_array().unwrap().iter().map(|i| (i["id"].clone(), i["por"].clone())).collect::<Vec<_>>()
    };
    let id = &feito["id"];
    for (corpo, por) in [
        (json!({ "nome": "raul pimenta", "telefone": "11900000001" }), json!(["telefone"])),
        (json!({ "nome": "Raúl P.", "nascimento": "1985-08-02" }), json!(["nascimento"])),
        (json!({ "nome": "Outro Nome", "cpf": "529.982.247-25" }), json!(["cpf"])),
    ] {
        assert_eq!(acha(corpo).await, [(id.clone(), por)]);
    }
    // Só o nome, sem nada mais para comparar: pergunta. Uma letra trocada também.
    for nome in ["Raul Pimenta", "raúl  pimenta", "Raul Pimentas", "Raull Pimenta"] {
        assert_eq!(acha(json!({ "nome": nome })).await, [(id.clone(), json!(["nome"]))], "{nome}");
    }
    assert!(acha(json!({ "nome": "Raul Prado" })).await.is_empty());
    assert!(acha(json!({ "nome": "Raul Pimenta", "cpf": "11144477735" })).await.is_empty());
    // O que distingue vai junto, e a última visita só para quem vê a agenda.
    sqlx::query(
        "insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, situacao, criado_por) \
         select $1, $2, $3, $4, $5, now() - interval '400 days', now() - interval '400 days' + interval '30 minutes', 'finalizado', $6",
    )
    .bind(p.b.casas[0].id)
    .bind(novo_id())
    .bind(id.as_str().unwrap().parse::<Uuid>().unwrap())
    .bind(p.b.casas[0].profissional)
    .bind(p.tipos[0])
    .bind(p.b.casas[0].pessoas[&Cargo::Recepcao].id)
    .execute(&p.b.dono)
    .await
    .unwrap();
    let (_, r) =
        p.b.pede(0, Cargo::Recepcao, "POST", "/pacientes/parecidas", Some(json!({ "nome": "Raul Pimenta" })))
            .await;
    let visto = &r["itens"][0];
    assert_eq!(visto["nascimento"], "1985-08-02");
    assert_eq!(visto["ultima_visita"].as_str().map(str::len), Some(10), "{r}");
    // A filha no mesmo telefone, e o xará que nasceu em outro dia, passam direto.
    assert!(acha(json!({ "nome": "Clara Pimenta", "telefone": "11900000001" })).await.is_empty());
    assert!(acha(json!({ "nome": "Raul Pimenta", "nascimento": "1990-01-01" })).await.is_empty());

    let corpo = json!({ "nome": "Raul Pimenta", "telefone": "11900000001" });
    let r = p.b.pede(0, Cargo::Financeiro, "POST", "/pacientes/parecidas", Some(corpo.clone())).await;
    assert_eq!(r.0, StatusCode::FORBIDDEN);
    let (st, r) = p.b.pede(1, Cargo::Recepcao, "POST", "/pacientes/parecidas", Some(corpo)).await;
    assert_eq!((st, &r["itens"]), (StatusCode::OK, &json!([])), "a ficha do vizinho não aparece");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn nome_com_apostrofo_se_acha_dos_dois_jeitos(dono: PgPool) {
    let p = palco(dono).await;
    for nome in ["Rita D'Ávila", "João D’Ávila Prado"] {
        assert_eq!(cria(&p, json!({ "nome": nome })).await.0, StatusCode::CREATED);
    }
    for busca in ["davila", "d'avila", "avila", "D'%C3%81vila"] {
        assert_eq!(acha(&p, 0, busca).await.len(), 2, "{busca}");
    }
    assert_eq!(acha(&p, 0, "rita davila").await, ["Rita D'Ávila"]);
}
