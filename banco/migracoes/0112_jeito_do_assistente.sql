-- O Assistente do jeito de cada pessoa: o fundo, como ela quer ser chamada e os atalhos que ela mesma escreveu.
-- Só ela lê: atalho é frase de trabalho e pode citar gente.
create table assistente_jeitos (
  clinica_id uuid not null references clinicas,
  usuario_id uuid not null,
  versao int not null default 1,
  fundo text not null default 'dia' check (fundo in ('dia','mar','lago','luz','praia','serra','nuvem','liso')),
  chama text not null default '' check (length(chama) <= 30),
  antes boolean not null default false,
  atalhos jsonb not null default '[]' check (jsonb_typeof(atalhos) = 'array' and jsonb_array_length(atalhos) <= 20),
  mexido_em timestamptz not null default now(),
  primary key (clinica_id, usuario_id),
  foreign key (clinica_id, usuario_id) references usuarios (clinica_id, id)
);
select proteger('assistente_jeitos', 'select, insert, update');
