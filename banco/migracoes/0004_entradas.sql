-- Tentativas de entrar. A chave é o resumo do e-mail digitado, exista ou não: quem testa e-mails recebe a
-- mesma resposta nos dois casos, e e-mail de quem não é da clínica não fica guardado.
create table entradas (
  clinica_id uuid not null references clinicas,
  chave bytea not null check (octet_length(chave) = 32),
  erros smallint not null default 1,
  presa_ate timestamptz,
  em timestamptz not null default now(),
  primary key (clinica_id, chave)
);
create index entradas_velhas on entradas (clinica_id, em);
select proteger('entradas');

-- Antes a conta ficava na pessoa, e só quem tinha cadastro era preso. Nenhum servidor chegou a usar.
alter table usuarios drop column senha_erros, drop column senha_presa_ate;

-- Histórico de uma pessoa, do mais novo para o mais antigo.
create index auditoria_da_pessoa on auditoria (clinica_id, usuario_id, id) where usuario_id is not null;
