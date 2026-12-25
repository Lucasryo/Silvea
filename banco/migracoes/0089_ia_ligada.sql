-- A clínica liga a IA que quiser, por MCP. A IA entra com uma chave, a mesma de `ligacoes_chaves`, e a chave diz o modo:
-- só lê, pede e espera uma pessoa, ou faz sozinha o que tem volta. O que ela pede fica em `ligacoes_ia_pedidos` até alguém
-- decidir. Quem não aceita chave colada entra por consentimento: código de uma vez só e passes que trocam a cada uso.

-- ---------------------------------------------------------------------------------------------------------
-- 1. A chave de uma IA
-- ---------------------------------------------------------------------------------------------------------

-- Sem modo é chave de sistema, que fala com a API aberta. Com modo é de IA, que só fala com o endereço dela.
alter table ligacoes_chaves
  add column modo text check (modo in ('le','pede','faz')),
  -- O endereço que diz quem é o programa, quando ele entrou por consentimento. Nulo é chave colada.
  add column cliente text collate "C" check (length(cliente) between 10 and 600),
  add constraint cliente_e_de_ia check (cliente is null or modo is not null);
grant select (modo) on ligacoes_chaves to silvea_plataforma;

-- O modo também não muda: quem quer outro faz outra.
drop trigger chave_fixa on ligacoes_chaves;
create trigger chave_fixa before update of nome, resumo, comeco, alcance, criada_por, criada_em, expira_em, cortada_em, modo, cliente on ligacoes_chaves
  for each row when (old.cortada_em is not null or new.cortada_em is null) execute function chave_fixa();

-- ---------------------------------------------------------------------------------------------------------
-- 2. Entrar por consentimento
-- ---------------------------------------------------------------------------------------------------------

-- O código que sai do consentimento. Vale um minuto e uma vez, para quem provar que começou o pedido.
create table ligacoes_ia_codigos (
  clinica_id uuid not null references clinicas,
  resumo bytea not null check (length(resumo) = 32),
  chave_id uuid not null,
  volta text collate "C" not null check (length(volta) between 8 and 600),
  desafio text collate "C" not null check (length(desafio) = 43),
  recurso text collate "C" not null check (length(recurso) between 8 and 300),
  criado_em timestamptz not null default now(),
  expira_em timestamptz not null default now() + interval '1 minute',
  usado_em timestamptz,
  primary key (clinica_id, resumo),
  foreign key (clinica_id, chave_id) references ligacoes_chaves
);
select proteger('ligacoes_ia_codigos', 'select, insert, update');
create index codigos_velhos on ligacoes_ia_codigos (criado_em);

-- O passe de acesso dura uma hora. O de renovar troca a cada uso, e usado de novo corta a chave inteira.
create table ligacoes_ia_passes (
  clinica_id uuid not null references clinicas,
  resumo bytea not null check (length(resumo) = 32),
  chave_id uuid not null,
  tipo text not null check (tipo in ('acesso','renova')),
  criado_em timestamptz not null default now(),
  expira_em timestamptz not null,
  trocado_em timestamptz,
  primary key (clinica_id, resumo),
  foreign key (clinica_id, chave_id) references ligacoes_chaves
);
select proteger('ligacoes_ia_passes', 'select, insert, update');
create index passes_velhos on ligacoes_ia_passes (expira_em);

-- ---------------------------------------------------------------------------------------------------------
-- 3. O que a IA pede para mudar
-- ---------------------------------------------------------------------------------------------------------

