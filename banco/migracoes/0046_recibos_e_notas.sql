-- Recibo numerado e nota de serviço no padrão nacional (leiaute 1.02, de 08/12/2026).
-- Depende das fichas (0035) e do desfazer (0030 e 0042).

-- O próximo número de cada série da clínica. Sai dentro da transação de quem pediu: se ela não termina, o número
-- volta, e por isso a série não tem buraco. Quem pede ao mesmo tempo espera o outro terminar.
create table numeradores (
  clinica_id uuid not null references clinicas,
  serie text not null check (serie ~ '^(recibo:\d{4}|nota:\d:\d{1,5})$'),
  ultimo bigint not null check (ultimo > 0),
  primary key (clinica_id, serie)
);
select proteger('numeradores', 'select');
create function proximo_numero(p_clinica uuid, p_serie text) returns bigint language sql volatile
security definer set search_path = public, pg_temp as $$
  insert into numeradores values (p_clinica, p_serie, 1)
  on conflict (clinica_id, serie) do update set ultimo = numeradores.ultimo + 1 returning ultimo
$$;
-- Só os gatilhos daqui pedem número.
revoke execute on function proximo_numero(uuid, text) from public;

-- Recibos ----------------------------------------------------------------------------------------------------------

create table recibos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  -- estorno: a clínica devolveu, e quem recebeu de volta fica com o comprovante.
  tipo text not null check (tipo in ('recibo','estorno')),
  -- O gatilho preenche: ninguém escolhe número.
  ano smallint not null,
  numero int not null check (numero > 0),
  paciente_id uuid,
  pagador text not null check (length(pagador) between 2 and 160),
  pagador_cpf text check (pagador_cpf ~ '^\d{11}$'),
  valor bigint not null check (valor > 0),
  -- O dia do dinheiro, não o do papel: é ele que vai para o imposto de renda.
  pago_em date not null,
  -- O resto do papel, como saiu. A segunda via repete isto, mesmo que o cadastro mude.
  dados jsonb not null check (jsonb_typeof(dados) = 'object'),
  -- O recibo cancelado que este refaz.
  refaz uuid,
  emitido_por uuid not null,
  emitido_em timestamptz not null default now(),
  cancelado_em timestamptz,
  cancelado_por uuid,
  cancelado_motivo text check (length(cancelado_motivo) between 5 and 200),
  versao int not null default 1,
  primary key (clinica_id, id),
  constraint recibo_numero unique (clinica_id, ano, numero),
  check (num_nonnulls(cancelado_em, cancelado_por, cancelado_motivo) in (0, 3)),
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, refaz) references recibos
);
select proteger('recibos', 'select, insert, update');
create index recibos_por_id on recibos (clinica_id, id desc) include (paciente_id);
create index recibos_do_paciente on recibos (clinica_id, paciente_id, pago_em) where paciente_id is not null;

create table recibo_lancamentos (
  clinica_id uuid not null,
  recibo_id uuid not null,
  lancamento_id uuid not null,
  valor bigint not null check (valor > 0),
  -- Sai quando o recibo é cancelado.
  vale boolean not null default true,
  primary key (clinica_id, recibo_id, lancamento_id),
  foreign key (clinica_id, recibo_id) references recibos,
  foreign key (clinica_id, lancamento_id) references lancamentos
);
select proteger('recibo_lancamentos', 'select, insert');
-- Um dinheiro, um recibo valendo.
create unique index ja_tem_recibo on recibo_lancamentos (clinica_id, lancamento_id) where vale;

create function recibo_nasce() returns trigger language plpgsql security definer set search_path = public, pg_temp as $$
begin
  new.ano := extract(year from now() at time zone (select fuso from clinicas where id = new.clinica_id));
  new.numero := proximo_numero(new.clinica_id, 'recibo:' || new.ano);
  return new;
end $$;
create trigger recibo_nasce before insert on recibos for each row execute function recibo_nasce();

