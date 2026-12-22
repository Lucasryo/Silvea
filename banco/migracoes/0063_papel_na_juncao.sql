-- Juntar duas fichas troca o dono dos lançamentos, com recibo ou não. A trava do papel não age no meio disso.
drop trigger dinheiro_com_papel on lancamentos;
create trigger dinheiro_com_papel before update of situacao, valor, forma on lancamentos for each row
  when (old.situacao = 'confirmado' and (new.situacao, new.valor, new.forma) is distinct from (old.situacao, old.valor, old.forma)
        and not juntando())
  execute function dinheiro_com_papel();
