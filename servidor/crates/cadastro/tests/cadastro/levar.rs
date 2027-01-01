use std::io::Read as _;

use apoio::{Banca, PIN};
use axum::http::StatusCode as S;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::{E, F, G, P, R, banca, erro};

/// As vagas de saída são do servidor inteiro, e aqui todos os testes são o mesmo servidor: um de cada vez.
static FILA: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

async fn zip(b: &Banca, casa: usize) -> std::collections::BTreeMap<String, String> {
    let corpo = json!({ "pin": PIN }).to_string().into_bytes();
    let (st, h, v) = b.pede_arquivo(casa, G, "POST", "/levar", corpo).await;
    assert_eq!(st, S::OK, "{}", String::from_utf8_lossy(&v));
    assert_eq!(h["content-type"], "application/zip");
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(v)).unwrap();
    let abertas: Vec<usize> = (0..z.len()).filter(|i| !z.by_index_raw(*i).unwrap().encrypted()).collect();
    abertas
        .into_iter()
        .map(|i| {
            let mut a = z.by_index(i).unwrap();
            let mut t = String::new();
            a.read_to_string(&mut t).unwrap();
            let nome = a.name().unwrap().into_owned();
            (nome, t)
        })
        .collect()
}

/// O que a pessoa contou na pré-consulta: um aviso de quem lê prontuário e outro da recepção.
async fn aviso_de_alergia(b: &Banca) {
    let c = &b.casas[0];
    sqlx::query(
        "with p as (update pacientes set alergia_perguntada_em = now(), alergia_perguntada_por = $3 where clinica_id = $1 and id = $2) \
         insert into avisos_paciente (clinica_id, id, paciente_id, tipo, assunto_id, dados) \
         select $1, gen_random_uuid(), $2, t, gen_random_uuid(), jsonb_build_object('substancia', case t when 'alergia' then 'Dipirona' end) \
         from unnest(array['alergia','cadastro']) t",
    )
    .bind(c.id)
    .bind(c.paciente)
    .bind(c.pessoas[&P].id)
    .execute(&b.dono)
    .await
    .unwrap();
}

/// Se falhou: tabela nova. Diga em `levar.rs` se ela vai no arquivo da clínica, e com que permissão, ou por que fica.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn toda_tabela_foi_decidida(dono: PgPool) {
    let do_banco: Vec<String> = sqlx::query_scalar(
        "select c.relname::text from pg_attribute a join pg_class c on c.oid = a.attrelid \
         where a.attname = 'clinica_id' and c.relkind in ('r','p') and c.relnamespace = 'public'::regnamespace and not a.attisdropped order by 1")
        .fetch_all(&dono).await.unwrap();
    assert_eq!(cadastro::tabelas_decididas(), do_banco);
    // Coluna com cara de segredo, em tabela que sai, precisa estar escondida.
    let suspeitas: Vec<String> = sqlx::query_scalar(
        "select c.relname || '.' || a.attname from pg_attribute a join pg_class c on c.oid = a.attrelid \
         where c.relkind = 'r' and c.relname = any($1) and a.attname ~ '(senha|pin_|hash|token|segredo|_passe|^passe|resumo)' and a.atttypid <> 'bytea'::regtype order by 1")
        .bind(cadastro::tabelas_que_saem()).fetch_all(&dono).await.unwrap();
    assert_eq!(
        suspeitas,
        [
            // É o número que o convênio dá ao autorizar, e se a autorização pede um.
            "autorizacoes.senha",
            // É o número da fila, que a TV mostra.
            "compromissos.senha",
            "convenio_servicos.pede_senha",
            "producao.senha",
            "repasse_fechamentos.resumo",
            "usuarios.pin_erros",
            "usuarios.pin_hash",
            "usuarios.pin_preso_ate",
            "usuarios.senha_hash"
        ]
    );
}