-- Recibo dado não muda e não some: só se cancela, uma vez. O paciente muda quando dois cadastros se juntam.
create function recibo_fixo() returns trigger language plpgsql as $$
begin
  if tg_op = 'DELETE' or old.cancelado_em is not null and new.paciente_id is not distinct from old.paciente_id
     or (to_jsonb(new) - '{cancelado_em,cancelado_por,cancelado_motivo,versao,paciente_id}'::text[])
        is distinct from (to_jsonb(old) - '{cancelado_em,cancelado_por,cancelado_motivo,versao,paciente_id}'::text[]) then
    raise exception 'recibo dado não muda' using errcode = 'restrict_violation', constraint = 'recibo_fixo';
  end if;
  return new;
end $$;
create trigger recibo_fixo before update or delete on recibos for each row execute function recibo_fixo();
create function recibo_solta() returns trigger language plpgsql security definer set search_path = public, pg_temp as $$
begin
  update recibo_lancamentos set vale = false where clinica_id = new.clinica_id and recibo_id = new.id;
  return null;
end $$;
create trigger recibo_solta after update of cancelado_em on recibos for each row
  when (old.cancelado_em is null and new.cancelado_em is not null) execute function recibo_solta();

-- Notas de serviço -------------------------------------------------------------------------------------------------

-- O que o contador responde uma vez. CNPJ, inscrição e município vêm da ficha da clínica.
create table nota_config (
  clinica_id uuid primary key references clinicas,
  -- 1 é de verdade, 2 é o ambiente de teste do governo.
  ambiente smallint not null default 2 check (ambiente in (1, 2)),
  -- 1 a 49999 é a faixa de quem emite com sistema próprio.
  serie int not null default 1 check (serie between 1 and 49999),
  simples text not null check (simples in ('nao','mei','me_epp')),
  -- 1: tudo pelo Simples. 2: só o ISS por fora. 3: tudo por fora.
  simples_apuracao smallint check (simples_apuracao in (1, 2, 3)),
  regime_especial smallint not null default 0 check (regime_especial in (0, 1, 2, 3, 4, 5, 6, 9)),
  -- Lista nacional, item 4: "040303" é clínica.
  servico text not null check (servico ~ '^04\d{4}$'),
  servico_municipal text check (servico_municipal ~ '^\d{3}$' and servico_municipal <> '000'),
  -- Centésimos de por cento: 200 é 2%. Só quando o município não tem a alíquota dele no sistema nacional.
  aliquota int check (aliquota between 0 and 500),
  -- Carga aproximada (Lei 12.741/2012), que o contador informa. No Simples, a soma vai em `tributos_federais`.
  tributos_federais int not null default 0 check (tributos_federais between 0 and 9999),
  tributos_estaduais int not null default 0 check (tributos_estaduais between 0 and 9999),
  tributos_municipais int not null default 0 check (tributos_municipais between 0 and 9999),
  -- O sistema nacional recusa a inscrição municipal de quem não está no cadastro dele.
  leva_inscricao boolean not null default false,
  descricao text check (length(descricao) <= 500),
  versao int not null default 1,
  check ((simples = 'me_epp') = (simples_apuracao is not null)),
  check (simples <> 'mei' or (regime_especial = 0 and servico_municipal is null and aliquota is null)),
  check (regime_especial = 0 or (aliquota is null and simples_apuracao is distinct from 1))
);
select proteger('nota_config', 'select, insert, update');

