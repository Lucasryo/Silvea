-- A guia do convênio preenchida com o que a clínica já tem, e o imposto que o convênio retém lançado à parte.
-- Campos do Padrão TISS, Componente de Conteúdo e Estrutura 202511, da ANS. Contrato em docs/API-GESTAO.md.

-- 1. O que a guia pede do convênio. Tudo escrito pela clínica, como está no contrato dela.
alter table convenios
  add registro_ans text check (registro_ans ~ '^\d{6}$'),
  -- O código da clínica na operadora.
  add codigo_na_operadora text check (length(codigo_na_operadora) between 1 and 14),
  -- Como este convênio chama a consulta de quem já veio antes. Vazio, a guia sai em branco e a tela pergunta.
  add tipo_consulta text check (tipo_consulta in ('1','2','3','4')),
  -- O que o convênio desconta na fonte: [{"nome": "ISS", "por": 200}], em centésimos de por cento. Quem informa é a clínica.
  add retencoes jsonb not null default '[]' check (jsonb_typeof(retencoes) = 'array' and jsonb_array_length(retencoes) <= 8);

alter table convenio_servicos
  -- A tabela do código: 22 é a TUSS.
  add tabela text check (tabela ~ '^[0-9A-Z]{2}$'),
  -- Que guia este serviço pede: a de consulta, ou a de serviço com o tipo de atendimento. Vazio, decide o nome do serviço.
  add guia text check (guia in ('consulta','01','02','03','04','13','23'));

-- 2. A ocupação de quem atende (CBO), que toda guia pede.
create table guia_profissionais (
  clinica_id uuid not null references clinicas,
  profissional_id uuid not null,
  cbo text check (cbo ~ '^\d{6}$'),
  versao int not null default 1,
  primary key (clinica_id, profissional_id),
  foreign key (clinica_id, profissional_id) references profissionais
);
select proteger('guia_profissionais');
select captura('guia_profissionais', '{profissional_id}');

-- 3. A guia: o número dela e o que alguém escreveu por cima. O resto sai sempre da ficha, da agenda e do convênio.
alter table numeradores drop constraint numeradores_serie_check,
  add constraint numeradores_serie_check check (serie ~ '^(recibo:\d{4}|nota:\d:\d{1,5}|guia)$');
create table guias (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  numero bigint not null,
  -- A visita, quando a guia é a dela: o número é o mesmo antes e depois da consulta. O que foi lançado à mão usa a linha.
  compromisso_id uuid,
  producao_id uuid,
  -- O que vale só nesta guia, pelo número do campo.
  campos jsonb not null default '{}' check (jsonb_typeof(campos) = 'object' and pg_column_size(campos) < 8000),
  digitada_em timestamptz,
  digitada_por uuid,
  versao int not null default 1,
  criada_em timestamptz not null default now(),
  primary key (clinica_id, id),
  foreign key (clinica_id, compromisso_id) references compromissos,
  foreign key (clinica_id, producao_id) references producao,
  constraint uma_guia_por_visita unique (clinica_id, compromisso_id),
  constraint uma_guia_por_linha unique (clinica_id, producao_id),
  constraint guia_de_uma_coisa check ((compromisso_id is null) <> (producao_id is null)),
  constraint digitada_por_alguem check ((digitada_em is null) = (digitada_por is null))
);
select proteger('guias', 'select, insert, update');
-- Ver a guia já dá o número dela, e isso não é passo de ninguém. O que se escreve nela volta.
select captura('guias', p_quando => 'update');
create function guia_nasce() returns trigger language plpgsql security definer set search_path = public, pg_temp as $$
begin
  new.numero := proximo_numero(new.clinica_id, 'guia');
  return new;
end $$;
create trigger guia_nasce before insert on guias for each row execute function guia_nasce();

-- 4. O imposto retido. O que caiu na conta é o pagamento; cada imposto é outra parte dele (`parte_de`), e sai no mesmo dia
-- em `retido_em`, a saída. Assim o depósito casa com o extrato, e a base de quem atendeu continua inteira.
alter table lancamentos add retido_em uuid,
  add foreign key (clinica_id, retido_em) references lancamentos (clinica_id, id);
create function retido_sai() returns trigger language plpgsql as $$
begin
  update lancamentos set situacao = 'cancelado', cancelado_em = new.cancelado_em, cancelado_por = new.cancelado_por,
      cancelado_motivo = new.cancelado_motivo, versao = versao + 1
    where clinica_id = new.clinica_id and id = new.retido_em and situacao = 'confirmado';
  return null;
end $$;
create trigger retido_sai after update of situacao on lancamentos for each row
  when (new.retido_em is not null and old.situacao = 'confirmado' and new.situacao = 'cancelado' and not desfazendo() and not juntando())
  execute function retido_sai();
