//! O que um passo mudou, contado para a frente: "Preço: R$ 100,00 para R$ 120,00". A prévia conta a volta; a lista e
//! o histórico contam a ida. Só fala de coluna que a área, ou esta tabela, abriu: o resto não aparece.

use std::{collections::HashMap, fmt::Write as _, sync::Arc};

use serde_json::{Map, Value};
use sqlx::types::Json;
use time::OffsetDateTime;
use uuid::Uuid;

use super::{Acao, Linha, Motor, Nomes, Tipo, pode_fazer};
use crate::{Permissao, Resposta, Sessao, banco::Tx, modulos::acha, permissao::Permissoes};

type Coluna = (&'static str, &'static str, Tipo);

const LIGADO: Tipo =
    Tipo::Palavra(&[("ligado", "ligado"), ("teste", "em teste"), ("desligado", "desligado")]);
const TURNO: Tipo = Tipo::Palavra(&[("manha", "manhã"), ("tarde", "tarde"), ("noite", "noite")]);
const DA_RECUSA: Tipo = Tipo::Palavra(&[
    ("aberta", "esperando a clínica"),
    ("recorrida", "contestada"),
    ("recuperada", "recuperada"),
    ("perdida", "perdida"),
]);
const DIA: &str = "o dia";
const VALOR: Coluna = ("valor", "o valor", Tipo::Reais);
const NOME: Coluna = ("nome", "o nome", Tipo::Texto);

