-- O número do registro fica como a pessoa escreveu, com ponto, traço e letra. Para saber se é de outra ficha, o jeito de
-- escrever não conta: 52-98765-4, 52.98765-4 e 5298765-4 são o mesmo registro.
create or replace function registro_sem_enfeite(p_conselho text, p_numero text, p_uf text) returns text language sql immutable as $$
  select p_conselho || ' ' || p_uf || ' ' || ltrim(case when p_conselho = 'CRM' and p_uf = 'RJ' and length(regexp_replace(n, '[^0-9]', '', 'g')) >= 8
    then regexp_replace(n, '^52', '') else n end, '0')
  from (select upper(regexp_replace(p_numero, '[^0-9A-Za-z]', '', 'g')) n) x
$$;
-- O texto pronto da ficha, 'CRM 52-98765-4 RJ', na mesma medida.
create or replace function registro_sem_enfeite(p_dito text) returns text language sql immutable as $$
  select case when p_dito ~ '^[A-Z]+ [^ ]+ [A-Z]{2}$' then registro_sem_enfeite(split_part(p_dito, ' ', 1), split_part(p_dito, ' ', 2), split_part(p_dito, ' ', 3)) else p_dito end
$$;

-- A de antes, com a comparação acima.
create or replace function registro_de_uma_ficha() returns trigger language plpgsql as $$
declare dito text := registro_sem_enfeite(new.conselho, new.numero, new.uf);
begin
  perform pg_advisory_xact_lock(hashtextextended(new.clinica_id::text || dito, 184));
  if exists (select from profissionais p left join profissionais_ficha f on f.clinica_id = p.clinica_id and f.profissional_id = p.id
      where p.clinica_id = new.clinica_id and p.id <> new.profissional_id
        and dito = case when f.profissional_id is null then registro_sem_enfeite(p.conselho) else registro_sem_enfeite(f.conselho, f.numero, f.uf) end)
    or exists (select from registros_a_conferir r, unnest(r.assinou_com) a where r.clinica_id = new.clinica_id and r.profissional_id <> new.profissional_id and dito = registro_sem_enfeite(a)) then
    raise exception 'registro de outra ficha' using errcode = 'unique_violation', constraint = 'registro_de_outra_ficha', table = 'profissionais_ficha';
  end if;
  return new;
end $$;

-- As abas da planilha: quantas linhas cada uma deu, ou por que ficou de fora.
alter table importacoes add column if not exists abas jsonb not null default '[]';
-- Dois valores são o mesmo quando só mudam acento, caixa e sinal: "(92) 99123-0001" e "92991230001".
create or replace function so_letras(t text) returns text language sql immutable as $$
  select regexp_replace(sem_acento(t), '[^0-9a-z]', '', 'g')
$$;

-- Tira o que a importação trouxe, como em 0091, também de quem veio em duas linhas da mesma planilha.
create or replace function tira_importados(p_importacao uuid, p_lote int) returns int
language plpgsql security definer set search_path = public, pg_temp as $$
declare c uuid := clinica_atual(); t text; ate int; l record; k int; feitas int := 0; motivo text; tem jsonb;
  na_dele int; na_ficha int; do_paciente constant text[] := '{nome_social,nascimento,cpf,telefone,email,convenio,convenio_validade}';
