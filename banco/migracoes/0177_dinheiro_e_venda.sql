-- O dinheiro da Silvea com a clínica: devolver sem cobrar de novo, a nota da mensalidade, o aumento avisado antes, o e-mail
-- da compra que se corrige, e a porta que diz o que vende e por que parou.

-- Devolver e parar de cobrar são um pedido só. A linha nasce antes de falar com quem cobra: caiu no meio, a volta termina.
create table if not exists assinatura_devolucoes (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  fatura text not null check (length(fatura) between 3 and 200),
  valor bigint not null check (valor > 0),
  motivo text not null check (length(motivo) between 3 and 300),
  situacao text not null default 'pedida' check (situacao in ('pedida', 'feita', 'recusada')),
  porque text check (length(porque) <= 200),
  por uuid references plataforma_usuarios,
  pedida_em timestamptz not null default now(),
  mudou_em timestamptz not null default now(),
  primary key (clinica_id, id)
);
create unique index if not exists assinatura_devolucoes_uma on assinatura_devolucoes (clinica_id, fatura) where situacao <> 'recusada';
select proteger('assinatura_devolucoes', 'select');
create policy da_plataforma on assinatura_devolucoes to silvea_plataforma using (true) with check (true);
grant select, insert, update on assinatura_devolucoes to silvea_plataforma;

-- O que uma pessoa da Silvea precisa olhar: dinheiro que voltou com a cobrança andando, ou que entrou de clínica encerrada.
alter table assinaturas
  add column if not exists olhar text check (olhar in ('devolvida', 'encerrada')),
  add column if not exists olhar_de text check (length(olhar_de) <= 200),
  add column if not exists olhar_desde timestamptz,
  add column if not exists olhar_visto boolean not null default false,
  add column if not exists email_a_levar boolean not null default false;

-- De quem é a nota da mensalidade. Não vai para quem cobra, nem para registro nenhum.
create table if not exists assinatura_notas (
  clinica_id uuid primary key references clinicas,
  documento text not null check (documento ~ '^([0-9]{11}|[0-9A-Z]{12}[0-9]{2})$'),
  nome text not null check (length(nome) between 2 and 150),
  cep text not null check (cep ~ '^[0-9]{8}$'),
  endereco text not null check (length(endereco) between 2 and 150),
  numero text not null check (length(numero) between 1 and 20),
  complemento text check (length(complemento) between 1 and 80),
  bairro text not null check (length(bairro) between 2 and 80),
  cidade text not null check (length(cidade) between 2 and 80),
  uf text not null check (uf ~ '^[A-Z]{2}$'),
  mudou_em timestamptz not null default now(),
  versao int not null default 1
);
select proteger('assinatura_notas', 'select');
create policy da_plataforma on assinatura_notas to silvea_plataforma using (true) with check (true);
grant select, insert, update on assinatura_notas to silvea_plataforma;

alter table plataforma_faturas
  add column if not exists nota_numero text check (length(nota_numero) between 1 and 40),
  add column if not exists nota_em date,
  add column if not exists nota_valor bigint,
  add column if not exists nota_por uuid references plataforma_usuarios,
  add column if not exists nota_cancelada_em date;

-- O preço que vai subir, avisado trinta dias antes. Valores por mês, sem desconto, com as pessoas a mais.
create table if not exists assinatura_aumentos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  plano_id text not null references planos,
  de bigint not null check (de >= 0),
  para bigint not null check (para > de),
  avisado_em timestamptz not null default now(),
  -- Para quantos e-mails provados o aviso foi. Nenhum: alguém da Silvea precisa falar com a clínica.
  avisados int not null default 0,
  vale_em date not null,
  situacao text not null default 'marcado' check (situacao in ('marcado', 'feito', 'desistiu')),
  por uuid references plataforma_usuarios,
  mudou_em timestamptz not null default now(),
  primary key (clinica_id, id)
);
create unique index if not exists assinatura_aumento_vivo on assinatura_aumentos (clinica_id) where situacao = 'marcado';
select proteger('assinatura_aumentos', 'select');
create policy da_plataforma on assinatura_aumentos to silvea_plataforma using (true) with check (true);
grant select, insert, update on assinatura_aumentos to silvea_plataforma;

-- O que a venda aceita agora. Convite entra com qualquer profissão.
alter table abertura_porta add column if not exists areas text[] not null default '{medica}'
  check (cardinality(areas) between 1 and 40);
grant update (areas) on abertura_porta to silvea_plataforma;

