-- Módulos por especialidade: arcada em 3D e infusão. Nascem desligados.

-- A boca do paciente e o plano, na forma que a tela da arcada usa. Cada mudança vira uma versão.
-- dentes: {"46": {"f": {"O": "carie"}, "nota": ...}}. plano: [{"id", "n": 46, "k": "rest", "fora": false}].
create table arcadas (
  clinica_id uuid not null,
  paciente_id uuid not null,
  dentes jsonb not null default '{}' check (jsonb_typeof(dentes) = 'object'),
  plano jsonb not null default '[]' check (jsonb_typeof(plano) = 'array'),
  orcamento_id uuid,
  mudada_por uuid not null,
  mudada_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, paciente_id),
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, orcamento_id) references orcamentos
);
select proteger('arcadas', 'select, insert, update');
create table arcada_versoes (
  clinica_id uuid not null,
  paciente_id uuid not null,
  versao int not null,
  dentes jsonb not null,
  plano jsonb not null,
  usuario_id uuid not null,
  quando timestamptz not null default now(),
  primary key (clinica_id, paciente_id, versao),
  foreign key (clinica_id, paciente_id) references arcadas
);
create trigger arcada_versao_fixa before update or delete on arcada_versoes for each row execute function nao_muda();
select proteger('arcada_versoes', 'select, insert');

create table infusoes (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  paciente_id uuid not null,
  profissional_id uuid not null,
  compromisso_id uuid,
  situacao text not null default 'rascunho' check (situacao in ('rascunho','assinada','em_curso','encerrada','suspensa')),
  indicacao text not null default '' check (length(indicacao) <= 500),
  orientacao text not null default '' check (length(orientacao) <= 1000),
  -- Quando a primeira bolsa deve começar. As outras seguem na ordem da lista.
  inicio timestamptz,
  -- [{id, medicamento_id, medicamento, dose, diluente, volume_ml, minutos, via, se_necessario, espera_min, observacao}]
  itens jsonb not null default '[]' check (jsonb_typeof(itens) = 'array'),
  -- O que quem assinou viu, com a justificativa que escreveu.
  avisos_vistos jsonb not null default '[]' check (jsonb_typeof(avisos_vistos) = 'array'),
  assinada_em timestamptz,
  assinada_por uuid,
  resumo_hash bytea,
  poltrona smallint check (poltrona between 1 and 200),
  -- Fim da folha, encerrada ou suspensa.
  encerrada_em timestamptz,
  encerrada_por uuid,
  suspensa_motivo text check (length(suspensa_motivo) between 3 and 500),
  versao int not null default 1,
  criada_em timestamptz not null default now(),
  primary key (clinica_id, id),
  check (situacao = 'rascunho' or (assinada_em is not null and assinada_por is not null and resumo_hash is not null)),
  check ((situacao in ('encerrada','suspensa')) = (encerrada_em is not null and encerrada_por is not null)),
  check ((situacao = 'suspensa') = (suspensa_motivo is not null)),
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, profissional_id) references profissionais,
  foreign key (clinica_id, compromisso_id) references compromissos
);
create index infusoes_abertas on infusoes (clinica_id, assinada_em, id) where situacao in ('assinada','em_curso');
create index infusoes_do_paciente on infusoes (clinica_id, paciente_id, criada_em desc, id desc);
create unique index poltrona_ocupada on infusoes (clinica_id, poltrona) where poltrona is not null and situacao in ('assinada','em_curso');

-- Assinada só anda para a frente. O que foi prescrito, a orientação e os avisos vistos não mudam mais.
create function infusao_fixa() returns trigger language plpgsql as $$
declare livres text[] := '{situacao,poltrona,encerrada_em,encerrada_por,suspensa_motivo,versao}';
begin
  if tg_op = 'UPDATE' and old.situacao in ('assinada','em_curso')
     and (new.situacao = old.situacao or new.situacao in ('em_curso','encerrada','suspensa'))
     and to_jsonb(new) - livres = to_jsonb(old) - livres then
    return new;
  end if;
  raise exception 'folha assinada não pode ser alterada' using errcode = 'restrict_violation';
end $$;
create trigger infusao_assinada before update or delete on infusoes for each row
  when (old.situacao <> 'rascunho') execute function infusao_fixa();
select proteger('infusoes', 'select, insert, update');

-- Um registro por item. Errou, a linha nova aponta para a errada (corrige) e diz o que estava errado (correcao):
-- a antiga continua lá, e vale a que ninguém corrigiu.
create table checagens (
  clinica_id uuid not null,
  id uuid not null,
  infusao_id uuid not null,
  item_id uuid not null,
  tipo text not null check (tipo in ('feito','nao_feito')),
  hora timestamptz not null,
  motivo text check (length(motivo) between 3 and 500),
  corrige uuid,
  correcao text check (length(correcao) between 3 and 500),
  usuario_id uuid not null,
  registrada_em timestamptz not null default now(),
  primary key (clinica_id, id),
  check (tipo = 'feito' or motivo is not null),
  check ((corrige is null) = (correcao is null)),
  check (hora <= registrada_em + interval '1 minute'),
  unique (clinica_id, infusao_id, item_id, id),
  foreign key (clinica_id, infusao_id) references infusoes,
  constraint corrige_daqui foreign key (clinica_id, infusao_id, item_id, corrige) references checagens (clinica_id, infusao_id, item_id, id),
  foreign key (clinica_id, usuario_id) references usuarios
);
-- Duas pessoas tocando em "feito" ao mesmo tempo: a segunda é avisada, e não vira dose repetida.
create unique index checagem_unica on checagens (clinica_id, infusao_id, item_id) where corrige is null;
create unique index correcao_unica on checagens (clinica_id, corrige) where corrige is not null;
create trigger checagem_fixa before update or delete on checagens for each row execute function nao_muda();

-- Quem prescreve não checa. Vale porque são duas pessoas. Trava a folha: espera quem estiver encerrando, e a
-- primeira checagem põe a folha em curso.
create function duas_pessoas() returns trigger language plpgsql as $$
declare i infusoes;
begin
  select * into i from infusoes where clinica_id = new.clinica_id and id = new.infusao_id
    for no key update;
  if i.situacao is null or i.situacao not in ('assinada','em_curso') then
    raise exception 'folha fechada para checagem' using errcode = 'check_violation', constraint = 'folha_fechada';
  end if;
  if new.usuario_id = i.assinada_por
     or new.usuario_id = (select p.usuario_id from profissionais p where p.clinica_id = i.clinica_id and p.id = i.profissional_id) then
    raise exception 'quem prescreveu não checa' using errcode = 'check_violation', constraint = 'duas_pessoas';
  end if;
  if not i.itens @> jsonb_build_array(jsonb_build_object('id', new.item_id)) then
    raise exception 'item não é desta folha' using errcode = 'check_violation', constraint = 'item_de_outra_folha';
  end if;
  if i.situacao = 'assinada' then
    update infusoes set situacao = 'em_curso', versao = versao + 1 where clinica_id = i.clinica_id and id = i.id;
  end if;
  return new;
end $$;
create trigger checagem_de_outra_pessoa before insert on checagens for each row execute function duas_pessoas();
select proteger('checagens', 'select, insert');
