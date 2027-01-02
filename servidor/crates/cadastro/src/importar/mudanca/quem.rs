//! De quem é cada linha. O código do sistema antigo manda, depois o CPF, depois o nome; e quando dois servem, ninguém é
//! escolhido: texto clínico na ficha errada é pior do que texto que espera.

use std::collections::{BTreeSet, HashMap};

use nucleo::{Resposta, banco::Tx, registros::cpf_certo};
use time::Date;
use uuid::Uuid;

use super::{
    super::entende::{limpo, numeros},
    linha::{Liga, caminho_limpo, limpa_codigo},
};

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct Achado {
    pub chave: String,
    pub pessoa_id: Uuid,
    pub nome: String,
    pub nascimento: Option<Date>,
    pub cpf: Option<String>,
    pub telefone: Option<String>,
}

#[derive(Default)]
pub struct Pessoas {
    /// De quem veio nos arquivos desta mudança.
    dos_arquivos: HashMap<String, Vec<Achado>>,
    /// De quem já tem ficha aqui.
    da_casa: HashMap<String, Vec<Achado>>,
    /// Clínica de animal: o CPF da lista é do tutor, e dois animais dele não são o mesmo.
    pub animais: bool,
}

fn fim_do_telefone(t: &str) -> Option<String> {
    let n = numeros(t);
    (n.len() >= 8).then(|| n[n.len() - 8..].to_owned())
}

fn primeiro(nome: &str) -> String {
    limpo(nome).split(' ').next().unwrap_or("").to_owned()
}

pub fn sem_extensao(nome: &str) -> &str {
    nome.rsplit_once('.').map_or(nome, |x| x.0)
}

