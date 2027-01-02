//! Os campos das fichas, com a regra de cada um. A mesma tabela serve à tela e à planilha que entra: um CPF torto é
//! recusado do mesmo jeito venha de onde vier.

use nucleo::{
    Erro, Resposta,
    registros::{cnpj_certo, cpf_certo, municipio_certo, so_letras, telefone_guardado, uf_certa},
};
use serde_json::{Map, Value, json};
use time::{Date, Duration, Month, OffsetDateTime, macros::format_description};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tipo {
    Texto(usize),
    Nome,
    Cpf,
    Cnpj,
    Cnes,
    Cep,
    Uf,
    Municipio,
    Telefone,
    Email,
    /// Dia que já passou, como nascimento.
    Passado,
    Dia,
    Opcao(&'static [&'static str]),
    Sim,
}

#[derive(Clone, Copy)]
pub struct Campo {
    pub id: &'static str,
    pub nome: &'static str,
    pub tipo: Tipo,
}

pub const fn c(id: &'static str, nome: &'static str, tipo: Tipo) -> Campo {
    Campo { id, nome, tipo }
}

pub fn escreve_dia(d: Date) -> String {
    d.format(format_description!("[year]-[month]-[day]")).unwrap_or_default()
}

pub fn le_dia(t: &str) -> Option<Date> {
    Date::parse(t, format_description!("[year]-[month]-[day]")).ok()
}

/// Entre 1900 e daqui a cem anos. Quem já passou tem um dia de folga: o servidor está em outro fuso.
fn dia_cabe(d: Date, passado: bool) -> bool {
    let amanha = OffsetDateTime::now_utc().date().saturating_add(Duration::DAY);
    let teto = if passado { amanha } else { amanha.saturating_add(Duration::days(36_525)) };
    d <= teto && Date::from_calendar_date(1900, Month::January, 1).is_ok_and(|a| d >= a)
}

impl Campo {
    fn erro(&self, o_que: &str) -> Erro {
        Erro::invalido("campo_invalido", format!("{}: {o_que}", self.nome))
    }

    /// O valor pronto para o banco. Vazio vira nulo, que limpa o campo.
    ///
    /// # Errors
    /// `campo_invalido`, com o nome do campo e o que está errado.
    pub fn arruma(&self, v: &Value) -> Resposta<Value> {
        if self.tipo == Tipo::Sim {
            return if v.is_boolean() { Ok(v.clone()) } else { Err(self.erro("responda sim ou não.")) };
        }
        let t = match v {
            Value::Null => return Ok(Value::Null),
            Value::String(t) => t.split_whitespace().collect::<Vec<_>>().join(" "),
            Value::Number(n) => n.to_string(),
            _ => return Err(self.erro("não deu para entender.")),
        };
        // Letra de controle no meio do texto quebra a planilha e o papel.
        let t: String = t.chars().filter(|c| !c.is_control()).collect();
        if t.is_empty() {
            return Ok(Value::Null);
        }
        let cabe = |t: String, n: usize| {
            if t.chars().count() > n {
                Err(self.erro(&format!("use até {n} letras.")))
            } else {
                Ok(json!(t))
            }
        };
        let numeros = |n: usize| {
            let t = so_letras(&t);
            (t.len() == n && t.bytes().all(|b| b.is_ascii_digit())).then_some(t)
        };
        let certo = match self.tipo {
            Tipo::Texto(n) => return cabe(t, n),
            Tipo::Nome => {
                if t.chars().count() < 2 {
                    return Err(self.erro("escreva o nome."));
                }
                return cabe(t, 160);
            }
            Tipo::Telefone => {
                let n = t.chars().filter(char::is_ascii_digit).count();
                if !(8..=15).contains(&n) {
                    return Err(self.erro("confira os números, com o DDD."));
                }
                return cabe(telefone_guardado(t), 30);
            }
            Tipo::Email => {
                let t = t.to_lowercase();
                if t.contains(' ')
                    || !t.split_once('@').is_some_and(|(a, b)| !a.is_empty() && b.contains('.'))
                {
                    return Err(self.erro("confira o e-mail."));
                }
                return cabe(t, 160);
            }
            Tipo::Opcao(o) => o.iter().find(|o| **o == t).map(|o| (*o).to_owned()),
            Tipo::Cpf => {
                return numeros(11).filter(|c| cpf_certo(c)).map(Value::from).ok_or_else(|| {
                    Erro::invalido("cpf_invalido", "Este CPF não existe. Confira os números.")
                });
            }
            Tipo::Cnpj => {
                return Some(so_letras(&t))
                    .filter(|c| cnpj_certo(c))
                    .map(Value::from)
                    .ok_or_else(|| Erro::invalido("cnpj_invalido", "Este CNPJ não confere."));
            }
            Tipo::Cnes => numeros(7),
            Tipo::Cep => numeros(8),
            Tipo::Municipio => numeros(7).filter(|m| municipio_certo(m, None)),
            Tipo::Uf => Some(t.to_uppercase()).filter(|u| uf_certa(u)),
            Tipo::Dia | Tipo::Passado => {
                le_dia(&t).filter(|d| dia_cabe(*d, self.tipo == Tipo::Passado)).map(escreve_dia)
            }
            Tipo::Sim => None,
        };
        certo.map(Value::from).ok_or_else(|| {
            self.erro(match self.tipo {
                Tipo::Cep => "o CEP tem 8 números.",
                Tipo::Cnes => "o CNES tem 7 números.",
                Tipo::Uf => "use a sigla, como SP.",
                Tipo::Municipio => "este município não está na tabela do IBGE.",
                Tipo::Dia | Tipo::Passado => "confira a data.",
                _ => "escolha uma das opções.",
            })
        })
    }
}

