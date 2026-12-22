-- Quem perguntou e ainda não é paciente, de onde veio, campanha com permissão e o plano da própria clínica.

create table origens (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  nome text not null check (length(nome) between 2 and 60),
  ativa boolean not null default true,
  versao int not null default 1,
  primary key (clinica_id, id)
);
create unique index origem_repetida on origens (clinica_id, lower(nome));
select proteger('origens', 'select, insert, update');

create table origem_gastos (
  clinica_id uuid not null references clinicas,
  origem_id uuid not null,
  mes date not null check (extract(day from mes) = 1),
  valor bigint not null check (valor between 0 and 100000000000),
  versao int not null default 1,
  primary key (clinica_id, origem_id, mes),
  foreign key (clinica_id, origem_id) references origens
);
select proteger('origem_gastos', 'select, insert, update');

-- `etapa` guarda só o que uma pessoa decide. "Marcou" e "veio" saem da agenda, na visão logo abaixo: se a recepção
-- desfaz a marcação, o cartão volta sozinho.
create table contatos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  nome text not null check (length(nome) between 2 and 160),
  telefone text check (telefone ~ '^\d{10,13}$'),
  email text check (length(email) between 5 and 160),
  origem_id uuid,
  indicado_por uuid,
  interesse text check (length(interesse) between 2 and 200),
  valor bigint check (valor between 0 and 100000000000),
  etapa text not null default 'novo' check (etapa in ('novo', 'conversa', 'perdido')),
  motivo text check (length(motivo) between 2 and 200),
  chamar_em date,
  responsavel uuid,
  paciente_id uuid,
  criado_por uuid not null,
  criado_em timestamptz not null default now(),
  mudou_em timestamptz not null default now(),
  apagado_em timestamptz,
  versao int not null default 1,
  primary key (clinica_id, id),
  check ((etapa = 'perdido') = (motivo is not null)),
  foreign key (clinica_id, origem_id) references origens,
  foreign key (clinica_id, indicado_por) references pacientes,
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, responsavel) references usuarios,
  foreign key (clinica_id, criado_por) references usuarios
);
create index contatos_do_periodo on contatos (clinica_id, criado_em desc, id desc);
create index contatos_por_telefone on contatos (clinica_id, telefone) where telefone is not null;
create index contato_do_paciente on contatos (clinica_id, paciente_id) where paciente_id is not null;
select proteger('contatos', 'select, insert, update');

create view contatos_vivos with (security_invoker = true) as
  select c.*, k.id as compromisso_id, k.inicio as marcado_para, k.situacao as compromisso_situacao,
         case when c.etapa = 'perdido' then 'perdido'
              when k.situacao in ('chegou', 'atendimento', 'finalizado') then 'veio'
              when k.situacao in ('marcado', 'confirmado') then 'marcou'
              else c.etapa end as passo
  from contatos c
  left join lateral (
    select x.id, x.inicio, x.situacao from compromissos x
    where x.clinica_id = c.clinica_id and x.paciente_id = c.paciente_id
      and x.inicio >= c.criado_em - interval '1 day' and x.situacao not in ('cancelado', 'faltou')
    order by x.situacao in ('chegou', 'atendimento', 'finalizado') desc, x.inicio limit 1) k on true
  where c.apagado_em is null;
grant select on contatos_vivos to silvea_app;

-- O que aconteceu com o contato. Só cresce: desfazer é mais uma linha.
create table contato_passos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  contato_id uuid not null,
  tipo text not null check (tipo in ('anotacao', 'ligacao', 'mensagem', 'etapa', 'ligou_paciente', 'soltou_paciente')),
  texto text check (length(texto) between 1 and 1000),
  por uuid not null,
  quando timestamptz not null default now(),
  primary key (clinica_id, id),
  foreign key (clinica_id, contato_id) references contatos,
  foreign key (clinica_id, por) references usuarios
);
create index passos_do_contato on contato_passos (clinica_id, contato_id, quando desc, id desc);
-- Apagar um contato apaga o que foi anotado sobre a pessoa. Mudar o que foi escrito, nunca.
create trigger passo_fixo before update on contato_passos for each row execute function nao_muda();
select proteger('contato_passos', 'select, insert, delete');

create table campanhas (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  nome text not null check (length(nome) between 2 and 80),
  publico text not null check (publico in ('aniversario', 'sumiu', 'orcamento_parado')),
  -- Dias até o aniversário, ou dias sem vir, ou dias sem resposta.
  dias smallint not null check (dias between 1 and 1825),
  texto text not null check (length(texto) between 10 and 900),
  situacao text not null default 'rascunho' check (situacao in ('rascunho', 'preparada', 'encerrada')),
  preparada_em timestamptz,
  criada_por uuid not null,
  criada_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  foreign key (clinica_id, criada_por) references usuarios
);
select proteger('campanhas', 'select, insert, update');
create index mensagens_da_campanha on mensagens (clinica_id, assunto_id) where assunto = 'campanha';

