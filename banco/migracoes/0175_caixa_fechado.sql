-- O mês do caixa que se fecha, o que o profissional já lançou no Receita Saúde e a devolução depois do repasse.

-- O mês fechado. Reabriu, a linha fica como estava, com quem e por quê, e o próximo fechamento é outra.
create table if not exists caixa_fechamentos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  mes date not null check (extract(day from mes) = 1),
  entrou bigint not null check (entrou >= 0),
  saiu bigint not null check (saiu >= 0),
  taxas bigint not null check (taxas >= 0),
  fechado_por uuid not null,
  fechado_em timestamptz not null default now(),
  reaberto_em timestamptz,
  reaberto_por uuid,
  reaberto_motivo text check (length(reaberto_motivo) between 3 and 300),
  primary key (clinica_id, id),
  check (num_nonnulls(reaberto_em, reaberto_por, reaberto_motivo) in (0, 3))
);
create unique index if not exists caixa_que_vale on caixa_fechamentos (clinica_id, mes) where reaberto_em is null;
create or replace trigger caixa_so_reabre before update or delete on caixa_fechamentos for each row execute function fechamento_so_reabre();
select proteger('caixa_fechamentos', 'select, insert, update');
select captura('caixa_fechamentos', p_quando => 'insert,update', p_evento => 'caixa',
  p_anula => $$update caixa_fechamentos set reaberto_em = now(), reaberto_por = $2, reaberto_motivo = coalesce($3, 'Desfeito')
               where clinica_id = ($1 ->> 'clinica_id')::uuid and id = ($1 ->> 'id')::uuid$$);

-- A pasta do contador como saiu no fechamento: as linhas de cada arquivo, o que faltava e quais notas vão com XML.
create table if not exists caixa_pastas (
  clinica_id uuid not null,
  fechamento_id uuid not null,
  parte text not null check (parte ~ '^[a-z-]{3,20}$'),
  linhas jsonb not null check (jsonb_typeof(linhas) = 'array'),
  primary key (clinica_id, fechamento_id, parte),
  foreign key (clinica_id, fechamento_id) references caixa_fechamentos
);
create or replace trigger pasta_nao_muda before update or delete on caixa_pastas for each row execute function nao_muda();
select proteger('caixa_pastas', 'select, insert');

-- Quem fecha pega a fila inteira. Quem mexe no dinheiro divide a fila com os outros, e só espera quem fecha.
create or replace function fila_do_caixa(p_clinica uuid) returns void language sql as $$
  select pg_advisory_xact_lock(hashtextextended('caixa ' || p_clinica, 0))
$$;

-- Dinheiro de mês fechado não entra, não sai e não muda. O nome do paciente e a versão podem.
create or replace function caixa_fechado() returns trigger language plpgsql as $$
declare
  era lancamentos; agora lancamentos; fechado date;
begin
  if tg_op <> 'INSERT' then era := old; end if;
  if tg_op <> 'DELETE' then agora := new; end if;
  if (era.situacao, era.tipo, era.valor, era.taxa, era.forma, era.dia, era.categoria)
     is not distinct from (agora.situacao, agora.tipo, agora.valor, agora.taxa, agora.forma, agora.dia, agora.categoria) then
    return coalesce(new, old);
  end if;
  -- O crédito que paga uma conta é o mesmo dinheiro, no mesmo dia, com outro nome: a soma do mês não muda.
  if coalesce(current_setting('app.mesmo_dinheiro', true), '') = 'sim' then return coalesce(new, old); end if;
  perform pg_advisory_xact_lock_shared(hashtextextended('caixa ' || coalesce(agora.clinica_id, era.clinica_id), 0));
  select f.mes into fechado from caixa_fechamentos f
    where f.clinica_id = coalesce(agora.clinica_id, era.clinica_id) and f.reaberto_em is null
      and f.mes in (case when era.situacao = 'confirmado' then date_trunc('month', era.dia)::date end,
                    case when agora.situacao = 'confirmado' then date_trunc('month', agora.dia)::date end)
    limit 1;
  if fechado is not null then
    raise exception 'o caixa deste mês está fechado' using errcode = 'restrict_violation', constraint = 'caixa_fechado', detail = fechado::text;
  end if;
  return coalesce(new, old);
end $$;
create or replace trigger caixa_fechado_ao_criar before insert on lancamentos
  for each row when (new.situacao = 'confirmado') execute function caixa_fechado();
create or replace trigger caixa_fechado_ao_mudar before update on lancamentos
  for each row when ((old.situacao = 'confirmado' or new.situacao = 'confirmado') and not juntando()) execute function caixa_fechado();
create or replace trigger caixa_fechado_ao_tirar before delete on lancamentos
  for each row when (old.situacao = 'confirmado') execute function caixa_fechado();

-- Quanto de cada linha já repassada voltou depois. O repasse fechado não muda, e a linha também não: a conta é a mesma
-- que o servidor faz na linha aberta, repartida pelo acumulado para nenhum centavo sobrar.
create or replace function voltou_depois_do_repasse() returns table (producao_id uuid, abatido bigint) language sql stable as $$
  with mexidos as (
    select distinct coalesce(o.parte_de, o.id) as raiz from lancamentos d join lancamentos o on o.clinica_id = d.clinica_id and o.id = d.estorno_de
      where d.estorno_de is not null and d.pacote_id is null and d.situacao = 'confirmado' and o.tipo = 'entrada'
    union select l.id from lancamentos l where l.cancelado_em is not null and l.confirmado_em is not null and l.tipo = 'entrada' and l.parte_de is null),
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

