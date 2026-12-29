-- O desconto da conta chega ao atendimento, tenha a conta sido paga ou não.
--
-- 1. A consulta que termina com a conta em aberto e já com desconto nascia pelo preço cheio, e continuava assim depois de
--    receber: os relatórios e o repasse contavam um dinheiro que nunca entrou.
do $$ declare
  f text := pg_get_functiondef('produz_da_visita(uuid,uuid)'::regprocedure);
  de text := '    if pago.situacao = ''confirmado'' then
      abate := pago.abate * cheio / pago.cheio;
'; begin
  if position(de in f) = 0 then raise exception 'produz_da_visita mudou'; end if;
  execute replace(f, de, '    abate := pago.abate * cheio / pago.cheio;
    if pago.situacao = ''confirmado'' then
');
end $$;

-- 2. Desfez o desconto, ou refez: o atendimento que nasceu depois dele acompanha a conta. O que já existia volta sozinho.
create or replace function solta_quem_atendeu(p_passos uuid[]) returns void language plpgsql set search_path = public, pg_temp as $$
begin
  update producao o set situacao = 'aguarda', recebido_em = null, taxa = 0, versao = o.versao + 1,
      lancamento_id = case when l.situacao = 'cancelado' then null else o.lancamento_id end,
      desconto = case when l.situacao = 'cancelado' then greatest(o.desconto - o.abatido, 0) else o.desconto end,
      abatido = case when l.situacao = 'cancelado' then 0 else o.abatido end,
      desconto_nome = case when l.situacao = 'cancelado' then nullif(o.desconto_nome, 'Abatido no pagamento') else o.desconto_nome end
    from lancamentos l
    where l.clinica_id = clinica_atual() and l.tipo = 'entrada' and l.situacao <> 'confirmado'
      and l.id in (select p.chave::uuid from passo_linhas p where p.clinica_id = clinica_atual() and p.passo_id = any(p_passos) and p.tabela = 'lancamentos')
      and o.clinica_id = l.clinica_id and o.lancamento_id = l.id and o.convenio_id is null
      and (o.situacao = 'recebido' or o.situacao = 'aguarda' and l.situacao = 'cancelado');
  update producao o set desconto = x.proprio + x.certo, abatido = x.certo, versao = o.versao + 1,
      desconto_nome = case when x.certo > 0 then coalesce(o.desconto_nome, 'Abatido no pagamento') else nullif(o.desconto_nome, 'Abatido no pagamento') end
    from (select q.id, q.desconto - q.abatido as proprio, least(l.desconto * q.valor / (l.valor + l.desconto), q.valor - q.desconto + q.abatido) as certo
            from lancamentos l join producao q on q.clinica_id = l.clinica_id and q.lancamento_id = l.id
            where l.clinica_id = clinica_atual() and l.tipo = 'entrada' and l.situacao = 'previsto' and l.valor + l.desconto > 0
              and q.situacao = 'aguarda' and q.convenio_id is null and q.fechamento_id is null
              and exists (select 1 from passo_linhas p where p.clinica_id = l.clinica_id and p.passo_id = any(p_passos) and p.tabela = 'lancamentos'
                          and p.chave = l.id::text and p.antes ->> 'desconto' is distinct from p.depois ->> 'desconto')
              and not exists (select 1 from passo_linhas p where p.clinica_id = l.clinica_id and p.passo_id = any(p_passos) and p.tabela = 'producao'
                              and p.chave = q.id::text)) x
    where o.clinica_id = clinica_atual() and o.id = x.id and o.abatido <> x.certo;
end $$;

-- 3. Cancelar a conta, ou desligar o atendimento dela, tira também o desconto que veio dela. Na linha já repassada por valor
--    fixo o banco recusava, porque só deixava mudar o pagamento. O valor fixo não depende do desconto: o repasse fica igual.
--    O desconto que é só da linha continua preso. Desfazer traz de volta o que saiu.
do $$ declare
  f text := pg_get_functiondef('producao_no_mes()'::regprocedure);
  de text := '    raise exception ''esta linha já foi repassada'''; begin
  if position(de in f) = 0 then raise exception 'producao_no_mes mudou'; end if;
  execute replace(f, de, '    if old.repasse_fixo and new.situacao <> ''cancelado'' and new.lancamento_id is distinct from old.lancamento_id
       and (new.abatido = 0 or desfazendo()) and new.desconto - new.abatido = old.desconto - old.abatido
       and to_jsonb(new) - pagamento - ''{desconto,abatido,desconto_nome}''::text[]
         = to_jsonb(old) - pagamento - ''{desconto,abatido,desconto_nome}''::text[] then
      return new;
    end if;
' || de);
end $$;

-- 4. O que já estava gravado pelo preço cheio. Cada atendimento leva a parte dele no desconto e no que foi devolvido, com
--    a mesma repartição de `acerta`, em producao.rs. Ficam como estão: o que já foi repassado em mês fechado, o que tem
--    desconto escrito à mão, que pode ser este mesmo, e a devolução que já virou ajuste no repasse. Quantos são, diz
--    ferramentas/desconto_antigo.sql, que só lê.
do $$ declare k record; antes text := current_setting('app.clinica', true); begin
  for k in select c.id from clinicas c order by c.id loop
    perform set_config('app.clinica', k.id::text, true);
    update producao o set desconto = x.certo, abatido = x.certo, desconto_nome = coalesce(o.desconto_nome, 'Abatido no pagamento'), versao = o.versao + 1
      from (
        with raiz as (select distinct coalesce(l.parte_de, l.id) as id from lancamentos l
                where l.clinica_id = k.id and l.tipo = 'entrada' and l.situacao <> 'cancelado' and l.desconto > 0),
          conta as (select r.id, sum(l.valor) as pago, sum(l.desconto) as desconto, sum(coalesce(d.valor, 0)) as devolvido
                from raiz r join lancamentos t on t.clinica_id = k.id and t.id = r.id and t.situacao <> 'cancelado' and t.convenio_id is null
                cross join lateral (select t.id, t.valor, t.desconto union all
                  select p.id, p.valor, p.desconto from lancamentos p where p.clinica_id = k.id and p.parte_de = t.id and p.situacao <> 'cancelado') l
                left join lateral (select sum(e.valor) as valor from lancamentos e
                  where e.clinica_id = k.id and e.estorno_de = l.id and e.pacote_id is null and e.situacao <> 'cancelado') d on true
                group by r.id),
          linha as (select q.*, c.pago + c.desconto as cheio, c.desconto + c.devolvido as abate,
                sum(q.valor) over (partition by q.lancamento_id order by q.id) as soma
                from conta c join producao q on q.clinica_id = k.id and q.lancamento_id = c.id and q.situacao <> 'cancelado'
                where c.devolvido < c.pago)
        select q.id, least(div(q.abate * q.soma, q.cheio) - div(q.abate * (q.soma - q.valor), q.cheio), q.valor - q.taxa)::bigint as certo
          from linha q where q.convenio_id is null and q.fechamento_id is null and q.desconto = 0 and q.abatido = 0
            and not exists (select 1 from repasse_ajustes a join lancamentos e on e.clinica_id = k.id and e.id = a.estorno_id and e.estorno_de is not null
                            where a.clinica_id = k.id and a.producao_id = q.id and a.desfeito_em is null)) x
      where o.clinica_id = k.id and o.id = x.id and x.certo > 0;
  end loop;
  perform set_config('app.clinica', coalesce(antes, ''), true);
end $$;
