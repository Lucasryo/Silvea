//! A central: tudo o que a clínica pode ligar, se está funcionando e o que passou por cada uma.

use axum::{Json, extract::State, http::HeaderMap};
use nucleo::{
    App, Erro, Resposta, Sessao,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    sessao::{Quem, novo_token},
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sqlx::FromRow;
use uuid::Uuid;

use crate::{
    avisos::nome_do_evento,
    comum::{Hora, PAGINA, anota, endereco, entra, fim, registra},
    whatsapp::{self, LIGACAO},
};

pub struct Campo {
    campo: &'static str,
    nome: &'static str,
    ajuda: &'static str,
    segredo: bool,
}
pub struct Ligacao {
    id: &'static str,
    nome: &'static str,
    texto: &'static str,
    grupo: &'static str,
    precisa: &'static [Campo],
    /// Falta contrato com alguém de fora: aparece, e não liga.
    espera: bool,
}

const fn c(campo: &'static str, nome: &'static str, ajuda: &'static str, segredo: bool) -> Campo {
    Campo { campo, nome, ajuda, segredo }
}
const fn l(id: &'static str, grupo: &'static str, nome: &'static str, texto: &'static str) -> Ligacao {
    Ligacao { id, nome, texto, grupo, precisa: &[], espera: false }
}
const fn espera(id: &'static str, grupo: &'static str, nome: &'static str, texto: &'static str) -> Ligacao {
    Ligacao { id, nome, texto, grupo, precisa: &[], espera: true }
}

pub const LIGACOES: &[Ligacao] = &[
    Ligacao {
        id: LIGACAO,
        nome: "WhatsApp oficial",
        texto: "As mensagens que alguém aprovou saem pelo número da clínica, e a resposta chega aqui.",
        grupo: "mensagens",
        precisa: &[
            c(
                "numero_id",
                "Phone number ID",
                "Na Meta, em WhatsApp, Configuração da API. Não é o telefone.",
                false,
            ),
            c(
                "token",
                "Token de acesso",
                "O permanente, de um usuário do sistema. O de teste vence em um dia.",
                true,
            ),
            c(
                "segredo_do_app",
                "Chave secreta do aplicativo",
                "Na Meta, em Configurações, Básico. Prova que a resposta veio de lá.",
                true,
            ),
            c(
                "modelo",
                "Nome do modelo aprovado",
                "Para escrever antes de a pessoa falar. O corpo dele tem um espaço só, o do texto.",
                false,
            ),
            c("idioma", "Idioma do modelo", "Como está na Meta. Em branco, pt_BR.", false),
        ],
        espera: false,
    },
    l(
        "calendario",
        "agenda",
        "Calendário do celular",
        "A agenda no Google, na Apple ou no Outlook, só para olhar.",
    ),
    l("botao_no_site", "site", "Botão no site", "Quem visita o site da clínica marca o próprio horário."),
    l("avisos", "automacao", "Avisos", "Outro sistema fica sabendo na hora do que mudou aqui."),
    l("automacao", "automacao", "n8n, Make e Zapier", "Receitas prontas, que usam uma chave e um aviso."),
    l("chaves", "dados", "Chaves de acesso", "Outro sistema lê e grava aqui, só no que a chave deixar."),
    l(
        "ia",
        "automacao",
        "Ligar uma IA",
        "Claude, ChatGPT ou outra conversa com a agenda, e o que ela quer mudar espera o seu sim.",
    ),
    l(
        "banco",
        "dinheiro",
        "Banco da clínica",
        "O Pix que cai fecha a conta sozinho. Só leitura, com a chave que o seu banco dá.",
    ),
    espera(
        "tiss",
        "dinheiro",
        "Convênios",
        "Guias e faturamento no padrão TISS. Falta o contrato com cada operadora.",
    ),
    espera(
        "laboratorio",
        "dados",
        "Laboratório",
        "Resultado de exame direto na ficha. Falta o contrato com o laboratório.",
    ),
];

fn acha(id: &str) -> Resposta<&'static Ligacao> {
    LIGACOES.iter().find(|l| l.id == id).ok_or(Erro::NaoEncontrado)
}

#[derive(FromRow)]
struct Saude {
    ligacao: String,
    certas: i64,
    erradas: i64,
    ultima_em: Option<Hora>,
    ultimo_erro: Option<String>,
    com_problema: bool,
}
#[derive(FromRow)]
struct Guardada {
    ligada: bool,
    campos: Value,
    segredos: Option<Vec<u8>>,
    versao: i32,
}

