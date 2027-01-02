-- O repasse acompanha o dinheiro. O atendimento já repassado que perdeu o pagamento, ou mudou de serviço ou de quem
-- atendeu, sai do mês fechado: o mês continua como foi guardado, o que ele rendeu lá volta como ajuste, e a linha fica
-- livre para receber de novo e contar no mês aberto.
create or replace function producao_no_mes() returns trigger language plpgsql as $$
declare pagamento text[] := '{situacao,recebido_em,taxa,lancamento_id,explicacao,versao,entrega_id,autorizacao_id,senha,devolvida_em}';
begin
  -- Reabrir solta a linha do fechamento; fechar de novo prende. Só quem mexe em `fechamento_id` passa por aqui.
  if tg_op = 'UPDATE' and old.fechamento_id is distinct from new.fechamento_id and (old.fechamento_id is null or new.fechamento_id is null)
     and to_jsonb(new) - '{fechamento_id,repasse_fixo,mes,mes_feito,versao}'::text[] = to_jsonb(old) - '{fechamento_id,repasse_fixo,mes,mes_feito,versao}'::text[] then
    return new;
  end if;
  if tg_op = 'UPDATE' and old.fechamento_id is not null and new.fechamento_id is null and not new.repasse_fixo
     and (desfazendo() or coalesce(current_setting('app.corrige', true), '') = 'sim') then
    new.mes := mes_aberto(new.clinica_id, greatest(new.dia, new.recebido_em));
    if (old.dia, old.profissional_id, old.procedimento_id, old.convenio_id) is distinct from (new.dia, new.profissional_id, new.procedimento_id, new.convenio_id) then
      new.mes_feito := mes_aberto(new.clinica_id, new.dia);
    end if;
    return new;
  end if;
  if tg_op = 'UPDATE' and old.fechamento_id is null and new.fechamento_id is not null and desfazendo() then
    -- Volta para o mês fechado de onde saiu. Se ele foi reaberto nesse meio tempo, volta como linha aberta.
    if exists (select 1 from repasse_fechamentos f where f.clinica_id = new.clinica_id and f.id = new.fechamento_id and f.reaberto_em is null) then
      return new;
    end if;
    new.fechamento_id := null;
    new.repasse_fixo := false;
  end if;
  if tg_op = 'UPDATE' and old.fechamento_id is not null then
    if old.repasse_fixo and new.situacao <> 'cancelado' and to_jsonb(new) - pagamento = to_jsonb(old) - pagamento then
      return new;
    end if;
    if old.repasse_fixo and new.situacao <> 'cancelado' and new.lancamento_id is distinct from old.lancamento_id
       and (new.abatido = 0 or desfazendo()) and new.desconto - new.abatido = old.desconto - old.abatido
       and to_jsonb(new) - pagamento - '{desconto,abatido,desconto_nome}'::text[]
         = to_jsonb(old) - pagamento - '{desconto,abatido,desconto_nome}'::text[] then
      return new;
    end if;
    raise exception 'esta linha já foi repassada' using errcode = 'restrict_violation', constraint = 'mes_fechado';
  end if;
  if desfazendo() and tg_op = 'UPDATE' then
    -- Volta para o mês em que estava. Se ele fechou nesse meio tempo, conta no primeiro aberto.
    new.mes := mes_aberto(new.clinica_id, new.mes);
    new.mes_feito := mes_aberto(new.clinica_id, new.mes_feito);
    return new;
  end if;
  if tg_op = 'INSERT' or (old.dia, old.recebido_em) is distinct from (new.dia, new.recebido_em) then
    new.mes := mes_aberto(new.clinica_id, greatest(new.dia, new.recebido_em));
  end if;
  if tg_op = 'INSERT' or (old.dia, old.profissional_id, old.procedimento_id, old.convenio_id)
      is distinct from (new.dia, new.profissional_id, new.procedimento_id, new.convenio_id) then
    new.mes_feito := mes_aberto(new.clinica_id, new.dia);
  end if;
  return new;
end $$;

-- O mesmo atendimento pode ter mais de um ajuste: cancelou, entrou, fechou e cancelou de novo.
drop index if exists ajuste_do_estorno;

