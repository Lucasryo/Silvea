//! O paciente marca o próprio horário pelo link. Junta a porta dos documentos com as vagas da agenda, que não se
//! conhecem: por isso mora aqui. Módulo `agendamento_online`.

use agenda::{
    Dia, Hora, traduz,
    vagas::{Procura, Vaga, procura},
};
use axum::{Json, Router, extract::State, http::StatusCode, middleware::map_response, routing::post};
use documentos::{links::Assunto, nao_guarda, porta::Batida};
use nucleo::{
    App, Erro, Resposta,
    banco::Tx,
    clinica::Clinica,
    desfazer::{
        Area,
        Rota::{self, Passo, Sem},
    },
    erro::Corpo,
    eventos::publica,
    modulos, novo_id,
};
use serde::Deserialize;
use serde_json::{Value, json};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

/// Ninguém marca para daqui a pouco sem a recepção saber, nem para daqui a meio ano.
const ANTES: Duration = Duration::hours(2);
const LONGE: Duration = Duration::days(60);
/// Horários futuros que a pessoa pode ter marcado sozinha ao mesmo tempo.
const JUNTOS: i64 = 2;

const DA_PLATAFORMA: &str = "É do painel da Silvea, fora de qualquer clínica. Fica no histórico de lá.";
const DE_FORA: &str = "Ainda não há clínica: nada para desfazer.";
const SO_CONTA: &str = "Só conta que a tela quebrou. Não muda nada.";
const ROTAS: &[(&str, &str, Rota)] = &[
    ("POST", "/p/vagas", Sem("Só mostra os horários livres.")),
    ("POST", "/p/agendar", Passo(&["compromisso.marcou_pelo_link"])),
    ("PUT", "/ia/acordo", Sem("A própria tela liga e desliga, com PIN. O que já saiu não volta.")),
    ("POST", "/ia/perguntas", Sem("Só responde. Não muda nada da clínica.")),
    (
        "POST",
        "/ia/conversa",
        Sem("Só lê a frase. Quem faz é a Silvea, e cada coisa feita tem a própria volta."),
    ),
    (
        "POST",
        "/assistente/conversas/{id}/falas",
        Sem("Só guarda a conversa. O que foi feito tem a própria volta."),
    ),
    ("PUT", "/assistente/jeito", Sem("Muda de novo na própria tela, que oferece Desfazer na hora.")),
    ("DELETE", "/assistente/conversas/{id}", Sem("Traga de volta na própria tela, por 7 dias.")),
    ("POST", "/assistente/conversas/{id}/voltar", Sem("Apague de novo na própria tela.")),
    (
        "POST",
        "/ia/pedidos/{id}/decidir",
        Sem(
            "Só anota o que foi aceito, no pedido e no atendimento. Mandar zero tira a marca, enquanto aberto.",
        ),
    ),
    ("POST", "/atendimentos/{id}/organizar", Sem("Só sugere. O texto muda quando a pessoa aceita.")),
    (
        "PUT",
        "/atendimentos/{id}/ajuda-ia",
        Sem("Toque de novo e desmarca, enquanto a evolução está aberta. Encerrou, fica como está."),
    ),
    (
        "POST",
        "/atendimentos/{id}/gravacoes",
        Sem("Pare ou apague a conversa. O sim do paciente muda na ficha."),
    ),
    ("PUT", "/gravacoes/{id}/pedacos/{n}", Sem("Vai com a conversa, que se apaga inteira.")),
    ("POST", "/gravacoes/{id}/parar", Sem("Comece a ouvir de novo quando quiser.")),
    ("DELETE", "/gravacoes/{id}", Sem("A conversa apagada não volta: foi o que o paciente pediu.")),
    ("POST", "/plataforma/entrar", Sem(DA_PLATAFORMA)),
    ("POST", "/plataforma/entrar/ligar", Sem(DA_PLATAFORMA)),
    ("POST", "/plataforma/entrar/codigo", Sem(DA_PLATAFORMA)),
    ("POST", "/plataforma/sair", Sem(DA_PLATAFORMA)),
    ("POST", "/plataforma/clinicas", Sem(DA_PLATAFORMA)),
    ("PATCH", "/plataforma/clinicas/{id}", Sem(DA_PLATAFORMA)),
    ("PUT", "/plataforma/clinicas/{id}/areas", Sem(DA_PLATAFORMA)),
    ("PUT", "/plataforma/planos/{id}", Sem(DA_PLATAFORMA)),
    ("PUT", "/plataforma/site/planos", Sem(DA_PLATAFORMA)),
    ("PUT", "/plataforma/dados", Sem(DA_PLATAFORMA)),
    ("POST", "/plataforma/clinicas/{id}/anotar", Sem(DA_PLATAFORMA)),
    ("PUT", "/plataforma/clinicas/{id}/recursos/{modulo}", Sem(DA_PLATAFORMA)),
    ("PUT", "/plataforma/recursos/{id}", Sem(DA_PLATAFORMA)),
    ("PUT", "/plataforma/cobranca/{clinica}/{mes}", Sem(DA_PLATAFORMA)),
    ("POST", "/plataforma/equipe", Sem(DA_PLATAFORMA)),
    ("PATCH", "/plataforma/equipe/{id}", Sem(DA_PLATAFORMA)),
    ("POST", "/plataforma/comunicados", Sem(DA_PLATAFORMA)),
    ("POST", "/plataforma/comunicados/{id}/recolher", Sem(DA_PLATAFORMA)),
    ("PATCH", "/plataforma/erros/{id}", Sem(DA_PLATAFORMA)),
    ("PATCH", "/plataforma/regras/{id}", Sem(DA_PLATAFORMA)),
    ("POST", "/plataforma/incidentes", Sem(DA_PLATAFORMA)),
    ("PATCH", "/plataforma/incidentes/{id}", Sem(DA_PLATAFORMA)),
    ("POST", "/plataforma/incidentes/{id}/notas", Sem(DA_PLATAFORMA)),
    ("POST", "/plataforma/canais", Sem(DA_PLATAFORMA)),
    ("PATCH", "/plataforma/canais/{id}", Sem(DA_PLATAFORMA)),
    ("DELETE", "/plataforma/canais/{id}", Sem(DA_PLATAFORMA)),
    ("POST", "/plataforma/canais/{id}/provar", Sem(DA_PLATAFORMA)),
    ("POST", "/plataforma/exportar", Sem(DA_PLATAFORMA)),
    ("DELETE", "/plataforma/sessoes/outras", Sem(DA_PLATAFORMA)),
    ("POST", "/plataforma/registros-de-conselho/{clinica}/{id}", Sem(DA_PLATAFORMA)),
    ("POST", "/plataforma/esperas/{clinica}/{id}/cancelar", Sem(DA_PLATAFORMA)),
    ("DELETE", "/plataforma/sessoes/{id}", Sem(DA_PLATAFORMA)),
    ("POST", "/plataforma/chaves", Sem(DA_PLATAFORMA)),
    ("DELETE", "/plataforma/chaves/{id}", Sem(DA_PLATAFORMA)),
    ("POST", "/plataforma/clinicas/{id}/desconto", Sem(DA_PLATAFORMA)),
    ("DELETE", "/plataforma/clinicas/{id}/desconto", Sem(DA_PLATAFORMA)),
    ("PUT", "/plataforma/clinicas/{id}/limites", Sem(DA_PLATAFORMA)),
    ("PUT", "/plataforma/planos/{id}/limites", Sem(DA_PLATAFORMA)),
    ("POST", "/plataforma/gastos", Sem(DA_PLATAFORMA)),
    ("PATCH", "/plataforma/gastos/{id}", Sem(DA_PLATAFORMA)),
    ("DELETE", "/plataforma/gastos/{id}", Sem(DA_PLATAFORMA)),
    ("PATCH", "/plataforma/implantacao/{clinica}", Sem(DA_PLATAFORMA)),
    ("PATCH", "/plataforma/chamados/{id}", Sem(DA_PLATAFORMA)),
    ("POST", "/plataforma/chamados/{id}/mensagens", Sem(DA_PLATAFORMA)),
    ("POST", "/plataforma/tarefas-da-equipe", Sem(DA_PLATAFORMA)),
    ("PATCH", "/plataforma/tarefas-da-equipe/{id}", Sem(DA_PLATAFORMA)),
    ("DELETE", "/plataforma/tarefas-da-equipe/{id}", Sem(DA_PLATAFORMA)),
    ("PUT", "/plataforma/provedores/{id}", Sem(DA_PLATAFORMA)),
    ("PUT", "/plataforma/provedores/cobranca", Sem(DA_PLATAFORMA)),
    ("POST", "/plataforma/provedores/cobranca/provar", Sem(DA_PLATAFORMA)),
    ("PUT", "/plataforma/provedores/nuvem/{id}", Sem(DA_PLATAFORMA)),
    ("POST", "/plataforma/provedores/nuvem/{id}/provar", Sem(DA_PLATAFORMA)),
    ("POST", "/plataforma/clinicas/{id}/assinatura", Sem(DA_PLATAFORMA)),
    ("POST", "/plataforma/cupons", Sem(DA_PLATAFORMA)),
    ("PUT", "/plataforma/cupons/{id}", Sem(DA_PLATAFORMA)),
    ("PUT", "/plataforma/banners/{lugar}", Sem(DA_PLATAFORMA)),
    ("POST", "/plataforma/provedores/{id}/provar", Sem(DA_PLATAFORMA)),
    ("POST", "/plataforma/ligacoes/{id}/parar", Sem(DA_PLATAFORMA)),
    ("POST", "/plataforma/ligacoes/{id}/voltar", Sem(DA_PLATAFORMA)),
    ("PUT", "/plataforma/abertura/porta", Sem(DA_PLATAFORMA)),
    ("DELETE", "/plataforma/abertura/interesses/{id}", Sem(DA_PLATAFORMA)),
    ("PUT", "/plataforma/clinicas/{id}/email", Sem(DA_PLATAFORMA)),
    ("PUT", "/plataforma/notas/{clinica}/{mes}", Sem(DA_PLATAFORMA)),
    ("POST", "/plataforma/abertura/convites", Sem(DA_PLATAFORMA)),
    ("DELETE", "/plataforma/abertura/convites/{id}", Sem(DA_PLATAFORMA)),
    ("POST", "/plataforma/abertura/pedidos/{id}/aprovar", Sem(DA_PLATAFORMA)),
    ("POST", "/plataforma/abertura/pedidos/{id}/recusar", Sem(DA_PLATAFORMA)),
    ("POST", "/plataforma/clinicas/{id}/teste", Sem(DA_PLATAFORMA)),
    ("POST", "/abertura/comeco", Sem(DE_FORA)),
    ("POST", "/abertura/passo", Sem(DE_FORA)),
    ("POST", "/abertura/endereco", Sem(DE_FORA)),
    ("POST", "/abertura/cupom", Sem(DE_FORA)),
    ("POST", "/abertura/achar", Sem("Só manda um e-mail a quem já entra na clínica.")),
    (
        "POST",
        "/abertura/criar",
        Sem("A clínica nasce inteira. Quem desiste fala com a Silvea, que a encerra."),
    ),
    ("POST", "/abertura/pedido", Sem("Só avisa a Silvea. Recusar tira da fila.")),
    (
        "POST",
        "/interesse",
        Sem("Só guarda um e-mail para avisar. Quem quer sair pede à Silvea, que tira no painel."),
    ),
    ("PUT", "/assinatura/nota", Sem("A própria tela troca de novo.")),
    (
        "PUT",
        "/assinatura/email",
        Sem("Corrigir de novo é na mesma tela. Depois de confirmado, a Silvea corrige pelo painel."),
    ),
    ("POST", "/assinatura/pagar", Sem("Só abre a página de pagamento. Saiu sem pagar, nada acontece.")),
    ("POST", "/assinatura/conferir", Sem("Só pergunta se o pagamento entrou.")),
    ("POST", "/assinatura/mudar/conta", Sem("Só faz a conta da troca de plano.")),
    (
        "POST",
        "/assinatura/mudar",
        Sem("A marcada se desiste na mesma tela. A que subiu já foi paga: mudar de novo é outra troca."),
    ),
    ("DELETE", "/assinatura/mudar", Sem("Mudar outra vez marca de novo.")),
    ("POST", "/termos/aceitar", Sem("O aceite é prova, com a versão, a hora e quem aceitou.")),
    ("POST", "/assinatura/cupom", Sem("Só guarda o cupom para quando assinar, e tirar é na mesma tela.")),
    ("DELETE", "/assinatura/cupom", Sem("Digitar de novo guarda outra vez.")),
    ("POST", "/assinatura/portal", Sem("Só abre a página do cartão e dos recibos.")),
    ("POST", "/chega/cobranca/stripe", Sem("Quem avisa é o serviço de cobrança. Só apressa a conferência.")),
    ("POST", "/ajuda", Sem("A Silvea já recebeu. Quem abriu marca como resolvido.")),
    ("POST", "/ajuda/{id}/mensagens", Sem("A Silvea já leu. Errou, escreve outra.")),
    ("POST", "/ajuda/{id}/resolvido", Sem("Escrever de novo abre outra vez.")),
    ("POST", "/plataforma/tropeco", Sem(SO_CONTA)),
    ("POST", "/tropeco", Sem(SO_CONTA)),
];

