-- Desfazer. O banco anota sozinho o que cada pedido mudou, linha por linha, na mesma transação da mudança.
-- Voltar um passo é aplicar o contrário dessas linhas, também numa transação só, e isso vira outro passo.
-- Nenhuma tela precisa saber guardar o "antes", e nenhuma rota nova nasce sem volta. Ver docs/DESFAZER.md.

-- ---------------------------------------------------------------------------------------------------------
-- 1. O diário
-- ---------------------------------------------------------------------------------------------------------

create table passos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  quando timestamptz not null default now(),
  -- Nulo é o paciente, pelo celular dele.
  usuario_id uuid,
  acao text collate "C" not null,
  alvo text collate "C" not null,
  alvo_id uuid,
  paciente_id uuid,
  compromisso_id uuid,
  -- Este passo desfez ou refez outro.
  desfaz uuid,
  refaz uuid,
  -- A conferência da prévia que a pessoa aprovou. Dois cliques no mesmo botão mandam a mesma.
  previa text,
  motivo text check (length(motivo) between 3 and 300),
  -- O passo que desfez este. Refazer limpa.
  desfeito_por uuid,
  desfeito_em timestamptz,
  primary key (clinica_id, id),
  check (num_nonnulls(desfaz, refaz) < 2),
  check ((desfeito_por is null) = (desfeito_em is null))
);
create index passos_da_pessoa on passos (clinica_id, usuario_id, id);
create index passos_que_foram_junto on passos (clinica_id, desfeito_por) where desfeito_por is not null;
select proteger('passos', 'select, insert, update');

-- Uma linha do banco que mudou. `antes` nulo é linha que nasceu; `depois` nulo, linha que foi apagada. Nos dois
-- casos vai a linha inteira; na mudança, só as colunas que mudaram. Coluna de senha e texto clínico não entram.
-- `n` segue a ordem em que as mudanças aconteceram: quem muda a mesma linha espera o outro terminar.
create table passo_linhas (
  clinica_id uuid not null,
  passo_id uuid not null,
  n bigint not null generated always as identity,
  tabela text collate "C" not null,
  chave text collate "C" not null,
  primeira boolean not null,
  antes jsonb,
  depois jsonb,
  sobre uuid[] not null default '{}',
  paciente_id uuid,
  compromisso_id uuid,
  primary key (clinica_id, passo_id, n)
);
create index passos_da_linha on passo_linhas (clinica_id, tabela, chave, n);
create trigger passo_linha_fixa before update or delete on passo_linhas for each row execute function nao_muda();
select proteger('passo_linhas', 'select, insert');

-- De quem o passo fala: o paciente, o horário, o orçamento, o lançamento. É por aqui que a história acha o passo.
create table passo_sobre (
  clinica_id uuid not null,
  sobre uuid not null,
  passo_id uuid not null,
  primary key (clinica_id, sobre, passo_id)
);
select proteger('passo_sobre', 'select, insert');

-- Como cada tabela volta. Não tem dado de clínica: é regra, igual para todas.
create table passo_tabelas (
  tabela text collate "C" primary key,
  clinica text not null,
  -- Acha a linha: $1 é a clínica e $2 a chave aberta em partes.
  onde text not null,
  fora text[] not null,
  -- O que fazer com a linha que nasceu. Vazio apaga (a foto fica no passo); `fica` não mexe; senão, um comando
  -- com $1 a linha, $2 quem, $3 o motivo.
  anula text,
  -- Condição, com a linha em `t`, para a linha que nasceu poder sair.
  guarda text,
  -- Comando que acompanha qualquer mudança desfeita, com $1 a linha já de volta e $2 quem.
  depois text,
  -- O aviso às telas. `recado:canal_id` manda o id de outra coluna.
  evento text,
  tem_versao boolean not null,
  -- Condição, com a linha em `t`, de quando a linha que nasceu já está fora do nosso alcance: a mensagem que saiu
  -- não volta, e não segura o resto do passo.
  larga text
);
grant select on passo_tabelas to silvea_app;

create function desfazendo() returns boolean language sql stable parallel safe
  return coalesce(current_setting('app.desfaz', true), '') = 'sim';

create function anota_passo() returns trigger language plpgsql as $$
declare
  passo uuid := nullif(current_setting('app.passo', true), '')::uuid;
  fora text[] := tg_argv[2]::text[];
  chaves text[] := tg_argv[1]::text[];
  a jsonb; d jsonb; linha jsonb; chave text; ja boolean;
begin
  if passo is null then return null; end if;
  if tg_op <> 'INSERT' then a := to_jsonb(old); end if;
  if tg_op <> 'DELETE' then d := to_jsonb(new); end if;
  linha := coalesce(d, a);
  a := a - fora;
  d := d - fora;
  if tg_op = 'UPDATE' then
    if a = d then return null; end if;
    select jsonb_object_agg(e.key, e.value), jsonb_object_agg(e.key, d -> e.key) into a, d
      from jsonb_each(a) e where d -> e.key is distinct from e.value;
  end if;
  if cardinality(chaves) = 1 then
    chave := linha ->> chaves[1];
  else
    select string_agg(linha ->> k, '/' order by o) into chave from unnest(chaves) with ordinality u(k, o);
  end if;
  ja := coalesce(current_setting('app.passo_tem', true), '') = passo::text;
  if not ja then perform set_config('app.passo_tem', passo::text, true); end if;
  insert into passo_linhas (clinica_id, passo_id, tabela, chave, primeira, antes, depois, sobre, paciente_id, compromisso_id)
  values (
    (linha ->> tg_argv[0])::uuid, passo, tg_table_name, chave, not ja, a, d,
    array_remove(array[
      case when tg_table_name not in ('orcamento_itens', 'estoque_lotes') then nullif(linha ->> 'id', '')::uuid end,
      (linha ->> 'paciente_id')::uuid, (linha ->> 'compromisso_id')::uuid, (linha ->> 'orcamento_id')::uuid,
      (linha ->> 'atendimento_id')::uuid, (linha ->> 'lancamento_id')::uuid, (linha ->> 'producao_id')::uuid,
      (linha ->> 'item_id')::uuid, (linha ->> 'serie_id')::uuid, (linha ->> 'estorno_de')::uuid,
      (linha ->> 'parte_de')::uuid, (linha ->> 'desfaz')::uuid, (linha ->> 'repasse_de')::uuid], null),
    case tg_table_name when 'pacientes' then (linha ->> 'id')::uuid else (linha ->> 'paciente_id')::uuid end,
    case tg_table_name when 'compromissos' then (linha ->> 'id')::uuid else (linha ->> 'compromisso_id')::uuid end);
  return null;
end $$;

