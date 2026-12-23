-- Vigilância em dia: temperatura por turno, ocorrência com ação e conferência, roteiros, papéis que vencem e
-- esterilização com pacote etiquetado. As regras que protegem alguém moram aqui, e não só no servidor.

-- Aparelhos e temperatura ------------------------------------------------------------------------------------------

create table vig_aparelhos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  nome text not null check (length(nome) between 2 and 80),
  onde text check (length(onde) between 1 and 80),
  tipo text not null check (tipo in ('geladeira_vacina','geladeira_medicamento','freezer','ambiente','autoclave','outro')),
  de numeric(4,1) check (de between -99 and 200),
  ate numeric(4,1) check (ate between -99 and 200),
  turnos text[] not null default '{}' check (turnos <@ '{manha,tarde,noite}'),
  -- Geladeira não folga no domingo: quem quer a leitura todo dia diz aqui. Sem isso, só nos dias em que a clínica abre.
  todo_dia boolean not null default false,
  calibrado_ate date,
  revisado_ate date,
  ativo boolean not null default true,
  versao int not null default 1,
  criado_em timestamptz not null default now(),
  primary key (clinica_id, id),
  constraint vig_faixa check ((de is null) = (ate is null) and (de is null or de < ate))
);
create unique index vig_aparelho_nome on vig_aparelhos (clinica_id, sem_acento(nome)) where ativo;
select proteger('vig_aparelhos', 'select, insert, update');

-- O que cada aparelho pediu, e desde quando. Sem isto, mudar os turnos hoje apagaria ou criaria falta no passado.
create table vig_exige (
  clinica_id uuid not null,
  aparelho_id uuid not null,
  desde timestamptz not null default now(),
  turnos text[] not null,
  todo_dia boolean not null,
  ativo boolean not null,
  primary key (clinica_id, aparelho_id, desde),
  foreign key (clinica_id, aparelho_id) references vig_aparelhos on delete cascade
);
select proteger('vig_exige', 'select');
create function vig_anota_exige() returns trigger language plpgsql security definer set search_path = public, pg_temp as $$
begin
  if tg_op = 'UPDATE' and (new.turnos, new.todo_dia, new.ativo) is not distinct from (old.turnos, old.todo_dia, old.ativo) then
    return null;
  end if;
  insert into vig_exige (clinica_id, aparelho_id, desde, turnos, todo_dia, ativo)
    values (new.clinica_id, new.id, case when tg_op = 'INSERT' then new.criado_em else now() end, new.turnos, new.todo_dia, new.ativo)
    on conflict (clinica_id, aparelho_id, desde) do update
      set turnos = excluded.turnos, todo_dia = excluded.todo_dia, ativo = excluded.ativo;
  return null;
end $$;
revoke execute on function vig_anota_exige() from public;
create trigger vig_exigencia after insert or update on vig_aparelhos for each row execute function vig_anota_exige();

create table vig_ocorrencias (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  o_que text not null check (length(o_que) between 3 and 500),
  origem text not null check (origem in ('leitura','lista','ciclo','pessoa')),
  aparelho_id uuid,
  resposta_id uuid,
  item text,
  ciclo_id uuid,
  aberta_em timestamptz not null default now(),
  por uuid not null,
  acao text check (length(acao) between 3 and 1000),
  responsavel_id uuid,
  prazo date,
  conferida_em timestamptz,
  conferida_por uuid,
  como_ficou text check (length(como_ficou) between 3 and 1000),
  versao int not null default 1,
  primary key (clinica_id, id),
  foreign key (clinica_id, aparelho_id) references vig_aparelhos,
  foreign key (clinica_id, por) references usuarios,
  foreign key (clinica_id, responsavel_id) references usuarios,
  foreign key (clinica_id, conferida_por) references usuarios,
  check ((resposta_id is null) = (item is null)),
  constraint vig_fecha_com_tudo check (num_nonnulls(conferida_em, conferida_por, como_ficou) = 0
    or (num_nonnulls(conferida_em, conferida_por, como_ficou) = 3 and acao is not null and responsavel_id is not null))
);
create index vig_ocorrencias_abertas on vig_ocorrencias (clinica_id, aberta_em desc, id desc) where conferida_em is null;
create index vig_ocorrencias_todas on vig_ocorrencias (clinica_id, aberta_em desc, id desc);
create unique index vig_ocorrencia_do_item on vig_ocorrencias (clinica_id, resposta_id, item) where resposta_id is not null;
create unique index vig_ocorrencia_do_ciclo on vig_ocorrencias (clinica_id, ciclo_id) where ciclo_id is not null;
-- Enquanto a primeira não fecha, a geladeira que continua quente não abre outra a cada turno.
create unique index vig_ocorrencia_do_aparelho on vig_ocorrencias (clinica_id, aparelho_id) where origem = 'leitura' and conferida_em is null;
select proteger('vig_ocorrencias', 'select, insert, update');
create trigger vig_ocorrencia_fechada before update on vig_ocorrencias for each row
  when (old.conferida_em is not null and not desfazendo()) execute function nao_muda();

