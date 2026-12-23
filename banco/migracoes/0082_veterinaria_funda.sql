-- Veterinária na profundidade da clínica médica: prevenção, cirurgia com ficha anestésica e óbito. E o que serve a mais
-- de uma área: foto em série e achado no pé. Contrato em docs/API-AREAS.md.

-- ---------------------------------------------------------------------------------------------------------
-- Prevenção: vermífugo, pulga, carrapato, coleira
-- ---------------------------------------------------------------------------------------------------------
create table prevencoes (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  paciente_id uuid not null,
  tipo text not null check (tipo in ('vermifugo','pulgas','carrapato','outro')),
  produto text not null check (length(produto) between 2 and 120),
  dado_em date not null,
  peso_kg numeric(6,2) check (peso_kg > 0),
  -- A pessoa quem diz. A Silvea não tem calendário próprio.
  proxima_em date,
  -- O tutor deu em casa e contou aqui.
  em_casa boolean not null default false,
  por uuid not null,
  criada_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  constraint proxima_prevencao_depois check (proxima_em is null or proxima_em > dado_em),
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, por) references usuarios
);
create index prevencoes_do_paciente on prevencoes (clinica_id, paciente_id, dado_em desc, id desc);
create index prevencoes_a_vencer on prevencoes (clinica_id, proxima_em, id) where proxima_em is not null;
select proteger('prevencoes');

-- ---------------------------------------------------------------------------------------------------------
-- Cirurgia e anestesia
-- ---------------------------------------------------------------------------------------------------------
create table cirurgias (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  paciente_id uuid not null,
  atendimento_id uuid,
  procedimento text not null check (length(procedimento) between 2 and 200),
  situacao text not null default 'preparo' check (situacao in ('preparo','andando','recuperacao','encerrada')),
  marcada_para timestamptz,
  jejum_desde timestamptz,
  -- Classificação ASA, dita por quem anestesia.
  risco smallint check (risco between 1 and 5),
  equipe jsonb not null default '[]' check (jsonb_typeof(equipe) = 'array' and jsonb_array_length(equipe) <= 20),
  checagem jsonb not null default '{"antes":[],"pausa":[],"fim":[]}' check (jsonb_typeof(checagem) = 'object'),
  comecou_em timestamptz,
  terminou_em timestamptz,
  descricao text check (length(descricao) between 1 and 20000),
  criada_por uuid not null,
  criada_em timestamptz not null default now(),
  encerrada_em timestamptz,
  encerrada_por uuid,
  -- Quem assina embaixo, com o conselho dele.
  profissional_id uuid,
  versao int not null default 1,
  primary key (clinica_id, id),
  check ((situacao = 'encerrada') = (encerrada_em is not null)),
  check (situacao <> 'encerrada' or (encerrada_por is not null and profissional_id is not null and descricao is not null)),
  check (terminou_em is null or comecou_em is not null),
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, atendimento_id) references atendimentos,
  foreign key (clinica_id, criada_por) references usuarios,
  foreign key (clinica_id, encerrada_por) references usuarios,
  foreign key (clinica_id, profissional_id) references profissionais
);
create index cirurgias_do_paciente on cirurgias (clinica_id, paciente_id, criada_em desc, id desc);
create index cirurgias_do_dia on cirurgias (clinica_id, (coalesce(comecou_em, marcada_para, criada_em)));
create index cirurgias_abertas on cirurgias (clinica_id, criada_em) where situacao <> 'encerrada';
create index cirurgias_do_atendimento on cirurgias (clinica_id, atendimento_id) where atendimento_id is not null;
select proteger('cirurgias', 'select, insert, update');

-- Encerrada é passado, também para o desfazer. Só muda de dono junto com o atendimento dela.
create function cirurgia_fixa() returns trigger language plpgsql as $$
begin
  if to_jsonb(new) - '{paciente_id,versao}'::text[] = to_jsonb(old) - '{paciente_id,versao}'::text[] then return new; end if;
  raise exception 'cirurgia encerrada não pode ser alterada' using errcode = 'restrict_violation', constraint = 'cirurgia_encerrada', table = tg_table_name;
