use nucleo::Cargo::{Enfermagem, Financeiro, Gerencia, Profissional, Recepcao};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::comum::{e, palco};

/// Outubro e novembro de 2026: meses inteiros, no passado de qualquer dia em que o teste rode.
const DADOS: &str = "with c as (select id, (select u.id from usuarios u where u.clinica_id = clinicas.id limit 1) as u \
                                from clinicas where slug = 'lumiar') \
    insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, taxa, forma, vence_em, dia, \
        confirmado_em, confirmado_por, criado_por) \
    select c.id, gen_random_uuid(), x.tipo, 'confirmado', 'Teste', x.categoria, x.valor, x.taxa, x.forma, x.dia, x.dia, \
        now(), c.u, c.u \
    from c, (values ('entrada', 'outros', 100000, 1000, 'credito', '2026-11-03'::date), \
                    ('entrada', 'outros', 50000, 0, 'pix', '2026-11-30'), \
                    ('entrada', 'outros', 60000, 0, 'pix', '2026-10-31'), \
                    ('saida', 'aluguel', 30000, 0, 'pix', '2026-11-05'), \
                    ('saida', 'aluguel', 20000, 0, 'pix', '2026-10-05'), \
                    ('entrada', 'outros', 777, 0, 'pix', '2026-12-01'), \
                    ('entrada', 'outros', 777, 0, 'pix', '2026-09-30')) x(tipo, categoria, valor, taxa, forma, dia)";

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn mes_inteiro_contra_o_anterior(dono: PgPool) {
    let p = palco(dono).await;
    p.sql(DADOS).await;
    // Marina atende às terças, das 8 às 12. Novembro tem 4 terças, menos um feriado; outubro também tem 4.
    p.sql("insert into expedientes (clinica_id, id, profissional_id, dia, de_min, ate_min) \
           select clinica_id, gen_random_uuid(), id, 2, 480, 720 from profissionais where curto = 'Dra. Marina'").await;
    p.sql("insert into feriados (clinica_id, dia, nome) select id, '2026-11-24', 'Folga' from clinicas")
        .await;
    p.sql("insert into bloqueios (clinica_id, id, inicio, fim, motivo, criado_por) \
           select clinica_id, gen_random_uuid(), '2026-11-10 11:00-03', '2026-11-10 15:00-03', 'Dedetização', usuario_id \
           from profissionais where usuario_id is not null").await;
    // Duas horas ocupadas, uma falta e um cancelado. O das 23h de 31/10 é de outubro, na hora da clínica.
    p.sql(
        "insert into tipos_atendimento (clinica_id, id, nome, duracao_min) \
           select id, gen_random_uuid(), 'Consulta', 60 from clinicas",
    )
    .await;
    p.sql("insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, situacao, criado_por) \
           select f.clinica_id, gen_random_uuid(), (select id from pacientes where clinica_id = f.clinica_id), f.id, \
             (select id from tipos_atendimento where clinica_id = f.clinica_id), x.i::timestamptz, \
             x.i::timestamptz + interval '1 hour', x.s, f.usuario_id \
           from profissionais f, (values ('2026-11-03 08:00-03', 'finalizado'), ('2026-11-03 09:00-03', 'finalizado'), \
             ('2026-11-03 10:00-03', 'faltou'), ('2026-11-03 11:00-03', 'cancelado'), ('2026-10-31 23:00-03', 'finalizado')) x(i, s) \
           where f.curto = 'Dra. Marina' and f.clinica_id = (select id from clinicas where slug = 'lumiar')").await;

    let d = p.certo(Gerencia, "GET", "/direcao?mes=2026-11", Value::Null).await;
    assert_eq!(
        (&d["ate"], &d["antes_ate"], &d["acabou"]),
        (&json!("2026-11-30"), &json!("2026-10-31"), &json!(true))
    );
    assert_eq!((&d["entrou"]["valor"], &d["entrou"]["antes"]), (&json!(150_000), &json!(60_000)));
    assert_eq!(d["entrou"]["partes"][0], json!({ "nome": "credito", "valor": 100_000, "antes": 0 }));
    assert_eq!((&d["saiu"]["valor"], &d["saiu"]["partes"][0]["nome"]), (&json!(30_000), &json!("aluguel")));
    assert_eq!(d["sobra"], json!({ "valor": 119_000, "antes": 40_000 }), "a taxa do cartão sai da sobra");
    assert_eq!((&d["previsao"], &d["hoje"], &d["meta"]), (&json!(119_000), &Value::Null, &Value::Null));
    assert_eq!(d["dias_abertos"], json!({ "valor": 3, "antes": 4 }));
    assert_eq!(d["por_dia"], json!({ "valor": 50_000, "antes": 15_000 }), "a média sai dos dias abertos");
    // 50 mil por dia aberto contra 15 mil: 233,33% a mais.
    assert_eq!(d["entrou"]["variacao"], 23_333);
    assert_eq!(
        d["dias"],
        json!([{ "dia": "2026-11-03", "entrou": 100_000 }, { "dia": "2026-11-30", "entrou": 50_000 }])
    );
    let a = &d["agenda"];
    assert_eq!(
        (&a["abertas_min"], &a["ocupadas_min"], &a["ocupacao"]),
        (&json!(660), &json!(120), &json!(1818))
    );
    assert_eq!((&a["horarios"], &a["faltas"], &a["antes"]["horarios"]), (&json!(3), &json!(1), &json!(1)));
    assert_eq!(a["profissionais"][0]["curto"], "Dra. Marina");

    let (_, dele) = p.b.pede(1, Gerencia, "GET", "/direcao?mes=2026-11", None).await;
    assert_eq!(
        (&dele["entrou"]["valor"], &dele["agenda"]["horarios"]),
        (&json!(0), &json!(0)),
        "cada clínica, os seus números"
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn mes_que_corre_separa_o_dia_de_hoje(dono: PgPool) {
    let p = palco(dono).await;
    let a = p.atende(Value::Null).await;
    p.paga(&[&a], 40_000, 400).await;
    let hoje = p.hoje.to_string();
    let luz = json!({ "tipo": "saida", "descricao": "Conta de luz", "valor": 1000, "vence_em": hoje });
    p.certo(Financeiro, "POST", "/caixa", luz).await;
    p.sql("insert into orcamentos (clinica_id, id, paciente_id, titulo, situacao, total, desconto, enviado_em, criado_por) \
           select c.clinica_id, gen_random_uuid(), c.id, 'Palmilha', 'enviado', 60000, 1000, now() - interval '20 days', \
             (select u.id from usuarios u where u.clinica_id = c.clinica_id limit 1) from pacientes c").await;
    let r = format!("/direcao?mes={}", p.mes());
    let meta = format!("/metas/{}", p.mes());
    let m = p.certo(Gerencia, "PUT", &meta, json!({ "versao": 0, "valor": 50_000 })).await;
    assert_eq!(p.certo(Gerencia, "PUT", &meta, json!({ "versao": 0, "valor": 50_000 })).await, m);
    let d = p.certo(Gerencia, "GET", &r, Value::Null).await;
    assert_eq!((&d["entrou"]["valor"], &d["hoje"]), (&json!(0), &json!({ "entrou": 40_000, "saiu": 0 })));
    assert_eq!(
        (&d["vai_sair"]["valor"], &d["vai_sair"]["atrasado"], &d["previsao"]),
        (&json!(1000), &json!(0), &json!(38_600))
    );
    assert_eq!((&d["meta"]["valor"], &d["meta"]["falta"]), (&json!(50_000), &json!(11_400)));
    let parado = &d["orcamentos_parados"];
    assert_eq!(
        (&parado["n"], &parado["valor"], &parado["maiores"][0]["dias"]),
        (&json!(1), &json!(59_000), &json!(20))
    );

    assert_eq!(
        p.erro(Gerencia, "GET", &format!("/direcao?mes={}", p.outro_mes()), Value::Null).await,
        e(422, "mes_invalido")
    );
    assert_eq!(
        p.erro(Gerencia, "PUT", &meta, json!({ "versao": 0, "valor": 1 })).await,
        e(409, "versao_antiga")
    );
    assert_eq!(p.certo(Gerencia, "PUT", &meta, json!({ "versao": 1, "valor": 60_000 })).await["versao"], 2);
    p.vizinho("PUT", &meta, json!({ "versao": 2, "valor": 1 })).await;
    let fora = [Recepcao, Profissional, Enfermagem, Financeiro];
    p.barrados(&fora, "GET", &r, Value::Null).await;
    p.barrados(&fora, "PUT", &meta, json!({ "versao": 2, "valor": 1 })).await;
}