create table vig_leituras (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  aparelho_id uuid not null,
  quando timestamptz not null default now(),
  -- O gatilho preenche o dia, o turno, a faixa que valia e se passou dela.
  dia date not null,
  turno text not null check (turno in ('manha','tarde','noite')),
  atual numeric(4,1) not null check (atual between -99 and 200),
  minima numeric(4,1) check (minima between -99 and 200),
  maxima numeric(4,1) check (maxima between -99 and 200),
  de numeric(4,1),
  ate numeric(4,1),
  fora boolean not null,
  nota text check (length(nota) between 1 and 300),
  corrige uuid,
  motivo text check (length(motivo) between 3 and 300),
  ocorrencia_id uuid,
  por uuid not null,
  primary key (clinica_id, id),
  foreign key (clinica_id, aparelho_id) references vig_aparelhos,
  foreign key (clinica_id, corrige) references vig_leituras,
  foreign key (clinica_id, ocorrencia_id) references vig_ocorrencias,
  foreign key (clinica_id, por) references usuarios,
  constraint vig_minima_e_maxima check (coalesce(minima, atual) <= atual and atual <= coalesce(maxima, atual)),
  constraint vig_corrige_com_motivo check ((corrige is null) = (motivo is null)),
  constraint vig_fora_abre check (not fora or ocorrencia_id is not null)
);
create index vig_leituras_do_turno on vig_leituras (clinica_id, aparelho_id, dia desc, turno, quando desc);
create index vig_leituras_da_ocorrencia on vig_leituras (clinica_id, ocorrencia_id) where ocorrencia_id is not null;
-- Cada leitura tem uma correção só. Errou de novo, corrige a correção.
create unique index vig_ja_corrigida on vig_leituras (clinica_id, corrige) where corrige is not null;
select proteger('vig_leituras', 'select, insert');
create trigger vig_leitura_fixa before update or delete on vig_leituras for each row execute function nao_muda();

create function vig_turno(p_hora time) returns text language sql immutable as $$
  select case when p_hora < '12:00' then 'manha' when p_hora < '18:00' then 'tarde' else 'noite' end
$$;

