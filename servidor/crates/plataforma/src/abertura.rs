//! `abrir.<base>`: a clínica nasce pela mão de quem vai usar. Quem chega aqui não tem sessão, então tudo é medido: o
//! convite só vale em transação, cada rede tem um tanto por hora, e sem convite o aparelho faz uma conta antes.
//!
//! O que se diz para fora: se o convite serve, sem dizer por que não serve, e se um endereço está livre, que qualquer
//! um descobre abrindo o endereço. E-mail não se confere: ele vive dentro de cada clínica.

use axum::{
    Json,
    extract::{FromRequestParts, State},
    http::{HeaderMap, Method, StatusCode, request::Parts},
};
use nucleo::{
    Erro, Resposta,
    areas::{self, AREAS, AreaDaSaude},
    banco::Tx,
    erro::Corpo,
    eventos::publica,
    limites, novo_id, registros, senha,
    sessao::{exige_marca, novo_token, resume},
};
use serde::Deserialize;
use serde_json::{Value, json};
use time::Duration;
use uuid::Uuid;

use crate::{
    Casa, areas as tipos,
    assinatura::cupons,
    clinicas::{confere_slug, historia_de, medido, parece_email, traduz},
    dados,
    quem::origem,
    recursos::hoje,
    termos,
    vitrine::Vitrine,
};

/// Quantos zeros, em bits, o resumo precisa ter na frente. Um celular simples acha em um ou dois segundos.
pub const BITS: u32 = 16;
/// Por rede, por hora.
const POR_HORA: &[(&str, i32)] = &[
    ("comeco", 40),
    ("convite_ruim", 12),
    ("endereco", 240),
    ("cupom", 20),
    ("criar", 12),
    ("pedido", 4),
    ("achar", 6),
    ("interesse", 6),
];
/// O que a gerência lê enquanto o primeiro pagamento não chega.
const FALTA_PAGAR: &str = "Falta o primeiro pagamento para a clínica começar.";
/// O caminho inteiro leva menos de três minutos. Uma página esquecida aberta recomeça.
const VISITA_HORAS: i32 = 24;

/// Só quem veio pelo endereço certo, com a marca da nossa tela.
pub struct DeFora(HeaderMap);

impl FromRequestParts<Casa> for DeFora {
    type Rejection = Erro;
    async fn from_request_parts(p: &mut Parts, casa: &Casa) -> Resposta<Self> {
        if !casa.app.na_abertura(&p.headers) {
            return Err(Erro::NaoEncontrado);
        }
        exige_marca(&p.method, &p.headers)?;
        Ok(Self(p.headers.clone()))
    }
}

/// Sem saber de onde veio, todos dividem a mesma conta.
fn rede(h: &HeaderMap) -> String {
    limites::rede(h).unwrap_or_else(|| "sem rede".into())
}

/// Conta mais uma e recusa quando passou. A conta fecha antes do resto: erro lá na frente não devolve a vez.
async fn conta(casa: &Casa, h: &HeaderMap, o_que: &str) -> Resposta<()> {
    let ate = POR_HORA.iter().find(|x| x.0 == o_que).map_or(1, |x| x.1);
    let (vezes, segundos): (i32, i64) = sqlx::query_as(
        "with velhas as (delete from abertura_contas where chave in ( \
           select chave from abertura_contas where desde < now() - interval '2 hours' limit 50 for update skip locked) and chave <> $1) \
         insert into abertura_contas as c (chave) values ($1) on conflict (chave) do update set \
           vezes = case when c.desde < now() - interval '1 hour' then 1 else c.vezes + 1 end, \
           desde = case when c.desde < now() - interval '1 hour' then now() else c.desde end \
         returning vezes, greatest(1, ceil(extract(epoch from c.desde + interval '1 hour' - now())))::bigint",
    )
    .bind(resume(&format!("{o_que} {}", rede(h))).as_slice())
    .fetch_one(&casa.banco)
    .await?;
    if vezes > ate { Err(Erro::MuitasTentativas { segundos }) } else { Ok(()) }
}

fn convite_nao_vale() -> Erro {
    Erro::invalido("convite_nao_vale", "Este convite não vale mais. Peça outro a quem mandou.")
}

#[derive(sqlx::FromRow)]
struct Convite {
    id: Uuid,
    plano_id: String,
    teste_dias: Option<i16>,
    area: Option<String>,
    jeito: Option<String>,
    para: String,
}

const DO_CONVITE: &str = "id, plano_id, teste_dias, area, jeito, para";
const VALE: &str = "cortado_em is null and vale_ate > now() and usos < usos_ate";

/// Como a porta está agora. `aberta` vira `fila` quando o dia encheu, e quando se paga para entrar e não há como pagar o plano dela.
#[derive(sqlx::FromRow)]
pub struct Porta {
    pub porta: String,
    plano_id: String,
    teste_dias: i16,
    por_dia: i16,
    /// As profissões à venda. Convite entra com qualquer uma.
    pub areas: Vec<String>,
    /// Abriu e parou sozinha, e por quê: `dia_cheio`, `muitas_sem_pagar` ou `sem_como_pagar`.
    #[sqlx(skip)]
    pub parou: Option<&'static str>,
    /// As de hoje: as que contam no limite, e as que nasceram e ainda não pagaram.
    #[sqlx(skip)]
    pub hoje: i64,
    #[sqlx(skip)]
    pub sem_pagar: i64,
}

