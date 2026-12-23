-- Veterinária: o animal é o paciente, o tutor é uma pessoa à parte, e a internação ocupa um box por vez.

create table tutores (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  nome text not null check (length(nome) between 2 and 160),
  cpf text check (cpf ~ '^[0-9]{11}$'),
  telefone text check (length(telefone) <= 30),
  email text check (length(email) <= 200),
  endereco text check (length(endereco) <= 300),
  criado_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id)
);
select proteger('tutores');
create unique index tutor_cpf on tutores (clinica_id, cpf) where cpf is not null;

create table tutor_palavras (
  clinica_id uuid not null references clinicas,
  palavra text collate "C" not null,
  nome text collate "C" not null,
  tutor_id uuid not null,
  primary key (clinica_id, palavra, nome, tutor_id)
);
select proteger('tutor_palavras');
create index palavras_do_tutor on tutor_palavras (clinica_id, tutor_id);

-- Só soma ao paciente. Nome e nascimento continuam em `pacientes`, para agenda, dinheiro e papel não mudarem.
create table animais (
  clinica_id uuid not null references clinicas,
  paciente_id uuid not null,
  tutor_id uuid not null,
  especie text not null check (especie in ('cao','gato','ave','roedor','coelho','reptil','cavalo','bovino','outro')),
  raca text check (length(raca) between 2 and 80),
  sexo text check (sexo in ('macho','femea')),
  castrado boolean,
  pelagem text check (length(pelagem) between 2 and 80),
  microchip text check (microchip ~ '^[0-9A-Z]{6,20}$'),
  porte text check (length(porte) between 2 and 40),
  nascimento_estimado boolean not null default false,
  versao int not null default 1,
  primary key (clinica_id, paciente_id),
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, tutor_id) references tutores
);
select proteger('animais');
create index animais_do_tutor on animais (clinica_id, tutor_id);
create unique index microchip_repetido on animais (clinica_id, microchip) where microchip is not null;

-- ---------------------------------------------------------------------------------------------------------
-- O contato do animal é o do tutor. CPF é de gente.
-- ---------------------------------------------------------------------------------------------------------
-- Quem mexe na ficha do animal por outra tela não separa os dois: o contato sai sempre do tutor.
create function contato_do_tutor() returns trigger language plpgsql as $$
declare t record;
begin
  select u.telefone, u.email into t from animais a join tutores u on u.clinica_id = a.clinica_id and u.id = a.tutor_id
    where a.clinica_id = new.clinica_id and a.paciente_id = new.id;
  if found then
    new.telefone := t.telefone;
    new.email := t.email;
    new.cpf := null;
  end if;
  return new;
end $$;
create trigger contato_do_tutor before update on pacientes for each row
  when ((old.telefone, old.email, old.cpf) is distinct from (new.telefone, new.email, new.cpf) and not desfazendo() and not juntando())
  execute function contato_do_tutor();

-- As palavras da ficha: as do paciente e, no animal, as do tutor. É por elas que a busca acha o Thor pela dona.
create function refaz_palavras(p pacientes) returns void language plpgsql as $$
declare
  ordem text := sem_acento(p.nome);
  tutor record;
begin
  delete from paciente_palavras where clinica_id = p.clinica_id and paciente_id = p.id;
  if p.junto_de is not null then return; end if;
  select t.nome, t.cpf into tutor from animais a join tutores t on t.clinica_id = a.clinica_id and t.id = a.tutor_id
    where a.clinica_id = p.clinica_id and a.paciente_id = p.id;
  insert into paciente_palavras (clinica_id, palavra, nome, paciente_id)
  select distinct p.clinica_id, w, ordem, p.id
  from unnest(regexp_split_to_array(ordem || ' ' || sem_acento(coalesce(p.nome_social, '')) || ' ' || sem_acento(coalesce(tutor.nome, '')), '\W+')
              || palavras_do_telefone(p.telefone) || coalesce(p.cpf, '') || coalesce(tutor.cpf, '') || ''::text) w
  where w = '' or length(w) > 1;
end $$;
create or replace function indexa_paciente() returns trigger language plpgsql as $$
begin
  perform refaz_palavras(new);
  return null;
end $$;

create function animal_segue_o_tutor() returns trigger language plpgsql as $$
declare p pacientes;
begin
  if not (desfazendo() or juntando()) then
    update pacientes x set telefone = t.telefone, email = t.email, cpf = null, versao = x.versao + 1
      from tutores t where t.clinica_id = new.clinica_id and t.id = new.tutor_id and x.clinica_id = new.clinica_id and x.id = new.paciente_id
        and (x.telefone, x.email, x.cpf) is distinct from (t.telefone, t.email, null);
  end if;
  select * into p from pacientes where clinica_id = new.clinica_id and id = new.paciente_id;
  perform refaz_palavras(p);
  return null;
end $$;
create trigger segue_o_tutor after insert or update of tutor_id, paciente_id on animais for each row execute function animal_segue_o_tutor();
-- Deixou de ser animal pelo desfazer, ou foi para a ficha que ficou: a palavra do tutor sai daqui.
create function animal_solta_o_tutor() returns trigger language plpgsql as $$
declare p pacientes;
begin
  select * into p from pacientes where clinica_id = old.clinica_id and id = old.paciente_id;
  if p.id is not null then perform refaz_palavras(p); end if;
  return null;