create function vig_le() returns trigger language plpgsql as $$
declare a vig_aparelhos; velha vig_leituras; hora timestamp; g text; valor numeric; como text;
begin
  select * into a from vig_aparelhos where clinica_id = new.clinica_id and id = new.aparelho_id for update;
  if a.id is null then
    raise exception 'aparelho' using errcode = 'foreign_key_violation', constraint = 'vig_leituras_aparelho_fkey';
  end if;
  if not a.ativo then
    raise exception 'parado' using errcode = 'check_violation', constraint = 'vig_aparelho_parado';
  end if;
  select new.quando at time zone fuso into hora from clinicas where id = new.clinica_id;
  new.dia := hora::date;
  new.turno := vig_turno(hora::time);
  if new.corrige is not null then
    select * into velha from vig_leituras where clinica_id = new.clinica_id and id = new.corrige and aparelho_id = new.aparelho_id;
    if velha.id is null then
      raise exception 'corrige' using errcode = 'foreign_key_violation', constraint = 'vig_leituras_corrige_fkey';
    end if;
    -- A correção vale para o turno da leitura errada, e pela faixa daquela hora.
    new.dia := velha.dia; new.turno := velha.turno; new.de := velha.de; new.ate := velha.ate;
  else
    new.de := a.de; new.ate := a.ate;
  end if;
  new.fora := false; new.ocorrencia_id := null;
  if new.de is null then return new; end if;
  select v, c into valor, como from (values (1, new.atual, 'marcou'), (2, new.maxima, 'chegou a'), (3, new.minima, 'desceu a')) x(o, v, c)
    where v < new.de or v > new.ate order by o limit 1;
  if not found then return new; end if;
  new.fora := true;
  select id into new.ocorrencia_id from vig_ocorrencias
    where clinica_id = new.clinica_id and aparelho_id = a.id and origem = 'leitura' and conferida_em is null;
  if new.ocorrencia_id is null then
    g := format('%s %s %s °C. A faixa é de %s a %s °C.', a.nome, como, trim_scale(valor), trim_scale(new.de), trim_scale(new.ate));
    new.ocorrencia_id := id_em_ordem();
    insert into vig_ocorrencias (clinica_id, id, o_que, origem, aparelho_id, aberta_em, por)
      values (new.clinica_id, new.ocorrencia_id, replace(regexp_replace(g, '(\d)\.(\d)', '\1,\2', 'g'), ' -', ' menos '), 'leitura', a.id, new.quando, new.por);
  end if;
  return new;
end $$;
create trigger vig_leitura_entra before insert on vig_leituras for each row execute function vig_le();

-- Cada turno de cada dia, até hoje: o que o aparelho pedia naquela hora e a leitura que vale. Pedido, começado e sem
-- leitura é falta. `todo_dia` pede sempre; sem ele, só o turno em que a clínica abre, fora de feriado.
create function vig_turnos(p_de date, p_ate date, p_fuso text)
returns table (aparelho_id uuid, dia date, turno text, comecou boolean, pedido boolean, leitura_id uuid) language sql stable as $$
  select * from (
    select a.id as aparelho_id, d.dia, t.turno, (d.dia + make_interval(mins => t.de)) at time zone p_fuso <= now() as comecou,
      coalesce(e.ativo and t.turno = any (e.turnos) and (e.todo_dia or (
        not exists (select from feriados f where f.clinica_id = a.clinica_id and f.dia = d.dia)
        and (not exists (select from horarios_clinica h where h.clinica_id = a.clinica_id) or exists (select from horarios_clinica h
          where h.clinica_id = a.clinica_id and h.dia = extract(dow from d.dia) and h.de_min < t.ate and h.ate_min > t.de)))), false) as pedido,
      l.id as leitura_id
    from generate_series(p_de, least(p_ate, (now() at time zone p_fuso)::date), interval '1 day') g(h)
    cross join lateral (select g.h::date as dia) d
    cross join (values ('manha', 0, 720), ('tarde', 720, 1080), ('noite', 1080, 1440)) t(turno, de, ate)
    cross join vig_aparelhos a
    left join lateral (select x.* from vig_exige x where x.clinica_id = a.clinica_id and x.aparelho_id = a.id
        and x.desde < (d.dia + make_interval(mins => t.ate)) at time zone p_fuso order by x.desde desc limit 1) e on true
    left join lateral (select l.id from vig_leituras l where l.clinica_id = a.clinica_id and l.aparelho_id = a.id
        and l.dia = d.dia and l.turno = t.turno
        and not exists (select from vig_leituras c where c.clinica_id = l.clinica_id and c.corrige = l.id)
        order by l.quando desc, l.id desc limit 1) l on true
    where a.clinica_id = clinica_atual()) x
  where x.pedido or x.leitura_id is not null
$$;

-- Roteiros ---------------------------------------------------------------------------------------------------------

-- Os da norma moram no código, com o artigo ao lado. Aqui ficam os que a clínica escreveu.
create table vig_listas (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  nome text not null check (length(nome) between 2 and 80),
  -- [{"id": "a1", "texto": "..."}]
  itens jsonb not null check (jsonb_typeof(itens) = 'array' and jsonb_array_length(itens) between 1 and 60),
  cada_dias smallint check (cada_dias between 1 and 730),
  ativo boolean not null default true,
  versao int not null default 1,
  criado_em timestamptz not null default now(),
  primary key (clinica_id, id)
);
create unique index vig_lista_nome on vig_listas (clinica_id, sem_acento(nome)) where ativo;
select proteger('vig_listas', 'select, insert, update');

