#![allow(clippy::unwrap_used)]
//! Cada aviso por e-mail, do que acontece na clínica até a caixa de quem precisa saber. E quem não pode receber nada.
mod comum;

use apoio::Banca;
use axum::{
    body::Body,
    http::{Request, StatusCode as S, header},
};
use comum::{
    banca,
    caixa::{Correio, SENHA, confirmado, lido, liga, poe_senha, qual},
    codigo, contrata, entra,
    stripe::Stripe,
};
use nucleo::{Cargo, novo_id};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::{Duration, OffsetDateTime};
use tower::ServiceExt;
use uuid::Uuid;

const NOVA: &str = "ponte larga 41";
const NAIR: &str = "nair@lumiar.exemplo";
const GERENCIA: &str = "gerencia@lumiar.exemplo";

struct Cena {
    b: Banca,
    painel: String,
    correio: Correio,
}

impl Cena {
    /// Correio ligado, as duas clínicas com contrato e todo mundo com o e-mail provado.
    async fn nova(dono: PgPool) -> Self {
        let b = banca(dono).await;
        contrata(&b).await;
        let painel = entra(&b).await;
        let correio = Correio::abre().await;
        liga(&b, &painel, correio.porta).await;
        poe_senha(&b).await;
        confirmado(&b).await;
        Self { b, painel, correio }
    }
    async fn roda(&self, sql: &str) {
        sqlx::raw_sql(sqlx::AssertSqlSafe(sql)).execute(&self.b.dono).await.unwrap();
    }
    async fn conta(&self, sql: &str) -> i64 {
        sqlx::query_scalar(sqlx::AssertSqlSafe(sql)).fetch_one(&self.b.dono).await.unwrap()
    }
    /// Passa a folga de todo aviso e entrega o que houver: para quem foi, qual é e a mensagem.
    async fn chega(&self) -> Vec<(String, String, String)> {
        self.roda("update correio_avisos set proxima_em = now() where situacao = 'espera'").await;
        while plataforma::manda_ja(&self.b.app).await.unwrap() > 0 {}
        let mut l: Vec<_> =
            self.correio.tira().into_iter().map(|(para, m)| (para, qual(&m), lido(&m))).collect();
        l.sort();
        l
    }
    /// Uma mensagem só, e é esta.
    async fn chega_uma(&self, para: &str, qual: &str) -> String {
        let mut l = self.chega().await;
        let quais: Vec<_> = l.iter().map(|x| (&*x.0, &*x.1)).collect();
        assert_eq!(quais, [(para, qual)]);
        l.remove(0).2
    }
    async fn nada(&self, porque: &str) {
        let l = self.chega().await;
        assert!(l.is_empty(), "{porque}: {:?}", l.iter().map(|x| (&x.0, &x.1)).collect::<Vec<_>>());
    }
    async fn no_painel(&self, metodo: &str, rota: &str, corpo: Value) -> Value {
        let (st, _, v) = self.b.pede_cru("painel", Some(&self.painel), metodo, rota, Some(corpo)).await;
        assert!(st.is_success(), "{metodo} {rota}: {st} {v}");
        v
    }
    /// A mensalidade da primeira clínica vence hoje, ou no dia 1º se hoje passa do 28. A outra segue em teste.
    async fn com_mensalidade_perto(&self) {
        let k = self.b.casas[0].id;
        self.roda(&format!(
            "update contratos set dia_vence = case when extract(day from h) <= 28 then extract(day from h)::int else 1 end, \
                 nasceu_em_teste = clinica_id <> '{k}', teste_ate = case when clinica_id <> '{k}' then current_date + 40 end \
               from (select now() at time zone 'America/Sao_Paulo' as h) x; \
             insert into plataforma_receita (clinica_id, quando, tipo, contava, conta, de, para, cheio) \
               select id, now() - interval '1 minute', 'entrou', false, true, 0, 100, 100 from clinicas"
        ))
        .await;
    }
    async fn entra_de(&self, email: &str, navegador: &str) {
        let p = Request::post("/entrar")
            .header(header::HOST, "lumiar.localhost:8081")
            .header("x-silvea", "1")
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::USER_AGENT, navegador)
            .body(Body::from(json!({ "email": email, "senha": SENHA }).to_string()))
            .unwrap();
        assert_eq!(self.b.rotas.clone().oneshot(p).await.unwrap().status(), S::NO_CONTENT);
    }

    /// Os dois pacientes, um em cada clínica, com e-mail e nascimento. Só a primeira clínica manda e-mail a paciente.
    async fn com_pacientes(dono: PgPool) -> Self {
        let c = Self::nova(dono).await;
        c.roda(
            "update pacientes p set nascimento = '1968-03-14', email = 'nair@' || c.slug || '.exemplo' \
               from clinicas c where c.id = p.clinica_id; \
             insert into tipos_atendimento (clinica_id, id, nome, duracao_min) select id, id, 'Infusão de ferro', 30 from clinicas",
        )
        .await;
        c.b.recurso(c.b.casas[0].id, "email_paciente", "ligado").await;
        c.b.recurso(c.b.casas[1].id, "email_paciente", "fora").await;
        c
    }
    async fn marca(&self, n: usize, em: OffsetDateTime, serie: Option<(Uuid, i16)>) -> Uuid {
        let (id, k) = (novo_id(), &self.b.casas[n]);
        sqlx::query(
            "insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, criado_por, serie_id, serie_n) \
             values ($1, $2, $3, $4, $1, $5, $5 + interval '30 minutes', $6, $7, $8)",
        )
        .bind(k.id)
        .bind(id)
        .bind(k.paciente)
        .bind(k.profissional)
        .bind(em)
        .bind(k.pessoas[&Cargo::Recepcao].id)
        .bind(serie.map(|s| s.0))
        .bind(serie.map(|s| s.1))
        .execute(&self.b.dono)
        .await
        .unwrap();
        id
    }
    async fn cancela(&self, id: Uuid, motivo: &str) {
        self.roda(&format!(
            "update compromissos set situacao = 'cancelado', motivo = '{motivo}' where id = '{id}'"
        ))
        .await;
    }
    async fn muda(&self, id: Uuid, em: OffsetDateTime) {
        sqlx::query("update compromissos set inicio = $2, fim = $2 + interval '30 minutes' where id = $1")
            .bind(id)
            .bind(em)
            .execute(&self.b.dono)
            .await
            .unwrap();
    }
    /// Como as rotas do documento e do recibo avisam.
    async fn sobre(&self, n: usize, tipo: &'static str, alvo: Uuid) {
        let mut tx = self.b.app.tx_da_clinica(self.b.casas[n].id).await.unwrap();
        nucleo::correio::avisa_sobre(&mut tx, tipo, alvo).await.unwrap();
        tx.commit().await.unwrap();
    }
}

