use nucleo::{
    Cargo::{Enfermagem, Financeiro, Gerencia, Profissional, Recepcao},
    novo_id,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::comum::{Palco, com, e, palco, rota};

/// Um horário de hoje, de um tipo que custa 400 reais.
async fn horario(p: &Palco) -> Uuid {
    let (tipo, id) = (novo_id(), novo_id());
    let c = &p.b.casas[0];
    sqlx::query(
        "insert into tipos_atendimento (clinica_id, id, nome, duracao_min, preco) values ($1, $2, 'Consulta', 30, 40000)",
    )
    .bind(c.id)
    .bind(tipo)
    .execute(&p.b.dono)
    .await
    .unwrap();
    sqlx::query(
        "insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, situacao, criado_por) \
         values ($1, $2, $3, $4, $5, now(), now() + interval '30 min', 'chegou', $6)",
    )
    .bind(c.id)
    .bind(id)
    .bind(c.paciente)
    .bind(c.profissional)
    .bind(tipo)
    .bind(c.pessoas[&Recepcao].id)
    .execute(&p.b.dono)
    .await
    .unwrap();
    id
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_recepcao_recebe_e_desfaz_sem_ver_o_caixa(dono: PgPool) {
    let p = palco(dono).await;
    let h = horario(&p).await;
    let balcao = format!("/balcao/{h}");
    p.barrados(&[Enfermagem, Profissional], "GET", &balcao, Value::Null).await;
    p.barrados(&[Enfermagem, Profissional], "POST", &balcao, json!({ "valor": 1 })).await;
    p.barrados(&[Recepcao], "GET", &format!("/caixa?de={0}&ate={0}", p.hoje), Value::Null).await;
    p.vizinho("GET", &balcao, Value::Null).await;
    p.vizinho("POST", &balcao, json!({ "valor": 40_000, "forma": "pix" })).await;

    let v = p.certo(Recepcao, "GET", &balcao, Value::Null).await;
    assert_eq!((&v["preco"], &v["tem_pix"], &v["abertas"]), (&json!(40_000), &json!(false), &json!([])));

    // Recebe, e o clique repetido não recebe duas vezes.
    let feito = p.atende(json!({ "compromisso_id": h })).await;
    let id = novo_id();
    let paga = json!({ "id": id, "valor": 40_000, "forma": "debito", "taxa": 800, "feitos": [feito["id"]] });
    let l = p.certo(Recepcao, "POST", &balcao, paga.clone()).await;
    assert_eq!(
        (&l["situacao"], &l["forma"], &l["descricao"]),
        (&json!("confirmado"), &json!("debito"), &json!("Consulta"))
    );
    let recebeu = p.b.passo(0).await;
    p.certo(Recepcao, "POST", &balcao, paga).await;
    assert_eq!(p.conta("select count(*) from lancamentos where compromisso_id is not null").await, 1);
    assert_eq!(p.conta("select count(*) from producao where situacao = 'recebido' and taxa = 800").await, 1);
    let v = p.certo(Recepcao, "GET", &balcao, Value::Null).await;
    assert_eq!((&v["preco"], &v["feitos"]), (&Value::Null, &json!([])));
    assert_eq!(v["recebidas"][0]["valor"], 40_000);

    // Foi engano: a própria recepção volta atrás, e o atendimento espera de novo.
    let r = p.b.volta(0, Recepcao, recebeu, "desfazer").await;
    assert!(r.0.is_success(), "{r:?}");
    let v = p.certo(Recepcao, "GET", &balcao, Value::Null).await;
    assert_eq!((&v["recebidas"], &v["preco"]), (&json!([]), &json!(40_000)));
    assert_eq!(
        p.conta("select count(*) from producao where situacao = 'aguarda' and lancamento_id is null").await,
        1
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn no_balcao_so_entra_conta_do_paciente(dono: PgPool) {
    let p = palco(dono).await;
    let h = horario(&p).await;
    let balcao = format!("/balcao/{h}");
    // Sem forma, fica a receber: é a conta que o QR cobra.
    let l = p.certo(Recepcao, "POST", &balcao, json!({ "valor": 25_000, "descricao": "Entrada" })).await;
    assert_eq!(l["situacao"], "previsto");
    let v = p.certo(Recepcao, "GET", &balcao, Value::Null).await;
    assert_eq!((&v["abertas"][0]["daqui"], &v["preco"]), (&json!(true), &Value::Null));
    assert_eq!(
        abertas(&v),
        [15_000, 25_000],
        "a visita custa 400: o que não se cobrou agora continua aberto"
    );
    let l = p
        .certo(
            Recepcao,
            "POST",
            &rota("/caixa/{}/confirmar", &l),
            json!({ "versao": l["versao"], "forma": "pix" }),
        )
        .await;
    assert_eq!(l["situacao"], "confirmado");

    // Aluguel e convênio são de quem cuida do caixa.
    let hoje = p.hoje.to_string();
    for conta in [
        json!({ "tipo": "saida", "descricao": "Aluguel", "valor": 100_000, "vence_em": hoje }),
        json!({ "tipo": "entrada", "descricao": "Lote", "valor": 100_000, "vence_em": hoje, "convenio_id": p.cedro, "paciente_id": p.paciente() }),
    ] {
        let l = p.certo(Financeiro, "POST", "/caixa", conta).await["itens"][0].clone();
        let c = json!({ "versao": 1, "forma": "pix" });
        p.barrados(&[Recepcao, Enfermagem], "POST", &rota("/caixa/{}/confirmar", &l), c).await;
        p.barrados(&[Recepcao], "GET", &rota("/caixa/{}/pix", &l), Value::Null).await;
    }
    for (corpo, codigo) in [
        (json!({ "valor": 0 }), "valor_invalido"),
        (json!({ "valor": 100, "forma": "fiado" }), "forma_invalida"),
        (json!({ "valor": 100, "forma": "credito", "taxa": -1 }), "taxa_maior"),
    ] {
        assert_eq!(p.erro(Recepcao, "POST", &balcao, corpo).await, e(422, codigo));
    }
}

fn abertas(v: &Value) -> Vec<i64> {
    let mut v: Vec<i64> =
        v["abertas"].as_array().unwrap().iter().map(|a| a["valor"].as_i64().unwrap()).collect();
    v.sort_unstable();
    v
}

/// O que o horário tem aberto, com a versão, para mandar de volta.
fn contas(v: &Value) -> Vec<Value> {
    v["abertas"].as_array().unwrap().iter().map(|a| json!({ "id": a["id"], "versao": a["versao"] })).collect()
}

const RECEBIDO: &str = "select coalesce(sum(valor), 0)::bigint from producao where situacao = 'recebido'";
const ESPERA: &str = "select coalesce(sum(valor), 0)::bigint from producao where situacao = 'aguarda'";
const ENTROU: &str = "select coalesce(sum(valor), 0)::bigint from lancamentos where situacao = 'confirmado'";
const ABERTO: &str = "select coalesce(sum(valor), 0)::bigint from lancamentos where situacao = 'previsto'";

impl Palco {
    async fn balcao(&self, r: &str) -> Value {
        self.certo(Recepcao, "GET", r, Value::Null).await
    }
    /// Entrou, falta, atendido pago e atendido a receber.
    async fn dinheiro(&self) -> (i64, i64, i64, i64) {
        (
            self.conta(ENTROU).await,
            self.conta(ABERTO).await,
            self.conta(RECEBIDO).await,
            self.conta(ESPERA).await,
        )
    }
    async fn finaliza(&self) {
        self.sql("update compromissos set situacao = 'atendimento'").await;
        self.sql("update compromissos set situacao = 'finalizado'").await;
    }
}

/// Uma parte antes da consulta: o resto fica aberto, e quem atendeu recebe pelo que entrou.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn uma_parte_antes_da_consulta_deixa_o_resto_aberto(dono: PgPool) {
    let p = palco(dono).await;
    let r = format!("/balcao/{}", horario(&p).await);
    let paga = json!({ "id": novo_id(), "valor": 10_000, "forma": "pix", "vistos": 0 });
    let l = p.certo(Recepcao, "POST", &r, paga.clone()).await;
    assert_eq!(
        (&l["valor"], &l["falta"]["valor"], &l["credito"]),
        (&json!(10_000), &json!(30_000), &json!(0))
    );
    let parte = p.b.passo(0).await;
    // O mesmo pedido de novo não recebe outra vez.
    assert_eq!(p.certo(Recepcao, "POST", &r, paga).await["falta"]["valor"], 30_000);
    assert_eq!(p.dinheiro().await, (10_000, 30_000, 0, 0));
    p.finaliza().await;
    assert_eq!(p.dinheiro().await, (10_000, 30_000, 10_000, 30_000), "a visita não cobra outra vez");
    let v = p.balcao(&r).await;
    assert_eq!((&v["preco"], &v["feitos"], abertas(&v)), (&Value::Null, &json!([]), vec![30_000]));

    // Paga o que falta, e a conta fecha no preço da consulta.
    let resto =
        json!({ "id": novo_id(), "valor": 30_000, "forma": "debito", "contas": contas(&v), "vistos": 2 });
    let l = p.certo(Recepcao, "POST", &r, resto.clone()).await;
    assert_eq!((&l["valor"], &l["falta"]), (&json!(30_000), &Value::Null));
    let fim = p.b.passo(0).await;
    p.certo(Recepcao, "POST", &r, resto).await;
    assert_eq!(p.dinheiro().await, (40_000, 0, 40_000, 0));
    assert!(p.b.volta(0, Recepcao, fim, "desfazer").await.0.is_success());
    assert_eq!(p.dinheiro().await, (10_000, 30_000, 10_000, 30_000));
    // A consulta acabou depois do primeiro pagamento. Desfeito ele, quem atendeu volta a esperar, e o balcão cobra tudo.
    assert!(p.b.volta(0, Recepcao, parte, "desfazer").await.0.is_success());
    assert_eq!(p.dinheiro().await, (0, 0, 0, 40_000));
    let v = p.balcao(&r).await;
    let feitos: i64 = v["feitos"].as_array().unwrap().iter().map(|f| f["valor"].as_i64().unwrap()).sum();
    assert_eq!((feitos, abertas(&v)), (40_000, vec![]));
}

/// Depois da consulta, o dinheiro paga o atendimento lançado, a mais ou a menos.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn atendimento_lancado_se_paga_em_partes_e_volta(dono: PgPool) {
    let p = palco(dono).await;
    let r = format!("/balcao/{}", horario(&p).await);
    p.finaliza().await;
    let v = p.balcao(&r).await;
    let feitos = json!([v["feitos"][0]["id"]]);
    let menos = json!({ "valor": 15_000, "forma": "dinheiro", "feitos": feitos, "vistos": 0 });
    let l = p.certo(Recepcao, "POST", &r, menos).await;
    assert_eq!(l["falta"]["valor"], 25_000);
    assert_eq!(p.dinheiro().await, (15_000, 25_000, 15_000, 25_000));
    let passo = p.b.passo(0).await;
    assert!(p.b.volta(0, Recepcao, passo, "desfazer").await.0.is_success());
    assert_eq!(p.dinheiro().await, (0, 0, 0, 40_000), "desfazer volta tudo");

    let mais = json!({ "valor": 45_000, "forma": "dinheiro", "feitos": feitos, "vistos": 0 });
    let l = p.certo(Recepcao, "POST", &r, mais).await;
    assert_eq!((&l["valor"], &l["credito"], &l["falta"]), (&json!(40_000), &json!(5_000), &Value::Null));
    assert_eq!(p.dinheiro().await, (45_000, 0, 40_000, 0));
    assert_eq!(p.balcao(&r).await["credito"], 5_000);
    let passo = p.b.passo(0).await;
    assert!(p.b.volta(0, Recepcao, passo, "desfazer").await.0.is_success());
    assert_eq!(p.dinheiro().await, (0, 0, 0, 40_000));
}

/// Quem não tem horário paga a parcela pela ficha. Várias contas juntas fecham da mais antiga para a mais nova.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_parcela_se_recebe_sem_horario(dono: PgPool) {
    let p = palco(dono).await;
    let o = json!({ "paciente_id": p.paciente(), "titulo": "Fisioterapia", "parcelas": 3,
        "itens": [{ "descricao": "Sessões", "preco": 90_000 }] });
    let o = p.certo(Recepcao, "POST", "/orcamentos", o).await;
    let o = p.certo(Recepcao, "POST", &rota("/orcamentos/{}/enviar", &o), json!({ "versao": 1 })).await;
    let fechou = json!({ "versao": o["versao"], "resposta": "fechou" });
    p.certo(Recepcao, "POST", &rota("/orcamentos/{}/resposta", &o), fechou).await;

    let r = format!("/balcao/paciente/{}", p.paciente());
    p.barrados(&[Enfermagem, Profissional], "GET", &r, Value::Null).await;
    p.barrados(&[Enfermagem, Profissional], "POST", &r, json!({ "valor": 1 })).await;
    p.vizinho("GET", &r, Value::Null).await;
    p.vizinho("POST", &r, json!({ "valor": 100, "forma": "pix" })).await;
    let v = p.balcao(&r).await;
    assert_eq!(abertas(&v), [30_000, 30_000, 30_000]);
    assert_eq!((&v["abertas"][0]["parcela"], &v["paciente"]["nome"]), (&json!(1), &json!("Nair Coelho")));

    let duas = contas(&v)[..2].to_vec();
    let paga = json!({ "id": novo_id(), "valor": 40_000, "forma": "credito", "taxa": 1_000, "contas": duas });
    let l = p.certo(Recepcao, "POST", &r, paga.clone()).await;
    assert_eq!(l["pagas"].as_array().unwrap().len(), 2);
    let passo = p.b.passo(0).await;
    p.certo(Recepcao, "POST", &r, paga.clone()).await;
    assert_eq!((p.conta(ENTROU).await, p.conta(ABERTO).await), (40_000, 50_000));
    assert_eq!(p.conta("select sum(taxa)::bigint from lancamentos").await, 1_000);
    assert_eq!(abertas(&p.balcao(&r).await), [20_000, 30_000]);
    // Quem olhava a lista de antes não paga de novo.
    let velho = com(paga, json!({ "id": novo_id() }));
    assert_eq!(p.erro(Financeiro, "POST", &r, velho).await.0, 409);
    assert!(p.b.volta(0, Recepcao, passo, "desfazer").await.0.is_success());
    assert_eq!((p.conta(ENTROU).await, p.conta(ABERTO).await), (0, 90_000));

    // O código Pix é de uma conta: cobrar uma parte reparte só ela.
    let v = p.balcao(&r).await;
    let varias = json!({ "valor": 60_000, "contas": contas(&v)[..2] });
    assert_eq!(p.erro(Recepcao, "POST", &r, varias).await, e(422, "um_codigo_por_conta"));
    let uma = json!({ "id": novo_id(), "valor": 5_000, "contas": contas(&v)[..1] });
    let l = p.certo(Recepcao, "POST", &r, uma.clone()).await;
    assert_eq!((&l["situacao"], &l["valor"]), (&json!("previsto"), &json!(5_000)));
    assert_eq!(p.certo(Recepcao, "POST", &r, uma).await["id"], l["id"]);
    assert_eq!((p.conta(ENTROU).await, p.conta(ABERTO).await), (0, 90_000));
}

/// Pela confirmação da conta, no caixa ou no balcão, vale a mesma regra.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn confirmar_com_outro_valor_reparte_ou_credita(dono: PgPool) {
    let p = palco(dono).await;
    let conta = json!({ "tipo": "entrada", "descricao": "Exame", "valor": 20_000, "vence_em": p.hoje.to_string(), "paciente_id": p.paciente() });
    let l = p.certo(Financeiro, "POST", "/caixa", conta.clone()).await["itens"][0].clone();
    let r = rota("/caixa/{}/confirmar", &l);
    assert_eq!(
        p.erro(Recepcao, "POST", &r, json!({ "versao": 1, "forma": "pix", "valor": 0 })).await,
        e(422, "valor_invalido")
    );
    let c = json!({ "versao": 1, "forma": "pix", "valor": 5_000 });
    let v = p.certo(Recepcao, "POST", &r, c.clone()).await;
    assert_eq!((&v["valor"], &v["falta"]["valor"]), (&json!(5_000), &json!(15_000)));
    let passo = p.b.passo(0).await;
    assert_eq!(
        p.certo(Recepcao, "POST", &r, c).await["falta"]["valor"],
        15_000,
        "dois cliques, um pagamento"
    );
    assert_eq!((p.conta(ENTROU).await, p.conta(ABERTO).await), (5_000, 15_000));
    assert!(p.b.volta(0, Recepcao, passo, "desfazer").await.0.is_success());
    assert_eq!((p.conta(ENTROU).await, p.conta(ABERTO).await), (0, 20_000));

    let versao =
        p.balcao(&format!("/balcao/paciente/{}", p.paciente())).await["abertas"][0]["versao"].clone();
    let v = p.certo(Recepcao, "POST", &r, json!({ "versao": versao, "forma": "pix", "valor": 21_000 })).await;
    assert_eq!((&v["valor"], &v["credito"]), (&json!(20_000), &json!(1_000)));

    // Conta sem pessoa não se parte: não haveria de quem cobrar o resto.
    let conta = com(conta, json!({ "paciente_id": null }));
    let l = p.certo(Financeiro, "POST", "/caixa", conta).await["itens"][0].clone();
    let c = json!({ "versao": 1, "forma": "pix", "valor": 5_000 });
    assert_eq!(
        p.erro(Financeiro, "POST", &rota("/caixa/{}/confirmar", &l), c).await,
        e(409, "conta_inteira")
    );
}

