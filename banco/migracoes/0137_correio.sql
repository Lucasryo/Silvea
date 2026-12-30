-- O e-mail que a Silvea manda: o link de quem esqueceu a senha e o código que confirma o endereço. Nada de paciente.

-- O endereço que a própria pessoa provou que é dela. Vale enquanto for o mesmo da conta: mudou, prova de novo. Sem isto,
-- um e-mail digitado errado na equipe levaria a chave da conta para um desconhecido.
create table emails_confirmados (
  clinica_id uuid not null,
  usuario_id uuid not null,
  email text not null check (length(email) between 3 and 200),
  confirmado_em timestamptz not null default now(),
  primary key (clinica_id, usuario_id),
  foreign key (clinica_id, usuario_id) references usuarios on delete cascade
);
select proteger('emails_confirmados', 'select, insert, update, delete');

-- Um pedido de cada tipo por pessoa. O segredo nasce na hora de mandar e aqui fica só o resumo dele: a fila não serve
-- para entrar na conta de ninguém.
create table correio (
  clinica_id uuid not null,
  usuario_id uuid not null,
  tipo text not null check (tipo in ('senha', 'confirma')),
  email text not null check (length(email) between 3 and 200),
  situacao text not null default 'espera' check (situacao in ('espera', 'saiu', 'desistiu')),
  resumo bytea check (octet_length(resumo) = 32),
  expira_em timestamptz,
  -- Códigos errados desde que este saiu.
  erros smallint not null default 0,
  tentativas smallint not null default 0,
  proxima_em timestamptz not null default now(),
  pedido_em timestamptz not null default now(),
  -- Quantos pedidos desde `desde`: a caixa de ninguém vira alvo.
  pedidos smallint not null default 1,
  desde timestamptz not null default now(),
  primary key (clinica_id, usuario_id, tipo),
  foreign key (clinica_id, usuario_id) references usuarios on delete cascade,
  check ((resumo is null) = (expira_em is null))
);
create index correio_na_fila on correio (proxima_em) where situacao = 'espera';
select proteger('correio', 'select, insert, update, delete');

-- O correio está ligado no painel? A clínica sabe só isto, e nada da conta.
create function correio_ligado() returns boolean language sql stable
security definer set search_path = public, pg_temp as $$
  select exists (select from plataforma_provedores where id = 'email' and ligado)
$$;
revoke execute on function correio_ligado() from public;
grant execute on function correio_ligado() to silvea_app;

-- O que está na hora de mandar, uma vez cada. Quem pegou tem três minutos; depois disso outro servidor pega. O que passou
-- de uma hora, ou perdeu o dono do endereço, não sai mais: link velho só confunde.
create function correio_na_vez(p_cabem int)
returns table (clinica uuid, usuario uuid, tipo text, para text, casa text, dominio text) language sql
security definer set search_path = public, pg_temp as $$
  with velhas as (
    update correio k set situacao = 'desistiu', resumo = null, expira_em = null
    where k.situacao = 'espera' and k.proxima_em <= now() and (k.pedido_em < now() - interval '1 hour' or not exists (
      select from usuarios u join clinicas c on c.id = u.clinica_id and c.ativa
      where u.clinica_id = k.clinica_id and u.id = k.usuario_id and u.ativo and u.email = k.email))
  ), vez as (
    select k.clinica_id, k.usuario_id, k.tipo, c.slug, c.dominio from correio k
    join clinicas c on c.id = k.clinica_id and c.ativa
    join usuarios u on u.clinica_id = k.clinica_id and u.id = k.usuario_id and u.ativo and u.email = k.email
    where k.situacao = 'espera' and k.proxima_em <= now() and k.pedido_em >= now() - interval '1 hour'
    order by k.proxima_em limit p_cabem for update of k skip locked
  )
  update correio k set proxima_em = now() + interval '3 minutes' from vez v
  where k.clinica_id = v.clinica_id and k.usuario_id = v.usuario_id and k.tipo = v.tipo
  returning k.clinica_id, k.usuario_id, k.tipo, k.email, v.slug, v.dominio
$$;

-- O segredo que vai sair agora vale, e o de antes deixa de valer. Só no pedido que ainda espera.
create function correio_sela(p_clinica uuid, p_usuario uuid, p_tipo text, p_resumo bytea, p_minutos int)
returns boolean language plpgsql security definer set search_path = public, pg_temp as $$
begin
  update correio set resumo = p_resumo, expira_em = now() + make_interval(mins => p_minutos), erros = 0
  where clinica_id = p_clinica and usuario_id = p_usuario and tipo = p_tipo and situacao = 'espera';
  return found;
end $$;

create function correio_saiu(p_clinica uuid, p_usuario uuid, p_tipo text, p_resumo bytea) returns void language sql
security definer set search_path = public, pg_temp as $$
  update correio set situacao = 'saiu'
  where clinica_id = p_clinica and usuario_id = p_usuario and tipo = p_tipo and resumo = p_resumo and situacao = 'espera'
$$;

-- Não saiu: tenta de novo mais tarde, cada vez mais devagar. `p_de_vez` é o endereço que o outro lado recusou.
create function correio_falhou(p_clinica uuid, p_usuario uuid, p_tipo text, p_resumo bytea, p_de_vez boolean)
returns void language sql security definer set search_path = public, pg_temp as $$
  update correio set situacao = case when p_de_vez then 'desistiu' else 'espera' end, tentativas = least(tentativas + 1, 100),
    proxima_em = now() + least(interval '10 minutes', interval '20 seconds' * power(2, least(tentativas, 6)))
  where clinica_id = p_clinica and usuario_id = p_usuario and tipo = p_tipo and resumo = p_resumo and situacao = 'espera'
$$;

-- Quantos esperam agora, para o painel. Só o número.
create function correio_esperando() returns bigint language sql stable
security definer set search_path = public, pg_temp as $$
  select count(*) from correio where situacao = 'espera' and pedido_em >= now() - interval '1 hour'
$$;

do $$ declare f text; begin
  foreach f in array array['correio_na_vez(int)', 'correio_sela(uuid, uuid, text, bytea, int)',
      'correio_saiu(uuid, uuid, text, bytea)', 'correio_falhou(uuid, uuid, text, bytea, boolean)', 'correio_esperando()'] loop
    execute format('revoke execute on function %s from public', f);
    execute format('grant execute on function %s to silvea_plataforma', f);
  end loop;
end $$;

-- O último e-mail que tentou sair, e o que o serviço respondeu quando não saiu.
alter table plataforma_provedores add usado_em timestamptz, add ultimo_erro text check (length(ultimo_erro) <= 200);
