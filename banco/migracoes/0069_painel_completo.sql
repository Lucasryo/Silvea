-- O painel da Silvea por inteiro: o que cada clínica alcança, quem paga o quê, recado às clínicas e a saúde do
-- sistema. Continua valendo a regra da 0024: a plataforma não lê paciente, prontuário, agenda nem o caixa da clínica.

-- 1. O pacote. `fora` diz o que o plano NÃO leva: recurso novo já nasce em todos, até alguém decidir o contrário.
alter table planos
  add column fora text[] not null default '{}' check (array_length(fora, 1) is null or array_length(fora, 1) <= 200),
  add column versao int not null default 1,
  add constraint plano_id_curto check (id ~ '^[a-z0-9-]{2,40}$');
grant insert, update (nome, preco, usuarios_ate, fora, versao) on planos to silvea_plataforma;

-- Sem clínica: vale para todas. A falta da linha é "em todas". `nenhuma` é a parada de emergência e vence tudo.
create table recursos (
  modulo text primary key check (length(modulo) between 2 and 60),
  alcance text not null check (alcance in ('todas','parte','nenhuma')),
  porcentagem smallint not null default 100 check (porcentagem between 0 and 100),
  -- A gerência da clínica lê o motivo no lugar do recurso.
  motivo text check (length(motivo) between 3 and 200),
  mudou_em timestamptz not null default now(),
  versao int not null default 1,
  check (alcance <> 'nenhuma' or motivo is not null)
);
grant select on recursos to silvea_app;
grant select, insert, update on recursos to silvea_plataforma;

-- A exceção de uma clínica: dada ou tirada, com ou sem dia para acabar. Passou do dia, volta a valer o plano.
create table recursos_clinica (
  clinica_id uuid not null references clinicas,
  modulo text not null check (length(modulo) between 2 and 60),
  estado text not null check (estado in ('ligado','fora','plano')),
  ate date,
  mudou_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, modulo)
);
alter table recursos_clinica enable row level security;
alter table recursos_clinica force row level security;
create policy da_clinica on recursos_clinica for select to silvea_app using (clinica_id = (select clinica_atual()));
create policy da_plataforma on recursos_clinica to silvea_plataforma using (true) with check (true);
grant select on recursos_clinica to silvea_app;
grant select, insert, update on recursos_clinica to silvea_plataforma;

-- A gerência pediu um recurso que o plano dela não leva. A Silvea responde e a linha fica respondida.
create table recursos_pedidos (
  clinica_id uuid not null references clinicas,
  modulo text not null check (length(modulo) between 2 and 60),
  quem text not null check (length(quem) between 1 and 120),
  em timestamptz not null default now(),
  respondido_em timestamptz,
  primary key (clinica_id, modulo)
);
select proteger('recursos_pedidos', 'select, insert, update');
create policy da_plataforma on recursos_pedidos to silvea_plataforma using (true) with check (true);
grant select, update (respondido_em) on recursos_pedidos to silvea_plataforma;

-- O que a clínica ligou e desligou, de todas de uma vez. Só o nome do recurso e o estado.
create function modulos_das_clinicas() returns table (clinica_id uuid, modulo text, estado text)
language plpgsql security definer set search_path = public, pg_temp as $$
declare c record; antes text := current_setting('app.clinica', true);
begin
  -- `clinicas` não tem `force`: o dono, que é quem roda isto, vê todas.
  for c in select k.id from clinicas k loop
    perform set_config('app.clinica', c.id::text, true);
    return query select m.clinica_id, m.modulo, m.estado from modulos_clinica m where m.clinica_id = c.id;
  end loop;
  perform set_config('app.clinica', coalesce(antes, ''), true);
end $$;
revoke execute on function modulos_das_clinicas() from public;
grant execute on function modulos_das_clinicas() to silvea_plataforma;

-- 2. Cobrança. `valor` vazio é o preço do plano. Nada aqui cobra sozinho: quem diz que recebeu é uma pessoa.
alter table contratos
  add column valor bigint check (valor >= 0),
  add column dia_vence smallint not null default 10 check (dia_vence between 1 and 28),
  add column telefone text check (length(telefone) between 8 and 20),
  add column email text check (length(email) between 3 and 200);