/// Outra coisa que a pessoa paga no balcão não encosta no preço da consulta.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn outra_cobranca_nao_paga_a_consulta(dono: PgPool) {
    let p = palco(dono).await;
    let r = format!("/balcao/{}", horario(&p).await);
    let outra = json!({ "valor": 3_000, "forma": "pix", "descricao": "Cópia de exame", "a_parte": true });
    let l = p.certo(Recepcao, "POST", &r, outra).await;
    assert_eq!((&l["falta"], &l["descricao"]), (&Value::Null, &json!("Cópia de exame")));
    assert_eq!(p.balcao(&r).await["preco"], 40_000);
    // Uma conta antiga e a consulta de hoje, num pagamento só.
    let conta = json!({ "tipo": "entrada", "descricao": "Exame", "valor": 20_000, "vence_em": p.hoje.to_string(), "paciente_id": p.paciente() });
    p.certo(Financeiro, "POST", "/caixa", conta).await;
    let v = p.balcao(&r).await;
    let tudo = json!({ "valor": 60_000, "forma": "pix", "contas": contas(&v), "visita": true, "vistos": 0 });
    let l = p.certo(Recepcao, "POST", &r, tudo).await;
    assert_eq!(l["pagas"].as_array().unwrap().len(), 2);
    assert_eq!((p.conta(ENTROU).await, p.conta(ABERTO).await), (63_000, 0));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_gaveta_e_a_mesma_para_quem_recebe_e_para_o_caixa(dono: PgPool) {
    let p = palco(dono).await;
    let h = horario(&p).await;
    p.barrados(&[Enfermagem, Profissional], "GET", "/caixa/gaveta", Value::Null).await;
    p.barrados(&[Enfermagem, Profissional], "POST", "/caixa/gaveta", json!({ "contado": 0 })).await;
    for (valor, forma) in [(30_000, "dinheiro"), (10_000, "pix")] {
        p.certo(Recepcao, "POST", &format!("/balcao/{h}"), json!({ "valor": valor, "forma": forma })).await;
    }
    // Outra pessoa também recebeu: o dinheiro está na mesma gaveta, e o cartão dela a recepção não vê.
    let l = p
        .certo(Financeiro, "POST", &format!("/balcao/{h}"), json!({ "valor": 5_000, "forma": "dinheiro" }))
        .await;
    p.certo(Financeiro, "POST", &format!("/balcao/{h}"), json!({ "valor": 1_000, "forma": "debito" })).await;
    let g = p.certo(Recepcao, "GET", "/caixa/gaveta", Value::Null).await;
    assert_eq!(
        (&g["so_minha"], &g["dinheiro"], &g["conferida"]),
        (&json!(true), &json!(35_000), &Value::Null)
    );
    assert_eq!(
        g["formas"],
        json!([{ "forma": "dinheiro", "quantos": 2, "soma": 35_000 }, { "forma": "pix", "quantos": 1, "soma": 10_000 }])
    );
    assert_eq!(g["passou"], json!({ "seu": 30_000, "de_outros": 5_000, "devolvido": 0, "pago": 0 }));
    let g = p.certo(Financeiro, "GET", "/caixa/gaveta", Value::Null).await;
    assert_eq!((&g["so_minha"], &g["dinheiro"]), (&json!(false), &json!(35_000)));
    assert_eq!(g["formas"].as_array().unwrap().len(), 3);

    // Devolver em dinheiro tira da gaveta.
    let devolve =
        json!({ "versao": l["versao"], "motivo": "Cobrado a mais", "forma": "dinheiro", "pin": apoio::PIN });
    p.certo(Financeiro, "POST", &format!("/caixa/{}/devolver", l["id"].as_str().unwrap()), devolve).await;
    assert_eq!(p.certo(Financeiro, "GET", "/caixa/gaveta", Value::Null).await["dinheiro"], 30_000);

    // Contar de novo troca a conta, e a folha do dia fica só com a última.
    p.certo(Recepcao, "POST", "/caixa/gaveta", json!({ "contado": 25_000 })).await;
    let g = p.certo(Recepcao, "POST", "/caixa/gaveta", json!({ "contado": 30_000 })).await;
    assert_eq!((&g["conferida"]["contado"], &g["conferida"]["esperado"]), (&json!(30_000), &json!(30_000)));
    let textos: Vec<String> =
        sqlx::query_scalar("select texto from rdo_anotacoes order by tirada_em nulls last")
            .fetch_all(&p.b.dono)
            .await
            .unwrap();
    assert_eq!(
        textos,
        [
            "Gaveta conferida: R$ 250, para R$ 300 no sistema. Faltaram R$ 50.",
            "Gaveta conferida: R$ 300. Bateu."
        ]
    );
    assert_eq!(p.erro(Recepcao, "POST", "/caixa/gaveta", json!({ "contado": -1 })).await.0, 422);

    // A vizinha tem a própria gaveta, vazia.
    let (_, v) = p.b.pede(1, Gerencia, "GET", "/caixa/gaveta", None).await;
    assert_eq!((&v["dinheiro"], &v["formas"], &v["conferida"]), (&json!(0), &json!([]), &Value::Null));
}