create table vig_respostas (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  -- O nome do roteiro da norma, ou o id do que a clínica escreveu.
  lista text not null check (length(lista) between 2 and 60),
  nome text not null,
  quando timestamptz not null default now(),
  por uuid not null,
  -- O roteiro como estava no dia, com a resposta em cada item: [{"id","texto","norma","resposta","nota"}].
  itens jsonb not null check (jsonb_typeof(itens) = 'array'),
  sim smallint not null,
  nao smallint not null,
  primary key (clinica_id, id),
  foreign key (clinica_id, por) references usuarios
);
create index vig_respostas_da_lista on vig_respostas (clinica_id, lista, quando desc, id desc);
create index vig_respostas_todas on vig_respostas (clinica_id, quando desc, id desc);
select proteger('vig_respostas', 'select, insert');
create trigger vig_resposta_fixa before update on vig_respostas for each row execute function nao_muda();
alter table vig_ocorrencias add constraint vig_ocorrencias_resposta_fkey foreign key (clinica_id, resposta_id) references vig_respostas;

-- Papéis que vencem ------------------------------------------------------------------------------------------------

create table vig_papeis (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  nome text not null check (length(nome) between 2 and 120),
  tipo text not null check (tipo in ('alvara','licenca','contrato','manutencao','pragas','agua','residuos','treinamento','outro')),
  numero text check (length(numero) between 1 and 60),
  -- Onde o papel está guardado: a pasta, a gaveta, o endereço na rede.
  onde text check (length(onde) between 1 and 200),
  vence_em date not null,
  ativo boolean not null default true,
  versao int not null default 1,
  criado_em timestamptz not null default now(),
  primary key (clinica_id, id)
);
create index vig_papeis_vencendo on vig_papeis (clinica_id, vence_em) where ativo;
select proteger('vig_papeis', 'select, insert, update');

-- Esterilização ----------------------------------------------------------------------------------------------------

-- Número de lote vai na etiqueta colada no pacote: dado uma vez, não se repete, nem depois de desfazer.
create table vig_numeros (
  clinica_id uuid primary key references clinicas,
  ultimo int not null check (ultimo > 0)
);
select proteger('vig_numeros', 'select');

create table vig_ciclos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  -- O gatilho preenche.
  numero int not null,
  aparelho_id uuid not null,
  quando timestamptz not null default now(),
  por uuid not null,
  metodo text not null check (length(metodo) between 2 and 80),
  -- Tem peça que fica no corpo: só sai com o biológico lido.
  implante boolean not null default false,
  quimico text check (quimico in ('passou','falhou')),
  -- Vazio: esta carga não levou biológico. Incubando: levou, e a leitura ainda não saiu.
  biologico text check (biologico in ('incubando','negativo','positivo')),
  situacao text not null default 'esperando' check (situacao in ('esperando','liberado','reprovado')),
  liberado_em timestamptz,
  liberado_por uuid,
  reprovado_em timestamptz,
  reprovado_por uuid,
  motivo text check (length(motivo) between 3 and 300),
  versao int not null default 1,
  primary key (clinica_id, id),
  constraint vig_ciclo_numero unique (clinica_id, numero),
  foreign key (clinica_id, aparelho_id) references vig_aparelhos,
  foreign key (clinica_id, por) references usuarios,
  foreign key (clinica_id, liberado_por) references usuarios,
  foreign key (clinica_id, reprovado_por) references usuarios,
  check (num_nonnulls(liberado_em, liberado_por) in (0, 2) and (situacao <> 'esperando' or liberado_em is null)),
  check ((situacao = 'reprovado') = (num_nonnulls(reprovado_em, reprovado_por, motivo) = 3)
    and (situacao = 'reprovado' or num_nonnulls(reprovado_em, reprovado_por, motivo) = 0)),
  constraint vig_ciclo_falhou check (situacao = 'reprovado' or (quimico is distinct from 'falhou' and biologico is distinct from 'positivo')),
  constraint vig_libera_com_indicador check (situacao <> 'liberado'
    or (liberado_em is not null and quimico is not distinct from 'passou' and (not implante or biologico is not distinct from 'negativo')))
);
create index vig_ciclos_todos on vig_ciclos (clinica_id, quando desc, id desc);
create index vig_ciclos_andando on vig_ciclos (clinica_id, quando) where situacao = 'esperando' or biologico = 'incubando';
select proteger('vig_ciclos', 'select, insert, update');
alter table vig_ocorrencias add constraint vig_ocorrencias_ciclo_fkey foreign key (clinica_id, ciclo_id) references vig_ciclos;