impl Porta {
    /// Quem abre e não paga não tira a vez de quem paga. Mas também não abre clínica sem fim: cinco vezes o limite do dia,
    /// e nunca menos de vinte.
    pub fn sem_pagar_ate(&self) -> i64 {
        (i64::from(self.por_dia) * 5).max(20)
    }
    fn vende(&self, area: &str) -> bool {
        self.areas.iter().any(|a| a == area)
    }
}

fn area_fechada() -> Erro {
    Erro::invalido(
        "area_fechada",
        "A Silvea ainda não abriu para esta profissão. Deixe o e-mail e a gente avisa.",
    )
}

pub async fn porta(tx: &mut Tx, prende: bool) -> Resposta<Porta> {
    const LE: &str = "select porta, plano_id, teste_dias, por_dia, areas from abertura_porta";
    if prende {
        // Uma por vez: duas ao mesmo tempo não passam juntas pela última vaga do dia.
        sqlx::query("select pg_advisory_xact_lock(7094, 1)").execute(&mut **tx).await?;
    }
    let mut p: Porta = sqlx::query_as(LE).fetch_one(&mut **tx).await?;
    if p.porta == "aberta" {
        (p.hoje, p.sem_pagar) = sqlx::query_as(
            "select count(*) filter (where k.a_pagar is not true), count(*) filter (where k.a_pagar) \
             from abertura_visitas v left join contratos k on k.clinica_id = v.clinica_id \
             where v.convite_id is null and v.passo = 6 and v.mexida_em > now() - interval '1 day'",
        )
        .fetch_one(&mut **tx)
        .await?;
        p.parou = if p.teste_dias == 0 && !da_para_pagar(tx, &p.plano_id).await? {
            Some("sem_como_pagar")
        } else if p.hoje >= i64::from(p.por_dia) {
            Some("dia_cheio")
        } else if p.sem_pagar >= p.sem_pagar_ate() {
            Some("muitas_sem_pagar")
        } else {
            None
        };
        if p.parou.is_some() {
            p.porta = "fila".into();
        }
    }
    Ok(p)
}

/// A cobrança está ligada, e este plano tem preço?
pub async fn da_para_pagar(tx: &mut Tx, plano: &str) -> Resposta<bool> {
    Ok(sqlx::query_scalar(
        "select exists (select from plataforma_provedores where id = 'cobranca' and ligado) \
           and exists (select from planos where id = $1 and preco > 0)",
    )
    .bind(plano)
    .fetch_one(&mut **tx)
    .await?)
}

#[derive(sqlx::FromRow, serde::Serialize)]
pub struct Plano {
    pub id: String,
    nome: String,
    ate: Option<i32>,
    /// Por mês, em centavos, como está no painel. Zero é plano sem preço ainda.
    pub preco: i64,
}

impl Plano {
    /// Plano sem preço não se vende a quem paga antes de entrar.
    fn serve(&self, teste_dias: Option<i16>) -> bool {
        teste_dias != Some(0) || self.preco > 0
    }
}

/// O convite pede o pagamento, e a cobrança foi desligada ou o plano perdeu o preço depois.
fn sem_como_pagar() -> Erro {
    Erro::conflito("cobranca_desligada", "O pagamento ainda não abriu. Fale com quem mandou o convite.")
}

/// O que dá para escolher na página: os planos que estão no site, na mesma ordem. Se a porta usa um que não está, é ele e
/// pronto. Plano combinado com uma clínica só mora no painel e não aparece para quem está de fora.
async fn oferta(tx: &mut Tx, da_porta: &str) -> Resposta<Vec<Plano>> {
    Ok(sqlx::query_as(
        "select id, nome, usuarios_ate as ate, preco from planos p \
         where case when (select x.no_site from planos x where x.id = $1) then p.no_site else p.id = $1 end \
         order by ordem, usuarios_ate nulls last, id",
    )
    .bind(da_porta)
    .fetch_all(&mut **tx)
    .await?)
}

/// O plano que a pessoa escolheu, ou o da porta. O que não está na lista da página não entra por fora dela.
async fn escolhido(
    tx: &mut Tx,
    da_porta: String,
    teste_dias: Option<i16>,
    quer: Option<&str>,
) -> Resposta<String> {
    let Some(quer) = quer.filter(|q| *q != da_porta) else { return Ok(da_porta) };
    if oferta(tx, &da_porta).await?.iter().any(|p| p.id == quer && p.serve(teste_dias)) {
        Ok(quer.to_owned())
    } else {
        Err(Erro::invalido("plano_desconhecido", "Escolha um dos planos da lista."))
    }
}

#[derive(Deserialize)]
pub struct Comeco {
    convite: Option<String>,
}

