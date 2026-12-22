-- Financeiro: preços, orçamentos, autorizações, caixa, produção e repasses.
-- Dinheiro é sempre bigint em centavos. Porcentagem é em centésimos: 4000 é 40%.

-- Id em ordem de criação (uuid v7), para o histórico gravado no mesmo comando da mudança.
create function id_em_ordem() returns uuid language sql volatile as $$
  select encode(set_bit(set_bit(overlay(uuid_send(gen_random_uuid())
           placing substring(int8send(floor(extract(epoch from clock_timestamp()) * 1000)::bigint) from 3) from 1 for 6),
         52, 1), 53, 1), 'hex')::uuid
$$;

create table convenios (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  nome text not null check (length(nome) between 2 and 120),
  ativo boolean not null default true,
  versao int not null default 1,
  primary key (clinica_id, id),
  constraint convenio_repetido unique (clinica_id, nome)
);
select proteger('convenios', 'select, insert, update');

create table procedimentos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  nome text not null check (length(nome) between 2 and 120),
  preco bigint not null check (preco >= 0),
  ativo boolean not null default true,
  versao int not null default 1,
  primary key (clinica_id, id),
  constraint procedimento_repetido unique (clinica_id, nome)
);
select proteger('procedimentos', 'select, insert, update');

create table orcamentos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  paciente_id uuid not null,
  profissional_id uuid,
  titulo text not null check (length(titulo) between 2 and 160),
  origem text not null default 'balcao' check (origem in ('balcao','arcada')),
  situacao text not null default 'rascunho' check (situacao in ('rascunho','enviado','fechado','recusado','cancelado')),
  total bigint not null default 0 check (total >= 0),
  desconto bigint not null default 0 check (desconto >= 0),
  parcelas smallint not null default 1 check (parcelas between 1 and 24),
  valido_ate date,
  chamar_em date,
  motivo text,
  desconto_aprovado_por uuid,
  enviado_em timestamptz,
  visto_em timestamptz,
  visto_vezes int not null default 0,
  respondido_em timestamptz,
  criado_por uuid not null,
  criado_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  constraint total_alto check (total <= 10000000000),
  constraint desconto_maior check (desconto <= total),
  -- Parcela de zero centavo não existe.
  constraint parcelas_demais check (parcelas <= greatest(1, total - desconto)),
  check (situacao <> 'recusado' or motivo is not null),
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, profissional_id) references profissionais
);
create index orcamentos_abertos on orcamentos (clinica_id, chamar_em, id) where situacao = 'enviado';
create index orcamentos_respondidos on orcamentos (clinica_id, respondido_em) where situacao in ('fechado','recusado');
create index orcamentos_recentes on orcamentos (clinica_id, criado_em desc, id desc);
create index orcamentos_do_paciente on orcamentos (clinica_id, paciente_id);
select proteger('orcamentos', 'select, insert, update');

create table orcamento_itens (
  clinica_id uuid not null,
  orcamento_id uuid not null,
  ordem smallint not null,
  procedimento_id uuid,
  descricao text not null,
  -- Na odontologia: {"dente": 46, "faces": ["O","D"], "visita": 1}
  detalhe jsonb,
  quantidade smallint not null default 1 check (quantidade between 1 and 999),
  preco bigint not null check (preco >= 0),
  primary key (clinica_id, orcamento_id, ordem),
  foreign key (clinica_id, orcamento_id) references orcamentos on delete cascade,
  foreign key (clinica_id, procedimento_id) references procedimentos
);
select proteger('orcamento_itens');

create table orcamento_contatos (
  clinica_id uuid not null,
  id uuid not null,
  orcamento_id uuid not null,
  quando timestamptz not null default now(),
  usuario_id uuid not null,
  resposta text not null check (resposta in ('fechou','pensando','sem_resposta','recusou')),
  texto text check (length(texto) <= 500),
  chamar_em date,
  primary key (clinica_id, id),
  foreign key (clinica_id, orcamento_id) references orcamentos
);
create index contatos_do_orcamento on orcamento_contatos (clinica_id, orcamento_id, id);
select proteger('orcamento_contatos', 'select, insert');

