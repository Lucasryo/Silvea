-- O pagamento voltou atrás depois que o atendimento acabou e já contava como recebido. Quem atendeu volta a esperar o
-- dinheiro: nada conta como pago sem ter entrado.
create function solta_quem_atendeu(p_passos uuid[]) returns void language plpgsql set search_path = public, pg_temp as $$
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
end $$;
revoke execute on function solta_quem_atendeu(uuid[]) from public;

-- O mesmo de antes, com a volta do que quem atendeu recebeu.
create or replace function desfaz_passos(p_passos uuid[], p_quem uuid, p_motivo text, p_em jsonb default null) returns jsonb language plpgsql
security definer set search_path = public, pg_temp as $$
declare
  r jsonb; v_estado text; v_regra text; v_tabela text; v_coluna text; v_detalhe text;
begin
  if clinica_atual() is null then raise exception 'sem clínica' using errcode = 'insufficient_privilege'; end if;
  -- Prévia pedida dentro de um pedido que anota: tem nome, e some com a transação.
  perform nomeia_passo('previa', 'passo', null);
  begin
    perform set_config('app.desfaz', 'sim', true);
    -- Dois que trocaram de lugar voltam juntos: o choque só conta no fim.
    set constraints all deferred;
    r := desfaz_linhas(p_passos, p_quem, p_motivo, p_em);
    -- Depois de todas as linhas: a que o próprio passo mexeu já voltou sozinha.
    perform solta_quem_atendeu(p_passos);
    set constraints all immediate;
    set constraints all deferred;
    perform set_config('app.desfaz', '', true);
    return jsonb_build_object('ok', true, 'eventos', r);
  exception
    when lock_not_available or deadlock_detected or serialization_failure then raise;
    when others then
      get stacked diagnostics v_estado = returned_sqlstate, v_regra = constraint_name, v_tabela = table_name,
        v_coluna = column_name, v_detalhe = pg_exception_detail;
      -- Só recusa de regra vira frase. O resto é defeito nosso e sobe inteiro.
      if v_estado not like '23%' and v_estado <> 'DZ001' then raise; end if;
      return jsonb_build_object('ok', false, 'estado', v_estado, 'regra', v_regra, 'tabela', v_tabela, 'coluna', v_coluna, 'detalhe', v_detalhe);
  end;
end $$;
