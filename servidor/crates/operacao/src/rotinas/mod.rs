//! As rotinas: regras com passos, que o relógio cumpre. Moram na mesma tabela das outras, em `regras`. Aqui ficam o
//! que elas podem ser (`gatilhos`), a conta (`caminho`), os casos (`alvos`), a frase lida (`entende`), a prova no
//! passado (`prova`), o relógio (`relogio`) e o que foi feito (`feitos`).

pub mod alvos;
pub mod caminho;
pub mod entende;
pub mod feitos;
pub mod gatilhos;
pub mod prova;
pub mod relogio;

use std::collections::HashMap;

use nucleo::{Resposta, banco::Tx, modulos};
use serde_json::Value;
use sqlx::FromRow;
use time::{OffsetDateTime, UtcOffset, Weekday};
use uuid::Uuid;

use caminho::{Alvo, Antes, Freios};
use gatilhos::{Gatilho, Passo, SAIDA, Voz};

pub const MODULO: &str = "rotinas";
pub const HORA_BOA: &str = "hora_do_lembrete";
pub const PARADAS: &str = "rotinas";
pub const SEMANA: &str = "mensagens_semana";
pub const SEMANA_PADRAO: i64 = 3;
pub const DIA: &str = "mensagens_dia";
pub const DIA_PADRAO: i64 = 60;

/// A clínica na hora da conta: fuso, freios e como ela fala.
#[derive(Debug, Clone)]
pub struct Cena {
    pub agora: OffsetDateTime,
    pub off: UtcOffset,
    pub clinica: String,
    pub freios: Freios,
    pub paradas: bool,
    pub whatsapp: bool,
    pub areas: Vec<String>,
    pub voz: Voz,
    /// O módulo `hora_do_lembrete` está ligado: cada um recebe na hora em que costuma responder.
    pub hora_de_cada_um: bool,
}

#[derive(FromRow)]
struct Linha {
    fuso_seg: i32,
    nome: String,
    ate: Option<String>,
    semana: Option<i64>,
    dia: Option<i64>,
    paradas: bool,
    whatsapp: bool,
    areas: Option<Vec<String>>,
}

impl Cena {
    /// `agora` vem de quem chama: o teste escolhe a hora.
    pub async fn le(tx: &mut Tx, fuso: &str, agora: OffsetDateTime) -> Resposta<Self> {
        let l: Linha = sqlx::query_as(
            "select extract(epoch from ($2 at time zone $1) - ($2 at time zone 'UTC'))::int as fuso_seg, c.nome, \
               (select valor #>> '{}' from ajustes where chave = 'horario_mensagens') as ate, \
               (select (valor #>> '{}')::bigint from ajustes where chave = $3) as semana, \
               (select (valor #>> '{}')::bigint from ajustes where chave = $4) as dia, \
               exists (select 1 from ajustes where chave = $5 and valor #>> '{}' = 'paradas') as paradas, \
               exists (select 1 from ligacoes l where l.ligacao = 'whatsapp_oficial' and l.ligada and l.segredos is not null \
                         and not exists (select 1 from ligacoes_paradas x where x.ligacao = l.ligacao)) as whatsapp, \
               (select areas from clinica_areas) as areas \
             from clinicas c where c.id = (select clinica_atual())",
        )
        .bind(fuso)
        .bind(agora)
        .bind(SEMANA)
        .bind(DIA)
        .bind(PARADAS)
        .fetch_one(&mut **tx)
        .await?;
        let off = UtcOffset::from_whole_seconds(l.fuso_seg).unwrap_or(UtcOffset::UTC);
        let areas = l.areas.unwrap_or_default();
        let conta = |v: Option<i64>, p| usize::try_from(v.unwrap_or(p)).unwrap_or(0);
        Ok(Self {
            agora: agora.to_offset(off),
            off,
            clinica: l.nome,
            freios: Freios {
                de: 480,
                ate: if l.ate.as_deref() == Some("8a20") { 1200 } else { 1080 },
                semana: conta(l.semana, SEMANA_PADRAO),
                dia: conta(l.dia, DIA_PADRAO),
            },
            paradas: l.paradas,
            whatsapp: l.whatsapp,
            voz: Voz::da(&areas),
            areas,
            hora_de_cada_um: false,
        })
    }

    #[must_use]
    pub fn com(mut self, a: &modulos::Ajustes) -> Self {
        self.hora_de_cada_um = modulos::acha(HORA_BOA).is_some_and(|m| modulos::funciona(a, m));
        self
    }

    /// A rotina serve a esta clínica: o módulo de onde ela tira os casos é da profissão e está ligado.
    pub fn serve(&self, g: &Gatilho, a: &modulos::Ajustes) -> bool {
        g.modulo
            .is_none_or(|m| modulos::acha(m).is_some_and(|m| m.serve(&self.areas) && modulos::funciona(a, m)))
    }