begin
  select tipo, passou into t, ate from importacoes where clinica_id = c and id = p_importacao and situacao = 'desfazendo';
  if t is null then return 0; end if;
  -- Texto trazido não tem dependente: sai o lote inteiro de uma vez.
  if t in ('evolucoes','anotacoes') then
    with x as (select n, alvo_id from importacao_linhas where clinica_id = c and importacao_id = p_importacao and situacao = 'entrou'
               and n > ate order by n limit p_lote * 10),
      s as (delete from trazidos d using x where d.clinica_id = c and d.id = x.alvo_id and d.conferido_em is null returning d.id),
      u as (update importacao_linhas i set situacao = case when s.id is not null then 'voltou' else 'ficou' end,
              porque = case when s.id is null then 'alguém já conferiu' end
            from x left join s on s.id = x.alvo_id where i.clinica_id = c and i.importacao_id = p_importacao and i.n = x.n returning i.n)
    select count(*), max(n) into feitas, k from u;
    update importacoes set passou = coalesce(k, passou) where clinica_id = c and id = p_importacao;
    return feitas;
  end if;
  for l in select n, alvo_id, situacao, dados from importacao_linhas
           where clinica_id = c and importacao_id = p_importacao and situacao in ('entrou','completou') and n > ate order by n limit p_lote loop
    motivo := 'mudou depois';
    begin
      -- O que nasceu junto da linha. Se a ficha acabar ficando, isto volta com ela: alergia não some de quem continua.
      delete from alergias x where x.clinica_id = c and x.trazida_de = p_importacao and x.trazida_linha = l.n
        and x.conferida_em is null and x.retirada_em is null;
      delete from trazidos x where x.clinica_id = c and x.importacao_id = p_importacao and x.linha = l.n and x.conferido_em is null;
      delete from paciente_codigos x where x.clinica_id = c and x.importacao_id = p_importacao and x.linha = l.n;
      if exists (select 1 from trazidos x where x.clinica_id = c and x.importacao_id = p_importacao and x.linha = l.n)
         or exists (select 1 from alergias x where x.clinica_id = c and x.trazida_de = p_importacao and x.trazida_linha = l.n) then
        motivo := 'alguém já conferiu';
        raise exception 'fica';
      end if;
      k := 1;
      if l.situacao = 'completou' and t = 'financeiro' then
        -- A conta em aberto que o arquivo novo disse paga volta a ficar em aberto.
        perform set_config('app.desfaz', 'sim', true), set_config('app.corrige', 'sim', true);
        update lancamentos x set situacao = 'previsto', forma = null, confirmado_em = null, confirmado_por = null, dia = vence_em,
            versao = x.versao + 1
          where x.clinica_id = c and x.id = l.alvo_id and x.situacao = 'confirmado' and x.versao = (l.dados->>'versao')::int;
        get diagnostics k = row_count;
        perform set_config('app.desfaz', '', true), set_config('app.corrige', '', true);
      elsif l.situacao = 'completou' then
        -- Só limpa o campo que ainda está como o arquivo deixou.
        select jsonb_object_agg(e.key, null) into tem
          from pacientes p left join pacientes_ficha f on f.clinica_id = c and f.paciente_id = p.id
          cross join lateral jsonb_each(coalesce(l.dados, '{}')) e
          where p.clinica_id = c and p.id = l.alvo_id and (to_jsonb(p) || coalesce(to_jsonb(f), '{}'))->e.key = e.value;
        if tem is not null then
          update pacientes x set (nome_social, nascimento, cpf, telefone, email, convenio, convenio_validade, versao) =
            (select r.nome_social, r.nascimento, r.cpf, r.telefone, r.email, r.convenio, r.convenio_validade, x.versao + 1
             from jsonb_populate_record(x, tem) r) where x.clinica_id = c and x.id = l.alvo_id;
          perform troca_ficha(l.alvo_id, (select to_jsonb(f) || tem from pacientes_ficha f where f.clinica_id = c and f.paciente_id = l.alvo_id));
        end if;
      elsif t = 'pacientes' then
        -- Outras linhas da mesma planilha completaram esta ficha: o que elas puseram sai junto, e não conta como alguém ter mexido.
        delete from alergias x where x.clinica_id = c and x.trazida_de = p_importacao and x.paciente_id = l.alvo_id
          and x.conferida_em is null and x.retirada_em is null;
        delete from trazidos x where x.clinica_id = c and x.importacao_id = p_importacao and x.paciente_id = l.alvo_id and x.conferido_em is null;
        delete from paciente_codigos x where x.clinica_id = c and x.importacao_id = p_importacao and x.paciente_id = l.alvo_id;
        select count(*) filter (where i.dados ?| do_paciente), count(*) filter (where i.dados - do_paciente <> '{}') into na_dele, na_ficha
          from importacao_linhas i where i.clinica_id = c and i.importacao_id = p_importacao and i.situacao = 'completou' and i.alvo_id = l.alvo_id;
        delete from pacientes p where p.clinica_id = c and p.id = l.alvo_id and p.versao = 1 + na_dele and p.junto_de is null
          and not exists (select 1 from pacientes_ficha f where f.clinica_id = c and f.paciente_id = p.id and f.versao > 1 + na_ficha);
        get diagnostics k = row_count;
      elsif t = 'agenda' then
        delete from compromissos x where x.clinica_id = c and x.id = l.alvo_id and x.versao = 1 and x.situacao = 'marcado';
        get diagnostics k = row_count;
        -- Horário que já tinha passado era só história, e saiu lá em cima.
        if k = 0 and not exists (select 1 from compromissos x where x.clinica_id = c and x.id = l.alvo_id) then k := 1; end if;
      elsif t = 'procedimentos' then
        delete from procedimentos x where x.clinica_id = c and x.id = l.alvo_id and x.versao = 1;
        get diagnostics k = row_count;
      elsif t = 'financeiro' then
        if exists (select 1 from lancamentos x where x.clinica_id = c and x.trazido_de = p_importacao and x.trazida_linha = l.n and x.versao > 1) then
          k := 0;
        else
          delete from lancamentos x where x.clinica_id = c and x.trazido_de = p_importacao and x.trazida_linha = l.n;
        end if;
      elsif t = 'arquivos' then
        delete from anexos x where x.clinica_id = c and x.id = l.alvo_id and x.versao = 1;
        get diagnostics k = row_count;
      end if;
      if k = 0 then raise exception 'fica'; end if;
    exception
      when raise_exception then k := 0;
      when foreign_key_violation or restrict_violation then
        k := 0;
        motivo := 'já está em uso';
    end;
    update importacao_linhas set situacao = case when k >= 1 then 'voltou' else 'ficou' end,
      porque = case when k = 0 then motivo end, dados = null where clinica_id = c and importacao_id = p_importacao and n = l.n;
    ate := l.n;
    feitas := feitas + 1;
  end loop;
  update importacoes set passou = ate where clinica_id = c and id = p_importacao;
  return feitas;