-- O pagamento da recusa recuperada não vale mais. O ajuste de um mês que já fechou fica onde está: o servidor lança a
-- diferença no mês aberto.
create or replace function recuperado_sai() returns trigger language plpgsql as $$
declare g record;
begin
  for g in select x.*, p.fechamento_id from glosas x join producao p on p.clinica_id = x.clinica_id and p.id = x.producao_id
           where x.clinica_id = new.clinica_id and x.lancamento_id = new.id and x.origem_id is not null and x.situacao = 'recuperada' loop
    if g.ajuste_id is not null then
      perform set_config('app.corrige', 'sim', true);
      update repasse_ajustes set desfeito_em = now(), desfeito_por = new.cancelado_por where clinica_id = new.clinica_id and id = g.ajuste_id and desfeito_em is null
        and mes_aberto(clinica_id, mes) = mes;
      perform set_config('app.corrige', '', true);
    elsif g.fechamento_id is null then
      update producao set desconto = desconto + g.recuperado, abatido = abatido + g.recuperado, desconto_nome = coalesce(desconto_nome, 'Abatido no pagamento'), versao = versao + 1
        where clinica_id = new.clinica_id and id = g.producao_id and situacao = 'recebido' and desconto + taxa + g.recuperado <= valor;
    end if;
    update glosas set situacao = case when recorreu_em is null then 'aberta' else 'recorrida' end, recuperado = 0, lancamento_id = null, ajuste_id = null, respondida_em = null, versao = versao + 1
      where clinica_id = new.clinica_id and id = g.id;
  end loop;
  return null;
end $$;

-- A conta da visita que nasce de novo na troca de serviço, e o dinheiro devolvido que não encolhe o atendimento além do que
-- voltou dele.
create or replace function produz_da_visita(p_clinica uuid, p_visita uuid) returns uuid language plpgsql as $$
<<aqui>>
declare
  c record; servico record; quem uuid; dia date; quanto bigint; novo uuid := id_em_ordem(); a record; pago record;
  cheio bigint; abate bigint := 0; menos bigint; taxa bigint := 0; fuso text;