create table vig_pacotes (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  ciclo_id uuid not null,
  n smallint not null check (n between 1 and 200),
  -- `214-03`: o lote e a ordem nele. É o que o QR diz e o que a mão digita.
  codigo text not null,
  o_que text not null check (length(o_que) between 2 and 80),
  vence_em date not null,
  recolhido_em timestamptz,
  recolhido_por uuid,
  recolhido_motivo text check (length(recolhido_motivo) between 3 and 300),
  versao int not null default 1,
  primary key (clinica_id, id),
  constraint vig_pacote_codigo unique (clinica_id, codigo),
  unique (clinica_id, ciclo_id, n),
  foreign key (clinica_id, ciclo_id) references vig_ciclos,
  foreign key (clinica_id, recolhido_por) references usuarios,
  check (num_nonnulls(recolhido_em, recolhido_por, recolhido_motivo) in (0, 3))
);
select proteger('vig_pacotes', 'select, insert, update');

create table vig_usos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  pacote_id uuid not null,
  paciente_id uuid not null,
  atendimento_id uuid,
  quando timestamptz not null default now(),
  por uuid not null,
  primary key (clinica_id, id),
  -- Pacote aberto não se usa de novo.
  constraint vig_pacote_usado unique (clinica_id, pacote_id),
  foreign key (clinica_id, pacote_id) references vig_pacotes,
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, atendimento_id) references atendimentos,
  foreign key (clinica_id, por) references usuarios
);
create index vig_usos_do_paciente on vig_usos (clinica_id, paciente_id, quando desc);
create index vig_usos_do_atendimento on vig_usos (clinica_id, atendimento_id) where atendimento_id is not null;
select proteger('vig_usos', 'select, insert');

create function vig_ciclo_entra() returns trigger language plpgsql security definer set search_path = public, pg_temp as $$
begin
  if not exists (select from vig_aparelhos where clinica_id = new.clinica_id and id = new.aparelho_id and tipo = 'autoclave' and ativo) then
    raise exception 'autoclave' using errcode = 'foreign_key_violation', constraint = 'vig_ciclos_aparelho_fkey';
  end if;
  -- Refazer um ciclo desfeito traz o número de antes, que já está na etiqueta.
  if not desfazendo() or new.numero is null then
    insert into vig_numeros values (new.clinica_id, 1)
      on conflict (clinica_id) do update set ultimo = vig_numeros.ultimo + 1 returning ultimo into new.numero;
  end if;
  return new;
end $$;
revoke execute on function vig_ciclo_entra() from public;
create trigger vig_ciclo_entra before insert on vig_ciclos for each row execute function vig_ciclo_entra();

create function vig_ciclo_muda() returns trigger language plpgsql as $$
begin
  if old.situacao = 'reprovado' then
    raise exception 'reprovado' using errcode = 'check_violation', constraint = 'vig_ciclo_reprovado';
  end if;
  if old.situacao = 'liberado' and new.situacao = 'esperando' and exists (select from vig_usos u join vig_pacotes p
      on p.clinica_id = u.clinica_id and p.id = u.pacote_id where p.clinica_id = new.clinica_id and p.ciclo_id = new.id) then
    raise exception 'em uso' using errcode = 'check_violation', constraint = 'vig_ciclo_em_uso';
  end if;
  return new;
end $$;
create trigger vig_ciclo_muda before update on vig_ciclos for each row execute function vig_ciclo_muda();

