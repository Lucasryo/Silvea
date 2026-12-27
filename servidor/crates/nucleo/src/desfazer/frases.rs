//! O que volta, em português de gente. Cada linha do banco vira no máximo uma frase.

use std::collections::{HashMap, HashSet};

use serde_json::{Map, Value};
use sqlx::types::Json;
use uuid::Uuid;

use super::{Linha, Motor, Tabela, feito};
use crate::{Resposta, banco::Tx};

/// Como escrever o valor de uma coluna.
#[derive(Debug, Clone, Copy)]
pub enum Tipo {
    Texto,
    /// Instante, na hora da clínica.
    Quando,
    Dia,
    /// Centavos.
    Reais,
    SimNao,
    /// Minutos desde a meia-noite.
    Minuto,
    /// Id de pessoa, sala, tipo: vira o nome.
    Nome,
    /// Palavra do banco que vira palavra de gente.
    Palavra(&'static [(&'static str, &'static str)]),
    /// Muda junto com outra coisa e não precisa de frase. Fica escrito para o teste saber que foi visto.
    Calado,
}

/// Nomes e horas já escritos, buscados de uma vez.
#[derive(Default)]
pub struct Nomes {
    nomes: HashMap<Uuid, String>,
    horas: HashMap<String, String>,
}

/// `123456` vira `R$ 1.234,56`.
#[must_use]
pub fn brl(centavos: i64) -> String {
    let (sinal, c) = (if centavos < 0 { "-" } else { "" }, centavos.unsigned_abs());
    let inteiro = (c / 100).to_string();
    let mut grupos = String::new();
    for (i, d) in inteiro.chars().enumerate() {
        if i > 0 && (inteiro.len() - i).is_multiple_of(3) {
            grupos.push('.');
        }
        grupos.push(d);
    }
    format!("{sinal}R$ {grupos},{:02}", c % 100)
}

fn dia(t: &str) -> String {
    match t.split('-').collect::<Vec<_>>()[..] {
        [a, m, d] => format!("{d}/{m}/{a}"),
        _ => t.to_owned(),
    }
}

impl Nomes {
    pub(super) async fn busca(tx: &mut Tx, fuso: &str, linhas: &[Linha]) -> Resposta<Self> {
        Self::busca_de(tx, fuso, linhas, true).await
    }

    /// Sem `pacientes`, o nome deles não sai: é para quem não abre a ficha.
    pub(super) async fn busca_de(
        tx: &mut Tx,
        fuso: &str,
        linhas: &[Linha],
        pacientes: bool,
    ) -> Resposta<Self> {
        let (mut ids, mut horas) = (HashSet::new(), HashSet::new());
        for v in linhas
            .iter()
            .flat_map(|l| [Some(&l.antes), Some(&l.depois), l.atual.as_ref()])
            .flatten()
            .flat_map(Map::values)
        {
            let Some(t) = v.as_str() else { continue };
            if let Ok(id) = t.parse::<Uuid>() {
                ids.insert(id);
            } else if e_hora(t) {
                horas.insert(t.to_owned());
            }
        }
        ids.extend(linhas.iter().flat_map(|l| l.chave.split('/')).filter_map(|p| p.parse::<Uuid>().ok()));
        type Achados = (Json<HashMap<Uuid, String>>, Json<HashMap<String, String>>);
        let (nomes, horas): Achados = sqlx::query_as(
            "select (select coalesce(jsonb_object_agg(id, nome), '{}') from ( \
                 select id, coalesce(nome_social, nome) as nome from pacientes where id = any($1) and $4 \
                 union all select id, curto from profissionais where id = any($1) \
                 union all select id, nome from usuarios where id = any($1) \
                 union all select id, nome from salas where id = any($1) \
                 union all select id, nome from equipamentos where id = any($1) \
                 union all select id, nome from tipos_atendimento where id = any($1) \
                 union all select id, nome from motivos where id = any($1) \
                 union all select id, nome from procedimentos where id = any($1) \
                 union all select id, nome from convenios where id = any($1) \
                 union all select id, nome from estoque_itens where id = any($1) \
                 union all select id, nome from vig_aparelhos where id = any($1) \
                 union all select id, nome from canais where id = any($1) and not direta) x), \
               (select coalesce(jsonb_object_agg(t, to_char(t::timestamptz at time zone $3, 'DD/MM \"às\" HH24:MI')), '{}') \
                 from unnest($2::text[]) t)",
        )
        .bind(ids.into_iter().collect::<Vec<_>>())
        .bind(horas.into_iter().collect::<Vec<_>>())
        .bind(fuso)
        .bind(pacientes)
        .fetch_one(&mut **tx)
        .await?;
        Ok(Self { nomes: nomes.0, horas: horas.0 })
    }