/// Se falhou: tabela nova pendurada numa da pessoa. Diga em `levar.rs` se ela vai na ficha que a pessoa leva (`FILHAS`),
/// ou por que é só da casa (`SO_DA_CASA`).
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_que_depende_da_pessoa_foi_decidido(dono: PgPool) {
    let soltas: Vec<String> = sqlx::query_scalar(
        "select distinct f.conrelid::regclass::text from pg_constraint f \
         where f.contype = 'f' and f.confrelid::regclass::text in (select tabela from tabelas_do_paciente()) \
           and f.conrelid::regclass::text not in (select tabela from tabelas_do_paciente()) \
           and f.conrelid::regclass::text = any($1) and f.conrelid::regclass::text <> all($2) order by 1",
    )
    .bind(cadastro::tabelas_que_saem())
    .bind(cadastro::filhas_decididas())
    .fetch_all(&dono)
    .await
    .unwrap();
    assert!(soltas.is_empty(), "{soltas:?}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_clinica_leva_o_que_e_dela(dono: PgPool) {
    let _fila = FILA.lock().await;
    let b = banca(dono).await;
    let c = &b.casas[0];
    sqlx::query("update pacientes set nome = '=1+1;\"Nair\"', telefone = '+55 11 90000-0001' where id = $1")
        .bind(c.paciente)
        .execute(&b.dono)
        .await
        .unwrap();
    sqlx::query("insert into alergias (clinica_id, id, paciente_id, substancia, gravidade, registrada_por) values ($1, gen_random_uuid(), $2, 'Penicilina', 'grave', $3)")
        .bind(c.id).bind(c.paciente).bind(c.pessoas[&P].id).execute(&b.dono).await.unwrap();
    aviso_de_alergia(&b).await;
    let z = zip(&b, 0).await;
    let a = &z["avisos_paciente.csv"];
    assert!(a.contains("cadastro") && !a.contains("Dipirona"), "gerência não lê o que a pessoa contou: {a}");
    let p = &z["pacientes.csv"];
    assert!(!p.contains("alergia"), "{p}");
    assert!(
        p.starts_with("\u{feff}id;nome;") && p.contains("\"'=1+1;\"\"Nair\"\"\"") && p.contains("'+55 11"),
        "{p}"
    );
    assert_eq!(p.lines().count(), 2, "só os da casa");
    let u = &z["usuarios.csv"];
    assert!(!u.contains("argon2") && !u.contains("senha_hash") && !u.contains("pin_hash"), "{u}");
    let tudo: String = z.values().cloned().collect();
    assert!(!tudo.contains(&c.id.to_string()) || !z.contains_key("sessoes.csv"));
    assert!(!tudo.contains(&b.casas[1].paciente.to_string()), "nada da casa ao lado");
    // Gerência não lê prontuário: ele sai fechado, e o papel diz com quem está a senha.
    let leia = &z["LEIA-ME.txt"];
    assert!(
        !z.contains_key("alergias.csv") && leia.contains("- pasta prontuario: a senha está com "),
        "{leia}"
    );
    // Com o acesso dado, vai.
    sqlx::query("update usuarios set permissoes_mais = 1 << 6 where id = $1")
        .bind(c.pessoas[&G].id)
        .execute(&b.dono)
        .await
        .unwrap();
    let banca2 = zip(&b, 1).await;
    assert!(!banca2.contains_key("alergias.csv"));
    let n: i64 = sqlx::query_scalar("select count(*) from auditoria where acao = 'levou_dados'")
        .fetch_one(&b.dono)
        .await
        .unwrap();
    assert_eq!(n, 2);

    assert_eq!(erro(&b, G, "POST", "/levar", Some(json!({ "pin": "0000" }))).await.1, "pin_errado");
    for cargo in [R, P, E, F] {
        assert_eq!(b.pede(0, cargo, "POST", "/levar", Some(json!({ "pin": PIN }))).await.0, S::FORBIDDEN);
    }
}

/// Só quem escreveu lê a conversa com o Assistente. O arquivo é da gerência, então ela não vai, nem o que a IA leu.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_conversa_de_cada_um_fica(dono: PgPool) {
    let _fila = FILA.lock().await;
    let b = banca(dono).await;
    let c = &b.casas[0];
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "insert into assistente_conversas (clinica_id, id, usuario_id, titulo) values ('{0}', '{0}', '{1}', 'Titulo guardado'); \
         insert into assistente_falas (clinica_id, conversa_id, id, n, quem, conteudo) \
           values ('{0}', '{0}', '{0}', 1, 'pessoa', '{{\"texto\":\"Fala guardada\"}}'); \
         insert into ia_pedidos (clinica_id, id, usuario_id, assunto, saiu, situacao, resultado) values \
           ('{0}', gen_random_uuid(), '{1}', 'conversa', '[]', 'pronto', '{{\"fala\":\"Lido guardado\"}}'), \
           ('{0}', gen_random_uuid(), '{1}', 'numeros', '[]', 'pronto', '{{\"porque\":\"Conta que vai\"}}')",
        c.id, c.pessoas[&R].id
    )))
    .execute(&b.dono)
    .await
    .unwrap();
    // Mesmo com o acesso ao prontuário, que é o que abre os pedidos à IA.
    sqlx::query("update usuarios set permissoes_mais = 1 << 6 where id = $1")
        .bind(c.pessoas[&G].id)
        .execute(&b.dono)
        .await
        .unwrap();
    let z = zip(&b, 0).await;
    let tudo: String = z.values().cloned().collect();
    assert!(!tudo.contains("guardad"), "a conversa saiu");
    assert!(
        tudo.contains("Conta que vai") && z["ia_pedidos.csv"].lines().count() == 2,
        "o resto da conta de uso vai"
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_pessoa_leva_a_ficha_dela(dono: PgPool) {
    let _fila = FILA.lock().await;
    let b = banca(dono).await;
    let c = &b.casas[0];
    sqlx::query("insert into alergias (clinica_id, id, paciente_id, substancia, gravidade, registrada_por) values ($1, gen_random_uuid(), $2, 'Penicilina', 'grave', $3)")
        .bind(c.id).bind(c.paciente).bind(c.pessoas[&P].id).execute(&b.dono).await.unwrap();
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "insert into tipos_atendimento (clinica_id, id, nome, duracao_min) values ('{0}', '{0}', 'Consulta', 30); \
         insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, criado_por) \
           values ('{0}', '{0}', '{1}', '{2}', '{0}', '2026-12-21T13:00Z', '2026-12-21T13:30Z', '{3}'); \
         insert into videos (clinica_id, id, compromisso_id, paciente_id, passe_equipe) \
           values ('{0}', '{0}', '{0}', '{1}', sha256('exemplo')); \
         insert into atendimentos (clinica_id, id, paciente_id, profissional_id, texto, ajuda_ia) \
           values ('{0}', '{0}', '{1}', '{2}', 'Dor no joelho.', '[{{\"de\":\"notas\",\"linhas\":2}}]'); \
         insert into pacotes (clinica_id, id, paciente_id, nome, total, preco, vendido_em, criado_por) \
           values ('{0}', '{0}', '{1}', 'Dez sessões', 10, 100000, '2026-11-01', '{3}'); \
         insert into pacote_usos (clinica_id, id, pacote_id, dia) values ('{0}', '{0}', '{0}', '2026-12-01')",
        c.id, c.paciente, c.profissional, c.pessoas[&P].id
    )))
    .execute(&b.dono)
    .await
    .unwrap();
    let rota = format!("/pacientes/{}/levar", c.paciente);
    let pin = || Some(json!({ "pin": PIN }));
    aviso_de_alergia(&b).await;
    let (st, v) = b.pede(0, P, "POST", &rota, pin()).await;
    assert_eq!(v["dados"]["avisos_paciente"].as_array().unwrap().len(), 2, "{v}");
    assert!(v["dados"]["pacientes"][0]["alergia_perguntada_em"].is_string(), "{v}");
    assert_eq!(
        (st, &v["dados"]["alergias"][0]["substancia"], &v["dados"]["pacientes"][0]["nome"]),
        (S::OK, &json!("Penicilina"), &json!("Nair Coelho")),
        "{v}"
    );
    assert!(v["dados"]["alergias"][0].get("clinica_id").is_none());
    assert_eq!(v["dados"]["atendimentos"][0]["ajuda_ia"][0]["linhas"], 2, "a ajuda da IA vai junto: {v}");
    // A sessão gasta do pacote vai junto do pacote, e nenhum resumo ou segredo sai para a pessoa.
    assert!(
        v["aviso"].as_str().unwrap().starts_with("Sem os pagamentos"),
        "quem atende não vê o dinheiro: {v}"
    );
    let dinheiro = b.pede(0, G, "POST", &rota, pin()).await.1;
    assert_eq!(dinheiro["dados"]["pacote_usos"][0]["dia"], "2026-12-01", "{dinheiro}");
    let video = v["dados"]["videos"][0].as_object().unwrap();
    assert!(!video.keys().any(|k| k.contains("hash") || k.contains("passe")), "{video:?}");
    let v = b.pede(0, R, "POST", &rota, pin()).await.1;
    assert!(
        v["dados"].get("alergias").is_none_or(Value::is_null)
            && v["aviso"].as_str().unwrap().contains("Sem o prontuário"),
        "{v}"
    );
    assert_eq!(v["dados"]["avisos_paciente"].as_array().unwrap().len(), 1, "só o da recepção: {v}");
    let d = v["dados"].to_string();
    assert!(!d.contains("Dipirona") && !d.contains("alergia_perguntada"), "{v}");
    assert_eq!(erro(&b, P, "POST", &rota, Some(json!({ "pin": "0000" }))).await.1, "pin_errado");
    // Clínica suspensa não escreve, mas leva o que é dela.
    sqlx::query("insert into contratos (clinica_id, plano_id, situacao, aviso, responsavel) select $1, id, 'suspensa', 'Fale com a Silvea.', 'Exemplo' from planos limit 1")
        .bind(c.id).execute(&b.dono).await.unwrap();
    b.app.esquece(c.id).await;
    assert_eq!(
        erro(&b, R, "POST", "/repetidos/recusar", Some(json!({ "um": c.id, "outro": c.paciente }))).await.1,
        "clinica_suspensa"
    );
    assert_eq!(b.pede(0, R, "POST", &rota, pin()).await.0, S::OK);
    assert!(!zip(&b, 0).await.is_empty());
    assert_eq!(b.pede(1, P, "POST", &rota, pin()).await.0, S::NOT_FOUND);
    sqlx::query("update usuarios set permissoes_menos = 1 << 3 where id = $1")
        .bind(c.pessoas[&F].id)
        .execute(&b.dono)
        .await
        .unwrap();
    let h: Vec<Value> =
        sqlx::query_scalar("select detalhe from auditoria where acao = 'levou_ficha' order by quando")
            .fetch_all(&b.dono)
            .await
            .unwrap();
    assert_eq!(
        h,
        [
            json!({ "com_prontuario": true }),
            json!({ "com_prontuario": false }),
            json!({ "com_prontuario": false }),
            json!({ "com_prontuario": false })
        ]
    );
}

