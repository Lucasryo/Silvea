-- Exame de imagem: do aparelho ao prontuário certo. A Ponte, no computador da clínica, recebe do ultrassom, do raio-x
-- e do PACS e entrega aqui. Contrato em docs/API-IMAGENS.md. A regra que vale em tudo: imagem sem dono certo espera
-- alguém dizer de quem é. O sistema nunca adivinha.

-- ---------------------------------------------------------------------------------------------------------
-- 1. A Ponte
-- ---------------------------------------------------------------------------------------------------------
create table pontes (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  maquina text not null check (length(maquina) between 1 and 120),
  programa text not null check (length(programa) between 1 and 40),
  -- Da chave fica só o resumo. Cortou, deixa de valer no pedido seguinte.
  resumo bytea not null check (length(resumo) = 32),
  pareada_em timestamptz not null default now(),
  pareada_por uuid not null,
  vista_em timestamptz,
  fila int not null default 0 check (fila >= 0),
  mais_velha_em timestamptz,
  escuta jsonb not null default '{}' check (jsonb_typeof(escuta) = 'object'),
  cortada_em timestamptz,
  cortada_por uuid,
  primary key (clinica_id, id),
  check (num_nonnulls(cortada_em, cortada_por) in (0, 2)),
  foreign key (clinica_id, pareada_por) references usuarios,
  foreign key (clinica_id, cortada_por) references usuarios
) with (fillfactor = 80);
create unique index ponte_pelo_resumo on pontes (clinica_id, resumo);
select proteger('pontes', 'select, insert, update');
create function ponte_fixa() returns trigger language plpgsql as $$
begin
  if old.cortada_em is not null or new.resumo <> old.resumo or new.id <> old.id then
    raise exception 'chave cortada não volta' using errcode = 'restrict_violation', constraint = 'ponte_cortada', table = tg_table_name;
  end if;
  return new;
end $$;
create trigger fixa before update on pontes for each row execute function ponte_fixa();

-- Oito letras que valem dez minutos e uma vez só.
create table ponte_codigos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  resumo bytea not null check (length(resumo) = 32),
  criado_por uuid not null,
  criado_em timestamptz not null default now(),
  expira_em timestamptz not null,
  usado_em timestamptz,
  ponte_id uuid,
  primary key (clinica_id, id),
  foreign key (clinica_id, criado_por) references usuarios,
  foreign key (clinica_id, ponte_id) references pontes
);
create index codigo_pelo_resumo on ponte_codigos (clinica_id, resumo);
select proteger('ponte_codigos');

create table imagem_ajustes (
  clinica_id uuid primary key references clinicas,
  ae text not null default 'SILVEA' check (ae ~ '^[A-Z0-9_-]{1,16}$'),
  porta int not null default 11112 check (porta between 1 and 65535),
  guarda_dias int not null default 30 check (guarda_dias between 0 and 3650),
  versao int not null default 1
);
select proteger('imagem_ajustes');

-- O aparelho que bateu na Ponte aparece aqui sozinho, e só entrega depois que alguém da clínica o aceita.
create table imagem_aparelhos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  ae text not null check (length(ae) between 1 and 16),
  -- Nulo aceita o aparelho de qualquer endereço da rede.
  ip text check (length(ip) between 3 and 45),
  nome text not null check (length(nome) between 2 and 60),
  modalidade text check (modalidade ~ '^[A-Z]{2,4}$'),
  sala_id uuid,
  situacao text not null default 'esperando' check (situacao in ('esperando','aceito','recusado')),
  visto_em timestamptz,
  visto_ip text check (length(visto_ip) <= 45),
  recebidos bigint not null default 0,
  erro text check (length(erro) <= 300),
  criado_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  foreign key (clinica_id, sala_id) references salas
) with (fillfactor = 80);
create unique index aparelho_pelo_ae on imagem_aparelhos (clinica_id, ae);
select proteger('imagem_aparelhos');

create table imagem_pacs (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  nome text not null check (length(nome) between 2 and 60),
  ae text not null check (length(ae) between 1 and 16),
  endereco text not null check (length(endereco) between 1 and 253),
  porta int not null check (porta between 1 and 65535),
  certo boolean,
  erro text check (length(erro) <= 300),
  visto_em timestamptz,
  criado_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id)
);
select proteger('imagem_pacs');

create table imagem_pastas (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  caminho text not null check (length(caminho) between 2 and 400),
  modalidade text check (modalidade ~ '^[A-Z]{2,4}$'),
  criado_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id)
);
select proteger('imagem_pastas');