-- Quem quer saber quando a profissão dele abrir: o e-mail, a profissão e a frase que aceitou. Some em um ano.
create table if not exists abertura_interesses (
  id uuid primary key,
  email text not null check (email = lower(email) and length(email) between 3 and 200),
  area text not null check (area ~ '^[a-z_]{2,40}$'),
  aceite text not null check (length(aceite) between 1 and 40),
  em timestamptz not null default now(),
  unique (email, area)
);
alter table abertura_interesses enable row level security;
alter table abertura_interesses force row level security;
create policy da_plataforma on abertura_interesses to silvea_plataforma using (true) with check (true);
grant select, insert, update, delete on abertura_interesses to silvea_plataforma;

-- O endereço de quem nunca pagou: quando sai, e quando saiu.
alter table abertura_visitas
  add column if not exists solta_em date,
  add column if not exists soltou_em timestamptz;

-- As cartas novas, com os tipos que já existem.
do $$ declare antes text; begin
  select string_agg(quote_literal(m), ', ') into antes from (
    select distinct x.m[1] as m from pg_constraint c, regexp_matches(pg_get_constraintdef(c.oid), '''([a-z_0-9]+)''', 'g') x(m)
    where c.conrelid = 'correio_avisos'::regclass and c.conname = 'correio_avisos_tipo_check'
      and x.m[1] not in ('email_corrigido', 'preco', 'endereco_vai')) t;
  execute 'alter table correio_avisos drop constraint correio_avisos_tipo_check, add constraint correio_avisos_tipo_check check (tipo in ('
    || antes || ', ''email_corrigido'', ''preco'', ''endereco_vai''))';
end $$;

create or replace function aviso_de_seguranca(p_tipo text) returns boolean language sql immutable parallel safe as $$
  select p_tipo in ('equipe', 'senha_trocada', 'email_trocado', 'aparelho', 'dois_passos', 'um_passo', 'endereco', 'email_corrigido')
$$;

-- Encerrar quem nunca pagou não é começar: as boas-vindas só saem para quem pagou.
create or replace function avisa_primeiro_pagamento() returns trigger language plpgsql
security definer set search_path = public, pg_temp as $$
begin
  if new.situacao <> 'encerrada' then perform avisa_que_abriu(new.clinica_id); end if;
  return null;
end $$;

-- De quem é o e-mail da compra: quem abriu a clínica, a gerência que está no contrato, ou a única gerência que há.
create or replace function quem_comprou(p_clinica uuid) returns table (usuario_id uuid, nome text, email text, confirmado boolean)
language plpgsql security definer set search_path = public, pg_temp as $$
declare antes text := current_setting('app.clinica', true);
begin
  perform set_config('app.clinica', p_clinica::text, true);
  return query select u.id, u.nome, u.email,
      exists (select from emails_confirmados k where k.clinica_id = u.clinica_id and k.usuario_id = u.id and k.email = u.email)
    from usuarios u join contratos c on c.clinica_id = u.clinica_id
    where u.clinica_id = p_clinica and u.ativo and (u.cargo = 'Gerencia' or u.id = quem_abriu(p_clinica))
      and (u.id = quem_abriu(p_clinica) or u.email = c.email
        or (select count(*) from usuarios g where g.clinica_id = p_clinica and g.ativo and g.cargo = 'Gerencia') = 1)
    order by (u.id = quem_abriu(p_clinica)) is true desc, (u.email = c.email) is true desc, u.id limit 1;
  perform set_config('app.clinica', coalesce(antes, ''), true);
end $$;

