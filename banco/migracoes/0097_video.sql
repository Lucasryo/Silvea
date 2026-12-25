-- A conversa por vídeo de um horário. O servidor só apresenta um aparelho ao outro: imagem e som vão direto entre eles
-- e nunca passam por aqui, nem ficam guardados. O que fica é o que as regras dos conselhos pedem no prontuário: o sim
-- do paciente, com o texto que ele leu, onde ele disse que estava, a hora de começar e a de acabar.

-- O jeito é do tipo de atendimento. Um horário pode fugir dele: quem ficou de cama pede que hoje seja por vídeo.
alter table compromissos add column por_video boolean;

create table videos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  compromisso_id uuid not null,
  paciente_id uuid not null,
  atendimento_id uuid,
  -- O sim do paciente, dado no celular dele antes de entrar.
  termo text check (length(termo) between 100 and 6000),
  termo_hash bytea check (octet_length(termo_hash) = 32),
  aceito_em timestamptz,
  link_hash bytea check (octet_length(link_hash) = 32),
  -- Cidade e bairro em que ele disse estar. Se algo acontecer, é para lá que vai a ajuda.
  lugar text check (length(lugar) between 2 and 120),
  -- Regra da veterinária: sem consulta presencial registrada antes, quem atende diz por que segue.
  excecao text check (length(excecao) between 10 and 300),
  excecao_por uuid,
  -- Vale o último aparelho de cada lado: entrar de outro tira o primeiro. Guarda-se só o resumo do passe.
  passe_paciente bytea check (octet_length(passe_paciente) = 32),
  passe_equipe bytea check (octet_length(passe_equipe) = 32),
  visto_paciente timestamptz,
  visto_equipe timestamptz,
  -- A primeira vez em que os dois se viram de verdade, e quando acabou.
  comecou_em timestamptz,
  encerrado_em timestamptz,
  encerrado_por uuid,
  encerrado_como text check (encerrado_como in ('equipe','atendimento','tempo')),
  -- As fotos que o paciente deixou guardar, uma a uma: [{"id","em"}]. O id é o do arquivo na ficha.
  fotos jsonb not null default '[]' check (jsonb_typeof(fotos) = 'array' and jsonb_array_length(fotos) <= 20),
  criado_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  check (num_nonnulls(termo, termo_hash, aceito_em, link_hash, lugar) in (0, 5)),
  check ((excecao is null) = (excecao_por is null)),
  check ((encerrado_em is null) = (encerrado_como is null)),
  check (comecou_em is null or aceito_em is not null),
  check (encerrado_em >= comecou_em),
  foreign key (clinica_id, compromisso_id) references compromissos,
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, atendimento_id) references atendimentos on delete set null (atendimento_id),
  foreign key (clinica_id, excecao_por) references usuarios,
  foreign key (clinica_id, encerrado_por) references usuarios
);
-- Uma sala por horário. Quem fecha por engano abre outra, e as duas ficam na história.
create unique index video_aberto on videos (clinica_id, compromisso_id) where encerrado_em is null;
create index videos_do_compromisso on videos (clinica_id, compromisso_id, criado_em desc);
create index videos_do_atendimento on videos (clinica_id, atendimento_id) where atendimento_id is not null;
create index videos_do_paciente on videos (clinica_id, paciente_id, criado_em desc);
create index videos_abertos on videos (criado_em) where encerrado_em is null;
select proteger('videos', 'select, insert, update');

-- O sim não se reescreve, e o que acabou não muda. Só perde a ligação com um atendimento que foi desfeito.
create function video_fixo() returns trigger language plpgsql as $$
declare
  sim text[] := '{termo,termo_hash,aceito_em,link_hash,lugar,comecou_em,excecao,excecao_por}';
  era jsonb := to_jsonb(old); e jsonb := to_jsonb(new); c text;
