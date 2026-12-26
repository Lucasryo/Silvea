//! A gerência escolhe o banco da clínica na lista e liga. Nada se guarda antes de provar: a Silvea cria uma cobrança de um
//! real e cancela, lê a última hora onde dá para ler, e só então fecha o segredo no cofre. Ligar e trocar pedem PIN, porque dali em diante é o banco quem diz o que foi pago.

use assinatura::ligacao;
use axum::{Json, extract::State};
use nucleo::{App, Erro, Permissao, Resposta, Sessao, banco::Tx, erro::Corpo, saida, sessao::Quem};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::FromRow;
use zeroize::{Zeroize, Zeroizing};

use super::{MODULO, codigos, fala, mercado_pago, olha, quais};
use crate::tipos::{Hora, com_historico, escrita};

#[derive(FromRow, Default)]
struct Guardada {
    ligada: bool,
    segredos: Option<Vec<u8>>,
    mostra: Value,
    certificado_ate: Option<Hora>,
    ligada_em: Option<Hora>,
    olhou_em: Option<Hora>,
    falhas: i32,
    erro: Option<String>,
    versao: i32,
}

async fn guardada(tx: &mut Tx) -> Resposta<Option<Guardada>> {
    Ok(sqlx::query_as(
        "select ligada, segredos, mostra, certificado_ate, ligada_em, olhou_em, falhas, erro, versao from pix_banco",
    )
    .fetch_optional(&mut **tx)
    .await?)
}

async fn estado(app: &App, s: &Sessao) -> Resposta<Value> {
    let mut tx = app.tx(s).await?;
    let g = guardada(&mut tx).await?.unwrap_or_default();
    let baixas: i64 = sqlx::query_scalar(
        "select count(*) from pix_entrou where situacao = 'baixou' and criado_em > now() - interval '30 days'",
    )
    .fetch_one(&mut *tx)
    .await?;
    let conferir: i64 = sqlx::query_scalar(
        "select count(*) from pix_entrou where situacao = 'conferir' and visto_em is null",
    )
    .fetch_one(&mut *tx)
    .await?;
    let (tem_chave, email): (bool, Option<String>) = sqlx::query_as(
        "select exists (select 1 from pix_recebe), (select nullif(btrim(email), '') from clinica_ficha)",
    )
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    let estado = match &g {
        g if !g.ligada => "desligada",
        g if g.falhas > 0 => "com_problema",
        _ => "certa",
    };
    Ok(json!({
        "estado": estado, "mostra": g.mostra, "certificado_ate": g.certificado_ate, "ligada_em": g.ligada_em,
        "olhou_em": g.olhou_em, "erro": g.erro, "versao": g.versao, "baixas": baixas, "conferir": conferir,
        "tem_chave": tem_chave, "bancos": quais::BANCOS, "pode_ensaiar": saida::solto(app), "email": email,
    }))
}

