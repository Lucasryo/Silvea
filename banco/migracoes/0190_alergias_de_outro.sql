-- "Não é da Nair": a alergia escrita na evolução é da mãe, do filho, de outra pessoa. A receita não pergunta de novo
-- enquanto a frase for a mesma. Da frase fica só o resumo: o texto mora na evolução, e em nenhum outro lugar.
create table alergias_de_outro (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  atendimento_id uuid not null,
  -- Quem estava na evolução quando se respondeu. Levada a outra pessoa, a pergunta volta.
  paciente_id uuid not null,
  substancia text not null check (length(substancia) between 1 and 120),
  frase text not null check (frase ~ '^[0-9a-f]{64}$'),
  usuario_id uuid not null,
  quando timestamptz not null default now(),
  primary key (clinica_id, id),
  unique (clinica_id, atendimento_id, paciente_id, substancia, frase),
  foreign key (clinica_id, atendimento_id) references atendimentos on delete cascade,
  foreign key (clinica_id, paciente_id) references pacientes
);
create index alergias_de_outro_da_pessoa on alergias_de_outro (clinica_id, paciente_id);
select proteger('alergias_de_outro', 'select, insert');
select entra_no_paciente('alergias_de_outro');
select captura('alergias_de_outro');