-- "Testar" na tela vira um pedido que a Ponte leva na batida seguinte e responde em palavras.
create table ponte_pedidos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  tipo text not null check (tipo in ('testar_aparelho','testar_pacs')),
  alvo_id uuid not null,
  pedido_por uuid not null,
  pedido_em timestamptz not null default now(),
  respondido_em timestamptz,
  certo boolean,
  texto text check (length(texto) <= 500),
  primary key (clinica_id, id),
  check (num_nonnulls(respondido_em, certo, texto) in (0, 3)),
  foreign key (clinica_id, pedido_por) references usuarios
);
create index pedidos_da_ponte on ponte_pedidos (clinica_id, pedido_em) where respondido_em is null;
select proteger('ponte_pedidos');

-- ---------------------------------------------------------------------------------------------------------
-- 2. Pedido de exame de imagem: é a linha da lista de trabalho
-- ---------------------------------------------------------------------------------------------------------
create table imagem_pedidos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  paciente_id uuid not null,
  atendimento_id uuid,
  profissional_id uuid,
  modalidade text not null check (modalidade ~ '^[A-Z]{2,4}$'),
  descricao text not null check (length(descricao) between 2 and 64),
  -- O que se quer saber. É do prontuário: não vai para o aparelho nem para o histórico.
  indicacao text check (length(indicacao) between 1 and 500),
  comeca_em timestamptz not null default now(),
  -- O número que o aparelho devolve dentro da imagem. É por ele que ela acha o caminho de volta.
  acesso text collate "C" not null check (acesso ~ '^[A-Z0-9]{8,16}$'),
  estudo_uid text collate "C" not null check (estudo_uid ~ '^[0-9.]{5,64}$'),
  cancelado_em timestamptz,
  feita_por uuid not null,
  criada_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, atendimento_id) references atendimentos,
  foreign key (clinica_id, profissional_id) references profissionais,
  foreign key (clinica_id, feita_por) references usuarios
);
create unique index imagem_pedido_pelo_acesso on imagem_pedidos (clinica_id, acesso);
create unique index imagem_pedido_pelo_estudo on imagem_pedidos (clinica_id, estudo_uid);
create index imagem_pedidos_do_paciente on imagem_pedidos (clinica_id, paciente_id, criada_em desc);
create index imagem_pedidos_do_dia on imagem_pedidos (clinica_id, comeca_em) where cancelado_em is null;
create index imagem_pedidos_do_atendimento on imagem_pedidos (clinica_id, atendimento_id) where atendimento_id is not null;
select proteger('imagem_pedidos');

-- ---------------------------------------------------------------------------------------------------------
-- 3. O que chegou
-- ---------------------------------------------------------------------------------------------------------
create table estudos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  uid text collate "C" not null check (length(uid) between 1 and 200),
  -- Quem o aparelho diz que é, em letra simples. O mesmo estudo com outro nome dentro é outro estudo: a pessoa
  -- seguinte entrou sem ninguém fechar a anterior.
  dele text collate "C" not null check (length(dele) <= 400),
  dito jsonb not null default '{}' check (jsonb_typeof(dito) = 'object'),
  origem text not null check (origem in ('dicom','pasta')),
  modalidade text check (length(modalidade) <= 16),
  descricao text check (length(descricao) <= 160),
  aparelho text check (length(aparelho) <= 64),
  feito_em timestamptz not null,
  chegou_em timestamptz not null default now(),
  ultima_em timestamptz not null default now(),
  -- Sem dono, espera em "Chegou sem dono".
  paciente_id uuid,
  pedido_id uuid,
  casou text check (casou in ('sozinho','pessoa')),
  casado_em timestamptz,
  casado_por uuid,
  -- Por que não casou sozinho, quando havia um número nosso dentro.
  duvida text check (length(duvida) <= 200),
  tirado_em timestamptz,
  tirado_por uuid,
  tirado_motivo text check (length(tirado_motivo) between 3 and 300),
  versao int not null default 1,
  primary key (clinica_id, id),
  check ((paciente_id is null) = (casou is null)),
  check (casou is distinct from 'pessoa' or casado_por is not null),
  check (num_nonnulls(tirado_em, tirado_por, tirado_motivo) in (0, 3)),
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, pedido_id) references imagem_pedidos,
  foreign key (clinica_id, casado_por) references usuarios,
  foreign key (clinica_id, tirado_por) references usuarios
) with (fillfactor = 80);
create unique index estudo_pelo_uid on estudos (clinica_id, md5(uid), md5(dele));
create index estudos_do_paciente on estudos (clinica_id, paciente_id, feito_em desc, id desc) where paciente_id is not null;
create index estudos_sem_dono on estudos (clinica_id, chegou_em desc, id desc) where paciente_id is null and tirado_em is null;
create index estudos_do_pedido on estudos (clinica_id, pedido_id) where pedido_id is not null;
select proteger('estudos', 'select, insert, update');

