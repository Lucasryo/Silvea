-- Avisar sempre: o aviso que não chegou é tentado de novo, o que continua grave lembra, e quem viu diz que viu. Junto,
-- a parte de cada clínica nos e-mails do dia e o prazo de guarda do desfazer.

-- 1. A vigia conta também se a batida dela chega lá fora.
alter table plataforma_marcas drop constraint plataforma_marcas_nome_check;
alter table plataforma_marcas add constraint plataforma_marcas_nome_check
  check (nome in ('copia', 'prova', 'vigia', 'troca', 'reserva', 'batida'));

-- 2. Quem viu, e quantas vezes já se lembrou.
alter table plataforma_incidentes
  add column viu_em timestamptz,
  add column viu_por uuid references plataforma_usuarios,
  add column lembrou_em timestamptz,
  add column lembrou_vezes int not null default 0;

-- Quantas vezes seguidas o canal não recebeu. Três, e ele mesmo vira um alerta.
alter table plataforma_canais add column falhas int not null default 0;

-- Um aviso a caminho de um canal. Chegou, a linha sai. Não chegou, tenta de novo com espera que dobra, até vencer.
-- Guarda só de qual incidente é: o texto se monta na hora de mandar, com o que se sabe então.
create table plataforma_envios (
  id uuid primary key default gen_random_uuid(),
  canal_id uuid not null references plataforma_canais on delete cascade,
  incidente_id uuid not null references plataforma_incidentes on delete cascade,
  que text not null check (que in ('abriu', 'lembra', 'fechou')),
  tentativas int not null default 0,
  proxima_em timestamptz not null default now(),
  vale_ate timestamptz not null,
  criado_em timestamptz not null default now(),
  unique (canal_id, incidente_id, que)
);
create index envios_na_vez on plataforma_envios (proxima_em);
create index envios_do_incidente on plataforma_envios (incidente_id);
grant select, insert, update, delete on plataforma_envios to silvea_plataforma;
alter table plataforma_envios enable row level security;
alter table plataforma_envios force row level security;
create policy da_plataforma on plataforma_envios to silvea_plataforma using (true) with check (true);

-- 3. E-mails. O teto do dia é do fornecedor e vale para todas juntas. Uma clínica só não gasta a parte das outras, e o
-- que é da compra não espera: sem ele a pessoa pagou e não entra, ou parou no pagamento e não sabe voltar.
create function aviso_fora_do_teto(p_tipo text) returns boolean language sql immutable parallel safe as $$
  select aviso_de_seguranca(p_tipo) or p_tipo in ('boas_vindas', 'falta_pagar', 'plano', 'vencimento', 'preco')
$$;
-- Um terço do dia para cada clínica, e nunca menos de 20: com o teto pequeno do começo, um terço dele é quase nada.
create function avisos_de_uma_clinica(p_por_dia int) returns int language sql immutable parallel safe as $$
  select greatest(ceil(p_por_dia / 3.0)::int, 20)
$$;
create or replace function avisos_na_vez(p_cabem int, p_por_dia int)
returns table (clinica uuid, id uuid, tipo text, usuario uuid, para text, alvo uuid, dados jsonb, versao int, casa text, dominio text,
  criado_em timestamptz, fuso int)
