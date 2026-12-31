//! De onde saem os casos de cada rotina. A mesma busca serve ao passado e ao agora: ela devolve quando o caso nasceu e
//! quando se resolveu, e a conta de `caminho` decide o que teria saído em cada hora. Só lê.

use nucleo::{Erro, Resposta, banco::Tx};
use time::OffsetDateTime;
use uuid::Uuid;

use super::{caminho::Alvo, gatilhos::Gatilho};

/// Noventa dias de uma clínica com vinte agendas cheias cabem.
pub const CABEM: usize = 25_000;

/// $1 e $2 são o trecho em que o caso aconteceu, $3 o profissional, $4 o fuso e $5 a finalidade da permissão.
macro_rules! alvos {
    ($caso:literal) => {
        concat!(
            "select x.chave, x.sobre, x.paciente_id, coalesce(p.nome_social, p.nome) as nome, \
                    split_part(coalesce(t.nome, p.nome_social, p.nome), ' ', 1) as recebe, \
                    fim_do_telefone(p.telefone) as quem, \
                    (select c.aceita from consentimentos c where c.paciente_id = x.paciente_id and c.finalidade = $5 \
                       order by c.quando desc, c.id desc limit 1) as aceita, \
                    f.curto as profissional, f.usuario_id, x.ancora, x.nasceu, x.parou_em, x.parou_por, x.prazo, x.so_passo, \
                    x.fim, x.campos || jsonb_build_object('animal', t.id is not null) as campos \
             from (",
            $caso,
            ") x left join pacientes p on p.id = x.paciente_id \
             left join animais a on a.paciente_id = x.paciente_id left join tutores t on t.id = a.tutor_id \
             left join profissionais f on f.id = x.profissional_id \
             where ($3::uuid is null or x.profissional_id = $3) \
               and (x.paciente_id is null or (p.junto_de is null and not exists (select 1 from pacientes_ficha k \
                      where k.paciente_id = x.paciente_id and k.falecido_em is not null))) \
             order by x.ancora, x.chave limit 25001"
        )
    };
}

/// A hora está na chave: mudou de horário, é outro caso, e o caminho recomeça do novo.
const CONFIRMA: &str = alvos!(
    "select c.id::text || '/' || extract(epoch from c.inicio)::bigint as chave, c.id as sobre, c.paciente_id, c.profissional_id, \
        c.inicio as ancora, greatest(c.criado_em, m.em) as nasceu, \
        coalesce(e.em, case when c.situacao in ('confirmado', 'cancelado') then c.criado_em end) as parou_em, \
        coalesce(e.por, c.situacao) as parou_por, c.inicio as prazo, null::smallint as so_passo, c.situacao as fim, \
        jsonb_build_object('inicio', c.inicio, 'tipo', y.nome) as campos \
     from compromissos c join tipos_atendimento y on y.id = c.tipo_id \
     left join lateral (select min(h.quando) as em from auditoria h where h.alvo_id = c.id and h.acao = 'mudou_de_lugar' \
         and (h.detalhe ->> 'inicio')::timestamptz = c.inicio) m on true \
     left join lateral (select h.quando as em, split_part(h.acao, '_', 1) as por from auditoria h where c.situacao <> 'marcado' and h.alvo_id = c.id \
         and h.alvo = 'compromisso' and split_part(h.acao, '_', 1) in ('confirmou', 'cancelou', 'chegou', 'comecou') \
         and h.quando >= coalesce(m.em, '-infinity') order by h.id limit 1) e on true \
     where c.inicio >= $1 and c.inicio < $2 and $4::text is not null"
);