/// Confere tudo o que veio. Campo que a ficha não tem é engano de quem chamou, e não passa calado.
///
/// # Errors
/// O primeiro campo que não serve.
pub fn arruma(campos: &[Campo], vindo: &Map<String, Value>) -> Resposta<Map<String, Value>> {
    let mut sai = Map::new();
    for (k, v) in vindo {
        let campo = campos
            .iter()
            .find(|c| c.id == k)
            .ok_or_else(|| Erro::invalido("pedido_invalido", "O pedido trouxe um campo que não existe."))?;
        sai.insert(k.clone(), campo.arruma(v)?);
    }
    Ok(sai)
}

/// O município é do estado que está escrito?
///
/// # Errors
/// `municipio_de_outro_estado`.
pub fn confere_lugar(linha: &Value) -> Resposta<()> {
    let (Some(m), Some(uf)) = (linha["ibge"].as_str(), linha["uf"].as_str()) else { return Ok(()) };
    if municipio_certo(m, Some(uf)) {
        return Ok(());
    }
    Err(Erro::invalido("municipio_de_outro_estado", "O município escolhido não é deste estado."))
}

/// Dos campos pedidos, os que estão vazios.
pub fn vazios(linha: &Value, campos: &[&'static str]) -> Vec<&'static str> {
    campos.iter().copied().filter(|c| linha[c].is_null()).collect()
}

/// Os nomes do que mudou de uma linha para a outra. É só isto que vai para o histórico: o valor seria dado pessoal
/// copiado para um lugar que nunca se apaga.
pub fn mudaram(antes: &Value, depois: &Value, campos: &[Campo]) -> Vec<&'static str> {
    campos.iter().map(|c| c.id).filter(|c| antes[c] != depois[c]).collect()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn cada_campo_com_a_sua_regra() {
        let certo = |t: Tipo, v: Value| c("x", "Campo", t).arruma(&v).unwrap();
        assert_eq!(certo(Tipo::Cpf, json!("529.982.247-25")), "52998224725");
        assert_eq!(certo(Tipo::Cep, json!("01310-100")), "01310100");
        assert_eq!(certo(Tipo::Uf, json!("sp")), "SP");
        assert_eq!(certo(Tipo::Texto(5), json!("  a \n b ")), "a b");
        assert_eq!(certo(Tipo::Texto(5), json!("   ")), Value::Null);
        assert_eq!(certo(Tipo::Email, json!("Ana@Lumiar.exemplo")), "ana@lumiar.exemplo");
        assert_eq!(certo(Tipo::Sim, json!(false)), false);
        for (t, v) in [
            (Tipo::Cpf, json!("529.982.247-24")),
            (Tipo::Cep, json!("0131")),
            (Tipo::Uf, json!("XX")),
            (Tipo::Municipio, json!("9999999")),
            (Tipo::Texto(5), json!("abcdef")),
            (Tipo::Email, json!("ana")),
            (Tipo::Telefone, json!("123")),
            (Tipo::Passado, json!("2999-01-01")),
            (Tipo::Dia, json!("2026-02-30")),
            (Tipo::Sim, json!("sim")),
            (Tipo::Sim, json!(null)),
            (Tipo::Opcao(&["a"]), json!("b")),
            (Tipo::Texto(5), json!([1])),
        ] {
            assert!(c("x", "Campo", t).arruma(&v).is_err(), "{v}");
        }
    }

    #[test]
    fn campo_que_nao_existe_nao_passa_calado() {
        let campos = [c("cep", "CEP", Tipo::Cep)];
        let m = |v: Value| v.as_object().cloned().unwrap();
        assert!(arruma(&campos, &m(json!({ "clinica_id": "x" }))).is_err());
        assert_eq!(arruma(&campos, &m(json!({ "cep": "" }))).unwrap()["cep"], Value::Null);
        assert!(confere_lugar(&json!({ "ibge": "3550308", "uf": "RJ" })).is_err());
        assert!(confere_lugar(&json!({ "ibge": "3550308", "uf": null })).is_ok());
    }
}
