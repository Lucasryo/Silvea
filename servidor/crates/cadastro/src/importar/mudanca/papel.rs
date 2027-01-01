//! A prova na tela e no papel, e a carta que pede os dados ao fornecedor antigo.

use assinatura::{Casa, papeis};
use axum::{Json, extract::State, response::Response};
use nucleo::{
    App, Erro, Resposta,
    banco::Tx,
    erro::{Busca, Caminho},
    sessao::Quem,
};
use papel::{
    Assinatura, Celula, Coluna, Formato, Linha, Numero, Par, Peca, Quadro, Relatorio, Secao, Texto, Tipo,
};
use serde::Deserialize;
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

use super::{rotas::pode, tipos};
use crate::comum::Hora;

struct Prova {
    fonte: String,
    situacao: String,
    pronta_em: Option<OffsetDateTime>,
    partes: Vec<Parte>,
    recusados: Vec<(String, String)>,
    quantos_recusados: i64,
    amostra: (i64, i64, i64),
}
#[derive(sqlx::FromRow)]
struct Parte {
    id: Uuid,
    tipo: String,
    arquivo: String,
    folha: String,
    total: i32,
    prova: Value,
}
impl Parte {
    fn n(&self, c: &str) -> i64 {
        self.prova.get(c).and_then(Value::as_i64).unwrap_or(0)
    }
    fn valor(&self, s: &str) -> i64 {
        self.prova.get("valor").and_then(|v| v.get(s)).and_then(Value::as_i64).unwrap_or(0)
    }
    /// Tudo que foi guardado foi aberto de novo e bateu.
    fn bate(&self) -> bool {
        self.n("olhadas") == self.n("entrou") && self.n("certas") == self.n("olhadas")
    }
}

async fn busca(tx: &mut Tx, id: Uuid) -> Resposta<Prova> {
    let (fonte, situacao, pronta_em): (String, String, Option<OffsetDateTime>) =
        sqlx::query_as("select fonte, situacao, pronta_em from mudancas where id = $1")
            .bind(id)
            .fetch_optional(&mut **tx)
            .await?
            .ok_or(Erro::NaoEncontrado)?;
    if !matches!(situacao.as_str(), "pronta" | "desfazendo" | "desfeita") {
        return Err(Erro::conflito("sem_prova", "A prova sai quando a mudança termina."));
    }
    let partes = sqlx::query_as(
        "select id, tipo, arquivo, folha, total, prova from importacoes where mudanca_id = $1 and total > 0 order by ordem, id",
    )
    .bind(id)
    .fetch_all(&mut **tx)
    .await?;
    let recusados = sqlx::query_as(
        "select caminho, coalesce(porque, '') from mudanca_arquivos where mudanca_id = $1 and situacao = 'recusado' order by caminho limit 500",
    )
    .bind(id)
    .fetch_all(&mut **tx)
    .await?;
    let quantos_recusados = sqlx::query_scalar(
        "select count(*) from mudanca_arquivos where mudanca_id = $1 and situacao = 'recusado'",
    )
    .bind(id)
    .fetch_one(&mut **tx)
    .await?;
    let amostra = sqlx::query_as(
        "select count(*), count(*) filter (where resposta = 'certo'), count(*) filter (where resposta = 'errado') from mudanca_amostra where mudanca_id = $1",
    )
    .bind(id)
    .fetch_one(&mut **tx)
    .await?;
    Ok(Prova { fonte, situacao, pronta_em, partes, recusados, quantos_recusados, amostra })
}

pub async fn prova(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    pode(&s)?;
    let mut tx = app.tx(&s).await?;
    let p = busca(&mut tx, id).await?;
    tx.commit().await?;
    let partes: Vec<Value> = p
        .partes
        .iter()
        .map(|x| {
            json!({
                "id": x.id, "tipo": x.tipo, "nome": tipos::nome(&x.tipo), "arquivo": x.arquivo, "folha": x.folha, "veio": x.total, "entrou": x.n("entrou"),
                "ja": x.n("ja"), "completou": x.n("completou"), "fora": x.n("fora"), "olhadas": x.n("olhadas"), "certas": x.n("certas"), "bate": x.bate(),
                "motivos": x.prova.get("motivos"), "valor": x.prova.get("valor"), "no_caixa": x.prova.get("no_caixa"),
            })
        })
        .collect();
    Ok(Json(json!({
        "fonte": p.fonte, "situacao": p.situacao, "pronta_em": p.pronta_em.map(Hora), "partes": partes,
        "recusados": p.recusados.iter().map(|r| json!({ "caminho": r.0, "porque": r.1 })).collect::<Vec<_>>(),
        "quantos_recusados": p.quantos_recusados,
        "amostra": { "quantas": p.amostra.0, "certas": p.amostra.1, "erradas": p.amostra.2 },
    })))
}

fn quadro(
    titulo: &str,
    nota: Option<&str>,
    colunas: Vec<Coluna>,
    linhas: Vec<Vec<Celula>>,
    total: Option<Vec<Celula>>,
) -> Quadro {
    Quadro { titulo: Some(titulo.into()), nota: nota.map(Into::into), colunas, linhas, total }
}