const PREPARO: &str = alvos!(
    "select c.id::text || '/' || extract(epoch from c.inicio)::bigint as chave, c.id as sobre, c.paciente_id, c.profissional_id, \
        c.inicio as ancora, greatest(c.criado_em, m.em) as nasceu, \
        case when c.situacao = 'cancelado' then coalesce(e.em, c.criado_em) end as parou_em, c.situacao as parou_por, \
        c.inicio as prazo, null::smallint as so_passo, c.situacao as fim, \
        jsonb_build_object('inicio', c.inicio, 'tipo', y.nome, 'preparo', y.preparo) as campos \
     from compromissos c join tipos_atendimento y on y.id = c.tipo_id and btrim(y.preparo) <> '' \
     left join lateral (select min(h.quando) as em from auditoria h where h.alvo_id = c.id and h.acao = 'mudou_de_lugar' \
         and (h.detalhe ->> 'inicio')::timestamptz = c.inicio) m on true \
     left join lateral (select min(h.quando) as em from auditoria h where h.alvo_id = c.id and h.acao like 'cancelou%') e on true \
     where c.inicio >= $1 and c.inicio < $2 and $4::text is not null"
);

const FALTA: &str = alvos!(
    "select c.id::text as chave, c.id as sobre, c.paciente_id, c.profissional_id, c.inicio as ancora, \
        coalesce(e.em, c.fim) as nasceu, n.em as parou_em, 'remarcou' as parou_por, c.inicio + interval '30 days' as prazo, \
        null::smallint as so_passo, case when n.em is not null then 'voltou' end as fim, \
        jsonb_build_object('inicio', c.inicio, 'tipo', y.nome) as campos \
     from compromissos c join tipos_atendimento y on y.id = c.tipo_id \
     left join lateral (select min(h.quando) as em from auditoria h where h.alvo_id = c.id and h.acao = 'faltou') e on true \
     left join lateral (select min(greatest(n.criado_em, c.inicio)) as em from compromissos n where n.paciente_id = c.paciente_id \
         and n.inicio > c.inicio and n.situacao <> 'cancelado') n on true \
     where c.situacao = 'faltou' and c.inicio >= $1 and c.inicio < $2 and $4::text is not null"
);