-- Troca o e-mail de quem comprou. O link que foi para o endereço de antes morre, o que ainda ia sair vai para o certo, e
-- uma carta pede a prova do novo. Pela Silvea, o de antes também fica sabendo e a pessoa entra de novo.
create or replace function corrige_email(p_clinica uuid, p_usuario uuid, p_email text, p_pela_silvea boolean) returns text
language plpgsql security definer set search_path = public, pg_temp as $$
declare era text; provou boolean; antes text := current_setting('app.clinica', true); agora text := extract(epoch from clock_timestamp())::text;
begin
  perform set_config('app.clinica', p_clinica::text, true);
  -- Trocar o e-mail é poder pedir senha nova. O de quem atende não se troca por aqui: só o de quem comprou, e o da própria
  -- gerência enquanto ela não provou o seu.
  select u.email into era from usuarios u where u.clinica_id = p_clinica and u.id = p_usuario and u.ativo
    and (u.id = (select q.usuario_id from quem_comprou(p_clinica) q) or (u.cargo = 'Gerencia' and not p_pela_silvea)) for update;
  provou := exists (select from emails_confirmados k where k.clinica_id = p_clinica and k.usuario_id = p_usuario and k.email = era);
  -- A própria pessoa só corrige o que ainda não provou: depois disso, quem troca é a conta dela, com a prova.
  if era is null or era = p_email or (provou and not p_pela_silvea) then
    perform set_config('app.clinica', coalesce(antes, ''), true);
    return null;
  end if;
  update usuarios set email = p_email, versao = versao + 1 where clinica_id = p_clinica and id = p_usuario;
  delete from emails_links where clinica_id = p_clinica and usuario_id = p_usuario;
  update correio set resumo = null, expira_em = null, situacao = 'saiu' where clinica_id = p_clinica and usuario_id = p_usuario;
  update correio_avisos set email = p_email where clinica_id = p_clinica and usuario_id = p_usuario and situacao = 'espera'
    and tipo not in ('email_trocado', 'email_corrigido');
  update correio_avisos set situacao = 'desistiu' where clinica_id = p_clinica and usuario_id = p_usuario and situacao = 'espera'
    and tipo = 'email_corrigido';
  insert into correio_avisos (clinica_id, tipo, usuario_id, email, chave, vale_ate)
    values (p_clinica, 'email_corrigido', p_usuario, p_email, agora || ' ' || p_usuario, now() + interval '2 days');
  update contratos set email = p_email, versao = versao + 1 where clinica_id = p_clinica and email = era;
  update assinaturas set email_a_levar = true, proxima_em = least(proxima_em, now()) where clinica_id = p_clinica;
  if p_pela_silvea then
    if not provou then
      insert into correio_avisos (clinica_id, tipo, usuario_id, email, chave, dados, vale_ate)
        values (p_clinica, 'email_trocado', p_usuario, era, agora || ' silvea ' || p_usuario,
          jsonb_build_object('novo', left(p_email, 1) || '***' || substring(p_email from '@.*$')), now() + interval '2 days');
    end if;
    delete from sessoes where clinica_id = p_clinica and usuario_id = p_usuario;
    delete from fator_passes where clinica_id = p_clinica and usuario_id = p_usuario;
    delete from aparelhos_confiaveis where clinica_id = p_clinica and usuario_id = p_usuario;
    delete from chegada_passes where clinica_id = p_clinica;
  end if;
  insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe)
    values (p_clinica, gen_random_uuid(), case when not p_pela_silvea then p_usuario end, 'corrigiu_email', 'usuario', p_usuario,
      jsonb_build_object('pela_silvea', p_pela_silvea));
  perform set_config('app.clinica', coalesce(antes, ''), true);
  return era;
end $$;

-- Duas semanas sem pagar: avisa. Mais uma, e o endereço fica livre para outra clínica. Sem e-mail ligado ninguém seria
-- avisado, e nada se solta. Quem está com a página de pagamento aberta, ou já assinou, fica.
create or replace function solta_enderecos() returns table (clinica uuid, slug text) language plpgsql
security definer set search_path = public, pg_temp as $$
declare v record; hoje date := (now() at time zone 'America/Sao_Paulo')::date; antes text := current_setting('app.clinica', true);
begin
  if not correio_ligado() then return; end if;
  for v in select x.id, x.clinica_id, x.solta_em, c.slug as era from abertura_visitas x
      join contratos k on k.clinica_id = x.clinica_id join clinicas c on c.id = x.clinica_id
      where x.soltou_em is null and k.a_pagar and k.situacao = 'suspensa' and x.mexida_em < now() - interval '14 days'
        and (x.solta_em is null or x.solta_em <= hoje)
        and not exists (select from assinaturas a where a.clinica_id = x.clinica_id and a.fora is not null)
        and not exists (select from assinatura_tentativas t where t.clinica_id = x.clinica_id and t.situacao = 'aberta' and t.expira_em > now())
      order by x.mexida_em limit 50 for update of k skip locked loop
    perform set_config('app.clinica', v.clinica_id::text, true);
    if v.solta_em is null then
      update abertura_visitas set solta_em = hoje + 7 where id = v.id;
      insert into correio_avisos (clinica_id, tipo, usuario_id, email, chave, dados, vale_ate)
        select u.clinica_id, 'endereco_vai', u.id, u.email, 'vai', jsonb_build_object('em', hoje + 7), now() + interval '3 days'
        from usuarios u where u.clinica_id = v.clinica_id and u.id = quem_abriu(v.clinica_id) and u.ativo
        on conflict do nothing;
    else
      update abertura_visitas set soltou_em = now() where id = v.id;
      update clinicas c set slug = 'solto-' || left(md5(v.clinica_id::text), 20), versao = c.versao + 1 where c.id = v.clinica_id;
      update contratos k set situacao = 'encerrada', versao = k.versao + 1,
        aviso = 'O primeiro pagamento não chegou, e o endereço desta clínica foi solto. Para usar a Silvea, abra outra clínica.'
        where k.clinica_id = v.clinica_id;
      clinica := v.clinica_id; slug := v.era;
      return next;
    end if;
  end loop;
  perform set_config('app.clinica', coalesce(antes, ''), true);
