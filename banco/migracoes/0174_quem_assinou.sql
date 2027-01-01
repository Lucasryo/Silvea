-- Quem assinou fica gravado no registro, com o nome e o conselho daquele dia: trocar o nome na equipe não muda papel antigo.

-- Nome, conselho e especialidade de quem encerrou. Nulo é registro de antes desta migração, que não se afirma de quem era.
alter table atendimentos add column if not exists assinou jsonb;
-- Sem reler a tabela com ela travada: nas linhas que já existem a coluna é nula.
do $$ begin
  if not exists (select from pg_constraint where conname = 'atendimentos_assinou' and conrelid = 'atendimentos'::regclass) then
    alter table atendimentos add constraint atendimentos_assinou
      check (assinou is null or (jsonb_typeof(assinou) = 'object' and situacao = 'encerrado')) not valid;
  end if;
end $$;

-- O nome de quem escreveu o adendo, no dia em que escreveu.
alter table adendos add column if not exists assinou text;

-- De quem o registro já foi: juntar fichas troca o paciente, e o resumo foi feito com o de antes.
create or replace function pacientes_do_registro(p_atendimento uuid) returns uuid[] language sql stable as $$
  select array(select a.paciente_id from atendimentos a where a.id = p_atendimento
    union select j.de from juncao_linhas l join juncoes j on j.clinica_id = l.clinica_id and j.id = l.juncao_id
      where l.clinica_id = clinica_atual() and l.tabela = 'atendimentos' and l.chave = p_atendimento::text)
$$;
