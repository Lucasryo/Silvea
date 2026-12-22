-- A televisão da sala de espera: quem foi chamado, para onde ir, e o código que avisa a chegada.

-- A tela não tem usuário nem senha. Ela mostra um código, alguém da clínica confirma e só então ela passa a ver, e só
-- vê o que cabe numa sala cheia de gente.
create table telas_sala (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  segredo_hash bytea not null check (octet_length(segredo_hash) = 32),
  codigo text check (codigo ~ '^\d{6}$'),
  codigo_ate timestamptz,
  nome text check (length(nome) between 2 and 60),
  recado text check (length(recado) between 2 and 160),
  -- Só o primeiro nome, sem a inicial do sobrenome.
  so_o_primeiro boolean not null default false,
  ligada_por uuid,
  ligada_em timestamptz,
  desligada_em timestamptz,
  criada_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  check ((ligada_por is null) = (ligada_em is null)),
  check (ligada_por is null or (codigo is null and nome is not null)),
  foreign key (clinica_id, ligada_por) references usuarios
);
create unique index tela_pelo_segredo on telas_sala (clinica_id, segredo_hash);
create unique index tela_pelo_codigo on telas_sala (clinica_id, codigo) where codigo is not null;
select proteger('telas_sala');

create table chamadas (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  compromisso_id uuid not null,
  sala_id uuid,
  por uuid not null,
  quando timestamptz not null default now(),
  tirada_em timestamptz,
  primary key (clinica_id, id),
  foreign key (clinica_id, compromisso_id) references compromissos,
  foreign key (clinica_id, sala_id) references salas,
  foreign key (clinica_id, por) references usuarios
);
create index chamadas_do_dia on chamadas (clinica_id, quando desc);
create index chamadas_do_compromisso on chamadas (clinica_id, compromisso_id, quando desc);
select proteger('chamadas', 'select, insert, update');
