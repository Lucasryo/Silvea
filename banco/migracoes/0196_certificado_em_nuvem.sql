-- O certificado em nuvem, ao lado do A1. A chave fica com o prestador de confiança da pessoa; aqui fica quem é ela, e o
-- passe curto que ela deu no celular, fechado no cofre e preso à sessão em que foi dado.

-- 1. Quem é o certificado. O de nuvem é outra finalidade: assina papel como o da pessoa, não tem chave aqui, e vive ao
-- lado do A1, porque o índice de um vivo por finalidade e pessoa continua o mesmo.
alter table certificados add column if not exists prestador text check (prestador ~ '^[a-z]{2,20}$');
alter table certificados drop constraint if exists certificados_finalidade_check;
alter table certificados add constraint certificados_finalidade_check check (finalidade in ('pessoa', 'nota', 'nuvem')) not valid;
alter table certificados validate constraint certificados_finalidade_check;
alter table certificados drop constraint if exists certificados_check;
alter table certificados add constraint certificados_check check ((finalidade <> 'nota') = (usuario_id is not null)) not valid;
alter table certificados validate constraint certificados_check;
alter table certificados drop constraint if exists certificados_check1;
alter table certificados add constraint certificados_check1
  check ((retirado_em is null and finalidade <> 'nuvem') = (num_nonnulls(sal, embrulho, cifrada) = 3)) not valid;
alter table certificados validate constraint certificados_check1;
alter table certificados drop constraint if exists certificados_de_nuvem;
alter table certificados add constraint certificados_de_nuvem
  check ((finalidade = 'nuvem') = (prestador is not null) and (prestador is null or num_nonnulls(sal, embrulho, cifrada, pin_resumo) = 0)) not valid;
alter table certificados validate constraint certificados_de_nuvem;

-- 2. A autorização de cada sessão. Saiu, trocou de conta ou a sessão caiu por qualquer motivo, a linha vai junto.
create table assinatura_nuvem (
  clinica_id uuid not null references clinicas,
  sessao bytea not null,
  usuario_id uuid not null,
  -- pedida: foi ao prestador e ainda não voltou. viva: assina até `vale_ate`. papel: nesta sessão, assina à mão.
  estado text not null check (estado in ('pedida','viva','papel')),
  prestador text check (prestador ~ '^[a-z]{2,20}$'),
  horas smallint check (horas between 1 and 12),
  -- O que confere a volta: o resumo do que foi na ida, e a chave de prova (PKCE) fechada no cofre.
  estado_resumo bytea check (octet_length(estado_resumo) = 32),
  verifica bytea,
  passe bytea,
  certificado_id uuid,
  -- Como o prestador chama o certificado escolhido.
  apelido text check (length(apelido) <= 300),
  vale_ate timestamptz not null,
  criada_em timestamptz not null default now(),
  primary key (clinica_id, sessao),
  foreign key (clinica_id, sessao) references sessoes (clinica_id, token_hash) on delete cascade on update cascade,
  foreign key (clinica_id, usuario_id) references usuarios on delete cascade,
  foreign key (clinica_id, certificado_id) references certificados,
  check ((estado = 'papel') = (prestador is null)),
  check ((estado = 'pedida') = (num_nonnulls(horas, estado_resumo, verifica) = 3)),
  check ((estado = 'viva') = (num_nonnulls(passe, certificado_id, apelido) = 3))
);
create index assinatura_nuvem_da_pessoa on assinatura_nuvem (clinica_id, usuario_id);
create index assinatura_nuvem_do_certificado on assinatura_nuvem (clinica_id, certificado_id) where certificado_id is not null;
select proteger('assinatura_nuvem');

-- 3. A credencial da Silvea em cada prestador, no mesmo lugar das outras contas dela.
alter table plataforma_provedores drop constraint if exists plataforma_provedores_id_check;
alter table plataforma_provedores add constraint plataforma_provedores_id_check
  check (id in ('email', 'cobranca') or id ~ '^nuvem-[a-z]{2,20}$') not valid;
alter table plataforma_provedores validate constraint plataforma_provedores_id_check;

-- O servidor das clínicas precisa dela para conversar com o prestador. O segredo sai fechado: só o cofre abre.
create or replace function nuvem_prestadores() returns table (id text, campos jsonb, segredo bytea) language sql stable
security definer set search_path = public, pg_temp as $$
  select p.id, p.campos, p.segredo from plataforma_provedores p where p.id like 'nuvem-%' and p.ligado
$$;
revoke execute on function nuvem_prestadores() from public;
grant execute on function nuvem_prestadores() to silvea_app;

-- Como foi a última conversa. Sem novidade, uma escrita por minuto basta.
create or replace function nuvem_anota(p_id text, p_erro text) returns void language sql
security definer set search_path = public, pg_temp as $$
  update plataforma_provedores set usado_em = now(), ultimo_erro = left(p_erro, 200)
    where id = p_id and id like 'nuvem-%' and ligado
      and (ultimo_erro is distinct from left(p_erro, 200) or usado_em is null or usado_em < now() - interval '1 minute')
$$;
revoke execute on function nuvem_anota(text, text) from public;
grant execute on function nuvem_anota(text, text) to silvea_app;

-- 4. Nasce sem alcançar nenhuma clínica. Quem solta, uma de cada vez ou aos poucos, é o painel.
insert into recursos (modulo, alcance, porcentagem) values ('certificado_nuvem', 'parte', 0) on conflict (modulo) do nothing;