-- A primeira linha do histórico dá nome ao passo.
create function nomeia_passo(p_acao text, p_alvo text, p_id uuid) returns void language plpgsql as $$
begin
  if coalesce(current_setting('app.passo', true), '') <> '' and coalesce(current_setting('app.passo_nome', true), '') = '' then
    perform set_config('app.passo_nome', json_build_object('acao', p_acao, 'alvo', p_alvo, 'id', p_id)::text, true);
  end if;
end $$;
create function nomeia_pelo_historico() returns trigger language plpgsql as $$
begin
  perform nomeia_passo(new.acao, new.alvo, new.alvo_id);
  return null;
end $$;
create trigger da_nome_ao_passo after insert on auditoria for each row
  when (coalesce(current_setting('app.passo', true), '') <> '') execute function nomeia_pelo_historico();

-- Corre no fechamento da transação, uma vez por pedido que mudou algo. Mudança sem histórico não fecha: é assim
-- que ninguém esquece de dizer o que a rota nova faz.
create function fecha_passo() returns trigger language plpgsql as $$
declare
  nome jsonb := nullif(current_setting('app.passo_nome', true), '')::jsonb;
begin
  if nome is null then
    raise exception 'mudança em % sem histórico', new.tabela using errcode = 'restrict_violation', constraint = 'sem_historico';
  end if;
  insert into passos (clinica_id, id, usuario_id, acao, alvo, alvo_id, paciente_id, compromisso_id, desfaz, refaz, previa, motivo)
  select new.clinica_id, new.passo_id, nullif(current_setting('app.quem', true), '')::uuid,
         nome ->> 'acao', nome ->> 'alvo', (nome ->> 'id')::uuid, l.p, l.c,
         (nome ->> 'desfaz')::uuid, (nome ->> 'refaz')::uuid, nome ->> 'previa', nome ->> 'motivo'
  from (select (array_agg(paciente_id order by n) filter (where paciente_id is not null))[1] as p,
               (array_agg(compromisso_id order by n) filter (where compromisso_id is not null))[1] as c
        from passo_linhas where clinica_id = new.clinica_id and passo_id = new.passo_id) l;
  insert into passo_sobre (clinica_id, sobre, passo_id)
  select new.clinica_id, x, new.passo_id from passo_linhas l, unnest(l.sobre) x
  where l.clinica_id = new.clinica_id and l.passo_id = new.passo_id
  union select new.clinica_id, (nome ->> 'id')::uuid, new.passo_id where nome ->> 'id' is not null;
  return null;
end $$;
create constraint trigger fecha_o_passo after insert on passo_linhas deferrable initially deferred
  for each row when (new.primeira) execute function fecha_passo();

-- Liga uma tabela ao diário. `muda` limita as colunas cuja mudança interessa; vazio, todas.
create function captura(
  p_tabela regclass, p_chave text[] default '{id}', p_fora text[] default '{}', p_muda text[] default '{}',
  p_anula text default null, p_guarda text default null, p_depois text default null, p_evento text default null,
  p_quando text default 'insert,update,delete', p_clinica text default 'clinica_id', p_larga text default null) returns void
language plpgsql set search_path = public, pg_temp as $$
declare
  onde text; versao boolean; gatilho text; de text;
begin
  select format('t.%I = $1', p_clinica) || string_agg(format(' and t.%I = ($2)[%s]::%s', k, o, format_type(a.atttypid, a.atttypmod)), '' order by o)
    into onde from unnest(p_chave) with ordinality u(k, o)
    join pg_attribute a on a.attrelid = p_tabela and a.attname = k;
  select exists (select 1 from pg_attribute where attrelid = p_tabela and attname = 'versao' and not attisdropped) into versao;
  insert into passo_tabelas values (p_tabela::text, p_clinica, onde, p_fora || '{versao}'::text[], p_anula, p_guarda, p_depois, p_evento, versao, p_larga);
  select string_agg(case when g = 'update' and p_muda <> '{}' then 'update of ' || (select string_agg(quote_ident(c), ', ') from unnest(p_muda) c) else g end, ' or ')
    into gatilho from unnest(string_to_array(p_quando, ',')) g;
  -- Nome com "z": corre depois dos outros gatilhos da tabela.
  execute format('create trigger z_anota_passo after %s on %s for each row execute function anota_passo(%L, %L, %L)',
    gatilho, p_tabela, p_clinica, p_chave, p_fora || '{versao}'::text[]);
end $$;
revoke execute on function captura(regclass, text[], text[], text[], text, text, text, text, text, text, text) from public;

-- ---------------------------------------------------------------------------------------------------------
-- 2. A volta
-- ---------------------------------------------------------------------------------------------------------

-- Os passos que mexeram depois nas mesmas coisas, em qualquer distância. Precisam voltar antes.
create function passos_depois(p_passos uuid[]) returns uuid[] language plpgsql stable
security definer set search_path = public, pg_temp as $$
declare
  c uuid := clinica_atual();
  todos uuid[] := p_passos; novos uuid[] := p_passos;
begin
  loop
    select array_agg(distinct x.passo_id) into novos from (
      -- Mexeu nas mesmas colunas da mesma linha.
      select d.passo_id
      from passo_linhas l join passo_linhas d
        on d.clinica_id = c and d.tabela = l.tabela and d.chave = l.chave and d.n > l.n and d.passo_id <> l.passo_id
      where l.clinica_id = c and l.passo_id = any(novos)
        and not (l.antes is null and exists (select 1 from passo_tabelas t where t.tabela = l.tabela and t.larga is not null))
        and (l.antes is null or l.depois is null or d.antes is null or d.depois is null or d.depois ?| (select array_agg(k) from jsonb_object_keys(l.depois) k))
      union
      -- Nasceu apontando para a linha que nasceu aqui: sem ela, não fica em pé.
      select d.passo_id
      from passo_linhas l join passo_sobre s on s.clinica_id = c and s.sobre = l.sobre[1] and s.passo_id > l.passo_id
      join passo_linhas d on d.clinica_id = c and d.passo_id = s.passo_id
      where l.clinica_id = c and l.passo_id = any(novos) and l.antes is null and l.chave = l.sobre[1]::text
        and d.antes is null and d.depois is not null and l.sobre[1] = any(d.sobre) and d.n > l.n
        and not (d.tabela = l.tabela and d.chave = l.chave)
    ) x join passos p on p.clinica_id = c and p.id = x.passo_id
    where p.desfeito_por is null and p.desfaz is null and p.refaz is null and not x.passo_id = any(todos);
    exit when novos is null;
    todos := todos || novos;
    -- Cadeia deste tamanho não é um engano para voltar com um toque.
    if cardinality(todos) > 60 then exit; end if;
  end loop;
  return todos;
end $$;

