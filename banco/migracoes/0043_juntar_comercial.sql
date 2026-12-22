-- Contatos e o plano da clínica seguem a pessoa quando dois cadastros se juntam, e voltam quando se separam.

create or replace function tabelas_do_paciente() returns table (tabela text, chave text, regra text) language sql immutable as $$
  values ('alergias','id','muda'), ('anexos','id','muda'), ('arcada_versoes','versao','segue'), ('arcadas','paciente_id','uma_so'),
    ('atendimentos','id','muda'), ('autorizacoes','id','muda'), ('avisos_paciente','id','muda'), ('clube_adesoes','id','muda'), ('clube_pessoas','adesao_id','muda'), ('clube_usos','id','segue'), ('compromissos','id','muda'),
    ('consentimentos','id','muda'), ('contatos','id','muda'), ('documentos','id','muda'), ('espera','id','muda'), ('exames','id','muda'),
    ('infusoes','id','muda'), ('lancamentos','id','muda'), ('links','token_hash','muda'), ('mensagens','id','muda'),
    ('opinioes','id','muda'), ('orcamentos','id','muda'), ('paciente_palavras','palavra','propria'),
    ('pacientes_ficha','paciente_id','propria'), ('passo_linhas','chave','propria'), ('passos','id','propria'),
    ('producao','id','muda'), ('recados','id','muda'), ('receitas','id','muda'), ('series','id','muda'), ('tarefas','id','muda')
$$;

-- O uso do plano vai atrás de quem está no plano.
do $$ declare f text; begin
  select conname into strict f from pg_constraint where conrelid = 'clube_usos'::regclass and confrelid = 'clube_pessoas'::regclass;
  execute format('alter table clube_usos drop constraint %I, add constraint %I foreign key (clinica_id, adesao_id, paciente_id) '
    || 'references clube_pessoas (clinica_id, adesao_id, paciente_id) on update cascade', f, f);
end $$;
select tabela_de_paciente(t::regclass) from unnest('{clube_adesoes,clube_pessoas,clube_usos,contatos}'::text[]) t;

create index adesoes_do_paciente on clube_adesoes (clinica_id, paciente_id);
create index planos_do_paciente on clube_pessoas (clinica_id, paciente_id);
create index usos_do_paciente on clube_usos (clinica_id, adesao_id, paciente_id);
create index contatos_indicados on contatos (clinica_id, indicado_por) where indicado_por is not null;

create function segue_indicacao() returns trigger language plpgsql as $$
declare outro uuid;
begin
  for i in 1..10 loop
    select junto_de into outro from pacientes where clinica_id = new.clinica_id and id = new.indicado_por for key share;
    exit when outro is null;
    new.indicado_por := outro;
  end loop;
  return new;
end $$;
create trigger a_segue_indicacao before insert on contatos for each row when (new.indicado_por is not null) execute function segue_indicacao();

-- O que alguém precisa acertar antes. A prévia mostra, e a junção confere de novo com as duas fichas presas.
create function impede_juntar(p_de uuid, p_para uuid) returns text language sql stable as $$
  select case
    when exists (select 1 from alergias x join alergias y on y.clinica_id = x.clinica_id and y.paciente_id = p_para and y.retirada_em is null
                   and sem_acento(y.substancia) = sem_acento(x.substancia) and y.gravidade <> x.gravidade
                 where x.clinica_id = clinica_atual() and x.paciente_id = p_de and x.retirada_em is null) then 'alergia_diferente'
    when exists (select 1 from atendimentos x join atendimentos y on y.clinica_id = x.clinica_id and y.paciente_id = p_para
                   and y.profissional_id = x.profissional_id and y.compromisso_id is null and y.situacao = 'aberto'
                 where x.clinica_id = clinica_atual() and x.paciente_id = p_de and x.compromisso_id is null and x.situacao = 'aberto')
      then 'atendimento_aberto'
    -- Uma pessoa está em um plano por vez.
    when exists (select 1 from clube_pessoas x join clube_pessoas y on y.clinica_id = x.clinica_id and y.paciente_id = p_para and y.saiu_em is null
                 where x.clinica_id = clinica_atual() and x.paciente_id = p_de and x.saiu_em is null) then 'dois_planos'
    when exists (select 1 from clube_pessoas x join clube_pessoas y on y.clinica_id = x.clinica_id and y.paciente_id = p_para
                   and y.adesao_id = x.adesao_id
                 where x.clinica_id = clinica_atual() and x.paciente_id = p_de and x.saiu_em is null) then 'ja_saiu_do_plano'
  end
