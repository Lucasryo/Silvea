-- O dado que entra e o que sai: em que aparelho o paciente escreveu, a senha do prontuário que foi embora, o fuso de onde a
-- clínica fica e os feriados nacionais já fechados em quem abre.

-- ---------------------------------------------------------------------------------------------------------
-- 1. A pré-consulta volta só a quem a escreveu
-- ---------------------------------------------------------------------------------------------------------
-- O passe do aparelho que escreveu por último. Nulo é resposta de antes desta coluna: só quem lê prontuário a vê.
alter table preconsultas add column if not exists aparelho bytea check (octet_length(aparelho) = 32);
-- O link nasceu na mão de quem pode ler a resposta no prontuário.
alter table links add column if not exists le_respostas boolean not null default false;

-- ---------------------------------------------------------------------------------------------------------
-- 2. A senha do prontuário que saiu no arquivo da clínica
-- ---------------------------------------------------------------------------------------------------------
-- Quem levou não lê prontuário, e leva fechado. A senha fica aqui, para quem atende, enquanto a clínica existir.
create table levar_senhas (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  -- A profissão de quem abre. Nulo é a clínica de uma só.
  area text check (length(area) between 2 and 40),
  senha text not null check (length(senha) between 16 and 60),
  pedida_por uuid not null,
  criada_em timestamptz not null default now(),
  primary key (clinica_id, id),
  foreign key (clinica_id, pedida_por) references usuarios
);
create index levar_senhas_ultimas on levar_senhas (clinica_id, criada_em desc, id desc);
select proteger('levar_senhas', 'select, insert');

-- ---------------------------------------------------------------------------------------------------------
-- 3. O fuso de cada lugar
-- ---------------------------------------------------------------------------------------------------------
-- Decreto 2.784/1913 com a Lei 12.876/2013. Brasília vale onde nada diz outra coisa. Fernando de Noronha fica uma hora à
-- frente. Amazonas, Mato Grosso, Mato Grosso do Sul, Rondônia e Roraima, uma hora atrás. O Acre e o oeste do Amazonas, além
-- da linha de Tabatinga a Porto Acre, duas. A lei não lista os municípios dessa linha: entram os dez que estão nas duas
-- listas publicadas, a de novembro de 2013 e a da Justiça Eleitoral. Amaturá, Boca do Acre, Lábrea e Pauini estão numa só:
-- ficam com a hora de Manaus, e a clínica troca em Dados da clínica.
create function fuso_do_lugar(p_uf text, p_ibge text default null) returns text language sql immutable parallel safe as $$
  select case
    when p_ibge = '2605459' then 'America/Noronha'
    when p_ibge in ('1300201', '1300607', '1301407', '1301506', '1301654', '1301803', '1301951', '1302306', '1303908', '1304062')
      then 'America/Eirunepe'
    else case upper(btrim(p_uf))
      when 'AC' then 'America/Rio_Branco' when 'AM' then 'America/Manaus' when 'RO' then 'America/Porto_Velho'
      when 'RR' then 'America/Boa_Vista' when 'MT' then 'America/Cuiaba' when 'MS' then 'America/Campo_Grande'
      else 'America/Sao_Paulo' end
  end
$$;

-- Troca o fuso e guarda a hora do relógio do que ainda vem: o horário das 9h continua às 9h. O que já começou ou passou fica
-- no instante em que aconteceu. Devolve quantos horários andaram.
create function troca_fuso(p_clinica uuid, p_fuso text) returns bigint language plpgsql
security definer set search_path = public, pg_temp as $$
declare era text; n bigint; passo text := coalesce(current_setting('app.passo', true), '');
  aviso text := coalesce(current_setting('app.sem_aviso', true), ''); volta text := coalesce(current_setting('app.desfaz', true), '');