/// Quem recebeu conta a gaveta depois de outra pessoa devolver e pagar em dinheiro: a falta não existe, e a folha do
/// dia não acusa ninguém.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_que_outra_pessoa_tirou_da_gaveta_nao_vira_falta(dono: PgPool) {
    let p = palco(dono).await;
    let h = horario(&p).await;
    let recebe = json!({ "valor": 35_000, "forma": "dinheiro" });
    let l = p.certo(Recepcao, "POST", &format!("/balcao/{h}"), recebe).await;
    let devolve = json!({ "versao": l["versao"], "motivo": "Cobrado a mais", "forma": "dinheiro", "valor": 4_000,
        "pin": apoio::PIN });
    p.certo(Financeiro, "POST", &rota("/caixa/{}/devolver", &l), devolve).await;
    let limpeza = json!({ "tipo": "saida", "descricao": "Material de limpeza", "valor": 3_745,
        "vence_em": p.hoje.to_string() });
    let c = p.certo(Financeiro, "POST", "/caixa", limpeza).await["itens"][0].clone();
    let paga = json!({ "versao": c["versao"], "forma": "dinheiro" });
    p.certo(Financeiro, "POST", &rota("/caixa/{}/confirmar", &c), paga).await;

    let g = p.certo(Recepcao, "GET", "/caixa/gaveta", Value::Null).await;
    assert_eq!(g["dinheiro"], 27_255);
    assert_eq!(g["passou"], json!({ "seu": 35_000, "de_outros": 0, "devolvido": 4_000, "pago": 3_745 }));
    // A soma basta para contar: o que foi pago, e a quem, segue só no caixa.
    assert!(!g.to_string().contains("limpeza"), "{g}");
    p.barrados(&[Recepcao], "GET", &format!("/caixa?de={0}&ate={0}", p.hoje), Value::Null).await;
    assert_eq!(p.certo(Financeiro, "GET", "/caixa/gaveta", Value::Null).await["dinheiro"], 27_255);

    let g = p.certo(Recepcao, "POST", "/caixa/gaveta", json!({ "contado": 27_255 })).await;
    assert_eq!((&g["conferida"]["contado"], &g["conferida"]["esperado"]), (&json!(27_255), &json!(27_255)));
    let folha: Vec<String> = sqlx::query_scalar("select texto from rdo_anotacoes where tirada_em is null")
        .fetch_all(&p.b.dono)
        .await
        .unwrap();
    assert_eq!(folha, ["Gaveta conferida: R$ 272,55. Bateu."]);
}

