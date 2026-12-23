-- A Silvea como empresa: de onde vem a receita, quanto se gasta, quem ainda está chegando, quem pediu ajuda e como
-- está a saúde de cada clínica. Vale a regra da 0024: daqui não se lê paciente, prontuário, agenda nem o caixa da
-- clínica. O que vem de dentro dela é contagem, por função que só devolve sim, não ou número.

-- 1. O contrato ganha desconto com dia para acabar, quem cuida da chegada e desde quando está em cada passo.
alter table contratos
  add column desconto bigint check (desconto > 0),
  add column desconto_ate date,
  add column desconto_motivo text check (length(desconto_motivo) between 3 and 200),
  add column passo_desde timestamptz not null default now(),
  add column cuida_id uuid references plataforma_usuarios,
  add constraint desconto_inteiro check (num_nonnulls(desconto, desconto_ate, desconto_motivo) in (0, 3));

create function contrato_no_passo() returns trigger language plpgsql set search_path = public, pg_temp as $$
begin
  if new.passo <> old.passo or (new.situacao = 'implantacao' and old.situacao <> 'implantacao') then
    new.passo_desde := now();
  end if;
  return new;
end $$;
create trigger no_passo before update of passo, situacao on contratos for each row execute function contrato_no_passo();

-- 2. A receita. Uma linha por mudança no que a clínica paga por mês, e nenhuma muda depois. `de` e `para` são o que
-- vale naquele instante, já com o desconto. `cheio` é o valor sem ele: quando o dia passa, a linha do fim do desconto
-- sai da conta sozinha (veja `receita_passos`), sem depender de nenhuma tarefa ter rodado na hora.
create table plataforma_receita (
  id uuid primary key default gen_random_uuid(),
  n bigint generated always as identity unique,
  clinica_id uuid not null references clinicas,
  quando timestamptz not null default now(),
  tipo text not null check (tipo in ('entrou','mudou','suspendeu','voltou','saiu')),
  contava boolean not null,
  conta boolean not null,
  de bigint not null check (de >= 0),
  para bigint not null check (para >= 0),
  cheio bigint not null check (cheio >= para),
  desconto_ate date,
  motivo text check (length(motivo) <= 300),
  -- Montada depois do fato, pela migração, com o que o contrato e o histórico contavam.
  deduzido boolean not null default false,
  anotado_em timestamptz not null default now(),
  check (contava or de = 0), check (conta or (para = 0 and cheio = 0))
);
create index receita_da_clinica on plataforma_receita (clinica_id, n desc);
create index receita_no_tempo on plataforma_receita (quando);
alter table plataforma_receita enable row level security;
alter table plataforma_receita force row level security;
create policy da_plataforma on plataforma_receita to silvea_plataforma using (true) with check (true);
grant select, insert on plataforma_receita to silvea_plataforma;

-- Compara o contrato com a última linha e anota a diferença. Clínica chegando não conta até ficar ativa.
create function receita_anota(p_clinica uuid, p_motivo text, p_em timestamptz default now(), p_deduzido boolean default false) returns void
language plpgsql set search_path = public, pg_temp as $$
declare
  k contratos; ult plataforma_receita; preco bigint; dia date := (p_em at time zone 'America/Sao_Paulo')::date;
  v_conta boolean; contava boolean; v_cheio bigint; v_para bigint; v_de bigint; ate date; antes_ate date; v_tipo text;
