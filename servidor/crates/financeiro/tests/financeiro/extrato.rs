use std::fmt::Write as _;

use axum::http::StatusCode;
use nucleo::Cargo::{self, Enfermagem, Financeiro, Gerencia, Profissional, Recepcao};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::{Date, Duration};

use crate::comum::{Palco, R, e, palco};

const FORA: [Cargo; 3] = [Recepcao, Enfermagem, Profissional];

fn br(d: Date) -> String {
    format!("{:02}/{:02}/{}", d.day(), u8::from(d.month()), d.year())
}
fn csv(conta: &str, linhas: &[(Date, &str, i64)]) -> String {
    let mut t = format!("Conta;{conta}\nData;Histórico;Valor;Saldo\n");
    let mut saldo = 1_000_000;
    for (d, texto, v) in linhas {
        saldo += v;
        let n = |v: i64| format!("{}{},{:02}", if v < 0 { "-" } else { "" }, v.abs() / 100, v.abs() % 100);
        writeln!(t, "{};{texto};{};{}", br(*d), n(*v), n(saldo)).unwrap();
    }
    t
}
async fn manda(p: &Palco, casa: usize, c: Cargo, busca: &str, corpo: &str) -> R {
    let rota = format!("/extrato/arquivos?nome=extrato.csv{busca}");
    let (st, _, b) = p.b.pede_arquivo(casa, c, "POST", &rota, corpo.as_bytes().to_vec()).await;
    (st, serde_json::from_slice(&b).unwrap_or(Value::Null))
}
async fn chega(p: &Palco, busca: &str, corpo: &str) -> Value {
    let r = manda(p, 0, Financeiro, busca, corpo).await;
    assert_eq!(r.0, StatusCode::OK, "{}", r.1);
    r.1["chegou"][0].clone()
}
async fn ve(p: &Palco) -> Value {
    p.certo(Financeiro, "GET", "/extrato", Value::Null).await
}
/// As prontas de todos os meses, do jeito que a tela manda de volta.
fn prontas(v: &Value) -> Value {
    let soma = |c: &str| {
        v["meses"].as_array().unwrap().iter().map(|m| m["prontas"][c].as_i64().unwrap()).sum::<i64>()
    };
    json!({ "quantas": soma("quantas"), "entrou": soma("entrou"), "saiu": soma("saiu") })
}
fn pergunta<'a>(v: &'a Value, chave: &str) -> &'a Value {
    let itens = v["perguntas"]["itens"].as_array().unwrap();
    let i = itens.iter().position(|p| p["chave"] == chave);
    assert!(i.is_some(), "sem {chave}: {itens:?}");
    &itens[i.unwrap_or_default()]
}
/// O mês passado e os dois de antes, no dia `d`.
fn atras(p: &Palco, meses: i32, d: u8) -> Date {
    let mut m = p.hoje.replace_day(1).unwrap();
    for _ in 0..meses {
        m = m.previous_day().unwrap().replace_day(1).unwrap();
    }
    m.replace_day(d).unwrap()
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_financeiro_aparece_pronto_no_primeiro_dia(dono: PgPool) {
    let p = palco(dono).await;
    let nome: String = sqlx::query_scalar("select nome from pacientes where id = $1")
        .bind(p.paciente())
        .fetch_one(&p.b.dono)
        .await
        .unwrap();
    let pix = format!("PIX RECEBIDO {}", nome.to_uppercase());
    let mut linhas = vec![];
    for m in (1..=3).rev() {
        linhas.push((atras(&p, m, 5), "PAGTO JARDIM PARTICIPACOES", -450_000));
        linhas.push((atras(&p, m, 10), "CONTA DE ENERGIA REF 1", -(30_000 + i64::from(m) * 1000)));
        linhas.push((atras(&p, m, 12), pix.as_str(), 40_000));
        linhas.push((atras(&p, m, 12), "PIX RECEBIDO JOANA PRATES", 25_000));
        linhas.push((atras(&p, m, 20), "PIX ENVIADO MESMA TITULARIDADE", -100_000));
    }
    let a = csv("00012345", &linhas);

    for c in FORA {
        assert_eq!(manda(&p, 0, c, "", &a).await.0, StatusCode::FORBIDDEN);
    }
    p.barrados(&FORA, "GET", "/extrato", Value::Null).await;
    let r = chega(&p, "", &a).await;
    assert_eq!(
        (&r["conta"], &r["nova"], &r["novas"]),
        (&json!("Conta final 2345"), &json!(true), &json!(15))
    );
    let passo = p.b.passo(0).await;
    // Meses que se cruzam: só entra o que falta, e o que já estava continua uma vez só.
    linhas.push((atras(&p, 1, 21), "TARIFA PACOTE", -4_990));
    let r = chega(&p, "", &csv("00012345", &linhas[5..])).await;
    assert_eq!((&r["linhas"], &r["novas"], &r["nova"]), (&json!(11), &json!(1), &json!(false)), "{r}");

    let v = ve(&p).await;
    assert_eq!(v["meses"].as_array().unwrap().len(), 3);
    let m = &v["meses"][2];
    assert_eq!(
        (&m["entrou"], &m["saiu"], &m["andou"]),
        (&json!(65_000), &json!(485_990), &json!(100_000)),
        "{m}"
    );
    assert_eq!(v["contas"][0]["faltam"], json!([]));
    assert!(v["contas"][0]["saldo"].is_number() && v["previsao"]["sobra"].is_number(), "{v}");
    let repetem: Vec<&str> =
        v["repetem"].as_array().unwrap().iter().map(|r| r["grupo"].as_str().unwrap()).collect();
    assert_eq!(repetem, ["-jardim participacoes", "-energia"]);
    // O caixa não sabe de nada ainda.
    assert_eq!(p.conta("select count(*) from lancamentos").await, 0);

    let aluguel = pergunta(&v, "-jardim participacoes");
    assert_eq!(
        (&aluguel["categoria"], &aluguel["porque"]),
        (&json!("aluguel"), &json!("Mesmo valor todo dia 5"))
    );
    assert_eq!((&aluguel["quantas"], &aluguel["soma"]), (&json!(3), &json!(1_350_000)));
    assert_eq!(pergunta(&v, "+*")["quantas"], 3, "quem não está no cadastro é uma pergunta só");
    let rota = format!(
        "/extrato/linhas?mes={}&entrou=true&categoria=atendimentos",
        &atras(&p, 1, 1).to_string()[..7]
    );
    p.barrados(&FORA, "GET", &rota, Value::Null).await;
    let l = p.certo(Financeiro, "GET", &rota, Value::Null).await;
    assert_eq!(
        (&l["quantas"], &l["itens"][0]["valor"], &l["itens"][0]["iguais"]),
        (&json!(1), &json!(40_000), &json!(3))
    );
    let (_, de_la) = p.b.pede(1, Gerencia, "GET", &rota, None).await;
    assert_eq!(de_la["quantas"], 0);
    // A outra clínica não vê nada disto.
    let (_, de_la) = p.b.pede(1, Gerencia, "GET", "/extrato", None).await;
    assert_eq!((&de_la["contas"], &de_la["meses"]), (&json!([]), &json!([])));

    // Desfazer o arquivo tira o que só ele trouxe, e ele pode entrar de novo. A frase diz de que arquivo se fala.
    let v = p.certo(Financeiro, "GET", &format!("/passos/{passo}/desfazer"), Value::Null).await;
    assert!(v.to_string().contains("extrato.csv"), "{v}");
    let r = p.b.volta(0, Financeiro, passo, "desfazer").await;
    assert!(r.0.is_success(), "{r:?}");
    assert_eq!(p.conta("select count(*) from extrato_movimentos where vale").await, 1);
    let r = chega(&p, "", &a).await;
    assert_eq!(r["novas"], 15, "{r}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn responder_ensina_e_fechar_volta_num_passo(dono: PgPool) {
    let p = palco(dono).await;
    let nome: String = sqlx::query_scalar("select nome from pacientes where id = $1")
        .bind(p.paciente())
        .fetch_one(&p.b.dono)
        .await
        .unwrap();
    let ontem = p.hoje.previous_day().unwrap();
    let feito = p.atende(json!({})).await;
    let deve = json!({ "tipo": "entrada", "descricao": "Consulta", "valor": 40_000, "vence_em": p.hoje.to_string(),
        "paciente_id": p.paciente(), "producao": [feito["id"]] });
    let deve = p.certo(Financeiro, "POST", "/caixa", deve).await["itens"][0].clone();
    let pix = format!("PIX RECEBIDO {nome}");
    let linhas = [
        (ontem, pix.as_str(), 40_000),
        (ontem, "PIX ENVIADO FULANO PINTOR", -7_000),
        (ontem, "PIX ENVIADO FULANO PINTOR", -9_000),
        (ontem, "TARIFA PACOTE", -1_250),
    ];
    chega(&p, "", &csv("777123", &linhas)).await;
    let v = ve(&p).await;
    let mes = v["meses"].as_array().unwrap().last().unwrap();
    assert_eq!((&mes["prontas"]["pagam"], &mes["prontas"]["novas"]), (&json!(1), &json!(1)), "{mes}");

    let fulano = json!({ "grupo": "-fulano pintor", "categoria": "servicos" });
    p.barrados(&FORA, "POST", "/extrato/responder", fulano.clone()).await;
    assert_eq!(
        p.erro(
            Financeiro,
            "POST",
            "/extrato/responder",
            json!({ "grupo": "-fulano pintor", "categoria": "atendimentos" })
        )
        .await,
        e(422, "categoria_invalida")
    );
    let uma = pergunta(&v, "-fulano pintor")["linhas"][0]["id"].clone();
    p.vizinho("POST", "/extrato/responder", json!({ "ids": [uma], "categoria": "servicos" })).await;
    p.vizinho("POST", "/extrato/responder", json!({ "ids": [uma], "lancamento_id": deve["id"] })).await;
    // Uma linha só primeiro, depois todas.
    p.certo(Financeiro, "POST", "/extrato/responder", json!({ "ids": [uma], "categoria": "material" })).await;
    let sozinha = p.b.passo(0).await;
    assert_eq!(pergunta(&ve(&p).await, "-fulano pintor")["quantas"], 1);
    assert!(p.b.volta(0, Financeiro, sozinha, "desfazer").await.0.is_success());
    assert_eq!(pergunta(&ve(&p).await, "-fulano pintor")["quantas"], 2);
    p.b.vai_e_volta(Financeiro, "POST", "/extrato/responder", fulano.clone()).await;
    p.certo(Financeiro, "POST", "/extrato/responder", fulano).await;
    let v = ve(&p).await;
    assert_eq!(v["perguntas"]["quantas"], 0, "{v}");

    let mut tudo = prontas(&v);
    assert_eq!(tudo, json!({ "quantas": 4, "entrou": 40_000, "saiu": 17_250 }));
    p.barrados(&FORA, "POST", "/extrato/fechar", tudo.clone()).await;
    let (st, r) = p.b.pede(1, Gerencia, "POST", "/extrato/fechar", Some(tudo.clone())).await;
    assert_eq!(
        (st, &r["erro"]["codigo"]),
        (StatusCode::CONFLICT, &json!("mudou")),
        "a vizinha não tem estas linhas"
    );
    tudo["quantas"] = json!(3);
    assert_eq!(p.erro(Financeiro, "POST", "/extrato/fechar", tudo.clone()).await, e(409, "mudou"));
    tudo["quantas"] = json!(4);
    p.certo(Financeiro, "POST", "/extrato/fechar", tudo.clone()).await;
    let passo = p.b.passo(0).await;
    assert_eq!(p.conta("select count(*) from lancamentos where situacao = 'confirmado'").await, 4);
    assert_eq!(p.conta("select count(*) from producao where situacao = 'recebido'").await, 1);
    assert_eq!(
        p.conta("select sum(valor)::bigint from lancamentos where categoria = 'servicos' and descricao = 'Fulano Pintor'").await,
        16_000
    );
    assert_eq!(prontas(&ve(&p).await)["quantas"], 0);
    assert_eq!(p.erro(Financeiro, "POST", "/extrato/fechar", tudo.clone()).await, e(409, "mudou"));

    // Quem mudou um lançamento depois manda: o conjunto não passa por cima.
    let (l, v): (uuid::Uuid, i32) = sqlx::query_as(
        "select id, versao from lancamentos where descricao = 'Fulano Pintor' and valor = 9000",
    )
    .fetch_one(&p.b.dono)
    .await
    .unwrap();
    let troca = json!({ "versao": v, "forma": "dinheiro", "taxa": 0, "motivo": "Foi em dinheiro" });
    p.certo(Financeiro, "POST", &format!("/caixa/{l}/forma"), troca).await;
    let mudanca = p.b.passo(0).await;
    let (_, v) = p.b.volta(0, Financeiro, passo, "desfazer").await;
    assert!(v["pode"] == false && v.to_string().contains("mudou depois"), "{v}");
    assert!(p.b.volta(0, Financeiro, mudanca, "desfazer").await.0.is_success());

    for ida in ["desfazer", "refazer", "desfazer"] {
        let r = p.b.volta(0, Financeiro, passo, ida).await;
        assert!(r.0.is_success() && r.1["passo"].is_string(), "{ida}: {r:?}");
        let (confirmados, recebidos) = if ida == "desfazer" { (0, 0) } else { (4, 1) };
        assert_eq!(
            p.conta("select count(*) from lancamentos where situacao = 'confirmado'").await,
            confirmados
        );
        assert_eq!(p.conta("select count(*) from producao where situacao = 'recebido'").await, recebidos);
    }
    assert_eq!(prontas(&ve(&p).await), tudo, "tudo volta a esperar pela pessoa");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn arquivo_que_ja_foi_para_o_caixa_nao_some(dono: PgPool) {
    let p = palco(dono).await;
    let ontem = p.hoje.previous_day().unwrap();
    chega(&p, "", &csv("777123", &[(ontem, "TARIFA PACOTE", -1_250)])).await;
    let arquivo = p.b.passo(0).await;
    p.certo(Financeiro, "POST", "/extrato/fechar", prontas(&ve(&p).await)).await;
    let (st, v) = p.b.volta(0, Financeiro, arquivo, "desfazer").await;
    assert_eq!((st, &v["pode"]), (StatusCode::OK, &json!(false)), "{v}");
    assert!(v.to_string().contains("já foram para o caixa"), "{v}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn conta_sem_numero_se_reconhece_ou_se_pergunta(dono: PgPool) {
    let p = palco(dono).await;
    let d = |n| p.hoje - Duration::days(n);
    let linhas =
        [(d(9), "A UM", -100), (d(8), "B DOIS", -200), (d(7), "C TRES", -300), (d(6), "D QUATRO", -400)];
    let sem = |l: &[(Date, &str, i64)]| csv("", l).replacen("Conta;\n", "", 1);
    assert_eq!(chega(&p, "", &sem(&linhas[..3])).await["conta"], "Conta 1");
    let r = chega(&p, "", &sem(&linhas)).await;
    assert_eq!(
        (&r["conta"], &r["novas"]),
        (&json!("Conta 1"), &json!(1)),
        "as linhas de antes dizem de quem é"
    );
    let outra = sem(&[(d(3), "E CINCO", -500)]);
    let r = manda(&p, 0, Financeiro, "", &outra).await;
    assert_eq!((r.0, &r.1["erro"]["codigo"]), (StatusCode::CONFLICT, &json!("qual_conta")));
    let conta = ve(&p).await["contas"][0]["id"].as_str().unwrap().to_owned();
    let r = manda(&p, 1, Gerencia, &format!("&conta={conta}"), &outra).await;
    assert_eq!(r.0, StatusCode::NOT_FOUND, "conta de outra clínica");
    assert_eq!(chega(&p, &format!("&conta={conta}"), &outra).await["novas"], 1);
    assert_eq!(chega(&p, "&conta=nova", &sem(&[(d(2), "F SEIS", -600)])).await["conta"], "Conta 2");
    let r = manda(&p, 0, Financeiro, "", "%PDF-1.4").await;
    assert_eq!((r.0, &r.1["erro"]["codigo"]), (StatusCode::UNPROCESSABLE_ENTITY, &json!("arquivo_nao_lido")));
    // Repetir o envio que caiu no meio não faz nada de novo.
    let id = nucleo::novo_id();
    let x = sem(&[(d(1), "G SETE", -700)]);
    chega(&p, &format!("&conta=nova&id={id}"), &x).await;
    assert_eq!(manda(&p, 0, Financeiro, &format!("&conta=nova&id={id}"), &x).await.1["tipo"], "repetido");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn conta_que_se_repete_aparece_antes_de_vencer(dono: PgPool) {
    let p = palco(dono).await;
    let luz = json!({ "grupo": "-energia", "nome": "Energia", "categoria": "contas_da_casa", "valor": 31_000, "dia": 28, "repete": true });
    p.barrados(&FORA, "POST", "/extrato/repete", luz.clone()).await;
    p.b.vai_e_volta(Financeiro, "POST", "/extrato/repete", luz.clone()).await;
    let r = p.certo(Financeiro, "POST", "/extrato/repete", luz.clone()).await;
    let n = r["vencimentos"].as_i64().unwrap();
    assert!((2..=3).contains(&n), "{r}");
    let sim = p.b.passo(0).await;
    let previstos = "select count(*) from lancamentos where situacao = 'previsto' and fixa_id is not null";
    assert_eq!(p.conta(previstos).await, n);
    // Na vizinha a mesma conta é outra coisa.
    let (st, _) = p.b.pede(1, Gerencia, "POST", "/extrato/repete", Some(luz.clone())).await;
    assert!(st.is_success());
    assert_eq!(p.conta("select count(distinct clinica_id) from extrato_fixas").await, 2);
    let r = p.b.volta(0, Financeiro, sim, "desfazer").await;
    assert!(r.0.is_success() && r.1["passo"].is_string(), "{r:?}");
    assert_eq!(p.conta("select count(*) from extrato_fixas where repete is null").await, 1);
    p.certo(Financeiro, "POST", "/extrato/repete", luz.clone()).await;

    // Veio com outro valor: paga a conta prevista, com o valor do banco.
    p.sql("update lancamentos set vence_em = current_date - 3, dia = current_date - 3 where id = (select id from lancamentos \
           where fixa_id is not null and situacao = 'previsto' and clinica_id = (select id from clinicas where slug = 'lumiar') \
           order by vence_em limit 1)").await;
    chega(&p, "", &csv("777123", &[(p.hoje - Duration::days(2), "CONTA DE ENERGIA", -33_333)])).await;
    let v = ve(&p).await;
    p.certo(Financeiro, "POST", "/extrato/fechar", prontas(&v)).await;
    assert_eq!(
        p.conta("select valor from lancamentos where fixa_id is not null and situacao = 'confirmado'").await,
        33_333
    );

    let mut nao = luz;
    nao["repete"] = json!(false);
    p.certo(Financeiro, "POST", "/extrato/repete", nao).await;
    assert_eq!(
        p.conta("select count(*) from lancamentos l join clinicas c on c.id = l.clinica_id where c.slug = 'lumiar' \
                 and l.situacao = 'previsto' and l.vence_em >= current_date and l.fixa_id is not null").await,
        0
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_maquininha_explica_a_diferenca(dono: PgPool) {
    let p = palco(dono).await;
    let (venda, cai) = (p.hoje - Duration::days(5), p.hoje - Duration::days(4));
    let rel = format!(
        "Data da venda;Previsão de recebimento;Modalidade;Parcela;Valor bruto;Valor da taxa;Valor líquido;Status\n\
         {0};{1};Débito;;200,00;2,98;197,02;Aprovada\n{0};{1};Débito;;100,00;2,49;97,51;Aprovada\n",
        br(venda),
        br(cai)
    );
    let r = chega(&p, "", &rel).await;
    assert_eq!((&r["novas"], &r["conta"]), (&json!(2), &Value::Null));
    assert_eq!(chega(&p, "", &rel).await["novas"], 0);
    chega(&p, "", &csv("777123", &[(cai, "CREDITO VENDAS CARTAO DEBITO", 29_453)])).await;
    let taxa = json!({ "forma": "debito", "de": 1, "ate": 1, "taxa": 149 });
    p.barrados(&FORA, "PUT", "/extrato/maquininha/combinado", taxa.clone()).await;
    p.certo(Financeiro, "PUT", "/extrato/maquininha/combinado", taxa).await;
    let taxa = p.b.passo(0).await;
    p.b.vai_e_volta(
        Financeiro,
        "PUT",
        "/extrato/maquininha/combinado",
        json!({ "forma": "debito", "de": 1, "ate": 3, "taxa": 199 }),
    )
    .await;
    let rota = format!("/extrato/maquininha?mes={}", &venda.to_string()[..7]);
    p.barrados(&FORA, "GET", &rota, Value::Null).await;
    let v = p.certo(Financeiro, "GET", &rota, Value::Null).await;
    assert_eq!((&v["vendido"], &v["taxa"], &v["a_mais"]), (&json!(30_000), &json!(547), &json!(100)), "{v}");
    assert_eq!(v["fora_do_caixa"]["quantas"], 2);
    if cai.month() == venda.month() {
        assert_eq!((&v["dias"][0]["como"], &v["dias"][0]["caiu"]), (&json!("certo"), &json!(29_453)));
    }
    let (_, la) = p.b.pede(1, Gerencia, "GET", &rota, None).await;
    assert_eq!((&la["vendido"], &la["combinado"]), (&json!(0), &json!([])));
    assert!(p.b.volta(0, Financeiro, taxa, "desfazer").await.0.is_success());
    assert_eq!(p.conta("select count(*) from maquininha_combinado").await, 0);
}

/// Um ano de clínica cheia: três mil linhas. Não é meta de tempo, é para ninguém pôr uma consulta por linha aqui.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn um_ano_inteiro_de_uma_vez(dono: PgPool) {
    let p = palco(dono).await;
    let linhas: Vec<(Date, String, i64)> = (0..3000i64)
        .map(|i| {
            let d = p.hoje - Duration::days(i * 360 / 3000);
            if i % 4 == 0 {
                (d, "TARIFA PACOTE".into(), -1000 - i)
            } else {
                (d, format!("PIX RECEBIDO GENTE{} SILVA", i % 90), 20_000 + i)
            }
        })
        .collect();
    let l: Vec<(Date, &str, i64)> = linhas.iter().map(|x| (x.0, x.1.as_str(), x.2)).collect();
    let t = std::time::Instant::now();
    assert_eq!(chega(&p, "", &csv("777123", &l)).await["novas"], 3000);
    let trouxe = t.elapsed();
    p.certo(Financeiro, "POST", "/extrato/responder", json!({ "grupo": "+*", "categoria": "atendimentos" }))
        .await;
    let t = std::time::Instant::now();
    let v = ve(&p).await;
    let leu = t.elapsed();
    let t = std::time::Instant::now();
    p.certo(Financeiro, "POST", "/extrato/fechar", prontas(&v)).await;
    let fechou = t.elapsed();
    let passo = p.b.passo(0).await;
    let t = std::time::Instant::now();
    let r = p.b.volta(0, Financeiro, passo, "desfazer").await;
    assert!(r.0.is_success(), "{r:?}");
    eprintln!("trouxe {trouxe:?}, leu {leu:?}, fechou {fechou:?}, desfez {:?}", t.elapsed());
    assert_eq!(p.conta("select count(*) from lancamentos where situacao = 'confirmado'").await, 0);
}

/// O extrato vem antes, e só depois alguém abre os Convênios e dá as guias por pagas: é um dinheiro só.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn deposito_do_convenio_que_ja_entrou_pelo_extrato_nao_entra_de_novo(dono: PgPool) {
    let p = palco(dono).await;
    let guias = [
        p.atende(json!({ "convenio_id": p.cedro })).await,
        p.atende(json!({ "convenio_id": p.cedro })).await,
    ];
    let caiu = p.hoje - Duration::days(4);
    chega(&p, "", &csv("4455-1", &[(caiu, "CEDRO SAUDE PGTO PRESTADOR", 80_000)])).await;
    let v = ve(&p).await;
    p.certo(Financeiro, "POST", "/extrato/fechar", prontas(&v)).await;
    let fechou = p.b.passo(0).await;
    let entrou = "select coalesce(sum(valor), 0)::bigint from lancamentos where tipo = 'entrada' and situacao = 'confirmado'";
    assert_eq!(p.conta(entrou).await, 80_000);

    let r = format!("/convenios/{}/receber", p.cedro);
    let linhas = json!([{ "id": guias[0]["id"], "pago": 40_000 }, { "id": guias[1]["id"], "pago": 40_000 }]);
    p.b.vai_e_volta(Financeiro, "POST", &r, json!({ "linhas": linhas })).await;
    p.certo(Financeiro, "POST", &r, json!({ "linhas": linhas })).await;
    assert_eq!(p.conta(entrou).await, 80_000, "o mesmo depósito não conta duas vezes");
    let dia: String = sqlx::query_scalar(
        "select string_agg(distinct p.recebido_em::text, ',') from producao p join lancamentos l on l.id = p.lancamento_id where p.situacao = 'recebido'",
    )
    .fetch_one(&p.b.dono)
    .await
    .unwrap();
    assert_eq!(dia, caiu.to_string(), "vale o dia em que caiu no banco");
    // O fechamento do extrato não tira o dinheiro de baixo do atendimento já recebido.
    let v = p.certo(Gerencia, "GET", &format!("/passos/{fechou}/desfazer"), Value::Null).await;
    assert_eq!(v["pode"], json!(false), "{v}");
}

/// O Pix do paciente entrou pelo extrato antes de alguém receber a visita: o balcão usa esse dinheiro, e não lança outro.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn pix_do_paciente_que_ja_entrou_pelo_extrato_nao_entra_de_novo(dono: PgPool) {
    let p = palco(dono).await;
    let (tipo, visita, c) = (uuid::Uuid::now_v7(), uuid::Uuid::now_v7(), &p.b.casas[0]);
    sqlx::query(
        "with t as (insert into tipos_atendimento (clinica_id, id, nome, duracao_min) values ($1, $2, 'Consulta', 30)) \
         insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, situacao, criado_por) \
         values ($1, $3, $4, $5, $2, now() - interval '3 days', now() - interval '3 days' + interval '30 min', 'finalizado', $6)",
    )
    .bind(c.id)
    .bind(tipo)
    .bind(visita)
    .bind(c.paciente)
    .bind(c.profissional)
    .bind(c.pessoas[&Recepcao].id)
    .execute(&p.b.dono)
    .await
    .unwrap();
    let caiu = p.hoje - Duration::days(2);
    // Do mesmo valor, de outra pessoa: não é o dinheiro dela.
    let linhas = [
        (caiu, "PIX RECEBIDO JOANA PRATES", 40_000),
        (caiu - Duration::DAY, "PIX RECEBIDO NAIR COELHO", 40_000),
    ];
    chega(&p, "", &csv("4455-1", &linhas)).await;
    for grupo in ["+joana prates", "+nair coelho"] {
        let r = json!({ "grupo": grupo, "categoria": "atendimentos" });
        p.certo(Financeiro, "POST", "/extrato/responder", r).await;
    }
    p.certo(Financeiro, "POST", "/extrato/fechar", prontas(&ve(&p).await)).await;
    let feito = p.atende(json!({ "compromisso_id": visita })).await;
    let entrou = "select coalesce(sum(valor), 0)::bigint from lancamentos where tipo = 'entrada' and situacao = 'confirmado'";
    assert_eq!(p.conta(entrou).await, 80_000);

    let r = format!("/balcao/{visita}");
    let paga = json!({ "id": uuid::Uuid::now_v7(), "valor": 40_000, "forma": "pix", "feitos": [feito["id"]], "vistos": 0 });
    p.b.vai_e_volta(Recepcao, "POST", &r, paga.clone()).await;
    let l = p.certo(Recepcao, "POST", &r, paga.clone()).await;
    assert_eq!(p.conta(entrou).await, 80_000, "o mesmo Pix não conta duas vezes");
    assert_eq!(
        (&l["descricao"], &l["dia"]),
        (&json!("Nair Coelho"), &json!((caiu - Duration::DAY).to_string())),
        "{l}"
    );
    // O segundo clique acha o que o primeiro fez.
    assert_eq!(p.certo(Recepcao, "POST", &r, paga).await["id"], l["id"]);
    let v = p.certo(Recepcao, "GET", &r, Value::Null).await;
    assert_eq!((&v["feitos"], &v["recebidas"][0]["valor"]), (&json!([]), &json!(40_000)), "{v}");
    assert_eq!(p.conta("select count(*) from producao where situacao = 'recebido'").await, 1);
}

/// Em clínica de animal, o nome no Pix é o do tutor: o extrato reconhece, e o balcão não recebe de novo.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn pix_do_tutor_e_o_pix_do_animal(dono: PgPool) {
    let p = palco(dono).await;
    let (visita, c) = (uuid::Uuid::now_v7(), &p.b.casas[0]);
    sqlx::query(
        "with u as (insert into tutores (clinica_id, id, nome) values ($1, $2, 'Joana Prates') returning id), \
              t as (insert into tipos_atendimento (clinica_id, id, nome, duracao_min) values ($1, $2, 'Consulta', 30)), \
              c as (insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, situacao, criado_por) \
                    values ($1, $3, $4, $5, $2, now() - interval '3 days', now() - interval '3 days' + interval '30 min', 'finalizado', $6)) \
         insert into animais (clinica_id, paciente_id, tutor_id, especie) select $1, $4, id, 'cao' from u",
    )
    .bind(c.id)
    .bind(uuid::Uuid::now_v7())
    .bind(visita)
    .bind(c.paciente)
    .bind(c.profissional)
    .bind(c.pessoas[&Recepcao].id)
    .execute(&p.b.dono)
    .await
    .unwrap();
    chega(&p, "", &csv("4455-1", &[(p.hoje - Duration::days(2), "PIX RECEBIDO JOANA PRATES", 40_000)])).await;
    let v = ve(&p).await;
    assert_eq!(v["perguntas"]["itens"], json!([]), "o tutor está no cadastro");
    p.certo(Financeiro, "POST", "/extrato/fechar", prontas(&v)).await;
    let feito = p.atende(json!({ "compromisso_id": visita })).await;
    let paga = json!({ "id": uuid::Uuid::now_v7(), "valor": 40_000, "forma": "pix", "feitos": [feito["id"]], "vistos": 0 });
    p.certo(Recepcao, "POST", &format!("/balcao/{visita}"), paga).await;
    let entrou = "select coalesce(sum(valor), 0)::bigint from lancamentos where tipo = 'entrada' and situacao = 'confirmado'";
    assert_eq!(p.conta(entrou).await, 40_000, "o mesmo Pix não conta duas vezes");
}