language sql security definer set search_path = public, pg_temp as $$
  with velhos as (
    update correio_avisos a set situacao = 'desistiu'
    where a.situacao = 'espera' and a.proxima_em <= now() and (a.vale_ate < now()
      or case when a.tipo = 'vencimento' then sem_mensalidade_a_lembrar(a.clinica_id, (a.dados ->> 'dia')::date) else false end
      or a.tipo = 'falta_pagar' and not exists (select from contratos k where k.clinica_id = a.clinica_id and k.a_pagar)
      or not exists (select from clinicas c where c.id = a.clinica_id and c.ativa and not (c.suspensa and a.alvo_id is not null))
      or a.usuario_id is not null and a.tipo <> 'email_trocado' and not exists (
        select from usuarios u where u.clinica_id = a.clinica_id and u.id = a.usuario_id and u.ativo and u.email = a.email))
  ), hoje as materialized (
    select a.clinica_id, count(*) as n from correio_avisos a where not aviso_fora_do_teto(a.tipo)
      and a.saiu_em >= date_trunc('day', now() at time zone 'America/Sao_Paulo') at time zone 'America/Sao_Paulo' group by 1
  ), fila as (
    -- O lugar de cada um na parte da clínica, contando o que ela já mandou hoje.
    select a.clinica_id, a.id, aviso_fora_do_teto(a.tipo) as passa, coalesce(h.n, 0) as ja,
      row_number() over (partition by a.clinica_id, aviso_fora_do_teto(a.tipo) order by a.proxima_em, a.id) as lugar
    from correio_avisos a left join hoje h on h.clinica_id = a.clinica_id
    where a.situacao = 'espera' and a.proxima_em <= now() and a.vale_ate >= now()
      and not case when a.tipo = 'vencimento' then sem_mensalidade_a_lembrar(a.clinica_id, (a.dados ->> 'dia')::date) else false end
      and (a.tipo <> 'falta_pagar' or exists (select from contratos k where k.clinica_id = a.clinica_id and k.a_pagar))
      and (a.usuario_id is null or a.tipo = 'email_trocado' or exists (
        select from usuarios u where u.clinica_id = a.clinica_id and u.id = a.usuario_id and u.ativo and u.email = a.email))
  ), vez as (
    select a.clinica_id, a.id, c.slug, c.dominio,
      extract(epoch from (now() at time zone c.fuso) - (now() at time zone 'UTC'))::int as fuso
    from fila f join correio_avisos a on a.clinica_id = f.clinica_id and a.id = f.id
    join clinicas c on c.id = a.clinica_id and c.ativa and not (c.suspensa and a.alvo_id is not null)
    where f.passa or (f.ja + f.lugar <= avisos_de_uma_clinica(p_por_dia)
      and (select coalesce(sum(n), 0) from hoje) < p_por_dia)
    -- Segurança na frente, depois a compra, e então quem mandou menos hoje.
    order by aviso_de_seguranca(a.tipo) desc, f.passa desc, f.ja + f.lugar, a.proxima_em limit p_cabem for update of a skip locked
  )
  update correio_avisos a set proxima_em = now() + interval '3 minutes' from vez v
  where a.clinica_id = v.clinica_id and a.id = v.id
  returning a.clinica_id, a.id, a.tipo, a.usuario_id, a.email, a.alvo_id, a.dados, a.versao, v.slug, v.dominio, a.criado_em, v.fuso
$$;

-- 4. O desfazer guarda o antes e o depois de cada linha por dois anos. Passou disso, a linha sai e fica o passo, com quem,
-- quando e o quê. A auditoria não entra nisto: ela não tem prazo e nada aqui a alcança.
create function guarda_do_desfazer() returns interval language sql immutable parallel safe return interval '2 years';
-- O número do passo começa pela hora em que ele nasceu: o primeiro que ainda se guarda.
create function primeiro_passo_guardado() returns uuid language sql stable parallel safe
  return (lpad(to_hex((extract(epoch from now() - guarda_do_desfazer()) * 1000)::bigint), 12, '0') || repeat('0', 20))::uuid;
-- A linha do diário continua sem poder mudar. Sair, só a vencida, e só pela limpeza.
create function passo_linha_nao_muda() returns trigger language plpgsql set search_path = public, pg_temp as $$
begin
  if tg_op = 'DELETE' and coalesce(current_setting('app.limpa_passos', true), '') = 'sim' and old.passo_id < primeiro_passo_guardado() then
    return old;
  end if;
  raise exception 'registro de % não pode ser alterado', tg_table_name using errcode = 'restrict_violation';
end $$;
create or replace trigger passo_linha_fixa before update or delete on passo_linhas for each row execute function passo_linha_nao_muda();

-- Uma parte por vez, para nunca segurar a mesa de ninguém. Devolve quantos passos esvaziou: zero é que acabou.
create function esvazia_passos(p_cabem int) returns int language plpgsql
security definer set search_path = public, pg_temp as $$
declare c uuid; quais uuid[]; feitos int := 0;
begin
  perform set_config('app.limpa_passos', 'sim', true);
  for c in select id from clinicas order by id loop
    perform set_config('app.clinica', c::text, true);
    select array_agg(distinct x.passo_id) into quais from (
      select l.passo_id from passo_linhas l where l.clinica_id = c and l.passo_id < primeiro_passo_guardado()
      order by l.passo_id limit p_cabem - feitos) x;
    continue when quais is null;
    delete from passo_sobre s using (
      select distinct l.passo_id, u.sobre from passo_linhas l cross join unnest(l.sobre) u(sobre) where l.clinica_id = c and l.passo_id = any(quais)
      union select p.id, p.alvo_id from passos p where p.clinica_id = c and p.id = any(quais) and p.alvo_id is not null) x
    where s.clinica_id = c and s.sobre = x.sobre and s.passo_id = x.passo_id;
    delete from passo_linhas l where l.clinica_id = c and l.passo_id = any(quais);
    feitos := feitos + cardinality(quais);
    exit when feitos >= p_cabem;
  end loop;
  perform set_config('app.limpa_passos', '', true), set_config('app.clinica', '', true);
  return feitos;
end $$;
revoke execute on function esvazia_passos(int), passo_linha_nao_muda() from public;
grant execute on function esvazia_passos(int) to silvea_plataforma;
-- A limpeza sai em partes, e para isso precisa do lugar da linha. De quem é o dia, o painel continua sem ler.
grant select (ctid) on plataforma_uso_dias to silvea_plataforma;
