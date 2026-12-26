//! Os códigos que nascem no banco da clínica: um por conta, com o valor travado. A conta mudou ou fechou de outro jeito, o
//! código é cancelado lá.

use nucleo::{App, Resposta, banco::Tx, novo_id};
use serde_json::Value;
use sqlx::FromRow;
use uuid::Uuid;

use super::{
    chegou,
    fala::{self, Banco, Cobranca, Como, Criada, Recusa},
    mercado_pago, novos,
    quais::Fala,
};

/// Quem recebe por mensagem paga daqui a uns dias.
const DIAS: u16 = 7;
/// Quantos códigos por volta. O resto vai na volta seguinte, logo depois.
const POR_VOLTA: i64 = 12;
/// Quanto a gerência espera, no máximo, os códigos serem cancelados ao trocar de banco.
const LARGA: std::time::Duration = std::time::Duration::from_secs(15);

/// O código que já nasceu e ainda serve para esta conta. Quem abre deixa a pergunta mais atenta.
pub async fn pronto(tx: &mut Tx, conta: Uuid, valor: i64) -> Resposta<Option<(Uuid, String)>> {
    let c: Option<(Uuid, String, bool)> = sqlx::query_as(
        "select id, codigo, visto_em < now() - interval '1 minute' from pix_codigos where lancamento_id = $1 and valor = $2 \
           and situacao = 'aberto' and vale_ate > now() + interval '1 hour' order by criado_em desc limit 1",
    )
    .bind(conta)
    .bind(valor)
    .fetch_optional(&mut **tx)
    .await?;
    let Some((id, codigo, faz_tempo)) = c else { return Ok(None) };
    if faz_tempo {
        sqlx::query(
            "update pix_codigos set visto_em = now(), proxima_em = least(proxima_em, now() + interval '8 seconds') where id = $1",
        )
        .bind(id)
        .execute(&mut **tx)
        .await?;
    }
    Ok(Some((id, codigo)))
}

#[derive(FromRow)]
struct Base {
    segredos: Vec<u8>,
    versao: i32,
    valor: i64,
    chave: String,
    nome: String,
    cidade: String,
    /// Acabou de não dar: não insiste a cada olhada da tela.
    cansou: bool,
}