    #[must_use]
    pub fn nome(&self, v: Option<&Value>) -> Option<&str> {
        self.nomes.get(&v?.as_str()?.parse::<Uuid>().ok()?).map(String::as_str)
    }
    /// `21/12 às 10:20`.
    #[must_use]
    pub fn hora(&self, v: Option<&Value>) -> Option<&str> {
        self.horas.get(v?.as_str()?).map(String::as_str)
    }

    /// Vazio vira "nada", para a frase continuar de pé.
    #[must_use]
    pub fn escreve(&self, tipo: Tipo, v: Option<&Value>) -> String {
        let vazio = || "nada".to_owned();
        let Some(v) = v.filter(|v| !v.is_null()) else { return vazio() };
        let texto = || match v {
            Value::String(t) if t.trim().is_empty() => vazio(),
            Value::String(t) if t.chars().count() > 60 => {
                format!("\"{}...\"", t.chars().take(57).collect::<String>().trim_end())
            }
            Value::String(t) => t.clone(),
            v => v.to_string(),
        };
        match tipo {
            Tipo::Texto | Tipo::Calado => texto(),
            Tipo::Quando => self.hora(Some(v)).map_or_else(texto, str::to_owned),
            Tipo::Dia => v.as_str().map_or_else(texto, dia),
            Tipo::Reais => v.as_i64().map_or_else(texto, brl),
            Tipo::SimNao => (if v.as_bool() == Some(true) { "sim" } else { "não" }).into(),
            Tipo::Minuto => v.as_i64().map_or_else(texto, |m| format!("{:02}:{:02}", m / 60, m % 60)),
            Tipo::Nome => self.nome(Some(v)).map_or_else(|| "outro".into(), str::to_owned),
            Tipo::Palavra(lista) => {
                let t = texto();
                lista.iter().find(|(b, _)| *b == t).map_or(t, |(_, g)| (*g).to_owned())
            }
        }
    }
}

impl Linha {
    /// O valor de uma coluna como estava quando o passo aconteceu, ou como está agora se ela não mudou.
    #[must_use]
    pub fn v(&self, coluna: &str) -> Option<&Value> {
        self.depois
            .get(coluna)
            .or_else(|| self.atual.as_ref().and_then(|a| a.get(coluna)))
            .or_else(|| self.antes.get(coluna))
            .filter(|v| !v.is_null())
    }
    #[must_use]
    pub fn t(&self, coluna: &str) -> Option<&str> {
        self.v(coluna)?.as_str()
    }
    #[must_use]
    pub fn mudou(&self, coluna: &str) -> bool {
        !self.nasceu && !self.sumiu && self.antes.get(coluna) != self.depois.get(coluna)
    }
}

fn maiuscula(t: &str) -> String {
    let mut c = t.chars();
    c.next().map_or_else(String::new, |p| p.to_uppercase().chain(c).collect())
}

/// A frase que serve a qualquer tabela.
fn geral(t: &Tabela, l: &Linha, n: &Nomes) -> Option<String> {
    let quem = n
        .nome(l.v("paciente_id"))
        .map(|p| format!(" de {p}"))
        .or_else(|| l.t("nome").or(l.t("titulo")).or(l.t("descricao")).map(|x| format!(" {x}")));
    let coisa = format!("{}{}", maiuscula(t.coisa), quem.unwrap_or_default());
    if l.nasceu {
        return (!l.sumiu).then(|| format!("{coisa} deixa de valer."));
    }
    if l.sumiu {
        return Some(format!("{coisa} volta."));
    }
    let partes: Vec<String> = t
        .colunas
        .iter()
        .filter(|(c, _, tipo)| l.mudou(c) && !matches!(tipo, Tipo::Calado))
        .map(|(c, rotulo, tipo)| {
            format!(
                "{rotulo} volta de {} para {}",
                n.escreve(*tipo, l.depois.get(*c)),
                n.escreve(*tipo, l.antes.get(*c))
            )
        })
        .collect();
    let visivel =
        l.antes.keys().any(|k| !t.colunas.iter().any(|(c, _, x)| c == k && matches!(x, Tipo::Calado)));
    if partes.is_empty() {
        return visivel.then(|| format!("{coisa} volta a ser como era."));
    }
    Some(format!("{coisa}: {}.", partes.join(", ")))
}

pub(super) fn conta(motor: &Motor, linhas: &[Linha], n: &Nomes) -> Vec<String> {
    let mut frases: Vec<String> = Vec::new();
    for l in linhas {
        let Some(t) = motor.tabela(&l.tabela) else { continue };
        let f = t.frase.and_then(|f| f(l, n)).or_else(|| geral(t, l, n)).map(|f| {
            let vaga = !l.nasceu
                && !l.sumiu
                && [" era.", " eram.", " antes.", " estava."].iter().any(|x| f.ends_with(x));
            match vaga.then(|| feito::de_volta(motor, l, n)).flatten() {
                Some(como) => format!("{f} {como}."),
                None => f,
            }
        });
        if let Some(f) = f.filter(|f| !f.is_empty() && !frases.contains(f)) {
            frases.push(f);
        }
    }
    // Um fechamento mexe em centenas de linhas: a pessoa lê as primeiras e quantas são.
    if frases.len() > 12 {
        let resto = frases.len() - 10;
        frases.truncate(10);
        frases.push(format!("E mais {resto} mudanças do mesmo passo."));
    }
    frases
}

/// Hora como o banco escreve. Só o formato não basta: "Paciente: Tomou dipirona" também tem `T` na 11ª letra, e o
/// banco recusaria a conta inteira, com o texto da ficha no registro de erro dele.
fn e_hora(t: &str) -> bool {
    use time::{OffsetDateTime, format_description::well_known::Rfc3339};
    t.len() <= 40 && OffsetDateTime::parse(t, &Rfc3339).is_ok()
}

#[cfg(test)]
mod testes {
    use serde_json::json;