/// Colunas de quem conta a volta com frase própria e por isso não abriu nenhuma na área.
const OUTRAS: &[(&str, &[Coluna])] = &[
    (
        "estoque_movimentos",
        &[
            ("quantidade", "a quantidade", Tipo::Texto),
            ("destino", "para", Tipo::Texto),
            ("motivo", "o motivo", Tipo::Texto),
        ],
    ),
    ("modulos_clinica", &[("estado", "", LIGADO), ("porcentagem", "a parte da equipe, em %", Tipo::Texto)]),
    ("passagens", &[("dia", DIA, Tipo::Dia), ("para", "quem recebe", Tipo::Nome)]),
    ("mural", &[("titulo", "o aviso", Tipo::Texto), ("ate", "até", Tipo::Dia)]),
    ("tarefas", &[("texto", "a tarefa", Tipo::Texto), ("prazo", "o prazo", Tipo::Quando)]),
    ("feriados", &[("dia", DIA, Tipo::Dia), NOME]),
    ("metas", &[("mes", "o mês", Tipo::Dia), VALOR]),
    ("mensagens", &[("sair_em", "a hora de sair", Tipo::Quando)]),
    ("convenio_precos", &[("preco", "o preço", Tipo::Reais), ("de", "vale desde", Tipo::Dia)]),
    (
        "convenio_servicos",
        &[
            ("pede_senha", "pede senha", Tipo::SimNao),
            ("papel", "o papel", Tipo::Texto),
            ("codigo", "o código", Tipo::Texto),
        ],
    ),
    (
        "convenio_entregas",
        &[
            ("enviada_em", "enviada em", Tipo::Dia),
            ("protocolo", "o protocolo", Tipo::Texto),
            ("paga_ate", "o convênio paga até", Tipo::Dia),
        ],
    ),
    ("glosas", &[VALOR, ("situacao", "a situação", DA_RECUSA), ("recuperado", "o recuperado", Tipo::Reais)]),
    ("caixa_saldos", &[VALOR, ("dia", DIA, Tipo::Dia)]),
    ("custos_da_casa", &[("onde", "o gasto", Tipo::Texto), VALOR]),
    ("pacotes", &[NOME, ("total", "as sessões", Tipo::Texto), ("preco", "o preço", Tipo::Reais)]),
    ("pacote_usos", &[("dia", DIA, Tipo::Dia)]),
    ("cobrancas", &[("dia", DIA, Tipo::Dia), ("promete", "promete pagar em", Tipo::Dia)]),
    ("extrato_fixas", &[NOME, VALOR]),
    (
        "repasse_ajustes",
        &[
            ("profissional_id", "quem atende", Tipo::Nome),
            VALOR,
            ("mes", "o mês", Tipo::Dia),
            ("motivo", "o motivo", Tipo::Texto),
        ],
    ),
    (
        "repasse_fechamentos",
        &[
            ("profissional_id", "quem atende", Tipo::Nome),
            ("mes", "o mês", Tipo::Dia),
            ("total", "o total", Tipo::Reais),
        ],
    ),
    (
        "repasse_regras",
        &[
            ("profissional_id", "quem atende", Tipo::Nome),
            ("de", "vale desde", Tipo::Dia),
            ("ate", "vale até", Tipo::Dia),
        ],
    ),
    (
        "orcamento_itens",
        &[
            ("descricao", "o item", Tipo::Texto),
            ("quantidade", "a quantidade", Tipo::Texto),
            ("preco", "o preço", Tipo::Reais),
        ],
    ),
    ("orcamento_contatos", &[("chamar_em", "o próximo contato", Tipo::Dia)]),
    (
        "vig_leituras",
        &[
            ("atual", "a temperatura, em °C", Tipo::Texto),
            ("dia", DIA, Tipo::Dia),
            ("turno", "o turno", TURNO),
            ("motivo", "o motivo", Tipo::Texto),
        ],
    ),
    ("vig_respostas", &[("sim", "sim", Tipo::Texto), ("nao", "não", Tipo::Texto)]),
    ("vig_pacotes", &[("recolhido_motivo", "o motivo", Tipo::Texto)]),
    (
        "vig_ciclos",
        &[
            ("numero", "o número", Tipo::Texto),
            ("situacao", "a situação", Tipo::Texto),
            ("motivo", "o motivo", Tipo::Texto),
        ],
    ),
    ("expedientes", &[("de_min", "das", Tipo::Minuto), ("ate_min", "até", Tipo::Minuto)]),
    ("vagas_abertas", &[("inicio", "o começo", Tipo::Quando), ("dono", "quem cuida", Tipo::Nome)]),
    ("vaga_chamados", &[("responder_ate", "responde até", Tipo::Quando)]),
    ("pedidos_confirmacao", &[("inicio", "o horário", Tipo::Quando)]),
    ("recibos", &[VALOR, ("pagador", "quem pagou", Tipo::Texto)]),
    ("opinioes", &[("nota", "a nota", Tipo::Texto)]),
    ("rdo_anotacoes", &[("dia", "a folha do dia", Tipo::Dia), ("texto", "o texto", Tipo::Texto)]),
    // Da saúde, que só lê aqui quem pode fazer.
    ("documentos", &[("titulo", "o papel", Tipo::Texto)]),
    ("alergias", &[("substancia", "a substância", Tipo::Texto)]),
    (
        "vacinas",
        &[
            ("vacina", "a vacina", Tipo::Texto),
            ("dose", "a dose", Tipo::Texto),
            ("aplicada_em", "aplicada em", Tipo::Dia),
            ("proxima_em", "a próxima", Tipo::Dia),
        ],
    ),
    (
        "prevencoes",
        &[
            ("produto", "o produto", Tipo::Texto),
            ("dado_em", "dado em", Tipo::Dia),
            ("proxima_em", "o próximo", Tipo::Dia),
        ],
    ),
    ("avaliacoes", &[("quando", "feita em", Tipo::Quando)]),
    ("tratamentos", &[NOME, ("total", "as sessões", Tipo::Texto), ("situacao", "a situação", Tipo::Texto)]),
    ("tratamento_sessoes", &[("quando", "a sessão de", Tipo::Quando)]),
    ("tratamento_metas", &[NOME, ("agora", "agora em", Tipo::Texto)]),
    ("casa_programas", &[NOME, ("de", "vale desde", Tipo::Dia), ("ate", "vale até", Tipo::Dia)]),
    ("casa_modelos", &[NOME]),
    ("internacoes", &[("box", "o leito", Tipo::Texto), ("alta_em", "a alta", Tipo::Quando)]),
    (
        "internacao_cuidados",
        &[("texto", "o cuidado", Tipo::Texto), ("a_cada_h", "de quantas em quantas horas", Tipo::Texto)],
    ),
    ("internacao_feitos", &[("quando", "feito em", Tipo::Quando)]),
    ("planos_alimentares", &[NOME, ("de", "vale desde", Tipo::Dia), ("ate", "vale até", Tipo::Dia)]),
    ("alimentos_da_clinica", &[NOME]),
    ("receitas_de_cozinha", &[NOME]),
    ("recordatorios", &[("dia", DIA, Tipo::Dia)]),
    ("visitas_tecnicas", &[("quando", "a visita de", Tipo::Quando)]),
];

