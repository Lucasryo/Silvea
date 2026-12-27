//! Ajustes da clínica. A chave e o que ela aceita moram aqui: valor desconhecido não entra no banco.

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta,
    erro::{Caminho, Corpo},
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::FromRow;

use crate::rotinas;

#[derive(Clone, Copy, Serialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
enum Aceita {
    Numero { min: i64, max: i64, passo: i64, padrao: i64 },
    Opcao { opcoes: &'static [&'static str], padrao: &'static str },
    Texto { maximo: usize },
}

use Aceita::{Numero, Opcao, Texto};

impl Aceita {
    fn padrao(self) -> Value {
        match self {
            Numero { padrao, .. } => json!(padrao),
            Opcao { padrao, .. } => json!(padrao),
            Texto { .. } => json!(""),
        }
    }

    fn confere(self, v: &Value) -> Resposta<Value> {
        let r = match self {
            Numero { min, max, .. } => v.as_i64().filter(|n| (min..=max).contains(n)).map(|n| json!(n)),
            Opcao { opcoes, .. } => v.as_str().filter(|o| opcoes.contains(o)).map(|o| json!(o)),
            Texto { maximo } => {
                v.as_str().map(str::trim).filter(|t| t.chars().count() <= maximo).map(|t| json!(t))
            }
        };
        r.ok_or_else(|| {
            let recado = match self {
                Numero { min, max, .. } => format!("Use um número de {min} a {max}."),
                Opcao { opcoes, .. } => format!("Escolha uma das opções: {}.", opcoes.join(", ")),
                Texto { maximo } => format!("Escreva até {maximo} letras."),
            };
            Erro::invalido("fora_do_limite", recado)
        })
    }
}

struct Ajuste {
    chave: &'static str,
    nome: &'static str,
    aceita: Aceita,
    /// Alguma parte do sistema já obedece.
    cumpre: bool,
}

const fn a(chave: &'static str, nome: &'static str, aceita: Aceita, cumpre: bool) -> Ajuste {
    Ajuste { chave, nome, aceita, cumpre }
}

/// Minutos de atraso até o painel sugerir a falta.
pub const FALTA_MIN: &str = "falta_min";
pub const FALTA_MIN_PADRAO: i64 = 15;

#[rustfmt::skip]
const AJUSTES: &[Ajuste] = &[
    // Em centésimos de por cento: 1000 é 10%. Quem lê é o orçamento, em financeiro.
    a("desconto_livre", "Desconto que não pede aprovação", Numero { min: 0, max: 10_000, passo: 100, padrao: 1000 }, true),
    a(FALTA_MIN, "Minutos de atraso até sugerir a falta", Numero { min: 5, max: 60, passo: 5, padrao: FALTA_MIN_PADRAO }, true),
    // Quem lê é a fila de confirmações, em `agenda::confirmacoes`, com o mesmo padrão.
    a("confirma_ate", "Hora do dia anterior até quando esperar a confirmação", Numero { min: 8, max: 20, passo: 1, padrao: 17 }, true),
    a("parado_min", "Minutos parado até a tela travar", Numero { min: 5, max: 60, passo: 5, padrao: 10 }, true),
    a("papel", "Folha impressa", Opcao { opcoes: &["a4", "a5"], padrao: "a4" }, true),
    // Quem lê estes é `clinico::papel` e `assinatura::dados`, com os mesmos padrões. Zero dia não escreve validade.
    a("receita_dias_simples", "Validade da receita comum, em dias. Zero não escreve", Numero { min: 0, max: 365, passo: 30, padrao: 0 }, true),
    a("receita_dias_antibiotico", "Validade da receita de antibiótico, em dias. Confira com seu farmacêutico", Numero { min: 1, max: 30, passo: 1, padrao: 10 }, true),
    a("receita_dias_controle", "Validade da receita de controle especial, em dias. Confira com seu farmacêutico", Numero { min: 1, max: 30, passo: 1, padrao: 30 }, true),
    a("receita_vias_antibiotico", "Vias da receita de antibiótico, no papel. Confira com seu farmacêutico", Numero { min: 1, max: 2, passo: 1, padrao: 2 }, true),
    a("receita_vias_controle", "Vias da receita de controle especial, no papel. Confira com seu farmacêutico", Numero { min: 1, max: 2, passo: 1, padrao: 2 }, true),
    // Quem obedece é o banco, em `hora_de_mandar`: a mensagem aprovada espera a hora. O de baixo sai no link do paciente.
    a("horario_mensagens", "Horário para mandar mensagem", Opcao { opcoes: &["8a18", "8a20"], padrao: "8a18" }, true),
    // Os freios das rotinas. A conta soma tudo o que a pessoa recebeu, não só de uma regra.
    a(rotinas::SEMANA, "Mensagens por pessoa em sete dias", Numero { min: 1, max: 7, passo: 1, padrao: rotinas::SEMANA_PADRAO }, true),
    a(rotinas::DIA, "Mensagens das rotinas por dia, na clínica inteira", Numero { min: 10, max: 500, passo: 10, padrao: rotinas::DIA_PADRAO }, true),
    a(rotinas::PARADAS, "Rotinas andando ou paradas", Opcao { opcoes: &["andando", "paradas"], padrao: "andando" }, true),
    a("encarregado_dados", "Quem cuida dos dados pessoais", Texto { maximo: 120 }, true),
];

