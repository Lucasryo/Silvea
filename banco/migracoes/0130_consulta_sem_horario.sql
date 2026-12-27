-- Consulta aberta sem horário marcado vira um encaixe quando se encerra. Sem ele, o dinheiro e o resumo do dia, que
-- partem da agenda, não sabiam que a pessoa tinha sido atendida.

alter table compromissos
  -- Nasceu do encerramento, e não de alguém que marcou. Se a consulta foi escrita no paciente errado, este horário sai
  -- junto, e não conta como cancelamento de ninguém.
  add pelo_atendimento boolean not null default false;

-- Bloqueio e limite de encaixes servem para quem ainda vai marcar. Aqui a pessoa já foi atendida: só se registra. Se
-- depois alguém muda a hora ou quem atende, volta a valer a regra de todos.
create function so_registra(novo compromissos, era compromissos) returns boolean language sql immutable as $$
  select novo.pelo_atendimento and (era.id is null
    or (novo.inicio, novo.fim, novo.profissional_id, novo.sala_id) is not distinct from (era.inicio, era.fim, era.profissional_id, era.sala_id))
$$;

create or replace function barra_bloqueado() returns trigger language plpgsql as $$
begin
  if so_registra(new, case when tg_op = 'UPDATE' then old end) then return new; end if;
  perform fila_da_agenda(new.clinica_id);
  if exists (select 1 from bloqueios b
             where b.clinica_id = new.clinica_id and b.fim > new.inicio and b.inicio < new.fim
               and (b.profissional_id = new.profissional_id or b.sala_id = new.sala_id
                    or (b.profissional_id is null and b.sala_id is null))) then
    raise exception 'horário bloqueado' using errcode = 'exclusion_violation', constraint = 'bloqueado';
  end if;
  return new;
end $$;

create or replace function confere_encaixes() returns trigger language plpgsql as $$
declare teto smallint; f text; d timestamp;
begin
  if desfazendo() or coalesce(current_setting('app.acima_do_teto', true), '') = 'sim' then return new; end if;
  if so_registra(new, case when tg_op = 'UPDATE' then old end) then return new; end if;
  select p.encaixes_dia into teto from profissionais p where p.clinica_id = new.clinica_id and p.id = new.profissional_id;
  if teto is null then return new; end if;
  -- Duas recepções no mesmo segundo: uma espera a outra, e a conta não passa do teto.
  perform fila_da_agenda(new.clinica_id);
  select c.fuso into f from clinicas c where c.id = new.clinica_id;
  d := date_trunc('day', new.inicio at time zone f);
  if (select count(*) from compromissos c
      where c.clinica_id = new.clinica_id and c.profissional_id = new.profissional_id and c.encaixe and c.id <> new.id
        and c.situacao not in ('cancelado','faltou')
        and c.inicio >= d at time zone f and c.inicio < (d + interval '1 day') at time zone f) >= teto then
    raise exception 'teto de encaixes' using errcode = 'exclusion_violation', constraint = 'teto_de_encaixe';
  end if;
  return new;
end $$;