/// O que dizer da linha que nasceu, quando não são as primeiras colunas da lista.
const AO_NASCER: &[(&str, &[&str])] = &[
    ("compromissos", &["inicio", "profissional_id", "tipo_id"]),
    ("lancamentos", &["valor", "forma", "dia", "vence_em"]),
    ("producao", &["valor", "dia", "profissional_id", "procedimento_id"]),
    ("pacientes", &["telefone", "nascimento"]),
    ("usuarios", &["cargo"]),
];

/// Coluna que já veio dita por outra, na mesma linha.
const REPETE: &[(&str, &str, &str)] = &[("compromissos", "fim", "inicio")];

fn sem_artigo(t: &str) -> String {
    let t = ["o ", "a ", "os ", "as "].iter().find_map(|a| t.strip_prefix(a)).unwrap_or(t);
    let mut c = t.chars();
    c.next().map_or_else(String::new, |p| p.to_uppercase().chain(c).collect())
}

/// O cargo como a tela escreve.
#[must_use]
pub fn cargo(v: &str) -> &str {
    match v {
        "Recepcao" => "Recepção",
        "Profissional" => "Quem atende",
        "Gerencia" => "Gerência",
        t => t,
    }
}

fn escreve(n: &Nomes, coluna: &str, tipo: Tipo, v: Option<&Value>) -> Option<String> {
    Some(match v.filter(|v| !v.is_null())? {
        Value::Bool(b) => (if *b { "sim" } else { "não" }).into(),
        Value::Number(x) if matches!(tipo, Tipo::Texto) => x.to_string().replace('.', ","),
        Value::String(t) if t.trim().is_empty() => return None,
        Value::String(t) if coluna == "cargo" => cargo(t).into(),
        // Lista e objeto não se leem numa linha: a frase diz só que mudou.
        Value::Array(_) | Value::Object(_) => return None,
        // `2026-12-01` é o mês, e o dia dele não diz nada.
        Value::String(t) if coluna == "mes" => {
            let mut p = t.split('-');
            let (ano, mes) = (p.next()?, p.next()?);
            format!("{mes}/{ano}")
        }
        v if matches!(tipo, Tipo::Nome) => n.nome(Some(v))?.to_owned(),
        v => n.escreve(tipo, Some(v)),
    })
}

/// "Cargo: Recepção para Financeiro. Ganhou: Ver o caixa".
fn do_acesso(l: &Linha) -> Vec<String> {
    let bits = |m: &Map<String, Value>, c: &str| m.get(c).and_then(Value::as_i64);
    let mut sai = vec![];
    for (coluna, ganha, perde) in [
        ("permissoes_mais", "Ganhou", "Deixou de ter a mais"),
        ("permissoes_menos", "Perdeu", "Voltou a ter"),
    ] {
        let (Some(antes), Some(depois)) = (bits(&l.antes, coluna), bits(&l.depois, coluna)) else { continue };
        for (rotulo, quais) in [(ganha, depois & !antes), (perde, antes & !depois)] {
            let nomes: Vec<&str> =
                Permissao::TODAS.iter().filter(|p| Permissoes(quais).tem(**p)).map(|p| p.diz()).collect();
            if !nomes.is_empty() {
                sai.push(format!("{rotulo}: {}", nomes.join(", ")));
            }
        }
    }
    sai
}