create table autorizacoes (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  paciente_id uuid not null,
  convenio_id uuid not null,
  descricao text not null check (length(descricao) between 2 and 160),
  situacao text not null default 'pedida' check (situacao in ('pedida','autorizada','negada','vencida','usada')),
  sessoes smallint check (sessoes > 0),
  usadas smallint not null default 0,
  pedida_em date not null default current_date,
  vence_em date,
  recurso_ate date,
  motivo text,
  versao int not null default 1,
  primary key (clinica_id, id),
  constraint sessoes_demais check (usadas >= 0 and (sessoes is null or usadas <= sessoes)),
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, convenio_id) references convenios
);
create index autorizacoes_abertas on autorizacoes (clinica_id, id desc) where situacao in ('pedida','autorizada','negada');
create index autorizacoes_do_paciente on autorizacoes (clinica_id, paciente_id);
select proteger('autorizacoes', 'select, insert, update');

-- Entrada e saída de dinheiro. Previsto vira confirmado só pela mão de uma pessoa.
create table lancamentos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  tipo text not null check (tipo in ('entrada','saida')),
  situacao text not null default 'previsto' check (situacao in ('previsto','confirmado','cancelado')),
  descricao text not null check (length(descricao) between 2 and 200),
  categoria text not null default 'outros' check (length(categoria) between 2 and 40),
  valor bigint not null check (valor > 0),
  taxa bigint not null default 0 check (taxa >= 0),
  forma text check (forma in ('pix','credito','debito','dinheiro','boleto','convenio','transferencia')),
  vence_em date not null,
  -- O dia em que a linha conta no caixa, na hora da clínica: o vencimento e, depois de confirmado, o dia do dinheiro.
  dia date not null,
  confirmado_em timestamptz,
  confirmado_por uuid,
  cancelado_em timestamptz,
  cancelado_por uuid,
  cancelado_motivo text,
  paciente_id uuid,
  convenio_id uuid,
  orcamento_id uuid,
  compromisso_id uuid,
  parcela smallint not null default 1,
  parcelas smallint not null default 1,
  criado_por uuid not null,
  criado_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  constraint taxa_maior check (taxa <= valor),
  check (situacao = 'previsto' or situacao = 'cancelado' or (confirmado_em is not null and confirmado_por is not null and forma is not null)),
  check ((situacao = 'cancelado') = (cancelado_motivo is not null and cancelado_por is not null and cancelado_em is not null)),
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, convenio_id) references convenios,
  foreign key (clinica_id, orcamento_id) references orcamentos,
  foreign key (clinica_id, compromisso_id) references compromissos
);
-- Um índice só para a lista e para as somas: as somas do mês saem dele, sem abrir a tabela.
create index lancamentos_por_dia on lancamentos (clinica_id, dia, id) include (tipo, situacao, valor, taxa, forma, categoria);
create unique index parcela_do_orcamento on lancamentos (clinica_id, orcamento_id, parcela) where orcamento_id is not null and situacao <> 'cancelado';

-- Dinheiro confirmado não se corrige por cima: cancela com motivo e lança de novo.
create function lancamento_fixo() returns trigger language plpgsql as $$
declare muda text[] := '{situacao,cancelado_em,cancelado_por,cancelado_motivo,versao}';
begin
  if old.situacao = 'confirmado' and new.situacao = 'cancelado' and to_jsonb(new) - muda = to_jsonb(old) - muda then
    return new;
  end if;
  raise exception 'lançamento fechado não pode ser alterado' using errcode = 'restrict_violation';
end $$;
create trigger lancamento_fechado before update on lancamentos for each row
  when (old.situacao <> 'previsto') execute function lancamento_fixo();
select proteger('lancamentos', 'select, insert, update');

