//! Prontuário errado. Aberto, o rascunho vai inteiro para a pessoa certa, e a prévia diz o que muda. Encerrado,
//! ele não se move nem se apaga: ganha a marca de que foi escrito no prontuário errado, e a arcada volta ao que era.

use assinatura::papeis;
use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao, areas,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    eventos::publica,
    novo_id,
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    boca::{lista, separa_do_atendimento},
    texto::aceita,
};

#[derive(Deserialize)]
pub struct Para {
    paciente_id: Uuid,
}

#[derive(Deserialize)]
pub struct Mudanca {
    versao: i32,
    paciente_id: Uuid,
    motivo: String,
}

/// O que aconteceria, feito de verdade e devolvido: a prévia não promete o que o banco depois recusa.
pub async fn ve(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Busca(q): Busca<Para>,
) -> Resposta<Json<Value>> {
    let profissional = pode(&s)?;
    let mut tx = app.tx(&s).await?;
    let r = leva(&mut tx, &s, profissional, id, None, q.paciente_id, None).await;
    tx.rollback().await?;
    Ok(Json(match r {
        Ok(f) => json!({ "pode": true, "por_que_nao": null, "versao": f.antes, "volta": f.frases }),
        // A recusa vira a explicação da prévia. O que não existe continua não existindo.
        Err(Erro::Conflito { mensagem, .. }) => {
            json!({ "pode": false, "por_que_nao": mensagem, "versao": null, "volta": [] })
        }
        Err(e) => return Err(e),
    }))
}

pub async fn move_de_paciente(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Mudanca>,
) -> Resposta<Json<Value>> {
    let profissional = pode(&s)?;
    let motivo = motivo(e.motivo)?;
    let mut tx = app.tx(&s).await?;
    let f = leva(&mut tx, &s, profissional, id, Some(e.versao), e.paciente_id, Some(&motivo)).await?;
    tx.commit().await?;
    Ok(Json(
        json!({ "versao": f.antes + 1, "paciente_id": e.paciente_id, "compromisso_id": f.compromisso, "feito": f.frases }),
    ))
}

fn pode(s: &Sessao) -> Resposta<Uuid> {
    s.exige(Permissao::EditarProntuario)?;
    s.exige_profissional()
}

fn motivo(m: String) -> Resposta<String> {
    let m = aceita(m, 300)?.trim().to_owned();
    if m.chars().count() < 3 { Err(Erro::invalido("falta_motivo", "Diga o que aconteceu.")) } else { Ok(m) }
}

struct Feito {
    antes: i32,
    compromisso: Option<Uuid>,
    frases: Vec<String>,
}

#[derive(sqlx::FromRow)]
struct Aberto {
    versao: i32,
    situacao: String,
    profissional_id: Uuid,
    paciente_id: Uuid,
    de: String,
    compromisso_id: Option<Uuid>,
    para: Option<String>,
    com_texto: bool,
    /// O horário de hoje da pessoa certa, com o mesmo profissional.
    outro: Option<Uuid>,
    outro_hora: Option<String>,
    assinados: i64,
    receitas: i64,
    documentos: i64,
}

