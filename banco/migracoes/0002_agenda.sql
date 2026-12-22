-- Agenda: tipos de atendimento, compromissos, bloqueios e lista de espera.

create table tipos_atendimento (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  nome text not null,
  duracao_min smallint not null check (duracao_min between 5 and 720),
  ordem smallint not null default 0,
  ativo boolean not null default true,
  primary key (clinica_id, id)
);
select proteger('tipos_atendimento');

create table profissional_tipos (
  clinica_id uuid not null,
  profissional_id uuid not null,
  tipo_id uuid not null,
  duracao_min smallint check (duracao_min between 5 and 720),
  primary key (clinica_id, profissional_id, tipo_id),
  foreign key (clinica_id, profissional_id) references profissionais on delete cascade,
  foreign key (clinica_id, tipo_id) references tipos_atendimento on delete cascade
);
select proteger('profissional_tipos');

-- Grade semanal de cada profissional. dia: 0 domingo a 6 sábado. Minutos desde a meia-noite, hora da clínica.
create table expedientes (
  clinica_id uuid not null,
  id uuid not null,
  profissional_id uuid not null,
  dia smallint not null check (dia between 0 and 6),
  de_min smallint not null check (de_min between 0 and 1439),
  ate_min smallint not null check (ate_min between 1 and 1440),
  primary key (clinica_id, id),
  check (ate_min > de_min),
  foreign key (clinica_id, profissional_id) references profissionais on delete cascade
);
create index expediente_do_dia on expedientes (clinica_id, profissional_id, dia);
select proteger('expedientes');

create table compromissos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  paciente_id uuid not null,
  profissional_id uuid not null,
  sala_id uuid,
  tipo_id uuid not null,
  inicio timestamptz not null,
  fim timestamptz not null,
  situacao text not null default 'marcado'
    check (situacao in ('marcado','confirmado','chegou','atendimento','finalizado','faltou','cancelado')),
  encaixe boolean not null default false,
  nota text check (length(nota) <= 500),
  chegou_em timestamptz,
  comecou_em timestamptz,
  terminou_em timestamptz,
  motivo text,
  criado_por uuid not null,
  versao int not null default 1,
  criado_em timestamptz not null default now(),
  primary key (clinica_id, id),
  check (fim > inicio and fim <= inicio + interval '12 hours'),
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, profissional_id) references profissionais,
  foreign key (clinica_id, sala_id) references salas,
  foreign key (clinica_id, tipo_id) references tipos_atendimento,
  -- Dois pacientes no mesmo horário: quem decide é o banco, não o código. Encaixe é escolha consciente.
  constraint sem_choque_profissional exclude using gist
    (clinica_id with =, profissional_id with =, tstzrange(inicio, fim) with &&)
    where (not encaixe and situacao not in ('cancelado','faltou')),
  constraint sem_choque_sala exclude using gist
    (clinica_id with =, sala_id with =, tstzrange(inicio, fim) with &&)
    where (sala_id is not null and not encaixe and situacao not in ('cancelado','faltou'))
);
create index compromissos_do_dia on compromissos (clinica_id, inicio);
create index compromissos_do_paciente on compromissos (clinica_id, paciente_id, inicio desc);
select proteger('compromissos', 'select, insert, update');

create table bloqueios (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  profissional_id uuid,
  sala_id uuid,
  inicio timestamptz not null,
  fim timestamptz not null,
  motivo text not null,
  criado_por uuid not null,
  primary key (clinica_id, id),
  check (fim > inicio),
  foreign key (clinica_id, profissional_id) references profissionais,
  foreign key (clinica_id, sala_id) references salas
);
create index bloqueios_do_dia on bloqueios (clinica_id, inicio);
select proteger('bloqueios');

create table espera (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  paciente_id uuid not null,
  profissional_id uuid,
  tipo_id uuid not null,
  preferencia text check (length(preferencia) <= 200),
  situacao text not null default 'esperando' check (situacao in ('esperando','marcado','desistiu')),
  compromisso_id uuid,
  criado_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, profissional_id) references profissionais,
  foreign key (clinica_id, tipo_id) references tipos_atendimento,
  foreign key (clinica_id, compromisso_id) references compromissos
);
create index espera_aberta on espera (clinica_id, criado_em) where situacao = 'esperando';
select proteger('espera', 'select, insert, update');