-- O que cada profissional fez e quanto vale. É a base do repasse, linha a linha.
-- `desconto` é o que a pessoa lança (material). `taxa` é a parte da taxa do pagamento, posta pelo servidor.
create table producao (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  profissional_id uuid not null,
  paciente_id uuid not null,
  procedimento_id uuid not null,
  convenio_id uuid,
  compromisso_id uuid,
  lancamento_id uuid,
  dia date not null,
  -- `mes` é quando o dinheiro conta: é o mês do repasse por percentual. `mes_feito` é o do atendimento, ou o
  -- primeiro aberto depois dele: é o do valor fixo. Quem preenche os dois é o banco: ver `producao_no_mes`.
  mes date not null default '2000-01-01',
  mes_feito date not null default '2000-01-01',
  valor bigint not null check (valor >= 0),
  desconto bigint not null default 0 check (desconto >= 0),
  desconto_nome text check (length(desconto_nome) <= 80),
  taxa bigint not null default 0 check (taxa >= 0),
  situacao text not null default 'aguarda' check (situacao in ('aguarda','recebido','glosa','cancelado')),
  recebido_em date,
  explicacao text check (length(explicacao) <= 300),
  -- Já repassada, e em que fechamento. Uma vez só.
  fechamento_id uuid,
  -- Repassada por valor fixo: o pagamento da clínica ainda pode entrar, cair ou ser glosado sem mudar o repasse.
  repasse_fixo boolean not null default false,
  versao int not null default 1,
  primary key (clinica_id, id),
  constraint desconto_da_linha check (desconto + taxa <= valor),
  check ((situacao = 'recebido') = (recebido_em is not null)),
  check (situacao <> 'recebido' or lancamento_id is not null),
  check (not repasse_fixo or fechamento_id is not null),
  foreign key (clinica_id, profissional_id) references profissionais,
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, procedimento_id) references procedimentos,
  foreign key (clinica_id, convenio_id) references convenios,
  foreign key (clinica_id, compromisso_id) references compromissos,
  foreign key (clinica_id, lancamento_id) references lancamentos
);
create index producao_do_mes on producao (clinica_id, mes, profissional_id);
create index producao_do_mes_feito on producao (clinica_id, mes_feito, profissional_id);
create index producao_do_lancamento on producao (clinica_id, lancamento_id) where lancamento_id is not null;
select proteger('producao', 'select, insert, update');

-- A regra mais específica ganha: profissional e procedimento e quem paga, depois menos detalhe.
-- Quem paga: um convênio, só particular, ou qualquer um quando não diz.
create table repasse_regras (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  profissional_id uuid not null,
  procedimento_id uuid,
  convenio_id uuid,
  particular boolean not null default false,
  tipo text not null check (tipo in ('percentual','fixo')),
  valor bigint not null check (valor >= 0),
  de date not null,
  ate date,
  criada_por uuid not null,
  primary key (clinica_id, id),
  check (tipo <> 'percentual' or valor <= 10000),
  check (ate is null or ate >= de),
  check (not particular or convenio_id is null),
  foreign key (clinica_id, profissional_id) references profissionais,
  foreign key (clinica_id, procedimento_id) references procedimentos,
  foreign key (clinica_id, convenio_id) references convenios,
  constraint uma_regra_por_vez exclude using gist (
    clinica_id with =, profissional_id with =,
    coalesce(procedimento_id, '00000000-0000-0000-0000-000000000000'::uuid) with =,
    coalesce(convenio_id, case when particular then 'ffffffff-ffff-ffff-ffff-ffffffffffff'::uuid
                               else '00000000-0000-0000-0000-000000000000'::uuid end) with =,
    daterange(de, ate, '[]') with &&)
);
-- Mês fechado aponta para a regra que valeu: regra não muda, encerra e nasce outra.
create function regra_so_encerra() returns trigger language plpgsql as $$
begin
  if old.ate is null and to_jsonb(new) - 'ate' = to_jsonb(old) - 'ate' then return new; end if;
  raise exception 'regra de repasse não pode ser alterada' using errcode = 'restrict_violation';
end $$;
create trigger regra_fixa before update on repasse_regras for each row execute function regra_so_encerra();
select proteger('repasse_regras', 'select, insert, update');

create table repasse_ajustes (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  profissional_id uuid not null,
  mes date not null check (extract(day from mes) = 1),
  valor bigint not null check (valor <> 0),
  motivo text not null check (length(motivo) between 5 and 300),
  -- Quando o ajuste veio de um pagamento estornado depois do mês fechado.
  producao_id uuid,
  criado_por uuid not null,
  criado_em timestamptz not null default now(),
  primary key (clinica_id, id),
  foreign key (clinica_id, profissional_id) references profissionais,
  foreign key (clinica_id, producao_id) references producao
);
create index ajustes_do_mes on repasse_ajustes (clinica_id, mes);
create unique index ajuste_do_estorno on repasse_ajustes (clinica_id, producao_id) where producao_id is not null;
select proteger('repasse_ajustes', 'select, insert');

create table repasse_fechamentos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  profissional_id uuid not null,
  mes date not null check (extract(day from mes) = 1),
  total bigint not null,
  resumo jsonb not null,
  resumo_hash bytea not null,
  fechado_por uuid not null,
  fechado_em timestamptz not null default now(),
  primary key (clinica_id, id),
  unique (clinica_id, mes, profissional_id),
  foreign key (clinica_id, profissional_id) references profissionais
);
create trigger fechamento_fixo before update or delete on repasse_fechamentos for each row execute function nao_muda();
select proteger('repasse_fechamentos', 'select, insert');
alter table producao add foreign key (clinica_id, fechamento_id) references repasse_fechamentos;