async fn leva(
    tx: &mut Tx,
    s: &Sessao,
    profissional: Uuid,
    id: Uuid,
    versao: Option<i32>,
    para: Uuid,
    motivo: Option<&str>,
) -> Resposta<Feito> {
    sqlx::query("select from atendimentos where id = $1 for update").bind(id).execute(&mut **tx).await?;
    let a = sqlx::query_as::<_, Aberto>(
        "select a.versao, a.situacao, a.profissional_id, a.paciente_id, a.compromisso_id, coalesce(p.nome_social, p.nome) as de, \
             (select coalesce(q.nome_social, q.nome) from pacientes q where q.id = $2) as para, \
             a.texto <> '' or a.marcas <> '[]' or a.exame <> '{}' as com_texto, o.id as outro, o.hora as outro_hora, \
             (select count(*) from receitas r where r.atendimento_id = a.id and r.situacao = 'assinada') + \
             (select count(*) from documentos d where d.atendimento_id = a.id and d.situacao not in ('rascunho', 'cancelado')) as assinados, \
             (select count(*) from receitas r where r.atendimento_id = a.id and r.situacao = 'rascunho') as receitas, \
             (select count(*) from documentos d where d.atendimento_id = a.id and d.situacao = 'rascunho') as documentos \
         from atendimentos a join pacientes p on p.id = a.paciente_id \
         left join lateral (select c.id, to_char(c.inicio at time zone $3, 'HH24:MI') as hora from compromissos c \
             where c.paciente_id = $2 and c.profissional_id = a.profissional_id and c.situacao in ('marcado', 'confirmado', 'chegou') \
                 and c.inicio >= date_trunc('day', now() at time zone $3) at time zone $3 \
                 and c.inicio < (date_trunc('day', now() at time zone $3) + interval '1 day') at time zone $3 \
             order by (c.situacao = 'chegou') desc, abs(extract(epoch from c.inicio - now())) limit 1 for update) o on true \
         where a.id = $1",
    )
    .bind(id)
    .bind(para)
    .bind(&s.clinica.fuso)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    let nome = a.para.as_deref().ok_or(Erro::NaoEncontrado)?;
    if a.profissional_id != profissional {
        return Err(Erro::SemAcesso);
    }
    if a.situacao != "aberto" {
        return Err(Erro::conflito(
            "encerrado",
            "Este atendimento já foi encerrado e não sai do lugar. Marque como registrado no paciente errado.",
        ));
    }
    if versao.is_some_and(|v| v != a.versao) {
        return Err(Erro::VersaoAntiga);
    }
    if a.paciente_id == para {
        return Err(Erro::conflito("mesmo_paciente", "O atendimento já é desta pessoa."));
    }
    if a.assinados > 0 {
        return Err(Erro::conflito(
            "tem_assinado",
            format!("Já saiu receita ou documento assinado para {}. Cancele antes de mudar.", a.de),
        ));
    }
    let nome_do_passo =
        json!({ "acao": "mudou_de_paciente", "alvo": "atendimento", "id": id, "motivo": motivo });
    // Os dois horários mudam junto: quem não foi atendido volta a ser o que era, e quem está na sala entra.
    let (sai, entra): (Option<i32>, Option<i32>) = sqlx::query_as(
        "with nome as materialized (select set_config('app.passo_nome', $7::text, true)), \
         a as (update atendimentos set paciente_id = $3, compromisso_id = $4, versao = versao + 1 from nome where id = $2), \
         r as (update receitas set paciente_id = $3, versao = versao + 1 where atendimento_id = $2 and situacao = 'rascunho'), \
         d as (delete from documentos where atendimento_id = $2 and situacao = 'rascunho'), \
         sai as (update compromissos set situacao = case when chegou_em < comecou_em then 'chegou' \
                 else coalesce((select l.antes ->> 'situacao' from passo_linhas l where l.clinica_id = $1 and l.tabela = 'compromissos' \
                         and l.chave = $5::uuid::text and l.depois ->> 'situacao' = 'atendimento' \
                         and l.antes ->> 'situacao' in ('marcado', 'confirmado') order by l.n desc limit 1), \
                     case when exists (select 1 from auditoria h where h.clinica_id = $1 and h.alvo_id = $5 \
                         and split_part(h.acao, '_', 1) = 'confirmou') then 'confirmado' else 'marcado' end) end, \
                 chegou_em = case when chegou_em < comecou_em then chegou_em end, comecou_em = null, versao = versao + 1 \
             where id = $5 and situacao = 'atendimento' returning id, versao), \
         entra as (update compromissos set situacao = 'atendimento', chegou_em = coalesce(chegou_em, now()), \
                 comecou_em = now(), versao = versao + 1 where id = $4 returning id, versao), \
         hist as (insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
             values ($1, $6, $8, 'mudou_de_paciente', 'atendimento', $2, jsonb_build_object('de', $9::uuid, 'para', $3::uuid))) \
         select (select avisa('compromisso', id, versao) from sai), (select avisa('compromisso', id, versao) from entra)",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(para)
    .bind(a.outro)
    .bind(a.compromisso_id)
    .bind(novo_id())
    .bind(nome_do_passo.to_string())
    .bind(s.usuario)
    .bind(a.paciente_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(|e| {
        let e = Erro::from(e);
        if e.regra() == Some("atendimento_avulso_aberto") {
            Erro::conflito("ja_aberto", format!("{nome} já tem um atendimento aberto com você. Continue por ele."))
        } else {
            e
        }
    })?;
    publica(tx, s.clinica.id, "atendimento", id, a.versao + 1).await?;

    let vao = vao_junto(tx, id).await?;
    let mut frases = vec![if a.com_texto {
        format!("O texto, as marcas e o exame saem de {} e vão para {nome}.", a.de)
    } else {
        format!("O atendimento sai de {} e vai para {nome}.", a.de)
    }];
    if !vao.is_empty() {
        frases.push(format!("Também vão para {nome}: {}.", lista(vao.iter().map(String::as_str))));
    }
    let (de, certa) = ((a.paciente_id, a.de.as_str()), (para, nome));
    frases.extend(separa_do_atendimento(tx, s, id, de, Some(certa)).await?);
    let nasceu = nascidos(tx, s, id, a.paciente_id).await?;
    frases.extend(leva_os_soltos(tx, s, &nasceu, de, certa).await?);
    if sai.is_some() {
        frases.push(format!("{} volta a esperar na fila.", a.de));
    }
    if let (Some(_), Some(hora)) = (entra, &a.outro_hora) {
        frases.push(format!("O horário das {hora} de {nome} entra em atendimento."));
    } else {
        frases.push(format!("{nome} não tem horário com você hoje: o atendimento fica sem horário."));
    }
    if a.receitas > 0 {
        frases.push(format!("A receita em rascunho vai junto. Confira as alergias de {nome}."));
    }
    if a.documentos > 0 {
        frases.push(format!("O documento em rascunho sai, porque leva os dados de {}.", a.de));
    }
    Ok(Feito { antes: a.versao, compromisso: a.outro, frases })
}

/// O que é do atendimento e anda com ele, pelos gatilhos do banco.
async fn vao_junto(tx: &mut Tx, id: Uuid) -> Resposta<Vec<String>> {
    Ok(sqlx::query_scalar(
        "select array_remove(array[ \
             case when exists (select from avaliacoes where atendimento_id = $1) then 'as medidas' end, \
             case when exists (select from aplicacoes where atendimento_id = $1) then 'o mapa de aplicação' end, \
             case when exists (select from pes_achados where atendimento_id = $1) then 'o mapa do pé' end, \
             case when exists (select from mapa_achados where atendimento_id = $1) then 'os achados do mapa' end, \
             case when exists (select from degluticoes where atendimento_id = $1) then 'as provas de deglutição' end, \
             case when exists (select from cirurgias where atendimento_id = $1) then 'a cirurgia' end, \
             case when exists (select from imagem_pedidos where atendimento_id = $1) then 'as imagens' end, \
             case when exists (select from anexos where atendimento_id = $1) then 'as fotos' end], null)",
    )
    .bind(id)
    .fetch_one(&mut **tx)
    .await?)
}

/// O que a pessoa registrou na ficha durante o atendimento e que não diz de que atendimento é.
#[derive(sqlx::FromRow)]
struct Nascido {
    tabela: String,
    id: Uuid,
    nome: Option<String>,
}

/// Quem registrou, na mesma ficha e no mesmo dia, depois de abrir. O que já foi desfeito não conta.
async fn nascidos(tx: &mut Tx, s: &Sessao, id: Uuid, de: Uuid) -> Resposta<Vec<Nascido>> {
    Ok(sqlx::query_as(
        "select l.tabela, l.chave::uuid as id, coalesce(l.depois ->> 'vacina', l.depois ->> 'produto', l.depois ->> 'substancia', \
                 l.depois ->> 'nome') as nome \
         from atendimentos a join profissionais f on f.id = a.profissional_id \
         join passos p on p.usuario_id = f.usuario_id and p.quando >= a.comecou_em and p.desfeito_por is null \
             and p.quando <= coalesce(a.encerrado_em, 'infinity') \
             and (p.quando at time zone $3)::date = (a.comecou_em at time zone $3)::date \
         join passo_linhas l on l.passo_id = p.id and l.antes is null and l.depois is not null and l.paciente_id = $2 \
         where a.id = $1 and l.tabela in ('alergias', 'vacinas', 'prevencoes', 'tratamentos', 'planos_alimentares', 'recordatorios', \
                 'casa_programas', 'internacoes', 'infusoes', 'sigilosas', 'relacoes') \
             and p.desfaz is null order by l.n",
    )
    .bind(id)
    .bind(de)
    .bind(&s.clinica.fuso)
    .fetch_all(&mut **tx)
    .await?)
}

/// Vacina, prevenção, alergia e tratamento vão para a ficha certa. O resto tem vida própria, com papel, celular ou
/// segredo: fica, e a tela diz o que conferir.
async fn leva_os_soltos(
    tx: &mut Tx,
    s: &Sessao,
    nasceu: &[Nascido],
    de: (Uuid, &str),
    para: (Uuid, &str),
) -> Resposta<Vec<String>> {
    let mut frases = vec![];
    let ids = |t: &str| nasceu.iter().filter(|n| n.tabela == t).map(|n| n.id).collect::<Vec<_>>();
    for (tabela, comando, um, varios) in [
        (
            "vacinas",
            "update vacinas set paciente_id = $3, versao = versao + 1 where id = any($1) and paciente_id = $2 returning vacina",
            "A vacina",
            "As vacinas",
        ),
        (
            "prevencoes",
            "update prevencoes set paciente_id = $3, versao = versao + 1 where id = any($1) and paciente_id = $2 returning produto",
            "A prevenção",
            "As prevenções",
        ),
        (
            "tratamentos",
            "update tratamentos set paciente_id = $3, versao = versao + 1 where id = any($1) and paciente_id = $2 returning nome",
            "O tratamento",
            "Os tratamentos",
        ),
    ] {
        let ids = ids(tabela);
        if ids.is_empty() {
            continue;
        }
        let foi: Vec<String> =
            sqlx::query_scalar(comando).bind(&ids).bind(de.0).bind(para.0).fetch_all(&mut **tx).await?;
        if !foi.is_empty() {
            let nomes = lista(foi.iter().map(String::as_str));
            let (o, vai) = if foi.len() == 1 { (um, "vai") } else { (varios, "vão") };
            frases.push(format!("{o} {nomes} {vai} para {}.", para.1));
        }
    }
    let ids = ids("alergias");
    if !ids.is_empty() {
        // Alergia não troca de dono: sai de uma ficha com o motivo e entra na outra, se ela ainda não a tem.
        let foi: Vec<String> = sqlx::query_scalar(
            "with sai as (update alergias set retirada_em = now(), retirada_motivo = 'Registrada no prontuário errado' \
                 where id = any($1) and paciente_id = $2 and retirada_em is null returning clinica_id, substancia, reacao, gravidade), \
             entra as (insert into alergias (clinica_id, id, paciente_id, substancia, reacao, gravidade, registrada_por) \
                 select clinica_id, gen_random_uuid(), $3, substancia, reacao, gravidade, $4 from sai on conflict do nothing) \
             select substancia from sai",
        )
        .bind(&ids)
        .bind(de.0)
        .bind(para.0)
        .bind(s.usuario)
        .fetch_all(&mut **tx)
        .await?;
        if !foi.is_empty() {
            let nomes = lista(foi.iter().map(String::as_str));
            frases.push(format!("A alergia a {nomes} sai da ficha de {} e entra na de {}.", de.1, para.1));
        }
    }
    frases.extend(o_que_fica(nasceu, de.1, false));
    Ok(frases)
}

/// `tudo` é o atendimento encerrado, que não leva nada: até a alergia fica para a pessoa conferir.
fn o_que_fica(nasceu: &[Nascido], de: &str, tudo: bool) -> Option<String> {
    let mut fica: Vec<String> = vec![];
    for n in nasceu {
        let nome = n.nome.as_deref().unwrap_or_default();
        let t = match n.tabela.as_str() {
            "planos_alimentares" => "o plano alimentar".to_owned(),
            "recordatorios" => "o dia de comida".to_owned(),
            "casa_programas" => "o que foi passado para casa".to_owned(),
            "internacoes" => "a internação".to_owned(),
            "infusoes" => "a folha de infusão".to_owned(),
            "sigilosas" => "a sua anotação sigilosa".to_owned(),
            "relacoes" => "o mapa das relações".to_owned(),
            "alergias" if tudo => format!("a alergia a {nome}"),
            "vacinas" if tudo => format!("a vacina {nome}"),
            "prevencoes" if tudo => format!("a prevenção {nome}"),
            "tratamentos" if tudo => format!("o tratamento {nome}"),
            _ => continue,
        };
        if !fica.contains(&t) {
            fica.push(t);
        }
    }
    (!fica.is_empty()).then(|| {
        format!("Continua na ficha de {de}, e você confere lá: {}.", lista(fica.iter().map(String::as_str)))
    })
}

/// O encaixe que nasceu desta consulta sai com ela, e leva o que faltava cobrar. O horário que alguém marcou fica: a
/// pessoa podia estar mesmo na clínica. Dinheiro que já entrou e conta que alguém abriu, só gente desfaz.
async fn sai_do_dia(tx: &mut Tx, s: &Sessao, atendimento: Uuid, nome: &str) -> Resposta<Vec<String>> {
    let saiu: Option<(Uuid, Option<i32>, bool)> = sqlx::query_as(
        "with c as (update compromissos c set situacao = 'cancelado', motivo = 'Registrada no paciente errado', versao = c.versao + 1 \
             from atendimentos a where a.id = $1 and c.id = a.compromisso_id and c.pelo_atendimento and c.situacao <> 'cancelado' \
             returning c.id, c.versao) \
         select id, avisa('compromisso', id, versao), exists (select from lancamentos l where l.compromisso_id = c.id \
             and l.tipo = 'entrada' and l.situacao not in ('confirmado', 'cancelado')) from c",
    )
    .bind(atendimento)
    .fetch_optional(&mut **tx)
    .await?;
    let Some((horario, _, aberta)) = saiu else { return Ok(vec![]) };
    let mut feito = vec![format!("O encaixe de {nome} sai do dia e do que falta receber.")];
    if aberta {
        feito.push("A conta aberta desta visita continua no caixa. Cancele lá.".into());
    }
    feito.extend(financeiro::fica::no_caixa(tx, s, &[horario], financeiro::fica::Volta::default()).await?);
    Ok(feito)
}

#[derive(Deserialize)]
pub struct Engano {
    versao: i32,
    pin: String,
    motivo: String,
}

/// Quem escreveu marca o próprio; o dos outros, quem pode desfazer o dos outros. O texto, a assinatura e o
/// resumo ficam como estão. `feito` diz o que saiu da ficha e o que ainda está nela.
pub async fn marca(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Engano>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarProntuario)?;
    let motivo = motivo(e.motivo)?;
    app.exige_pin(&s, &e.pin).await?;
    let mut tx = app.tx(&s).await?;
    type Achado = (Uuid, String, i32, bool, Uuid, String, bool);
    let (de, situacao, versao, marcado, paciente, nome, assinado): Achado = sqlx::query_as(
        "select a.profissional_id, a.situacao, a.versao, a.enganado_em is not null, a.paciente_id, coalesce(p.nome_social, p.nome), \
             exists (select from receitas r where r.atendimento_id = a.id and r.situacao = 'assinada') \
             or exists (select from documentos d where d.atendimento_id = a.id and d.situacao not in ('rascunho', 'cancelado')) \
         from atendimentos a join pacientes p on p.id = a.paciente_id where a.id = $1 for update of a",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    areas::de_outra(&mut tx, &s).await?.exige(Some(de))?;
    if s.profissional != Some(de) {
        s.exige(Permissao::DesfazerDosOutros)?;
    }
    if situacao == "aberto" {
        return Err(Erro::conflito(
            "aberto",
            "Este atendimento ainda está aberto. Leve o texto para a pessoa certa.",
        ));
    }
    if marcado {
        return Err(Erro::conflito("ja_marcado", "Este registro já está marcado como do paciente errado."));
    }
    if versao != e.versao {
        return Err(Erro::VersaoAntiga);
    }
    let versao: i32 = sqlx::query_scalar(
        "with a as (update atendimentos set enganado_em = now(), enganado_por = $3, enganado_motivo = $4, versao = versao + 1 \
             where id = $2 returning versao), \
         hist as (insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id) \
             values ($1, $5, $3, 'marcou_engano', 'atendimento', $2)) \
         select avisa('atendimento', $2, versao) from a",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(s.usuario)
    .bind(motivo)
    .bind(novo_id())
    .fetch_one(&mut *tx)
    .await?;
    // O arquivo assinado continua guardado, e a página de conferência dele passa a dizer que não vale mais.
    papeis::cancela(&mut tx, "atendimento", id).await?;
    let mut feito = separa_do_atendimento(&mut tx, &s, id, (paciente, &nome), None).await?;
    feito.extend(sai_do_dia(&mut tx, &s, id, &nome).await?);
    feito.extend(o_que_fica(&nascidos(&mut tx, &s, id, paciente).await?, &nome, true));
    if vao_junto(&mut tx, id).await?.iter().any(|t| t == "as imagens") {
        feito.push(format!(
            "Os exames de imagem pedidos nele continuam na ficha de {nome}. Confira de quem são."
        ));
    }
    if assinado {
        feito.push(
            "A receita e o documento já assinados continuam valendo. Se não valem, cancele cada um.".into(),
        );
    }
    tx.commit().await?;
    Ok(Json(json!({ "versao": versao, "feito": feito })))
}