begin
  -- O que alguém lançou à mão basta quando a visita acaba. Na troca de serviço, a linha da visita nasce de novo ao lado dele.
  if exists (select 1 from producao where clinica_id = p_clinica and compromisso_id = p_visita and situacao <> 'cancelado'
      and (automatica or parte_de is not null or coalesce(current_setting('app.refaz', true), '') <> 'sim')) then return null; end if;
  select u.id into quem from pacote_usos u where u.clinica_id = p_clinica and u.compromisso_id = p_visita and u.vale limit 1;
  if quem is not null then return produz_do_pacote(p_clinica, quem); end if;
  select k.fuso into fuso from clinicas k where k.id = p_clinica;
  select v.*, p.convenio as ficha, p.convenio_id as vinculo, coalesce(pt.preco, t.preco) as preco_do_tipo, t.nome as tipo_nome, t.fora_do_convenio into c
    from compromissos v join pacientes p on p.clinica_id = v.clinica_id and p.id = v.paciente_id
    join tipos_atendimento t on t.clinica_id = v.clinica_id and t.id = v.tipo_id
    left join profissional_tipos pt on pt.clinica_id = v.clinica_id and pt.tipo_id = v.tipo_id and pt.profissional_id = v.profissional_id
    where v.clinica_id = p_clinica and v.id = p_visita;
  select p.id, p.nome, p.preco into servico from procedimentos p where p.clinica_id = p_clinica and p.id = servico_do_tipo(p_clinica, c.tipo_id);
  if c.id is null then return null; end if;
  dia := (c.inicio at time zone fuso)::date;
  if not c.particular then quem := convenio_da_visita(p_clinica, c.convenio_id, nullif(c.ficha, 'Particular'), c.vinculo); end if;

  if quem is not null then
    if c.fora_do_convenio or servico.id is null then return null; end if;
    quanto := coalesce(preco_do_convenio(p_clinica, quem, servico.id, dia), servico.preco);
    -- A sessão sai da autorização que vence antes, e só da que é deste serviço.
    select x.* into a from autorizacoes x
      where x.clinica_id = p_clinica and x.paciente_id = c.paciente_id and x.convenio_id = quem and x.situacao = 'autorizada'
        and (x.vence_em is null or x.vence_em >= dia) and (x.sessoes is null or x.usadas < x.sessoes)
        and (x.procedimento_id = servico.id or x.procedimento_id is null
             and (position(sem_acento(servico.nome) in sem_acento(x.descricao)) > 0 or position(sem_acento(c.tipo_nome) in sem_acento(x.descricao)) > 0))
      order by x.procedimento_id is null, x.vence_em nulls last, x.pedida_em, x.id limit 1 for update;
    if a.id is not null then
      update autorizacoes set usadas = usadas + 1, situacao = case when usadas + 1 >= sessoes then 'usada' else situacao end, versao = versao + 1
        where clinica_id = p_clinica and id = a.id;
      perform avisa('autorizacao', a.id, a.versao + 1);
    end if;
    insert into producao (clinica_id, id, profissional_id, paciente_id, procedimento_id, convenio_id, compromisso_id, dia, valor, automatica, autorizacao_id, senha)
      values (p_clinica, novo, c.profissional_id, c.paciente_id, servico.id, quem, p_visita, dia, quanto, true, a.id, a.senha);
    perform avisa('producao', novo, 1);
    return novo;
  end if;

  -- Convênio que a clínica não cadastrou: não é particular, e também não dá para cobrar.
  if not c.particular and coalesce(c.ficha, 'Particular') <> 'Particular' then return null; end if;
  quanto := coalesce(c.preco_do_tipo, servico.preco);
  if coalesce(quanto, 0) = 0 then quanto := cobrado_na_visita(p_clinica, p_visita); end if;
  if coalesce(quanto, 0) = 0
     -- Já está pago por outro caminho: o plano da clínica ou o orçamento fechado.
     or exists (select 1 from clube_usos u where u.clinica_id = p_clinica and u.paciente_id = c.paciente_id and u.desfeito_em is null
                and (u.compromisso_id = p_visita or u.dia = aqui.dia))
     or exists (select 1 from orcamentos o where o.clinica_id = p_clinica and o.paciente_id = c.paciente_id and o.situacao = 'fechado'
                and o.respondido_em > now() - interval '12 months'
                and exists (select 1 from lancamentos l where l.clinica_id = p_clinica and l.orcamento_id = o.id and l.situacao <> 'cancelado')) then
    return null;
  end if;
  if servico.id is null then
    -- Em dois passos: a consulta que cria não enxerga o que acabou de criar.
    servico.id := servico_do_tipo_ou_novo(p_clinica, c.tipo_id);
    select p.id, p.nome, p.preco into servico from procedimentos p where p.clinica_id = p_clinica and p.id = servico.id;
  end if;
  -- Pagou antes de entrar: a linha já nasce ligada a esse dinheiro, para o balcão não cobrar de novo.
  select l.id, l.situacao, l.dia, l.valor + l.desconto + coalesce(p.cheio, 0) as cheio, l.desconto + coalesce(p.desconto, 0) as abate, coalesce(d.valor, 0) as voltou,
         l.taxa + coalesce(p.taxa, 0) as taxa into pago
    from lancamentos l
    left join lateral (select sum(x.valor + x.desconto)::bigint as cheio, sum(x.desconto)::bigint as desconto, sum(x.taxa)::bigint as taxa from lancamentos x
                       where x.clinica_id = p_clinica and x.parte_de = l.id and x.situacao <> 'cancelado') p on true
    left join lateral (select sum(x.valor)::bigint as valor from lancamentos x where x.clinica_id = p_clinica and x.situacao <> 'cancelado'
                       and (x.estorno_de = l.id or x.estorno_de in (select y.id from lancamentos y where y.clinica_id = p_clinica and y.parte_de = l.id))) d on true
    where l.clinica_id = p_clinica and l.compromisso_id = p_visita and l.tipo = 'entrada' and l.situacao <> 'cancelado' and l.convenio_id is null
      and l.estorno_de is null and l.parte_de is null and l.orcamento_id is null
      and not exists (select 1 from producao o where o.clinica_id = p_clinica and o.lancamento_id = l.id and o.situacao <> 'cancelado')
    order by l.situacao = 'confirmado' desc, l.id limit 1;
  if pago.id is not null and pago.abate + pago.voltou < pago.cheio then
    cheio := least(quanto, pago.cheio);
    -- O que voltou para a pessoa sai antes do que este pagamento tem a mais do que o atendimento, e o que se cobrou de novo
    -- depois da volta fica com a conta nova.
    if pago.voltou > 0 then
      with recursive r as (select l.id, l.valor + l.desconto as v, l.situacao from lancamentos l where l.clinica_id = p_clinica and l.resto_de = pago.id
          union all select l.id, l.valor + l.desconto, l.situacao from r join lancamentos l on l.clinica_id = p_clinica and l.resto_de = r.id)
        select coalesce(sum(v) filter (where situacao <> 'cancelado'), 0) into menos from r;
      if menos < quanto then cheio := least(cheio, quanto - menos); end if;
    end if;
    menos := pago.abate * cheio / pago.cheio;
    abate := least(cheio, menos + greatest(0, pago.voltou - (pago.cheio - pago.abate - cheio + menos)));
    if pago.situacao = 'confirmado' then
      taxa := least(pago.taxa * cheio / pago.cheio, cheio - abate);
    end if;
    insert into producao (clinica_id, id, profissional_id, paciente_id, procedimento_id, compromisso_id, dia, valor, desconto, abatido, desconto_nome, taxa,
                          lancamento_id, situacao, recebido_em, automatica)
      values (p_clinica, novo, c.profissional_id, c.paciente_id, servico.id, p_visita, dia, cheio, abate, abate,
              case when abate > 0 then 'Abatido no pagamento' end, taxa, pago.id,
              case pago.situacao when 'confirmado' then 'recebido' else 'aguarda' end, case pago.situacao when 'confirmado' then pago.dia end, true);
    for pago in with recursive r as (select l.id from lancamentos l where l.clinica_id = p_clinica and l.resto_de = pago.id
                    union all select l.id from r join lancamentos l on l.clinica_id = p_clinica and l.resto_de = r.id)
        select l.id, l.situacao, l.dia, l.valor + l.desconto as cheio, l.desconto as abate, l.taxa, d.voltou from r join lancamentos l on l.clinica_id = p_clinica and l.id = r.id
          cross join lateral (select coalesce(sum(x.valor), 0)::bigint as voltou from lancamentos x where x.clinica_id = p_clinica and x.estorno_de = l.id and x.situacao <> 'cancelado') d
          where l.situacao <> 'cancelado' and l.valor > d.voltou and not exists (select 1 from producao o where o.clinica_id = p_clinica and o.lancamento_id = l.id and o.situacao <> 'cancelado')
          order by l.id loop
      exit when cheio >= quanto;
      abate := least(pago.cheio, quanto - cheio);
      cheio := cheio + abate;
      menos := pago.abate * abate / pago.cheio;
      menos := least(abate, menos + greatest(0, pago.voltou - (pago.cheio - pago.abate - abate + menos)));
      insert into producao (clinica_id, id, profissional_id, paciente_id, procedimento_id, compromisso_id, dia, valor, desconto, abatido, desconto_nome, taxa,
                            lancamento_id, situacao, recebido_em, automatica, parte_de)
        values (p_clinica, id_em_ordem(), c.profissional_id, c.paciente_id, servico.id, p_visita, dia, abate, menos, menos,
                case when menos > 0 then 'Abatido no pagamento' end, case pago.situacao when 'confirmado' then least(pago.taxa * abate / pago.cheio, abate - menos) else 0 end, pago.id,
                case pago.situacao when 'confirmado' then 'recebido' else 'aguarda' end, case pago.situacao when 'confirmado' then pago.dia end, true, novo);
    end loop;
  elsif c.preco_do_tipo > 0 then
    insert into producao (clinica_id, id, profissional_id, paciente_id, procedimento_id, compromisso_id, dia, valor, automatica)
      values (p_clinica, novo, c.profissional_id, c.paciente_id, servico.id, p_visita, dia, quanto, true);
  else
    -- Tipo sem preço e nada pago: a clínica não disse que cobra, e ninguém fica devendo por palpite.
    return null;
  end if;
  perform avisa('producao', novo, 1);
  return novo;