begin
  if old.encerrado_em is not null and e - 'atendimento_id' is distinct from era - 'atendimento_id' then
    raise exception 'conversa encerrada não muda' using errcode = 'restrict_violation', constraint = 'video_encerrado';
  end if;
  if new.paciente_id <> old.paciente_id or new.compromisso_id <> old.compromisso_id then
    raise exception 'a conversa não troca de dono' using errcode = 'restrict_violation', constraint = 'video_encerrado';
  end if;
  foreach c in array sim loop
    if era -> c <> 'null'::jsonb and era -> c is distinct from e -> c then
      raise exception 'o sim do paciente não se reescreve' using errcode = 'restrict_violation', constraint = 'video_encerrado';
    end if;
  end loop;
  return new;
end $$;
create trigger fixa before update on videos for each row execute function video_fixo();

-- O que um aparelho precisa dizer ao outro para se acharem. Traz endereço de rede, então: não entra na cópia de segurança
-- (`unlogged`), e se apaga quando a conversa acaba. Quem lê é só o outro lado.
create unlogged table video_sinais (
  clinica_id uuid not null references clinicas,
  video_id uuid not null,
  n bigint generated always as identity,
  de text not null check (de in ('paciente','equipe')),
  dado jsonb not null check (length(dado::text) <= 65536),
  criado_em timestamptz not null default now(),
  primary key (clinica_id, video_id, n),
  foreign key (clinica_id, video_id) references videos on delete cascade
);
create index video_sinais_velhos on video_sinais (criado_em);
select proteger('video_sinais', 'select, insert, delete');

-- As telas sabem quando a sala muda. O recado entre os aparelhos só acorda quem espera por ele: não vai às telas.
create function video_avisa() returns trigger language plpgsql as $$
begin
  if tg_table_name = 'video_sinais' then
    perform pg_notify('silvea', json_build_object('clinica', new.clinica_id, 'tipo', 'video_sinal', 'id', new.video_id, 'versao', 0)::text);
    return null;
  end if;
  if tg_op = 'UPDATE' and new.encerrado_em is not null and old.encerrado_em is null then
    delete from video_sinais where clinica_id = new.clinica_id and video_id = new.id;
  end if;
  perform pg_notify('silvea', json_build_object('clinica', new.clinica_id, 'tipo', 'video', 'id', new.id, 'versao', new.versao)::text);
  return null;
end $$;
create trigger avisa after insert on video_sinais for each row execute function video_avisa();
create trigger avisa_nasceu after insert on videos for each row execute function video_avisa();
create trigger avisa_mudou after update on videos for each row when (new.versao <> old.versao) execute function video_avisa();

-- Encerrou o atendimento, ou o horário saiu da agenda: a sala fecha na mesma transação, e ninguém mais entra.
create function video_acaba() returns trigger language plpgsql as $$
begin
  update videos v set encerrado_em = greatest(now(), v.comecou_em), encerrado_como = 'atendimento', versao = versao + 1
    where v.clinica_id = new.clinica_id and v.encerrado_em is null
      and v.compromisso_id = case tg_table_name when 'compromissos' then new.id else (to_jsonb(new) ->> 'compromisso_id')::uuid end;
  return null;
end $$;
create trigger video_acaba after update of situacao on atendimentos for each row
  when (new.situacao = 'encerrado' and old.situacao <> 'encerrado' and new.compromisso_id is not null) execute function video_acaba();
create trigger video_acaba after update of situacao on compromissos for each row
  when (new.situacao in ('finalizado','cancelado','faltou') and old.situacao <> new.situacao) execute function video_acaba();

select entra_no_paciente('videos'::regclass);

-- A sala que ninguém fechou, de todas as clínicas: acaba na última vez em que alguém foi visto nela.
create function fecha_videos_velhos() returns bigint
language sql volatile security definer set search_path = public, pg_temp as $$
  with velhas as (
    update videos v set encerrado_em = greatest(v.criado_em, v.comecou_em, v.visto_paciente, v.visto_equipe), encerrado_como = 'tempo',
        versao = v.versao + 1
      where v.encerrado_em is null and greatest(v.criado_em, v.visto_paciente, v.visto_equipe) < now() - interval '2 hours'
    returning 1),
  restos as (delete from video_sinais where criado_em < now() - interval '2 hours')
  select count(*) from velhas
$$;
revoke execute on function fecha_videos_velhos() from public;
grant execute on function fecha_videos_velhos() to silvea_app;
