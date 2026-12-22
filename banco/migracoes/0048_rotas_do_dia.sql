-- O papel da plataforma nasceu depois de alguns bancos. Quem veio de antes ficava sem o painel até alguém rodar um
-- comando à mão. Em banco novo `entrega/papeis.sh` já liga os dois, e fora da entrega `silvea_servidor` não existe.
do $$ begin
  if exists (select from pg_roles where rolname = 'silvea_servidor')
     and not pg_has_role('silvea_servidor', 'silvea_plataforma', 'member') then
    grant silvea_plataforma to silvea_servidor;
  end if;
exception when insufficient_privilege then
  -- A clínica não espera por isto: ela funciona sem o painel.
  raise warning 'Falta ligar o painel. Com o dono do banco, rode: grant silvea_plataforma to silvea_servidor;';
end $$;

-- Rotas de todo dia, medidas com 200 mil linhas de história numa clínica só. O histórico da clínica levava 24 ms
-- montando nome a nome: função que devolve um valor roda inteira, à parte, para cada linha. A que devolve tabela
-- entra na consulta de quem chama, e cada linha só busca na tabela dela.
create function alvo_do_historico(p_alvo text, p_id uuid) returns table (nome text, paciente_id uuid) language sql stable as $$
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
    when 'caixa' then (select paciente_id from lancamentos where clinica_id = clinica_atual() and id = p_id)
  end
$$;
-- O servidor de antes ainda chama estas duas enquanto o novo sobe.
create or replace function nome_do_alvo(p_alvo text, p_id uuid) returns text language sql stable as $$
  select x.nome from alvo_do_historico(p_alvo, p_id) x
$$;
create or replace function paciente_do_alvo(p_alvo text, p_id uuid) returns uuid language sql stable as $$
  select x.paciente_id from alvo_do_historico(p_alvo, p_id) x
$$;

-- Relatório do mês lia a produção e o histórico da vida inteira da clínica.
create index producao_do_dia on producao (clinica_id, dia);
create index producao_recebida on producao (clinica_id, recebido_em) where recebido_em is not null;
create index auditoria_por_hora on auditoria (clinica_id, quando);