-- O que muda se estes passos voltarem, já somado por linha, e como a linha está agora. `foto` resume tudo o que
-- está no banco: mudou uma vírgula, a prévia não vale mais.
create function retrato_dos_passos(p_passos uuid[]) returns jsonb language plpgsql
security definer set search_path = public, pg_temp as $$
declare
  c uuid := clinica_atual(); l record; atual jsonb; foto text := ''; r jsonb := '[]';
begin
  for l in select p.tabela, p.chave, t.onde, t.fora, (array_agg(p.antes is null order by p.n))[1] as nasceu,
             (array_agg(p.depois is null order by p.n desc))[1] as sumiu,
             array_agg(coalesce(p.antes, '{}') order by p.n desc) as antes, array_agg(coalesce(p.depois, '{}') order by p.n) as depois
           from passo_linhas p join passo_tabelas t on t.tabela = p.tabela
           where p.clinica_id = c and p.passo_id = any(p_passos) group by 1, 2, 3, 4 order by min(p.n) loop
    execute format('select to_jsonb(t) from %I t where %s', l.tabela, l.onde) into atual using c, string_to_array(l.chave, '/');
    foto := md5(foto || l.tabela || l.chave || coalesce(atual::text, 'nada'));
    r := r || jsonb_build_array(jsonb_build_object('tabela', l.tabela, 'chave', l.chave, 'nasceu', l.nasceu, 'sumiu', l.sumiu,
      'antes', (select coalesce(jsonb_object_agg(e.key, e.value order by o), '{}') from unnest(l.antes) with ordinality u(j, o), jsonb_each(u.j) e),
      'depois', (select coalesce(jsonb_object_agg(e.key, e.value order by o), '{}') from unnest(l.depois) with ordinality u(j, o), jsonb_each(u.j) e),
      'atual', atual - l.fora));
  end loop;
  return jsonb_build_object('foto', foto, 'linhas', r);
end $$;

-- O passo que o pedido acabou de gravar, para a tela oferecer o "Desfazer" na hora. Uma ida só, já fora da
-- transação da mudança.
create function passo_feito(p_clinica uuid, p_passos uuid[]) returns table (id uuid, alvo text, acao text, desfaz uuid, refaz uuid)
language sql stable security definer set search_path = public, pg_temp as $$
  select p.id, p.alvo, p.acao, p.desfaz, p.refaz from passos p
  where p.clinica_id = p_clinica and p.id = any(p_passos) order by p.id desc limit 1
$$;
revoke execute on function passo_feito(uuid, uuid[]) from public;
grant execute on function passo_feito(uuid, uuid[]) to silvea_app;

-- Aplica o contrário das linhas dos passos, da última para a primeira. Só vale por `desfaz_passos`.
create function desfaz_linhas(p_passos uuid[], p_quem uuid, p_motivo text, p_em jsonb) returns jsonb language plpgsql
set search_path = public, pg_temp as $$
declare
  c uuid := clinica_atual();
  l record; t passo_tabelas; atual jsonb; nova jsonb; valores jsonb; k text; colunas text; ok boolean;
  eventos jsonb := '[]'; versao int; parte text[];
begin
  for l in select p.*, not exists (select 1 from passo_linhas x where x.clinica_id = c and x.passo_id = any(p_passos)
                                     and x.tabela = p.tabela and x.chave = p.chave and x.n < p.n) as ultima
           from passo_linhas p where p.clinica_id = c and p.passo_id = any(p_passos) order by p.n desc loop
    select * into strict t from passo_tabelas where tabela = l.tabela;
    parte := string_to_array(l.chave, '/');
    if l.antes is null and t.anula = 'fica' then continue; end if;
    execute format('select to_jsonb(t) from %I t where %s for update', l.tabela, t.onde) into atual using c, parte;

    if l.antes is null and t.larga is not null then
      if atual is null then continue; end if;
      execute format('select %s from %I t where %s', t.larga, l.tabela, t.onde) into ok using c, parte;
      if ok then continue; end if;
      l.depois := '{}';
    end if;

    if l.depois is null then
      -- Foi apagada: volta igual.
      if atual is not null then
        raise exception 'já existe' using errcode = 'DZ001', constraint = 'mudou_depois', table = l.tabela, detail = l.chave;
      end if;
      select string_agg(quote_ident(a.attname), ', ') into colunas from pg_attribute a
        where a.attrelid = l.tabela::regclass and a.attnum > 0 and not a.attisdropped and a.attgenerated = '' and l.antes ? a.attname::text;
      execute format('insert into %I (%s) select %s from jsonb_populate_record(null::%I, $1) returning to_jsonb(%I)', l.tabela, colunas, colunas, l.tabela, l.tabela)
        into nova using l.antes;
    else
      if atual is null then
        raise exception 'sumiu' using errcode = 'DZ001', constraint = 'mudou_depois', table = l.tabela, detail = l.chave;
      end if;
      select e.key into k from jsonb_each(l.depois) e where atual -> e.key is distinct from e.value limit 1;
      if found then
        raise exception 'mudou depois' using errcode = 'DZ001', constraint = 'mudou_depois', table = l.tabela, column = k, detail = l.chave;
      end if;
      if l.antes is null then
        if t.guarda is not null then
          execute format('select %s from %I t where %s', t.guarda, l.tabela, t.onde) into ok using c, parte;
          if not coalesce(ok, false) then
            raise exception 'em uso' using errcode = 'DZ001', constraint = 'em_uso', table = l.tabela, detail = l.chave;
          end if;
        end if;
        if t.anula is null then
          execute format('delete from %I t where %s', l.tabela, t.onde) using c, parte;
          nova := null;
        else
          execute t.anula using atual, p_quem, p_motivo;
          execute format('select to_jsonb(t) from %I t where %s', l.tabela, t.onde) into nova using c, parte;
        end if;
      else
        valores := l.antes;
        if l.ultima and p_em is not null then valores := valores || coalesce(p_em -> l.tabela -> l.chave, '{}'); end if;
        select string_agg(quote_ident(e), ', ') into colunas from jsonb_object_keys(valores) e;
        execute format('update %I t set (%s%s) = (select %s%s from jsonb_populate_record(t, $3) r) where %s returning to_jsonb(t)',
            l.tabela, colunas, case when t.tem_versao then ', versao' else '' end,
            (select string_agg('r.' || quote_ident(e), ', ') from jsonb_object_keys(valores) e),
            case when t.tem_versao then ', t.versao + 1' else '' end, t.onde)
          into nova using c, parte, valores;
      end if;
    end if;
    if t.depois is not null then execute t.depois using coalesce(nova, atual), p_quem; end if;
    if t.evento is not null then
      versao := coalesce((coalesce(nova, atual) ->> 'versao')::int, 0) + case when nova is null then 1 else 0 end;
      eventos := eventos || jsonb_build_array(jsonb_build_object('tipo', split_part(t.evento, ':', 1),
        'id', coalesce(atual, nova) ->> coalesce(nullif(split_part(t.evento, ':', 2), ''), 'id'), 'versao', versao));
    end if;
  end loop;
  -- Cada tela ouve uma vez só, já com a última versão.
  select coalesce(jsonb_agg(jsonb_build_object('tipo', x.tipo, 'id', x.id, 'versao', x.v)), '[]') into eventos
    from (select e ->> 'tipo' as tipo, coalesce(e ->> 'id', c::text) as id, max((e ->> 'versao')::int) as v
          from jsonb_array_elements(eventos) e group by 1, 2) x;
  perform avisa(e ->> 'tipo', (e ->> 'id')::uuid, (e ->> 'versao')::int) from jsonb_array_elements(eventos) e;
  return eventos;