create table notas (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  situacao text not null default 'rascunho'
    check (situacao in ('rascunho','na_fila','emitida','recusada','cancelada','substituida')),
  -- Nasce quando a nota vai para a fila pela primeira vez, e fica com ela até o fim.
  ambiente smallint,
  serie int,
  numero bigint,
  paciente_id uuid,
  -- {nome, documento, email, telefone, endereco: {ibge, cep, rua, numero, complemento, bairro}}
  tomador jsonb not null check (jsonb_typeof(tomador) = 'object'),
  valor bigint not null check (valor > 0),
  competencia date not null,
  descricao text not null check (length(descricao) between 3 and 2000),
  -- A nota emitida que esta troca, com o motivo do padrão nacional.
  substitui uuid,
  substitui_codigo text check (substitui_codigo in ('01','02','03','04','05','99')),
  -- O que voltou.
  chave text check (chave ~ '^\d{9}[0-9A-Z]{14}\d{22}[0-9A-Z]{4}\d$'),
  numero_nfse text check (length(numero_nfse) <= 20),
  emitida_em timestamptz,
  recusa_codigo text check (length(recusa_codigo) <= 20),
  recusa_texto text check (length(recusa_texto) <= 1000),
  cancelada_em timestamptz,
  cancelada_motivo text check (length(cancelada_motivo) between 5 and 255),
  -- A fila.
  enviando_em timestamptz,
  -- Foi mandada e ninguém sabe se chegou. Até a resposta, ela não sai da fila.
  incerta boolean not null default false,
  tentar_em timestamptz,
  tentativas int not null default 0,
  criada_por uuid not null,
  criada_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  constraint nota_numero unique (clinica_id, ambiente, serie, numero),
  check (num_nonnulls(ambiente, serie, numero) in (0, 3)),
  check (situacao not in ('na_fila','recusada','emitida','substituida') or numero is not null),
  check ((situacao in ('emitida','substituida')) <= (chave is not null and emitida_em is not null)),
  check ((situacao = 'cancelada') = (cancelada_em is not null and cancelada_motivo is not null)),
  check ((substitui is null) = (substitui_codigo is null)),
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, substitui) references notas
);
select proteger('notas', 'select, insert, update');
create index notas_por_id on notas (clinica_id, id desc) include (situacao, paciente_id);
create index notas_do_paciente on notas (clinica_id, paciente_id) where paciente_id is not null;
create index notas_esperando on notas (tentar_em) where situacao = 'na_fila';
-- Uma troca por vez.
create unique index ja_tem_substituta on notas (clinica_id, substitui) where substitui is not null and situacao <> 'cancelada';

create table nota_lancamentos (
  clinica_id uuid not null,
  nota_id uuid not null,
  lancamento_id uuid not null,
  valor bigint not null check (valor > 0),
  vale boolean not null default true,
  primary key (clinica_id, nota_id, lancamento_id),
  foreign key (clinica_id, nota_id) references notas on delete cascade,
  foreign key (clinica_id, lancamento_id) references lancamentos
);
select proteger('nota_lancamentos', 'select, insert');
create unique index ja_tem_nota on nota_lancamentos (clinica_id, lancamento_id) where vale;

-- O arquivo que foi e o que voltou, à parte para a lista nunca carregar.
create table nota_arquivos (
  clinica_id uuid not null,
  nota_id uuid not null,
  tipo text not null check (tipo in ('dps','nfse','pedido_cancelamento','cancelamento')),
  xml text not null check (length(xml) between 20 and 400000),
  em timestamptz not null default now(),
  primary key (clinica_id, nota_id, tipo),
  foreign key (clinica_id, nota_id) references notas on delete cascade
);
select proteger('nota_arquivos', 'select, insert, update');

-- O caminho da nota. O governo é quem emite e cancela: aqui só se anota o que ele respondeu.
create function nota_anda() returns trigger language plpgsql security definer set search_path = public, pg_temp as $$
declare
  livres text[] := '{situacao,versao,enviando_em,incerta,tentar_em,tentativas,paciente_id,chave,numero_nfse,emitida_em,recusa_codigo,recusa_texto,cancelada_em,cancelada_motivo,ambiente,serie,numero}';
