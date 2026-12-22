-- Papéis emitidos: o arquivo exato que saiu, com o código que confere na página pública.
create table papeis (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  -- receita, antimicrobiano, controle_especial, infusao, atestado, exame, termo... Só para ler, sem lista fechada:
  -- cada área põe as suas peças.
  tipo text not null check (tipo ~ '^[a-z_]{3,40}$'),
  titulo text not null check (length(titulo) between 2 and 200),
  -- De onde saiu, como ('receita', id). Uma receita misturada sai em mais de um papel, na ordem.
  alvo text not null check (alvo ~ '^[a-z_]{3,40}$'),
  alvo_id uuid not null,
  ordem smallint not null default 0,
  -- Leva dado de saúde: só quem vê prontuário abre, e a leitura entra no histórico.
  clinico boolean not null,
  -- Como saiu no papel. Se a pessoa trocar de nome depois, a conferência continua dizendo o que está escrito.
  paciente text check (length(paciente) <= 200),
  emissor text not null check (length(emissor) between 1 and 200),
  emitido_por uuid not null,
  emitido_em timestamptz not null,
  -- Vazio quando saiu com linha para assinar à mão.
  certificado_id uuid,
  codigo text not null check (codigo ~ '^[2-9A-HJ-NP-Z]{8}$'),
  segredo_hash bytea not null check (octet_length(segredo_hash) = 32),
  tamanho int not null check (tamanho > 0),
  hash bytea not null check (octet_length(hash) = 32),
  cancelado_em timestamptz,
  primary key (clinica_id, id),
  unique (clinica_id, codigo),
  foreign key (clinica_id, certificado_id) references certificados
);
create unique index papeis_do_alvo on papeis (clinica_id, alvo, alvo_id, ordem) where cancelado_em is null;
create index papeis_do_alvo_todos on papeis (clinica_id, alvo, alvo_id);

-- O arquivo fica à parte para a lista nunca carregar bytes. Trocar por um depósito de arquivos mexe só aqui.
create table papel_bytes (
  clinica_id uuid not null,
  papel_id uuid not null,
  bytes bytea not null check (octet_length(bytes) between 1 and 8388608),
  primary key (clinica_id, papel_id),
  foreign key (clinica_id, papel_id) references papeis
);
-- PDF já vem comprimido: tentar de novo só gasta processador.
alter table papel_bytes alter column bytes set storage external;

-- Papel que saiu não muda. Cancelar é a única mudança, uma vez só.
create function papel_fixo() returns trigger language plpgsql as $$
begin
  if tg_op = 'UPDATE' and old.cancelado_em is null and new.cancelado_em is not null
     and to_jsonb(new) - 'cancelado_em' = to_jsonb(old) - 'cancelado_em' then
    return new;
  end if;
  raise exception 'papel emitido não pode ser alterado' using errcode = 'restrict_violation';
end $$;
create trigger papel_emitido before update or delete on papeis for each row execute function papel_fixo();
create trigger papel_bytes_fixo before update or delete on papel_bytes for each row execute function nao_muda();
select proteger('papeis', 'select, insert, update');
select proteger('papel_bytes', 'select, insert');

-- Em que lista da Portaria 344 o remédio está. C1 e C5 saem em Receita de Controle Especial. As outras pedem
-- notificação em talonário: o sistema anota o número e não imprime. O catálogo de verdade precisa da conferência de um
-- farmacêutico.
alter table medicamentos add column lista text check (lista in ('A1','A2','A3','B1','B2','C1','C2','C3','C5')),
  add constraint lista_de_controlado check (lista is null or tipo = 'controlado');
