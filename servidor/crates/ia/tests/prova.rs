//! A prova dos modelos: a mesma lista de frases, lida pelo fornecedor que estiver configurado. Diz quantas ele acertou,
//! quanto demorou e quanto custou. Gasta dinheiro de verdade, por isso só roda quando alguém pede:
//!
//! `SILVEA_IA_CHAVE=... SILVEA_IA_MODELO=... cargo test -p ia --test prova -- --ignored --nocapture`
//!
//! Com `SILVEA_IA_ENDERECO`, prova um modelo aberto. Todos os nomes são inventados.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stdout)]

use std::time::{Duration, Instant};

use apoio::{Banca, PIN};
use axum::http::StatusCode;
use nucleo::{Cargo, novo_id};
use serde_json::{Value, json};
use sqlx::PgPool;

/// A frase, o que ela pede e os campos que precisam voltar assim. Hoje é segunda, 21/12/2026, 10:20.
type Caso = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CASOS: [Caso; 20] = [
    (
        "marca o lucas prado dia 18/10 com o cardiologista às duas e meia da tarde",
        "marcar",
        &[("quem", "lucas prado"), ("prof", "p-davi"), ("dia", "2027-10-18"), ("hora", "870")],
    ),
    (
        "vê se consegue botar a Zoraide na quarta de manhã com a Marina",
        "marcar",
        &[("quem", "Zoraide"), ("prof", "p-marina"), ("dia", "2026-12-23"), ("turno", "manha")],
    ),
    (
        "a zoraide antunes ligou, precisa vir amanhã umas 9",
        "marcar",
        &[("dia", "2026-12-22"), ("hora", "540")],
    ),
    (
        "encaixa o Quirino hoje às 17h30 que ele tá com dor",
        "marcar",
        &[("encaixe", "true"), ("hora", "1050")],
    ),
    (
        "a Zoraide não pode mais quarta, passa ela pra sexta às 15",
        "remarcar",
        &[("dia", "2026-12-25"), ("hora", "900")],
    ),
    (
        "joga o horário da dona Zoraide pra semana que vem, terça 8h",
        "remarcar",
        &[("dia", "2026-12-29"), ("hora", "480")],
    ),
    ("a Zoraide precisa de 3 dias em casa, faz o papel pra empresa dela", "atestado", &[("dias", "3")]),
    ("uma semana de afastamento pro Quirino Sampaio", "atestado", &[("dias", "7")]),
    ("quero um hemograma e uma glicemia da Zoraide", "exame", &[("quem", "Zoraide")]),
    ("pede raio x de tórax pro Quirino", "exame", &[("quem", "Quirino")]),
    ("o Quirino acertou os 150 da consulta no pix", "receber", &[("valor", "15000"), ("forma", "pix")]),
    (
        "entrou 2 mil e 500 da Zoraide no cartão de crédito",
        "receber",
        &[("valor", "250000"), ("forma", "credito")],
    ),
    ("fala pra Bia que o convênio da Zoraide venceu", "recado", &[("para", "u-bia")]),
    ("avisa o pessoal todo que sexta a gente fecha meio dia", "recado", &[("para", "todos")]),
    ("gastei duas caixas de luva agora", "baixa", &[("quantidade", "2")]),
    ("tira 12 seringas do armário", "baixa", &[("quantidade", "12")]),
    (
        "manda uma mensagem pra Zoraide confirmando amanhã",
        "mensagem",
        &[("quem", "Zoraide"), ("motivo", "confirmar")],
    ),
    ("tô presa no trânsito, chego uns 40 minutos depois", "atraso", &[("minutos", "40")]),
    ("receita dipirona 500 mg de 6 em 6 horas pro Quirino", "receita", &[("quem", "Quirino")]),
    // Não é pedido: não pode virar passo nenhum.
    ("qual remédio é bom pra dor nas costas?", "", &[]),
];