create table estudo_series (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  estudo_id uuid not null,
  uid text collate "C" not null check (length(uid) between 1 and 200),
  numero int,
  modalidade text check (length(modalidade) <= 16),
  descricao text check (length(descricao) <= 160),
  criada_em timestamptz not null default now(),
  primary key (clinica_id, id),
  foreign key (clinica_id, estudo_id) references estudos
);
create unique index serie_pelo_uid on estudo_series (clinica_id, estudo_id, md5(uid));
select proteger('estudo_series', 'select, insert');

create table estudo_instancias (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  estudo_id uuid,
  serie_id uuid,
  uid text collate "C" check (length(uid) between 1 and 200),
  numero int,
  situacao text not null default 'subindo' check (situacao in ('subindo','pronto')),
  -- O que o conteúdo diz que é, nunca o que veio escrito no pedido.
  formato text check (formato in ('dicom','pdf','jpg','png')),
  tamanho bigint check (tamanho between 1 and 536870912),
  pedacos int check (pedacos between 1 and 1024),
  sha256 bytea check (length(sha256) = 32),
  nome text check (length(nome) <= 200),
  quadros int not null default 1 check (quadros between 1 and 100000),
  -- O que o visor precisa saber para desenhar sem ler o arquivo inteiro: tamanho, janela, escala e onde está cada quadro.
  dados jsonb not null default '{}' check (jsonb_typeof(dados) = 'object'),
  chegou_em timestamptz not null default now(),
  primary key (clinica_id, id),
  check (situacao = 'subindo' or num_nonnulls(estudo_id, serie_id, formato, tamanho, pedacos, sha256) = 6),
  foreign key (clinica_id, estudo_id) references estudos,
  foreign key (clinica_id, serie_id) references estudo_series
);
create unique index instancia_pelo_sha on estudo_instancias (clinica_id, sha256) where situacao = 'pronto';
create index instancias_do_estudo on estudo_instancias (clinica_id, estudo_id) where situacao = 'pronto';
create index instancias_pela_metade on estudo_instancias (clinica_id, chegou_em) where situacao = 'subindo';
create index instancias_no_espaco on estudo_instancias (clinica_id) include (tamanho) where situacao = 'pronto';
select proteger('estudo_instancias', 'select, insert, update');
create function instancia_fixa() returns trigger language plpgsql as $$
begin
  raise exception 'imagem recebida não pode ser trocada' using errcode = 'restrict_violation';
end $$;
create trigger fixa before update on estudo_instancias for each row when (old.situacao = 'pronto') execute function instancia_fixa();

-- Os bytes, em pedaços de meio mega, pelos mesmos motivos dos anexos: uma cópia de segurança só, a mesma separação
-- entre clínicas e nenhum serviço a mais. Imagem crua aperta bem, e o banco aperta sozinho com lz4.
create table estudo_pedacos (
  clinica_id uuid not null,
  instancia_id uuid not null,
  n int not null check (n >= 0),
  bytes bytea not null check (octet_length(bytes) between 1 and 1048576),
  primary key (clinica_id, instancia_id, n),
  foreign key (clinica_id, instancia_id) references estudo_instancias on delete cascade
);
do $$ begin
  alter table estudo_pedacos alter column bytes set compression lz4;
exception when feature_not_supported or invalid_parameter_value then null;
end $$;
create function pedaco_de_imagem() returns trigger language plpgsql as $$
declare l record;
begin
  l := case when tg_op = 'DELETE' then old else new end;
  if tg_op <> 'UPDATE' and not exists (select 1 from estudo_instancias a where a.clinica_id = l.clinica_id
        and a.id = l.instancia_id and a.situacao <> 'subindo') then
    return l;
  end if;
  raise exception 'imagem recebida não pode ser trocada' using errcode = 'restrict_violation';
end $$;
create trigger pedaco_fixo before insert or update or delete on estudo_pedacos for each row execute function pedaco_de_imagem();
select proteger('estudo_pedacos', 'select, insert');

-- O envio que caiu no meio. É a única coisa que se apaga aqui, e nunca chegou a aparecer para ninguém.
create function tira_imagens_pela_metade(p_esta uuid) returns void language sql security definer set search_path = public, pg_temp as $$
  delete from estudo_instancias where clinica_id = clinica_atual() and situacao = 'subindo' and id in (
    select id from estudo_instancias where clinica_id = clinica_atual() and situacao = 'subindo'
      and (id = p_esta or chegou_em < now() - interval '6 hours') order by id = p_esta desc, chegou_em limit 3 for update skip locked)
$$;
revoke execute on function tira_imagens_pela_metade(uuid) from public;
grant execute on function tira_imagens_pela_metade(uuid) to silvea_app;

