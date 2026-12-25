-- Abertura: a clínica nasce pela mão de quem vai usar, com convite da Silvea ou pela porta aberta, que nasce fechada.
-- Tudo daqui é da plataforma. Segredo só em resumo, e nada do que a pessoa escreve no caminho fica fora da clínica dela.

-- Endereço que confunde quem recebe o link. `not valid`: clínica antiga com um destes nomes continua como está.
alter table clinicas add constraint slug_proibido check (slug !~
  '^(abrir|abertura|entrar|login|conta|contas|acesso|senha|seguranca|blog|loja|site|web|m|dev|teste|demo|docs|cdn|static|assets|img|ns[0-9]*|mx[0-9]*|smtp|imap|pop|vpn|ssh|root|suporte-.*|silvea-.*|.*-silvea|pagamento|pagamentos|cobranca|fatura|faturas|boleto|pix|governo|gov|anvisa|sus|receita)$') not valid;

-- O teste. Quem nasceu nele leva a marca para sempre: só dela o painel pode fazer o fim virar leitura.
alter table contratos
  add column teste_ate date,
  add column nasceu_em_teste boolean not null default false,
  -- Quando a gerência viu na tela que o prazo está no fim, ou alguém da Silvea avisou.
  add column teste_aviso_em timestamptz,
  add constraint teste_so_de_quem_nasceu check (teste_ate is null or nasceu_em_teste);
create index contratos_em_teste on contratos (teste_ate) where teste_ate is not null;
grant update (teste_aviso_em) on contratos to silvea_app;

create table abertura_porta (
  uma boolean primary key default true check (uma),
  -- `fechada`: só com convite. `fila`: a pessoa pede, e alguém da Silvea aprova. `aberta`: cria na hora.
  porta text not null default 'fechada' check (porta in ('fechada', 'fila', 'aberta')),
  plano_id text not null references planos,
  teste_dias smallint not null default 14 check (teste_dias between 1 and 90),
  -- Clínicas por dia pela porta aberta. Passou disto, vira fila até amanhã.
  por_dia smallint not null default 10 check (por_dia between 1 and 500),
  versao int not null default 1
);
insert into abertura_porta (plano_id) select id from planos order by (id = 'clinica') desc, id limit 1;
grant select on abertura_porta to silvea_plataforma;
grant update (porta, plano_id, teste_dias, por_dia, versao) on abertura_porta to silvea_plataforma;

create table abertura_convites (
  id uuid primary key,
  resumo bytea not null unique check (octet_length(resumo) = 32),
  -- Um apelido para a equipe saber de quem é. Nunca aparece na página.
  para text not null check (length(para) between 2 and 80),
  plano_id text not null references planos,
  teste_dias smallint check (teste_dias between 1 and 90),
  area text check (area ~ '^[a-z_]{2,40}$'),
  jeito text check (jeito in ('sozinho', 'equipe')),
  usos_ate smallint not null default 1 check (usos_ate between 1 and 50),
  usos smallint not null default 0,
  vale_ate timestamptz not null,
  cortado_em timestamptz,
  por uuid references plataforma_usuarios,
  em timestamptz not null default now(),
  constraint convite_nao_passa check (usos between 0 and usos_ate)
);
create index abertura_convites_em on abertura_convites (em desc);
grant select, insert on abertura_convites to silvea_plataforma;
grant update (usos, cortado_em) on abertura_convites to silvea_plataforma;

-- Quem abriu a página e até onde foi. Sem nome, sem contato, sem de onde veio.
create table abertura_visitas (
  id uuid primary key,
  resumo bytea not null unique check (octet_length(resumo) = 32),
  convite_id uuid references abertura_convites,
  -- 1 abriu, 2 profissão, 3 clínica, 4 pessoa, 5 senha, 6 criou.
  passo smallint not null default 1 check (passo between 1 and 6),
  area text check (area ~ '^[a-z_]{2,40}$'),
  pediu boolean not null default false,
  clinica_id uuid unique references clinicas,
  em timestamptz not null default now(),
  mexida_em timestamptz not null default now(),
  check ((passo = 6) = (clinica_id is not null))
);
create index abertura_visitas_em on abertura_visitas (em desc);
grant select, insert, delete on abertura_visitas to silvea_plataforma;
grant update (passo, area, pediu, clinica_id, mexida_em) on abertura_visitas to silvea_plataforma;

-- Quem pediu para entrar pela porta. Some noventa dias depois.
create table abertura_pedidos (
  id uuid primary key,
  nome text not null check (length(nome) between 2 and 120),
  telefone text not null check (telefone ~ '^\d{10,13}$'),
  clinica text not null check (length(clinica) between 2 and 80),
  area text not null check (area ~ '^[a-z_]{2,40}$'),
  situacao text not null default 'esperando' check (situacao in ('esperando', 'aprovado', 'recusado')),
  convite_id uuid references abertura_convites,
  por uuid references plataforma_usuarios,
  em timestamptz not null default now(),
  respondido_em timestamptz,
  check ((situacao = 'esperando') = (respondido_em is null))
);
create index abertura_pedidos_em on abertura_pedidos (situacao, em desc);
grant select, insert, delete on abertura_pedidos to silvea_plataforma;
grant update (situacao, convite_id, por, respondido_em) on abertura_pedidos to silvea_plataforma;