begin
  if new.situacao <> old.situacao and (old.situacao, new.situacao) not in (values
      ('rascunho','na_fila'), ('rascunho','cancelada'), ('na_fila','rascunho'), ('na_fila','emitida'), ('na_fila','recusada'),
      ('na_fila','cancelada'), ('recusada','na_fila'), ('recusada','rascunho'), ('recusada','cancelada'),
      ('emitida','cancelada'), ('emitida','substituida'))
     -- Rascunho jogado fora volta. Nota que o governo cancelou, não.
     and not (old.situacao = 'cancelada' and old.chave is null and new.situacao in ('rascunho','recusada')) then
    raise exception 'a nota não faz esse caminho' using errcode = 'restrict_violation', constraint = 'nota_anda';
  end if;
  if old.numero is not null and (new.ambiente, new.serie, new.numero) is distinct from (old.ambiente, old.serie, old.numero)
     or old.chave is not null and new.chave is distinct from old.chave
     or old.situacao not in ('rascunho','recusada') and (to_jsonb(new) - livres) is distinct from (to_jsonb(old) - livres) then
    raise exception 'nota que saiu não muda' using errcode = 'restrict_violation', constraint = 'nota_fixa';
  end if;
  -- Ninguém tira da fila o que pode já ter chegado ao governo. Só a resposta dele resolve.
  if old.incerta and old.situacao = 'na_fila' and new.situacao in ('rascunho','cancelada') then
    raise exception 'a nota está saindo agora' using errcode = 'restrict_violation', constraint = 'nota_saindo';
  end if;
  if new.situacao = 'na_fila' and old.situacao <> 'na_fila' then
    -- Quem põe na fila monta o arquivo na mesma hora, e marca a hora. Voltar um passo não monta arquivo.
    if new.tentar_em is null or new.tentar_em is not distinct from old.tentar_em then
      raise exception 'nota vai para a fila com o arquivo novo' using errcode = 'restrict_violation', constraint = 'nota_anda';
    end if;
    -- Enquanto era rascunho o pagamento estava solto. Agora ele precisa estar como a nota diz, e fica preso.
    perform 1 from lancamentos x join nota_lancamentos l on l.clinica_id = x.clinica_id and l.lancamento_id = x.id
      where l.clinica_id = new.clinica_id and l.nota_id = new.id order by x.id for update of x;
    if exists (select 1 from nota_lancamentos l join lancamentos x on x.clinica_id = l.clinica_id and x.id = l.lancamento_id
               where l.clinica_id = new.clinica_id and l.nota_id = new.id and (x.situacao <> 'confirmado' or x.valor <> l.valor)) then
      raise exception 'o pagamento mudou' using errcode = 'restrict_violation', constraint = 'pagamento_mudou';
    end if;
  end if;
  if new.situacao = 'na_fila' and new.numero is null then
    select c.ambiente, c.serie into new.ambiente, new.serie from nota_config c where c.clinica_id = new.clinica_id;
    new.numero := proximo_numero(new.clinica_id, 'nota:' || new.ambiente || ':' || new.serie);
  end if;
  return new;
end $$;
create trigger nota_anda before update on notas for each row execute function nota_anda();
create function nota_solta() returns trigger language plpgsql security definer set search_path = public, pg_temp as $$
begin
  update nota_lancamentos set vale = false where clinica_id = new.clinica_id and nota_id = new.id;
  return null;
end $$;
create trigger nota_solta after update of situacao on notas for each row
  when (new.situacao in ('cancelada','substituida') and old.situacao <> new.situacao) execute function nota_solta();

-- O que espera na fila, de todas as clínicas, para quem envia. Só endereços.
create function notas_para_enviar() returns table (clinica_id uuid, nota_id uuid) language sql stable
security definer set search_path = public, pg_temp as $$
  select n.clinica_id, n.id from notas n where n.situacao = 'na_fila' and n.tentar_em <= now() order by n.tentar_em limit 50
$$;
revoke execute on function notas_para_enviar() from public;
grant execute on function notas_para_enviar() to silvea_app;

-- O dinheiro por baixo do papel -----------------------------------------------------------------------------------