pub async fn prova_no_papel(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Response> {
    pode(&s)?;
    let mut tx = app.tx(&s).await?;
    let p = busca(&mut tx, id).await?;
    let casa = Casa::busca(&mut tx, &app, &s).await?.em(Formato::A4);
    tx.commit().await?;
    let soma = |t: &str, c: &str| p.partes.iter().filter(|x| x.tipo == t).map(|x| x.n(c)).sum::<i64>();
    let mut numeros = vec![];
    for (t, nome) in [
        ("pacientes", "Pacientes"),
        ("evolucoes", "Evoluções"),
        ("agenda", "Horários"),
        ("arquivos", "Fotos e PDF"),
    ] {
        let veio: i64 = p.partes.iter().filter(|x| x.tipo == t).map(|x| i64::from(x.total)).sum();
        if veio > 0 {
            let aqui = veio - soma(t, "fora");
            numeros.push(Numero {
                rotulo: nome.into(),
                valor: Celula::Inteiro(aqui),
                detalhe: Some(format!("De {} que vieram", papel::escrita::inteiro(veio))),
            });
        }
    }
    let col = |t: &str, k| Coluna::nova(t, k);
    let nome = |x: &Parte| {
        if x.folha.is_empty() { x.arquivo.clone() } else { format!("{}, {}", x.arquivo, x.folha) }
    };
    let n = Celula::Inteiro;
    let mut quadros = vec![quadro(
        "O que veio e o que está aqui",
        Some(
            "Conferidas são as linhas abertas de novo depois de guardadas, com o conteúdo igual ao do arquivo.",
        ),
        vec![
            col("Lista", Tipo::Texto),
            col("Arquivo", Tipo::Texto),
            col("Veio", Tipo::Numero),
            col("Entrou", Tipo::Numero),
            col("Já estava", Tipo::Numero),
            col("Completou", Tipo::Numero),
            col("Ficou fora", Tipo::Numero),
            col("Conferidas", Tipo::Numero),
        ],
        p.partes
            .iter()
            .map(|x| {
                vec![
                    tipos::nome(&x.tipo).into(),
                    Celula::Texto(nome(x)),
                    n(x.total.into()),
                    n(x.n("entrou")),
                    n(x.n("ja")),
                    n(x.n("completou")),
                    n(x.n("fora")),
                    n(x.n("certas")),
                ]
            })
            .collect(),
        None,
    )];
    let dinheiro: Vec<&Parte> = p.partes.iter().filter(|x| x.tipo == "financeiro").collect();
    if !dinheiro.is_empty() {
        let r = Celula::Dinheiro;
        quadros.push(quadro(
            "Valores somados",
            None,
            vec![
                col("Arquivo", Tipo::Texto),
                col("Veio", Tipo::Numero),
                col("Entrou", Tipo::Numero),
                col("Já estava", Tipo::Numero),
                col("Ficou fora", Tipo::Numero),
                col("Somado no caixa", Tipo::Numero),
            ],
            dinheiro
                .iter()
                .map(|x| {
                    let (e, j, f) =
                        (x.valor("entrou"), x.valor("repete") + x.valor("completou"), x.valor("erro"));
                    vec![Celula::Texto(nome(x)), r(e + j + f), r(e), r(j), r(f), r(x.n("no_caixa"))]
                })
                .collect(),
            None,
        ));
    }
    let fora: Vec<Vec<Celula>> = p
        .partes
        .iter()
        .flat_map(|x| {
            x.prova.get("motivos").and_then(Value::as_array).into_iter().flatten().map(move |m| {
                vec![
                    tipos::nome(&x.tipo).into(),
                    Celula::Texto(m["porque"].as_str().unwrap_or("").to_owned()),
                    Celula::Inteiro(m["quantas"].as_i64().unwrap_or(0)),
                ]
            })
        })
        .collect();
    if !fora.is_empty() {
        quadros.push(quadro(
            "O que ficou de fora, e por quê",
            Some("Cada linha continua guardada em Mudança, com o que estava escrito nela."),
            vec![col("Lista", Tipo::Texto), col("Motivo", Tipo::Texto), col("Linhas", Tipo::Numero)],
            fora,
            None,
        ));
    }
    if !p.recusados.is_empty() {
        let mais = p.quantos_recusados - p.recusados.len() as i64;
        quadros.push(quadro(
            "Arquivos que não entraram",
            (mais > 0).then(|| format!("Mais {mais} na tela da mudança.")).as_deref(),
            vec![col("Arquivo", Tipo::Texto), col("Motivo", Tipo::Texto)],
            p.recusados
                .iter()
                .map(|r| vec![Celula::Texto(r.0.clone()), Celula::Texto(r.1.clone())])
                .collect(),
            None,
        ));
    }
    let (quantas, certas, erradas) = p.amostra;
    let olhar = if certas + erradas == 0 {
        format!("{quantas} pessoas sorteadas. Ninguém respondeu ainda.")
    } else {
        format!(
            "{quantas} pessoas sorteadas e comparadas com a ficha: {certas} certas, {erradas} com algo errado, {} sem resposta.",
            quantas - certas - erradas
        )
    };
    let quando = p.pronta_em.map(|d| {
        let d = d.to_offset(casa.agora.offset());
        format!(
            "Terminou em {:02}/{:02}/{}, às {:02}:{:02}",
            d.day(),
            u8::from(d.month()),
            d.year(),
            d.hour(),
            d.minute()
        )
    });
    let tem = |c: &str| p.partes.iter().map(|x| x.n(c)).sum::<i64>();
    let peca = Peca::Relatorio(Relatorio {
        titulo: "Prova da mudança".into(),
        periodo: quando,
        filtros: vec![Par::novo("Veio de", &p.fonte)],
        numeros,
        quadros,
        definicoes: [
            Some(Par::novo(
                "Conferência por amostra",
                if quantas == 0 { "Sem pessoas para sortear.".to_owned() } else { olhar },
            )),
            (tem("ja") > 0).then(|| {
                Par::novo(
                    "Já estava",
                    "Linha igual a outra, ou a uma que já estava na ficha. Não entrou duas vezes.",
                )
            }),
            (tem("completou") > 0).then(|| {
                Par::novo("Completou", "A pessoa já tinha ficha. Só o que faltava nela foi preenchido.")
            }),
        ]
        .into_iter()
        .flatten()
        .collect(),
        por: Some(s.nome.clone()),
    });
    Ok(papeis::resposta(casa.imprime(peca).await?, "prova-da-mudanca"))
}

#[derive(Deserialize)]
pub struct Pedido {
    fonte: Option<String>,
}

/// O pedido ao fornecedor antigo. Pede como quem decide sobre os dados, que é o que a clínica é na lei, e não promete direito
/// que não existe: a portabilidade da LGPD é do paciente, não da clínica.
pub async fn carta(State(app): State<App>, Quem(s): Quem, Busca(p): Busca<Pedido>) -> Resposta<Response> {
    pode(&s)?;
    let fonte: String = p.fonte.unwrap_or_default().chars().filter(|c| !c.is_control()).take(60).collect();
    let fonte =
        if fonte.trim().is_empty() { "Fornecedor do sistema".to_owned() } else { fonte.trim().to_owned() };
    let mut tx = app.tx(&s).await?;
    let casa = Casa::busca(&mut tx, &app, &s).await?.em(Formato::A4);
    tx.commit().await?;
    let sec = |t: &str, x: &str| Secao { titulo: t.into(), texto: x.into() };
    let peca = Peca::Texto(Texto {
        titulo: "Pedido de exportação dos dados".into(),
        resumo: Some(format!("Para: {fonte}")),
        paciente: None,
        profissional: None,
        texto: format!(
            "A {} usa o sistema de vocês para guardar o cadastro, a agenda, o prontuário e o financeiro dos seus pacientes. Estamos mudando de sistema e pedimos \
             a cópia completa desses dados, em arquivo que outro programa consiga abrir.",
            casa.timbre.nome
        ),
        secoes: vec![
            sec(
                "O que pedimos",
                "- Pacientes, com o código de cada um no sistema, CPF, nascimento, contatos, responsáveis e convênio.\n\
                 - Evoluções, anamneses e receitas, com a data, a hora e o nome de quem escreveu.\n\
                 - Alergias e medicamentos em uso.\n\
                 - Agenda, com os horários passados e os futuros.\n\
                 - Recebimentos e contas em aberto.\n\
                 - Fotos, exames e documentos, com uma lista que diga de qual paciente é cada arquivo.",
            ),
            sec(
                "Em que formato",
                "Planilha (XLSX ou CSV), JSON ou XML, com o código do paciente em todas as listas. Os arquivos podem vir num ZIP. PDF de cada ficha não substitui a \
                 lista: ele não pode ser lido por outro sistema.",
            ),
            sec(
                "Por que pedimos",
                "Pela Lei Geral de Proteção de Dados (Lei 13.709/2018, artigos 5º e 39), a clínica é a controladora destes dados, e quem fornece o sistema os trata \
                 seguindo as instruções dela. Este é o nosso pedido de cópia. A Lei 13.787/2018, artigo 6º, manda guardar o prontuário por pelo menos 20 anos \
                 depois do último registro, e essa guarda continua sendo nossa ao trocar de sistema.",
            ),
            sec(
                "Até quando",
                "Pedimos a resposta com a data de entrega e o contato de quem vai cuidar do pedido. Até recebermos e conferirmos a cópia, pedimos que nada seja \
                 apagado e que o nosso acesso continue aberto, conforme o contrato.",
            ),
        ],
        assinatura: Assinatura::AMao,
        assinam: vec![Linha { nome: Some(s.nome.clone()), papel: casa.timbre.nome.clone() }],
    });
    Ok(papeis::resposta(casa.imprime(peca).await?, "pedido-de-exportacao"))
}
