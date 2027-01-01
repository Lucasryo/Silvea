-- A chegada de cada clínica: as três respostas que montam o primeiro dia, quando a porta abriu, o que cada pessoa já
-- dispensou e se ela quer as cartas. Nada daqui fala de paciente.
create table primeiros_passos (
  clinica_id uuid primary key references clinicas on delete cascade,
  com text check (com in ('sozinho', 'secretaria', 'equipe')),
  recebe text check (recebe in ('particular', 'convenio', 'os_dois')),
  vem text check (vem in ('agora', 'sistema')),
  respondido_em timestamptz,
  -- Nulo enquanto falta o primeiro pagamento.
  aberta_em timestamptz,
  cartas boolean not null default true,
  versao int not null default 1,
  check (respondido_em is null or (com is not null and recebe is not null and vem is not null))
);
select proteger('primeiros_passos', 'select, insert, update');
create policy do_dono on primeiros_passos to current_user using (true) with check (true);
create policy da_plataforma on primeiros_passos to silvea_plataforma using (true) with check (true);
grant select on primeiros_passos to silvea_plataforma;

-- O que cada pessoa já dispensou do cartão de Hoje, ou terminou. Não volta.
create table primeiros_vistos (
  clinica_id uuid not null,
  usuario_id uuid not null,
  dica text not null check (dica ~ '^[a-z_0-9]{2,30}$'),
  em timestamptz not null default now(),
  primary key (clinica_id, usuario_id, dica),
  foreign key (clinica_id, usuario_id) references usuarios on delete cascade
);
select proteger('primeiros_vistos', 'select, insert');

-- O link que para as cartas sem entrar. Aqui fica só o resumo dele, e ele não abre mais nada.
create table cartas_links (
  clinica_id uuid not null references clinicas on delete cascade,
  resumo bytea not null check (octet_length(resumo) = 32),
  expira_em timestamptz not null default now() + interval '60 days',
  primary key (clinica_id, resumo)
);
select proteger('cartas_links', 'select');
create policy do_dono on cartas_links to current_user using (true) with check (true);

-- A porta abre no primeiro pagamento, ou na criação de quem não paga antes. A hora da clínica já vale antes do primeiro
-- horário: sem endereço na ficha, ela vem do estado que a pessoa deu na compra.
create function comeca_a_chegada() returns trigger language plpgsql
security definer set search_path = public, pg_temp as $$
declare z text; antes text := coalesce(current_setting('app.clinica', true), '');
begin
  if tg_op = 'UPDATE' and old.a_pagar and not new.a_pagar then
    perform set_config('app.clinica', new.clinica_id::text, true);
    select fuso_do_lugar(n.uf) into z from assinatura_notas n where n.clinica_id = new.clinica_id
      and not exists (select from clinica_ficha f where f.clinica_id = new.clinica_id and f.uf is not null);
    if z is not null then perform troca_fuso(new.clinica_id, z); end if;
    perform set_config('app.clinica', antes, true);
  end if;
  insert into primeiros_passos as p (clinica_id, aberta_em)
  values (new.clinica_id, case when new.a_pagar then null
    when new.desde < (now() at time zone 'America/Sao_Paulo')::date then new.desde::timestamp at time zone 'America/Sao_Paulo'
    else now() end)
  on conflict (clinica_id) do update set aberta_em = coalesce(p.aberta_em, case when not new.a_pagar then now() end);
  return null;
end $$;
-- `situacao` também: quem paga sai de suspensa, e é o gatilho `ja_entrou` que apaga `a_pagar`.
create trigger comeca_a_chegada after insert or update of a_pagar, situacao on contratos for each row execute function comeca_a_chegada();
insert into primeiros_passos (clinica_id, aberta_em)
  select clinica_id, case when not a_pagar then desde::timestamp at time zone 'America/Sao_Paulo' end from contratos
  on conflict do nothing;

-- As três respostas, dadas na abertura. Quem chama é a página de abrir, antes de existir sessão.
create function responde_a_chegada(p_clinica uuid, p_com text, p_recebe text, p_vem text) returns void language sql
security definer set search_path = public, pg_temp as $$
  insert into primeiros_passos (clinica_id, com, recebe, vem, respondido_em) values (p_clinica, p_com, p_recebe, p_vem, now())
  on conflict (clinica_id) do update set com = excluded.com, recebe = excluded.recebe, vem = excluded.vem,
    respondido_em = now(), versao = primeiros_passos.versao + 1
$$;

