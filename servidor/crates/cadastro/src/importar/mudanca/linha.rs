//! Uma linha do sistema antigo entendida: de quem é, o que vira campo e o que vai para a anotação. Nada some calado: o
//! que não coube em campo nenhum sai em `sobra`, com o nome da coluna.

use serde_json::{Map, Value, json};
use sha2::{Digest as _, Sha256};
use time::{Date, PrimitiveDateTime, Time};
use uuid::Uuid;

use super::{
    super::{
        aberto::{
            Assunto, Volta, aberto, assunto_do_campo, do_cadastro, fecha, mais_de_um, parece_gente,
            so_o_fone, so_o_nome, tem_a_forma,
        },
        cabecalho::partes,
        entende::{
            Achada, CADASTRO, Coluna, FORA, SAUDE, ajeita, campo_do_nome, com_zeros, dia_e_hora, duracao,
            entende, hora, limpo, mapa, numeros, reais,
        },
        saude::{
            coluna_que_faz_mal, de_parente, de_que_e_a_coluna, e_a_coluna_de_alergia, e_de_uma_alergia_so,
            nega, so_sim, substancia, talvez_alergia,
        },
    },
    formas::legivel,
    tipos::campos,
};
use crate::campos::{Tipo, escreve_dia};

/// Por onde se acha a pessoa.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Liga {
    pub codigo: Option<String>,
    pub cpf: Option<String>,
    pub nome: Option<String>,
    pub nascimento: Option<Date>,
    pub telefone: Option<String>,
}
impl Liga {
    pub fn vazia(&self) -> bool {
        self.codigo.is_none() && self.cpf.is_none() && self.nome.is_none()
    }
}

#[derive(Debug, Default)]
pub struct Lida {
    pub liga: Liga,
    pub dados: Map<String, Value>,
    pub avisos: Vec<String>,
    pub erro: Option<String>,
    pub valor: Option<i64>,
    /// O registro trazido desta linha, quando ela vira um.
    pub escrito: Option<Escrito>,
    /// O que não coube: vira anotação do paciente.
    pub sobra: Vec<(String, String)>,
}

/// Um registro como estava no sistema antigo.
#[derive(Debug, Clone, PartialEq)]
pub struct Escrito {
    pub tipo: &'static str,
    /// Só para a ordem.
    pub quando: Option<PrimitiveDateTime>,
    pub quando_texto: Option<String>,
    pub autor: Option<String>,
    pub titulo: Option<String>,
    pub texto: String,
}

impl Escrito {
    /// O mesmo registro no arquivo de amanhã tem a mesma marca. O banco refaz esta conta na prova, em `prova.rs`.
    pub fn marca(&self) -> Uuid {
        marca(&[
            self.tipo,
            self.quando_texto.as_deref().unwrap_or(""),
            self.autor.as_deref().unwrap_or(""),
            self.titulo.as_deref().unwrap_or(""),
            &self.texto,
        ])
    }
}

pub fn marca(partes: &[&str]) -> Uuid {
    let mut h = Sha256::new();
    for (i, p) in partes.iter().enumerate() {
        if i > 0 {
            h.update([0x1f]);
        }
        h.update(p.as_bytes());
    }
    let mut b = [0u8; 16];
    b.copy_from_slice(&h.finalize()[..16]);
    Uuid::from_bytes(b)
}

/// Uma lista pronta para ser lida linha a linha.
pub struct Lista {
    pub tipo: String,
    pub colunas: Vec<Achada>,
    mapa: Vec<Option<&'static Coluna>>,
    /// Lista de despesas: sem dizer o contrário, o dinheiro saiu.
    saida: bool,
    nome: String,
    /// Os convênios que a clínica já tem, sem acento: provam o nome que nenhuma lista conhece.
    convenios: Vec<String>,
    /// Casa só de animal: o nome é o dele, e nome de bicho é qualquer palavra.
    animais: bool,
}

const FECHADO: &str = "Fica na ficha, só para quem vê prontuário.";

/// O que um sistema antigo escreve quando não tem nada para escrever.
pub fn vazio(v: &str) -> bool {
    matches!(
        v.trim(),
        "" | "-"
            | "--"
            | "NULL"
            | "null"
            | "N/A"
            | "n/a"
            | "undefined"
            | "None"
            | "0000-00-00"
            | "00/00/0000"
    )
}

fn corta(t: &str, n: usize) -> String {
    if t.chars().count() <= n {
        t.to_owned()
    } else {
        format!("{}...", t.chars().take(n.saturating_sub(3)).collect::<String>())
    }
}

impl Lista {
    pub fn nova(tipo: &str, colunas: Vec<Achada>, arquivo: &str) -> Self {
        let mapa = mapa(&campos(tipo), &colunas);
        let limpo_ = limpo(arquivo);
        let nome = arquivo.rsplit('/').next().unwrap_or(arquivo).rsplit_once('.').map_or(arquivo, |x| x.0);
        let nome: String = nome.replace(['_', '-'], " ").split_whitespace().collect::<Vec<_>>().join(" ");
        Self {
            tipo: tipo.to_owned(),
            saida: ["despesa", "a pagar", "contas pagar", "saida"].iter().any(|p| limpo_.contains(p)),
            nome: corta(&nome, 120),
            colunas,
            mapa,
            convenios: vec![],
            animais: false,
        }
    }

    pub fn com_convenios(mut self, c: Vec<String>) -> Self {
        self.convenios = c;
        self
    }

    pub fn de_animais(mut self, sim: bool) -> Self {
        self.animais = sim;
        self
    }