end $$;
revoke execute on function desfaz_linhas(uuid[], uuid, text, jsonb) from public;

-- Tenta de verdade e conta o que aconteceu. Quem quer só a prévia chama e devolve a transação; quem quer valer,
-- fecha. Assim a prévia nunca promete o que o banco depois recusa.
create function desfaz_passos(p_passos uuid[], p_quem uuid, p_motivo text, p_em jsonb default null) returns jsonb language plpgsql
security definer set search_path = public, pg_temp as $$
declare
  r jsonb; v_estado text; v_regra text; v_tabela text; v_coluna text; v_detalhe text;
begin
  if clinica_atual() is null then raise exception 'sem clínica' using errcode = 'insufficient_privilege'; end if;
  -- Prévia pedida dentro de um pedido que anota: tem nome, e some com a transação.
  perform nomeia_passo('previa', 'passo', null);
  begin
    perform set_config('app.desfaz', 'sim', true);
    -- Dois que trocaram de lugar voltam juntos: o choque só conta no fim.
    set constraints all deferred;
    r := desfaz_linhas(p_passos, p_quem, p_motivo, p_em);
    set constraints all immediate;
    set constraints all deferred;
    perform set_config('app.desfaz', '', true);
    return jsonb_build_object('ok', true, 'eventos', r);
  exception
    when lock_not_available or deadlock_detected or serialization_failure then raise;
    when others then
      get stacked diagnostics v_estado = returned_sqlstate, v_regra = constraint_name, v_tabela = table_name,
        v_coluna = column_name, v_detalhe = pg_exception_detail;
      -- Só recusa de regra vira frase. O resto é defeito nosso e sobe inteiro.
      if v_estado not like '23%' and v_estado <> 'DZ001' then raise; end if;
      return jsonb_build_object('ok', false, 'estado', v_estado, 'regra', v_regra, 'tabela', v_tabela, 'coluna', v_coluna, 'detalhe', v_detalhe);
  end;
end $$;
revoke execute on function desfaz_passos(uuid[], uuid, text, jsonb), passos_depois(uuid[]), retrato_dos_passos(uuid[]) from public;
grant execute on function desfaz_passos(uuid[], uuid, text, jsonb), passos_depois(uuid[]), retrato_dos_passos(uuid[]) to silvea_app;

-- ---------------------------------------------------------------------------------------------------------
-- 3. Regras que continuam valendo, e abrem só para a volta
-- ---------------------------------------------------------------------------------------------------------
-- A porta é `desfazendo()`, que só `desfaz_passos` liga, e ela só repõe o que o próprio banco anotou.

create or replace function alergia_so_retira() returns trigger language plpgsql as $$
begin
  if desfazendo() or (old.retirada_em is null and new.retirada_em is not null and new.retirada_motivo is not null
     and to_jsonb(new) - '{retirada_em,retirada_motivo}'::text[] = to_jsonb(old) - '{retirada_em,retirada_motivo}'::text[]) then
    return new;
  end if;
  raise exception 'alergia registrada não pode ser alterada' using errcode = 'restrict_violation';
end $$;

create or replace function regra_so_encerra() returns trigger language plpgsql as $$
begin
  if to_jsonb(new) - 'ate' = to_jsonb(old) - 'ate' and (old.ate is null or desfazendo()) then return new; end if;
  raise exception 'regra de repasse não pode ser alterada' using errcode = 'restrict_violation';
end $$;

create or replace function infusao_fixa() returns trigger language plpgsql as $$
declare livres text[] := '{situacao,poltrona,encerrada_em,encerrada_por,suspensa_motivo,versao}';
begin
  if tg_op = 'UPDATE' and to_jsonb(new) - livres = to_jsonb(old) - livres and new.situacao <> 'rascunho'
     and (desfazendo() or (old.situacao in ('assinada','em_curso')
                           and (new.situacao = old.situacao or new.situacao in ('em_curso','encerrada','suspensa')))) then
    return new;
  end if;
  raise exception 'folha assinada não pode ser alterada' using errcode = 'restrict_violation';
end $$;

drop trigger passagem_recebida on passagens;
create trigger passagem_recebida before update on passagens for each row
  when (old.lida_em is not null and not desfazendo()) execute function nao_muda();
drop trigger aviso_conferido on avisos_paciente;
create trigger aviso_conferido before update on avisos_paciente for each row
  when (old.conferido_em is not null and not desfazendo()) execute function nao_muda();
drop trigger preconsulta_conferida on preconsultas;
create trigger preconsulta_conferida before update on preconsultas for each row
  when (old.conferida_em is not null and not desfazendo()) execute function nao_muda();

-- Encerrado não muda. A única marca que ele aceita é a de que foi escrito no prontuário errado: o texto fica
-- igual, com a assinatura e o hash, e sai do resumo e da linha do paciente.
alter table atendimentos add enganado_em timestamptz, add enganado_por uuid, add enganado_motivo text
  check (length(enganado_motivo) between 3 and 300);
alter table atendimentos add check (num_nonnulls(enganado_em, enganado_por, enganado_motivo) in (0, 3));
create function atendimento_fixo() returns trigger language plpgsql as $$
declare marca text[] := '{enganado_em,enganado_por,enganado_motivo,versao}';
begin
  if tg_op = 'UPDATE' and to_jsonb(new) - marca = to_jsonb(old) - marca and new.situacao = 'encerrado'
     and (old.enganado_em is null or desfazendo()) then
    return new;
  end if;
  raise exception 'registro de atendimentos não pode ser alterado' using errcode = 'restrict_violation';
end $$;
drop trigger atendimento_encerrado_fixo on atendimentos;
create trigger atendimento_encerrado_fixo before update or delete on atendimentos for each row
  when (old.situacao = 'encerrado') execute function atendimento_fixo();
-- O que foi escrito no prontuário errado solta o horário: o atendimento certo ainda pode acontecer.
drop index atendimento_do_compromisso;
create unique index atendimento_do_compromisso on atendimentos (clinica_id, compromisso_id)
  where compromisso_id is not null and enganado_em is null;
