-- 1. Quanto da mensalidade do mês entrou pela cobrança automática. O resto alguém anotou à mão, e a devolução do cartão não
-- mexe nele. A forma não responde: "Cartão" também se escreve à mão.
alter table plataforma_faturas add column pela_cobranca bigint not null default 0 check (pela_cobranca >= 0);

-- 2. O que já está gravado. Vale a última vez que uma pessoa marcou o mês: se foi como pago, o dinheiro não veio da
-- cobrança. A 0166 olhava só a forma, e o mês pago à mão que ela perdoou volta como a pessoa deixou.
alter table plataforma_faturas no force row level security;
alter table assinatura_faturas no force row level security;
alter table plataforma_historico no force row level security;
with a_mao as (
  select * from (
    select distinct on (clinica_id, detalhe ->> 'mes') clinica_id, (detalhe ->> 'mes')::date as mes,
      (quando at time zone 'America/Sao_Paulo')::date as em, detalhe ->> 'situacao' as situacao,
      (detalhe ->> 'valor')::bigint as valor, detalhe ->> 'como' as como
    from plataforma_historico where acao = 'marcou_mensalidade'
    order by clinica_id, detalhe ->> 'mes', quando desc, id desc) u where situacao = 'paga'
), veio as (
  select clinica_id, date_trunc('month', de)::date as mes, sum(valor) filter (where situacao = 'paga')::bigint as entrou,
    bool_or(situacao = 'devolvida') as voltou
  from assinatura_faturas group by 1, 2
), volta as (
  update plataforma_faturas p set situacao = 'paga', valor = m.valor, em = m.em, como = m.como, versao = p.versao + 1
  from a_mao m join veio v using (clinica_id, mes)
  where p.clinica_id = m.clinica_id and p.mes = m.mes and p.situacao = 'perdoada' and v.voltou
)
update plataforma_faturas p set pela_cobranca = least(p.valor, v.entrou)
from veio v
where p.clinica_id = v.clinica_id and p.mes = v.mes and p.situacao = 'paga' and v.entrou > 0
  and not exists (select from a_mao m where m.clinica_id = p.clinica_id and m.mes = p.mes);
alter table plataforma_faturas force row level security;
alter table assinatura_faturas force row level security;
alter table plataforma_historico force row level security;
