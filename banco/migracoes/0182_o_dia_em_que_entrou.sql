-- O dinheiro que entra uma vez conta uma vez: no recibo, no recibo anual e no Receita Saúde, mesmo quando sobra, vira crédito
-- e paga outra conta.

-- De qual crédito veio o dinheiro desta conta, e o recibo que já dizia que ele entrou.
alter table lancamentos
  add column if not exists veio_de uuid,
  add column if not exists recibo_de uuid;
do $$ begin
  if not exists (select 1 from pg_constraint where conname = 'lancamentos_veio_de_fkey') then
    alter table lancamentos add constraint lancamentos_veio_de_fkey foreign key (clinica_id, veio_de) references lancamentos;
    alter table lancamentos add constraint lancamentos_recibo_de_fkey foreign key (clinica_id, recibo_de) references recibos;
  end if;
end $$;

-- Trazido de outro sistema já pago: entrou lá, e o papel é de lá. O que chegou em aberto e se pagou aqui conta como todo
-- dinheiro daqui. A importação põe meio-dia em ponto, ou não sabe a forma; quem confirma aqui deixa o instante.
create or replace function ja_veio_pago(trazido_de uuid, confirmado_em timestamptz, forma text) returns boolean language sql stable as $$
  select trazido_de is not null and confirmado_em is not null and (forma is null or confirmado_em = date_trunc('minute', confirmado_em))
$$;
create or replace function ja_veio_pago(l lancamentos) returns boolean language sql stable as $$
  select ja_veio_pago(l.trazido_de, l.confirmado_em, l.forma)
$$;

-- O recibo valendo que já diz este dinheiro: o da conta, ou o do crédito que pagou ela.
create or replace function recibo_deste(p_lancamento uuid) returns uuid language sql stable as $$
  select r.id from recibos r where r.cancelado_em is null and r.id = coalesce(
    (select k.recibo_id from recibo_lancamentos k where k.lancamento_id = p_lancamento and k.vale limit 1),
    (select l.recibo_de from lancamentos l where l.id = p_lancamento))
$$;

-- Um dinheiro, um recibo valendo, também depois que o crédito trocou de conta.
create or replace function recibo_ja_diz() returns trigger language plpgsql as $$
begin
  if exists (select 1 from lancamentos l join recibos r on r.clinica_id = l.clinica_id and r.id = l.recibo_de and r.cancelado_em is null
      where l.clinica_id = new.clinica_id and l.id = new.lancamento_id) then
    raise exception 'este dinheiro já tem recibo' using errcode = 'unique_violation', constraint = 'ja_tem_recibo';
  end if;
  return new;
end $$;
create or replace trigger recibo_ja_diz before insert on recibo_lancamentos for each row execute function recibo_ja_diz();

-- O papel segura o dinheiro. O crédito que paga uma conta é a exceção: o recibo diz o que entrou naquele dia, e isso não muda.
create or replace function dinheiro_com_papel() returns trigger language plpgsql as $$
declare trocou boolean := coalesce(current_setting('app.mesmo_dinheiro', true), '') = 'sim';
begin
  if not (trocou and old.credito_de is not null)
     and exists (select 1 from recibo_lancamentos where lancamento_id = old.id and clinica_id = old.clinica_id and vale)
     or not trocou and old.recibo_de is not null
     and exists (select 1 from recibos where id = old.recibo_de and clinica_id = old.clinica_id and cancelado_em is null) then
    raise exception 'este pagamento tem recibo' using errcode = 'restrict_violation', constraint = 'tem_recibo';
  end if;
  if (new.situacao, new.valor) is distinct from (old.situacao, old.valor) and exists (
      select 1 from nota_lancamentos l join notas n on n.id = l.nota_id and n.clinica_id = l.clinica_id
      where l.lancamento_id = old.id and l.clinica_id = old.clinica_id and l.vale and n.situacao in ('na_fila','emitida')) then
    raise exception 'este pagamento tem nota' using errcode = 'restrict_violation', constraint = 'tem_nota';
  end if;
  return new;
end $$;

-- O que precisa ir para o Receita Saúde: um para cada pagamento, no dia em que entrou, menos o que voltou, de quem atendeu.
-- As formas, a sobra e a conta que a sobra pagou são o mesmo pagamento. Aqui só a conta, sem nome nem CPF: é o que o aviso
-- lê a cada mudança do caixa. Sem `p_so`, lê o período de uma vez pelos índices e junta na memória. Com ele, vai aos
-- pagamentos pedidos, um a um: cada `lateral` com `offset 0` é uma ida ao índice, e é a única volta que a função deixa.
create or replace function receita_partes(p_de date, p_ate date, p_so uuid[] default null)
returns table (lancamento_id uuid, profissional_id uuid, dia date, paciente_id uuid, valor bigint, o_que text, marca_id uuid,
  lancado bigint, lancado_em date)
