-- Os e-mails de quem abriu a clínica pelo site. Antes, a mensagem de boas-vindas só chegava a quem fosse até a própria
-- conta confirmar o endereço, e quem parava no pagamento não tinha como lembrar por onde voltar.
alter table correio_avisos drop constraint correio_avisos_tipo_check,
  add constraint correio_avisos_tipo_check check (tipo in ('boas_vindas', 'equipe', 'senha_trocada', 'email_trocado', 'aparelho',
    'dois_passos', 'um_passo', 'ajuda', 'plano', 'vencimento', 'instavel', 'de_volta', 'horario', 'lembrete', 'documento', 'recibo',
    'falta_pagar', 'endereco'));

-- O link que diz que o e-mail é da pessoa. Só vale com a sessão dela aberta: quem recebeu por engano não entra com ele.
create table emails_links (
  clinica_id uuid not null,
  usuario_id uuid not null,
  email text not null check (length(email) between 3 and 200),
  resumo bytea not null check (octet_length(resumo) = 32),
  expira_em timestamptz not null default now() + interval '7 days',
  primary key (clinica_id, resumo),
  foreign key (clinica_id, usuario_id) references usuarios on delete cascade
);
create index emails_links_de_quem on emails_links (clinica_id, usuario_id);
select proteger('emails_links', 'select, delete');
-- Quem guarda e quem varre os vencidos são as funções daqui, de todas as clínicas.
create policy do_dono on emails_links to current_user using (true) with check (true);

-- Guarda o link na hora de mandar. Falso é que o endereço já está confirmado, ou mudou: a mensagem vai sem ele.
create function link_do_email(p_clinica uuid, p_usuario uuid, p_email text, p_resumo bytea) returns boolean language plpgsql
security definer set search_path = public, pg_temp as $$
begin
  perform set_config('app.clinica', p_clinica::text, true);
  insert into emails_links (clinica_id, usuario_id, email, resumo)
    select u.clinica_id, u.id, u.email, p_resumo from usuarios u
    where u.clinica_id = p_clinica and u.id = p_usuario and u.ativo and u.email = p_email
      and not exists (select from emails_confirmados k where k.clinica_id = u.clinica_id and k.usuario_id = u.id and k.email = u.email);
  return found;
end $$;

-- Quem abriu a clínica: a primeira pessoa que aceitou os termos dela. Clínica montada pelo painel não tem.
create function quem_abriu(p_clinica uuid) returns uuid language sql stable
security definer set search_path = public, pg_temp as $$
  select a.usuario_id from aceites a where a.clinica_id = p_clinica
    and exists (select from abertura_visitas v where v.clinica_id = p_clinica) order by a.em limit 1
$$;

-- A clínica está aberta: as boas-vindas vão para quem abriu, uma vez só, com a mesma chave de quem confirma o e-mail depois.
create function avisa_que_abriu(p_clinica uuid) returns void language sql
security definer set search_path = public, pg_temp as $$
  insert into correio_avisos (clinica_id, tipo, usuario_id, email, chave, vale_ate)
  select u.clinica_id, 'boas_vindas', u.id, u.email, u.id::text, now() + interval '2 days'
  from usuarios u where u.clinica_id = p_clinica and u.id = quem_abriu(p_clinica) and u.ativo
  on conflict do nothing
$$;

-- Criou e não pagou: uma hora depois, e três dias depois. No mesmo endereço, uma clínica por semana: a página de abrir
-- não serve para encher a caixa de outra pessoa.
create function avisa_que_falta_pagar(p_clinica uuid) returns void language sql
security definer set search_path = public, pg_temp as $$
  insert into correio_avisos (clinica_id, tipo, usuario_id, email, chave, proxima_em, vale_ate)
  select u.clinica_id, 'falta_pagar', u.id, u.email, x.chave, now() + x.quando, now() + x.quando + interval '1 day'
  from usuarios u cross join (values ('primeiro', interval '1 hour'), ('ultimo', interval '3 days')) x(chave, quando)
  where u.clinica_id = p_clinica and u.id = quem_abriu(p_clinica) and u.ativo and not exists (
    select from correio_avisos a where a.tipo = 'falta_pagar' and a.email = u.email and a.criado_em > now() - interval '7 days')
  on conflict do nothing
$$;

