-- Quem trabalha sozinho não vê Equipe, Salas nem Repasses. Quando a clínica ganha a segunda pessoa com acesso, ela já
-- não é de uma pessoa só: o menu da equipe aparece sem ninguém da Silvea precisar mexer no painel.
create function deixa_de_ser_sozinho() returns trigger language plpgsql
security definer set search_path = public, pg_temp as $$
begin
  update clinica_areas a set jeito = 'equipe', versao = a.versao + 1
  where a.clinica_id = new.clinica_id and a.jeito = 'sozinho'
    and exists (select from usuarios u where u.clinica_id = new.clinica_id and u.id <> new.id and u.ativo);
  return null;
end $$;
revoke execute on function deixa_de_ser_sozinho() from public;
create trigger deixa_de_ser_sozinho after insert or update of ativo on usuarios for each row
  when (new.ativo) execute function deixa_de_ser_sozinho();