begin
  if p_clinica is distinct from nullif(current_setting('app.clinica', true), '')::uuid then
    raise exception 'outra clínica' using errcode = 'insufficient_privilege';
  end if;
  perform fila_da_agenda(p_clinica);
  select fuso into era from clinicas where id = p_clinica for update;
  if era is null or era = p_fuso then return 0; end if;
  -- Para o paciente nada mudou, então ninguém recebe aviso, nem se abre vaga. Também não vira um passo do desfazer: a volta é
  -- escolher o fuso de antes.
  perform set_config('app.passo', '', true), set_config('app.sem_aviso', 'sim', true), set_config('app.desfaz', 'sim', true);
  set constraints sem_choque_profissional, sem_choque_sala, sem_choque_equipamento deferred;
  -- O bloqueio sai do caminho enquanto os horários andam, e volta no lugar novo.
  update bloqueios set inicio = inicio + interval '400 years', fim = fim + interval '400 years'
    where clinica_id = p_clinica and fim > now() and fim < now() + interval '100 years';
  update compromissos set inicio = (inicio at time zone era) at time zone p_fuso, fim = (fim at time zone era) at time zone p_fuso,
      versao = versao + 1
    where clinica_id = p_clinica and inicio > now();
  get diagnostics n = row_count;
  update bloqueios set inicio = ((inicio - interval '400 years') at time zone era) at time zone p_fuso,
      fim = ((fim - interval '400 years') at time zone era) at time zone p_fuso
    where clinica_id = p_clinica and fim > now() + interval '300 years';
  update vagas_abertas set inicio = (inicio at time zone era) at time zone p_fuso, fim = (fim at time zone era) at time zone p_fuso
    where clinica_id = p_clinica and situacao = 'aberta' and inicio > now();
  update clinicas set fuso = p_fuso where id = p_clinica;
  set constraints sem_choque_profissional, sem_choque_sala, sem_choque_equipamento immediate;
  perform set_config('app.passo', passo, true), set_config('app.sem_aviso', aviso, true), set_config('app.desfaz', volta, true);
  return n;
end $$;
revoke execute on function troca_fuso(uuid, text) from public;
grant execute on function troca_fuso(uuid, text) to silvea_app;

-- ---------------------------------------------------------------------------------------------------------
-- 4. Os feriados nacionais
-- ---------------------------------------------------------------------------------------------------------
-- Leis 662/1949, 6.802/1980, 9.093/1995, 10.607/2002 e 14.759/2023. Carnaval e Corpus Christi são ponto facultativo, não
-- feriado: a tela sugere, e a clínica decide.
create function feriados_nacionais(p_ano int) returns table (dia date, nome text) language plpgsql immutable as $$
declare a int := p_ano % 19; b int := p_ano / 100; c int := p_ano % 100; h int; l int; m int; pascoa date;
begin
  h := (19 * a + b - b / 4 - (b - (b + 8) / 25 + 1) / 3 + 15) % 30;
  l := (32 + 2 * (b % 4) + 2 * (c / 4) - h - c % 4) % 7;
  m := (a + 11 * h + 22 * l) / 451;
  pascoa := make_date(p_ano, (h + l - 7 * m + 114) / 31, (h + l - 7 * m + 114) % 31 + 1);
  return query select * from (values (make_date(p_ano, 1, 1), 'Ano-novo'), (pascoa - 2, 'Sexta-feira Santa'),
    (make_date(p_ano, 4, 21), 'Tiradentes'), (make_date(p_ano, 5, 1), 'Dia do Trabalho'), (make_date(p_ano, 9, 7), 'Independência'),
    (make_date(p_ano, 10, 12), 'Nossa Senhora Aparecida'), (make_date(p_ano, 11, 2), 'Finados'),
    (make_date(p_ano, 11, 15), 'Proclamação da República'), (make_date(p_ano, 11, 20), 'Consciência Negra'),
    (make_date(p_ano, 12, 25), 'Natal')) x(dia, nome);
end $$;

-- Fecha na agenda os que faltam deste ano e os do próximo. O número do bloqueio é o mesmo que a tela usa: reabrir o dia é tirar
-- o feriado, como sempre.
create function fecha_feriados(p_clinica uuid, p_por uuid) returns int language plpgsql
security definer set search_path = public, pg_temp as $$
declare z text := fuso_da_clinica(p_clinica); hoje date; n int;
begin
  hoje := (now() at time zone z)::date;
  with d as (select f.dia, f.nome from generate_series(extract(year from hoje)::int, extract(year from hoje)::int + 1) a,
      lateral feriados_nacionais(a) f where f.dia >= hoje),
    f as (insert into feriados (clinica_id, dia, nome) select p_clinica, d.dia, d.nome from d on conflict do nothing returning dia, nome)
  insert into bloqueios (clinica_id, id, inicio, fim, motivo, sobre_marcados, criado_por)
    select p_clinica, md5('feriado/' || p_clinica::text || '/' || f.dia::text)::uuid, f.dia::timestamp at time zone z,
      (f.dia + 1)::timestamp at time zone z, f.nome, true, p_por from f on conflict do nothing;
  get diagnostics n = row_count;
  return n;
end $$;
revoke execute on function fecha_feriados(uuid, uuid) from public;

-- ---------------------------------------------------------------------------------------------------------
-- 5. A clínica que nasce já sabe a hora e os feriados
-- ---------------------------------------------------------------------------------------------------------
create or replace function prepara_clinica(p_clinica uuid, p_id uuid, p_nome text, p_email text, p_senha_hash text,
  p_tipos jsonb default '[{"nome":"Consulta","duracao_min":45},{"nome":"Retorno","duracao_min":30},{"nome":"Procedimento","duracao_min":30}]') returns boolean