-- ---------------------------------------------------------------------------------------------------------
-- 4. Medidas e marcas em cima da imagem
-- ---------------------------------------------------------------------------------------------------------
create table estudo_marcas (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  estudo_id uuid not null,
  instancia_id uuid not null,
  quadro int not null default 0 check (quadro >= 0),
  tipo text not null check (tipo in ('distancia','angulo','elipse','nota')),
  -- Em pontos da imagem, contados do canto de cima à esquerda.
  pontos jsonb not null check (jsonb_typeof(pontos) = 'array' and jsonb_array_length(pontos) between 1 and 4),
  -- O mesmo nome em outra visita é a mesma medida, no tempo.
  nome text check (length(nome) between 1 and 60),
  -- A conta é do servidor, com a escala que o aparelho escreveu. Sem escala, fica nulo.
  valor double precision,
  unidade text check (unidade in ('mm','mm2','graus')),
  -- A média dentro da elipse, lida na tela de quem mediu.
  media double precision,
  desvio double precision,
  feita_por uuid not null,
  criada_em timestamptz not null default now(),
  apagada_em timestamptz,
  versao int not null default 1,
  primary key (clinica_id, id),
  check ((valor is null) = (unidade is null)),
  foreign key (clinica_id, estudo_id) references estudos,
  foreign key (clinica_id, instancia_id) references estudo_instancias,
  foreign key (clinica_id, feita_por) references usuarios
);
create index marcas_do_estudo on estudo_marcas (clinica_id, estudo_id) where apagada_em is null;
select proteger('estudo_marcas');

-- ---------------------------------------------------------------------------------------------------------
-- 5. Como o resto do sistema enxerga isto
-- ---------------------------------------------------------------------------------------------------------
-- Consulta aberta na pessoa errada: o pedido feito nela vai junto, e o exame que respondeu a ele também.
create function imagem_vai_junto() returns trigger language plpgsql as $$
begin
  update estudos e set paciente_id = new.paciente_id, versao = e.versao + 1 from imagem_pedidos p
    where p.clinica_id = new.clinica_id and p.atendimento_id = new.id and e.clinica_id = p.clinica_id and e.pedido_id = p.id
      and e.paciente_id = old.paciente_id;
  update imagem_pedidos set paciente_id = new.paciente_id, versao = versao + 1 where clinica_id = new.clinica_id and atendimento_id = new.id;
  return null;
end $$;
create trigger imagem_vai_junto after update of paciente_id on atendimentos for each row
  when (new.paciente_id is distinct from old.paciente_id and not desfazendo() and not juntando()) execute function imagem_vai_junto();

create function espaco_das_imagens(p_clinica uuid) returns numeric language sql stable as $$
  select coalesce(sum(i.tamanho), 0) from estudo_instancias i where i.clinica_id = p_clinica and i.situacao = 'pronto'
$$;
do $$
declare f text;
begin
  -- Cada função entra na versão que estiver no banco: o que as outras migrações somaram fica.
  f := pg_get_functiondef('usado_do_limite(uuid, text)'::regprocedure);
  execute replace(f, '(coalesce(sum(a.tamanho), 0) + 1048575)', '(coalesce(sum(a.tamanho), 0) + espaco_das_imagens(p_clinica) + 1048575)');
  f := pg_get_functiondef('contas_das_clinicas()'::regprocedure);
  execute replace(f, 'coalesce(sum(a.tamanho), 0)::bigint', '(coalesce(sum(a.tamanho), 0) + espaco_das_imagens(c.id))::bigint');
  f := pg_get_functiondef('alvo_do_historico(text, uuid)'::regprocedure);
  execute regexp_replace(f, 'case p_alvo', $r$case p_alvo
    when 'imagem' then (select paciente_id from estudos where clinica_id = clinica_atual() and id = p_id)$r$, 1, 2);
end $$;

select captura('imagem_ajustes', '{clinica_id}', p_evento => 'aparelho:clinica_id');
select captura('imagem_aparelhos', p_fora => '{visto_em,visto_ip,recebidos,erro}', p_evento => 'aparelho');
select captura('imagem_pacs', p_fora => '{certo,erro,visto_em}', p_evento => 'aparelho');
select captura('imagem_pastas', p_evento => 'aparelho');
select captura('imagem_pedidos', p_evento => 'imagem:paciente_id',
  p_guarda => $$not exists (select 1 from estudos e where e.clinica_id = t.clinica_id and e.pedido_id = t.id)$$);
select captura('estudos', p_fora => '{ultima_em}', p_evento => 'imagem');
select captura('estudo_marcas', p_evento => 'imagem:estudo_id');
select entra_no_paciente(t::regclass) from unnest('{estudos,imagem_pedidos}'::text[]) t;
