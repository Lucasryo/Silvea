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

create function plano_de_antes() returns trigger language plpgsql set search_path = public, pg_temp as $$
declare modo text := coalesce(current_setting('app.quem_ja_esta', true), ''); k contratos; v_lim jsonb; v_leva text[]; v_valor bigint; v_de boolean; assina boolean;
begin
  for k in select * from contratos where plano_id = new.id and situacao <> 'encerrada' order by clinica_id for update loop
    select coalesce(jsonb_object_agg(r, tinha), '{}') into v_lim
      from unnest(limites_que_existem()) r,
        lateral (select k.limites_de_antes ? r as guardado, new.limites -> r is distinct from old.limites -> r as mudou, (new.limites ->> r)::int as agora) x,
        lateral (select case when x.guardado then k.limites_de_antes -> r else coalesce(old.limites -> r, 'null') end as tinha) y
      where x.agora is not null and coalesce((y.tinha #>> '{}')::int > x.agora, true)
        and case when x.mudou then modo = 'fica' or (x.guardado and modo <> 'muda') else x.guardado end;
    select coalesce(array_agg(m order by m), '{}') into v_leva from unnest(new.fora) m
      where case when m = any (old.fora) then m = any (k.leva_de_antes) else modo = 'fica' end;
    v_valor := k.valor; v_de := k.valor_de_antes;
    if new.preco <> old.preco then
      -- Quem assina paga o que assinou, mude o plano para o que mudar: o fornecedor cobra sempre o valor da assinatura.
      assina := exists (select from assinaturas a where a.clinica_id = k.clinica_id and a.fora is not null and a.situacao in ('marcada', 'ativa', 'atrasada'));
      if v_valor is null and old.preco > 0 and (assina or (modo = 'fica' and new.preco > old.preco and k.situacao in ('ativa', 'atencao', 'suspensa') and k.teste_ate is null and not k.a_pagar)) then
        v_valor := old.preco; v_de := true;
      elsif v_de and (v_valor = new.preco or not assina and (v_valor > new.preco or modo = 'muda')) then
        v_valor := null; v_de := false;
      end if;
    end if;
    if (v_lim, v_leva, v_valor, v_de) is distinct from (k.limites_de_antes, k.leva_de_antes, k.valor, k.valor_de_antes) then
      update contratos set limites_de_antes = v_lim, leva_de_antes = v_leva, valor = v_valor, valor_de_antes = v_de, versao = versao + 1 where clinica_id = k.clinica_id;
    end if;
  end loop;
  return null;
end $$;
-- Vem antes de `na_receita`, pelo nome: quem guardou o preço não muda na receita.
create trigger de_antes after update of preco, usuarios_ate, limites, fora on planos for each row
  when ((new.preco, new.limites, new.fora) is distinct from (old.preco, old.limites, old.fora)) execute function plano_de_antes();

-- Trocou de plano, vale o plano novo inteiro. Mexeu no valor à mão, ele passa a ser combinado.
create function contrato_larga_o_de_antes() returns trigger language plpgsql as $$
begin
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
    select limite_do_contrato(c, p, 'pessoas') + m.a_mais into depois from assinatura_mudancas m join planos p on p.id = m.plano_id join contratos c on c.clinica_id = m.clinica_id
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
