-- A clínica nova nasce com os atendimentos da profissão escolhida na venda. A lista mora em nucleo/src/areas.rs.
-- Quem ainda chama sem ela, que é a versão no ar durante a troca, continua recebendo os três de sempre.
drop function prepara_clinica(uuid, uuid, text, text, text);
create function prepara_clinica(p_clinica uuid, p_id uuid, p_nome text, p_email text, p_senha_hash text,
  p_tipos jsonb default '[{"nome":"Consulta","duracao_min":45},{"nome":"Retorno","duracao_min":30},{"nome":"Procedimento","duracao_min":30}]') returns boolean
language plpgsql security definer set search_path = public, pg_temp as $$
begin
  perform set_config('app.clinica', p_clinica::text, true);
  if exists (select 1 from usuarios where clinica_id = p_clinica) then
    if exists (select 1 from auditoria where clinica_id = p_clinica)
       or (select count(*) from usuarios where clinica_id = p_clinica) > 1 then
      return false;
    end if;
    update usuarios set senha_hash = p_senha_hash where clinica_id = p_clinica and email = lower(p_email);
    return found;
  end if;
  insert into usuarios (clinica_id, id, nome, email, cargo, senha_hash)
  values (p_clinica, p_id, p_nome, lower(p_email), 'Gerencia', p_senha_hash);
  insert into salas (clinica_id, id, nome, ordem) values (p_clinica, gen_random_uuid(), 'Consultório 1', 1);
  insert into tipos_atendimento (clinica_id, id, nome, duracao_min, cor, retorno_dias, por_video, ordem)
  select p_clinica, gen_random_uuid(), t.nome, t.duracao_min, t.cor, t.retorno_dias, coalesce(t.por_video, false), t.ordem
  from rows from (jsonb_to_recordset(p_tipos) as (nome text, duracao_min smallint, cor text, retorno_dias smallint, por_video boolean))
    with ordinality t(nome, duracao_min, cor, retorno_dias, por_video, ordem);
  insert into horarios_clinica (clinica_id, dia, de_min, ate_min) select p_clinica, d, 480, 1080 from generate_series(1, 5) d;
  insert into canais (clinica_id, id, nome) values (p_clinica, p_id, 'Equipe');
  insert into canal_pessoas (clinica_id, canal_id, usuario_id) values (p_clinica, p_id, p_id);
  -- A primeira senha saiu da plataforma. Ninguém da clínica a deu, então quem consta é a própria pessoa.
  insert into senhas_provisorias (clinica_id, usuario_id, dada_por) values (p_clinica, p_id, p_id);
  return true;
end $$;
revoke execute on function prepara_clinica(uuid, uuid, text, text, text, jsonb) from public;
grant execute on function prepara_clinica(uuid, uuid, text, text, text, jsonb) to silvea_plataforma;
