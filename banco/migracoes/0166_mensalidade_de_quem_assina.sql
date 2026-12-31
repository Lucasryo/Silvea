-- Quando vence a mensalidade de um mês. De quem não assina, no dia combinado. De quem assina, no dia em que o cartão é
-- cobrado: sem isto, a clínica em dia aparecia atrasada no painel entre o dia combinado e o dia da cobrança.
create function mensalidade_vence(p_clinica uuid, p_mes date) returns date language sql stable set search_path = public, pg_temp as $$
  select coalesce(
    (select case when p_mes = date_trunc('month', x.dia)::date then x.dia
        -- Terminou: dali em diante vale o que se combinar.
        when a.situacao = 'cancelada' then null
        else least(p_mes + extract(day from x.dia)::int, (p_mes + interval '1 month')::date) - 1 end
      from assinaturas a, lateral (select case when a.situacao = 'cancelada' then a.atrasada_desde
          else coalesce(a.pago_ate, a.atrasada_desde, a.cobra_em) end as dia) x
      where a.clinica_id = p_clinica and a.situacao <> 'espera' and p_mes >= date_trunc('month', x.dia)::date),
    (select p_mes + k.dia_vence - 1 from contratos k where k.clinica_id = p_clinica))
$$;
revoke execute on function mensalidade_vence(uuid, date) from public;
grant execute on function mensalidade_vence(uuid, date) to silvea_plataforma;

-- O dinheiro que a Silvea devolveu inteiro saía da conta do cartão e ficava como recebido no painel. Daqui em diante quem
-- acerta é o servidor. Aqui, só o mês em que a única cobrança foi a devolvida.
alter table plataforma_faturas no force row level security;
alter table assinatura_faturas no force row level security;
update plataforma_faturas p set situacao = 'perdoada', em = null, como = null, versao = p.versao + 1
from assinatura_faturas f
where f.clinica_id = p.clinica_id and f.situacao = 'devolvida' and date_trunc('month', f.de)::date = p.mes
  and p.situacao = 'paga' and p.valor = f.valor and p.como in ('Cartão', 'Boleto')
  and not exists (select from assinatura_faturas o where o.clinica_id = p.clinica_id and o.fora <> f.fora
    and date_trunc('month', o.de)::date = p.mes and o.situacao = 'paga');
alter table plataforma_faturas force row level security;
alter table assinatura_faturas force row level security;
