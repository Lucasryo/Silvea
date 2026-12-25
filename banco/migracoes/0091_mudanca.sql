-- A mudança: a clínica sai do sistema antigo com tudo. Cada arquivo que ela solta vira uma ou mais importações, a mesma
-- peça de 0035, e a mudança é quem as leva juntas: lê, confere, faz entrar, prova e desfaz.

create table mudancas (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  -- O nome do sistema antigo, como a clínica o chama. O código do paciente vale dentro dele.
  fonte text not null default 'Sistema antigo' check (length(fonte) between 2 and 60),
  situacao text not null default 'chegando'
    check (situacao in ('chegando','lendo','conferindo','conferida','entrando','provando','pronta','desfazendo','desfeita')),
  -- {"profissional": {"dr joao": "uuid"}, "tipo": {"botox": "uuid"}}: quem é quem, dito pela pessoa.
  nomes jsonb not null default '{}' check (jsonb_typeof(nomes) = 'object'),
  -- O servidor que está fazendo dá sinal a cada lote, como na importação solta.
  vivo_em timestamptz,
  criada_por uuid not null,
  criada_em timestamptz not null default now(),
  confirmada_em timestamptz,
  pronta_em timestamptz,
  desfeita_por uuid,
  desfeita_em timestamptz,
  desfeita_motivo text check (length(desfeita_motivo) between 5 and 200),
  versao int not null default 1,
  primary key (clinica_id, id),
  foreign key (clinica_id, criada_por) references usuarios
);
select proteger('mudancas');
-- Uma por vez: duas mudanças andando juntas não saberiam de quem é cada paciente.
create unique index mudanca_aberta on mudancas (clinica_id) where situacao not in ('pronta','desfeita');

create table mudanca_arquivos (
  clinica_id uuid not null,
  mudanca_id uuid not null,
  id uuid not null,
  -- Com a pasta, como veio: "Fotos/1042/antes.jpg". É por ela que se acha de quem é.
  caminho text not null check (length(caminho) between 1 and 400),
  tamanho bigint not null check (tamanho between 1 and 2147483648),
  situacao text not null default 'chegando' check (situacao in ('chegando','lido','recusado')),
  porque text,
  -- Veio de dentro de outro pacote.
  de_id uuid,
  ordem int not null default 0,
  primary key (clinica_id, id),
  foreign key (clinica_id, mudanca_id) references mudancas on delete cascade
);
create index arquivos_da_mudanca on mudanca_arquivos (clinica_id, mudanca_id, ordem);
select proteger('mudanca_arquivos');
-- Os bytes esperam no banco, em pedaços: os dois servidores alcançam, e se um cair o outro continua. Somem quando a
-- mudança acaba.
create table mudanca_pedacos (
  clinica_id uuid not null,
  arquivo_id uuid not null,
  n int not null check (n >= 0),
  bytes bytea not null check (octet_length(bytes) between 1 and 1048576),
  primary key (clinica_id, arquivo_id, n),
  foreign key (clinica_id, arquivo_id) references mudanca_arquivos on delete cascade
);
-- Já chega comprimido: tentar de novo só gasta processador.
alter table mudanca_pedacos alter column bytes set storage external;
select proteger('mudanca_pedacos');

-- Cada lista de dentro dos arquivos é uma importação.
do $$ declare f text; begin
  select conname into f from pg_constraint where conrelid = 'importacoes'::regclass and contype = 'c' and pg_get_constraintdef(oid) like '%procedimentos%';
  execute format('alter table importacoes drop constraint %I', f);
  select conname into f from pg_constraint where conrelid = 'importacao_linhas'::regclass and contype = 'c' and pg_get_constraintdef(oid) like '%voltou%';
  execute format('alter table importacao_linhas drop constraint %I', f);
end $$;
alter table importacoes
  add constraint importacoes_tipo check (tipo in ('pacientes','agenda','procedimentos','complemento','indice','alergias','remedios',
    'evolucoes','anotacoes','financeiro','arquivos','fora')),
  add column mudanca_id uuid,
  -- O arquivo de onde a lista veio e, na planilha com várias abas, o nome da aba.
  add column origem uuid,
  add column folha text not null default '' check (length(folha) <= 120),
  add column ordem smallint not null default 0,
  -- A última linha que o passo de agora já olhou: a próxima leva começa dela, sem passar de novo pelas feitas.
  add column passou int not null default 0,
  -- Quanto o sistema confia no que disse que a lista é, de 0 a 100. Escolhida pela pessoa, 100.
  add column certeza smallint not null default 100 check (certeza between 0 and 100),
  -- As contas do que veio e do que entrou.
  add column prova jsonb not null default '{}',
  add foreign key (clinica_id, mudanca_id) references mudancas on delete cascade;
create index importacoes_da_mudanca on importacoes (clinica_id, mudanca_id, ordem) where mudanca_id is not null;
alter table importacao_linhas
  -- completa: a ficha já existe e a linha preenche o que falta nela.
  add constraint importacao_linhas_situacao check (situacao in ('lida','nova','completa','repete','erro','entrou','completou','voltou','ficou')),
  -- De quem é a linha. O paciente ganha o id já na conferência, para a evolução dele saber a quem pertence antes de ele entrar.
  add column de_quem uuid,
  add column valor bigint,
  add column marca uuid;