create index atendimentos_enganados on atendimentos (clinica_id, paciente_id, comecou_em desc, id desc) where enganado_em is not null;

-- ---------------------------------------------------------------------------------------------------------
-- 4. Dinheiro: devolver, trocar a forma, dividir, dar desconto e reabrir o mês
-- ---------------------------------------------------------------------------------------------------------

alter table lancamentos
  add desconto bigint not null default 0 check (desconto >= 0),
  -- A saída que devolveu este dinheiro aponta para a entrada.
  add estorno_de uuid,
  -- Pagamento dividido em formas: as partes apontam para o primeiro.
  add parte_de uuid,
  -- A saída prevista que nasceu de um repasse fechado.
  add repasse_de uuid,
  add foreign key (clinica_id, estorno_de) references lancamentos,
  add foreign key (clinica_id, parte_de) references lancamentos;
create index lancamentos_do_estorno on lancamentos (clinica_id, estorno_de) where estorno_de is not null;
create index lancamentos_das_partes on lancamentos (clinica_id, parte_de) where parte_de is not null;
create index lancamentos_do_repasse on lancamentos (clinica_id, repasse_de) where repasse_de is not null;

-- As partes de uma parcela dividida contam a mesma história do orçamento, sem virar outra parcela.
drop index parcela_do_orcamento;
create unique index parcela_do_orcamento on lancamentos (clinica_id, orcamento_id, parcela)
  where orcamento_id is not null and situacao <> 'cancelado' and parte_de is null;

-- Quanto do desconto da linha veio do pagamento: devolução em parte ou desconto dado no caixa. Devolveu tudo ou
-- desfez, sai daqui sem tocar no desconto que a pessoa lançou.
alter table producao add abatido bigint not null default 0 check (abatido >= 0);

-- Corrigir a forma de um pagamento não é cancelar o pagamento: o total, o dia e quem recebeu ficam. A rota liga
-- `app.corrige` só nesse comando.
create or replace function lancamento_fixo() returns trigger language plpgsql as $$
declare
  muda text[] := '{situacao,cancelado_em,cancelado_por,cancelado_motivo,versao}';
  forma text[] := '{forma,valor,taxa,versao}';
begin
  -- Só a versão: alguém mexeu em volta dele, e a tela que está com a velha precisa saber.
  if desfazendo() or to_jsonb(new) - 'versao' = to_jsonb(old) - 'versao' then return new; end if;
  if old.situacao = 'confirmado' then
    if new.situacao = 'cancelado' and to_jsonb(new) - muda = to_jsonb(old) - muda then return new; end if;
    if new.situacao = 'confirmado' and coalesce(current_setting('app.corrige', true), '') = 'sim'
       and to_jsonb(new) - forma = to_jsonb(old) - forma then return new; end if;
  end if;
  raise exception 'lançamento fechado não pode ser alterado' using errcode = 'restrict_violation';
end $$;

-- O que já foi devolvido nunca passa do que entrou, e entrada com devolução não se cancela por baixo dela.
create function confere_estorno() returns trigger language plpgsql as $$
declare o lancamentos; ja bigint;
begin
  if new.estorno_de is not null and new.situacao <> 'cancelado' then
    select * into o from lancamentos where clinica_id = new.clinica_id and id = new.estorno_de for update;
    if o.tipo <> 'entrada' or o.situacao <> 'confirmado' or new.tipo <> 'saida' then
      raise exception 'só se devolve o que entrou' using errcode = 'check_violation', constraint = 'estorno_invalido';
    end if;
    select coalesce(sum(valor), 0) into ja from lancamentos
      where clinica_id = new.clinica_id and estorno_de = new.estorno_de and situacao <> 'cancelado' and id <> new.id;
    if ja + new.valor > o.valor then
      raise exception 'devolução maior que o pagamento' using errcode = 'check_violation', constraint = 'estorno_maior';
    end if;
  end if;
  if tg_op = 'UPDATE' and new.tipo = 'entrada' and (new.situacao <> 'confirmado' or new.valor < old.valor)
     and old.situacao = 'confirmado' then
    select coalesce(sum(valor), 0) into ja from lancamentos
      where clinica_id = new.clinica_id and estorno_de = new.id and situacao <> 'cancelado';
    if ja > (case when new.situacao = 'confirmado' then new.valor else 0 end) then
      raise exception 'já houve devolução' using errcode = 'check_violation', constraint = 'ja_devolvido';
    end if;
  end if;
  return new;
end $$;
create trigger estorno_ao_criar before insert on lancamentos for each row when (new.estorno_de is not null) execute function confere_estorno();
create trigger estorno_ao_mudar before update of situacao, valor on lancamentos for each row execute function confere_estorno();

-- Mês reaberto: o fechamento fica guardado como versão, com quem reabriu e por quê, e deixa de valer.
alter table repasse_fechamentos
  add reaberto_em timestamptz, add reaberto_por uuid, add reaberto_motivo text check (length(reaberto_motivo) between 3 and 300),
  add check (num_nonnulls(reaberto_em, reaberto_por, reaberto_motivo) in (0, 3)),
  drop constraint repasse_fechamentos_clinica_id_mes_profissional_id_key;
create unique index fechamento_que_vale on repasse_fechamentos (clinica_id, mes, profissional_id) where reaberto_em is null;
create index fechamentos_do_mes on repasse_fechamentos (clinica_id, mes, id);
grant update (reaberto_em, reaberto_por, reaberto_motivo) on repasse_fechamentos to silvea_app;
create function fechamento_so_reabre() returns trigger language plpgsql as $$
declare marca text[] := '{reaberto_em,reaberto_por,reaberto_motivo}';
begin
  if tg_op = 'UPDATE' and to_jsonb(new) - marca = to_jsonb(old) - marca and (old.reaberto_em is null or desfazendo()) then
    return new;
  end if;
  raise exception 'registro de repasse_fechamentos não pode ser alterado' using errcode = 'restrict_violation';
end $$;
drop trigger fechamento_fixo on repasse_fechamentos;
create trigger fechamento_fixo before update or delete on repasse_fechamentos for each row execute function fechamento_so_reabre();

create or replace function mes_aberto(p_clinica uuid, p_dia date) returns date language plpgsql volatile as $$
declare m date := date_trunc('month', p_dia)::date;
begin
  while exists (select 1 from repasse_fechamentos f where f.clinica_id = p_clinica and f.mes = m and f.reaberto_em is null) loop
    m := (m + interval '1 month')::date;
  end loop;
  return m;
end $$;

