//! O arquivo que o Carnê-Leão importa para emitir vários recibos do Receita Saúde de uma vez: até mil linhas, um ano e um
//! profissional em cada um. Não tem cabeçalho, e separa os dezesseis campos por ponto e vírgula. O formato é o da pergunta 24
//! do manual do Receita Saúde, versão 2.1, outubro de 2025:
//! <https://www.gov.br/receitafederal/pt-br/centrais-de-conteudo/publicacoes/manuais/orientacao-tributaria/receita-saude-2.1.pdf>
//!
//! O manual não diz a codificação: o texto sai sem acento, e é o mesmo em qualquer uma. Só vai o que nunca foi lançado. O que
//! mudou depois se cancela antes na Receita, um por um.

use std::collections::HashMap;

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta, areas, banco::Tx, erro::Busca, registros::cpf_certo, sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use time::{Date, Month};
use uuid::Uuid;

use crate::{
    receita_saude::{Lido, desde, falta_de, hoje, usa},
    tipos::Dia,
};

/// Quantos recibos cabem num arquivo.
const CABEM: usize = 1000;
/// A receita de quem trabalha por conta própria, com recibo no Receita Saúde.
const RENDIMENTO: &str = "R01.001.001";

/// A profissão no Carnê-Leão, e o que a linha diz. Nada do que a pessoa tratou vai junto.
fn ocupacao(area: &str) -> Option<(&'static str, &'static str)> {
    Some(match area {
        "medica" => ("225", "Atendimento medico"),
        "odonto" => ("226", "Atendimento odontologico"),
        "fono" => ("230", "Sessao de fonoaudiologia"),
        "fisioterapia" => ("231", "Sessao de fisioterapia"),
        "terapia_ocupacional" => ("232", "Sessao de terapia ocupacional"),
        "psicologia" => ("255", "Sessao de psicologia"),
        _ => return None,
    })
}

struct DeQuem<'a> {
    cpf: &'a str,
    ocupacao: (&'static str, &'static str),
}

fn linha(x: &Lido, d: &DeQuem<'_>) -> Result<String, &'static str> {
    let pagador = x.pagador_cpf.as_deref().ok_or("cpf_de_quem_pagou")?;
    let paciente = if x.outro_paga { x.paciente_cpf.as_deref().ok_or("cpf_do_paciente")? } else { pagador };
    if !cpf_certo(pagador) || !cpf_certo(paciente) {
        return Err("cpf_errado");
    }
    let (ano, mes, dia) = x.dia.0.to_calendar_date();
    Ok([
        &format!("{dia:02}/{:02}/{ano:04}", u8::from(mes)),
        RENDIMENTO,
        d.ocupacao.0,
        &format!("{},{:02}", x.valor / 100, x.valor % 100),
        "",
        d.ocupacao.1,
        "PF",
        pagador,
        paciente,
        "",
        "",
        "",
        "",
        "S",
        d.cpf,
        "",
    ]
    .join(";"))
}

#[derive(Deserialize)]
pub struct Qual {
    ano: i32,
    profissional_id: Uuid,
}

#[derive(Serialize)]
struct Fora {
    porque: &'static str,
    quantos: usize,
}

/// A profissão de quem atende, quando é das que a Receita aceita. Quem é da enfermagem atende na casa médica e não entra.
pub(crate) fn profissao(
    area: Option<&str>,
    conselho: Option<&str>,
    casa: &[String],
) -> Option<(&'static str, &'static str)> {
    let da_enfermagem = conselho.is_some_and(|c| c.trim_start().to_ascii_uppercase().starts_with("COREN"));
    if da_enfermagem { None } else { ocupacao(areas::da_pessoa(area, conselho, casa).id) }
}

/// O CPF e a profissão de quem atende. O CPF é o mesmo que sai no recibo.
async fn de_quem(tx: &mut Tx, p: Uuid) -> Resposta<(Option<String>, Option<(&'static str, &'static str)>)> {
    let (cpf, area, conselho): (Option<String>, Option<String>, Option<String>) = sqlx::query_as(
        "select cpf_de_quem_atende(p.id), p.area, p.conselho from profissionais p where p.id = $1",
    )
    .bind(p)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    let casa = areas::da_casa(tx).await?;
    Ok((cpf, profissao(area.as_deref(), conselho.as_deref(), &casa)))
}

/// `GET /receita-saude/arquivo?ano=2026&profissional_id=`: o arquivo do que falta lançar, e por que o resto ficou fora.
pub async fn arquivo(State(app): State<App>, Quem(s): Quem, Busca(q): Busca<Qual>) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerFinanceiro)?;
    let mut tx = app.tx(&s).await?;
    let hoje = hoje(&mut tx, &s).await?;
    let dia = |m, d| Date::from_calendar_date(q.ano, m, d).map(Dia);
    let (Ok(de), Ok(ate)) = (dia(Month::January, 1), dia(Month::December, 31)) else {
        return Err(Erro::invalido("ano_invalido", "Confira o ano."));
    };
    if de.0 < desde(hoje.0) || de > hoje {
        return Err(Erro::invalido("ano_invalido", "A Receita já não aceita pagamento deste ano."));
    }
    let (cpf, ocupacao) = de_quem(&mut tx, q.profissional_id).await?;
    if !usa(&mut tx, de, ate).await? {
        return Err(Erro::conflito(
            "sem_receita_saude",
            "O Receita Saúde é do que entrou no CPF, e neste ano tudo entrou no CNPJ.",
        ));
    }
    let v = falta_de(&mut tx, de, ate.min(hoje), hoje, q.profissional_id).await?;
    tx.commit().await?;
    let ocupacao = ocupacao.ok_or_else(|| {
        Erro::conflito("sem_receita_saude", "O Receita Saúde não atende a profissão desta pessoa.")
    })?;
    let cpf = cpf.filter(|c| cpf_certo(c)).ok_or_else(|| {
        Erro::conflito(
            "falta_cpf",
            "Falta o CPF de quem atende. Ponha na ficha dele, em Equipe, e peça o arquivo de novo.",
        )
    })?;
    let d = DeQuem { cpf: &cpf, ocupacao };
    let (mut linhas, mut itens, mut soma, mut restam) = (vec![], vec![], 0, 0);
    let mut fora: HashMap<&'static str, usize> = HashMap::new();
    for x in &v {
        // De ninguém ainda: não vai no arquivo de um nem de outro até alguém dizer quem atendeu.
        if x.profissional_id.is_none() {
            *fora.entry("quem_atendeu").or_default() += 1;
            continue;
        }
        if x.situacao() == "mudou" {
            *fora.entry("mudou").or_default() += 1;
            continue;
        }
        match linha(x, &d) {
            Err(porque) => *fora.entry(porque).or_default() += 1,
            Ok(_) if linhas.len() == CABEM => restam += 1,
            Ok(l) => {
                linhas.push(l);
                soma += x.valor;
                itens.push(json!({ "lancamento_id": x.lancamento_id, "profissional_id": x.profissional_id,
                    "dia": x.dia, "valor": x.valor }));
            }
        }
    }
    let mut fora: Vec<Fora> = fora.into_iter().map(|(porque, quantos)| Fora { porque, quantos }).collect();
    fora.sort_by_key(|f| f.porque);
    let texto: String = linhas.iter().map(|l| format!("{l}\r\n")).collect();
    Ok(Json(json!({
        "nome": format!("receita-saude-{}.csv", q.ano), "texto": texto, "quantos": linhas.len(), "soma": soma, "itens": itens,
        "restam": restam, "fora": fora,
    })))
}

