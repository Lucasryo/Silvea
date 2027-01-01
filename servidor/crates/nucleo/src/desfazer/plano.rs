//! O que volta junto, se pode, e a prova: o banco tenta de verdade antes de prometer.

use std::{collections::HashMap, sync::Arc};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sqlx::{FromRow, types::Json};
use time::OffsetDateTime;
use uuid::Uuid;

use super::{Acao, Motor, Peso, feito, frases, frases::Nomes, pode_fazer};
use crate::{Erro, Permissao, Resposta, Sessao, banco::Tx, erro::FICHA_TEM_DONA, permissao::Cargo};

/// Cadeia maior que isto não é um engano para voltar com um toque.
const CADEIA: usize = 40;

/// Uma linha do banco, com tudo o que o plano mudou nela já somado.
#[derive(Debug, Clone, Deserialize)]
pub struct Linha {
    pub tabela: String,
    pub chave: String,
    /// Nasceu no plano: voltar é deixar de existir, ou de valer.
    pub nasceu: bool,
    /// Foi apagada no plano: voltar é existir de novo.
    pub sumiu: bool,
    pub antes: Map<String, Value>,
    pub depois: Map<String, Value>,
    pub atual: Option<Map<String, Value>>,
}

#[derive(Debug, Clone, FromRow)]
pub struct UmPasso {
    pub id: Uuid,
    pub quando: OffsetDateTime,
    /// `21/12 às 10:20`, na hora da clínica.
    pub hora: String,
    pub e_hoje: bool,
    pub usuario_id: Option<Uuid>,
    pub quem: Option<String>,
    pub acao: String,
    pub alvo: String,
    pub alvo_id: Option<Uuid>,
    /// O paciente, ou a coisa em que se mexeu.
    pub de_que: Option<String>,
    /// Preenchido quando `de_que` é o paciente.
    pub paciente: Option<String>,
    /// Quanto, quando o passo é do caixa.
    pub valor: Option<i64>,
    pub compromisso_id: Option<Uuid>,
    pub desfaz: Option<Uuid>,
    pub refaz: Option<Uuid>,
    pub previa: Option<String>,
    pub desfeito_por: Option<Uuid>,
    pub desfeito_hora: Option<String>,
    pub desfeito_quem: Option<String>,
}

/// O que uma área enxerga para dar a opinião dela.
#[derive(Debug, Default)]
pub struct Plano {
    /// O pedido vem primeiro; depois, o que precisa voltar com ele.
    pub passos: Vec<UmPasso>,
    pub linhas: Vec<Linha>,
    pub refaz: bool,
    /// O lugar novo que a pessoa escolheu, quando o antigo está ocupado.
    pub em: Option<Value>,
}

impl Plano {
    #[must_use]
    pub fn tem(&self, alvo: &str, acao: &str) -> bool {
        self.passos.iter().any(|p| p.alvo == alvo && p.acao == acao)
    }
    pub fn da<'a>(&'a self, tabela: &'a str) -> impl Iterator<Item = &'a Linha> {
        self.linhas.iter().filter(move |l| l.tabela == tabela)
    }
    /// O que a pessoa escolheu para esta linha.
    #[must_use]
    pub fn lugar(&self, tabela: &str, chave: &str) -> Map<String, Value> {
        let em = self.em.as_ref().and_then(|e| e.get(tabela)?.get(chave)?.as_object().cloned());
        em.unwrap_or_default()
    }
}

/// `em` vem da tela e vai para o banco: só passa linha do plano e coluna que a área abriu.
fn so_o_lugar(motor: &Motor, linhas: &[Linha], em: &Value) -> Value {
    let mut limpo = json!({});
    for l in linhas {
        let Some(v) = em.get(&l.tabela).and_then(|t| t.get(&l.chave)?.as_object()) else { continue };
        let abertas = motor.tabela(&l.tabela).map(|t| t.lugar).unwrap_or_default();
        let v: Map<String, Value> = v
            .iter()
            .filter(|(k, _)| abertas.contains(&k.as_str()))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        limpo[&l.tabela][&l.chave] = Value::Object(v);
    }
    limpo
}

#[derive(Debug, Clone, Serialize)]
pub struct Opcao {
    /// O que mandar de volta em `em`.
    pub em: Value,
    pub texto: String,
}

/// O que a tela oferece no lugar de um botão que não pode ser apertado.
#[derive(Debug, Clone, Serialize)]
pub struct NoLugar {
    pub texto: String,
    pub acao: String,
    pub id: Option<Uuid>,
    pub opcoes: Vec<Opcao>,
}