end $$;

do $$ declare f text; begin
  foreach f in array array['quem_comprou(uuid)', 'corrige_email(uuid, uuid, text, boolean)', 'solta_enderecos()'] loop
    execute format('revoke execute on function %s from public', f);
    execute format('grant execute on function %s to silvea_plataforma', f);
  end loop;
end $$;

-- O plano que encarece para todas: quem já paga segue no preço de antes até o dia do aumento que se marcou.
create or replace function plano_de_antes() returns trigger language plpgsql set search_path to 'public', 'pg_temp' as $$
declare modo text; k contratos; v_lim jsonb; v_leva text[]; v_valor bigint; v_de boolean; assinado bigint; paga boolean;
begin
  -- Todos antes de mexer no primeiro: a receita é um por vez, e quem a espera não pode estar com o próximo na mão.
  perform 1 from contratos where plano_id = new.id order by clinica_id for update;
  for k in select * from contratos where plano_id = new.id order by clinica_id loop
    -- Quem encerrou não ganha nada para guardar. O que já guardava segue a conta, para não voltar preso a algo pior.
    modo := case when k.situacao = 'encerrada' then '' else coalesce(current_setting('app.quem_ja_esta', true), '') end;
    paga := k.situacao in ('ativa', 'atencao', 'suspensa') and k.teste_ate is null and not k.a_pagar;
    select coalesce(jsonb_object_agg(r, tinha), '{}') into v_lim
      from unnest(limites_que_existem()) r,
        lateral (select k.limites_de_antes ? r as guardado, new.limites -> r is distinct from old.limites -> r as mudou, (new.limites ->> r)::int as agora) x,
        lateral (select case when x.guardado then k.limites_de_antes -> r else coalesce(old.limites -> r, 'null') end as tinha) y
      where x.agora is not null and coalesce((y.tinha #>> '{}')::int > x.agora, true)
        and case when x.mudou then modo = 'fica' or (x.guardado and modo <> 'muda') else x.guardado end;
    select coalesce(array_agg(m order by m), '{}') into v_leva from unnest(new.fora) m
      where case when m = any (old.fora) then m = any (k.leva_de_antes) else modo = 'fica' end;
    v_valor := k.valor; v_de := k.valor_de_antes;
    if new.preco <> old.preco and (v_valor is null or v_de) then
      assinado := preco_assinado(k.clinica_id);
      if assinado is not null then
        -- Quem assina paga o que assinou, mude o plano para o que mudar: o fornecedor cobra sempre o valor da assinatura.
        v_valor := nullif(assinado, new.preco); v_de := v_valor is not null;
      elsif v_valor is null then
        if old.preco > 0 and modo in ('fica', 'muda') and new.preco > old.preco and paga then
          v_valor := old.preco; v_de := true;
        end if;
      elsif v_valor >= new.preco or (modo = 'muda' and not paga) then
        v_valor := null; v_de := false;
      end if;
    end if;
    if (v_lim, v_leva, v_valor, v_de) is distinct from (k.limites_de_antes, k.leva_de_antes, k.valor, k.valor_de_antes) then
      -- `larga_o_de_antes` toma por combinado à mão o valor que muda com a marca parada: aqui a marca é esta mesma.
      perform set_config('app.o_de_antes', 'sim', true);
      update contratos set limites_de_antes = v_lim, leva_de_antes = v_leva, valor = v_valor, valor_de_antes = v_de, versao = versao + 1 where clinica_id = k.clinica_id;
      perform set_config('app.o_de_antes', '', true);
    end if;
  end loop;
  return null;
end $$;

-- Para quantas pessoas da gerência o aviso do aumento acabou de ir.
create or replace function preco_avisado(p_clinica uuid, p_aumento uuid) returns int language plpgsql
security definer set search_path = public, pg_temp as $$
declare n int; antes text := current_setting('app.clinica', true);
begin
  perform set_config('app.clinica', p_clinica::text, true);
  select count(*) into n from correio_avisos a where a.clinica_id = p_clinica and a.tipo = 'preco' and a.chave = p_aumento || ' ' || a.usuario_id;
  perform set_config('app.clinica', coalesce(antes, ''), true);
  return n;
end $$;
revoke execute on function preco_avisado(uuid, uuid) from public;
grant execute on function preco_avisado(uuid, uuid) to silvea_plataforma;