-- O plano que a clínica vende. Não é plano de saúde: é preço combinado e quantidade combinada.
create table clube_planos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  nome text not null check (length(nome) between 2 and 60),
  texto text check (length(texto) between 2 and 500),
  preco bigint not null check (preco between 1 and 100000000),
  carencia_dias smallint not null default 0 check (carencia_dias between 0 and 365),
  dependentes smallint not null default 0 check (dependentes between 0 and 10),
  desconto smallint not null default 0 check (desconto between 0 and 100),
  ativo boolean not null default true,
  versao int not null default 1,
  primary key (clinica_id, id)
);
create unique index plano_repetido on clube_planos (clinica_id, lower(nome));
select proteger('clube_planos', 'select, insert, update');

create table clube_inclui (
  clinica_id uuid not null references clinicas,
  plano_id uuid not null,
  procedimento_id uuid not null,
  -- Nulo é sem limite.
  vezes smallint check (vezes between 1 and 365),
  cada text not null check (cada in ('mes', 'ano')),
  primary key (clinica_id, plano_id, procedimento_id),
  foreign key (clinica_id, plano_id) references clube_planos,
  foreign key (clinica_id, procedimento_id) references procedimentos
);
select proteger('clube_inclui', 'select, insert, delete');

-- `contrato` é a cópia do plano no dia da adesão: mudar o plano não muda o que já foi vendido.
create table clube_adesoes (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  plano_id uuid not null,
  paciente_id uuid not null,
  contrato jsonb not null check (jsonb_typeof(contrato) = 'object'),
  inicio date not null,
  dia_vence smallint not null check (dia_vence between 1 and 28),
  situacao text not null default 'ativa' check (situacao in ('ativa', 'cancelada')),
  cancelada_em timestamptz,
  motivo text check (length(motivo) between 2 and 300),
  criada_por uuid not null,
  criada_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  check ((situacao = 'cancelada') = (cancelada_em is not null and motivo is not null)),
  foreign key (clinica_id, plano_id) references clube_planos,
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, criada_por) references usuarios
);
create function contrato_fixo() returns trigger language plpgsql as $$
begin
  if (new.contrato, new.plano_id, new.paciente_id, new.inicio) is distinct from (old.contrato, old.plano_id, old.paciente_id, old.inicio) then
    raise exception 'o que foi vendido não muda' using errcode = 'restrict_violation';
  end if;
  return new;
end $$;
create trigger contrato_vendido before update on clube_adesoes for each row execute function contrato_fixo();
create index adesoes_por_situacao on clube_adesoes (clinica_id, situacao, criada_em desc, id desc);
select proteger('clube_adesoes', 'select, insert, update');

-- Titular e dependentes. Uma pessoa está em um plano por vez.
create table clube_pessoas (
  clinica_id uuid not null references clinicas,
  adesao_id uuid not null,
  paciente_id uuid not null,
  titular boolean not null default false,
  desde date not null,
  saiu_em date,
  primary key (clinica_id, adesao_id, paciente_id),
  foreign key (clinica_id, adesao_id) references clube_adesoes,
  foreign key (clinica_id, paciente_id) references pacientes
);
create unique index um_plano_por_pessoa on clube_pessoas (clinica_id, paciente_id) where saiu_em is null;
select proteger('clube_pessoas', 'select, insert, update');

create table clube_mensalidades (
  clinica_id uuid not null references clinicas,
  adesao_id uuid not null,
  numero smallint not null check (numero between 1 and 600),
  lancamento_id uuid not null,
  primary key (clinica_id, adesao_id, numero),
  foreign key (clinica_id, adesao_id) references clube_adesoes,
  foreign key (clinica_id, lancamento_id) references lancamentos
);
create index mensalidade_do_lancamento on clube_mensalidades (clinica_id, lancamento_id);
select proteger('clube_mensalidades', 'select, insert, update');

create table clube_usos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  adesao_id uuid not null,
  paciente_id uuid not null,
  procedimento_id uuid not null,
  compromisso_id uuid,
  dia date not null,
  -- Preço de tabela no dia, para a conta de quem cancela.
  valor bigint not null check (valor >= 0),
  -- Fora da regra, com o motivo de quem liberou.
  liberado text check (length(liberado) between 2 and 200),
  por uuid not null,
  criado_em timestamptz not null default now(),
  desfeito_em timestamptz,
  desfeito_por uuid,
  versao int not null default 1,
  primary key (clinica_id, id),
  check ((desfeito_em is null) = (desfeito_por is null)),
  foreign key (clinica_id, adesao_id, paciente_id) references clube_pessoas (clinica_id, adesao_id, paciente_id),
  foreign key (clinica_id, procedimento_id) references procedimentos,
  foreign key (clinica_id, compromisso_id) references compromissos,
  foreign key (clinica_id, por) references usuarios,
  foreign key (clinica_id, desfeito_por) references usuarios
);
create index usos_da_adesao on clube_usos (clinica_id, adesao_id, procedimento_id, dia) where desfeito_em is null;
select proteger('clube_usos', 'select, insert, update');