pub enum Nasceu {
    /// O número dele e o copia e cola.
    Sim(Uuid, String),
    /// O banco não criou, e por quê.
    Nao(&'static str),
    /// Nesta clínica o código não nasce no banco.
    Dispensa,
}

/// O código desta conta, criado no banco se ainda não há. Sem transação aberta: é uma conversa com quem está longe.
pub async fn gera(app: &App, clinica: Uuid, conta: Uuid) -> Resposta<Nasceu> {
    if !super::ligado(app, clinica).await? {
        return Ok(Nasceu::Dispensa);
    }
    let mut tx = app.tx_da_clinica(clinica).await?;
    let b: Option<Base> = sqlx::query_as(
        "select b.segredos, b.versao, l.valor, r.chave, r.nome, r.cidade, exists (select 1 from pix_codigos c \
             where c.lancamento_id = l.id and c.falhou_em > now() - interval '30 seconds') as cansou \
         from lancamentos l, pix_banco b, pix_recebe r where l.id = $1 and l.tipo = 'entrada' and l.situacao = 'previsto' \
           and b.ligada and b.falhas = 0 and (b.mostra ->> 'cria')::boolean for no key update of l",
    )
    .bind(conta)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(b) = b else { return Ok(Nasceu::Dispensa) };
    if let Some((id, c)) = pronto(&mut tx, conta, b.valor).await? {
        tx.commit().await?;
        return Ok(Nasceu::Sim(id, c));
    }
    // Dois toques juntos pedem com o mesmo número, e o banco devolve a mesma cobrança.
    let meio: Option<(Uuid, Option<String>)> = sqlx::query_as(
        "select id, numero from pix_codigos where lancamento_id = $1 and valor = $2 and situacao = 'nasce' order by criado_em desc limit 1",
    )
    .bind(conta)
    .bind(b.valor)
    .fetch_optional(&mut *tx)
    .await?;
    if b.cansou {
        let demora = meio.is_some_and(|(_, numero)| numero.is_some());
        return Ok(Nasceu::Nao(if demora {
            mercado_pago::DEMORA
        } else {
            "O banco não criou o código agora há pouco."
        }));
    }
    let (id, numero) = if let Some(m) = meio {
        m
    } else {
        let id = novo_id();
        sqlx::query("insert into pix_codigos (clinica_id, id, lancamento_id, valor) values ($1, $2, $3, $4)")
            .bind(clinica)
            .bind(id)
            .bind(conta)
            .bind(b.valor)
            .execute(&mut *tx)
            .await?;
        (id, None)
    };
    tx.commit().await?;

    // Segredo que não abre não impede ninguém de pagar: a volta seguinte avisa a gerência.
    let Ok(segredos) = fala::abre(app, clinica, &b.segredos) else {
        return Ok(Nasceu::Nao("O banco da clínica precisa ser ligado de novo."));
    };
    let banco = Banco { app, clinica, versao: b.versao, s: &segredos };
    let pede = Cobranca { id, valor: b.valor, chave: &b.chave, nome: &b.nome, cidade: &b.cidade, dias: DIAS };
    let veio = match numero {
        // O banco já aceitou, e só faltava o código.
        Some(numero) => banco.mp_espera(id, &numero).await.map(|codigo| Criada { numero, codigo }),
        None => banco.cria(&pede).await,
    };
    let mut tx = app.tx_da_clinica(clinica).await?;
    let r = match veio {
        Ok(Criada { numero, codigo: None }) => {
            sqlx::query(
                "update pix_codigos set numero = $2, falhou_em = now(), visto_em = now(), proxima_em = now() + interval '8 seconds' \
                 where id = $1 and situacao = 'nasce'",
            )
            .bind(id)
            .bind(&numero)
            .execute(&mut *tx)
            .await?;
            Nasceu::Nao(mercado_pago::DEMORA)
        }
        Ok(Criada { numero, codigo: Some(codigo) }) => {
            sqlx::query(
                "update pix_codigos set situacao = 'aberto', numero = $2, codigo = $3, falhou_em = null, visto_em = now(), \
                   vale_ate = now() + make_interval(days => $4), proxima_em = now() + interval '8 seconds' \
                 where id = $1 and situacao = 'nasce'",
            )
            .bind(id)
            .bind(&numero)
            .bind(&codigo)
            .bind(i32::from(DIAS))
            .execute(&mut *tx)
            .await?;
            Nasceu::Sim(id, codigo)
        }
        Err(r) => {
            tracing::warn!(diz = r.diz, "o banco da clínica não criou o código");
            sqlx::query("update pix_codigos set falhou_em = now(), situacao = case when $2 then 'fechado' else situacao end where id = $1")
                .bind(id)
                .bind(mercado_pago::de_vez(&r) || fala::de_vez(&r))
                .execute(&mut *tx)
                .await?;
            Nasceu::Nao(r.diz)
        }
    };
    tx.commit().await?;
    Ok(r)
}

/// Do que veio escrito no Pix ao lançamento: o número da conta, nos códigos feitos aqui, ou o do código que nasceu no banco.
pub async fn das_marcas(tx: &mut Tx, marcas: &[Option<&str>]) -> Resposta<Vec<Option<Uuid>>> {
    let daqui: Vec<Option<Uuid>> = marcas.iter().map(|m| super::da_marca((*m)?)).collect();
    let do_banco: Vec<Option<Uuid>> = marcas.iter().map(|m| do_codigo((*m)?)).collect();
    if do_banco.iter().all(Option::is_none) {
        return Ok(daqui);
    }
    let achados: Vec<(Uuid, Uuid)> =
        sqlx::query_as("select id, lancamento_id from pix_codigos where id = any($1)")
            .bind(do_banco.iter().flatten().copied().collect::<Vec<_>>())
            .fetch_all(&mut **tx)
            .await?;
    let conta = |c: Uuid| achados.iter().find(|(id, _)| *id == c).map(|(_, l)| *l);
    Ok(daqui.into_iter().zip(do_banco).map(|(d, b)| d.or_else(|| conta(b?))).collect())
}

/// O número de um código que nasceu no banco: trinta e duas letras e números.
pub fn do_codigo(t: &str) -> Option<Uuid> {
    (t.len() == 32).then(|| Uuid::try_parse(t).ok()).flatten()
}

/// Estes já foram pagos.
pub async fn fecha(app: &App, clinica: Uuid, ids: &[Uuid]) -> Resposta<()> {
    if ids.is_empty() {
        return Ok(());
    }
    let mut tx = app.tx_da_clinica(clinica).await?;
    sqlx::query("update pix_codigos set situacao = 'fechado' where id = any($1) and situacao <> 'fechado'")
        .bind(ids)
        .execute(&mut *tx)
        .await?;
    Ok(tx.commit().await?)
}

#[derive(FromRow)]
struct Aberto {
    id: Uuid,
    numero: String,
    /// O código já está com alguém. Falso: o banco aceitou a cobrança e ainda está fazendo o código.
    aberto: bool,
    venceu: bool,
    /// A conta fechou de outro jeito, ou agora é de outro valor.
    sobrou: bool,
}

/// Cuida dos códigos em aberto. Onde o banco não conta o que entrou, pergunta por um de cada vez. Em qualquer um, cancela o
/// que não vale mais. Responde se ficou algum para a volta seguinte.
pub async fn cuida(
    app: &App,
    clinica: Uuid,
    fuso: &str,
    banco: &Banco<'_>,
) -> Resposta<Result<bool, Recusa>> {
    let um_a_um = match banco.s.qual() {
        Ok(q) => q.fala == Fala::MercadoPago,
        Err(r) => return Ok(Err(r)),
    };
    let mut tx = app.tx_da_clinica(clinica).await?;
    let vez: Vec<Aberto> = sqlx::query_as(
        "select * from (select c.id, c.numero, c.situacao = 'aberto' as aberto, c.proxima_em, \
             coalesce(c.vale_ate, c.criado_em + interval '7 days') < now() as venceu, \
             l.situacao <> 'previsto' or l.valor <> c.valor as sobrou \
           from pix_codigos c join lancamentos l on l.id = c.lancamento_id \
           where (c.situacao = 'aberto' or (c.situacao = 'nasce' and c.numero is not null)) and c.proxima_em <= now()) x \
         where $1 or venceu or sobrou order by proxima_em limit $2",
    )
    .bind(um_a_um)
    .bind(POR_VOLTA)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    for c in &vez {
        let (como, codigo) =
            match if um_a_um { banco.mp_ve(c.id, &c.numero).await } else { Ok((Como::Aberta, None)) } {
                Ok(v) => v,
                Err(r) => return Ok(Err(r)),
            };
        let acabou = match como {
            Como::Acabou => true,
            Como::Paga(e) => {
                for e in novos(app, clinica, vec![e]).await? {
                    chegou(app, clinica, fuso, &e).await?;
                }
                true
            }
            Como::Aberta if c.sobrou || (c.venceu && !c.aberto) => match banco.cancela(c.id, &c.numero).await
            {
                Ok(foi) => foi || !c.sobrou,
                Err(r) => return Ok(Err(r)),
            },
            Como::Aberta => {
                if let Some(codigo) = codigo.filter(|_| !c.aberto) {
                    chegou_o_codigo(app, clinica, c.id, &codigo).await?;
                }
                c.venceu && !um_a_um
            }
        };
        if acabou {
            fecha(app, clinica, &[c.id]).await?;
        } else {
            depois(app, clinica, c.id).await?;
        }
    }
    Ok(Ok(vez.len() >= usize::try_from(POR_VOLTA).unwrap_or(usize::MAX)))
}

/// O código que faltava. A próxima pessoa que abrir a conta já vê este.
async fn chegou_o_codigo(app: &App, clinica: Uuid, id: Uuid, codigo: &str) -> Resposta<()> {
    let mut tx = app.tx_da_clinica(clinica).await?;
    sqlx::query(
        "update pix_codigos set situacao = 'aberto', codigo = $2, falhou_em = null, \
           vale_ate = criado_em + make_interval(days => $3) where id = $1 and situacao = 'nasce'",
    )
    .bind(id)
    .bind(codigo)
    .bind(i32::from(DIAS))
    .execute(&mut *tx)
    .await?;
    Ok(tx.commit().await?)
}

/// A clínica vai trocar ou desligar este banco. O que já foi pago entra, e o resto se cancela lá, enquanto a chave ainda
/// vale. Se o banco não ajudar, a troca segue: o código que sobrou deixa de contar aqui e vence sozinho.
pub async fn larga(app: &App, fuso: &str, clinica: Uuid, versao: i32, s: &fala::Segredos) -> Resposta<()> {
    let mut tx = app.tx_da_clinica(clinica).await?;
    let abertos: Vec<(Uuid, String)> = sqlx::query_as(
        "select id, numero from pix_codigos where situacao <> 'fechado' and numero is not null \
           and coalesce(vale_ate, criado_em + interval '7 days') > now() order by visto_em desc limit 200",
    )
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let banco = Banco { app, clinica, versao, s };
    let um_a_um = s.qual().is_ok_and(|q| q.fala == Fala::MercadoPago);
    let ate = tokio::time::Instant::now() + LARGA;
    for (id, numero) in abertos {
        if tokio::time::Instant::now() > ate {
            break;
        }
        // Já paga não se cancela: por isso pergunta primeiro.
        let como = if um_a_um { banco.mp_como(id, &numero).await } else { Ok(Como::Aberta) };
        match como {
            Ok(Como::Paga(e)) => {
                for e in novos(app, clinica, vec![e]).await? {
                    chegou(app, clinica, fuso, &e).await?;
                }
            }
            Ok(Como::Aberta) if banco.cancela(id, &numero).await.is_err() => break,
            Ok(_) => {}
            Err(_) => break,
        }
    }
    let mut tx = app.tx_da_clinica(clinica).await?;
    sqlx::query("update pix_codigos set situacao = 'fechado' where situacao <> 'fechado'")
        .execute(&mut *tx)
        .await?;
    Ok(tx.commit().await?)
}

/// Quem acabou de abrir o código está pagando agora. Depois de um dia, uma vez por hora basta.
async fn depois(app: &App, clinica: Uuid, id: Uuid) -> Resposta<()> {
    let mut tx = app.tx_da_clinica(clinica).await?;
    sqlx::query(
        "update pix_codigos set proxima_em = now() + case when visto_em > now() - interval '15 minutes' then interval '8 seconds' \
             when visto_em > now() - interval '1 day' then interval '5 minutes' else interval '1 hour' end where id = $1",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    Ok(tx.commit().await?)
}

/// O código desta conta para a tela, já com o que ela precisa saber. `v["pix"]["conta"]` é quem espera por ele.
pub fn espera(v: &Value) -> Option<Uuid> {
    v["pix"]["conta"].as_str()?.parse().ok()
}
