use std::collections::BTreeSet;

use apoio::{Banca, PIN};
use axum::http::StatusCode as S;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{E, F, G, P, R, banca, erro};

async fn paciente(
    b: &Banca,
    casa: usize,
    nome: &str,
    nascimento: Option<&str>,
    telefone: Option<&str>,
    cpf: Option<&str>,
) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query("insert into pacientes (clinica_id, id, nome, nascimento, telefone, cpf) values ($1, $2, $3, $4::date, $5, $6)")
        .bind(b.casas[casa].id).bind(id).bind(nome).bind(nascimento).bind(telefone).bind(cpf).execute(&b.dono).await.unwrap();
    id
}
fn pedido(sai: i32, fica: i32) -> Option<Value> {
    Some(json!({ "versao_sai": sai, "versao_fica": fica, "motivo": "a mesma pessoa duas vezes", "pin": PIN }))
}

/// Tabela nova com `paciente_id` que ninguém contou aqui deixaria linhas para trás ao juntar. Se este teste falhou,
/// ponha a tabela em `tabelas_do_paciente()`, numa migração nova, e chame `tabela_de_paciente('nome')`.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn nenhuma_tabela_de_paciente_fica_de_fora(dono: PgPool) {
    let do_banco: Vec<String> = sqlx::query_scalar(
        "select c.relname::text from pg_attribute a join pg_class c on c.oid = a.attrelid \
         where a.attname = 'paciente_id' and c.relkind in ('r','p') and c.relnamespace = 'public'::regnamespace and not a.attisdropped order by 1")
        .fetch_all(&dono).await.unwrap();
    let lista: Vec<(String, String, String)> =
        sqlx::query_as("select * from tabelas_do_paciente() order by tabela collate \"C\"")
            .fetch_all(&dono)
            .await
            .unwrap();
    assert_eq!(do_banco, lista.iter().map(|l| l.0.clone()).collect::<Vec<_>>());
    // Toda tabela que troca de dono segue o cadastro que ficou, e nenhuma trava de linha dela barra a troca.
    let sem: Vec<String> = sqlx::query_scalar(
        "select tabela || ' ' || coalesce((select string_agg(tgname, ',') from pg_trigger t where t.tgrelid = tabela::regclass and not t.tgisinternal \
             and t.tgtype & 19 = 19 and pg_get_triggerdef(t.oid) not like '%juntando()%'), 'sem a_segue_cadastro') \
         from tabelas_do_paciente() where regra <> 'propria' and (exists (select 1 from pg_trigger t where t.tgrelid = tabela::regclass \
             and not t.tgisinternal and t.tgtype & 19 = 19 and pg_get_triggerdef(t.oid) not like '%juntando()%') \
           or not exists (select 1 from pg_trigger t where t.tgrelid = tabela::regclass and t.tgname = 'a_segue_cadastro'))")
        .fetch_all(&dono).await.unwrap();
    assert!(sem.is_empty(), "{sem:?}");
    // Quem aponta para `pacientes` com outro nome de coluna também conta.
    let outras: Vec<String> = sqlx::query_scalar(
        "select conrelid::regclass::text from pg_constraint where contype = 'f' and confrelid = 'pacientes'::regclass \
           and conrelid::regclass::text not in (select tabela from tabelas_do_paciente()) order by 1")
        .fetch_all(&dono).await.unwrap();
    assert_eq!(
        BTreeSet::from_iter(outras.iter().map(String::as_str)),
        BTreeSet::from(["juncao_recusas", "juncoes", "pacientes"])
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn sugere_so_quem_parece(dono: PgPool) {
    let b = banca(dono).await;
    let n = Some("1980-02-01");
    let ana = paciente(&b, 0, "Ana Souza", n, Some("(11) 90000-0001"), Some("52998224725")).await;
    let ana2 = paciente(&b, 0, "ANA SOUZA", n, None, None).await;
    let bia = paciente(&b, 0, "Bia Alves Lima", Some("1990-01-01"), None, None).await;
    let bia2 = paciente(&b, 0, "Bia Lima", Some("1990-01-01"), None, None).await;
    let caio = paciente(&b, 0, "Caio Reis", None, Some("11 98888-7777"), None).await;
    let caio2 = paciente(&b, 0, "Caio R.", None, Some("+55 (11) 98888-7777"), None).await;
    // Mãe e filha com o mesmo telefone, homônimas de idades diferentes e a vizinha não são repetidas.
    paciente(&b, 0, "Marta Reis", None, Some("11 98888-7777"), None).await;
    paciente(&b, 0, "Bia Lima", Some("2001-01-01"), None, None).await;
    paciente(&b, 1, "Caio Reis", None, Some("11 98888-7777"), None).await;
    let v = b.pede(0, R, "GET", "/repetidos", None).await.1;
    let pares: BTreeSet<Vec<String>> = v["itens"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| {
            let mut p: Vec<String> = i["fichas"]
                .as_array()
                .unwrap()
                .iter()
                .map(|f| f["id"].as_str().unwrap().to_owned())
                .collect();
            p.sort();
            p
        })
        .collect();
    let par = |a: Uuid, b: Uuid| {
        let mut p = vec![a.to_string(), b.to_string()];
        p.sort();
        p
    };
    assert_eq!(pares, BTreeSet::from([par(ana, ana2), par(bia, bia2), par(caio, caio2)]), "{v}");
    assert_eq!(v["itens"][0]["iguais"], json!(["nome", "nascimento"]));
    assert!(!v.to_string().contains("52998224725"), "o CPF não vai na lista");

    let r = |d: bool| Some(json!({ "um": bia2, "outro": bia, "diferentes": d }));
    assert_eq!(b.pede(0, R, "POST", "/repetidos/recusar", r(true)).await.0, S::NO_CONTENT);
    assert_eq!(b.pede(0, R, "GET", "/repetidos", None).await.1["itens"].as_array().unwrap().len(), 2);
    assert_eq!(b.pede(0, R, "POST", "/repetidos/recusar", r(false)).await.0, S::NO_CONTENT);
    assert_eq!(b.pede(0, R, "GET", "/repetidos", None).await.1["itens"].as_array().unwrap().len(), 3);
    assert_eq!(b.pede(1, R, "GET", "/repetidos", None).await.1["itens"], json!([]));
    assert_eq!(b.pede(1, R, "POST", "/repetidos/recusar", r(true)).await.0, S::NOT_FOUND);
    for c in [P, E, F] {
        assert_eq!(b.pede(0, c, "GET", "/repetidos", None).await.0, S::FORBIDDEN);
        assert_eq!(b.pede(0, c, "POST", "/repetidos/recusar", r(true)).await.0, S::FORBIDDEN);
    }
}

/// De quem é cada linha, em todas as tabelas. É o retrato que precisa voltar igual.
async fn retrato(b: &Banca) -> Vec<String> {
    let t: Vec<(String, String)> =
        sqlx::query_as("select tabela, chave from tabelas_do_paciente() where regra <> 'propria' order by 1")
            .fetch_all(&b.dono)
            .await
            .unwrap();
    let sql = t
        .iter()
        .map(|(t, c)| {
            format!("select '{t} ' || {c}::text || ' ' || paciente_id from {t} where paciente_id is not null")
        })
        .collect::<Vec<_>>()
        .join(" union all ")
        + " union all select 'indicou ' || id || ' ' || indicado_por from contatos where indicado_por is not null order by 1";
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql)).fetch_all(&b.dono).await.unwrap()
}