begin
  -- Um por vez: dois preços mudando juntos partiriam a conta no mesmo ponto.
  perform pg_advisory_xact_lock(7084, 1);
  select * into k from contratos where clinica_id = p_clinica;
  if not found then return; end if;
  select p.preco into preco from planos p where p.id = k.plano_id;
  select * into ult from plataforma_receita r where r.clinica_id = p_clinica order by r.n desc limit 1;
  v_conta := k.situacao in ('ativa', 'atencao');
  contava := coalesce(ult.conta, false);
  v_cheio := case when v_conta then coalesce(k.valor, preco) else 0 end;
  ate := case when v_conta and k.desconto_ate >= dia then k.desconto_ate end;
  v_para := case when ate is null then v_cheio else greatest(0, v_cheio - k.desconto) end;
  antes_ate := case when ult.desconto_ate >= dia then ult.desconto_ate end;
  v_de := case when ult.desconto_ate < dia then ult.cheio else coalesce(ult.para, 0) end;
  v_tipo := case
    when v_conta and contava then case when (v_para, v_cheio, ate) is distinct from (v_de, ult.cheio, antes_ate) then 'mudou' end
    when v_conta then case when exists (select from plataforma_receita r where r.clinica_id = p_clinica and r.conta) then 'voltou' else 'entrou' end
    when contava then case k.situacao when 'encerrada' then 'saiu' else 'suspendeu' end
    when k.situacao = 'encerrada' and ult.tipo = 'suspendeu' then 'saiu' end;
  if v_tipo is null then return; end if;
  insert into plataforma_receita (clinica_id, quando, tipo, contava, conta, de, para, cheio, desconto_ate, motivo, deduzido)
  values (p_clinica, greatest(p_em, ult.quando), v_tipo, contava, v_conta, v_de, v_para, v_cheio, ate, left(p_motivo, 300), p_deduzido);
end $$;

create function contrato_na_receita() returns trigger language plpgsql set search_path = public, pg_temp as $$
begin
  perform receita_anota(new.clinica_id, case
    when tg_op = 'INSERT' then 'Contrato novo'
    when new.situacao <> old.situacao then coalesce(new.aviso, case when new.situacao = 'ativa' then 'Ficou ativa' else 'Mudou a situação' end)
    when new.plano_id <> old.plano_id then 'Do plano ' || (select nome from planos where id = old.plano_id) || ' para o ' || (select nome from planos where id = new.plano_id)
    when new.desconto is null and old.desconto is not null then 'Desconto retirado'
    when (new.desconto, new.desconto_ate) is distinct from (old.desconto, old.desconto_ate) then new.desconto_motivo
    when new.valor is null and old.valor is not null then 'Voltou ao preço do plano'
    when new.valor is distinct from old.valor then 'Valor combinado' end,
    -- Cliente antigo que entra de uma vez já pagando: conta desde o dia do contrato, e fica dito que foi deduzido.
    case when tg_op = 'INSERT' then least(now(), new.desde::timestamp at time zone 'America/Sao_Paulo') else now() end,
    tg_op = 'INSERT' and new.desde < (now() at time zone 'America/Sao_Paulo')::date);
  return null;
end $$;
create trigger na_receita after insert or update of plano_id, situacao, valor, desconto, desconto_ate on contratos
  for each row execute function contrato_na_receita();

-- O preço do plano muda o que paga quem não tem valor combinado.
create function plano_na_receita() returns trigger language plpgsql set search_path = public, pg_temp as $$
declare c uuid;
begin
  for c in select k.clinica_id from contratos k where k.plano_id = new.id and k.valor is null and k.situacao in ('ativa', 'atencao') order by 1 loop
    perform receita_anota(c, 'Preço do plano ' || new.nome);
  end loop;
  return null;
end $$;
create trigger na_receita after update of preco on planos for each row when (new.preco <> old.preco) execute function plano_na_receita();

-- O passado de quem já é cliente. O histórico tem o antes e o depois de cada mudança de contrato e de preço; onde ele
-- não chega, vale o contrato de hoje desde o primeiro dia. Tudo daqui sai marcado como deduzido.
alter table contratos no force row level security;
alter table plataforma_historico no force row level security;
alter table plataforma_receita no force row level security;
do $$
declare
  k contratos; t record; passo jsonb; preco bigint; v_conta boolean; contava boolean; ja boolean; de bigint; v_para bigint;
