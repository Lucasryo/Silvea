-- A ficha de quem atende não muda de dono, a prova vale para o prontuário, e a leitura de um arquivo não recomeça para sempre.

-- ---------------------------------------------------------------------------------------------------------
-- 1. Quantas vezes se começou a ler este arquivo
-- ---------------------------------------------------------------------------------------------------------
-- A leitura que chega ao fim, ou que diz o que há de errado, não se repete. Conta a que o servidor deixou pela metade.
alter table mudanca_arquivos add column if not exists leituras smallint not null default 0;

-- ---------------------------------------------------------------------------------------------------------
-- 2. De quem é a ficha de quem atende
-- ---------------------------------------------------------------------------------------------------------
-- `dona` é a última conta que esteve na ficha: continua dita quando a conta sai, para a volta ser só dela.
alter table profissionais add column if not exists dona uuid;
update profissionais set dona = usuario_id where dona is null and usuario_id is not null;
update profissionais p set dona = coalesce(
    (select r.assinada_por from receitas r where r.clinica_id = p.clinica_id and r.profissional_id = p.id and r.assinada_por is not null order by r.assinada_em desc limit 1),
    (select a.encerrado_por from atendimentos a where a.clinica_id = p.clinica_id and a.profissional_id = p.id and a.encerrado_por is not null order by a.encerrado_em desc limit 1))
  where p.dona is null;

-- Os registros com que esta ficha já escreveu. O número pode ser acertado depois, e o de antes continua sendo dela.
alter table registros_a_conferir add column if not exists assinou_com text[] not null default '{}';

-- A pessoa disse, com o PIN dela, que vai passar a usar outra conta. Vale uma troca, por quinze minutos.
alter table sessoes add column if not exists troca_em timestamptz;

create or replace function ficha_escreveu(p_clinica uuid, p_profissional uuid) returns boolean language sql stable as $$
  select exists (select from atendimentos x where x.clinica_id = p_clinica and x.profissional_id = p_profissional)
    or exists (select from receitas x where x.clinica_id = p_clinica and x.profissional_id = p_profissional)
    or exists (select from documentos x where x.clinica_id = p_clinica and x.profissional_id = p_profissional)
    or exists (select from infusoes x where x.clinica_id = p_clinica and x.profissional_id = p_profissional)
    or exists (select from tratamentos x where x.clinica_id = p_clinica and x.profissional_id = p_profissional)
    or exists (select from planos_alimentares x where x.clinica_id = p_clinica and x.profissional_id = p_profissional)
    or exists (select from visitas_tecnicas x where x.clinica_id = p_clinica and x.profissional_id = p_profissional)
    or exists (select from cirurgias x where x.clinica_id = p_clinica and x.profissional_id = p_profissional)
    or exists (select from imagem_pedidos x where x.clinica_id = p_clinica and x.profissional_id = p_profissional)
$$;

-- Vale para a tela, para o desfazer e para o que vier: a regra mora na linha.
create or replace function ficha_e_da_dona() returns trigger language plpgsql as $$
declare era uuid := coalesce(old.usuario_id, old.dona);
begin
  if new.usuario_id is null then
    new.dona := era;
    return new;
  end if;
  if era is not null and new.usuario_id <> era and ficha_escreveu(new.clinica_id, new.id) then
    update sessoes set troca_em = null where clinica_id = new.clinica_id and usuario_id = era and troca_em > now() - interval '15 minutes';
    if not found then
      raise exception 'ficha que já assinou não muda de conta' using errcode = 'check_violation', constraint = 'ficha_tem_dona', table = 'profissionais';
    end if;
  end if;
  new.dona := new.usuario_id;
  return new;
end $$;
drop trigger if exists ficha_e_da_dona on profissionais;
create trigger ficha_e_da_dona before update on profissionais for each row
  when (old.usuario_id is distinct from new.usuario_id) execute function ficha_e_da_dona();
create or replace function ficha_nasce_com_dona() returns trigger language plpgsql as $$
begin
  new.dona := coalesce(new.usuario_id, new.dona);
  return new;
end $$;
drop trigger if exists ficha_nasce_com_dona on profissionais;
create trigger ficha_nasce_com_dona before insert on profissionais for each row execute function ficha_nasce_com_dona();

-- A conta que tinha a ficha sabe toda vez, e quem atende também: ao sair, ao entrar e ao voltar.
create or replace function avisa_ficha_mudou() returns trigger language plpgsql as $$
declare
  quem uuid := nullif(current_setting('app.quem', true), '')::uuid;
  era uuid := coalesce(old.usuario_id, old.dona);
  dados jsonb := jsonb_strip_nulls(jsonb_build_object('nome', new.nome, 'registro', new.conselho, 'por', quem, 'pessoa', new.usuario_id));
  chave text := new.id || ' ' || clock_timestamp();
