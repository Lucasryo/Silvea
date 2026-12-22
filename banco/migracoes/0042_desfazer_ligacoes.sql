-- Liga ao desfazer o que nasceu nas migrações 0031 a 0038, e abre o assunto `agendar` nos links do paciente.

alter table links drop constraint links_assunto_check, add constraint links_assunto_check
  check (assunto in ('documento','receita','orcamento','preconsulta','chegada','agendar','opiniao'));

-- A nota e o que o paciente escreveu são dele. O que a equipe fez com elas é que volta.
select captura('opinioes', p_muda => '{tratada_em,tratada_por,tratamento}', p_quando => 'update', p_evento => 'opiniao');

-- A ocorrência do dia já nasce para ser marcada, nunca apagada.
select captura('rdo_anotacoes', p_quando => 'insert,update',
  p_anula => $$update rdo_anotacoes set tirada_em = now() where clinica_id = ($1 ->> 'clinica_id')::uuid and id = ($1 ->> 'id')::uuid$$);


-- Fichas da 0035. O cadastro que nasce e o que se desfaz levam a ficha junto.
select captura('pacientes_ficha', '{paciente_id}', p_evento => 'paciente:paciente_id');
select captura('profissionais_ficha', '{profissional_id}');
select captura('clinica_ficha', '{clinica_id}');

-- A série segue a pessoa quando dois cadastros se juntam. O diário fica com quem era o dono no dia, e a história de
-- quem ficou procura também pelos que se juntaram a ela.
create or replace function tabelas_do_paciente() returns table (tabela text, chave text, regra text) language sql immutable as $$
  values ('alergias','id','muda'), ('anexos','id','muda'), ('arcada_versoes','versao','segue'), ('arcadas','paciente_id','uma_so'),
    ('atendimentos','id','muda'), ('autorizacoes','id','muda'), ('avisos_paciente','id','muda'), ('compromissos','id','muda'),
    ('consentimentos','id','muda'), ('documentos','id','muda'), ('espera','id','muda'), ('exames','id','muda'),
    ('infusoes','id','muda'), ('lancamentos','id','muda'), ('links','token_hash','muda'), ('mensagens','id','muda'),
    ('opinioes','id','muda'), ('orcamentos','id','muda'), ('paciente_palavras','palavra','propria'),
    ('pacientes_ficha','paciente_id','propria'), ('passo_linhas','chave','propria'), ('passos','id','propria'),
    ('producao','id','muda'), ('recados','id','muda'), ('receitas','id','muda'), ('series','id','muda'), ('tarefas','id','muda')
$$;
select tabela_de_paciente('series');
create index series_do_paciente on series (clinica_id, paciente_id);

-- A chamada da sala de espera sai da televisão, e a linha fica. Horário marcado por engano leva as chamadas dele.
alter table chamadas drop constraint chamadas_clinica_id_compromisso_id_fkey,
  add foreign key (clinica_id, compromisso_id) references compromissos on delete cascade;
select captura('chamadas', p_quando => 'insert,update', p_evento => 'chamada:compromisso_id',
  p_anula => $$update chamadas set tirada_em = now() where clinica_id = ($1 ->> 'clinica_id')::uuid and id = ($1 ->> 'id')::uuid$$);