-- Por onde se acha cada pessoa durante a mudança: "c:1042", "d:52998224725", "n:ana souza", "a:fotos/ana.jpg".
create table mudanca_pessoas (
  clinica_id uuid not null,
  mudanca_id uuid not null,
  chave text collate "C" not null,
  pessoa_id uuid not null,
  nome text not null,
  nascimento date,
  cpf text,
  telefone text,
  primary key (clinica_id, mudanca_id, chave, pessoa_id),
  foreign key (clinica_id, mudanca_id) references mudancas on delete cascade
);
select proteger('mudanca_pessoas');

-- Dez pessoas sorteadas, com o que estava escrito no arquivo delas, para alguém comparar com a ficha.
create table mudanca_amostra (
  clinica_id uuid not null,
  mudanca_id uuid not null,
  n smallint not null,
  pessoa_id uuid not null,
  nome text not null,
  -- [["CPF","52998224725","cpf"]]: a coluna, o que estava nela e o campo para onde foi.
  antes jsonb not null,
  -- {"evolucoes": 12}: quantas linhas de cada lista eram desta pessoa.
  numeros jsonb not null default '{}',
  resposta text check (resposta in ('certo','errado')),
  nota text check (length(nota) <= 500),
  respondida_por uuid,
  respondida_em timestamptz,
  primary key (clinica_id, mudanca_id, n),
  foreign key (clinica_id, mudanca_id) references mudancas on delete cascade
);
select proteger('mudanca_amostra');

-- O código que o paciente tinha no sistema antigo. Fica para sempre: é por ele que o próximo arquivo acha a mesma pessoa.
create table paciente_codigos (
  clinica_id uuid not null,
  id uuid not null,
  paciente_id uuid not null,
  fonte text not null check (length(fonte) between 2 and 60),
  codigo text not null check (length(codigo) between 1 and 60),
  importacao_id uuid not null,
  linha int not null,
  primary key (clinica_id, id),
  unique (clinica_id, fonte, codigo),
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, importacao_id) references importacoes
);
create index codigos_do_paciente on paciente_codigos (clinica_id, paciente_id);
create index codigos_da_importacao on paciente_codigos (clinica_id, importacao_id, linha);
select proteger('paciente_codigos', 'select, insert, update');
select entra_no_paciente('paciente_codigos');

-- O que veio escrito de outro sistema. Não é registro feito aqui: guarda a data e o autor com as letras que tinham, não tem
-- assinatura da Silvea e ninguém corrige. Só muda a marca de conferido.
create table trazidos (
  clinica_id uuid not null,
  id uuid not null,
  paciente_id uuid not null,
  tipo text not null check (tipo in ('evolucao','anotacao','remedio','horario','cadastro')),
  -- Só para pôr em ordem. Sem data no arquivo, vale o momento em que chegou, e `quando_texto` fica nulo.
  quando timestamptz not null,
  quando_texto text check (length(quando_texto) <= 80),
  autor text check (length(autor) <= 160),
  titulo text check (length(titulo) <= 200),
  texto text not null check (length(texto) between 1 and 400000),
  fonte text not null,
  marca uuid not null,
  importacao_id uuid not null,
  linha int not null,
  trazido_em timestamptz not null default now(),
  conferido_em timestamptz,
  conferido_por uuid,
  primary key (clinica_id, id),
  check ((conferido_em is null) = (conferido_por is null)),
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, importacao_id) references importacoes
);
create index trazidos_do_paciente on trazidos (clinica_id, paciente_id, quando desc, id desc);
create index trazidos_pela_marca on trazidos (clinica_id, marca);
create index trazidos_da_importacao on trazidos (clinica_id, importacao_id, linha);
create function trazido_fixo() returns trigger language plpgsql as $$
begin
  if to_jsonb(new) - '{conferido_em,conferido_por}'::text[] = to_jsonb(old) - '{conferido_em,conferido_por}'::text[] then return new; end if;
  raise exception 'registro trazido não pode ser alterado' using errcode = 'restrict_violation';
end $$;
create trigger trazido_fixo before update on trazidos for each row execute function trazido_fixo();
select proteger('trazidos', 'select, insert, update');
select entra_no_paciente('trazidos');

-- Alergia que veio do sistema antigo já avisa como as outras, e diz que falta conferir.
alter table alergias
  add column trazida_de uuid,
  add column trazida_linha int,
  add column conferida_em timestamptz,
  add column conferida_por uuid,
  add foreign key (clinica_id, trazida_de) references importacoes;