    fn pega<'a>(&self, campo: &str, celulas: &'a [String]) -> Option<&'a str> {
        let i = self.mapa.iter().position(|c| c.is_some_and(|c| c.campo.id == campo))?;
        celulas.get(i).map(|v| v.trim()).filter(|v| !vazio(v))
    }

    /// Cada coluna deste campo com algo escrito: o nome dela e o que está nela.
    fn cada_uma(&self, campo: &str, celulas: &[String]) -> Vec<(String, String)> {
        (0..celulas.len().min(self.mapa.len()))
            .filter(|i| self.mapa[*i].is_some_and(|c| c.campo.id == campo) && !vazio(&celulas[*i]))
            .map(|i| (self.nome_da(i), legivel(&celulas[i])))
            .filter(|x| !x.1.is_empty())
            .collect()
    }

    /// O que a linha de um horário diz da pessoa. A ficha dela já pode ter, e isso só se sabe quando o horário entra.
    pub fn a_conferir(&self, celulas: &[String]) -> Vec<(String, String, String)> {
        ["telefone", "cpf", "paciente", "codigo"]
            .into_iter()
            .flat_map(|id| self.cada_uma(id, celulas).into_iter().map(move |(c, v)| (id.to_owned(), c, v)))
            .collect()
    }

    fn nome_da(&self, i: usize) -> String {
        self.colunas.get(i).map_or_else(|| format!("Coluna {}", i + 1), |c| c.nome.clone())
    }

    /// Colunas sem campo, com o que está escrito nelas.
    fn soltas(&self, celulas: &[String]) -> Vec<(String, String)> {
        self.soltas_com_indice(celulas).into_iter().map(|(i, v)| (self.nome_da(i), v)).collect()
    }

    fn soltas_com_indice(&self, celulas: &[String]) -> Vec<(usize, String)> {
        celulas
            .iter()
            .enumerate()
            .filter(|(i, v)| !vazio(v) && self.mapa.get(*i).is_none_or(Option::is_none))
            .filter(|(i, _)| self.colunas.get(*i).is_none_or(|c| c.campo.as_deref() != Some(FORA)))
            .map(|(i, v)| (i, legivel(v)))
            .filter(|x| !x.1.is_empty())
            .collect()
    }

    fn liga(&self, celulas: &[String]) -> Liga {
        let p = |c| self.pega(c, celulas);
        let e_ficha = self.tipo == "pacientes";
        let nome = p(if e_ficha { "nome" } else { "paciente" }).map(|n| corta(&so_o_nome(n).0, 160));
        Liga {
            // `42,0` e `000042` são o 42 que a planilha mexeu.
            codigo: p("codigo").map(limpa_codigo).filter(|c| !c.is_empty()),
            cpf: p("cpf").map(|v| com_zeros(v, 11, 2)).filter(|c| nucleo::registros::cpf_certo(c)),
            nome,
            nascimento: p("nascimento").and_then(dia_e_hora).map(|x| x.0),
            telefone: p("telefone").map(numeros).filter(|t| t.len() >= 8),
        }
    }

    /// O que estava escrito ao lado do nome, quando havia algo.
    fn ao_lado_do_nome(&self, campo: &str, celulas: &[String]) -> Option<(String, String)> {
        let i = self.mapa.iter().position(|c| c.is_some_and(|c| c.campo.id == campo))?;
        let v = self.pega(campo, celulas).filter(|v| so_o_nome(v).1)?;
        Some((self.nome_da(i), v.to_owned()))
    }

    pub fn le(&self, celulas: &[String], agora: PrimitiveDateTime) -> Lida {
        let mut l = Lida { liga: self.liga(celulas), ..Lida::default() };
        match self.tipo.as_str() {
            "pacientes" if self.nao_e_uma_pessoa(celulas).is_some() => {
                l.erro = self.nao_e_uma_pessoa(celulas)
            }
            "pacientes" | "complemento" => self.ficha(celulas, &mut l),
            "procedimentos" => {
                let x = entende("procedimentos", &self.mapa, celulas);
                (l.dados, l.erro, l.avisos) = (x.dados, x.erro, x.avisos);
                l.valor = l.dados.get("preco").and_then(Value::as_i64);
            }
            "agenda" => self.horario(celulas, agora, &mut l),
            "financeiro" => self.dinheiro(celulas, &mut l),
            "alergias" => self.alergia(celulas, &mut l),
            "indice" => match self.pega("arquivo", celulas) {
                Some(a) => {
                    l.dados.insert("arquivo".into(), json!(caminho_limpo(a)));
                }
                None => l.erro = Some("Falta o nome do arquivo.".into()),
            },
            "remedios" => {
                let (nome, dose) = (self.pega("remedio", celulas), self.pega("dose", celulas));
                match nome {
                    Some(n) => {
                        let n = legivel(n);
                        let mut linhas = vec![n.clone()];
                        linhas.extend(dose.map(legivel));
                        self.escreve("remedio", Some(corta(&n, 200)), linhas, celulas, &mut l);
                    }
                    None => l.erro = Some("Falta o nome do remédio.".into()),
                }
            }
            "evolucoes" => {
                let mut linhas: Vec<String> =
                    self.pega("texto", celulas).map(legivel).filter(|t| !t.is_empty()).into_iter().collect();
                if let Some(a) = self.pega("arquivo", celulas) {
                    l.dados.insert("arquivo".into(), json!(caminho_limpo(a)));
                    linhas.push(format!("Arquivo: {a}"));
                }
                self.escreve("evolucao", None, linhas, celulas, &mut l);
            }
            "anotacoes" => self.escreve("anotacao", Some(self.nome.clone()), vec![], celulas, &mut l),
            _ => l.erro = Some("Lista não reconhecida.".into()),
        }
        if l.erro.is_none() && l.liga.vazia() && !matches!(self.tipo.as_str(), "procedimentos" | "financeiro")
        {
            l.erro = Some("Não diz de quem é: falta o nome, o CPF ou o código do paciente.".into());
        }
        l
    }

    /// Data, autor e título do jeito que estavam, o texto e, embaixo, as colunas que sobraram.
    fn escreve(
        &self,
        tipo: &'static str,
        titulo: Option<String>,
        mut linhas: Vec<String>,
        celulas: &[String],
        l: &mut Lida,
    ) {
        let mut soltas = self.soltas(celulas);
        // `Queixa`, `Exame` e `Conduta` em colunas: cada uma vira um parágrafo com o próprio nome.
        let mut texto_solto: Vec<String> = soltas.drain(..).map(|(c, v)| format!("{c}: {v}")).collect();
        // Autor, título e data têm tamanho: o que passa dele fica escrito inteiro no texto.
        for (id, cabe) in [("autor", 160), ("titulo", 200), ("dia", 80)] {
            let longas = self.cada_uma(id, celulas).into_iter().filter(|x| x.1.chars().count() > cabe);
            texto_solto.extend(longas.map(|(c, v)| format!("{c}: {v}")));
        }
        if !texto_solto.is_empty() {
            if !linhas.is_empty() {
                linhas.push(String::new());
            }
            linhas.extend(texto_solto);
        }
        let texto = linhas.join("\n").trim().to_owned();
        if texto.is_empty() {
            l.erro = Some("Não há nada escrito nesta linha.".into());
            return;
        }
        let (dia, h) = (self.pega("dia", celulas), self.pega("hora", celulas));
        let quando = dia.and_then(dia_e_hora).map(|(d, hd)| {
            let h = h.and_then(hora).or(hd).and_then(|(h, m)| Time::from_hms(h, m, 0).ok());
            PrimitiveDateTime::new(d, h.unwrap_or(Time::MIDNIGHT))
        });
        if quando.is_none() {
            l.avisos.push(if dia.is_some() {
                "Não entendi a data: ficou como estava escrita.".into()
            } else {
                "Veio sem data.".into()
            });
        }
        let quando_texto = match (dia, h) {
            (Some(d), Some(h)) if !d.contains(':') => Some(format!("{d} {h}")),
            (d, _) => d.map(str::to_owned),
        };
        l.escrito = Some(Escrito {
            tipo,
            quando,
            quando_texto: quando_texto.map(|t| corta(&t, 80)),
            autor: self.pega("autor", celulas).map(|a| corta(&legivel(a), 160)),
            titulo: self.pega("titulo", celulas).map(|t| corta(&legivel(t), 200)).or(titulo),
            texto,
        });
    }

    fn ficha(&self, celulas: &[String], l: &mut Lida) {
        l.sobra.extend(self.ao_lado_do_nome("nome", celulas));
        let proprios = ["codigo", "sobrenome", "alergias", "remedios", "paciente"];
        let mapa: Vec<_> = self.mapa.iter().map(|c| c.filter(|c| !proprios.contains(&c.campo.id))).collect();
        let limpas: Vec<String> =
            celulas.iter().map(|v| if vazio(v) { String::new() } else { v.clone() }).collect();
        let x = entende(&self.tipo, &mapa, &limpas);
        (l.dados, l.erro, l.avisos) = (x.dados, x.erro, x.avisos);
        self.convenio_da_casa(l);
        if let Some(Value::String(n)) = l.dados.get_mut("nome") {
            *n = so_o_nome(n).0;
        }
        if !l.sobra.is_empty() {
            l.avisos.push(format!("Havia mais do que o nome na coluna do nome. {FECHADO}"));
        }
        // O que a pessoa disse da coluna diz quem lê. O que tem cara de saúde não abre nem na coluna dita do cadastro.
        let (mut abertas, mut saude) = (vec![], vec![]);
        for (i, v) in self.soltas_com_indice(celulas) {
            let c = self.nome_da(i);
            match self.colunas.get(i).and_then(|c| c.campo.as_deref()) {
                Some(CADASTRO) if do_cadastro(&c, &v) && coluna_que_faz_mal(&c).is_none() => {
                    abertas.push((c, v))
                }
                Some(SAUDE) => saude.push((c, v)),
                _ => l.sobra.push((c, v)),
            }
        }
        for i in x.sobra {
            l.sobra.push((self.nome_da(i), legivel(&celulas[i])));
        }
        if let (Some(s), Some(n)) =
            (self.pega("sobrenome", celulas), l.dados.get("nome").and_then(Value::as_str))
        {
            let inteiro = format!("{n} {s}");
            let (n, tirou) = so_o_nome(&inteiro);
            if tirou {
                l.sobra.push(("Nome".into(), inteiro));
            }
            let n = corta(&n, 160);
            l.liga.nome = Some(n.clone());
            l.dados.insert("nome".into(), json!(n));
        }
        // O telefone da ficha veio vazio, e outra coluna tem um: vale o que há.
        if self.tipo == "pacientes" && !l.dados.contains_key("telefone") {
            let lista = campos(&self.tipo);
            let outro = self.soltas(celulas).into_iter().find_map(|(c, v)| {
                let campo = &campo_do_nome(&lista, &c).filter(|c| c.campo.id == "telefone")?.campo;
                campo.arruma(&ajeita(campo, &v)).ok().filter(|v| !v.is_null())
            });
            l.dados.extend(outro.map(|v| ("telefone".to_owned(), v)));
        }
        self.so_o_que_se_prova(celulas, l);
        self.nada_se_perde(celulas, l);
        for (c, v) in &saude {
            self.pode_ser_alergia(c, v, l);
        }
        self.de_saude(celulas, l);
        for (k, v) in [("abertas", abertas), ("saude", saude)] {
            if !v.is_empty() {
                l.dados.insert(k.into(), json!(v));
            }
        }
    }

    /// "Unimed Curitiba", e a clínica só tem "Unimed": é ela. Havendo mais de uma que sirva, ninguém escolhe sozinho. O que
    /// estava escrito fica na ficha, porque é outro nome.
    fn convenio_da_casa(&self, l: &mut Lida) {
        let Some(v) = l.dados.get("convenio").and_then(Value::as_str).map(limpo).filter(|v| v.len() > 2)
        else {
            return;
        };
        if self.convenios.iter().any(|c| limpo(c) == v) {
            return;
        }
        let comeca = |a: &str, b: &str| a.strip_prefix(b).is_some_and(|r| r.starts_with(' '));
        let mut serve: Vec<&String> = self
            .convenios
            .iter()
            .filter(|c| {
                let c = limpo(c);
                c.len() > 2 && (comeca(&v, &c) || comeca(&c, &v))
            })
            .collect();
        // Dois nomes do mesmo convênio dizem a mesma coisa: vale o mais comprido, se um é o começo do outro.
        serve.sort_by_key(|c| std::cmp::Reverse(c.len()));
        let Some(primeiro) =
            serve.first().filter(|p| serve.iter().all(|c| comeca(&format!("{} ", limpo(p)), &limpo(c))))
        else {
            return;
        };
        l.avisos.push(format!("O convênio entra como {primeiro}, que é o da clínica. Confira."));
        l.dados.insert("convenio".into(), json!(primeiro));
    }

    /// A conta de cada linha: a célula com texto está inteira no campo dela, ou fica escrita com o nome da coluna.
    fn nada_se_perde(&self, celulas: &[String], l: &mut Lida) {
        for (i, c) in self.mapa.iter().enumerate().filter_map(|(i, c)| c.map(|c| (i, c))) {
            let v = celulas.get(i).map_or("", |v| v.trim());
            if vazio(v) || matches!(c.campo.id, "alergias" | "remedios") || coube(c, v, l) {
                continue;
            }
            let par = (self.nome_da(i), legivel(v));
            if !l.sobra.contains(&par) {
                l.sobra.push(par);
            }
        }
    }

    /// A linha que não é de ninguém: o cabeçalho repetido, o título, o total. E a que é de mais de uma pessoa.
    fn nao_e_uma_pessoa(&self, celulas: &[String]) -> Option<String> {
        let cheias: Vec<(usize, &str)> =
            celulas.iter().map(|v| v.trim()).enumerate().filter(|(_, v)| !vazio(v)).collect();
        let e_o_nome = |(i, v): &(usize, &str)| {
            let (cima, baixo) = partes(self.colunas.get(*i).map_or("", |c| &c.nome));
            limpo(v) == limpo(baixo) || cima.is_some_and(|c| limpo(v) == limpo(c))
        };
        let iguais = cheias.iter().filter(|c| e_o_nome(c)).count();
        if iguais > 0 && iguais * 2 >= cheias.len() {
            return Some("É o cabeçalho de novo, no meio da planilha.".into());
        }
        let nome = self.pega("nome", celulas)?;
        // "#REF!" e "#N/D" são a conta que deu errado no Excel, e não o nome de alguém.
        if nome.starts_with('#') && !nome.chars().any(char::is_lowercase) {
            return Some(format!("O nome veio como {nome}, que é erro do Excel. Conserte e mande de novo."));
        }
        let l = limpo(nome);
        // O número da linha não conta: vem em toda linha do relatório.
        let com_texto = cheias.iter().filter(|(_, v)| v.chars().any(char::is_alphabetic)).count();
        if com_texto <= 1 && ["total", "subtotal", "pagina", "quantidade"].iter().any(|p| l.starts_with(p)) {
            return Some("É o rodapé da planilha, e não uma pessoa.".into());
        }
        // Com nascimento, telefone ou CPF ao lado, é gente, tenha o nome que tiver.
        let liga = self.liga(celulas);
        let e_gente = liga.nascimento.is_some() || liga.telefone.is_some() || liga.cpf.is_some();
        if !e_gente
            && self.colunas.len() > 2
            && com_texto <= 1
            && cheias.len() <= 2
            && (nome.contains(':') || !self.animais && !parece_gente(nome))
        {
            return Some(
                "Só tem isto escrito, e não parece nome de gente. Se for uma pessoa, ponha o telefone ou o nascimento ao lado e mande de novo."
                    .into(),
            );
        }
        (!self.animais && mais_de_um(nome)).then(|| {
            "Parece mais de uma pessoa na mesma linha. Ponha cada uma na sua linha e mande de novo.".into()
        })
    }

    /// O campo que a recepção lê só recebe o valor com a forma dele. O outro fica escrito, só para quem vê prontuário.
    fn so_o_que_se_prova(&self, celulas: &[String], l: &mut Lida) {
        let dono = l.dados.get("nome").and_then(Value::as_str).unwrap_or("").to_owned();
        let texto = |l: &Lida, c: &str| l.dados.get(c).and_then(Value::as_str).unwrap_or("").to_owned();
        let sem_volta = Volta::default();
        let na_cidade = l.dados.contains_key("cep")
            || !texto(l, "cidade").is_empty()
                && tem_a_forma(Assunto::Cidade, &texto(l, "cidade"), &sem_volta);
        let na_rua = na_cidade
            && !texto(l, "rua").is_empty()
            && tem_a_forma(Assunto::Rua, &texto(l, "rua"), &Volta { endereco: true, ..sem_volta });
        let mut fora: Vec<&str> = vec![];
        for (i, c) in self.mapa.iter().enumerate().filter_map(|(i, c)| c.map(|c| (i, c))) {
            let id = c.campo.id;
            let Some(assunto) = assunto_do_campo(id).filter(|_| !matches!(id, "nome" | "codigo")) else {
                continue;
            };
            let Some(v) = l.dados.get(id).and_then(Value::as_str).map(str::to_owned) else { continue };
            let bruto = celulas.get(i).map_or("", |v| v.trim()).to_owned();
            let x = Volta {
                repetidos: &self.colunas[i].repetidos,
                convenios: &self.convenios,
                dono: &dono,
                endereco: if assunto == Assunto::Rua { na_cidade } else { na_rua },
            };
            // O telefone se mede pela célula: o número serve, e o que está escrito ao lado dele pode não servir.
            let mede = if assunto == Assunto::Fone { &bruto } else { &v };
            if tem_a_forma(assunto, mede, &x) {
                continue;
            }
            match so_o_fone(&v).filter(|_| assunto == Assunto::Fone) {
                Some(f) => l.dados.insert(id.into(), json!(f)),
                None => l.dados.remove(id),
            };
            fora.push(c.campo.nome);
            let sobra = (self.nome_da(i), legivel(&bruto));
            if !l.sobra.contains(&sobra) {
                l.sobra.push(sobra);
            }
        }
        if !fora.is_empty() {
            l.avisos.push(format!(
                "{}: o que estava escrito não tem jeito de ser isso. {FECHADO}",
                fora.join(", ")
            ));
        }
    }

    /// Alergia, remédio em uso e o que pode ser alergia, venha da coluna que vier.
    fn de_saude(&self, celulas: &[String], l: &mut Lida) {
        // Mesmo na coluna que alguém disse ser de recado, o que tem cara de saúde vai só para quem atende.
        if let Some(i) = self.mapa.iter().position(|c| c.is_some_and(|c| c.campo.id == "observacao"))
            && let Some(v) = l.dados.get("observacao").and_then(Value::as_str)
            && (fecha(v) || coluna_que_faz_mal(&self.nome_da(i)).is_some())
        {
            l.sobra.push((self.nome_da(i), v.to_owned()));
            l.dados.remove("observacao");
        }
        for (c, v) in l.sobra.clone() {
            self.pode_ser_alergia(&c, &v, l);
        }
        // O que se escreve depois daqui já foi lido.
        let mut escrito: Vec<(String, String)> = vec![];
        for (c, v) in self.cada_uma("alergias", celulas) {
            // Só a coluna "alergia a tal" diz de quê com qualquer texto ao lado. Nas outras, o nome vale quando a célula diz "sim".
            let de_que = de_que_e_a_coluna(&c)
                .filter(|_| e_de_uma_alergia_so(&c) || so_sim(&v) && coluna_que_faz_mal(&c).is_none());
            let inteira = match &de_que {
                // "Alergia a penicilina: S". O nome da coluna é a alergia, e a célula só diz se tem.
                Some(s) if so_sim(&v) => {
                    poe_alergia(&mut l.dados, s);
                    false
                }
                None if so_sim(&v) => {
                    self.pode_ser_alergia("Alergias", &v, l);
                    false
                }
                // "Alergia a dipirona: N" nega a dipirona, e mais nada.
                Some(_) if nega(&v) => false,
                Some(s) => {
                    poe_alergia(&mut l.dados, s);
                    le_alergias(&v, &mut l.dados);
                    false
                }
                None => le_alergias(&v, &mut l.dados) && e_a_coluna_de_alergia(&c),
            };
            if !inteira {
                escrito.push((c, v));
            }
        }
        for (c, v) in self.cada_uma("remedios", celulas) {
            self.pode_ser_alergia("", &v, l);
            // Na coluna com o nome do remédio, a célula só diz se usa. E a que alguém apontou leva o nome dela junto.
            let conhecida = campo_do_nome(&campos("pacientes"), &c).is_some_and(|c| c.campo.id == "remedios");
            let (v_, inteira) = if so_sim(&v) && !conhecida {
                (Some(partes(&c).1.trim_end_matches(['?', ':', ' ']).to_owned()), false)
            } else {
                let usa = le_remedios(&v);
                let inteira = usa.as_deref() == Some(v.as_str());
                (usa.map(|u| if conhecida { u } else { format!("{c}: {u}") }), inteira)
            };
            if let Some(v) = v_ {
                let antes = l
                    .dados
                    .get("remedios")
                    .and_then(Value::as_str)
                    .map(|r| format!("{r}; "))
                    .unwrap_or_default();
                l.dados.insert("remedios".into(), json!(antes + &v));
            }
            if !inteira {
                escrito.push((c, v));
            }
        }
        for par in escrito {
            if !l.sobra.contains(&par) {
                l.sobra.push(par);
            }
        }
        let certas: Vec<String> = l
            .dados
            .get("alergias")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|a| a.as_str().map(limpo))
            .collect();
        if let Some(Value::Array(t)) = l.dados.get_mut("talvez") {
            t.retain(|t| !t["substancia"].as_str().is_some_and(|s| certas.contains(&limpo(s))));
            if t.is_empty() {
                l.dados.remove("talvez");
            }
        }
    }

    /// O que nesta célula pode ser alergia vai para conferir, com o lugar de onde saiu.
    fn pode_ser_alergia(&self, coluna: &str, v: &str, l: &mut Lida) {
        for s in talvez_alergia(coluna, v) {
            let onde = if coluna.is_empty() { "Remédios em uso" } else { coluna };
            let porque = format!("Pode ser alergia, confira. Em \"{onde}\": {}", v.replace('\n', " "));
            let Value::Array(t) = l.dados.entry("talvez").or_insert_with(|| json!([])) else { continue };
            if t.len() < 20
                && !t.iter().any(|t| t["substancia"].as_str().is_some_and(|x| limpo(x) == limpo(&s)))
            {
                t.push(json!({ "substancia": s, "reacao": corta(&porque, 300) }));
            }
        }
        if l.dados.get("talvez").and_then(Value::as_array).is_some_and(Vec::is_empty) {
            l.dados.remove("talvez");
        }
    }

    fn alergia(&self, celulas: &[String], l: &mut Lida) {
        let Some(s) = self.pega("substancia", celulas) else {
            l.erro = Some("Falta dizer a quê é a alergia.".into());
            return;
        };
        if !le_alergias(s, &mut l.dados) {
            l.sobra.push(("Alergias".into(), legivel(s)));
        }
        l.sobra.extend(self.soltas(celulas));
        if let Some(r) = self.pega("reacao", celulas) {
            let r = legivel(r);
            l.dados.insert("reacao".into(), json!(corta(&r, 300)));
            if r.chars().count() > 300 {
                l.sobra.push(("Reação".into(), r));
            }
        }
        let dita = self.pega("gravidade", celulas).unwrap_or_default();
        let g = limpo(dita);
        let g = match g.split(' ').next().unwrap_or("") {
            "leve" | "baixa" | "mild" => "leve",
            "moderada" | "media" | "moderate" => "moderada",
            "grave" | "alta" | "severa" | "gravissima" | "severe" => "grave",
            _ => "desconhecida",
        };
        // O que não é um dos três graus, ou diz mais do que ele, fica escrito.
        if !dita.is_empty() && (g == "desconhecida" || dita.trim().contains(' ')) {
            l.sobra.push(("Gravidade".into(), legivel(dita)));
        }
        l.dados.insert("gravidade".into(), json!(g));
    }

    fn horario(&self, celulas: &[String], agora: PrimitiveDateTime, l: &mut Lida) {
        let p = |c| self.pega(c, celulas);
        let Some((dia, hd)) = p("dia").and_then(dia_e_hora) else {
            l.erro = Some(if p("dia").is_some() { "Não entendi a data." } else { "Falta a data." }.into());
            return;
        };
        let h = p("hora").and_then(|h| hora(h).or_else(|| dia_e_hora(h).and_then(|x| x.1))).or(hd);
        let situacao = p("situacao").map(limpo).unwrap_or_default();
        let nao_vem = ["cancel", "desmarc", "falt", "nao compareceu", "no show", "remarcad"]
            .iter()
            .any(|s| situacao.contains(s));
        let quando = PrimitiveDateTime::new(
            dia,
            h.and_then(|(h, m)| Time::from_hms(h, m, 0).ok()).unwrap_or(Time::MIDNIGHT),
        );
        let tipo = p("tipo").map(legivel);
        if quando <= agora {
            // Já passou: não vai para a agenda, vai para a história da pessoa.
            let mut linhas = vec![];
            for (c, n) in [("situacao", "Situação"), ("duracao", "Duração"), ("nota", "Observação")] {
                linhas.extend(p(c).map(|v| format!("{n}: {}", legivel(v))));
            }
            linhas.extend(self.soltas(celulas).into_iter().map(|(c, v)| format!("{c}: {v}")));
            if linhas.is_empty() {
                linhas.push("Horário na agenda do sistema antigo.".into());
            }
            let texto_da_hora = p("hora").filter(|_| p("dia").is_some_and(|d| !d.contains(':')));
            let escrita = [p("dia"), texto_da_hora].into_iter().flatten().collect::<Vec<_>>().join(" ");
            l.escrito = Some(Escrito {
                tipo: "horario",
                quando: Some(quando),
                quando_texto: Some(corta(&escrita, 80)),
                autor: p("profissional").map(|a| corta(&legivel(a), 160)),
                titulo: tipo.map(|t| corta(&t, 200)),
                texto: linhas.join("\n"),
            });
            return;
        }
        if nao_vem {
            l.erro = Some("Estava cancelado no sistema antigo.".into());
            return;
        }
        let Some((h, m)) = h else {
            l.erro = Some("Falta a hora. Pode ser um aviso de dia inteiro.".into());
            return;
        };
        // A recepção lê a nota do horário: entra o que alguém escolheu como nota e o que se prova do balcão, como a sala.
        let mut nota: Vec<String> = vec![];
        match p("nota").map(legivel) {
            Some(v) if fecha(&v) => l.sobra.push(("Observação".into(), v)),
            v => nota.extend(v),
        }
        for (i, v) in self.soltas_com_indice(celulas) {
            let c = self.nome_da(i);
            let dita = self.colunas.get(i).and_then(|c| c.campo.as_deref());
            if dita.is_none() && aberto(&c, &v) || dita == Some(CADASTRO) && do_cadastro(&c, &v) {
                nota.push(format!("{c}: {v}"));
            } else {
                l.sobra.push((c, v));
            }
        }
        l.sobra.extend(self.ao_lado_do_nome("paciente", celulas));
        let nota = nota.join("\n");
        if !nota.is_empty() {
            l.dados.insert("nota".into(), json!(corta(&nota, 500)));
            if nota.chars().count() > 500 {
                l.sobra.push((format!("Observação do horário de {}", p("dia").unwrap_or("")), nota));
            }
        }
        if !l.sobra.is_empty() {
            l.sobra
                .insert(0, ("Escrito no horário de".into(), format!("{} {h:02}:{m:02}", escreve_dia(dia))));
        }
        match p("duracao").map(|d| (d, duracao(d))) {
            Some((_, Some(d))) => {
                l.dados.insert("duracao".into(), json!(d));
            }
            Some((d, None)) => l.sobra.push(("Duração".into(), d.to_owned())),
            None => {}
        }
        // A hora da coluna manda. A que veio junto da data, se é outra, fica escrita.
        if let Some(d) = p("dia").filter(|_| hd.is_some_and(|x| x != (0, 0) && x != (h, m))) {
            l.sobra.push(("Data".into(), d.to_owned()));
        }
        let confere = self.a_conferir(celulas);
        if !confere.is_empty() {
            l.dados.insert("confere".into(), json!(confere));
        }
        l.dados.insert("dia".into(), json!(escreve_dia(dia)));
        l.dados.insert("hora".into(), json!(format!("{h:02}:{m:02}")));
        for (c, v) in [("profissional", p("profissional").map(legivel)), ("tipo", tipo)] {
            l.dados.extend(v.map(|v| (c.to_owned(), json!(corta(&v, 160)))));
        }
    }

    fn dinheiro(&self, celulas: &[String], l: &mut Lida) {
        let p = |c| self.pega(c, celulas);
        // `-150,00` e `(150,00)` saíram.
        let conta = |v: &str| {
            let menos = v.trim_start().starts_with(['-', '(']);
            reais(&v.replace(['-', '(', ')'], "")).map(|n| (n, menos))
        };
        let Some((valor, menos)) = p("valor").or_else(|| p("valor_pago")).and_then(conta) else {
            l.erro =
                Some(if p("valor").is_some() { "Não entendi o valor." } else { "Falta o valor." }.into());
            return;
        };
        l.valor = Some(valor);
        if valor == 0 {
            l.erro = Some("O valor é zero.".into());
            return;
        }
        let dia = |c| p(c).and_then(dia_e_hora).map(|x| x.0);
        let (vence, pago_em, solto) = (dia("vence"), dia("pago_em"), dia("dia"));
        let situacao = p("situacao").map(limpo).unwrap_or_default();
        let tem = |l: &[&str]| l.iter().any(|x| situacao.contains(x));
        if tem(&["cancel", "estorn", "excluid"]) {
            l.erro = Some("Estava cancelado no sistema antigo.".into());
            return;
        }
        let aberto = tem(&[
            "aberto",
            "abert",
            "pendente",
            "a receber",
            "a pagar",
            "venc",
            "atras",
            "nao pag",
            "parcial",
        ]) || situacao == "nao"
            || situacao == "n";
        let pago_dito = !aberto
            && (tem(&["pag", "receb", "quitad", "baixad", "liquidad", "confirmad", "conclui"])
                || situacao == "sim"
                || situacao == "s");
        // Sem situação, sem vencimento e com data, é o livro do que já entrou.
        let livro = situacao.is_empty() && vence.is_none() && self.pega("vence", celulas).is_none();
        let parte = p("valor_pago").and_then(conta).map(|x| x.0).filter(|v| *v > 0);
        let recebido = match parte {
            Some(v) if v < valor => v,
            Some(_) => valor,
            None if pago_dito || (pago_em.is_some() && !aberto) || (livro && !aberto) => valor,
            None => 0,
        };
        let Some(base) = pago_em.or(vence).or(solto) else {
            l.erro = Some("Falta a data.".into());
            return;
        };
        let forma = p("forma").map(limpo).and_then(|f| {
            let t = |l: &[&str]| l.iter().any(|x| f.contains(x));
            Some(match () {
                () if t(&["pix"]) => "pix",
                () if t(&["debito"]) => "debito",
                () if t(&["credito", "cartao"]) => "credito",
                () if t(&["dinheiro", "especie"]) => "dinheiro",
                () if t(&["boleto"]) => "boleto",
                () if t(&["convenio", "plano"]) => "convenio",
                () if t(&["transfer", "ted", "doc", "deposito"]) => "transferencia",
                () => return None,
            })
        });
        let mut partes = vec![];
        if recebido > 0 {
            let d = pago_em.or(solto).unwrap_or(base);
            partes.push(json!({ "situacao": "confirmado", "valor": recebido, "dia": escreve_dia(d), "vence": escreve_dia(vence.unwrap_or(d)), "forma": forma }));
        }
        if recebido < valor {
            let v = escreve_dia(vence.or(solto).unwrap_or(base));
            partes.push(json!({ "situacao": "previsto", "valor": valor - recebido, "dia": v, "vence": v, "forma": forma }));
        }
        let mao = p("mao").map(limpo).unwrap_or_default();
        let e_saida = ["saida", "despesa", "pagar", "debito"].iter().any(|x| mao.contains(x))
            || menos
            || self.saida
            || (p("fornecedor").is_some() && l.liga.vazia());
        let (mut soltas, mut fechadas): (Vec<_>, Vec<_>) =
            self.soltas(celulas).into_iter().partition(|(c, v)| super::super::aberto::aberto(c, v));
        fechadas.extend(self.ao_lado_do_nome("paciente", celulas));
        soltas.extend(p("numero").map(|n| ("Número".into(), n.to_owned())));
        // Quem cuida do dinheiro lê a descrição. A que fala de alguém só fica se é nome de serviço; a da casa, se não fala
        // de saúde.
        let casa = l.liga.vazia();
        let serve = |campo: &str, v: &str| {
            let i = self.mapa.iter().position(|c| c.is_some_and(|c| c.campo.id == campo));
            let repetidos = i.map_or(&[][..], |i| &self.colunas[i].repetidos);
            let assunto = if campo == "fornecedor" { Assunto::Gente } else { Assunto::Servico };
            if casa { !fecha(v) } else { tem_a_forma(assunto, v, &Volta { repetidos, ..Volta::default() }) }
        };
        let mut desc: Vec<String> = vec![];
        for (campo, nome) in [("descricao", "Descrição"), ("fornecedor", "Fornecedor"), ("forma", "Forma")]
        {
            match p(campo).filter(|_| campo != "forma" || forma.is_none()).map(legivel) {
                Some(v) if serve(campo, &v) => desc.push(v),
                v => fechadas.extend(v.map(|v| (nome.to_owned(), v))),
            }
        }
        if desc.is_empty() {
            desc.push(
                if e_saida { "Despesa do sistema antigo" } else { "Recebimento do sistema antigo" }.into(),
            );
        }
        let desc = desc.join(", ").replace('\n', " ");
        let inteira =
            soltas.iter().fold(desc.clone(), |d, (c, v)| format!("{d}, {c}: {}", v.replace('\n', " ")));
        let cabe = inteira.chars().count() <= 200;
        if cabe {
            soltas.clear();
        } else {
            soltas.insert(0, ("Descrição".into(), desc.clone()));
        }
        let cat = p("categoria").map(|c| corta(&legivel(c), 40)).filter(|c| c.chars().count() >= 2);
        let cat = match cat {
            Some(c) if !serve("categoria", &c) => {
                fechadas.push(("Categoria".into(), c));
                None
            }
            c => c,
        };
        soltas.extend(fechadas);
        if !soltas.is_empty() {
            l.sobra = vec![(
                format!("Lançamento de {}", escreve_dia(base)),
                soltas.iter().map(|(c, v)| format!("{c}: {v}")).collect::<Vec<_>>().join("; "),
            )];
        }
        l.dados.insert("descricao".into(), json!(corta(if cabe { &inteira } else { &desc }, 200)));
        l.dados.insert("categoria".into(), json!(cat.unwrap_or_else(|| "Sistema antigo".into())));
        l.dados.insert("tipo".into(), json!(if e_saida { "saida" } else { "entrada" }));
        l.dados.insert("partes".into(), json!(partes));
        // O pagamento não entra na chave: a conta em aberto de hoje é a mesma que o arquivo de amanhã diz paga.
        let quem = l
            .liga
            .codigo
            .clone()
            .or_else(|| l.liga.cpf.clone())
            .or_else(|| l.liga.nome.as_deref().map(limpo))
            .unwrap_or_default();
        let chave = marca(&[
            "dinheiro",
            &quem,
            if e_saida { "saida" } else { "entrada" },
            &valor.to_string(),
            &vence.or(solto).or(pago_em).map(escreve_dia).unwrap_or_default(),
            &limpo(p("descricao").unwrap_or("")),
            p("numero").unwrap_or(""),
        ]);
        l.dados.insert("chave".into(), json!(chave));
    }
}

