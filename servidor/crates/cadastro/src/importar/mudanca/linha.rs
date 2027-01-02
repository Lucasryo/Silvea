//! Uma linha do sistema antigo entendida: de quem é, o que vira campo e o que vai para a anotação. Nada some calado: o
//! que não coube em campo nenhum sai em `sobra`, com o nome da coluna.

use serde_json::{Map, Value, json};
use sha2::{Digest as _, Sha256};
use time::{Date, PrimitiveDateTime, Time};
use uuid::Uuid;

use super::{
    super::{
        entende::{
            Achada, Coluna, FORA, ajeita, campo_do_nome, com_zeros, dia_e_hora, entende, hora, limpo,
            numeros, reais,
        },
        saude::{e_de_saude, nega, so_sim, substancia, talvez_alergia},
    },
    formas::legivel,
    tipos::campos,
};
use crate::campos::escreve_dia;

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
}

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
        let lista = campos(tipo);
        let mapa = colunas
            .iter()
            .map(|a| a.campo.as_deref().and_then(|c| lista.iter().find(|x| x.campo.id == c).copied()))
            .collect();
        let limpo_ = limpo(arquivo);
        let nome = arquivo.rsplit('/').next().unwrap_or(arquivo).rsplit_once('.').map_or(arquivo, |x| x.0);
        let nome: String = nome.replace(['_', '-'], " ").split_whitespace().collect::<Vec<_>>().join(" ");
        Self {
            tipo: tipo.to_owned(),
            saida: ["despesa", "a pagar", "contas pagar", "saida"].iter().any(|p| limpo_.contains(p)),
            nome: corta(&nome, 120),
            colunas,
            mapa,
        }
    }

    fn pega<'a>(&self, campo: &str, celulas: &'a [String]) -> Option<&'a str> {
        let i = self.mapa.iter().position(|c| c.is_some_and(|c| c.campo.id == campo))?;
        celulas.get(i).map(|v| v.trim()).filter(|v| !vazio(v))
    }

    /// Tudo que está escrito nas colunas deste campo, na ordem. Duas colunas de alergia são uma resposta só.
    fn pega_todas(&self, campo: &str, celulas: &[String]) -> Option<String> {
        let v: Vec<&str> = self
            .mapa
            .iter()
            .zip(celulas)
            .filter(|(c, v)| c.is_some_and(|c| c.campo.id == campo) && !vazio(v))
            .map(|(_, v)| v.trim())
            .collect();
        (!v.is_empty()).then(|| v.join("; "))
    }

    fn nome_da(&self, i: usize) -> String {
        self.colunas.get(i).map_or_else(|| format!("Coluna {}", i + 1), |c| c.nome.clone())
    }

    /// Colunas sem campo, com o que está escrito nelas.
    fn soltas(&self, celulas: &[String]) -> Vec<(String, String)> {
        celulas
            .iter()
            .enumerate()
            .filter(|(i, v)| !vazio(v) && self.mapa.get(*i).is_none_or(Option::is_none))
            .filter(|(i, _)| self.colunas.get(*i).is_none_or(|c| c.campo.as_deref() != Some(FORA)))
            .map(|(i, v)| (self.nome_da(i), legivel(v)))
            .filter(|x| !x.1.is_empty())
            .collect()
    }

    fn liga(&self, celulas: &[String]) -> Liga {
        let p = |c| self.pega(c, celulas);
        let e_ficha = self.tipo == "pacientes";
        let nome = p(if e_ficha { "nome" } else { "paciente" })
            .map(|n| corta(&n.split_whitespace().collect::<Vec<_>>().join(" "), 160));
        Liga {
            // `42,0` e `000042` são o 42 que a planilha mexeu.
            codigo: p("codigo").map(limpa_codigo).filter(|c| !c.is_empty()),
            cpf: p("cpf").map(|v| com_zeros(v, 11, 2)).filter(|c| nucleo::registros::cpf_certo(c)),
            nome,
            nascimento: p("nascimento").and_then(dia_e_hora).map(|x| x.0),
            telefone: p("telefone").map(numeros).filter(|t| t.len() >= 8),
        }
    }

    pub fn le(&self, celulas: &[String], agora: PrimitiveDateTime) -> Lida {
        let mut l = Lida { liga: self.liga(celulas), ..Lida::default() };
        match self.tipo.as_str() {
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
        let texto_solto: Vec<String> = soltas.drain(..).map(|(c, v)| format!("{c}: {v}")).collect();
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
        let proprios = ["codigo", "sobrenome", "alergias", "remedios", "paciente"];
        let mapa: Vec<_> = self.mapa.iter().map(|c| c.filter(|c| !proprios.contains(&c.campo.id))).collect();
        let limpas: Vec<String> =
            celulas.iter().map(|v| if vazio(v) { String::new() } else { v.clone() }).collect();
        let x = entende(&self.tipo, &mapa, &limpas);
        (l.dados, l.erro, l.avisos) = (x.dados, x.erro, x.avisos);
        l.sobra = self.soltas(celulas);
        for i in x.sobra {
            l.sobra.push((self.nome_da(i), legivel(&celulas[i])));
        }
        // Dois telefones na mesma célula: o primeiro vira o telefone, e a célula inteira fica na anotação.
        for (i, c) in self.mapa.iter().enumerate().filter_map(|(i, c)| c.map(|c| (i, c))) {
            let v = celulas.get(i).map_or("", |v| v.trim());
            if c.campo.tipo == crate::campos::Tipo::Telefone
                && v.contains(['/', ';', ','])
                && !l.sobra.iter().any(|s| s.0 == c.campo.nome)
            {
                l.sobra.push((self.nome_da(i), v.to_owned()));
            }
        }
        if let (Some(s), Some(n)) =
            (self.pega("sobrenome", celulas), l.dados.get("nome").and_then(Value::as_str))
        {
            let n = corta(&format!("{n} {s}"), 160);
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
        self.de_saude(celulas, l);
    }

    /// Alergia, remédio em uso e o que pode ser alergia, venha da coluna que vier.
    fn de_saude(&self, celulas: &[String], l: &mut Lida) {
        // O recado da recepção é lido no balcão: o que tem cara de saúde sai dele e vai para quem atende.
        if let Some(i) = self.mapa.iter().position(|c| c.is_some_and(|c| c.campo.id == "observacao"))
            && let Some(v) = l.dados.get("observacao").and_then(Value::as_str)
            && e_de_saude(&self.nome_da(i), v)
        {
            l.sobra.push((self.nome_da(i), v.to_owned()));
            l.dados.remove("observacao");
        }
        let mut talvez: Vec<(String, String)> = vec![];
        let mut ve = |coluna: &str, onde: &str, v: &str| {
            for s in talvez_alergia(coluna, v) {
                if talvez.len() < 20 && !talvez.iter().any(|t| limpo(&t.0) == limpo(&s)) {
                    let porque =
                        format!("Pode ser alergia, confira. Em \"{onde}\": {}", v.replace('\n', " "));
                    talvez.push((s, corta(&porque, 300)));
                }
            }
        };
        for (c, v) in &l.sobra {
            ve(c, c, v);
        }
        for campo in ["conheceu", "complemento"] {
            if let Some(v) = l.dados.get(campo).and_then(Value::as_str) {
                ve("", campo, v);
            }
        }
        if let Some(a) = self.pega_todas("alergias", celulas) {
            if so_sim(&a) {
                ve("Alergias", "Alergias", &a);
            }
            le_alergias(&a, &mut l.dados, &mut l.sobra);
        }
        if let Some(r) = self.pega_todas("remedios", celulas) {
            ve("", "Remédios em uso", &r);
            le_remedios(&r, &mut l.dados, &mut l.sobra);
        }
        let certas: Vec<String> = l
            .dados
            .get("alergias")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|a| a.as_str().map(limpo))
            .collect();
        talvez.retain(|t| !certas.contains(&limpo(&t.0)));
        if !talvez.is_empty() {
            let t: Vec<Value> =
                talvez.into_iter().map(|(s, r)| json!({ "substancia": s, "reacao": r })).collect();
            l.dados.insert("talvez".into(), json!(t));
        }
    }

    fn alergia(&self, celulas: &[String], l: &mut Lida) {
        let Some(s) = self.pega("substancia", celulas) else {
            l.erro = Some("Falta dizer a quê é a alergia.".into());
            return;
        };
        le_alergias(s, &mut l.dados, &mut l.sobra);
        l.sobra.extend(self.soltas(celulas));
        if let Some(r) = self.pega("reacao", celulas) {
            l.dados.insert("reacao".into(), json!(corta(&legivel(r), 300)));
        }
        let g = self.pega("gravidade", celulas).map(limpo).unwrap_or_default();
        let g = match g.split(' ').next().unwrap_or("") {
            "leve" | "baixa" | "mild" => "leve",
            "moderada" | "media" | "moderate" => "moderada",
            "grave" | "alta" | "severa" | "gravissima" | "severe" => "grave",
            _ => "desconhecida",
        };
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
        let mut nota: Vec<String> = p("nota").map(legivel).into_iter().collect();
        nota.extend(self.soltas(celulas).into_iter().map(|(c, v)| format!("{c}: {v}")));
        let nota = nota.join("\n");
        if !nota.is_empty() {
            l.dados.insert("nota".into(), json!(corta(&nota, 500)));
            if nota.chars().count() > 500 {
                l.sobra.push((format!("Observação do horário de {}", p("dia").unwrap_or("")), nota));
            }
        }
        // "00:30" é meia hora, não meia-noite e meia.
        let dura = p("duracao").and_then(|d| match d.contains(':') {
            true => hora(d).map(|(h, m)| i32::from(h) * 60 + i32::from(m)),
            false => numeros(d).parse().ok(),
        });
        if let Some(d) = dura.filter(|d| (5..=720).contains(d)) {
            l.dados.insert("duracao".into(), json!(d));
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
        let mut desc: Vec<String> =
            [p("descricao"), p("fornecedor")].into_iter().flatten().map(legivel).collect();
        if desc.is_empty() {
            desc.push(
                if e_saida { "Despesa do sistema antigo" } else { "Recebimento do sistema antigo" }.into(),
            );
        }
        if forma.is_none() {
            desc.extend(p("forma").map(legivel));
        }
        let mut soltas = self.soltas(celulas);
        soltas.extend(p("numero").map(|n| ("Número".into(), n.to_owned())));
        let desc = desc.join(", ").replace('\n', " ");
        let inteira =
            soltas.iter().fold(desc.clone(), |d, (c, v)| format!("{d}, {c}: {}", v.replace('\n', " ")));
        let cabe = inteira.chars().count() <= 200;
        if !cabe {
            soltas.insert(0, ("Descrição".into(), desc.clone()));
            l.sobra = vec![(
                format!("Lançamento de {}", escreve_dia(base)),
                soltas.iter().map(|(c, v)| format!("{c}: {v}")).collect::<Vec<_>>().join("; "),
            )];
        }
        l.dados.insert("descricao".into(), json!(corta(if cabe { &inteira } else { &desc }, 200)));
        let cat = p("categoria").map(|c| corta(&legivel(c), 40)).filter(|c| c.chars().count() >= 2);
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

/// A célula de alergias da ficha. "Nega alergias" não é alergia, e "dipirona, iodo" são duas.
pub fn le_alergias(escrito: &str, dados: &mut Map<String, Value>, sobra: &mut Vec<(String, String)>) {
    let escrito = legivel(escrito);
    let mut achadas: Vec<String> = vec![];
    for a in escrito.split([',', ';', '\n', '/']).map(|a| a.trim().trim_matches('.').trim()) {
        if a.chars().count() < 2 || nega(a) || so_sim(a) {
            continue;
        }
        achadas.push(corta(&substancia(a), 120));
    }
    let certas =
        achadas.len() == escrito.split([',', ';', '\n', '/']).filter(|a| !a.trim().is_empty()).count();
    if !certas || achadas.iter().any(|a| a.ends_with("...")) {
        sobra.push(("Alergias".into(), escrito));
    }
    if !achadas.is_empty() {
        dados.insert("alergias".into(), json!(achadas));
    }
}
/// A célula de remédios em uso. "Nenhum" não é remédio, e o pedaço que fala de alergia ou de proibição também não: ficam
/// escritos, e quem atende confere.
pub fn le_remedios(escrito: &str, dados: &mut Map<String, Value>, sobra: &mut Vec<(String, String)>) {
    let escrito = legivel(escrito);
    let usa: Vec<&str> = if talvez_alergia("", &escrito).is_empty() {
        vec![escrito.as_str()]
    } else {
        escrito
            .split([';', '\n', '.', ','])
            .map(str::trim)
            .filter(|p| talvez_alergia("", p).is_empty())
            .collect()
    };
    let usa: Vec<&str> = usa.into_iter().filter(|p| !p.is_empty() && !nega(p) && !so_sim(p)).collect();
    let usa = usa.join("; ");
    if usa != escrito {
        sobra.push(("Remédios em uso".into(), escrito.clone()));
    }
    if !usa.is_empty() {
        dados.insert("remedios".into(), json!(usa));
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

/// O dado do cadastro que não tem campo, separado do que é de saúde: o primeiro a recepção lê, o segundo não.
pub fn anotacoes_da_ficha(sobra: &[(String, String)]) -> Vec<Escrito> {
    let junta = |de_saude: bool| {
        let t: Vec<String> = sobra
            .iter()
            .filter(|s| e_de_saude(&s.0, &s.1) == de_saude)
            .map(|(c, v)| format!("{c}: {v}"))
            .collect();
        (!t.is_empty()).then(|| Escrito {
            tipo: if de_saude { "anotacao" } else { "cadastro" },
            quando: None,
            quando_texto: None,
            autor: None,
            titulo: Some("Trouxe do outro sistema".into()),
            texto: t.join("\n"),
        })
    };
    [junta(false), junta(true)].into_iter().flatten().collect()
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
                como: None,
                cuidado: None,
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
        let a = anotacoes_da_ficha(&l.sobra);
        assert_eq!(a[0].texto, "Time: Santos\nCPF: 191\nFone: (11) 90000-0000 / 3333-4444");
        assert_eq!(a[1].texto, "Doença prévia: Asma\nAlergias: Dipirona; nega iodo");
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