/// A mesma visita aberta em dois balcões: o preço aparece nos dois, e só um recebe.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn dois_balcoes_nao_recebem_a_mesma_visita(dono: PgPool) {
    let p = palco(dono).await;
    let h = horario(&p).await;
    let balcao = format!("/balcao/{h}");
    let paga = |vistos: i64| json!({ "id": novo_id(), "valor": 40_000, "forma": "pix", "vistos": vistos });
    let (um, outro) = (paga(0), paga(0));
    let (a, b) = tokio::join!(
        p.pede(Recepcao, "POST", &balcao, um.clone()),
        p.pede(Financeiro, "POST", &balcao, outro.clone())
    );
    let mut st = [a.0.as_u16(), b.0.as_u16()];
    st.sort_unstable();
    assert_eq!(st, [201, 409], "{a:?} {b:?}");
    let (certo, barrado) = if a.0.is_success() { (um, b) } else { (outro, a) };
    assert_eq!(barrado.1["erro"]["codigo"], "balcao_mudou");
    assert_eq!(p.conta("select count(*) from lancamentos where compromisso_id is not null").await, 1);

    // O mesmo pedido de novo, por queda de rede, acha o que já fez.
    p.certo(Recepcao, "POST", &balcao, certo).await;
    // Quem viu o primeiro recebe o resto: uma visita pode ser paga em duas vezes.
    p.certo(Recepcao, "POST", &balcao, paga(1)).await;
    assert_eq!(p.conta("select count(*) from lancamentos where compromisso_id is not null").await, 2);
}

