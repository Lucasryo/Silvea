-- Quem estreia com a senha que outra pessoa escolheu também troca no primeiro acesso, e não só quem a esqueceu.
create or replace function prepara_clinica(p_clinica uuid, p_id uuid, p_nome text, p_email text, p_senha_hash text) returns boolean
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
  insert into tipos_atendimento (clinica_id, id, nome, duracao_min, ordem)
  select p_clinica, gen_random_uuid(), t.nome, t.dura, t.ordem
  from (values ('Consulta', 45, 1), ('Retorno', 30, 2), ('Procedimento', 30, 3)) t(nome, dura, ordem);
  insert into horarios_clinica (clinica_id, dia, de_min, ate_min) select p_clinica, d, 480, 1080 from generate_series(1, 5) d;
  insert into canais (clinica_id, id, nome) values (p_clinica, p_id, 'Equipe');
  insert into canal_pessoas (clinica_id, canal_id, usuario_id) values (p_clinica, p_id, p_id);
  -- A primeira senha saiu da plataforma. Ninguém da clínica a deu, então quem consta é a própria pessoa.
  insert into senhas_provisorias (clinica_id, usuario_id, dada_por) values (p_clinica, p_id, p_id);
  return true;
end $$;