begin
  for k in select * from contratos order by clinica_id loop
    contava := false; ja := false; de := 0;
    for t in
      -- Cada instante em que algo pode ter mudado para esta clínica.
      with inicio as (select least((select min(h.quando) from plataforma_historico h where h.clinica_id = k.clinica_id and h.acao = 'criou_clinica'),
                                   k.desde::timestamp at time zone 'America/Sao_Paulo') as em)
      select em from inicio
      union select h.quando from plataforma_historico h where h.clinica_id = k.clinica_id and h.acao = 'mudou_contrato'
      union select h.quando from plataforma_historico h, inicio where h.acao = 'mudou_plano' and h.quando > inicio.em and h.detalhe->'preco'->>'de' <> h.detalhe->'preco'->>'para'
      order by 1
    loop
      select coalesce(
        (select h.detalhe->'para' from plataforma_historico h where h.clinica_id = k.clinica_id and h.acao = 'mudou_contrato' and h.quando <= t.em order by h.n desc limit 1),
        (select h.detalhe->'de' from plataforma_historico h where h.clinica_id = k.clinica_id and h.acao = 'mudou_contrato' order by h.n limit 1),
        jsonb_build_object('plano', k.plano_id, 'situacao', k.situacao, 'valor', k.valor, 'aviso', k.aviso)) into passo;
      -- O preço naquele dia é o "de" da primeira mudança depois dele. Sem nenhuma, é o de hoje.
      select coalesce(
        (select (h.detalhe->'preco'->>'de')::bigint from plataforma_historico h where h.acao = 'mudou_plano' and h.detalhe->>'plano' = passo->>'plano' and h.quando > t.em order by h.n limit 1),
        (select p.preco from planos p where p.id = passo->>'plano'), 0) into preco;
      v_conta := coalesce(passo->>'situacao' in ('ativa', 'atencao'), false);
      v_para := case when v_conta then coalesce((passo->>'valor')::bigint, preco) else 0 end;
      if v_conta <> contava or v_para <> de then
        insert into plataforma_receita (clinica_id, quando, tipo, contava, conta, de, para, cheio, motivo, deduzido)
        values (k.clinica_id, least(t.em, now()), case when not contava then case when ja then 'voltou' else 'entrou' end when v_conta then 'mudou' when passo->>'situacao' = 'encerrada' then 'saiu' else 'suspendeu' end,
          contava, v_conta, de, v_para, v_para, case when v_conta then 'Montado pelo histórico' else left(passo->>'aviso', 300) end, true);
      end if;
      contava := v_conta; ja := ja or v_conta; de := v_para;
    end loop;
    -- Se a conta não chega ao contrato de hoje, alguém mexeu por fora do painel: acerta agora, à vista.
    perform receita_anota(k.clinica_id, 'Acerto da primeira conta');
  end loop;
  update plataforma_receita set deduzido = true;
  update contratos c set passo_desde = coalesce(
    (select max(h.quando) from plataforma_historico h where h.clinica_id = c.clinica_id and h.acao = 'mudou_contrato'
       and h.detalhe->'de'->>'passo' is distinct from h.detalhe->'para'->>'passo'), c.desde::timestamp at time zone 'America/Sao_Paulo');
end $$;
alter table contratos force row level security;
alter table plataforma_historico force row level security;
alter table plataforma_receita force row level security;
create trigger plataforma_receita_fixa before update or delete on plataforma_receita for each row execute function nao_muda();