pub async fn lista(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    entra(&app, &s).await?;
    let com_banco = app.modulo_ligado(&s, "pix_automatico").await?;
    let online = app.modulo_ligado(&s, "agendamento_online").await?;
    let mut tx = app.tx(&s).await?;
    let saude: Vec<Saude> = sqlx::query_as(
        "select ligacao, certas, erradas, ultima_em, ultimo_erro, com_problema from ligacoes_em_uso",
    )
    .fetch_all(&mut *tx)
    .await?;
    let guardadas: Vec<(String, Value, Value, i32)> =
        sqlx::query_as("select ligacao, campos, finais, versao from ligacoes").fetch_all(&mut *tx).await?;
    let paradas: Vec<(String, String)> =
        sqlx::query_as("select ligacao, motivo from ligacoes_paradas").fetch_all(&mut *tx).await?;
    // O banco da clínica se cuida na tela dele, e daqui só se vê como vai.
    let banco: Option<Saude> = sqlx::query_as(
        "select 'banco' as ligacao, (select count(*) from pix_entrou where situacao = 'baixou' and criado_em > now() - interval '30 days') as certas, \
             0::bigint as erradas, olhou_em as ultima_em, erro as ultimo_erro, falhas > 0 as com_problema from pix_banco where ligada",
    )
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    let saude: Vec<Saude> = saude.into_iter().chain(banco).collect();
    let itens: Vec<Value> = LIGACOES
        .iter()
        .filter(|l| l.id != "banco" || com_banco)
        .map(|l| {
            // As receitas rodam em cima das chaves.
            let onde = if l.id == "automacao" { "chaves" } else { l.id };
            let h = saude.iter().find(|h| h.ligacao == onde);
            let g = guardadas.iter().find(|g| g.0 == l.id);
            let estado = match h {
                _ if l.espera => "espera_contrato",
                Some(h) if h.com_problema => "com_problema",
                Some(_) => "ligada",
                None if l.id == "botao_no_site" && online => "ligada",
                None => "desligada",
            };
            json!({
                "id": l.id, "nome": l.nome, "texto": l.texto, "grupo": l.grupo, "estado": estado,
                "saude": h.map(|h| json!({ "certas": h.certas, "erradas": h.erradas, "ultima_em": h.ultima_em, "ultimo_erro": h.ultimo_erro })),
                "precisa": l.precisa.iter().map(|c| json!({ "campo": c.campo, "nome": c.nome, "ajuda": c.ajuda, "segredo": c.segredo })).collect::<Vec<_>>(),
                "campos": g.map_or_else(|| json!({}), |g| g.1.clone()),
                "finais": g.map_or_else(|| json!({}), |g| g.2.clone()),
                "final": g.and_then(|g| g.2["token"].as_str()),
                "parada": paradas.iter().find(|p| p.0 == l.id).map(|p| &p.1),
                "versao": g.map_or(0, |g| g.3),
            })
        })
        .collect();
    Ok(Json(json!({ "itens": itens })))
}

/// As que se ligam em tela própria não passam por aqui, e as que esperam contrato ainda não ligam.
fn que_liga(id: &str) -> Resposta<()> {
    let l = acha(id)?;
    if l.espera {
        return Err(Erro::conflito(
            "espera_contrato",
            "Esta ligação espera um contrato. Ainda não dá para ligar.",
        ));
    }
    if l.precisa.is_empty() {
        return Err(Erro::conflito("tem_tela_propria", "Esta ligação se cuida na própria tela dela."));
    }
    Ok(())
}