end $$;
create trigger fixa before update on cirurgias for each row when (old.situacao = 'encerrada') execute function cirurgia_fixa();

-- A linha da anestesia: um ponto por medida, remédio ou evento. A hora é a do servidor, menos o tempo que o ponto
-- esperou no aparelho sem internet. Quando chegou fica ao lado: é por ela que se conta o prazo de tirar.
create table cirurgia_linha (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  cirurgia_id uuid not null,
  quando timestamptz not null default now(),
  chegou_em timestamptz not null default now(),
  tipo text not null check (tipo in ('medida','remedio','evento')),
  fc smallint check (fc between 0 and 1000),
  fr smallint check (fr between 0 and 400),
  spo2 smallint check (spo2 between 0 and 100),
  temp numeric(3,1) check (temp between 15 and 50),
  pas smallint check (pas between 0 and 400),
  etco2 smallint check (etco2 between 0 and 200),
  nota text check (length(nota) between 1 and 1000),
  remedio text check (length(remedio) between 2 and 120),
  dose text check (length(dose) between 1 and 80),
  por uuid not null,
  primary key (clinica_id, id),
  constraint ponto_no_futuro check (quando <= chegou_em),
  check (case tipo when 'medida' then num_nonnulls(fc, fr, spo2, temp, pas, etco2) > 0 and num_nonnulls(remedio, dose) = 0
                   when 'remedio' then remedio is not null and num_nonnulls(fc, fr, spo2, temp, pas, etco2) = 0
                   else nota is not null and num_nonnulls(fc, fr, spo2, temp, pas, etco2, remedio, dose) = 0 end),
  foreign key (clinica_id, cirurgia_id) references cirurgias,
  foreign key (clinica_id, por) references usuarios
);
create index linha_da_cirurgia on cirurgia_linha (clinica_id, cirurgia_id, quando, id);
create index usados_na_cirurgia on cirurgia_linha (clinica_id, tipo, chegou_em) where tipo <> 'medida';
select proteger('cirurgia_linha', 'select, insert, delete');

-- O ponto não muda. Sai só nos primeiros quinze minutos, e só por quem anotou, também no desfazer.
create function linha_fixa() returns trigger language plpgsql as $$
declare
  fechada boolean;
begin
  select situacao = 'encerrada' into fechada from cirurgias
    where clinica_id = coalesce(new.clinica_id, old.clinica_id) and id = coalesce(new.cirurgia_id, old.cirurgia_id) for share;
  if fechada then
    raise exception 'cirurgia encerrada não pode ser alterada' using errcode = 'restrict_violation', constraint = 'cirurgia_encerrada', table = tg_table_name;
  end if;
  if tg_op = 'DELETE' then
    if old.chegou_em < now() - interval '15 minutes' then
      raise exception 'passou do prazo' using errcode = 'restrict_violation', constraint = 'ponto_antigo', table = tg_table_name;
    end if;
    if old.por is distinct from coalesce(nullif(current_setting('app.quem', true), '')::uuid, old.por) then
      raise exception 'o ponto é de quem anotou' using errcode = 'restrict_violation', constraint = 'ponto_de_outro', table = tg_table_name;
    end if;
  end if;
  return coalesce(new, old);
end $$;
create trigger fixa before insert or delete on cirurgia_linha for each row execute function linha_fixa();