/// `POST /abertura/comeco`: abre a visita e diz por onde a pessoa entrou.
pub async fn comeco(
    State(casa): State<Casa>,
    DeFora(h): DeFora,
    Corpo(c): Corpo<Comeco>,
) -> Resposta<Json<Value>> {
    conta(&casa, &h, "comeco").await?;
    let mut tx = casa.tx().await?;
    let convite: Option<Convite> = match c.convite.as_deref().filter(|c| !c.is_empty()) {
        None => None,
        Some(segredo) => {
            let achou = sqlx::query_as(sqlx::AssertSqlSafe(format!(
                "select {DO_CONVITE} from abertura_convites where resumo = $1 and {VALE}"
            )))
            .bind(resume(segredo).as_slice())
            .fetch_optional(&mut *tx)
            .await?;
            if achou.is_none() {
                tx.rollback().await?;
                conta(&casa, &h, "convite_ruim").await?;
                return Err(convite_nao_vale());
            }
            achou
        }
    };
    let p = porta(&mut tx, false).await?;
    let (modo, teste) = match &convite {
        Some(c) => ("convite", c.teste_dias),
        None => (p.porta.as_str(), Some(p.teste_dias)),
    };
    let areas: Vec<Value> = AREAS
        .iter()
        .filter(|a| convite.is_some() || p.vende(a.id))
        .map(|a| json!({ "id": a.id, "nome": a.nome, "texto": a.texto, "conselhos": a.conselho }))
        .collect();
    // Porta fechada não é beco: a pessoa fala com alguém, ou deixa o e-mail.
    let whatsapp = dados::le(&mut tx).await?.whatsapp;
    if modo == "fechada" {
        return Ok(Json(json!({ "porta": "fechada", "whatsapp": whatsapp, "areas": areas })));
    }
    let plano = convite.as_ref().map_or(p.plano_id.as_str(), |c| c.plano_id.as_str());
    let mut planos = oferta(&mut tx, plano).await?;
    if convite.is_some() {
        if teste == Some(0) && !da_para_pagar(&mut tx, plano).await? {
            return Err(sem_como_pagar());
        }
        planos.retain(|p| p.id == plano);
    } else if modo == "aberta" {
        planos.retain(|p| p.serve(teste));
    }
    let (token, resumo) = novo_token()?;
    let id = novo_id();
    sqlx::query("insert into abertura_visitas (id, resumo, convite_id) values ($1, $2, $3)")
        .bind(id)
        .bind(resumo.as_slice())
        .bind(convite.as_ref().map(|c| c.id))
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(json!({
        "porta": modo, "visita": token, "teste_dias": teste, "areas": areas, "whatsapp": whatsapp,
        "area": convite.as_ref().and_then(|c| c.area.clone()), "jeito": convite.as_ref().and_then(|c| c.jeito.clone()),
        "plano": plano, "planos": planos,
        // Para aceitar num toque, com o texto a um toque de distância.
        "termos": termos::versao(),
        "enigma": convite.is_none().then(|| json!({ "sal": id, "bits": BITS })),
    })))
}

#[derive(Deserialize)]
pub struct Achar {
    email: String,
}

/// `POST /abertura/achar`: o endereço da clínica vai para o e-mail com que a pessoa entra. A resposta é a mesma para
/// quem existe e para quem não existe.
pub async fn achar(
    State(casa): State<Casa>,
    DeFora(h): DeFora,
    Corpo(a): Corpo<Achar>,
) -> Resposta<StatusCode> {
    let email = a.email.trim().to_lowercase();
    if !parece_email(&email) {
        return Err(Erro::invalido("email_invalido", "Este e-mail não parece certo."));
    }
    let mut tx = casa.tx().await?;
    if !casa.app.correio_ligado(&mut tx).await? {
        return Err(Erro::conflito("correio_desligado", "A Silvea ainda não manda e-mail por aqui."));
    }
    tx.commit().await?;
    conta(&casa, &h, "achar").await?;
    sqlx::query("select avisa_o_endereco($1)").bind(&email).execute(&casa.banco).await?;
    Ok(StatusCode::ACCEPTED)
}

/// `GET /abertura/termos`.
pub async fn le_termos(_d: DeFora) -> Json<Value> {
    let partes: Vec<Value> =
        termos::termos().partes.iter().map(|(t, p)| json!({ "titulo": t, "texto": p })).collect();
    Json(json!({ "versao": termos::versao(), "partes": partes }))
}

#[derive(sqlx::FromRow)]
struct Visita {
    id: Uuid,
    convite_id: Option<Uuid>,
    clinica_id: Option<Uuid>,
    pediu: bool,
}

async fn visita(tx: &mut Tx, token: &str, prende: bool) -> Resposta<Visita> {
    const COLUNAS: &str = "select id, convite_id, clinica_id, pediu from abertura_visitas \
        where resumo = $1 and em > now() - make_interval(hours => $2)";
    let sql = if prende { format!("{COLUNAS} for update") } else { COLUNAS.to_owned() };
    sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(resume(token).as_slice())
        .bind(VISITA_HORAS)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(|| {
            Erro::invalido("visita_vencida", "Esta página ficou aberta tempo demais. Abra o link de novo.")
        })
}

#[derive(Deserialize)]
pub struct Passo {
    visita: String,
    passo: i16,
    area: Option<String>,
}