fn daqui(dias: i64) -> OffsetDateTime {
    OffsetDateTime::now_utc().replace_nanosecond(0).unwrap() + Duration::days(dias)
}

/// O que nunca pode estar numa mensagem a paciente.
fn sem_saude(m: &str) {
    for t in ["Nair", "Infusão", "ferro", "Marina", "Falcão", "CRM"] {
        assert!(!m.contains(t), "{t}: {m}");
    }
}

/// O código de seis números, no texto da mensagem.
fn seis(m: &str) -> String {
    let d: Vec<char> = m.chars().collect();
    let vale = |w: &&[char]| {
        w[1..7].iter().all(char::is_ascii_digit) && w[0].is_whitespace() && w[7].is_whitespace()
    };
    d.windows(8).find(vale).map(|w| w[1..7].iter().collect()).unwrap()
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn boas_vindas_so_depois_de_provar_o_email(dono: PgPool) {
    let c = Cena::nova(dono).await;
    c.roda("delete from emails_confirmados").await;
    let prova = async |quem: Cargo| {
        assert_eq!(c.b.pede(0, quem, "POST", "/eu/email/codigo", None).await.0, S::NO_CONTENT);
        plataforma::manda_ja(&c.b.app).await.unwrap();
        let m = c.correio.tira().remove(0).1;
        assert_eq!(qual(&m), "codigo", "antes da prova, só o código");
        let corpo = json!({ "codigo": seis(&lido(&m)), "senha": SENHA });
        let (st, v) = c.b.pede(0, quem, "POST", "/eu/email/confirmar", Some(corpo)).await;
        assert_eq!(st, S::NO_CONTENT, "{v}");
    };
    prova(Cargo::Gerencia).await;
    let m = c.chega_uma(GERENCIA, "boas-vindas").await;
    assert!(m.contains("http://lumiar.localhost:8081"), "{m}");
    prova(Cargo::Recepcao).await;
    c.nada("quem não abriu a clínica não recebe as boas-vindas dela").await;
    // Trocou de endereço e provou de novo: já é de casa.
    c.roda("update usuarios set email = 'outra@lumiar.exemplo' where email = 'gerencia@lumiar.exemplo'")
        .await;
    c.roda("delete from correio").await;
    c.chega_uma(GERENCIA, "email-trocado").await;
    prova(Cargo::Gerencia).await;
    c.nada("boas-vindas é uma vez").await;
}

/// Abre uma clínica pelo convite, só com o que a página pede, e devolve o cookie de quem abriu.
async fn abre_pelo_convite(c: &Cena, teste_dias: i32, slug: &'static str) -> String {
    let convite = json!({ "para": "Lia, do Quintal", "plano": "essencial", "teste_dias": teste_dias, "area": "nutricao" });
    let convite = c.no_painel("POST", "/plataforma/abertura/convites", convite).await;
    let fora = async |rota: &str, corpo: Value| {
        let (st, _, v) = c.b.pede_cru("abrir", None, "POST", rota, Some(corpo)).await;
        assert!(st.is_success(), "{rota}: {st} {v}");
        v
    };
    let v = fora("/abertura/comeco", json!({ "convite": convite["segredo"] })).await;
    assert_eq!(
        v["termos"],
        json!(comum::versao_dos_termos()),
        "a página sabe o que se aceita sem abrir o texto"
    );
    let ficha = json!({ "visita": v["visita"], "area": "nutricao", "jeito": "sozinho", "nome": "Quintal Verde", "slug": slug,
        "pessoa": "Lia Prado", "atende": true, "email": LIA, "senha": "uma frase bem comprida", "termos": v["termos"] });
    let r = fora("/abertura/criar", ficha).await;
    let passe = Some(json!({ "passe": r["passe"] }));
    let (_, h, _) = c.b.pede_cru(slug, None, "POST", "/entrar/chegada", passe).await;
    h[header::SET_COOKIE].to_str().unwrap().split(';').next().unwrap().to_owned()
}
const LIA: &str = "lia@quintal.exemplo";
/// O segredo que confirma o e-mail, de dentro da mensagem como ela viaja: lida, o `=` engole as letras seguintes.
fn da_prova(m: &str) -> &str {
    let i = m.find("/#prova=").unwrap() + 8;
    &m[i..i + 64]
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_parou_no_pagamento_recebe_o_caminho_de_volta(dono: PgPool) {
    let c = Cena::nova(dono).await;
    c.roda("update planos set preco = 100").await;
    let s = Stripe::liga().await;
    s.guarda(&c.b).await;
    let lia = abre_pelo_convite(&c, 0, "quintal").await;
    plataforma::manda_ja(&c.b.app).await.unwrap();
    assert!(c.correio.tira().is_empty(), "quem está pagando agora não recebe nada");
    // Outra clínica com o mesmo e-mail, na mesma semana, não enche a caixa.
    abre_pelo_convite(&c, 0, "quintal-dois").await;
    assert_eq!(c.conta("select count(*) from correio_avisos where tipo = 'falta_pagar'").await, 2);

    c.roda("update correio_avisos set proxima_em = now() where chave = 'primeiro'").await;
    plataforma::manda_ja(&c.b.app).await.unwrap();
    let (para, crua) = c.correio.tira().remove(0);
    assert_eq!(para, LIA);
    assert!(lido(&crua).contains("Falta só o pagamento"));
    assert!(crua.contains("http://quintal.localhost:8081/#prova="), "{crua}");

    // Pagou: o último lembrete morre na fila, e chegam as boas-vindas.
    let na_dela = async |rota: &'static str, corpo: Value| {
        let (st, _, v) = c.b.pede_cru("quintal", Some(&lia), "POST", rota, Some(corpo)).await;
        (st, v)
    };
    // O link do lembrete já serve, mesmo antes de pagar.
    let prova = json!({ "token": da_prova(&crua) });
    assert_eq!(na_dela("/eu/email/link", prova.clone()).await.0, S::NO_CONTENT);
    assert_eq!(codigo(&na_dela("/eu/email/link", prova).await.1), "link_vencido", "serve uma vez");
    let corpo = json!({ "plano": "essencial", "termos": comum::versao_dos_termos() });
    c.roda("insert into assinatura_notas (clinica_id, documento, nome, cep, endereco, numero, bairro, cidade, uf) \
        select id, '52998224725', 'Lia Prado', '01310100', 'Avenida Paulista', '1000', 'Bela Vista', 'São Paulo', 'SP' from clinicas where slug = 'quintal'").await;
    let (st, v) = na_dela("/assinatura/pagar", corpo).await;
    assert_eq!(st, S::OK, "{v}");
    s.paga(v["ir"].as_str().unwrap().rsplit('/').next().unwrap());
    assert_eq!(na_dela("/assinatura/conferir", json!({})).await.1["a_pagar"], false);
    let m = c.chega_uma(LIA, "boas-vindas").await;
    assert!(m.contains("http://quintal.localhost:8081") && !m.contains("#prova="), "já confirmou: {m}");
    c.nada("o último lembrete não sai para quem pagou").await;
}

/// As cartas dos primeiros dias: no dia certo, no passo certo, só para quem abriu, e param quando ela pede.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn as_cartas_dos_primeiros_dias_seguem_a_clinica(dono: PgPool) {
    let c = Cena::nova(dono).await;
    let lia = abre_pelo_convite(&c, 30, "quintal").await;
    c.chega_uma(LIA, "boas-vindas").await;
    // De manhã na clínica, seja que horas forem: o relógio dela é que anda.
    let no_dia = async |dia: i32, mais: &str| {
        c.roda(&format!(
            "update clinicas set fuso = (select name from pg_timezone_names where name ~ '^Etc/GMT[+-]' \
               and extract(hour from now() at time zone name) between 9 and 11 order by name limit 1) where slug = 'quintal'; \
             update primeiros_passos p set aberta_em = now() - interval '{dia} days' from clinicas k where k.id = p.clinica_id and k.slug = 'quintal'; {mais}"
        ))
        .await;
        c.roda("select prepara_cartas_da_chegada()").await;
    };
    no_dia(0, "").await;
    c.nada("no próprio dia já foram as boas-vindas").await;
    no_dia(1, "").await;
    let m = c.chega_uma(LIA, "continuar").await;
    assert!(m.contains("http://quintal.localhost:8081/comecar/salas"), "cai no passo em que parou: {m}");
    assert!(!m.contains("Quintal Verde") && !m.contains("Lia"), "sem nome de ninguém: {m}");
    no_dia(1, "").await;
    c.nada("uma vez só").await;
    no_dia(3, "").await;
    assert!(c.chega_uma(LIA, "ajuda").await.contains("Travou em alguma coisa?"));
    // A da semana espera a prova do endereço.
    no_dia(7, "").await;
    c.nada("e-mail sem prova não recebe a da semana").await;
    c.roda("insert into emails_confirmados (clinica_id, usuario_id, email) select clinica_id, id, email from usuarios where email = 'lia@quintal.exemplo'").await;
    no_dia(7, "").await;
    let (_, _, crua) = {
        c.roda("update correio_avisos set proxima_em = now() where situacao = 'espera'").await;
        while plataforma::manda_ja(&c.b.app).await.unwrap() > 0 {}
        let (para, m) = c.correio.tira().remove(0);
        (para, qual(&m), m)
    };
    assert_eq!(qual(&crua), "semana");
    let i = crua.find("/#cartas=").unwrap() + 9;
    let corpo = json!({ "token": &crua[i..i + 64] });
    let _ = lia;
    let (st, _, v) = c.b.pede_cru("quintal", None, "POST", "/cartas/parar", Some(corpo)).await;
    assert_eq!(st, S::NO_CONTENT, "{v}");
    no_dia(30, "").await;
    c.nada("pediu para parar, parou").await;
}

