-- Os avisos por e-mail. Além do link da senha e do código (0137), a Silvea avisa quando algo muda na conta da pessoa, na
-- clínica ou no horário do paciente. O do paciente nasce desligado: o módulo `email_paciente` só funciona onde o painel
-- libera, clínica por clínica.

-- Um aviso por assunto: a `chave` diz qual é, e o mesmo não entra duas vezes. Do paciente fica só qual horário, documento
-- ou recibo: quem ele é e para onde vai se lê na hora de mandar, dentro da clínica dele.
create table correio_avisos (
  clinica_id uuid not null references clinicas,
  id uuid not null default id_em_ordem(),
  tipo text not null check (tipo in ('boas_vindas', 'equipe', 'senha_trocada', 'email_trocado', 'aparelho', 'dois_passos',
    'um_passo', 'ajuda', 'plano', 'vencimento', 'instavel', 'de_volta', 'horario', 'lembrete', 'documento', 'recibo')),
  usuario_id uuid,
  email text check (length(email) between 3 and 200),
  alvo_id uuid,
  chave text not null check (length(chave) between 1 and 120),
  -- O que não dá para ler depois, como o horário que a pessoa já sabia. Nunca nome nem saúde.
  dados jsonb not null default '{}' check (jsonb_typeof(dados) = 'object' and length(dados::text) <= 1000),
  situacao text not null default 'espera' check (situacao in ('espera', 'saiu', 'desistiu')),
  -- Mudou enquanto a mensagem saía: a volta que o carteiro pegou não fecha a nova.
  versao int not null default 1,
  tentativas smallint not null default 0,
  proxima_em timestamptz not null default now(),
  -- Depois disto o aviso só confunde, e não sai mais.
  vale_ate timestamptz not null,
  criado_em timestamptz not null default now(),
  saiu_em timestamptz,
  primary key (clinica_id, id),
  unique (clinica_id, tipo, chave),
  foreign key (clinica_id, usuario_id) references usuarios on delete cascade,
  check ((usuario_id is null) = (email is null)),
  check ((tipo in ('horario', 'lembrete', 'documento', 'recibo')) = (alvo_id is not null)),
  check ((usuario_id is null) = (alvo_id is not null))
);
create index correio_avisos_na_fila on correio_avisos (proxima_em) where situacao = 'espera';
create index correio_avisos_que_sairam on correio_avisos (saiu_em) where saiu_em is not null;
select proteger('correio_avisos', 'select, insert, update');

-- Estes nunca esperam o limite do dia: é por eles que a pessoa descobre que mexeram na conta dela.
create function aviso_de_seguranca(p_tipo text) returns boolean language sql immutable parallel safe as $$
  select p_tipo in ('equipe', 'senha_trocada', 'email_trocado', 'aparelho', 'dois_passos', 'um_passo')
$$;

-- Avisa uma pessoa da clínica aberta. Só no endereço que ela provou que é dela.
create function avisa_pessoa(p_usuario uuid, p_tipo text, p_chave text, p_dados jsonb, p_vale interval) returns void
language sql as $$
  insert into correio_avisos (clinica_id, tipo, usuario_id, email, chave, dados, vale_ate)
  select u.clinica_id, p_tipo, u.id, u.email, p_chave, p_dados, now() + p_vale
  from usuarios u join emails_confirmados k on k.clinica_id = u.clinica_id and k.usuario_id = u.id and k.email = u.email
  where u.id = p_usuario and u.ativo
  on conflict do nothing
$$;

-- O painel avisa a gerência de uma clínica, ou só uma pessoa dela, sem ler quem é.
create function avisa_da_silvea(p_clinica uuid, p_usuario uuid, p_tipo text, p_chave text, p_dados jsonb,
  p_quando timestamptz, p_vale timestamptz) returns void language sql