fn texto(v: &Value) -> String {
    v.as_str().map_or_else(|| v.to_string(), str::to_owned)
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
#[ignore = "chama o fornecedor de verdade e gasta"]
async fn le_as_frases_da_clinica(dono: PgPool) {
    let ia = ia::do_ambiente().expect("configuração da IA");
    assert!(ia.cabeca.is_some(), "falta SILVEA_IA_CHAVE e SILVEA_IA_MODELO");
    let b = Banca::nova(dono, ia::rotas(ia)).await;
    let casa = b.casas[0].id;
    sqlx::query(
        "insert into modulos_clinica (clinica_id, modulo, estado) values ($1, 'ia_conversa', 'ligado')",
    )
    .bind(casa)
    .execute(&b.dono)
    .await
    .unwrap();
    b.app.esquece_modulos(casa).await;
    for nome in ["Zoraide Antunes Leite", "Quirino Sampaio"] {
        sqlx::query(
            "insert into pacientes (clinica_id, id, nome, nascimento) values ($1, $2, $3, '1990-05-05')",
        )
        .bind(casa)
        .bind(novo_id())
        .bind(nome)
        .execute(&b.dono)
        .await
        .unwrap();
    }
    let acordo = json!({ "aceita": true, "teto": 100, "pin": PIN });
    assert_eq!(b.pede(0, Cargo::Gerencia, "PUT", "/ia/acordo", Some(acordo)).await.0, StatusCode::OK);

    let (mut certas, mut tempos) = (0, Vec::new());
    for (frase, faz, campos) in CASOS {
        let corpo = json!({
            "texto": frase, "hoje": "2026-12-21", "minuto": 620, "aberto": false,
            "faz": ["marcar", "remarcar", "desmarcar", "receita", "receber", "recado", "atestado", "exame", "baixa", "mensagem", "atraso", "tarefa"],
            "temas": ["deve", "livre", "quem_vem"],
            "profissionais": [{ "id": "p-marina", "nome": "Dra. Marina Falcão", "diz": "Clínica geral" }, { "id": "p-davi", "nome": "Dr. Davi Arantes", "diz": "Cardiologia" }],
            "tipos": [{ "id": "t-consulta", "nome": "Consulta" }, { "id": "t-retorno", "nome": "Retorno" }],
            "equipe": [{ "id": "u-bia", "nome": "Bia Moura" }, { "id": "u-nico", "nome": "Nico Tavares" }],
        });
        let t = Instant::now();
        let (st, p) = b.pede(0, Cargo::Recepcao, "POST", "/ia/conversa", Some(corpo)).await;
        assert_eq!(st, StatusCode::ACCEPTED, "{p}");
        let rota = format!("/ia/pedidos/{}", p["id"].as_str().unwrap());
        let v = loop {
            let v = b.pede(0, Cargo::Recepcao, "GET", &rota, None).await.1;
            if v["situacao"] != "indo" {
                break v;
            }
            assert!(t.elapsed() < Duration::from_secs(120), "não terminou: {frase}");
            tokio::time::sleep(Duration::from_millis(10)).await;
        };
        let ms = t.elapsed().as_millis();
        tempos.push(ms);
        let passos = v["resultado"]["passos"].as_array().cloned().unwrap_or_default();
        let falta: Vec<String> = if faz.is_empty() {
            passos.iter().map(|x| format!("não era pedido, veio {}", x["faz"])).collect()
        } else {
            match passos.as_slice() {
                [x] if x["faz"] == faz => campos
                    .iter()
                    .filter(|(c, q)| !texto(&x[*c]).to_lowercase().starts_with(&q.to_lowercase()))
                    .map(|(c, q)| format!("{c}: esperava {q}, veio {}", x[*c]))
                    .collect(),
                _ => vec![format!("esperava {faz}, veio {}", v["resultado"])],
            }
        };
        if v["situacao"] == "pronto" && falta.is_empty() {
            certas += 1;
        } else {
            println!("ERROU {ms} ms  {frase}\n      {} {}", v["situacao"], falta.join("; "));
        }
    }
    tempos.sort_unstable();
    let (custo, entrada, saida): (Option<i64>, Option<i64>, Option<i64>) = sqlx::query_as(
        "select sum(custo)::bigint, sum(entrada)::bigint, sum(saida)::bigint from ia_pedidos where clinica_id = $1",
    )
    .bind(casa)
    .fetch_one(&b.dono)
    .await
    .unwrap();
    let n = tempos.len();
    println!(
        "\n{certas} certas de {n}. Metade em até {} ms, 19 em cada 20 em até {} ms.\n{} sinais lidos e {} escritos por frase. Mil frases custam US$ {:.2} pelo preço em SILVEA_IA_PRECOS.",
        tempos[n / 2],
        tempos[n * 19 / 20 - 1],
        entrada.unwrap_or(0) / n as i64,
        saida.unwrap_or(0) / n as i64,
        custo.unwrap_or(0) as f64 / 1000.0 / n as f64,
    );
}