    pub fn escreve(&self, g: &Gatilho, p: &Passo, i: usize, a: &Alvo, quando: OffsetDateTime) -> String {
        let campo = |k: &str| a.campos.get(k).and_then(Value::as_str).unwrap_or_default().to_owned();
        let hora = |k: &str| {
            OffsetDateTime::parse(&campo(k), &time::format_description::well_known::Rfc3339)
                .ok()
                .map(|t| t.to_offset(self.off))
        };
        let inicio = hora("inicio");
        let bicho = a.campos.get("animal").and_then(Value::as_bool).unwrap_or(false);
        let nome = a.nome.as_deref().unwrap_or(self.voz.um);
        let primeiro = nome.split_whitespace().next().unwrap_or(nome);
        let com = |antes: &str| if bicho { format!(" {antes} {primeiro}") } else { String::new() };
        let mut t = p.texto.clone().unwrap_or_else(|| g.texto(p, i).to_owned());
        let n = |k: &str| a.campos.get(k).and_then(Value::as_i64).unwrap_or(0);
        let conta = |k: i64, um: &str, uns: &str| format!("{k} {}", if k == 1 { um } else { uns });
        let trocas = [
            ("nome", a.recebe.clone().unwrap_or_else(|| self.voz.dono.to_owned())),
            ("paciente", nome.to_owned()),
            ("ato", self.voz.ato.to_owned()),
            ("quem", a.profissional.clone().unwrap_or_else(|| "a nossa equipe".into())),
            ("dia", inicio.map(|t| dia_de_gente(t, quando.to_offset(self.off))).unwrap_or_default()),
            ("hora", inicio.map(relogio).unwrap_or_default()),
            ("data", campo("data")),
            ("tipo", campo("tipo")),
            ("preparo", campo("preparo")),
            ("clinica", self.clinica.clone()),
            ("de", com("de")),
            ("para", com("para")),
            ("animal", com("com")),
            ("item", campo("item")),
            ("saldo", conta(n("saldo"), &campo("unidade"), &campo("unidades"))),
            ("entrega", conta(n("entrega"), "dia", "dias")),
            ("resumo", self.resumo(a, &hora, n("quantos"), n("sem"))),
        ];
        for (k, v) in trocas {
            if t.contains('{') {
                t = t.replace(&format!("{{{k}}}"), &v);
            }
        }
        if g.convite && p.fazer == gatilhos::Fazer::Mensagem {
            t += &format!("\n\n{SAIDA}");
        }
        t.chars().take(2000).collect()
    }

    fn resumo(
        &self,
        _: &Alvo,
        hora: &dyn Fn(&str) -> Option<OffsetDateTime>,
        quantos: i64,
        sem: i64,
    ) -> String {
        let (Some(de), Some(ate)) = (hora("primeiro"), hora("ultimo")) else { return String::new() };
        let mut t = if quantos == 1 {
            format!("1 horário, às {}", relogio(de))
        } else {
            format!("{quantos} horários, o primeiro às {} e o último às {}", relogio(de), relogio(ate))
        };
        t += &match sem {
            0 => ". Todos confirmaram.".to_owned(),
            1 => ". 1 ainda não confirmou.".to_owned(),
            n => format!(". {n} ainda não confirmaram."),
        };
        t
    }
}

pub fn relogio(t: OffsetDateTime) -> String {
    format!("{:02}:{:02}", t.hour(), t.minute())
}

pub fn dia_de_gente(t: OffsetDateTime, visto_em: OffsetDateTime) -> String {
    let nome = match t.weekday() {
        Weekday::Monday => "segunda",
        Weekday::Tuesday => "terça",
        Weekday::Wednesday => "quarta",
        Weekday::Thursday => "quinta",
        Weekday::Friday => "sexta",
        Weekday::Saturday => "sábado",
        Weekday::Sunday => "domingo",
    };
    match (t.date() - visto_em.date()).whole_days() {
        0 => "hoje".into(),
        1 => "amanhã".into(),
        _ => format!("{nome}, {:02}/{:02}", t.day(), u8::from(t.month())),
    }
}