security definer set search_path = public, pg_temp as $$
  insert into correio_avisos (clinica_id, tipo, usuario_id, email, chave, dados, proxima_em, vale_ate)
  select u.clinica_id, p_tipo, u.id, u.email, p_chave || ' ' || u.id, p_dados, p_quando, p_vale
  from usuarios u join emails_confirmados k on k.clinica_id = u.clinica_id and k.usuario_id = u.id and k.email = u.email
    join clinicas c on c.id = u.clinica_id and c.ativa
  where u.clinica_id = p_clinica and u.ativo and (u.id = p_usuario or p_usuario is null and u.cargo = 'Gerencia')
  on conflict do nothing
$$;

-- O e-mail ao paciente pode estar ligado nesta clínica? A conta inteira se refaz na hora de
-- mandar; esta é a pergunta barata, para a agenda de quem não usa não pagar nada.
create function email_ao_paciente(p_clinica uuid) returns boolean language sql stable as $$
  select case coalesce((select m.estado from modulos_clinica m where m.clinica_id = p_clinica and m.modulo = 'email_paciente'), '')
    when 'desligado' then false
    when '' then exists (select from recursos_clinica x where x.clinica_id = p_clinica and x.modulo = 'email_paciente' and x.estado = 'ligado'
      and (x.ate is null or x.ate >= (now() at time zone 'America/Sao_Paulo')::date))
    else true end
$$;

-- O documento ou o recibo que acabou de nascer. Dois minutos de folga: o que for cancelado logo não chega a sair.
create function avisa_sobre(p_tipo text, p_alvo uuid) returns void language sql as $$
  insert into correio_avisos (clinica_id, tipo, alvo_id, chave, proxima_em, vale_ate)
  select clinica_atual(), p_tipo, p_alvo, p_alvo::text, now() + interval '2 minutes', now() + interval '2 days'
  where email_ao_paciente(clinica_atual())
  on conflict do nothing
$$;

-- O horário tem um aviso só, que volta à fila quando ele muda. `dito` é o que a pessoa já sabe: na hora de mandar, a
-- diferença entre isso e a agenda diz se é marcado, mudou ou cancelado. Marcou e desmarcou em dois minutos, não sai nada.
create function avisa_do_horario() returns trigger language plpgsql as $$
declare era compromissos; ficou compromissos; c compromissos; dito jsonb; sabe boolean := false; de_quem jsonb := '{}';
begin
  if tg_op <> 'INSERT' then era := old; end if;
  if tg_op <> 'DELETE' then ficou := new; end if;
  c := case when tg_op = 'DELETE' then era else ficou end;
  if greatest(era.inicio, ficou.inicio) <= now() or c.pelo_atendimento or coalesce(current_setting('app.sem_aviso', true), '') = 'sim'
     or not email_ao_paciente(c.clinica_id) then
    return null;
  end if;
  -- Foi a própria pessoa, pelo celular: ela já sabe.
  if tg_op = 'UPDATE' and era.inicio = ficou.inicio then
    sabe := coalesce(case when ficou.situacao = 'cancelado' then ficou.motivo in ('Desmarcou pelo celular', 'Pediu outro dia pelo celular')
      else ficou.motivo = 'Confirmou pelo celular' end, false);
  end if;
  if sabe then
    dito := jsonb_build_object('inicio', ficou.inicio, 'vivo', ficou.situacao <> 'cancelado');
  elsif era.id is not null then
    dito := jsonb_build_object('inicio', era.inicio, 'vivo', era.situacao <> 'cancelado');
  end if;
  -- Apagado, o horário não conta mais de quem era: fica só o número da ficha.
  if tg_op = 'DELETE' then de_quem := jsonb_build_object('paciente', era.paciente_id); end if;
  insert into correio_avisos as a (clinica_id, tipo, alvo_id, chave, dados, situacao, proxima_em, vale_ate)
  values (c.clinica_id, 'horario', c.id, c.id::text, de_quem || case when dito is null then '{}' else jsonb_build_object('dito', dito) end,
    case when sabe then 'desistiu' else 'espera' end, now() + interval '2 minutes', greatest(era.inicio, ficou.inicio))
  on conflict (clinica_id, tipo, chave) do update set
    dados = case when sabe then excluded.dados else a.dados || de_quem end, situacao = excluded.situacao, proxima_em = excluded.proxima_em,
    vale_ate = greatest(a.vale_ate, excluded.vale_ate), tentativas = 0, versao = a.versao + 1;
  return null;