pub fn area() -> Area {
    Area::nova("programa", &[], &[], ROTAS)
}

pub fn rotas() -> Router<App> {
    Router::new()
        .route("/p/vagas", post(vagas))
        .route("/p/agendar", post(agenda))
        .layer(map_response(nao_guarda))
}

async fn exige_ligado(app: &App, c: &Clinica) -> Resposta<()> {
    let a = app.ajustes(c.id).await?;
    if modulos::acha("agendamento_online").is_some_and(|m| modulos::estado(&a, m) != "desligado") {
        Ok(())
    } else {
        Err(Erro::ModuloDesligado)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Busca {
    tipo_id: Uuid,
    profissional_id: Option<Uuid>,
    de: Dia,
    /// Sem ele, uma semana.
    dias: Option<i32>,
}

/// As mesmas vagas para quem marca por outro sistema: `ligacoes` não conhece a agenda.
pub fn vagas_livres<'a>(
    tx: &'a mut Tx,
    fuso: &'a str,
    p: ligacoes::Procura,
) -> ligacoes::Futuro<'a, Vec<ligacoes::Livre>> {
    Box::pin(async move {
        let agora = OffsetDateTime::now_utc();
        let p = Procura {
            profissional_id: p.profissional_id,
            tipo_id: p.tipo_id,
            de: Dia(p.de),
            dias: p.dias,
            duracao_min: None,
            online: true,
            minuto: None,
            menos: None,
            maximo: p.maximo,
        };
        let l = procura(tx, fuso, p, agora + ANTES).await?;
        Ok(l.into_iter()
            .filter(|v| v.inicio.0 <= agora + LONGE)
            .map(|v| ligacoes::Livre {
                profissional_id: v.profissional_id,
                sala_id: v.sala_id,
                inicio: v.inicio.0,
                fim: v.fim.0,
            })
            .collect())
    })
}

