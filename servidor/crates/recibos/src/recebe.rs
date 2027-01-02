//! Quem recebeu cada pagamento: o CNPJ do dia em que o dinheiro entrou ou, no CPF, quem atendeu. A regra é uma só, a de
//! `quem_recebeu` no banco, e vale para recibo, segunda via, recibo anual, estorno e Receita Saúde. O CPF sai só nos papéis
//! do dinheiro que entrou ou voltou, e é aqui o único lugar que o lê para imprimir.

use nucleo::{Erro, Resposta, banco::Tx};
use papel::Recebedor;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

/// Como fica escrito no recibo: o papel de ontem não muda se a clínica mudar hoje.
#[derive(Clone, Serialize, Deserialize)]
pub struct Recebeu {
    pub nome: String,
    pub cpf: String,
    pub registro: Option<String>,
    /// Quanto foi dele, quando mais de uma pessoa recebeu.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valor: Option<i64>,
}

impl From<Recebeu> for Recebedor {
    fn from(r: Recebeu) -> Self {
        Self { nome: r.nome, cpf: Some(r.cpf), registro: r.registro, valor: r.valor }
    }
}

/// A parte de um pagamento que coube a alguém.
#[derive(Clone, FromRow)]
pub struct Parte {
    pub lancamento_id: Uuid,
    /// Entrou na empresa. Sem ele, entrou no CPF da pessoa.
    pub cnpj: Option<String>,
    pub profissional_id: Option<Uuid>,
    pub nome: Option<String>,
    cpf: Option<String>,
    registro: Option<String>,
    pub valor: i64,
}

/// O que a tela mostra, sem o CPF: ele só sai no papel.
#[derive(Serialize, Clone, PartialEq, Eq)]
pub struct Quem {
    pub cnpj: Option<String>,
    pub profissional_id: Option<Uuid>,
    pub nome: Option<String>,
    pub falta_cpf: bool,
}

impl Parte {
    pub fn quem(&self) -> Quem {
        Quem {
            cnpj: self.cnpj.clone(),
            profissional_id: self.profissional_id,
            nome: self.nome.clone(),
            falta_cpf: self.cnpj.is_none() && self.cpf.is_none(),
        }
    }
    /// Quem assina esta parte. Da empresa, nada: o papel já leva o nome dela.
    fn assina(&self) -> Resposta<Option<Recebeu>> {
        if self.cnpj.is_some() {
            return Ok(None);
        }
        let Some(nome) = self.nome.clone() else {
            return Err(Erro::conflito(
                "falta_quem_atendeu",
                "Sem CNPJ, quem recebe é quem atendeu, e este pagamento não diz quem foi. Diga antes de fazer o papel.",
            ));
        };
        let Some(cpf) = self.cpf.clone() else {
            return Err(Erro::conflito(
                "falta_cpf_de_quem_atendeu",
                format!(
                    "Sem CNPJ, quem recebe é quem atendeu: falta o CPF de {nome}. Ponha na ficha dele, em Equipe. Se a \
                     clínica tem empresa, ponha o CNPJ em Dados da clínica."
                ),
            ));
        };
        Ok(Some(Recebeu { nome, cpf, registro: self.registro.clone(), valor: None }))
    }
}

/// Quem recebeu cada um destes valores. De dois que atenderam, uma parte para cada.
pub async fn de(tx: &mut Tx, pagos: &[(Uuid, i64)]) -> Resposta<Vec<Parte>> {
    let (ids, valores): (Vec<Uuid>, Vec<i64>) = pagos.iter().copied().unzip();
    Ok(sqlx::query_as("select * from quem_recebeu($1, $2) order by lancamento_id, nome, profissional_id")
        .bind(ids)
        .bind(valores)
        .fetch_all(&mut **tx)
        .await?)
}

/// O CNPJ de quem nunca recebeu de outro jeito. Nada quando já houve mais de um documento, ou CPF.
pub async fn so_um_cnpj(tx: &mut Tx) -> Resposta<Option<String>> {
    Ok(sqlx::query_scalar("select case when count(*) = 1 then min(cnpj) end from recebia()")
        .fetch_one(&mut **tx)
        .await?)
}

/// Um papel é de um documento só: o que entrou no CNPJ e o que entrou no CPF se declaram separados.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Documento {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cnpj: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recebedores: Vec<Recebeu>,
}

impl Documento {
    /// Recusa o que mistura, e o que ainda não sabe de quem é.
    pub fn de(partes: &[Parte]) -> Resposta<Self> {
        let mut d = Self { cnpj: partes.first().and_then(|p| p.cnpj.clone()), recebedores: vec![] };
        if partes.iter().any(|p| p.cnpj != d.cnpj) {
            return Err(Erro::invalido(
                "recebedores_diferentes",
                "Uma parte entrou no CPF e outra no CNPJ, ou em dois CNPJ. Faça um recibo para cada.",
            ));
        }
        for p in partes {
            let Some(r) = p.assina()? else { continue };
            match d.recebedores.iter_mut().find(|x| x.cpf == r.cpf && x.nome == r.nome) {
                Some(x) => x.valor = x.valor.map(|v| v + p.valor),
                None => d.recebedores.push(Recebeu { valor: Some(p.valor), ..r }),
            }
        }
        if let [um] = d.recebedores.as_mut_slice() {
            um.valor = None;
        }
        Ok(d)
    }

    /// Quem é, para a tela.
    pub fn diz(&self) -> String {
        match &self.cnpj {
            Some(c) => format!("CNPJ {c}"),
            None => self.recebedores.iter().map(|r| r.nome.clone()).collect::<Vec<_>>().join(" e "),
        }
    }

    /// O mesmo de `de`, para comparar com o que já saiu: aceita quem ainda não tem CPF na ficha, com ele vazio. Nada
    /// quando mistura documentos.
    pub fn sem_exigir(partes: &[Parte]) -> Option<Self> {
        let cnpj = partes.first()?.cnpj.clone();
        if partes.iter().any(|p| p.cnpj != cnpj) {
            return None;
        }
        let mut recebedores: Vec<Recebeu> = vec![];
        for p in partes.iter().filter(|p| p.cnpj.is_none()) {
            let (nome, cpf) = (p.nome.clone()?, p.cpf.clone().unwrap_or_default());
            if !recebedores.iter().any(|r| r.nome == nome && r.cpf == cpf) {
                recebedores.push(Recebeu { nome, cpf, registro: None, valor: None });
            }
        }
        Some(Self { cnpj, recebedores })
    }

    /// O papel que saiu diz outro documento? Quem está sem CPF na ficha se compara pelo nome.
    pub fn outro(&self, escrito: &Self) -> bool {
        let mesmo =
            |a: &Recebeu, b: &Recebeu| if a.cpf.is_empty() { a.nome == b.nome } else { a.cpf == b.cpf };
        self.cnpj != escrito.cnpj
            || self.recebedores.len() != escrito.recebedores.len()
            || self.recebedores.iter().any(|a| !escrito.recebedores.iter().any(|b| mesmo(a, b)))
    }
}