language plpgsql security definer set search_path = public, pg_temp as $$
begin
  perform set_config('app.clinica', p_clinica::text, true);
  if exists (select 1 from usuarios where clinica_id = p_clinica) then
    if exists (select 1 from auditoria where clinica_id = p_clinica)
       or (select count(*) from usuarios where clinica_id = p_clinica) > 1 then
      return false;
    end if;
    update usuarios set senha_hash = p_senha_hash where clinica_id = p_clinica and email = lower(p_email);
    return found;
  end if;
  insert into usuarios (clinica_id, id, nome, email, cargo, senha_hash)
  values (p_clinica, p_id, p_nome, lower(p_email), 'Gerencia', p_senha_hash);
  insert into salas (clinica_id, id, nome, ordem) values (p_clinica, gen_random_uuid(), 'Consultório 1', 1);
  insert into tipos_atendimento (clinica_id, id, nome, duracao_min, cor, retorno_dias, por_video, ordem)
  select p_clinica, gen_random_uuid(), t.nome, t.duracao_min, t.cor, t.retorno_dias, coalesce(t.por_video, false), t.ordem
  from rows from (jsonb_to_recordset(p_tipos) as (nome text, duracao_min smallint, cor text, retorno_dias smallint, por_video boolean))
    with ordinality t(nome, duracao_min, cor, retorno_dias, por_video, ordem);
  insert into horarios_clinica (clinica_id, dia, de_min, ate_min) select p_clinica, d, 480, 1080 from generate_series(1, 5) d;
  insert into canais (clinica_id, id, nome) values (p_clinica, p_id, 'Equipe');
  insert into canal_pessoas (clinica_id, canal_id, usuario_id) values (p_clinica, p_id, p_id);
  -- A primeira senha saiu da plataforma. Ninguém da clínica a deu, então quem consta é a própria pessoa.
  insert into senhas_provisorias (clinica_id, usuario_id, dada_por) values (p_clinica, p_id, p_id);
  perform fecha_feriados(p_clinica, p_id);
  return true;
end $$;

create or replace function abre_clinica(p_clinica uuid, p_usuario uuid, p_pin_hash text, p_quem jsonb, p_termos text,
  p_termos_resumo bytea, p_passe bytea) returns boolean
language plpgsql security definer set search_path = public, pg_temp as $$
declare prof uuid := gen_random_uuid();
begin
  perform set_config('app.clinica', p_clinica::text, true);
  if exists (select 1 from auditoria where clinica_id = p_clinica)
     or (select count(*) from usuarios where clinica_id = p_clinica) <> 1 then
    return false;
  end if;
  update usuarios set pin_hash = p_pin_hash where clinica_id = p_clinica and id = p_usuario;
  if not found then return false; end if;
  delete from senhas_provisorias where clinica_id = p_clinica and usuario_id = p_usuario;
  insert into aceites (clinica_id, versao, usuario_id, texto_resumo) values (p_clinica, p_termos, p_usuario, p_termos_resumo);
  insert into chegada_passes (clinica_id, usuario_id, resumo, expira_em) values (p_clinica, p_usuario, p_passe, now() + interval '10 minutes');
  if p_quem is not null then
    insert into profissionais (clinica_id, id, usuario_id, nome, curto, conselho, sala_id, ordem)
      select p_clinica, prof, p_usuario, p_quem->>'nome', p_quem->>'curto',
        (p_quem->>'conselho') || ' ' || (p_quem->>'numero') || ' ' || (p_quem->>'uf'), (select id from salas where clinica_id = p_clinica limit 1), 1;
    insert into profissionais_ficha (clinica_id, profissional_id, conselho, numero, uf)
      values (p_clinica, prof, p_quem->>'conselho', p_quem->>'numero', p_quem->>'uf');
    insert into profissional_tipos (clinica_id, profissional_id, tipo_id)
      select p_clinica, prof, id from tipos_atendimento where clinica_id = p_clinica and ativo;
    insert into expedientes (clinica_id, id, profissional_id, dia, de_min, ate_min)
      select p_clinica, gen_random_uuid(), prof, dia, de_min, ate_min from horarios_clinica where clinica_id = p_clinica;
    -- O estado do registro é o primeiro lugar que se sabe. O endereço, quando vier, acerta.
    perform troca_fuso(p_clinica, fuso_do_lugar(p_quem->>'uf'));
  end if;
  insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe)
    values (p_clinica, gen_random_uuid(), p_usuario, 'abriu', 'clinica', p_clinica, jsonb_build_object('termos', p_termos));
  return true;
end $$;