create table ligacoes_ia_pedidos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  -- O que a pessoa e a IA dizem uma à outra: "pedido 12".
  numero int not null check (numero > 0),
  chave_id uuid not null,
  ferramenta text collate "C" not null check (length(ferramenta) between 3 and 60),
  -- O horário ou a ficha de que o pedido fala, quando já existe.
  alvo uuid,
  corpo jsonb not null default '{}',
  -- Nas palavras da IA. Nunca é ordem: é texto de fora, mostrado como tal.
  por_que text check (length(por_que) between 1 and 300),
  -- O pedido, em resumo: a IA que repete recebe o mesmo número, e a fila não enche.
  resumo bytea not null check (length(resumo) = 32),
  situacao text not null default 'espera' check (situacao in ('espera','aprovado','recusado','vencido')),
  criado_em timestamptz not null default now(),
  expira_em timestamptz not null,
  ajustado boolean not null default false,
  decidido_em timestamptz,
  decidido_por uuid,
  recado text check (length(recado) between 3 and 300),
  -- O que nasceu ou mudou, e o passo que desfaz.
  feito uuid,
  passo uuid,
  versao int not null default 1,
  primary key (clinica_id, id),
  constraint pedido_numero unique (clinica_id, numero),
  check ((situacao in ('aprovado','recusado')) = (decidido_por is not null)),
  check ((decidido_por is null) = (decidido_em is null)),
  foreign key (clinica_id, chave_id) references ligacoes_chaves,
  foreign key (clinica_id, decidido_por) references usuarios
);
select proteger('ligacoes_ia_pedidos', 'select, insert, update');
create unique index pedido_repetido on ligacoes_ia_pedidos (clinica_id, chave_id, resumo) where situacao = 'espera';
create index pedidos_esperando on ligacoes_ia_pedidos (clinica_id, id) where situacao = 'espera';
create index pedidos_por_chave on ligacoes_ia_pedidos (clinica_id, chave_id, numero desc);
create index pedidos_velhos on ligacoes_ia_pedidos (criado_em);

-- ---------------------------------------------------------------------------------------------------------
-- 4. Registro, saúde e entrada
-- ---------------------------------------------------------------------------------------------------------

alter table ligacoes_registro add column chave_id uuid;
create index registro_da_chave on ligacoes_registro (clinica_id, chave_id, id desc) where chave_id is not null;

-- A mesma de antes. O que muda: chave de IA conta na ligação dela, e parar só as IAs não para as outras.
create or replace function chave_entra(p_clinica uuid, p_resumo bytea) returns table (id uuid, nome text, criada_por uuid, alcance text[],
  expira_em timestamptz, restam int, passou boolean, parada text, volta_em_s int)
language plpgsql security definer set search_path = public, pg_temp as $$
declare k ligacoes_chaves; teto int; n bigint; aqui timestamp; hoje date; p text; foi boolean; onde text;
begin
  select * into k from ligacoes_chaves x where x.clinica_id = p_clinica and x.resumo = p_resumo and x.cortada_em is null and x.expira_em > now();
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
  return query select k.id, k.nome, k.criada_por, k.alcance, k.expira_em, case when teto is not null then greatest(teto - coalesce(n, teto), 0)::int end,
    p is null and n is null, p, ceil(extract(epoch from (hoje + 1)::timestamp - aqui))::int;
end $$;

-- O que veio no cabeçalho é a própria chave ou um passe de acesso dela. Devolve também o modo.
create function chave_ou_passe(p_clinica uuid, p_resumo bytea) returns table (id uuid, nome text, criada_por uuid, alcance text[],
  expira_em timestamptz, restam int, passou boolean, parada text, volta_em_s int, modo text)
language sql security definer set search_path = public, pg_temp as $$
  select e.*, k.modo
  from chave_entra(p_clinica, coalesce(
         (select c.resumo from ligacoes_ia_passes p join ligacoes_chaves c on c.clinica_id = p.clinica_id and c.id = p.chave_id
           where p.clinica_id = p_clinica and p.resumo = p_resumo and p.tipo = 'acesso' and p.expira_em > now()), p_resumo)) e
  join ligacoes_chaves k on k.clinica_id = p_clinica and k.id = e.id
$$;
revoke execute on function chave_ou_passe(uuid, bytea) from public;
grant execute on function chave_ou_passe(uuid, bytea) to silvea_app;

-- Contou como certa na entrada e deu errado depois.
create function ia_errou(p_erro text) returns void language sql as $$
  update ligacoes_contas set certas = greatest(certas - 1, 0), erradas = erradas + 1, ultima_certa = false, ultimo_erro = left(p_erro, 200)
   where clinica_id = clinica_atual() and ligacao = 'ia'
     and hora = (select max(hora) from ligacoes_contas where clinica_id = clinica_atual() and ligacao = 'ia')
$$;

