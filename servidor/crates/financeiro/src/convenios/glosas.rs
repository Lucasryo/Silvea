//! O que o convênio negou: por quê, até quando dá para contestar, a carta, e quanto voltou.

use std::collections::BTreeMap;

use assinatura::{Casa, dados, papeis};
use axum::{Json, extract::State, response::Response};
use nucleo::{
    App, Erro, Resposta, Sessao, auditoria,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use papel::{
    Assinatura, Par, Peca, Secao, Texto,
    escrita::{em_data, em_reais},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, postgres::PgQueryResult, types::Json as J};
use uuid::Uuid;

use super::{
    NEGA, RECEBE, VE, exige,
    lote::{hoje, ja_foi, paga},
};
use crate::tipos::{Dia, Lista, Mes, Nome, confere_dia, texto, traduz};

/// A lista de motivos, com o nome que sai na tela e no papel.
const MOTIVOS: &[(&str, &str)] = &[
    ("falta_senha", "Faltou a senha"),
    ("senha_vencida", "Senha vencida"),
    ("carteirinha", "Carteirinha vencida ou errada"),
    ("dados", "Dado errado na guia"),
    ("fora_do_prazo", "Entregue fora do prazo"),
    ("papel", "Faltou papel ou relatório"),
    ("nao_cobre", "O contrato não cobre"),
    ("repetido", "Já tinha sido cobrado"),
    ("pagou_menos", "Pagou a menos"),
    ("outro", "Outro motivo"),
];

pub fn confere_motivo(m: &str) -> Resposta<()> {
    // `pagou_menos` só nasce de um pagamento que veio curto.
    if m != "pagou_menos" && MOTIVOS.iter().any(|x| x.0 == m) {
        Ok(())
    } else {
        Err(Erro::invalido("motivo_invalido", "Escolha um dos motivos."))
    }
}

/// Põe na fila, com o prazo do contrato. Devolve até quando dá para contestar, ou nada se a ficha não diz.
#[allow(clippy::too_many_arguments)]
pub async fn nasce(
    tx: &mut Tx,
    s: &Sessao,
    convenio: Uuid,
    linhas: &[(Uuid, i64)],
    motivo: &str,
    porque: Option<&str>,
    soube: Dia,
    origem: Option<Uuid>,
) -> Resposta<Option<Dia>> {
    let ate: Vec<Option<Dia>> = sqlx::query_scalar(
        "insert into glosas (clinica_id, id, convenio_id, paciente_id, producao_id, motivo, texto, valor, \
         soube_em, contesta_ate, origem_id, criada_por) \
         select $1, id_em_ordem(), v.id, p.paciente_id, p.id, $6, $7, x.valor, $8, prazo_de($1, $8, \
         v.contestar_em, v.dias_uteis, v.cai_no_util), $9, $2 \
         from unnest($4::uuid[], $5::bigint[]) x(id, valor) join producao p on p.id = x.id join convenios v \
         on v.id = $3 returning contesta_ate",
    )
    .bind(s.clinica.id)
    .bind(s.usuario)
    .bind(convenio)
    .bind(linhas.iter().map(|l| l.0).collect::<Vec<_>>())
    .bind(linhas.iter().map(|l| l.1).collect::<Vec<_>>())
    .bind(motivo)
    .bind(porque)
    .bind(soube)
    .bind(origem)
    .fetch_all(&mut **tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    Ok(ate.first().copied().flatten())
}

#[derive(Serialize, FromRow)]
pub struct Glosa {
    id: Uuid,
    convenio: J<Nome>,
    paciente: J<Nome>,
    servico: String,
    codigo: Option<String>,
    profissional: String,
    /// O dia do atendimento.
    dia: Dia,
    senha: Option<String>,
    protocolo: Option<String>,
    enviada_em: Option<Dia>,
    motivo: String,
    texto: Option<String>,
    valor: i64,
    soube_em: Dia,
    contesta_ate: Option<Dia>,
    /// Quantos dias faltam. Negativo já passou.
    faltam: Option<i32>,
    situacao: String,
    recurso: Option<String>,
    recorreu_em: Option<Dia>,
    responde_ate: Option<Dia>,
    respondida_em: Option<Dia>,
    recuperado: i64,
    /// Quantas vezes este convênio já deu este motivo em um ano, contando esta.
    vezes: i64,
    /// E quanto disso voltou, para saber se vale contestar.
    vezes_voltou: i64,
    versao: i32,
    #[serde(skip)]
    producao_id: Uuid,
    #[serde(skip)]
    convenio_id: Uuid,
    #[serde(skip)]
    curta: bool,
}

/// `$1` é o fuso da clínica.
macro_rules! colunas {
    () => {
        "select g.id, jsonb_build_object('id', v.id, 'nome', v.nome) as convenio, jsonb_build_object('id', \
         c.id, 'nome', coalesce(c.nome_social, c.nome)) as paciente, \
            r.nome as servico, s.codigo, d.curto as profissional, p.dia, p.senha, e.protocolo, \
            e.enviada_em, g.motivo, g.texto, g.valor, g.soube_em, g.contesta_ate, \
            case when g.situacao = 'aberta' then g.contesta_ate when g.situacao = 'recorrida' then \
            g.responde_ate end - (now() at time zone $1)::date as faltam, \
            g.situacao, g.recurso, g.recorreu_em, g.responde_ate, g.respondida_em, g.recuperado, z.vezes, \
            z.voltou as vezes_voltou, g.versao, g.producao_id, g.convenio_id, \
            g.origem_id is not null as curta \
         from glosas g join convenios v on v.id = g.convenio_id join pacientes c on c.id = g.paciente_id \
         join producao p on p.id = g.producao_id \
            join procedimentos r on r.id = p.procedimento_id join profissionais d on d.id = \
            p.profissional_id left join convenio_entregas e on e.id = p.entrega_id \
            left join convenio_servicos s on s.convenio_id = g.convenio_id and s.procedimento_id = \
            p.procedimento_id \
            cross join lateral (select count(*) as vezes, count(*) filter (where x.situacao = 'recuperada') \
            as voltou from glosas x \
              where x.convenio_id = g.convenio_id and x.motivo = g.motivo and x.situacao <> 'cancelada' and \
              x.soube_em > g.soube_em - 365 and x.soube_em <= g.soube_em) z "
    };
}

#[derive(Deserialize)]
pub struct Quais {
    convenio_id: Option<Uuid>,
    /// `abertas`, que é o padrão, traz o que espera a clínica ou o convênio. `todas` inclui o que já acabou.
    situacao: Option<String>,
    mes: Option<Mes>,
}

/// `GET /glosas`: a fila, por dias que faltam e depois por valor.
pub async fn lista(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(q): Busca<Quais>,
) -> Resposta<Json<Lista<Glosa>>> {
    exige(&s, VE)?;
    let mut tx = app.tx(&s).await?;
    let itens = sqlx::query_as::<_, Glosa>(concat!(
        colunas!(),
        "where g.situacao <> 'cancelada' and ($2 or g.situacao in ('aberta','recorrida')) and ($3::uuid is \
         null or g.convenio_id = $3) \
           and ($4::date is null or p.dia >= $4 and p.dia < $4 + interval '1 month') \
         order by g.situacao = 'aberta' desc, g.situacao = 'recorrida' desc, faltam nulls last, g.valor \
         desc, g.id limit 501"
    ))
    .bind(&s.clinica.fuso)
    .bind(q.situacao.as_deref() == Some("todas"))
    .bind(q.convenio_id)
    .bind(q.mes)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(Lista::corta(itens, 500, |g| g.id)))
}

async fn le(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<Glosa> {
    sqlx::query_as(concat!(
        colunas!(),
        "where g.id = \
     $2"
    ))
    .bind(&s.clinica.fuso)
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)
}

#[derive(Deserialize)]
pub struct Mudar {
    versao: i32,
    /// `corrigir`, `recorrer`, `recuperar`, `perder` ou `reabrir`.
    acao: String,
    /// O dia da ação: quando contestou, ou quando o dinheiro chegou.
    dia: Option<Dia>,
    /// O que a clínica respondeu. Vira a carta.
    recurso: Option<String>,
    /// Quanto voltou.
    valor: Option<i64>,
    motivo: Option<String>,
    texto: Option<String>,
    soube_em: Option<Dia>,
    contesta_ate: Option<Dia>,
}

/// `PATCH /glosas/{id}`: cada passo da fila.
pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(m): Corpo<Mudar>,
) -> Resposta<Json<Glosa>> {
    exige(&s, if m.acao == "recuperar" { RECEBE } else { NEGA })?;
    let recurso = texto(m.recurso, 4000, "Carta")?;
    let porque = texto(m.texto, 300, "Motivo")?;
    let mut tx = app.tx(&s).await?;
    let antes = le(&mut tx, &s, id).await?;
    if antes.versao != m.versao {
        return Err(Erro::VersaoAntiga);
    }
    let viva = matches!(&*antes.situacao, "aberta" | "recorrida");
    let hoje = hoje(&mut tx, &s).await?;
    let dia = ja_foi(m.dia, hoje)?;
    let barra = || Erro::conflito("passo_invalido", "Esta recusa já foi resolvida. Reabra antes de mudar.");
    match &*m.acao {
        "corrigir" => {
            if !viva {
                return Err(barra());
            }
            if let Some(x) = m.motivo.as_deref().filter(|x| *x != antes.motivo) {
                confere_motivo(x)?;
            }
            confere_dia(m.contesta_ate)?;
            let soube = m.soube_em.map(|d| ja_foi(Some(d), hoje)).transpose()?;
            sqlx::query(
                "update glosas g set motivo = coalesce($2, g.motivo), texto = coalesce($3, g.texto), \
                 recurso = coalesce($4, g.recurso), soube_em = coalesce($5, g.soube_em), \
                    contesta_ate = coalesce($6, case when $5 is null then g.contesta_ate \
                      else prazo_de(g.clinica_id, $5, v.contestar_em, v.dias_uteis, v.cai_no_util) end), \
                      versao = g.versao + 1 \
                 from convenios v where v.id = g.convenio_id and g.id = $1 and g.versao = $7",
            )
            .bind(id)
            .bind(m.motivo)
            .bind(porque)
            .bind(recurso)
            .bind(soube)
            .bind(m.contesta_ate)
            .bind(antes.versao)
            .execute(&mut *tx)
            .await
            .map(|r| uma_so(&r))??;
            registra(&mut tx, &s, "corrigiu", id, json!({})).await?;
        }
        "recorrer" => {
            if antes.situacao != "aberta" {
                return Err(barra());
            }
            sqlx::query(
                "update glosas g set situacao = 'recorrida', recorreu_em = $2, recurso = coalesce($3, \
                 g.recurso), \
                    responde_ate = prazo_de(g.clinica_id, $2, v.responde_em, v.dias_uteis, v.cai_no_util), \
                    versao = g.versao + 1 \
                 from convenios v where v.id = g.convenio_id and g.id = $1 and g.versao = $4",
            )
            .bind(id)
            .bind(dia)
            .bind(recurso)
            .bind(antes.versao)
            .execute(&mut *tx)
            .await
            .map(|r| uma_so(&r))??;
            registra(&mut tx, &s, "recorreu", id, json!({ "dia": dia, "valor": antes.valor })).await?;
        }
        "recuperar" => {
            if antes.situacao == "recuperada" {
                return Err(barra());
            }
            let valor = m.valor.unwrap_or(antes.valor);
            if !(1..=antes.valor).contains(&valor) {
                return Err(Erro::invalido(
                    "valor_invalido",
                    "O que voltou vai de um centavo até o que foi \
                 negado.",
                ));
            }
            let lancamento = novo_id();
            if antes.curta {
                volta_o_que_faltou(&mut tx, &s, &antes, lancamento, valor, dia).await?;
            } else {
                let um = BTreeMap::from([(antes.producao_id, valor)]);
                paga(&mut tx, &s, antes.convenio_id, lancamento, &um, &[], dia, "recuperou", ("glosa", id))
                    .await?;
            }
        }
        "perder" => {
            if !viva {
                return Err(barra());
            }
            sqlx::query(
                "update glosas set situacao = 'perdida', respondida_em = $2, texto = coalesce($3, \
             texto), versao = versao + 1 where id = $1 and versao = $4",
            )
            .bind(id)
            .bind(dia)
            .bind(porque)
            .bind(antes.versao)
            .execute(&mut *tx)
            .await
            .map(|r| uma_so(&r))??;
            registra(&mut tx, &s, "perdeu", id, json!({ "valor": antes.valor })).await?;
        }
        "reabrir" => {
            if antes.situacao != "perdida" {
                return Err(Erro::conflito(
                    "passo_invalido",
                    "Só se reabre o que foi dado por perdido. O que \
                 foi pago volta pelo caixa.",
                ));
            }
            sqlx::query(
                "update glosas set situacao = case when recorreu_em is null then 'aberta' else \
             'recorrida' end, respondida_em = null, versao = versao + 1 where id = $1 and versao = $2",
            )
            .bind(id)
            .bind(antes.versao)
            .execute(&mut *tx)
            .await
            .map_err(|e| traduz(e.into()))
            .map(|r| uma_so(&r))??;
            registra(&mut tx, &s, "reabriu", id, json!({})).await?;
        }
        _ => return Err(Erro::invalido("acao_invalida", "Este passo não existe.")),
    }
    let g = le(&mut tx, &s, id).await?;
    sqlx::query("select avisa('glosa', $1, $2)").bind(id).bind(g.versao).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(g))
}