/// As partes da frase de uma linha do banco. `de_si` é a linha da coisa que dá nome ao passo.
fn partes(motor: &Motor, l: &Linha, n: &Nomes, de_si: bool) -> Vec<String> {
    let tabela = motor.tabela(&l.tabela);
    if let Some(t) = tabela.and_then(|t| t.feito).and_then(|f| f(l, n)) {
        return vec![t];
    }
    let mudou = |c: &str| l.antes.get(c) != l.depois.get(c);
    let colunas = || {
        let da_area = tabela.map(|t| t.colunas).unwrap_or_default().iter();
        let daqui = OUTRAS.iter().find(|(t, _)| *t == l.tabela).map(|(_, c)| *c).unwrap_or_default().iter();
        // O que esta tabela abre vale mais que o "calado" da área.
        da_area.filter(|(_, _, t)| !matches!(t, Tipo::Calado)).chain(daqui)
    };
    let mut sai: Vec<String> = vec![];
    if l.nasceu || l.sumiu {
        let v = if l.sumiu { &l.antes } else { &l.depois };
        let escolhe = AO_NASCER.iter().find(|(t, _)| *t == l.tabela).map(|(_, c)| *c);
        for (c, rotulo, tipo) in colunas() {
            if sai.len() == 4 || *c == "paciente_id" || matches!(tipo, Tipo::SimNao) {
                continue;
            }
            // O nome já está no título do passo.
            if escolhe.map_or(de_si && matches!(*c, "nome" | "titulo" | "descricao"), |e| !e.contains(c)) {
                continue;
            }
            let sem_sinal = v.get(*c).and_then(Value::as_i64).filter(|_| *c == "quantidade").map(|q| {
                let conta = v.get("tipo").and_then(Value::as_str) == Some("contagem");
                format!(
                    "{}{}",
                    q.abs(),
                    if !conta {
                        ""
                    } else if q < 0 {
                        " a menos"
                    } else {
                        " a mais"
                    }
                )
            });
            if let Some(t) = sem_sinal.or_else(|| escreve(n, c, *tipo, v.get(*c))) {
                sai.push(junta(rotulo, &t));
            }
        }
    } else {
        for (c, rotulo, tipo) in colunas() {
            let dito = REPETE.iter().any(|(t, este, por)| *t == l.tabela && este == c && mudou(por));
            if dito || !l.depois.contains_key(*c) || !mudou(c) {
                continue;
            }
            let (de, para) = (escreve(n, c, *tipo, l.antes.get(*c)), escreve(n, c, *tipo, l.depois.get(*c)));
            sai.push(match (de, para) {
                (_, Some(p)) if matches!(tipo, Tipo::SimNao) => junta(rotulo, &p),
                (Some(d), Some(p)) => junta(rotulo, &format!("{d} para {p}")),
                (None, Some(p)) => junta(rotulo, &p),
                (Some(d), None) => junta(rotulo, &format!("tirou {d}")),
                (None, None) => continue,
            });
        }
        if l.tabela == "usuarios" {
            if l.antes.contains_key("ativo") {
                sai.push(
                    (if l.depois.get("ativo") == Some(&Value::Bool(true)) {
                        "Voltou a ter acesso"
                    } else {
                        "Ficou sem acesso"
                    })
                    .into(),
                );
            }
            sai.extend(do_acesso(l));
        }
    }
    if sai.is_empty() || de_si {
        return sai;
    }
    // Linha que não é a do título diz de quem é: o serviço do convênio, o módulo, o ajuste.
    let de_quem: Vec<String> = match l.tabela.as_str() {
        "modulos_clinica" => vec![acha(&l.chave).map_or(l.chave.clone(), |m| m.nome.into())],
        _ if l.chave.contains('/') => l
            .chave
            .split('/')
            .filter_map(|p| n.nome(Some(&Value::String(p.to_owned()))).map(str::to_owned))
            .collect(),
        _ => vec![],
    };
    if !de_quem.is_empty() {
        sai[0] = format!("{}: {}", de_quem.join(", "), sai[0]);
    }
    sai
}

