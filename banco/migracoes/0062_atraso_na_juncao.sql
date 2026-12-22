-- Juntar duas fichas troca o dono dos horários. Nenhuma trava de linha pode agir no meio disso.
drop trigger atraso_cai on compromissos;
create trigger atraso_cai before update of inicio on compromissos
  for each row when (old.inicio is distinct from new.inicio and new.atraso_min is not null and not juntando())
  execute function atraso_cai();