end $$;

create or replace function voltou_depois_do_repasse() returns table (producao_id uuid, abatido bigint) language sql stable as $$
  with mexidos as (
    select distinct coalesce(o.parte_de, o.id) as raiz from lancamentos d join lancamentos o on o.clinica_id = d.clinica_id and o.id = d.estorno_de
      where d.estorno_de is not null and d.pacote_id is null and d.situacao = 'confirmado' and o.tipo = 'entrada'
    union select l.id from lancamentos l where l.cancelado_em is not null and l.confirmado_em is not null and l.tipo = 'entrada' and l.parte_de is null
    union select g.origem_id from glosas g where g.recuperado > 0 and g.situacao <> 'cancelada' and g.origem_id is not null),
  conta as (
    select m.raiz, max(l.compromisso_id::text) filter (where l.id = m.raiz) as visita, sum(l.valor) as pago, coalesce(sum(l.desconto), 0) as desconto, coalesce(sum(v.voltou), 0) as voltou
      from mexidos m left join lancamentos l on (l.id = m.raiz or l.parte_de = m.raiz) and l.situacao <> 'cancelado'
      left join lateral (select sum(d.valor) as voltou from lancamentos d where d.estorno_de = l.id and d.pacote_id is null and d.situacao <> 'cancelado') v on true
      group by m.raiz),
  linhas as (
    select p.id, p.valor, p.desconto - least(p.abatido, p.desconto) as proprio, p.fechamento_id, c.pago, c.desconto, c.voltou,
        coalesce(g.curto, 0) as curto, coalesce(g.voltou, 0) as recuperou,
        case when bool_and(p.compromisso_id::text = c.visita) over (partition by c.raiz) then sum(p.valor) over (partition by c.raiz) end as todas,
        sum(p.valor) over (partition by c.raiz order by p.id) as ate, sum(coalesce(g.curto, 0)) over (partition by c.raiz) as curtos
      from conta c join producao p on p.lancamento_id = c.raiz and p.situacao <> 'cancelado'
      left join lateral (select sum(x.valor) as curto, sum(x.recuperado) as voltou from glosas x
        where x.producao_id = p.id and x.origem_id = c.raiz and x.situacao <> 'cancelada') g on true)
  select id, case when pago is null or voltou >= pago then valor
      -- O que o pagamento da visita tem a mais do que ela volta primeiro, e não encolhe o atendimento.
      when voltou > 0 and todas < pago + desconto then greatest(0, least(valor - proprio,
        div(abate * ate, pago + desconto) - div(abate * (ate - valor), pago + desconto)
          + div(menos * ate, todas) - div(menos * (ate - valor), todas) + curto - recuperou))
      else greatest(0, least(valor - proprio,
        div((abate + voltou) * ate, pago + desconto) - div((abate + voltou) * (ate - valor), pago + desconto) + curto - recuperou)) end::bigint
    from linhas cross join lateral (select greatest(desconto - curtos, 0) as abate) a
    cross join lateral (select greatest(0, voltou - (pago - todas + div(abate * todas, pago + desconto))) as menos) m where fechamento_id is not null