-- A hora como o relógio da clínica mostra, com a diferença escrita: IA que lê 13:15Z marca às 13:15.
create function hora_da_clinica(quando timestamptz, fuso text) returns text language sql stable parallel safe as $$
  select to_char(quando at time zone fuso, 'YYYY-MM-DD"T"HH24:MI:SS') || case when m < 0 then '-' else '+' end
      || lpad((abs(m) / 60)::text, 2, '0') || ':' || lpad((abs(m) % 60)::text, 2, '0')
  from (select (extract(epoch from (quando at time zone fuso) - (quando at time zone 'UTC')) / 60)::int as m) x
$$;

create or replace view ligacoes_em_uso with (security_invoker = true) as
  with usa as (
    select clinica_id, ligacao from ligacoes where ligada
    union select clinica_id, case when modo is null then 'chaves' else 'ia' end from ligacoes_chaves where cortada_em is null and expira_em > now()
    union select clinica_id, 'avisos' from ligacoes_avisos where ativo or desligado_porque is not null
    union select clinica_id, 'calendario' from ligacoes_calendarios),
  contas as (
    select clinica_id, ligacao, sum(certas) as certas, sum(erradas) as erradas, max(ultima_em) as ultima_em,
           (array_agg(ultima_certa order by hora desc))[1] as ultima_certa,
           (array_agg(ultimo_erro order by hora desc) filter (where ultimo_erro is not null))[1] as ultimo_erro
    from ligacoes_contas where hora > now() - interval '24 hours' group by 1, 2),
  fila as (
    select clinica_id, count(*) as esperando, min(aconteceu_em) as mais_velha
    from ligacoes_entregas where situacao in ('espera','mandando') group by 1),
  parou as (select distinct clinica_id from ligacoes_avisos where not ativo and desligado_porque is not null)
  select u.clinica_id, u.ligacao, coalesce(c.certas, 0)::bigint as certas, coalesce(c.erradas, 0)::bigint as erradas, c.ultima_em, c.ultimo_erro,
         case when u.ligacao = 'avisos' then coalesce(f.esperando, 0) else 0 end as esperando,
         case when u.ligacao = 'avisos' then f.mais_velha end as mais_velha,
         coalesce(not c.ultima_certa, false) or (u.ligacao = 'avisos' and p.clinica_id is not null) as com_problema
  from usa u left join contas c using (clinica_id, ligacao) left join fila f using (clinica_id) left join parou p using (clinica_id);

create or replace function limpa_ligacoes() returns int language plpgsql security definer set search_path = public, pg_temp as $$
declare n int; soma int := 0;
begin
  delete from ligacoes_registro where ctid = any(array(select ctid from ligacoes_registro where quando < now() - interval '30 days' limit 5000));
  get diagnostics n = row_count; soma := soma + n;
  delete from ligacoes_entregas where ctid = any(array(select ctid from ligacoes_entregas where aconteceu_em < now() - interval '30 days' limit 5000));
  get diagnostics n = row_count; soma := soma + n;
  delete from ligacoes_pedidos where ctid = any(array(select ctid from ligacoes_pedidos where quando < now() - interval '1 day' limit 5000));
  get diagnostics n = row_count; soma := soma + n;
  delete from ligacoes_chegou where ctid = any(array(select ctid from ligacoes_chegou where quando < now() - interval '30 days' limit 5000));
  get diagnostics n = row_count; soma := soma + n;
  delete from ligacoes_contas where ctid = any(array(select ctid from ligacoes_contas where hora < now() - interval '30 days' limit 5000));
  get diagnostics n = row_count; soma := soma + n;
  delete from ligacoes_ia_pedidos where ctid = any(array(select ctid from ligacoes_ia_pedidos where criado_em < now() - interval '30 days' limit 5000));
  get diagnostics n = row_count; soma := soma + n;
  delete from ligacoes_ia_codigos where ctid = any(array(select ctid from ligacoes_ia_codigos where criado_em < now() - interval '1 day' limit 5000));
  get diagnostics n = row_count; soma := soma + n;
  delete from ligacoes_ia_passes where ctid = any(array(select ctid from ligacoes_ia_passes where expira_em < now() limit 5000));
  get diagnostics n = row_count; soma := soma + n;
  return soma;
end $$;
