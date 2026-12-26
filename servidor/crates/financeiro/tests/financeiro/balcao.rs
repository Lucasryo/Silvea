use nucleo::{
    Cargo::{Enfermagem, Financeiro, Gerencia, Profissional, Recepcao},
    novo_id,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::comum::{Palco, e, palco, rota};

/// Um horário de hoje, de um tipo que custa 400 reais.
async fn horario(p: &Palco) -> Uuid {
    let (tipo, id) = (novo_id(), novo_id());
    let c = &p.b.casas[0];
    sqlx::query(
        "insert into tipos_atendimento (clinica_id, id, nome, duracao_min, preco) values ($1, $2, 'Consulta', 30, 40000)",
    )
    .bind(c.id)
    .bind(tipo)
    .execute(&p.b.dono)
    .await
    .unwrap();
    sqlx::query(
        "insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, situacao, criado_por) \
         values ($1, $2, $3, $4, $5, now(), now() + interval '30 min', 'chegou', $6)",
    )
    .bind(c.id)
    .bind(id)
    .bind(c.paciente)
    .bind(c.profissional)
    .bind(tipo)
    .bind(c.pessoas[&Recepcao].id)
    .execute(&p.b.dono)
    .await
    .unwrap();
    id
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_recepcao_recebe_e_desfaz_sem_ver_o_caixa(dono: PgPool) {
    let p = palco(dono).await;
    let h = horario(&p).await;
    let balcao = format!("/balcao/{h}");
    p.barrados(&[Enfermagem, Profissional], "GET", &balcao, Value::Null).await;
    p.barrados(&[Enfermagem, Profissional], "POST", &balcao, json!({ "valor": 1 })).await;
    p.barrados(&[Recepcao], "GET", &format!("/caixa?de={0}&ate={0}", p.hoje), Value::Null).await;
    p.vizinho("GET", &balcao, Value::Null).await;
    p.vizinho("POST", &balcao, json!({ "valor": 40_000, "forma": "pix" })).await;

    let v = p.certo(Recepcao, "GET", &balcao, Value::Null).await;
    assert_eq!((&v["preco"], &v["tem_pix"], &v["abertas"]), (&json!(40_000), &json!(false), &json!([])));

    // Recebe, e o clique repetido não recebe duas vezes.
    let feito = p.atende(json!({ "compromisso_id": h })).await;
    let id = novo_id();
    let paga = json!({ "id": id, "valor": 40_000, "forma": "debito", "taxa": 800, "feitos": [feito["id"]] });
    let l = p.certo(Recepcao, "POST", &balcao, paga.clone()).await;
    assert_eq!(
        (&l["situacao"], &l["forma"], &l["descricao"]),
        (&json!("confirmado"), &json!("debito"), &json!("Consulta"))
    );
    let recebeu = p.b.passo(0).await;
    p.certo(Recepcao, "POST", &balcao, paga).await;
    assert_eq!(p.conta("select count(*) from lancamentos where compromisso_id is not null").await, 1);
    assert_eq!(p.conta("select count(*) from producao where situacao = 'recebido' and taxa = 800").await, 1);
    let v = p.certo(Recepcao, "GET", &balcao, Value::Null).await;
    assert_eq!((&v["preco"], &v["feitos"]), (&Value::Null, &json!([])));
    assert_eq!(v["recebidas"][0]["valor"], 40_000);

    // Foi engano: a própria recepção volta atrás, e o atendimento espera de novo.
    let r = p.b.volta(0, Recepcao, recebeu, "desfazer").await;
    assert!(r.0.is_success(), "{r:?}");
    let v = p.certo(Recepcao, "GET", &balcao, Value::Null).await;
    assert_eq!((&v["recebidas"], &v["preco"]), (&json!([]), &json!(40_000)));
    assert_eq!(
        p.conta("select count(*) from producao where situacao = 'aguarda' and lancamento_id is null").await,
        1
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn no_balcao_so_entra_conta_do_paciente(dono: PgPool) {
    let p = palco(dono).await;
    let h = horario(&p).await;
    let balcao = format!("/balcao/{h}");
    // Sem forma, fica a receber: é a conta que o QR cobra.
    let l = p.certo(Recepcao, "POST", &balcao, json!({ "valor": 25_000, "descricao": "Entrada" })).await;
    assert_eq!(l["situacao"], "previsto");
    let v = p.certo(Recepcao, "GET", &balcao, Value::Null).await;
    assert_eq!((&v["abertas"][0]["valor"], &v["abertas"][0]["daqui"]), (&json!(25_000), &json!(true)));
    let l = p
        .certo(Recepcao, "POST", &rota("/caixa/{}/confirmar", &l), json!({ "versao": 1, "forma": "pix" }))
        .await;
    assert_eq!(l["situacao"], "confirmado");

    // Aluguel e convênio são de quem cuida do caixa.
    let hoje = p.hoje.to_string();
    for conta in [
        json!({ "tipo": "saida", "descricao": "Aluguel", "valor": 100_000, "vence_em": hoje }),
        json!({ "tipo": "entrada", "descricao": "Lote", "valor": 100_000, "vence_em": hoje, "convenio_id": p.cedro, "paciente_id": p.paciente() }),
    ] {
        let l = p.certo(Financeiro, "POST", "/caixa", conta).await["itens"][0].clone();
        let c = json!({ "versao": 1, "forma": "pix" });
        p.barrados(&[Recepcao, Enfermagem], "POST", &rota("/caixa/{}/confirmar", &l), c).await;
        p.barrados(&[Recepcao], "GET", &rota("/caixa/{}/pix", &l), Value::Null).await;
    }
    for (corpo, codigo) in [
        (json!({ "valor": 0 }), "valor_invalido"),
        (json!({ "valor": 100, "forma": "fiado" }), "forma_invalida"),
        (json!({ "valor": 100, "forma": "credito", "taxa": -1 }), "taxa_maior"),
    ] {
        assert_eq!(p.erro(Recepcao, "POST", &balcao, corpo).await, e(422, codigo));
    }
    // O dinheiro não cobre o atendimento: nada fica pela metade.
    let feito = p.atende(json!({ "compromisso_id": h })).await;
    let curto = json!({ "valor": 100, "forma": "pix", "feitos": [feito["id"]] });
    assert_eq!(p.erro(Gerencia, "POST", &balcao, curto).await, e(409, "pagamento_menor"));
    assert_eq!(p.conta("select count(*) from lancamentos where valor = 100").await, 0);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cada_um_confere_a_gaveta_que_mexeu(dono: PgPool) {
    let p = palco(dono).await;
    let h = horario(&p).await;
    p.barrados(&[Enfermagem, Profissional], "GET", "/caixa/gaveta", Value::Null).await;
    p.barrados(&[Enfermagem, Profissional], "POST", "/caixa/gaveta", json!({ "contado": 0 })).await;
    for (valor, forma) in [(30_000, "dinheiro"), (10_000, "pix")] {
        p.certo(Recepcao, "POST", &format!("/balcao/{h}"), json!({ "valor": valor, "forma": forma })).await;
    }
    // Outra pessoa também recebeu em dinheiro: a recepção não vê essa parte, e o caixa vê tudo.
    let l = p
        .certo(Financeiro, "POST", &format!("/balcao/{h}"), json!({ "valor": 5_000, "forma": "dinheiro" }))
        .await;
    let g = p.certo(Recepcao, "GET", "/caixa/gaveta", Value::Null).await;
    assert_eq!(
        (&g["so_minha"], &g["dinheiro"], &g["conferida"]),
        (&json!(true), &json!(30_000), &Value::Null)
    );
    assert_eq!(g["formas"][0], json!({ "forma": "dinheiro", "quantos": 1, "soma": 30_000 }));
    let g = p.certo(Financeiro, "GET", "/caixa/gaveta", Value::Null).await;
    assert_eq!((&g["so_minha"], &g["dinheiro"]), (&json!(false), &json!(35_000)));

    // Devolver em dinheiro tira da gaveta.
    let devolve =
        json!({ "versao": l["versao"], "motivo": "Cobrado a mais", "forma": "dinheiro", "pin": apoio::PIN });
    p.certo(Financeiro, "POST", &format!("/caixa/{}/devolver", l["id"].as_str().unwrap()), devolve).await;
    assert_eq!(p.certo(Financeiro, "GET", "/caixa/gaveta", Value::Null).await["dinheiro"], 30_000);

    // Contar de novo troca a conta, e a folha do dia fica só com a última.
    p.certo(Recepcao, "POST", "/caixa/gaveta", json!({ "contado": 25_000 })).await;
    let g = p.certo(Recepcao, "POST", "/caixa/gaveta", json!({ "contado": 30_000 })).await;
    assert_eq!((&g["conferida"]["contado"], &g["conferida"]["esperado"]), (&json!(30_000), &json!(30_000)));
    let textos: Vec<String> =
        sqlx::query_scalar("select texto from rdo_anotacoes order by tirada_em nulls last")
            .fetch_all(&p.b.dono)
            .await
            .unwrap();
    assert_eq!(
        textos,
        [
            "Gaveta conferida: R$ 250, para R$ 300 no sistema. Faltaram R$ 50.",
            "Gaveta conferida: R$ 300. Bateu."
        ]
    );
    assert_eq!(p.erro(Recepcao, "POST", "/caixa/gaveta", json!({ "contado": -1 })).await.0, 422);

    // A vizinha tem a própria gaveta, vazia.
    let (_, v) = p.b.pede(1, Gerencia, "GET", "/caixa/gaveta", None).await;
    assert_eq!((&v["dinheiro"], &v["formas"], &v["conferida"]), (&json!(0), &json!([]), &Value::Null));
}

/// A mesma visita aberta em dois balcões: o preço aparece nos dois, e só um recebe.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn dois_balcoes_nao_recebem_a_mesma_visita(dono: PgPool) {
    let p = palco(dono).await;
    let h = horario(&p).await;
    let balcao = format!("/balcao/{h}");
    let paga = |vistos: i64| json!({ "id": novo_id(), "valor": 40_000, "forma": "pix", "vistos": vistos });
    let (um, outro) = (paga(0), paga(0));
    let (a, b) = tokio::join!(
        p.pede(Recepcao, "POST", &balcao, um.clone()),
        p.pede(Financeiro, "POST", &balcao, outro.clone())
    );
    let mut st = [a.0.as_u16(), b.0.as_u16()];
    st.sort_unstable();
    assert_eq!(st, [201, 409], "{a:?} {b:?}");
    let (certo, barrado) = if a.0.is_success() { (um, b) } else { (outro, a) };
    assert_eq!(barrado.1["erro"]["codigo"], "balcao_mudou");
    assert_eq!(p.conta("select count(*) from lancamentos where compromisso_id is not null").await, 1);

    // O mesmo pedido de novo, por queda de rede, acha o que já fez.
    p.certo(Recepcao, "POST", &balcao, certo).await;
    // Quem viu o primeiro recebe o resto: uma visita pode ser paga em duas vezes.
    p.certo(Recepcao, "POST", &balcao, paga(1)).await;
    assert_eq!(p.conta("select count(*) from lancamentos where compromisso_id is not null").await, 2);
}

/// O material sai da base de quem atendeu, não da conta de quem paga: o balcão cobra o preço inteiro e aceita ele.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn material_do_atendimento_nao_abaixa_a_conta_do_paciente(dono: PgPool) {
    let p = palco(dono).await;
    let h = horario(&p).await;
    let balcao = format!("/balcao/{h}");
    let feito = json!({ "compromisso_id": h, "desconto": 3_000, "desconto_nome": "Material" });
    p.atende(feito).await;
    let v = p.certo(Recepcao, "GET", &balcao, Value::Null).await;
    assert_eq!(v["feitos"][0]["valor"], 40_000, "{v}");
    let paga = json!({ "valor": v["feitos"][0]["valor"], "forma": "pix", "feitos": [v["feitos"][0]["id"]] });
    p.certo(Recepcao, "POST", &balcao, paga).await;
    assert_eq!(p.conta("select count(*) from producao where situacao = 'recebido'").await, 1);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn particular_desta_vez_cobra_da_pessoa_o_preco_de_quem_atende(dono: PgPool) {
    let p = palco(dono).await;
    let balcao = async |h: Uuid| p.certo(Recepcao, "GET", &format!("/balcao/{h}"), Value::Null).await;
    let da_visita = async |h: Uuid| -> Value {
        sqlx::query("update compromissos set situacao = 'atendimento' where id = $1")
            .bind(h)
            .execute(&p.b.dono)
            .await
            .unwrap();
        sqlx::query("update compromissos set situacao = 'finalizado' where id = $1")
            .bind(h)
            .execute(&p.b.dono)
            .await
            .unwrap();
        sqlx::query_scalar(
            "select to_jsonb(o) from producao o where compromisso_id = $1 and situacao <> 'cancelado'",
        )
        .bind(h)
        .fetch_one(&p.b.dono)
        .await
        .unwrap()
    };
    p.sql("update pacientes set convenio = 'Cedro Saúde'").await;
    // Sem escolha, quem paga é o convênio da ficha.
    let h = horario(&p).await;
    p.sql(
        "insert into profissional_tipos (clinica_id, profissional_id, tipo_id, preco) \
         select clinica_id, profissional_id, tipo_id, 48000 from compromissos",
    )
    .await;
    assert_eq!(balcao(h).await["convenio"], "Cedro Saúde");
    // Particular desta vez: o balcão cobra da pessoa, no preço de quem atende, e nada vira conta de convênio.
    p.sql("update compromissos set particular = true").await;
    let v = balcao(h).await;
    assert_eq!((&v["convenio"], &v["preco"]), (&Value::Null, &json!(48_000)));
    let feito = da_visita(h).await;
    assert_eq!((&feito["convenio_id"], &feito["valor"]), (&Value::Null, &json!(48_000)));
    // Vale também quando o convênio da ficha a clínica nem cadastrou.
    p.sql("update producao set situacao = 'cancelado'").await;
    p.sql("update pacientes set convenio = 'Plano Desconhecido'").await;
    assert_eq!(da_visita(h).await["valor"], 48_000);
}
