-- Só lê. Atendimentos particulares gravados pelo preço cheio, com a conta já em desconto, que a migração 0132 deixa como
-- estão: os repassados em mês fechado e os que têm desconto escrito à mão. Sai uma linha por clínica e mês, sem nome de
-- ninguém. Serve antes e depois da 0132. Valores em centavos.
--   psql "$DATABASE_URL" -f ferramentas/desconto_antigo.sql
begin transaction read only;
do $$ declare k record; mes record; n bigint := 0; begin
  for k in select c.id, c.slug from clinicas c order by c.slug loop
    perform set_config('app.clinica', k.id::text, true);
    for mes in
      with raiz as (select distinct coalesce(l.parte_de, l.id) as id from lancamentos l
              where l.clinica_id = k.id and l.tipo = 'entrada' and l.situacao <> 'cancelado' and l.desconto > 0),
        conta as (select r.id, sum(l.valor) as pago, sum(l.desconto) as desconto
              from raiz r join lancamentos t on t.clinica_id = k.id and t.id = r.id and t.situacao <> 'cancelado' and t.convenio_id is null
              cross join lateral (select t.id, t.valor, t.desconto union all
                select p.id, p.valor, p.desconto from lancamentos p where p.clinica_id = k.id and p.parte_de = t.id and p.situacao <> 'cancelado') l
              group by r.id),
        linha as (select q.*, c.pago + c.desconto as cheio, c.desconto as abate, sum(q.valor) over (partition by q.lancamento_id order by q.id) as soma
              from conta c join producao q on q.clinica_id = k.id and q.lancamento_id = c.id and q.situacao <> 'cancelado'),
        falta as (select q.*, least(div(q.abate * q.soma, q.cheio) - div(q.abate * (q.soma - q.valor), q.cheio), q.valor - q.taxa) as certo
              from linha q where q.convenio_id is null and q.abatido = 0 and (q.fechamento_id is not null and q.desconto = 0 or q.fechamento_id is null and q.desconto > 0))
      select case when q.fechamento_id is null then 'desconto escrito à mão' else 'mês fechado' end as grupo, coalesce(f.mes, q.mes) as mes, count(*) as linhas,
          count(*) filter (where q.repasse_fixo) as fixas, sum(q.certo) as desconto,
          -- O repasse por percentual saiu sobre o preço cheio. O de valor fixo não muda com o desconto.
          coalesce(sum(l.repasse - div((l.valor - q.certo - l.desconto - l.taxa) * g.valor + 5000, 10000)) filter (where g.tipo = 'percentual' and not q.repasse_fixo), 0) as a_mais
        from falta q left join repasse_fechamentos f on f.clinica_id = k.id and f.id = q.fechamento_id
        left join repasse_linhas l on l.clinica_id = k.id and l.fechamento_id = q.fechamento_id and l.producao_id = q.id
        left join repasse_regras g on g.clinica_id = k.id and g.id = l.regra_id
        where q.certo > 0 group by 1, 2 order by 1, 2
    loop
      n := n + mes.linhas;
      raise notice '% | % | % | atendimentos: % (valor fixo: %) | desconto que falta: % | repasse a mais: %', k.slug, mes.grupo, to_char(mes.mes, 'YYYY-MM'), mes.linhas, mes.fixas, mes.desconto, mes.a_mais;
    end loop;
  end loop;
  raise notice 'Total: % atendimentos.', n;
end $$;
rollback;