$$;

-- Quem já perdeu o pagamento depois do mês fechado: a linha sai do fechamento e volta a ser cobrada. Se a visita já foi
-- paga de novo e esse dinheiro não tinha atendimento, ele passa a pagar este.
do $$
declare c record; p record; d record; antes text := current_setting('app.clinica', true); corrige text := current_setting('app.corrige', true);
begin
  perform set_config('app.corrige', 'sim', true);
  for c in select id, fuso from clinicas loop
    perform set_config('app.clinica', c.id::text, true);
    for p in select o.id, o.compromisso_id, o.paciente_id, o.convenio_id, o.valor, x.voltou from producao o
        join lateral (select bool_and(l.situacao = 'cancelado') as caiu, coalesce(sum(l.valor) filter (where l.situacao <> 'cancelado'), 0) as pago,
              sum(v.voltou) as devolvido, max(v.quando) as voltou
            from lancamentos l left join lateral (select sum(e.valor) as voltou, max(e.dia) as quando from lancamentos e
              where e.clinica_id = l.clinica_id and e.estorno_de = l.id and e.situacao = 'confirmado') v on true
            where l.clinica_id = o.clinica_id and (l.id = o.lancamento_id or l.parte_de = o.lancamento_id)) x on x.caiu or x.devolvido >= x.pago
        where o.clinica_id = c.id and o.fechamento_id is not null and not o.repasse_fixo and o.situacao = 'recebido' and o.lancamento_id is not null loop
      update producao set fechamento_id = null, situacao = 'aguarda', recebido_em = null, taxa = 0, lancamento_id = null, desconto = greatest(desconto - abatido, 0),
          abatido = 0, desconto_nome = nullif(desconto_nome, 'Abatido no pagamento'), versao = versao + 1, devolvida_em = p.voltou
        where clinica_id = c.id and id = p.id;
      select l.id, l.dia, l.taxa into d from lancamentos l
        where l.clinica_id = c.id and l.compromisso_id = p.compromisso_id and l.paciente_id = p.paciente_id and l.tipo = 'entrada' and l.situacao = 'confirmado'
          and l.convenio_id is not distinct from p.convenio_id and l.valor = p.valor and l.desconto = 0
          and coalesce(l.parte_de, l.estorno_de, l.credito_de, l.orcamento_id, l.pacote_id) is null
          and not exists (select 1 from producao o where o.clinica_id = c.id and o.lancamento_id = l.id and o.situacao <> 'cancelado')
          and not exists (select 1 from lancamentos e where e.clinica_id = c.id and (e.estorno_de = l.id or e.parte_de = l.id) and e.situacao <> 'cancelado')
        order by l.id limit 1;
      if d.id is not null then
        update producao set lancamento_id = d.id, situacao = 'recebido', recebido_em = d.dia, taxa = least(d.taxa, valor - desconto), versao = versao + 1
          where clinica_id = c.id and id = p.id;
      end if;
    end loop;
  end loop;
  perform set_config('app.clinica', coalesce(antes, ''), true), set_config('app.corrige', coalesce(corrige, ''), true);
end $$;
