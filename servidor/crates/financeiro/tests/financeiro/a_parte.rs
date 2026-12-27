//! O serviço cobrado à parte se anota na consulta ou no balcão, sai da tabela e não deixa a consulta de graça.

use nucleo::{
    Cargo::{Enfermagem, Financeiro, Gerencia, Profissional, Recepcao},
    novo_id,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    balcao::horario,
    comum::{Palco, com, e, palco},
};

const ROTA: &str = "/producao/a-parte";

/// O exame da homologação: está na tabela, sem hora marcada.
async fn exame(p: &Palco) -> Uuid {
    let id = novo_id();
    sqlx::query(
        "insert into procedimentos (clinica_id, id, nome, preco) values ($1, $2, 'Exame teste', 12345)",
    )
    .bind(p.b.casas[0].id)
    .bind(id)
    .execute(&p.b.dono)
    .await
    .unwrap();
    id
}

fn nomes(v: &Value) -> Vec<&str> {
    v.as_array().unwrap().iter().map(|x| x["nome"].as_str().or(x["descricao"].as_str()).unwrap()).collect()
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_exame_feito_na_consulta_entra_na_conta_e_a_consulta_tambem(dono: PgPool) {
    let p = palco(dono).await;
    let (h, exame) = (horario(&p).await, exame(&p).await);
    p.regra(json!({})).await;
    let balcao = format!("/balcao/{h}");
    let feito = json!({ "compromisso_id": h, "procedimento_id": exame });

    // Quem atendeu escolhe na tabela, sem ver preço. O serviço da própria visita não está entre eles.
    let v = p.certo(Profissional, "GET", &format!("{ROTA}?compromisso_id={h}"), Value::Null).await;
    assert_eq!(nomes(&v["servicos"]), ["Exame teste", "Infiltração"]);
    assert_eq!(
        (&v["servicos"][0]["preco"], &v["quem"], &v["convenio"]),
        (&Value::Null, &Value::Null, &Value::Null)
    );
    let id = novo_id();
    let r = p.certo(Profissional, "POST", ROTA, com(feito.clone(), json!({ "id": id }))).await;
    assert_eq!((&r["nome"], &r["valor"]), (&json!("Exame teste"), &Value::Null));
    // Dois toques não cobram dois exames.
    p.certo(Profissional, "POST", ROTA, com(feito.clone(), json!({ "id": id }))).await;
    assert_eq!(p.conta("select count(*) from producao").await, 1);
    assert_eq!(p.conta("select count(*) from lancamentos").await, 1);

    // Antes de a consulta acabar, o balcão já vê os dois.
    let v = p.certo(Recepcao, "GET", &balcao, Value::Null).await;
    assert_eq!((nomes(&v["abertas"]), &v["preco"]), (vec!["Exame teste"], &json!(40_000)));
    assert_eq!(v["abertas"][0]["valor"], json!(12_345));

    // Depois, a consulta se cobra como sempre.
    p.sql("update compromissos set situacao = 'finalizado', terminou_em = now()").await;
    let v = p.certo(Recepcao, "GET", &balcao, Value::Null).await;
    assert_eq!((nomes(&v["abertas"]), nomes(&v["feitos"])), (vec!["Exame teste"], vec!["Consulta"]));

    // A pessoa paga tudo junto, e quem atendeu recebe a metade dos dois.
    let conta = &v["abertas"][0];
    let paga = json!({ "valor": 52_345, "forma": "pix", "visita": true, "feitos": [v["feitos"][0]["id"]],
        "contas": [{ "id": conta["id"], "versao": conta["versao"] }] });
    p.certo(Recepcao, "POST", &balcao, paga).await;
    assert_eq!(
        p.conta(
            "select sum(valor)::bigint from producao where situacao = 'recebido' and recebido_em is not null"
        )
        .await,
        52_345
    );
    let r = p.repasses(&p.mes()).await;
    assert_eq!(r["total"], json!(26_173), "{r}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn desfazer_tira_o_exame_da_conta_e_do_repasse(dono: PgPool) {
    let p = palco(dono).await;
    let (h, exame) = (horario(&p).await, exame(&p).await);
    let feito = json!({ "compromisso_id": h, "procedimento_id": exame });
    p.b.vai_e_volta(Recepcao, "POST", ROTA, feito.clone()).await;
    let v = p.certo(Recepcao, "GET", &format!("/balcao/{h}"), Value::Null).await;
    assert_eq!((&v["abertas"], &v["preco"]), (&json!([]), &json!(40_000)));

    // Quem atendeu volta o que anotou, sem ajuda do caixa.
    p.certo(Profissional, "POST", ROTA, feito).await;
    let passo = p.b.passo(0).await;
    let (st, v) = p.b.volta(0, Profissional, passo, "desfazer").await;
    assert!(st.is_success(), "{st} {v}");
    let v = p.certo(Profissional, "GET", &format!("{ROTA}?compromisso_id={h}"), Value::Null).await;
    assert_eq!(v["feitos"], json!([]));
    assert_eq!(p.conta("select count(*) from producao where situacao <> 'cancelado'").await, 0);
    assert_eq!(p.conta("select count(*) from lancamentos where situacao <> 'cancelado'").await, 0);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn so_quem_lanca_ou_atendeu_anota(dono: PgPool) {
    let p = palco(dono).await;
    let (h, exame) = (horario(&p).await, exame(&p).await);
    let feito = json!({ "compromisso_id": h, "procedimento_id": exame });
    let ver = format!("{ROTA}?compromisso_id={h}");
    p.barrados(&[Enfermagem], "GET", &ver, Value::Null).await;
    p.barrados(&[Enfermagem], "POST", ROTA, feito.clone()).await;
    p.vizinho("GET", &ver, Value::Null).await;
    p.vizinho("POST", ROTA, feito.clone()).await;
    // Pela ficha, sem horário, é de quem lança.
    let pela_ficha =
        json!({ "paciente_id": p.paciente(), "profissional_id": p.marina(), "procedimento_id": exame });
    p.barrados(&[Profissional], "POST", ROTA, pela_ficha.clone()).await;
    p.vizinho("POST", ROTA, pela_ficha.clone()).await;
    // A visita de outra pessoa que atende.
    sqlx::query("update compromissos set profissional_id = $1")
        .bind(p.davi)
        .execute(&p.b.dono)
        .await
        .unwrap();
    p.barrados(&[Profissional], "GET", &ver, Value::Null).await;
    p.barrados(&[Profissional], "POST", ROTA, feito.clone()).await;
    assert_eq!(p.conta("select count(*) from producao").await, 0);

    let sem_quem = json!({ "paciente_id": p.paciente(), "procedimento_id": exame });
    assert_eq!(p.erro(Recepcao, "POST", ROTA, sem_quem).await, e(422, "sem_quem_fez"));
    let v = p.certo(Recepcao, "GET", &format!("{ROTA}?paciente_id={}", p.paciente()), Value::Null).await;
    assert_eq!(v["quem"].as_array().unwrap().len(), 2);
    assert_eq!(v["servicos"][1]["preco"], json!(12_345));
    p.certo(Recepcao, "POST", ROTA, pela_ficha).await;
    assert_eq!(
        p.erro(Recepcao, "POST", ROTA, com(feito.clone(), json!({ "procedimento_id": p.consulta }))).await,
        e(409, "e_da_visita")
    );
    p.sql("update compromissos set situacao = 'faltou'").await;
    assert_eq!(p.erro(Gerencia, "POST", ROTA, feito).await, e(409, "visita_nao_houve"));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn na_visita_de_convenio_a_pessoa_diz_quem_paga(dono: PgPool) {
    let p = palco(dono).await;
    let (h, exame) = (horario(&p).await, exame(&p).await);
    let feito = json!({ "compromisso_id": h, "procedimento_id": exame });
    assert_eq!(
        p.erro(Recepcao, "POST", ROTA, com(feito.clone(), json!({ "convenio": true }))).await,
        e(422, "sem_convenio")
    );
    sqlx::query("update compromissos set convenio_id = $1").bind(p.cedro).execute(&p.b.dono).await.unwrap();
    assert_eq!(p.erro(Recepcao, "POST", ROTA, feito.clone()).await, e(422, "quem_paga"));

    let r = p.certo(Recepcao, "POST", ROTA, com(feito.clone(), json!({ "convenio": true }))).await;
    assert_eq!((&r["convenio"], &r["lancamento_id"]), (&json!(true), &Value::Null));
    assert_eq!(p.conta("select count(*) from lancamentos").await, 0);
    // A própria pessoa paga: a conta é dela, e o convênio não a vê.
    p.certo(Financeiro, "POST", ROTA, com(feito, json!({ "convenio": false }))).await;
    assert_eq!(p.conta("select sum(valor)::bigint from lancamentos where convenio_id is null").await, 12_345);
    let v = p.certo(Recepcao, "GET", &format!("/balcao/{h}"), Value::Null).await;
    assert_eq!(nomes(&v["abertas"]), ["Exame teste"]);
}