fn poe_alergia(dados: &mut Map<String, Value>, s: &str) {
    if let Value::Array(l) = dados.entry("alergias").or_insert_with(|| json!([]))
        && !l.iter().any(|x| x.as_str().is_some_and(|x| limpo(x) == limpo(s)))
    {
        l.push(json!(corta(s, 120)));
    }
}

/// A célula de alergias da ficha. "Nega alergias" não é alergia, e "dipirona, iodo" são duas. Devolve se coube tudo.
pub fn le_alergias(escrito: &str, dados: &mut Map<String, Value>) -> bool {
    let escrito = legivel(escrito);
    let pedacos: Vec<&str> = escrito
        .split([',', ';', '\n', '/'])
        .map(|a| a.trim().trim_matches('.').trim())
        .filter(|a| !a.is_empty())
        .collect();
    // "1 cp/dia" não são duas coisas: com barra, o que estava na célula fica escrito também.
    let mut tudo = !escrito.contains('/');
    for a in pedacos {
        if matches!(limpo(a).as_str(), "dia" | "dias" | "noite" | "semana" | "mes" | "hora" | "h") {
            continue;
        }
        // "Mãe alérgica a dipirona, ele não" é de outra pessoa: fica escrito, e não vira alergia dele.
        if a.chars().count() < 2 || nega(a) || so_sim(a) || de_parente(a) || limpo(a).ends_with(" nao") {
            tudo = false;
            continue;
        }
        let s = substancia(a);
        tudo &= s == a && a.chars().count() <= 120;
        poe_alergia(dados, &s);
    }
    tudo
}

