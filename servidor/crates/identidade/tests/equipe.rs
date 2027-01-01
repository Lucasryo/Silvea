#![allow(clippy::unwrap_used)]
use apoio::Banca;
use axum::http::StatusCode as S;
use nucleo::{Cargo, novo_id};
use serde_json::{Value, json};
use sqlx::PgPool;

async fn banca(dono: PgPool) -> Banca {
    Banca::com_motor(dono, identidade::rotas().merge(identidade::rota_de_entrar()), identidade::area()).await
}
fn codigo(v: &Value) -> &str {
    v["erro"]["codigo"].as_str().unwrap_or("")
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cria_lista_e_a_pessoa_entra(dono: PgPool) {
    let b = banca(dono).await;
    sqlx::query("insert into clinica_areas (clinica_id, areas, jeito) values ($1, '{medica}', 'sozinho')")
        .bind(b.casas[0].id)
        .execute(&b.dono)
        .await
        .unwrap();
    let nova = json!({ "id": novo_id(), "nome": " Lia Prado ", "email": "Lia@Lumiar.exemplo", "cargo": "Recepcao", "senha": "uma frase boa" });
    let (st, p) = b.pede(0, Cargo::Gerencia, "POST", "/equipe", Some(nova.clone())).await;
    assert_eq!(
        (st, p["nome"].as_str(), p["email"].as_str()),
        (S::CREATED, Some("Lia Prado"), Some("lia@lumiar.exemplo"))
    );
    assert_eq!(p["tem_pin"], false);
    let jeito: String = sqlx::query_scalar("select jeito from clinica_areas where clinica_id = $1")
        .bind(b.casas[0].id)
        .fetch_one(&b.dono)
        .await
        .unwrap();
    assert_eq!(jeito, "equipe", "quem trabalhava só ganhou a secretária, e o menu dela aparece");
    // Repetir o pedido devolve a mesma pessoa. Mudar o corpo com o mesmo id, não.
    assert_eq!(
        b.pede(0, Cargo::Gerencia, "POST", "/equipe", Some(nova.clone())).await,
        (S::CREATED, p.clone())
    );
    let mut outra = nova.clone();
    outra["nome"] = json!("Outra Pessoa");
    let (st, e) = b.pede(0, Cargo::Gerencia, "POST", "/equipe", Some(outra.clone())).await;
    assert_eq!((st, codigo(&e)), (S::CONFLICT, "id_repetido"));
    outra["id"] = json!(novo_id());
    let (st, e) = b.pede(0, Cargo::Gerencia, "POST", "/equipe", Some(outra)).await;
    assert_eq!((st, codigo(&e)), (S::CONFLICT, "email_repetido"));

    let (st, l) = b.pede(0, Cargo::Gerencia, "GET", "/equipe", None).await;
    assert_eq!((st, l["itens"].as_array().unwrap().len()), (S::OK, 6));
    assert!(!l.to_string().contains("argon2"), "resumo de senha não sai");
    let entra = json!({ "email": "lia@lumiar.exemplo", "senha": "uma frase boa" });
    assert_eq!(b.pede_com("lumiar", None, "POST", "/entrar", Some(entra)).await.0, S::NO_CONTENT);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn dados_errados_sao_recusados(dono: PgPool) {
    let b = banca(dono).await;
    for (campo, valor, espera) in [
        ("nome", json!(" x "), "nome_invalido"),
        ("email", json!("sem arroba"), "email_invalido"),
        ("senha", json!("curta"), "senha_fraca"),
        ("cargo", json!("Rei"), "pedido_invalido"),
    ] {
        let mut c = json!({ "nome": "Lia Prado", "email": "lia@lumiar.exemplo", "cargo": "Recepcao", "senha": "uma frase boa" });
        c[campo] = valor;
        let (st, e) = b.pede(0, Cargo::Gerencia, "POST", "/equipe", Some(c)).await;
        assert_eq!((st, codigo(&e)), (S::UNPROCESSABLE_ENTITY, espera));
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn sem_permissao_e_vizinho(dono: PgPool) {
    let b = banca(dono).await;
    let recepcao = b.casas[0].pessoas[&Cargo::Recepcao].id;
    let rota = format!("/equipe/{recepcao}");
    let muda = json!({ "versao": 1, "cargo": "Financeiro" });
    for c in [Cargo::Recepcao, Cargo::Profissional, Cargo::Enfermagem, Cargo::Financeiro] {
        assert_eq!(b.pede(0, c, "GET", "/equipe", None).await.0, S::FORBIDDEN);
        let nova = json!({ "nome": "Lia Prado", "email": "l@x.exemplo", "cargo": "Recepcao", "senha": "uma frase boa" });
        assert_eq!(b.pede(0, c, "POST", "/equipe", Some(nova)).await.0, S::FORBIDDEN);
        assert_eq!(b.pede(0, c, "PATCH", &rota, Some(muda.clone())).await.0, S::FORBIDDEN);
    }
    // A gerente da Aroeira não alcança ninguém da Lumiar.
    assert_eq!(b.pede(1, Cargo::Gerencia, "PATCH", &rota, Some(muda)).await.0, S::NOT_FOUND);
    let l = b.pede(1, Cargo::Gerencia, "GET", "/equipe", None).await.1;
    assert!(!l.to_string().contains("lumiar"));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn trocar_cargo_derruba_a_sessao_na_hora(dono: PgPool) {
    let b = banca(dono).await;
    let alvo = b.casas[0].pessoas[&Cargo::Recepcao].id;
    let rota = format!("/equipe/{alvo}");
    // Sessão quente na memória do servidor: é o caso que daria errado.
    assert_eq!(b.pede(0, Cargo::Recepcao, "GET", "/eu", None).await.0, S::OK);
    let (st, p) =
        b.pede(0, Cargo::Gerencia, "PATCH", &rota, Some(json!({ "versao": 1, "cargo": "Financeiro", "mais": ["VerIndicadores"], "menos": ["VerAgenda"] }))).await;
    assert_eq!((st, p["cargo"].as_str(), p["versao"].as_i64()), (S::OK, Some("Financeiro"), Some(2)));
    let tem = |n: &str| p["permissoes"].as_array().unwrap().contains(&json!(n));
    assert!(tem("VerIndicadores") && tem("VerFinanceiro") && !tem("VerAgenda") && !tem("EditarAgenda"));
    assert_eq!(b.pede(0, Cargo::Recepcao, "GET", "/eu", None).await.0, S::UNAUTHORIZED);
    // Versão velha não passa por cima de quem mudou antes.
    let (st, e) =
        b.pede(0, Cargo::Gerencia, "PATCH", &rota, Some(json!({ "versao": 1, "ativo": false }))).await;
    assert_eq!((st, codigo(&e)), (S::CONFLICT, "versao_antiga"));
    let l = b.pede(0, Cargo::Gerencia, "GET", &format!("/auditoria?alvo_id={alvo}"), None).await.1;
    assert_eq!(l["itens"][0]["acao"], "mudou_acesso");
    assert_eq!(l["itens"][0]["detalhe"]["de"]["cargo"], "Recepcao");
    assert_eq!(l["itens"][0]["usuario"]["nome"], "Gerencia");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn mudar_so_o_nome_nao_derruba(dono: PgPool) {
    let b = banca(dono).await;
    let rota = format!("/equipe/{}", b.casas[0].pessoas[&Cargo::Recepcao].id);
    assert_eq!(b.pede(0, Cargo::Recepcao, "GET", "/eu", None).await.0, S::OK);
    let c = json!({ "versao": 1, "nome": "Bia Moura" });
    assert_eq!(b.pede(0, Cargo::Gerencia, "PATCH", &rota, Some(c)).await.0, S::OK);
    let (st, eu) = b.pede(0, Cargo::Recepcao, "GET", "/eu", None).await;
    assert_eq!((st, eu["usuario"]["nome"].as_str()), (S::OK, Some("Bia Moura")));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn ninguem_mexe_no_proprio_acesso(dono: PgPool) {
    let b = banca(dono).await;
    let rota = format!("/equipe/{}", b.casas[0].pessoas[&Cargo::Gerencia].id);
    for c in [
        json!({ "versao": 1, "mais": ["VerProntuario"] }),
        json!({ "versao": 1, "cargo": "Recepcao" }),
        json!({ "versao": 1, "ativo": false }),
    ] {
        let (st, e) = b.pede(0, Cargo::Gerencia, "PATCH", &rota, Some(c)).await;
        assert_eq!((st, codigo(&e)), (S::CONFLICT, "proprio_acesso"));
    }
    assert_eq!(
        b.pede(0, Cargo::Gerencia, "PATCH", &rota, Some(json!({ "versao": 1, "nome": "Sofia Lins" })))
            .await
            .0,
        S::OK
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_so_cuida_da_equipe_nao_vira_gerente_nem_tira_a_gerente(dono: PgPool) {
    let b = banca(dono).await;
    sqlx::query("update usuarios set permissoes_mais = 1 << 25 where cargo = 'Recepcao'")
        .execute(&b.dono)
        .await
        .unwrap();
    let nova = json!({ "nome": "Conta Extra", "email": "extra@lumiar.exemplo", "cargo": "Gerencia", "senha": "uma frase boa" });
    assert_eq!(b.pede(0, Cargo::Recepcao, "POST", "/equipe", Some(nova)).await.0, S::FORBIDDEN);
    let casa = &b.casas[0];
    for (alvo, c) in [
        (Cargo::Financeiro, json!({ "versao": 1, "cargo": "Gerencia" })),
        (Cargo::Financeiro, json!({ "versao": 1, "mais": ["GerenciarUsuarios"] })),
        (Cargo::Gerencia, json!({ "versao": 1, "ativo": false })),
    ] {
        let rota = format!("/equipe/{}", casa.pessoas[&alvo].id);
        assert_eq!(b.pede(0, Cargo::Recepcao, "PATCH", &rota, Some(c)).await.0, S::FORBIDDEN);
    }
    // O resto ela pode.
    let rota = format!("/equipe/{}", casa.pessoas[&Cargo::Financeiro].id);
    assert_eq!(
        b.pede(0, Cargo::Recepcao, "PATCH", &rota, Some(json!({ "versao": 1, "ativo": false }))).await.0,
        S::OK
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn so_a_gerencia_da_o_que_a_propria_pessoa_nao_tem(dono: PgPool) {
    let b = banca(dono).await;
    sqlx::query("update usuarios set permissoes_mais = 1 << 25 where cargo = 'Recepcao'")
        .execute(&b.dono)
        .await
        .unwrap();
    let r = Cargo::Recepcao;
    let nova = |cargo: &str| json!({ "nome": "Bia Moura", "email": format!("nova-{cargo}@lumiar.exemplo"), "cargo": cargo, "senha": "uma frase boa" });
    for cargo in ["Profissional", "Enfermagem", "Financeiro"] {
        assert_eq!(b.pede(0, r, "POST", "/equipe", Some(nova(cargo))).await.0, S::FORBIDDEN, "{cargo}");
        assert_eq!(b.pede(0, Cargo::Gerencia, "POST", "/equipe", Some(nova(cargo))).await.0, S::CREATED);
    }
    let (st, dela) = b.pede(0, r, "POST", "/equipe", Some(nova("Recepcao"))).await;
    assert_eq!(st, S::CREATED, "{dela}");
    let rota = format!("/equipe/{}", dela["id"].as_str().unwrap());
    for c in [
        json!({ "versao": 1, "mais": ["VerProntuario"] }),
        json!({ "versao": 1, "mais": ["VerIndicadores", "VerFinanceiro"] }),
        json!({ "versao": 1, "cargo": "Profissional" }),
    ] {
        assert_eq!(b.pede(0, r, "PATCH", &rota, Some(c)).await.0, S::FORBIDDEN);
    }
    // Tirar ela pode, e devolver o que ela mesma tem também.
    let c = json!({ "versao": 1, "menos": ["GerenciarCampanhas"] });
    assert_eq!(b.pede(0, r, "PATCH", &rota, Some(c)).await.0, S::OK);
    let c = json!({ "versao": 2, "menos": [] });
    assert_eq!(b.pede(0, r, "PATCH", &rota, Some(c)).await.0, S::OK);
    let c = json!({ "versao": 3, "mais": ["VerProntuario"] });
    assert_eq!(b.pede(0, Cargo::Gerencia, "PATCH", &rota, Some(c)).await.0, S::OK);
}

/// Duas gerentes se tiram no mesmo instante. Uma ganha, a outra descobre que já não pode.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_clinica_nunca_fica_sem_gerencia(dono: PgPool) {
    let b = banca(dono).await;
    let casa = &b.casas[0];
    sqlx::query("update usuarios set cargo = 'Gerencia' where cargo = 'Financeiro'")
        .execute(&b.dono)
        .await
        .unwrap();
    let (a, f) = (&casa.pessoas[&Cargo::Gerencia], &casa.pessoas[&Cargo::Financeiro]);
    let fora = || Some(json!({ "versao": 1, "ativo": false }));
    let (ra, rf) = (format!("/equipe/{}", f.id), format!("/equipe/{}", a.id));
    let (x, y) = tokio::join!(
        b.pede_com("lumiar", Some(&a.token), "PATCH", &ra, fora()),
        b.pede_com("lumiar", Some(&f.token), "PATCH", &rf, fora()),
    );
    let mut st = [x.0, y.0];
    st.sort_unstable();
    assert_eq!(st, [S::OK, S::UNAUTHORIZED]);

    // Sobrou exatamente uma, e ela não consegue sair sozinha.
    let n: i64 = sqlx::query_scalar(
        "select count(*) from usuarios where ativo and cargo = 'Gerencia' and clinica_id = $1",
    )
    .bind(casa.id)
    .fetch_one(&b.dono)
    .await
    .unwrap();
    assert_eq!(n, 1);
}

/// Conversar e passar o dia é de todos. A lista só diz nome e cargo, de quem ainda entra, e só da própria casa.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn todos_veem_os_colegas_e_so_o_nome_e_o_cargo(dono: PgPool) {
    let b = banca(dono).await;
    let casa = &b.casas[0];
    sqlx::query("update usuarios set ativo = false where id = $1")
        .bind(casa.pessoas[&Cargo::Financeiro].id)
        .execute(&b.dono)
        .await
        .unwrap();
    for c in [Cargo::Recepcao, Cargo::Profissional, Cargo::Enfermagem, Cargo::Gerencia] {
        let (st, l) = b.pede(0, c, "GET", "/equipe/colegas", None).await;
        assert_eq!(st, S::OK, "{c:?}");
        let itens = l["itens"].as_array().unwrap();
        assert_eq!(itens.len(), 4, "quem saiu não aparece");
        for x in itens {
            let mut chaves: Vec<_> = x.as_object().unwrap().keys().map(String::as_str).collect();
            chaves.sort_unstable();
            assert_eq!(chaves, ["cargo", "id", "nome"]);
        }
        let ids = l.to_string();
        assert!(ids.contains(&casa.pessoas[&Cargo::Recepcao].id.to_string()));
        assert!(b.casas[1].pessoas.values().all(|p| !ids.contains(&p.id.to_string())), "ninguém da vizinha");
    }
    assert_eq!(b.pede_com("lumiar", None, "GET", "/equipe/colegas", None).await.0, S::UNAUTHORIZED);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn trocar_de_cargo_tira_o_que_havia_a_mais_se_ninguem_disser_que_fica(dono: PgPool) {
    let b = banca(dono).await;
    let rota = format!("/equipe/{}", b.casas[0].pessoas[&Cargo::Financeiro].id);
    let muda = async |c: serde_json::Value| b.pede(0, Cargo::Gerencia, "PATCH", &rota, Some(c)).await.1;
    let p = muda(json!({ "versao": 1, "mais": ["GerenciarUsuarios", "VerIndicadores"] })).await;
    assert_eq!(p["mais"].as_array().unwrap().len(), 2);
    // A tela repete a lista de antes sem dizer que fica: não basta.
    let p = muda(json!({ "versao": 2, "cargo": "Recepcao", "mais": ["GerenciarUsuarios", "VerIndicadores", "EditarFinanceiro"] })).await;
    assert_eq!(p["mais"], json!(["EditarFinanceiro"]), "o que se deu agora fica: {p}");
    let p = muda(json!({ "versao": 3, "cargo": "Enfermagem" })).await;
    assert_eq!(p["mais"], json!([]));
    let p = muda(json!({ "versao": 4, "mais": ["VerIndicadores"] })).await;
    assert_eq!(p["mais"], json!(["VerIndicadores"]));
    let p = muda(json!({ "versao": 5, "cargo": "Recepcao", "extras_ficam": true })).await;
    assert_eq!((p["cargo"].as_str(), &p["mais"]), (Some("Recepcao"), &json!(["VerIndicadores"])));
}

/// Conta nova que lê prontuário não aparece em silêncio: quem já atende fica sabendo. A de recepção, não.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_atende_sabe_de_quem_passa_a_ler_prontuario(dono: PgPool) {
    let b = banca(dono).await;
    let avisos = async || {
        sqlx::query_scalar::<_, uuid::Uuid>(
            "select usuario_id from avisos_da_conta where tipo = 'novo_leitor'",
        )
        .fetch_all(&b.dono)
        .await
        .unwrap()
    };
    let nova = |email: &str, cargo: &str| json!({ "id": novo_id(), "nome": "Lia Prado", "email": email, "cargo": cargo, "senha": "uma frase boa" });
    let (_, p) =
        b.pede(0, Cargo::Gerencia, "POST", "/equipe", Some(nova("lia@lumiar.exemplo", "Recepcao"))).await;
    assert!(avisos().await.is_empty());
    let muda = Some(json!({ "versao": p["versao"], "cargo": "Profissional" }));
    let (s, v) =
        b.pede(0, Cargo::Gerencia, "PATCH", &format!("/equipe/{}", p["id"].as_str().unwrap()), muda).await;
    assert_eq!(s, S::OK, "{v}");
    let marina = b.casas[0].pessoas[&Cargo::Profissional].id;
    assert_eq!(avisos().await, [marina]);
    b.pede(0, Cargo::Gerencia, "POST", "/equipe", Some(nova("rui@lumiar.exemplo", "Profissional"))).await;
    assert_eq!(avisos().await, [marina, marina]);
}