/// "A regra volta a ser como era" ganha o que era: a mesma conta, de trás para a frente.
pub(super) fn de_volta(motor: &Motor, l: &Linha, n: &Nomes) -> Option<String> {
    let mut v = l.clone();
    std::mem::swap(&mut v.antes, &mut v.depois);
    frase(&partes(motor, &v, n, true))
}

fn junta(rotulo: &str, v: &str) -> String {
    if rotulo.is_empty() { v.to_owned() } else { format!("{}: {v}", sem_artigo(rotulo)) }
}

/// Até três coisas, e quantas ficaram de fora.
fn frase(partes: &[String]) -> Option<String> {
    const CABE: usize = 4;
    if partes.is_empty() {
        return None;
    }
    let mut t = partes.iter().take(CABE).cloned().collect::<Vec<_>>().join(". ");
    match partes.len().saturating_sub(CABE) {
        0 => {}
        1 => t.push_str(". E mais 1 mudança"),
        n => {
            let _ = write!(t, ". E mais {n} mudanças");
        }
    }
    Some(t)
}

/// Fala do que está no prontuário, e esta pessoa não faz isso.
fn de_saude(a: &Acao, s: &Sessao) -> bool {
    use Permissao::{ChecarInfusao, EditarProntuario, Prescrever, VerProntuario};
    !pode_fazer(a, s)
        && a.exige.iter().any(|p| matches!(p, VerProntuario | EditarProntuario | Prescrever | ChecarInfusao))
}

type Cru = (Uuid, String, String, Option<Json<Map<String, Value>>>, Option<Json<Map<String, Value>>>);

