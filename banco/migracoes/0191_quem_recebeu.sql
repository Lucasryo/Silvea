-- Quem recebeu é fato do dia do pagamento: o CPF ou o CNPJ que a clínica usava naquele dia e, no CPF, quem atendeu.

-- Os documentos em que a clínica recebeu, cada um com o dia em que passou a valer: [{"desde": null, "cnpj": null},
-- {"desde": "2026-07-01", "cnpj": "..."}]. Sem dia, desde sempre; sem CNPJ, no CPF de quem atende. Vazio, vale o de hoje.
-- `atendeu_id` é quem a pessoa disse que atendeu, quando o pagamento não tem atendimento, horário nem orçamento.
alter table clinica_ficha add column if not exists recebe jsonb not null default '[]';
alter table lancamentos add column if not exists atendeu_id uuid;
do $$ begin
  if not exists (select 1 from pg_constraint where conname = 'clinica_ficha_recebe_check') then
    alter table clinica_ficha add constraint clinica_ficha_recebe_check check (jsonb_typeof(recebe) = 'array');
  end if;
  if not exists (select 1 from pg_constraint where conname = 'lancamentos_atendeu_fkey') then
    alter table lancamentos add constraint lancamentos_atendeu_fkey foreign key (clinica_id, atendeu_id) references profissionais not valid;
  end if;
end $$;

-- Os períodos, um atrás do outro.
create or replace function recebia() returns table (dias daterange, cnpj text) language sql stable as $$
  select daterange(x.desde, lead(x.desde) over (order by x.desde nulls first)), x.cnpj
    from clinica_ficha f cross join lateral jsonb_to_recordset(f.recebe) x(desde date, cnpj text) where f.clinica_id = clinica_atual()
  union all
  select '(,)', c.cnpj from clinicas c where c.id = clinica_atual()
    and not exists (select 1 from clinica_ficha f where f.clinica_id = c.id and f.recebe <> '[]')
$$;
create or replace function dias_no_cpf() returns datemultirange language sql stable as $$
  select coalesce(range_agg(r.dias), '{}') from recebia() r where r.cnpj is null
$$;

-- O dia em que o cadastro nasceu, que está no próprio id. Id de antes, sem hora dentro, sempre existiu.
create or replace function nasceu_em(p_id uuid, p_fuso text) returns date language sql stable as $$
  select case when substr(p_id::text, 15, 1) = '7'
    then (to_timestamp(('x' || substr(replace(p_id::text, '-', ''), 1, 12))::bit(48)::bigint / 1000.0) at time zone p_fuso)::date end
$$;

-- Em que dias cada pessoa atendia sozinha na casa: nesses, o que entrou sem dizer de quem foi é dela.
create or replace function sozinho_no_dia() returns table (profissional_id uuid, dias datemultirange) language sql stable as $$
  with p as (
    select f.id, nasceu_em(f.id, c.fuso) as de, case when not f.ativo then (select max((a.quando at time zone c.fuso)::date) from auditoria a
        where a.alvo_id = f.id and a.alvo = 'profissional' and a.acao = 'desligou') end as ate, f.ativo
      from profissionais f join clinicas c on c.id = f.clinica_id),
  q as (select p.id, case when p.ativo then daterange(p.de, null) else daterange(p.de, greatest(p.ate, p.de)) end as dias
    from p where p.ativo or p.ate is not null)
  select q.id, d.dias from q cross join lateral (select case when (select count(*) from q) = 1 then '{(,)}'::datemultirange
      else datemultirange(q.dias) - coalesce((select range_agg(o.dias) from q o where o.id <> q.id), '{}') end as dias) d
    where not isempty(d.dias)
$$;