/// `POST /abertura/passo`: até onde a pessoa foi. Só anda para a frente, e o último passo quem dá é a criação.
pub async fn passo(State(casa): State<Casa>, _d: DeFora, Corpo(p): Corpo<Passo>) -> Resposta<StatusCode> {
    if !(2..=5).contains(&p.passo) {
        return Err(Erro::invalido("passo_invalido", "Este passo não existe."));
    }
    let area = p.area.as_deref().and_then(areas::acha).map(|a| a.id);
    sqlx::query(
        "update abertura_visitas set passo = greatest(passo, $2), area = coalesce($3, area), mexida_em = now() \
         where resumo = $1 and clinica_id is null and em > now() - make_interval(hours => $4) \
           and (passo < $2 or area is distinct from coalesce($3, area))",
    )
    .bind(resume(&p.visita).as_slice())
    .bind(p.passo)
    .bind(area)
    .bind(VISITA_HORAS)
    .execute(&casa.banco)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Nome que faria alguém acreditar que fala com a Silvea, com o governo ou com o conselho. O banco tem a segunda tranca.
const PROIBIDOS: &[&str] = &[
    "abrir",
    "abertura",
    "acesso",
    "admin",
    "ajuda",
    "anvisa",
    "api",
    "app",
    "assets",
    "blog",
    "boleto",
    "cdn",
    "cfm",
    "cobranca",
    "conselho",
    "conta",
    "contas",
    "coren",
    "crefito",
    "crefono",
    "crfa",
    "crf",
    "crbm",
    "crm",
    "crmv",
    "crn",
    "cro",
    "crp",
    "demo",
    "detran",
    "dev",
    "docs",
    "email",
    "entrar",
    "fatura",
    "ftp",
    "gov",
    "governo",
    "img",
    "imap",
    "inss",
    "localhost",
    "login",
    "loja",
    "mail",
    "mx",
    "ns",
    "pagamento",
    "painel",
    "pix",
    "plataforma",
    "pop",
    "privacidade",
    "receita",
    "receitafederal",
    "root",
    "seguranca",
    "senha",
    "site",
    "smtp",
    "ssh",
    "static",
    "status",
    "suporte",
    "sus",
    "termos",
    "teste",
    "vpn",
    "web",
    "www",
];

fn proibido(slug: &str) -> bool {
    let limpo = slug.trim_end_matches(|c: char| c.is_ascii_digit() || c == '-');
    // A marca não aparece nem no meio, nem com traço no meio.
    slug.replace('-', "").contains("silvea") || PROIBIDOS.contains(&limpo) || limpo.starts_with("suporte-")
}

fn confere_endereco(slug: &str) -> Resposta<()> {
    confere_slug(slug)?;
    if slug.len() < 3 {
        return Err(Erro::invalido("slug_invalido", "Use pelo menos 3 letras."));
    }
    // `xn--` faz o navegador mostrar outras letras.
    if proibido(slug) || slug.starts_with("xn--") {
        return Err(Erro::invalido("slug_reservado", "Este endereço não pode ser usado. Escolha outro."));
    }
    Ok(())
}

/// `Clínica Horta Viva` vira `horta-viva`. O texto já vem sem acento.
fn sugere(nome: &str) -> String {
    const SOBRA: &[&str] =
        &["clinica", "consultorio", "espaco", "instituto", "dr", "dra", "de", "da", "do", "e"];
    let limpo = nome.to_lowercase();
    let palavras: Vec<&str> =
        limpo.split(|c: char| !c.is_ascii_alphanumeric()).filter(|p| !p.is_empty()).collect();
    let i = palavras.iter().position(|p| !SOBRA.contains(p)).unwrap_or(0);
    let mut s = String::new();
    for p in palavras.get(i..).unwrap_or_default() {
        if s.len() + p.len() + 1 > 34 {
            break;
        }
        if !s.is_empty() {
            s.push('-');
        }
        s.push_str(p);
    }
    s
}

#[derive(Deserialize)]
pub struct Codigo {
    visita: String,
    codigo: String,
}

/// `POST /abertura/cupom`: diz o que o código dá e quanto fica cada plano. Guardar, só quando a clínica nascer.
pub async fn cupom(
    State(casa): State<Casa>,
    DeFora(h): DeFora,
    Corpo(c): Corpo<Codigo>,
) -> Resposta<Json<Value>> {
    // Adivinhar código é tentar muitos.
    conta(&casa, &h, "cupom").await?;
    let mut tx = casa.tx().await?;
    let v = visita(&mut tx, &c.visita, false).await?;
    let cupom = cupons::serve(&mut tx, &c.codigo).await?;
    let do_convite: Option<String> =
        sqlx::query_scalar("select plano_id from abertura_convites where id = $1")
            .bind(v.convite_id)
            .fetch_optional(&mut *tx)
            .await?;
    let da_porta = porta(&mut tx, false).await?.plano_id;
    let planos = oferta(&mut tx, do_convite.as_deref().unwrap_or(&da_porta)).await?;
    tx.commit().await?;
    Ok(Json(cupons::com_precos(&cupom, planos.iter().map(|p| (p.id.as_str(), p.preco)))))
}

#[derive(Deserialize)]
pub struct Endereco {
    visita: String,
    /// O que a pessoa digitou, ou nada, e vale o nome.
    slug: Option<String>,
    nome: Option<String>,
    area: Option<String>,
}

/// `POST /abertura/endereco`: diz se serve e, se não, sugere um que serve.
pub async fn endereco(
    State(casa): State<Casa>,
    DeFora(h): DeFora,
    Corpo(e): Corpo<Endereco>,
) -> Resposta<Json<Value>> {
    conta(&casa, &h, "endereco").await?;
    let mut tx = casa.tx().await?;
    visita(&mut tx, &e.visita, false).await?;
    let digitou = e.slug.as_deref().map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty());
    let nome: String = e.nome.unwrap_or_default().chars().take(80).collect();
    let nome: String = sqlx::query_scalar("select sem_acento($1)").bind(nome).fetch_one(&mut *tx).await?;
    let base = digitou.clone().unwrap_or_else(|| sugere(&nome));
    let motivo = confere_endereco(&base).err().map(|e| match e {
        Erro::Invalido { mensagem, .. } => mensagem,
        _ => String::new(),
    });
    let raiz = base.trim_matches('-').chars().take(30).collect::<String>();
    let area = e.area.as_deref().and_then(areas::acha).map_or("clinica", |a| a.id).replace('_', "-");
    let mut tentar = vec![base.clone(), format!("{raiz}-{area}"), format!("clinica-{raiz}")];
    tentar.extend((2..=9).map(|n| format!("{raiz}-{n}")));
    tentar.retain(|s| confere_endereco(s).is_ok());
    let tomados: Vec<String> = sqlx::query_scalar("select slug from clinicas where slug = any($1)")
        .bind(&tentar)
        .fetch_all(&mut *tx)
        .await?;
    tx.commit().await?;
    let livre = motivo.is_none() && !tomados.contains(&base);
    let sugestao = tentar.into_iter().find(|s| !tomados.contains(s));
    Ok(Json(json!({
        "slug": base, "livre": livre, "sugestao": sugestao,
        "motivo": motivo.or_else(|| (!livre).then(|| "Já tem dono. Escolha outro.".to_owned())),
    })))
}