end $$;
create trigger avisa_por_email_ao_criar after insert or delete on compromissos for each row execute function avisa_do_horario();
create trigger avisa_por_email_ao_mudar after update on compromissos for each row
  when (old.inicio is distinct from new.inicio or (old.situacao = 'cancelado') <> (new.situacao = 'cancelado'))
  execute function avisa_do_horario();

-- Trocaram o e-mail da conta: quem fica sabendo é o endereço de antes, que é onde a pessoa ainda lê.
create function avisa_email_trocado() returns trigger language plpgsql
security definer set search_path = public, pg_temp as $$
begin
  insert into correio_avisos (clinica_id, tipo, usuario_id, email, chave, dados, vale_ate)
  select k.clinica_id, 'email_trocado', k.usuario_id, k.email, extract(epoch from clock_timestamp())::text || ' ' || k.usuario_id,
    jsonb_build_object('novo', left(new.email, 1) || '***' || substring(new.email from '@.*$')), now() + interval '2 days'
  from emails_confirmados k where k.clinica_id = old.clinica_id and k.usuario_id = old.id and k.email = old.email
  on conflict do nothing;
  return null;
end $$;
create trigger avisa_email_trocado after update on usuarios for each row when (old.email is distinct from new.email)
  execute function avisa_email_trocado();

-- A falha que uma pessoa pôs na página de situação chega à gerência de toda clínica. Voltou, sabe quem foi avisado.
create function avisa_incidente() returns trigger language plpgsql
security definer set search_path = public, pg_temp as $$
begin
  if new.publico and new.fechou_em is null then
    perform avisa_da_silvea(c.id, null, 'instavel', new.id::text,
      jsonb_build_object('em', new.abriu_em, 'o_que', left(new.titulo_publico, 120)), now() + interval '1 minute', now() + interval '2 hours')
    from clinicas c where c.ativa;
    return null;
  end if;
  update correio_avisos set situacao = 'desistiu', versao = versao + 1
  where tipo = 'instavel' and situacao = 'espera' and chave like new.id || ' %';
  if new.publico then
    insert into correio_avisos (clinica_id, tipo, usuario_id, email, chave, dados, vale_ate)
    select a.clinica_id, 'de_volta', a.usuario_id, a.email, a.chave, a.dados || jsonb_build_object('voltou', new.fechou_em), now() + interval '6 hours'
    from correio_avisos a where a.tipo = 'instavel' and a.saiu_em is not null and a.chave like new.id || ' %'
    on conflict do nothing;
  end if;
  return null;
end $$;
create trigger avisa_incidente_novo after insert on plataforma_incidentes for each row when (new.publico) execute function avisa_incidente();
create trigger avisa_incidente after update on plataforma_incidentes for each row
  when (old.publico is distinct from new.publico or old.fechou_em is distinct from new.fechou_em) execute function avisa_incidente();

-- Não há mensalidade a lembrar: quem assina, ou já assinou, é avisado por quem cobra e por Meu plano, e o mês pago não se cobra.
-- Vale ao pôr na fila e de novo na hora de mandar, porque a clínica pode pagar ou assinar no meio.
create function sem_mensalidade_a_lembrar(p_clinica uuid, p_dia date) returns boolean language sql stable as $$
  select exists (select from assinaturas s where s.clinica_id = p_clinica and s.situacao <> 'espera')
    or exists (select from plataforma_faturas f where f.clinica_id = p_clinica and f.mes = date_trunc('month', p_dia)::date
      and f.situacao in ('paga', 'perdoada'))
$$;
revoke execute on function sem_mensalidade_a_lembrar(uuid, date) from public;