/// Outro aparelho deu o mesmo passo enquanto este esperava a vez: nada fica, nem a entrada no caixa que já tinha nascido.
fn uma_so(r: &PgQueryResult) -> Resposta<()> {
    if r.rows_affected() == 1 { Ok(()) } else { Err(Erro::VersaoAntiga) }
}

async fn registra(tx: &mut Tx, s: &Sessao, acao: &'static str, id: Uuid, d: Value) -> Resposta<()> {
    auditoria::registra(tx, s, acao, "glosa", Some(id), Some(d)).await
}

/// O pagamento veio curto e agora veio o resto. Mês aberto: a linha volta a valer mais. Mês fechado: a parte de quem
/// atendeu entra como ajuste no primeiro mês aberto, na mesma proporção.
async fn volta_o_que_faltou(
    tx: &mut Tx,
    s: &Sessao,
    g: &Glosa,
    lancamento: Uuid,
    valor: i64,
    dia: Dia,
) -> Resposta<()> {
    registra(tx, s, "recuperou", g.id, json!({ "valor": valor, "lancamento_id": lancamento })).await?;
    sqlx::query("select fila_do_repasse($1)").bind(s.clinica.id).execute(&mut **tx).await?;
    sqlx::query(
        "insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, forma, \
         vence_em, dia, confirmado_em, confirmado_por, paciente_id, convenio_id, criado_por) \
         select $1, $2, 'entrada', 'confirmado', left(v.nome || ', diferença recebida', 200), \
         'atendimentos', $5, 'convenio', $6, $6, now(), $3, $7, v.id, $3 from convenios v where v.id = $4",
    )
    .bind(s.clinica.id)
    .bind(lancamento)
    .bind(s.usuario)
    .bind(g.convenio_id)
    .bind(valor)
    .bind(dia)
    .bind(g.paciente.0.id)
    .execute(&mut **tx)
    .await?;
    // A parte de quem atendeu neste valor, pela conta que fechou o mês.
    let ajuste: Option<Uuid> = sqlx::query_scalar(
        "insert into repasse_ajustes (clinica_id, id, profissional_id, mes, valor, motivo, producao_id, \
         estorno_id, criado_por) \
         select $1, id_em_ordem(), p.profissional_id, mes_aberto($1, $5), x.valor, 'Diferença do convênio recebida', p.id, $6, $2 \
         from producao p join repasse_linhas l on l.fechamento_id = p.fechamento_id and l.producao_id = p.id, \
           lateral (select round(l.repasse * $4 / nullif(p.valor - p.desconto - p.taxa, 0)::numeric)::bigint as valor) x \
         where p.id = $3 and not p.repasse_fixo and p.valor > p.desconto + p.taxa and x.valor <> 0 returning id",
    )
    .bind(s.clinica.id)
    .bind(s.usuario)
    .bind(g.producao_id)
    .bind(valor)
    .bind(dia)
    .bind(lancamento)
    .fetch_optional(&mut **tx)
    .await?;
    sqlx::query(
        "update producao set desconto = desconto - $2, abatido = abatido - $2, desconto_nome = case when \
         abatido = $2 then nullif(desconto_nome, 'Abatido no pagamento') else desconto_nome end, \
            versao = versao + 1 where id = $1 and fechamento_id is null and abatido >= $2 and situacao = \
            'recebido'",
    )
    .bind(g.producao_id)
    .bind(valor)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "update glosas set situacao = 'recuperada', recuperado = $2, lancamento_id = $3, ajuste_id \
     = $4, respondida_em = $5, versao = versao + 1 where id = $1 and versao = $6",
    )
    .bind(g.id)
    .bind(valor)
    .bind(lancamento)
    .bind(ajuste)
    .bind(dia)
    .bind(g.versao)
    .execute(&mut **tx)
    .await
    .map(|r| uma_so(&r))?
}

