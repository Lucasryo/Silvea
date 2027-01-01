-- Cada pessoa só faz o que é dela: a prova de quem assina, o aviso de conta mexida dentro do sistema, a espera que cresce
-- por rede, a chave que sai com quem a criou e o registro de conselho que a Silvea confere.

-- ---------------------------------------------------------------------------------------------------------
-- 1. Falta a pessoa dizer que é ela
-- ---------------------------------------------------------------------------------------------------------
-- Com a senha dada por outra pessoa, a conta abre e a identidade não. Sai com o PIN de antes, com o código no e-mail que já
-- era dela, com o segundo fator que já era dela, ou quando passa a espera.
create table provas_pendentes (
  clinica_id uuid not null references clinicas,
  usuario_id uuid not null,
  -- Quem deu a senha. Nulo é a própria pessoa, que esqueceu só o PIN.
  dada_por uuid,
  desde timestamptz not null default now(),
  -- Sem nenhum outro meio: a partir daqui vale, e até aqui todos foram avisados.
  libera_em timestamptz,
  primary key (clinica_id, usuario_id),
  foreign key (clinica_id, usuario_id) references usuarios on delete cascade,
  foreign key (clinica_id, dada_por) references usuarios
);
select proteger('provas_pendentes');
insert into provas_pendentes (clinica_id, usuario_id, dada_por, desde)
  select p.clinica_id, p.usuario_id, p.dada_por, p.dada_em from senhas_provisorias p
  join usuarios u on u.clinica_id = p.clinica_id and u.id = p.usuario_id and u.pin_hash is not null
  on conflict do nothing;

-- A prova vale nesta tela, por quinze minutos: é o tempo de escolher o PIN novo.
alter table sessoes add column if not exists provada_em timestamptz;

-- ---------------------------------------------------------------------------------------------------------
-- 2. O aviso dentro do sistema
-- ---------------------------------------------------------------------------------------------------------
-- Sai sempre, com ou sem correio. Fica com a pessoa até ela dizer que viu.
create table avisos_da_conta (
  clinica_id uuid not null references clinicas,
  id uuid not null default gen_random_uuid(),
  usuario_id uuid not null,
  tipo text not null check (length(tipo) between 2 and 40),
  chave text not null check (length(chave) between 1 and 300),
  dados jsonb not null default '{}' check (jsonb_typeof(dados) = 'object'),
  em timestamptz not null default now(),
  visto_em timestamptz,
  primary key (clinica_id, id),
  foreign key (clinica_id, usuario_id) references usuarios on delete cascade
);
create unique index avisos_da_conta_um_so on avisos_da_conta (clinica_id, usuario_id, tipo, chave);
create index avisos_da_conta_por_ver on avisos_da_conta (clinica_id, usuario_id, em desc) where visto_em is null;
select proteger('avisos_da_conta', 'select, insert, update');

alter table correio_avisos drop constraint correio_avisos_tipo_check,
  add constraint correio_avisos_tipo_check check (tipo in ('boas_vindas', 'equipe', 'senha_trocada', 'email_trocado', 'aparelho',
    'dois_passos', 'um_passo', 'ajuda', 'plano', 'vencimento', 'instavel', 'de_volta', 'horario', 'lembrete', 'documento', 'recibo',
    'falta_pagar', 'endereco', 'email_corrigido', 'preco', 'endereco_vai', 'prova_espera', 'tentativas'));
create or replace function aviso_de_seguranca(p_tipo text) returns boolean language sql immutable parallel safe as $$
  select p_tipo in ('equipe', 'senha_trocada', 'email_trocado', 'aparelho', 'dois_passos', 'um_passo', 'endereco', 'email_corrigido',
    'prova_espera', 'tentativas')
$$;

-- O mesmo aviso vai para o sistema, sempre, e para o e-mail, se a pessoa já provou que ele é dela.
create or replace function avisa_pessoa(p_usuario uuid, p_tipo text, p_chave text, p_dados jsonb, p_vale interval) returns void
language sql as $$
  insert into avisos_da_conta (clinica_id, usuario_id, tipo, chave, dados)
  select u.clinica_id, u.id, p_tipo, p_chave, p_dados from usuarios u
  where u.id = p_usuario and u.ativo and p_tipo in ('senha_trocada', 'aparelho', 'dois_passos', 'um_passo', 'prova_espera', 'tentativas')
  on conflict do nothing;
  insert into correio_avisos (clinica_id, tipo, usuario_id, email, chave, dados, vale_ate)
  select u.clinica_id, p_tipo, u.id, u.email, p_chave, p_dados, now() + p_vale
  from usuarios u join emails_confirmados k on k.clinica_id = u.clinica_id and k.usuario_id = u.id and k.email = u.email
  where u.id = p_usuario and u.ativo
  on conflict do nothing
