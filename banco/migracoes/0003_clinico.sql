-- Clínico: alergias, atendimentos, adendos, frases, medicamentos e receitas.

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
create index alergias_do_paciente on alergias (clinica_id, paciente_id) where retirada_em is null;
select proteger('alergias', 'select, insert, update');

-- marcas: [{id, regiao, lado, tipo, forca, desde, nota}] do corpo em 3D. exame: achados por região.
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
  primary key (clinica_id, id),
  check ((situacao = 'encerrado') = (encerrado_em is not null and resumo_hash is not null and encerrado_por is not null)),
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, profissional_id) references profissionais,
  foreign key (clinica_id, compromisso_id) references compromissos
);
create unique index atendimento_do_compromisso on atendimentos (clinica_id, compromisso_id) where compromisso_id is not null;
create index atendimentos_do_paciente on atendimentos (clinica_id, paciente_id, comecou_em desc);
-- Encerrou, não muda mais. Correção é adendo.
create trigger atendimento_encerrado_fixo before update on atendimentos for each row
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
create table medicamentos (
  id uuid primary key,
  nome text not null,
  busca text collate "C" not null,
  unidade text not null,
  tipo text not null default 'simples' check (tipo in ('simples','antibiotico','controlado')),
  substancias text[] not null default '{}'
);
create index medicamentos_busca on medicamentos (busca);
grant select on medicamentos to silvea_app;

create table receitas (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  paciente_id uuid not null,
  profissional_id uuid not null,
  atendimento_id uuid,
  situacao text not null default 'rascunho' check (situacao in ('rascunho','assinada','cancelada')),
  itens jsonb not null default '[]' check (jsonb_typeof(itens) = 'array'),
  avisos_vistos jsonb not null default '[]',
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
create index receitas_do_paciente on receitas (clinica_id, paciente_id, criada_em desc);
create index receitas_do_atendimento on receitas (clinica_id, atendimento_id) where atendimento_id is not null;

-- Assinada só pode virar cancelada, e sem trocar o que foi assinado.
create function receita_assinada_fixa() returns trigger language plpgsql as $$
begin
  if old.situacao = 'assinada' and new.situacao = 'cancelada'
     and new.itens = old.itens and new.resumo_hash = old.resumo_hash and new.assinada_em = old.assinada_em
     and new.assinada_por = old.assinada_por and new.paciente_id = old.paciente_id
     and new.profissional_id = old.profissional_id and new.avisos_vistos = old.avisos_vistos then
    return new;
  end if;
  raise exception 'receita assinada não pode ser alterada' using errcode = 'restrict_violation';
end $$;
create trigger receita_fixa before update on receitas for each row
  when (old.situacao <> 'rascunho') execute function receita_assinada_fixa();
select proteger('receitas', 'select, insert, update');