/// A conta do aparelho: `sha256("<sal>:<n>")` começa com `BITS` zeros. O sal é a visita, que só serve uma vez.
pub fn resolveu(sal: Uuid, n: u64, bits: u32) -> bool {
    let r = resume(&format!("{sal}:{n}"));
    let zeros = r
        .iter()
        .position(|b| *b != 0)
        .map_or(256, |i| u32::try_from(i * 8).unwrap_or(0) + r.get(i).map_or(0, |b| b.leading_zeros()));
    zeros >= bits
}

fn exige_conta(v: &Visita, conta: Option<u64>) -> Resposta<()> {
    if v.convite_id.is_some() || conta.is_some_and(|n| resolveu(v.id, n, BITS)) {
        Ok(())
    } else {
        Err(Erro::invalido("falta_a_conta", "Não deu para conferir o seu aparelho. Recarregue a página."))
    }
}

#[derive(Deserialize)]
pub struct Registro {
    conselho: String,
    numero: String,
    uf: String,
}

#[derive(Deserialize)]
pub struct Abrir {
    visita: String,
    area: String,
    jeito: String,
    /// O escolhido na página. Sem ele, vale o do convite ou o da porta.
    plano: Option<String>,
    nome: String,
    slug: String,
    pessoa: String,
    /// Quem abre também atende.
    atende: bool,
    registro: Option<Registro>,
    email: String,
    /// O WhatsApp de quem abre: é por ele que a Silvea ajuda quem parou. A página pede.
    telefone: Option<String>,
    senha: String,
    /// Quem não disse cria na primeira vez que o sistema pedir.
    pin: Option<String>,
    /// A versão que a pessoa leu.
    termos: String,
    /// O que ela digitou, ou o que veio no link.
    cupom: Option<String>,
    conta: Option<u64>,
    /// As três respostas que montam o primeiro dia. Quem não deu responde ao entrar.
    chegada: Option<crate::chegada::Respostas>,
}

const UFS: &[&str] = &[
    "AC", "AL", "AM", "AP", "BA", "CE", "DF", "ES", "GO", "MA", "MG", "MS", "MT", "PA", "PB", "PE", "PI",
    "PR", "RJ", "RN", "RO", "RR", "RS", "SC", "SE", "SP", "TO",
];

/// O registro como a ficha guarda. Quem não disse agora diz no primeiro dia: sem ele a clínica abre, e nenhum papel se
/// assina (`areas::exige_registro`). O que veio pela metade ou de outro conselho não entra.
fn confere_registro(area: &AreaDaSaude, r: Option<&Registro>) -> Resposta<Option<(String, String, String)>> {
    let falta =
        || Erro::invalido("falta_conselho", "Diga o conselho, o número e o estado do registro, os três.");
    let Some(r) = r else { return Ok(None) };
    let conselho = r.conselho.trim().to_uppercase();
    let numero: String = r.numero.trim().to_uppercase().chars().filter(|c| !c.is_whitespace()).collect();
    let uf = r.uf.trim().to_uppercase();
    let certo = area.conselho.contains(&conselho.as_str())
        && (1..=20).contains(&numero.len())
        && numero
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || matches!(b, b'.' | b'/' | b'-'))
        && numero.bytes().any(|b| b.is_ascii_digit())
        && UFS.contains(&uf.as_str());
    if certo { Ok(Some((conselho, numero, uf))) } else { Err(falta()) }
}

/// Só os números, com um DDD que existe, sem o 55 e sem o zero.
fn telefone_de(t: &str) -> Resposta<String> {
    if registros::telefone_certo(t) {
        let n: String = t.chars().filter(char::is_ascii_digit).collect();
        let n = if n.len() > 11 { n.strip_prefix("55").unwrap_or(&n) } else { &n };
        Ok(n.strip_prefix('0').unwrap_or(n).to_owned())
    } else {
        Err(Erro::invalido("telefone_invalido", "Confira o telefone: o DDD e o número."))
    }
}

fn linha_unica(t: &str) -> String {
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `Dra. Marina Falcão` vira `Dra. Marina`.
fn curto(nome: &str) -> String {
    let p: Vec<&str> = nome.split(' ').collect();
    let n = if p.first().is_some_and(|t| t.ends_with('.')) { 2 } else { 1 };
    p.into_iter().take(n).collect::<Vec<_>>().join(" ").chars().take(40).collect()
}

/// Quem já abriu e perdeu a resposta recebe outro bilhete, enquanto ninguém entrou.
async fn de_novo(mut tx: Tx, clinica: Uuid) -> Resposta<(StatusCode, Json<Value>)> {
    let (passe, resumo) = novo_token()?;
    let vale: bool = sqlx::query_scalar("select repete_passe($1, $2)")
        .bind(clinica)
        .bind(resumo.as_slice())
        .fetch_one(&mut *tx)
        .await?;
    let slug: String = sqlx::query_scalar("select slug from clinicas where id = $1")
        .bind(clinica)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({ "slug": slug, "passe": vale.then_some(passe) }))))
}