/// `GET /glosas/{id}/papel`: a carta de contestação, pronta para assinar.
pub async fn carta(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Response> {
    exige(&s, NEGA)?;
    let mut tx = app.tx(&s).await?;
    let g = le(&mut tx, &s, id).await?;
    let profissional: Uuid = sqlx::query_scalar(
        "select profissional_id from producao where id = \
     $1",
    )
    .bind(g.producao_id)
    .fetch_one(&mut *tx)
    .await?;
    let carteirinha: Option<String> = sqlx::query_scalar(
        "select carteirinha from pacientes_ficha where \
     paciente_id = $1",
    )
    .bind(g.paciente.0.id)
    .fetch_optional(&mut *tx)
    .await?
    .flatten();
    let casa = Casa::busca(&mut tx, &app, &s).await?;
    let paciente = dados::paciente(&mut tx, g.paciente.0.id, casa.hoje()).await?.papel;
    let quem = dados::profissional(&mut tx, profissional).await?.papel;
    auditoria::registra(&mut tx, &s, "imprimiu", "glosa", Some(id), None).await?;
    tx.commit().await?;
    let nome = format!("contestacao {} {}", g.convenio.0.nome, paciente.nome);
    let mut fatos = vec![
        Par::novo("Atendimento", format!("{}, em {}", g.servico, em_data(g.dia.0))),
        Par::novo("Valor contestado", em_reais(g.valor)),
        Par::novo("O que o convênio disse", diz_motivo(&g)),
    ];
    for (rotulo, v) in [
        ("Carteirinha", &carteirinha),
        ("Senha", &g.senha),
        (
            "Código do \
     serviço",
            &g.codigo,
        ),
        ("Protocolo da entrega", &g.protocolo),
    ] {
        if let Some(v) = v {
            fatos.push(Par::novo(rotulo, v.clone()));
        }
    }
    let peca = Texto {
        titulo: "Contestação de recusa de pagamento".into(),
        resumo: Some(format!("Para {}", g.convenio.0.nome)),
        paciente: Some(paciente),
        profissional: Some(quem),
        texto: "Pedimos a revisão da recusa abaixo e o pagamento do valor contestado.".into(),
        secoes: vec![
            Secao {
                titulo: "O que foi recusado".into(),
                texto: fatos
                    .iter()
                    .map(|p| {
                        format!(
                            "- {}: \
             {}",
                            p.rotulo, p.valor
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
            },
            Secao {
                titulo: "Por que \
             contestamos"
                    .into(),
                texto: g.recurso.clone().unwrap_or_else(|| {
                    "Escreva aqui a resposta da \
             clínica."
                        .into()
                }),
            },
        ],
        assinatura: Assinatura::AMao,
        assinam: vec![],
    };
    let marca = g.recurso.is_none().then_some("rascunho");
    Ok(papeis::resposta(casa.imprime_com(marca, Peca::Texto(peca)).await?, &nome))
}

fn diz_motivo(g: &Glosa) -> String {
    let nome = MOTIVOS.iter().find(|m| m.0 == g.motivo).map_or("Outro motivo", |m| m.1);
    match &g.texto {
        Some(t) if g.motivo == "outro" => t.clone(),
        Some(t) => format!("{nome}. {t}"),
        None => nome.into(),
    }
}
