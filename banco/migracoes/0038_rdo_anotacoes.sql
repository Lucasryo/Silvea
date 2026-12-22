-- O que aconteceu no dia e nenhum número conta: faltou luz, o doutor atrasou, a máquina do cartão caiu.
create table rdo_anotacoes (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  dia date not null,
  texto text not null check (length(texto) between 3 and 1000),
  de uuid not null,
  criado_em timestamptz not null default now(),
  -- Tirar é marcar: some da folha, volta com um toque e continua no histórico.
  tirada_em timestamptz,
  primary key (clinica_id, id),
  foreign key (clinica_id, de) references usuarios (clinica_id, id)
);
create index anotacoes_do_dia on rdo_anotacoes (clinica_id, dia);
select proteger('rdo_anotacoes', 'select, insert, update');
