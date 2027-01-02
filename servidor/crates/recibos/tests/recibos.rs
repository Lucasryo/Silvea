#![allow(clippy::unwrap_used)]
//! Recibos e notas pelo caminho de verdade, com o governo de mentira do outro lado.

use std::{
    process::Command,
    sync::{Arc, Mutex},
};

use apoio::{Banca, PIN};
use assinatura::teste::{SENHA, cadeia};
use axum::http::StatusCode;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use nucleo::{Cargo, desfazer::Motor, novo_id};
use recibos::emissor::{Emissor, Emitida, Envio, Falha, Futuro, Volta};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

/// Responde o que o teste mandar, na ordem. Sem ordem nenhuma, aceita.
#[derive(Default)]
struct Governo {
    respostas: Mutex<Vec<Falha>>,
    recebeu: Mutex<Vec<Envio>>,
    cancelou: Mutex<Vec<Volta>>,
}

const CHAVE: &str = "35503082212345678000195";

impl Emissor for Governo {
    fn ligado(&self) -> bool {
        true
    }
    fn emite<'a>(&'a self, e: &'a Envio) -> Futuro<'a, Result<Emitida, Falha>> {
        Box::pin(async move {
            self.recebeu.lock().unwrap().push(e.clone());
            if let Some(f) = self.respostas.lock().unwrap().pop() {
                return Err(f);
            }
            let n = self.recebeu.lock().unwrap().len();
            Ok(Emitida {
                chave: format!("{CHAVE}{n:027}"),
                numero: n.to_string(),
                xml: "<NFSe>arquivo do governo</NFSe>".into(),
                em: OffsetDateTime::now_utc(),
            })
        })
    }
    fn cancela<'a>(&'a self, v: &'a Volta) -> Futuro<'a, Result<String, Falha>> {
        Box::pin(async move {
            self.cancelou.lock().unwrap().push(v.clone());
            match self.respostas.lock().unwrap().pop() {
                Some(f) => Err(f),
                None => Ok("<evento>cancelada no governo</evento>".into()),
            }
        })
    }
}

/// A última semana de paz da clínica do Simples: dali a pouco a nota passa a pedir a classificação do IBS e da CBS, e o
/// que muda nesse dia se confere em `ibs_e_cbs_entram_no_dia_de_cada_regime`.
const ANTES_DE_MARCO: Option<&str> = Some("2027-02-10");

struct Palco {
    b: Banca,
    governo: Arc<Governo>,
    hoje: String,
}

impl Palco {
    async fn novo(dono: PgPool, ligado: bool) -> Self {
        Self::no_dia(dono, ligado, None).await
    }
    /// Com a data marcada, para a nota: o que ela precisa levar muda no dia da lei, e cada teste diz de que lado está.
    async fn no_dia(dono: PgPool, ligado: bool, dia: Option<&str>) -> Self {
        if dia.is_some() {
            apoio::poe_relogio(&dono).await;
        }
        let governo = Arc::new(Governo::default());
        let porta: recibos::Porta = if ligado { governo.clone() } else { Arc::new(recibos::Desligado) };
        let b = Banca::nova_com(dono, |app| {
            let motor = Motor::novo(vec![financeiro::area(), recibos::area()]);
            financeiro::rotas()
                .merge(recibos::rotas(porta))
                .merge(assinatura::rotas())
                .merge(nucleo::desfazer::rotas(motor.clone()))
                .layer(axum::middleware::from_fn_with_state((app.clone(), motor), nucleo::desfazer::camada))
                .with_state(app)
        })
        .await;
        let hoje = if let Some(dia) = dia {
            b.acerta(&format!("{dia} 12:00")).await;
            dia.to_owned()
        } else {
            sqlx::query_scalar("select to_char(now() at time zone 'America/Sao_Paulo', 'YYYY-MM-DD')")
                .fetch_one(&b.dono)
                .await
                .unwrap()
        };
        let p = Self { b, governo, hoje };
        p.sql(&format!("update pacientes set cpf = '11144477735' where id = '{}'", p.paciente())).await;
        // Recebe na empresa: quem recebe no CPF está em `sem_cnpj`.
        p.sql(&format!(
            "update clinicas set cnpj = coalesce(cnpj, '12345678000195') where id = '{}'",
            p.b.casas[0].id
        ))
        .await;
        p
    }
    fn paciente(&self) -> Uuid {
        self.b.casas[0].paciente
    }
    async fn sql(&self, sql: &str) {
        sqlx::raw_sql(sqlx::AssertSqlSafe(sql.to_owned())).execute(&self.b.dono).await.unwrap();
    }
    async fn certo(&self, c: Cargo, metodo: &str, rota: &str, corpo: Value) -> Value {
        let (st, v) = self.b.pede(0, c, metodo, rota, (!corpo.is_null()).then_some(corpo)).await;
        assert!(st.is_success(), "{metodo} {rota}: {st} {v}");
        v
    }
    async fn erro(&self, c: Cargo, metodo: &str, rota: &str, corpo: Value) -> (u16, String) {
        let (st, v) = self.b.pede(0, c, metodo, rota, (!corpo.is_null()).then_some(corpo)).await;
        (st.as_u16(), v["erro"]["codigo"].as_str().unwrap_or("nenhum").to_owned())
    }
    /// Um pagamento já recebido.
    async fn pago(&self, valor: i64, mais: Value) -> Value {
        let mut c = json!({ "tipo": "entrada", "descricao": "Consulta", "valor": valor, "vence_em": self.hoje,
            "paciente_id": self.paciente() });
        c.as_object_mut().unwrap().extend(mais.as_object().unwrap().clone());
        let l = self.certo(Cargo::Financeiro, "POST", "/caixa", c).await["itens"][0].clone();
        let corpo = json!({ "versao": l["versao"], "forma": "pix" });
        self.certo(Cargo::Financeiro, "POST", &format!("/caixa/{}/confirmar", s(&l["id"])), corpo).await
    }
    async fn recibo(&self, l: &Value) -> Value {
        self.certo(Cargo::Recepcao, "POST", "/recibos", json!({ "lancamentos": [l["id"]] })).await
    }
    async fn abre_pdf(&self, rota: &str) -> Vec<u8> {
        let (st, h, b) = self.b.pede_arquivo(0, Cargo::Recepcao, "GET", rota, vec![]).await;
        assert_eq!(st, StatusCode::OK, "{rota}: {}", String::from_utf8_lossy(&b));
        assert_eq!(h["content-type"], "application/pdf");
        assert!(b.starts_with(b"%PDF"));
        b
    }
    /// Deixa a clínica pronta para emitir.
    async fn configura(&self) {
        self.configura_com(json!({})).await;
    }
    async fn configura_com(&self, mais: Value) {
        let c = self.b.casas[0].id;
        self.sql(&format!(
            "update clinicas set cnpj = '12345678000195' where id = '{c}'; \
             insert into clinica_ficha (clinica_id, ibge) values ('{c}', '3550308') on conflict (clinica_id) do update set ibge = '3550308'; \
             insert into modulos_clinica (clinica_id, modulo, estado) values ('{c}', 'nota_fiscal', 'ligado')"
        ))
        .await;
        self.b.app.esquece_modulos(c).await;
        let mut corpo = json!({ "ambiente": 2, "serie": 1, "simples": "me_epp", "simples_apuracao": 1, "servico": "040303",
            "tributos_federais": 600, "versao": 0 });
        corpo.as_object_mut().unwrap().extend(mais.as_object().unwrap().clone());
        self.certo(Cargo::Gerencia, "PUT", "/notas/configuracao", corpo).await;
    }
    async fn configurada(&self, c: Value) -> Value {
        let v = self.certo(Cargo::Gerencia, "GET", "/notas/configuracao", Value::Null).await;
        let mut corpo = json!({ "ambiente": 2, "serie": 1, "versao": v["config"]["versao"] });
        corpo.as_object_mut().unwrap().extend(c.as_object().unwrap().clone());
        self.certo(Cargo::Gerencia, "PUT", "/notas/configuracao", corpo).await
    }
    async fn certifica(&self) {
        let c = cadeia();
        let corpo = json!({ "arquivo": STANDARD.encode(&c.empresa), "senha": SENHA, "pin": PIN });
        self.certo(Cargo::Gerencia, "POST", "/clinica/certificado/confirmar", corpo).await;
    }
    async fn nota(&self, l: &Value) -> Value {
        self.certo(Cargo::Financeiro, "POST", "/notas", json!({ "lancamentos": [l["id"]] })).await
    }
    async fn emite(&self, n: &Value) -> Value {
        let corpo = json!({ "versao": n["versao"], "pin": PIN });
        self.certo(Cargo::Financeiro, "POST", &format!("/notas/{}/emitir", s(&n["id"])), corpo).await
    }
    async fn quantos(&self, sql: &str) -> i64 {
        sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_owned())).fetch_one(&self.b.dono).await.unwrap()
    }
}