-- A regra de quem atendeu, uma só para o recibo, o recibo anual, o estorno e o Receita Saúde: o atendimento ligado ao
-- pagamento, cada um com o peso do que fez; sem ele, o horário, o orçamento, o que a pessoa disse, e quem estava sozinho.
create or replace function quem_atendeu(p_ids uuid[]) returns table (id uuid, profissional_id uuid, peso numeric, nomes text)
language sql stable as $$
  with ligado as materialized (
    select d.lancamento_id, d.profissional_id, d.procedimento_id, d.valor from producao d
      where d.lancamento_id = any(p_ids) and d.situacao <> 'cancelado'),
  servico as materialized (select q.id, q.nome from procedimentos q),
  feito as materialized (
    select d.lancamento_id, d.profissional_id, greatest(sum(d.valor), 1) as peso, string_agg(distinct q.nome, ', ' order by q.nome) as nomes
      from ligado d join servico q on q.id = d.procedimento_id group by 1, 2),
  sem as materialized (
    select l.id, l.dia, l.atendeu_id, l.compromisso_id, l.orcamento_id from lancamentos l
      where l.id = any(p_ids) and not exists (select 1 from feito x where x.lancamento_id = l.id))
  select f.lancamento_id, f.profissional_id, f.peso, f.nomes from feito f
  union all
  select s.id, coalesce(c.profissional_id, o.profissional_id, s.atendeu_id, u.profissional_id), 1, null
    from sem s
      left join lateral (select z.profissional_id from compromissos z where z.id = s.compromisso_id offset 0) c on true
      left join lateral (select z.profissional_id from orcamentos z where z.id = s.orcamento_id offset 0) o on true
      left join sozinho_no_dia() u on s.dia <@ u.dias
$$;

-- O CPF de quem atende: o da ficha dele. O da clínica só é dele se nunca houve outra pessoa atendendo nela.
create or replace function cpf_de_quem_atende(p_profissional uuid) returns text language sql stable as $$
  select coalesce((select x.cpf from profissionais_ficha x where x.profissional_id = p_profissional),
    (select f.cpf from sozinho_no_dia() s join clinica_ficha f on f.clinica_id = clinica_atual()
      where s.profissional_id = p_profissional and s.dias = '{(,)}'))
$$;

-- Quem recebeu cada valor: o CNPJ do dia, ou as pessoas que atenderam, com a parte de cada uma. A devolução, a forma, a
-- sobra e a conta que a sobra pagou são do pagamento de onde saíram. A parte anda pelo acumulado do pagamento inteiro, e a
-- soma é a mesma do Receita Saúde, sem perder centavo.
create or replace function quem_recebeu(p_ids uuid[], p_valores bigint[])
returns table (lancamento_id uuid, cnpj text, profissional_id uuid, nome text, cpf text, registro text, valor bigint)
language sql stable as $$
  with recursive pedido as (select x.id, x.valor from unnest(p_ids, p_valores) x(id, valor)),
  sobe as (
    select p.id as pedido, l.id, coalesce(l.parte_de, l.credito_de, l.veio_de, l.estorno_de) as de, l.dia
      from pedido p cross join lateral (select * from lancamentos z where z.id = p.id offset 0) l
    union all
    select s.pedido, l.id, coalesce(l.parte_de, l.credito_de, l.veio_de, l.estorno_de), l.dia
      from sobe s cross join lateral (select * from lancamentos z where z.id = s.de offset 0) l),
  raiz as materialized (
    select s.pedido, s.id, p.valor, r.cnpj from sobe s join pedido p on p.id = s.pedido join recebia() r on s.dia <@ r.dias where s.de is null),
  pessoas as (
    select r.pedido, r.id, r.valor, a.profissional_id, a.peso,
        sum(a.peso) over (partition by r.pedido order by a.profissional_id) as ate, sum(a.peso) over (partition by r.pedido) as todos,
        sum(r.valor) over (partition by r.id, a.profissional_id order by r.pedido) as ja
      from raiz r join quem_atendeu((select array_agg(distinct z.id) from raiz z where z.cnpj is null)) a on a.id = r.id where r.cnpj is null)
  select r.pedido, r.cnpj, null::uuid, null, null, null, r.valor from raiz r where r.cnpj is not null
  union all
  select p.pedido, null, p.profissional_id, coalesce(f.nome, d.responsavel_nome, d.razao_social),
      case when f.id is null then d.cpf else cpf_de_quem_atende(f.id) end,
      nullif(coalesce(nullif(f.conselho, ''), d.responsavel_registro), ''),
      (div(p.ja * p.ate, p.todos) - div(p.ja * (p.ate - p.peso), p.todos)
        - div((p.ja - p.valor) * p.ate, p.todos) + div((p.ja - p.valor) * (p.ate - p.peso), p.todos))::bigint
    from pessoas p left join profissionais f on f.id = p.profissional_id
    -- Casa sem ninguém que atenda: recebe quem responde por ela.
    left join clinica_ficha d on d.clinica_id = clinica_atual()
      and (not exists (select 1 from profissionais t) or cpf_de_quem_atende(f.id) = d.cpf)
