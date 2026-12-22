-- Clínico: alergias, atendimentos, adendos, frases, medicamentos e receitas.

-- O mesmo recado de nucleo::eventos::publica, para caber no comando da mudança e poupar uma ida ao banco.
-- Só ids: conteúdo clínico não passa por aqui.
create function avisa(p_tipo text, p_id uuid, p_versao int) returns int language plpgsql as $$
begin
  perform pg_notify('silvea', json_build_object('clinica', clinica_atual(), 'tipo', p_tipo, 'id', p_id, 'versao', p_versao)::text);
  return p_versao;
end $$;

-- Quem leu o prontuário de quem, uma linha por pessoa, paciente e hora. O id sai da própria leitura: dois servidores
-- anotando juntos caem na mesma chave. O começo do id é a hora, para ficar em ordem com o resto do histórico.
create function anota_leitura(p_usuario uuid, p_paciente uuid) returns int language plpgsql as $$
declare hora bigint := floor(extract(epoch from now()) / 3600); h text := md5(p_usuario::text || p_paciente::text || hora::text);
begin
  insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id)
  values (clinica_atual(), (lpad(to_hex(hora * 3600000), 12, '0') || '7' || substr(h, 1, 3) || '8' || substr(h, 4, 15))::uuid,
          p_usuario, 'leu_prontuario', 'paciente', p_paciente)
  on conflict do nothing;
  return 1;
end $$;

create table alergias (
  clinica_id uuid not null,
  id uuid not null,
  paciente_id uuid not null,
  substancia text not null check (length(substancia) between 2 and 120),
  reacao text,
  gravidade text not null default 'desconhecida' check (gravidade in ('leve','moderada','grave','desconhecida')),
  registrada_por uuid not null,
  registrada_em timestamptz not null default now(),
  retirada_em timestamptz,
  retirada_motivo text,
  primary key (clinica_id, id),
  foreign key (clinica_id, paciente_id) references pacientes
);
-- Serve de índice por paciente e barra a mesma alergia registrada duas vezes.
create unique index alergia_ativa on alergias (clinica_id, paciente_id, sem_acento(substancia)) where retirada_em is null;
-- Alergia não se corrige por cima: retira com motivo e registra outra.
create function alergia_so_retira() returns trigger language plpgsql as $$
begin
  if old.retirada_em is null and new.retirada_em is not null and new.retirada_motivo is not null
     and to_jsonb(new) - '{retirada_em,retirada_motivo}'::text[] = to_jsonb(old) - '{retirada_em,retirada_motivo}'::text[] then
    return new;
  end if;
  raise exception 'alergia registrada não pode ser alterada' using errcode = 'restrict_violation';
end $$;
create trigger alergia_fixa before update on alergias for each row execute function alergia_so_retira();
select proteger('alergias', 'select, insert, update');

-- marcas: [{id, regiao, lado, tipo, forca, desde, nota}] do corpo em 3D. exame: achados por região.
-- partes: o que o último rascunho trouxe (1 texto, 2 marcas, 4 exame). Reconhece o envio repetido por queda de rede.
-- toast_tuple_target baixo põe o texto fora da linha: o rascunho automático vira atualização HOT, sem tocar em
-- índice, e quem não mudou de marca não regrava as marcas. Medida em docs/medidas/clinico.md.
create table atendimentos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  paciente_id uuid not null,
  profissional_id uuid not null,
  compromisso_id uuid,
  situacao text not null default 'aberto' check (situacao in ('aberto','encerrado')),
  texto text not null default '' check (length(texto) <= 50000),
  marcas jsonb not null default '[]' check (jsonb_typeof(marcas) = 'array'),
  exame jsonb not null default '{}' check (jsonb_typeof(exame) = 'object'),
  comecou_em timestamptz not null default now(),
  encerrado_em timestamptz,
  encerrado_por uuid,
  resumo_hash bytea,
  versao int not null default 1,
  partes smallint not null default 0,
  primary key (clinica_id, id),
  check ((situacao = 'encerrado') = (encerrado_em is not null and resumo_hash is not null and encerrado_por is not null)),
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, profissional_id) references profissionais,
  foreign key (clinica_id, compromisso_id) references compromissos
) with (toast_tuple_target = 256, fillfactor = 90, autovacuum_vacuum_scale_factor = 0.02, toast.autovacuum_vacuum_scale_factor = 0.02);
-- Dois cliques em começar abrem um só: quem decide é o índice.
create unique index atendimento_do_compromisso on atendimentos (clinica_id, compromisso_id) where compromisso_id is not null;
create unique index atendimento_avulso_aberto on atendimentos (clinica_id, paciente_id, profissional_id)
  where compromisso_id is null and situacao = 'aberto';