-- Quantas vezes cada rede fez cada coisa na última hora. A chave é um resumo com o assunto dentro: não diz a rede.
create table abertura_contas (
  chave bytea primary key check (octet_length(chave) = 32),
  vezes int not null default 1,
  desde timestamptz not null default now()
);
create index abertura_contas_velhas on abertura_contas (desde);
grant select, insert, update, delete on abertura_contas to silvea_plataforma;

do $$ declare t text; begin
  foreach t in array array['abertura_porta', 'abertura_convites', 'abertura_visitas', 'abertura_pedidos', 'abertura_contas'] loop
    execute format('alter table %I enable row level security', t);
    execute format('alter table %I force row level security', t);
    execute format('create policy da_plataforma on %I to silvea_plataforma using (true) with check (true)', t);
  end loop;
end $$;

-- O que a gerência aceitou ao abrir: a versão, o resumo do texto e a hora. É da clínica, e ela leva embora.
create table aceites (
  clinica_id uuid not null references clinicas,
  versao text not null check (versao ~ '^\d{4}-\d{2}-\d{2}$'),
  usuario_id uuid not null,
  texto_resumo bytea not null check (octet_length(texto_resumo) = 32),
  em timestamptz not null default now(),
  primary key (clinica_id, versao, usuario_id),
  foreign key (clinica_id, usuario_id) references usuarios
);
select proteger('aceites', 'select');
create trigger aceites_fixo before update or delete on aceites for each row execute function nao_muda();

-- O bilhete de uma vez só, de `abrir` para o endereço da clínica: dois endereços não dividem cookie.
create table chegada_passes (
  clinica_id uuid not null,
  usuario_id uuid not null,
  resumo bytea not null check (octet_length(resumo) = 32),
  expira_em timestamptz not null,
  primary key (clinica_id, usuario_id),
  foreign key (clinica_id, usuario_id) references usuarios on delete cascade
);
select proteger('chegada_passes', 'select, delete');

-- Termina o que `prepara_clinica` começou, para quem abriu por conta própria: a senha já é dela, o PIN também, e quem
-- atende já está na agenda, com o registro. Só serve na clínica que acabou de nascer, antes de alguém entrar.
create function abre_clinica(p_clinica uuid, p_usuario uuid, p_pin_hash text, p_quem jsonb, p_termos text,
  p_termos_resumo bytea, p_passe bytea) returns boolean
language plpgsql security definer set search_path = public, pg_temp as $$
declare prof uuid := gen_random_uuid();
begin
  perform set_config('app.clinica', p_clinica::text, true);
  if exists (select 1 from auditoria where clinica_id = p_clinica)
     or (select count(*) from usuarios where clinica_id = p_clinica) <> 1 then
    return false;
  end if;
  update usuarios set pin_hash = p_pin_hash where clinica_id = p_clinica and id = p_usuario;
  if not found then return false; end if;
  delete from senhas_provisorias where clinica_id = p_clinica and usuario_id = p_usuario;
  insert into aceites (clinica_id, versao, usuario_id, texto_resumo) values (p_clinica, p_termos, p_usuario, p_termos_resumo);
  insert into chegada_passes (clinica_id, usuario_id, resumo, expira_em) values (p_clinica, p_usuario, p_passe, now() + interval '10 minutes');
  if p_quem is not null then
    insert into profissionais (clinica_id, id, usuario_id, nome, curto, conselho, sala_id, ordem)
      select p_clinica, prof, p_usuario, p_quem->>'nome', p_quem->>'curto',
        (p_quem->>'conselho') || ' ' || (p_quem->>'numero') || ' ' || (p_quem->>'uf'), (select id from salas where clinica_id = p_clinica limit 1), 1;
    insert into profissionais_ficha (clinica_id, profissional_id, conselho, numero, uf)
      values (p_clinica, prof, p_quem->>'conselho', p_quem->>'numero', p_quem->>'uf');
    insert into profissional_tipos (clinica_id, profissional_id, tipo_id)
      select p_clinica, prof, id from tipos_atendimento where clinica_id = p_clinica and ativo;
    insert into expedientes (clinica_id, id, profissional_id, dia, de_min, ate_min)
      select p_clinica, gen_random_uuid(), prof, dia, de_min, ate_min from horarios_clinica where clinica_id = p_clinica;
  end if;
  insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe)
    values (p_clinica, gen_random_uuid(), p_usuario, 'abriu', 'clinica', p_clinica, jsonb_build_object('termos', p_termos));
  return true;
end $$;
revoke execute on function abre_clinica(uuid, uuid, text, jsonb, text, bytea, bytea) from public;
grant execute on function abre_clinica(uuid, uuid, text, jsonb, text, bytea, bytea) to silvea_plataforma;

-- A resposta se perdeu e a pessoa tocou de novo: outro bilhete no lugar do que ninguém usou. Quem já entrou não ganha.
create function repete_passe(p_clinica uuid, p_passe bytea) returns boolean
language plpgsql security definer set search_path = public, pg_temp as $$
begin
  perform set_config('app.clinica', p_clinica::text, true);
  update chegada_passes set resumo = p_passe where clinica_id = p_clinica and expira_em > now();
  return found;
end $$;
revoke execute on function repete_passe(uuid, bytea) from public;
grant execute on function repete_passe(uuid, bytea) to silvea_plataforma;

-- Clínica aberta por quem vai usar não tem ninguém da equipe por trás: a linha da auditoria diz isso, em branco.
alter table plataforma_historico alter column usuario_id drop not null;