/// A vaga já foi uma só para o servidor inteiro: uma clínica com a rede lenta trancava todas as outras.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_baixa_devagar_nao_tranca_a_vizinha(dono: PgPool) {
    let _fila = FILA.lock().await;
    let b = banca(dono).await;
    let corpo = || json!({ "pin": PIN }).to_string().into_bytes();
    let parada = b.abre(0, G, "POST", "/levar", corpo(), &[]).await;
    assert_eq!(parada.status(), S::OK);
    let pin = || Some(json!({ "pin": PIN }));
    assert_eq!(erro(&b, G, "POST", "/levar", pin()).await, (S::CONFLICT, "ja_levando".to_owned()));
    assert!(!zip(&b, 1).await.is_empty());
    // Fechou a aba: a vaga volta sozinha.
    drop(parada);
    for _ in 0..100 {
        if b.pede_arquivo(0, G, "POST", "/levar", corpo()).await.0 == S::OK {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("a vaga não voltou");
}

/// O que saiu fechado, aberto com a senha.
fn abre(v: &[u8], pasta: &str, senha: &str) -> std::collections::BTreeMap<String, Vec<u8>> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(v)).unwrap();
    (0..z.len())
        .filter_map(|i| {
            let fechada = z.by_index_raw(i).unwrap();
            let nome = fechada.name().unwrap().into_owned();
            let e_dela = fechada.encrypted() && nome.starts_with(pasta);
            drop(fechada);
            e_dela.then(|| {
                let mut b = vec![];
                z.by_index_decrypt(i, senha.as_bytes()).unwrap().read_to_end(&mut b).unwrap();
                (nome, b)
            })
        })
        .collect()
}

