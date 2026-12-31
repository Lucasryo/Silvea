-- O painel muda um plano que já tem gente dentro. Quem assinou contava com o de antes: o limite que diminuiu, o recurso que
-- saiu e o preço que subiu ficam com quem já estava, até a clínica trocar de plano ou alguém da Silvea passar para o de agora.
-- O que melhora vale para todos. Quem decide é a mudança, em `app.quem_ja_esta`: `fica`, `muda`, ou vazio, que não guarda nada.
alter table contratos
  -- Como em `planos.limites`: só o que era maior do que o plano de hoje, e o nulo é sem limite.
  add column limites_de_antes jsonb not null default '{}' check (jsonb_typeof(limites_de_antes) = 'object'),
  -- Os recursos que o plano levava e não leva mais.
  add column leva_de_antes text[] not null default '{}',
  -- `valor` é o preço que o plano tinha, e não um combinado de alguém com a clínica.
  add column valor_de_antes boolean not null default false;

-- O teto que o plano dá a esta clínica, sem o que foi combinado à parte e sem as pessoas a mais.
create function limite_do_contrato(k contratos, p planos, p_recurso text) returns int language sql immutable as $$
  select case when k.plano_id = p.id and k.limites_de_antes ? p_recurso then (k.limites_de_antes ->> p_recurso)::int else (p.limites ->> p_recurso)::int end
$$;
-- O que o plano não leva para esta clínica.
create function fora_do_contrato(k contratos, p planos) returns text[] language sql immutable as $$
  select case when k.plano_id = p.id and k.leva_de_antes <> '{}' then array(select m from unnest(p.fora) m where m <> all (k.leva_de_antes)) else p.fora end
$$;

-- O plano como a clínica o leu ao pedir a troca ou ao abrir o pagamento: `{limites, fora}`. O plano pode piorar antes de
-- valer, e o que ela aceitou fica com ela.
alter table assinatura_mudancas add column do_plano jsonb;
alter table assinatura_tentativas add column do_plano jsonb;
create function guarda_o_aceito() returns trigger language plpgsql set search_path = public, pg_temp as $$
begin
  new.do_plano := (select jsonb_build_object('limites', p.limites, 'fora', p.fora) from planos p where p.id = new.plano_id);
  return new;
end $$;
create trigger o_aceito before insert on assinatura_mudancas for each row execute function guarda_o_aceito();
create trigger o_aceito before insert on assinatura_tentativas for each row execute function guarda_o_aceito();
-- O que já estava pedido antes desta migração: vale o plano de agora, que é o que a clínica leu.
alter table assinatura_mudancas no force row level security;
alter table assinatura_tentativas no force row level security;
update assinatura_mudancas m set do_plano = jsonb_build_object('limites', p.limites, 'fora', p.fora)
  from planos p where p.id = m.plano_id and m.situacao in ('aberta', 'marcada');
update assinatura_tentativas t set do_plano = jsonb_build_object('limites', p.limites, 'fora', p.fora)
  from planos p where p.id = t.plano_id and t.situacao in ('aberta', 'paga');
alter table assinatura_mudancas force row level security;
alter table assinatura_tentativas force row level security;

-- O que sobra do aceito, na mesma forma do contrato: só o que era melhor do que o plano de agora.
create function ficou_do_aceito(p_aceito jsonb, p planos, out limites jsonb, out leva text[]) language sql stable as $$
  select
    (select coalesce(jsonb_object_agg(r, p_aceito -> 'limites' -> r), '{}') from unnest(limites_que_existem()) r
      where p_aceito is not null and (p.limites ->> r) is not null
        and coalesce((p_aceito -> 'limites' ->> r)::int > (p.limites ->> r)::int, true)),
    array(select m from unnest(p.fora) m where p_aceito is not null and not (p_aceito -> 'fora') ? m order by m)