/// A célula de remédios em uso. "Nenhum" não é remédio, e o pedaço que fala de alergia ou de proibição também não: ficam
/// escritos, e quem atende confere.
pub fn le_remedios(escrito: &str) -> Option<String> {
    let usa: Vec<&str> = if talvez_alergia("", escrito).is_empty() {
        vec![escrito]
    } else {
        escrito
            .split([';', '\n', '.', ','])
            .map(str::trim)
            .filter(|p| talvez_alergia("", p).is_empty())
            .collect()
    };
    let usa: Vec<&str> = usa.into_iter().filter(|p| !p.is_empty() && !nega(p) && !so_sim(p)).collect();
    (!usa.is_empty()).then(|| usa.join("; "))
}

/// O campo guardou esta célula inteira? O número se compara pelos algarismos, a data pelo dia, e o resto letra por letra.
fn coube(c: &Coluna, v: &str, l: &Lida) -> bool {
    let id = c.campo.id;
    let so = |t: &str| limpo(t).replace(' ', "");
    let guardado = match id {
        "ddd" => l.dados.get("telefone"),
        "sobrenome" => l.dados.get("nome"),
        "codigo" => return l.liga.codigo.is_some() && v.chars().count() <= 60,
        // Quem é a pessoa desta linha já está na ficha com estes dados.
        "paciente" => return true,
        _ => l.dados.get(id),
    };
    let Some(g) = guardado.and_then(Value::as_str) else { return false };
    if matches!(id, "nome" | "sobrenome") {
        let tem = limpo(g);
        return limpo(v).split(' ').all(|p| tem.split(' ').any(|t| t == p));
    }
    if id == "ddd" {
        return numeros(g).contains(numeros(v).trim_start_matches('0'));
    }
    match c.campo.tipo {
        Tipo::Telefone => {
            let (a, b) = (numeros(g), numeros(v));
            let b = b.trim_start_matches('0');
            !v.chars().any(char::is_alphabetic)
                && (a.ends_with(b) || b.strip_prefix("55") == Some(a.trim_start_matches('0')))
        }
        Tipo::Cpf | Tipo::Cep => {
            !v.chars().any(char::is_alphabetic)
                && numeros(g).trim_start_matches('0') == numeros(v).trim_start_matches('0')
        }
        Tipo::Dia | Tipo::Passado => {
            let so_a_data = limpo(v).split(' ').filter(|p| p.chars().any(char::is_alphabetic)).all(|p| {
                p == "de"
                    || p.len() == 3
                    || p.ends_with("bro")
                    || ["janeiro", "fevereiro", "marco", "abril", "maio", "junho", "julho", "agosto"]
                        .contains(&p)
                    || p.contains('t')
            });
            so_a_data && dia_e_hora(v).is_some_and(|(_, h)| h.is_none_or(|h| h == (0, 0)))
        }
        Tipo::Opcao(_) => !limpo(v).contains(' '),
        _ => so(g) == so(v) && (so(v).len() > 1 || g == v),
    }
}