/// Cada pessoa da espera tem o seu passo: a segunda só é chamada quando a primeira teve tempo de responder. Só entra quem
/// disse que pode naquele dia e hora, uma vez só mesmo que espere em duas linhas, e o convite não sai quando já falta menos
/// tempo do que a pessoa pediu de aviso. A rotina sai de cena quando alguém da equipe pega, fecha ou chama para a vaga, e
/// não oferece hora bloqueada nem de quem não atende mais. Desmarcar pelo celular, pela resposta do WhatsApp e pela
/// ligação vale igual. Da série desmarcada entram só os próximos dias, como em `abre_vaga`.
/// O `offset 0` é a regra 10 do banco em `docs/OTIMIZACAO.md`: sem ele, cada desmarcado lê todo o passado da agenda.
const VAGA: &str = alvos!(
    "select s.id::text || '/' || e.id as chave, s.id as sobre, e.paciente_id, s.profissional_id, s.quando as ancora, \
        s.quando as nasceu, case when b.fechado then s.quando else least(o.em, e.saiu, g.em) end as parou_em, \
        case when b.fechado then 'bloqueado' when g.em < coalesce(least(o.em, e.saiu), 'infinity') then 'com_gente' else 'ocupado' end as parou_por, \
        s.inicio - make_interval(mins => greatest(60, e.aviso_min)) as prazo, \
        (e.n - 1)::smallint as so_passo, case when o.em is not null then 'ocupado' end as fim, \
        jsonb_build_object('inicio', s.inicio, 'tipo', y.nome) as campos \
     from (select h.quando, c.id, c.inicio, c.fim, c.profissional_id, c.sala_id, c.tipo_id, c.paciente_id from auditoria h \
             join compromissos c on c.id = h.alvo_id and c.situacao = 'cancelado' and c.inicio > h.quando + interval '2 hours' \
             where h.quando >= $1 and h.quando < $2 and h.acao in ('cancelou', 'cancelou_pela_resposta', 'cancelou_pela_ligacao') \
               and h.alvo = 'compromisso' \
           union all \
           select h.quando, c.id, c.inicio, c.fim, c.profissional_id, c.sala_id, c.tipo_id, c.paciente_id from auditoria h \
             join compromissos c on c.serie_id = h.alvo_id and c.situacao = 'cancelado' and c.cancelado_em = h.quando \
               and c.inicio > h.quando + interval '2 hours' and c.inicio <= h.quando + interval '8 days' \
             where h.quando >= $1 and h.quando < $2 and h.acao = 'cancelou' and h.alvo = 'serie') s \
     join tipos_atendimento y on y.id = s.tipo_id \
     cross join lateral (select exists (select 1 from bloqueios k where k.inicio < s.fim and k.fim > s.inicio \
           and (k.profissional_id = s.profissional_id or k.sala_id = s.sala_id or (k.profissional_id is null and k.sala_id is null))) \
         or not exists (select 1 from profissionais d where d.id = s.profissional_id and d.ativo) as fechado) b \
     left join lateral (select min(greatest(n.criado_em, s.quando)) as em \
         from (select s.inicio - interval '12 hours' as de offset 0) d join compromissos n on n.inicio > d.de \
         where n.profissional_id = s.profissional_id and n.situacao <> 'cancelado' and n.inicio < s.fim and n.fim > s.inicio) o on true \
     left join lateral (select min(h.quando) as em from vagas_abertas v join auditoria h on h.alvo_id = v.id and h.alvo = 'vaga' \
         and h.acao in ('pegou', 'fechou', 'chamou') and h.quando >= s.quando \
         where v.profissional_id = s.profissional_id and v.inicio = s.inicio) g on true \
     cross join lateral (select w.*, row_number() over (order by w.criado_em, w.id) as n from ( \
         select distinct on (e.paciente_id) e.id, e.paciente_id, e.criado_em, coalesce(e.aviso_min, 0) as aviso_min, z.saiu \
         from espera e cross join lateral (select case when e.situacao <> 'esperando' then coalesce((select min(h.quando) from auditoria h \
             where h.alvo_id = e.id and h.acao = 'saiu_da_espera'), e.criado_em) end as saiu) z \
         where e.criado_em < s.quando and e.tipo_id = s.tipo_id and e.paciente_id <> s.paciente_id \
           and (e.profissional_id is null or e.profissional_id = s.profissional_id) \
           and (e.dias is null or extract(dow from s.inicio at time zone $4)::smallint = any(e.dias)) \
           and (e.periodos is null or case when extract(hour from s.inicio at time zone $4) < 12 then 'manha' \
                  when extract(hour from s.inicio at time zone $4) < 18 then 'tarde' else 'noite' end = any(e.periodos)) \
           and s.inicio >= s.quando + make_interval(mins => coalesce(e.aviso_min, 0)) \
           and (z.saiu is null or z.saiu > s.quando) \
         order by e.paciente_id, e.criado_em, e.id) w order by w.criado_em, w.id limit 5) e \
     where $4::text is not null"
);

const RETORNO: &str = alvos!(
    "select c.id::text || '/' || c.retorno_em as chave, c.id as sobre, c.paciente_id, c.profissional_id, \
        c.retorno_em::timestamp at time zone $4 as ancora, coalesce(c.terminou_em, c.fim) as nasceu, n.em as parou_em, \
        'marcou' as parou_por, (c.retorno_em + 90)::timestamp at time zone $4 as prazo, null::smallint as so_passo, \
        case when n.em is not null then 'voltou' end as fim, jsonb_build_object('inicio', c.inicio, 'tipo', y.nome) as campos \
     from compromissos c join tipos_atendimento y on y.id = c.tipo_id \
     left join lateral (select min(greatest(n.criado_em, c.inicio)) as em from compromissos n where n.paciente_id = c.paciente_id \
         and n.profissional_id = c.profissional_id and n.inicio > c.inicio and n.situacao not in ('cancelado', 'faltou')) n on true \
     where c.situacao = 'finalizado' and c.retorno_em is not null and c.retorno_dispensado is null \
       and c.retorno_em >= ($1 at time zone $4)::date and c.retorno_em <= ($2 at time zone $4)::date"
);