-- Cada mudança com o mês dela, em Brasília, e o nome que tem na conta: o começo mais nova, voltou e cresceu, menos
-- encolheu e perdida, dá o fim. O fim do desconto entra aqui como mais uma mudança, na virada do dia.
create view receita_passos with (security_invoker = true) as
with e as (select r.*, lead(r.quando) over (partition by r.clinica_id order by r.n) as depois from plataforma_receita r),
  t as (
    select n, 0 as vez, clinica_id, quando, tipo as o_que, contava, conta, de, para, motivo, deduzido from e
    union all
    select e.n, 1, e.clinica_id, f.em, 'acabou_desconto', true, true, e.para, e.cheio, 'O desconto acabou', e.deduzido
    from e cross join lateral (select (e.desconto_ate + 1)::timestamp at time zone 'America/Sao_Paulo' as em) f
    where e.desconto_ate is not null and e.cheio <> e.para and f.em <= now() and (e.depois is null or f.em <= e.depois))
select t.*, date_trunc('month', quando at time zone 'America/Sao_Paulo')::date as mes, para - de as muda,
  case when conta and not contava then case o_que when 'entrou' then 'nova' else 'voltou' end
    when contava and not conta then 'perdida' when para > de then 'cresceu' when para < de then 'encolheu' end as tipo
from t;
grant select on receita_passos to silvea_plataforma;

-- Quanto a clínica paga por mês naquele dia, hoje ou adiante. Nulo quando não conta.
create function receita_vale(p_clinica uuid, p_dia date) returns bigint language sql stable set search_path = public, pg_temp as $$
  select case when r.conta then case when r.desconto_ate < p_dia then r.cheio else r.para end end
  from plataforma_receita r
  where r.clinica_id = p_clinica and r.quando < (p_dia + 1)::timestamp at time zone 'America/Sao_Paulo'
  order by r.n desc limit 1
$$;

-- 3. O que a Silvea gasta. O que se repete vale de `mes` até `ate`, ou até alguém parar.
create table plataforma_gastos (
  id uuid primary key,
  nome text not null check (length(nome) between 2 and 80),
  valor bigint not null check (valor > 0),
  tipo text not null check (tipo in ('servidor','ferramenta','gente','imposto','venda','outro')),
  mes date not null check (extract(day from mes) = 1),
  todo_mes boolean not null default false,
  ate date check (extract(day from ate) = 1 and ate >= mes),
  criado_por uuid not null references plataforma_usuarios,
  criado_em timestamptz not null default now(),
  versao int not null default 1,
  check (todo_mes or ate is null)
);
create index gastos_por_mes on plataforma_gastos (mes);
grant select, insert, update, delete on plataforma_gastos to silvea_plataforma;