-- Cada linha como estava na hora de fechar, também as que ainda não tinham entrado.
create table repasse_linhas (
  clinica_id uuid not null,
  fechamento_id uuid not null,
  dia date not null,
  producao_id uuid not null,
  situacao text not null check (situacao in ('recebido','aguarda','glosa')),
  valor bigint not null,
  desconto bigint not null,
  taxa bigint not null,
  regra_id uuid not null,
  repasse bigint not null,
  retido bigint not null,
  primary key (clinica_id, fechamento_id, dia, producao_id),
  foreign key (clinica_id, fechamento_id) references repasse_fechamentos,
  foreign key (clinica_id, producao_id) references producao,
  foreign key (clinica_id, regra_id) references repasse_regras
);
create index linhas_da_producao on repasse_linhas (clinica_id, producao_id);
create trigger linha_fixa before update or delete on repasse_linhas for each row execute function nao_muda();
select proteger('repasse_linhas', 'select, insert');

-- Fechar o mês e mexer no que entra na conta passam por uma fila, uma clínica por vez. Sem ela, um pagamento
-- confirmado no meio do fechamento ficaria num mês já fechado, fora da conta para sempre.
create function fila_do_repasse(p_clinica uuid) returns void language sql volatile as $$
  select pg_advisory_xact_lock(hashtextextended('repasse ' || p_clinica, 0))
$$;
create function entra_na_fila_do_repasse() returns trigger language plpgsql as $$
begin
  perform fila_do_repasse(clinica_atual());
  return null;
end $$;
-- Antes de travar qualquer linha: na ordem contrária, quem fecha e quem confirma esperariam um pelo outro.
create trigger fila before insert or update on producao for each statement execute function entra_na_fila_do_repasse();
create trigger fila before insert or update on repasse_regras for each statement execute function entra_na_fila_do_repasse();
create trigger fila before insert on repasse_ajustes for each statement execute function entra_na_fila_do_repasse();

-- O próprio mês, ou o primeiro ainda aberto depois dele.
create function mes_aberto(p_clinica uuid, p_dia date) returns date language plpgsql volatile as $$
declare m date := date_trunc('month', p_dia)::date;
begin
  while exists (select 1 from repasse_fechamentos f where f.clinica_id = p_clinica and f.mes = m) loop
    m := (m + interval '1 month')::date;
  end loop;
  return m;
end $$;

-- Linha já repassada não muda. A de valor fixo ainda aceita o que é do pagamento, porque ele não mexe no repasse.
create function producao_no_mes() returns trigger language plpgsql as $$
declare pagamento text[] := '{situacao,recebido_em,taxa,lancamento_id,explicacao,versao}';
begin
  if tg_op = 'UPDATE' and old.fechamento_id is not null then
    if old.repasse_fixo and new.situacao <> 'cancelado' and to_jsonb(new) - pagamento = to_jsonb(old) - pagamento then
      return new;
    end if;
    raise exception 'esta linha já foi repassada' using errcode = 'restrict_violation', constraint = 'mes_fechado';
  end if;
  if tg_op = 'INSERT' or (old.dia, old.recebido_em) is distinct from (new.dia, new.recebido_em) then
    new.mes := mes_aberto(new.clinica_id, greatest(new.dia, new.recebido_em));
  end if;
  if tg_op = 'INSERT' or (old.dia, old.profissional_id, old.procedimento_id, old.convenio_id)
      is distinct from (new.dia, new.profissional_id, new.procedimento_id, new.convenio_id) then
    new.mes_feito := mes_aberto(new.clinica_id, new.dia);
  end if;
  return new;
end $$;
create trigger mes_da_producao before insert or update on producao for each row execute function producao_no_mes();

create function ajuste_no_mes_aberto() returns trigger language plpgsql as $$
begin
  if mes_aberto(new.clinica_id, new.mes) <> new.mes then
    raise exception 'este mês já foi fechado' using errcode = 'restrict_violation', constraint = 'mes_fechado';
  end if;
  return new;
end $$;
create trigger ajuste_so_aberto before insert on repasse_ajustes for each row execute function ajuste_no_mes_aberto();

create table metas (
  clinica_id uuid not null references clinicas,
  mes date not null check (extract(day from mes) = 1),
  valor bigint not null check (valor > 0),
  versao int not null default 1,
  primary key (clinica_id, mes)
);
select proteger('metas');