/// `GET /pix/banco`: como está a ligação. Nunca devolve segredo.
pub async fn ve(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    if !s.permissoes.tem(Permissao::ConfigurarFaturamento) {
        s.exige(Permissao::VerFinanceiro)?;
    }
    app.exige_modulo(&s, MODULO).await?;
    Ok(Json(estado(&app, &s).await?))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ligar {
    /// Zero na primeira vez.
    versao: i32,
    /// Um da lista de `quais`. Em branco, é "Outro banco".
    #[serde(default)]
    banco: String,
    /// Onde o banco pede um e-mail em cada cobrança: um da clínica.
    #[serde(default)]
    email: String,
    /// Prova sem dinheiro, só na máquina de quem desenvolve.
    #[serde(default)]
    ensaio: bool,
    /// O que vier em branco continua como estava.
    #[serde(default)]
    endereco: String,
    #[serde(default)]
    entrada: String,
    #[serde(default)]
    identificacao: String,
    #[serde(default)]
    segredo: String,
    /// Em base64: o `.pfx`, ou o certificado e a chave.
    #[serde(default)]
    arquivos: Vec<String>,
    #[serde(default)]
    senha: String,
    #[serde(default)]
    pin: String,
}

impl Drop for Ligar {
    fn drop(&mut self) {
        self.segredo.zeroize();
        self.senha.zeroize();
        self.pin.zeroize();
        for a in &mut self.arquivos {
            a.zeroize();
        }
    }
}

/// O começo e o fim não servem para usar: servem para a pessoa reconhecer qual é.
fn fim(t: &str) -> String {
    let n = t.chars().count();
    if n < 12 { String::new() } else { t.chars().skip(n - 4).collect() }
}

fn casa(endereco: &str) -> String {
    endereco.parse::<saida::Url>().ok().and_then(|u| u.host_str().map(str::to_owned)).unwrap_or_default()
}

fn troca(novo: &str, velho: &mut String, falta: &'static str) -> Resposta<()> {
    let novo = novo.trim();
    if !novo.is_empty() {
        if novo.len() > 4000 || novo.contains(char::is_control) {
            return Err(Erro::invalido("falta_banco", falta));
        }
        novo.clone_into(velho);
    }
    if velho.is_empty() { Err(Erro::invalido("falta_banco", falta)) } else { Ok(()) }
}

/// O que a gerência mandou, por cima do que já estava. Trocou de banco, nada do outro continua: a chave de um não vai
/// parar no endereço do outro.
fn junta(b: &Ligar, antes: Option<fala::Segredos>, solto: bool) -> Resposta<fala::Segredos> {
    let q =
        quais::acha(&b.banco).ok_or_else(|| Erro::invalido("falta_banco", "Escolha o banco na lista."))?;
    let mut x = antes.unwrap_or_default();
    if quais::acha(&x.banco).is_none_or(|a| a.id != q.id) {
        x = fala::Segredos::default();
    }
    if b.ensaio && !(solto && q.ensaia) {
        return Err(Erro::invalido("sem_ensaio", "A chave de teste só vale na máquina de quem desenvolve."));
    }
    q.id.clone_into(&mut x.banco);
    x.ensaio = b.ensaio;
    if q.pronto {
        let i = usize::from(b.ensaio);
        q.endereco[i].clone_into(&mut x.endereco);
        q.entrada[i].clone_into(&mut x.entrada);
        if solto && !b.endereco.trim().is_empty() {
            b.endereco.trim().clone_into(&mut x.endereco);
            b.entrada.trim().clone_into(&mut x.entrada);
        }
    } else {
        troca(&b.endereco, &mut x.endereco, "Cole o endereço da API Pix que o banco deu.")?;
        troca(&b.entrada, &mut x.entrada, "Cole o endereço de entrada que o banco deu.")?;
    }
    saida::le_endereco(&x.endereco, solto)?;
    if q.fala == quais::Fala::MercadoPago {
        troca(&b.segredo, &mut x.segredo, "Cole o Access Token, inteiro.")?;
        troca(&b.email, &mut x.email, "Escreva um e-mail da clínica.")?;
        let (antes, depois) = x.email.split_once('@').unwrap_or_default();
        if antes.is_empty() || !depois.contains('.') || x.email.len() > 128 || x.email.contains(' ') {
            return Err(Erro::invalido("falta_banco", "Escreva um e-mail da clínica."));
        }
    } else {
        saida::le_endereco(&x.entrada, solto)?;
        troca(
            &b.identificacao,
            &mut x.identificacao,
            "Cole a identificação, que o banco chama de Client ID.",
        )?;
        troca(&b.segredo, &mut x.segredo, "Cole o segredo, que o banco chama de Client Secret.")?;
        if q.certificado && x.certificado.is_none() && b.arquivos.is_empty() {
            return Err(Erro::invalido(
                "falta_banco",
                "Este banco só responde com o certificado. Envie o arquivo.",
            ));
        }
    }
    Ok(x)
}

/// Cria e cancela uma cobrança de um real. O banco que segue o padrão e não deixa criar ainda serve para ler, e a tela diz
/// por que o código não nasce nele.
async fn prova(
    app: &App,
    s: &Sessao,
    x: &mut fala::Segredos,
    versao: i32,
    casa: &(String, String, String),
) -> Resposta<Option<&'static str>> {
    let agora = time::OffsetDateTime::now_utc();
    let recusou = |r: fala::Recusa| Erro::conflito("banco_recusou", r.diz);
    let cobranca = fala::Cobranca {
        id: nucleo::novo_id(),
        valor: 100,
        chave: &casa.0,
        nome: &casa.1,
        cidade: &casa.2,
        dias: 1,
    };
    x.cria = true;
    fala::esquece(s.clinica.id);
    let banco = fala::Banco { app, clinica: s.clinica.id, versao, s: x };
    let r = match banco.prova(agora, Some(&cobranca)).await {
        Ok(true) => return Ok(None),
        // Aceitou e lê: a ligação presta. Enquanto o código não vem, sai o da chave.
        Ok(false) => return Ok(Some(mercado_pago::DEMORA)),
        Err(r) => r,
    };
    if quais::acha(&x.banco).is_none_or(|q| q.fala != quais::Fala::Padrao) {
        return Err(recusou(r));
    }
    x.cria = false;
    fala::esquece(s.clinica.id);
    let banco = fala::Banco { app, clinica: s.clinica.id, versao, s: x };
    banco.prova(agora, None).await.map_err(recusou)?;
    Ok(Some(r.diz))
}

