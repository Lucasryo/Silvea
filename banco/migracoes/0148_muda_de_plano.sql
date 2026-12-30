-- A clínica muda de plano e compra pessoas a mais por dentro de Meu plano. Subir vale na hora e cobra só a diferença dos
-- dias que faltam; descer vale na próxima cobrança. O preço de cada pessoa a mais mora no plano, e nulo é não vender.
alter table planos add column pessoa_a_mais bigint check (pessoa_a_mais between 1 and 100000000);
grant update (pessoa_a_mais) on planos to silvea_plataforma;

-- Quantas a clínica paga além das do plano, e quanto todas elas somam por mês. O preço de quem já comprou não muda sozinho.
-- `valor` continua sendo só o do plano: a mensalidade é `coalesce(valor, preco) + a_mais_valor`, menos o desconto.
alter table contratos
  add column a_mais int not null default 0 check (a_mais between 0 and 500),
  add column a_mais_valor bigint not null default 0 check (a_mais_valor >= 0),
  add constraint a_mais_inteiro check (a_mais_valor = 0 or a_mais > 0);

create table assinatura_mudancas (
  id uuid primary key,
  clinica_id uuid not null references clinicas,
  usuario_id uuid not null,
  de_plano text not null references planos,
  de_a_mais int not null,
  -- O que se cobrava por mês, e a volta ao valor cheio que estava marcada: desistir põe de novo.
  de_valor bigint not null check (de_valor > 0),
  de_volta_para bigint,
  plano_id text not null references planos,
  a_mais int not null check (a_mais between 0 and 500),
  a_mais_valor bigint not null check (a_mais_valor >= 0),
  -- Por mês, sem desconto e com o que ainda vale.
  cheio bigint not null check (cheio > 0),
  valor bigint not null check (valor > 0 and valor <= cheio),
  -- O que a clínica leu que sairia do cartão na hora.
  agora bigint not null check (agora >= 0),
  -- Nulo é na hora.
  vale_em date,
  -- `aberta`: o fornecedor ainda não respondeu. `marcada`: ele já sabe, e aqui vale em `vale_em`.
  situacao text not null default 'aberta' check (situacao in ('aberta', 'marcada', 'feita', 'recusada', 'desistiu', 'caiu')),
  termos text not null check (termos ~ '^\d{4}-\d{2}-\d{2}$'),
  termos_resumo bytea not null check (octet_length(termos_resumo) = 32),
  criada_em timestamptz not null default now(),
  mudou_em timestamptz not null default now(),
  check (situacao <> 'marcada' or vale_em is not null),
  foreign key (clinica_id, usuario_id) references usuarios
);
create unique index assinatura_mudanca_viva on assinatura_mudancas (clinica_id) where situacao in ('aberta', 'marcada');
create index assinatura_mudancas_da_clinica on assinatura_mudancas (clinica_id, criada_em desc);
select proteger('assinatura_mudancas', 'select');
create policy da_plataforma on assinatura_mudancas to silvea_plataforma using (true) with check (true);
grant select, insert, update on assinatura_mudancas to silvea_plataforma;

-- O que foi combinado à parte com a clínica e ainda vale. Nulo é nada combinado, e o nulo de dentro do json é sem limite.
create function limite_a_parte(p_clinica uuid, p_recurso text) returns jsonb language sql stable as $$
  select coalesce(l.limites -> p_recurso -> 'teto', 'null') from limites_clinica l
  where l.clinica_id = p_clinica and l.limites ? p_recurso
    and coalesce((l.limites -> p_recurso ->> 'ate')::date >= (now() at time zone 'America/Sao_Paulo')::date, true)
$$;

-- O teto que vale hoje. A exceção vence o plano, e as pessoas a mais somam nos dois. Com uma troca a caminho vale o menor dos
-- dois: quem coube no plano novo para pedir continua cabendo no dia. Nulo é sem limite, e `least` o deixa de fora.
create or replace function teto_do_limite(p_clinica uuid, p_recurso text) returns int language plpgsql stable as $$
declare x jsonb := limite_a_parte(p_clinica, p_recurso); mais int := 0; hoje int; depois int;
begin
  if p_recurso = 'pessoas' then
    mais := coalesce((select c.a_mais from contratos c where c.clinica_id = p_clinica), 0);
  end if;
  if x is not null then
    return (x #>> '{}')::int + least(mais, case when p_recurso = 'pessoas' then (select m.a_mais from assinatura_mudancas m
      where m.clinica_id = p_clinica and m.situacao in ('aberta', 'marcada')) end);
  end if;
  select (p.limites ->> p_recurso)::int + mais into hoje from contratos c join planos p on p.id = c.plano_id where c.clinica_id = p_clinica;
  if p_recurso = 'pessoas' then
    select (p.limites ->> 'pessoas')::int + m.a_mais into depois from assinatura_mudancas m join planos p on p.id = m.plano_id
      where m.clinica_id = p_clinica and m.situacao in ('aberta', 'marcada');
  end if;
  return least(hoje, depois);