language sql stable set enable_nestloop = off set jit = off as $$
  with recursive um as (select case when count(*) = 1 then (array_agg(f.id))[1] end as so from profissionais f where f.ativo),
  sobe as (
    select z.id, coalesce(z.parte_de, z.credito_de, z.veio_de) as de from lancamentos z where z.id = any(p_so)
    union select z.id, coalesce(z.parte_de, z.credito_de, z.veio_de) from sobe s cross join lateral (select * from lancamentos l where l.id = s.de offset 0) z),
  entrou as (
    select l.id, l.dia, l.paciente_id, l.compromisso_id, l.orcamento_id, l.situacao, l.valor, l.trazido_de, l.forma, l.confirmado_em from lancamentos l
      where p_so is null and l.dia between p_de and p_ate and coalesce(l.parte_de, l.credito_de, l.veio_de, l.estorno_de) is null
        and l.tipo = 'entrada' and l.confirmado_em is not null and l.paciente_id is not null and l.convenio_id is null
    union all
    select l.id, l.dia, l.paciente_id, l.compromisso_id, l.orcamento_id, l.situacao, l.valor, l.trazido_de, l.forma, l.confirmado_em
      from sobe s cross join lateral (select * from lancamentos z where z.id = s.id offset 0) l
      where p_so is not null and l.dia between p_de and p_ate and coalesce(l.parte_de, l.credito_de, l.veio_de, l.estorno_de) is null
        and l.tipo = 'entrada' and l.confirmado_em is not null and l.paciente_id is not null and l.convenio_id is null),
  raiz as materialized (
    select e.id, e.dia, e.paciente_id, e.compromisso_id, e.orcamento_id, e.situacao, e.valor from entrou e
      where e.forma is distinct from 'convenio' and not ja_veio_pago(e.trazido_de, e.confirmado_em, e.forma)),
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
  pago as materialized (select r.*, coalesce(s.ficou, 0) as ficou from raiz r left join soma s on s.raiz = r.id),
  ligado as materialized (
    select d.lancamento_id, d.profissional_id, d.procedimento_id, d.valor from producao d
      where p_so is null and d.lancamento_id is not null and d.situacao <> 'cancelado'
    union all
    select d.lancamento_id, d.profissional_id, d.procedimento_id, d.valor 
      from raiz r cross join lateral (select * from producao o where o.lancamento_id = r.id offset 0) d
      where p_so is not null and d.situacao <> 'cancelado'),
  servico as materialized (select q.id, q.nome from procedimentos q),
  feito as materialized (
    select d.lancamento_id, d.profissional_id, greatest(sum(d.valor), 1) as peso, string_agg(distinct q.nome, ', ' order by q.nome) as nomes
      from pago p join ligado d on d.lancamento_id = p.id join servico q on q.id = d.procedimento_id group by 1, 2),
  -- Sem atendimento ligado, vale quem está no horário, no orçamento, ou o único da casa.
  sem as materialized (select p.* from pago p where not exists (select 1 from feito x where x.lancamento_id = p.id)),
  quem as (
    select p.id, p.dia, p.paciente_id, p.ficou, x.profissional_id as prof, x.peso, x.nomes from pago p join feito x on x.lancamento_id = p.id
    union all
    select p.id, p.dia, p.paciente_id, p.ficou, coalesce(c.profissional_id, o.profissional_id, um.so), 1, null
      from um cross join sem p
        left join lateral (select z.profissional_id from compromissos z where z.id = p.compromisso_id offset 0) c on true
        left join lateral (select z.profissional_id from orcamentos z where z.id = p.orcamento_id offset 0) o on true),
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

-- Quem paga por um pagamento, e de quem é: os nomes e os CPFs que o aplicativo da Receita pede. O recibo manda; sem ele, paga
-- a própria pessoa, o responsável de quem é menor ou o tutor do animal.
create or replace function quem_pagou(p_lancamento uuid, p_paciente uuid, p_hoje date)
returns table (pagador text, pagador_cpf text, paciente text, paciente_cpf text, outro_paga boolean, descricao text)
language sql stable as $$
  select coalesce(r.pagador, g.nome),
      case when r.id is null then g.cpf else coalesce(r.pagador_cpf, case when r.pagador = g.nome then g.cpf end) end,
      a.nome, a.cpf, coalesce(r.pagador, g.nome) <> a.nome, l.descricao
    from pacientes a join lancamentos l on l.id = p_lancamento
    left join pacientes_ficha f on f.paciente_id = a.id
    left join animais b on b.paciente_id = a.id left join tutores u on u.id = b.tutor_id
    cross join lateral (select u.id is not null or coalesce(a.nascimento > p_hoje - interval '18 years', false) as menor) e
    cross join lateral (select case when e.menor then coalesce(u.nome, f.responsavel_nome, a.nome) else a.nome end as nome,
        case when e.menor and coalesce(u.nome, f.responsavel_nome) is not null then case when u.id is null then f.responsavel_cpf else u.cpf end else a.cpf end as cpf) g
    left join recibo_lancamentos k on k.lancamento_id = l.id and k.vale left join recibos r on r.id = k.recibo_id and r.tipo = 'recibo'
    where a.id = p_paciente
$$;
-- As mesmas linhas, com os nomes.
create or replace function receita_saude(p_de date, p_ate date, p_hoje date, p_so uuid[] default null)
returns table (lancamento_id uuid, profissional_id uuid, dia date, paciente_id uuid, valor bigint, o_que text, pagador text,
  pagador_cpf text, paciente text, paciente_cpf text, outro_paga boolean, marca_id uuid, lancado bigint, lancado_em date)
language sql stable as $$
  select t.lancamento_id, t.profissional_id, t.dia, t.paciente_id, t.valor, coalesce(t.o_que, q.descricao), q.pagador, q.pagador_cpf,
      q.paciente, q.paciente_cpf, q.outro_paga, t.marca_id, t.lancado, t.lancado_em
    from receita_partes(p_de, p_ate, p_so) t cross join lateral quem_pagou(t.lancamento_id, t.paciente_id, p_hoje) q
$$;