/// A hora do meio entre as respostas de cada pessoa em seis meses. Com menos de três dias de resposta não há costume,
/// e vale a hora que a clínica escreveu.
pub async fn na_hora_boa(tx: &mut Tx, cena: &Cena, alvos: &mut [Alvo]) -> Resposta<()> {
    if !cena.hora_de_cada_um || alvos.is_empty() {
        return Ok(());
    }
    let l: Vec<(String, i16)> = sqlx::query_as(
        "select quem, percentile_disc(0.5) within group (order by seg / 60)::smallint \
         from (select fim_do_telefone(telefone) as quem, (extract(epoch from quando)::bigint + $1) / 86400 as dia, \
                      (extract(epoch from quando)::bigint + $1) % 86400 as seg from mensagens_recebidas \
               where quando > $2 - interval '180 days' and quando <= $2 and fim_do_telefone(telefone) is not null) r \
         group by quem having count(distinct dia) >= 3",
    )
    .bind(i64::from(cena.off.whole_seconds()))
    .bind(cena.agora)
    .fetch_all(&mut **tx)
    .await?;
    let l: HashMap<String, i16> = l.into_iter().collect();
    for a in alvos {
        a.hora_boa = a.quem.as_ref().and_then(|q| l.get(q)).copied();
    }
    Ok(())
}

/// Quem da equipe já pediu o mesmo sim: o que a recepção anotou e a mensagem que ela mandou pela fila. Ligação que ninguém
/// atendeu não conta. Quem disse que vai ver já respondeu, e daí em diante a conversa é com a equipe.
pub async fn ja_pediram(tx: &mut Tx, g: &Gatilho, alvos: &mut [Alvo], agora: OffsetDateTime) -> Resposta<()> {
    if g.assunto != "confirmacao" || alvos.is_empty() {
        return Ok(());
    }
    let sobre: Vec<Uuid> = alvos.iter().map(|a| a.sobre).collect();
    // O paciente vai junto porque é por ele que o índice acha: sem isso, cada vez lia todas as mensagens da clínica.
    let de_quem: Vec<Uuid> = alvos.iter().filter_map(|a| a.paciente_id).collect();
    let l: Vec<(Uuid, Option<OffsetDateTime>, OffsetDateTime, bool)> = sqlx::query_as(
        "select compromisso_id, inicio, quando, resposta is not null from pedidos_confirmacao \
           where compromisso_id = any($1) and quando <= $2 and resposta is distinct from 'nao_atendeu' \
         union all \
         select m.assunto_id, null, coalesce(m.enviada_em, m.criada_em), false from mensagens m \
           where m.paciente_id = any($3) and m.assunto = 'confirmacao' and m.assunto_id = any($1) and m.situacao in ('aprovada', 'enviada') \
             and coalesce(m.enviada_em, m.criada_em) <= $2 and not exists (select 1 from rotina_feitos f where f.mensagem_id = m.id)",
    )
    .bind(&sobre)
    .bind(agora)
    .bind(&de_quem)
    .fetch_all(&mut **tx)
    .await?;
    let mut de: HashMap<Uuid, Vec<_>> = HashMap::new();
    for (id, inicio, em, respondeu) in l {
        de.entry(id).or_default().push((inicio, em, respondeu));
    }
    for a in alvos {
        for (inicio, em, respondeu) in de.get(&a.sobre).into_iter().flatten() {
            // Pedido de antes de mudar a hora era para outra hora.
            if inicio.is_some_and(|i| i != a.ancora) || *em < a.nasceu {
                continue;
            }
            a.pediram.push(*em);
            if *respondeu && a.parou_em.is_none_or(|p| *em < p) {
                a.parou_em = Some(*em);
                a.parou_por = Some("respondeu".into());
            }
        }
    }
    Ok(())
}

/// O que as pessoas já receberam desde `de`, somando tudo o que é mensagem, de rotina ou não. `fora` tira da conta as
/// de uma regra, para a prova de uma rotina que já está ligada não contar com ela mesma.
pub async fn ja_receberam(
    tx: &mut Tx,
    de: OffsetDateTime,
    ate: OffsetDateTime,
    off: UtcOffset,
    fora: Option<Uuid>,
) -> Resposta<Antes> {
    let l: Vec<(String, OffsetDateTime, bool)> = sqlx::query_as(
        "select fim_do_telefone(p.telefone), coalesce(m.enviada_em, m.criada_em) as em, f.id is not null \
         from mensagens m join pacientes p on p.id = m.paciente_id left join rotina_feitos f on f.mensagem_id = m.id \
         where m.criada_em >= $1 - interval '8 days' and m.criada_em <= $2 and m.situacao in ('pronta', 'aprovada', 'enviada') \
           and fim_do_telefone(p.telefone) is not null and ($3::uuid is null or f.regra_id is distinct from $3) \
         order by m.criada_em desc limit 50000",
    )
    .bind(de)
    .bind(ate)
    .bind(fora)
    .fetch_all(&mut **tx)
    .await?;
    let mut a = Antes { por_pessoa: HashMap::with_capacity(l.len()), por_dia: HashMap::new() };
    for (quem, em, de_rotina) in l {
        if de_rotina {
            *a.por_dia.entry(em.to_offset(off).date()).or_default() += 1;
        }
        a.por_pessoa.entry(quem).or_default().push(em);
    }
    Ok(a)
}