$$;
-- O teto do plano para onde a clínica vai. No mesmo plano, comprando pessoas, é o do contrato.
create function limite_da_troca(m assinatura_mudancas, k contratos, p planos, p_recurso text) returns int language sql stable as $$
  select case when k.plano_id = p.id then limite_do_contrato(k, p, p_recurso)
    else (coalesce((ficou_do_aceito(m.do_plano, p)).limites -> p_recurso, p.limites -> p_recurso) #>> '{}')::int end
$$;

-- O que a clínica assinou pagar por mês só pelo plano, sem o desconto, que tem volta marcada, e sem as pessoas a mais. Com
-- uma descida marcada, é o que ela paga até lá. Nulo é que não assina, ou que assina outro plano.
create function preco_assinado(p_clinica uuid) returns bigint language sql stable set search_path = public, pg_temp as $$
  select nullif(greatest(coalesce(case when m.id is not null then coalesce(m.de_volta_para, m.de_valor) end, a.volta_para, a.valor) - k.a_mais_valor, 0), 0)
  from contratos k join assinaturas a on a.clinica_id = k.clinica_id and a.plano_id = k.plano_id
    left join assinatura_mudancas m on m.clinica_id = k.clinica_id and m.situacao = 'marcada'
  where k.clinica_id = p_clinica and a.fora is not null and a.situacao in ('marcada', 'ativa', 'atrasada')
$$;

create function plano_de_antes() returns trigger language plpgsql set search_path = public, pg_temp as $$
declare modo text; k contratos; v_lim jsonb; v_leva text[]; v_valor bigint; v_de boolean; assinado bigint;
begin
  -- Todos antes de mexer no primeiro: a receita é um por vez, e quem a espera não pode estar com o próximo na mão.
  perform 1 from contratos where plano_id = new.id order by clinica_id for update;
  for k in select * from contratos where plano_id = new.id order by clinica_id loop
    -- Quem encerrou não ganha nada para guardar. O que já guardava segue a conta, para não voltar preso a algo pior.
    modo := case when k.situacao = 'encerrada' then '' else coalesce(current_setting('app.quem_ja_esta', true), '') end;
    select coalesce(jsonb_object_agg(r, tinha), '{}') into v_lim
      from unnest(limites_que_existem()) r,
        lateral (select k.limites_de_antes ? r as guardado, new.limites -> r is distinct from old.limites -> r as mudou, (new.limites ->> r)::int as agora) x,
        lateral (select case when x.guardado then k.limites_de_antes -> r else coalesce(old.limites -> r, 'null') end as tinha) y
      where x.agora is not null and coalesce((y.tinha #>> '{}')::int > x.agora, true)
        and case when x.mudou then modo = 'fica' or (x.guardado and modo <> 'muda') else x.guardado end;
    select coalesce(array_agg(m order by m), '{}') into v_leva from unnest(new.fora) m
      where case when m = any (old.fora) then m = any (k.leva_de_antes) else modo = 'fica' end;
    v_valor := k.valor; v_de := k.valor_de_antes;
    if new.preco <> old.preco and (v_valor is null or v_de) then
      assinado := preco_assinado(k.clinica_id);
      if assinado is not null then
        -- Quem assina paga o que assinou, mude o plano para o que mudar: o fornecedor cobra sempre o valor da assinatura.
        v_valor := nullif(assinado, new.preco); v_de := v_valor is not null;
      elsif v_valor is null then
        if old.preco > 0 and modo = 'fica' and new.preco > old.preco and k.situacao in ('ativa', 'atencao', 'suspensa') and k.teste_ate is null and not k.a_pagar then
          v_valor := old.preco; v_de := true;
        end if;
      elsif v_valor >= new.preco or modo = 'muda' then
        v_valor := null; v_de := false;
      end if;
    end if;
    if (v_lim, v_leva, v_valor, v_de) is distinct from (k.limites_de_antes, k.leva_de_antes, k.valor, k.valor_de_antes) then
      -- `larga_o_de_antes` toma por combinado à mão o valor que muda com a marca parada: aqui a marca é esta mesma.
      perform set_config('app.o_de_antes', 'sim', true);
      update contratos set limites_de_antes = v_lim, leva_de_antes = v_leva, valor = v_valor, valor_de_antes = v_de, versao = versao + 1 where clinica_id = k.clinica_id;
      perform set_config('app.o_de_antes', '', true);
    end if;
  end loop;
  return null;
end $$;
-- Vem antes de `na_receita`, pelo nome: quem guardou o preço não muda na receita.
create trigger de_antes after update of preco, usuarios_ate, limites, fora on planos for each row
  when ((new.preco, new.limites, new.fora) is distinct from (old.preco, old.limites, old.fora)) execute function plano_de_antes();

-- Trocou de plano, vale o plano novo inteiro. Mexeu no valor à mão, ele passa a ser combinado. Quem já traz a conta pronta,
-- o plano que mudou e a assinatura que começa ou troca, diz em `app.o_de_antes`.
create function contrato_larga_o_de_antes() returns trigger language plpgsql as $$
begin
  if coalesce(current_setting('app.o_de_antes', true), '') = 'sim' then return new; end if;
  if new.plano_id <> old.plano_id then
    new.limites_de_antes := '{}'; new.leva_de_antes := '{}';
    if old.valor_de_antes and new.valor is not distinct from old.valor then new.valor := null; end if;
    new.valor_de_antes := false;
  elsif new.valor is distinct from old.valor and new.valor_de_antes = old.valor_de_antes then
    new.valor_de_antes := false;
  end if;
  return new;
end $$;
create trigger larga_o_de_antes before update of plano_id, valor on contratos for each row execute function contrato_larga_o_de_antes();

-- As duas da 0148, com o que ficou de antes.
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
  select limite_do_contrato(c, p, p_recurso) + mais into hoje from contratos c join planos p on p.id = c.plano_id where c.clinica_id = p_clinica;
  if p_recurso = 'pessoas' then
    select limite_da_troca(m, c, p, 'pessoas') + m.a_mais into depois from assinatura_mudancas m join planos p on p.id = m.plano_id join contratos c on c.clinica_id = m.clinica_id
      where m.clinica_id = p_clinica and m.situacao in ('aberta', 'marcada');
  end if;
  return least(hoje, depois);
end $$;

create or replace function limites_das_clinicas(p_clinica uuid default null)
returns table (clinica_id uuid, recurso text, usado bigint, teto int, do_plano int)
language plpgsql security definer set search_path = public, pg_temp as $$
declare c record; antes text := current_setting('app.clinica', true);
begin
  for c in select k.id from clinicas k where p_clinica is null or k.id = p_clinica loop
    perform set_config('app.clinica', c.id::text, true);
    return query select c.id, r, usado_do_limite(c.id, r), teto_do_limite(c.id, r),
        (select limite_do_contrato(t, p, r) + case when r = 'pessoas' then t.a_mais else 0 end from contratos t join planos p on p.id = t.plano_id where t.clinica_id = c.id)
      from unnest(limites_que_existem()) with ordinality u(r, o) order by o;
  end loop;
  perform set_config('app.clinica', coalesce(antes, ''), true);
end $$;

-- O que as clínicas deste plano guardam agora, e se tudo isso continua guardado: mudança que apagou não se desfaz.
create function guardados_do_plano(p_plano text) returns jsonb language sql stable set search_path = public, pg_temp as $$
  select coalesce(jsonb_object_agg(k.clinica_id, jsonb_build_object('limites', k.limites_de_antes, 'leva', k.leva_de_antes,
    'valor', case when k.valor_de_antes then k.valor end)), '{}') from contratos k
  where k.plano_id = p_plano and (k.limites_de_antes <> '{}' or k.leva_de_antes <> '{}' or k.valor_de_antes)
$$;
create function continua_guardado(p_antes jsonb) returns boolean language sql stable set search_path = public, pg_temp as $$
  select not exists (select from jsonb_each(p_antes) g(id, tinha) join contratos k on k.clinica_id = g.id::uuid
    where not k.limites_de_antes @> (g.tinha -> 'limites') or not to_jsonb(k.leva_de_antes) @> (g.tinha -> 'leva')
      or (g.tinha ->> 'valor' is not null and (not k.valor_de_antes or k.valor is distinct from (g.tinha ->> 'valor')::bigint)))
$$;

-- A da 0148, sem chamar de combinado o preço que ficou de antes.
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
    when new.valor is distinct from old.valor then case when new.valor_de_antes then 'Ficou com o preço que já tinha' else 'Valor combinado' end end,
    -- Cliente antigo que entra de uma vez já pagando: conta desde o dia do contrato, e fica dito que foi deduzido.
    case when tg_op = 'INSERT' then least(now(), new.desde::timestamp at time zone 'America/Sao_Paulo') else now() end,
    tg_op = 'INSERT' and new.desde < (now() at time zone 'America/Sao_Paulo')::date);
  return null;
end $$;