end $$;
create trigger solta_o_tutor after delete or update of paciente_id on animais for each row execute function animal_solta_o_tutor();

create function tutor_mudou() returns trigger language plpgsql as $$
declare p pacientes;
begin
  if tg_op <> 'INSERT' then delete from tutor_palavras where clinica_id = old.clinica_id and tutor_id = old.id; end if;
  if tg_op = 'DELETE' then return null; end if;
  insert into tutor_palavras (clinica_id, palavra, nome, tutor_id)
  select distinct new.clinica_id, w, sem_acento(new.nome), new.id
  from unnest(regexp_split_to_array(sem_acento(new.nome), '\W+') || palavras_do_telefone(new.telefone) || coalesce(new.cpf, '') || ''::text) w
  where w = '' or length(w) > 1;
  if tg_op = 'INSERT' then return null; end if;
  -- Todos os animais dele, na mesma transação. O desfazer repõe cada ficha pela própria anotação.
  if (old.telefone, old.email) is distinct from (new.telefone, new.email) and not desfazendo() then
    update pacientes x set telefone = new.telefone, email = new.email, versao = x.versao + 1
      from animais a where a.clinica_id = new.clinica_id and a.tutor_id = new.id and x.clinica_id = a.clinica_id and x.id = a.paciente_id
        and (x.telefone, x.email) is distinct from (new.telefone, new.email);
  end if;
  if (old.nome, old.cpf) is distinct from (new.nome, new.cpf) then
    for p in select x.* from animais a join pacientes x on x.clinica_id = a.clinica_id and x.id = a.paciente_id
             where a.clinica_id = new.clinica_id and a.tutor_id = new.id loop
      perform refaz_palavras(p);
    end loop;
  end if;
  return null;
end $$;
create trigger tutor_mudou after insert or update or delete on tutores for each row execute function tutor_mudou();

-- O último peso anotado na ficha de sinais, que é de outra área e pode não estar neste banco.
create function peso_do_animal(p_paciente uuid) returns jsonb language plpgsql stable as $$
declare r jsonb;
begin
  if to_regclass('public.avaliacoes') is null then return null; end if;
  execute 'select jsonb_build_object(''kg'', valores -> ''peso'', ''em'', to_jsonb(quando)) from avaliacoes
    where clinica_id = clinica_atual() and paciente_id = $1 and ficha = ''sinais_animal'' and jsonb_typeof(valores -> ''peso'') = ''number''
    order by quando desc limit 1' into r using p_paciente;
  return r;
end $$;

-- ---------------------------------------------------------------------------------------------------------
-- Internação
-- ---------------------------------------------------------------------------------------------------------
create table internacoes (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  paciente_id uuid not null,
  box text not null check (length(box) between 1 and 40),
  motivo text not null check (length(motivo) between 2 and 2000),
  desde timestamptz not null default now(),
  por uuid not null,
  alta_em timestamptz,
  alta_por uuid,
  alta_nota text check (length(alta_nota) <= 4000),
  versao int not null default 1,
  primary key (clinica_id, id),
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, por) references usuarios,
  foreign key (clinica_id, alta_por) references usuarios,
  check ((alta_em is null) = (alta_por is null)),
  check (alta_em is not null or alta_nota is null)
);
select proteger('internacoes', 'select, insert, update');
-- "Box 3" e "box 3" são o mesmo lugar. Duas pessoas ao mesmo tempo: a segunda leva a recusa do banco.
create unique index box_ocupado on internacoes (clinica_id, sem_acento(box)) where alta_em is null;
create unique index ja_internado on internacoes (clinica_id, paciente_id) where alta_em is null;
create index internacoes_do_paciente on internacoes (clinica_id, paciente_id, desde desc);

create table internacao_cuidados (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  internacao_id uuid not null,
  texto text not null check (length(texto) between 2 and 300),
  a_cada_h smallint not null check (a_cada_h between 1 and 168),
  desde timestamptz not null default now(),
  -- Saiu da lista. O que já foi feito dele continua no prontuário.
  ativo boolean not null default true,
  primary key (clinica_id, id),
  foreign key (clinica_id, internacao_id) references internacoes
);
select proteger('internacao_cuidados');
create index cuidados_da_internacao on internacao_cuidados (clinica_id, internacao_id);

-- Cada vez que alguém fez. Não se apaga: o desfazer só risca.
create table internacao_feitos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  internacao_id uuid not null,
  cuidado_id uuid not null,
  -- Como o cuidado estava escrito na hora: mudar o texto depois não muda o que foi feito.
  texto text not null,
  quando timestamptz not null default now(),
  por uuid not null,
  nota text check (length(nota) between 1 and 2000),
  valores jsonb check (jsonb_typeof(valores) = 'object'),
  desfeito_em timestamptz,
  primary key (clinica_id, id),
  foreign key (clinica_id, internacao_id) references internacoes,
  foreign key (clinica_id, cuidado_id) references internacao_cuidados,
  foreign key (clinica_id, por) references usuarios
);
select proteger('internacao_feitos', 'select, insert, update');
create index feitos_do_cuidado on internacao_feitos (clinica_id, cuidado_id, quando desc) where desfeito_em is null;