async fn guardada(tx: &mut Tx, id: &str) -> Resposta<Option<Guardada>> {
    Ok(sqlx::query_as("select ligada, campos, segredos, versao from ligacoes where ligacao = $1")
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Liga {
    /// Zero na primeira vez.
    versao: i32,
    campos: Map<String, Value>,
    pin: String,
}

pub async fn liga(
    State(app): State<App>,
    Quem(s): Quem,
    h: HeaderMap,
    Caminho(id): Caminho<String>,
    Corpo(b): Corpo<Liga>,
) -> Resposta<Json<Value>> {
    entra(&app, &s).await?;
    que_liga(&id)?;
    let cofre = app.cofre()?;
    app.exige_pin(&s, &b.pin).await?;
    let mut tx = app.tx(&s).await?;
    let antes = guardada(&mut tx, &id).await?;
    if antes.as_ref().map_or(0, |a| a.versao) != b.versao {
        return Err(Erro::VersaoAntiga);
    }
    let segredos = antes
        .as_ref()
        .and_then(|a| a.segredos.as_deref())
        .map(|f| whatsapp::abre(&app, s.clinica.id, f))
        .transpose()?;
    let primeira = segredos.is_none();
    let (campos, segredos) = whatsapp::confere(&b.campos, segredos)?;
    let finais = json!({ "token": fim(&segredos.token), "segredo_do_app": fim(&segredos.segredo_do_app) });
    let texto = serde_json::to_vec(&segredos).map_err(|e| Erro::Interno(e.to_string()))?;
    let fechado = cofre.fecha(&whatsapp::assunto(s.clinica.id), &texto)?;
    // O endereço por onde a Meta responde nasce na primeira vez e fica: trocar o token não pode obrigar a refazer lá.
    let (chega, resumo) = novo_token()?;
    let campos = serde_json::to_value(&campos).map_err(|e| Erro::Interno(e.to_string()))?;
    let versao: Option<i32> = sqlx::query_scalar(
        "insert into ligacoes as l (clinica_id, ligacao, ligada, campos, segredos, finais, chega_resumo, mudou_por) values ($1, $2, true, $3, $4, $5, $6, $7) \
         on conflict (clinica_id, ligacao) do update set ligada = true, campos = excluded.campos, segredos = excluded.segredos, finais = excluded.finais, \
             chega_resumo = case when $8 then excluded.chega_resumo else l.chega_resumo end, mudou_em = now(), mudou_por = excluded.mudou_por, versao = l.versao + 1 \
         where l.versao = $9 returning versao",
    )
    .bind(s.clinica.id)
    .bind(&id)
    .bind(&campos)
    .bind(fechado)
    .bind(&finais)
    .bind(resumo.as_slice())
    .bind(s.usuario)
    .bind(primeira)
    .bind(b.versao)
    .fetch_optional(&mut *tx)
    .await?;
    let versao = versao.ok_or(Erro::VersaoAntiga)?;
    anota(&mut tx, &s, if primeira { "ligou" } else { "trocou" }, "ligacao", None, json!({ "ligacao": id }))
        .await?;
    tx.commit().await?;
    let chega = primeira.then(|| -> Resposta<Value> {
        Ok(json!({ "endereco": format!("{}/chega/{id}/{chega}", endereco(&app, &h)?), "verificacao": chega }))
    });
    Ok(Json(
        json!({ "id": id, "estado": "ligada", "campos": campos, "finais": finais, "final": finais["token"], "versao": versao, "chega": chega.transpose()? }),
    ))
}

pub async fn testa(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<String>,
) -> Resposta<Json<Value>> {
    entra(&app, &s).await?;
    que_liga(&id)?;
    let mut tx = app.tx(&s).await?;
    let g = guardada(&mut tx, &id).await?.filter(|g| g.ligada);
    let ja_chegou: bool = sqlx::query_scalar("select exists (select 1 from ligacoes_registro where ligacao = $1 and sentido = 'entrou' and situacao = 'certa')")
        .bind(&id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    let g = g.ok_or_else(|| Erro::conflito("desligada", "Ligue antes de testar."))?;
    let segredos = whatsapp::abre(&app, s.clinica.id, g.segredos.as_deref().unwrap_or_default())?;
    let campos: whatsapp::Campos = serde_json::from_value(g.campos).unwrap_or_default();
    let (mut passos, linha) = whatsapp::prova(&app, s.clinica.id, &campos, &segredos).await;
    let certo = linha.certa;
    let mut tx = app.tx(&s).await?;
    registra(&mut tx, s.clinica.id, linha).await?;
    tx.commit().await?;
    passos.push(json!({ "nome": "Respostas", "certo": ja_chegou, "texto": if ja_chegou {
        "A Meta já falou com este endereço."
    } else {
        "A Meta ainda não falou com a clínica. Cadastre lá o endereço e o código de verificação, e assine o campo messages."
    } }));
    passos.push(
        json!({ "nome": "Modelo", "certo": campos.modelo.is_some(), "texto": if campos.modelo.is_some() {
        "Dá para escrever antes de a pessoa falar, se a Meta já aprovou o modelo."
    } else {
        "Sem modelo, só sai resposta a quem escreveu nas últimas 24 horas."
    } }),
    );
    let texto = if !certo {
        passos[0]["texto"].as_str().unwrap_or_default().to_owned()
    } else if ja_chegou && campos.modelo.is_some() {
        "Tudo certo para mandar e receber.".into()
    } else {
        "Dá para mandar. Falta um passo, veja abaixo.".into()
    };
    Ok(Json(json!({ "certo": certo, "texto": texto, "passos": passos })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Versao {
    versao: i32,
}

/// Apaga o segredo e o endereço de volta. O que estava na fila continua aprovado, para alguém mandar por fora.
pub async fn desliga(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<String>,
    Corpo(v): Corpo<Versao>,
) -> Resposta<Json<Value>> {
    entra(&app, &s).await?;
    que_liga(&id)?;
    let mut tx = app.tx(&s).await?;
    let versao: Option<i32> = sqlx::query_scalar(
        "update ligacoes set ligada = false, segredos = null, finais = '{}', chega_resumo = null, mudou_em = now(), mudou_por = $3, versao = versao + 1 \
         where ligacao = $1 and versao = $2 and ligada returning versao",
    )
    .bind(&id)
    .bind(v.versao)
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(versao) = versao else {
        return Err(if guardada(&mut tx, &id).await?.is_some() {
            Erro::VersaoAntiga
        } else {
            Erro::NaoEncontrado
        });
    };
    anota(&mut tx, &s, "desligou", "ligacao", None, json!({ "ligacao": id })).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "estado": "desligada", "versao": versao })))
}

#[derive(Serialize, FromRow)]
struct Passou {
    id: Uuid,
    quando: Hora,
    ligacao: String,
    sentido: String,
    o_que: String,
    situacao: String,
    status: Option<i16>,
    ms: Option<i32>,
    tentativa: i16,
    erro: Option<String>,
    proxima_em: Option<Hora>,
}

#[derive(Deserialize)]
pub struct Filtro {
    ligacao: Option<String>,
    situacao: Option<String>,
    cursor: Option<Uuid>,
    /// Só o que uma IA fez, pela chave dela.
    chave: Option<Uuid>,
}

pub async fn registro(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(f): Busca<Filtro>,
) -> Resposta<Json<Value>> {
    entra(&app, &s).await?;
    if let Some(l) = &f.ligacao {
        acha(l)?;
    }
    if f.situacao.as_deref().is_some_and(|x| !matches!(x, "certa" | "errada" | "espera")) {
        return Err(Erro::invalido("situacao_desconhecida", "Escolha certa, errada ou espera."));
    }
    let mut l = passou(&app, &s, &f).await?;
    let mais = l.len() > PAGINA as usize;
    l.truncate(PAGINA as usize);
    for p in l.iter_mut().filter(|p| p.ligacao == "avisos" && p.o_que.contains('.')) {
        p.o_que = nome_do_evento(&p.o_que).into();
    }
    let cursor = l.last().filter(|_| mais).map(|p| p.id);
    Ok(Json(json!({ "itens": l, "cursor": cursor })))
}

/// Duas tabelas numa linha do tempo só: os ids das duas são em ordem de hora.
async fn passou(app: &App, s: &Sessao, f: &Filtro) -> Resposta<Vec<Passou>> {
    let mut tx = app.tx(s).await?;
    let l = sqlx::query_as(
        "(select id, aconteceu_em as quando, 'avisos' as ligacao, 'saiu' as sentido, tipo as o_que, case situacao when 'mandando' then 'espera' else situacao end as situacao, \
                 status, ms, tentativa, erro, proxima_em from ligacoes_entregas \
          where ($1::uuid is null or id < $1) and ($2::text is null or $2 = 'avisos') and situacao <> 'retirada' and $4::uuid is null \
            and ($3::text is null or $3 = case situacao when 'mandando' then 'espera' else situacao end) order by id desc limit 51) \
         union all \
         (select id, quando, ligacao, sentido, o_que, situacao, status, ms, tentativa, erro, proxima_em from ligacoes_registro \
          where ($1::uuid is null or id < $1) and ($2::text is null or ligacao = $2) and ($3::text is null or situacao = $3) and ($4::uuid is null or chave_id = $4) order by id desc limit 51) \
         order by id desc limit 51",
    )
    .bind(f.cursor)
    .bind(&f.ligacao)
    .bind(&f.situacao)
    .bind(f.chave)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(l)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_que_espera_contrato_nao_liga() {
        let esperam: Vec<_> = LIGACOES.iter().filter(|l| l.espera).map(|l| l.id).collect();
        assert_eq!(esperam, ["tiss", "laboratorio"]);
        assert!(LIGACOES.iter().filter(|l| l.espera).all(|l| l.precisa.is_empty()));
        assert!(matches!(que_liga("tiss"), Err(Erro::Conflito { codigo: "espera_contrato", .. })));
        for t in ["chaves", "banco"] {
            assert!(matches!(que_liga(t), Err(Erro::Conflito { codigo: "tem_tela_propria", .. })));
        }
        assert!(que_liga(LIGACAO).is_ok() && matches!(que_liga("nada"), Err(Erro::NaoEncontrado)));
    }
}
