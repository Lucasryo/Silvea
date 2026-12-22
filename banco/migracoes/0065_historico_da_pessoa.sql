-- O Histórico diz de quem é o recibo, a nota, o exame e o arquivo, e acha tudo o que mexeu com uma pessoa.
create or replace function alvo_do_historico(p_alvo text, p_id uuid) returns table (nome text, paciente_id uuid) language sql stable as $$
  select case p_alvo
    when 'usuario' then (select nome from usuarios where clinica_id = clinica_atual() and id = p_id)
    when 'profissional' then (select nome from profissionais where clinica_id = clinica_atual() and id = p_id)
    when 'clinica' then (select nome from clinicas where id = clinica_atual() and id = p_id)
    when 'sala' then (select nome from salas where clinica_id = clinica_atual() and id = p_id)
    when 'equipamento' then (select nome from equipamentos where clinica_id = clinica_atual() and id = p_id)
    when 'procedimento' then (select nome from procedimentos where clinica_id = clinica_atual() and id = p_id)
    when 'convenio' then (select nome from convenios where clinica_id = clinica_atual() and id = p_id)
    when 'tipo' then (select nome from tipos_atendimento where clinica_id = clinica_atual() and id = p_id)
    when 'canal' then (select nome from canais where clinica_id = clinica_atual() and id = p_id)
    when 'estoque' then (select nome from estoque_itens where clinica_id = clinica_atual() and id = p_id)
    when 'recibo' then (select ano || '/' || lpad(numero::text, 5, '0') from recibos where clinica_id = clinica_atual() and id = p_id)
    when 'nota' then (select tomador ->> 'nome' from notas where clinica_id = clinica_atual() and id = p_id)
    when 'contato' then (select nome from contatos where clinica_id = clinica_atual() and id = p_id)
    when 'campanha' then (select nome from campanhas where clinica_id = clinica_atual() and id = p_id)
    when 'importacao' then (select arquivo from importacoes where clinica_id = clinica_atual() and id = p_id)
  end,
  case p_alvo
    when 'paciente' then p_id
    when 'compromisso' then (select paciente_id from compromissos where clinica_id = clinica_atual() and id = p_id)
    when 'atendimento' then (select paciente_id from atendimentos where clinica_id = clinica_atual() and id = p_id)
    when 'receita' then (select paciente_id from receitas where clinica_id = clinica_atual() and id = p_id)
    when 'documento' then (select paciente_id from documentos where clinica_id = clinica_atual() and id = p_id)
    when 'orcamento' then (select paciente_id from orcamentos where clinica_id = clinica_atual() and id = p_id)
    when 'infusao' then (select paciente_id from infusoes where clinica_id = clinica_atual() and id = p_id)
    when 'mensagem' then (select paciente_id from mensagens where clinica_id = clinica_atual() and id = p_id)
    when 'espera' then (select paciente_id from espera where clinica_id = clinica_atual() and id = p_id)
    when 'serie' then (select paciente_id from series where clinica_id = clinica_atual() and id = p_id)
    when 'autorizacao' then (select paciente_id from autorizacoes where clinica_id = clinica_atual() and id = p_id)
    when 'opiniao' then (select paciente_id from opinioes where clinica_id = clinica_atual() and id = p_id)
    when 'aviso' then (select paciente_id from avisos_paciente where clinica_id = clinica_atual() and id = p_id)
    when 'tarefa' then (select paciente_id from tarefas where clinica_id = clinica_atual() and id = p_id)
    when 'recibo' then (select paciente_id from recibos where clinica_id = clinica_atual() and id = p_id)
    when 'nota' then (select paciente_id from notas where clinica_id = clinica_atual() and id = p_id)
    when 'exame' then (select paciente_id from exames where clinica_id = clinica_atual() and id = p_id)
    when 'anexo' then (select paciente_id from anexos where clinica_id = clinica_atual() and id = p_id)
    when 'caixa' then (select paciente_id from lancamentos where clinica_id = clinica_atual() and id = p_id)
  end
$$;
-- Tudo o que é desta pessoa, para o filtro do Histórico. Cada linha usa o índice por paciente da tabela.
create function coisas_da_pessoa(p_paciente uuid) returns setof uuid language sql stable as $$
  select p_paciente
  union all select id from compromissos where clinica_id = clinica_atual() and paciente_id = p_paciente
  union all select id from atendimentos where clinica_id = clinica_atual() and paciente_id = p_paciente
  union all select id from receitas where clinica_id = clinica_atual() and paciente_id = p_paciente
  union all select id from documentos where clinica_id = clinica_atual() and paciente_id = p_paciente
  union all select id from orcamentos where clinica_id = clinica_atual() and paciente_id = p_paciente
  union all select id from infusoes where clinica_id = clinica_atual() and paciente_id = p_paciente
  union all select id from mensagens where clinica_id = clinica_atual() and paciente_id = p_paciente
  union all select id from espera where clinica_id = clinica_atual() and paciente_id = p_paciente
  union all select id from series where clinica_id = clinica_atual() and paciente_id = p_paciente
  union all select id from autorizacoes where clinica_id = clinica_atual() and paciente_id = p_paciente
  union all select id from opinioes where clinica_id = clinica_atual() and paciente_id = p_paciente
  union all select id from avisos_paciente where clinica_id = clinica_atual() and paciente_id = p_paciente
  union all select id from tarefas where clinica_id = clinica_atual() and paciente_id = p_paciente
  union all select id from lancamentos where clinica_id = clinica_atual() and paciente_id = p_paciente
  union all select id from recibos where clinica_id = clinica_atual() and paciente_id = p_paciente
  union all select id from notas where clinica_id = clinica_atual() and paciente_id = p_paciente
  union all select id from exames where clinica_id = clinica_atual() and paciente_id = p_paciente
  union all select id from anexos where clinica_id = clinica_atual() and paciente_id = p_paciente
$$;