-- Em que passo a clínica está, pelo que aconteceu nela. A clínica nasce com uma sala e de segunda a sexta: o horário só
-- conta quando alguém mexeu ou disse que é isso mesmo.
create function passo_da_chegada(p_clinica uuid) returns text language plpgsql stable
security definer set search_path = public, pg_temp as $$
declare p primeiros_passos; antes text := current_setting('app.clinica', true); r text;
begin
  select * into p from primeiros_passos where clinica_id = p_clinica;
  perform set_config('app.clinica', p_clinica::text, true);
  r := case
    when exists (select from contratos k where k.clinica_id = p_clinica and k.a_pagar) then 'pagar'
    when exists (select from lancamentos l where l.clinica_id = p_clinica and l.tipo = 'entrada' and l.situacao = 'confirmado' and l.trazido_de is null)
      and exists (select from atendimentos a where a.clinica_id = p_clinica and a.situacao = 'encerrado') then 'pronto'
    when exists (select from atendimentos a where a.clinica_id = p_clinica and a.situacao = 'encerrado') then 'receber'
    when exists (select from compromissos c where c.clinica_id = p_clinica and c.situacao <> 'cancelado') then 'atender'
    when p.vem = 'sistema' and not exists (select from pacientes x where x.clinica_id = p_clinica) then 'trazer'
    when (select count(*) < 2 and not coalesce(bool_or(s.versao > 1), false) from salas s where s.clinica_id = p_clinica) then 'horario'
    when not exists (select from tipos_atendimento t where t.clinica_id = p_clinica and t.ativo and t.preco is not null) then 'precos'
    when p.recebe in ('convenio', 'os_dois') and not exists (select from convenios v where v.clinica_id = p_clinica and v.ativo) then 'convenio'
    when p.com in ('secretaria', 'equipe') and (select count(*) from usuarios u where u.clinica_id = p_clinica and u.ativo) < 2 then 'equipe'
    else 'marcar' end;
  perform set_config('app.clinica', coalesce(antes, ''), true);
  return r;
end $$;

-- O que o painel vê de quem está chegando: as respostas, o passo e há quanto tempo ninguém mexe. Nunca o que foi escrito.
create function chegada_por_dentro(p_clinicas uuid[])
returns table (clinica_id uuid, com text, recebe text, vem text, aberta_em timestamptz, onde text, mexeu_em timestamptz)
language plpgsql security definer set search_path = public, pg_temp as $$
declare c record; antes text := current_setting('app.clinica', true);
begin
  for c in select p.* from primeiros_passos p where p.clinica_id = any(p_clinicas) loop
    perform set_config('app.clinica', c.clinica_id::text, true);
    return query select c.clinica_id, c.com, c.recebe, c.vem, c.aberta_em, passo_da_chegada(c.clinica_id),
      (select max(a.quando) from auditoria a where a.clinica_id = c.clinica_id and a.usuario_id is not null);
  end loop;
  perform set_config('app.clinica', coalesce(antes, ''), true);
end $$;

-- As cartas da chegada, com os tipos que já existiam.
do $$ declare antes text; begin
  select string_agg(quote_literal(m[1]), ', ') into antes from (
    select distinct m from pg_constraint c, regexp_matches(pg_get_constraintdef(c.oid), '''([a-z_0-9]+)''', 'g') m
    where c.conrelid = 'correio_avisos'::regclass and c.conname = 'correio_avisos_tipo_check' and m[1] !~ '^chegada_') x;
  execute 'alter table correio_avisos drop constraint correio_avisos_tipo_check, add constraint correio_avisos_tipo_check check (tipo in ('
    || antes || ', ''chegada_1'', ''chegada_3'', ''chegada_7'', ''chegada_30''))';
end $$;

-- De manhã, no relógio da clínica, e só para quem a abriu. A da semana e a do mês esperam a prova do endereço.
create function prepara_cartas_da_chegada() returns void language plpgsql
security definer set search_path = public, pg_temp as $$
begin
  delete from cartas_links where expira_em < now();
  insert into correio_avisos (clinica_id, tipo, usuario_id, email, chave, vale_ate)
  select u.clinica_id, 'chegada_' || x.d, u.id, u.email, u.id::text, ((now() at time zone c.fuso)::date + time '20:00') at time zone c.fuso
  from primeiros_passos p join clinicas c on c.id = p.clinica_id and c.ativa and not c.suspensa
    cross join (values (1), (3), (7), (30)) x(d)
    join usuarios u on u.clinica_id = p.clinica_id and u.id = quem_abriu(p.clinica_id) and u.ativo
  where p.cartas and p.aberta_em > now() - interval '40 days' and extract(hour from now() at time zone c.fuso) between 8 and 18
    and (now() at time zone c.fuso)::date - (p.aberta_em at time zone c.fuso)::date between x.d and x.d + 1
    and (x.d < 7 or exists (select from emails_confirmados k where k.clinica_id = u.clinica_id and k.usuario_id = u.id and k.email = u.email))
  on conflict do nothing;
end $$;

-- Na hora de mandar: em que passo ela está. Nulo é que a carta perdeu o sentido, e não sai.
create function carta_da_chegada(p_clinica uuid, p_tipo text, p_resumo bytea) returns text language plpgsql
security definer set search_path = public, pg_temp as $$
declare passo text;
begin
  if not exists (select from primeiros_passos p where p.clinica_id = p_clinica and p.cartas) then return null; end if;
  passo := passo_da_chegada(p_clinica);
  if p_tipo = 'chegada_3' and passo in ('atender', 'receber', 'pronto') then return null; end if;
  insert into cartas_links (clinica_id, resumo) values (p_clinica, p_resumo) on conflict do nothing;
  return passo;
end $$;

do $$ declare f text; begin
  foreach f in array array['responde_a_chegada(uuid, text, text, text)', 'chegada_por_dentro(uuid[])',
      'prepara_cartas_da_chegada()', 'carta_da_chegada(uuid, text, bytea)'] loop
    execute format('revoke execute on function %s from public', f);
    execute format('grant execute on function %s to silvea_plataforma', f);
  end loop;
end $$;
-- O passo de uma clínica só se pergunta pelas funções daqui.
revoke execute on function passo_da_chegada(uuid), comeca_a_chegada() from public;
