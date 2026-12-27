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
