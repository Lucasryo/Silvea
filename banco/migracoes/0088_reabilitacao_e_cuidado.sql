-- Dois desenhos que faltavam: a boca e a garganta, na fono, e a casa por cômodos, na terapia ocupacional. O achado mora
-- num lugar com nome, não num ponto, e segue a regra do prontuário. As listas de lugar e de tipo ficam em
-- `areas/src/mapas.rs`: mudar palavra não pede migração.
create table mapa_achados (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  paciente_id uuid not null,
  atendimento_id uuid,
  mapa text not null check (mapa in ('garganta','casa')),
  lugar text not null check (length(lugar) between 2 and 40),
  tipo text not null check (length(tipo) between 2 and 40),
  grau smallint check (grau between 1 and 3),
  nota text check (length(nota) between 1 and 1000),
  -- O que se combinou fazer: a barra que vai entrar, o exercício que vai ser feito.
  combinado text check (length(combinado) between 1 and 300),
  situacao text not null default 'aberto' check (situacao in ('aberto','resolvido')),
  resolvido_em timestamptz,
  feita_por uuid not null,
  criada_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  check ((situacao = 'resolvido') = (resolvido_em is not null)),
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, atendimento_id) references atendimentos,
  foreign key (clinica_id, feita_por) references usuarios
);
create index mapa_do_paciente on mapa_achados (clinica_id, paciente_id, mapa, criada_em desc, id desc);
create index mapa_do_atendimento on mapa_achados (clinica_id, atendimento_id) where atendimento_id is not null;
select proteger('mapa_achados');
create trigger fixa before insert or delete on mapa_achados for each row execute function prontuario_fixo();
-- Dizer que resolveu, e o que se combinou, vale em qualquer dia: é outra visita quem diz.
create trigger fixa_o_que_se_viu before update on mapa_achados for each row
  when (to_jsonb(new) - '{situacao,resolvido_em,combinado,versao}'::text[] is distinct from to_jsonb(old) - '{situacao,resolvido_em,combinado,versao}'::text[])
  execute function prontuario_fixo();

-- O que a pessoa engoliu na frente de quem atende, e o que se viu. A última prova de cada consistência é a que vale.
create table degluticoes (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  paciente_id uuid not null,
  atendimento_id uuid,
  nivel smallint not null check (nivel between 0 and 7),
  -- Quem decide é a pessoa que atende. O sistema não conclui nada dos sinais.
  libera text not null check (libera in ('sim','cuidado','nao')),
  sinais text[] not null default '{}' check (cardinality(sinais) <= 12),
  parou_em text check (length(parou_em) between 2 and 40),
  manobra text check (length(manobra) between 1 and 300),
  nota text check (length(nota) between 1 and 1000),
  feita_por uuid not null,
  criada_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, atendimento_id) references atendimentos,
  foreign key (clinica_id, feita_por) references usuarios
);
create index degluticoes_do_paciente on degluticoes (clinica_id, paciente_id, criada_em desc, id desc);
create index degluticoes_do_atendimento on degluticoes (clinica_id, atendimento_id) where atendimento_id is not null;
select proteger('degluticoes');
create trigger fixa before insert or update or delete on degluticoes for each row execute function prontuario_fixo();

-- Atendimento aberto no paciente errado: o que nasceu nele vai junto.
create function mapas_vao_junto() returns trigger language plpgsql as $$
begin
  update mapa_achados set paciente_id = new.paciente_id, versao = versao + 1 where clinica_id = new.clinica_id and atendimento_id = new.id;
  update degluticoes set paciente_id = new.paciente_id, versao = versao + 1 where clinica_id = new.clinica_id and atendimento_id = new.id;
  return null;
end $$;
create trigger mapas_vao_junto after update of paciente_id on atendimentos for each row
  when (new.paciente_id is distinct from old.paciente_id and not desfazendo() and not juntando()) execute function mapas_vao_junto();

select captura('mapa_achados', p_evento => 'mapa:paciente_id');
select captura('degluticoes', p_evento => 'mapa:paciente_id');
select entra_no_paciente(t::regclass) from unnest('{mapa_achados,degluticoes}'::text[]) t;

-- A psicologia prescreve cuidado: prática, exercício e encaminhamento. Mora com a receita, pelo PIN, papel e
-- cancelamento iguais, e nunca conta como remédio em uso.
alter table receitas add column cuidado boolean not null default false;
