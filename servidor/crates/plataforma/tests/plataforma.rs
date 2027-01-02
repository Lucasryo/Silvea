#![allow(clippy::unwrap_used)]
use apoio::codigo_de;
use axum::http::StatusCode as S;
use nucleo::{Cargo, novo_id};
use serde_json::{Value, json};
use sqlx::PgPool;

mod comum;
use comum::{SENHA, banca, codigo, com_codigo, contrata, entra, liga, senha_certa};

fn nova(slug: &str) -> Value {
    json!({ "id": novo_id(), "nome": "Ipê Fisioterapia", "slug": slug, "plano": "essencial", "area": "Fisioterapia", "areas": ["fisioterapia"],
        "responsavel": "Lia Fontes", "email": "lia@ipe.exemplo" })
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cria_clinica_e_a_gerencia_entra(dono: PgPool) {
    let b = banca(dono).await;
    let c = entra(&b).await;
    let pede = async |metodo: &str, rota: &str, corpo: Option<Value>| {
        let (st, _, v) = b.pede_cru("painel", Some(&c), metodo, rota, corpo).await;
        (st, v)
    };
    assert_eq!(pede("GET", "/plataforma/eu", None).await.1["nome"], "Sofia Lins");
    // Alguém já procurou este endereço: a memória guardou que não existe.
    assert_eq!(b.pede_com("ipe", None, "GET", "/clinica", None).await.0, S::NOT_FOUND);
    let n = nova("ipe");
    let (st, r) = pede("POST", "/plataforma/clinicas", Some(n.clone())).await;
    assert_eq!(
        (st, &r["situacao"], &r["endereco"], &r["usuarios"]),
        (S::CREATED, &json!("implantacao"), &json!("ipe.localhost"), &json!(1)),
        "{r}"
    );
    let primeira = r["senha_inicial"].as_str().unwrap().to_owned();
    assert_eq!(primeira.len(), 19);
    // A resposta se perdeu e a tela repetiu: vale a senha nova, sem outra clínica.
    let r = pede("POST", "/plataforma/clinicas", Some(n.clone())).await.1;
    let senha = r["senha_inicial"].as_str().unwrap().to_owned();
    let login = |s: &str| Some(json!({ "email": "lia@ipe.exemplo", "senha": s }));
    assert_eq!(b.pede_com("ipe", None, "POST", "/entrar", login(&primeira)).await.0, S::UNPROCESSABLE_ENTITY);
    assert_eq!(b.pede_com("ipe", None, "POST", "/entrar", login(&senha)).await.0, S::NO_CONTENT);
    // Depois que alguém entrou, a plataforma não mexe mais na senha de ninguém.
    let r = pede("POST", "/plataforma/clinicas", Some(n)).await.1;
    assert_eq!(r["senha_inicial"], Value::Null);
    assert_eq!(b.pede_com("ipe", None, "POST", "/entrar", login(&senha)).await.0, S::NO_CONTENT);

    for (slug, st, cod) in [
        ("ipe", S::CONFLICT, "slug_repetido"),
        ("painel", S::UNPROCESSABLE_ENTITY, "slug_reservado"),
        ("www", S::UNPROCESSABLE_ENTITY, "slug_reservado"),
        ("Ip ê", S::UNPROCESSABLE_ENTITY, "slug_invalido"),
    ] {
        let r = pede("POST", "/plataforma/clinicas", Some(nova(slug))).await;
        assert_eq!((r.0, codigo(&r.1)), (st, cod), "{slug}");
    }
    let mut x = nova("outra");
    x["plano"] = json!("ouro");
    assert_eq!(codigo(&pede("POST", "/plataforma/clinicas", Some(x)).await.1), "plano_desconhecido");
    assert_eq!(
        b.pede_com("outra", None, "GET", "/clinica", None).await.0,
        S::NOT_FOUND,
        "nada ficou pela metade"
    );

    let l = pede("GET", "/plataforma/clinicas?busca=IPE", None).await.1;
    assert_eq!((l["itens"].as_array().unwrap().len(), &l["somas"]["implantacao"]), (1, &json!(1)), "{l}");
    assert!(
        l["itens"][0]["modulos"].as_array().unwrap().contains(&json!("estoque"))
            && l["itens"][0]["usada_em"].is_string()
    );
    assert_eq!(pede("GET", "/plataforma/clinicas?situacao=ativa", None).await.1["itens"], json!([]));
    assert_eq!(pede("GET", "/plataforma/planos", None).await.1["itens"].as_array().unwrap().len(), 3);
    let h = pede("GET", "/plataforma/historico", None).await.1;
    let acoes: Vec<&str> =
        h["itens"].as_array().unwrap().iter().map(|h| h["acao"].as_str().unwrap()).collect();
    assert_eq!(acoes, ["trocou_senha_inicial", "criou_clinica", "entrou", "ligou_fator"]);
    assert!(!h.to_string().contains(&senha));
}

/// Às onze e meia da noite de 31 de janeiro já é fevereiro em Greenwich. A clínica é de janeiro, e aparece na cobrança dele.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn clinica_criada_a_noite_e_do_dia_de_brasilia(dono: PgPool) {
    apoio::poe_relogio(&dono).await;
    let b = banca(dono).await;
    let c = entra(&b).await;
    b.acerta("2027-01-31 23:30").await;
    let (st, _, r) = b.pede_cru("painel", Some(&c), "POST", "/plataforma/clinicas", Some(nova("ipe"))).await;
    assert_eq!(st, S::CREATED, "{r}");
    let desde: time::Date = sqlx::query_scalar(
        "select k.desde from contratos k join clinicas c on c.id = k.clinica_id where c.slug = 'ipe'",
    )
    .fetch_one(&b.dono)
    .await
    .unwrap();
    assert_eq!(desde.to_string(), "2027-01-31");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn suspender_deixa_ler_e_nunca_apaga(dono: PgPool) {
    let b = banca(dono).await;
    let c = entra(&b).await;
    let id = b.casas[0].id;
    sqlx::query("insert into contratos (clinica_id, plano_id, situacao, responsavel) select id, 'clinica', 'ativa', 'Sofia Lins' from clinicas")
        .execute(&b.dono).await.unwrap();
    let muda = async |v: Value| {
        let (st, _, r) =
            b.pede_cru("painel", Some(&c), "PATCH", &format!("/plataforma/clinicas/{id}"), Some(v)).await;
        (st, r)
    };
    let nada = Some(json!({ "versao": 1 }));
    let g = Cargo::Gerencia;
    let escreve =
        async |casa| b.pede(casa, g, "PATCH", &format!("/equipe/{}", novo_id()), nada.clone()).await;
    assert_ne!(codigo(&escreve(0).await.1), "clinica_suspensa");
    assert_eq!(codigo(&muda(json!({ "versao": 1, "situacao": "suspensa" })).await.1), "falta_aviso");
    let para = json!({ "versao": 1, "situacao": "suspensa", "aviso": "Falta o pagamento de novembro." });
    let (st, r) = muda(para.clone()).await;
    assert_eq!((st, &r["situacao"], &r["versao"]), (S::OK, &json!("suspensa"), &json!(2)), "{r}");
    assert_eq!(codigo(&muda(para).await.1), "versao_antiga");
    // Vale no pedido seguinte, sem esperar a memória vencer.
    assert_eq!(codigo(&escreve(0).await.1), "clinica_suspensa");
    assert_ne!(codigo(&escreve(1).await.1), "clinica_suspensa");
    for rota in ["/eu", "/equipe", "/auditoria", "/acessos/fator"] {
        assert_eq!(b.pede(0, g, "GET", rota, None).await.0, S::OK, "{rota}");
    }
    let r = muda(json!({ "versao": 2, "situacao": "ativa" })).await.1;
    assert_eq!((&r["situacao"], &r["aviso"]), (&json!("ativa"), &Value::Null));
    assert_ne!(codigo(&escreve(0).await.1), "clinica_suspensa");
    // Parou no meio da chegada: volta à chegada, e não ao ar.
    sqlx::query(
        "update contratos set situacao = 'implantacao', passo = 2, versao = 1 where clinica_id = $1::uuid",
    )
    .bind(id.to_string())
    .execute(&b.dono)
    .await
    .unwrap();
    muda(json!({ "versao": 1, "situacao": "encerrada", "aviso": "A pedido." })).await;
    let r = muda(json!({ "versao": 2, "situacao": "ativa" })).await.1;
    assert_eq!((&r["situacao"], &r["passo"]), (&json!("implantacao"), &json!(2)), "{r}");
    let n: i64 = sqlx::query_scalar("select count(*) from pacientes").fetch_one(&b.dono).await.unwrap();
    assert_eq!(n, 2);
    for v in [
        json!({ "versao": 3, "situacao": "apagada" }),
        json!({ "versao": 3, "passo": 9 }),
        json!({ "versao": 3, "plano": "x" }),
    ] {
        assert_eq!(muda(v).await.0, S::UNPROCESSABLE_ENTITY);
    }
    let (st, ..) = b
        .pede_cru(
            "painel",
            Some(&c),
            "PATCH",
            &format!("/plataforma/clinicas/{}", novo_id()),
            Some(json!({ "versao": 1 })),
        )
        .await;
    assert_eq!(st, S::NOT_FOUND);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn uma_sessao_nao_vale_na_outra(dono: PgPool) {
    let b = banca(dono).await;
    let c = entra(&b).await;
    let valor = c.split_once('=').unwrap().1;
    let da_clinica = &b.casas[0].pessoas[&Cargo::Gerencia].token;
    let sem = async |slug: &str, cookie: String, rota: &str| {
        b.pede_cru(slug, Some(&cookie), "GET", rota, None).await.0
    };
    // O token de uma no cookie da outra, dos dois lados.
    assert_eq!(sem("lumiar", format!("silvea_sessao={valor}"), "/eu").await, S::UNAUTHORIZED);
    assert_eq!(sem("lumiar", c.clone(), "/eu").await, S::UNAUTHORIZED);
    assert_eq!(
        sem("painel", format!("silvea_plataforma={da_clinica}"), "/plataforma/clinicas").await,
        S::UNAUTHORIZED
    );
    assert_eq!(
        sem("painel", format!("silvea_sessao={da_clinica}"), "/plataforma/clinicas").await,
        S::UNAUTHORIZED
    );
    // Cada rota no endereço da outra não existe, mesmo com a sessão certa.
    for rota in [
        "/plataforma/eu",
        "/plataforma/clinicas",
        "/plataforma/planos",
        "/plataforma/historico",
        "/plataforma/recursos",
        "/plataforma/recursos/estoque",
        "/plataforma/cobranca",
        "/plataforma/equipe",
        "/plataforma/comunicados",
        "/plataforma/sistema",
        "/plataforma/resumo",
        "/plataforma/medidas",
        "/plataforma/medidas?periodo=7d",
        "/plataforma/rotas",
        "/plataforma/rotas/uma?rota=GET%20/eu",
        "/plataforma/saude",
        "/plataforma/uso",
        "/plataforma/senhas-divididas",
        "/plataforma/erros",
        "/plataforma/registros",
        "/plataforma/incidentes",
        "/plataforma/canais",
        "/plataforma/historico/conferir",
        "/plataforma/seguranca",
        "/plataforma/chaves",
    ] {
        assert_eq!(sem("lumiar", c.clone(), rota).await, S::NOT_FOUND, "{rota}");
        assert_eq!(sem("painel", c.clone(), rota).await, S::OK, "{rota}");
    }
    assert_eq!(sem("painel", format!("silvea_sessao={da_clinica}"), "/eu").await, S::NOT_FOUND);
    let sair = b.pede_cru("painel", Some(&c), "POST", "/plataforma/sair", None).await;
    assert_eq!(sair.0, S::NO_CONTENT);
    assert_eq!(sem("painel", c, "/plataforma/eu").await, S::UNAUTHORIZED);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn senha_errada_prende_e_pessoa_cortada_cai(dono: PgPool) {
    let b = banca(dono).await;
    let c = entra(&b).await;
    let tenta = async |email: &str, senha: &str| {
        let v = json!({ "email": email, "senha": senha });
        let (st, _, r) = b.pede_cru("painel", None, "POST", "/plataforma/entrar", Some(v)).await;
        (st, codigo(&r).to_owned())
    };
    for email in ["sofia@silvea.exemplo", "ninguem@silvea.exemplo"] {
        for _ in 0..5 {
            assert_eq!(tenta(email, "errada").await, (S::UNPROCESSABLE_ENTITY, "entrada_errada".into()));
        }
        assert_eq!(tenta(email, SENHA).await.0, S::TOO_MANY_REQUESTS, "{email}");
    }
    // Quem já estava dentro continua, até ser cortado.
    assert_eq!(b.pede_cru("painel", Some(&c), "GET", "/plataforma/eu", None).await.0, S::OK);
    sqlx::query("update plataforma_usuarios set ativo = false").execute(&b.dono).await.unwrap();
    assert_eq!(b.pede_cru("painel", Some(&c), "GET", "/plataforma/eu", None).await.0, S::UNAUTHORIZED);
}

/// Consulta de verdade com o papel da plataforma, em toda tabela que existe. Tabela nova já entra aqui sozinha.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn papel_da_plataforma_nao_le_a_clinica(dono: PgPool) {
    let b = banca(dono).await;
    let tabelas: Vec<String> = sqlx::query_scalar(
        "select c.oid::regclass::text collate \"C\" from pg_class c join pg_namespace n on n.oid = c.relnamespace \
         where n.nspname = 'public' and c.relkind in ('r','p','v','m') order by 1",
    )
    .fetch_all(&b.dono)
    .await
    .unwrap();
    let mut con = b.dono.acquire().await.unwrap();
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "set role silvea_plataforma; set app.clinica = '{}'",
        b.casas[0].id
    )))
    .execute(&mut *con)
    .await
    .unwrap();
    let mut le = vec![];
    for t in &tabelas {
        if sqlx::query(sqlx::AssertSqlSafe(format!("select 1 from {t} limit 1")))
            .fetch_optional(&mut *con)
            .await
            .is_ok()
        {
            le.push(t.as_str());
        }
    }
    let espera = [
        // O número, o nome e o dia de cada mudança do banco.
        "_sqlx_migrations",
        // A abertura de clínicas é do painel: quem abriu o link e em que passo parou, nunca paciente.
        "abertura_contas",
        "abertura_convites",
        "abertura_interesses",
        "abertura_pedidos",
        "abertura_porta",
        "abertura_visitas",
        // Quantos computadores por dia, sem dizer de quem.
        "acessos_juntos",
        "ajuda_chamados",
        "ajuda_mensagens",
        "assinatura_aumentos",
        "assinatura_avisos",
        "assinatura_devolucoes",
        "assinatura_faturas",
        "assinatura_mudancas",
        "assinatura_notas",
        "assinatura_tentativas",
        "assinaturas",
        // O tipo de sistema, escolhido na venda. É configuração do contrato: não diz nada de paciente.
        "clinica_areas",
        "clinicas",
        "comunicados",
        "contratos",
        "cupom_usos",
        "cupons",
        "ligacoes",
        "ligacoes_avisos",
        "ligacoes_calendarios",
        "ligacoes_chaves",
        "ligacoes_contas",
        "ligacoes_em_uso",
        "ligacoes_entregas",
        "ligacoes_paradas",
        "ligacoes_registro",
        "limites_clinica",
        "planos",
        "plataforma_afazeres",
        "plataforma_canais",
        "plataforma_chaves",
        "plataforma_dias",
        "plataforma_entradas",
        "plataforma_envios",
        "plataforma_erros",
        "plataforma_erros_clinicas",
        "plataforma_erros_horas",
        "plataforma_falhas",
        "plataforma_fatores",
        "plataforma_faturas",
        "plataforma_gastos",
        "plataforma_historico",
        "plataforma_incidentes",
        "plataforma_incidentes_notas",
        "plataforma_maquina",
        "plataforma_marcas",
        "plataforma_passes",
        "plataforma_provedores",
        "plataforma_pulsos",
        "plataforma_receita",
        "plataforma_registros",
        "plataforma_regras",
        "plataforma_reservas",
        "plataforma_rotas_horas",
        "plataforma_saude_dias",
        "plataforma_sessoes",
        "plataforma_tarefas",
        "plataforma_uso_dias",
        "plataforma_uso_horas",
        "plataforma_usuarios",
        // As três respostas da abertura, o dia em que a clínica abriu e se ela quer as cartas. Nada de paciente.
        "primeiros_passos",
        "receita_passos",
        "recursos",
        "recursos_clinica",
        "recursos_pedidos",
        // Nome, conselho e número de quem atende, para conferir no site do conselho. Nada de paciente.
        "registros_a_conferir",
        "silvea_dados",
        "site_banners",
    ];
    assert_eq!(le, espera);
    assert!(tabelas.len() > 40, "a lista precisa ser a de verdade: {}", tabelas.len());
    for sql in [
        "update clinicas set nome = 'x'",
        "delete from clinicas",
        "delete from contratos",
        "delete from clinica_areas",
        "select modulo from modulos_clinica",
        "insert into modulos_clinica (clinica_id, modulo, estado) select id, 'estoque', 'desligado' from clinicas",
        "update plataforma_historico set acao = 'x'",
        "delete from plataforma_historico",
        "update plataforma_usuarios set senha_hash = 'x'",
        "insert into usuarios (clinica_id, id, nome, email, cargo, senha_hash) select id, id, 'x', 'x@x', 'Gerencia', 'x' from clinicas",
        "select nome from usuarios",
        // Conta quantas pessoas usaram, sem saber quem.
        "select usuario_id from plataforma_uso_dias",
        "select usuario_id from acessos_juntos",
        "insert into acessos_juntos (clinica_id, usuario_id, dia, maior) select id, id, current_date, 2 from clinicas",
        "delete from acessos_juntos",
        "delete from plataforma_faturas",
        "delete from plataforma_incidentes",
        "delete from plataforma_chaves",
        "update plataforma_receita set para = 0",
        "delete from plataforma_receita",
        "delete from ajuda_mensagens",
        "select checksum from _sqlx_migrations",
        // Das ligações, contas e situação. Nunca o que passou, para onde, nem com que segredo.
        "select segredos from ligacoes",
        "select campos from ligacoes",
        "select nome from ligacoes_chaves",
        "select resumo from ligacoes_chaves",
        "select endereco from ligacoes_avisos",
        "select dica from ligacoes_avisos",
        "select dados from ligacoes_entregas",
        "select alvo_id from ligacoes_entregas",
        "insert into plataforma_maquina (nome, numero) values ('disco_total_mb', 1)",
    ] {
        assert!(sqlx::raw_sql(sql).execute(&mut *con).await.is_err(), "{sql}");
    }
    sqlx::raw_sql("reset role").execute(&mut *con).await.unwrap();
    // As únicas funções que passam por cima da separação e que ela pode chamar.
    let f: Vec<String> = sqlx::query_scalar(
        "select p.proname::text from pg_proc p join pg_namespace n on n.oid = p.pronamespace \
         where n.nspname = 'public' and p.prosecdef and p.prorettype <> 'trigger'::regtype \
           and has_function_privilege('silvea_plataforma', p.oid, 'execute') order by 1",
    )
    .fetch_all(&mut *con)
    .await
    .unwrap();
    assert_eq!(
        f,
        [
            "abre_clinica",
            // O sinal de senha dividida: uma mostra só a conta por clínica, a outra olha as sessões e anota.
            "acessos_juntos_das_clinicas",
            "anota_acessos_juntos",
            // Os registros de acesso que a lei manda guardar: põe e apaga o que venceu, sem ler.
            "apaga_acessos",
            "avisa_da_silvea",
            // Os e-mails da abertura: põem na fila para o endereço já cadastrado, sem devolver nada da clínica.
            "avisa_o_endereco",
            // A carta da mensalidade a quem paga, com o valor e o dia. Não devolve nada.
            "avisa_que_abriu",
            "avisa_que_falta_pagar",
            "avisa_quem_paga",
            "aviso_falhou",
            "aviso_resolvido",
            "avisos_na_vez",
            "cancela_espera_de_pin",
            // Em que passo a clínica parou, para a carta cair na tela certa. Responde só o nome do passo.
            "carta_da_chegada",
            "chegada_das_clinicas",
            // As três respostas, o passo e há quanto tempo ninguém mexe. Nunca quem, nem o que foi escrito.
            "chegada_por_dentro",
            "contas_das_clinicas",
            "correio_esperando",
            "correio_falhou",
            // Só diz se há quem mande e-mail.
            "correio_ligado",
            "correio_na_vez",
            "correio_saiu",
            "correio_sela",
            // O e-mail errado na compra: troca o de quem comprou, nunca o de quem atende. Responde só o endereço de antes.
            "corrige_email",
            "esperas_de_pin",
            "estado_da_replica",
            // Tira do desfazer o que passou do prazo. Responde só quantos.
            "esvazia_passos",
            // Fecha na agenda os feriados nacionais do ano que virou. Responde só quantas clínicas ficaram sem.
            "feriados_de_cada_ano",
            "filas_das_clinicas",
            "guarda_acessos",
            "ia_das_clinicas",
            // A carta que deixou de ser verdade não sai. Não devolve nada.
            "larga_carta_de_quem_paga",
            "liga_modulos",
            "limites_das_clinicas",
            "limpa_avisos",
            // Guarda o link que confirma o e-mail. Responde só se coube.
            "link_do_email",
            "modulos_das_clinicas",
            // Quantos da gerência já receberam o aviso do preço novo. Responde só quantos.
            "preco_avisado",
            "prepara_avisos",
            // Põe na fila a carta para quem abriu a clínica, sem devolver nada.
            "prepara_cartas_da_chegada",
            "prepara_clinica",
            // Nome e e-mail de quem comprou a Silvea, uma pessoa só, para o recibo e a correção. Nada de paciente.
            "quem_comprou",
            "repete_passe",
            // Guarda as três respostas da abertura, sem devolver nada.
            "responde_a_chegada",
            // Clínica que nunca pagou, e por isso nunca entrou: avisa e solta o endereço dela. Responde qual era.
            "solta_enderecos",
            "uso_da_clinica"
        ]
    );
    // E o caminho contrário: o papel das clínicas não alcança nada da plataforma.
    let mut tx = b.app.tx_da_clinica(b.casas[0].id).await.unwrap();
    assert!(sqlx::query("select * from plataforma_usuarios").fetch_optional(&mut *tx).await.is_err());
    let mut tx = b.app.tx_da_clinica(b.casas[0].id).await.unwrap();
    assert!(
        sqlx::query("select uso_da_clinica($1)").bind(b.casas[1].id).fetch_optional(&mut *tx).await.is_err()
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn segundo_fator_e_para_todos(dono: PgPool) {
    // O código muda a cada 30 segundos. Virando no meio do teste, o "mesmo código" seria outro, e valeria.
    let seg = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() % 30;
    if seg > 20 {
        std::thread::sleep(std::time::Duration::from_secs(30 - seg));
    }
    let b = banca(dono).await;
    let (_, r, segredo) = liga(&b).await;
    let reservas = r["reservas"].as_array().unwrap().clone();
    assert_eq!((reservas.len(), &r["restam"]), (10, &json!(10)));

    let p = senha_certa(&b).await;
    assert_eq!(p["falta"], "codigo");
    let pede = async |rota: &str, c: Value| b.pede_cru("painel", None, "POST", rota, Some(c)).await;
    // Já ligado: a senha sozinha não troca o segredo de ninguém.
    let (st, _, v) = pede("/plataforma/entrar/ligar", json!({ "passe": p["passe"] })).await;
    assert_eq!((st, codigo(&v)), (S::CONFLICT, "fator_ligado"));
    // O código que ligou não entra de novo.
    let (st, _, v) = com_codigo(&b, &p["passe"], &codigo_de(&segredo, 0)).await;
    assert_eq!((st, codigo(&v)), (S::UNPROCESSABLE_ENTITY, "codigo_errado"));
    // Reserva entra uma vez.
    let (st, _, v) = com_codigo(&b, &p["passe"], reservas[0].as_str().unwrap()).await;
    assert_eq!((st, &v["restam"], &v["reservas"]), (S::OK, &json!(9), &Value::Null));
    let (st, _, v) = com_codigo(&b, &p["passe"], reservas[1].as_str().unwrap()).await;
    assert_eq!((st, codigo(&v)), (S::UNPROCESSABLE_ENTITY, "passe_vencido"), "o passe já serviu");
    let p = senha_certa(&b).await;
    let mut l = vec![];
    for _ in 0..6 {
        l.push(com_codigo(&b, &p["passe"], reservas[0].as_str().unwrap()).await.0);
    }
    let errado = S::UNPROCESSABLE_ENTITY;
    let preso = S::TOO_MANY_REQUESTS;
    assert_eq!(l, [errado, errado, errado, errado, preso, preso]);
    // Preso, nem o certo entra.
    assert_eq!(com_codigo(&b, &p["passe"], reservas[1].as_str().unwrap()).await.0, preso);
    assert_eq!(com_codigo(&b, &json!("x"), "123456").await.0, errado);
    assert_eq!(
        b.pede_com(
            "lumiar",
            None,
            "POST",
            "/plataforma/entrar/codigo",
            Some(json!({ "passe": "x", "codigo": "1" }))
        )
        .await
        .0,
        S::NOT_FOUND
    );
    let guardado: Vec<u8> =
        sqlx::query_scalar("select segredo from plataforma_fatores").fetch_one(&b.dono).await.unwrap();
    assert!(
        guardado.len() > 40
            && !guardado.windows(4).any(|j| segredo.as_str().unwrap().as_bytes().starts_with(j))
    );
}

fn acha<'a>(l: &'a Value, campo: &str, vale: &str) -> &'a Value {
    l.as_array().unwrap().iter().find(|x| x[campo] == vale).unwrap_or(&Value::Null)
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn liga_e_desliga_por_clinica(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    let c = entra(&b).await;
    let g = Cargo::Gerencia;
    let pede = async |metodo: &str, rota: &str, corpo: Option<Value>| {
        let (st, _, v) = b.pede_cru("painel", Some(&c), metodo, rota, corpo).await;
        (st, v)
    };
    // O que a clínica vê: o estado e o porquê.
    let ve = async |n: usize, m: &str| {
        let r = b.pede(n, g, "GET", "/modulos", None).await.1;
        let x = acha(&r["itens"], "id", m).clone();
        (x["estado"].as_str().unwrap().to_owned(), x["fora"].clone())
    };
    let plano = |e: &str| (e.to_owned(), Value::Null);
    let da = format!("/plataforma/clinicas/{}/recursos", b.casas[0].id);
    assert_eq!(ve(0, "estoque").await, plano("ligado"));

    // Tirar vale na hora, sem esperar a memória vencer, e só naquela clínica.
    let (st, r) = pede("PUT", &format!("{da}/estoque"), Some(json!({ "versao": 0, "estado": "fora" }))).await;
    let x = acha(&r["itens"], "id", "estoque");
    assert_eq!(
        (st, &x["usa"], &x["fora"], &x["excecao"]),
        (S::OK, &json!(false), &json!("plano"), &json!("fora"))
    );
    assert_eq!(ve(0, "estoque").await, ("desligado".into(), json!("plano")));
    assert_eq!(ve(1, "estoque").await, plano("ligado"));
    // Recurso de outra profissão não se dá nem se tira: muda o tipo da clínica antes.
    for estado in ["ligado", "fora"] {
        let r =
            pede("PUT", &format!("{da}/internacao"), Some(json!({ "versao": 0, "estado": estado }))).await;
        assert_eq!((r.0, codigo(&r.1)), (S::CONFLICT, "de_outra_area"));
    }
    let liga = json!({ "versao": 0, "estado": "ligado", "cargos": [], "usuarios": [], "porcentagem": 100 });
    let r = b.pede(0, g, "PUT", "/modulos/estoque", Some(liga.clone())).await;
    assert_eq!((r.0, codigo(&r.1)), (S::CONFLICT, "fora_do_plano"), "a gerência não passa por cima");

    // A gerência pede, a Silvea empresta por uns dias, e o pedido fica respondido.
    let pedir = async |quem, m: &str| b.pede(0, quem, "POST", &format!("/modulos/{m}/pedir"), None).await;
    assert_eq!(pedir(Cargo::Recepcao, "estoque").await.0, S::FORBIDDEN);
    assert_eq!(codigo(&pedir(g, "recados").await.1), "ja_alcanca");
    for _ in 0..2 {
        assert_eq!(pedir(g, "estoque").await.0, S::NO_CONTENT, "pedir de novo não muda nada");
    }
    let r = pede("GET", "/plataforma/recursos", None).await.1;
    let x = acha(&r["itens"], "id", "estoque");
    assert_eq!((&x["pediram"], x["mapa"].as_str().unwrap().len()), (&json!(1), b.casas.len()), "{x}");
    assert!(x["mapa"].as_str().unwrap().contains('f') && x["mapa"].as_str().unwrap().contains('u'));
    let ate = time::OffsetDateTime::now_utc().date() + time::Duration::days(14);
    let empresta = json!({ "versao": 1, "estado": "ligado", "ate": ate.to_string() });
    let r = pede("PUT", &format!("{da}/estoque"), Some(empresta.clone())).await.1;
    let x = acha(&r["itens"], "id", "estoque");
    assert_eq!((&x["usa"], &x["ate"], &x["pediu"]), (&json!(true), &json!(ate.to_string()), &Value::Null));
    assert_eq!(pede("PUT", &format!("{da}/estoque"), Some(empresta)).await.0, S::CONFLICT, "versão antiga");
    assert_eq!(ve(0, "estoque").await, plano("ligado"));
    let l = pede("GET", "/plataforma/clinicas", None).await.1;
    assert!(l["itens"].as_array().unwrap().iter().any(|c| c["experimenta"][0]["modulo"] == "estoque"), "{l}");
    // O prazo passou: volta a valer o plano, sem ninguém fazer nada.
    sqlx::query("update recursos_clinica set ate = current_date - 3").execute(&b.dono).await.unwrap();
    sqlx::query("update planos set fora = '{estoque}'").execute(&b.dono).await.unwrap();
    b.app.esquece_modulos_de_todas();
    assert_eq!(ve(0, "estoque").await, ("desligado".into(), json!("plano")));
    sqlx::query("update planos set fora = '{}'").execute(&b.dono).await.unwrap();

    // Dar o que vem desligado já entrega ligado, com aquilo de que depende.
    let r = pede("PUT", &format!("{da}/infusao"), Some(json!({ "versao": 0, "estado": "ligado" }))).await.1;
    assert_eq!(acha(&r["itens"], "id", "infusao")["usa"], true);
    assert_eq!(ve(0, "infusao").await, plano("ligado"));
    // E a gerência continua podendo desligar o que ganhou.
    let mut desliga = liga.clone();
    desliga["estado"] = json!("desligado");
    let r = b.pede(0, g, "PUT", "/modulos/infusao", Some(desliga)).await;
    assert_eq!(r.0, S::OK, "{}", r.1);
    assert_eq!(ve(0, "infusao").await, plano("desligado"));

    // Parar em todas vence a exceção, pede motivo, e a clínica lê o motivo.
    let para = |motivo: Option<&str>, v| json!({ "versao": v, "alcance": "nenhuma", "motivo": motivo });
    let r = pede("PUT", "/plataforma/recursos/recados", Some(para(None, 0))).await;
    assert_eq!(codigo(&r.1), "falta_motivo");
    let r = pede("PUT", "/plataforma/recursos/recados", Some(para(Some("Conserto até amanhã."), 0))).await.1;
    assert!(r["clinicas"].as_array().unwrap().iter().all(|c| c["fora"] == "parado"), "{r}");
    assert_eq!(ve(1, "recados").await, ("desligado".into(), json!("parado")));
    let r = b.pede(1, g, "GET", "/modulos", None).await.1;
    assert_eq!(r["motivos"]["recados"], "Conserto até amanhã.");
    assert_eq!(codigo(&b.pede(1, g, "PUT", "/modulos/recados", Some(liga)).await.1), "parado");
    // Aos poucos: entra quem está abaixo da porcentagem, e o painel mostra quem é.
    let r = pede(
        "PUT",
        "/plataforma/recursos/recados",
        Some(json!({ "versao": 1, "alcance": "parte", "porcentagem": 50 })),
    )
    .await
    .1;
    for c in r["clinicas"].as_array().unwrap() {
        assert_eq!(c["usa"].as_bool().unwrap(), c["lugar"].as_i64().unwrap() < 50, "{c}");
    }
    assert_eq!(
        codigo(&pede("PUT", "/plataforma/recursos/agenda", Some(para(Some("x y z"), 0))).await.1),
        "fixo"
    );
    let r =
        pede("PUT", "/plataforma/recursos/recados", Some(json!({ "versao": 2, "alcance": "todas" }))).await;
    assert_eq!((r.0, &r.1["motivo"]), (S::OK, &Value::Null));
    assert_eq!(ve(1, "recados").await, plano("ligado"));
    let h = pede("GET", "/plataforma/historico", None).await.1;
    assert!(
        h["itens"].as_array().unwrap().iter().filter(|x| x["acao"] == "mudou_recurso").count() == 3,
        "{h}"
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cobra_avisa_e_cuida_da_equipe(dono: PgPool) {
    let seg = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() % 30;
    if seg > 20 {
        std::thread::sleep(std::time::Duration::from_secs(30 - seg));
    }
    let b = banca(dono).await;
    contrata(&b).await;
    let (c, _, segredo) = liga(&b).await;
    let pede = async |metodo: &str, rota: &str, corpo: Option<Value>| {
        let (st, _, v) = b.pede_cru("painel", Some(&c), metodo, rota, corpo).await;
        (st, v)
    };
    let id = b.casas[0].id;
    // Contrato: valor combinado, dia, contato. Em branco limpa, e negativo volta ao preço do plano.
    let rota = format!("/plataforma/clinicas/{id}");
    let muda = async |v: Value| pede("PATCH", &rota, Some(v)).await;
    let r = muda(json!({ "versao": 1, "valor": 99_00, "dia_vence": 5, "telefone": "(21) 99999-0000", "email": "a@b.c" })).await.1;
    assert_eq!(
        (&r["valor"], &r["dia_vence"], &r["telefone"]),
        (&json!(9900), &json!(5), &json!("21999990000")),
        "{r}"
    );
    assert_eq!(codigo(&muda(json!({ "versao": 2, "dia_vence": 30 })).await.1), "dia_invalido");
    assert_eq!(codigo(&muda(json!({ "versao": 2, "telefone": "12" })).await.1), "telefone_invalido");
    let mes = pede("GET", "/plataforma/cobranca", None).await.1;
    let dela = acha(&mes["itens"], "id", &id.to_string());
    assert_eq!(
        (&dela["valor"], &dela["situacao"], &dela["combinado"]),
        (&json!(9900), &json!("aberta"), &json!(true)),
        "{mes}"
    );
    let fatura = format!("/plataforma/cobranca/{id}/{}", &mes["mes"].as_str().unwrap()[..7]);
    let paga = json!({ "versao": 0, "situacao": "paga", "valor": 9900, "como": "Pix" });
    // Receber nada não é receber: sem dinheiro, ou fica em aberto ou se perdoa.
    let nada = json!({ "versao": 0, "situacao": "paga", "valor": 0, "como": "Pix" });
    assert_eq!(codigo(&pede("PUT", &fatura, Some(nada)).await.1), "nada_entrou");
    let r = pede("PUT", &fatura, Some(paga.clone())).await;
    assert_eq!((r.0, &r.1["em"], &r.1["versao"]), (S::OK, &mes["hoje"], &json!(1)), "{}", r.1);
    assert_eq!(pede("PUT", &fatura, Some(paga)).await.0, S::CONFLICT, "não marca duas vezes");
    let m = pede("GET", "/plataforma/cobranca", None).await.1;
    assert_eq!(m["meses"][5]["recebido"], 9900);
    // A lista e a ficha dizem se ela está em dia, sem abrir as mensalidades.
    let em_dia = async || {
        let l = pede("GET", "/plataforma/clinicas", None).await.1;
        acha(&l["itens"], "id", &id.to_string())["em_dia"].clone()
    };
    let d = em_dia().await;
    assert_eq!(
        (&d["mes"]["situacao"], &d["mes"]["em"], &d["antes"]),
        (&json!("paga"), &mes["hoje"], &Value::Null),
        "{d}"
    );
    sqlx::query(
        "insert into plataforma_faturas (clinica_id, mes, valor, situacao) \
         values ($1, (date_trunc('month', now() at time zone 'America/Sao_Paulo') - interval '1 month')::date, 9900, 'aberta')",
    )
    .bind(id)
    .execute(&b.dono)
    .await
    .unwrap();
    let d = em_dia().await;
    assert_eq!(
        (&d["antes"]["meses"], &d["antes"]["valor"], &d["sozinha"]),
        (&json!(1), &json!(9900), &json!(false)),
        "{d}"
    );
    sqlx::query("delete from plataforma_faturas where situacao = 'aberta'").execute(&b.dono).await.unwrap();
    // Mudar o combinado não muda o que já foi pago.
    muda(json!({ "versao": 2, "valor": -1 })).await;
    let m = pede("GET", "/plataforma/cobranca", None).await.1;
    assert_eq!(acha(&m["itens"], "id", &id.to_string())["valor"], 9900);
    let desfaz = json!({ "versao": 1, "situacao": "aberta", "valor": 9900 });
    assert_eq!(pede("PUT", &fatura, Some(desfaz)).await.1["em"], Value::Null);
    let futuro = json!({ "versao": 2, "situacao": "paga", "valor": 1, "em": "2999-01-01" });
    assert_eq!(codigo(&pede("PUT", &fatura, Some(futuro)).await.1), "dia_futuro");
    let nada = format!("/plataforma/cobranca/{}/2026-12", novo_id());
    assert_eq!(
        pede("PUT", &nada, Some(json!({ "versao": 0, "situacao": "perdoada", "valor": 1 }))).await.0,
        S::NOT_FOUND
    );

    // Plano: o que sai dele sai da clínica, e a base não sai.
    let p = pede("GET", "/plataforma/planos", None).await.1["itens"][0].clone();
    let do_plano = format!("/plataforma/planos/{}", p["id"].as_str().unwrap());
    let mut novo = p.clone();
    novo["quem_ja_esta"] = json!("muda");
    novo["fora"] = json!(["estoque", "agenda"]);
    assert_eq!(codigo(&pede("PUT", &do_plano, Some(novo.clone())).await.1), "recurso_da_base");
    novo["fora"] = json!(["estoque"]);
    assert_eq!(pede("PUT", &do_plano, Some(novo.clone())).await.1["fora"], json!(["estoque"]));
    assert_eq!(pede("PUT", &do_plano, Some(novo)).await.0, S::CONFLICT);

    // Recado: a clínica vê na hora, some ao recolher, e o de uma clínica não chega à outra.
    let ve = async |n: usize| {
        b.pede(n, Cargo::Recepcao, "GET", "/comunicados", None).await.1["itens"].as_array().unwrap().len()
    };
    let amanha = (time::OffsetDateTime::now_utc() + time::Duration::days(1))
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap();
    let r = pede(
        "POST",
        "/plataforma/comunicados",
        Some(json!({ "texto": "Hoje às 23h o sistema para por 10 minutos.", "ate": amanha })),
    )
    .await;
    assert_eq!((r.0, ve(0).await, ve(1).await), (S::CREATED, 1, 1), "{}", r.1);
    let so = json!({ "texto": "Só para vocês.", "ate": amanha, "clinica_id": id });
    pede("POST", "/plataforma/comunicados", Some(so)).await;
    assert_eq!((ve(0).await, ve(1).await), (2, 1));
    let recolhe = format!("/plataforma/comunicados/{}/recolher", r.1["id"].as_str().unwrap());
    assert_eq!(pede("POST", &recolhe, None).await.0, S::NO_CONTENT);
    assert_eq!((ve(0).await, ve(1).await), (1, 0));
    assert_eq!(
        pede(
            "POST",
            &format!("/plataforma/clinicas/{id}/anotar"),
            Some(json!({ "texto": "Ligar em janeiro." }))
        )
        .await
        .0,
        S::NO_CONTENT
    );

    // Equipe: sem o código não entra ninguém, e ninguém corta o próprio acesso.
    let nova = |codigo: &str| {
        Some(
            json!({ "nome": "Ari Lopes", "email": "ari@silvea.exemplo", "papel": "leitura", "codigo": codigo }),
        )
    };
    let r = pede("POST", "/plataforma/equipe", nova("000000")).await;
    assert!(!r.0.is_success(), "{}", r.1);
    let r = pede("POST", "/plataforma/equipe", nova(&codigo_de(&segredo, 1))).await;
    assert_eq!((r.0, r.1["senha_inicial"].as_str().unwrap().len()), (S::CREATED, 19), "{}", r.1);
    let l = pede("GET", "/plataforma/equipe", None).await.1;
    let eu = acha(&l["itens"], "nome", "Sofia Lins")["id"].as_str().unwrap().to_owned();
    assert_eq!(acha(&l["itens"], "nome", "Ari Lopes")["com_fator"], false);
    let r =
        pede("PATCH", &format!("/plataforma/equipe/{eu}"), Some(json!({ "ativo": false, "codigo": "1" })))
            .await;
    assert_eq!(codigo(&r.1), "proprio_acesso");
    let login = json!({ "email": "ari@silvea.exemplo", "senha": r.1 });
    assert_ne!(b.pede_cru("painel", None, "POST", "/plataforma/entrar", Some(login)).await.0, S::OK);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn conta_a_saude_sem_saber_de_quem(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    let c = entra(&b).await;
    for _ in 0..6 {
        b.pede(0, Cargo::Gerencia, "GET", "/quebra/segredo-do-paciente", None).await;
        b.pede(0, Cargo::Recepcao, "GET", "/eu", None).await;
    }
    plataforma::bate_ja(&b.app).await.unwrap();
    b.pede(1, Cargo::Recepcao, "GET", "/eu", None).await;
    plataforma::bate_ja(&b.app).await.unwrap();
    sqlx::query("insert into plataforma_marcas (nome, certo, quando) values ('copia', true, now() - interval '3 days')")
        .execute(&b.dono).await.unwrap();
    let (st, _, r) = b.pede_cru("painel", Some(&c), "GET", "/plataforma/sistema", None).await;
    assert_eq!(st, S::OK, "{r}");
    assert_eq!(r["servidores"].as_array().unwrap().len(), 1);
    assert_eq!(
        (&r["falhas"][0]["rota"], &r["falhas"][0]["quantas"]),
        (&json!("GET /quebra/{id}"), &json!(6))
    );
    assert!(!r.to_string().contains("segredo-do-paciente"));
    let casa = acha(&r["movimento"], "id", &b.casas[0].id.to_string());
    assert_eq!(
        (&casa["pedidos"], &casa["falhas"], &casa["pessoas"], &casa["agora"]),
        (&json!(12), &json!(6), &json!(2), &json!(true)),
        "{r}"
    );
    let linha = r["linha"].as_array().unwrap();
    assert_eq!(linha.iter().map(|t| t["falhas"].as_i64().unwrap()).sum::<i64>(), 6);
    assert!(linha.iter().all(|t| (1..=288).contains(&t["i"].as_i64().unwrap())));
    let titulos: Vec<&str> =
        r["alertas"].as_array().unwrap().iter().map(|a| a["titulo"].as_str().unwrap()).collect();
    assert_eq!(
        titulos,
        ["Muitos pedidos falhando", "Sem cópia nova fora da máquina", "Erro novo, 6 vezes até agora"]
    );
    let l = b.pede_cru("painel", Some(&c), "GET", "/plataforma/clinicas", None).await.2;
    assert_eq!(acha(&l["itens"], "id", &b.casas[0].id.to_string())["uso"][13], 2, "{l}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_tipo_de_sistema_nasce_na_venda(dono: PgPool) {
    let b = banca(dono).await;
    let c = entra(&b).await;
    let pede = async |metodo: &str, rota: &str, corpo: Option<Value>| {
        let (st, _, v) = b.pede_cru("painel", Some(&c), metodo, rota, corpo).await;
        (st, v)
    };
    let l = pede("GET", "/plataforma/areas", None).await.1;
    assert_eq!(l["itens"].as_array().unwrap().len(), nucleo::areas::AREAS.len());
    assert!(l["itens"][0]["modulos"].is_array() && l["itens"][0]["texto"].is_string(), "{l}");

    for (areas, cod) in
        [(json!(null), "sem_area"), (json!([]), "sem_area"), (json!(["astrologia"]), "area_desconhecida")]
    {
        let mut n = nova("ipe");
        if areas.is_null() {
            n.as_object_mut().unwrap().remove("areas");
        } else {
            n["areas"] = areas;
        }
        let r = pede("POST", "/plataforma/clinicas", Some(n)).await;
        assert_eq!((r.0, codigo(&r.1)), (S::UNPROCESSABLE_ENTITY, cod));
    }
    assert_eq!(b.pede_com("ipe", None, "GET", "/clinica", None).await.0, S::NOT_FOUND);

    // O plano não leva a anotação sigilosa: a venda fica sabendo na hora, e o resto da área já nasce ligado.
    sqlx::query("update planos set fora = fora || '{nota_sigilosa}' where id = 'essencial' and not 'nota_sigilosa' = any(fora)")
        .execute(&b.dono)
        .await
        .unwrap();
    let mut n = nova("ipe");
    n["areas"] = json!(["psicologia", "nutricao", "psicologia"]);
    n["jeito"] = json!("dupla");
    assert_eq!(codigo(&pede("POST", "/plataforma/clinicas", Some(n.clone())).await.1), "jeito_desconhecido");
    n["jeito"] = json!("sozinho");
    let (st, r) = pede("POST", "/plataforma/clinicas", Some(n.clone())).await;
    assert_eq!(st, S::CREATED, "{r}");
    assert_eq!(r["areas"], json!({ "ids": ["psicologia", "nutricao"], "jeito": "sozinho", "versao": 1 }));
    assert!(r["fora"].as_array().unwrap().contains(&json!("nota_sigilosa")), "{r}");
    let usa = |r: &Value, m: &str| r["modulos"].as_array().unwrap().contains(&json!(m));
    assert!(usa(&r, "sessoes_fisio") && usa(&r, "nutricao") && !usa(&r, "nota_sigilosa"), "{r}");
    let r = pede("POST", "/plataforma/clinicas", Some(n)).await.1;
    assert!(r["fora"].as_array().unwrap().contains(&json!("nota_sigilosa")), "repetir diz o mesmo: {r}");

    // A primeira pessoa da clínica abre o sistema já na área dela.
    let login = json!({ "email": "lia@ipe.exemplo", "senha": r["senha_inicial"] });
    let (_, h, _) = b.pede_cru("ipe", None, "POST", "/entrar", Some(login)).await;
    let lia = h["set-cookie"].to_str().unwrap().split(';').next().unwrap().to_owned();
    let eu = b.pede_cru("ipe", Some(&lia), "GET", "/eu", None).await.2;
    assert_eq!(
        (&eu["area"], &eu["areas"], &eu["jeito"]),
        (&json!("psicologia"), &json!(["psicologia", "nutricao"]), &json!("sozinho")),
        "{eu}"
    );

    let quantas = async |area: &str| {
        let l = pede("GET", &format!("/plataforma/clinicas?area={area}"), None).await.1;
        l["itens"].as_array().unwrap().len()
    };
    assert_eq!((quantas("nutricao").await, quantas("medica").await), (1, 0));
    contrata_as_antigas(&b).await;
    assert_eq!(quantas("medica").await, 2, "clínica antiga, sem escolha, é médica");
    assert_eq!(codigo(&pede("GET", "/plataforma/clinicas?area=x", None).await.1), "area_desconhecida");
}

/// O que a clínica tem na lista de atendimentos, na ordem da tela, sem o id.
async fn atendimentos(b: &apoio::Banca, slug: &str) -> Vec<Value> {
    sqlx::query_scalar(
        "select to_jsonb(t) - '{clinica_id,id,versao}'::text[] from tipos_atendimento t join clinicas c on c.id = t.clinica_id \
         where c.slug = $1 order by t.ordem",
    )
    .bind(slug)
    .fetch_all(&b.dono)
    .await
    .unwrap()
}

/// A clínica nova nasce pronta para a profissão: os atendimentos dela, sem preço, e os módulos ligados.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cada_profissao_nasce_com_o_que_e_dela(dono: PgPool) {
    let b = banca(dono).await;
    let c = entra(&b).await;
    let pede = async |metodo: &str, rota: &str, corpo: Value| {
        let (st, _, r) = b.pede_cru("painel", Some(&c), metodo, rota, Some(corpo)).await;
        (st, r)
    };
    let igual_a_hoje = |t: &[Value]| {
        let l: Vec<_> =
            t.iter().map(|t| (t["nome"].as_str().unwrap(), &t["duracao_min"], &t["ordem"])).collect();
        assert_eq!(
            l,
            [
                ("Consulta", &json!(45), &json!(1)),
                ("Retorno", &json!(30), &json!(2)),
                ("Procedimento", &json!(30), &json!(3))
            ]
        );
        assert!(
            t.iter().all(|t| t["cor"].is_null() && t["retorno_dias"].is_null() && t["por_video"] == false)
        );
    };
    for a in nucleo::areas::AREAS {
        let slug = a.id.replace('_', "-");
        let mut n = nova(&slug);
        n["areas"] = json!([a.id]);
        let (st, r) = pede("POST", "/plataforma/clinicas", n).await;
        assert_eq!(st, S::CREATED, "{r}");
        let usa = r["modulos"].as_array().unwrap();
        assert!(a.modulos.iter().all(|m| usa.contains(&json!(m))) && r["fora"] == json!([]), "{}: {r}", a.id);

        let t = atendimentos(&b, &slug).await;
        assert!(
            t.iter().all(|t| t["preco"].is_null() && t["online"] == false && t["ativo"] == true),
            "{t:?}"
        );
        let do_banco: Vec<Value> = t
            .iter()
            .map(|t| {
                let mut o = json!({});
                for k in ["nome", "duracao_min", "cor", "retorno_dias", "por_video"] {
                    o[k] = t[k].clone();
                }
                o
            })
            .collect();
        assert_eq!(json!(do_banco), json!(a.tipos), "{}", a.id);
        if ["medica", "odonto"].contains(&a.id) {
            igual_a_hoje(&t);
        }
    }
    let videos: Vec<Value> = atendimentos(&b, "psicologia").await;
    assert_eq!((&videos[2]["nome"], &videos[2]["por_video"]), (&json!("Sessão por vídeo"), &json!(true)));

    // Duas áreas somam, e o nome das duas entra uma vez. Repetir o pedido não soma de novo.
    let mut n = nova("duas");
    n["areas"] = json!(["fisioterapia", "fono"]);
    let r = pede("POST", "/plataforma/clinicas", n.clone()).await.1;
    assert_eq!(pede("POST", "/plataforma/clinicas", n).await.0, S::CREATED);
    let antes = atendimentos(&b, "duas").await;
    let nomes: Vec<_> = antes.iter().map(|t| t["nome"].as_str().unwrap()).collect();
    assert_eq!(nomes, ["Avaliação", "Sessão de fisioterapia", "Reavaliação", "Sessão de fonoaudiologia"]);

    // Trocar a área depois liga os módulos e não mexe no que a clínica já arrumou.
    let rota = format!("/plataforma/clinicas/{}/areas", r["id"].as_str().unwrap());
    let (st, r) = pede("PUT", &rota, json!({ "areas": ["veterinaria"], "versao": 1 })).await;
    assert!(st == S::OK && r["ligou"].as_array().unwrap().contains(&json!("internacao")), "{r}");
    assert_eq!(atendimentos(&b, "duas").await, antes);

    // A versão no ar, que ainda chama sem a lista, segue como era.
    let id = novo_id();
    sqlx::query("insert into clinicas (id, slug, nome) values ($1, 'antiga', 'Antiga')")
        .bind(id)
        .execute(&b.dono)
        .await
        .unwrap();
    let mut con = b.dono.acquire().await.unwrap();
    sqlx::query("set role silvea_plataforma").execute(&mut *con).await.unwrap();
    let fez: bool =
        sqlx::query_scalar("select prepara_clinica($1, $2, 'Lia Fontes', 'lia@antiga.exemplo', 'x')")
            .bind(id)
            .bind(novo_id())
            .fetch_one(&mut *con)
            .await
            .unwrap();
    sqlx::query("reset role").execute(&mut *con).await.unwrap();
    assert!(fez);
    igual_a_hoje(&atendimentos(&b, "antiga").await);
}

async fn contrata_as_antigas(b: &apoio::Banca) {
    sqlx::query(
        "insert into contratos (clinica_id, plano_id, situacao, passo, responsavel) \
         select id, 'essencial', 'ativa', 5, 'Sofia Lins' from clinicas on conflict do nothing",
    )
    .execute(&b.dono)
    .await
    .unwrap();
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn mudar_o_tipo_muda_a_clinica_na_hora(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    let c = entra(&b).await;
    let id = b.casas[0].id;
    let muda = async |areas: Value, versao: i32| {
        let v = Some(json!({ "areas": areas, "versao": versao }));
        let (st, _, r) =
            b.pede_cru("painel", Some(&c), "PUT", &format!("/plataforma/clinicas/{id}/areas"), v).await;
        (st, r)
    };
    let eu = async |casa: usize| b.pede(casa, Cargo::Recepcao, "GET", "/eu", None).await.1;
    let tem = |v: &Value, m: &str| v["modulos"].as_array().unwrap().contains(&json!(m));
    assert_eq!(eu(0).await["area"], "medica");
    assert!(!tem(&eu(0).await, "veterinaria"));

    // A tela aberta na clínica ouve a mudança.
    let ouvinte = tokio::spawn(nucleo::eventos::ouve(b.app.clone()));
    let mut ouve = b.app.eventos.escuta(id);
    // O primeiro `recarregue` diz que o servidor já está ouvindo o banco.
    ouve.recv().await.unwrap();
    let (st, r) = muda(json!(["veterinaria"]), 0).await;
    assert_eq!((st, &r["areas"], &r["versao"]), (S::OK, &json!(["veterinaria"]), &json!(1)), "{r}");
    assert!(r["ligou"].as_array().unwrap().contains(&json!("internacao")) && r["fora"].is_array(), "{r}");
    let espera = tokio::time::timeout(std::time::Duration::from_secs(5), ouve.recv()).await.unwrap().unwrap();
    assert!(format!("{espera:?}").contains("modulos"), "{espera:?}");
    ouvinte.abort();
    let agora = eu(0).await;
    assert_eq!((&agora["area"], &agora["areas"]), (&json!("veterinaria"), &json!(["veterinaria"])));
    assert!(tem(&agora, "veterinaria") && tem(&agora, "internacao"), "vale no pedido seguinte: {agora}");
    assert_eq!(eu(1).await["area"], "medica", "só a que mudou");
    assert!(!tem(&eu(1).await, "veterinaria"));

    // O que era da outra profissão some na hora, sem apagar a escolha, e a versão velha não passa por cima.
    assert_eq!(codigo(&muda(json!(["nutricao"]), 0).await.1), "versao_antiga");
    let r = muda(json!(["nutricao"]), 1).await.1;
    assert_eq!((&r["versao"], &r["ligou"]), (&json!(2), &json!(["nutricao", "grupos", "empresas"])), "{r}");
    let agora = eu(0).await;
    assert!(!tem(&agora, "veterinaria") && !tem(&agora, "internacao") && tem(&agora, "nutricao"), "{agora}");
    assert_eq!(agora["area"], "nutricao");
    let guardado: i64 = sqlx::query_scalar(
        "select count(*) from modulos_clinica where clinica_id = $1 and modulo = 'veterinaria' and estado = 'ligado'",
    )
    .bind(id)
    .fetch_one(&b.dono)
    .await
    .unwrap();
    assert_eq!(guardado, 1, "voltou a ser veterinária, volta como estava");
    for (areas, cod) in [(json!([]), "sem_area"), (json!(["x"]), "area_desconhecida")] {
        assert_eq!(codigo(&muda(areas, 2).await.1), cod);
    }
    // O jeito de trabalhar muda sozinho, e quem não o diz deixa como estava.
    let rota = format!("/plataforma/clinicas/{id}/areas");
    let v = json!({ "areas": ["nutricao"], "jeito": "sozinho", "versao": 2 });
    let r = b.pede_cru("painel", Some(&c), "PUT", &rota, Some(v)).await.2;
    assert_eq!(
        (&r["jeito"], &r["versao"], &eu(0).await["jeito"]),
        (&json!("sozinho"), &json!(3), &json!("sozinho")),
        "{r}"
    );
    let r = muda(json!(["nutricao", "medica"]), 3).await.1;
    assert_eq!((&r["jeito"], &r["versao"]), (&json!("sozinho"), &json!(4)), "{r}");

    // Fica no histórico do painel, com o selo dele, e não vira passo nem linha no da clínica.
    let h = b.pede_cru("painel", Some(&c), "GET", "/plataforma/historico", None).await.2;
    assert_eq!(h["itens"][0]["acao"], "mudou_areas", "{h}");
    assert_eq!(h["itens"][0]["detalhe"]["de"], json!(["nutricao"]));
    let conta =
        async |sql: &'static str| -> i64 { sqlx::query_scalar(sql).fetch_one(&b.dono).await.unwrap() };
    assert_eq!(conta("select count(*) from passos").await, 0);
    assert_eq!(conta("select count(*) from auditoria where acao = 'mudou_areas'").await, 0);

    // Quem cuida de sistema, de cobrança ou só olha não troca o tipo de ninguém.
    for (papel, pode) in
        [("leitura", false), ("operacao", false), ("financeiro", false), ("atendimento", true)]
    {
        sqlx::query("update plataforma_usuarios set papel = $1").bind(papel).execute(&b.dono).await.unwrap();
        let st = muda(json!(["fono"]), 4).await.0;
        assert_eq!(st, if pode { S::OK } else { S::FORBIDDEN }, "{papel}");
    }
    let r =
        b.pede(0, Cargo::Gerencia, "PUT", &format!("/plataforma/clinicas/{id}/areas"), Some(json!({}))).await;
    assert_eq!(r.0, S::NOT_FOUND, "do endereço da clínica a rota nem existe");
}

/// O que o site mostra se o painel não responder é o que os planos trazem ao nascer: as migrações e `no-site.json`.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn os_planos_nascem_iguais_aos_do_site(dono: PgPool) {
    let site: Vec<Value> =
        serde_json::from_str(include_str!("../../../../web/src/vitrine/no-site.json")).unwrap();
    let planos: Vec<Value> = sqlx::query_scalar(
        "select jsonb_build_object('id', id, 'nome', nome, 'ate', usuarios_ate, 'destaque', destaque, 'para', para, 'resolve', resolve, \
           'fora', (select coalesce(jsonb_agg(m order by m collate \"C\"), '[]') from unnest(fora) m)) from planos where no_site order by ordem",
    )
    .fetch_all(&dono)
    .await
    .unwrap();
    assert_eq!(planos, site);
    for p in planos {
        let fora: Vec<String> = serde_json::from_value(p["fora"].clone()).unwrap();
        // O que vai em toda clínica não sai por plano: na lista, seria promessa que o servidor não cumpre.
        for m in &fora {
            let m = nucleo::modulos::acha(m).unwrap();
            assert!(
                !matches!(m.padrao, nucleo::modulos::Padrao::Fixo | nucleo::modulos::Padrao::EmBreve),
                "{}",
                m.id
            );
        }
    }
}

/// Quem aparece no site, em que ordem e com qual em destaque sai do painel, e o site muda na visita seguinte.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_painel_diz_quais_planos_o_site_mostra(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    let t = entra(&b).await;
    sqlx::query("update planos set preco = 10000").execute(&b.dono).await.unwrap();
    let pede = async |metodo: &str, rota: &str, c: Option<Value>| {
        let (st, _, v) = b.pede_cru("painel", Some(&t), metodo, rota, c).await;
        (st, v)
    };
    let ids = |v: &Value| -> Vec<String> {
        v.as_array().unwrap().iter().map(|p| p["id"].as_str().unwrap().to_owned()).collect()
    };
    let site = async || {
        let (st, _, v) = b.pede_cru("lumiar", None, "GET", "/oferta", None).await;
        assert_eq!(st, S::OK);
        ids(&v["planos"])
    };
    assert_eq!(site().await, ["essencial", "clinica", "rede"]);
    let versoes = async || -> std::collections::HashMap<String, i64> {
        let v = pede("GET", "/plataforma/planos", None).await.1;
        let l = v["itens"].as_array().unwrap();
        l.iter().map(|p| (p["id"].as_str().unwrap().into(), p["versao"].as_i64().unwrap())).collect()
    };
    let poe = async |quais: &[&str], destaque: Option<&str>| {
        let v = versoes().await;
        let l: Vec<Value> =
            quais.iter().map(|i| json!({ "id": i, "versao": v.get(*i).copied().unwrap_or(0) })).collect();
        pede("PUT", "/plataforma/site/planos", Some(json!({ "planos": l, "destaque": destaque }))).await
    };

    // Ninguém tira do site o plano em que a porta põe quem chega sozinho.
    sqlx::query("update abertura_porta set plano_id = 'clinica'").execute(&b.dono).await.unwrap();
    let (st, e) = poe(&["rede", "essencial"], None).await;
    assert_eq!((st, codigo(&e)), (S::CONFLICT, "plano_da_porta"));
    sqlx::query("update abertura_porta set plano_id = 'essencial'").execute(&b.dono).await.unwrap();

    let (st, v) = poe(&["rede", "essencial"], Some("essencial")).await;
    assert_eq!(st, S::OK, "{v}");
    assert_eq!(ids(&v["itens"]), ["rede", "essencial", "clinica"]);
    assert_eq!(
        v["itens"].as_array().unwrap().iter().map(|p| (&p["no_site"], &p["destaque"])).collect::<Vec<_>>(),
        [(&json!(true), &json!(false)), (&json!(true), &json!(true)), (&json!(false), &json!(false))]
    );
    assert_eq!(site().await, ["rede", "essencial"], "na visita seguinte, sem esperar");
    // Repetir o que já está não muda versão nem enche o histórico.
    let antes = versoes().await;
    assert_eq!(poe(&["rede", "essencial"], Some("essencial")).await.0, S::OK);
    assert_eq!(versoes().await, antes);
    let contou: Vec<Value> =
        sqlx::query_scalar("select detalhe from plataforma_historico where acao = 'mudou_planos_do_site'")
            .fetch_all(&b.dono)
            .await
            .unwrap();
    assert_eq!(
        contou,
        [
            json!({ "de": ["Essencial", "Clínica", "Rede"], "para": ["Rede", "Essencial"], "destaque": "Essencial" })
        ]
    );

    for (quais, destaque) in
        [(&[][..], None), (&["rede", "rede"][..], None), (&["rede", "essencial"][..], Some("clinica"))]
    {
        let (st, e) = poe(quais, destaque).await;
        assert_eq!((st, codigo(&e)), (S::UNPROCESSABLE_ENTITY, "planos_no_site"), "{quais:?}");
    }
    assert_eq!(poe(&["essencial", "nenhum"], None).await.0, S::NOT_FOUND);
    let velha = json!({ "planos": [{ "id": "essencial", "versao": 0 }], "destaque": null });
    let (st, e) = pede("PUT", "/plataforma/site/planos", Some(velha)).await;
    assert_eq!((st, codigo(&e)), (S::CONFLICT, "versao_antiga"));

    // O que se escreve do plano sai no site, e quem não diz nada não apaga o que havia.
    let p = pede("GET", "/plataforma/planos", None).await.1["itens"][1].clone();
    let muda = async |versao: &Value, mais: Value| {
        let mut c = json!({ "versao": versao, "nome": p["nome"], "preco": 10_000, "usuarios_ate": 1, "fora": p["fora"] });
        c.as_object_mut().unwrap().extend(mais.as_object().unwrap().clone());
        pede("PUT", "/plataforma/planos/essencial", Some(c)).await
    };
    let (st, v) = muda(&p["versao"], json!({ "para": "Para um só.", "resolve": "" })).await;
    assert_eq!((st, &v["para"], &v["resolve"]), (S::OK, &json!("Para um só."), &Value::Null), "{v}");
    let (st, v) = muda(&v["versao"], json!({})).await;
    assert_eq!((st, &v["para"], &v["no_site"]), (S::OK, &json!("Para um só."), &json!(true)), "{v}");
    assert_eq!(muda(&v["versao"], json!({ "para": "x".repeat(91) })).await.0, S::UNPROCESSABLE_ENTITY);

    // A abertura oferece os mesmos, na mesma ordem.
    sqlx::query("update abertura_porta set porta = 'aberta', teste_dias = 7, por_dia = 9")
        .execute(&b.dono)
        .await
        .unwrap();
    let (_, _, v) = b.pede_cru("abrir", None, "POST", "/abertura/comeco", Some(json!({}))).await;
    assert_eq!(ids(&v["planos"]), ["rede", "essencial"], "{v}");
    for (papel, pode) in
        [("financeiro", true), ("operacao", false), ("atendimento", false), ("leitura", false)]
    {
        sqlx::query("update plataforma_usuarios set papel = $1").bind(papel).execute(&b.dono).await.unwrap();
        let st =
            pede("PUT", "/plataforma/site/planos", Some(json!({ "planos": [], "destaque": null }))).await.0;
        assert_eq!(st == S::FORBIDDEN, !pode, "{papel}");
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_registro_de_acesso_fica_seis_meses_e_tela_nenhuma_le(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    let casa = b.casas[0].id;
    let pede = async |rede: Option<&'static str>, cookie: Option<String>, rota: &'static str| {
        let mut p = axum::http::Request::get(rota)
            .header("host", format!("{}.localhost:8081", b.casas[0].slug))
            .header("x-silvea", "1");
        if let Some(r) = rede {
            p = p.header("x-real-ip", r);
        }
        if let Some(c) = cookie {
            p = p.header("cookie", c);
        }
        b.manda(p.body(axum::body::Body::empty()).unwrap()).await.0
    };
    let dentro =
        || Some(format!("{}={}", nucleo::sessao::COOKIE, b.casas[0].pessoas[&Cargo::Gerencia].token));
    for rede in ["203.0.113.7", "203.0.113.7", "2001:db8::17"] {
        assert_eq!(pede(Some(rede), dentro(), "/eu").await, S::OK);
    }
    pede(Some("203.0.113.9"), None, "/clinica").await;
    // Sem o balanceador na frente não há endereço para guardar, e endereço inventado não entra.
    pede(None, dentro(), "/eu").await;
    pede(Some("nao-e-endereco"), dentro(), "/eu").await;
    plataforma::bate_ja(&b.app).await.unwrap();
    pede(Some("203.0.113.7"), dentro(), "/eu").await;
    plataforma::bate_ja(&b.app).await.unwrap();
    let tudo = async || -> Vec<(String, bool, i64)> {
        sqlx::query_as(
            "select host(rede), usuario_id is not null, sum(vezes) from registros_de_acesso \
             where clinica_id = $1 and ultima between now() - interval '1 minute' and now() group by 1, 2 order by 1",
        )
        .bind(casa)
        .fetch_all(&b.dono)
        .await
        .unwrap()
    };
    let espera = [("2001:db8::17", true, 1), ("203.0.113.7", true, 3), ("203.0.113.9", false, 1)];
    assert_eq!(tudo().await, espera.map(|(r, p, n)| (r.to_owned(), p, n)));

    // Nem a clínica nem o painel leem, nem mexem por fora das duas funções.
    for papel in ["silvea_app", "silvea_plataforma"] {
        let pode: bool = sqlx::query_scalar(
            "select has_table_privilege($1, 'registros_de_acesso', 'select,insert,update,delete')",
        )
        .bind(papel)
        .fetch_one(&b.dono)
        .await
        .unwrap();
        assert!(!pode, "{papel}");
    }
    let guarda: bool =
        sqlx::query_scalar("select has_function_privilege('silvea_app', 'apaga_acessos()', 'execute')")
            .fetch_one(&b.dono)
            .await
            .unwrap();
    assert!(!guarda);

    // Seis meses menos um dia fica, seis meses e um dia sai.
    sqlx::query(
        "insert into registros_de_acesso (hora, rede, primeira, ultima, vezes) select date_trunc('hour', q), '198.51.100.1', q, q, 1 \
         from unnest(array[now() - interval '6 months' + interval '1 day', now() - interval '6 months' - interval '1 day']) q",
    )
    .execute(&b.dono)
    .await
    .unwrap();
    plataforma::limpa_ja(&b.app).await.unwrap();
    let velhas: i64 =
        sqlx::query_scalar("select count(*) from registros_de_acesso where rede = '198.51.100.1'")
            .fetch_one(&b.dono)
            .await
            .unwrap();
    assert_eq!(velhas, 1);
    assert_eq!(tudo().await.len(), 3);
}

/// Uma tabela que não deixa apagar não pode parar a limpeza das outras, e o que é muito sai todo, em partes.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_limpeza_segue_mesmo_se_uma_parte_falha(dono: PgPool) {
    let b = banca(dono).await;
    sqlx::raw_sql(
        "insert into plataforma_pulsos (servidor, minuto, versao, pedidos, falhas, recusas, lentos, p95_ms, banco_ms, telas, vagas_livres, conexoes, conexoes_livres) \
           select 'um', date_trunc('minute', now()) - interval '40 days' - make_interval(mins => n), 'v1', 1, 0, 0, 0, 1, 1, 1, 1, 1, 1 from generate_series(1, 12000) n; \
         insert into plataforma_tarefas (servidor, nome, ultima, certo, ms, cada_s) values ('um', 'correio', now() - interval '8 days', true, 1, 60); \
         insert into abertura_visitas (id, resumo, em) values (gen_random_uuid(), sha256('x'), now() - interval '91 days'); \
         create function trava_prova() returns trigger language plpgsql as $$ begin raise exception 'não'; end $$; \
         create trigger trava_prova before delete on plataforma_tarefas for each row execute function trava_prova()",
    )
    .execute(&b.dono)
    .await
    .unwrap();
    assert!(plataforma::limpa_ja(&b.app).await.is_err(), "a falha aparece no fim");
    let ficou: (i64, i64, i64) = sqlx::query_as(
        "select (select count(*) from plataforma_pulsos), (select count(*) from plataforma_tarefas), (select count(*) from abertura_visitas)",
    )
    .fetch_one(&b.dono)
    .await
    .unwrap();
    assert_eq!(ficou, (0, 1, 0));
    sqlx::raw_sql("drop trigger trava_prova on plataforma_tarefas").execute(&b.dono).await.unwrap();
    plataforma::limpa_ja(&b.app).await.unwrap();
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_que_a_pagina_de_privacidade_diz_que_some_some_sozinho(dono: PgPool) {
    let b = banca(dono).await;
    for sql in [
        "insert into abertura_visitas (id, resumo, em) select gen_random_uuid(), sha256(d::text::bytea), now() - make_interval(days => d) \
         from unnest(array[89, 91]) d",
        "insert into abertura_pedidos (id, nome, telefone, clinica, area, em) \
         select gen_random_uuid(), 'Lia Prado', '11900000000', 'Quintal Verde', 'nutricao', now() - make_interval(days => d) \
         from unnest(array[89, 91]) d",
    ] {
        sqlx::query(sql).execute(&b.dono).await.unwrap();
    }
    // Ninguém abre a página nem pede nada: a limpeza de cada hora dá conta.
    plataforma::limpa_ja(&b.app).await.unwrap();
    let ficou: (i64, i64) = sqlx::query_as(
        "select (select count(*) from abertura_visitas), (select count(*) from abertura_pedidos)",
    )
    .fetch_one(&b.dono)
    .await
    .unwrap();
    assert_eq!(ficou, (1, 1));
}

/// O ano vira, e a agenda de cada clínica já tem os feriados nacionais do ano seguinte. O que ela reabriu continua aberto.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn todo_ano_comeca_com_os_feriados_fechados(dono: PgPool) {
    apoio::poe_relogio(&dono).await;
    let b = banca(dono).await;
    let fecha = async || plataforma::feriados_ja(&b.app).await.unwrap();
    // De uma casa: quantos dias por ano, e se o Natal de cada ano está fechado.
    let dias = async |casa: usize| -> Vec<(i32, i64, bool)> {
        sqlx::query_as(
            "select extract(year from f.dia)::int, count(b.id), bool_or(f.nome = 'Natal' and b.id is not null) from feriados f \
             left join bloqueios b on b.clinica_id = f.clinica_id and b.inicio = f.dia::timestamp at time zone 'America/Sao_Paulo' \
               and b.fim - b.inicio = interval '1 day' \
             where f.clinica_id = $1 group by 1 order by 1",
        )
        .bind(b.casas[casa].id)
        .fetch_all(&b.dono)
        .await
        .unwrap()
    };
    let roda = async |sql: &str| {
        sqlx::raw_sql(sqlx::AssertSqlSafe(sql.replace("{c}", &b.casas[0].id.to_string())))
            .execute(&b.dono)
            .await
            .unwrap()
    };
    b.acerta("2027-12-01 10:00").await;
    // Antes de o sistema fechar sozinho, a casa 0 tinha tirado o Tiradentes, e escrito o Natal do jeito dela.
    roda(
        "insert into auditoria (clinica_id, id, acao, alvo, alvo_id) values ('{c}', gen_random_uuid(), 'tirou_feriado', 'bloqueio', \
           md5('feriado/{c}/2028-04-21')::uuid); \
         insert into feriados (clinica_id, dia, nome) values ('{c}', '2027-12-25', 'Recesso')",
    )
    .await;
    fecha().await;
    assert_eq!(dias(0).await, [(2027, 0, false), (2028, 9, true)]);
    assert_eq!(dias(1).await, [(2027, 1, true), (2028, 10, true)]);
    // A casa 0 resolve atender no Dia do Trabalho. Passa a hora, passa o ano, e o dia continua aberto.
    roda(
        "delete from feriados where clinica_id = '{c}' and dia = '2028-05-01'; \
          delete from bloqueios where clinica_id = '{c}' and id = md5('feriado/{c}/2028-05-01')::uuid",
    )
    .await;
    fecha().await;
    assert_eq!(dias(0).await[1].1, 8);
    b.acerta("2027-12-31 23:30").await;
    fecha().await;
    assert_eq!(dias(0).await.len(), 2, "em Greenwich já virou, na clínica ainda não");
    b.acerta("2028-01-01 00:10").await;
    fecha().await;
    assert_eq!(dias(0).await, [(2027, 0, false), (2028, 8, true), (2029, 10, true)]);
    assert_eq!(dias(1).await, [(2027, 1, true), (2028, 10, true), (2029, 10, true)]);
    // Uma clínica que não deixa gravar não tira os feriados das outras, e a tarefa diz que falhou.
    b.acerta("2029-01-01 00:10").await;
    roda(
        "create function trava_prova() returns trigger language plpgsql as $$ begin \
           if new.clinica_id = '{c}' then raise exception 'não'; end if; return new; end $$; \
         create trigger trava_prova before insert on feriados for each row execute function trava_prova()",
    )
    .await;
    assert!(plataforma::feriados_ja(&b.app).await.is_err());
    assert_eq!((dias(0).await.len(), dias(1).await.len()), (3, 4));
    roda("drop trigger trava_prova on feriados").await;
    fecha().await;
    assert_eq!(dias(0).await.len(), 4);
}

/// Dois anos é o prazo que a Silvea promete para desfazer. A limpeza de cada hora não tira nada que ainda valha.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_desfazer_dura_dois_anos(dono: PgPool) {
    let b = banca(dono).await;
    let (casa, quem) = (b.casas[0].id, b.casas[0].pessoas[&Cargo::Gerencia].id);
    let passo = |ha: &str| {
        format!(
            "(lpad(to_hex((extract(epoch from now() - interval '{ha}') * 1000)::bigint), 12, '0') || '0000' || '8' || repeat('0', 15))::uuid"
        )
    };
    for ha in ["3 months", "1 year", "2 years -1 day", "2 years 1 day"] {
        let id = passo(ha);
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "begin; set local session_replication_role = replica; \
             insert into passos (clinica_id, id, usuario_id, quando, acao, alvo) values ('{casa}', {id}, '{quem}', now() - interval '{ha}', 'mudou', 'sala'); \
             insert into passo_linhas (clinica_id, passo_id, tabela, chave, primeira, antes, depois) values ('{casa}', {id}, 'salas', gen_random_uuid()::text, true, '{{}}', '{{}}'); commit"
        )))
        .execute(&b.dono)
        .await
        .unwrap();
    }
    plataforma::limpa_ja(&b.app).await.unwrap();
    let ficaram: Vec<String> = sqlx::query_scalar(
        "select to_char(p.quando, 'YYYY-MM-DD') = any(select to_char(now() - i, 'YYYY-MM-DD') from unnest(array[interval '3 months', \
           interval '1 year', interval '2 years -1 day']) i) || ' ' || exists (select from passo_linhas l where l.passo_id = p.id) \
         from passos p order by p.id",
    )
    .fetch_all(&b.dono)
    .await
    .unwrap();
    assert_eq!(ficaram, ["false false", "true true", "true true", "true true"]);
}