const ORCAMENTO: &str = alvos!(
    "select o.id::text as chave, o.id as sobre, o.paciente_id, o.profissional_id, o.enviado_em as ancora, o.enviado_em as nasceu, \
        case when o.situacao <> 'enviado' then coalesce(o.respondido_em, o.enviado_em) end as parou_em, o.situacao as parou_por, \
        coalesce((o.valido_ate + 1)::timestamp at time zone $4, o.enviado_em + interval '90 days') as prazo, \
        null::smallint as so_passo, o.situacao as fim, jsonb_build_object('titulo', o.titulo) as campos \
     from orcamentos o where o.enviado_em >= $1 and o.enviado_em < $2 and o.situacao <> 'rascunho'"
);

const CONTA: &str = alvos!(
    "select l.id::text || '/' || l.vence_em as chave, l.id as sobre, l.paciente_id, null::uuid as profissional_id, \
        l.vence_em::timestamp at time zone $4 as ancora, l.criado_em as nasceu, \
        case l.situacao when 'confirmado' then l.confirmado_em when 'cancelado' then l.cancelado_em end as parou_em, \
        l.situacao as parou_por, (l.vence_em + 90)::timestamp at time zone $4 as prazo, null::smallint as so_passo, \
        l.situacao as fim, jsonb_build_object('data', to_char(l.vence_em, 'DD/MM')) as campos \
     from lancamentos l where l.tipo = 'entrada' and l.paciente_id is not null and l.convenio_id is null \
       and l.vence_em >= ($1 at time zone $4)::date and l.vence_em <= ($2 at time zone $4)::date"
);

/// Quem nasceu em 29 de fevereiro faz aniversário no dia 28 dos outros anos.
const ANIVERSARIO: &str = alvos!(
    "select b.id::text || '/' || extract(year from d.dia)::int as chave, b.id as sobre, b.id as paciente_id, null::uuid as profissional_id, \
        d.dia at time zone $4 as ancora, b.criado_em as nasceu, null::timestamptz as parou_em, null::text as parou_por, \
        (d.dia + interval '1 day') at time zone $4 as prazo, null::smallint as so_passo, null::text as fim, '{}'::jsonb as campos \
     from generate_series(($1 at time zone $4)::date::timestamp, ($2 at time zone $4)::date::timestamp, interval '1 day') d(dia) \
     join pacientes b on (extract(month from b.nascimento) * 100 + extract(day from b.nascimento))::int = any (array[ \
         (extract(month from d.dia) * 100 + extract(day from d.dia))::int, \
         case when to_char(d.dia, 'MMDD') = '0228' and to_char(d.dia + interval '1 day', 'MMDD') = '0301' then 229 end]) \
       and b.nascimento is not null and b.junto_de is null"
);

const RESUMO: &str = alvos!(
    "select g.profissional_id::text || '/' || g.dia as chave, g.profissional_id as sobre, null::uuid as paciente_id, g.profissional_id, \
        g.dia::timestamp at time zone $4 as ancora, (g.dia - 60)::timestamp at time zone $4 as nasceu, \
        null::timestamptz as parou_em, null::text as parou_por, g.dia::timestamp at time zone $4 as prazo, \
        null::smallint as so_passo, null::text as fim, \
        jsonb_build_object('quantos', g.quantos, 'primeiro', g.primeiro, 'ultimo', g.ultimo, 'sem', g.sem) as campos \
     from (select c.profissional_id, (c.inicio at time zone $4)::date as dia, count(*) as quantos, min(c.inicio) as primeiro, \
                  max(c.inicio) as ultimo, count(*) filter (where c.situacao = 'marcado') as sem \
           from compromissos c where c.inicio >= $1 and c.inicio < $2 and c.situacao <> 'cancelado' group by 1, 2) g"
);