-- Reprovou, ninguém precisa lembrar de recolher nem de abrir a ocorrência.
create function vig_recolhe() returns trigger language plpgsql as $$
begin
  update vig_pacotes set recolhido_em = new.reprovado_em, recolhido_por = new.reprovado_por, recolhido_motivo = new.motivo, versao = versao + 1
    where clinica_id = new.clinica_id and ciclo_id = new.id and recolhido_em is null;
  insert into vig_ocorrencias (clinica_id, id, o_que, origem, aparelho_id, ciclo_id, aberta_em, por)
    values (new.clinica_id, id_em_ordem(), format('Lote %s de esterilização reprovado. %s.', new.numero, rtrim(new.motivo, '. ')), 'ciclo', new.aparelho_id, new.id, new.reprovado_em, new.reprovado_por);
  return null;
end $$;
create trigger vig_ciclo_recolhe after update on vig_ciclos for each row
  when (new.situacao = 'reprovado' and old.situacao <> 'reprovado') execute function vig_recolhe();

create function vig_pacote_entra() returns trigger language plpgsql as $$
begin
  select numero || '-' || lpad(new.n::text, 2, '0') into new.codigo from vig_ciclos where clinica_id = new.clinica_id and id = new.ciclo_id;
  return new;
end $$;
create trigger vig_pacote_entra before insert on vig_pacotes for each row execute function vig_pacote_entra();
create function vig_pacote_muda() returns trigger language plpgsql as $$
begin
  if (new.ciclo_id, new.n, new.codigo, new.o_que, new.vence_em) is distinct from (old.ciclo_id, old.n, old.codigo, old.o_que, old.vence_em) then
    raise exception 'a etiqueta já saiu' using errcode = 'check_violation', constraint = 'vig_etiqueta_fixa';
  end if;
  if old.recolhido_em is not null and (new.recolhido_em is not null or exists (select from vig_ciclos
      where clinica_id = new.clinica_id and id = new.ciclo_id and situacao = 'reprovado')) then
    raise exception 'recolhido' using errcode = 'check_violation', constraint = 'vig_pacote_recolhido';
  end if;
  return new;
end $$;
create trigger vig_pacote_muda before update on vig_pacotes for each row execute function vig_pacote_muda();

-- Vencido, recolhido, sem liberação ou já aberto não se registra em ninguém, venha o pedido de onde vier. O lote é
-- travado antes do pacote, na mesma ordem de quem reprova: um espera o outro, e nunca passa um uso no meio.
create function vig_uso_confere() returns trigger language plpgsql as $$
declare p vig_pacotes; c vig_ciclos; hoje date;
begin
  select * into p from vig_pacotes where clinica_id = new.clinica_id and id = new.pacote_id;
  select * into c from vig_ciclos where clinica_id = new.clinica_id and id = p.ciclo_id for share;
  select * into p from vig_pacotes where clinica_id = new.clinica_id and id = new.pacote_id for share;
  if p.id is null then
    raise exception 'pacote' using errcode = 'foreign_key_violation', constraint = 'vig_usos_pacote_fkey';
  end if;
  if p.recolhido_em is not null then
    raise exception 'recolhido' using errcode = 'check_violation', constraint = 'vig_pacote_recolhido';
  end if;
  if c.situacao <> 'liberado' then
    raise exception 'esperando' using errcode = 'check_violation', constraint = 'vig_pacote_esperando';
  end if;
  select (new.quando at time zone fuso)::date into hoje from clinicas where id = new.clinica_id;
  if p.vence_em < hoje then
    raise exception 'vencido' using errcode = 'check_violation', constraint = 'vig_pacote_vencido';
  end if;
  if new.atendimento_id is not null and not exists (select from atendimentos where clinica_id = new.clinica_id
      and id = new.atendimento_id and paciente_id = new.paciente_id) then
    raise exception 'atendimento' using errcode = 'foreign_key_violation', constraint = 'vig_usos_atendimento_fkey';
  end if;
  return new;
end $$;
create trigger vig_uso_confere before insert on vig_usos for each row execute function vig_uso_confere();

-- O uso de um lote que depois reprovou é a prova de quem precisa ser avisado: não sai mais.
create function vig_uso_sai() returns trigger language plpgsql as $$
begin
  if exists (select from vig_pacotes where clinica_id = old.clinica_id and id = old.pacote_id and recolhido_em is not null) then
    raise exception 'recolhido' using errcode = 'check_violation', constraint = 'vig_uso_recolhido';
  end if;
  return old;