-- Recibo e nota só de dinheiro que entrou (ou voltou). A linha fica presa até o papel nascer: ninguém cancela o
-- pagamento no mesmo instante.
create function papel_do_dinheiro() returns trigger language plpgsql as $$
declare s text;
begin
  select situacao into s from lancamentos where id = new.lancamento_id for update;
  if s is distinct from 'confirmado' then
    raise exception 'dinheiro que não entrou não tem papel' using errcode = 'restrict_violation', constraint = 'nao_entrou';
  end if;
  return new;
end $$;
create trigger papel_do_dinheiro before insert on recibo_lancamentos for each row execute function papel_do_dinheiro();
create trigger papel_do_dinheiro before insert on nota_lancamentos for each row execute function papel_do_dinheiro();

-- E o papel segura o dinheiro: enquanto vale, o que está escrito nele não muda por baixo.
create function dinheiro_com_papel() returns trigger language plpgsql as $$
begin
  if exists (select 1 from recibo_lancamentos where lancamento_id = old.id and clinica_id = old.clinica_id and vale) then
    raise exception 'este pagamento tem recibo' using errcode = 'restrict_violation', constraint = 'tem_recibo';
  end if;
  if (new.situacao, new.valor) is distinct from (old.situacao, old.valor) and exists (
      select 1 from nota_lancamentos l join notas n on n.id = l.nota_id and n.clinica_id = l.clinica_id
      where l.lancamento_id = old.id and l.clinica_id = old.clinica_id and l.vale and n.situacao in ('na_fila','emitida')) then
    raise exception 'este pagamento tem nota' using errcode = 'restrict_violation', constraint = 'tem_nota';
  end if;
  return new;
end $$;
create trigger dinheiro_com_papel before update of situacao, valor, forma on lancamentos for each row
  when (old.situacao = 'confirmado' and (new.situacao, new.valor, new.forma) is distinct from (old.situacao, old.valor, old.forma))
  execute function dinheiro_com_papel();

-- Desfazer ---------------------------------------------------------------------------------------------------------

-- Recibo não volta: cancela e refaz. Fica no diário para a história dizer o caminho.
select captura('recibos', p_fora => '{dados}', p_quando => 'insert,update', p_evento => 'recibo');
-- O rascunho some; o que está na fila volta para a mão. O número fica com a nota.
select captura('notas', p_fora => '{ambiente,serie,numero,enviando_em,incerta,tentar_em,tentativas,recusa_codigo,recusa_texto}',
  p_guarda => $$t.situacao in ('rascunho','recusada') and t.numero is null$$, p_evento => 'nota');
select captura('nota_lancamentos', '{nota_id,lancamento_id}');
select captura('nota_config', '{clinica_id}');

create or replace function tabelas_do_paciente() returns table (tabela text, chave text, regra text) language sql immutable as $$
  values ('alergias','id','muda'), ('anexos','id','muda'), ('arcada_versoes','versao','segue'), ('arcadas','paciente_id','uma_so'),
    ('atendimentos','id','muda'), ('autorizacoes','id','muda'), ('avisos_paciente','id','muda'), ('clube_adesoes','id','muda'), ('clube_pessoas','adesao_id','muda'), ('clube_usos','id','segue'), ('compromissos','id','muda'),
    ('consentimentos','id','muda'), ('contatos','id','muda'), ('documentos','id','muda'), ('espera','id','muda'), ('exames','id','muda'),
    ('infusoes','id','muda'), ('lancamentos','id','muda'), ('links','token_hash','muda'), ('mensagens','id','muda'),
    ('notas','id','muda'), ('opinioes','id','muda'), ('orcamentos','id','muda'), ('paciente_palavras','palavra','propria'),
    ('pacientes_ficha','paciente_id','propria'), ('passo_linhas','chave','propria'), ('passos','id','propria'),
    ('producao','id','muda'), ('recados','id','muda'), ('receitas','id','muda'), ('recibos','id','muda'), ('series','id','muda'), ('tarefas','id','muda')
$$;
select tabela_de_paciente('recibos');
select tabela_de_paciente('notas');
