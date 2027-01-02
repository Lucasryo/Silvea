use nucleo::{
    Cargo::{Enfermagem, Financeiro, Gerencia, Profissional, Recepcao},
    novo_id,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::{Date, Duration};
use uuid::Uuid;

use crate::comum::{Palco, com, e, palco, rota};

/// Um palco em que a paciente é do Cedro e o tipo Consulta existe.
struct Balcao {
    p: Palco,
    tipo: Uuid,
}

async fn monta(dono: PgPool) -> Balcao {
    let p = palco(dono).await;
    let c = p.b.casas[0].id;
    let tipo = novo_id();
    sqlx::query("insert into tipos_atendimento (clinica_id, id, nome, duracao_min, preco) values ($1, $2, 'Consulta', 30, 35000)")
        .bind(c)
        .bind(tipo)
        .execute(&p.b.dono)
        .await
        .unwrap();
    Balcao { p, tipo }
}

impl Balcao {
    async fn ficha(&self, convenio: Option<&str>) {
        sqlx::query("update pacientes set convenio = $2 where id = $1")
            .bind(self.p.paciente())
            .bind(convenio)
            .execute(&self.p.b.dono)
            .await
            .unwrap();
    }
    /// Uma visita que ainda não acabou. `h` são as horas a partir de agora, para uma não bater na outra.
    async fn marca(&self, h: i32) -> Uuid {
        self.nasce(h, "atendimento").await
    }
    /// Já nasce na situação dita. Finalizada assim, fica sem produção, como as de antes de a conta ser automática.
    async fn nasce(&self, h: i32, situacao: &str) -> Uuid {
        let (id, c) = (novo_id(), &self.p.b.casas[0]);
        // Nas últimas seis horas do mês, tudo seis horas antes: a consulta das próximas horas cairia no mês seguinte.
        sqlx::query(
            "insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, situacao, encaixe, criado_por) \
             select $1, $2, $3, $4, $5, i, i + interval '30 minutes', $8, true, $7 \
             from (select now() + make_interval(mins => $6, hours => case when date_trunc('month', (now() + interval '6 hours') at time zone 'America/Sao_Paulo') \
                 > date_trunc('month', now() at time zone 'America/Sao_Paulo') then -6 else 0 end) as i) x",
        )
        .bind(c.id)
        .bind(id)
        .bind(c.paciente)
        .bind(c.profissional)
        .bind(self.tipo)
        .bind(h)
        .bind(c.pessoas[&Recepcao].id)
        .bind(situacao)
        .execute(&self.p.b.dono)
        .await
        .unwrap();
        id
    }
    /// O tipo da clínica nova: vem pronto, com outro nome, e sem serviço na tabela de preços.
    async fn tipo_pronto(&self, nome: &str, preco: Option<i64>) {
        sqlx::query("update tipos_atendimento set nome = $1, preco = $2, procedimento_id = null")
            .bind(nome)
            .bind(preco)
            .execute(&self.p.b.dono)
            .await
            .unwrap();
    }
    async fn fora(&self) -> Value {
        self.p.repasses(&self.p.mes()).await["fora_da_conta"].clone()
    }
    async fn passa(&self, visita: Uuid, situacao: &str) {
        sqlx::query("update compromissos set situacao = $2 where id = $1")
            .bind(visita)
            .bind(situacao)
            .execute(&self.p.b.dono)
            .await
            .unwrap();
    }
    async fn acaba(&self) -> Value {
        let v = self.marca(0).await;
        self.passa(v, "finalizado").await;
        self.da_visita(v).await
    }
    async fn da_visita(&self, v: Uuid) -> Value {
        sqlx::query_scalar(
            "select to_jsonb(p) from producao p where compromisso_id = $1 and situacao <> 'cancelado'",
        )
        .bind(v)
        .fetch_optional(&self.p.b.dono)
        .await
        .unwrap()
        .unwrap_or(Value::Null)
    }
    async fn cedro(&self) -> Value {
        let v = self.p.certo(Gerencia, "GET", "/convenios/caminho", Value::Null).await;
        v["convenios"].as_array().unwrap().iter().find(|c| c["id"] == json!(self.p.cedro)).unwrap().clone()
    }
    fn r(&self, fim: &str) -> String {
        format!("/convenios/{}{fim}", self.p.cedro)
    }
    async fn combina(&self, mais: Value) {
        let v = self.p.conta("select versao::bigint from convenios limit 1").await;
        self.p.certo(Gerencia, "PUT", &self.r("/ficha"), com(mais, json!({ "versao": v }))).await;
    }
    async fn uma_glosa(&self) -> Value {
        self.p.certo(Gerencia, "GET", "/glosas?situacao=todas", Value::Null).await["itens"][0].clone()
    }
}
fn dias(d: Date, n: i64) -> String {
    (d + Duration::days(n)).to_string()
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_producao_nasce_quando_a_visita_acaba_e_so_uma_vez(dono: PgPool) {
    let b = monta(dono).await;
    let p = &b.p;
    b.ficha(Some("Convênio Cedro Saúde")).await;
    let v = b.marca(0).await;
    b.passa(v, "finalizado").await;
    let feito = b.da_visita(v).await;
    assert_eq!(
        (
            &feito["convenio_id"],
            &feito["procedimento_id"],
            &feito["valor"],
            &feito["situacao"],
            &feito["automatica"]
        ),
        (&json!(p.cedro), &json!(p.consulta), &json!(40_000), &json!("aguarda"), &json!(true))
    );
    // Lançar à mão o mesmo serviço da mesma visita não cobra duas vezes. Outro serviço entra.
    let mesmo = json!({ "profissional_id": p.marina(), "paciente_id": p.paciente(), "procedimento_id": p.consulta, "compromisso_id": v });
    assert_eq!(p.erro(Gerencia, "POST", "/producao", mesmo).await, e(409, "ja_lancado"));
    // Reabriu: sai. Acabou de novo: nasce outra, e só uma vale.
    b.passa(v, "atendimento").await;
    assert_eq!(b.da_visita(v).await, Value::Null);
    b.passa(v, "finalizado").await;
    assert_eq!(p.conta("select count(*) from producao where situacao = 'aguarda'").await, 1);
    assert_eq!(p.conta("select count(*) from producao").await, 2);
    // Já entregue ao convênio, reabrir a visita não some com a guia.
    let id = b.da_visita(v).await["id"].clone();
    p.certo(Gerencia, "POST", &b.r("/enviar"), json!({ "producao": [id] })).await;
    b.passa(v, "atendimento").await;
    assert_eq!(b.da_visita(v).await["id"], id);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn particular_nasce_ligado_ao_que_ja_pagou(dono: PgPool) {
    let b = monta(dono).await;
    let p = &b.p;
    b.ficha(None).await;
    // Pagou antes de entrar, com 50 reais de desconto e taxa de cartão.
    let v = b.marca(0).await;
    p.certo(
        Recepcao,
        "POST",
        &format!("/balcao/{v}"),
        json!({ "valor": 35_000, "forma": "credito", "taxa": 700 }),
    )
    .await;
    b.passa(v, "finalizado").await;
    let f = b.da_visita(v).await;
    assert_eq!(
        (&f["situacao"], &f["valor"], &f["taxa"], &f["convenio_id"]),
        (&json!("recebido"), &json!(35_000), &json!(700), &Value::Null)
    );
    let t = p.certo(Recepcao, "GET", &format!("/balcao/{v}"), Value::Null).await;
    assert_eq!((&t["feitos"], &t["preco"]), (&json!([]), &Value::Null), "não se cobra duas vezes");
    // Quem ainda não pagou aparece no balcão, com o preço do tipo.
    let v = b.marca(60).await;
    b.passa(v, "finalizado").await;
    let t = p.certo(Recepcao, "GET", &format!("/balcao/{v}"), Value::Null).await;
    assert_eq!(t["feitos"][0]["valor"], 35_000);
    // Convênio que a clínica não cadastrou não é particular: fica à espera de resposta.
    b.ficha(Some("Plano Nevoeiro")).await;
    let v = b.marca(120).await;
    b.passa(v, "finalizado").await;
    assert_eq!(b.da_visita(v).await, Value::Null);
    // Tipo sem preço não vira dívida por palpite.
    b.ficha(None).await;
    p.sql("update tipos_atendimento set preco = null").await;
    let v = b.marca(180).await;
    b.passa(v, "finalizado").await;
    assert_eq!(b.da_visita(v).await, Value::Null);
}

/// A conta já tinha desconto quando a consulta terminou. O atendimento nasce com ele, mesmo antes de o dinheiro entrar.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn desconto_dado_antes_do_fim_chega_a_quem_atendeu(dono: PgPool) {
    let b = monta(dono).await;
    let p = &b.p;
    b.ficha(None).await;
    let v = b.marca(0).await;
    let conta = json!({ "tipo": "entrada", "descricao": "Consulta", "valor": 35_000, "vence_em": p.hoje.to_string(),
        "paciente_id": p.paciente(), "compromisso_id": v });
    let l = p.certo(Financeiro, "POST", "/caixa", conta).await["itens"][0].clone();
    let menos = json!({ "versao": 1, "valor": 5000, "motivo": "Cliente antigo", "pin": apoio::PIN });
    p.certo(Financeiro, "POST", &rota("/caixa/{}/desconto", &l), menos).await;
    let deu = p.b.passo(0).await;
    b.passa(v, "finalizado").await;
    let confere = async |situacao: &str, desconto: i64, nome: Value| {
        let f = b.da_visita(v).await;
        assert_eq!(
            [&f["situacao"], &f["valor"], &f["desconto"], &f["abatido"], &f["taxa"], &f["desconto_nome"]],
            [&json!(situacao), &json!(35_000), &json!(desconto), &json!(desconto), &json!(0), &nome]
        );
    };
    let nome = || json!("Abatido no pagamento");
    confere("aguarda", 5000, nome()).await;
    // O desconto foi engano: a conta volta ao cheio, e o atendimento também. Refazer traz os dois.
    for (ida, desconto) in [("desfazer", 0), ("refazer", 5000)] {
        let (st, r) = p.b.volta(0, Gerencia, deu, ida).await;
        assert_eq!(st.as_u16(), 200, "{ida}: {r}");
        confere("aguarda", desconto, if desconto > 0 { nome() } else { Value::Null }).await;
    }
    let versao = p.conta("select versao::bigint from lancamentos").await;
    let paga = json!({ "versao": versao, "forma": "pix" });
    p.certo(Financeiro, "POST", &rota("/caixa/{}/confirmar", &l), paga).await;
    confere("recebido", 5000, nome()).await;
}

/// Repassado por valor fixo e com o mês fechado, o atendimento ainda larga a conta: cancelar e desligar tiram o desconto que
/// veio dela, tenha ele sido dado antes ou depois da consulta. O repasse fechado não muda, e desfazer traz tudo de volta.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn mes_fechado_com_valor_fixo_ainda_larga_a_conta_com_desconto(dono: PgPool) {
    let b = monta(dono).await;
    let p = &b.p;
    b.ficha(None).await;
    p.regra(json!({ "tipo": "fixo", "valor": 4500 })).await;
    // Desconto antes de a consulta acabar, desliga em vez de cancelar, conta já paga.
    let casos = [
        (true, false, false),
        (true, false, true),
        (true, true, true),
        (false, false, false),
        (false, false, true),
        (false, true, true),
    ];
    let mut contas = vec![];
    for ((antes, desliga, paga), minutos) in casos.into_iter().zip((0..).step_by(60)) {
        let v = b.marca(minutos).await;
        let conta = json!({ "tipo": "entrada", "descricao": "Consulta", "valor": 35_000, "vence_em": p.hoje.to_string(),
            "paciente_id": p.paciente(), "compromisso_id": v });
        let l = p.certo(Financeiro, "POST", "/caixa", conta).await["itens"][0].clone();
        if !antes {
            b.passa(v, "finalizado").await;
        }
        let menos = json!({ "versao": 1, "valor": 5000, "motivo": "Cliente antigo", "pin": apoio::PIN });
        let l = p.certo(Financeiro, "POST", &rota("/caixa/{}/desconto", &l), menos).await;
        if antes {
            b.passa(v, "finalizado").await;
        }
        let f = b.da_visita(v).await;
        assert_eq!([&f["desconto"], &f["abatido"]], [&json!(5000), &json!(5000)], "{f}");
        contas.push((v, l, desliga, paga));
    }
    let aberto = p.repasses(&p.mes()).await;
    assert_eq!(aberto["total"], 6 * 4500);
    let (st, r) = p.fecha(&p.mes(), &aberto["total"]).await;
    assert_eq!(st.as_u16(), 200, "{r}");
    let fechado = p.repasses(&p.mes()).await;
    let confere = async |v: Uuid, situacao: &str, desconto: i64, conta: &Value| {
        let f = b.da_visita(v).await;
        assert_eq!(
            [&f["situacao"], &f["desconto"], &f["abatido"], &f["lancamento_id"]],
            [&json!(situacao), &json!(desconto), &json!(desconto), conta],
            "{f}"
        );
    };
    for (v, l, desliga, paga) in contas {
        let l = if paga { p.confirma(&l, 0).await } else { l };
        let era = if paga { "recebido" } else { "aguarda" };
        confere(v, era, 5000, &l["id"]).await;
        if desliga {
            let f = b.da_visita(v).await;
            let r = rota("/producao/{}", &f);
            // Sem largar a conta, o desconto continua preso.
            let mexe = json!({ "versao": f["versao"], "desconto": 1 });
            assert_eq!(p.erro(Gerencia, "PATCH", &r, mexe).await, e(409, "mes_fechado"));
            let tira = json!({ "versao": f["versao"], "lancamento_id": null });
            p.certo(Gerencia, "PATCH", &r, tira).await;
        } else {
            let cancela = json!({ "versao": l["versao"], "motivo": "Cobrada por engano", "pin": apoio::PIN });
            p.certo(Financeiro, "POST", &rota("/caixa/{}/cancelar", &l), cancela).await;
        }
        confere(v, "aguarda", 0, &Value::Null).await;
        let fez = p.b.passo(0).await;
        for (ida, situacao, desconto, conta) in
            [("desfazer", era, 5000, &l["id"]), ("refazer", "aguarda", 0, &Value::Null)]
        {
            let (st, r) = p.b.volta(0, Gerencia, fez, ida).await;
            assert_eq!((st.as_u16(), r["pode"] == json!(false)), (200, false), "{ida}: {r}");
            confere(v, situacao, desconto, conta).await;
        }
    }
    assert_eq!(p.repasses(&p.mes()).await["total"], fechado["total"]);
    assert_eq!(p.conta("select count(*) from repasse_ajustes").await, 0);
}

/// Ligar à mão um atendimento a uma conta com desconto dá o mesmo que descontar depois de ligar.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn ligar_a_uma_conta_com_desconto_leva_o_desconto(dono: PgPool) {
    let p = palco(dono).await;
    for (paga, situacao) in [(false, "aguarda"), (true, "recebido")] {
        let conta = json!({ "tipo": "entrada", "descricao": "Consulta", "valor": 40_000, "vence_em": p.hoje.to_string(),
            "paciente_id": p.paciente() });
        let l = p.certo(Financeiro, "POST", "/caixa", conta).await["itens"][0].clone();
        let menos = json!({ "versao": 1, "valor": 5000, "motivo": "Cliente antigo", "pin": apoio::PIN });
        let l = p.certo(Financeiro, "POST", &rota("/caixa/{}/desconto", &l), menos).await;
        if paga {
            p.confirma(&l, 0).await;
        }
        // Um já nasce ligado. O outro nasce solto, com um desconto só dele, e se liga depois.
        let nasce = p.atende(json!({ "valor": 24_000, "lancamento_id": l["id"] })).await;
        let solto = p.atende(json!({ "valor": 16_000, "desconto": 1000, "desconto_nome": "Material" })).await;
        let liga = json!({ "versao": solto["versao"], "lancamento_id": l["id"] });
        let solto = p.certo(Gerencia, "PATCH", &rota("/producao/{}", &solto), liga).await;
        assert_eq!((&nasce["situacao"], &nasce["desconto"]), (&json!(situacao), &json!(3000)));
        assert_eq!((&solto["situacao"], &solto["desconto"]), (&json!(situacao), &json!(3000)));
        assert_eq!(solto["desconto_nome"], "Material");
        // Tirou a ligação: fica só o desconto que era dele.
        let tira = json!({ "versao": solto["versao"], "lancamento_id": null });
        let solto = p.certo(Gerencia, "PATCH", &rota("/producao/{}", &solto), tira).await;
        assert_eq!((&solto["situacao"], &solto["desconto"]), (&json!("aguarda"), &json!(1000)));
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_ninguem_cobrou_pergunta_uma_vez_so(dono: PgPool) {
    let b = monta(dono).await;
    let p = &b.p;
    b.ficha(Some("Plano Nevoeiro")).await;
    for h in [0, 60] {
        let v = b.marca(h).await;
        b.passa(v, "finalizado").await;
    }
    let s = p.certo(Gerencia, "GET", "/convenios/caminho", Value::Null).await["soltas"][0].clone();
    assert_eq!(
        (&s["texto"], &s["convenio_id"], &s["n"], &s["tipo"]),
        (&json!("Plano Nevoeiro"), &Value::Null, &json!(2), &json!("Consulta"))
    );
    let corpo = json!({ "texto": s["texto"], "tipo_id": b.tipo, "convenio_id": p.cedro, "procedimento_id": p.consulta });
    p.barrados(&[Recepcao, Financeiro, Profissional, Enfermagem], "POST", "/convenios/cobrar", corpo.clone())
        .await;
    p.vizinho("POST", "/convenios/cobrar", corpo.clone()).await;
    p.b.vai_e_volta(Gerencia, "POST", "/convenios/cobrar", corpo.clone()).await;
    let r = p.certo(Gerencia, "POST", "/convenios/cobrar", corpo).await;
    assert_eq!(r["quantos"], 2);
    // Aprendeu: a próxima já nasce sozinha.
    let f = b.acaba().await;
    assert_eq!(f["convenio_id"], json!(p.cedro));
    // Tipo que convênio nenhum paga some da pergunta.
    p.sql("update producao set situacao = 'cancelado', explicacao = 'teste'").await;
    let nao = json!({ "tipo_id": b.tipo, "nao_cobra": true });
    p.vizinho("POST", "/convenios/cobrar", nao.clone()).await;
    // A frase deste campo é da agenda, dona do tipo de atendimento: aqui só se confere que volta.
    p.certo(Gerencia, "POST", "/convenios/cobrar", nao.clone()).await;
    let passo = p.b.passo(0).await;
    assert!(p.b.volta(0, Gerencia, passo, "desfazer").await.0.is_success());
    assert_eq!(p.conta("select count(*) from tipos_atendimento where fora_do_convenio").await, 0);
    p.certo(Gerencia, "POST", "/convenios/cobrar", nao).await;
    assert_eq!(p.certo(Gerencia, "GET", "/convenios/caminho", Value::Null).await["soltas"], json!([]));
    assert_eq!(b.acaba().await, Value::Null);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_ficha_manda_nos_prazos_no_que_pede_e_no_preco(dono: PgPool) {
    let b = monta(dono).await;
    let p = &b.p;
    b.ficha(Some("Cedro Saúde")).await;
    let ficha = json!({ "versao": 1, "tambem": ["Cedro Vida"], "contato": "(11) 4000-0000", "dia_entrega": 5, "enviar_em": 30, "contestar_em": 20,
        "responde_em": 15, "paga_em": 40, "cai_no_util": false, "contrato_em": "2020-02-10", "observacao": "Fala com a Berta" });
    let servico = json!({ "itens": [{ "procedimento_id": p.consulta, "pede_senha": true, "papel": "Relatório", "codigo": "C-1" }] });
    let preco =
        json!({ "de": p.hoje.to_string(), "itens": [{ "procedimento_id": p.consulta, "preco": 18_000 }] });
    for (m, r, c) in [("PUT", "/ficha", &ficha), ("PUT", "/servicos", &servico), ("POST", "/precos", &preco)]
    {
        p.barrados(&[Recepcao, Financeiro, Profissional, Enfermagem], m, &b.r(r), c.clone()).await;
        p.vizinho(m, &b.r(r), c.clone()).await;
        p.b.vai_e_volta(Gerencia, m, &b.r(r), c.clone()).await;
    }
    p.barrados(&[Recepcao, Profissional, Enfermagem], "GET", &b.r(""), Value::Null).await;
    p.vizinho("GET", &b.r(""), Value::Null).await;
    // Feito antes do preço novo, ainda sem entregar: acerta. O que alguém corrigiu à mão fica.
    let v = b.marca(0).await;
    b.passa(v, "finalizado").await;
    let mao = b.marca(60).await;
    b.passa(mao, "finalizado").await;
    let id = b.da_visita(mao).await;
    p.certo(
        Gerencia,
        "PATCH",
        &rota("/producao/{}", &id),
        json!({ "versao": id["versao"], "valor": 25_000 }),
    )
    .await;
    b.combina(ficha.clone()).await;
    p.certo(Gerencia, "PUT", &b.r("/servicos"), servico).await;
    let dobrado = json!({ "itens": [{ "procedimento_id": p.consulta, "pede_senha": true }, { "procedimento_id": p.consulta, "pede_senha": false }] });
    let caro = json!({ "de": p.hoje.to_string(), "itens": [{ "procedimento_id": p.consulta, "preco": 1 }, { "procedimento_id": p.consulta, "preco": 2 }] });
    for (m, r, c) in [("PUT", "/servicos", dobrado), ("POST", "/precos", caro)] {
        let v = p.b.pede(0, Gerencia, m, &b.r(r), Some(c)).await.1;
        assert_eq!(v["erro"]["codigo"], "servico_repetido", "{v}");
    }
    let r = p.certo(Gerencia, "POST", &b.r("/precos"), preco).await;
    assert_eq!(r["mudaram"], 1);
    assert_eq!(
        (b.da_visita(v).await["valor"].clone(), b.da_visita(mao).await["valor"].clone()),
        (json!(18_000), json!(25_000))
    );
    // Preço que começa depois não vale hoje. Vazio volta para a tabela.
    let depois = dias(p.hoje, 10);
    let r = p
        .certo(
            Gerencia,
            "POST",
            &b.r("/precos"),
            json!({ "de": depois, "itens": [{ "procedimento_id": p.consulta, "preco": null }] }),
        )
        .await;
    let s = &r["servicos"].as_array().unwrap().iter().find(|s| s["nome"] == "Consulta").unwrap().clone();
    assert_eq!(
        (&s["preco"], &s["tabela"], &s["depois_em"], &s["pede_senha"]),
        (&json!(18_000), &json!(40_000), &json!(depois), &json!(true))
    );
    assert_eq!(r["aniversario"].as_str().unwrap()[4..], *"-02-10");
    assert_eq!(b.cedro().await["feito"]["sem_senha"], 2);
    let l = p
        .certo(
            Gerencia,
            "GET",
            &format!("/convenios/linhas?convenio_id={}&parada=feito", p.cedro),
            Value::Null,
        )
        .await["itens"][0]
        .clone();
    assert_eq!(
        (&l["envia_ate"], &l["sem_senha"], &l["papel"], &l["codigo"]),
        (&json!(dias(p.hoje, 30)), &json!(true), &json!("Relatório"), &json!("C-1"))
    );
    let velha = com(ficha, json!({ "versao": 1 }));
    assert_eq!(p.erro(Gerencia, "PUT", &b.r("/ficha"), velha).await, e(409, "versao_antiga"));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_prazo_nao_conta_o_primeiro_dia_e_passa_o_feriado(dono: PgPool) {
    let p = palco(dono).await;
    let c = p.b.casas[0].id;
    // Sexta, 25/12/2026, é feriado nesta clínica.
    sqlx::query("insert into feriados (clinica_id, dia, nome) values ($1, '2026-12-25', 'Natal')")
        .bind(c)
        .execute(&p.b.dono)
        .await
        .unwrap();
    for (de, n, uteis, passa, certo) in [
        ("2026-12-21", 2, false, true, "2026-12-23"),
        // Quatro dias dá no feriado, e depois dele vem o fim de semana.
        ("2026-12-21", 4, false, true, "2026-12-28"),
        ("2026-12-21", 4, false, false, "2026-12-25"),
        ("2026-12-21", 4, true, true, "2026-12-28"),
        ("2026-12-26", 1, true, true, "2026-12-28"),
    ] {
        let d: String = sqlx::query_scalar("select prazo_de($1, $2::date, $3, $4, $5)::text")
            .bind(c)
            .bind(de)
            .bind(n)
            .bind(uteis)
            .bind(passa)
            .fetch_one(&p.b.dono)
            .await
            .unwrap();
        assert_eq!(d, certo, "{de} mais {n}, úteis {uteis}, passa {passa}");
    }
}

/// O prazo é feito uma vez por dia de atendimento: cada linha leva o do dia dela, e só a que ainda não foi enviada.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cada_linha_leva_o_prazo_do_seu_dia(dono: PgPool) {
    let b = monta(dono).await;
    let p = &b.p;
    b.ficha(Some("Cedro Saúde")).await;
    b.combina(json!({ "enviar_em": 10, "paga_em": 30, "cai_no_util": false })).await;
    let mut ids = vec![];
    for h in [0, 60, 120, 180] {
        let v = b.marca(h).await;
        b.passa(v, "finalizado").await;
        ids.push(b.da_visita(v).await["id"].clone());
    }
    for (id, antes) in ids.iter().zip([0, 3, 3, 40]) {
        sqlx::query("update producao set dia = $2 where id = $1::uuid")
            .bind(id.as_str().unwrap())
            .bind(p.hoje - Duration::days(antes))
            .execute(&p.b.dono)
            .await
            .unwrap();
    }
    let linhas = async |parada: &str| {
        let r = format!("/convenios/linhas?convenio_id={}&parada={parada}", p.cedro);
        let v = p.certo(Financeiro, "GET", &r, Value::Null).await;
        let v: Vec<_> = v["itens"].as_array().unwrap().iter().map(|l| l["envia_ate"].clone()).collect();
        v
    };
    let prazos = [-40, -3, -3, 0].map(|n| json!(dias(p.hoje, n + 10)));
    assert_eq!(linhas("feito").await, prazos, "o mais apertado vem antes");
    p.certo(Financeiro, "POST", &b.r("/enviar"), json!({ "producao": [ids[3]] })).await;
    assert_eq!((linhas("feito").await, linhas("enviado").await), (prazos[1..].to_vec(), vec![Value::Null]));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_sessao_desce_sozinha_e_volta(dono: PgPool) {
    let b = monta(dono).await;
    let p = &b.p;
    b.ficha(Some("Cedro Saúde")).await;
    p.certo(
        Gerencia,
        "PUT",
        &b.r("/servicos"),
        json!({ "itens": [{ "procedimento_id": p.consulta, "pede_senha": true }] }),
    )
    .await;
    let q = format!("/convenios/aviso?paciente_id={}&tipo_id={}&dia={}", p.paciente(), b.tipo, p.hoje);
    let a = p.certo(Recepcao, "GET", &q, Value::Null).await;
    assert_eq!(
        (&a["convenio"], &a["falta"]),
        (&json!("Cedro Saúde"), &json!(["carteirinha", "senha"])),
        "{a}"
    );
    assert!(!a.to_string().contains("40000"), "aviso não leva dinheiro");
    // A que vence antes é usada primeiro, e a de outro serviço fica como está.
    let pede = |descricao: &str, sessoes: i32, vence: i64| {
        json!({ "id": novo_id(), "paciente_id": p.paciente(), "convenio_id": p.cedro, "descricao": descricao,
        "sessoes": sessoes, "vence_em": dias(p.hoje, vence) })
    };
    let mut ids = vec![];
    for (d, n, v) in [("Consulta de retorno", 3, 40), ("Consulta, 1 sessão", 1, 5), ("Fisioterapia", 10, 1)]
    {
        let x = p.certo(Recepcao, "POST", "/autorizacoes", pede(d, n, v)).await;
        let r = rota("/autorizacoes/{}", &x);
        p.certo(
            Recepcao,
            "PATCH",
            &r,
            json!({ "versao": 1, "situacao": "autorizada", "senha": format!("S{n}") }),
        )
        .await;
        ids.push(x["id"].clone());
    }
    let a = p.certo(Recepcao, "GET", &q, Value::Null).await;
    assert_eq!(
        (&a["autorizacao"]["id"], &a["autorizacao"]["restam"], &a["senha"]),
        (&ids[1], &json!(1), &json!("S1"))
    );
    assert_eq!(a["falta"], json!(["carteirinha"]));
    let v = b.marca(0).await;
    b.passa(v, "finalizado").await;
    assert_eq!(
        (b.da_visita(v).await["senha"].clone(), b.da_visita(v).await["autorizacao_id"].clone()),
        (json!("S1"), ids[1].clone())
    );
    let usadas =
        "select sum(usadas)::bigint * 10 + count(*) filter (where situacao = 'usada') from autorizacoes";
    assert_eq!(p.conta(usadas).await, 11);
    b.passa(v, "atendimento").await;
    assert_eq!(p.conta(usadas).await, 0);
    b.passa(v, "finalizado").await;
    let outra = b.marca(60).await;
    b.passa(outra, "finalizado").await;
    assert_eq!(b.da_visita(outra).await["senha"], "S3");
    // Cancelar a linha à mão também devolve a sessão.
    let l = b.da_visita(outra).await;
    p.certo(
        Gerencia,
        "PATCH",
        &rota("/producao/{}", &l),
        json!({ "versao": l["versao"], "situacao": "cancelado", "explicacao": "Não aconteceu" }),
    )
    .await;
    assert_eq!(p.conta(usadas).await, 11);
    // Particular não ouve nada de convênio.
    b.ficha(None).await;
    assert_eq!(p.certo(Recepcao, "GET", &q, Value::Null).await, Value::Null);
    p.vizinho("GET", &q, Value::Null).await;
    assert_eq!(p.erro(Recepcao, "GET", "/convenios/aviso", Value::Null).await.0, 422);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn envia_recebe_e_nega_em_lote(dono: PgPool) {
    let b = monta(dono).await;
    let p = &b.p;
    b.ficha(Some("Cedro Saúde")).await;
    b.combina(json!({ "paga_em": 10, "contestar_em": 5, "cai_no_util": false })).await;
    let mut ids = vec![];
    for h in [0, 60, 120] {
        let v = b.marca(h).await;
        b.passa(v, "finalizado").await;
        ids.push(b.da_visita(v).await["id"].clone());
    }
    let envia = json!({ "producao": ids, "protocolo": "P-77" });
    let paga = json!({ "linhas": [{ "id": ids[0], "pago": 40_000 }, { "id": ids[1], "pago": 30_000 }] });
    let nega = json!({ "producao": [ids[2]], "motivo": "falta_senha" });
    for (r, c) in [("/enviar", &envia), ("/receber", &paga), ("/negar", &nega)] {
        p.barrados(&[Recepcao, Profissional, Enfermagem], "POST", &b.r(r), c.clone()).await;
        p.vizinho("POST", &b.r(r), c.clone()).await;
    }
    for r in [
        "/convenios/caminho".into(),
        format!("/convenios/linhas?convenio_id={}&parada=feito", p.cedro),
        "/glosas".into(),
    ] {
        p.barrados(&[Recepcao, Profissional, Enfermagem], "GET", &r, Value::Null).await;
    }
    p.vizinho("GET", &format!("/convenios/linhas?convenio_id={}&parada=feito", p.cedro), Value::Null).await;

    p.b.vai_e_volta(Financeiro, "POST", &b.r("/enviar"), envia.clone()).await;
    let r = p.certo(Financeiro, "POST", &b.r("/enviar"), envia.clone()).await;
    assert_eq!((&r["quantos"], &r["paga_ate"]), (&json!(3), &json!(dias(p.hoje, 10))));
    assert_eq!(p.erro(Financeiro, "POST", &b.r("/enviar"), envia).await, e(409, "lista_mudou"));
    let c = b.cedro().await;
    assert_eq!(
        (&c["feito"]["n"], &c["enviado"]["n"], &c["enviado"]["valor"]),
        (&json!(0), &json!(3), &json!(120_000))
    );

    p.b.vai_e_volta(Gerencia, "POST", &b.r("/receber"), paga.clone()).await;
    let r = p.certo(Financeiro, "POST", &b.r("/receber"), com(paga, json!({ "id": novo_id() }))).await;
    assert_eq!((&r["valor"], &r["a_menos"]), (&json!(70_000), &json!(1)));
    assert_eq!(
        p.conta("select valor from lancamentos where situacao = 'confirmado' and forma = 'convenio'").await,
        70_000
    );
    p.b.vai_e_volta(Gerencia, "POST", &b.r("/negar"), nega.clone()).await;
    let r = p.certo(Financeiro, "POST", &b.r("/negar"), nega).await;
    assert_eq!(r["contesta_ate"], json!(dias(p.hoje, 5)));
    let c = b.cedro().await;
    assert_eq!(
        (&c["enviado"]["n"], &c["pago"]["valor"], &c["negado"]["valor"], &c["negado"]["perto"]),
        (&json!(0), &json!(70_000), &json!(50_000), &json!(2))
    );
    let g = p.certo(Financeiro, "GET", "/glosas", Value::Null).await;
    // Mesmo prazo: o valor maior vem antes.
    assert_eq!(
        (&g["itens"][0]["valor"], &g["itens"][1]["motivo"], &g["itens"][0]["faltam"]),
        (&json!(40_000), &json!("pagou_menos"), &json!(5))
    );
    // Cancelou o pagamento no caixa: a diferença sai da fila e as duas voltam a esperar.
    let l: Uuid = sqlx::query_scalar("select id from lancamentos where situacao = 'confirmado'")
        .fetch_one(&p.b.dono)
        .await
        .unwrap();
    let v = p.conta("select versao::bigint from lancamentos where situacao = 'confirmado'").await;
    p.certo(
        Financeiro,
        "POST",
        &format!("/caixa/{l}/cancelar"),
        json!({ "versao": v, "motivo": "Era de outro lote", "pin": apoio::PIN }),
    )
    .await;
    let c = b.cedro().await;
    assert_eq!(
        (&c["enviado"]["n"], &c["enviado"]["valor"], &c["negado"]["n"]),
        (&json!(2), &json!(80_000), &json!(1))
    );
    let amanha = dias(p.hoje, 1);
    assert_eq!(
        p.erro(
            Financeiro,
            "POST",
            &b.r("/negar"),
            json!({ "producao": [ids[0]], "motivo": "dados", "soube_em": amanha })
        )
        .await,
        e(422, "dia_no_futuro")
    );
    assert_eq!(
        p.erro(Financeiro, "POST", &b.r("/negar"), json!({ "producao": [ids[0]], "motivo": "pagou_menos" }))
            .await,
        e(422, "motivo_invalido")
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_recusa_se_contesta_volta_ou_vira_perda(dono: PgPool) {
    let b = monta(dono).await;
    let p = &b.p;
    b.ficha(Some("Cedro Saúde")).await;
    b.combina(json!({ "responde_em": 7, "cai_no_util": false })).await;
    let id = b.acaba().await["id"].clone();
    p.certo(
        Gerencia,
        "POST",
        &b.r("/negar"),
        json!({ "producao": [id], "motivo": "outro", "texto": "Disseram que faltou relatório" }),
    )
    .await;
    let g = b.uma_glosa().await;
    let r = rota("/glosas/{}", &g);
    assert_eq!(
        (&g["contesta_ate"], &g["vezes"]),
        (&Value::Null, &json!(1)),
        "sem prazo na ficha, não se inventa um"
    );
    let passo = |acao: &str, v: i64, mais: Value| com(json!({ "versao": v, "acao": acao }), mais);
    p.barrados(&[Recepcao, Profissional, Enfermagem], "PATCH", &r, passo("perder", 1, json!({}))).await;
    p.vizinho("PATCH", &r, passo("perder", 1, json!({}))).await;
    assert_eq!(p.erro(Gerencia, "PATCH", &r, passo("perder", 9, json!({}))).await, e(409, "versao_antiga"));

    p.b.vai_e_volta(
        Gerencia,
        "PATCH",
        &r,
        passo("corrigir", 1, json!({ "motivo": "papel", "contesta_ate": dias(p.hoje, 9) })),
    )
    .await;
    let v = b.uma_glosa().await["versao"].as_i64().unwrap();
    p.b.vai_e_volta(
        Gerencia,
        "PATCH",
        &r,
        passo("recorrer", v, json!({ "recurso": "O relatório seguiu junto." })),
    )
    .await;
    let v = b.uma_glosa().await["versao"].as_i64().unwrap();
    let g = p
        .certo(Gerencia, "PATCH", &r, passo("recorrer", v, json!({ "recurso": "O relatório seguiu junto." })))
        .await;
    assert_eq!(
        (&g["situacao"], &g["responde_ate"], &g["faltam"]),
        (&json!("recorrida"), &json!(dias(p.hoje, 7)), &json!(7))
    );
    let (st, t) = p.b.papel(0, Gerencia, &format!("{r}/papel")).await;
    assert!(
        st.is_success() && t.contains("Cedro Saúde") && t.contains("O relatório seguiu junto."),
        "{st} {t}"
    );
    p.b.papel_do_vizinho(&format!("{r}/papel")).await;
    p.barrados(&[Recepcao, Profissional], "GET", &format!("{r}/papel"), Value::Null).await;

    let v = g["versao"].as_i64().unwrap();
    p.b.vai_e_volta(Gerencia, "PATCH", &r, passo("perder", v, json!({}))).await;
    let v = b.uma_glosa().await["versao"].as_i64().unwrap();
    let g = p.certo(Gerencia, "PATCH", &r, passo("perder", v, json!({}))).await;
    p.b.vai_e_volta(Gerencia, "PATCH", &r, passo("reabrir", g["versao"].as_i64().unwrap(), json!({}))).await;
    let v = b.uma_glosa().await["versao"].as_i64().unwrap();
    p.certo(Gerencia, "PATCH", &r, passo("reabrir", v, json!({}))).await;

    // Voltou uma parte: entra no caixa, e o resto deixa de ser cobrado.
    let v = b.uma_glosa().await["versao"].as_i64().unwrap();
    p.b.vai_e_volta(Gerencia, "PATCH", &r, passo("recuperar", v, json!({ "valor": 30_000 }))).await;
    let v = b.uma_glosa().await["versao"].as_i64().unwrap();
    let g = p.certo(Gerencia, "PATCH", &r, passo("recuperar", v, json!({ "valor": 30_000 }))).await;
    assert_eq!((&g["situacao"], &g["recuperado"]), (&json!("recuperada"), &json!(30_000)));
    assert_eq!(p.conta("select count(*) from glosas").await, 1, "o resto não vira outra recusa");
    assert_eq!(p.conta("select valor - abatido from producao where situacao = 'recebido'").await, 30_000);
    // O pagamento era engano: a linha volta a ser recusa, contestada como estava.
    let l: Uuid = sqlx::query_scalar("select lancamento_id from producao where situacao = 'recebido'")
        .fetch_one(&p.b.dono)
        .await
        .unwrap();
    let v: i32 = sqlx::query_scalar("select versao from lancamentos where id = $1")
        .bind(l)
        .fetch_one(&p.b.dono)
        .await
        .unwrap();
    p.certo(
        Financeiro,
        "POST",
        &format!("/caixa/{l}/cancelar"),
        json!({ "versao": v, "motivo": "Depósito de outro", "pin": apoio::PIN }),
    )
    .await;
    assert_eq!(b.uma_glosa().await["situacao"], "recorrida");
    assert_eq!(
        p.conta("select count(*) from producao where situacao = 'glosa' and abatido = 0 and desconto = 0")
            .await,
        1
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_que_veio_curto_e_voltou_chega_a_quem_atendeu(dono: PgPool) {
    let b = monta(dono).await;
    let p = &b.p;
    b.ficha(Some("Cedro Saúde")).await;
    p.regra(json!({ "valor": 5000 })).await;
    let id = b.acaba().await["id"].clone();
    p.certo(Gerencia, "POST", &b.r("/receber"), json!({ "linhas": [{ "id": id, "pago": 30_000 }] })).await;
    let g = b.uma_glosa().await;
    let r = rota("/glosas/{}", &g);
    let volta = |v: &Value| json!({ "versao": v["versao"], "acao": "recuperar", "valor": 10_000 });
    // Mês aberto: a linha volta a valer o que era.
    p.b.vai_e_volta(Gerencia, "PATCH", &r, volta(&g)).await;
    assert_eq!(p.repasses(&p.mes()).await["total"], 15_000);
    // Mês fechado: a conta dele não muda, e a metade do que voltou entra no próximo.
    let (st, v) = p.fecha(&p.mes(), &json!(15_000)).await;
    assert!(st.is_success(), "{v}");
    let g = b.uma_glosa().await;
    p.b.vai_e_volta(Gerencia, "PATCH", &r, volta(&g)).await;
    let g = b.uma_glosa().await;
    p.certo(Gerencia, "PATCH", &r, volta(&g)).await;
    assert_eq!(p.repasses(&p.outro_mes()).await["total"], 5_000);
    // Cancelar esse dinheiro no caixa tira o ajuste e põe a recusa de volta.
    let l: Uuid = sqlx::query_scalar("select lancamento_id from glosas").fetch_one(&p.b.dono).await.unwrap();
    p.certo(
        Financeiro,
        "POST",
        &format!("/caixa/{l}/cancelar"),
        json!({ "versao": 1, "motivo": "Não era daqui", "pin": apoio::PIN }),
    )
    .await;
    assert_eq!(p.repasses(&p.outro_mes()).await["total"], 0);
    assert_eq!(b.uma_glosa().await["situacao"], "aberta");
}

/// O que volta de uma recusa também vem com imposto retido: a recusa fecha inteira, no caixa cai o líquido, e a parte de quem
/// atendeu é sobre o que o convênio reconheceu.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn recusa_recuperada_com_imposto_retido(dono: PgPool) {
    let b = monta(dono).await;
    let p = &b.p;
    b.ficha(Some("Cedro Saúde")).await;
    p.regra(json!({ "valor": 5000 })).await;
    let id = b.acaba().await["id"].clone();
    p.certo(Gerencia, "POST", &b.r("/receber"), json!({ "linhas": [{ "id": id, "pago": 30_000 }] })).await;
    assert!(p.fecha(&p.mes(), &json!(15_000)).await.0.is_success());
    let g = b.uma_glosa().await;
    let r = rota("/glosas/{}", &g);
    let volta = |g: &Value, retido: i64| json!({ "versao": g["versao"], "acao": "recuperar", "valor": 10_000, "retidos": [{ "nome": "IRRF", "valor": retido }] });
    assert_eq!(p.erro(Gerencia, "PATCH", &r, volta(&g, 0)).await, e(422, "retido_invalido"));
    assert_eq!(p.erro(Gerencia, "PATCH", &r, volta(&g, 10_000)).await, e(422, "retido_maior"));
    p.b.vai_e_volta(Gerencia, "PATCH", &r, volta(&g, 615)).await;
    let g = p.certo(Gerencia, "PATCH", &r, volta(&b.uma_glosa().await, 615)).await;
    assert_eq!((&g["situacao"], &g["recuperado"]), (&json!("recuperada"), &json!(10_000)), "{g}");
    assert_eq!(
        p.conta("select sum(case tipo when 'entrada' then valor else -valor end)::bigint from lancamentos where situacao = 'confirmado'").await,
        39_385,
        "no banco cai o líquido"
    );
    assert_eq!(
        p.conta("select sum(valor)::bigint from lancamentos where situacao = 'confirmado' and tipo = 'saida' and categoria = 'impostos'")
            .await,
        615
    );
    assert_eq!(p.repasses(&p.outro_mes()).await["total"], 5_000);
}

/// Recebimento do convênio cancelado depois do repasse: as guias voltam para a lista, recebem de novo, e a parte de quem
/// atendeu também. Reabrir o mês não muda a conta.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn guia_paga_repassada_e_cancelada_volta_para_a_lista(dono: PgPool) {
    let b = monta(dono).await;
    let p = &b.p;
    b.ficha(Some("Cedro Saúde")).await;
    p.regra(json!({ "valor": 5000 })).await;
    let id = b.acaba().await["id"].clone();
    let recebe = json!({ "linhas": [{ "id": id, "pago": 40_000 }] });
    let pago = p.certo(Gerencia, "POST", &b.r("/receber"), recebe.clone()).await;
    assert!(p.fecha(&p.mes(), &json!(20_000)).await.0.is_success());
    let versao = p.conta("select versao::bigint from lancamentos where situacao = 'confirmado'").await;
    let corpo = json!({ "versao": versao, "motivo": "Depósito de outro", "pin": apoio::PIN });
    p.certo(Financeiro, "POST", &rota("/caixa/{}/cancelar", &pago), corpo).await;
    assert_eq!(
        (&b.cedro().await["feito"]["n"], &p.repasses(&p.outro_mes()).await["total"]),
        (&json!(1), &json!(-20_000))
    );
    p.certo(Gerencia, "POST", &b.r("/receber"), recebe).await;
    assert_eq!(
        p.repasses(&p.outro_mes()).await["total"],
        0,
        "voltou e entrou de novo: a soma é uma parte só"
    );
    let reabre = json!({ "mes": p.mes(), "pin": apoio::PIN, "motivo": "Faltou um atendimento" });
    p.certo(Financeiro, "POST", "/repasses/reabrir", reabre).await;
    let soma = p.repasses(&p.mes()).await["total"].as_i64().unwrap()
        + p.repasses(&p.outro_mes()).await["total"].as_i64().unwrap();
    assert_eq!(soma, 20_000);
}

/// O convênio pagou o resto depois de o mês da pessoa fechar. O repasse fechado não muda, mas o convênio pagou tudo, e a tela
/// dele diz isso. A parte de quem atendeu arredonda, não corta.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_que_voltou_depois_do_repasse_conta_no_convenio(dono: PgPool) {
    let b = monta(dono).await;
    let p = &b.p;
    b.ficha(Some("Cedro Saúde")).await;
    p.sql("update tipos_atendimento set preco = 12050").await;
    p.sql("update procedimentos set preco = 12050 where nome = 'Consulta'").await;
    p.regra(json!({ "valor": 4550 })).await;
    let id = b.acaba().await["id"].clone();
    p.certo(Gerencia, "POST", &b.r("/receber"), json!({ "linhas": [{ "id": id, "pago": 10_000 }] })).await;
    let (st, v) = p.fecha(&p.mes(), &json!(4_550)).await;
    assert!(st.is_success(), "{v}");
    let recebido = async || {
        let x = p.certo(Gerencia, "GET", &b.r("/extrato"), Value::Null).await["itens"][0].clone();
        let lista = p.certo(Gerencia, "GET", "/convenios/caminho", Value::Null).await;
        (x["recebido"].clone(), x["negado"].clone(), lista["convenios"][0]["pago"]["valor"].clone())
    };
    assert_eq!(recebido().await, (json!(10_000), json!(2_050), json!(10_000)));
    let g = b.uma_glosa().await;
    let volta = json!({ "versao": g["versao"], "acao": "recuperar", "valor": 2_050 });
    p.certo(Gerencia, "PATCH", &rota("/glosas/{}", &g), volta).await;
    assert_eq!(recebido().await, (json!(12_050), json!(0), json!(12_050)));
    // 20,50 a 45,5% são 9,3275.
    assert_eq!(p.repasses(&p.outro_mes()).await["total"], 933);
}

/// Dois aparelhos dizem ao mesmo tempo que o resto chegou. Os dois leram a recusa aberta, e o dinheiro é um só.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn dois_aparelhos_recebem_o_resto_uma_vez_so(dono: PgPool) {
    let b = monta(dono).await;
    let p = &b.p;
    b.ficha(Some("Cedro Saúde")).await;
    let id = b.acaba().await["id"].clone();
    p.certo(Gerencia, "POST", &b.r("/receber"), json!({ "linhas": [{ "id": id, "pago": 30_000 }] })).await;
    let g = b.uma_glosa().await;
    let r = rota("/glosas/{}", &g);
    let volta = json!({ "versao": g["versao"], "acao": "recuperar", "valor": 10_000 });
    // A fila do repasse segura os dois no mesmo ponto: já leram, e ainda não gravaram.
    let mut fila = p.b.dono.begin().await.unwrap();
    sqlx::query("select fila_do_repasse($1)").bind(p.b.casas[0].id).execute(&mut *fila).await.unwrap();
    let solta = async {
        for _ in 0..200 {
            let esperam: i64 = sqlx::query_scalar(
                "select count(*) from pg_stat_activity where datname = current_database() and wait_event_type = 'Lock'",
            )
            .fetch_one(&p.b.dono)
            .await
            .unwrap();
            if esperam == 2 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
        fila.commit().await.unwrap();
    };
    let pede = || p.b.pede(0, Gerencia, "PATCH", &r, Some(volta.clone()));
    let (um, dois, ()) = tokio::join!(pede(), pede(), solta);
    let mut deram = [um.0.as_u16(), dois.0.as_u16()];
    deram.sort_unstable();
    assert_eq!(deram, [200, 409], "{} {}", um.1, dois.1);
    assert_eq!(
        p.conta("select count(*) from lancamentos where descricao like '%diferença recebida'").await,
        1
    );
    assert_eq!(b.uma_glosa().await["recuperado"], 10_000);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_sessao_do_pacote_nao_vira_outra_conta(dono: PgPool) {
    let b = monta(dono).await;
    let p = &b.p;
    let gasto = "select count(*) from pacote_usos where vale";
    p.sql("insert into pacotes (clinica_id, id, paciente_id, nome, total, preco, vendido_em, criado_por) select a.clinica_id, gen_random_uuid(), a.id, 'Duas sessões', 2, 60000, current_date - 9, (select id from usuarios u where u.clinica_id = a.clinica_id limit 1) from pacientes a").await;
    b.ficha(None).await;
    // Já pagou o pacote: gasta a sessão e ninguém fica devendo de novo.
    let v = b.acaba().await;
    assert_eq!(
        (&v["valor"], &v["situacao"]),
        (&json!(30_000), &json!("aguarda")),
        "quem atendeu tem a parte dela: {v}"
    );
    assert_eq!(p.conta(gasto).await, 1);
    // Convênio na ficha, mas a pessoa comprou o pacote: vale o pacote, e a tela não pergunta por esta visita.
    b.ficha(Some("Convênio Cedro")).await;
    let v = b.marca(60).await;
    b.passa(v, "finalizado").await;
    assert_eq!((b.da_visita(v).await["convenio_id"].clone(), p.conta(gasto).await), (Value::Null, 2));
    assert_eq!(
        p.conta("select count(*) from producao where pacote_uso_id is null").await,
        0,
        "nada a cobrar"
    );
    let t = p.certo(Gerencia, "GET", "/convenios/caminho", Value::Null).await;
    assert!(!t.to_string().contains(&b.tipo.to_string()), "{t}");
    // Reabriu: a sessão volta. Marcada no convênio, é ele quem paga, e o pacote não anda.
    b.passa(v, "atendimento").await;
    assert_eq!(p.conta(gasto).await, 1);
    sqlx::query("update compromissos set convenio_id = $2 where id = $1")
        .bind(v)
        .bind(p.cedro)
        .execute(&p.b.dono)
        .await
        .unwrap();
    b.passa(v, "finalizado").await;
    assert_eq!(b.da_visita(v).await["convenio_id"], json!(p.cedro));
    assert_eq!(p.conta(gasto).await, 1);
    // Acabou o pacote: a próxima, particular, volta a ser cobrada.
    b.ficha(None).await;
    for h in [120, 180] {
        let v = b.marca(h).await;
        b.passa(v, "finalizado").await;
        assert_eq!(b.da_visita(v).await["pacote_uso_id"].is_null(), h == 180);
    }
}

/// O que já foi entregue ao convênio é dinheiro que vem: entra na linha dos 90 dias no dia do contrato, e deixa de
/// contar quando o convênio paga. O que passou do dia vira cobrança, com o nome dele.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn guia_entregue_entra_na_previsao_no_dia_em_que_o_convenio_paga(dono: PgPool) {
    let b = monta(dono).await;
    let p = &b.p;
    b.ficha(Some("Cedro Saúde")).await;
    b.combina(json!({ "paga_em": 30, "cai_no_util": false })).await;
    let frente = async || p.certo(Gerencia, "GET", "/caixa/frente", Value::Null).await;
    let um = b.acaba().await["id"].clone();
    // Feito e ainda não enviado não tem dia para entrar.
    assert_eq!(frente().await["itens"], json!([]));
    p.certo(Gerencia, "POST", &b.r("/enviar"), json!({ "producao": [um] })).await;
    let v = frente().await;
    let i = &v["itens"][0];
    assert_eq!((&i["valor"], &i["dia"]), (&json!(40_000), &json!(dias(p.hoje, 30))), "{v}");
    assert_eq!((&i["nome"], &i["categoria"]), (&json!("Cedro Saúde, 1 atendimento"), &json!("atendimentos")));
    // Passou do dia e não pagou: sai da linha e vira o que se pode ir buscar.
    p.sql("update convenio_entregas set paga_ate = enviada_em - 1").await;
    let v = frente().await;
    assert_eq!((&v["itens"], &v["devem"]["soma"]), (&json!([]), &json!(40_000)), "{v}");
    assert_eq!(v["devem"]["quem"][0]["nome"], "Cedro Saúde");
    // Pagou: sai dos dois lados.
    p.certo(Gerencia, "POST", &b.r("/receber"), json!({ "linhas": [{ "id": um, "pago": 40_000 }] })).await;
    let v = frente().await;
    assert_eq!((&v["itens"], &v["devem"]["soma"]), (&json!([]), &json!(0)), "{v}");
}

/// O caso do Igor Matos: Procedimento de R$ 600, recebido no crédito e atendido, numa clínica que pôs preço no tipo que já
/// vinha pronto. Quem atendeu ficava com zero, e nada dizia por quê.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn atendimento_pago_entra_na_conta_sem_servico_na_tabela(dono: PgPool) {
    let b = monta(dono).await;
    let p = &b.p;
    p.regra(json!({ "valor": 6000 })).await;
    b.ficha(None).await;
    b.tipo_pronto("Procedimento", Some(60_000)).await;
    let v = b.marca(0).await;
    let paga = |valor: i64| json!({ "valor": valor, "forma": "credito" });
    p.certo(Recepcao, "POST", &format!("/balcao/{v}"), paga(60_000)).await;
    b.passa(v, "finalizado").await;
    let f = b.da_visita(v).await;
    assert_eq!((&f["valor"], &f["situacao"]), (&json!(60_000), &json!("recebido")), "{f}");
    let r = p.repasses(&p.mes()).await;
    assert_eq!((&r["itens"][0]["produzido"], &r["total"]), (&json!(60_000), &json!(36_000)), "{r}");
    assert_eq!((&r["fora_da_conta"]["n"], &r["fora_da_conta"]["itens"]), (&json!(0), &json!([])));
    // O serviço nasceu do tipo, com o preço dele, e a segunda visita usa o mesmo.
    let feitos = "select count(*) from procedimentos where nome = 'Procedimento' and preco = 60000 and ativo";
    assert_eq!(p.conta(feitos).await, 1);
    let v = b.marca(60).await;
    b.passa(v, "finalizado").await;
    assert_eq!(b.da_visita(v).await["procedimento_id"], f["procedimento_id"]);
    assert_eq!(p.conta(feitos).await, 1);

    // Ninguém disse o preço, e a pessoa pagou: vale o que ela pagou, e a tabela não ganha um preço inventado.
    b.tipo_pronto("Avaliação", None).await;
    let v = b.marca(120).await;
    p.certo(Recepcao, "POST", &format!("/balcao/{v}"), paga(25_000)).await;
    b.passa(v, "finalizado").await;
    let f = b.da_visita(v).await;
    assert_eq!((&f["valor"], &f["situacao"]), (&json!(25_000), &json!("recebido")), "{f}");
    assert_eq!(
        p.conta("select count(*) from procedimentos where nome = 'Avaliação' and preco = 0 and not ativo")
            .await,
        1
    );
    // Sem preço e sem cobrança continua não sendo dívida. Dito o preço, a visita aparece para entrar.
    b.tipo_pronto("Conversa", None).await;
    let v = b.marca(180).await;
    b.passa(v, "finalizado").await;
    assert_eq!((b.da_visita(v).await, b.fora().await["n"].clone()), (Value::Null, json!(0)));
    b.tipo_pronto("Conversa", Some(30_000)).await;
    let f = b.fora().await;
    assert_eq!((&f["n"], &f["soma"], &f["itens"][0]["id"]), (&json!(1), &json!(30_000), &json!(v)));
}

/// Sem serviço e sem preço na tabela, e com desconto na conta: vale o cheio que se cobrou, e o desconto chega junto.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn sem_servico_na_tabela_o_desconto_tambem_chega(dono: PgPool) {
    let b = monta(dono).await;
    let p = &b.p;
    b.ficha(None).await;
    b.tipo_pronto("Avaliação", None).await;
    let v = b.marca(0).await;
    let conta = json!({ "tipo": "entrada", "descricao": "Avaliação", "valor": 35_000, "vence_em": p.hoje.to_string(),
        "paciente_id": p.paciente(), "compromisso_id": v });
    let l = p.certo(Financeiro, "POST", "/caixa", conta).await["itens"][0].clone();
    let menos = json!({ "versao": 1, "valor": 5000, "motivo": "Cliente antigo", "pin": apoio::PIN });
    let l = p.certo(Financeiro, "POST", &rota("/caixa/{}/desconto", &l), menos).await;
    b.passa(v, "finalizado").await;
    p.confirma(&l, 0).await;
    let f = b.da_visita(v).await;
    assert_eq!(
        [&f["situacao"], &f["valor"], &f["desconto"], &f["abatido"]],
        [&json!("recebido"), &json!(35_000), &json!(5000), &json!(5000)],
        "{f}"
    );
}

/// A tela do balcão abriu antes de a consulta acabar e não diz qual atendimento paga: o preço da visita paga o atendimento
/// dela, e ninguém é cobrado de novo. Quem paga outra coisa, à parte, continua devendo a consulta.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn pagar_a_visita_que_acabou_paga_o_atendimento_dela(dono: PgPool) {
    let b = monta(dono).await;
    let p = &b.p;
    b.ficha(None).await;
    b.tipo_pronto("Procedimento", Some(60_000)).await;
    for (minutos, a_parte, situacao) in [(0, false, "recebido"), (60, true, "aguarda")] {
        let v = b.marca(minutos).await;
        b.passa(v, "finalizado").await;
        let paga = json!({ "valor": 60_000, "forma": "pix", "a_parte": a_parte });
        p.certo(Recepcao, "POST", &format!("/balcao/{v}"), paga).await;
        let f = b.da_visita(v).await;
        assert_eq!((&f["situacao"], f["lancamento_id"].is_null()), (&json!(situacao), a_parte), "{f}");
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn sessao_de_pacote_entra_na_conta_sem_servico_na_tabela(dono: PgPool) {
    let b = monta(dono).await;
    let p = &b.p;
    p.sql("insert into pacotes (clinica_id, id, paciente_id, nome, total, preco, vendido_em, criado_por) select a.clinica_id, gen_random_uuid(), a.id, 'Duas sessões', 2, 60000, current_date - 9, (select id from usuarios u where u.clinica_id = a.clinica_id limit 1) from pacientes a").await;
    b.ficha(None).await;
    b.tipo_pronto("Drenagem", None).await;
    let f = b.acaba().await;
    assert_eq!((&f["valor"], f["pacote_uso_id"].is_null()), (&json!(30_000), false), "{f}");
}

/// O que ficou para trás aparece com nome e valor, e entra com um toque.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_que_ficou_fora_da_conta_aparece_e_entra(dono: PgPool) {
    let b = monta(dono).await;
    let p = &b.p;
    let mes = p.mes();
    b.ficha(None).await;
    let (uma, outra) = (b.nasce(0, "finalizado").await, b.nasce(60, "finalizado").await);
    let f = b.fora().await;
    assert_eq!((&f["n"], &f["soma"], &f["convenio"]), (&json!(2), &json!(70_000), &json!(0)), "{f}");
    let i = &f["itens"][0];
    assert_eq!(
        (&i["id"], &i["paciente"], &i["servico"], &i["valor"], &i["porque"]),
        (&json!(outra), &json!("Nair Coelho"), &json!("Consulta"), &json!(35_000), &json!("conta"))
    );
    // Quem atende vê a própria linha do repasse, e não o que falta à clínica.
    let r = p.certo(Profissional, "GET", &format!("/repasses?mes={mes}"), Value::Null).await;
    assert_eq!(r["fora_da_conta"]["n"], 0);

    let corpo = json!({ "mes": mes, "visitas": [uma] });
    p.barrados(&[Recepcao, Profissional, Enfermagem], "POST", "/repasses/contar", corpo.clone()).await;
    // A vizinha, com o número certo na mão, não acha a visita nem mexe nela.
    let (st, v) = p.b.pede(1, Gerencia, "POST", "/repasses/contar", Some(corpo.clone())).await;
    assert_eq!((st.as_u16(), &v["erro"]["codigo"]), (409, &json!("nada_a_contar")));
    assert_eq!(p.conta("select count(*) from producao").await, 0);
    assert_eq!(
        p.erro(Gerencia, "POST", "/repasses/contar", json!({ "mes": mes, "visitas": [] })).await,
        e(422, "visitas_invalidas")
    );
    // Só a pedida entra. Desfazer a devolve para a lista.
    p.b.vai_e_volta(Gerencia, "POST", "/repasses/contar", corpo.clone()).await;
    assert_eq!(b.fora().await["n"], 2);
    assert_eq!(p.certo(Financeiro, "POST", "/repasses/contar", corpo.clone()).await["quantos"], 1);
    assert_eq!(b.da_visita(uma).await["valor"], 35_000);
    assert_eq!(p.erro(Financeiro, "POST", "/repasses/contar", corpo).await, e(409, "nada_a_contar"));
    // Sem dizer quais, entram todas as que faltam, uma vez cada.
    assert_eq!(p.certo(Financeiro, "POST", "/repasses/contar", json!({ "mes": mes })).await["quantos"], 1);
    assert_eq!(
        (b.fora().await["n"].clone(), p.repasses(&mes).await["itens"][0]["produzido"].clone()),
        (json!(0), json!(70_000))
    );

    // Cancelada à mão foi decidida: não volta a perguntar.
    p.sql("update producao set situacao = 'cancelado', explicacao = 'Foi cortesia'").await;
    assert_eq!(b.fora().await["n"], 0);

    // Mais do que cabe na tela: vão as 50 mais novas, e a conta é de todas.
    let mut novas = vec![];
    for m in 1..=52 {
        novas.push(json!(b.nasce(-m, "finalizado").await));
    }
    let f = b.fora().await;
    assert_eq!((&f["n"], &f["soma"]), (&json!(52), &json!(52 * 35_000)));
    let ids: Vec<_> = f["itens"].as_array().unwrap().iter().map(|i| i["id"].clone()).collect();
    assert_eq!(ids, novas[..50]);
}

/// Convênio não se adivinha: a visita aparece, com o nome dele, e quem responde é a clínica em Convênios.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn visita_de_convenio_sem_servico_espera_a_resposta(dono: PgPool) {
    let b = monta(dono).await;
    let p = &b.p;
    b.ficha(Some("Convênio Cedro Saúde")).await;
    b.tipo_pronto("Procedimento", Some(60_000)).await;
    assert_eq!(b.acaba().await, Value::Null);
    let f = b.fora().await;
    assert_eq!((&f["n"], &f["convenio"]), (&json!(0), &json!(1)), "{f}");
    let i = &f["itens"][0];
    assert_eq!(
        (&i["porque"], &i["convenio"], &i["valor"]),
        (&json!("convenio"), &json!("Cedro Saúde"), &Value::Null)
    );
    assert_eq!(
        p.erro(Gerencia, "POST", "/repasses/contar", json!({ "mes": p.mes() })).await,
        e(409, "nada_a_contar")
    );
    assert_eq!(p.conta("select count(*) from procedimentos where nome = 'Procedimento'").await, 0);
}

/// Prazo de envio também é prazo combinado.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn so_diz_sem_prazo_quem_nao_tem_nenhum(dono: PgPool) {
    let p = palco(dono).await;
    let sem = async || {
        let v = p.certo(Gerencia, "GET", "/convenios/caminho", Value::Null).await;
        v["convenios"].as_array().unwrap().iter().find(|x| x["id"] == json!(p.cedro)).unwrap()["sem_prazo"]
            .clone()
    };
    for (i, campo) in ["enviar_em", "contestar_em", "responde_em", "paga_em"].iter().enumerate() {
        let i = i32::try_from(i).unwrap() * 2;
        let ficha = format!("/convenios/{}/ficha", p.cedro);
        p.certo(Gerencia, "PUT", &ficha, json!({ "versao": i + 1 })).await;
        assert_eq!(sem().await, true);
        p.certo(Gerencia, "PUT", &ficha, json!({ "versao": i + 2, (*campo): 30 })).await;
        assert_eq!(sem().await, false, "{campo}");
    }
}