/// O que cada passo mudou. `passos` diz também o nome da ação e a coisa do título.
pub(super) async fn conta(
    tx: &mut Tx,
    s: &Sessao,
    motor: &Motor,
    passos: &[(Uuid, String, Option<Uuid>)],
) -> Resposta<HashMap<Uuid, String>> {
    let quais: HashMap<Uuid, Option<Uuid>> = passos
        .iter()
        .filter(|(_, nome, _)| motor.acoes.get(nome).is_some_and(|a| !de_saude(a, s)))
        .map(|(id, _, alvo)| (*id, *alvo))
        .collect();
    if quais.is_empty() {
        return Ok(HashMap::new());
    }
    let cruas: Vec<Cru> = sqlx::query_as(
        "select l.passo_id, l.tabela, l.chave, l.antes, l.depois from unnest($1::uuid[]) p \
         cross join lateral (select * from passo_linhas where passo_id = p order by n limit 40) l order by l.n",
    )
    .bind(quais.keys().copied().collect::<Vec<_>>())
    .fetch_all(&mut **tx)
    .await?;
    // A mesma linha pode mudar duas vezes no mesmo passo: vale como começou e como terminou.
    let mut linhas: Vec<(Uuid, Linha)> = vec![];
    for (passo, tabela, chave, antes, depois) in cruas {
        let (nasceu, sumiu) = (antes.is_none(), depois.is_none());
        let (antes, depois) =
            (antes.map(|j| j.0).unwrap_or_default(), depois.map(|j| j.0).unwrap_or_default());
        let ja = linhas.iter().find(|(p, l)| *p == passo && l.tabela == tabela && l.chave == chave);
        // Um pedido só pode sair de vários lotes: a pessoa pediu a soma.
        let mesmo_item =
            |l: &Linha| l.tabela == "estoque_movimentos" && l.depois.get("item_id") == depois.get("item_id");
        if ja.is_none()
            && nasceu
            && tabela == "estoque_movimentos"
            && let Some((_, l)) = linhas.iter_mut().find(|(p, l)| *p == passo && mesmo_item(l))
        {
            let n = |m: &Map<String, Value>| m.get("quantidade").and_then(Value::as_i64).unwrap_or(0);
            let soma = n(&l.depois) + n(&depois);
            l.depois.insert("quantidade".into(), soma.into());
            continue;
        }
        if let Some((_, l)) =
            linhas.iter_mut().find(|(p, l)| *p == passo && l.tabela == tabela && l.chave == chave)
        {
            l.sumiu = sumiu;
            l.depois.extend(depois);
            for (k, v) in antes {
                l.antes.entry(k).or_insert(v);
            }
        } else {
            linhas.push((passo, Linha { tabela, chave, nasceu, sumiu, antes, depois, atual: None }));
        }
    }
    // A regra só se reconhece pela frase, e o passo guardou só a coluna que mudou.
    let regras: Vec<Uuid> = linhas
        .iter()
        .filter(|(_, l)| l.tabela == "regras")
        .filter_map(|(_, l)| l.chave.parse().ok())
        .collect();
    if !regras.is_empty() {
        let achadas: Vec<(Uuid, Json<Map<String, Value>>)> =
            sqlx::query_as("select id, to_jsonb(r) from regras r where id = any($1)")
                .bind(regras)
                .fetch_all(&mut **tx)
                .await?;
        for (id, r) in achadas {
            for (_, l) in linhas.iter_mut().filter(|(_, l)| l.tabela == "regras" && l.chave == id.to_string())
            {
                l.atual = Some(r.0.clone());
            }
        }
    }
    let so_linhas: Vec<Linha> = linhas.iter().map(|(_, l)| l.clone()).collect();
    let nomes =
        Nomes::busca_de(tx, &s.clinica.fuso, &so_linhas, s.permissoes.tem(Permissao::VerFichaPaciente))
            .await?;
    let mut ditas: HashMap<Uuid, Vec<String>> = HashMap::new();
    for (passo, l) in &linhas {
        if l.nasceu && l.sumiu {
            continue;
        }
        let de_si = quais.get(passo).copied().flatten().is_some_and(|a| l.chave == a.to_string());
        let d = ditas.entry(*passo).or_default();
        for p in partes(motor, l, &nomes, de_si) {
            if !d.contains(&p) {
                d.push(p);
            }
        }
    }
    Ok(ditas.into_iter().filter_map(|(id, p)| Some((id, frase(&p)?))).collect())
}

/// O mesmo para linhas do histórico: `(id, quando)`. O passo nasce na mesma transação do registro, e por isso os
/// dois têm a mesma hora, até o último dígito.
///
/// # Errors
/// Quando o banco recusa.
pub async fn mudancas(
    tx: &mut Tx,
    s: &Sessao,
    motor: &Arc<Motor>,
    registros: &[(Uuid, OffsetDateTime)],
) -> Resposta<HashMap<Uuid, String>> {
    type Achado = (Uuid, Uuid, String, Option<Uuid>);
    // O código do passo começa pela hora: a folga cobre relógio de servidor adiantado, e quem decide é `quando`.
    let borda = |t: OffsetDateTime, folga: i128| {
        let ms = t.unix_timestamp_nanos() / 1_000_000 + folga;
        Uuid::from_u128(u128::try_from(ms).unwrap_or(0) << 80)
    };
    const FOLGA: i128 = 60_000;
    let achados: Vec<Achado> = sqlx::query_as(
        "select r.id, p.id, coalesce(o.alvo || '.' || o.acao, p.alvo || '.' || p.acao), p.alvo_id \
         from unnest($1::uuid[], $2::timestamptz[], $3::uuid[], $4::uuid[]) r(id, quando, de, ate) \
         cross join lateral (select * from passos where id > r.de and id < r.ate and quando = r.quando limit 1) p \
         left join passos o on o.id = coalesce(p.desfaz, p.refaz)",
    )
    .bind(registros.iter().map(|r| r.0).collect::<Vec<_>>())
    .bind(registros.iter().map(|r| r.1).collect::<Vec<_>>())
    .bind(registros.iter().map(|r| borda(r.1, -FOLGA)).collect::<Vec<_>>())
    .bind(registros.iter().map(|r| borda(r.1, FOLGA)).collect::<Vec<_>>())
    .fetch_all(&mut **tx)
    .await?;
    let passos: Vec<(Uuid, String, Option<Uuid>)> =
        achados.iter().map(|(_, p, nome, alvo)| (*p, nome.clone(), *alvo)).collect();
    let ditas = conta(tx, s, motor, &passos).await?;
    Ok(achados.into_iter().filter_map(|(r, p, _, _)| Some((r, ditas.get(&p)?.clone()))).collect())
}