/// O dia em que o saldo passou a durar menos do que uma entrega leva, com o uso dos 30 dias de antes. Um caso por vez que
/// isso acontece: depois da entrada, a conta recomeça.
const ESTOQUE: &str = alvos!(
    "select z.id::text || '/' || z.dia as chave, z.id as sobre, null::uuid as paciente_id, null::uuid as profissional_id, \
        z.dia::timestamp at time zone $4 as ancora, z.criado_em as nasceu, null::timestamptz as parou_em, null::text as parou_por, \
        (z.dia + 10)::timestamp at time zone $4 as prazo, null::smallint as so_passo, null::text as fim, \
        jsonb_build_object('item', z.nome, 'saldo', z.saldo, 'unidade', z.unidade, 'unidades', z.unidades, 'entrega', z.entrega_dias) as campos \
     from (select w.*, w.pedir and not coalesce(lag(w.pedir) over (partition by w.id order by w.dia), true) as virou \
           from (select q.*, q.saldo <= 0 or (q.uso > 0 and q.saldo * 30 < q.uso * q.entrega_dias) as pedir \
                 from (select i.id, i.nome, i.unidade, i.unidades, i.entrega_dias, i.criado_em, d.dia::date as dia, \
                              coalesce(b.tinha, 0) + coalesce(sum(m.soma) over (partition by i.id order by d.dia rows between unbounded preceding and 1 preceding), 0) as saldo, \
                              -coalesce(sum(m.uso) over (partition by i.id order by d.dia rows between 30 preceding and 1 preceding), 0) as uso \
                       from estoque_itens i \
                       cross join generate_series(($1 at time zone $4)::date - 32, ($2 at time zone $4)::date, interval '1 day') d(dia) \
                       left join (select v.item_id, sum(v.quantidade) as tinha from estoque_movimentos v \
                                  where v.quando < (($1 at time zone $4)::date - 32)::timestamp at time zone $4 group by 1) b on b.item_id = i.id \
                       left join (select v.item_id, (v.quando at time zone $4)::date as dia, sum(v.quantidade) as soma, \
                                         sum(v.quantidade) filter (where v.tipo = 'uso') as uso from estoque_movimentos v \
                                  where v.quando >= (($1 at time zone $4)::date - 32)::timestamp at time zone $4 group by 1, 2) m \
                         on m.item_id = i.id and m.dia = d.dia::date \
                       where i.ativo) q \
                 where q.dia >= ($1 at time zone $4)::date - 1 and q.criado_em < (q.dia - 7)::timestamp at time zone $4) w) z \
     where z.virou"
);

fn busca(g: &Gatilho) -> &'static str {
    match g.id {
        "r_confirma" => CONFIRMA,
        "r_preparo" => PREPARO,
        "r_falta" => FALTA,
        "r_vaga" => VAGA,
        "r_retorno" => RETORNO,
        "r_orcamento" => ORCAMENTO,
        "r_conta" => CONTA,
        "r_aniversario" => ANIVERSARIO,
        "r_resumo" => RESUMO,
        _ => ESTOQUE,
    }
}

/// Os casos que aconteceram entre `de` e `ate`.
///
/// # Errors
/// Quando passa do que dá para mostrar, ou o banco recusa.
pub async fn le(
    tx: &mut Tx,
    g: &Gatilho,
    de: OffsetDateTime,
    ate: OffsetDateTime,
    profissional: Option<Uuid>,
    fuso: &str,
) -> Resposta<Vec<Alvo>> {
    let l: Vec<Alvo> = sqlx::query_as(busca(g))
        .bind(de)
        .bind(ate)
        .bind(profissional)
        .bind(fuso)
        .bind(if g.convite { "campanhas" } else { "mensagens" })
        .fetch_all(&mut **tx)
        .await?;
    if l.len() > CABEM {
        return Err(Erro::invalido("periodo_grande", "É gente demais para mostrar de uma vez. Use 30 dias."));
    }
    Ok(l)
}