end $$;

-- Em que passo a clínica está, como em 0181.
create or replace function passo_da_chegada(p_clinica uuid) returns text language plpgsql stable
security definer set search_path = public, pg_temp as $$
declare p primeiros_passos; antes text := current_setting('app.clinica', true); r text;
begin
  select * into p from primeiros_passos where clinica_id = p_clinica;
  perform set_config('app.clinica', p_clinica::text, true);
  r := case
    when exists (select from contratos k where k.clinica_id = p_clinica and k.a_pagar) then 'pagar'
    when exists (select from lancamentos l where l.clinica_id = p_clinica and l.tipo = 'entrada' and l.situacao = 'confirmado' and l.trazido_de is null)
      and exists (select from atendimentos a where a.clinica_id = p_clinica and a.situacao = 'encerrado') then 'pronto'
    -- Só convênio: quem paga é a operadora, semanas depois. Atendeu, chegou.
    when exists (select from atendimentos a where a.clinica_id = p_clinica and a.situacao = 'encerrado') then case when p.recebe = 'convenio' then 'pronto' else 'receber' end
    when exists (select from compromissos c where c.clinica_id = p_clinica and c.situacao <> 'cancelado') then 'atender'
    when p.vem = 'sistema' and not exists (select from pacientes x where x.clinica_id = p_clinica) then 'trazer'
    when (select count(*) < 2 and not coalesce(bool_or(s.versao > 1), false) from salas s where s.clinica_id = p_clinica) then 'horario'
    when not exists (select from tipos_atendimento t where t.clinica_id = p_clinica and t.ativo and t.preco is not null) then 'precos'
    when p.recebe in ('convenio', 'os_dois') and not exists (select from convenios v where v.clinica_id = p_clinica and v.ativo) then 'convenio'
    when p.com in ('secretaria', 'equipe') and (select count(*) from usuarios u where u.clinica_id = p_clinica and u.ativo) < 2 then 'equipe'
    else 'marcar' end;
  perform set_config('app.clinica', coalesce(antes, ''), true);
  return r;
end $$;

-- A carta de quem já fez a consulta de ensaio não manda ensaiar.
create or replace function carta_da_chegada(p_clinica uuid, p_tipo text, p_resumo bytea) returns text language plpgsql
security definer set search_path = public, pg_temp as $$
declare passo text;
begin
  if not exists (select from primeiros_passos p where p.clinica_id = p_clinica and p.cartas) then return null; end if;
  passo := passo_da_chegada(p_clinica);
  if p_tipo = 'chegada_3' and passo in ('atender', 'receber', 'pronto') then return null; end if;
  if passo = 'atender' and exists (select from primeiros_vistos v where v.clinica_id = p_clinica and v.dica = 'ensaio') then passo := 'ensaiou'; end if;
  insert into cartas_links (clinica_id, resumo) values (p_clinica, p_resumo) on conflict do nothing;
  return passo;
end $$;

-- A própria pessoa trocou a senha, e ninguém reclamou em uma semana: o aviso sai do alto da tela e fica na lista. O de
-- senha dada por outra pessoa espera até ser lido.
create or replace function ja_se_sabe(p_tipo text, p_dados jsonb, p_em timestamptz) returns boolean language sql stable as $$
  select p_tipo = 'senha_trocada' and p_dados ->> 'por' is null and p_em < now() - interval '7 days'
$$;