/// O material sai da base de quem atendeu, não da conta de quem paga: o balcão cobra o preço inteiro e aceita ele.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn material_do_atendimento_nao_abaixa_a_conta_do_paciente(dono: PgPool) {
    let p = palco(dono).await;
    let h = horario(&p).await;
    let balcao = format!("/balcao/{h}");
    let feito = json!({ "compromisso_id": h, "desconto": 3_000, "desconto_nome": "Material" });
    p.atende(feito).await;
    let v = p.certo(Recepcao, "GET", &balcao, Value::Null).await;
    assert_eq!(v["feitos"][0]["valor"], 40_000, "{v}");
    let paga = json!({ "valor": v["feitos"][0]["valor"], "forma": "pix", "feitos": [v["feitos"][0]["id"]] });
    p.certo(Recepcao, "POST", &balcao, paga).await;
    assert_eq!(p.conta("select count(*) from producao where situacao = 'recebido'").await, 1);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn particular_desta_vez_cobra_da_pessoa_o_preco_de_quem_atende(dono: PgPool) {
    let p = palco(dono).await;
    let balcao = async |h: Uuid| p.certo(Recepcao, "GET", &format!("/balcao/{h}"), Value::Null).await;
    let da_visita = async |h: Uuid| -> Value {
        sqlx::query("update compromissos set situacao = 'atendimento' where id = $1")
            .bind(h)
            .execute(&p.b.dono)
            .await
            .unwrap();
        sqlx::query("update compromissos set situacao = 'finalizado' where id = $1")
            .bind(h)
            .execute(&p.b.dono)
            .await
            .unwrap();
        sqlx::query_scalar(
            "select to_jsonb(o) from producao o where compromisso_id = $1 and situacao <> 'cancelado'",
        )
        .bind(h)
        .fetch_one(&p.b.dono)
        .await
        .unwrap()
    };
    p.sql("update pacientes set convenio = 'Cedro Saúde'").await;
    // Sem escolha, quem paga é o convênio da ficha.
    let h = horario(&p).await;
    p.sql(
        "insert into profissional_tipos (clinica_id, profissional_id, tipo_id, preco) \
         select clinica_id, profissional_id, tipo_id, 48000 from compromissos",
    )
    .await;
    assert_eq!(balcao(h).await["convenio"], "Cedro Saúde");
    // Particular desta vez: o balcão cobra da pessoa, no preço de quem atende, e nada vira conta de convênio.
    p.sql("update compromissos set particular = true").await;
    let v = balcao(h).await;
    assert_eq!((&v["convenio"], &v["preco"]), (&Value::Null, &json!(48_000)));
    let feito = da_visita(h).await;
    assert_eq!((&feito["convenio_id"], &feito["valor"]), (&Value::Null, &json!(48_000)));
    // Vale também quando o convênio da ficha a clínica nem cadastrou.
    p.sql("update producao set situacao = 'cancelado'").await;
    p.sql("update pacientes set convenio = 'Plano Desconhecido'").await;
    assert_eq!(da_visita(h).await["valor"], 48_000);
}

/// Atendimento feito que não virou conta não soma no dinheiro, e aparece com quem é e quanto vale.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_atendido_sem_conta_se_acha(dono: PgPool) {
    let p = palco(dono).await;
    let r = "/balcao/sem-conta";
    p.barrados(&[Enfermagem, Profissional], "GET", r, Value::Null).await;
    assert_eq!(p.certo(Recepcao, "GET", r, Value::Null).await["n"], 0);
    horario(&p).await;
    p.finaliza().await;
    let v = p.certo(Recepcao, "GET", r, Value::Null).await;
    assert_eq!((&v["n"], &v["soma"]), (&json!(1), &json!(40_000)), "{v}");
    let outra = p.b.pede(1, Recepcao, "GET", r, None).await;
    assert_eq!((outra.0.as_u16(), &outra.1["n"]), (200, &json!(0)), "a clínica ao lado não vê");
    let da_pessoa = format!("/balcao/paciente/{}", v["itens"][0]["paciente"]["id"].as_str().unwrap());
    let feitos = p.balcao(&da_pessoa).await["feitos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["id"].clone())
        .collect::<Vec<_>>();
    p.certo(Recepcao, "POST", &da_pessoa, json!({ "valor": 40_000, "forma": "pix", "feitos": feitos })).await;
    assert_eq!(p.certo(Recepcao, "GET", r, Value::Null).await["n"], 0);
    assert_eq!(
        p.certo(Recepcao, "GET", &format!("{r}?de=2020-01-01&ate=2020-01-31"), Value::Null).await["n"],
        0
    );
}