create or replace function producao_no_mes() returns trigger language plpgsql as $$
declare pagamento text[] := '{situacao,recebido_em,taxa,lancamento_id,explicacao,versao}';
begin
  -- Reabrir solta a linha do fechamento; fechar de novo prende. Só quem mexe em `fechamento_id` passa por aqui.
  if tg_op = 'UPDATE' and old.fechamento_id is distinct from new.fechamento_id and (old.fechamento_id is null or new.fechamento_id is null)
     and to_jsonb(new) - '{fechamento_id,repasse_fixo,mes,mes_feito,versao}'::text[] = to_jsonb(old) - '{fechamento_id,repasse_fixo,mes,mes_feito,versao}'::text[] then
    return new;
  end if;
  if tg_op = 'UPDATE' and old.fechamento_id is not null then
    if old.repasse_fixo and new.situacao <> 'cancelado' and to_jsonb(new) - pagamento = to_jsonb(old) - pagamento then
      return new;
    end if;
    raise exception 'esta linha já foi repassada' using errcode = 'restrict_violation', constraint = 'mes_fechado';
  end if;
  if desfazendo() and tg_op = 'UPDATE' then
    -- Volta para o mês em que estava. Se ele fechou nesse meio tempo, não volta.
    if mes_aberto(new.clinica_id, new.mes) <> new.mes or mes_aberto(new.clinica_id, new.mes_feito) <> new.mes_feito then
      raise exception 'este mês já foi fechado' using errcode = 'restrict_violation', constraint = 'mes_fechado';
    end if;
    return new;
  end if;
  if tg_op = 'INSERT' or (old.dia, old.recebido_em) is distinct from (new.dia, new.recebido_em) then
    new.mes := mes_aberto(new.clinica_id, greatest(new.dia, new.recebido_em));
  end if;
  if tg_op = 'INSERT' or (old.dia, old.profissional_id, old.procedimento_id, old.convenio_id)
      is distinct from (new.dia, new.profissional_id, new.procedimento_id, new.convenio_id) then
    new.mes_feito := mes_aberto(new.clinica_id, new.dia);
  end if;
  return new;
end $$;

-- Ajuste lançado errado sai da conta sem sumir da lista.
alter table repasse_ajustes add desfeito_em timestamptz, add desfeito_por uuid,
  -- De qual devolução veio, quando veio de uma.
  add estorno_id uuid,
  -- O fechamento que deixou este saldo para descontar depois.
  add fechamento_id uuid,
  add check ((desfeito_em is null) = (desfeito_por is null));
grant update (desfeito_em, desfeito_por) on repasse_ajustes to silvea_app;
create index ajustes_do_fechamento on repasse_ajustes (clinica_id, fechamento_id) where fechamento_id is not null;
drop index ajuste_do_estorno;
create unique index ajuste_do_estorno on repasse_ajustes (clinica_id, producao_id, coalesce(estorno_id, '00000000-0000-0000-0000-000000000000'::uuid))
  where producao_id is not null and desfeito_em is null;
create function ajuste_so_desfaz() returns trigger language plpgsql as $$
declare marca text[] := '{desfeito_em,desfeito_por}';
begin
  if tg_op = 'DELETE' or not (desfazendo() or coalesce(current_setting('app.corrige', true), '') = 'sim')
     or to_jsonb(new) - marca <> to_jsonb(old) - marca then
    raise exception 'registro de repasse_ajustes não pode ser alterado' using errcode = 'restrict_violation';
  end if;
  if mes_aberto(new.clinica_id, new.mes) <> new.mes then
    raise exception 'este mês já foi fechado' using errcode = 'restrict_violation', constraint = 'mes_fechado';
  end if;
  return new;
end $$;
create trigger ajuste_fixo before update or delete on repasse_ajustes for each row execute function ajuste_so_desfaz();

alter table orcamento_contatos add desfeito_em timestamptz;

alter table autorizacoes drop constraint autorizacoes_situacao_check,
  add constraint autorizacoes_situacao_check check (situacao in ('pedida','autorizada','negada','vencida','usada','cancelada'));

-- ---------------------------------------------------------------------------------------------------------
-- 5. Estoque e recado
-- ---------------------------------------------------------------------------------------------------------

-- Movimento desfeito é outro movimento, contrário e ligado ao primeiro. A soma do uso se anula sozinha.
alter table estoque_movimentos add desfaz uuid,
  add foreign key (clinica_id, desfaz) references estoque_movimentos,
  drop constraint estoque_movimentos_check,
  add constraint estoque_movimentos_check check (
    tipo = 'contagem' or desfaz is not null or (quantidade > 0) = (tipo = 'entrada'));
create index movimentos_contrarios on estoque_movimentos (clinica_id, desfaz) where desfaz is not null;

-- Apagar para todos esconde o texto e deixa a marca. Só quem escreveu, no prazo.
alter table recados add apagado_em timestamptz, add apagado_por uuid,
  add check ((apagado_em is null) = (apagado_por is null));
grant update (apagado_em, apagado_por) on recados to silvea_app;

-- ---------------------------------------------------------------------------------------------------------
-- 6. Agenda completa
-- ---------------------------------------------------------------------------------------------------------

alter table salas add versao int not null default 1;
alter table tipos_atendimento
  add cor text check (cor ~ '^#[0-9A-Fa-f]{6}$'),
  -- O que o paciente precisa fazer antes. Vai no comprovante.
  add preparo text check (length(preparo) <= 1000),
  add preco bigint check (preco between 0 and 10000000000),
  -- Em quantos dias quem fez este atendimento deve voltar.
  add retorno_dias smallint check (retorno_dias between 1 and 730),
  -- O paciente pode marcar sozinho pelo link.
  add online boolean not null default false,
  add versao int not null default 1;
alter table profissional_tipos add preco bigint check (preco between 0 and 10000000000);

create table equipamentos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  nome text not null check (length(nome) between 2 and 80),
  ordem smallint not null default 0,
  ativo boolean not null default true,
  versao int not null default 1,
  primary key (clinica_id, id)
);
select proteger('equipamentos', 'select, insert, update');

-- Por que cancelou ou faltou. Lista da clínica, para virar relatório.
create table motivos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  uso text not null check (uso in ('cancelamento','falta')),
  nome text not null check (length(nome) between 2 and 80),
  ordem smallint not null default 0,
  ativo boolean not null default true,
  versao int not null default 1,
  primary key (clinica_id, id),
  constraint motivo_repetido unique (clinica_id, uso, nome)
);
select proteger('motivos', 'select, insert, update');

create table series (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  paciente_id uuid not null,
  nome text check (length(nome) <= 80),
  total smallint not null check (total between 2 and 60),
  criado_por uuid not null,
  criado_em timestamptz not null default now(),
  primary key (clinica_id, id),
  foreign key (clinica_id, paciente_id) references pacientes
);
select proteger('series', 'select, insert');