-- 4. Pedir ajuda. A clínica abre e lê os dela; a Silvea vê todos. O nome vai escrito, porque o painel não lê a equipe.
create table ajuda_chamados (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  n bigint generated always as identity,
  usuario_id uuid not null,
  quem text not null check (length(quem) between 1 and 120),
  assunto text not null check (length(assunto) between 3 and 120),
  situacao text not null default 'novo' check (situacao in ('novo','andando','espera_clinica','resolvido')),
  prioridade text not null default 'normal' check (prioridade in ('normal','alta','parou')),
  dono_id uuid references plataforma_usuarios,
  tela text check (length(tela) <= 60),
  -- As oito letras que a tela mostrou no erro.
  codigo text check (codigo ~ '^[0-9a-f]{8}$'),
  registro_id uuid,
  erro_id uuid,
  criado_em timestamptz not null default now(),
  mexeu_em timestamptz not null default now(),
  respondido_em timestamptz,
  resolvido_em timestamptz,
  -- Até quando a Silvea deve a próxima resposta. Vazio quando a vez é da clínica.
  prazo_em timestamptz,
  nota smallint check (nota between 1 and 5),
  versao int not null default 1,
  primary key (clinica_id, id),
  unique (id),
  foreign key (clinica_id, usuario_id) references usuarios (clinica_id, id),
  check ((situacao = 'resolvido') = (resolvido_em is not null))
);
create index chamados_de_quem on ajuda_chamados (clinica_id, usuario_id, n desc);
create index chamados_da_clinica on ajuda_chamados (clinica_id, n desc);
create index chamados_na_fila on ajuda_chamados (situacao, n desc);
create unique index chamado_pelo_numero on ajuda_chamados (n);
create index chamados_sem_registro on ajuda_chamados (criado_em) where codigo is not null and registro_id is null;
create table ajuda_mensagens (
  clinica_id uuid not null,
  id uuid not null,
  chamado_id uuid not null,
  quando timestamptz not null default now(),
  -- `nota` é conversa da equipe da Silvea. A clínica não alcança nem pelo banco.
  de text not null check (de in ('clinica','silvea','nota')),
  quem text not null check (length(quem) between 1 and 120),
  texto text not null check (length(texto) between 1 and 4000),
  primary key (clinica_id, id),
  foreign key (clinica_id, chamado_id) references ajuda_chamados (clinica_id, id)
);
create index mensagens_do_chamado on ajuda_mensagens (clinica_id, chamado_id, id);
select proteger('ajuda_chamados', 'select, insert'), proteger('ajuda_mensagens', 'select, insert');
grant update (situacao, mexeu_em, resolvido_em, prazo_em, nota, versao) on ajuda_chamados to silvea_app;
create policy sem_nota on ajuda_mensagens as restrictive to silvea_app using (de <> 'nota') with check (de = 'clinica');
create policy da_plataforma on ajuda_chamados to silvea_plataforma using (true) with check (true);
create policy da_plataforma on ajuda_mensagens to silvea_plataforma using (true) with check (true);
grant select, update on ajuda_chamados to silvea_plataforma;
grant select, insert on ajuda_mensagens to silvea_plataforma;

-- 5. O que a equipe da Silvea combinou de fazer.
create table plataforma_afazeres (
  id uuid primary key,
  texto text not null check (length(texto) between 3 and 300),
  clinica_id uuid references clinicas,
  para_id uuid references plataforma_usuarios,
  ate date,
  criado_por uuid not null references plataforma_usuarios,
  criado_em timestamptz not null default now(),
  feito_em timestamptz,
  feito_por uuid references plataforma_usuarios,
  versao int not null default 1,
  check ((feito_em is null) = (feito_por is null))
);
create index afazeres_abertos on plataforma_afazeres (ate) where feito_em is null;
-- A saúde de cada clínica no fim do dia, para dizer se melhorou ou piorou.
create table plataforma_saude_dias (
  clinica_id uuid not null references clinicas,
  dia date not null,
  pontos smallint not null check (pontos between 0 and 100),
  primary key (clinica_id, dia)
);
do $$ declare t text; begin
  foreach t in array array['plataforma_afazeres','plataforma_saude_dias'] loop
    execute format('alter table %I enable row level security', t);
    execute format('alter table %I force row level security', t);
    execute format('create policy da_plataforma on %I to silvea_plataforma using (true) with check (true)', t);
  end loop;
end $$;
grant select, insert, update, delete on plataforma_afazeres, plataforma_saude_dias to silvea_plataforma;

-- 6. As contas da própria Silvea lá fora. O segredo fica no cofre e a tela vê só o fim dele.
create table plataforma_provedores (
  id text primary key check (id in ('email')),
  ligado boolean not null default false,
  campos jsonb not null default '{}' check (jsonb_typeof(campos) = 'object'),
  segredo bytea,
  final text check (length(final) <= 4),
  mudou_em timestamptz not null default now(),
  versao int not null default 1,
  check (not ligado or segredo is not null)
);
grant select, insert, update on plataforma_provedores to silvea_plataforma;

-- 7. O que a máquina conta de si e o banco não tem como saber. Quem escreve são os scripts de `entrega/`.
create table plataforma_maquina (
  nome text primary key check (nome in ('disco_usado_mb','disco_total_mb','carga_pedidos_s')),
  numero bigint not null check (numero > 0),
  -- De onde saiu o número, para a tela dizer. A prova de carga leva a máquina e o dia.
  detalhe text check (length(detalhe) <= 300),
  quando timestamptz not null default now()
);
grant select on plataforma_maquina to silvea_plataforma;