pub fn limpa_codigo(v: &str) -> String {
    let v = v.trim().trim_end_matches(",0").trim_end_matches(".0");
    // Zero é como muito sistema diz "sem paciente".
    let v = if v.bytes().all(|b| b.is_ascii_digit()) { v.trim_start_matches('0') } else { v };
    v.chars().filter(|c| !c.is_control()).take(60).collect::<String>().to_lowercase()
}

/// `C:\Fotos\Ana.JPG` e `/fotos/ana.jpg` são o mesmo arquivo.
pub fn caminho_limpo(t: &str) -> String {
    let t = t.trim().split(['?', '#']).next().unwrap_or(t).replace('\\', "/").to_lowercase();
    let t = t.split_once("://").map_or(t.as_str(), |x| x.1);
    t.trim_start_matches(['.', '/']).chars().rev().take(300).collect::<Vec<_>>().into_iter().rev().collect()
}

/// O que não tem campo na ficha. A recepção lê só o que se prova do cadastro; todo o resto é de quem vê prontuário.
pub fn anotacoes_da_ficha(
    sobra: &[(String, String)],
    abertas: &[(String, String)],
    saude: &[(String, String)],
) -> Vec<Escrito> {
    let junta = |abre: bool| {
        let ditas = if abre { abertas } else { saude };
        let t: Vec<String> = ditas
            .iter()
            .chain(sobra.iter().filter(|s| aberto(&s.0, &s.1) == abre))
            .map(|(c, v)| format!("{c}: {v}"))
            .collect();
        (!t.is_empty()).then(|| Escrito {
            tipo: if abre { "cadastro" } else { "anotacao" },
            quando: None,
            quando_texto: None,
            autor: None,
            titulo: Some("Trouxe do outro sistema".into()),
            texto: t.join("\n"),
        })
    };
    [junta(true), junta(false)].into_iter().flatten().collect()
}