/// A carta que perdeu o sentido não sai: quem marcou o primeiro horário não lê que travou.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_carta_de_quem_travou_nao_vai_para_quem_andou(dono: PgPool) {
    let c = Cena::nova(dono).await;
    abre_pelo_convite(&c, 30, "quintal").await;
    c.chega_uma(LIA, "boas-vindas").await;
    c.roda("insert into correio_avisos (clinica_id, tipo, usuario_id, email, chave, vale_ate) \
        select clinica_id, 'chegada_3', id, email, 'teste', now() + interval '1 hour' from usuarios where email = 'lia@quintal.exemplo'; \
        insert into pacientes (clinica_id, id, nome) select id, id, 'Nair' from clinicas where slug = 'quintal'; \
        insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, criado_por) \
          select k.id, k.id, k.id, p.id, t.id, now() + interval '1 day', now() + interval '25 hours', u.id from clinicas k \
            join profissionais p on p.clinica_id = k.id join usuarios u on u.clinica_id = k.id \
            join lateral (select id from tipos_atendimento t where t.clinica_id = k.id limit 1) t on true where k.slug = 'quintal'")
        .await;
    c.nada("já há horário na agenda").await;
    assert_eq!(
        c.conta("select count(*) from correio_avisos where tipo = 'chegada_3' and situacao = 'desistiu'")
            .await,
        1
    );
}

/// Com o primeiro horário marcado, a carta do dia seguinte chama para o ensaio. Quem já ensaiou não ouve isso de novo.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_carta_nao_manda_ensaiar_quem_ja_ensaiou(dono: PgPool) {
    let c = Cena::nova(dono).await;
    abre_pelo_convite(&c, 30, "quintal").await;
    c.roda("insert into pacientes (clinica_id, id, nome) select id, id, 'Nair' from clinicas where slug = 'quintal'; \
        insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, criado_por) \
          select k.id, k.id, k.id, p.id, t.id, now() + interval '1 day', now() + interval '25 hours', u.id from clinicas k \
            join profissionais p on p.clinica_id = k.id join usuarios u on u.clinica_id = k.id \
            join lateral (select id from tipos_atendimento t where t.clinica_id = k.id limit 1) t on true where k.slug = 'quintal'")
        .await;
    let passo = async |n: u8| -> String {
        sqlx::query_scalar(
            "select carta_da_chegada(id, 'chegada_1', $1) from clinicas where slug = 'quintal'",
        )
        .bind(vec![n; 32])
        .fetch_one(&c.b.dono)
        .await
        .unwrap()
    };
    assert_eq!(passo(1).await, "atender");
    c.roda("insert into primeiros_vistos (clinica_id, usuario_id, dica) select clinica_id, id, 'ensaio' from usuarios where email = 'lia@quintal.exemplo'").await;
    assert_eq!(passo(2).await, "ensaiou");
}