/// Quem terminou hoje e ainda tem o que pagar aparece para a recepção, com a mesma conta do horário, e some quando paga.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_saiu_sem_pagar_aparece_na_recepcao(dono: PgPool) {
    let p = palco(dono).await;
    let r = "/balcao/saida";
    p.barrados(&[Enfermagem, Profissional], "GET", r, Value::Null).await;
    let h = horario(&p).await;
    assert_eq!(
        p.certo(Recepcao, "GET", r, Value::Null).await["itens"],
        json!([]),
        "quem ainda espera não saiu"
    );
    p.finaliza().await;
    let v = p.certo(Recepcao, "GET", r, Value::Null).await;
    assert_eq!(v["itens"].as_array().unwrap().len(), 1, "{v}");
    assert_eq!(v["itens"][0]["id"], json!(h));
    assert!(v["itens"][0]["terminou_em"].is_string() && v["itens"][0]["profissional_id"].is_string(), "{v}");
    assert_eq!(
        v["itens"][0]["conta"],
        p.balcao(&format!("/balcao/{h}")).await,
        "a conta é a mesma do horário"
    );
    let outra = p.b.pede(1, Recepcao, "GET", r, None).await;
    assert_eq!((outra.0.as_u16(), &outra.1["itens"]), (200, &json!([])), "a clínica ao lado não vê");

    // Pagou uma parte: continua ali, com o que falta. Pagou o resto: some.
    let feito = &v["itens"][0]["conta"]["feitos"][0]["id"];
    let paga = json!({ "valor": 10_000, "forma": "pix", "feitos": [feito] });
    p.certo(Recepcao, "POST", &format!("/balcao/{h}"), paga).await;
    let v = p.certo(Recepcao, "GET", r, Value::Null).await;
    let falta = &v["itens"][0]["conta"]["abertas"][0];
    assert_eq!(falta["valor"], 30_000, "{v}");
    let contas = json!([{ "id": falta["id"], "versao": falta["versao"] }]);
    p.certo(
        Recepcao,
        "POST",
        &format!("/balcao/{h}"),
        json!({ "valor": 30_000, "forma": "pix", "contas": contas }),
    )
    .await;
    assert_eq!(p.certo(Recepcao, "GET", r, Value::Null).await["itens"], json!([]));
}

/// Passou por dois profissionais hoje, com uma conta vencida da outra vez: a lista mostra as duas visitas, e cada conta uma
/// vez. A que nasceu numa visita fica nela.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn duas_visitas_no_dia_nao_dobram_o_que_falta(dono: PgPool) {
    let p = palco(dono).await;
    let antes = horario(&p).await;
    p.sql("update compromissos set encaixe = true").await;
    let depois = horario(&p).await;
    p.finaliza().await;
    p.sql("update compromissos set terminou_em = now() - interval '1 minute' where encaixe").await;
    // A conta de cada visita, e uma antiga que não é de nenhuma.
    p.sql("update producao set situacao = 'cancelado'").await;
    p.sql(
        "insert into lancamentos (clinica_id, id, tipo, descricao, categoria, valor, vence_em, dia, paciente_id, compromisso_id, criado_por) \
         select c.clinica_id, gen_random_uuid(), 'entrada', x.nome, 'consultas', x.valor, x.vence, x.vence, c.paciente_id, \
           case when x.nome <> 'Antiga' then c.id end, c.criado_por \
         from compromissos c join (values ('Antes', 1000, true, current_date - 1), ('Depois', 200, false, current_date - 1), \
           ('Antiga', 30, false, current_date - 40)) x(nome, valor, encaixe, vence) on x.encaixe = c.encaixe",
    )
    .await;
    let v = p.certo(Recepcao, "GET", "/balcao/saida", Value::Null).await;
    let l: Vec<(Value, Vec<i64>)> = v["itens"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| {
            let mut contas: Vec<i64> = x["conta"]["abertas"]
                .as_array()
                .unwrap()
                .iter()
                .map(|a| a["valor"].as_i64().unwrap())
                .collect();
            contas.sort_unstable();
            (x["id"].clone(), contas)
        })
        .collect();
    assert_eq!(l, [(json!(depois), vec![30, 200]), (json!(antes), vec![1000])], "{v}");
    // No horário, a conta da pessoa continua inteira.
    assert_eq!(p.balcao(&format!("/balcao/{antes}")).await["abertas"].as_array().unwrap().len(), 3);
}

/// O tratamento já foi vendido em parcelas: na visita dele, o balcão não oferece o preço da tabela outra vez.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_visita_do_orcamento_fechado_nao_se_cobra_de_novo(dono: PgPool) {
    let p = palco(dono).await;
    let h = horario(&p).await;
    let conta = async || p.balcao(&format!("/balcao/{h}")).await;
    let v = conta().await;
    assert_eq!((&v["preco"], &v["coberta"]), (&json!(40_000), &Value::Null), "{v}");
    let o = json!({ "paciente_id": p.paciente(), "titulo": "Implante", "parcelas": 4,
        "itens": [{ "descricao": "Implante e coroa", "preco": 160_000 }] });
    let o = p.certo(Recepcao, "POST", "/orcamentos", o).await;
    let o = p.certo(Recepcao, "POST", &rota("/orcamentos/{}/enviar", &o), json!({ "versao": 1 })).await;
    let vence = p.hoje.saturating_add(time::Duration::days(20)).to_string();
    let fechou = json!({ "versao": o["versao"], "resposta": "fechou", "primeira_em": vence });
    p.certo(Recepcao, "POST", &rota("/orcamentos/{}/resposta", &o), fechou).await;
    let v = conta().await;
    assert_eq!(
        (&v["preco"], &v["coberta"], &v["abertas"]),
        (&Value::Null, &json!("orcamento"), &json!([])),
        "{v}"
    );
    p.finaliza().await;
    assert_eq!(p.certo(Recepcao, "GET", "/balcao/saida", Value::Null).await["itens"], json!([]));
    // Cancelado o que foi vendido, a visita volta a ter preço.
    p.sql("update lancamentos set situacao = 'cancelado', cancelado_motivo = 'Desistiu', cancelado_em = now(), cancelado_por = criado_por").await;
    assert_eq!((&conta().await["preco"], &conta().await["coberta"]), (&json!(40_000), &Value::Null));
}