impl NoLugar {
    #[must_use]
    pub fn novo(texto: impl Into<String>, acao: impl Into<String>, id: Option<Uuid>) -> Self {
        Self { texto: texto.into(), acao: acao.into(), id, opcoes: vec![] }
    }
}

#[derive(Debug, Clone)]
pub struct Barra {
    pub porque: String,
    pub no_lugar: Option<NoLugar>,
}

impl Barra {
    #[must_use]
    pub fn nova(porque: impl Into<String>, no_lugar: Option<NoLugar>) -> Self {
        Self { porque: porque.into(), no_lugar }
    }
}

/// A opinião de uma área sobre o plano.
#[derive(Debug, Default)]
pub struct Olhar {
    pub barra: Option<Barra>,
    pub volta: Vec<String>,
    pub fica: Vec<String>,
}

/// O que o banco respondeu quando não deixou.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Recusa {
    pub ok: bool,
    #[serde(default)]
    pub estado: Option<String>,
    #[serde(default)]
    pub regra: Option<String>,
    #[serde(default)]
    pub tabela: Option<String>,
    #[serde(default)]
    pub coluna: Option<String>,
    #[serde(default)]
    pub detalhe: Option<String>,
    #[serde(default)]
    pub eventos: Vec<EventoDoBanco>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct EventoDoBanco {
    pub tipo: String,
    pub id: Uuid,
    pub versao: i32,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub(super) struct Pede {
    pub motivo: bool,
    pub pin: bool,
}

impl Pede {
    fn de(p: Peso) -> Self {
        Self { motivo: p >= Peso::Motivo, pin: p == Peso::Forte }
    }
}

#[derive(Debug, Clone, Serialize)]
pub(super) struct Junto {
    pub id: Uuid,
    pub frase: String,
    pub obrigatorio: bool,
    /// Falso só no que é opcional e não daria certo, com o porquê.
    pub pode: bool,
    pub por_que_nao: Option<String>,
    pub pede: Pede,
    #[serde(skip)]
    pub peso: Peso,
    /// O que este item traz com ele.
    #[serde(skip)]
    pub passos: Vec<Uuid>,
}

#[derive(Debug, Clone, Serialize)]
pub(super) struct Previa {
    pub versao: String,
    pub titulo: String,
    /// De que tipo de coisa é o passo: a tela escolhe por ele os motivos comuns.
    pub alvo: String,
    pub quem: Option<String>,
    pub quando: String,
    pub peso: Peso,
    pub pode: bool,
    pub por_que_nao: Option<String>,
    pub no_lugar: Option<NoLugar>,
    pub volta: Vec<String>,
    pub fica: Vec<String>,
    pub junto: Vec<Junto>,
    pub pede: Pede,
}

const PASSO: &str = "select p.id, p.quando, to_char(p.quando at time zone $2, 'DD/MM \"às\" HH24:MI') as hora, \
    (p.quando at time zone $2)::date = (now() at time zone $2)::date as e_hoje, p.usuario_id, \
    coalesce(u.nome, case when p.usuario_id is null and p.alvo = 'caixa' and p.acao = 'confirmou' then 'Banco da clínica' end) as quem, \
    p.acao, p.alvo, p.alvo_id, case when p.alvo = 'repasse' then null else coalesce(c.nome_social, c.nome, case p.alvo \
        when 'estoque' then (select i.nome from estoque_itens i where i.id = p.alvo_id) \
        when 'sala' then (select i.nome from salas i where i.id = p.alvo_id) \
        when 'tipo' then (select i.nome from tipos_atendimento i where i.id = p.alvo_id) \
        when 'equipamento' then (select i.nome from equipamentos i where i.id = p.alvo_id) \
        when 'procedimento' then (select i.nome from procedimentos i where i.id = p.alvo_id) \
        when 'profissional' then (select i.nome from profissionais i where i.id = p.alvo_id) \
        when 'usuario' then (select i.nome from usuarios i where i.id = p.alvo_id) \
        when 'caixa' then (select i.descricao from lancamentos i where i.id = p.alvo_id) \
        when 'extrato' then (select i.nome from extrato_cargas i where i.id = p.alvo_id) \
        when 'convenio' then (select i.nome from convenios i where i.id = p.alvo_id) \
        when 'pacote_vendido' then (select i.nome from pacotes i where i.id = p.alvo_id) \
        when 'canal' then (select i.nome from canais i where i.id = p.alvo_id and not i.direta) \
        when 'recado' then (select i.nome from recados r join canais i on i.id = r.canal_id where r.id = p.alvo_id and not i.direta) \
        when 'tarefa' then (select case when length(i.texto) > 60 then rtrim(left(i.texto, 57)) || '...' else i.texto end from tarefas i where i.id = p.alvo_id) \
        when 'mural' then (select i.titulo from mural i where i.id = p.alvo_id) \
        when 'motivo' then (select i.nome from motivos i where i.id = p.alvo_id) \
        when 'aparelho' then (select i.nome from vig_aparelhos i where i.id = p.alvo_id) \
        when 'leitura' then (select i.nome from vig_leituras l join vig_aparelhos i on i.id = l.aparelho_id where l.id = p.alvo_id) \
        when 'ocorrencia' then (select case when length(i.o_que) > 60 then rtrim(left(i.o_que, 57)) || '...' else i.o_que end from vig_ocorrencias i where i.id = p.alvo_id) \
        when 'ciclo' then (select 'lote ' || i.numero from vig_ciclos i where i.id = p.alvo_id) \
        when 'roteiro_respondido' then (select i.nome from vig_respostas i where i.id = p.alvo_id) \
        when 'empresa' then (select i.nome from empresas i where i.id = p.alvo_id) \
        when 'grupo' then (select i.nome from grupos i where i.id = p.alvo_id) \
        when 'tutor' then (select i.nome from tutores i where i.id = p.alvo_id) \
        when 'alimento' then (select i.nome from alimentos_da_clinica i where i.id = p.alvo_id) \
        when 'modelo_documento' then (select i.nome from modelos_documento i where i.id = p.alvo_id) end) end as de_que, \
    case when p.alvo = 'repasse' then null else coalesce(c.nome_social, c.nome) end as paciente, case when p.alvo = 'caixa' then (select i.valor from lancamentos i where i.id = p.alvo_id) end as valor, \
    p.compromisso_id, p.desfaz, p.refaz, \
    p.previa, p.desfeito_por, to_char(p.desfeito_em at time zone $2, 'DD/MM \"às\" HH24:MI') as desfeito_hora, \
    (select v.nome from passos d join usuarios v on v.id = d.usuario_id where d.id = p.desfeito_por) as desfeito_quem \
    from passos p left join usuarios u on u.id = p.usuario_id left join pacientes c on c.id = p.paciente_id";

async fn le(tx: &mut Tx, fuso: &str, ids: &[Uuid]) -> Resposta<Vec<UmPasso>> {
    let mut l: Vec<UmPasso> =
        sqlx::query_as(sqlx::AssertSqlSafe(format!("{PASSO} where p.id = any($1) order by p.id desc")))
            .bind(ids)
            .bind(fuso)
            .fetch_all(&mut **tx)
            .await?;
    // O pedido na frente, o resto do mais novo para o mais velho.
    if let Some(i) = l.iter().position(|p| Some(&p.id) == ids.first()) {
        let p = l.remove(i);
        l.insert(0, p);
    }
    Ok(l)
}

async fn cadeia(tx: &mut Tx, ids: &[Uuid]) -> Resposta<Vec<Uuid>> {
    Ok(sqlx::query_scalar("select passos_depois($1)").bind(ids).fetch_one(&mut **tx).await?)
}

#[derive(Deserialize)]
struct Retrato {
    foto: String,
    linhas: Vec<Linha>,
}

/// Tudo decidido, menos a tentativa.
pub(super) struct Pensado {
    pub previa: Previa,
    /// O que o banco vai desfazer sempre.
    pub obrigatorios: Vec<Uuid>,
    /// Os passos que ficam marcados como desfeitos (ou refeitos).
    pub marca: Vec<Uuid>,
    pub plano: Plano,
}

fn resumo(partes: &[&str]) -> String {
    use sha2::{Digest, Sha256};
    let h = Sha256::digest(partes.join("|").as_bytes());
    h.iter().take(12).fold(String::new(), |mut s, b| {
        use std::fmt::Write as _;
        let _ = write!(s, "{b:02x}");
        s
    })
}

fn titulo(motor: &Motor, p: &UmPasso) -> String {
    let t = motor.acao(&p.alvo, &p.acao).map_or("Mudança", |a| a.titulo);
    match &p.de_que {
        Some(n) => format!("{t}, {n}"),
        None => t.to_owned(),
    }
}

fn frase_do_junto(motor: &Motor, s: &Sessao, p: &UmPasso) -> String {
    let por = p.quem.as_deref().unwrap_or("paciente, pelo celular");
    let titulo = match motor.acao(&p.alvo, &p.acao) {
        Some(a) if do_prontuario(a, s) => "Registro no prontuário",
        Some(a) => a.titulo,
        None => "Mudança",
    };
    format!("{titulo}, em {}, por {por}", p.hora)
}

/// O nome da ação já conta algo de saúde ("Alergia registrada"), e esta pessoa não lê prontuário. O que a enfermagem
/// registra também é saúde.
fn do_prontuario(a: &Acao, s: &Sessao) -> bool {
    use Permissao::{ChecarInfusao, EditarProntuario, Prescrever, VerProntuario};
    !s.permissoes.tem(VerProntuario)
        && !pode_fazer(a, s)
        && a.exige.iter().all(|p| matches!(p, VerProntuario | EditarProntuario | Prescrever | ChecarInfusao))
}

/// Com o valor na frente, para quem cuida do dinheiro saber o que está marcando.
fn frase_da_escolha(motor: &Motor, s: &Sessao, p: &UmPasso) -> String {
    let frase = frase_do_junto(motor, s, p);
    match p.valor.filter(|_| motor.acao(&p.alvo, &p.acao).is_some_and(|a| pode_fazer(a, s))) {
        Some(v) => format!("{}. {frase}", frases::brl(v)),
        None => frase,
    }
}

/// Quem fez volta o próprio passo no mesmo dia. O do paciente, pelo celular, quem cuida disso volta no dia.
fn meu(p: &UmPasso, s: &Sessao) -> bool {
    p.e_hoje && p.usuario_id.is_none_or(|u| u == s.usuario)
}

/// Monta o plano. Com `prende`, segura os passos até o fim da transação: dois cliques entram em fila.
///
/// # Errors
/// Quando o passo não existe ou a pessoa não pode nem fazer o que ele fez.
pub(super) async fn pensa(
    tx: &mut Tx,
    s: &Sessao,
    motor: &Arc<Motor>,
    id: Uuid,
    refaz: bool,
    em: Option<Value>,
    prende: bool,
) -> Resposta<Pensado> {
    let fuso = &s.clinica.fuso;
    if prende {
        sqlx::query("select 1 from passos where id = $1 for update").bind(id).execute(&mut **tx).await?;
    }
    let base = le(tx, fuso, &[id]).await?.into_iter().next().ok_or(Erro::NaoEncontrado)?;
    let acao = motor.acao(&base.alvo, &base.acao);
    // Um passo que é a volta de outro vale o que vale o primeiro: a permissão é a de quem fez aquele, antes de dizer nome
    // ou assunto.
    let mut origem_dele = base.desfaz.or(base.refaz);
    let mut pode = acao.is_some_and(|a| pode_fazer(a, s));
    while let Some(o) = origem_dele {
        let passo = le(tx, fuso, &[o]).await?.into_iter().next().ok_or(Erro::NaoEncontrado)?;
        pode = motor.acao(&passo.alvo, &passo.acao).is_some_and(|a| pode_fazer(a, s));
        origem_dele = passo.desfaz.or(passo.refaz);
    }
    if !pode {
        return Err(Erro::SemAcesso);
    }
    let mut barra: Option<Barra> = None;
    let mut para = |b: Barra| {
        barra.get_or_insert(b);
    };
    // Todo passo nasce de uma linha que mudou. Sem nenhuma, ela já saiu pelo prazo de guarda, e não há o que repor.
    let guardado: bool = sqlx::query_scalar("select exists (select from passo_linhas where passo_id = $1)")
        .bind(id)
        .fetch_one(&mut **tx)
        .await?;
    if !guardado {
        para(Barra::nova("Isto passou do prazo de desfazer, que é de dois anos. Corrija pela tela.", None));
    }
    if let Some(original) = base.desfaz.or(base.refaz) {
        let (texto, acao) = if base.desfaz.is_some() {
            ("Refazer o passo", "refazer")
        } else {
            ("Desfazer o passo", "desfazer")
        };
        para(Barra::nova("Este passo é a volta de outro.", Some(NoLugar::novo(texto, acao, Some(original)))));
    }

    // Refazer é desfazer o passo que desfez.
    let (origem, marca) = if refaz {
        match base.desfeito_por {
            Some(u) => {
                let foram: Vec<Uuid> =
                    sqlx::query_scalar("select id from passos where desfeito_por = $1 order by id desc")
                        .bind(u)
                        .fetch_all(&mut **tx)
                        .await?;
                (u, foram)
            }
            None => {
                para(Barra::nova("Este passo está valendo: não há o que refazer.", None));
                (id, vec![id])
            }
        }
    } else {
        if base.desfeito_por.is_some() {
            let por = base.desfeito_quem.as_deref().unwrap_or("outra pessoa");
            para(Barra::nova(
                format!("Isto já foi desfeito por {por} em {}.", base.desfeito_hora.as_deref().unwrap_or("")),
                Some(NoLugar::novo("Refazer", "refazer", Some(id))),
            ));
        }
        (id, vec![id])
    };

    let todos = cadeia(tx, &[origem]).await?;
    if todos.len() > CADEIA {
        para(Barra::nova(
            "Muita coisa aconteceu depois disto. Corrija pela tela, no que está errado hoje.",
            None,
        ));
    }
    let (passos, obrigatorios, marca) = if refaz {
        if todos.len() > 1 {
            para(Barra::nova(
                "Alguém mexeu depois que isto foi desfeito. Refazer passaria por cima.",
                Some(NoLugar::novo("Ver o que mudou", "ver_historia", base.alvo_id)),
            ));
        }
        let mut passos = le(tx, fuso, &marca).await?;
        if let Some(i) = passos.iter().position(|p| p.id == id) {
            let p = passos.remove(i);
            passos.insert(0, p);
        }
        (passos, vec![origem], marca)
    } else {
        let passos = le(tx, fuso, &todos).await?;
        (passos, todos.clone(), todos)
    };

    let mut peso = Peso::Leve;
    // Só se manda pedir à gerência o que ela alcança inteiro: o prontuário e o que já saiu assinado, não.
    let da_casa = Cargo::Gerencia.padrao();
    let gerencia = passos
        .iter()
        .filter_map(|p| motor.acao(&p.alvo, &p.acao))
        .all(|a| a.nao.is_none() && (a.exige.is_empty() || a.exige.iter().any(|p| da_casa.tem(*p))));
    let mut so_quem_fez = None;
    for p in &passos {
        let Some(a) = motor.acao(&p.alvo, &p.acao) else {
            if p.desfaz.is_none() && p.refaz.is_none() {
                para(Barra::nova("Este passo não tem volta registrada.", None));
            }
            continue;
        };
        peso = peso.max(a.peso);
        if let Some(n) = a.nao.filter(|_| !do_prontuario(a, s)) {
            let porque = if p.id == id {
                n.porque.to_owned()
            } else {
                format!("Depois disto veio: {}. {}", frase_do_junto(motor, s, p), n.porque)
            };
            para(Barra::nova(porque, Some(NoLugar::novo(n.no_lugar, n.acao, p.alvo_id))));
        }
        if !pode_fazer(a, s) {
            para(Barra::nova(
                format!(
                    "Depois disto veio: {}. Seu acesso não inclui essa parte.",
                    frase_do_junto(motor, s, p)
                ),
                None,
            ));
        }
        if !meu(p, s) && !s.permissoes.tem(Permissao::DesfazerDosOutros) {
            let por = p.quem.as_deref().unwrap_or("outra pessoa");
            if !gerencia {
                // Fica por último: se o passo tem outro caminho, é esse que se diz.
                so_quem_fez.get_or_insert_with(|| {
                    if p.id == id {
                        format!("Isto foi feito por {por} em {}. Só quem fez desfaz, e no mesmo dia.", p.hora)
                    } else {
                        let veio = frase_do_junto(motor, s, p);
                        format!("Depois disto veio: {veio}. Só quem fez desfaz essa parte, e no mesmo dia.")
                    }
                });
                continue;
            }
            let porque = if p.id == id {
                format!(
                    "Isto foi feito por {por} em {}. Quem fez desfaz no mesmo dia; depois, a gerência.",
                    p.hora
                )
            } else {
                format!(
                    "Depois disto veio: {}. Quem pode voltar essa parte é a gerência.",
                    frase_do_junto(motor, s, p)
                )
            };
            para(Barra::nova(porque, Some(NoLugar::novo("Pedir à gerência", "pedir", Some(id)))));
        }
    }
    if let Some(porque) = so_quem_fez {
        para(Barra::nova(porque, None));
    }

    let retrato: Json<Retrato> =
        sqlx::query_scalar("select retrato_dos_passos($1)").bind(&obrigatorios).fetch_one(&mut **tx).await?;
    let Retrato { foto, linhas } = retrato.0;
    let nomes = Nomes::busca(tx, fuso, &linhas).await?;
    let em = em.map(|e| so_o_lugar(motor, &linhas, &e));
    let plano = Plano { passos, linhas, refaz, em };
    let mut volta = frases::conta(motor, &plano.linhas, &nomes);
    let mut fica: Vec<String> = Vec::new();
    for f in plano.passos.iter().filter_map(|p| motor.acao(&p.alvo, &p.acao)).flat_map(|a| a.fica) {
        if !refaz && !fica.iter().any(|x| x == f) {
            fica.push((*f).to_owned());
        }
    }
    for olha in motor.areas.iter().filter_map(|a| a.olha) {
        let o = olha(tx, s, &plano).await?;
        volta.extend(o.volta);
        fica.extend(o.fica);
        if let Some(b) = o.barra {
            para(b);
        }
    }
    // Já barrado, e o que voltaria também conta: "A alergia sai da ficha" diz o que a pessoa não pode ler.
    if plano.passos.iter().filter_map(|p| motor.acao(&p.alvo, &p.acao)).any(|a| do_prontuario(a, s)) {
        volta.clear();
        fica.clear();
    }

    let mut junto: Vec<Junto> = plano
        .passos
        .iter()
        .skip(1)
        .map(|p| {
            let peso = motor.acao(&p.alvo, &p.acao).map_or(Peso::Leve, |a| a.peso);
            Junto {
                id: p.id,
                frase: frase_do_junto(motor, s, p),
                obrigatorio: true,
                pode: true,
                por_que_nao: None,
                pede: Pede::de(peso),
                peso,
                passos: vec![],
            }
        })
        .collect();
    if !refaz && barra.is_none() {
        junto.extend(opcionais(tx, s, motor, &plano).await?);
    }
    let ids: Vec<String> =
        plano.passos.iter().map(|p| &p.id).chain(junto.iter().map(|j| &j.id)).map(Uuid::to_string).collect();
    let versao = resumo(&[&foto, &ids.join(","), if refaz { "refaz" } else { "desfaz" }]);
    let previa = Previa {
        versao,
        titulo: titulo(motor, &base),
        alvo: base.alvo.clone(),
        quem: base.quem.clone(),
        quando: base.hora.clone(),
        peso,
        pode: barra.is_none(),
        por_que_nao: barra.as_ref().map(|b| b.porque.clone()),
        no_lugar: barra.and_then(|b| b.no_lugar),
        volta,
        fica,
        junto,
        pede: Pede::de(peso),
    };
    Ok(Pensado { previa, obrigatorios, marca, plano })
}

/// O pagamento de quem chegou, a produção de quem foi atendido: a pessoa decide se volta junto.
async fn opcionais(tx: &mut Tx, s: &Sessao, motor: &Arc<Motor>, plano: &Plano) -> Resposta<Vec<Junto>> {
    let Some(base) = plano.passos.first() else { return Ok(vec![]) };
    let Some(sobre) = base.compromisso_id.or(base.alvo_id) else { return Ok(vec![]) };
    let quais: Vec<&str> = motor.acao(&base.alvo, &base.acao).map(|a| a.junto).unwrap_or_default().to_vec();
    if quais.is_empty() {
        return Ok(vec![]);
    }
    let ja: Vec<Uuid> = plano.passos.iter().map(|p| p.id).collect();
    let achados: Vec<Uuid> = sqlx::query_scalar(
        "select p.id from passo_sobre x join passos p on p.id = x.passo_id \
         where x.sobre = $1 and p.desfeito_por is null and p.desfaz is null and p.refaz is null \
           and p.alvo || '.' || p.acao = any($2) and p.id <> all($3) order by p.id desc limit 10",
    )
    .bind(sobre)
    .bind(quais)
    .bind(&ja)
    .fetch_all(&mut **tx)
    .await?;
    let mut sai: Vec<Junto> = vec![];
    for id in achados {
        if sai.iter().any(|j| j.passos.contains(&id)) {
            continue;
        }
        let com = cadeia(tx, &[id]).await?;
        if com.iter().any(|p| ja.contains(p)) {
            continue;
        }
        let passos = le(tx, &s.clinica.fuso, &com).await?;
        let Some(p) = passos.first() else { continue };
        let peso = passos
            .iter()
            .filter_map(|p| motor.acao(&p.alvo, &p.acao))
            .map(|a| a.peso)
            .max()
            .unwrap_or(Peso::Leve);
        let nega = passos.iter().find_map(|p| {
            let a = motor.acao(&p.alvo, &p.acao);
            if a.is_none_or(|a| !pode_fazer(a, s))
                || !(meu(p, s) || s.permissoes.tem(Permissao::DesfazerDosOutros))
            {
                Some("Quem cuida disso é outra pessoa.".to_owned())
            } else {
                a.and_then(|a| a.nao).map(|n| n.porque.to_owned())
            }
        });
        sai.push(Junto {
            id,
            frase: frase_da_escolha(motor, s, p),
            obrigatorio: false,
            pode: nega.is_none(),
            por_que_nao: nega,
            pede: Pede::de(peso),
            peso,
            passos: com,
        });
    }
    Ok(sai)
}

pub(super) async fn tenta(
    tx: &mut Tx,
    s: &Sessao,
    passos: &[Uuid],
    motivo: Option<&str>,
    em: Option<&Value>,
) -> Resposta<Recusa> {
    let r: Json<Recusa> = sqlx::query_scalar("select desfaz_passos($1, $2, $3, $4)")
        .bind(passos)
        .bind(s.usuario)
        .bind(motivo)
        .bind(em)
        .fetch_one(&mut **tx)
        .await?;
    Ok(r.0)
}

/// Traduz a recusa do banco. A área tenta primeiro, porque conhece o caminho.
pub(super) async fn explica(
    tx: &mut Tx,
    s: &Sessao,
    motor: &Motor,
    plano: &Plano,
    r: &Recusa,
) -> Resposta<Barra> {
    for f in motor.areas.iter().filter_map(|a| a.socorre) {
        if let Some(b) = f(tx, s, plano, r).await? {
            return Ok(b);
        }
    }
    let coisa = r.tabela.as_deref().and_then(|t| motor.tabela(t)).map_or("isto", |t| t.coisa);
    Ok(match (r.regra.as_deref(), r.estado.as_deref()) {
        (Some("mudou_depois"), _) => Barra::nova(
            format!("Alguém mudou {coisa} depois. Desfazer agora passaria por cima."),
            Some(NoLugar::novo(
                "Ver o que mudou",
                "ver_historia",
                plano.passos.first().and_then(|p| p.alvo_id),
            )),
        ),
        (Some("ficha_tem_dona"), _) => Barra::nova(FICHA_TEM_DONA, None),
        (Some("em_uso"), _) | (_, Some("23503")) => {
            Barra::nova(format!("Já há algo ligado depois disto, e {coisa} não pode sumir."), None)
        }
        (_, Some("23505" | "23P01")) => {
            Barra::nova("O lugar já foi ocupado por outra coisa igual. Não cabem as duas.", None)
        }
        _ => Barra::nova("As regras da clínica não deixam voltar isto agora.", None),
    })
}

/// A prévia inteira, com a tentativa. Quem chama devolve a transação.
pub(super) async fn previa(
    tx: &mut Tx,
    s: &Sessao,
    motor: &Arc<Motor>,
    id: Uuid,
    refaz: bool,
    em: Option<Value>,
) -> Resposta<Previa> {
    let mut p = pensa(tx, s, motor, id, refaz, em, false).await?;
    if !p.previa.pode {
        return Ok(p.previa);
    }
    let r = tenta(tx, s, &p.obrigatorios, Some("Prévia"), p.plano.em.as_ref()).await?;
    if !r.ok {
        let b = explica(tx, s, motor, &p.plano, &r).await?;
        p.previa.pode = false;
        p.previa.por_que_nao = Some(b.porque);
        p.previa.no_lugar = b.no_lugar;
        return Ok(p.previa);
    }
    for j in p.previa.junto.iter_mut().filter(|j| !j.obrigatorio && j.pode) {
        let r = tenta(tx, s, &j.passos, Some("Prévia"), None).await?;
        if !r.ok {
            let b = explica(tx, s, motor, &Plano::default(), &r).await?;
            j.pode = false;
            j.por_que_nao = Some(b.porque);
        }
    }
    Ok(p.previa)
}

/// Um item da história.
#[derive(Serialize)]
pub(super) struct NaLista {
    id: Uuid,
    #[serde(with = "time::serde::rfc3339")]
    quando: OffsetDateTime,
    hora: String,
    quem: Option<String>,
    titulo: String,
    /// O que mudou, de quanto para quanto. Nada quando o título já diz tudo.
    detalhe: Option<String>,
    alvo: String,
    alvo_id: Option<Uuid>,
    acao: String,
    peso: Option<Peso>,
    desfeito: Option<Value>,
    pode_desfazer: bool,
    pode_refazer: bool,
    /// Este passo é a volta (ou a ida de novo) daquele.
    desfaz: Option<Uuid>,
    refaz: Option<Uuid>,
}

pub(super) enum Filtro {
    Sobre(Uuid),
    De(Uuid),
    /// A clínica toda, para quem desfaz passo dos outros.
    Todos(Uuid),
}

pub(super) const PAGINA: usize = 30;

pub(super) async fn lista(
    tx: &mut Tx,
    s: &Sessao,
    motor: &Motor,
    f: &Filtro,
    cursor: Option<Uuid>,
) -> Resposta<(Vec<NaLista>, Option<Uuid>)> {
    // `p` é o passo; `o`, o original, quando ele é a volta de outro. Quem não vê um não vê o outro.
    let filtro = match f {
        Filtro::Sobre(_) => {
            // Quem se juntou a este cadastro conta a história dele também.
            "join (select distinct passo_id from passo_sobre where sobre = any(array( \
               select $3 union all select id from pacientes where junto_de = $3))) x on x.passo_id = p.id"
        }
        Filtro::De(_) => "and p.usuario_id = $3",
        Filtro::Todos(_) => "and p.clinica_id = $3",
    };
    let sql = match f {
        Filtro::Sobre(_) => format!("{PASSO} {filtro}"),
        Filtro::De(_) | Filtro::Todos(_) => format!("{PASSO} where true {filtro}"),
    };
    let liga = if matches!(f, Filtro::Sobre(_)) { "where" } else { "and" };
    // `case`, e não `coalesce`: com segurança por linha o Postgres não usa índice em filtro que tem `coalesce`.
    let sql = format!(
        "{sql} {liga} p.id < $1 and case when p.desfaz is null and p.refaz is null then p.alvo || '.' || p.acao \
            else (select o.alvo || '.' || o.acao from passos o where o.id = case when p.desfaz is null then p.refaz else p.desfaz end) end = any($4) \
         order by p.id desc limit {}",
        PAGINA + 1
    );
    let alvo = match f {
        Filtro::Sobre(a) | Filtro::De(a) | Filtro::Todos(a) => a,
    };
    let ve_paciente = s.permissoes.tem(Permissao::VerFichaPaciente);
    let mut l: Vec<UmPasso> = sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(cursor.unwrap_or(Uuid::max()))
        .bind(&s.clinica.fuso)
        .bind(alvo)
        .bind(motor.das_permissoes(s))
        .fetch_all(&mut **tx)
        .await?;
    let tem_mais = l.len() > PAGINA;
    l.truncate(PAGINA);
    let proximo = l.last().filter(|_| tem_mais).map(|p| p.id);
    let sem_nome = |mut p: UmPasso| {
        if !ve_paciente && p.paciente.is_some() {
            p.de_que = None;
        }
        p
    };
    let originais: Vec<Uuid> = l.iter().filter_map(|p| p.desfaz.or(p.refaz)).collect();
    // O título e o nome da ação do original: é ela que diz quem pode ler.
    let nomes: HashMap<Uuid, (String, String)> = if originais.is_empty() {
        HashMap::new()
    } else {
        let l = le(tx, &s.clinica.fuso, &originais).await?;
        l.into_iter()
            .map(sem_nome)
            .map(|p| (p.id, (titulo(motor, &p), format!("{}.{}", p.alvo, p.acao))))
            .collect()
    };
    let quais: Vec<(Uuid, String, Option<Uuid>)> = l
        .iter()
        .map(|p| {
            let do_original = p.desfaz.or(p.refaz).and_then(|o| nomes.get(&o)).map(|n| n.1.clone());
            (p.id, do_original.unwrap_or_else(|| format!("{}.{}", p.alvo, p.acao)), p.alvo_id)
        })
        .collect();
    let mut detalhes = feito::conta(tx, s, motor, &quais).await?;
    let itens = l
        .into_iter()
        .map(sem_nome)
        .map(|p| {
            let a = motor.acao(&p.alvo, &p.acao);
            let original = p.desfaz.or(p.refaz);
            let deixa = original.is_none()
                && a.is_some_and(|a| a.nao.is_none())
                && (meu(&p, s) || s.permissoes.tem(Permissao::DesfazerDosOutros));
            let titulo = match original.map(|o| nomes.get(&o).map(|n| n.0.clone()).unwrap_or_default()) {
                Some(t) if p.desfaz.is_some() => format!("Desfez: {t}"),
                Some(t) => format!("Refez: {t}"),
                None => titulo(motor, &p),
            };
            NaLista {
                id: p.id,
                quando: p.quando,
                hora: p.hora,
                quem: p.quem,
                titulo,
                detalhe: detalhes.remove(&p.id),
                alvo: p.alvo,
                alvo_id: p.alvo_id,
                acao: p.acao,
                peso: a.map(|a| a.peso),
                pode_desfazer: deixa && p.desfeito_por.is_none(),
                pode_refazer: deixa && p.desfeito_por.is_some(),
                desfeito: p
                    .desfeito_por
                    .map(|d| json!({ "por": p.desfeito_quem, "hora": p.desfeito_hora, "passo": d })),
                desfaz: p.desfaz,
                refaz: p.refaz,
            }
        })
        .collect();
    Ok((itens, proximo))
}