/// O primeiro lembrete ainda sai com 24h30 de vida: só o de três dias se despede.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn so_o_lembrete_de_tres_dias_diz_que_e_o_ultimo(dono: PgPool) {
    let c = Cena::nova(dono).await;
    c.roda("update planos set preco = 100").await;
    let s = Stripe::liga().await;
    s.guarda(&c.b).await;
    let lia = abre_pelo_convite(&c, 0, "quintal").await;
    let passou = async |chave: &str, tempo: &str| {
        c.roda(&format!(
            "update correio_avisos set criado_em = criado_em - interval '{tempo}', proxima_em = proxima_em - interval '{tempo}', \
             vale_ate = vale_ate - interval '{tempo}' where tipo = 'falta_pagar' and chave = '{chave}'"
        ))
        .await;
        plataforma::manda_ja(&c.b.app).await.unwrap();
        let mut l = c.correio.tira();
        assert_eq!(l.len(), 1, "{chave} com {tempo}");
        l.remove(0).1
    };
    let crua = passou("primeiro", "24 hours 30 minutes").await;
    let m = lido(&crua);
    assert!(!m.contains("última mensagem"), "ainda vem outra: {m}");
    assert!(m.contains("o seu e-mail também fica confirmado"), "{m}");
    // Já confirmou por aquele botão: o último não promete de novo.
    let prova = Some(json!({ "token": da_prova(&crua) }));
    let (st, _, v) = c.b.pede_cru("quintal", Some(&lia), "POST", "/eu/email/link", prova).await;
    assert_eq!(st, S::NO_CONTENT, "{v}");
    let m = lido(&passou("ultimo", "72 hours").await);
    assert!(m.contains("Esta é a última mensagem sobre isso."), "{m}");
    assert!(!m.contains("fica confirmado"), "{m}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_link_do_email_so_serve_a_quem_ja_esta_dentro(dono: PgPool) {
    let c = Cena::nova(dono).await;
    let lia = abre_pelo_convite(&c, 14, "quintal").await;
    plataforma::manda_ja(&c.b.app).await.unwrap();
    let (para, crua) = c.correio.tira().remove(0);
    assert_eq!(
        (para.as_str(), qual(&crua).as_str()),
        (LIA, "boas-vindas"),
        "sem o que pagar, chegam na hora"
    );
    let prova = json!({ "token": da_prova(&crua) });
    let tenta = async |cookie: Option<&str>| {
        c.b.pede_cru("quintal", cookie, "POST", "/eu/email/link", Some(prova.clone())).await
    };
    // Caiu na caixa errada: sem a sessão dela, o link não confirma nem abre nada.
    assert_eq!(tenta(None).await.0, S::UNAUTHORIZED);
    let (st, v) = c.b.pede(0, Cargo::Gerencia, "POST", "/eu/email/link", Some(prova.clone())).await;
    assert_eq!(
        (st, codigo(&v)),
        (S::UNPROCESSABLE_ENTITY, "link_vencido"),
        "na clínica do vizinho também não"
    );
    assert_eq!(
        c.conta("select count(*) from emails_confirmados where email = 'lia@quintal.exemplo'").await,
        0
    );
    // Trocou o e-mail depois da mensagem: o link era do outro.
    c.roda("update usuarios set email = 'outra@quintal.exemplo' where email = 'lia@quintal.exemplo'").await;
    assert_eq!(codigo(&tenta(Some(&lia)).await.2), "link_vencido");
    c.roda("update usuarios set email = 'lia@quintal.exemplo' where email = 'outra@quintal.exemplo'").await;
    assert_eq!(tenta(Some(&lia)).await.0, S::NO_CONTENT);
    let (_, _, eu) = c.b.pede_cru("quintal", Some(&lia), "GET", "/eu", None).await;
    let u = &eu["usuario"];
    assert_eq!(
        (&u["email_confirmado"], &u["tem_pin"], &u["tem_conselho"]),
        (&json!(true), &json!(false), &json!(false)),
        "o PIN e o registro ficam para depois: {eu}"
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_entra_na_equipe_recebe_um_aviso_sem_segredo(dono: PgPool) {
    let c = Cena::nova(dono).await;
    c.roda("update contratos set plano_id = 'rede'").await;
    let id = novo_id();
    let bia = "bia@lumiar.exemplo";
    let nova = json!({ "id": id, "nome": "Bia Reis", "email": bia, "cargo": "Recepcao", "senha": NOVA });
    for _ in 0..2 {
        let (st, v) = c.b.pede(0, Cargo::Gerencia, "POST", "/equipe", Some(nova.clone())).await;
        assert!(st.is_success(), "{v}");
    }
    let m = c.chega_uma(bia, "equipe").await;
    assert!(!m.contains(NOVA) && !m.contains("Bia") && !m.contains("#nova="), "{m}");
    // Ela ainda não provou que o endereço é dela: o que mexer na conta não vai para lá.
    c.roda(&format!("select avisa_pessoa('{id}', 'senha_trocada', 'x', '{{}}', interval '1 day')")).await;
    c.nada("endereço sem prova").await;
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn mexeram_na_conta_a_pessoa_fica_sabendo(dono: PgPool) {
    let c = Cena::nova(dono).await;
    let r = Cargo::Recepcao;
    let eu = "recepcao@lumiar.exemplo";

    // A primeira entrada é a pessoa chegando. O segundo aparelho avisa, e uma vez só.
    let pc = "Mozilla/5.0 (Windows NT 10.0) AppleWebKit/537.36 Chrome/140.0 Safari/537.36";
    let cel =
        "Mozilla/5.0 (iPhone; CPU iPhone OS 19_0 like Mac OS X) Version/19.0 Mobile/15E148 Safari/604.1";
    c.entra_de(eu, pc).await;
    c.nada("a primeira de todas").await;
    c.entra_de(eu, pc).await;
    c.nada("o mesmo aparelho").await;
    c.entra_de(eu, cel).await;
    c.chega_uma(eu, "aparelho").await;
    c.entra_de(eu, cel).await;
    c.nada("já avisou deste").await;

    let (_, f) = c.b.pede(0, r, "POST", "/eu/fator", Some(json!({ "senha": SENHA }))).await;
    let com = |n: i64| json!({ "codigo": apoio::codigo_de(&f["segredo"], n), "senha": SENHA });
    let (st, v) = c.b.pede(0, r, "POST", "/eu/fator/confirmar", Some(com(0))).await;
    assert!(st.is_success(), "{v}");
    c.chega_uma(eu, "dois-passos").await;
    let (st, v) = c.b.pede(0, r, "POST", "/eu/fator/desligar", Some(com(1))).await;
    assert!(st.is_success(), "{v}");
    c.chega_uma(eu, "um-passo").await;

    let troca = json!({ "atual": SENHA, "nova": NOVA });
    let (st, v) = c.b.pede(0, r, "PUT", "/eu/senha", Some(troca)).await;
    assert!(st.is_success(), "{v}");
    let m = c.chega_uma(eu, "senha-trocada").await;
    assert!(!m.contains(NOVA) && !m.contains("#nova="), "{m}");

    // O e-mail trocado conta ao endereço de antes, sem dizer o novo inteiro.
    c.roda("update usuarios set email = 'invasor@fora.exemplo' where email = 'recepcao@lumiar.exemplo'")
        .await;
    let m = c.chega_uma(eu, "email-trocado").await;
    assert!(m.contains("i***@fora.exemplo") && !m.contains("invasor"), "{m}");
    let fora = format!("select count(*) from correio_avisos where clinica_id = '{}'", c.b.casas[1].id);
    assert_eq!(c.conta(&fora).await, 0, "a vizinha não tem nada com isso");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_painel_conta_da_ajuda_do_plano_e_do_vencimento(dono: PgPool) {
    let c = Cena::nova(dono).await;
    let k = c.b.casas[0].id;
    let id = novo_id();
    c.roda(&format!(
        "insert into ajuda_chamados (clinica_id, id, usuario_id, quem, assunto) values ('{k}', '{id}', '{}', 'Bia', 'A agenda não abre')",
        c.b.casas[0].pessoas[&Cargo::Recepcao].id
    ))
    .await;
    let rota = format!("/plataforma/chamados/{id}/mensagens");
    c.no_painel("POST", &rota, json!({ "texto": "Só entre nós: ligar amanhã", "interna": true })).await;
    c.nada("a conversa de dentro fica dentro").await;
    let m = json!({ "id": novo_id(), "texto": "Já arrumamos a sala" });
    c.no_painel("POST", &rota, m.clone()).await;
    c.no_painel("POST", &rota, m).await;
    let m = c.chega_uma("recepcao@lumiar.exemplo", "ajuda").await;
    assert!(!m.contains("arrumamos") && !m.contains("não abre"), "o texto fica no sistema: {m}");

    let rota = format!("/plataforma/clinicas/{k}");
    for versao in [1, 2] {
        c.no_painel("PATCH", &rota, json!({ "versao": versao, "plano": "clinica" })).await;
        if versao == 1 {
            assert!(c.chega_uma(GERENCIA, "plano").await.contains("Essencial"));
        } else {
            c.nada("o mesmo plano não é mudança").await;
        }
    }

    // A mensalidade: perto do dia, uma vez no mês, só a quem deve. A vizinha ainda está em teste.
    c.com_mensalidade_perto().await;
    c.roda("select prepara_avisos(); select prepara_avisos()").await;
    let m = c.chega_uma(GERENCIA, "vencimento").await;
    assert!(!m.contains("R$"), "o valor se vê lá dentro: {m}");
    c.roda("select prepara_avisos()").await;
    c.nada("uma vez no mês").await;
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn vencimento_so_a_quem_ainda_deve(dono: PgPool) {
    let c = Cena::nova(dono).await;
    c.com_mensalidade_perto().await;
    let k = c.b.casas[0].id;
    let assina = |s: &str| {
        format!(
            "insert into assinaturas (clinica_id, fornecedor, cliente, fora, situacao, plano_id, valor, atrasada_desde) \
               values ('{k}', 'stripe', 'cus_1', 'sub_1', '{s}', 'essencial', 100, \
                 case when '{s}' in ('atrasada', 'cancelada') then current_date end)"
        )
    };
    // `meses` conta a partir do mês que vence.
    let fatura = |s: &str, meses: i32| {
        format!(
            "insert into plataforma_faturas (clinica_id, mes, valor, situacao, em, como) \
               select '{k}', m, 100, '{s}', case when '{s}' = 'paga' then m end, case when '{s}' = 'paga' then 'Pix' end \
               from (select (date_trunc('month', h) + make_interval(months => {meses} + (extract(day from h) > 28)::int))::date as m \
                 from (select now() at time zone 'America/Sao_Paulo' as h) x) y"
        )
    };
    let limpa = "delete from assinaturas; delete from plataforma_faturas; delete from correio_avisos";
    let prepara = "select prepara_avisos()";
    let na_fila = "select count(*) from correio_avisos where tipo = 'vencimento' and situacao = 'espera'";

    let quites = ["marcada", "ativa", "atrasada", "cancelada"].map(|s| (s, assina(s)));
    for (qual, sql) in quites.into_iter().chain(["paga", "perdoada"].map(|s| (s, fatura(s, 0)))) {
        c.roda(&sql).await;
        c.roda(prepara).await;
        c.nada(&format!("{qual} antes do aviso")).await;
        c.roda(limpa).await;

        // O aviso já esperava a hora quando a clínica assinou ou pagou.
        c.roda(prepara).await;
        assert_eq!(c.conta(na_fila).await, 1, "{qual}");
        c.roda(&sql).await;
        c.nada(&format!("{qual} com o aviso na fila")).await;
        assert_eq!(c.conta(na_fila).await, 0, "{qual}: o aviso não fica esperando");
        c.roda(limpa).await;
    }

    // Só abriu a página de pagar, a conta segue aberta, ou o pago foi o mês de antes: ainda deve, e recebe um só.
    for (qual, sql) in
        [("espera", assina("espera")), ("aberta", fatura("aberta", 0)), ("mês de antes", fatura("paga", -1))]
    {
        c.roda(&sql).await;
        c.roda(prepara).await;
        c.roda(prepara).await;
        assert_eq!(c.conta(na_fila).await, 1, "{qual}");
        let m = c.chega_uma(GERENCIA, "vencimento").await;
        assert!(!m.contains("não cobra"), "a mensalidade é cobrada, e o aviso não diz o contrário: {m}");
        c.roda(limpa).await;
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn assinar_outro_plano_avisa_uma_vez(dono: PgPool) {
    let c = Cena::nova(dono).await;
    c.roda("update planos set usuarios_ate = 200, preco = 100").await;
    let s = Stripe::liga().await;
    s.guarda(&c.b).await;
    let confere = async || {
        c.roda("update assinaturas set proxima_em = now()").await;
        plataforma::cobra_ja(&c.b.app).await.unwrap();
    };
    let (_, v) = c.b.pede(0, Cargo::Gerencia, "GET", "/assinatura", None).await;
    let corpo = json!({ "plano": "clinica", "termos": v["termos"]["versao"] });
    let (st, v) = c.b.pede(0, Cargo::Gerencia, "POST", "/assinatura/pagar", Some(corpo)).await;
    assert_eq!(st, S::OK, "{v}");
    confere().await;
    c.nada("abrir a página de pagar não muda o plano").await;
    s.paga(v["ir"].as_str().unwrap().rsplit('/').next().unwrap());
    confere().await;
    let m = c.chega_uma(GERENCIA, "plano").await;
    assert!(m.contains("Essencial"), "diz de qual plano saiu: {m}");
    confere().await;
    confere().await;
    c.nada("a mesma resposta do fornecedor não é outra mudança").await;
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn falha_publica_avisa_e_a_volta_so_quem_soube(dono: PgPool) {
    let c = Cena::nova(dono).await;
    c.roda(&format!(
        "insert into plataforma_incidentes (id, regra, nivel, titulo, texto) values ('{}', 'demora', 'mal', 'Disco cheio', 'interno')",
        novo_id()
    ))
    .await;
    c.nada("ninguém decidiu contar").await;
    c.roda("update plataforma_incidentes set publico = true, titulo_publico = 'A agenda está demorando'")
        .await;
    let l = c.chega().await;
    assert_eq!(l.len(), 2, "a gerência das duas clínicas");
    assert!(
        l.iter().all(|x| x.1 == "instavel" && x.0.starts_with("gerencia@") && !x.2.contains("Disco cheio"))
    );
    c.roda("update plataforma_incidentes set fechou_em = now()").await;
    let l = c.chega().await;
    assert!(l.len() == 2 && l.iter().all(|x| x.1 == "de-volta"));
    c.nada("acabou").await;

    // Caiu e voltou antes de a mensagem sair: ninguém precisa saber de nada.
    c.roda(&format!(
        "insert into plataforma_incidentes (id, regra, nivel, titulo, texto, publico, titulo_publico) \
           values ('{}', 'outra', 'mal', 'Falha', 'interno', true, 'Entrar está falhando'); \
         update plataforma_incidentes set fechou_em = now() where fechou_em is null",
        novo_id()
    ))
    .await;
    c.nada("durou menos que a folga").await;
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_convite_sai_na_hora_ou_diz_que_nao_saiu(dono: PgPool) {
    let c = Cena::nova(dono).await;
    let rota = "/plataforma/abertura/convites";
    let com =
        |e: &str| json!({ "para": "Lia, da Horta", "plano": "essencial", "teste_dias": 14, "email": e });
    let v = c.no_painel("POST", rota, com(" Lia@Horta.exemplo ")).await;
    assert_eq!(v["email"], json!({ "foi": true }));
    let (para, m) = c.correio.tira().remove(0);
    assert_eq!((&*para, &*qual(&m)), ("lia@horta.exemplo", "abrir"));
    let m = lido(&m);
    assert!(m.contains(&format!("/abrir/#{}", v["segredo"].as_str().unwrap())), "{m}");
    assert!(!m.contains("Lia, da Horta"), "a anotação de quem convida não vai: {m}");
    // Não saiu: o convite vale do mesmo jeito, e a tela sabe.
    let v = c.no_painel("POST", rota, com("recusado@horta.exemplo")).await;
    assert!(v["email"]["foi"] == false && v["segredo"].is_string(), "{v}");
    let v = c.no_painel("POST", rota, com("")).await;
    assert!(v["email"].is_null(), "{v}");
    let (st, _, v) = c.b.pede_cru("painel", Some(&c.painel), "POST", rota, Some(com("lia arroba"))).await;
    assert_eq!((st, codigo(&v)), (S::UNPROCESSABLE_ENTITY, "email_invalido"));
}

/// O link só aparece nesta resposta: nada do que acontece com o e-mail pode levar ele embora.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_convite_volta_com_o_link_mesmo_se_o_correio_nao_responde(dono: PgPool) {
    let c = Cena::nova(dono).await;
    let rota = "/plataforma/abertura/convites";
    let com = json!({ "para": "Lia, da Horta", "plano": "essencial", "email": "lia@horta.exemplo" });
    let erro =
        "select count(*) from plataforma_provedores where id = 'email' and ultimo_erro like '%a tempo'";

    // Atende a ligação e nunca fala.
    let mudo = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    liga(&c.b, &c.painel, mudo.local_addr().unwrap().port()).await;
    let agora = std::time::Instant::now();
    let v = c.no_painel("POST", rota, com.clone()).await;
    assert!(v["email"]["foi"] == false && v["segredo"].is_string(), "{v}");
    assert!(agora.elapsed().as_secs() < 8, "a rota é cortada em 10 s, e o link iria junto");
    assert_eq!(c.conta(erro).await, 1, "o painel conta por que não saiu");

    // O e-mail saiu e a anotação falhou: o convite volta do mesmo jeito.
    liga(&c.b, &c.painel, c.correio.porta).await;
    c.roda("alter table plataforma_provedores rename column usado_em to usado_em_fora").await;
    let v = c.no_painel("POST", rota, com).await;
    assert!(v["email"]["foi"] == true && v["segredo"].is_string(), "{v}");
    assert_eq!(c.correio.tira().len(), 1);
    assert_eq!(c.conta("select count(*) from abertura_convites").await, 2);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_paciente_nao_recebe_nada_ate_a_silvea_liberar(dono: PgPool) {
    let c = Cena::com_pacientes(dono).await;
    c.roda("delete from recursos_clinica").await;
    for n in 0..2 {
        c.b.app.esquece_modulos(c.b.casas[n].id).await;
        c.sobre(n, "documento", novo_id()).await;
        c.marca(n, daqui(5), None).await;
    }
    assert_eq!(c.conta("select count(*) from correio_avisos").await, 0, "nasce desligado em todas");
    // A gerência não libera sozinha o que a Silvea não deu.
    c.roda(
        "insert into modulos_clinica (clinica_id, modulo, estado) select id, 'email_paciente', 'ligado' from clinicas",
    )
    .await;
    c.b.app.esquece_modulos(c.b.casas[0].id).await;
    c.marca(0, daqui(6), None).await;
    c.nada("ligado na clínica e não liberado no painel").await;

    c.roda("delete from modulos_clinica where modulo = 'email_paciente'").await;
    c.b.recurso(c.b.casas[0].id, "email_paciente", "ligado").await;
    for n in 0..2 {
        c.marca(n, daqui(7), None).await;
    }
    c.chega_uma(NAIR, "marcada").await;
    // Saiu do ar com um aviso na fila: ele não sai.
    c.marca(0, daqui(8), None).await;
    c.b.recurso(c.b.casas[0].id, "email_paciente", "fora").await;
    c.nada("tirado pelo painel").await;
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_horario_conta_so_o_que_a_pessoa_nao_sabe(dono: PgPool) {
    let c = Cena::com_pacientes(dono).await;
    let h = c.marca(0, daqui(5), None).await;
    assert_eq!(plataforma::manda_ja(&c.b.app).await.unwrap(), 0, "dois minutos de folga");
    let m = c.chega_uma(NAIR, "marcada").await;
    sem_saude(&m);
    assert!(m.contains("http://lumiar.localhost:8081/p#"), "{m}");

    // Mexeu três vezes antes de sair: uma mensagem, do que ela sabia para o que ficou.
    let fica = daqui(7);
    for em in [daqui(6), daqui(9), fica] {
        c.muda(h, em).await;
    }
    sem_saude(&c.chega_uma(NAIR, "remarcada").await);
    c.muda(h, daqui(8)).await;
    c.muda(h, fica).await;
    c.nada("foi e voltou ao mesmo lugar").await;
    c.cancela(h, "A agenda da casa mudou").await;
    let m = c.chega_uma(NAIR, "cancelada").await;
    sem_saude(&m);
    assert!(!m.contains("da casa mudou"), "o motivo fica na clínica: {m}");

    let h = c.marca(0, daqui(3), None).await;
    c.cancela(h, "Engano").await;
    c.nada("marcou e desmarcou na folga").await;
    let h = c.marca(0, daqui(3), None).await;
    c.chega_uma(NAIR, "marcada").await;
    c.cancela(h, "Desmarcou pelo celular").await;
    c.nada("foi ela mesma").await;
    c.marca(0, daqui(-2), None).await;
    c.nada("já passou").await;
    // Apagado de vez, ainda conta que não vale mais.
    let h = c.marca(0, daqui(4), None).await;
    c.chega_uma(NAIR, "marcada").await;
    c.roda(&format!("delete from compromissos where id = '{h}'")).await;
    c.chega_uma(NAIR, "cancelada").await;

    let n = c.conta("select count(*) from auditoria where acao = 'mandou_email' and alvo = 'compromisso'");
    assert_eq!(n.await, 6, "cada mensagem fica no histórico");
    let n = c.conta("select count(*) from correio_avisos where dados::text ~* 'nair|infus|@'");
    assert_eq!(n.await, 0, "a fila não guarda nome, serviço nem endereço");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn serie_conta_uma_vez(dono: PgPool) {
    let c = Cena::com_pacientes(dono).await;
    let (k, s) = (&c.b.casas[0], novo_id());
    c.roda(&format!(
        "insert into series (clinica_id, id, paciente_id, total, criado_por) values ('{}', '{s}', '{}', 3, '{}')",
        k.id,
        k.paciente,
        k.pessoas[&Cargo::Recepcao].id
    ))
    .await;
    let mut l = vec![];
    for n in 1..=3_i16 {
        l.push(c.marca(0, daqui(i64::from(n) * 7), Some((s, n))).await);
    }
    let m = c.chega_uma(NAIR, "marcada").await;
    assert!(m.contains("Mais 2 horários já marcados"), "{m}");
    c.cancela(l[1], "Feriado").await;
    c.chega_uma(NAIR, "cancelada").await;
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_nao_quer_ou_nao_pode_nao_recebe(dono: PgPool) {
    let c = Cena::com_pacientes(dono).await;
    let k = &c.b.casas[0];
    let quer = async |sim: bool| {
        c.roda(&format!(
            "insert into consentimentos (clinica_id, id, paciente_id, finalidade, aceita, origem) \
             values ('{}', '{}', '{}', 'mensagens', {sim}, 'balcão')",
            k.id,
            novo_id(),
            k.paciente
        ))
        .await;
    };
    quer(false).await;
    c.marca(0, daqui(3), None).await;
    c.nada("pediu para não receber").await;
    quer(true).await;
    c.marca(0, daqui(4), None).await;
    c.chega_uma(NAIR, "marcada").await;
    c.roda("update pacientes set nascimento = null").await;
    c.marca(0, daqui(5), None).await;
    let m = c.chega_uma(NAIR, "marcada").await;
    assert!(!m.contains("/p#"), "sem a data de nascimento, o link não abriria: {m}");
    c.roda("update pacientes set email = null").await;
    c.marca(0, daqui(6), None).await;
    c.nada("sem e-mail na ficha").await;
    c.roda("update pacientes set email = 'nair@lumiar.exemplo'; update clinicas set suspensa = true").await;
    c.marca(0, daqui(7), None).await;
    c.nada("clínica suspensa").await;
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn lembrete_da_vespera_uma_vez(dono: PgPool) {
    let c = Cena::com_pacientes(dono).await;
    // O teste roda a qualquer hora: a clínica muda para onde agora é meio-dia.
    let h = i32::from(OffsetDateTime::now_utc().hour());
    c.roda(&format!("update clinicas set fuso = 'Etc/GMT{:+}'", h - 12)).await;
    let id = c.marca(0, daqui(1), None).await;
    c.marca(1, daqui(1), None).await;
    c.chega_uma(NAIR, "marcada").await;
    c.roda("select prepara_avisos()").await;
    c.nada("acabou de saber do horário").await;
    c.roda("update correio_avisos set saiu_em = saiu_em - interval '2 days'").await;
    c.roda("select prepara_avisos(); select prepara_avisos()").await;
    sem_saude(&c.chega_uma(NAIR, "lembrete").await);
    c.roda("select prepara_avisos()").await;
    c.nada("um por dia").await;

    c.roda("delete from correio_avisos; select prepara_avisos()").await;
    c.cancela(id, "Desmarcou pelo celular").await;
    c.nada("desmarcou antes de o lembrete sair").await;
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn documento_e_recibo_chegam_sem_o_conteudo(dono: PgPool) {
    let c = Cena::com_pacientes(dono).await;
    let k = &c.b.casas[0];
    let (d, r, quem) = (novo_id(), novo_id(), k.pessoas[&Cargo::Recepcao].id);
    c.roda(&format!(
        "insert into documentos (clinica_id, id, paciente_id, tipo, assina, titulo, base, texto, situacao, emitido_em, emitido_por, resumo_hash, criado_por) \
           values ('{0}', '{d}', '{1}', 'declaracao', 'recepcao', 'Declaração de infusão', 'x', 'Nair fez infusão', 'emitido', now(), '{quem}', '\\x00', '{quem}'); \
         insert into recibos (clinica_id, id, tipo, ano, numero, paciente_id, pagador, valor, pago_em, dados, emitido_por) \
           values ('{0}', '{r}', 'recibo', 2026, 1, '{1}', 'Nair Coelho', 25000, current_date, '{{\"formas\": [[\"Pix\", 25000]], \"linhas\": [\"Infusão\"]}}', '{quem}')",
        k.id, k.paciente
    ))
    .await;
    c.sobre(0, "documento", d).await;
    c.sobre(0, "documento", d).await;
    let m = c.chega_uma(NAIR, "documento").await;
    sem_saude(&m);
    assert!(!m.contains("Declaração") && m.contains("data de nascimento") && m.contains("/p#"), "{m}");
    let dura = "select count(*) from links where por_email and expira_em > now() + interval '6 days'";
    assert_eq!(c.conta(dura).await, 1, "e-mail se lê dias depois");
    // O link do e-mail e o da recepção valem juntos.
    c.roda(&format!(
        "insert into links (clinica_id, token_hash, paciente_id, assunto, assunto_id, expira_em, criado_por) \
         values ('{}', sha256('x'), '{}', 'documento', '{d}', now() + interval '1 day', '{quem}')",
        k.id, k.paciente
    ))
    .await;
    assert_eq!(c.conta("select count(*) from links where encerrado_em is null").await, 2);

    c.sobre(0, "recibo", r).await;
    let m = c.chega_uma(NAIR, "recibo").await;
    sem_saude(&m);
    assert!(m.contains("250,00") && m.contains("Pix"), "{m}");

    // Cancelado na folga, e o número de um documento do vizinho: nada sai.
    c.roda(
        "delete from correio_avisos; \
         update recibos set cancelado_em = now(), cancelado_por = emitido_por, cancelado_motivo = 'Valor errado'",
    )
    .await;
    c.sobre(0, "recibo", r).await;
    c.b.recurso(c.b.casas[1].id, "email_paciente", "ligado").await;
    c.sobre(1, "documento", d).await;
    c.nada("cancelado, e o que é do vizinho").await;
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_limite_do_dia_nunca_segura_a_seguranca(dono: PgPool) {
    let c = Cena::com_pacientes(dono).await;
    c.roda(&format!(
        "insert into correio_avisos (clinica_id, tipo, alvo_id, chave, situacao, vale_ate, saiu_em) \
         select '{}', 'recibo', gen_random_uuid(), n::text, 'saiu', now() + interval '1 day', now() from generate_series(1, 60) n",
        c.b.casas[0].id
    ))
    .await;
    c.marca(0, daqui(5), None).await;
    let troca = json!({ "atual": SENHA, "nova": NOVA });
    c.b.pede(0, Cargo::Recepcao, "PUT", "/eu/senha", Some(troca)).await;
    c.chega_uma("recepcao@lumiar.exemplo", "senha-trocada").await;
    c.roda("update correio_avisos set saiu_em = now() - interval '2 days' where tipo = 'recibo'").await;
    c.chega_uma(NAIR, "marcada").await;
}

/// Uma clínica que manda muito gasta a parte dela, e não a das vizinhas. O que é da compra não espera o dia virar.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn uma_clinica_nao_gasta_os_emails_das_outras(dono: PgPool) {
    let c = Cena::nova(dono).await;
    let ja = |n: usize, quantos: u8| {
        format!(
            "insert into correio_avisos (clinica_id, tipo, alvo_id, chave, situacao, vale_ate, saiu_em) \
             select '{}', 'recibo', gen_random_uuid(), gen_random_uuid()::text, 'saiu', now() + interval '1 day', now() from generate_series(1, {quantos})",
            c.b.casas[n].id
        )
    };
    c.roda("delete from correio_avisos").await;
    c.roda(
        "insert into correio_avisos (clinica_id, tipo, alvo_id, chave, vale_ate, proxima_em) \
           select k.id, 'recibo', gen_random_uuid(), 'r' || n, now() + interval '1 day', now() - interval '1 hour' \
           from clinicas k cross join generate_series(1, 30) n; \
         insert into correio_avisos (clinica_id, tipo, usuario_id, email, chave, vale_ate, proxima_em) \
           select distinct on (clinica_id) clinica_id, 'plano', id, email, 'p', now() + interval '1 day', now() from usuarios order by clinica_id, id",
    )
    .await;
    c.roda(&ja(0, 15)).await;
    let sai = async |cabem: i32| {
        let mut l: Vec<(String, String, i64)> = sqlx::query_as(
            "select k.slug::text, v.tipo, count(*) from avisos_na_vez($1, 50) v join clinicas k on k.id = v.clinica group by 1, 2",
        )
        .bind(cabem)
        .fetch_all(&c.b.dono)
        .await
        .unwrap();
        l.sort();
        l
    };
    let (a, v) = (c.b.casas[0].slug.to_string(), c.b.casas[1].slug.to_string());
    // Cabem quatro: os dois da compra, e depois a vizinha, que ainda não mandou nada.
    let plano = "plano".to_owned();
    let mut certo =
        vec![(a.clone(), plano.clone(), 1), (v.clone(), plano.clone(), 1), (v.clone(), "recibo".into(), 2)];
    certo.sort();
    assert_eq!(sai(4).await, certo);
    // Sem aperto, cada uma até a sua parte: esta já tinha mandado 15 de 20.
    c.roda("update correio_avisos set proxima_em = now() - interval '1 hour' where situacao = 'espera' and tipo = 'recibo'").await;
    c.roda("update correio_avisos set situacao = 'saiu', saiu_em = now() where tipo = 'plano'").await;
    let mut certo = vec![(a, "recibo".to_owned(), 5), (v, "recibo".to_owned(), 20)];
    certo.sort();
    assert_eq!(sai(100).await, certo);
}

/// Esqueceu o endereço da clínica: ele chega no e-mail de quem entra, e a página não diz se o e-mail existe.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_esqueceu_o_endereco_recebe_por_email(dono: PgPool) {
    let c = Cena::nova(dono).await;
    let lia = abre_pelo_convite(&c, 14, "quintal").await;
    assert!(!lia.is_empty());
    c.chega_uma(LIA, "boas-vindas").await;
    let acha = async |email: &str| {
        let corpo = Some(json!({ "email": email }));
        let (st, _, v) = c.b.pede_cru("abrir", None, "POST", "/abertura/achar", corpo).await;
        (st, v)
    };
    assert_eq!(acha("ninguem@quintal.exemplo").await, (S::ACCEPTED, Value::Null));
    c.nada("quem não existe não recebe").await;
    for _ in 0..2 {
        assert_eq!(acha(" Lia@Quintal.exemplo ").await, (S::ACCEPTED, Value::Null), "a mesma resposta");
    }
    plataforma::manda_ja(&c.b.app).await.unwrap();
    let mut veio = c.correio.tira();
    let (para, m) = veio.remove(0);
    assert_eq!((para.as_str(), veio.len()), (LIA, 0), "pedir duas vezes manda uma");
    assert!(lido(&m).contains("http://quintal.localhost:8081"), "{m}");
    // De hora em hora, o dia todo: na quarta vez não sai mais nada, e no dia seguinte volta a sair.
    let quantas = "select count(*) from correio_avisos where tipo = 'endereco'";
    for (hora, ficam) in [(1, 2), (2, 3), (3, 3), (4, 3)] {
        c.roda(&format!("update correio_avisos set chave = chave || ' {hora}' where tipo = 'endereco'"))
            .await;
        c.roda(&format!("select avisa_o_endereco('{LIA}')")).await;
        assert_eq!(c.conta(quantas).await, ficam, "hora {hora}");
    }
    c.roda("update correio_avisos set criado_em = criado_em - interval '25 hours' where tipo = 'endereco'")
        .await;
    c.roda(&format!("select avisa_o_endereco('{LIA}')")).await;
    assert_eq!(c.conta(quantas).await, 4);
    assert_eq!(codigo(&acha("sem arroba").await.1), "email_invalido");
    for _ in 0..3 {
        acha("ninguem@quintal.exemplo").await;
    }
    assert_eq!(acha(LIA).await.0, S::TOO_MANY_REQUESTS, "a rede tem um tanto por hora");
}