end $$;

-- A mesma da 0073, com as pessoas a mais em `do_plano`.
create or replace function limites_das_clinicas(p_clinica uuid default null)
returns table (clinica_id uuid, recurso text, usado bigint, teto int, do_plano int)
language plpgsql security definer set search_path = public, pg_temp as $$
declare c record; antes text := current_setting('app.clinica', true);
begin
  for c in select k.id from clinicas k where p_clinica is null or k.id = p_clinica loop
    perform set_config('app.clinica', c.id::text, true);
    return query select c.id, r, usado_do_limite(c.id, r), teto_do_limite(c.id, r),
        (select (p.limites ->> r)::int + case when r = 'pessoas' then t.a_mais else 0 end from contratos t join planos p on p.id = t.plano_id where t.clinica_id = c.id)
      from unnest(limites_que_existem()) with ordinality u(r, o) order by o;
  end loop;
  perform set_config('app.clinica', coalesce(antes, ''), true);
end $$;

-- A mesma da 0073, dizendo onde a clínica resolve sozinha.
create or replace function barra_no_limite() returns trigger language plpgsql as $$
declare r text := tg_argv[0]; teto int;
begin
  if desfazendo() then return null; end if;
  -- O teto de pessoas muda pela mão da clínica: quem entra enquanto ela confirma a troca espera, e lê o teto que ficou.
  if r = 'pessoas' then perform pg_advisory_xact_lock(hashtextextended('limite/pessoas/' || new.clinica_id, 0)); end if;
  teto := teto_do_limite(new.clinica_id, r);
  if teto is null then return null; end if;
  -- Dois ao mesmo tempo no último lugar: o segundo espera o primeiro e vê que encheu.
  perform pg_advisory_xact_lock(hashtextextended('limite/' || r || '/' || new.clinica_id, 0));
  if usado_do_limite(new.clinica_id, r) > teto then
    raise exception '%', format(case r
        when 'pessoas' then 'O plano da clínica vai até %s com acesso. Encerre um acesso parado ou aumente o plano em Meu plano.'
        when 'profissionais' then 'O plano da clínica vai até %s profissionais. Tire de uso quem saiu ou fale com a Silvea.'
        when 'avisos' then 'O plano da clínica vai até %s avisos. Apague um que não usa ou fale com a Silvea.'
        when 'ia_mes' then 'A clínica usou as %s ajudas da IA deste mês. O trabalho segue sem ela até o mês virar.'
        else 'A clínica chegou ao limite de %s do plano.' end,
        case when r <> 'pessoas' then teto::text when teto = 1 then '1 pessoa' else teto || ' pessoas' end)
      using errcode = 'check_violation', constraint = 'limite_' || r;
  end if;
  return null;
end $$;

-- As duas da 0074, com as pessoas a mais na mensalidade.
create or replace function receita_anota(p_clinica uuid, p_motivo text, p_em timestamptz default now(), p_deduzido boolean default false) returns void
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
  v_cheio := case when v_conta then coalesce(k.valor, preco) + k.a_mais_valor else 0 end;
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

create or replace function contrato_na_receita() returns trigger language plpgsql set search_path = public, pg_temp as $$
begin
  perform receita_anota(new.clinica_id, case
    when tg_op = 'INSERT' then 'Contrato novo'
    when new.situacao <> old.situacao then coalesce(new.aviso, case when new.situacao = 'ativa' then 'Ficou ativa' else 'Mudou a situação' end)
    when new.plano_id <> old.plano_id then 'Do plano ' || (select nome from planos where id = old.plano_id) || ' para o ' || (select nome from planos where id = new.plano_id)
    when new.a_mais <> old.a_mais then 'De ' || old.a_mais || ' para ' || new.a_mais || ' pessoas a mais'
    when new.desconto is null and old.desconto is not null then 'Desconto retirado'
    when (new.desconto, new.desconto_ate) is distinct from (old.desconto, old.desconto_ate) then new.desconto_motivo
    when new.valor is null and old.valor is not null then 'Voltou ao preço do plano'
    when new.valor is distinct from old.valor then 'Valor combinado' end,
    -- Cliente antigo que entra de uma vez já pagando: conta desde o dia do contrato, e fica dito que foi deduzido.
    case when tg_op = 'INSERT' then least(now(), new.desde::timestamp at time zone 'America/Sao_Paulo') else now() end,
    tg_op = 'INSERT' and new.desde < (now() at time zone 'America/Sao_Paulo')::date);
  return null;
end $$;

drop trigger na_receita on contratos;
create trigger na_receita after insert or update of plano_id, situacao, valor, desconto, desconto_ate, a_mais, a_mais_valor on contratos
  for each row execute function contrato_na_receita();
