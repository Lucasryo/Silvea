-- Três buracos que só apareceram com o pacote, o convênio e o extrato rodando juntos.
--
-- 1. O atendimento marcado como do paciente errado já recolhia a conta que nasceu dele, mas deixava gasta a sessão do
--    pacote de quem não foi atendido. Agora ela volta para o saldo, no mesmo passo, e desfazer a marca gasta de novo.
create or replace function engano_recolhe_producao() returns trigger language plpgsql as $$
declare x record;
begin
  perform recolhe_da_visita(new.clinica_id, new.compromisso_id, 'O atendimento foi marcado como engano');
  for x in update pacote_usos set vale = false, versao = versao + 1
      where clinica_id = new.clinica_id and compromisso_id = new.compromisso_id and vale returning pacote_id loop
    perform avisa('pacote_vendido', x.pacote_id, 1);
  end loop;
  return null;
end $$;

-- 2. Dois atendimentos que acabam juntos esperavam um pelo outro, mas o segundo contava as sessões com o que lia antes de
--    esperar, e o pacote passava do total. A trava vem num comando só dela: a conta seguinte já enxerga o que o outro gastou.
do $$ declare f text := pg_get_functiondef('pacote_da_baixa()'::regprocedure); de text := 'select p.id into qual from pacotes p'; begin
  if position(de in f) = 0 then raise exception 'pacote_da_baixa mudou'; end if;
  execute replace(f, de, 'perform 1 from pacotes t where t.clinica_id = new.clinica_id and t.paciente_id = new.paciente_id and t.parado_em is null and t.vale
    order by t.id for update;
  ' || de);
end $$;

-- 3. O dinheiro que nasceu do extrato e já cobre atendimentos não some por baixo deles: desfaz-se antes o recebimento.
update passo_tabelas set guarda = guarda || $$ and not exists (select 1 from extrato_fechadas f join producao p on p.clinica_id = f.clinica_id and p.lancamento_id = f.lancamento_id
    where f.clinica_id = t.clinica_id and f.fechamento_id = t.id and f.nasceu and p.situacao <> 'cancelado')$$ where tabela = 'extrato_fechamentos';
