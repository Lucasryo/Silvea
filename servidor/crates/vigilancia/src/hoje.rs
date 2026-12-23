//! O que falta agora, com o porquê. Nada aqui se marca como visto: some quando a coisa é feita.

use axum::{Json, extract::State};
use nucleo::{App, Resposta, sessao::Quem};
use serde_json::{Value, json};

use crate::{papeis::papeis, tipos::rotina};

fn nome_do_turno(t: &str) -> &'static str {
    match t {
        "manha" => "da manhã",
        "tarde" => "da tarde",
        _ => "da noite",
    }
}

fn dias(n: i64) -> String {
    match n {
        ..=-2 => format!("Venceu há {} dias.", -n),
        -1 => "Venceu ontem.".into(),
        0 => "Vence hoje.".into(),
        1 => "Vence amanhã.".into(),
        _ => format!("Vence em {n} dias."),
    }
}

/// Prazo de papel, de calibração e de revisão usam a mesma régua: 60, 30 e 7 dias.
fn urgencia(faltam: i64) -> &'static str {
    match faltam {
        ..=-1 => "atrasado",
        0..=7 => "hoje",
        _ => "logo",
    }
}

fn n(v: &Value) -> i64 {
    v.as_i64().unwrap_or(0)
}
fn t(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

const TURNOS: &str = "select jsonb_build_object('id', a.id, 'nome', a.nome, 'onde', a.onde, 'tipo', a.tipo, 'turno', t.turno, \
        'agora', t.turno = vig_turno((now() at time zone $1)::time), 'comecou', t.comecou, 'feita', t.leitura_id is not null, \
        'extremos', exists (select from vig_leituras l where l.aparelho_id = a.id and l.dia = t.dia and l.minima is not null \
            and l.maxima is not null and not exists (select from vig_leituras c where c.corrige = l.id))) \
    from vig_turnos((now() at time zone $1)::date, (now() at time zone $1)::date, $1) t join vig_aparelhos a on a.id = t.aparelho_id \
    where t.pedido order by sem_acento(a.nome), a.id, array_position('{manha,tarde,noite}', t.turno)";

const APARELHOS: &str = "select jsonb_build_object('id', a.id, 'nome', a.nome, 'o_que', x.o_que, 'faltam', x.em - d.hoje) \
    from vig_aparelhos a cross join (select (now() at time zone $1)::date as hoje) d \
    cross join lateral (values ('Calibração', a.calibrado_ate), ('Revisão', a.revisado_ate)) x(o_que, em) \
    where a.ativo and x.em <= d.hoje + 60 order by x.em, a.id, x.o_que";

const OCORRENCIAS: &str = "select jsonb_build_object('id', o.id, 'o_que', o.o_que, 'prazo', o.prazo - d.hoje, \
        'feita', o.acao is not null and o.responsavel_id is not null, 'tem_acao', o.acao is not null) \
    from vig_ocorrencias o cross join (select (now() at time zone $1)::date as hoje) d where o.conferida_em is null \
    order by o.prazo nulls first, o.aberta_em, o.id limit 100";

const ROTEIROS: &str = "select jsonb_build_object('id', l.id, 'nome', l.nome, 'cada', l.cada_dias, \
        'passaram', d.hoje - (coalesce(u.quando, l.criado_em) at time zone $1)::date, 'nunca', u.quando is null) \
    from vig_listas l cross join (select (now() at time zone $1)::date as hoje) d \
    left join lateral (select quando from vig_respostas r where r.clinica_id = l.clinica_id and r.lista = l.id::text \
        order by quando desc limit 1) u on true \
    where l.ativo and l.cada_dias is not null and (u.quando is null or d.hoje - (u.quando at time zone $1)::date >= l.cada_dias) \
    order by sem_acento(l.nome), l.id";

const LOTES: &str = "select jsonb_build_object('id', c.id, 'numero', c.numero, 'quimico', c.quimico, 'biologico', c.biologico, \
        'implante', c.implante, 'liberado', c.situacao = 'liberado') \
    from vig_ciclos c where c.situacao <> 'reprovado' and (c.situacao = 'esperando' or c.biologico = 'incubando') order by c.quando, c.id limit 50";

const VENCENDO: &str = "select jsonb_build_object('quantos', count(*), 'vencidos', count(*) filter (where p.vence_em < d.hoje)) \
    from vig_pacotes p join vig_ciclos c on c.id = p.ciclo_id and c.situacao = 'liberado' \
    cross join (select (now() at time zone $1)::date as hoje) d \
    where p.recolhido_em is null and p.vence_em between d.hoje - 60 and d.hoje + 7 and not exists (select from vig_usos u where u.pacote_id = p.id)";

pub async fn hoje(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    rotina(&app, &s).await?;
    let esteriliza = app.modulo_ligado(&s, "esterilizacao").await?;
    let mut tx = app.tx(&s).await?;
    let fuso = &s.clinica.fuso;
    let (dia, turno): (crate::tipos::Dia, String) =
        sqlx::query_as("select (now() at time zone $1)::date, vig_turno((now() at time zone $1)::time)")
            .bind(fuso)
            .fetch_one(&mut *tx)
            .await?;
    let mut le: Vec<Vec<Value>> = vec![];
    for sql in [TURNOS, APARELHOS, OCORRENCIAS, ROTEIROS] {
        le.push(sqlx::query_scalar(sql).bind(fuso).fetch_all(&mut *tx).await?);
    }
    let papeis: Vec<Value> = sqlx::query_scalar(papeis!(
        "where p.ativo and p.vence_em <= d.hoje + 60 order by p.vence_em, sem_acento(p.nome), p.id limit 100"
    ))
    .bind(fuso)
    .fetch_all(&mut *tx)
    .await?;
    let (lotes, vencendo): (Vec<Value>, Value) = if esteriliza {
        (
            sqlx::query_scalar(LOTES).fetch_all(&mut *tx).await?,
            sqlx::query_scalar(VENCENDO).bind(fuso).fetch_one(&mut *tx).await?,
        )
    } else {
        (vec![], Value::Null)
    };
    tx.commit().await?;
    let [turnos, aparelhos, ocorrencias, roteiros] = &le[..] else { return Ok(Json(json!({}))) };
    let mut itens = dos_turnos(turnos);
    itens.extend(ocorrencias.iter().filter_map(da_ocorrencia));
    itens.extend(lotes.iter().filter_map(do_lote));
    itens.extend(
        papeis.iter().map(|p| {
            item("papel", urgencia(n(&p["faltam"])), t(&p["nome"]), &dias(n(&p["faltam"])), &p["id"])
        }),
    );
    itens.extend(aparelhos.iter().map(|a| {
        let porque = format!("{}: {}", t(&a["o_que"]), dias(n(&a["faltam"])).to_lowercase());
        item("aparelho", urgencia(n(&a["faltam"])), t(&a["nome"]), &porque, &a["id"])
    }));
    itens.extend(roteiros.iter().map(|r| {
        let porque = if r["nunca"] == true {
            "Ainda não foi respondido.".into()
        } else {
            match (n(&r["cada"]), n(&r["passaram"])) {
                (1, _) => "É para responder todo dia, e falta o de hoje.".into(),
                (c, p) if p == c => format!("É para responder a cada {c} dias, e o dia é hoje."),
                (c, p) => format!("É para responder a cada {c} dias, e já passaram {p}."),
            }
        };
        item("roteiro", "hoje", t(&r["nome"]), &porque, &r["id"])
    }));
    if n(&vencendo["quantos"]) > 0 {
        let (q, v) = (n(&vencendo["quantos"]), n(&vencendo["vencidos"]));
        let titulo = if q == 1 {
            "1 pacote para esterilizar de novo".into()
        } else {
            format!("{q} pacotes para esterilizar de novo")
        };
        let porque = match v {
            0 => "Vencem nesta semana.".into(),
            v if v == q => "Já venceram.".to_owned(),
            1 => "Um já venceu, e o resto vence nesta semana.".into(),
            v => format!("{v} já venceram, e o resto vence nesta semana."),
        };
        itens.push(item("pacotes", if v > 0 { "atrasado" } else { "logo" }, &titulo, &porque, &Value::Null));
    }
    let ordem = |v: &Value| ["agora", "atrasado", "hoje", "logo"].iter().position(|x| v["urgencia"] == *x);
    itens.sort_by_key(ordem);
    let pedidas = turnos.iter().filter(|x| x["comecou"] == true).count();
    let feitas = turnos.iter().filter(|x| x["feita"] == true && x["comecou"] == true).count();
    // O turno que já passou não se recupera: fica dito, fora da lista do que fazer.
    let perdidas: Vec<Value> = turnos
        .iter()
        .filter(|x| x["comecou"] == true && x["feita"] == false && x["agora"] == false)
        .map(|x| json!({ "id": x["id"], "nome": x["nome"], "turno": x["turno"] }))
        .collect();
    Ok(Json(json!({
        "dia": dia, "turno": turno, "itens": itens, "leituras": { "feitas": feitas, "pedidas": pedidas }, "perdidas": perdidas,
    })))
}

fn item(tipo: &str, urgencia: &str, titulo: &str, porque: &str, id: &Value) -> Value {
    json!({ "tipo": tipo, "urgencia": urgencia, "titulo": titulo, "porque": porque, "id": id })
}

fn dos_turnos(turnos: &[Value]) -> Vec<Value> {
    let mut sai = vec![];
    let mut visto = "";
    for x in turnos {
        let id = t(&x["id"]);
        let agora = x["agora"] == true && x["comecou"] == true;
        if agora && x["feita"] == false {
            let porque = format!("Falta a leitura {}.", nome_do_turno(t(&x["turno"])));
            let mut i = item("leitura", "agora", t(&x["nome"]), &porque, &x["id"]);
            i["turno"] = x["turno"].clone();
            i["onde"] = x["onde"].clone();
            sai.push(i);
        }
        // Só cobra depois que alguém leu hoje: antes, a própria leitura já pede as duas.
        let leu = turnos.iter().any(|y| y["id"] == x["id"] && y["feita"] == true);
        let falta = turnos.iter().any(|y| y["id"] == x["id"] && y["agora"] == true && y["feita"] == false);
        if id != visto && x["tipo"] == "geladeira_vacina" && leu && !falta && x["extremos"] == false {
            let porque = "Faltam a máxima e a mínima de hoje. A RDC 197/2017 pede as duas todo dia.";
            sai.push(item("extremos", "hoje", t(&x["nome"]), porque, &x["id"]));
        }
        visto = id;
    }
    sai
}

fn da_ocorrencia(o: &Value) -> Option<Value> {
    let prazo = o["prazo"].as_i64();
    let (urgencia, porque) = match (o["feita"] == true, prazo) {
        (_, Some(p)) if p < 0 => (
            "atrasado",
            format!("O prazo passou há {}.", if p == -1 { "1 dia".into() } else { format!("{} dias", -p) }),
        ),
        (false, _) if o["tem_acao"] == true => ("hoje", "Falta dizer quem é o responsável.".into()),
        (false, _) => ("hoje", "Falta escrever o que foi feito.".into()),
        (true, Some(p)) if p > 0 => return None,
        (true, _) => ("hoje", "Falta conferir se resolveu.".into()),
    };
    Some(item("ocorrencia", urgencia, t(&o["o_que"]), &porque, &o["id"]))
}

fn do_lote(c: &Value) -> Option<Value> {
    let titulo = format!("Lote {}", n(&c["numero"]));
    let incubando = c["biologico"] == "incubando";
    let (urgencia, porque) = if c["quimico"].is_null() {
        ("agora", "Falta o resultado do indicador químico.")
    } else if incubando && c["implante"] == true {
        ("hoje", "Tem implante: só libera com o biológico negativo.")
    } else if c["liberado"] == false {
        ("agora", "O indicador passou. Falta liberar.")
    } else if incubando {
        ("hoje", "Falta ler o indicador biológico.")
    } else {
        return None;
    };
    Some(item("lote", urgencia, &titulo, porque, &c["id"]))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use super::*;

    fn turno(turno: &str, agora: bool, feita: bool, extremos: bool) -> Value {
        json!({ "id": "a", "nome": "Geladeira", "tipo": "geladeira_vacina", "turno": turno, "agora": agora, "comecou": true,
                "feita": feita, "extremos": extremos })
    }

    #[test]
    fn a_da_manha_nao_dispensa_a_da_tarde() {
        let v = dos_turnos(&[turno("manha", false, true, true), turno("tarde", true, false, true)]);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0]["porque"], "Falta a leitura da tarde.");
        // A da manhã que ficou sem leitura não se faz à tarde.
        assert!(
            dos_turnos(&[turno("manha", false, false, true), turno("tarde", true, true, true)]).is_empty()
        );
    }

    #[test]
    fn vacina_cobra_maxima_e_minima_uma_vez_so() {
        let v = dos_turnos(&[turno("manha", false, true, false), turno("tarde", true, true, false)]);
        assert_eq!(v.iter().map(|x| t(&x["tipo"])).collect::<Vec<_>>(), ["extremos"]);
    }

    #[test]
    fn ocorrencia_com_acao_e_prazo_adiante_nao_incomoda() {
        let o = |feita: bool, prazo: Option<i64>| {
            da_ocorrencia(
                &json!({ "id": 1, "o_que": "x", "feita": feita, "tem_acao": feita, "prazo": prazo }),
            )
        };
        assert!(o(true, Some(3)).is_none());
        assert_eq!(o(true, Some(-1)).unwrap()["porque"], "O prazo passou há 1 dia.");
        assert_eq!(o(true, None).unwrap()["porque"], "Falta conferir se resolveu.");
        assert_eq!(o(false, Some(3)).unwrap()["porque"], "Falta escrever o que foi feito.");
    }

    #[test]
    fn implante_nao_aparece_como_pronto_para_liberar() {
        let c = json!({ "id": 1, "numero": 7, "quimico": "passou", "biologico": "incubando", "implante": true, "liberado": false });
        assert_eq!(do_lote(&c).unwrap()["porque"], "Tem implante: só libera com o biológico negativo.");
    }
}