    use super::*;

    #[test]
    fn so_hora_de_verdade_vira_hora() {
        for t in ["2026-12-21T13:20:00+00:00", "2026-12-21T10:20:00.123456-03:00", "2026-12-21T13:20:00Z"] {
            assert!(e_hora(t), "{t}");
        }
        for t in
            ["Paciente: Tomou dipirona", "a8Fh2kLm0qTz91xYb7Rw3Pd", "2026-12-21", "2026-13-41T10:20:00Z", ""]
        {
            assert!(!e_hora(t), "{t}");
        }
    }

    #[test]
    fn dinheiro_com_ponto_e_virgula() {
        for (c, t) in [
            (0, "R$ 0,00"),
            (5, "R$ 0,05"),
            (35000, "R$ 350,00"),
            (123_456_789, "R$ 1.234.567,89"),
            (-100, "-R$ 1,00"),
        ] {
            assert_eq!(brl(c), t);
        }
    }

    fn linha(v: Value) -> Linha {
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn frase_geral_diz_de_que_para_que() {
        let t = Tabela::nova(
            "tarefas",
            "a tarefa",
            &[("prazo", "o prazo", Tipo::Dia), ("feita_por", "", Tipo::Calado)],
        );
        let n = Nomes::default();
        let l = linha(json!({ "tabela": "tarefas", "chave": "x", "nasceu": false, "sumiu": false,
            "antes": { "prazo": "2026-12-21" }, "depois": { "prazo": "2026-12-22" }, "atual": { "nome": "Ligar" } }));
        assert_eq!(
            geral(&t, &l, &n).unwrap(),
            "A tarefa Ligar: o prazo volta de 22/12/2026 para 21/12/2026."
        );
        let calada = linha(json!({ "tabela": "tarefas", "chave": "x", "nasceu": false, "sumiu": false,
            "antes": { "feita_por": null }, "depois": { "feita_por": "a" }, "atual": null }));
        assert_eq!(geral(&t, &calada, &n), None);
    }
}
