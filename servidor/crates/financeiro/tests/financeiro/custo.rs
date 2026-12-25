use nucleo::Cargo::{Enfermagem, Financeiro, Gerencia, Profissional, Recepcao};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::comum::{Palco, e, palco};

const FORA: [nucleo::Cargo; 3] = [Recepcao, Enfermagem, Profissional];

async fn ve(p: &Palco) -> Value {
    p.certo(Financeiro, "GET", "/custo", Value::Null).await
}
fn parte<'a>(v: &'a Value, qual: &str) -> &'a Value {
    v["partes"].as_array().unwrap().iter().find(|x| x["categoria"] == qual).unwrap()
}

/// Dois meses inteiros de caixa e de agenda: aluguel, material, e quatro atendimentos de uma hora por mês.
async fn dois_meses(p: &Palco) {
    let c = p.b.casas[0].id;
    p.sql("insert into tipos_atendimento (clinica_id, id, nome, duracao_min) select id, gen_random_uuid(), 'Consulta', 60 from clinicas").await;
    sqlx::query(
        "insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, taxa, forma, vence_em, dia, confirmado_em, confirmado_por, criado_por) \
         select $1, gen_random_uuid(), x.tipo, 'confirmado', x.nome, x.categoria, x.valor, x.taxa, x.forma, d, d, now(), $2, $2 \
         from generate_series(1, 2) n cross join lateral (select (date_trunc('month', $3::date) - n * interval '1 month')::date as d) m \
         cross join (values ('saida', 'Aluguel da sala', 'aluguel', 300000, 0, 'pix'), ('saida', 'Luvas', 'material', 20000, 0, 'pix'), \
                            ('saida', 'Sócia', 'retiradas', 500000, 0, 'pix'), ('entrada', 'Consultas', 'atendimentos', 400000, 10000, 'credito')) \
           x(tipo, nome, categoria, valor, taxa, forma)",
    )
    .bind(c)
    .bind(p.b.casas[0].pessoas[&Financeiro].id)
    .bind(p.hoje)
    .execute(&p.b.dono)
    .await
    .unwrap();
    sqlx::query(
        "insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, situacao, encaixe, criado_por) \
         select $1, gen_random_uuid(), $2, $3, (select id from tipos_atendimento where clinica_id = $1 order by id limit 1), i, i + interval '1 hour', \
                case when k = 5 then 'faltou' else 'finalizado' end, true, $5 \
         from generate_series(1, 2) n, generate_series(1, 5) k, \
           lateral (select (date_trunc('month', $4::date) - n * interval '1 month' + k * interval '1 day' + interval '9 hours') at time zone 'America/Sao_Paulo' as i) t",
    )
    .bind(c)
    .bind(p.b.casas[0].paciente)
    .bind(p.b.casas[0].profissional)
    .bind(p.hoje)
    .bind(p.b.casas[0].pessoas[&Financeiro].id)
    .execute(&p.b.dono)
    .await
    .unwrap();
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_media_dos_meses_inteiros_e_o_que_a_pessoa_diz(dono: PgPool) {
    let p = palco(dono).await;
    p.barrados(&FORA, "GET", "/custo", Value::Null).await;
    let diz = json!({ "versao": 0, "categoria": "aluguel", "onde": "casa", "valor": 350_000 });
    p.barrados(&FORA, "PUT", "/custo", diz.clone()).await;
    // Sem passado, a tela pergunta: nada de número inventado.
    let v = ve(&p).await;
    assert_eq!((&v["meses"], &v["entrou"], &v["atendimentos"]), (&json!([]), &json!(0), &json!(0)));
    assert_eq!(v["partes"].as_array().unwrap().len(), 3);

    dois_meses(&p).await;
    let v = ve(&p).await;
    assert_eq!(v["meses"].as_array().unwrap().len(), 2, "{v}");
    assert_eq!((&v["entrou"], &v["taxas"]), (&json!(400_000), &json!(10_000)));
    // A falta não ocupou a sala.
    assert_eq!((&v["atendimentos"], &v["atendidos_min"]), (&json!(4), &json!(240)));
    assert_eq!(
        (&parte(&v, "aluguel")["media"], &parte(&v, "aluguel")["onde"]),
        (&json!(300_000), &json!("casa"))
    );
    assert_eq!(
        (&parte(&v, "material")["onde"], &parte(&v, "retiradas")["onde"]),
        (&json!("atendimento"), &json!("fora"))
    );
    assert!(!v["servicos"].as_array().unwrap().is_empty());

    let r = p.certo(Financeiro, "PUT", "/custo", diz.clone()).await;
    assert_eq!(r["versao"], 1);
    let passo = p.b.passo(0).await;
    assert_eq!(p.certo(Financeiro, "PUT", "/custo", diz).await["versao"], 1, "o mesmo pedido dá no mesmo");
    assert_eq!(parte(&ve(&p).await, "aluguel")["dito"], 350_000);
    let velha = json!({ "versao": 0, "categoria": "aluguel", "onde": "fora", "valor": null });
    assert_eq!(p.erro(Financeiro, "PUT", "/custo", velha).await.0, 409);
    let nova = json!({ "versao": 1, "categoria": "aluguel", "onde": "casa", "valor": null });
    assert_eq!(p.certo(Financeiro, "PUT", "/custo", nova).await["versao"], 2);
    assert_eq!(parte(&ve(&p).await, "aluguel")["dito"], Value::Null);
    for ruim in [
        json!({ "versao": 0, "categoria": "Aluguel!", "onde": "casa" }),
        json!({ "versao": 0, "categoria": "luz", "onde": "rua" }),
    ] {
        assert_eq!(p.erro(Financeiro, "PUT", "/custo", ruim).await, e(422, "custo_invalido"));
    }
    // A vizinha não vê o gasto desta, nem o que foi dito.
    let (_, w) = p.b.pede(1, Gerencia, "GET", "/custo", None).await;
    assert_eq!((&w["meses"], &parte(&w, "aluguel")["versao"]), (&json!([]), &json!(0)));
    // Desfazer a primeira resposta leva a segunda junto, e a média volta a valer sozinha.
    let r = p.b.volta(0, Financeiro, passo, "desfazer").await;
    assert!(r.0.is_success(), "{r:?}");
    assert_eq!(parte(&ve(&p).await, "aluguel")["versao"], 0);
    let de_novo = json!({ "versao": 0, "categoria": "aluguel", "onde": "casa", "valor": 100 });
    p.certo(Financeiro, "PUT", "/custo", de_novo).await;
    assert_eq!(parte(&ve(&p).await, "aluguel")["dito"], 100);
}