/// O valor no formato do campo, para comparar o arquivo com a ficha na amostra.
pub fn como_na_ficha(tipo: &str, campo: &str, v: &str) -> Option<Value> {
    let c = campos(tipo).into_iter().find(|c| c.campo.id == campo)?;
    c.campo.arruma(&ajeita(&c.campo, v)).ok()
}

#[cfg(test)]
mod testes {
    use time::macros::datetime;

    use super::*;

    const AGORA: PrimitiveDateTime = datetime!(2026-12-21 10:20);
    fn le(tipo: &str, arquivo: &str, colunas: &[(&str, &str)], v: &[&str]) -> Lida {
        let c = colunas
            .iter()
            .map(|(n, c)| Achada {
                nome: (*n).into(),
                exemplos: vec![],
                campo: (!c.is_empty()).then(|| (*c).into()),
                como: (*c == "observacao" || *c == "nota").then(|| "pessoa".into()),
                cuidado: None,
                cheias: 0,
                repetidos: vec![],
            })
            .collect();
        Lista::nova(tipo, c, arquivo).le(&v.iter().map(|v| (*v).to_owned()).collect::<Vec<_>>(), AGORA)
    }

    #[test]
    fn nada_da_ficha_se_perde() {
        let l = le(
            "pacientes",
            "p.csv",
            &[
                ("ID", "codigo"),
                ("Nome", "nome"),
                ("CPF", "cpf"),
                ("Fone", "telefone"),
                ("Alergias", "alergias"),
                ("Remédios", "remedios"),
                ("Time", ""),
                ("Doença prévia", ""),
                ("Obs", ""),
            ],
            &[
                "0042",
                "Ana Souza",
                "191",
                "(11) 90000-0000 / 3333-4444",
                "Dipirona; nega iodo",
                "Losartana",
                "Santos",
                "Asma",
                "NULL",
            ],
        );
        assert!(l.erro.is_none(), "{l:?}");
        assert_eq!(
            (l.liga.codigo.as_deref(), l.liga.cpf.as_deref(), l.liga.telefone.is_some()),
            (Some("42"), None, true)
        );
        assert_eq!((&l.dados["alergias"], &l.dados["remedios"]), (&json!(["Dipirona"]), &json!("Losartana")));
        let a = anotacoes_da_ficha(&l.sobra, &[], &[]);
        assert_eq!(a[0].texto, "CPF: 191\nFone: (11) 90000-0000 / 3333-4444");
        assert_eq!(a[1].texto, "Time: Santos\nDoença prévia: Asma\nAlergias: Dipirona; nega iodo");
        let l = le(
            "pacientes",
            "p",
            &[("Nome", "nome"), ("Alergias", "alergias")],
            &["Ana Souza", "Nega alergias"],
        );
        assert!(!l.dados.contains_key("alergias") && l.sobra.len() == 1);
    }