/// Levar tudo não depende de a gerência ler prontuário, nem dá a ela esse acesso: a senha fica com quem atende.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_prontuario_sai_fechado_para_quem_nao_o_le(dono: PgPool) {
    let _fila = FILA.lock().await;
    let b = banca(dono).await;
    let c = &b.casas[0];
    sqlx::query("insert into alergias (clinica_id, id, paciente_id, substancia, gravidade, registrada_por) values ($1, gen_random_uuid(), $2, 'Penicilina', 'grave', $3)")
        .bind(c.id).bind(c.paciente).bind(c.pessoas[&P].id).execute(&b.dono).await.unwrap();
    aviso_de_alergia(&b).await;
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "insert into anexos (clinica_id, id, paciente_id, tipo, titulo, formato, tamanho, pedacos, sha256, situacao, enviado_por) \
           values ('{0}', '{0}', '{1}', 'exame', 'Exame da Nair', 'pdf', 9, 2, sha256('x'), 'subindo', '{2}'); \
         insert into anexo_pedacos (clinica_id, anexo_id, n, bytes) values ('{0}', '{0}', 0, '%PDF-'), ('{0}', '{0}', 1, 'fim!'); \
         update anexos set situacao = 'pronto' where id = '{0}'",
        c.id, c.paciente, c.pessoas[&P].id
    )))
    .execute(&b.dono)
    .await
    .unwrap();
    // Encerrada ou só para leitura, ela leva do mesmo jeito, e quem atende ainda abre.
    sqlx::query("insert into contratos (clinica_id, plano_id, situacao, aviso, responsavel) select $1, id, 'suspensa', 'Fale com a Silvea.', 'Exemplo' from planos limit 1")
        .bind(c.id).execute(&b.dono).await.unwrap();
    b.app.esquece(c.id).await;

    let previa = b.pede(0, G, "GET", "/levar/previa", None).await;
    assert_eq!(previa.0, S::OK, "{}", previa.1);
    assert_eq!((&previa.1["arquivos"], &previa.1["bytes"]), (&json!(1), &json!(9)), "{}", previa.1);
    assert!(!previa.1["fechadas"][0]["quem_abre"].as_array().unwrap().is_empty(), "{}", previa.1);

    let corpo = json!({ "pin": PIN, "arquivos": true }).to_string().into_bytes();
    let (st, _, v) = b.pede_arquivo(0, G, "POST", "/levar", corpo).await;
    assert_eq!(st, S::OK);
    // Nem nome de gente nem nome de arquivo aparece na lista, que se lê sem senha.
    assert!(!String::from_utf8_lossy(&v).contains("Exame da Nair"));
    if let Ok(onde) = std::env::var("GUARDA_ZIP") {
        std::fs::write(&onde, &v).unwrap();
    }

    let id: String =
        b.pede(0, P, "GET", "/levar/senhas", None).await.1["itens"][0]["id"].as_str().unwrap().into();
    let rota = format!("/levar/senhas/{id}");
    let pin = || Some(json!({ "pin": PIN }));
    let (st, r) = b.pede(0, P, "POST", &rota, pin()).await;
    assert_eq!(st, S::OK, "{r}");
    let senha = r["senha"].as_str().unwrap();
    if let Ok(onde) = std::env::var("GUARDA_ZIP") {
        std::fs::write(format!("{onde}.senha"), senha).unwrap();
    }
    let d = abre(&v, "prontuario/", senha);
    let t = |n: &str| String::from_utf8_lossy(&d[&format!("prontuario/{n}")]).into_owned();
    assert!(t("alergias.csv").contains("Penicilina") && t("avisos_paciente.csv").contains("Dipirona"));
    assert!(t("pacientes.csv").contains("Nair Coelho"));
    assert_eq!(d[&format!("prontuario/arquivos/{}.pdf", c.id)], b"%PDF-fim!");

    // Quem baixou não lê a senha, e a casa ao lado nem sabe que ela existe.
    assert_eq!(b.pede(0, G, "GET", "/levar/senhas", None).await.0, S::FORBIDDEN);
    assert_eq!(b.pede(0, G, "POST", &rota, pin()).await.0, S::FORBIDDEN);
    assert_eq!(b.pede(0, R, "POST", &rota, pin()).await.0, S::FORBIDDEN);
    assert_eq!(b.pede(1, P, "POST", &rota, pin()).await.0, S::NOT_FOUND);
    assert_eq!(b.pede(1, P, "GET", "/levar/senhas", None).await.1["itens"], json!([]));
    assert_eq!(erro(&b, P, "POST", &rota, Some(json!({ "pin": "0000" }))).await.1, "pin_errado");
    for cargo in [R, P, E, F] {
        assert_eq!(b.pede(0, cargo, "GET", "/levar/previa", None).await.0, S::FORBIDDEN);
    }

    // Fica escrito quem levou e quem viu a senha, e quem atende recebe o aviso.
    let h: Vec<(String, Value)> =
        sqlx::query_as("select acao, detalhe from auditoria where clinica_id = $1 and acao in ('levou_dados', 'viu_senha_do_arquivo') order by id")
            .bind(c.id)
            .fetch_all(&b.dono)
            .await
            .unwrap();
    assert_eq!(h.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["levou_dados", "viu_senha_do_arquivo"]);
    assert_eq!((&h[0].1["prontuario_fechado"], &h[0].1["com_prontuario"]), (&json!(true), &json!(false)));
    assert!(!h.iter().any(|x| x.1.to_string().contains(senha)), "a senha não fica no histórico");
    let avisos: i64 = sqlx::query_scalar(
        "select count(*) from tarefas where clinica_id = $1 and para = $2 and texto like '%senha está em Minha conta%'",
    )
    .bind(c.id)
    .bind(c.pessoas[&P].id)
    .fetch_one(&b.dono)
    .await
    .unwrap();
    assert_eq!(avisos, 1);
}