/// O cartão passado no balcão entra com a taxa: digitada na hora, ou a combinada da maquininha. E se corrige depois.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_cartao_no_balcao_leva_a_taxa_ate_o_repasse(dono: PgPool) {
    let p = palco(dono).await;
    p.regra(json!({})).await;
    let taxas = "/caixa/taxas";
    p.barrados(&[Enfermagem, Profissional], "GET", taxas, Value::Null).await;
    assert_eq!(p.certo(Recepcao, "GET", taxas, Value::Null).await["itens"], json!([]));
    let recebe = async |mais: Value| {
        let feito = p.atende(json!({ "valor": 34_790 })).await;
        let corpo = json!({ "id": novo_id(), "valor": 34_790, "forma": "credito", "feitos": [feito["id"]] });
        p.certo(Recepcao, "POST", &format!("/balcao/paciente/{}", p.paciente()), com(corpo, mais)).await
    };
    let repasse = async || p.repasses(&p.mes()).await["total"].clone();

    // Digitada na hora: ficam 336,80 para a clínica, e metade disso é de quem atendeu.
    let l = recebe(json!({ "taxa": 1110 })).await;
    assert_eq!((&l["valor"], &l["taxa"]), (&json!(34_790), &json!(1110)), "{l}");
    assert_eq!(repasse().await, 16_840);

    // Sem taxa combinada e sem ninguém dizer, entra zero, e o financeiro põe depois.
    let l = recebe(json!({})).await;
    assert_eq!(l["taxa"], 0);
    assert_eq!(repasse().await, 16_840 + 17_395);
    let forma = rota("/caixa/{}/forma", &l);
    let corpo =
        json!({ "versao": l["versao"], "forma": "debito", "taxa": 1110, "motivo": "Era débito, com taxa" });
    p.barrados(&[Recepcao, Enfermagem, Profissional], "POST", &forma, corpo.clone()).await;
    p.vizinho("POST", &forma, corpo.clone()).await;
    let certo = p.certo(Financeiro, "POST", &forma, corpo).await;
    assert_eq!((&certo["forma"], &certo["taxa"]), (&json!("debito"), &json!(1110)));
    assert_eq!(repasse().await, 16_840 * 2);
    let passo = p.b.passo(0).await;
    let r = p.b.volta(0, Financeiro, passo, "desfazer").await;
    assert!(r.0.is_success(), "{r:?}");
    assert_eq!(repasse().await, 16_840 + 17_395);

    // Combinada: vale sozinha, e quem disse zero disse zero.
    for (de, ate, taxa) in [(1, 1, 319), (2, 6, 450)] {
        let c = json!({ "forma": "credito", "de": de, "ate": ate, "taxa": taxa });
        p.certo(Financeiro, "PUT", "/extrato/maquininha/combinado", c).await;
    }
    let v = p.certo(Recepcao, "GET", taxas, Value::Null).await;
    assert_eq!(v["itens"][1], json!({ "forma": "credito", "de": 2, "ate": 6, "taxa": 450 }), "{v}");
    assert_eq!(p.b.pede(1, Gerencia, "GET", taxas, None).await.1["itens"], json!([]), "a vizinha não vê");
    assert_eq!(recebe(json!({})).await["taxa"], 1110);
    assert_eq!(recebe(json!({ "taxa": 0 })).await["taxa"], 0);
    assert_eq!(recebe(json!({ "forma": "dinheiro" })).await["taxa"], 0);
    assert_eq!(recebe(json!({ "forma": "debito" })).await["taxa"], 0, "a do crédito não vale no débito");

    // A conta que já estava aberta segue a mesma regra, pelo que entrou de verdade.
    let hoje = p.hoje.to_string();
    let aberta = async |tipo: &str| {
        let c = json!({ "tipo": tipo, "descricao": "Conta", "valor": 34_790, "vence_em": hoje });
        p.certo(Financeiro, "POST", "/caixa", c).await["itens"][0].clone()
    };
    let c = json!({ "versao": 1, "forma": "credito" });
    let l = aberta("entrada").await;
    assert_eq!(p.certo(Financeiro, "POST", &rota("/caixa/{}/confirmar", &l), c.clone()).await["taxa"], 1110);
    let l = aberta("saida").await;
    assert_eq!(p.certo(Financeiro, "POST", &rota("/caixa/{}/confirmar", &l), c).await["taxa"], 0);
}

/// O desconto antes de receber fala da conta aberta, não de dinheiro que já entrou.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_desconto_sem_pin_fala_da_conta_aberta(dono: PgPool) {
    let p = palco(dono).await;
    let c = json!({ "tipo": "entrada", "descricao": "Consulta", "valor": 40_000, "vence_em": p.hoje.to_string() });
    let l = p.certo(Financeiro, "POST", "/caixa", c).await["itens"][0].clone();
    let r = rota("/caixa/{}/desconto", &l);
    let corpo = json!({ "versao": 1, "valor": 5000, "motivo": "Cliente antigo" });
    p.barrados(&[Recepcao], "POST", &r, corpo.clone()).await;
    let (st, v) = p.pede(Financeiro, "POST", &r, corpo.clone()).await;
    assert_eq!((st.as_u16(), v["erro"]["codigo"].as_str()), (422, Some("falta_pin")), "{v}");
    assert!(!v["erro"]["mensagem"].as_str().unwrap().contains("já entrou"), "{v}");
    let l = p.certo(Financeiro, "POST", &r, com(corpo, json!({ "pin": apoio::PIN }))).await;
    assert_eq!((&l["valor"], &l["desconto"]), (&json!(35_000), &json!(5000)));
}

