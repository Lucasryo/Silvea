-- Duas rotinas ligadas para o mesmo assunto e a mesma gente mandam tudo em dobro. A tela já confere, mas dois aparelhos
-- conferem ao mesmo tempo, e desfazer o desligar não passa por ela. Só olha quem está ligando agora: o que já estiver
-- em dobro continua como está, até alguém desligar uma.
create function rotina_sem_par() returns trigger language plpgsql as $$
begin
  perform pg_advisory_xact_lock(hashtextextended('rotina/' || new.quando || '/' || new.clinica_id, 0));
  if exists (select 1 from regras r where r.clinica_id = new.clinica_id and r.id <> new.id and r.quando = new.quando
      and r.passos is not null and r.ligada
      and (r.profissional_id is null or new.profissional_id is null or r.profissional_id = new.profissional_id)) then
    raise exception 'rotina em dobro' using errcode = 'unique_violation', constraint = 'rotina_sem_par';
  end if;
  return new;
end $$;
create trigger rotina_nova_sem_par before insert on regras for each row
  when (new.passos is not null and new.ligada) execute function rotina_sem_par();
create trigger rotina_ligada_sem_par before update on regras for each row
  when (new.passos is not null and new.ligada
    and (not old.ligada or new.profissional_id is distinct from old.profissional_id)) execute function rotina_sem_par();
