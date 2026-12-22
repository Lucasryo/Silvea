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