$$;

-- Alguém espera para assinar com o nome desta pessoa. Este vai para o e-mail da conta mesmo sem ele estar confirmado: não
-- leva nada que abra a conta, e calar seria pior.
create function avisa_da_espera(p_usuario uuid, p_por uuid, p_ate timestamptz) returns void language sql as $$
  insert into avisos_da_conta (clinica_id, usuario_id, tipo, chave, dados)
  select u.clinica_id, u.id, case when u.id = p_usuario then 'prova_espera' else 'prova_de_outro' end, p_usuario || ' ' || p_ate::text,
    jsonb_build_object('pessoa', p_usuario, 'ate', p_ate, 'por', p_por)
  from usuarios u where u.ativo and (u.id = p_usuario or u.cargo = 'Gerencia')
  on conflict do nothing;
  insert into correio_avisos (clinica_id, tipo, usuario_id, email, chave, vale_ate, dados)
  select u.clinica_id, 'prova_espera', u.id, u.email, p_usuario || ' ' || p_ate::text, p_ate, jsonb_build_object('ate', p_ate)
  from usuarios u where u.id = p_usuario and u.ativo
  on conflict do nothing
$$;

-- Quem já atende fica sabendo que outra pessoa passou a atender, ou ganhou registro. Sozinho na clínica, não há a quem contar.
create function avisa_quem_atende(p_por uuid, p_sobre uuid, p_tipo text, p_chave text, p_dados jsonb) returns void language sql as $$
  insert into avisos_da_conta (clinica_id, usuario_id, tipo, chave, dados)
  select u.clinica_id, u.id, p_tipo, p_chave, p_dados || jsonb_build_object('por', p_por)
  from usuarios u where u.ativo and u.id <> p_por and u.id is distinct from p_sobre
    and exists (select from profissionais p where p.clinica_id = u.clinica_id and p.usuario_id = u.id and p.ativo)
  on conflict do nothing
$$;

-- ---------------------------------------------------------------------------------------------------------
-- 3. Tentativas: por conta e por rede, com espera que cresce
-- ---------------------------------------------------------------------------------------------------------
alter table entradas
  add column if not exists trancas smallint not null default 0,
  -- De que conta é esta linha, para quem acerta e quem olha os acessos acharem todas.
  add column if not exists conta bytea check (octet_length(conta) = 32);

-- O navegador e a rede em que a pessoa já entrou. Não abre nada: só tem a própria conta de tentativas, e um estranho com o
-- e-mail não tranca quem está nele.
create table aparelhos_conhecidos (
  clinica_id uuid not null references clinicas,
  usuario_id uuid not null,
  resumo bytea not null check (octet_length(resumo) = 32),
  rede bytea check (octet_length(rede) = 32),
  visto_em timestamptz not null default now(),
  primary key (clinica_id, usuario_id, resumo),
  foreign key (clinica_id, usuario_id) references usuarios on delete cascade
);
select proteger('aparelhos_conhecidos');

-- ---------------------------------------------------------------------------------------------------------
-- 4. Quem sai leva o que criou
-- ---------------------------------------------------------------------------------------------------------
-- Ficou com a clínica: daí em diante a chave age em nome de quem disse que fica.
alter table ligacoes_chaves add column if not exists responsavel uuid;
alter table ligacoes_chaves add constraint ligacoes_chaves_responsavel_fkey
  foreign key (clinica_id, responsavel) references usuarios not valid;
alter table ligacoes_calendarios add column if not exists responsavel uuid;
alter table ligacoes_calendarios add constraint ligacoes_calendarios_responsavel_fkey
  foreign key (clinica_id, responsavel) references usuarios not valid;

-- O que a chave alcança continua sem mudar. Só quem responde por ela passa a outro.
create or replace function chave_fixa() returns trigger language plpgsql as $$
declare livres text[] := '{usada_em,usos_dia,usos_hoje,cortada_em,cortada_por,cortada_motivo,versao,responsavel}';
begin
  if to_jsonb(new) - livres = to_jsonb(old) - livres then return new; end if;
  raise exception 'chave não muda' using errcode = 'restrict_violation';
end $$;

-- A de antes, com uma pergunta a mais: quem responde por ela ainda entra?
create or replace function chave_entra(p_clinica uuid, p_resumo bytea) returns table (id uuid, nome text, criada_por uuid, alcance text[],
  expira_em timestamptz, restam int, passou boolean, parada text, volta_em_s int)