create index alergias_trazidas on alergias (clinica_id, trazida_de, trazida_linha) where trazida_de is not null;
create or replace function alergia_so_retira() returns trigger language plpgsql as $$
declare conf text[] := '{conferida_em,conferida_por}'; ret text[] := '{retirada_em,retirada_motivo}';
begin
  if desfazendo() or (old.retirada_em is null and new.retirada_em is not null and new.retirada_motivo is not null
     and to_jsonb(new) - ret = to_jsonb(old) - ret)
     or (old.trazida_de is not null and old.retirada_em is null and to_jsonb(new) - conf = to_jsonb(old) - conf) then
    return new;
  end if;
  raise exception 'alergia registrada não pode ser alterada' using errcode = 'restrict_violation';
end $$;

-- Dinheiro do sistema antigo. `marca_trazida` reconhece a mesma conta no arquivo seguinte. A forma pode faltar: o sistema
-- antigo às vezes não diz, e inventar uma mudaria a conta de alguém.
do $$ declare f text; begin
  select conname into f from pg_constraint where conrelid = 'lancamentos'::regclass and contype = 'c'
    and pg_get_constraintdef(oid) like '%confirmado_por IS NOT NULL%';
  execute format('alter table lancamentos drop constraint %I', f);
end $$;
alter table lancamentos
  add column trazido_de uuid,
  add column trazida_linha int,
  add column marca_trazida uuid,
  add constraint confirmado_inteiro check (situacao <> 'confirmado' or (confirmado_em is not null and confirmado_por is not null
    and (forma is not null or trazido_de is not null))),
  add foreign key (clinica_id, trazido_de) references importacoes;
-- Pagamento de anos atrás não é notícia para o programa ligado à clínica.
drop trigger avisa_fora_ao_criar on lancamentos;
create trigger avisa_fora_ao_criar after insert on lancamentos for each row
  when (new.situacao = 'confirmado' and new.trazido_de is null and (new.tipo = 'entrada' or new.estorno_de is not null)) execute function avisa_dinheiro();
create index lancamentos_trazidos on lancamentos (clinica_id, trazido_de, trazida_linha) where trazido_de is not null;
create index lancamentos_pela_marca on lancamentos (clinica_id, marca_trazida) where marca_trazida is not null;

-- Preenche só o que está em branco na ficha e devolve o que preencheu, para a volta saber o que tirar.
create function completa_trazido(p_paciente uuid, p jsonb) returns jsonb language plpgsql as $$
declare
  c uuid := clinica_atual(); a jsonb; f jsonb; novo_a jsonb; novo_f jsonb;
  da constant text[] := '{nome_social,nascimento,cpf,telefone,email,"convenio,convenio_validade"}';
  dafi constant text[] := '{"cep,rua,numero,complemento,bairro,cidade,uf",mae,sexo,"responsavel_nome,responsavel_cpf,responsavel_parentesco,responsavel_telefone","emergencia_nome,emergencia_telefone",carteirinha,conheceu,observacao}';
begin
  select to_jsonb(x) into a from pacientes x where x.clinica_id = c and x.id = p_paciente for update;
  if a is null then return null; end if;
  -- O CPF que já é de outra ficha não entra nesta.
  if p ? 'cpf' and exists (select 1 from pacientes x where x.clinica_id = c and x.cpf = p->>'cpf' and x.id <> p_paciente and x.junto_de is null) then
    p := p - 'cpf';
  end if;
  novo_a := so_os_campos(p, completa_ficha(p, a, da));
  if novo_a <> '{}' then
    update pacientes x set (nome_social, nascimento, cpf, telefone, email, convenio, convenio_validade, versao) =
      (select r.nome_social, r.nascimento, r.cpf, r.telefone, r.email, r.convenio, r.convenio_validade, x.versao + 1
       from jsonb_populate_record(x, novo_a) r)
      where x.clinica_id = c and x.id = p_paciente;
  end if;
  select to_jsonb(x) into f from pacientes_ficha x where x.clinica_id = c and x.paciente_id = p_paciente;
  novo_f := so_os_campos(p, completa_ficha(p, coalesce(f, '{}'), dafi));
  if novo_f <> '{}' then
    if f is null then
      insert into pacientes_ficha (clinica_id, paciente_id) values (c, p_paciente);
    end if;
    perform troca_ficha(p_paciente, coalesce(f, '{"ativo": true}') || novo_f);
  end if;
  return novo_a || novo_f;
end $$;
revoke execute on function completa_trazido(uuid, jsonb) from public;
grant execute on function completa_trazido(uuid, jsonb) to silvea_app;

-- Tira o que a importação trouxe, um lote por vez, como em 0035. Só sai o que ninguém tocou. Junto de cada linha sai o que
-- nasceu com ela: o código antigo, a alergia, a anotação do cadastro.
create or replace function tira_importados(p_importacao uuid, p_lote int) returns int
language plpgsql security definer set search_path = public, pg_temp as $$
declare c uuid := clinica_atual(); t text; ate int; l record; k int; feitas int := 0; motivo text; tem jsonb;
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
        delete from pacientes p where p.clinica_id = c and p.id = l.alvo_id and p.versao = 1 and p.junto_de is null
          and not exists (select 1 from pacientes_ficha f where f.clinica_id = c and f.paciente_id = p.id and f.versao > 1);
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