/// O sinal entra hoje, e o que falta é da consulta: vence no dia dela, anda com ela e não se cobra se ela não acontecer.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_resto_do_sinal_vence_no_dia_da_consulta(dono: PgPool) {
    apoio::poe_relogio(&dono).await;
    let p = palco(dono).await;
    p.b.acerta("2027-02-22 12:00").await;
    let h = horario(&p).await;
    let no_dia = async |dia: &str| {
        sqlx::query("update compromissos set situacao = 'marcado', inicio = $2::timestamptz, fim = $2::timestamptz + interval '30 min' where id = $1")
            .bind(h)
            .bind(time::OffsetDateTime::parse(&format!("{dia}T18:00:00Z"), &time::format_description::well_known::Rfc3339).unwrap())
            .execute(&p.b.dono)
            .await
            .unwrap();
    };
    let situacao = async |s: &str| {
        sqlx::query("update compromissos set situacao = $2, motivo = 'teste' where id = $1")
            .bind(h)
            .bind(s)
            .execute(&p.b.dono)
            .await
            .unwrap();
    };
    let deve = async || p.certo(Financeiro, "GET", "/devedores", Value::Null).await["soma"].clone();
    let aberta = async || -> (String, i64) {
        sqlx::query_as(
            "select vence_em::text, valor from lancamentos where situacao = 'previsto' and dia = vence_em",
        )
        .fetch_one(&p.b.dono)
        .await
        .unwrap()
    };
    no_dia("2027-03-10").await;
    p.certo(Recepcao, "POST", &format!("/balcao/{h}"), json!({ "valor": 10_000, "forma": "pix" })).await;
    assert_eq!(aberta().await, ("2027-03-10".into(), 30_000));
    let entrou: String =
        sqlx::query_scalar("select dia::text from lancamentos where situacao = 'confirmado'")
            .fetch_one(&p.b.dono)
            .await
            .unwrap();
    assert_eq!(entrou, "2027-02-22", "o sinal conta no dia em que entrou");
    p.b.acerta("2027-02-23 12:00").await;
    assert_eq!(deve().await, 0, "pagou o sinal ontem e não deve nada");

    // Remarcada, o vencimento vai junto, para depois e para antes.
    no_dia("2027-03-20").await;
    assert_eq!(aberta().await.0, "2027-03-20");
    p.b.acerta("2027-03-15 12:00").await;
    assert_eq!(deve().await, 0);
    no_dia("2027-03-14").await;
    assert_eq!((aberta().await.0, deve().await), ("2027-03-14".into(), json!(30_000)));
    // Cancelada, não cobra. Voltou a valer, a conta volta.
    situacao("cancelado").await;
    assert_eq!(
        (deve().await, p.conta("select count(*) from lancamentos where situacao = 'previsto'").await),
        (json!(0), 0)
    );
    assert_eq!(
        p.conta("select count(*) from lancamentos where situacao = 'confirmado'").await,
        1,
        "o sinal continua"
    );
    situacao("marcado").await;
    assert_eq!((aberta().await, deve().await), (("2027-03-14".into(), 30_000), json!(30_000)));
    // O dia que alguém combinou com a pessoa vale mais que o da consulta.
    let (id, versao): (Uuid, i32) =
        sqlx::query_as("select id, versao from lancamentos where situacao = 'previsto'")
            .fetch_one(&p.b.dono)
            .await
            .unwrap();
    p.certo(
        Financeiro,
        "POST",
        &format!("/caixa/{id}/adiar"),
        json!({ "versao": versao, "para": "2027-04-05" }),
    )
    .await;
    no_dia("2027-03-25").await;
    assert_eq!(aberta().await.0, "2027-04-05");
}

/// Cobrar só o sinal por Pix também deixa o resto para o dia da consulta.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_sinal_cobrado_por_pix_nao_adianta_o_resto(dono: PgPool) {
    let p = palco(dono).await;
    let h = horario(&p).await;
    p.sql("update compromissos set situacao = 'marcado', inicio = inicio + interval '16 days', fim = fim + interval '16 days'").await;
    p.certo(Recepcao, "POST", &format!("/balcao/{h}"), json!({ "valor": 10_000 })).await;
    assert_eq!(
        p.conta("select count(*) from lancamentos where situacao = 'previsto' and vence_em = (now() at time zone 'America/Sao_Paulo')::date + 16").await,
        2
    );
}

/// O dinheiro voltou inteiro: a visita não reaparece para cobrar. Quem quiser cobrar de novo escolhe ela.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn devolvida_por_inteiro_nao_volta_a_cobrar_sozinha(dono: PgPool) {
    let p = palco(dono).await;
    let h = horario(&p).await;
    let balcao = format!("/balcao/{h}");
    p.sql("update compromissos set situacao = 'atendimento'").await;
    p.sql("update compromissos set situacao = 'finalizado'").await;
    let feito = p.certo(Recepcao, "GET", &balcao, Value::Null).await["feitos"][0]["id"].clone();
    let paga = || json!({ "valor": 40_000, "forma": "pix", "feitos": [feito] });
    let l = p.certo(Recepcao, "POST", &balcao, paga()).await;
    let r = rota("/caixa/{}/devolver", &l);
    let previa = p.certo(Financeiro, "GET", &r, Value::Null).await;
    assert!(previa["fica"].to_string().contains("não volta a cobrar sozinho"), "{previa}");
    let quantos = async || {
        let saida = p.certo(Recepcao, "GET", "/balcao/saida", Value::Null).await;
        let sem = p.certo(Recepcao, "GET", "/balcao/sem-conta", Value::Null).await;
        let pessoa =
            p.certo(Recepcao, "GET", &format!("/balcao/paciente/{}", p.paciente()), Value::Null).await;
        let v = p.certo(Recepcao, "GET", &balcao, Value::Null).await;
        let n = |v: &Value| v.as_array().unwrap().len();
        assert_eq!(n(&v["feitos"]), n(&pessoa["feitos"]));
        assert_eq!(n(&v["devolvidos"]), n(&pessoa["devolvidos"]));
        (n(&saida["itens"]), sem["n"].as_i64().unwrap(), n(&v["feitos"]), n(&v["devolvidos"]))
    };
    let devolve = |l: &Value, quanto: i64| json!({ "versao": l["versao"], "valor": quanto, "forma": "pix", "motivo": "Desistiu", "pin": apoio::PIN });
    // Uma parte: o atendimento continua pago.
    let v = p.certo(Financeiro, "POST", &r, devolve(&l, 15_000)).await;
    assert_eq!(quantos().await, (0, 0, 0, 0));
    let corpo = devolve(&v["pagamento"], 25_000);
    p.b.vai_e_volta(Financeiro, "POST", &r, corpo.clone()).await;
    let versao: i32 = sqlx::query_scalar("select versao from lancamentos where id = $1::uuid")
        .bind(l["id"].as_str().unwrap())
        .fetch_one(&p.b.dono)
        .await
        .unwrap();
    p.certo(Financeiro, "POST", &r, com(corpo, json!({ "versao": versao }))).await;
    assert_eq!(quantos().await, (0, 0, 0, 1), "devolvida, fica de lado");
    // A pessoa voltou atrás e pagou: conta de novo para quem atendeu.
    let l = p.certo(Recepcao, "POST", &balcao, paga()).await;
    assert_eq!(quantos().await, (0, 0, 0, 0));
    assert_eq!(
        p.conta("select count(*) from producao where situacao = 'recebido' and devolvida_em is null").await,
        1
    );
    // Cancelar esse pagamento, que era engano, volta a pedir: aí o dinheiro ainda não entrou.
    let c = json!({ "versao": l["versao"], "motivo": "Lançado por engano", "pin": apoio::PIN });
    p.certo(Financeiro, "POST", &rota("/caixa/{}/cancelar", &l), c).await;
    assert_eq!(quantos().await.2, 1);
}