    #[test]
    fn evolucao_guarda_data_e_autor_como_estavam() {
        let c = [
            ("Paciente", "paciente"),
            ("Data", "dia"),
            ("Hora", "hora"),
            ("Médico", "autor"),
            ("Queixa", ""),
            ("Texto", "texto"),
        ];
        let l = le(
            "evolucoes",
            "e.csv",
            &c,
            &["Ana Souza", "01/02/2020", "14:30", "Dr. Rui", "Tosse", "<p>Melhora&nbsp;bem</p>"],
        );
        let e = l.escrito.unwrap();
        assert_eq!(
            (e.quando_texto.as_deref(), e.autor.as_deref(), e.quando),
            (Some("01/02/2020 14:30"), Some("Dr. Rui"), Some(datetime!(2020-02-01 14:30)))
        );
        assert_eq!(e.texto, "Melhora bem\n\nQueixa: Tosse");
        let l = le("evolucoes", "e.csv", &c, &["Ana Souza", "carnaval de 2019", "", "", "", "Texto"]);
        assert_eq!(
            (l.escrito.unwrap().quando_texto.as_deref(), l.avisos.len()),
            (Some("carnaval de 2019"), 1)
        );
        assert_eq!(
            le("evolucoes", "e", &c, &["Ana Souza", "01/02/2020", "", "", "", ""]).erro.unwrap(),
            "Não há nada escrito nesta linha."
        );
        assert!(
            le("evolucoes", "e", &c, &["", "01/02/2020", "", "", "", "Texto"])
                .erro
                .unwrap()
                .starts_with("Não diz de quem")
        );
    }