#[cfg(test)]
mod testes {
    use time::macros::date;

    use super::*;

    fn pago(valor: i64) -> Lido {
        Lido {
            lancamento_id: Uuid::nil(),
            profissional_id: Some(Uuid::nil()),
            profissional: None,
            dia: Dia(date!(2025 - 07 - 31)),
            paciente_id: Uuid::nil(),
            valor,
            o_que: "Sessão; com acento".into(),
            pagador: "Nair".into(),
            pagador_cpf: Some("11144477735".into()),
            paciente: "Nair".into(),
            paciente_cpf: Some("11144477735".into()),
            outro_paga: false,
            marca_id: None,
            lancado: None,
            lancado_em: None,
        }
    }

    /// A linha de exemplo do manual, com CPF que existe e sem o registro, que é opcional.
    #[test]
    fn a_linha_e_a_do_manual() {
        let d = DeQuem { cpf: "52998224725", ocupacao: ocupacao("fisioterapia").unwrap() };
        let l = linha(&pago(25_000), &d).unwrap();
        assert_eq!(
            l,
            "31/07/2025;R01.001.001;231;250,00;;Sessao de fisioterapia;PF;11144477735;11144477735;;;;;S;52998224725;"
        );
        assert_eq!(l.split(';').count(), 16);
        assert!(linha(&pago(1_234_567), &d).unwrap().contains(";12345,67;"));
        assert!(linha(&pago(5), &d).unwrap().contains(";0,05;"));
    }

    #[test]
    fn sem_os_dois_cpf_nao_ha_linha() {
        let d = DeQuem { cpf: "52998224725", ocupacao: ocupacao("medica").unwrap() };
        let sem = |f: fn(&mut Lido)| {
            let mut x = pago(100);
            f(&mut x);
            linha(&x, &d).unwrap_err()
        };
        assert_eq!(sem(|x| x.pagador_cpf = None), "cpf_de_quem_pagou");
        assert_eq!(sem(|x| x.pagador_cpf = Some("11144477734".into())), "cpf_errado");
        assert_eq!(
            sem(|x| {
                x.outro_paga = true;
                x.paciente_cpf = None;
            }),
            "cpf_do_paciente"
        );
    }

    #[test]
    fn so_as_seis_profissoes_da_receita() {
        let tem: Vec<&str> = areas::AREAS.iter().map(|a| a.id).filter(|a| ocupacao(a).is_some()).collect();
        assert_eq!(tem.len(), 6);
        assert!(
            areas::AREAS.iter().filter_map(|a| ocupacao(a.id)).all(|o| o.1.is_ascii() && !o.1.contains(';'))
        );
    }
}