/// `POST /abertura/criar`: a clínica inteira numa transação só. Ou nasce pronta, ou não nasce, e o convite não gasta.
#[expect(clippy::too_many_lines, reason = "é uma transação só, lida na ordem em que acontece")]
pub async fn criar(
    State(casa): State<Casa>,
    DeFora(h): DeFora,
    Corpo(a): Corpo<Abrir>,
) -> Resposta<(StatusCode, Json<Value>)> {
    conta(&casa, &h, "criar").await?;
    // Tudo o que é barato vem antes das duas contas pesadas da senha.
    let nome = medido(&linha_unica(&a.nome), 2, 80, "Nome da clínica")?;
    let pessoa = medido(&linha_unica(&a.pessoa), 2, 120, "Seu nome")?;
    let area = areas::acha(&a.area)
        .ok_or_else(|| Erro::invalido("area_desconhecida", "Escolha a sua profissão."))?;
    let jeito = areas::jeito(&a.jeito)?;
    let slug = a.slug.trim().to_lowercase();
    confere_endereco(&slug)?;
    if jeito == "sozinho" && !a.atende {
        return Err(Erro::invalido("sem_quem_atende", "Quem trabalha sozinho é quem atende."));
    }
    let registro = if a.atende { confere_registro(area, a.registro.as_ref())? } else { None };
    let email = a.email.trim().to_lowercase();
    if !parece_email(&email) {
        return Err(Erro::invalido("email_invalido", "Este e-mail não parece certo."));
    }
    let telefone = a.telefone.as_deref().filter(|t| !t.trim().is_empty()).map(telefone_de).transpose()?;
    senha::exige_forte_de(&a.senha, &[&email, &a.pessoa, &a.nome])?;
    a.pin.as_deref().map(senha::exige_pin_novo).transpose()?;
    a.chegada.as_ref().map(|r| r.confere(jeito)).transpose()?;
    if a.termos != termos::versao() {
        return Err(Erro::invalido(
            "termos_mudaram",
            "Os termos mudaram agora há pouco. Leia e aceite de novo.",
        ));
    }

    let mut tx = casa.tx().await?;
    let v = visita(&mut tx, &a.visita, false).await?;
    if let Some(c) = v.clinica_id {
        return de_novo(tx, c).await;
    }
    exige_conta(&v, a.conta)?;
    entrada(&mut tx, &v, false, area, &a).await?;
    tx.commit().await?;

    let senha_hash = senha::embaralha(a.senha.clone()).await?;
    let pin_hash = match a.pin.clone() {
        Some(pin) => Some(senha::embaralha(pin).await?),
        None => None,
    };

    let mut tx = casa.tx().await?;
    // Presa a visita, dois toques no botão viram uma clínica só.
    let v = visita(&mut tx, &a.visita, true).await?;
    if let Some(c) = v.clinica_id {
        return de_novo(tx, c).await;
    }
    let e = entrada(&mut tx, &v, true, area, &a).await?;
    let (id, usuario) = (novo_id(), novo_id());
    sqlx::query("insert into clinicas (id, slug, nome) values ($1, $2, $3)")
        .bind(id)
        .bind(&slug)
        .bind(&nome)
        .execute(&mut *tx)
        .await
        .map_err(traduz)?;
    let teste_ate = e.teste_dias.filter(|d| *d > 0).map(|d| hoje() + Duration::days(i64::from(d)));
    // Zero dias é pagar antes: nasce só para leitura, e o pagamento solta.
    let a_pagar = e.teste_dias == Some(0);
    sqlx::query(
        "insert into contratos (clinica_id, plano_id, responsavel, email, area, teste_ate, nasceu_em_teste, a_pagar, situacao, aviso, por_cobranca, desde, telefone) \
         values ($1, $2, $3, $4, $5, $6, $6 is not null, $7, case when $7 then 'suspensa' else 'implantacao' end, case when $7 then $8 end, $7, \
           (now() at time zone 'America/Sao_Paulo')::date, $9)",
    )
    .bind(id)
    .bind(&e.plano_id)
    .bind(&pessoa)
    .bind(&email)
    .bind(area.nome)
    .bind(teste_ate)
    .bind(a_pagar)
    .bind(FALTA_PAGAR)
    .bind(telefone)
    .execute(&mut *tx)
    .await
    .map_err(traduz)?;
    if let Some(c) = a.cupom.as_deref().filter(|c| !c.trim().is_empty()) {
        cupons::guarda(&mut tx, id, c, "abertura").await?;
    }
    sqlx::query("insert into clinica_areas (clinica_id, areas, jeito) values ($1, $2, $3)")
        .bind(id)
        .bind(vec![area.id])
        .bind(jeito)
        .execute(&mut *tx)
        .await?;
    let nasceu: bool = sqlx::query_scalar("select prepara_clinica($1, $2, $3, $4, $5, $6)")
        .bind(id)
        .bind(usuario)
        .bind(&pessoa)
        .bind(&email)
        .bind(senha_hash)
        .bind(json!(areas::tipos_iniciais(&[area])))
        .fetch_one(&mut *tx)
        .await?;
    tipos::liga(&mut tx, id, &[area]).await?;
    let (passe, resumo) = novo_token()?;
    let quem = a.atende.then(|| {
        let (c, n, u) = registro.map_or((None, None, None), |(c, n, u)| (Some(c), Some(n), Some(u)));
        json!({ "nome": pessoa, "curto": curto(&pessoa), "conselho": c, "numero": n, "uf": u })
    });
    let abriu: bool = sqlx::query_scalar("select abre_clinica($1, $2, $3, $4, $5, $6, $7)")
        .bind(id)
        .bind(usuario)
        .bind(pin_hash)
        .bind(quem)
        .bind(termos::versao())
        .bind(termos::resumo().as_slice())
        .bind(resumo.as_slice())
        .fetch_one(&mut *tx)
        .await?;
    if !(nasceu && abriu) {
        return Err(Erro::Interno("a clínica nova não nasceu inteira".into()));
    }
    sqlx::query(
        "update abertura_visitas set clinica_id = $2, passo = 6, area = $3, mexida_em = now() where id = $1",
    )
    .bind(v.id)
    .bind(id)
    .bind(area.id)
    .execute(&mut *tx)
    .await?;
    if let Some(r) = &a.chegada {
        r.guarda(&mut tx, id).await?;
    }
    let d = json!({ "slug": slug, "plano": e.plano_id, "areas": [area.id], "jeito": jeito, "para": e.para,
        "teste_ate": teste_ate.map(|d| d.to_string()), "a_pagar": a_pagar });
    historia_de(&mut tx, None, "abriu_clinica", id, d, origem(&h), nucleo::medidas::aparelho(&h)).await?;
    // Quem vai pagar recebe as boas-vindas quando o pagamento entra. Até lá, um lembrete, para quem fechou a página.
    sqlx::query("select case when $2 then avisa_que_falta_pagar($1) else avisa_que_abriu($1) end")
        .bind(id)
        .bind(a_pagar)
        .execute(&mut *tx)
        .await?;
    // O endereço pode estar na memória como "não existe": a própria pessoa acabou de conferir.
    publica(&mut tx, id, "cache", id, 1).await?;
    tx.commit().await?;
    casa.app.esquece(id).await;
    Ok((StatusCode::CREATED, Json(json!({ "slug": slug, "passe": passe }))))
}

