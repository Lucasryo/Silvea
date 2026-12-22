use nucleo::Cargo::{Enfermagem, Financeiro, Gerencia, Profissional, Recepcao};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::comum::{e, palco, rota};

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_chave_da_clinica_vira_codigo_com_valor(dono: PgPool) {
    let p = palco(dono).await;
    let conta = json!({ "tipo": "entrada", "descricao": "Consulta", "valor": 40_050,
        "vence_em": p.hoje.to_string(), "paciente_id": p.paciente() });
    let l = p.certo(Financeiro, "POST", "/caixa", conta).await["itens"][0].clone();
    let pix = rota("/caixa/{}/pix", &l);
    assert_eq!(p.certo(Financeiro, "GET", "/pix", Value::Null).await, Value::Null);
    assert_eq!(p.erro(Financeiro, "GET", &pix, Value::Null).await, e(409, "sem_pix"));

    let chave = json!({ "versao": 0, "tipo": "cnpj", "chave": "11.222.333/0001-81", "nome": "Clínica Lumiar", "cidade": "São Paulo", "pin": apoio::PIN });
    let sem = |k: &str| {
        let mut c = chave.clone();
        c.as_object_mut().unwrap().remove(k);
        c
    };
    p.barrados(&[Recepcao, Enfermagem, Profissional], "PUT", "/pix", chave.clone()).await;
    assert_eq!(p.erro(Gerencia, "PUT", "/pix", sem("pin")).await, e(422, "falta_pin"));
    let mut torta = chave.clone();
    torta["chave"] = json!("11.222.333/0001-82");
    assert_eq!(p.erro(Gerencia, "PUT", "/pix", torta).await, e(422, "pix_invalido"));
    let r = p.certo(Gerencia, "PUT", "/pix", chave.clone()).await;
    assert_eq!(
        (&r["chave"], &r["cidade"], &r["versao"]),
        (&json!("11222333000181"), &json!("Sao Paulo"), &json!(1))
    );
    let trocou = p.b.passo(0).await;
    assert_eq!(
        p.erro(Gerencia, "PUT", "/pix", chave.clone()).await,
        e(409, "versao_antiga"),
        "duas pessoas criando"
    );

    let c = p.certo(Recepcao, "GET", &pix, Value::Null).await;
    let t = c["codigo"].as_str().unwrap();
    assert!(t.starts_with("00020126360014br.gov.bcb.pix0114112223330001815204000053039865406400.505802BR5914Clinica Lumiar6009Sao Paulo62"), "{t}");
    assert!(
        t.contains(c["marca"].as_str().unwrap())
            && c["qr"]["traco"].as_str().unwrap().starts_with("M0 0h7v1")
    );
    assert_eq!(c["valor"], 40_050);
    p.vizinho("GET", &pix, Value::Null).await;
    assert_eq!(p.b.pede(1, Gerencia, "GET", "/pix", None).await.1, Value::Null, "a chave é de uma casa só");

    // O que já entrou não se cobra de novo.
    p.certo(Financeiro, "POST", &rota("/caixa/{}/confirmar", &l), json!({ "versao": 1, "forma": "pix" }))
        .await;
    assert_eq!(p.erro(Financeiro, "GET", &pix, Value::Null).await, e(409, "passo_invalido"));

    // A chave volta para a de antes, com PIN.
    assert!(p.b.volta(0, Gerencia, trocou, "desfazer").await.0.is_success());
    assert_eq!(p.certo(Gerencia, "GET", "/pix", Value::Null).await, Value::Null);
}