#[derive(FromRow)]
struct Linha {
    chave: String,
    valor: Value,
    versao: i32,
}

fn mostra(x: &Ajuste, guardado: Option<&Linha>) -> Value {
    json!({
        "chave": x.chave, "nome": x.nome, "aceita": x.aceita, "cumpre": x.cumpre, "padrao": x.aceita.padrao(),
        "valor": guardado.map_or_else(|| x.aceita.padrao(), |l| l.valor.clone()),
        // Zero quando a clínica nunca mexeu.
        "versao": guardado.map_or(0, |l| l.versao),
    })
}

/// O nome do ajuste e os dois valores, como a pessoa lê. Quem nunca foi mexido vale o padrão.
pub(crate) fn diz(
    chave: &str,
    antes: Option<&Value>,
    depois: Option<&Value>,
) -> Option<(&'static str, String, String)> {
    let x = AJUSTES.iter().find(|a| a.chave == chave)?;
    let nome = x.nome.split(['.', ',']).next().unwrap_or(x.nome);
    let escreve = |v: Option<&Value>| {
        let v = v.filter(|v| !v.is_null()).cloned().unwrap_or_else(|| x.aceita.padrao());
        match (chave, v) {
            ("desconto_livre", Value::Number(n)) => {
                let c = n.as_i64().unwrap_or(0);
                if c % 100 == 0 { format!("{}%", c / 100) } else { format!("{},{:02}%", c / 100, c % 100) }
            }
            ("confirma_ate", v) => format!("{v}h"),
            ("papel", Value::String(t)) => t.to_uppercase(),
            ("horario_mensagens", Value::String(t)) => match t.split_once('a') {
                Some((de, ate)) => format!("{de}h às {ate}h"),
                None => t,
            },
            (_, Value::String(t)) if t.is_empty() => "ninguém".into(),
            (_, Value::String(t)) => t,
            (_, v) => v.to_string(),
        }
    };
    Some((nome, escreve(antes), escreve(depois)))
}

/// Qualquer pessoa lê: a tela dela precisa saber o papel e o tempo de travar. Só quem configura muda.
pub async fn lista(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    let mut tx = app.tx(&s).await?;
    let l: Vec<Linha> =
        sqlx::query_as("select chave, valor, versao from ajustes limit 200").fetch_all(&mut *tx).await?;
    tx.commit().await?;
    let itens: Vec<Value> =
        AJUSTES.iter().map(|x| mostra(x, l.iter().find(|l| l.chave == x.chave))).collect();
    Ok(Json(json!({ "itens": itens })))
}

#[derive(Deserialize)]
pub struct Mudar {
    valor: Value,
    versao: i32,
}

pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(chave): Caminho<String>,
    Corpo(m): Corpo<Mudar>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::ConfigurarModulos)?;
    let x = AJUSTES.iter().find(|x| x.chave == chave).ok_or(Erro::NaoEncontrado)?;
    let valor = x.aceita.confere(&m.valor)?;
    let mut tx = app.tx(&s).await?;
    let l: Linha = sqlx::query_as(
        "with antes as (select valor from ajustes where chave = $2), \
              a as (insert into ajustes as a (clinica_id, chave, valor) select $1, $2, $3 where $4 = 0 \
                      or exists (select 1 from ajustes where chave = $2) \
                    on conflict (clinica_id, chave) do update set valor = excluded.valor, versao = a.versao + 1 \
                      where a.versao = $4 returning chave, valor, versao), \
              h as (insert into auditoria (clinica_id, id, usuario_id, acao, alvo, detalhe) \
                    select $1, id_em_ordem(), $5, 'mudou', 'ajuste', \
                      jsonb_build_object('chave', chave, 'de', (select valor from antes), 'para', valor) from a) \
         select chave, valor, versao from a",
    )
    .bind(s.clinica.id)
    .bind(x.chave)
    .bind(valor)
    .bind(m.versao)
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::VersaoAntiga)?;
    // Parar tudo segura também o que as rotinas já tinham aprovado e ainda não saiu: volta a esperar alguém.
    if x.chave == rotinas::PARADAS && l.valor == "paradas" {
        sqlx::query(
            "update mensagens m set situacao = 'pronta', versao = m.versao + 1 where m.situacao = 'aprovada' and m.aprovada_por is null \
             and exists (select 1 from rotina_feitos f where f.mensagem_id = m.id)",
        )
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(Json(mostra(x, Some(&l))))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn padrao_cabe_e_lixo_nao() {
        for x in AJUSTES {
            assert!(x.aceita.confere(&x.aceita.padrao()).is_ok(), "{}", x.chave);
            assert!(x.aceita.confere(&json!({ "a": 1 })).is_err(), "{}", x.chave);
            assert!(x.aceita.confere(&Value::Null).is_err(), "{}", x.chave);
        }
        assert!(AJUSTES[0].aceita.confere(&json!(10_001)).is_err());
        assert!(AJUSTES[0].aceita.confere(&json!(10.5)).is_err());
    }
}