-- O que já foi lançado no aplicativo da Receita, por pagamento e por quem atendeu. Mudou depois, a diferença aparece.
create table if not exists receita_saude_marcas (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  lancamento_id uuid not null,
  profissional_id uuid,
  valor bigint not null check (valor > 0),
  lancado_em date not null,
  por uuid not null,
  primary key (clinica_id, id),
  foreign key (clinica_id, lancamento_id) references lancamentos,
  foreign key (clinica_id, profissional_id) references profissionais
);
create unique index if not exists receita_saude_uma_vez on receita_saude_marcas (clinica_id, lancamento_id, profissional_id) nulls not distinct;
select proteger('receita_saude_marcas');
select captura('receita_saude_marcas', p_evento => 'receita_saude');

-- O que precisa ir para o Receita Saúde: cada pagamento de paciente no dia em que entrou, menos o que voltou, de quem
-- atendeu. Pagamento em duas formas é um só, e o de dois profissionais se reparte pelo que cada um fez. O que voltou
-- inteiro só aparece se já tinha sido lançado, porque ali falta cancelar na Receita.
create or replace function receita_saude(p_de date, p_ate date, p_hoje date, p_so uuid[] default null)
returns table (lancamento_id uuid, profissional_id uuid, dia date, paciente_id uuid, valor bigint, o_que text, pagador text,
  pagador_cpf text, paciente text, paciente_cpf text, outro_paga boolean, marca_id uuid, lancado bigint, lancado_em date)
language sql stable as $$
  with um as (select case when count(*) = 1 then (array_agg(f.id))[1] end as so from profissionais f where f.ativo),
  raiz as (
    select l.* from lancamentos l
      where l.parte_de is null and l.estorno_de is null and l.tipo = 'entrada' and l.confirmado_em is not null and l.paciente_id is not null
        and l.convenio_id is null and l.forma is distinct from 'convenio' and l.trazido_de is null
        and l.dia between p_de and p_ate
        and (p_so is null or l.id in (select coalesce(z.parte_de, z.id) from lancamentos z where z.id = any(p_so)))
        and (l.situacao = 'confirmado' or exists (select 1 from receita_saude_marcas m where m.lancamento_id = l.id))),
  pago as (
    select r.*, (select coalesce(sum(x.valor - coalesce((select sum(d.valor) from lancamentos d where d.estorno_de = x.id and d.situacao = 'confirmado'), 0)), 0)
        from lancamentos x where (x.id = r.id or x.parte_de = r.id) and x.situacao = 'confirmado')::bigint as ficou
      from raiz r),
  quem as (
    select p.*, coalesce(x.profissional_id, c.profissional_id, o.profissional_id, um.so) as prof, coalesce(x.peso, 1) as peso, x.nomes
      from um cross join pago p
      left join lateral (select d.profissional_id, greatest(sum(d.valor), 1) as peso, string_agg(distinct q.nome, ', ' order by q.nome) as nomes
        from producao d join procedimentos q on q.id = d.procedimento_id
        where d.lancamento_id = p.id and d.situacao <> 'cancelado' group by d.profissional_id) x on true
      left join compromissos c on c.id = p.compromisso_id and x.profissional_id is null
      left join orcamentos o on o.id = p.orcamento_id and x.profissional_id is null),
  cada as (
    select q.id, q.dia, q.paciente_id, q.descricao, q.prof, q.nomes,
        (div(q.ficou * sum(q.peso) over o, sum(q.peso) over (partition by q.id))
          - div(q.ficou * (sum(q.peso) over o - q.peso), sum(q.peso) over (partition by q.id)))::bigint as parte
      from quem q window o as (partition by q.id order by q.prof)),
  -- Mudou quem atendeu depois de lançado: a marca antiga continua pedindo acerto.
  tudo as (
    select c.id, c.prof, c.dia, c.paciente_id, c.parte, coalesce(c.nomes, c.descricao) as o_que from cada c
    union all
    select p.id, m.profissional_id, p.dia, p.paciente_id, 0, p.descricao from pago p join receita_saude_marcas m on m.lancamento_id = p.id
      where not exists (select 1 from cada c where c.id = p.id and c.prof is not distinct from m.profissional_id))
  select t.id, t.prof, t.dia, t.paciente_id, t.parte, t.o_que, coalesce(r.pagador, g.nome),
      case when r.id is null then g.cpf else coalesce(r.pagador_cpf, case when r.pagador = g.nome then g.cpf end) end,
      a.nome, a.cpf, coalesce(r.pagador, g.nome) <> a.nome, m.id, m.valor, m.lancado_em
    from tudo t join pacientes a on a.id = t.paciente_id
    left join pacientes_ficha f on f.paciente_id = a.id
    left join animais b on b.paciente_id = a.id left join tutores u on u.id = b.tutor_id
    cross join lateral (select u.id is not null or coalesce(a.nascimento > p_hoje - interval '18 years', false) as menor) e
    cross join lateral (select case when e.menor then coalesce(u.nome, f.responsavel_nome, a.nome) else a.nome end as nome,
        case when e.menor and coalesce(u.nome, f.responsavel_nome) is not null then case when u.id is null then f.responsavel_cpf else u.cpf end else a.cpf end as cpf) g
    left join receita_saude_marcas m on m.lancamento_id = t.id and m.profissional_id is not distinct from t.prof
    left join recibo_lancamentos k on k.lancamento_id = t.id and k.vale left join recibos r on r.id = k.recibo_id and r.tipo = 'recibo'
    where t.parte > 0 or m.id is not null
$$;