/// `PUT /pix/banco`
pub async fn liga(State(app): State<App>, Quem(s): Quem, Corpo(b): Corpo<Ligar>) -> Resposta<Json<Value>> {
    s.exige(Permissao::ConfigurarFaturamento)?;
    app.exige_modulo(&s, MODULO).await?;
    let cofre = app.cofre()?;
    let mut tx = app.tx(&s).await?;
    let antes = guardada(&mut tx).await?.unwrap_or_default();
    let casa_pix: Option<(String, String, String)> =
        sqlx::query_as("select chave, nome, cidade from pix_recebe").fetch_optional(&mut *tx).await?;
    tx.commit().await?;
    if antes.versao != b.versao {
        return Err(Erro::VersaoAntiga);
    }
    let Some(casa_pix) = casa_pix else {
        return Err(Erro::conflito("sem_pix", "Cadastre antes a chave Pix da clínica, deste mesmo banco."));
    };
    let abre = || antes.segredos.as_ref().map(|f| fala::abre(&app, s.clinica.id, f)).transpose();
    let velho = abre()?;
    let mut x = junta(&b, abre()?, saida::solto(&app))?;
    let q = x.qual().map_err(|r| Erro::invalido("falta_banco", r.diz))?;
    let mesmo =
        velho.as_ref().is_some_and(|v| v.banco == x.banco || (v.banco.is_empty() && q.id == quais::OUTRO));
    if b.pin.is_empty() {
        return Err(Erro::invalido("falta_pin", "Ligar o banco pede o PIN."));
    }
    app.exige_pin(&s, &b.pin).await?;
    let mut mostra = json!({
        "onde": casa(&x.endereco), "banco": q.id, "nome": q.nome, "lista": q.lista, "ensaio": x.ensaio,
        "identificacao": fim(&x.identificacao), "email": x.email,
        "certificado": if mesmo { antes.mostra["certificado"].clone() } else { Value::Null },
    });
    let mut vale_ate = antes.certificado_ate.filter(|_| mesmo);
    if !b.arquivos.is_empty() {
        let c = ligacao::le(&b.arquivos, &b.senha).await?;
        if !saida::serve_para_se_apresentar(c.pem.as_bytes()) {
            return Err(Erro::invalido(
                "certificado_invalido",
                "O certificado e a chave não são um par. Envie os dois do mesmo pedido.",
            ));
        }
        mostra["certificado"] = json!(c.titular);
        vale_ate = Some(Hora(c.vale_ate));
        x.certificado = Some(c.pem.to_string());
    }

    // Sem transação aberta: é uma conversa com quem está longe.
    let sem_codigo = prova(&app, &s, &mut x, antes.versao + 1, &casa_pix).await?;
    mostra["cria"] = json!(x.cria);
    mostra["sem_codigo"] = json!(sem_codigo);
    if let Some(v) = velho.filter(|_| antes.ligada && !mesmo) {
        codigos::larga(&app, &s.clinica.fuso, s.clinica.id, antes.versao, &v).await?;
    }

    let texto = Zeroizing::new(serde_json::to_vec(&x).map_err(|e| Erro::Interno(e.to_string()))?);
    let fechado = cofre.fecha(&fala::assunto(s.clinica.id), &texto)?;
    let primeira = !antes.ligada;
    let sql = if primeira {
        concat!(
            "with n as (insert into pix_banco as b (clinica_id, ligada, segredos, mostra, certificado_ate, ligada_por, \
                    ligada_em, lido_ate, olhou_em) values ($1, true, $3, $4, $5, $2, now(), now() - interval '1 day', now()) \
                on conflict (clinica_id) do update set ligada = true, segredos = $3, mostra = $4, certificado_ate = $5, \
                    ligada_por = $2, ligada_em = now(), olhou_em = now(), falhas = 0, erro = null, proxima_em = now(), \
                    lido_ate = greatest(b.lido_ate, now() - interval '7 days'), versao = b.versao + 1 \
                  where b.versao = $6 and not b.ligada returning b.versao), \
               m as (select $1::uuid as id, n.versao, jsonb_build_object('onde', $4::jsonb -> 'onde') as detalhe from n)",
            com_historico!("ligou_o_banco", "clinica")
        )
    } else {
        concat!(
            "with n as (update pix_banco b set segredos = $3, mostra = $4, certificado_ate = $5, ligada_por = $2, \
                    olhou_em = now(), falhas = 0, erro = null, proxima_em = now(), versao = b.versao + 1 \
                  where b.versao = $6 and b.ligada returning b.versao), \
               m as (select $1::uuid as id, n.versao, jsonb_build_object('onde', $4::jsonb -> 'onde') as detalhe from n)",
            com_historico!("trocou_o_banco", "clinica")
        )
    };
    let mut tx = app.tx(&s).await?;
    escrita(sql, &s)
        .bind(fechado)
        .bind(&mostra)
        .bind(vale_ate)
        .bind(b.versao)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::VersaoAntiga)?;
    tx.commit().await?;
    Ok(Json(estado(&app, &s).await?))
}