$$;

create or replace function junta_cadastros(p_id uuid, p_de uuid, p_para uuid, p_usuario uuid, p_motivo text) returns jsonb
language plpgsql security definer set search_path = public, pg_temp as $$
declare
  c uuid := clinica_atual(); t record; k int; foram jsonb := '{}'; so text;
  a pacientes; b pacientes; fa jsonb; fb jsonb; ca text[]; cf text[];
begin
  -- Na mesma ordem de quem mexe na produção, para ninguém esperar pelo outro em círculo.
  perform fila_do_repasse(c);
  perform 1 from pacientes where clinica_id = c and id in (p_de, p_para) order by id for update;
  select * into a from pacientes where clinica_id = c and id = p_de;
  select * into b from pacientes where clinica_id = c and id = p_para;
  if a.id is null or b.id is null then return null; end if;
  if a.id = b.id or a.junto_de is not null or b.junto_de is not null then
    raise exception 'cadastro já juntado' using errcode = 'check_violation', constraint = 'ja_juntado';
  end if;
  so := impede_juntar(a.id, b.id);
  if so is not null then raise exception 'junção impedida' using errcode = 'check_violation', constraint = so; end if;

  insert into juncoes (clinica_id, id, de, para, motivo, feita_por) values (c, p_id, a.id, b.id, p_motivo, p_usuario);
  perform set_config('app.juntando', 'sim', true);
  for t in select * from tabelas_do_paciente() where regra in ('muda','uma_so') order by tabela loop
    so := case
      -- A mesma alergia nos dois: a do cadastro que fica já protege, e a outra continua onde está.
      when t.tabela = 'alergias' then ' and (x.retirada_em is not null or not exists (select 1 from alergias y where y.clinica_id = $1 '
        || 'and y.paciente_id = $3 and y.retirada_em is null and sem_acento(y.substancia) = sem_acento(x.substancia)))'
      -- Já estiveram no mesmo plano, e a que sai não está mais: o passado de cada uma fica onde está.
      when t.tabela = 'clube_pessoas' then ' and not exists (select 1 from clube_pessoas y where y.clinica_id = $1 '
        || 'and y.paciente_id = $3 and y.adesao_id = x.adesao_id)'
      when t.regra = 'uma_so' then format(' and not exists (select 1 from %I y where y.clinica_id = $1 and y.paciente_id = $3)', t.tabela)
      else '' end;
    -- Os nomes vêm da lista fixa de `tabelas_do_paciente`. Quem só tem um por paciente é achado pela palavra `dele`.
    execute format('with m as (update %I x set paciente_id = $3 where x.clinica_id = $1 and x.paciente_id = $2%s returning %s as chave) '
      || 'insert into juncao_linhas select $1, $4, %L, chave from m', t.tabela, so,
      case when t.regra = 'uma_so' then '''dele''' else format('x.%I::text', t.chave) end, t.tabela)
      using c, a.id, b.id, p_id;
    get diagnostics k = row_count;
    if k > 0 then foram := foram || jsonb_build_object(t.tabela, k); end if;
  end loop;
  -- Quem indicou alguém é a mesma pessoa, com a ficha que ficou.
  with m as (update contatos set indicado_por = b.id where clinica_id = c and indicado_por = a.id returning id)
    insert into juncao_linhas select c, p_id, 'contatos.indicado_por', id::text from m;
  -- Só completa o que estava vazio. Nada do cadastro que fica é trocado.
  update pacientes set junto_de = b.id, versao = versao + 1 where clinica_id = c and id = a.id;
  ca := completa_ficha(to_jsonb(a), to_jsonb(b), '{nome_social,nascimento,cpf,telefone,email,"convenio,convenio_validade"}');
  update pacientes p set (nome_social, nascimento, cpf, telefone, email, convenio, convenio_validade) =
      (select r.nome_social, r.nascimento, r.cpf, r.telefone, r.email, r.convenio, r.convenio_validade
       from jsonb_populate_record(p, so_os_campos(to_jsonb(a), ca)) r), versao = versao + 1
    where clinica_id = c and id = b.id;
  select to_jsonb(f) into fa from pacientes_ficha f where clinica_id = c and paciente_id = a.id;
  select to_jsonb(f) into fb from pacientes_ficha f where clinica_id = c and paciente_id = b.id;
  cf := completa_ficha(fa, coalesce(fb, '{}'), '{"cep,rua,numero,complemento,bairro,cidade,uf,ibge",mae,sexo,tratamento,'
    '"responsavel_nome,responsavel_cpf,responsavel_parentesco,responsavel_telefone",'
    '"emergencia_nome,emergencia_parentesco,emergencia_telefone",carteirinha,conheceu,observacao,falecido_em}');
  if cardinality(cf) > 0 then
    insert into pacientes_ficha (clinica_id, paciente_id, versao) values (c, b.id, 0) on conflict do nothing;
    perform troca_ficha(b.id, so_os_campos(fa, cf));
  end if;
  update juncoes set levou = foram, completou = ca || cf where clinica_id = c and id = p_id;
  perform set_config('app.juntando', '', true);
  return foram;