begin
  insert into avisos_da_conta (clinica_id, usuario_id, tipo, chave, dados)
    select u.clinica_id, u.id, 'sua_ficha', chave, dados from usuarios u
    where u.clinica_id = new.clinica_id and u.id = era and u.ativo and u.id is distinct from quem
    on conflict do nothing;
  if new.usuario_id is not null then
    insert into avisos_da_conta (clinica_id, usuario_id, tipo, chave, dados)
      select u.clinica_id, u.id, 'ficha_mudou', chave, dados from usuarios u
      where u.clinica_id = new.clinica_id and u.ativo and u.id is distinct from quem and u.id is distinct from era
        and (u.id = new.usuario_id or exists (select from profissionais p where p.clinica_id = u.clinica_id and p.usuario_id = u.id and p.ativo))
      on conflict do nothing;
  end if;
  return null;
end $$;
drop trigger if exists avisa_ficha_mudou on profissionais;
create trigger avisa_ficha_mudou after update on profissionais for each row
  when (old.usuario_id is distinct from new.usuario_id) execute function avisa_ficha_mudou();

-- Um registro é de uma ficha só. Quem voltou a atender religa a dela.
create or replace function registro_de_uma_ficha() returns trigger language plpgsql as $$
declare dito text := new.conselho || ' ' || new.numero || ' ' || new.uf;
begin
  perform pg_advisory_xact_lock(hashtextextended(new.clinica_id::text || dito, 184));
  if exists (select from profissionais p left join profissionais_ficha f on f.clinica_id = p.clinica_id and f.profissional_id = p.id
      where p.clinica_id = new.clinica_id and p.id <> new.profissional_id
        and dito = case when f.profissional_id is null then p.conselho else f.conselho || ' ' || f.numero || ' ' || f.uf end)
    or exists (select from registros_a_conferir r where r.clinica_id = new.clinica_id and r.profissional_id <> new.profissional_id and dito = any(r.assinou_com)) then
    raise exception 'registro de outra ficha' using errcode = 'unique_violation', constraint = 'registro_de_outra_ficha', table = 'profissionais_ficha';
  end if;
  return new;
end $$;
drop trigger if exists registro_novo on profissionais_ficha;
create trigger registro_novo before insert on profissionais_ficha for each row
  when (num_nonnulls(new.conselho, new.numero, new.uf) = 3) execute function registro_de_uma_ficha();
drop trigger if exists registro_mudou on profissionais_ficha;
create trigger registro_mudou before update on profissionais_ficha for each row
  when (num_nonnulls(new.conselho, new.numero, new.uf) = 3 and (new.conselho, new.numero, new.uf) is distinct from (old.conselho, old.numero, old.uf))
  execute function registro_de_uma_ficha();

-- A de antes, e guarda o registro com que a ficha já escreveu.
create or replace function guarda_registro() returns trigger language plpgsql
security definer set search_path = public, pg_temp as $$
declare era text;
begin
  insert into registros_a_conferir as r (clinica_id, profissional_id, nome, conselho, numero, uf)
  select new.clinica_id, p.id, p.nome, new.conselho, new.numero, new.uf from profissionais p
  where p.clinica_id = new.clinica_id and p.id = new.profissional_id and num_nonnulls(new.conselho, new.numero, new.uf) = 3
  on conflict (clinica_id, profissional_id) do update set nome = excluded.nome, conselho = excluded.conselho, numero = excluded.numero,
    uf = excluded.uf, desde = now(), conferido_em = null, conferido_por = null, certo = null
    where (r.conselho, r.numero, r.uf) is distinct from (excluded.conselho, excluded.numero, excluded.uf);
  if tg_op = 'UPDATE' then
    era := old.conselho || ' ' || old.numero || ' ' || old.uf;
    if era is not null and era is distinct from new.conselho || ' ' || new.numero || ' ' || new.uf and ficha_escreveu(new.clinica_id, new.profissional_id) then
      update registros_a_conferir set assinou_com = assinou_com || era
        where clinica_id = new.clinica_id and profissional_id = new.profissional_id and era <> all(assinou_com);
    end if;
  end if;
  return null;
end $$;

-- Quem assina é quem está na ficha agora, e não quem estava quando a tela abriu.
create or replace function assina_quem_esta_na_ficha() returns trigger language plpgsql as $$
declare quem uuid := (to_jsonb(new) ->> tg_argv[0])::uuid;
begin
  perform 1 from profissionais p where p.clinica_id = new.clinica_id and p.id = new.profissional_id and p.usuario_id = quem for share;
  if found then return new; end if;
  raise exception 'a ficha é de outra conta' using errcode = 'check_violation', constraint = 'assina_quem_esta_na_ficha', table = tg_table_name;