-- O que está na hora, uma vez cada, com três minutos para quem pegou. Segurança vai na frente e não conta no limite do dia.
create function avisos_na_vez(p_cabem int, p_por_dia int)
returns table (clinica uuid, id uuid, tipo text, usuario uuid, para text, alvo uuid, dados jsonb, versao int, casa text, dominio text,
  criado_em timestamptz, fuso int)
language sql security definer set search_path = public, pg_temp as $$
  with velhos as (
    update correio_avisos a set situacao = 'desistiu'
    where a.situacao = 'espera' and a.proxima_em <= now() and (a.vale_ate < now()
      or case when a.tipo = 'vencimento' then sem_mensalidade_a_lembrar(a.clinica_id, (a.dados ->> 'dia')::date) else false end
      or not exists (select from clinicas c where c.id = a.clinica_id and c.ativa and not (c.suspensa and a.alvo_id is not null))
      or a.usuario_id is not null and a.tipo <> 'email_trocado' and not exists (
        select from usuarios u where u.clinica_id = a.clinica_id and u.id = a.usuario_id and u.ativo and u.email = a.email))
  ), hoje as (
    select count(*) as n from correio_avisos a where not aviso_de_seguranca(a.tipo)
      and a.saiu_em >= date_trunc('day', now() at time zone 'America/Sao_Paulo') at time zone 'America/Sao_Paulo'
  ), vez as (
    select a.clinica_id, a.id, c.slug, c.dominio,
      extract(epoch from (now() at time zone c.fuso) - (now() at time zone 'UTC'))::int as fuso from correio_avisos a
    join clinicas c on c.id = a.clinica_id and c.ativa and not (c.suspensa and a.alvo_id is not null)
    where a.situacao = 'espera' and a.proxima_em <= now() and a.vale_ate >= now()
      and not case when a.tipo = 'vencimento' then sem_mensalidade_a_lembrar(a.clinica_id, (a.dados ->> 'dia')::date) else false end
      and (aviso_de_seguranca(a.tipo) or (select n from hoje) < p_por_dia)
      and (a.usuario_id is null or a.tipo = 'email_trocado' or exists (
        select from usuarios u where u.clinica_id = a.clinica_id and u.id = a.usuario_id and u.ativo and u.email = a.email))
    order by aviso_de_seguranca(a.tipo) desc, a.proxima_em limit p_cabem for update of a skip locked
  )
  update correio_avisos a set proxima_em = now() + interval '3 minutes' from vez v
  where a.clinica_id = v.clinica_id and a.id = v.id
  returning a.clinica_id, a.id, a.tipo, a.usuario_id, a.email, a.alvo_id, a.dados, a.versao, v.slug, v.dominio, a.criado_em, v.fuso
$$;

-- Resolvido: saiu, ou não havia o que dizer. `p_dito` é o que a pessoa passou a saber do horário.
create function aviso_resolvido(p_clinica uuid, p_id uuid, p_versao int, p_saiu boolean, p_dito jsonb) returns void language sql
security definer set search_path = public, pg_temp as $$
  update correio_avisos set dados = case when p_dito is null then dados else dados || jsonb_build_object('dito', p_dito) end,
    saiu_em = case when p_saiu then now() else saiu_em end,
    situacao = case when versao <> p_versao then situacao when p_saiu then 'saiu' else 'desistiu' end
  where clinica_id = p_clinica and id = p_id
$$;

create function aviso_falhou(p_clinica uuid, p_id uuid, p_versao int, p_de_vez boolean) returns void language sql
security definer set search_path = public, pg_temp as $$
  update correio_avisos set situacao = case when p_de_vez then 'desistiu' else 'espera' end, tentativas = least(tentativas + 1, 100),
    proxima_em = now() + least(interval '10 minutes', interval '20 seconds' * power(2, least(tentativas, 6)))
  where clinica_id = p_clinica and id = p_id and versao = p_versao and situacao = 'espera'
$$;