struct Entrada {
    plano_id: String,
    teste_dias: Option<i16>,
    para: Option<String>,
}

/// Por onde esta visita entra: o convite dela, ou a porta. Com `gasta`, conta o uso, na mesma transação da criação.
async fn entrada(tx: &mut Tx, v: &Visita, gasta: bool, area: &AreaDaSaude, a: &Abrir) -> Resposta<Entrada> {
    let quer = a.plano.as_deref();
    let Some(convite) = v.convite_id else {
        let p = porta(tx, gasta).await?;
        if p.porta != "fechada" && !p.vende(area.id) {
            return Err(area_fechada());
        }
        return match p.porta.as_str() {
            "aberta" => Ok(Entrada {
                teste_dias: Some(p.teste_dias),
                plano_id: escolhido(tx, p.plano_id, Some(p.teste_dias), quer).await?,
                para: None,
            }),
            "fila" => Err(Erro::conflito("so_fila", "Hoje a entrada é por pedido. Deixe o seu contato.")),
            _ => Err(Erro::conflito("porta_fechada", "Hoje só dá para abrir com um convite.")),
        };
    };
    let sql = if gasta {
        format!(
            "update abertura_convites set usos = usos + 1 where id = $1 and {VALE} returning {DO_CONVITE}"
        )
    } else {
        format!("select {DO_CONVITE} from abertura_convites where id = $1 and {VALE}")
    };
    let c: Convite = sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(convite)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(convite_nao_vale)?;
    // O que quem vendeu fixou não se troca pela página.
    if c.area.is_some_and(|x| x != area.id)
        // Convite de uma pessoa não vira equipe. O de equipe serve a quem, por enquanto, trabalha só.
        || (c.jeito.as_deref() == Some("sozinho") && a.jeito != "sozinho")
        || quer.is_some_and(|x| x != c.plano_id)
    {
        return Err(Erro::invalido(
            "fora_do_convite",
            "Este convite já diz a profissão, o jeito e o plano da clínica.",
        ));
    }
    if c.teste_dias == Some(0) && !da_para_pagar(tx, &c.plano_id).await? {
        return Err(sem_como_pagar());
    }
    Ok(Entrada { plano_id: c.plano_id, teste_dias: c.teste_dias, para: Some(c.para) })
}

#[derive(Deserialize)]
pub struct Pedido {
    visita: String,
    nome: String,
    telefone: String,
    clinica: String,
    area: String,
    plano: Option<String>,
    conta: Option<u64>,
}

/// `POST /abertura/pedido`: a porta em fila. Alguém da Silvea lê e responde pelo WhatsApp, que é a conferência do
/// telefone enquanto não houver quem envie código.
pub async fn pede(
    State(casa): State<Casa>,
    DeFora(h): DeFora,
    Corpo(p): Corpo<Pedido>,
) -> Resposta<StatusCode> {
    conta(&casa, &h, "pedido").await?;
    let nome = medido(&linha_unica(&p.nome), 2, 120, "Seu nome")?;
    let clinica = medido(&linha_unica(&p.clinica), 2, 80, "Nome da clínica")?;
    let area = areas::acha(&p.area)
        .ok_or_else(|| Erro::invalido("area_desconhecida", "Escolha a sua profissão."))?;
    let telefone: String = p.telefone.chars().filter(char::is_ascii_digit).collect();
    if !(10..=13).contains(&telefone.len()) {
        return Err(Erro::invalido("telefone_invalido", "Escreva o telefone com DDD."));
    }
    let mut tx = casa.tx().await?;
    let v = visita(&mut tx, &p.visita, true).await?;
    if v.pediu {
        return Ok(StatusCode::ACCEPTED);
    }
    exige_conta(&v, p.conta)?;
    let porta = porta(&mut tx, false).await?;
    if v.convite_id.is_some() || porta.porta == "fechada" {
        return Err(Erro::conflito("porta_fechada", "Hoje só dá para abrir com um convite."));
    }
    if !porta.vende(area.id) {
        return Err(area_fechada());
    }
    // Quem não escolheu fica sem plano dito: vale o que a porta tiver no dia da resposta.
    let plano = match p.plano.as_deref() {
        Some(quer) => Some(escolhido(&mut tx, porta.plano_id, None, Some(quer)).await?),
        None => None,
    };
    sqlx::query(
        "with v as (update abertura_visitas set pediu = true, mexida_em = now() where id = $6) \
         insert into abertura_pedidos (id, nome, telefone, clinica, area, plano_id) values ($1, $2, $3, $4, $5, $7)",
    )
    .bind(novo_id())
    .bind(nome)
    .bind(telefone)
    .bind(clinica)
    .bind(area.id)
    .bind(v.id)
    .bind(plano)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(StatusCode::ACCEPTED)
}