create index atendimentos_do_paciente on atendimentos (clinica_id, paciente_id, comecou_em desc, id desc);
-- Encerrou, não muda mais. Correção é adendo.
create trigger atendimento_encerrado_fixo before update or delete on atendimentos for each row
  when (old.situacao = 'encerrado') execute function nao_muda();
select proteger('atendimentos', 'select, insert, update');

create table adendos (
  clinica_id uuid not null,
  id uuid not null,
  atendimento_id uuid not null,
  texto text not null check (length(texto) between 1 and 10000),
  usuario_id uuid not null,
  criado_em timestamptz not null default now(),
  primary key (clinica_id, id),
  foreign key (clinica_id, atendimento_id) references atendimentos
);
create index adendos_do_atendimento on adendos (clinica_id, atendimento_id, id);
create trigger adendo_fixo before update or delete on adendos for each row execute function nao_muda();
select proteger('adendos', 'select, insert');

-- usuario_id nulo: frase da clínica inteira.
create table frases (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  usuario_id uuid,
  atalho text not null check (atalho ~ '^[a-z0-9_-]{2,30}$'),
  texto text not null check (length(texto) <= 4000),
  primary key (clinica_id, id),
  unique nulls not distinct (clinica_id, usuario_id, atalho)
);
select proteger('frases');

-- Catálogo comum a todas as clínicas: não tem dado de ninguém. tipo: simples, antibiotico, controlado.
-- O servidor guarda em memória e busca lá, então não há índice de busca. substancias: a primeira é o remédio, as
-- outras são companheiras ou a família dele.
create table medicamentos (
  id uuid primary key,
  nome text not null,
  busca text collate "C" not null,
  unidade text not null,
  tipo text not null default 'simples' check (tipo in ('simples','antibiotico','controlado')),
  substancias text[] not null default '{}'
);
grant select on medicamentos to silvea_app;

create table receitas (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  paciente_id uuid not null,
  profissional_id uuid not null,
  atendimento_id uuid,
  situacao text not null default 'rascunho' check (situacao in ('rascunho','assinada','cancelada')),
  itens jsonb not null default '[]' check (jsonb_typeof(itens) = 'array'),
  -- O que quem assinou viu, com a justificativa que escreveu. Entra no resumo da receita.
  avisos_vistos jsonb not null default '[]' check (jsonb_typeof(avisos_vistos) = 'array'),
  assinada_em timestamptz,
  assinada_por uuid,
  resumo_hash bytea,
  cancelada_em timestamptz,
  cancelada_por uuid,
  cancelada_motivo text,
  versao int not null default 1,
  criada_em timestamptz not null default now(),
  primary key (clinica_id, id),
  check (situacao = 'rascunho' or (assinada_em is not null and assinada_por is not null and resumo_hash is not null)),
  check ((situacao = 'cancelada') = (cancelada_motivo is not null and cancelada_por is not null and cancelada_em is not null)),
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, profissional_id) references profissionais,
  foreign key (clinica_id, atendimento_id) references atendimentos
);
create index receitas_do_paciente on receitas (clinica_id, paciente_id, criada_em desc, id desc);
create index receitas_do_atendimento on receitas (clinica_id, atendimento_id) where atendimento_id is not null;

-- Assinada só pode virar cancelada, e sem trocar mais nada. Coluna nova já nasce protegida.
create function receita_assinada_fixa() returns trigger language plpgsql as $$
declare livres text[] := '{situacao,cancelada_em,cancelada_por,cancelada_motivo,versao}';
begin
  if tg_op = 'UPDATE' and old.situacao = 'assinada' and new.situacao = 'cancelada'
     and to_jsonb(new) - livres = to_jsonb(old) - livres then
    return new;
  end if;
  raise exception 'receita assinada não pode ser alterada' using errcode = 'restrict_violation';
end $$;
create trigger receita_fixa before update or delete on receitas for each row
  when (old.situacao <> 'rascunho') execute function receita_assinada_fixa();
-- Apagar vale só para rascunho: o gatilho acima barra o resto.
select proteger('receitas');