/// Uma linha de cada tipo, com o que é fixo já fixo: evolução encerrada, receita assinada, pagamento confirmado.
async fn povoa(b: &Banca, de: Uuid) {
    let c = &b.casas[0];
    let sql = format!(
        "insert into tipos_atendimento (clinica_id, id, nome, duracao_min) values ('{c}', gen_random_uuid(), 'Consulta', 30) on conflict do nothing; \
         insert into compromissos (clinica_id, id, paciente_id, profissional_id, sala_id, tipo_id, inicio, fim, criado_por) \
           select '{c}', gen_random_uuid(), '{de}', '{prof}', '{sala}', id, now() + interval '9 days', now() + interval '9 days 30 min', '{u}' from tipos_atendimento where clinica_id = '{c}' limit 1; \
         insert into atendimentos (clinica_id, id, paciente_id, profissional_id, situacao, texto, encerrado_em, encerrado_por, resumo_hash) \
           values ('{c}', gen_random_uuid(), '{de}', '{prof}', 'encerrado', 'Texto de exemplo', now(), '{u}', sha256('x')); \
         insert into receitas (clinica_id, id, paciente_id, profissional_id, situacao, itens, assinada_em, assinada_por, resumo_hash) \
           values ('{c}', gen_random_uuid(), '{de}', '{prof}', 'assinada', '[{{\"nome\":\"x\"}}]', now(), '{u}', sha256('x')); \
         insert into alergias (clinica_id, id, paciente_id, substancia, gravidade, registrada_por) \
           values ('{c}', gen_random_uuid(), '{de}', 'Penicilina', 'grave', '{u}'), ('{c}', gen_random_uuid(), '{de}', 'Dipirona', 'leve', '{u}'); \
         insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, forma, dia, vence_em, confirmado_em, confirmado_por, paciente_id, criado_por) \
           values ('{c}', gen_random_uuid(), 'entrada', 'confirmado', 'Consulta', 'consulta', 10000, 'pix', current_date, current_date, now(), '{u}', '{de}', '{u}'); \
         insert into exames (clinica_id, id, paciente_id, nome, feito_em, registrado_por) values ('{c}', gen_random_uuid(), '{de}', 'Glicemia', current_date, '{u}'); \
         insert into consentimentos (clinica_id, id, paciente_id, finalidade, aceita, origem, usuario_id) values ('{c}', gen_random_uuid(), '{de}', 'mensagens', true, 'balcão', '{u}'); \
         insert into arcadas (clinica_id, paciente_id, dentes, plano, mudada_por) values ('{c}', '{de}', '{{}}', '[]', '{u}'); \
         insert into arcada_versoes (clinica_id, paciente_id, versao, dentes, plano, usuario_id) values ('{c}', '{de}', 1, '{{}}', '[]', '{u}') on conflict do nothing; \
         insert into contatos (clinica_id, id, nome, paciente_id, criado_por) values ('{c}', gen_random_uuid(), 'Quem perguntou', '{de}', '{u}'); \
         insert into contatos (clinica_id, id, nome, indicado_por, criado_por) values ('{c}', gen_random_uuid(), 'Quem foi indicado', '{de}', '{u}'); \
         insert into procedimentos (clinica_id, id, nome, preco) values ('{c}', gen_random_uuid(), 'Retorno do plano', 5000); \
         insert into clube_planos (clinica_id, id, nome, preco) values ('{c}', gen_random_uuid(), 'Plano Ouro', 9900); \
         insert into clube_adesoes (clinica_id, id, plano_id, paciente_id, contrato, inicio, dia_vence, criada_por) \
           select '{c}', gen_random_uuid(), id, '{de}', '{{}}', current_date, 5, '{u}' from clube_planos where clinica_id = '{c}'; \
         insert into clube_pessoas (clinica_id, adesao_id, paciente_id, titular, desde) select '{c}', id, '{de}', true, inicio from clube_adesoes where clinica_id = '{c}'; \
         insert into clube_usos (clinica_id, id, adesao_id, paciente_id, procedimento_id, dia, valor, por) \
           select '{c}', gen_random_uuid(), a.id, '{de}', p.id, current_date, 5000, '{u}' from clube_adesoes a, procedimentos p where a.clinica_id = '{c}' and p.clinica_id = '{c}' and p.nome = 'Retorno do plano'; \
         insert into pacientes_ficha (clinica_id, paciente_id, rua, cidade, uf, mae) values ('{c}', '{de}', 'Rua Velha', 'São Paulo', 'SP', 'Rosa Exemplo')",
        c = c.id,
        prof = c.profissional,
        sala = c.sala,
        u = c.pessoas[&P].id
    );
    sqlx::raw_sql(sqlx::AssertSqlSafe(sql)).execute(&b.dono).await.unwrap();
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn junta_tudo_e_devolve_tudo(dono: PgPool) {
    let b = banca(dono).await;
    let c = &b.casas[0];
    let nair = c.paciente;
    let velha =
        paciente(&b, 0, "Nair C. Coelho", Some("1968-03-10"), Some("11 90000-0009"), Some("52998224725"))
            .await;
    povoa(&b, velha).await;
    // A mesma alergia já está na ficha que fica, e o endereço dela tem só a cidade.
    sqlx::query("insert into alergias (clinica_id, id, paciente_id, substancia, gravidade, registrada_por) values ($1, gen_random_uuid(), $2, 'penicilina', 'grave', $3)")
        .bind(c.id).bind(nair).bind(c.pessoas[&P].id).execute(&b.dono).await.unwrap();
    sqlx::query("insert into pacientes_ficha (clinica_id, paciente_id, cidade) values ($1, $2, 'Osasco')")
        .bind(c.id)
        .bind(nair)
        .execute(&b.dono)
        .await
        .unwrap();
    let ficha = "select to_jsonb(p) - 'versao' || (to_jsonb(f) - 'versao') from pacientes p join pacientes_ficha f on f.paciente_id = p.id order by p.id";
    let (antes, fichas): (_, Vec<Value>) =
        (retrato(&b).await, sqlx::query_scalar(ficha).fetch_all(&b.dono).await.unwrap());

    let rota = format!("/pacientes/{velha}/juntar/{nair}");
    let v = b.pede(0, R, "GET", &rota, None).await.1;
    let (sai, fica) = (v["sai"]["versao"].as_i64().unwrap(), v["fica"]["versao"].as_i64().unwrap());
    let nomes: Vec<&str> =
        v["vai_junto"].as_array().unwrap().iter().map(|i| i["nome"].as_str().unwrap()).collect();
    assert!(
        nomes.contains(&"Itens do prontuário") && !nomes.contains(&"Receitas"),
        "a recepção vê só a soma: {nomes:?}"
    );
    assert_eq!(v["impede"], Value::Null);
    assert_eq!(retrato(&b).await, antes, "a prévia não muda nada");

    let p = pedido(sai as i32, fica as i32);
    let mut sem_pin = p.clone().unwrap();
    sem_pin["pin"] = json!("0000");
    assert_eq!(erro(&b, R, "POST", &rota, Some(sem_pin)).await.1, "pin_errado");
    assert_eq!(erro(&b, R, "POST", &rota, pedido(sai as i32, 99)).await.1, "versao_antiga");
    let (st, j) = b.pede(0, R, "POST", &rota, p.clone()).await;
    assert_eq!(st, S::CREATED, "{j}");
    let de_quem = retrato(&b).await;
    assert_eq!(
        de_quem.iter().filter(|l| l.ends_with(&velha.to_string())).count(),
        1,
        "só a alergia igual fica: {de_quem:?}"
    );
    let (cpf, tel, cidade, rua, mae): (String, String, String, Option<String>, String) = sqlx::query_as(
        "select cpf, telefone, cidade, rua, mae from pacientes p join pacientes_ficha f on f.paciente_id = p.id where p.id = $1").bind(nair).fetch_one(&b.dono).await.unwrap();
    assert_eq!(
        (cpf.as_str(), tel.as_str(), cidade.as_str(), rua, mae.as_str()),
        ("52998224725", "11 90000-0009", "Osasco", None, "Rosa Exemplo"),
        "completa o que falta, sem misturar endereços"
    );
    assert_eq!(
        b.pede(0, R, "GET", &format!("/pacientes/{velha}/ficha"), None).await.1["junto_de"]["id"],
        json!(nair)
    );
    assert_eq!(erro(&b, R, "POST", &rota, p).await.1, "versao_antiga");
    assert_eq!(erro(&b, R, "GET", &rota, None).await.1, "ja_juntado");

    // A tela velha ainda aberta marca na ficha que saiu: entra na que ficou.
    let r = b.pede(0, P, "POST", &format!("/pacientes/{velha}/exames"), Some(json!({ "nome": "Urina", "feito_em": "2026-01-01", "itens": [{ "nome": "Cor", "texto": "amarela" }] }))).await;
    assert_eq!(r.1["paciente_id"], json!(nair), "{}", r.1);
    // A trava continua de pé para todo o resto, mesmo para quem tenta se passar por junção.
    for sql in [
        "update receitas set paciente_id = paciente_id, itens = '[]'",
        "update atendimentos set texto = 'outro' where situacao = 'encerrado'",
    ] {
        let mut tx = b.app.tx_da_clinica(c.id).await.unwrap();
        sqlx::query("select set_config('app.juntando', 'sim', true)").execute(&mut *tx).await.unwrap();
        assert!(sqlx::raw_sql(sql).execute(&mut *tx).await.is_err(), "{sql}");
    }
    // O resumo assinado leva o id de antes: quem confere usa este.
    let mut tx = b.app.tx_da_clinica(c.id).await.unwrap();
    let antes_era: Uuid = sqlx::query_scalar(
        "select paciente_assinado('receitas', id, paciente_id, assinada_em) from receitas",
    )
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    assert_eq!(antes_era, velha);
    drop(tx);

    // Desfazer: cada linha volta ao dono, o que nasceu depois fica, e as duas fichas ficam como eram.
    let d = format!("/juncoes/{}/desfazer", j["id"].as_str().unwrap());
    let corpo = Some(json!({ "versao": 1, "motivo": "eram duas pessoas", "pin": PIN }));
    let (st, v) = b.pede(0, R, "POST", &d, corpo.clone()).await;
    assert_eq!(st, S::OK, "{v}");
    let depois: Vec<String> =
        retrato(&b).await.into_iter().filter(|l| antes.contains(l) || !l.starts_with("exames")).collect();
    assert_eq!(depois, antes);
    let f: Vec<Value> = sqlx::query_scalar(ficha).fetch_all(&b.dono).await.unwrap();
    assert_eq!(f, fichas);
    assert_eq!(erro(&b, R, "POST", &d, corpo).await.1, "versao_antiga");
    let h: Vec<String> = sqlx::query_scalar(
        "select acao from auditoria where alvo = 'paciente' and acao like '%fichas' order by quando",
    )
    .fetch_all(&b.dono)
    .await
    .unwrap();
    assert_eq!(h, ["juntou_fichas", "separou_fichas"]);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_que_impede_de_juntar(dono: PgPool) {
    let b = banca(dono).await;
    let c = &b.casas[0];
    let nair = c.paciente;
    let outra = paciente(&b, 0, "Nair Coelho", None, None, None).await;
    let rota = format!("/pacientes/{outra}/juntar/{nair}");
    for (p, g) in [(nair, "grave"), (outra, "leve")] {
        sqlx::query("insert into alergias (clinica_id, id, paciente_id, substancia, gravidade, registrada_por) values ($1, gen_random_uuid(), $2, 'Penicilina', $4, $3)")
            .bind(c.id).bind(p).bind(c.pessoas[&P].id).bind(g).execute(&b.dono).await.unwrap();
    }
    assert_eq!(b.pede(0, G, "GET", &rota, None).await.1["impede"]["codigo"], "alergia_diferente");
    assert_eq!(erro(&b, G, "POST", &rota, pedido(1, 1)).await, (S::CONFLICT, "alergia_diferente".into()));
    sqlx::query("update alergias set retirada_em = now(), retirada_motivo = 'erro de registro' where gravidade = 'leve'").execute(&b.dono).await.unwrap();
    for p in [nair, outra] {
        sqlx::query("insert into atendimentos (clinica_id, id, paciente_id, profissional_id) values ($1, gen_random_uuid(), $2, $3)")
            .bind(c.id).bind(p).bind(c.profissional).execute(&b.dono).await.unwrap();
    }
    assert_eq!(erro(&b, G, "POST", &rota, pedido(1, 1)).await.1, "atendimento_aberto");
    assert_eq!(
        erro(&b, G, "POST", &format!("/pacientes/{nair}/juntar/{nair}"), pedido(1, 1)).await.1,
        "ja_juntado"
    );
    for cargo in [P, E, F] {
        assert_eq!(b.pede(0, cargo, "GET", &rota, None).await.0, S::FORBIDDEN);
        assert_eq!(b.pede(0, cargo, "POST", &rota, pedido(1, 1)).await.0, S::FORBIDDEN);
        assert_eq!(b.pede(0, cargo, "GET", "/juncoes", None).await.0, S::FORBIDDEN);
    }
    // Ninguém junta com a ficha da clínica ao lado, em nenhum dos dois sentidos.
    let dela = b.casas[1].paciente;
    for r in
        [rota.clone(), format!("/pacientes/{dela}/juntar/{nair}"), format!("/pacientes/{nair}/juntar/{dela}")]
    {
        assert_eq!(b.pede(1, G, "GET", &r, None).await.0, S::NOT_FOUND);
        assert_eq!(b.pede(1, G, "POST", &r, pedido(1, 1)).await.0, S::NOT_FOUND);
    }
    sqlx::query("update atendimentos set texto = 'x', situacao = 'encerrado', encerrado_em = now(), encerrado_por = $1, resumo_hash = sha256('x') where paciente_id = $2")
        .bind(c.pessoas[&P].id).bind(outra).execute(&b.dono).await.unwrap();
    let (st, j) = b.pede(0, G, "POST", &rota, pedido(1, 1)).await;
    assert_eq!(st, S::CREATED, "{j}");
    let d = format!("/juncoes/{}/desfazer", j["id"].as_str().unwrap());
    let corpo = Some(json!({ "versao": 1, "motivo": "teste de vizinho", "pin": PIN }));
    assert_eq!(b.pede(1, G, "POST", &d, corpo.clone()).await.0, S::NOT_FOUND);
    assert_eq!(b.pede(1, G, "GET", "/juncoes", None).await.1["itens"], json!([]));
    // Juntou de novo por cima: desfaz da mais nova para a mais velha.
    let terceira = paciente(&b, 0, "Nair Coelho", None, None, None).await;
    let v: i32 = sqlx::query_scalar("select versao from pacientes where id = $1")
        .bind(nair)
        .fetch_one(&b.dono)
        .await
        .unwrap();
    assert_eq!(
        b.pede(0, G, "POST", &format!("/pacientes/{nair}/juntar/{terceira}"), pedido(v, 1)).await.0,
        S::CREATED
    );
    assert_eq!(erro(&b, G, "POST", &d, corpo).await.1, "junto_depois");
}

/// Uma pessoa está em um plano por vez, e o plano de cada ficha volta para ela quando se separa.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn plano_da_clinica_ao_juntar(dono: PgPool) {
    let b = banca(dono).await;
    let c = &b.casas[0];
    let nair = c.paciente;
    let outra = paciente(&b, 0, "Nair Coelho", None, None, None).await;
    povoa(&b, outra).await;
    // A que fica é dependente no mesmo plano.
    sqlx::query("insert into clube_pessoas (clinica_id, adesao_id, paciente_id, desde) select clinica_id, id, $1, inicio from clube_adesoes")
        .bind(nair).execute(&b.dono).await.unwrap();
    let rota = format!("/pacientes/{outra}/juntar/{nair}");
    let v = b.pede(0, G, "GET", &rota, None).await.1;
    assert_eq!(v["impede"]["codigo"], "dois_planos");
    assert!(v["impede"]["mensagem"].as_str().unwrap().contains("Tire uma delas do plano"));
    assert_eq!(erro(&b, G, "POST", &rota, pedido(1, 1)).await, (S::CONFLICT, "dois_planos".into()));
    sqlx::query("update clube_pessoas set saiu_em = current_date where paciente_id = $1")
        .bind(nair)
        .execute(&b.dono)
        .await
        .unwrap();
    assert_eq!(erro(&b, G, "POST", &rota, pedido(1, 1)).await.1, "ja_saiu_do_plano");
    let antes = retrato(&b).await;
    // Ao contrário dá certo: a que está no plano fica, e o passado da outra continua com ela.
    let volta = format!("/pacientes/{nair}/juntar/{outra}");
    let (st, j) = b.pede(0, G, "POST", &volta, pedido(1, 1)).await;
    assert_eq!(st, S::CREATED, "{j}");
    let d = format!("/juncoes/{}/desfazer", j["id"].as_str().unwrap());
    let corpo = Some(json!({ "versao": 1, "motivo": "eram duas pessoas", "pin": PIN }));
    assert_eq!(b.pede(0, G, "POST", &d, corpo).await.0, S::OK);
    assert_eq!(retrato(&b).await, antes);
}

/// A ficha do animal e o contato do tutor não se perdem: com tutores diferentes não junta, e com o mesmo volta igual.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn animais_so_se_juntam_com_o_mesmo_tutor(dono: PgPool) {
    let b = banca(dono).await;
    let c = &b.casas[0];
    let fone = Some("(11) 90000-0101");
    let mia = paciente(&b, 0, "Mia", None, fone, None).await;
    let mia2 = paciente(&b, 0, "Mia", None, fone, None).await;
    let (joana, outro) = (Uuid::now_v7(), Uuid::now_v7());
    for (id, nome) in [(joana, "Joana Prado"), (outro, "Celso Prado")] {
        sqlx::query("insert into tutores (clinica_id, id, nome, telefone) values ($1, $2, $3, $4)")
            .bind(c.id)
            .bind(id)
            .bind(nome)
            .bind(fone)
            .execute(&b.dono)
            .await
            .unwrap();
    }
    for (p, t) in [(mia, joana), (mia2, outro)] {
        sqlx::query(
            "insert into animais (clinica_id, paciente_id, tutor_id, especie) values ($1, $2, $3, 'gato')",
        )
        .bind(c.id)
        .bind(p)
        .bind(t)
        .execute(&b.dono)
        .await
        .unwrap();
    }
    let rota = format!("/pacientes/{mia2}/juntar/{mia}");
    assert_eq!(b.pede(0, G, "GET", &rota, None).await.1["impede"]["codigo"], "tutor_diferente");
    assert_eq!(erro(&b, G, "POST", &rota, pedido(1, 1)).await, (S::CONFLICT, "tutor_diferente".into()));

    sqlx::query("update animais set tutor_id = $1").bind(joana).execute(&b.dono).await.unwrap();
    let antes: Vec<(Uuid, Uuid)> = sqlx::query_as("select paciente_id, tutor_id from animais order by 1")
        .fetch_all(&b.dono)
        .await
        .unwrap();
    let (st, j) = b.pede(0, G, "POST", &rota, pedido(1, 1)).await;
    assert_eq!(st, S::CREATED, "{j}");
    let d = format!("/juncoes/{}/desfazer", j["id"].as_str().unwrap());
    let corpo = Some(json!({ "versao": 1, "motivo": "eram dois gatos", "pin": PIN }));
    let (st, v) = b.pede(0, G, "POST", &d, corpo).await;
    assert!(st.is_success(), "{v}");
    let depois: Vec<(Uuid, Uuid)> = sqlx::query_as("select paciente_id, tutor_id from animais order by 1")
        .fetch_all(&b.dono)
        .await
        .unwrap();
    assert_eq!(antes, depois);
}

