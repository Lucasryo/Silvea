-- Certificados A1 que assinam papel e nota. A senha do arquivo nunca é guardada, e o CPF ou CNPJ entra com o meio
-- escondido. A chave privada só abre com a chave do servidor (nucleo::cofre) e, se for de pessoa, com o PIN dela.
create table certificados (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  -- pessoa: assina papel, em nome de quem é o dono. nota: da empresa, assina só nota fiscal.
  finalidade text not null check (finalidade in ('pessoa','nota')),
  usuario_id uuid,
  titular text not null check (length(titular) between 1 and 200),
  documento text not null check (length(documento) <= 20),
  emissor text not null check (length(emissor) <= 200),
  serie text not null check (length(serie) <= 80),
  vale_de timestamptz not null,
  vale_ate timestamptz not null,
  -- Certificados públicos, do titular até a raiz, em DER.
  cadeia bytea[] not null,
  sal bytea,
  embrulho bytea,
  cifrada bytea,
  -- Resumo do pin_hash que fechou a chave. Se o PIN mudou sem levar o certificado, os dois não batem mais.
  pin_resumo bytea check (octet_length(pin_resumo) = 32),
  posto_por uuid not null,
  posto_em timestamptz not null default now(),
  retirado_em timestamptz,
  versao int not null default 1,
  primary key (clinica_id, id),
  check ((finalidade = 'pessoa') = (usuario_id is not null)),
  -- Retirado perde a chave e fica como lembrança de quem assinou o que já saiu.
  check ((retirado_em is null) = (num_nonnulls(sal, embrulho, cifrada) = 3)),
  check (retirado_em is null or num_nonnulls(sal, embrulho, cifrada, pin_resumo) = 0),
  check (retirado_em is not null or (finalidade = 'pessoa') = (pin_resumo is not null)),
  foreign key (clinica_id, usuario_id) references usuarios
);
-- Um vivo por pessoa e um da empresa: pôr outro retira o anterior.
create unique index certificado_vivo on certificados (clinica_id, finalidade, usuario_id) nulls not distinct
  where retirado_em is null;
select proteger('certificados', 'select, insert, update');