end $$;
drop trigger if exists assina_quem_esta_na_ficha on receitas;
create trigger assina_quem_esta_na_ficha before update on receitas for each row
  when (old.assinada_em is null and new.assinada_em is not null and not desfazendo() and not juntando())
  execute function assina_quem_esta_na_ficha('assinada_por');
drop trigger if exists assina_quem_esta_na_ficha on documentos;
create trigger assina_quem_esta_na_ficha before update on documentos for each row
  when (old.emitido_em is null and new.emitido_em is not null and new.profissional_id is not null and new.assina in ('profissional', 'os_dois')
    and not desfazendo() and not juntando())
  execute function assina_quem_esta_na_ficha('emitido_por');

-- ---------------------------------------------------------------------------------------------------------
-- 3. A espera de quem não tem nenhum meio
-- ---------------------------------------------------------------------------------------------------------
-- A de antes, e agora também para todos que atendem.
create or replace function avisa_da_espera(p_usuario uuid, p_por uuid, p_ate timestamptz) returns void language sql as $$
  insert into avisos_da_conta (clinica_id, usuario_id, tipo, chave, dados)
  select u.clinica_id, u.id, case when u.id = p_usuario then 'prova_espera' else 'prova_de_outro' end, p_usuario || ' ' || p_ate::text,
    jsonb_build_object('pessoa', p_usuario, 'ate', p_ate, 'por', p_por)
  from usuarios u where u.ativo and (u.id = p_usuario or u.cargo = 'Gerencia'
    or exists (select from profissionais p where p.clinica_id = u.clinica_id and p.usuario_id = u.id and p.ativo))
  on conflict do nothing;
  insert into correio_avisos (clinica_id, tipo, usuario_id, email, chave, vale_ate, dados)
  select u.clinica_id, 'prova_espera', u.id, u.email, p_usuario || ' ' || p_ate::text, p_ate, jsonb_build_object('ate', p_ate)
  from usuarios u where u.id = p_usuario and u.ativo
  on conflict do nothing
$$;

-- O painel da Silvea vê quem espera, só com nome, cargo e registro, e para a espera quando a pessoa diz que não pediu.
create or replace function esperas_de_pin() returns table (clinica_id uuid, clinica text, id uuid, nome text, cargo text, registro text, por text, libera_em timestamptz)
language plpgsql security definer set search_path = public, pg_temp as $$
declare c record; antes text := current_setting('app.clinica', true);
begin
  for c in select k.id, k.nome from clinicas k loop
    perform set_config('app.clinica', c.id::text, true);
    return query select c.id, c.nome, u.id, u.nome, u.cargo, p.conselho, d.nome, e.libera_em
      from provas_pendentes e join usuarios u on u.clinica_id = e.clinica_id and u.id = e.usuario_id and u.ativo
      left join usuarios d on d.clinica_id = e.clinica_id and d.id = e.dada_por
      left join profissionais p on p.clinica_id = e.clinica_id and p.usuario_id = e.usuario_id
      where e.clinica_id = c.id and e.libera_em > now();
  end loop;
  perform set_config('app.clinica', coalesce(antes, ''), true);
end $$;

-- A conta sai de todo lugar, e a senha que outra pessoa deu volta a não provar nada.
create or replace function cancela_espera_de_pin(p_clinica uuid, p_usuario uuid) returns text
language plpgsql security definer set search_path = public, pg_temp as $$
declare antes text := current_setting('app.clinica', true); v_nome text;
begin
  perform set_config('app.clinica', p_clinica::text, true);
  select u.nome into v_nome from provas_pendentes e join usuarios u on u.clinica_id = e.clinica_id and u.id = e.usuario_id
    where e.clinica_id = p_clinica and e.usuario_id = p_usuario and e.libera_em > now() for update of e;
  if found then
    delete from provas_pendentes where clinica_id = p_clinica and usuario_id = p_usuario and dada_por is null;
    update provas_pendentes set libera_em = null where clinica_id = p_clinica and usuario_id = p_usuario;
    delete from sessoes where clinica_id = p_clinica and usuario_id = p_usuario;
    delete from fator_passes where clinica_id = p_clinica and usuario_id = p_usuario;
    insert into avisos_da_conta (clinica_id, usuario_id, tipo, chave) values (p_clinica, p_usuario, 'espera_cancelada', clock_timestamp()::text);
    insert into auditoria (clinica_id, id, acao, alvo, alvo_id) values (p_clinica, gen_random_uuid(), 'cancelou_espera', 'usuario', p_usuario);
    perform avisa('sessao', p_usuario, 0);
  end if;
  perform set_config('app.clinica', coalesce(antes, ''), true);
  return v_nome;
end $$;
revoke execute on function esperas_de_pin(), cancela_espera_de_pin(uuid, uuid) from public;
grant execute on function esperas_de_pin(), cancela_espera_de_pin(uuid, uuid) to silvea_plataforma;