end $$;

create or replace function separa_cadastros(p_id uuid, p_usuario uuid, p_motivo text) returns jsonb
language plpgsql security definer set search_path = public, pg_temp as $$
declare
  c uuid := clinica_atual(); j juncoes; t record; k int; voltou jsonb := '{}';
  a pacientes; b pacientes; fa jsonb; fb jsonb; tira jsonb;
begin
  perform fila_do_repasse(c);
  select * into j from juncoes where clinica_id = c and id = p_id for update;
  if j.id is null then return null; end if;
  if j.desfeita_em is not null then
    raise exception 'já desfeita' using errcode = 'check_violation', constraint = 'ja_separado';
  end if;
  perform 1 from pacientes where clinica_id = c and id in (j.de, j.para) order by id for update;
  select * into a from pacientes where clinica_id = c and id = j.de;
  select * into b from pacientes where clinica_id = c and id = j.para;
  if b.junto_de is not null then
    raise exception 'juntado de novo' using errcode = 'check_violation', constraint = 'junto_depois';
  end if;
  perform set_config('app.juntando', 'sim', true);
  for t in select * from tabelas_do_paciente() where regra in ('muda','uma_so') order by tabela loop
    execute format('update %I x set paciente_id = $2 from juncao_linhas l where l.clinica_id = $1 and l.juncao_id = $4 '
      || 'and l.tabela = %L and x.clinica_id = $1 and x.paciente_id = $3 and %s', t.tabela, t.tabela,
      case when t.regra = 'uma_so' then 'l.chave = ''dele''' else format('x.%I::text = l.chave', t.chave) end)
      using c, a.id, b.id, j.id;
    get diagnostics k = row_count;
    if k > 0 then voltou := voltou || jsonb_build_object(t.tabela, k); end if;
  end loop;
  update contatos x set indicado_por = a.id from juncao_linhas l where l.clinica_id = c and l.juncao_id = j.id
    and l.tabela = 'contatos.indicado_por' and x.clinica_id = c and x.indicado_por = b.id and x.id::text = l.chave;
  -- Campo que veio do outro volta a ficar vazio, se ninguém escreveu outra coisa nele.
  select to_jsonb(f) into fa from pacientes_ficha f where clinica_id = c and paciente_id = a.id;
  select to_jsonb(f) into fb from pacientes_ficha f where clinica_id = c and paciente_id = b.id;
  select coalesce(jsonb_object_agg(x, null), '{}') into tira from unnest(j.completou) x where to_jsonb(a)->x = to_jsonb(b)->x;
  update pacientes p set (nome_social, nascimento, cpf, telefone, email, convenio, convenio_validade) =
      (select r.nome_social, r.nascimento, r.cpf, r.telefone, r.email, r.convenio, r.convenio_validade
       from jsonb_populate_record(p, tira) r), versao = versao + 1
    where clinica_id = c and id = b.id;
  select coalesce(jsonb_object_agg(x, null), '{}') into tira from unnest(j.completou) x where fa->x = fb->x;
  if tira <> '{}' then perform troca_ficha(b.id, tira); end if;
  update pacientes set junto_de = null, versao = versao + 1 where clinica_id = c and id = a.id;
  update juncoes set desfeita_por = p_usuario, desfeita_em = now(), desfeita_motivo = p_motivo, versao = versao + 1
    where clinica_id = c and id = j.id;
  perform set_config('app.juntando', '', true);
  return voltou;
end $$;