/// `POST /pix/banco/olhar`: pergunta agora, sem esperar a vez.
pub async fn olha_agora(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    if !s.permissoes.tem(Permissao::ConfigurarFaturamento) {
        s.exige(Permissao::EditarFinanceiro)?;
    }
    app.exige_modulo(&s, MODULO).await?;
    // Dedo nervoso não vira enxurrada no banco: de cinco em cinco segundos.
    let mut tx = app.tx(&s).await?;
    let passa: Option<i32> = sqlx::query_scalar(
        "update pix_banco set proxima_em = now() + interval '90 seconds' \
         where ligada and (olhou_em is null or olhou_em < now() - interval '5 seconds') returning 1",
    )
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    if passa.is_some() {
        // Fora deste pedido: a baixa é do banco, não um passo de quem tocou no botão.
        let (de_la, clinica) = (app.clone(), s.clinica.id);
        tokio::spawn(async move { olha(&de_la, clinica).await })
            .await
            .map_err(|e| Erro::Interno(e.to_string()))??;
    }
    Ok(Json(estado(&app, &s).await?))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Desligar {
    versao: i32,
}

/// `POST /pix/banco/desligar`: apaga o segredo e o certificado. A confirmação volta para a mão de gente.
pub async fn desliga(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(d): Corpo<Desligar>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::ConfigurarFaturamento)?;
    let mut tx = app.tx(&s).await?;
    let antes = guardada(&mut tx).await?.unwrap_or_default();
    tx.commit().await?;
    if !antes.ligada || antes.versao != d.versao {
        return Err(Erro::VersaoAntiga);
    }
    // Cofre trocado ou perdido não prende ninguém a um banco: desliga do mesmo jeito.
    if let Some(v) = antes.segredos.as_ref().and_then(|f| fala::abre(&app, s.clinica.id, f).ok()) {
        codigos::larga(&app, &s.clinica.fuso, s.clinica.id, antes.versao, &v).await?;
    }
    let mut tx = app.tx(&s).await?;
    escrita(
        concat!(
            "with n as (update pix_banco set ligada = false, segredos = null, mostra = '{}', certificado_ate = null, \
                    falhas = 0, erro = null, versao = versao + 1 where clinica_id = $1 and versao = $3 and ligada returning versao), \
               m as (select $1::uuid as id, n.versao, null::jsonb as detalhe from n)",
            com_historico!("desligou_o_banco", "clinica")
        ),
        &s,
    )
    .bind(d.versao)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::VersaoAntiga)?;
    tx.commit().await?;
    fala::esquece(s.clinica.id);
    Ok(Json(estado(&app, &s).await?))
}