fn s(v: &Value) -> &str {
    v.as_str().unwrap()
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn numero_nao_pula_nem_repete(dono: PgPool) {
    let p = Palco::novo(dono, false).await;
    let ano = &p.hoje[..4];
    let mut l = vec![];
    for _ in 0..6 {
        l.push(p.pago(10_000, json!({})).await);
    }
    // Um pedido que não termina não gasta número.
    let ruim =
        json!({ "lancamentos": [l[0]["id"]], "pagador": { "nome": "Nair Coelho", "cpf": "11111111111" } });
    assert_eq!(p.erro(Cargo::Recepcao, "POST", "/recibos", ruim).await, (422, "cpf_invalido".into()));
    p.recibo(&l[0]).await;
    let de_novo = json!({ "lancamentos": [l[0]["id"], l[1]["id"]] });
    assert_eq!(p.erro(Cargo::Recepcao, "POST", "/recibos", de_novo).await, (409, "ja_tem_recibo".into()));
    // Cinco ao mesmo tempo.
    let (a, b, c, d, e) =
        tokio::join!(p.recibo(&l[1]), p.recibo(&l[2]), p.recibo(&l[3]), p.recibo(&l[4]), p.recibo(&l[5]));
    let mut n: Vec<_> = [a, b, c, d, e].iter().map(|r| s(&r["numero"]).to_owned()).collect();
    n.sort();
    assert_eq!(n, (2..=6).map(|i| format!("{ano}/{i:05}")).collect::<Vec<_>>());
    // A outra clínica tem a própria série, e não vê esta.
    assert_eq!(p.quantos("select count(*) from numeradores").await, 1);
    let r = p.certo(Cargo::Financeiro, "GET", "/recibos", Value::Null).await;
    // Em páginas ou de uma vez, os mesmos seis.
    let duas = p.certo(Cargo::Financeiro, "GET", "/recibos?limite=2", Value::Null).await;
    assert_eq!((duas["itens"].as_array().unwrap().len(), duas["cursor"].is_null()), (2, false));
    assert_eq!(p.certo(Cargo::Financeiro, "GET", "/recibos?limite=3000", Value::Null).await, r);
    let id = s(&r["itens"][0]["id"]);
    for (m, rota, corpo) in [
        ("GET", format!("/recibos/{id}"), None),
        ("GET", format!("/recibos/{id}/pdf"), None),
        (
            "POST",
            format!("/recibos/{id}/cancelar"),
            Some(json!({ "versao": 1, "motivo": "Não é meu", "pin": PIN })),
        ),
        ("POST", "/recibos".into(), Some(json!({ "lancamentos": [l[0]["id"]] }))),
        ("GET", format!("/pacientes/{}/pagamentos?ano={ano}", p.paciente()), None),
        ("GET", format!("/pacientes/{}/recibo-anual?ano={ano}", p.paciente()), None),
    ] {
        let (st, v) = p.b.pede(1, Cargo::Gerencia, m, &rota, corpo).await;
        assert_eq!(st, StatusCode::NOT_FOUND, "{m} {rota}: {v}");
    }
    assert_eq!(
        p.erro(Cargo::Recepcao, "GET", "/recibos", Value::Null).await.0,
        403,
        "a lista toda é do financeiro"
    );
    // Nem o dono do banco muda o que está escrito.
    for ruim in [
        "update recibos set valor = 1",
        "delete from recibos",
        "update recibos set numero = 90 where numero = 2",
    ] {
        assert!(sqlx::query(ruim).execute(&p.b.dono).await.is_err(), "{ruim}");
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cancela_e_refaz_com_outro_nome(dono: PgPool) {
    let p = Palco::novo(dono, false).await;
    let l = p.pago(48_050, json!({})).await;
    let r = p.recibo(&l).await;
    assert_eq!((&r["pagador"], &r["pagador_cpf"]), (&json!("Nair Coelho"), &json!("11144477735")));
    let rota = format!("/recibos/{}", s(&r["id"]));
    let um = p.abre_pdf(&format!("{rota}/pdf")).await;
    assert_eq!(um, p.abre_pdf(&format!("{rota}/pdf")).await, "o mesmo arquivo");
    assert_ne!(um, p.abre_pdf(&format!("{rota}/pdf?via=2")).await);
    assert_eq!(p.quantos("select count(*) from papeis where cancelado_em is null").await, 2);

    // O recibo segura o dinheiro.
    let muda = json!({ "versao": l["versao"], "forma": "credito", "motivo": "Foi no cartão" });
    let de_forma = format!("/caixa/{}/forma", s(&l["id"]));
    assert_eq!(p.erro(Cargo::Financeiro, "POST", &de_forma, muda.clone()).await, (409, "tem_recibo".into()));
    let passo: Uuid = sqlx::query_scalar("select id from passos where acao = 'confirmou'")
        .fetch_one(&p.b.dono)
        .await
        .unwrap();
    let v = p.certo(Cargo::Gerencia, "GET", &format!("/passos/{passo}/desfazer"), Value::Null).await;
    assert_eq!((&v["pode"], &v["no_lugar"]["acao"]), (&json!(false), &json!("cancelar_recibo")), "{v}");

    let id = novo_id();
    let corpo = json!({ "versao": 1, "motivo": "O nome saiu errado", "pin": PIN,
        "refazer": { "id": id, "pagador": { "nome": "Raul Pimenta", "cpf": "529.982.247-25" } } });
    let rota_c = format!("{rota}/cancelar");
    assert_eq!(p.erro(Cargo::Recepcao, "POST", &rota_c, corpo.clone()).await.0, 403);
    let v = p.certo(Cargo::Financeiro, "POST", &rota_c, corpo.clone()).await;
    assert_eq!(v["novo"]["refaz"], r["id"]);
    assert_eq!(
        (&v["novo"]["pagador"], &v["novo"]["paciente"]),
        (&json!("Raul Pimenta"), &json!("Nair Coelho"))
    );
    assert_eq!(v["recibo"]["refeito_por"], json!(id));
    let dois = p.certo(Cargo::Financeiro, "POST", &rota_c, corpo).await;
    assert_eq!(dois["novo"]["id"], json!(id), "dois cliques, um recibo");
    assert_eq!(p.quantos("select count(*) from recibos").await, 2);
    assert_eq!(p.quantos("select count(*) from papeis where cancelado_em is null").await, 0);
    p.abre_pdf(&format!("{rota}/pdf")).await;
    assert_eq!(p.quantos("select count(*) from papeis").await, 2, "o cancelado não ganha papel novo");

    // Cancelou sem refazer: o dinheiro fica livre.
    let corpo = json!({ "versao": 1, "motivo": "Pagou de outro jeito", "pin": PIN });
    p.certo(Cargo::Financeiro, "POST", &format!("/recibos/{id}/cancelar"), corpo).await;
    p.certo(Cargo::Financeiro, "POST", &de_forma, muda).await;
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn estorno_e_ano_contam_o_que_ficou(dono: PgPool) {
    let p = Palco::novo(dono, false).await;
    let ano = p.hoje[..4].to_owned();
    let l = p.pago(50_000, json!({})).await;
    p.recibo(&l).await;
    let corpo = json!({ "versao": l["versao"], "valor": 20_000, "forma": "pix", "pin": PIN, "motivo": "Exame não foi feito" });
    let v = p.certo(Cargo::Financeiro, "POST", &format!("/caixa/{}/devolver", s(&l["id"])), corpo).await;
    let e = p.recibo(&v["devolucao"]).await;
    assert_eq!((&e["tipo"], &e["valor"]), (&json!("estorno"), &json!(20_000)));
    assert_eq!(e["numero"], json!(format!("{ano}/00002")));
    p.abre_pdf(&format!("/recibos/{}/pdf", s(&e["id"]))).await;
    let escrito: Value = sqlx::query_scalar("select dados from recibos where tipo = 'estorno'")
        .fetch_one(&p.b.dono)
        .await
        .unwrap();
    assert_eq!(escrito["motivo"], "Exame não foi feito");
    assert!(s(&escrito["de_que"]).starts_with(&format!("ao recibo {ano}/00001")), "{escrito}");

    // Outra pessoa pagou outro. E dinheiro que não entrou não conta.
    let outro = p.pago(7_000, json!({})).await;
    let corpo =
        json!({ "lancamentos": [outro["id"]], "pagador": { "nome": "Raul Pimenta", "cpf": "52998224725" } });
    p.certo(Cargo::Recepcao, "POST", "/recibos", corpo).await;
    let previsto = json!({ "tipo": "entrada", "descricao": "Retorno", "valor": 9_000, "vence_em": p.hoje, "paciente_id": p.paciente() });
    let previsto = p.certo(Cargo::Financeiro, "POST", "/caixa", previsto).await;
    let corpo = json!({ "lancamentos": [previsto["itens"][0]["id"]] });
    assert_eq!(p.erro(Cargo::Recepcao, "POST", "/recibos", corpo).await, (409, "nao_entrou".into()));

    let rota = format!("/pacientes/{}", p.paciente());
    let v = p.certo(Cargo::Recepcao, "GET", &format!("{rota}/pagamentos?ano={ano}"), Value::Null).await;
    let total = |cpf: &str| {
        v["pagadores"].as_array().unwrap().iter().find(|x| x["cpf"] == cpf).unwrap()["total"].clone()
    };
    assert_eq!((total("11144477735"), total("52998224725")), (json!(30_000), json!(7_000)), "{v}");
    let pdf = format!("{rota}/recibo-anual?ano={ano}");
    assert_eq!(p.erro(Cargo::Recepcao, "GET", &pdf, Value::Null).await, (409, "mais_de_um_pagador".into()));
    p.abre_pdf(&format!("{pdf}&cpf=11144477735")).await;
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn menor_paga_pelo_responsavel_e_formas_somam(dono: PgPool) {
    let p = Palco::novo(dono, false).await;
    p.sql(&format!(
        "update pacientes set nascimento = current_date - 3000 where id = '{0}'; \
         insert into pacientes_ficha (clinica_id, paciente_id, responsavel_nome, responsavel_cpf) \
           values ('{1}', '{0}', 'Sofia Lins', '52998224725')",
        p.paciente(),
        p.b.casas[0].id
    ))
    .await;
    let l = p.pago(30_000, json!({})).await;
    let corpo = json!({ "versao": l["versao"], "motivo": "Pagou de dois jeitos",
        "partes": [{ "forma": "pix", "valor": 10_000 }, { "forma": "debito", "valor": 20_000 }] });
    let v = p.certo(Cargo::Financeiro, "POST", &format!("/caixa/{}/dividir", s(&l["id"])), corpo).await;
    // Pediu pela parte: vem o pagamento inteiro.
    let r = p.recibo(&v["itens"][1]).await;
    assert_eq!((&r["valor"], &r["pagador"]), (&json!(30_000), &json!("Sofia Lins")));
    let d: Value = sqlx::query_scalar("select dados from recibos").fetch_one(&p.b.dono).await.unwrap();
    assert_eq!(d["formas"], json!([["Pix", 10_000], ["Cartão de débito", 20_000]]));
    assert_eq!(d["itens"], json!([["Consulta", 30_000]]));
}

/// Pelo animal, quem paga é o tutor: no recibo, no papel do ano e na nota.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn do_animal_quem_paga_e_o_tutor(dono: PgPool) {
    use Cargo::{Financeiro, Recepcao};
    let p = Palco::novo(dono, false).await;
    p.configura().await;
    p.sql(&format!(
        "insert into tutores (clinica_id, id, nome, cpf) values ('{0}', '{2}', 'Sofia Lins', '52998224725'); \
         insert into animais (clinica_id, paciente_id, tutor_id, especie) values ('{0}', '{1}', '{2}', 'cao')",
        p.b.casas[0].id,
        p.paciente(),
        novo_id()
    ))
    .await;
    let l = p.pago(30_000, json!({})).await;
    let ano = &p.hoje[..4];
    let falta = p
        .certo(Financeiro, "GET", &format!("/notas/por-fazer?de={ano}-01-01&ate={ano}-12-31"), Value::Null)
        .await;
    let falta = &falta["itens"][0];
    assert_eq!((&falta["pagador"], &falta["falta_cpf"]), (&json!("Sofia Lins"), &json!(false)));
    let r = p.recibo(&l).await;
    assert_eq!((&r["pagador"], &r["pagador_cpf"]), (&json!("Sofia Lins"), &json!("52998224725")));
    let n = p.nota(&l).await;
    assert_eq!(n["tomador"]["documento"], "52998224725");
    let outro = p.pago(10_000, json!({})).await;
    let v = p
        .certo(Recepcao, "GET", &format!("/pacientes/{}/pagamentos?ano={ano}", p.paciente()), Value::Null)
        .await;
    assert_eq!(
        v["pagadores"],
        json!([{ "nome": "Sofia Lins", "cpf": "52998224725", "total": 40_000 }]),
        "{outro}"
    );
}

/// Pagamento trazido do sistema antigo pode não dizer a forma. Foi pago do mesmo jeito, e entra no papel do ano.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_ano_conta_o_pagamento_trazido_sem_forma(dono: PgPool) {
    let p = Palco::novo(dono, false).await;
    let l = p.pago(30_000, json!({})).await;
    p.sql("alter table lancamentos disable trigger user").await;
    p.sql(&format!(
        "with i as (insert into importacoes (clinica_id, id, tipo, arquivo, colunas, total, criada_por) \
             values ('{0}', '{1}', 'pacientes', 'pagamentos.csv', '[]', 1, '{2}') returning id) \
         update lancamentos set forma = null, trazido_de = i.id, trazida_linha = 1 from i where lancamentos.id = '{3}'",
        p.b.casas[0].id,
        novo_id(),
        p.b.casas[0].pessoas[&Cargo::Gerencia].id,
        s(&l["id"])
    ))
    .await;
    let rota = format!("/pacientes/{}/pagamentos?ano={}", p.paciente(), &p.hoje[..4]);
    let v = p.certo(Cargo::Recepcao, "GET", &rota, Value::Null).await;
    assert_eq!(v["pagadores"][0]["total"], json!(30_000), "{v}");
}

/// Confere com os esquemas do governo, quando a pasta deles está em `SILVEA_XSD`, e a assinatura com o `openssl`.
fn confere_xml(xml: &str, esquema: &str) {
    let dir = std::env::temp_dir().join(novo_id().to_string());
    std::fs::create_dir(&dir).unwrap();
    let arquivo = dir.join("nota.xml");
    std::fs::write(&arquivo, xml).unwrap();
    if let Ok(x) = std::env::var("SILVEA_XSD") {
        let s = Command::new("xmllint")
            .arg("--noout")
            .arg("--schema")
            .arg(format!("{x}/{esquema}"))
            .arg(&arquivo)
            .output()
            .unwrap();
        assert!(s.status.success(), "{}\n{xml}", String::from_utf8_lossy(&s.stderr));
    }
    let entre = |a: &str, b: &str| xml.split_once(a).unwrap().1.split_once(b).unwrap().0.to_owned();
    // O resumo é o do corpo canônico; a assinatura, a do SignedInfo canônico.
    let corpo = if xml.contains("<infDPS") { "infDPS" } else { "infPedReg" };
    let canonico = format!(
        "<{corpo} xmlns=\"http://www.sped.fazenda.gov.br/nfse\"{}</{corpo}>",
        entre(&format!("<{corpo}"), &format!("</{corpo}>"))
    );
    let resumo = ring::digest::digest(&ring::digest::SHA256, canonico.as_bytes());
    assert_eq!(entre("<DigestValue>", "</DigestValue>"), STANDARD.encode(resumo));
    let info = format!(
        "<SignedInfo xmlns=\"http://www.w3.org/2000/09/xmldsig#\">{}</SignedInfo>",
        entre("<SignedInfo>", "</SignedInfo>")
    );
    let (i, a, c, k) =
        (dir.join("info"), dir.join("assinatura"), dir.join("folha.der"), dir.join("chave.pem"));
    std::fs::write(&i, info).unwrap();
    std::fs::write(&a, STANDARD.decode(entre("<SignatureValue>", "</SignatureValue>")).unwrap()).unwrap();
    std::fs::write(&c, STANDARD.decode(entre("<X509Certificate>", "</X509Certificate>")).unwrap()).unwrap();
    let r = Command::new("openssl")
        .args(["x509", "-inform", "DER", "-pubkey", "-noout", "-in"])
        .arg(&c)
        .output()
        .unwrap();
    std::fs::write(&k, r.stdout).unwrap();
    let r = Command::new("openssl")
        .args(["dgst", "-sha256", "-verify"])
        .arg(&k)
        .arg("-signature")
        .arg(&a)
        .arg(&i)
        .output()
        .unwrap();
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stdout));
    std::fs::remove_dir_all(dir).unwrap();
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn nota_vai_volta_e_e_trocada(dono: PgPool) {
    use Cargo::{Financeiro, Gerencia, Recepcao};
    let p = Palco::no_dia(dono, true, ANTES_DE_MARCO).await;
    let l = p.pago(48_050, json!({})).await;
    let pede = json!({ "lancamentos": [l["id"]] });
    assert_eq!(p.erro(Financeiro, "POST", "/notas", pede.clone()).await.0, 403, "módulo desligado");
    p.configura().await;
    let falta = p.certo(Gerencia, "GET", "/notas/configuracao", Value::Null).await;
    assert_eq!(falta["falta"].as_array().unwrap().len(), 1, "só o certificado: {falta}");
    assert_eq!(p.erro(Recepcao, "POST", "/notas", pede).await.0, 403);

    let n = p.nota(&l).await;
    assert_eq!(
        (&n["situacao"], &n["numero"], &n["descricao"]),
        (&json!("rascunho"), &json!(null), &json!("Serviços de saúde"))
    );
    let rota = format!("/notas/{}", s(&n["id"]));
    let emitir = json!({ "versao": 1, "pin": PIN });
    assert_eq!(
        p.erro(Financeiro, "POST", &format!("{rota}/emitir"), emitir).await,
        (409, "falta_certificado".into())
    );
    assert_eq!(
        p.quantos("select count(*) from numeradores where serie like 'nota%'").await,
        0,
        "sem gastar número"
    );
    p.certifica().await;

    // O governo recusa: volta com o motivo, e sai de novo com o mesmo número.
    p.governo
        .respostas
        .lock()
        .unwrap()
        .push(Falha::Recusada { codigo: "E0207".into(), texto: "CPF não encontrado".into() });
    let r = p.emite(&n).await;
    assert_eq!(
        (&r["situacao"], &r["recusa_codigo"], &r["numero"]),
        (&json!("recusada"), &json!("E0207"), &json!(1)),
        "{r}"
    );
    let muda = json!({ "versao": r["versao"], "tomador": { "nome": "Cedro & Filhos Ltda", "documento": "11.444.777/0001-61",
        "endereco": { "ibge": "3550308", "cep": "01310-100", "rua": "Avenida Paulista", "numero": "1000", "bairro": "Bela Vista" } } });
    let r = p.certo(Financeiro, "PUT", &rota, muda).await;
    let r = p.emite(&r).await;
    assert_eq!(
        (&r["situacao"], &r["numero"], &r["numero_nfse"]),
        (&json!("emitida"), &json!(1), &json!("2")),
        "{r}"
    );
    let xml = p.governo.recebeu.lock().unwrap()[1].clone();
    assert_eq!((&*xml.id_dps, xml.de_novo), ("DPS355030821234567800019500001000000000000001", true));
    confere_xml(&xml.xml, "DPS_v1.02.xsd");
    let (_, _, b) = p.b.pede_arquivo(0, Financeiro, "GET", &format!("{rota}/xml"), vec![]).await;
    assert!(String::from_utf8(b).unwrap().contains("arquivo do governo"));

    // Emitida segura o dinheiro, e não se desfaz.
    let corpo = json!({ "versao": l["versao"], "motivo": "Era outra pessoa", "pin": PIN });
    assert_eq!(
        p.erro(Financeiro, "POST", &format!("/caixa/{}/cancelar", s(&l["id"])), corpo).await,
        (409, "tem_nota".into())
    );
    let passo: Uuid =
        sqlx::query_scalar("select id from passos where acao = 'enfileirou' order by id desc limit 1")
            .fetch_one(&p.b.dono)
            .await
            .unwrap();
    let v = p.certo(Gerencia, "GET", &format!("/passos/{passo}/desfazer"), Value::Null).await;
    assert_eq!((&v["pode"], &v["no_lugar"]["acao"]), (&json!(false), &json!("cancelar_nota")), "{v}");

    // Troca: a velha vale até a nova sair.
    let t = p.certo(Financeiro, "POST", &format!("{rota}/substituir"), json!({ "codigo": "99" })).await;
    let outra = p.erro(Financeiro, "POST", &format!("{rota}/substituir"), json!({ "codigo": "99" })).await;
    assert_eq!(outra, (409, "ja_tem_substituta".into()));
    let t = p.emite(&t).await;
    assert_eq!((&t["situacao"], &t["lancamentos"]), (&json!("emitida"), &json!([l["id"]])), "{t}");
    confere_xml(&p.governo.recebeu.lock().unwrap()[2].xml.clone(), "DPS_v1.02.xsd");
    let velha = p.certo(Financeiro, "GET", &rota, Value::Null).await;
    assert_eq!((&velha["situacao"], &velha["substituida_por"]), (&json!("substituida"), &t["id"]));

    // Cancelar é com o governo: o não dele deixa a nota como estava.
    p.governo
        .respostas
        .lock()
        .unwrap()
        .push(Falha::Recusada { codigo: "E1".into(), texto: "Fora do prazo".into() });
    let corpo =
        json!({ "versao": t["versao"], "codigo": 2, "motivo": "O serviço não aconteceu", "pin": PIN });
    let rota_t = format!("/notas/{}/cancelar", s(&t["id"]));
    assert_eq!(p.erro(Financeiro, "POST", &rota_t, corpo.clone()).await, (409, "governo_recusou".into()));
    let c = p.certo(Financeiro, "POST", &rota_t, corpo).await;
    assert_eq!(c["situacao"], "cancelada");
    confere_xml(&p.governo.cancelou.lock().unwrap()[1].xml.clone(), "pedRegEvento_v1.02.xsd");
    // Livre para outra.
    p.nota(&l).await;
    for (m, r, corpo) in [
        ("GET", rota.clone(), None),
        ("GET", format!("{rota}/xml"), None),
        ("POST", rota_t, Some(json!({ "versao": 1, "motivo": "Não é minha", "pin": PIN }))),
    ] {
        assert_eq!(p.b.pede(1, Gerencia, m, &r, corpo).await.0, StatusCode::NOT_FOUND, "{m} {r}");
    }
}

/// O que o governo devolve, com os impostos que ele calculou.
const VOLTA: &str = "<NFSe><infNFSe><valores><vBC>100.00</vBC><vISSQN>2.00</vISSQN><vLiq>98.00</vLiq></valores><IBSCBS>\
    <valores><vBC>98.00</vBC></valores><totCIBS><vTotNF>100.00</vTotNF><gIBS><vIBSTot>0.04</vIBSTot></gIBS><gCBS><vCBS>4.08</vCBS>\
    </gCBS></totCIBS></IBSCBS><DPS versao=\"1.02\"><infDPS><tpRetISSQN>2</tpRetISSQN><cNBS>123012100</cNBS>\
    <cClassTrib>200029</cClassTrib></infDPS></DPS></infNFSe></NFSe>";

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn ibs_e_cbs_entram_no_dia_de_cada_regime(dono: PgPool) {
    use Cargo::{Financeiro, Gerencia, Recepcao};
    let p = Palco::no_dia(dono, true, Some("2027-02-28")).await;
    p.b.atende(&["medica"]).await;
    p.configura().await;
    p.certifica().await;
    let regular = json!({ "simples": "nao", "servico": "040303", "tributos_federais": 600 });
    let v = p.configurada(regular.clone()).await;
    // Regime regular: o prazo já passou, e a nota não sai para ser recusada.
    assert_eq!((&v["falta"][0]["o_que"], &v["proposto"]), (&json!("classificacao"), &json!("040303")), "{v}");
    let l = p.pago(10_000, json!({})).await;
    let n = p.nota(&l).await;
    let emitir = json!({ "versao": n["versao"], "pin": PIN });
    let rota = format!("/notas/{}", s(&n["id"]));
    let barra = p.erro(Financeiro, "POST", &format!("{rota}/emitir"), emitir).await;
    assert_eq!(barra, (409, "falta_classificacao".into()));

    // Confirmar é da gerência, só do serviço dela, e fica com quem confirmou.
    let com = |nbs: &str, classe: &str| {
        let mut c = regular.clone();
        c.as_object_mut()
            .unwrap()
            .extend(json!({ "nbs": nbs, "classe": classe }).as_object().unwrap().clone());
        c
    };
    let mut errada = com("114051200", "000001");
    errada
        .as_object_mut()
        .unwrap()
        .extend(json!({ "ambiente": 2, "serie": 1, "versao": 2 }).as_object().unwrap().clone());
    assert_eq!(p.erro(Gerencia, "PUT", "/notas/configuracao", errada.clone()).await.0, 422, "de bicho");
    assert_eq!(p.erro(Recepcao, "PUT", "/notas/configuracao", errada).await.0, 403);
    let v = p.configurada(com("123012100", "200029")).await;
    assert_eq!(v["falta"], json!([]), "{v}");
    assert!(v["config"]["classe_por"].is_string() && v["config"]["classe_em"].is_string(), "{v}");
    let antes = v["config"]["classe_em"].clone();
    let v = p.configurada(com("123012100", "200029")).await;
    assert_eq!(v["config"]["classe_em"], antes, "guardar de novo não muda quem confirmou");

    let r = p.emite(&n).await;
    assert_eq!((&r["situacao"], &r["iss_retido"]), (&json!("emitida"), &json!(false)), "{r}");
    let xml = p.governo.recebeu.lock().unwrap()[0].xml.clone();
    assert!(xml.contains("<cIndOp>030101</cIndOp>") && xml.contains("<cClassTrib>200029</cClassTrib>"));
    confere_xml(&xml, "DPS_v1.02.xsd");

    // O que o governo calculou aparece na nota, sem conta nossa.
    sqlx::query("update nota_arquivos set xml = $1 where tipo = 'nfse'")
        .bind(VOLTA)
        .execute(&p.b.dono)
        .await
        .unwrap();
    let r = p.certo(Financeiro, "GET", &rota, Value::Null).await;
    assert_eq!(
        r["imposto"],
        json!({ "nbs": "123012100", "classe": "200029", "retido": true, "cbs": 408, "ibs": 4, "iss": 200, "liquido": 9800 })
    );

    // Simples: sem nada a confirmar até a véspera de março, e a nota sai sem o grupo.
    let simples =
        json!({ "simples": "me_epp", "simples_apuracao": 1, "servico": "040303", "tributos_federais": 600 });
    let v = p.configurada(simples.clone()).await;
    assert_eq!(v["falta"], json!([]), "{v}");
    p.emite(&p.nota(&p.pago(5_000, json!({})).await).await).await;
    assert!(!p.governo.recebeu.lock().unwrap()[1].xml.contains("IBSCBS"));

    // No dia 1º de março ela também precisa confirmar. Até lá, a nota do dia não sai; confirmada, sai com o grupo.
    p.b.acerta("2027-03-01 00:10").await;
    let v = p.certo(Gerencia, "GET", "/notas/configuracao", Value::Null).await;
    assert_eq!(v["falta"][0]["o_que"], json!("classificacao"), "{v}");
    let l = p.pago(7_000, json!({ "vence_em": "2027-03-01" })).await;
    let n = p.nota(&l).await;
    let emitir = json!({ "versao": n["versao"], "pin": PIN });
    let rota = format!("/notas/{}/emitir", s(&n["id"]));
    assert_eq!(p.erro(Financeiro, "POST", &rota, emitir).await, (409, "falta_classificacao".into()));
    let mut c = simples;
    c.as_object_mut()
        .unwrap()
        .extend(json!({ "nbs": "123012100", "classe": "200029" }).as_object().unwrap().clone());
    let v = p.configurada(c).await;
    assert_eq!(v["falta"], json!([]), "{v}");
    assert_eq!(p.emite(&n).await["situacao"], "emitida");
    let xml = p.governo.recebeu.lock().unwrap()[2].xml.clone();
    assert!(xml.contains("<cClassTrib>200029</cClassTrib>"));
    confere_xml(&xml, "DPS_v1.02.xsd");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn empresa_retem_o_iss_e_distancia_pede_endereco(dono: PgPool) {
    use Cargo::{Financeiro, Gerencia};
    let p = Palco::novo(dono, true).await;
    p.configura().await;
    p.certifica().await;
    let empresa = json!({ "nome": "Cedro & Filhos Ltda", "documento": "11.444.777/0001-61",
        "endereco": { "ibge": "3550308", "cep": "01310-100", "rua": "Avenida Paulista", "numero": "1000", "bairro": "Bela Vista" } });
    let base = json!({ "simples": "me_epp", "simples_apuracao": 1, "servico": "040101", "iss_retido_empresa": true, "versao": 1,
        "ambiente": 2, "serie": 1 });
    assert_eq!(p.erro(Gerencia, "PUT", "/notas/configuracao", base.clone()).await.0, 422, "sem alíquota");
    p.configurada(
        json!({ "simples": "me_epp", "simples_apuracao": 1, "ibscbs_regular": true, "servico": "040101",
        "iss_retido_empresa": true, "aliquota": 200, "nbs": "123012200", "classe": "200029" }),
    )
    .await;

    // Para empresa, já nasce retido. Para pessoa, não, e nem dá.
    let l = p.pago(10_000, json!({})).await;
    let n =
        p.certo(Financeiro, "POST", "/notas", json!({ "lancamentos": [l["id"]], "tomador": empresa })).await;
    assert_eq!(n["iss_retido"], true, "{n}");
    p.emite(&n).await;
    let xml = p.governo.recebeu.lock().unwrap()[0].xml.clone();
    assert!(xml.contains("<tpRetISSQN>2</tpRetISSQN><pAliq>2.00</pAliq>"), "{xml}");
    confere_xml(&xml, "DPS_v1.02.xsd");
    let l = p.pago(10_000, json!({})).await;
    let n = p.nota(&l).await;
    assert_eq!(n["iss_retido"], false);
    let rota = format!("/notas/{}", s(&n["id"]));
    let retem = json!({ "versao": 1, "iss_retido": true });
    assert_eq!(p.erro(Financeiro, "PUT", &rota, retem).await, (422, "nao_retem".into()));

    // À distância o imposto é da cidade da pessoa: sem endereço o governo recusaria.
    assert_eq!(p.erro(Financeiro, "PUT", &rota, json!({ "versao": 1, "onde": "lua" })).await.0, 422);
    let n = p.certo(Financeiro, "PUT", &rota, json!({ "versao": 1, "onde": "distancia" })).await;
    let emitir = json!({ "versao": n["versao"], "pin": PIN });
    let r = p.erro(Financeiro, "POST", &format!("{rota}/emitir"), emitir).await;
    assert_eq!(r, (422, "falta_endereco".into()));
    let pessoa = json!({ "nome": "Nair Coelho", "documento": "11144477735",
        "endereco": { "ibge": "3550308", "cep": "01310-100", "rua": "Rua Um", "numero": "10", "bairro": "Centro" } });
    let n = p.certo(Financeiro, "PUT", &rota, json!({ "versao": n["versao"], "tomador": pessoa })).await;
    p.emite(&n).await;
    let xml = p.governo.recebeu.lock().unwrap()[1].xml.clone();
    assert!(
        xml.contains("<tpRetISSQN>1</tpRetISSQN></tribMun>") && xml.contains("<cIndOp>100301</cIndOp>"),
        "{xml}"
    );
    confere_xml(&xml, "DPS_v1.02.xsd");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn sem_resposta_ninguem_tira_da_fila(dono: PgPool) {
    let p = Palco::no_dia(dono, true, ANTES_DE_MARCO).await;
    p.configura().await;
    p.certifica().await;
    let l = p.pago(10_000, json!({})).await;
    let n = p.nota(&l).await;
    p.governo.respostas.lock().unwrap().push(Falha::SemResposta("caiu".into()));
    let n = p.emite(&n).await;
    assert_eq!((&n["situacao"], &n["saindo"]), (&json!("na_fila"), &json!(true)));
    let rota = format!("/notas/{}", s(&n["id"]));
    let r = p
        .erro(Cargo::Financeiro, "POST", &format!("{rota}/recolher"), json!({ "versao": n["versao"] }))
        .await;
    assert_eq!(r, (409, "nota_saindo".into()));
    // A fila tenta sozinha, e avisa que já tinha mandado.
    p.sql("update notas set tentar_em = '2026-01-01'").await;
    let fila: Vec<(Uuid, Uuid)> = sqlx::query_as("select clinica_id, nota_id from notas_para_enviar()")
        .fetch_all(&p.b.app.banco)
        .await
        .unwrap();
    assert_eq!(fila.len(), 1);
    let porta: recibos::Porta = p.governo.clone();
    let (a, b) = tokio::join!(
        recibos::manda(&p.b.app, &porta, fila[0].0, fila[0].1),
        recibos::manda(&p.b.app, &porta, fila[0].0, fila[0].1)
    );
    a.unwrap();
    b.unwrap();
    let recebeu: Vec<bool> = p.governo.recebeu.lock().unwrap().iter().map(|e| e.de_novo).collect();
    assert_eq!(recebeu, [false, true], "dois juntos, um envio");
    assert_eq!(p.certo(Cargo::Financeiro, "GET", &rota, Value::Null).await["situacao"], "emitida");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn sem_emissor_a_nota_espera_e_tudo_volta(dono: PgPool) {
    use Cargo::{Financeiro, Gerencia};
    let p = Palco::novo(dono, false).await;
    // Com a classificação já confirmada, a nota sai em qualquer dia do ano.
    p.b.atende(&["medica"]).await;
    p.configura_com(json!({ "nbs": "123012100", "classe": "200029" })).await;
    let l = p.pago(10_000, json!({})).await;
    p.b.vai_e_volta(Financeiro, "POST", "/notas", json!({ "lancamentos": [l["id"]] })).await;
    let mes = format!("/notas/por-fazer?de={0}&ate={0}", p.hoje);
    let sem = p.certo(Financeiro, "GET", &mes, Value::Null).await;
    assert_eq!(sem["itens"].as_array().unwrap().len(), 1, "{sem}");
    assert_eq!((&sem["itens"][0]["id"], &sem["itens"][0]["valor"]), (&l["id"], &json!(10_000)));
    assert_eq!(sem["itens"][0]["falta_cpf"], json!(false));
    assert_eq!(p.erro(Cargo::Recepcao, "GET", &mes, Value::Null).await.0, 403);
    let longe = "/notas/por-fazer?de=2025-01-01&ate=2026-12-31";
    assert_eq!(p.erro(Financeiro, "GET", longe, Value::Null).await, (422, "periodo_invalido".into()));
    let (_, vizinho) = p.b.pede(1, Financeiro, "GET", &mes, None).await;
    assert_eq!(vizinho["itens"], json!([]), "a outra clínica não vê");
    let n = p.nota(&l).await;
    let sem = p.certo(Financeiro, "GET", &mes, Value::Null).await;
    assert_eq!(sem["itens"], json!([]), "com nota, sai da lista");
    let rota = format!("/notas/{}", s(&n["id"]));
    let corpo = json!({ "versao": 1, "descricao": "Consulta e retorno" });
    let (feito, v) = p.b.vai_e_volta(Financeiro, "PUT", &rota, corpo).await;
    assert_eq!(feito["descricao"], "Consulta e retorno");
    assert!(s(&v["volta"][0]).contains("descrição"), "{v}");

    // O pagamento do rascunho está solto. Se mudou, a nota não sai.
    let c = json!({ "versao": l["versao"], "motivo": "Era de outra pessoa", "pin": PIN });
    p.certo(Financeiro, "POST", &format!("/caixa/{}/cancelar", s(&l["id"])), c).await;
    let emitir = format!("{rota}/emitir");
    let corpo = json!({ "versao": versao(&p, &rota).await, "pin": PIN });
    assert_eq!(p.erro(Financeiro, "POST", &emitir, corpo).await, (409, "pagamento_mudou".into()));
    let cancelou = p.b.passo(0).await;
    assert_eq!(p.b.volta(0, Financeiro, cancelou, "desfazer").await.0, StatusCode::OK);

    // Na fila, com número. Desfazer tira de lá; refazer não, porque o arquivo teria de ser outro.
    let corpo = json!({ "versao": versao(&p, &rota).await, "pin": PIN });
    let n = p.certo(Financeiro, "POST", &emitir, corpo).await;
    assert_eq!((&n["situacao"], &n["numero"], &n["saindo"]), (&json!("na_fila"), &json!(1), &json!(false)));
    let na_fila = p.b.passo(0).await;
    assert_eq!(p.b.volta(0, Financeiro, na_fila, "desfazer").await.0, StatusCode::OK);
    let n = p.certo(Financeiro, "GET", &rota, Value::Null).await;
    assert_eq!((&n["situacao"], &n["numero"]), (&json!("rascunho"), &json!(1)));
    let (_, v) = p.b.volta(0, Financeiro, na_fila, "refazer").await;
    assert_eq!((&v["pode"], &v["no_lugar"]["acao"]), (&json!(false), &json!("emitir_nota")), "{v}");
    let n = p.emite(&n).await;
    assert_eq!(n["numero"], json!(1), "o mesmo número");
    let n = p.certo(Financeiro, "POST", &format!("{rota}/recolher"), json!({ "versao": n["versao"] })).await;
    let corpo = json!({ "versao": n["versao"], "motivo": "Não quis nota" });
    p.b.vai_e_volta(Financeiro, "POST", &format!("{rota}/cancelar"), corpo).await;

    let corpo = json!({ "ambiente": 2, "serie": 2, "simples": "nao", "servico": "041201", "versao": 1 });
    p.b.vai_e_volta(Gerencia, "PUT", "/notas/configuracao", corpo).await;
    for ruim in [
        json!({ "simples": "mei", "aliquota": 200 }),
        json!({ "simples": "me_epp" }),
        json!({ "servico": "010101" }),
    ] {
        let mut c = json!({ "ambiente": 2, "serie": 2, "simples": "nao", "servico": "041201", "versao": 9 });
        c.as_object_mut().unwrap().extend(ruim.as_object().unwrap().clone());
        assert_eq!(
            p.erro(Gerencia, "PUT", "/notas/configuracao", c).await,
            (422, "configuracao_invalida".into())
        );
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn nota_da_fila_nunca_sai_sem_assinar(dono: PgPool) {
    use Cargo::Financeiro;
    let p = Palco::no_dia(dono, false, ANTES_DE_MARCO).await;
    p.configura().await;
    let (a, b) = (p.pago(10_000, json!({})).await, p.pago(20_000, json!({})).await);
    // Envio desligado e sem certificado: ficam na fila, sem assinatura.
    let (a, b) = (p.emite(&p.nota(&a).await).await, p.emite(&p.nota(&b).await).await);
    assert_eq!((&a["situacao"], &b["situacao"]), (&json!("na_fila"), &json!("na_fila")));

    // Ligaram o envio. Sem certificado, volta para a mão com o motivo, e nada chega ao governo.
    let porta: recibos::Porta = p.governo.clone();
    let c = p.b.casas[0].id;
    let id = |n: &Value| s(&n["id"]).parse::<Uuid>().unwrap();
    recibos::manda(&p.b.app, &porta, c, id(&a)).await.unwrap();
    let rota = format!("/notas/{}", s(&a["id"]));
    let v = p.certo(Financeiro, "GET", &rota, Value::Null).await;
    assert_eq!(
        (&v["situacao"], &v["recusa_codigo"], &v["numero"]),
        (&json!("rascunho"), &json!("sem_assinatura"), &json!(1))
    );
    assert!(s(&v["recusa_texto"]).contains("certificado A1"), "{v}");
    assert!(p.governo.recebeu.lock().unwrap().is_empty());

    // Com certificado, a outra é assinada na saída.
    p.certifica().await;
    recibos::manda(&p.b.app, &porta, c, id(&b)).await.unwrap();
    let v = p.certo(Financeiro, "GET", &format!("/notas/{}", s(&b["id"])), Value::Null).await;
    assert_eq!(v["situacao"], "emitida", "{v}");
    let foi = p.governo.recebeu.lock().unwrap()[0].xml.clone();
    assert!(foi.contains("<Signature "));
    confere_xml(&foi, "DPS_v1.02.xsd");

    // A que voltou é emitida de novo, com o mesmo número e sem o recado velho.
    let v = p.certo(Financeiro, "GET", &rota, Value::Null).await;
    let v = p.emite(&v).await;
    assert_eq!(
        (&v["situacao"], &v["numero"], &v["recusa_texto"]),
        (&json!("na_fila"), &json!(1), &Value::Null)
    );
}

/// Devolveu uma parte: a nota é do que ficou, nem um centavo a mais.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn nota_de_pagamento_devolvido_em_parte_sai_pelo_que_ficou(dono: PgPool) {
    use Cargo::Financeiro;
    let p = Palco::no_dia(dono, false, ANTES_DE_MARCO).await;
    p.configura().await;
    let devolve = async |l: &Value| {
        let corpo = json!({ "versao": l["versao"], "valor": 10_000, "forma": "pix", "motivo": "Parte não foi feita", "pin": PIN });
        p.certo(Financeiro, "POST", &format!("/caixa/{}/devolver", s(&l["id"])), corpo).await
    };
    // A devolução veio antes: a nota nasce com o que ficou, e sai.
    let l = p.pago(30_000, json!({})).await;
    devolve(&l).await;
    let n = p.nota(&l).await;
    assert_eq!(n["valor"], json!(20_000));
    let n = p.emite(&n).await;
    assert_eq!((&n["situacao"], &n["valor"]), (&json!("na_fila"), &json!(20_000)));

    // A devolução veio com a nota ainda em rascunho: o valor escrito nela já não é o que ficou.
    let l = p.pago(30_000, json!({})).await;
    let n = p.nota(&l).await;
    devolve(&l).await;
    let corpo = json!({ "versao": n["versao"], "pin": PIN });
    let emitir = format!("/notas/{}/emitir", s(&n["id"]));
    assert_eq!(p.erro(Financeiro, "POST", &emitir, corpo).await, (409, "pagamento_mudou".into()));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn antes_de_devolver_diz_do_recibo_e_da_nota(dono: PgPool) {
    use Cargo::{Financeiro, Recepcao};
    let p = Palco::no_dia(dono, false, ANTES_DE_MARCO).await;
    p.configura().await;
    let l = p.pago(30_000, json!({})).await;
    let rota = format!("/caixa/{}/devolver", s(&l["id"]));
    let v = p.certo(Financeiro, "GET", &rota, Value::Null).await;
    assert_eq!((&v["resta"], &v["recibo"], &v["nota"]), (&json!(30_000), &Value::Null, &Value::Null), "{v}");
    assert_eq!(v["fica"].as_array().unwrap().len(), 1);
    assert_eq!(p.erro(Recepcao, "GET", &rota, Value::Null).await.0, 403);
    assert_eq!(p.b.pede(1, Financeiro, "GET", &rota, None).await.0, StatusCode::NOT_FOUND);

    let r = p.recibo(&l).await;
    let n = p.nota(&l).await;
    let v = p.certo(Financeiro, "GET", &rota, Value::Null).await;
    assert_eq!((&v["recibo"]["numero"], &v["nota"]["situacao"]), (&r["numero"], &json!("rascunho")), "{v}");
    assert!(s(&v["fica"][1]).contains(s(&r["numero"])) && s(&v["fica"][2]).contains("descarte"), "{v}");
    let n = p.emite(&n).await;
    let v = p.certo(Financeiro, "GET", &rota, Value::Null).await;
    assert!(s(&v["fica"][2]).contains("tire a nota da fila"), "{v}");

    // Devolve com os dois papéis de pé: a devolução ganha o recibo dela.
    let corpo = json!({ "versao": v["pagamento"]["versao"], "forma": "pix", "motivo": "Consulta cancelada", "pin": PIN });
    let d = p.certo(Financeiro, "POST", &rota, corpo).await;
    let e = p.recibo(&d["devolucao"]).await;
    assert_eq!((&e["tipo"], &e["valor"]), (&json!("estorno"), &json!(30_000)));
    assert!(
        p.certo(Financeiro, "GET", &format!("/recibos/{}", s(&r["id"])), Value::Null).await["cancelado_em"]
            .is_null()
    );
    let v = p.certo(Financeiro, "GET", &rota, Value::Null).await;
    assert_eq!(v["resta"], json!(0));
    // Nota de dinheiro que voltou inteiro não sai.
    let nota = format!("/notas/{}", s(&n["id"]));
    let n = p.certo(Financeiro, "POST", &format!("{nota}/recolher"), json!({ "versao": n["versao"] })).await;
    let corpo = json!({ "versao": n["versao"], "pin": PIN });
    assert_eq!(
        p.erro(Financeiro, "POST", &format!("{nota}/emitir"), corpo).await,
        (409, "ja_devolvido".into())
    );
}

async fn versao(p: &Palco, rota: &str) -> Value {
    p.certo(Cargo::Financeiro, "GET", rota, Value::Null).await["versao"].clone()
}

/// O recibo emitido deixa o e-mail na fila, só onde a Silvea liberou.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn recibo_avisa_por_email_so_na_clinica_liberada(dono: PgPool) {
    let p = Palco::novo(dono, false).await;
    let na_fila = "select count(*) from correio_avisos where tipo = 'recibo' and dados = '{}'";
    p.recibo(&p.pago(20000, json!({})).await).await;
    assert_eq!(p.quantos(na_fila).await, 0, "nasce desligado");
    p.b.recurso(p.b.casas[0].id, "email_paciente", "ligado").await;
    p.recibo(&p.pago(30000, json!({})).await).await;
    assert_eq!(p.quantos(na_fila).await, 1);
}

/// O rascunho feito antes de a clínica dizer desde quando recebe no CNPJ também se confere ao emitir.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn rascunho_do_que_entrou_no_cpf_nao_sai(dono: PgPool) {
    let p = Palco::no_dia(dono, true, Some("2026-12-21")).await;
    p.b.atende(&["medica"]).await;
    p.configura().await;
    p.certifica().await;
    let l = p.pago(10_000, json!({})).await;
    let n = p.nota(&l).await;
    let recebe = async |desde: &str| {
        p.sql(&format!(
            "update clinica_ficha set recebe = '[{{\"desde\":null,\"cnpj\":null}},{{\"desde\":\"{desde}\",\"cnpj\":\"12345678000195\"}}]' where clinica_id = '{}'",
            p.b.casas[0].id
        ))
        .await;
    };
    let (rota, sim) =
        (format!("/notas/{}/emitir", s(&n["id"])), json!({ "versao": n["versao"], "pin": PIN }));
    recebe("2026-12-22").await;
    assert_eq!(p.erro(Cargo::Financeiro, "POST", &rota, sim).await, (409, "entrou_no_cpf".into()));
    recebe("2026-12-21").await;
    p.emite(&n).await;
}