create table plataforma_faturas (
  clinica_id uuid not null references clinicas,
  mes date not null check (extract(day from mes) = 1),
  situacao text not null check (situacao in ('aberta','paga','perdoada')),
  valor bigint not null check (valor >= 0),
  em date,
  como text check (length(como) between 2 and 40),
  versao int not null default 1,
  primary key (clinica_id, mes),
  check (situacao <> 'paga' or em is not null)
);
alter table plataforma_faturas enable row level security;
alter table plataforma_faturas force row level security;
create policy da_plataforma on plataforma_faturas to silvea_plataforma using (true) with check (true);
grant select, insert, update on plataforma_faturas to silvea_plataforma;

-- 3. Recado da Silvea no alto da tela das clínicas. `clinica_id` vazia é para todas.
create table comunicados (
  id uuid primary key,
  clinica_id uuid references clinicas,
  texto text not null check (length(texto) between 5 and 240),
  de timestamptz not null default now(),
  ate timestamptz not null,
  criado_em timestamptz not null default now(),
  versao int not null default 1,
  -- Recolher é trazer o fim para agora.
  check (ate >= de)
);
create index comunicados_valendo on comunicados (ate);
alter table comunicados enable row level security;
alter table comunicados force row level security;
create policy da_clinica on comunicados for select to silvea_app
  using (clinica_id is null or clinica_id = (select clinica_atual()));
create policy da_plataforma on comunicados to silvea_plataforma using (true) with check (true);
grant select on comunicados to silvea_app;
grant select, insert, update (ate, versao) on comunicados to silvea_plataforma;

-- 4. Quem trabalha na Silvea: entra gente nova e sai quem não é mais. Trocar a senha de alguém continua só no servidor.
grant insert, update (ativo) on plataforma_usuarios to silvea_plataforma;

-- 5. A saúde do sistema. Cada servidor escreve o próprio minuto. Só contas: nem endereço pedido, nem pessoa, nem texto.
create table plataforma_pulsos (
  servidor text not null check (length(servidor) between 1 and 60),
  minuto timestamptz not null,
  versao text not null,
  pedidos int not null,
  falhas int not null,
  recusas int not null,
  lentos int not null,
  -- 95 de cada 100 pedidos couberam neste tempo.
  p95_ms int not null,
  banco_ms int not null,
  telas int not null,
  vagas_livres int not null,
  conexoes int not null,
  conexoes_livres int not null,
  memoria_mb int,
  primary key (minuto, servidor)
);
-- O desenho da rota que falhou, como `GET /pacientes/{id}`, nunca o endereço de verdade.
create table plataforma_falhas (
  hora timestamptz not null,
  rota text not null check (length(rota) between 1 and 200),
  quantas int not null,
  ultima timestamptz not null default now(),
  primary key (hora, rota)
);
create table plataforma_uso_horas (
  clinica_id uuid not null,
  hora timestamptz not null,
  pedidos int not null,
  falhas int not null,
  primary key (clinica_id, hora)
);
create index uso_por_hora on plataforma_uso_horas (hora);
-- Serve para contar quantas pessoas usaram no dia. A plataforma grava e conta, e não lê quem foi.
create table plataforma_uso_dias (
  clinica_id uuid not null,
  dia date not null,
  usuario_id uuid not null,
  primary key (clinica_id, dia, usuario_id)
);
create index uso_por_dia on plataforma_uso_dias (dia);
-- O que os roteiros de `entrega/` contam: a última cópia, a última prova de que ela volta, a vigia e o disco.
create table plataforma_marcas (
  nome text primary key check (nome in ('copia','prova','vigia','troca')),
  quando timestamptz not null default now(),
  certo boolean not null,
  detalhe text check (length(detalhe) <= 1000),
  numero int
);
do $$ declare t text; begin
  foreach t in array array['plataforma_uso_horas','plataforma_uso_dias'] loop
    execute format('alter table %I enable row level security', t);
    execute format('alter table %I force row level security', t);
    execute format('create policy da_plataforma on %I to silvea_plataforma using (true) with check (true)', t);
  end loop;
end $$;
grant select, insert, update, delete on plataforma_pulsos, plataforma_falhas, plataforma_uso_horas to silvea_plataforma;
grant insert, delete, select (clinica_id, dia) on plataforma_uso_dias to silvea_plataforma;
grant select on plataforma_marcas to silvea_plataforma;