-- 8. As janelas novas para dentro da clínica. Só sim, não e número, e só para o painel.
create function chegada_das_clinicas(p_clinicas uuid[]) returns table (clinica_id uuid, equipe boolean, pacientes boolean, agenda boolean, atendeu boolean, recebeu boolean)
language plpgsql security definer set search_path = public, pg_temp as $$
declare c record; antes text := current_setting('app.clinica', true);
begin
  -- Cada resposta para na primeira linha que acha.
  for c in select k.id from clinicas k where k.id = any(p_clinicas) loop
    perform set_config('app.clinica', c.id::text, true);
    return query select c.id,
      exists (select from profissionais p where p.clinica_id = c.id and p.ativo),
      exists (select from pacientes p where p.clinica_id = c.id),
      exists (select from compromissos p where p.clinica_id = c.id),
      exists (select from atendimentos p where p.clinica_id = c.id and p.situacao = 'encerrado'),
      exists (select from lancamentos p where p.clinica_id = c.id and p.tipo = 'entrada' and p.situacao = 'confirmado');
  end loop;
  perform set_config('app.clinica', coalesce(antes, ''), true);
end $$;
create function filas_das_clinicas() returns table (nome text, esperando bigint, mais_velha_s bigint, falhas bigint)
language plpgsql security definer set search_path = public, pg_temp as $$
declare c record; antes text := current_setting('app.clinica', true); q bigint := 0; v timestamptz; f bigint := 0; r record;
begin
  for c in select k.id from clinicas k loop
    perform set_config('app.clinica', c.id::text, true);
    select count(*) as n, min(coalesce(x.tentar_em, x.criada_em)) as em, count(*) filter (where x.tentativas > 0) as ruins into r
      from notas x where x.clinica_id = c.id and x.situacao = 'na_fila';
    q := q + r.n; f := f + r.ruins; v := least(v, r.em);
  end loop;
  perform set_config('app.clinica', coalesce(antes, ''), true);
  return query select 'Notas fiscais'::text, q, greatest(0, extract(epoch from now() - v))::bigint, f;
end $$;
create function ia_das_clinicas() returns table (certas bigint, erradas bigint, ms bigint)
language plpgsql security definer set search_path = public, pg_temp as $$
declare c record; antes text := current_setting('app.clinica', true); r record; s numeric := 0;
begin
  certas := 0; erradas := 0;
  for c in select k.id from clinicas k loop
    perform set_config('app.clinica', c.id::text, true);
    select count(*) filter (where i.situacao = 'pronto') as bem, count(*) filter (where i.situacao = 'falhou') as mal,
        coalesce(sum(extract(epoch from i.pronto_em - i.criado_em)) filter (where i.situacao = 'pronto'), 0) as soma into r
      from ia_pedidos i where i.clinica_id = c.id and i.criado_em > now() - interval '24 hours';
    certas := certas + r.bem; erradas := erradas + r.mal; s := s + r.soma;
  end loop;
  perform set_config('app.clinica', coalesce(antes, ''), true);
  ms := case when certas > 0 then (s * 1000 / certas)::bigint end;
  return next;
end $$;
revoke execute on function chegada_das_clinicas(uuid[]), filas_das_clinicas(), ia_das_clinicas() from public;
grant execute on function chegada_das_clinicas(uuid[]), filas_das_clinicas(), ia_das_clinicas() to silvea_plataforma;

-- Que mudanças do banco já entraram. Fora do `silvea migrar` esta tabela não existe.
do $$ begin
  if to_regclass('public._sqlx_migrations') is not null then
    grant select (version, description, installed_on) on _sqlx_migrations to silvea_plataforma;
  end if;
end $$;