$$;

-- O que precisa ir para o Receita Saúde: um para cada pagamento, no dia em que entrou, menos o que voltou, de quem atendeu.
-- As formas, a sobra e a conta que a sobra pagou são o mesmo pagamento. Aqui só a conta, sem nome nem CPF: é o que o aviso
-- lê a cada mudança do caixa. Sem `p_so`, lê o período de uma vez pelos índices e junta na memória. Com ele, vai aos
-- pagamentos pedidos, um a um: cada `lateral` com `offset 0` é uma ida ao índice, e é a única volta que a função deixa.
-- O que entrou no CNPJ não é de lá: só aparece, zerado, se alguém já lançou.
create or replace function receita_partes(p_de date, p_ate date, p_so uuid[] default null)
returns table (lancamento_id uuid, profissional_id uuid, dia date, paciente_id uuid, valor bigint, o_que text, marca_id uuid,
  lancado bigint, lancado_em date)
language sql stable set enable_nestloop = off set jit = off as $$
  with recursive sobe as (
    select z.id, coalesce(z.parte_de, z.credito_de, z.veio_de) as de from lancamentos z where z.id = any(p_so)
    union select z.id, coalesce(z.parte_de, z.credito_de, z.veio_de) from sobe s cross join lateral (select * from lancamentos l where l.id = s.de offset 0) z),
  entrou as (
    select l.id, l.dia, l.paciente_id, l.situacao, l.valor, l.trazido_de, l.forma, l.confirmado_em from lancamentos l
      where p_so is null and l.dia between p_de and p_ate and coalesce(l.parte_de, l.credito_de, l.veio_de, l.estorno_de) is null
        and l.tipo = 'entrada' and l.confirmado_em is not null and l.paciente_id is not null and l.convenio_id is null
    union all
    select l.id, l.dia, l.paciente_id, l.situacao, l.valor, l.trazido_de, l.forma, l.confirmado_em
      from sobe s cross join lateral (select * from lancamentos z where z.id = s.id offset 0) l
      where p_so is not null and l.dia between p_de and p_ate and coalesce(l.parte_de, l.credito_de, l.veio_de, l.estorno_de) is null
        and l.tipo = 'entrada' and l.confirmado_em is not null and l.paciente_id is not null and l.convenio_id is null),
  raiz as materialized (
    select e.id, e.dia, e.paciente_id, e.situacao, e.valor, e.dia <@ (select dias_no_cpf()) as no_cpf from entrou e
      where e.forma is distinct from 'convenio' and not ja_veio_pago(e.trazido_de, e.confirmado_em, e.forma)
        and (e.dia <@ (select dias_no_cpf()) or exists (select 1 from receita_saude_marcas m where m.lancamento_id = e.id))),
  desce as (
    select r.id as raiz, r.id, r.situacao, r.valor from raiz r where p_so is not null
    union all select d.raiz, l.id, l.situacao, l.valor from desce d
      cross join lateral (select * from lancamentos z where coalesce(z.parte_de, z.credito_de, z.veio_de) = d.id offset 0) l),
  filho as materialized (
    select l.id, coalesce(l.parte_de, l.credito_de, l.veio_de) as de, l.situacao, l.valor from lancamentos l
      where p_so is null and coalesce(l.parte_de, l.credito_de, l.veio_de) is not null),
  topo as (
    select f.id, f.de, f.situacao, f.valor from filho f
    union all select t.id, f.de, t.situacao, t.valor from topo t join filho f on f.id = t.de),
  junto as (
    select * from desce
    union all select r.id, r.id, r.situacao, r.valor from raiz r where p_so is null
    union all select t.de, t.id, t.situacao, t.valor from topo t),
  voltou as (
    select d.estorno_de as id, sum(d.valor) as valor from lancamentos d
      where p_so is null and d.estorno_de is not null and d.situacao = 'confirmado' group by 1
    union all
    select d.estorno_de, sum(d.valor) from junto j cross join lateral (select * from lancamentos z where z.estorno_de = j.id offset 0) d
      where p_so is not null and d.situacao = 'confirmado' group by 1),
  soma as (
    select j.raiz, sum(j.valor - coalesce(v.valor, 0))::bigint as ficou
      from junto j left join voltou v on v.id = j.id where j.situacao = 'confirmado' group by 1),
  pago as materialized (select r.*, case when r.no_cpf then coalesce(s.ficou, 0) else 0 end as ficou from raiz r left join soma s on s.raiz = r.id),
  quem as materialized (
    select p.id, p.dia, p.paciente_id, p.ficou, a.profissional_id as prof, a.peso, a.nomes
      from pago p join quem_atendeu((select array_agg(z.id) from pago z)) a on a.id = p.id),
  cada as (
    select q.id, q.dia, q.paciente_id, q.prof, q.nomes,
        (div(q.ficou * sum(q.peso) over o, sum(q.peso) over (partition by q.id))
          - div(q.ficou * (sum(q.peso) over o - q.peso), sum(q.peso) over (partition by q.id)))::bigint as parte
      from quem q window o as (partition by q.id order by q.prof)),
  -- Mudou quem atendeu depois de lançado: a marca antiga continua pedindo acerto.
  marca as materialized (
    select m.* from receita_saude_marcas m where p_so is null
    union all select m.* from raiz r cross join lateral (select * from receita_saude_marcas z where z.lancamento_id = r.id offset 0) m
      where p_so is not null),
  tudo as (
    select c.id, c.prof, c.dia, c.paciente_id, c.parte, c.nomes from cada c
    union all
    select p.id, m.profissional_id, p.dia, p.paciente_id, 0, null from pago p join marca m on m.lancamento_id = p.id
      where not exists (select 1 from cada c where c.id = p.id and c.prof is not distinct from m.profissional_id))
  select t.id, t.prof, t.dia, t.paciente_id, t.parte, t.nomes, m.id, m.valor, m.lancado_em
    from tudo t left join marca m on m.lancamento_id = t.id and m.profissional_id is not distinct from t.prof
    where t.parte > 0 or m.id is not null