-- ---------------------------------------------------------------------------------------------------------
-- Achado no pé
-- ---------------------------------------------------------------------------------------------------------
create table pes_achados (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  paciente_id uuid not null,
  atendimento_id uuid,
  lado text not null check (lado in ('direito','esquerdo')),
  vista text not null check (vista in ('planta','dorso')),
  x real not null check (x between 0 and 1),
  y real not null check (y between 0 and 1),
  tipo text not null check (tipo in ('calo','calosidade','fissura','unha_encravada','micose','verruga','ferida','outro')),
  tamanho_mm smallint check (tamanho_mm between 1 and 300),
  nota text check (length(nota) between 1 and 1000),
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
create index pes_do_paciente on pes_achados (clinica_id, paciente_id, criada_em desc, id desc);
create index pes_do_atendimento on pes_achados (clinica_id, atendimento_id) where atendimento_id is not null;
select proteger('pes_achados');
-- O que se viu segue a regra do prontuário. Dizer que sarou vale em qualquer dia: é outra consulta quem diz.
create trigger fixa before insert or delete on pes_achados for each row execute function prontuario_fixo();
create trigger fixa_o_que_se_viu before update on pes_achados for each row
  when (to_jsonb(new) - '{situacao,resolvido_em,versao}'::text[] is distinct from to_jsonb(old) - '{situacao,resolvido_em,versao}'::text[])
  execute function prontuario_fixo();

-- ---------------------------------------------------------------------------------------------------------
-- Foto em série
-- ---------------------------------------------------------------------------------------------------------
alter table anexos add column serie text check (length(serie) between 2 and 60), add column atendimento_id uuid,
  add constraint anexos_atendimento_fkey foreign key (clinica_id, atendimento_id) references atendimentos,
  add constraint serie_so_de_foto check (serie is null or tipo = 'foto');
create index fotos_em_serie on anexos (clinica_id, paciente_id) where serie is not null and situacao = 'pronto';
create index anexos_do_atendimento on anexos (clinica_id, atendimento_id) where atendimento_id is not null;

create or replace function anexo_fixo() returns trigger language plpgsql as $$
declare muda text[] := '{tipo,titulo,feito_em,serie,situacao,excluido_em,excluido_por,excluido_motivo,versao}';
begin
  -- Tirada num atendimento que era de outra pessoa: vai com ele, e só para a dona dele.
  if new.atendimento_id is not null and new.paciente_id <> old.paciente_id and exists (select 1 from atendimentos a
       where a.clinica_id = new.clinica_id and a.id = new.atendimento_id and a.paciente_id = new.paciente_id) then
    muda := muda || '{paciente_id}'::text[];
  end if;
  if new.situacao <> 'subindo' and to_jsonb(new) - muda = to_jsonb(old) - muda then return new; end if;
  raise exception 'arquivo enviado não pode ser trocado' using errcode = 'restrict_violation';
end $$;

-- Atendimento aberto no paciente errado: o que nasceu nele vai junto.
create function funda_vai_junto() returns trigger language plpgsql as $$
begin
  update pes_achados set paciente_id = new.paciente_id, versao = versao + 1 where clinica_id = new.clinica_id and atendimento_id = new.id;
  update cirurgias set paciente_id = new.paciente_id, versao = versao + 1 where clinica_id = new.clinica_id and atendimento_id = new.id;
  return null;
end $$;
create trigger funda_vai_junto after update of paciente_id on atendimentos for each row
  when (new.paciente_id is distinct from old.paciente_id and not desfazendo() and not juntando()) execute function funda_vai_junto();
-- O arquivo tem volta própria e não está no diário: acompanha também quando o desfazer devolve o atendimento.
create function foto_vai_junto() returns trigger language plpgsql as $$
begin
  update anexos set paciente_id = new.paciente_id, versao = versao + 1 where clinica_id = new.clinica_id and atendimento_id = new.id;
  return null;
end $$;
create trigger foto_vai_junto after update of paciente_id on atendimentos for each row
  when (new.paciente_id is distinct from old.paciente_id and not juntando()) execute function foto_vai_junto();

-- ---------------------------------------------------------------------------------------------------------
-- Óbito
-- ---------------------------------------------------------------------------------------------------------
create table obitos (
  clinica_id uuid not null references clinicas,
  paciente_id uuid not null,
  quando date not null,
  como text not null check (como in ('natural','eutanasia','outro')),
  nota text check (length(nota) between 1 and 4000),
  -- O que saiu da agenda por causa disto, para voltar se foi engano: [{"id", "situacao"}].
  desmarcados jsonb not null default '[]' check (jsonb_typeof(desmarcados) = 'array'),
  da_espera uuid[] not null default '{}',
  por uuid not null,
  registrado_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, paciente_id),
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, por) references usuarios
);
select proteger('obitos');

