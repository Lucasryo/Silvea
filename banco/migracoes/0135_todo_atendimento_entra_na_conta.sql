-- Atendimento feito e pago entra na produção e no repasse mesmo quando o tipo não tem serviço na tabela de preços.
--
-- Os tipos que já vêm prontos na clínica nova nasciam sem esse par. O dono punha o preço neles, a pessoa pagava, e
-- `produz_da_visita` desistia calada: quem atendeu ficava com zero, sem aviso nenhum.

-- O serviço do tipo. Se não há, usa o que já existe com este nome, mesmo desligado, ou cria a partir do próprio tipo. Tipo
-- sem preço cria um serviço desligado: ninguém disse quanto custa, e a tabela não inventa. Criar fica fora do desfazer:
-- voltar o fim de uma consulta não pode levar embora o serviço que as outras já usam.
create function servico_do_tipo_ou_novo(p_clinica uuid, p_tipo uuid) returns uuid language plpgsql set search_path = public, pg_temp as $$
declare
  achou uuid := servico_do_tipo(p_clinica, p_tipo); t record; novo uuid; com_nome text; passo text := coalesce(current_setting('app.passo', true), '');
begin
  if achou is not null then return achou; end if;
  select x.nome, coalesce(x.preco, 0) as preco, x.procedimento_id into t from tipos_atendimento x where x.clinica_id = p_clinica and x.id = p_tipo;
  if not found then return null; end if;
  select p.id into achou from procedimentos p where p.clinica_id = p_clinica and (p.id = t.procedimento_id or sem_acento(p.nome) = sem_acento(t.nome))
    order by p.id = t.procedimento_id desc nulls last limit 1;
  if achou is not null then return achou; end if;
  -- A tabela pede de 2 a 120 letras. `rpad` também corta, então só completa o nome de uma letra.
  com_nome := left(t.nome, 120);
  if length(com_nome) < 2 then com_nome := rpad(com_nome, 2, '.'); end if;
  perform set_config('app.passo', '', true);
  insert into procedimentos (clinica_id, id, nome, preco, ativo)
    values (p_clinica, id_em_ordem(), com_nome, t.preco, t.preco > 0) on conflict (clinica_id, nome) do nothing returning id into novo;
  if novo is null then
    -- Duas consultas acabaram juntas, e a outra criou primeiro.
    select p.id into novo from procedimentos p where p.clinica_id = p_clinica and p.nome = com_nome;
  end if;
  update tipos_atendimento x set procedimento_id = novo where x.clinica_id = p_clinica and x.id = p_tipo;
  perform set_config('app.passo', passo, true);
  perform avisa('procedimento', novo, 1);
  return novo;
end $$;

do $$ declare
  f text := pg_get_functiondef('produz_da_visita(uuid,uuid)'::regprocedure);
  troca text[]; trocas text[] := array[
    -- Quem não tem visita sai. Quem não tem par segue: o convênio pergunta, o particular cria.
    ['  if servico.id is null then return null; end if;
',
     '  if c.id is null then return null; end if;
'],
    ['    if c.fora_do_convenio then return null; end if;
',
     '    if c.fora_do_convenio or servico.id is null then return null; end if;
'],
    -- Sem preço na tabela, vale o que foi cobrado da pessoa nesta visita.
    ['  quanto := coalesce(c.preco_do_tipo, servico.preco);
',
     '  quanto := coalesce(c.preco_do_tipo, servico.preco);
  if coalesce(quanto, 0) = 0 then quanto := cobrado_na_visita(p_clinica, p_visita); end if;
'],
    ['  -- Pagou antes de entrar: a linha já nasce ligada',
     '  if servico.id is null then
    -- Em dois passos: a consulta que cria não enxerga o que acabou de criar.
    servico.id := servico_do_tipo_ou_novo(p_clinica, c.tipo_id);
    select p.id, p.nome, p.preco into servico from procedimentos p where p.clinica_id = p_clinica and p.id = servico.id;
  end if;
  -- Pagou antes de entrar: a linha já nasce ligada']];
begin
  foreach troca slice 1 in array trocas loop
    if length(f) - length(replace(f, troca[1], '')) <> length(troca[1]) then raise exception 'produz_da_visita mudou: %', troca[1]; end if;
    f := replace(f, troca[1], troca[2]);
  end loop;
  execute f;
  f := pg_get_functiondef('produz_do_pacote(uuid,uuid)'::regprocedure);
  if position('servico := servico_do_tipo(p_clinica, u.tipo_id);' in f) = 0 then raise exception 'produz_do_pacote mudou'; end if;
  execute replace(f, 'servico := servico_do_tipo(p_clinica, u.tipo_id);', 'servico := servico_do_tipo_ou_novo(p_clinica, u.tipo_id);');
end $$;

-- Quanto se cobrou da pessoa por esta visita, pago ou não, fora o que é de outro caminho: convênio, pacote e orçamento.
-- Conta perdoada inteira não é cobrança.
create function cobrado_na_visita(p_clinica uuid, p_visita uuid) returns bigint language sql stable set search_path = public, pg_temp as $$
  select sum(l.valor + l.desconto + coalesce(p.cheio, 0))::bigint from lancamentos l
    left join lateral (select sum(x.valor + x.desconto) as cheio, sum(x.valor) as valor from lancamentos x
      where x.clinica_id = p_clinica and x.parte_de = l.id and x.situacao <> 'cancelado') p on true
    where l.clinica_id = p_clinica and l.compromisso_id = p_visita and l.tipo = 'entrada' and l.situacao <> 'cancelado' and l.convenio_id is null
      and l.estorno_de is null and l.parte_de is null and l.orcamento_id is null and l.pacote_id is null and l.credito_de is null
      and not exists (select 1 from producao o where o.clinica_id = p_clinica and o.lancamento_id = l.id and o.situacao <> 'cancelado')
    having sum(l.valor + coalesce(p.valor, 0)) > 0
$$;