$$;

-- Dizer quem atendeu não muda o dinheiro: cabe também no que já entrou. E a conta que saiu com a consulta volta com ela.
do $$ declare
  f text := pg_get_functiondef('lancamento_fixo()'::regprocedure);
  de text := 'if desfazendo() or to_jsonb(new) - ''versao'' = to_jsonb(old) - ''versao'' then return new; end if;'; begin
  if position('atendeu_id' in f) > 0 then return; end if;
  if position(de in f) = 0 then raise exception 'lancamento_fixo mudou'; end if;
  execute replace(f, de, 'if desfazendo() or to_jsonb(new) - ''{versao,atendeu_id}''::text[] = to_jsonb(old) - ''{versao,atendeu_id}''::text[] then return new; end if;
  if old.situacao = ''cancelado'' and new.situacao = ''previsto'' and old.cancelado_motivo = ''A consulta foi cancelada'' and old.confirmado_em is null
     and to_jsonb(new) - muda = to_jsonb(old) - muda then return new; end if;');
end $$;

-- A conta de uma visita vence no dia dela, nunca antes: quem deu um sinal só deve o resto depois de ser atendido.
create or replace function vence_na_visita(p_visita uuid, p_dia date) returns date language sql stable as $$
  select greatest(p_dia, (select (c.inicio at time zone k.fuso)::date from compromissos c join clinicas k on k.id = c.clinica_id where c.id = p_visita))
$$;

-- Remarcou, o vencimento vai junto. Cancelou, a conta aberta sai, e volta se a visita voltar. A conta que alguém pôs em
-- outro dia fica onde está, e a de orçamento, pacote ou convênio tem o combinado dela.
create or replace function conta_da_visita() returns trigger language plpgsql as $$
declare x record; porque constant text := 'A consulta foi cancelada';
begin
  if new.situacao = 'cancelado' and old.situacao <> 'cancelado' then
    for x in update lancamentos l set situacao = 'cancelado', cancelado_em = now(), cancelado_motivo = porque, versao = versao + 1,
          cancelado_por = coalesce(nullif(current_setting('app.quem', true), '')::uuid, l.criado_por)
        where l.clinica_id = new.clinica_id and l.compromisso_id = new.id and l.tipo = 'entrada' and l.situacao = 'previsto'
          and coalesce(l.convenio_id, l.orcamento_id, l.pacote_id, l.estorno_de) is null
          and not exists (select 1 from producao p where p.clinica_id = l.clinica_id and p.lancamento_id = l.id and p.situacao <> 'cancelado'
            and not (p.automatica and p.situacao = 'aguarda' and p.fechamento_id is null))
        returning l.id, l.versao loop
      update producao set situacao = 'cancelado', lancamento_id = null, explicacao = porque, versao = versao + 1
        where clinica_id = new.clinica_id and lancamento_id = x.id and situacao = 'aguarda';
      perform avisa('caixa', x.id, x.versao);
    end loop;
    return null;
  end if;
  if old.situacao = 'cancelado' and new.situacao <> 'cancelado' then
    for x in update lancamentos l set situacao = 'previsto', cancelado_em = null, cancelado_por = null, cancelado_motivo = null, versao = versao + 1
        where l.clinica_id = new.clinica_id and l.compromisso_id = new.id and l.situacao = 'cancelado' and l.cancelado_motivo = porque
          and l.confirmado_em is null returning l.id, l.versao loop
      perform avisa('caixa', x.id, x.versao);
    end loop;
  end if;
  if new.inicio <> old.inicio or old.situacao = 'cancelado' then
    for x in update lancamentos l set vence_em = d.dia, dia = d.dia, versao = versao + 1
        from (select (new.inicio at time zone k.fuso)::date as dia from clinicas k where k.id = new.clinica_id) d
        where l.clinica_id = new.clinica_id and l.compromisso_id = new.id and l.tipo = 'entrada' and l.situacao = 'previsto' and l.adiado_de is null
          and coalesce(l.convenio_id, l.orcamento_id, l.pacote_id, l.estorno_de) is null and l.vence_em <> d.dia
        returning l.id, l.versao loop
      perform avisa('caixa', x.id, x.versao);
    end loop;
  end if;
  return null;
end $$;
create or replace trigger conta_da_visita after update of inicio, situacao on compromissos for each row
  when ((old.inicio <> new.inicio or (old.situacao = 'cancelado') <> (new.situacao = 'cancelado')) and not desfazendo() and not juntando())
  execute function conta_da_visita();
-- O resto dos sinais que já entraram, de quem ainda vai ser atendido.
update lancamentos l set vence_em = vence_na_visita(l.compromisso_id, l.vence_em), dia = vence_na_visita(l.compromisso_id, l.vence_em), versao = l.versao + 1
  from compromissos c where c.clinica_id = l.clinica_id and c.id = l.compromisso_id and c.inicio > now() and c.situacao <> 'cancelado'
    and l.resto_de is not null and l.situacao = 'previsto' and l.adiado_de is null and coalesce(l.convenio_id, l.orcamento_id, l.pacote_id) is null
    and l.vence_em < vence_na_visita(l.compromisso_id, l.vence_em);

-- O atendimento cujo dinheiro voltou inteiro não pede pagamento sozinho. Recebeu de novo, a marca sai.
alter table producao add column if not exists devolvida_em date;
create or replace function recebeu_de_novo() returns trigger language plpgsql as $$
begin
  new.devolvida_em := null;
  return new;
end $$;
create or replace trigger recebeu_de_novo before update of lancamento_id on producao for each row
  when (new.devolvida_em is not null and new.lancamento_id is not null and not desfazendo() and not juntando()) execute function recebeu_de_novo();

-- Quanto de cada linha já repassada voltou depois, e quanto do que o convênio recusou ele pagou depois. O repasse fechado
-- não muda, e a linha também não: a conta é a mesma que o servidor faz na linha aberta, repartida pelo acumulado para
-- nenhum centavo sobrar.
create or replace function voltou_depois_do_repasse() returns table (producao_id uuid, abatido bigint) language sql stable as $$
  with mexidos as (
    select distinct coalesce(o.parte_de, o.id) as raiz from lancamentos d join lancamentos o on o.clinica_id = d.clinica_id and o.id = d.estorno_de
      where d.estorno_de is not null and d.pacote_id is null and d.situacao = 'confirmado' and o.tipo = 'entrada'
    union select l.id from lancamentos l where l.cancelado_em is not null and l.confirmado_em is not null and l.tipo = 'entrada' and l.parte_de is null
    union select g.origem_id from glosas g where g.recuperado > 0 and g.situacao <> 'cancelada' and g.origem_id is not null),
  conta as (
    select m.raiz, sum(l.valor) as pago, coalesce(sum(l.desconto), 0) as desconto, coalesce(sum(v.voltou), 0) as voltou
      from mexidos m left join lancamentos l on (l.id = m.raiz or l.parte_de = m.raiz) and l.situacao <> 'cancelado'
      left join lateral (select sum(d.valor) as voltou from lancamentos d where d.estorno_de = l.id and d.pacote_id is null and d.situacao <> 'cancelado') v on true
      group by m.raiz),
  linhas as (
    select p.id, p.valor, p.desconto - least(p.abatido, p.desconto) as proprio, p.fechamento_id, c.pago, c.desconto, c.voltou,
        coalesce(g.curto, 0) as curto, coalesce(g.voltou, 0) as recuperou,
        sum(p.valor) over (partition by c.raiz order by p.id) as ate, sum(coalesce(g.curto, 0)) over (partition by c.raiz) as curtos
      from conta c join producao p on p.lancamento_id = c.raiz and p.situacao <> 'cancelado'
      left join lateral (select sum(x.valor) as curto, sum(x.recuperado) as voltou from glosas x
        where x.producao_id = p.id and x.origem_id = c.raiz and x.situacao <> 'cancelada') g on true)
  select id, case when pago is null or voltou >= pago then valor else
      greatest(0, least(valor - proprio,
        div((greatest(desconto - curtos, 0) + voltou) * ate, pago + desconto)
          - div((greatest(desconto - curtos, 0) + voltou) * (ate - valor), pago + desconto) + curto - recuperou)) end::bigint
    from linhas where fechamento_id is not null
$$;

-- Clínica que já tem CNPJ e já deu recibo no CPF, ou já lançou na Receita, trocou no caminho: o dia é o da troca em Dados da
-- clínica, e sem ele o seguinte ao último pagamento no CPF. Sem nenhuma prova, a tela pergunta.
do $$
declare c record; antes text := current_setting('app.clinica', true); ultimo date; trocou date;
begin
  for c in select k.id, k.cnpj, k.fuso from clinicas k where k.cnpj is not null loop
    perform set_config('app.clinica', c.id::text, true);
    continue when exists (select 1 from clinica_ficha f where f.clinica_id = c.id and f.recebe <> '[]');
    select max(d) into ultimo from (
      select max(r.pago_em) as d from recibos r where r.clinica_id = c.id and r.dados ? 'recebeu'
      union all select max(l.dia) from receita_saude_marcas m join lancamentos l on l.clinica_id = m.clinica_id and l.id = m.lancamento_id
        where m.clinica_id = c.id) x;
    continue when ultimo is null;
    select max((a.quando at time zone c.fuso)::date) into trocou from auditoria a
      where a.clinica_id = c.id and a.acao = 'mudou_dados' and a.alvo = 'clinica' and a.detalhe -> 'campos' ? 'cnpj';
    update clinica_ficha set recebe = jsonb_build_array(jsonb_build_object('desde', null, 'cnpj', null),
        jsonb_build_object('desde', greatest(trocou, ultimo + 1), 'cnpj', c.cnpj)) where clinica_id = c.id;
  end loop;
  perform set_config('app.clinica', coalesce(antes, ''), true);
end $$;