-- Quem esqueceu o endereço da clínica recebe pelo e-mail com que entra. Uma mensagem por hora e três por dia de cada
-- clínica: quem pede não prova quem é, e não pode encher a caixa de outra pessoa. A página responde igual para todos.
create function avisa_o_endereco(p_email text) returns void language sql
security definer set search_path = public, pg_temp as $$
  insert into correio_avisos (clinica_id, tipo, usuario_id, email, chave, vale_ate)
  select u.clinica_id, 'endereco', u.id, u.email, u.id::text || to_char(now(), ' YYYY-MM-DD HH24'), now() + interval '2 hours'
  from usuarios u join clinicas c on c.id = u.clinica_id and c.ativa
  where u.email = p_email and u.ativo
    and (select count(*) from correio_avisos a where a.clinica_id = u.clinica_id and a.tipo = 'endereco' and a.usuario_id = u.id
           and a.criado_em > now() - interval '1 day') < 3
  order by u.clinica_id limit 5
  on conflict do nothing
$$;
-- Quem pediu está esperando na frente da tela: como os de segurança, não espera a vez do dia seguinte.
create or replace function aviso_de_seguranca(p_tipo text) returns boolean language sql immutable parallel safe as $$
  select p_tipo in ('equipe', 'senha_trocada', 'email_trocado', 'aparelho', 'dois_passos', 'um_passo', 'endereco')
$$;

-- O primeiro pagamento entrou, ou alguém da Silvea soltou a clínica.
create function avisa_primeiro_pagamento() returns trigger language plpgsql
security definer set search_path = public, pg_temp as $$
begin
  perform avisa_que_abriu(new.clinica_id);
  return null;
end $$;
create trigger avisa_primeiro_pagamento after update on contratos for each row
  when (old.a_pagar and not new.a_pagar) execute function avisa_primeiro_pagamento();

-- A de antes, com uma pergunta a mais na hora de mandar: ainda falta pagar?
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
  ), hoje as (
    select count(*) as n from correio_avisos a where not aviso_de_seguranca(a.tipo)
      and a.saiu_em >= date_trunc('day', now() at time zone 'America/Sao_Paulo') at time zone 'America/Sao_Paulo'
  ), vez as (
    select a.clinica_id, a.id, c.slug, c.dominio,
      extract(epoch from (now() at time zone c.fuso) - (now() at time zone 'UTC'))::int as fuso from correio_avisos a
    join clinicas c on c.id = a.clinica_id and c.ativa and not (c.suspensa and a.alvo_id is not null)
    where a.situacao = 'espera' and a.proxima_em <= now() and a.vale_ate >= now()
      and not case when a.tipo = 'vencimento' then sem_mensalidade_a_lembrar(a.clinica_id, (a.dados ->> 'dia')::date) else false end
      and (a.tipo <> 'falta_pagar' or exists (select from contratos k where k.clinica_id = a.clinica_id and k.a_pagar))
      and (aviso_de_seguranca(a.tipo) or (select n from hoje) < p_por_dia)
      and (a.usuario_id is null or a.tipo = 'email_trocado' or exists (
        select from usuarios u where u.clinica_id = a.clinica_id and u.id = a.usuario_id and u.ativo and u.email = a.email))
    order by aviso_de_seguranca(a.tipo) desc, a.proxima_em limit p_cabem for update of a skip locked
  )
  update correio_avisos a set proxima_em = now() + interval '3 minutes' from vez v
  where a.clinica_id = v.clinica_id and a.id = v.id
  returning a.clinica_id, a.id, a.tipo, a.usuario_id, a.email, a.alvo_id, a.dados, a.versao, v.slug, v.dominio, a.criado_em, v.fuso
$$;

create or replace function limpa_avisos() returns void language sql security definer set search_path = public, pg_temp as $$
  delete from correio_avisos where greatest(vale_ate, criado_em, saiu_em) < now() - interval '40 days';
  delete from emails_links where expira_em < now()
$$;

revoke execute on function quem_abriu(uuid), avisa_primeiro_pagamento() from public;
do $$ declare f text; begin
  foreach f in array array['link_do_email(uuid, uuid, text, bytea)', 'avisa_que_abriu(uuid)', 'avisa_que_falta_pagar(uuid)', 'avisa_o_endereco(text)'] loop
    execute format('revoke execute on function %s from public', f);
    execute format('grant execute on function %s to silvea_plataforma', f);
  end loop;
end $$;
-- A página de abrir também pergunta se há quem mande e-mail, para não prometer o que não vai chegar.
grant execute on function correio_ligado() to silvea_plataforma;