-- O que ninguém dispara, porque é o dia que chega: a mensalidade perto de vencer e o horário de amanhã.
create function prepara_avisos() returns void language plpgsql
security definer set search_path = public, pg_temp as $$
declare hoje date := (now() at time zone 'America/Sao_Paulo')::date;
begin
  -- Quem está em teste não deve nada, e quem assina ou já pagou não precisa de lembrete.
  perform avisa_da_silvea(v.clinica_id, null, 'vencimento', to_char(v.vence, 'YYYY-MM'), jsonb_build_object('dia', v.vence),
    greatest(now(), (hoje + time '09:00') at time zone 'America/Sao_Paulo'), (v.vence + 1)::timestamp at time zone 'America/Sao_Paulo')
  from (select k.clinica_id, k.teste_ate, (date_trunc('month', hoje) + case when k.dia_vence < extract(day from hoje) then interval '1 month' else interval '0' end)::date
      + k.dia_vence - 1 as vence from contratos k where k.situacao in ('ativa', 'atencao')) v
  where v.vence <= hoje + 3 and coalesce(v.teste_ate, hoje - 1) < v.vence and coalesce(receita_vale(v.clinica_id, v.vence), 0) > 0
    and not sem_mensalidade_a_lembrar(v.clinica_id, v.vence);

  -- De dia, na hora da clínica. Quem marcou nas últimas 24 horas acabou de receber o aviso.
  insert into correio_avisos (clinica_id, tipo, alvo_id, chave, vale_ate)
  select h.clinica_id, 'lembrete', h.id, h.id || ' ' || (h.inicio at time zone c.fuso)::date,
    ((now() at time zone c.fuso)::date + time '20:00') at time zone c.fuso
  from clinicas c join compromissos h on h.clinica_id = c.id and h.situacao in ('marcado', 'confirmado')
    and h.inicio >= ((now() at time zone c.fuso)::date + 1)::timestamp at time zone c.fuso
    and h.inicio < ((now() at time zone c.fuso)::date + 2)::timestamp at time zone c.fuso
  where c.ativa and not c.suspensa and email_ao_paciente(c.id) and extract(hour from now() at time zone c.fuso) between 9 and 19
    and not exists (select from correio_avisos a where a.clinica_id = h.clinica_id and a.tipo = 'horario' and a.chave = h.id::text
      and (a.situacao = 'espera' or a.saiu_em > now() - interval '1 day'))
  on conflict do nothing;
end $$;

-- O que já não serve sai, com o correio ligado ou não.
create function limpa_avisos() returns void language sql security definer set search_path = public, pg_temp as $$
  delete from correio_avisos where greatest(vale_ate, criado_em, saiu_em) < now() - interval '40 days'
$$;

create or replace function correio_esperando() returns bigint language sql stable
security definer set search_path = public, pg_temp as $$
  select (select count(*) from correio where situacao = 'espera' and pedido_em >= now() - interval '1 hour')
    + (select count(*) from correio_avisos where situacao = 'espera' and proxima_em <= now() and vale_ate >= now())
$$;

do $$ declare f text; begin
  foreach f in array array['avisa_da_silvea(uuid, uuid, text, text, jsonb, timestamptz, timestamptz)', 'avisos_na_vez(int, int)',
      'aviso_resolvido(uuid, uuid, int, boolean, jsonb)', 'aviso_falhou(uuid, uuid, int, boolean)', 'prepara_avisos()', 'limpa_avisos()'] loop
    execute format('revoke execute on function %s from public', f);
    execute format('grant execute on function %s to silvea_plataforma', f);
  end loop;
end $$;
revoke execute on function avisa_email_trocado(), avisa_incidente() from public;

-- O link que vai no e-mail vive ao lado do que a recepção mandou: um não derruba o outro. O índice que
-- permite isso vem na 0141, sem travar a tabela, e o de antes sai na 0142.
alter table links add por_email boolean not null default false;

-- Desligado em todas até o painel liberar.
insert into recursos (modulo, alcance, porcentagem) values ('email_paciente', 'parte', 0);