alter table compromissos
  add convenio_id uuid,
  add equipamento_id uuid,
  add serie_id uuid,
  add serie_n smallint,
  add motivo_id uuid,
  add senha smallint check (senha > 0),
  -- Até quando deve voltar. Vazio, vale o prazo do tipo.
  add retorno_em date,
  add retorno_dispensado text check (length(retorno_dispensado) between 3 and 300),
  add foreign key (clinica_id, convenio_id) references convenios,
  add foreign key (clinica_id, equipamento_id) references equipamentos,
  add foreign key (clinica_id, serie_id) references series,
  add foreign key (clinica_id, motivo_id) references motivos,
  add check ((serie_id is null) = (serie_n is null)),
  add constraint sem_choque_equipamento exclude using gist (clinica_id with =, equipamento_id with =, tstzrange(inicio, fim) with &&)
    where (equipamento_id is not null and not encaixe and situacao not in ('cancelado','faltou'));
-- O choque continua barrado no fim de cada comando. Só quem troca dois de lugar, ou empurra uma série inteira,
-- deixa a conferência para o fim da transação.
alter table compromissos
  drop constraint sem_choque_profissional, drop constraint sem_choque_sala, drop constraint sem_choque_equipamento,
  add constraint sem_choque_profissional exclude using gist (clinica_id with =, profissional_id with =, tstzrange(inicio, fim) with &&)
    where (not encaixe and situacao not in ('cancelado','faltou')) deferrable initially immediate,
  add constraint sem_choque_sala exclude using gist (clinica_id with =, sala_id with =, tstzrange(inicio, fim) with &&)
    where (sala_id is not null and not encaixe and situacao not in ('cancelado','faltou')) deferrable initially immediate,
  add constraint sem_choque_equipamento exclude using gist (clinica_id with =, equipamento_id with =, tstzrange(inicio, fim) with &&)
    where (equipamento_id is not null and not encaixe and situacao not in ('cancelado','faltou')) deferrable initially immediate;
create index retornos_devidos on compromissos (clinica_id, retorno_em, id)
  where situacao = 'finalizado' and retorno_em is not null and retorno_dispensado is null;
create index compromissos_da_serie on compromissos (clinica_id, serie_id, inicio) where serie_id is not null;

-- Senha de chegada: começa do 1 todo dia, sem repetir.
create table senhas_do_dia (
  clinica_id uuid not null references clinicas,
  dia date not null,
  ultima smallint not null,
  primary key (clinica_id, dia)
);
select proteger('senhas_do_dia');
create function proxima_senha(p_clinica uuid, p_dia date) returns smallint language sql volatile as $$
  insert into senhas_do_dia (clinica_id, dia, ultima) values (p_clinica, p_dia, 1)
  on conflict (clinica_id, dia) do update set ultima = senhas_do_dia.ultima + 1 returning ultima
$$;

alter table links drop constraint links_assunto_check,
  add constraint links_assunto_check check (assunto in ('documento','receita','orcamento','preconsulta','chegada','agendar'));

-- ---------------------------------------------------------------------------------------------------------
-- 7. O que cada tabela anota e como volta. O motivo das que ficam de fora está em docs/DESFAZER.md.
-- ---------------------------------------------------------------------------------------------------------

-- Agenda
select captura('compromissos', p_evento => 'compromisso',
  p_guarda => $$not exists (select 1 from atendimentos a where a.clinica_id = t.clinica_id and a.compromisso_id = t.id)$$);
select captura('bloqueios', p_evento => 'bloqueio');
select captura('espera', p_evento => 'espera');
select captura('salas', p_evento => 'bloqueio');
select captura('equipamentos', p_evento => 'bloqueio');
select captura('tipos_atendimento', p_evento => 'bloqueio');
select captura('profissional_tipos', '{profissional_id,tipo_id}');
select captura('profissionais');
select captura('expedientes');
select captura('motivos');
select captura('series');
select captura('pacientes', p_evento => 'paciente');

-- Prontuário. O texto clínico nunca vai para o diário.
select captura('atendimentos', p_fora => '{texto,marcas,exame,partes,resumo_hash}',
  p_muda => '{situacao,paciente_id,compromisso_id,encerrado_em,enganado_em}', p_evento => 'atendimento',
  p_guarda => $$t.situacao = 'aberto' and t.texto = '' and t.marcas = '[]' and t.exame = '{}'$$);
select captura('alergias', p_quando => 'insert,update',
  p_anula => $$update alergias set retirada_em = now(), retirada_motivo = coalesce($3, 'Registrada por engano')
               where clinica_id = ($1 ->> 'clinica_id')::uuid and id = ($1 ->> 'id')::uuid$$);
select captura('receitas', p_fora => '{resumo_hash}', p_muda => '{situacao,paciente_id}', p_guarda => $$t.situacao = 'rascunho'$$);
select captura('documentos', p_fora => '{resumo_hash,paciente_resumo,paciente_assinatura,quando,visto_em}', p_muda => '{situacao,paciente_id}',
  p_guarda => $$t.situacao = 'rascunho'$$, p_evento => 'documento');
select captura('infusoes', p_fora => '{resumo_hash,avisos_vistos}', p_muda => '{situacao,poltrona}',
  p_guarda => $$t.situacao = 'rascunho'$$, p_evento => 'infusao');
select captura('avisos_paciente', p_fora => '{dados}', p_muda => '{conferido_em}', p_quando => 'update', p_evento => 'aviso');
select captura('preconsultas', '{compromisso_id}', '{respostas}', '{conferida_em}', p_quando => 'update');
select captura('modelos_documento');
select captura('frases');
-- A arcada volta gravando de novo a versão de antes: a história dela só cresce.
select captura('arcadas', '{paciente_id}', '{orcamento_id}', '{dentes,plano}', p_quando => 'insert,update',
  p_anula => $$update arcadas set dentes = '{}', plano = '[]', versao = versao + 1
               where clinica_id = ($1 ->> 'clinica_id')::uuid and paciente_id = ($1 ->> 'paciente_id')::uuid$$,
  p_depois => $$insert into arcada_versoes (clinica_id, paciente_id, versao, dentes, plano, usuario_id)
    select a.clinica_id, a.paciente_id, a.versao, a.dentes, a.plano, $2 from arcadas a
    where a.clinica_id = ($1 ->> 'clinica_id')::uuid and a.paciente_id = ($1 ->> 'paciente_id')::uuid on conflict do nothing$$);

-- Dinheiro. Nada é apagado: o que nasceu errado fica cancelado, com quem e por quê.
select captura('lancamentos', p_quando => 'insert,update', p_evento => 'caixa',
  p_anula => $$update lancamentos set situacao = 'cancelado', cancelado_em = now(), cancelado_por = $2,
                 cancelado_motivo = coalesce($3, 'Desfeito'), versao = versao + 1
               where clinica_id = ($1 ->> 'clinica_id')::uuid and id = ($1 ->> 'id')::uuid$$);