#[derive(Deserialize)]
pub struct Interesse {
    email: String,
    area: String,
    aceito: bool,
}

/// A frase que a pessoa aceita ao deixar o e-mail. Mudou a frase, muda a versão: cada um fica com a que leu.
const ACEITE: &str = "interesse-1";

/// `POST /interesse`: me avise quando abrir para a minha profissão. Serve ao site e à abertura, sem sessão. Guarda o
/// e-mail e a profissão, e a resposta é a mesma para quem já estava na lista.
pub async fn interesse(
    State(v): State<Vitrine>,
    metodo: Method,
    h: HeaderMap,
    Corpo(i): Corpo<Interesse>,
) -> Resposta<StatusCode> {
    exige_marca(&metodo, &h)?;
    let casa = v.casa();
    let email = i.email.trim().to_lowercase();
    if !parece_email(&email) {
        return Err(Erro::invalido("email_invalido", "Este e-mail não parece certo."));
    }
    let area = areas::acha(&i.area)
        .ok_or_else(|| Erro::invalido("area_desconhecida", "Escolha a sua profissão."))?;
    if !i.aceito {
        return Err(Erro::invalido(
            "falta_aceite",
            "Para avisar, a Silvea precisa que você aceite receber o e-mail.",
        ));
    }
    conta(casa, &h, "interesse").await?;
    sqlx::query(
        "insert into abertura_interesses (id, email, area, aceite) values ($1, $2, $3, $4) \
         on conflict (email, area) do update set aceite = excluded.aceite, em = now()",
    )
    .bind(novo_id())
    .bind(email)
    .bind(area.id)
    .bind(ACEITE)
    .execute(&casa.banco)
    .await?;
    Ok(StatusCode::ACCEPTED)
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn endereco_sugerido_e_proibido() {
        assert_eq!(sugere("Clinica Horta Viva"), "horta-viva");
        assert_eq!(sugere("Dra. Lia Prado Nutricao"), "lia-prado-nutricao");
        assert_eq!(sugere("Clinica"), "clinica");
        assert_eq!(sugere("!!"), "");
        assert!(sugere(&"palavra ".repeat(20)).len() <= 40);
        for s in ["horta", "horta-viva", "clinica-crescer", "promove", "contato"] {
            assert!(confere_endereco(s).is_ok(), "{s}");
        }
        for s in [
            "painel",
            "abrir",
            "silvea-saude",
            "minha-sil-vea",
            "suporte-3",
            "crm",
            "crm-2",
            "ab",
            "-a-",
            "Ação",
            "xn--abc",
        ] {
            assert!(confere_endereco(s).is_err(), "{s}");
        }
    }

    #[test]
    fn a_conta_do_aparelho() {
        let sal = Uuid::nil();
        let n = (0..2_000_000).find(|n| resolveu(sal, *n, 12)).unwrap();
        assert!(resolveu(sal, n, 12) && !resolveu(sal, n, 60));
        assert!(!resolveu(novo_id(), n, 24), "a conta de uma visita não serve a outra");
    }

    #[test]
    fn a_rede_de_quem_chega() {
        let h = |ip: &str| {
            let mut h = HeaderMap::new();
            h.insert("x-real-ip", ip.parse().unwrap());
            rede(&h)
        };
        assert_eq!(h("2001:db8:1:2:3::1"), h("2001:db8:1:2:ffff::9"), "a mesma casa");
        assert_ne!(h("2001:db8:1:2::1"), h("2001:db8:1:3::1"));
        assert_eq!(h("::ffff:10.0.0.1"), h("10.0.0.1"));
        assert_eq!(rede(&HeaderMap::new()), h("nada"));
    }

    #[test]
    fn registro_de_cada_profissao() {
        let r = |c: &str, n: &str, u: &str| Registro { conselho: c.into(), numero: n.into(), uf: u.into() };
        let nutri = areas::acha("nutricao").unwrap();
        assert_eq!(
            confere_registro(nutri, Some(&r("crn", " 12 345 ", "sp"))).unwrap().unwrap(),
            ("CRN".into(), "12345".into(), "SP".into())
        );
        for ruim in [r("CRM", "1", "SP"), r("CRN", "", "SP"), r("CRN", "1", "XX"), r("CRN", "---", "SP")] {
            assert!(confere_registro(nutri, Some(&ruim)).is_err());
        }
        assert_eq!(confere_registro(nutri, None).unwrap(), None, "fica para o primeiro dia");
        assert_eq!(confere_registro(areas::acha("podologia").unwrap(), None).unwrap(), None);
    }
}