/// O convênio e o vínculo andam juntos: completam a ficha que fica quando ela não tem quem pague, e voltam os dois.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn juntar_leva_o_convenio_ligado(dono: PgPool) {
    let b = banca(dono).await;
    let (casa, fica) = (b.casas[0].id, b.casas[0].paciente);
    let (cedro, lavanda) = (Uuid::now_v7(), Uuid::now_v7());
    sqlx::query(
        "insert into convenios (clinica_id, id, nome) values ($1, $2, 'Cedro Saúde'), ($1, $3, 'Lavanda')",
    )
    .bind(casa)
    .bind(cedro)
    .bind(lavanda)
    .execute(&b.dono)
    .await
    .unwrap();
    let sai = paciente(&b, 0, "Nair C. Coelho", None, None, None).await;
    let paga = async |id: Uuid| -> (Option<String>, Option<Uuid>) {
        sqlx::query_as("select convenio, convenio_id from pacientes where id = $1")
            .bind(id)
            .fetch_one(&b.dono)
            .await
            .unwrap()
    };
    let por = async |id: Uuid, texto: Option<&str>| {
        sqlx::query("update pacientes set convenio = $2 where id = $1")
            .bind(id)
            .bind(texto)
            .execute(&b.dono)
            .await
            .unwrap();
    };
    for (do_que_fica, certo) in [
        (None, (Some("Cedro Saúde".to_owned()), Some(cedro))),
        // Quem já tem convênio continua com o seu, ligado ou só escrito, sem misturar o nome de um com o vínculo do outro.
        (Some("Lavanda"), (Some("Lavanda".into()), Some(lavanda))),
        (Some("Plano Aurora"), (Some("Plano Aurora".into()), None)),
    ] {
        por(sai, Some("Cedro Saúde")).await;
        por(fica, do_que_fica).await;
        let antes = (paga(sai).await, paga(fica).await);
        let rota = format!("/pacientes/{sai}/juntar/{fica}");
        let v = b.pede(0, R, "GET", &rota, None).await.1;
        let p =
            pedido(v["sai"]["versao"].as_i64().unwrap() as i32, v["fica"]["versao"].as_i64().unwrap() as i32);
        let (st, j) = b.pede(0, R, "POST", &rota, p).await;
        assert_eq!(st, S::CREATED, "{j}");
        assert_eq!(paga(fica).await, certo);
        let d = format!("/juncoes/{}/desfazer", j["id"].as_str().unwrap());
        let corpo = json!({ "versao": 1, "motivo": "eram duas pessoas", "pin": PIN });
        let (st, v) = b.pede(0, R, "POST", &d, Some(corpo)).await;
        assert_eq!(st, S::OK, "{v}");
        assert_eq!((paga(sai).await, paga(fica).await), antes);
    }
}