-- Como o animal traz o óbito. Inteiro só na ficha dele; em lista, o dia e como.
create function obito_do_animal(p_paciente uuid, p_inteiro boolean default false) returns jsonb language sql stable as $$
  select jsonb_build_object('quando', o.quando, 'como', o.como) || case when p_inteiro then jsonb_build_object('nota', o.nota,
      'por', (select u.nome from usuarios u where u.clinica_id = o.clinica_id and u.id = o.por), 'versao', o.versao) else '{}' end
  from obitos o where o.clinica_id = clinica_atual() and o.paciente_id = p_paciente
$$;

-- A ficha fica para leitura. Exame, arquivo e documento continuam entrando: o laudo chega depois, e a declaração também.
create function barra_falecido() returns trigger language plpgsql as $$
begin
  if exists (select 1 from obitos where clinica_id = new.clinica_id and paciente_id = new.paciente_id) then
    raise exception 'paciente faleceu' using errcode = 'restrict_violation', constraint = 'paciente_faleceu', table = tg_table_name;
  end if;
  return new;
end $$;
do $$ declare t text; begin
  foreach t in array '{atendimentos,avaliacoes,cirurgias,internacoes,prevencoes,receitas,tratamentos,vacinas}'::text[] loop
    -- O desfazer só repõe o que já existia antes.
    execute format('create trigger barra_falecido before insert on %I for each row when (not desfazendo() and not juntando()) execute function barra_falecido()', t);
  end loop;
end $$;
-- Horário e espera, nem pelo desfazer: seria marcar de novo quem morreu.
create trigger barra_falecido before insert or update of situacao, paciente_id, inicio on compromissos for each row
  when (new.situacao in ('marcado','confirmado') and not juntando()) execute function barra_falecido();
create trigger barra_falecido before insert or update of situacao, paciente_id on espera for each row
  when (new.situacao = 'esperando' and not juntando()) execute function barra_falecido();

-- Reabre um por um os horários que o óbito desmarcou: o que já passou, foi mexido ou tem outro no lugar fica de fora.
create function reabre_horarios(p_itens jsonb) returns table (id uuid, inicio timestamptz, versao int, voltou boolean) language plpgsql as $$
declare i record; c record;
begin
  for i in select (e ->> 'id')::uuid as id, e ->> 'situacao' as situacao from jsonb_array_elements(p_itens) e loop
    select x.inicio, x.versao, x.situacao, x.motivo into c from compromissos x where x.clinica_id = clinica_atual() and x.id = i.id for update;
    continue when not found or c.inicio <= now() or c.situacao <> 'cancelado';
    id := i.id; inicio := c.inicio; versao := c.versao; voltou := false;
    -- O mesmo texto que `obito.rs` escreve. Quem desmarcou por outro motivo depois fica como está.
    if c.motivo = 'Óbito do paciente' then
      begin
        update compromissos x set situacao = i.situacao, motivo = null, versao = x.versao + 1
          where x.clinica_id = clinica_atual() and x.id = i.id returning x.versao into versao;
        voltou := true;
      exception when integrity_constraint_violation then
        versao := c.versao;
      end;
    end if;
    return next;
  end loop;
end $$;