    #[test]
    fn dinheiro_pago_em_aberto_e_pela_metade() {
        let c = [
            ("Paciente", "paciente"),
            ("Valor", "valor"),
            ("Vencimento", "vence"),
            ("Pagamento", "pago_em"),
            ("Pago", "valor_pago"),
            ("Situação", "situacao"),
            ("Forma", "forma"),
        ];
        let l = |v: [&str; 7]| le("financeiro", "contas.csv", &c, &v);
        let partes = |l: &Lida| {
            l.dados["partes"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| {
                    format!(
                        "{} {} {}",
                        p["situacao"].as_str().unwrap(),
                        p["valor"],
                        p["dia"].as_str().unwrap()
                    )
                })
                .collect::<Vec<_>>()
        };
        let a = l(["Ana Souza", "300,00", "10/01/2027", "", "", "Em aberto", ""]);
        assert_eq!(partes(&a), ["previsto 30000 2027-01-10"]);
        let b = l(["Ana Souza", "300,00", "10/01/2027", "12/01/2027", "", "Pago", "Cartão de Crédito"]);
        assert_eq!(
            (partes(&b), &b.dados["partes"][0]["forma"]),
            (vec!["confirmado 30000 2027-01-12".into()], &json!("credito"))
        );
        assert_eq!(a.dados["chave"], b.dados["chave"], "a conta é a mesma, agora paga");
        assert_eq!(
            partes(&l(["Ana Souza", "300,00", "10/01/2020", "10/01/2020", "100,00", "Parcial", "Pix"])),
            ["confirmado 10000 2020-01-10", "previsto 20000 2020-01-10"]
        );
        assert_eq!(
            l(["Ana Souza", "300,00", "10/01/2020", "", "", "Cancelado", ""]).erro.unwrap(),
            "Estava cancelado no sistema antigo."
        );
        assert_eq!(
            l(["Ana Souza", "abc", "10/01/2020", "", "", "", ""]).erro.unwrap(),
            "Não entendi o valor."
        );
        let d = le(
            "financeiro",
            "Despesas.csv",
            &[("Fornecedor", "fornecedor"), ("Valor", "valor"), ("Data", "dia")],
            &["Luz", "-120,50", "01/02/2020"],
        );
        assert_eq!(
            (&d.dados["tipo"], partes(&d), d.valor),
            (&json!("saida"), vec!["confirmado 12050 2020-02-01".into()], Some(12050))
        );
    }

    #[test]
    fn horario_que_passou_vira_historia_e_o_que_vem_vai_para_a_agenda() {
        let c = [
            ("Paciente", "paciente"),
            ("Data", "dia"),
            ("Hora", "hora"),
            ("Profissional", "profissional"),
            ("Tipo", "tipo"),
            ("Status", "situacao"),
            ("Duração", "duracao"),
            ("Sala", ""),
        ];
        let l = |d: &str, h: &str, s: &str| {
            le("agenda", "a.csv", &c, &["Ana Souza", d, h, "Dr. Rui", "Retorno", s, "00:40", "2"])
        };
        let v = l("22/12/2026", "10:30", "Confirmado");
        assert_eq!(
            (&v.dados["dia"], &v.dados["duracao"], &v.dados["nota"], v.escrito.is_none()),
            (&json!("2026-12-22"), &json!(40), &json!("Sala: 2"), true)
        );
        let p = l("01/02/2020", "10:30", "Faltou").escrito.unwrap();
        assert_eq!((p.tipo, p.texto.as_str()), ("horario", "Situação: Faltou\nDuração: 00:40\nSala: 2"));
        assert_eq!(
            l("22/12/2026", "10:30", "Cancelado pelo paciente").erro.unwrap(),
            "Estava cancelado no sistema antigo."
        );
        assert!(l("22/12/2026", "", "").erro.unwrap().starts_with("Falta a hora"));
    }

    #[test]
    fn codigo_e_caminho_limpos() {
        assert_eq!(
            [limpa_codigo("0042"), limpa_codigo("42,0"), limpa_codigo("PAC-007"), limpa_codigo("0")],
            ["42", "42", "pac-007", ""]
        );
        assert_eq!(caminho_limpo(r"C:\Fotos\Ana.JPG"), "c:/fotos/ana.jpg");
        assert_eq!(caminho_limpo("https://x.exemplo/a/B.pdf?t=1"), "x.exemplo/a/b.pdf");
    }
}