#[cfg(test)]
mod testes {
    use serde_json::json;

    use super::*;
    use crate::desfazer::{Area, Tabela};

    fn motor() -> Arc<Motor> {
        const T: &[Tabela] = &[
            Tabela::nova(
                "procedimentos",
                "o procedimento",
                &[("preco", "o preço", Tipo::Reais), ("ativo", "em uso", Tipo::SimNao)],
            ),
            Tabela::nova(
                "compromissos",
                "o horário",
                &[("inicio", "o começo", Tipo::Quando), ("fim", "o fim", Tipo::Quando)],
            ),
        ];
        Motor::novo(vec![Area::nova("x", &[], T, &[])])
    }
    fn linha(tabela: &str, chave: &str, antes: &Value, depois: &Value) -> Linha {
        serde_json::from_value(json!({ "tabela": tabela, "chave": chave, "nasceu": *antes == json!({}), "sumiu": *depois == json!({}),
            "antes": antes, "depois": depois, "atual": null }))
        .unwrap()
    }
    fn diz(l: &Linha) -> Option<String> {
        frase(&partes(&motor(), l, &Nomes::default(), false))
    }

    #[test]
    fn diz_de_quanto_para_quanto() {
        let l = linha(
            "procedimentos",
            "x",
            &json!({ "preco": 10000, "ativo": true }),
            &json!({ "preco": 12050, "ativo": false }),
        );
        assert_eq!(diz(&l).as_deref(), Some("Preço: R$ 100,00 para R$ 120,50. Em uso: não"));
        let l = linha(
            "compromissos",
            "x",
            &json!({ "inicio": "a", "fim": "b" }),
            &json!({ "inicio": "c", "fim": "d" }),
        );
        assert_eq!(diz(&l).as_deref(), Some("Começo: a para c"), "o fim anda junto com o começo");
    }

    #[test]
    fn diz_qual_modulo_e_quanto_de_estoque() {
        let l = linha(
            "modulos_clinica",
            "recados",
            &json!({ "estado": "desligado" }),
            &json!({ "estado": "ligado" }),
        );
        assert!(diz(&l).unwrap().ends_with(": desligado para ligado"), "{:?}", diz(&l));
        let l = linha(
            "estoque_movimentos",
            "x",
            &json!({}),
            &json!({ "quantidade": 50, "tipo": "entrada", "motivo": null }),
        );
        assert_eq!(diz(&l).as_deref(), Some("Quantidade: 50"));
    }

    #[test]
    fn diz_que_acesso_a_pessoa_ganhou() {
        let l = linha(
            "usuarios",
            "x",
            &json!({ "cargo": "Recepcao", "permissoes_mais": 0 }),
            &json!({ "cargo": "Financeiro", "permissoes_mais": 1 << 25 }),
        );
        let t = frase(&partes(&motor(), &l, &Nomes::default(), true)).unwrap();
        assert_eq!(t, "Ganhou: Dar e tirar acessos");
    }

    #[test]
    fn cala_o_que_ninguem_abriu() {
        assert_eq!(diz(&linha("sigilosas", "x", &json!({ "texto": "a" }), &json!({ "texto": "b" }))), None);
    }
}