select captura('producao', p_quando => 'insert,update', p_evento => 'producao',
  p_anula => $$update producao set situacao = 'cancelado', recebido_em = null, taxa = 0, lancamento_id = null,
                 explicacao = coalesce($3, 'Desfeito'), versao = versao + 1
               where clinica_id = ($1 ->> 'clinica_id')::uuid and id = ($1 ->> 'id')::uuid$$);
select captura('orcamentos', p_fora => '{visto_em,visto_vezes}', p_quando => 'insert,update', p_evento => 'orcamento',
  p_muda => '{titulo,situacao,total,desconto,parcelas,valido_ate,chamar_em,motivo,desconto_aprovado_por,enviado_em,respondido_em,profissional_id}',
  p_anula => $$update orcamentos set situacao = 'cancelado', motivo = coalesce($3, 'Desfeito'), versao = versao + 1
               where clinica_id = ($1 ->> 'clinica_id')::uuid and id = ($1 ->> 'id')::uuid$$);
select captura('orcamento_itens', '{orcamento_id,ordem}', p_anula => null);
select captura('orcamento_contatos', p_quando => 'insert,update',
  p_anula => $$update orcamento_contatos set desfeito_em = now()
               where clinica_id = ($1 ->> 'clinica_id')::uuid and id = ($1 ->> 'id')::uuid$$);
select captura('autorizacoes', p_quando => 'insert,update', p_evento => 'autorizacao',
  p_anula => $$update autorizacoes set situacao = 'cancelada', motivo = coalesce($3, 'Desfeito'), versao = versao + 1
               where clinica_id = ($1 ->> 'clinica_id')::uuid and id = ($1 ->> 'id')::uuid$$);
select captura('procedimentos', p_evento => 'procedimento');
select captura('convenios', p_evento => 'convenio');
select captura('metas', '{mes}', p_evento => 'meta');
select captura('repasse_regras', p_evento => 'repasse');
select captura('repasse_ajustes', p_quando => 'insert,update', p_evento => 'repasse',
  p_anula => $$update repasse_ajustes set desfeito_em = now(), desfeito_por = $2
               where clinica_id = ($1 ->> 'clinica_id')::uuid and id = ($1 ->> 'id')::uuid$$);
select captura('repasse_fechamentos', p_fora => '{resumo_hash,resumo}', p_quando => 'insert,update', p_evento => 'repasse',
  p_anula => $$update repasse_fechamentos set reaberto_em = now(), reaberto_por = $2, reaberto_motivo = coalesce($3, 'Desfeito')
               where clinica_id = ($1 ->> 'clinica_id')::uuid and id = ($1 ->> 'id')::uuid$$);

-- O dia da clínica
select captura('estoque_itens', p_evento => 'estoque');
select captura('estoque_movimentos', p_quando => 'insert', p_evento => 'estoque:item_id',
  p_anula => $$insert into estoque_movimentos (clinica_id, id, item_id, lote_id, pedido, tipo, quantidade, destino, motivo, usuario_id, desfaz)
               select clinica_id, id_em_ordem(), item_id, lote_id, gen_random_uuid(), tipo, -quantidade, destino,
                      left('Desfeito: ' || coalesce($3, motivo, 'engano'), 200), $2, id
               from estoque_movimentos where clinica_id = ($1 ->> 'clinica_id')::uuid and id = ($1 ->> 'id')::uuid$$);
select captura('tarefas', p_evento => 'tarefa');
select captura('passagens', p_evento => 'tarefa');
-- Quem leu sai antes do aviso: na volta, o aviso entra primeiro e as leituras cabem nele.
create function tira_leituras() returns trigger language plpgsql security definer set search_path = public, pg_temp as $$
begin
  delete from mural_leituras where clinica_id = old.clinica_id and aviso_id = old.id;
  return old;
end $$;
create trigger leituras_antes before delete on mural for each row execute function tira_leituras();
select captura('mural', p_evento => 'mural');
select captura('mural_leituras', '{aviso_id,usuario_id}', p_quando => 'delete');
select captura('canais', p_evento => 'recado');
-- Até onde cada um leu não é passo de ninguém. Quem volta para o canal não acha tudo por ler.
select captura('canal_pessoas', '{canal_id,usuario_id}', '{lido_ate}', p_quando => 'insert,delete',
  p_depois => $$update canal_pessoas set lido_ate = now() where clinica_id = ($1 ->> 'clinica_id')::uuid
                 and canal_id = ($1 ->> 'canal_id')::uuid and usuario_id = ($1 ->> 'usuario_id')::uuid and lido_ate = '-infinity' and $2 is not null$$);
select captura('recados', p_fora => '{texto}', p_quando => 'insert,update', p_evento => 'recado:canal_id',
  p_anula => $$update recados set apagado_em = now(), apagado_por = $2
               where clinica_id = ($1 ->> 'clinica_id')::uuid and id = ($1 ->> 'id')::uuid$$);
select captura('mensagens', p_fora => '{tentativas}', p_evento => 'mensagem', p_larga => $$t.situacao = 'enviada'$$);
select captura('horarios_clinica', '{dia}', p_evento => 'bloqueio');
select captura('feriados', '{dia}', p_evento => 'bloqueio');
select captura('ajustes', '{chave}');
select captura('regras', p_depois => $$insert into regra_versoes (clinica_id, regra_id, versao, dados, usuario_id)
  select r.clinica_id, r.id, r.versao, jsonb_build_object('quando', r.quando, 'limite', r.limite, 'acao', r.acao, 'exceto', r.exceto,
         'profissional_id', r.profissional_id, 'ligada', r.ligada, 'nota', 'Desfeito'), $2
  from regras r where r.clinica_id = ($1 ->> 'clinica_id')::uuid and r.id = ($1 ->> 'id')::uuid on conflict do nothing$$);

-- Equipe, módulos e marca. Quem teve o acesso mudado entra de novo.
select captura('usuarios', p_fora => '{senha_hash,pin_hash,pin_erros,pin_preso_ate}', p_muda => '{nome,email,cargo,permissoes_mais,permissoes_menos,ativo}',
  p_quando => 'insert,update', p_evento => 'sessao',
  p_anula => $$update usuarios set ativo = false, versao = versao + 1 where clinica_id = ($1 ->> 'clinica_id')::uuid and id = ($1 ->> 'id')::uuid$$,
  p_depois => $$delete from sessoes where clinica_id = ($1 ->> 'clinica_id')::uuid and usuario_id = ($1 ->> 'id')::uuid and $2 is distinct from usuario_id$$);
select captura('modulos_clinica', '{modulo}', p_evento => 'modulos');
-- Sem lista de colunas em `p_muda`: gatilho preso a uma coluna impede que ela saia da tabela depois.
select captura('clinicas', p_fora => '{slug,dominio,fuso,ativa,suspensa,criada_em}',
  p_quando => 'update', p_evento => 'cache', p_clinica => 'id');