-- Quem morreu aparece na busca depois dos vivos.
alter table paciente_palavras add column morto boolean not null default false;
create index palavras_de_quem_morreu on paciente_palavras (clinica_id, palavra, nome, paciente_id) where morto;
update paciente_palavras w set morto = true from pacientes_ficha f
  where f.clinica_id = w.clinica_id and f.paciente_id = w.paciente_id and f.falecido_em is not null;
-- A da 0076, com a marca.
create or replace function refaz_palavras(p pacientes) returns void language plpgsql as $$
declare
  ordem text := sem_acento(p.nome);
  tutor record;
  foi boolean := exists (select 1 from pacientes_ficha f where f.clinica_id = p.clinica_id and f.paciente_id = p.id and f.falecido_em is not null);
begin
  delete from paciente_palavras where clinica_id = p.clinica_id and paciente_id = p.id;
  if p.junto_de is not null then return; end if;
  select t.nome, t.cpf into tutor from animais a join tutores t on t.clinica_id = a.clinica_id and t.id = a.tutor_id
    where a.clinica_id = p.clinica_id and a.paciente_id = p.id;
  insert into paciente_palavras (clinica_id, palavra, nome, paciente_id, morto)
  select distinct p.clinica_id, w, ordem, p.id, foi
  from unnest(regexp_split_to_array(ordem || ' ' || sem_acento(coalesce(p.nome_social, '')) || ' ' || sem_acento(coalesce(tutor.nome, '')), '\W+')
              || palavras_do_telefone(p.telefone) || coalesce(p.cpf, '') || coalesce(tutor.cpf, '') || ''::text) w
  where w = '' or length(w) > 1;
end $$;
create function marca_quem_morreu() returns trigger language plpgsql as $$
declare foi boolean := tg_op <> 'DELETE' and new.falecido_em is not null;
begin
  update paciente_palavras set morto = foi
    where clinica_id = coalesce(new.clinica_id, old.clinica_id) and paciente_id = coalesce(new.paciente_id, old.paciente_id) and morto <> foi;
  return null;
end $$;
create trigger marca_ao_criar after insert or delete on pacientes_ficha for each row execute function marca_quem_morreu();
create trigger marca_ao_mudar after update of falecido_em on pacientes_ficha for each row
  when (new.falecido_em is distinct from old.falecido_em) execute function marca_quem_morreu();

-- ---------------------------------------------------------------------------------------------------------
-- Como volta, juntar fichas e Histórico
-- ---------------------------------------------------------------------------------------------------------
select captura('prevencoes', p_evento => 'prevencao:paciente_id');
select captura('cirurgias', p_evento => 'cirurgia',
  p_guarda => $$not exists (select 1 from cirurgia_linha l where l.clinica_id = t.clinica_id and l.cirurgia_id = t.id)$$);
select captura('cirurgia_linha', p_evento => 'cirurgia:cirurgia_id');
select captura('pes_achados', p_evento => 'pe:paciente_id');
select captura('obitos', '{paciente_id}', p_evento => 'paciente:paciente_id');

select entra_no_paciente(t::regclass) from unnest('{cirurgias,pes_achados,prevencoes}'::text[]) t;
select entra_no_paciente('obitos', 'paciente_id', 'uma_so');

-- Cada função entra na versão que estiver no banco: o que as outras migrações somaram fica.
do $$
declare f text;
begin
  f := pg_get_functiondef('alvo_do_historico(text, uuid)'::regprocedure);
  execute regexp_replace(f, 'case p_alvo', $r$case p_alvo
    when 'cirurgia' then (select paciente_id from cirurgias where clinica_id = clinica_atual() and id = p_id)$r$, 1, 2);
  f := pg_get_functiondef('coisas_da_pessoa(uuid)'::regprocedure);
  execute regexp_replace(f, 'select p_paciente', $r$select p_paciente
  union all select id from cirurgias where clinica_id = clinica_atual() and paciente_id = p_paciente$r$);
end $$;