end $$;
create trigger vig_uso_sai before delete on vig_usos for each row execute function vig_uso_sai();

-- Atendimento aberto no paciente errado muda de dono, e o pacote que ele usou vai junto.
create function vig_uso_segue() returns trigger language plpgsql security definer set search_path = public, pg_temp as $$
begin
  update vig_usos set paciente_id = new.paciente_id where clinica_id = new.clinica_id and atendimento_id = new.id and paciente_id <> new.paciente_id;
  return null;
end $$;
revoke execute on function vig_uso_segue() from public;
create trigger vig_uso_segue after update of paciente_id on atendimentos for each row
  when (new.paciente_id <> old.paciente_id and not juntando() and not desfazendo()) execute function vig_uso_segue();

-- Volta ------------------------------------------------------------------------------------------------------------

select captura('vig_aparelhos', p_evento => 'vigilancia');
select captura('vig_ocorrencias', p_evento => 'vigilancia');
select captura('vig_listas', p_evento => 'vigilancia');
select captura('vig_respostas', p_evento => 'vigilancia');
select captura('vig_papeis', p_evento => 'vigilancia');
select captura('vig_ciclos', p_guarda => $$t.situacao = 'esperando'$$, p_evento => 'vigilancia');
select captura('vig_pacotes', p_evento => 'vigilancia:ciclo_id');
select captura('vig_usos', p_evento => 'vigilancia:pacote_id');

-- Listas de todas as áreas -----------------------------------------------------------------------------------------

-- A migração soma a sua linha ao que estiver valendo. Copiar a lista aqui apagaria a de quem entrou antes.
do $$ declare f text; begin
  select string_agg(format('(%L, %L, %L)', tabela, chave, regra), ', ' order by tabela collate "C") into f
    from (select * from tabelas_do_paciente() union all values ('vig_usos', 'id', 'muda')) x;
  execute 'create or replace function tabelas_do_paciente() returns table (tabela text, chave text, regra text) language sql immutable as $l$ values ' || f || ' $l$';

  f := pg_get_functiondef('alvo_do_historico(text, uuid)'::regprocedure);
  f := regexp_replace(f, 'case p_alvo', $r$case p_alvo
    when 'uso_de_pacote' then (select paciente_id from vig_usos where clinica_id = clinica_atual() and id = p_id)$r$, 1, 2);
  execute regexp_replace(f, 'case p_alvo', $r$case p_alvo
    when 'aparelho' then (select nome from vig_aparelhos where clinica_id = clinica_atual() and id = p_id)
    when 'leitura' then (select a.nome from vig_leituras l join vig_aparelhos a on a.clinica_id = l.clinica_id and a.id = l.aparelho_id where l.clinica_id = clinica_atual() and l.id = p_id)
    when 'ocorrencia' then (select o_que from vig_ocorrencias where clinica_id = clinica_atual() and id = p_id)
    when 'roteiro' then (select nome from vig_listas where clinica_id = clinica_atual() and id = p_id)
    when 'roteiro_respondido' then (select nome from vig_respostas where clinica_id = clinica_atual() and id = p_id)
    when 'papel_da_casa' then (select nome from vig_papeis where clinica_id = clinica_atual() and id = p_id)
    when 'ciclo' then (select 'Lote ' || numero from vig_ciclos where clinica_id = clinica_atual() and id = p_id)
    when 'pacote' then (select o_que || ', ' || codigo from vig_pacotes where clinica_id = clinica_atual() and id = p_id)
    when 'uso_de_pacote' then (select p.o_que || ', ' || p.codigo from vig_usos u join vig_pacotes p on p.clinica_id = u.clinica_id and p.id = u.pacote_id where u.clinica_id = clinica_atual() and u.id = p_id)$r$);

  f := pg_get_functiondef('coisas_da_pessoa(uuid)'::regprocedure);
  execute regexp_replace(f, 'select p_paciente', $r$select p_paciente
  union all select id from vig_usos where clinica_id = clinica_atual() and paciente_id = p_paciente$r$);
end $$;
select tabela_de_paciente('vig_usos');