/// Em clínica de duas profissões, a senha de uma não abre a pasta da outra, e quem atende numa não vê a da outra.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cada_profissao_tem_a_propria_pasta(dono: PgPool) {
    let _fila = FILA.lock().await;
    let b = banca(dono).await;
    let c = &b.casas[0];
    let (outra, nome) = b.duas_profissoes("medica", "psicologia").await;
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "insert into atendimentos (clinica_id, id, paciente_id, profissional_id, texto) values \
           ('{0}', gen_random_uuid(), '{1}', '{2}', 'Texto da medica'), ('{0}', gen_random_uuid(), '{1}', '{3}', 'Texto da psicologia')",
        c.id, c.paciente, c.profissional, outra
    )))
    .execute(&b.dono)
    .await
    .unwrap();
    let corpo = json!({ "pin": PIN }).to_string().into_bytes();
    let (st, _, v) = b.pede_arquivo(0, G, "POST", "/levar", corpo).await;
    assert_eq!(st, S::OK, "{nome}");
    let l = b.pede(0, P, "GET", "/levar/senhas", None).await.1;
    assert_eq!(l["itens"].as_array().unwrap().len(), 1, "só a da própria profissão: {l}");
    let rota = format!("/levar/senhas/{}", l["itens"][0]["id"].as_str().unwrap());
    let senha = b.pede(0, P, "POST", &rota, Some(json!({ "pin": PIN }))).await.1;
    let d = abre(&v, "prontuario-medica/", senha["senha"].as_str().unwrap());
    let t = String::from_utf8_lossy(&d["prontuario-medica/atendimentos.csv"]).into_owned();
    assert!(t.contains("Texto da medica") && !t.contains("Texto da psicologia"), "{t}");
    let alheia: uuid::Uuid =
        sqlx::query_scalar("select id from levar_senhas where clinica_id = $1 and area = 'psicologia'")
            .bind(c.id)
            .fetch_one(&b.dono)
            .await
            .unwrap();
    let r = b.pede(0, P, "POST", &format!("/levar/senhas/{alheia}"), Some(json!({ "pin": PIN }))).await;
    assert_eq!(r.0, S::NOT_FOUND);
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(&v[..])).unwrap();
    assert!(
        z.by_name_decrypt(
            "prontuario-psicologia/atendimentos.csv",
            senha["senha"].as_str().unwrap().as_bytes()
        )
        .is_err()
    );
}