language plpgsql security definer set search_path = public, pg_temp as $$
declare k ligacoes_chaves; teto int; n bigint; aqui timestamp; hoje date; p text; foi boolean; onde text;
begin
  select x.* into k from ligacoes_chaves x
    join usuarios u on u.clinica_id = x.clinica_id and u.id = coalesce(x.responsavel, x.criada_por) and u.ativo
    where x.clinica_id = p_clinica and x.resumo = p_resumo and x.cortada_em is null and x.expira_em > now();
  if not found then return; end if;
  onde := case when k.modo is null then 'chaves' else 'ia' end;
  aqui := now() at time zone fuso_da_clinica(p_clinica);
  hoje := aqui::date;
  select x.motivo into p from ligacoes_paradas x where x.ligacao in ('chaves', onde) order by x.ligacao = onde desc limit 1;
  if p is null then
    teto := teto_do_limite(p_clinica, 'chamadas_dia');
    if teto is null or teto > 0 then
      insert into limites_usos as u (clinica_id, recurso, dia, quantos) values (p_clinica, 'chamadas_dia', hoje, 1)
        on conflict (clinica_id, recurso, dia) do update set quantos = u.quantos + 1 where teto is null or u.quantos < teto
        returning u.quantos into n;
    end if;
    foi := n is not null;
    if foi then
      update ligacoes_chaves x set usada_em = now(), usos_dia = hoje, usos_hoje = case when x.usos_dia = hoje then x.usos_hoje else 0 end + 1
        where x.clinica_id = p_clinica and x.id = k.id;
    end if;
    insert into ligacoes_contas as c (clinica_id, ligacao, hora, certas, erradas, ultima_certa, ultimo_erro)
      values (p_clinica, onde, date_trunc('hour', now()), foi::int, (not foi)::int, foi, case when not foi then 'O teto do dia acabou.' end)
      on conflict (clinica_id, ligacao, hora) do update set certas = c.certas + excluded.certas, erradas = c.erradas + excluded.erradas,
        ultima_em = now(), ultima_certa = excluded.ultima_certa, ultimo_erro = coalesce(excluded.ultimo_erro, c.ultimo_erro);
  end if;
  return query select k.id, k.nome, coalesce(k.responsavel, k.criada_por), k.alcance, k.expira_em,
    case when teto is not null then greatest(teto - coalesce(n, teto), 0)::int end,
    p is null and n is null, p, ceil(extract(epoch from (hoje + 1)::timestamp - aqui))::int;
end $$;

-- ---------------------------------------------------------------------------------------------------------
-- 5. O registro de conselho, para a Silvea conferir à mão
-- ---------------------------------------------------------------------------------------------------------
-- Só nome, conselho e número. Nasce da ficha de quem atende, venha ela da abertura, da equipe ou de uma planilha. Mudou o
-- número, volta para conferir.
create table registros_a_conferir (
  clinica_id uuid not null references clinicas,
  profissional_id uuid not null,
  nome text not null,
  conselho text not null,
  numero text not null,
  uf text not null,
  desde timestamptz not null default now(),
  conferido_em timestamptz,
  conferido_por uuid,
  certo boolean,
  primary key (clinica_id, profissional_id),
  check (num_nonnulls(conferido_em, conferido_por, certo) in (0, 3))
);
create index registros_por_conferir on registros_a_conferir (desde) where conferido_em is null;
select proteger('registros_a_conferir', 'select');
-- Quem guarda é o gatilho daqui; quem confere é o painel.
create policy do_dono on registros_a_conferir to current_user using (true) with check (true);
create policy da_plataforma on registros_a_conferir to silvea_plataforma using (true) with check (true);
grant select, update (conferido_em, conferido_por, certo) on registros_a_conferir to silvea_plataforma;

create function guarda_registro() returns trigger language plpgsql
security definer set search_path = public, pg_temp as $$
begin
  insert into registros_a_conferir as r (clinica_id, profissional_id, nome, conselho, numero, uf)
  select new.clinica_id, p.id, p.nome, new.conselho, new.numero, new.uf from profissionais p
  where p.clinica_id = new.clinica_id and p.id = new.profissional_id and num_nonnulls(new.conselho, new.numero, new.uf) = 3
  on conflict (clinica_id, profissional_id) do update set nome = excluded.nome, conselho = excluded.conselho, numero = excluded.numero,
    uf = excluded.uf, desde = now(), conferido_em = null, conferido_por = null, certo = null
    where (r.conselho, r.numero, r.uf) is distinct from (excluded.conselho, excluded.numero, excluded.uf);
  return null;
end $$;
create trigger guarda_registro after insert or update of conselho, numero, uf on profissionais_ficha for each row
  execute function guarda_registro();
insert into registros_a_conferir (clinica_id, profissional_id, nome, conselho, numero, uf)
  select f.clinica_id, f.profissional_id, p.nome, f.conselho, f.numero, f.uf from profissionais_ficha f
  join profissionais p on p.clinica_id = f.clinica_id and p.id = f.profissional_id
  where num_nonnulls(f.conselho, f.numero, f.uf) = 3
  on conflict do nothing;