/// As chaves por onde esta pessoa pode ser achada.
pub fn chaves(l: &Liga) -> Vec<String> {
    [
        l.codigo.as_ref().map(|c| format!("c:{c}")),
        l.cpf.as_ref().map(|c| format!("d:{c}")),
        l.nome.as_ref().map(|n| format!("n:{}", limpo(n))),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// As da lista de pacientes, com o telefone: por ele só se pergunta, nunca se junta.
pub fn chaves_da_ficha(l: &Liga) -> Vec<String> {
    let mut c = chaves(l);
    c.extend(l.telefone.as_deref().and_then(fim_do_telefone).map(|t| format!("t:{t}")));
    c
}

/// `fotos/1042 - Ana Souza/antes.jpg`: a pasta mais perto do arquivo vale mais, e o nome do arquivo antes dela. Ano sozinho
/// numa pasta não é código de ninguém.
pub fn chaves_do_caminho(caminho: &str) -> Vec<String> {
    let limpo_ = caminho_limpo(caminho);
    let mut sai: Vec<String> = vec![];
    let mut poe = |c: String| {
        if !sai.contains(&c) {
            sai.push(c);
        }
    };
    // A lista de arquivos do sistema antigo pode ter escrito o caminho inteiro ou só o fim dele.
    let mut resto = limpo_.as_str();
    loop {
        poe(format!("a:{resto}"));
        match resto.split_once('/') {
            Some((_, r)) => resto = r,
            None => break,
        }
    }
    let mut partes: Vec<String> = caminho.replace('\\', "/").split('/').map(str::to_owned).collect();
    if let Some(u) = partes.last_mut() {
        *u = sem_extensao(u).to_owned();
    }
    for (i, p) in partes.iter().rev().enumerate().take(6) {
        let n = numeros(p);
        if n.len() == 11 && cpf_certo(&n) {
            poe(format!("d:{n}"));
        }
        let palavras: Vec<String> = limpo(p).split(' ').map(str::to_owned).collect();
        let e_ano = |t: &str| t.len() == 4 && matches!(t.parse(), Ok(1990..=2040));
        if let Some(c) = palavras.first().filter(|c| c.bytes().all(|b| b.is_ascii_digit()) && !c.is_empty()) {
            // `2020.jpg` e `IMG 0042` não dizem de quem são; `1042_exame.pdf` e a pasta `1042` dizem.
            let vale = !e_ano(c) && c.len() <= 9 && (i > 0 || palavras.len() > 1 || c.len() >= 3);
            if vale {
                poe(format!("c:{}", limpa_codigo(c)));
            }
        }
        let nome: Vec<&str> =
            palavras.iter().map(String::as_str).filter(|x| !x.bytes().any(|b| b.is_ascii_digit())).collect();
        for k in (2..=nome.len().min(8)).rev() {
            poe(format!("n:{}", nome[..k].join(" ")));
        }
    }
    sai
}

impl Pessoas {
    pub async fn busca(tx: &mut Tx, mudanca: Uuid, fonte: &str, chaves: BTreeSet<String>) -> Resposta<Self> {
        let chaves: Vec<String> = chaves.into_iter().collect();
        let arq: Vec<Achado> = sqlx::query_as(
            "select chave, pessoa_id, nome, nascimento, cpf, telefone from mudanca_pessoas where mudanca_id = $1 and chave = any($2)",
        )
        .bind(mudanca)
        .bind(&chaves)
        .fetch_all(&mut **tx)
        .await?;
        let so = |p: &str| -> Vec<String> {
            chaves.iter().filter_map(|c| c.strip_prefix(p)).map(str::to_owned).collect()
        };
        // Cada ramo vai direto no próprio índice. Ficha juntada responde pela que ficou.
        let casa: Vec<Achado> = sqlx::query_as(
            "select 'c:' || k.codigo as chave, coalesce(p.junto_de, p.id) as pessoa_id, p.nome, p.nascimento, p.cpf, p.telefone \
               from paciente_codigos k join pacientes p on p.clinica_id = k.clinica_id and p.id = k.paciente_id \
               where k.fonte = $1 and k.codigo = any($2) \
             union all select 'd:' || p.cpf, p.id, p.nome, p.nascimento, p.cpf, p.telefone from pacientes p \
               where p.cpf = any($3) and p.junto_de is null \
             union all select 'n:' || x.n, p.id, p.nome, p.nascimento, p.cpf, p.telefone \
               from unnest($4::text[]) x(n) join paciente_palavras w on w.palavra = '' and w.nome = sem_acento(x.n) collate \"C\" \
               join pacientes p on p.clinica_id = w.clinica_id and p.id = w.paciente_id",
        )
        .bind(fonte)
        .bind(so("c:"))
        .bind(so("d:"))
        .bind(so("n:"))
        .fetch_all(&mut **tx)
        .await?;
        let mut eu = Self::default();
        for a in arq {
            eu.dos_arquivos.entry(a.chave.clone()).or_default().push(a);
        }
        for a in casa {
            eu.da_casa.entry(a.chave.clone()).or_default().push(a);
        }
        Ok(eu)
    }

    /// Quem acabou de aparecer nesta leva já vale para a linha seguinte.
    pub fn poe(&mut self, a: Achado) {
        self.dos_arquivos.entry(a.chave.clone()).or_default().push(a);
    }

    /// O animal que já ficou com o CPF deste tutor. Na ficha ele entra uma vez só.
    pub fn ja_tem_o_cpf(&self, l: &Liga, id: Uuid) -> Option<&Achado> {
        let c = l.cpf.as_ref().filter(|_| self.animais)?;
        self.todos(&format!("d:{c}")).into_iter().find(|a| a.pessoa_id != id)
    }

    fn todos(&self, chave: &str) -> Vec<&Achado> {
        [&self.dos_arquivos, &self.da_casa].iter().flat_map(|m| m.get(chave).into_iter().flatten()).collect()
    }

    /// Uma por pessoa. Quem veio nos arquivos vem antes: a história é deles.
    fn de_chave(&self, chave: &str) -> Vec<&Achado> {
        for onde in [&self.dos_arquivos, &self.da_casa] {
            let mut sai: Vec<&Achado> = vec![];
            for a in onde.get(chave).into_iter().flatten() {
                if !sai.iter().any(|s| s.pessoa_id == a.pessoa_id) {
                    sai.push(a);
                }
            }
            if !sai.is_empty() {
                return sai;
            }
        }
        vec![]
    }

    /// Esta linha da lista de pacientes é de alguém que já existe? Só com prova: o CPF, o código do mesmo sistema com o
    /// mesmo nome, ou o nome com o nascimento. Telefone é da casa, e não da pessoa: pai e filho têm o mesmo.
    pub fn mesma(&self, l: &Liga) -> Option<&Achado> {
        let todos = |c: &str| self.todos(c);
        let nome = l.nome.as_deref().map(limpo).unwrap_or_default();
        if let Some(c) = &l.cpf
            && let Some(a) = todos(&format!("d:{c}")).into_iter().find(|a| {
                if self.animais {
                    limpo(&a.nome) == nome
                } else {
                    primeiro(&a.nome) == primeiro(&nome)
                        && !matches!((a.nascimento, l.nascimento), (Some(x), Some(y)) if x != y)
                }
            })
        {
            return Some(a);
        }
        let outro_cpf = |a: &Achado| matches!((&a.cpf, &l.cpf), (Some(x), Some(y)) if x != y);
        let outro_dia = |a: &Achado| matches!((a.nascimento, l.nascimento), (Some(x), Some(y)) if x != y);
        let nasceu = |a: &Achado| a.nascimento.is_some() && a.nascimento == l.nascimento;
        if let Some(c) = &l.codigo
            && let Some(a) = todos(&format!("c:{c}"))
                .into_iter()
                .find(|a| !outro_cpf(a) && (limpo(&a.nome) == nome && !outro_dia(a) || nasceu(a)))
        {
            return Some(a);
        }
        let fone = |a: &Achado| {
            self.animais && !outro_dia(a) && {
                let fim = |t: &Option<String>| t.as_deref().and_then(fim_do_telefone);
                fim(&a.telefone).is_some() && fim(&a.telefone) == fim(&l.telefone)
            }
        };
        todos(&format!("n:{nome}")).into_iter().find(|a| !outro_cpf(a) && (nasceu(a) || fone(a)))
    }

    /// Pode ser a mesma pessoa, sem prova: o mesmo nome, o mesmo CPF com outro nome, ou o mesmo celular com o mesmo primeiro
    /// nome. Dois CPF ou dois nascimentos diferentes já dizem que são duas.
    pub fn parecida(&self, l: &Liga) -> Option<(&Achado, &'static str)> {
        if self.animais {
            return None;
        }
        let nome = l.nome.as_deref().map(limpo).unwrap_or_default();
        let outra = |a: &Achado| {
            matches!((&a.cpf, &l.cpf), (Some(x), Some(y)) if x != y)
                || matches!((a.nascimento, l.nascimento), (Some(x), Some(y)) if x != y)
        };
        let acha = |chave: Option<String>, so_o_primeiro: bool| {
            self.todos(&chave?)
                .into_iter()
                .find(|a| !outra(a) && (!so_o_primeiro || primeiro(&a.nome) == primeiro(&nome)))
        };
        let fone = l.telefone.as_deref().and_then(fim_do_telefone);
        // O mesmo CPF e o mesmo primeiro nome, com outro nascimento: pode ser o filho com o CPF do pai.
        let do_cpf = l.cpf.as_ref().and_then(|c| {
            self.todos(&format!("d:{c}"))
                .into_iter()
                .find(|a| !outra(a) || primeiro(&a.nome) == primeiro(&nome))
        });
        do_cpf
            .map(|a| (a, "tem o mesmo CPF, e o nome ou o nascimento é outro"))
            .or_else(|| acha(Some(format!("n:{nome}")), false).map(|a| (a, "tem o mesmo nome")))
            .or_else(|| {
                acha(fone.map(|f| format!("t:{f}")), true)
                    .map(|a| (a, "tem o mesmo telefone e o mesmo primeiro nome"))
            })
    }

    /// Outra pessoa já está com este CPF.
    pub fn cpf_de_outra(&self, l: &Liga, id: Uuid) -> bool {
        l.cpf.as_ref().is_some_and(|c| self.todos(&format!("d:{c}")).iter().any(|a| a.pessoa_id != id))
    }

    /// De quem é a linha de outra lista.
    ///
    /// # Errors
    /// A frase que a pessoa lê, com o que falta para saber.
    pub fn de(&self, l: &Liga) -> Result<&Achado, String> {
        let nome = l.nome.as_deref().map(limpo).unwrap_or_default();
        if let Some(c) = &l.codigo {
            let mut a = self.de_chave(&format!("c:{c}"));
            if a.len() > 1 && !nome.is_empty() {
                a.retain(|x| limpo(&x.nome) == nome);
            }
            match a.as_slice() {
                [x] if nome.is_empty() || primeiro(&x.nome) == primeiro(&nome) => return Ok(x),
                [x] => {
                    return Err(format!(
                        "O código {c} é de {}, e a linha diz {}. Não entrou para não ir à ficha errada.",
                        x.nome,
                        l.nome.as_deref().unwrap_or("")
                    ));
                }
                [] => {}
                _ => return Err(format!("Há mais de uma pessoa com o código {c}.")),
            }
        }
        if let Some(c) = &l.cpf {
            let mut a = self.de_chave(&format!("d:{c}"));
            if self.animais && !nome.is_empty() {
                a.retain(|x| limpo(&x.nome) == nome);
            }
            if let Some(x) = a.first().filter(|_| !self.animais || a.len() == 1) {
                return Ok(x);
            }
        }
        if nome.is_empty() {
            return Err(match &l.codigo {
                Some(c) => format!("Não achei o paciente de código {c}."),
                None => "Não achei de quem é.".into(),
            });
        }
        let quem = l.nome.as_deref().unwrap_or("");
        let mut a = self.de_chave(&format!("n:{nome}"));
        if l.cpf.is_some() {
            a.retain(|x| x.cpf.is_none() || x.cpf == l.cpf);
        }
        // Mesmo nome com outro nascimento é outra pessoa: o que é de uma não vai para a outra.
        a.retain(|x| l.nascimento.is_none() || x.nascimento.is_none() || x.nascimento == l.nascimento);
        if a.len() > 1 {
            let fone = l.telefone.as_deref().and_then(fim_do_telefone);
            let certo = |x: &&Achado| {
                (l.nascimento.is_some() && x.nascimento == l.nascimento)
                    || (fone.is_some() && x.telefone.as_deref().and_then(fim_do_telefone) == fone)
            };
            if a.iter().filter(|x| certo(x)).count() == 1 {
                a.retain(certo);
            }
        }
        match a.as_slice() {
            [x] => Ok(x),
            [] => Err(format!("Não achei {quem} entre os pacientes.")),
            l => Err(format!(
                "Há {} pessoas chamadas {quem}. Falta o código ou o CPF para saber de quem é.",
                l.len()
            )),
        }
    }

    /// De quem é a foto ou o PDF. Devolve também se foi só pelo código, que merece um olhar.
    ///
    /// # Errors
    /// A frase que a pessoa lê.
    pub fn do_arquivo(&self, chaves: &[String]) -> Result<(&Achado, bool), String> {
        for c in chaves {
            let a = self.de_chave(c);
            match a.as_slice() {
                [] => {}
                [x] => return Ok((x, c.starts_with("c:"))),
                _ if c.starts_with("n:") => {
                    return Err(format!(
                        "Há {} pessoas chamadas {}. Ponha na pasta com o código ou o CPF.",
                        a.len(),
                        a[0].nome
                    ));
                }
                _ => {}
            }
        }
        Err("Não sei de quem é: o nome do arquivo e o da pasta não dizem.".into())
    }
}

#[cfg(test)]
mod testes {
    use time::macros::date;

    use super::*;

    fn p(id: u128, nome: &str, codigo: &str, cpf: Option<&str>, nasc: Option<Date>) -> Vec<Achado> {
        let l = Liga {
            codigo: (!codigo.is_empty()).then(|| codigo.into()),
            cpf: cpf.map(Into::into),
            nome: Some(nome.into()),
            nascimento: nasc,
            telefone: None,
        };
        chaves(&l)
            .into_iter()
            .map(|chave| Achado {
                chave,
                pessoa_id: Uuid::from_u128(id),
                nome: nome.into(),
                nascimento: nasc,
                cpf: l.cpf.clone(),
                telefone: None,
            })
            .collect()
    }
    fn casa() -> Pessoas {
        let mut e = Pessoas::default();
        for a in [
            p(1, "Ana Souza", "42", Some("52998224725"), Some(date!(1980 - 02 - 01))),
            p(2, "Bia Lima", "43", None, None),
            p(3, "José Dias", "44", None, Some(date!(1970 - 01 - 01))),
            p(4, "José Dias", "45", None, Some(date!(1999 - 01 - 01))),
        ]
        .concat()
        {
            e.poe(a);
        }
        e
    }
    fn liga(codigo: &str, nome: &str) -> Liga {
        Liga {
            codigo: (!codigo.is_empty()).then(|| codigo.into()),
            nome: (!nome.is_empty()).then(|| nome.into()),
            ..Liga::default()
        }
    }

    #[test]
    fn na_duvida_ninguem_e_escolhido() {
        let e = casa();
        let id = |l: Liga| e.de(&l).map(|a| a.pessoa_id.as_u128());
        assert_eq!(id(liga("42", "")), Ok(1));
        assert_eq!(id(liga("42", "ANA S.")), Ok(1));
        assert!(id(liga("42", "Bia Lima")).unwrap_err().contains("O código 42 é de Ana Souza"));
        assert_eq!(id(liga("", "bia  lima")), Ok(2));
        assert!(id(liga("", "José Dias")).unwrap_err().contains("2 pessoas"));
        assert_eq!(id(Liga { nascimento: Some(date!(1999 - 01 - 01)), ..liga("", "Jose Dias") }), Ok(4));
        assert_eq!(id(liga("99", "")).unwrap_err(), "Não achei o paciente de código 99.");
        assert_eq!(id(liga("99", "Bia Lima")), Ok(2), "código de outra coisa não atrapalha o nome");
        assert_eq!(id(Liga { cpf: Some("52998224725".into()), ..Liga::default() }), Ok(1));
    }

    #[test]
    fn a_mesma_pessoa_so_com_prova() {
        let e = casa();
        let m = |l: Liga| e.mesma(&l).map(|a| a.pessoa_id.as_u128());
        assert_eq!(m(liga("42", "Ana Souza")), Some(1));
        assert_eq!(m(liga("42", "Outra Pessoa")), None);
        assert_eq!(m(Liga { nascimento: Some(date!(1970 - 01 - 01)), ..liga("", "Jose Dias") }), Some(3));
        assert_eq!(
            m(Liga {
                cpf: Some("11144477735".into()),
                nascimento: Some(date!(1980 - 02 - 01)),
                ..liga("", "Ana Souza")
            }),
            None
        );
        assert_eq!(m(liga("", "Ana Souza")), None, "só o nome não basta quando há mais o que comparar");
    }

    /// Na clínica de animal, Thor e Luna têm o mesmo tutor: o CPF é dele, e cada um tem a sua história.
    #[test]
    fn dois_animais_do_mesmo_tutor_sao_dois() {
        let mut e = Pessoas { animais: true, ..Pessoas::default() };
        let cpf = Some("52998224725");
        for a in [p(1, "Thor", "7", cpf, None), p(2, "Luna", "8", cpf, None)].concat() {
            e.poe(a);
        }
        let l = |c: &str, n: &str| Liga { cpf: cpf.map(Into::into), ..liga(c, n) };
        assert_eq!(e.mesma(&l("", "Luna")).map(|a| a.pessoa_id.as_u128()), Some(2));
        assert_eq!(e.mesma(&l("9", "Mel")), None);
        assert_eq!(e.de(&l("", "Luna")).map(|a| a.pessoa_id.as_u128()), Ok(2));
        assert!(e.de(&l("", "")).is_err(), "só o CPF não diz qual dos dois");
        assert_eq!(
            e.ja_tem_o_cpf(&l("8", "Luna"), Uuid::from_u128(2)).map(|a| a.nome.as_str()),
            Some("Thor")
        );
    }

    #[test]
    fn o_arquivo_acha_o_dono() {
        let mut e = casa();
        e.poe(Achado { chave: "a:exames/0091.pdf".into(), ..p(2, "Bia Lima", "", None, None)[0].clone() });
        let d = |c: &str| e.do_arquivo(&chaves_do_caminho(c)).map(|a| a.0.pessoa_id.as_u128());
        assert_eq!(d("Fotos/1042 - Ana Souza/antes.jpg"), Ok(1));
        assert_eq!(d("Fotos/43/2020.jpg"), Ok(2));
        assert_eq!(d("backup/Exames/0091.PDF"), Ok(2));
        assert_eq!(d("Ana Souza raio x.pdf"), Ok(1));
        assert_eq!(d("529.982.247-25.pdf"), Ok(1));
        assert!(d("Fotos/José Dias/a.jpg").unwrap_err().contains("2 pessoas"));
        assert!(d("Fotos/2020/IMG 0042.jpg").is_err());
        assert!(d("44.jpg").is_err());
    }
}