create function feito_fixo() returns trigger language plpgsql as $$
begin
  if not desfazendo() or to_jsonb(new) - 'desfeito_em' <> to_jsonb(old) - 'desfeito_em' then
    raise exception 'cuidado feito não pode ser alterado' using errcode = 'restrict_violation';
  end if;
  return new;
end $$;
create trigger feito_fixo before update on internacao_feitos for each row execute function feito_fixo();

-- Depois da alta a internação é passado: nada nela muda, e nenhum cuidado entra.
create function internacao_fixa() returns trigger language plpgsql as $$
begin
  if old.alta_em is not null and not desfazendo() then
    raise exception 'internação encerrada não pode ser alterada' using errcode = 'restrict_violation', constraint = 'ja_teve_alta';
  end if;
  return new;
end $$;
create trigger internacao_fixa before update on internacoes for each row execute function internacao_fixa();

-- ---------------------------------------------------------------------------------------------------------
-- Como volta
-- ---------------------------------------------------------------------------------------------------------
select captura('tutores', p_guarda => $$not exists (select 1 from animais a where a.clinica_id = t.clinica_id and a.tutor_id = t.id)$$);
select captura('animais', '{paciente_id}', p_evento => 'paciente:paciente_id');
-- O que foi feito não sai mais daqui: internação e cuidado só somem enquanto ninguém fez nada neles.
select captura('internacoes', p_evento => 'internacao',
  p_guarda => $$t.alta_em is null and not exists (select 1 from internacao_feitos f where f.clinica_id = t.clinica_id and f.internacao_id = t.id)$$);
select captura('internacao_cuidados', p_evento => 'internacao:internacao_id',
  p_guarda => $$not exists (select 1 from internacao_feitos f where f.clinica_id = t.clinica_id and f.cuidado_id = t.id)$$);
select captura('internacao_feitos', p_fora => '{texto,nota,valores}', p_quando => 'insert,update', p_evento => 'internacao:internacao_id',
  p_anula => $$update internacao_feitos set desfeito_em = now() where clinica_id = ($1 ->> 'clinica_id')::uuid and id = ($1 ->> 'id')::uuid$$);

-- ---------------------------------------------------------------------------------------------------------
-- Duas fichas do mesmo animal
-- ---------------------------------------------------------------------------------------------------------
do $$
declare
  f text;
begin
  select string_agg(format('(%L, %L, %L)', tabela, chave, regra), ', ' order by tabela collate "C") into f
    from (select * from tabelas_do_paciente() union all values ('animais', 'paciente_id', 'uma_so'), ('internacoes', 'id', 'muda')) x;
  execute 'create or replace function tabelas_do_paciente() returns table (tabela text, chave text, regra text) language sql immutable as $l$ values ' || f || ' $l$';

  -- Tutor é de quem se cobra e com quem se fala: dois tutores, ou contato que não é o do tutor, alguém acerta antes.
  f := pg_get_functiondef('impede_juntar(uuid, uuid)'::regprocedure);
  execute regexp_replace(f, 'select case', $r$select case
    when exists (select 1 from animais a join tutores u on u.clinica_id = a.clinica_id and u.id = a.tutor_id
                   join pacientes o on o.clinica_id = a.clinica_id and o.id in (p_de, p_para) and o.id <> a.paciente_id
                   left join animais b on b.clinica_id = a.clinica_id and b.paciente_id = o.id
                 where a.clinica_id = clinica_atual() and a.paciente_id in (p_de, p_para)
                   and case when b.tutor_id is not null then b.tutor_id <> a.tutor_id
                       else o.cpf is not null or coalesce(o.telefone, u.telefone) is distinct from u.telefone
                            or coalesce(o.email, u.email) is distinct from u.email end) then 'tutor_diferente'
    when (select count(*) from internacoes where clinica_id = clinica_atual() and paciente_id in (p_de, p_para) and alta_em is null) > 1
      then 'dois_internados'$r$);

  f := pg_get_functiondef('alvo_do_historico(text, uuid)'::regprocedure);
  f := regexp_replace(f, 'case p_alvo', $r$case p_alvo
    when 'internacao' then (select paciente_id from internacoes where clinica_id = clinica_atual() and id = p_id)$r$, 1, 2);
  execute regexp_replace(f, 'case p_alvo', $r$case p_alvo
    when 'tutor' then (select nome from tutores where clinica_id = clinica_atual() and id = p_id)$r$);

  f := pg_get_functiondef('coisas_da_pessoa(uuid)'::regprocedure);
  execute regexp_replace(f, 'select p_paciente', $r$select p_paciente
  union all select id from internacoes where clinica_id = clinica_atual() and paciente_id = p_paciente$r$);
end $$;
select tabela_de_paciente('animais');
select tabela_de_paciente('internacoes');