/// Uma semana, ou até o prazo inteiro quando a semana está cheia, com no máximo 60 horários. Diz o que está livre, nunca o que ocupa o resto.
async fn vagas(State(app): State<App>, b: Batida, Corpo(q): Corpo<Busca>) -> Resposta<Json<Value>> {
    exige_ligado(&app, &b.clinica).await?;
    let (mut tx, _) = b.para(&app, &[Assunto::Agendar]).await?;
    let dias = q.dias.unwrap_or(7);
    if !(1..=60).contains(&dias) {
        return Err(Erro::invalido("periodo_invalido", "Procure em até 60 dias."));
    }
    let agora = OffsetDateTime::now_utc();
    let p = Procura {
        profissional_id: q.profissional_id,
        tipo_id: q.tipo_id,
        de: q.de,
        dias,
        duracao_min: None,
        online: true,
        minuto: None,
        menos: None,
        maximo: 60,
    };
    let mut l = procura(&mut tx, &b.clinica.fuso, p, agora + ANTES).await?;
    tx.commit().await?;
    l.retain(|v| v.inicio.0 <= agora + LONGE);
    let itens: Vec<_> = l
        .iter()
        .map(|v| json!({ "profissional_id": v.profissional_id, "inicio": v.inicio, "fim": v.fim }))
        .collect();
    Ok(Json(json!({ "itens": itens })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pedido {
    id: Option<Uuid>,
    tipo_id: Uuid,
    profissional_id: Uuid,
    inicio: Hora,
}

#[derive(sqlx::FromRow)]
struct Antes {
    dia: Dia,
    /// Hoje ou amanhã: quem marca agora já está dizendo que vem.
    perto: bool,
    /// O mesmo pedido, repetido por queda de rede.
    feito: Option<OffsetDateTime>,
    situacao: Option<String>,
    juntos: i64,
}

async fn agenda(
    State(app): State<App>,
    b: Batida,
    Corpo(e): Corpo<Pedido>,
) -> Resposta<(StatusCode, Json<Value>)> {
    exige_ligado(&app, &b.clinica).await?;
    let id = e.id.unwrap_or_else(novo_id);
    let (mut tx, l) = b.para_mudar(&app, &[Assunto::Agendar]).await?;
    // Trava a ficha antes de contar, em outro comando: dois toques juntos não passam do limite.
    sqlx::query("select 1 from pacientes where id = $1 for no key update")
        .bind(l.paciente_id)
        .execute(&mut *tx)
        .await?;
    let a = sqlx::query_as::<_, Antes>(
        "select ($2 at time zone $3)::date as dia, \
             ($2 at time zone $3)::date <= (now() at time zone $3)::date + 1 as perto, \
             (select c.inicio from compromissos c where c.id = $4 and c.paciente_id = p.id) as feito, \
             (select c.situacao from compromissos c where c.id = $4 and c.paciente_id = p.id) as situacao, \
             (select count(*) from compromissos c join passos x on x.id = any(select s.passo_id from passo_sobre s where s.sobre = c.id) \
                  and x.acao = 'marcou_pelo_link' and x.desfeito_por is null \
              where c.paciente_id = p.id and c.inicio > now() and c.situacao in ('marcado', 'confirmado')) as juntos \
         from pacientes p where p.id = $1",
    )
    .bind(l.paciente_id)
    .bind(e.inicio)
    .bind(&b.clinica.fuso)
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    let pronto = |inicio: Hora, situacao: &str| {
        (StatusCode::CREATED, Json(json!({ "id": id, "inicio": inicio, "situacao": situacao })))
    };
    if let (Some(i), Some(s)) = (a.feito, &a.situacao) {
        return Ok(pronto(Hora(i), s));
    }
    let situacao = if a.perto { "confirmado" } else { "marcado" };
    if a.juntos >= JUNTOS {
        return Err(Erro::conflito(
            "ja_marcou",
            "Você já tem horários marcados por aqui. Para mais um, fale com a clínica.",
        ));
    }
    let agora = OffsetDateTime::now_utc();
    let p = Procura {
        profissional_id: Some(e.profissional_id),
        tipo_id: e.tipo_id,
        de: a.dia,
        dias: 1,
        duracao_min: None,
        online: true,
        minuto: None,
        menos: None,
        maximo: 288,
    };
    let ocupado = || Erro::conflito("horario_ocupado", "Alguém acabou de pegar este horário. Escolha outro.");
    let v: Vaga = procura(&mut tx, &b.clinica.fuso, p, agora + ANTES)
        .await?
        .into_iter()
        .find(|v| v.inicio == e.inicio && v.inicio.0 <= agora + LONGE)
        .ok_or_else(ocupado)?;
    // Quem criou o link responde pelo horário; no histórico, quem marcou é o paciente.
    sqlx::query(
        "with c as (insert into compromissos (clinica_id, id, paciente_id, profissional_id, sala_id, tipo_id, inicio, fim, situacao, marcou_sozinho, criado_por) \
             select $1, $2, $3, $4, $5, $6, $7, $8, $11, true, k.criado_por from links k where k.token_hash = $9 returning id) \
         insert into auditoria (clinica_id, id, acao, alvo, alvo_id) select $1, $10, 'marcou_pelo_link', 'compromisso', id from c",
    )
    .bind(b.clinica.id)
    .bind(id)
    .bind(l.paciente_id)
    .bind(v.profissional_id)
    .bind(v.sala_id)
    .bind(e.tipo_id)
    .bind(v.inicio)
    .bind(v.fim)
    .bind(b.link_resumo().as_slice())
    .bind(novo_id())
    .bind(situacao)
    .execute(&mut *tx)
    .await
    .map_err(|e| match traduz(e.into()) {
        Erro::Conflito { .. } => ocupado(),
        e => e,
    })?;
    publica(&mut tx, b.clinica.id, "compromisso", id, 1).await?;
    tx.commit().await?;
    Ok(pronto(v.inicio, situacao))
}
