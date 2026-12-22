-- Cadastro: ficha completa, segundo fator, planilha que entra, arquivos, resultados de exame e cadastro juntado.
-- Índice aqui é criado do jeito comum porque nenhum servidor está no ar ainda. Depois disso, `concurrently`.

-- Fichas -----------------------------------------------------------------------------------------------------------

-- À parte de `pacientes`: a busca e a agenda leem a linha curta milhares de vezes por dia, e isto quase nunca.
-- Sem linha é ficha que ninguém preencheu, versão 0.
create table pacientes_ficha (
  clinica_id uuid not null,
  paciente_id uuid not null,
  cep text check (cep ~ '^\d{8}$'),
  rua text check (length(rua) <= 160),
  numero text check (length(numero) <= 20),
  complemento text check (length(complemento) <= 80),
  bairro text check (length(bairro) <= 80),
  cidade text check (length(cidade) <= 80),
  uf text check (uf ~ '^[A-Z]{2}$'),
  -- Município na tabela do IBGE: a nota fiscal pede o número, não o nome.
  ibge text check (ibge ~ '^\d{7}$'),
  mae text check (length(mae) <= 160),
  sexo text check (sexo in ('feminino','masculino','intersexo')),
  -- Como a pessoa quer ser tratada, com as palavras dela.
  tratamento text check (length(tratamento) <= 60),
  responsavel_nome text check (length(responsavel_nome) <= 160),
  responsavel_cpf text check (responsavel_cpf ~ '^\d{11}$'),
  responsavel_parentesco text check (length(responsavel_parentesco) <= 40),
  responsavel_telefone text check (length(responsavel_telefone) <= 30),
  emergencia_nome text check (length(emergencia_nome) <= 160),
  emergencia_parentesco text check (length(emergencia_parentesco) <= 40),
  emergencia_telefone text check (length(emergencia_telefone) <= 30),
  carteirinha text check (length(carteirinha) <= 40),
  conheceu text check (length(conheceu) <= 80),
  -- Recado de balcão, como "prefere manhã". Não é prontuário, e a tela diz isso.
  observacao text check (length(observacao) <= 500),
  ativo boolean not null default true,
  falecido_em date,
  versao int not null default 1,
  primary key (clinica_id, paciente_id),
  foreign key (clinica_id, paciente_id) references pacientes on delete cascade
);
select proteger('pacientes_ficha', 'select, insert, update');

-- Quem atende agora nasce e muda pela tela, e duas pessoas podem mexer ao mesmo tempo.
alter table profissionais add column if not exists versao int not null default 1;

-- O que o papel precisa dizer de quem assina (Resolução CFM 2.381/2024). `profissionais.conselho` continua sendo o
-- texto pronto, "CRM 123456 SP", e quem grava aqui grava lá junto.
create table profissionais_ficha (
  clinica_id uuid not null,
  profissional_id uuid not null,
  conselho text check (conselho ~ '^[A-Z]{2,10}$'),
  numero text check (numero ~ '^[0-9A-Z./-]{1,20}$'),
  uf text check (uf ~ '^[A-Z]{2}$'),
  -- [{"nome": "Cardiologia", "rqe": "45678"}]
  especialidades jsonb not null default '[]' check (jsonb_typeof(especialidades) = 'array'),
  cpf text check (cpf ~ '^\d{11}$'),
  telefone text check (length(telefone) <= 30),
  endereco text check (length(endereco) <= 200),
  versao int not null default 1,
  primary key (clinica_id, profissional_id),
  foreign key (clinica_id, profissional_id) references profissionais on delete cascade
);
select proteger('profissionais_ficha', 'select, insert, update');

-- CNPJ, CNES e o endereço escrito moram em `clinicas`, que o papel já lê. Aqui, o que a nota e a fiscalização pedem.
-- A versão das duas é a de `clinicas`.
create table clinica_ficha (
  clinica_id uuid primary key references clinicas,
  razao_social text check (length(razao_social) <= 160),
  inscricao_municipal text check (length(inscricao_municipal) <= 30),
  telefone text check (length(telefone) <= 30),
  email text check (length(email) <= 160),
  cep text check (cep ~ '^\d{8}$'),
  rua text check (length(rua) <= 160),
  numero text check (length(numero) <= 20),
  complemento text check (length(complemento) <= 80),
  bairro text check (length(bairro) <= 80),
  cidade text check (length(cidade) <= 80),
  uf text check (uf ~ '^[A-Z]{2}$'),
  ibge text check (ibge ~ '^\d{7}$'),
  responsavel_nome text check (length(responsavel_nome) <= 160),
  -- "CRM 123456 SP"
  responsavel_registro text check (length(responsavel_registro) <= 40)
);
select proteger('clinica_ficha', 'select, insert, update');

-- Segundo fator ----------------------------------------------------------------------------------------------------

-- O segredo só sai daqui com a chave do servidor (nucleo::cofre). Sem `ligado_em`, a pessoa ainda não confirmou.
create table fatores (
  clinica_id uuid not null,
  usuario_id uuid not null,
  segredo bytea not null,
  ligado_em timestamptz,
  -- O passo do último código aceito: o mesmo código não vale duas vezes.
  ultimo_passo bigint not null default 0,
  erros smallint not null default 0,
  -- Quantas vezes já prendeu. Cada uma demora quatro vezes mais, até 5 horas e pouco.
  trancas smallint not null default 0,
  preso_ate timestamptz,
  primary key (clinica_id, usuario_id),
  foreign key (clinica_id, usuario_id) references usuarios on delete cascade
);
select proteger('fatores');
create table fator_reservas (
  clinica_id uuid not null,
  usuario_id uuid not null,
  resumo bytea not null check (octet_length(resumo) = 32),
  usada_em timestamptz,
  primary key (clinica_id, usuario_id, resumo),
  foreign key (clinica_id, usuario_id) references fatores on delete cascade
);
select proteger('fator_reservas');
-- Acertou a senha e falta o código. Vale 5 minutos e só enquanto a senha for a mesma.
create table fator_passes (
  clinica_id uuid not null,
  token_hash bytea not null check (octet_length(token_hash) = 32),
  usuario_id uuid not null,
  senha_resumo bytea not null,
  expira_em timestamptz not null,
  primary key (clinica_id, token_hash),
  foreign key (clinica_id, usuario_id) references usuarios on delete cascade
);
create index passes_vencidos on fator_passes (clinica_id, expira_em);
select proteger('fator_passes');
-- O mesmo navegador serve a mais de uma pessoa: na recepção o computador é de todos.
create table aparelhos_confiaveis (
  clinica_id uuid not null,
  usuario_id uuid not null,
  token_hash bytea not null check (octet_length(token_hash) = 32),
  id uuid not null,
  nome text not null,
  desde timestamptz not null default now(),
  visto_em timestamptz not null default now(),
  expira_em timestamptz not null,
  primary key (clinica_id, usuario_id, token_hash),
  foreign key (clinica_id, usuario_id) references usuarios on delete cascade
);
select proteger('aparelhos_confiaveis');
create table fator_exigido (
  clinica_id uuid primary key references clinicas,
  cargos text[] not null check (cargos <@ '{Recepcao,Profissional,Enfermagem,Financeiro,Gerencia}'),
  versao int not null default 1
);
select proteger('fator_exigido', 'select, insert, update');

-- Na plataforma ninguém escolhe: sem o segundo fator não entra, e nenhum aparelho é de confiança.
create table plataforma_fatores (
  usuario_id uuid primary key references plataforma_usuarios on delete cascade,
  segredo bytea not null,
  ligado_em timestamptz,
  ultimo_passo bigint not null default 0,
  erros smallint not null default 0,
  trancas smallint not null default 0,
  preso_ate timestamptz
);
create table plataforma_reservas (
  usuario_id uuid not null references plataforma_fatores on delete cascade,
  resumo bytea not null check (octet_length(resumo) = 32),
  usada_em timestamptz,
  primary key (usuario_id, resumo)
);
create table plataforma_passes (
  token_hash bytea primary key check (octet_length(token_hash) = 32),
  usuario_id uuid not null references plataforma_usuarios on delete cascade,
  senha_resumo bytea not null,
  expira_em timestamptz not null
);
grant select, insert, update, delete on plataforma_fatores, plataforma_reservas, plataforma_passes to silvea_plataforma;
-- Quem estava dentro entrou só com a senha.
delete from plataforma_sessoes;

-- Arquivos do paciente ---------------------------------------------------------------------------------------------

-- O arquivo fica no banco, em pedaços: a mesma cópia de segurança, a mesma separação por clínica e nenhum serviço a
-- mais. `onde` deixa mudar de lugar depois sem parar: o novo vai para fora, o velho continua abrindo daqui.
create table anexos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  paciente_id uuid not null,
  -- exame, laudo e foto são prontuário. documento é papel de balcão: carteirinha, comprovante, autorização.
  tipo text not null check (tipo in ('exame','laudo','foto','documento')),
  titulo text not null check (length(titulo) between 1 and 160),
  feito_em date,
  situacao text not null default 'subindo' check (situacao in ('subindo','pronto','excluido')),
  -- O que o conteúdo diz que é, nunca o que o nome do arquivo diz.
  formato text check (formato in ('pdf','jpg','png','webp')),
  tamanho int check (tamanho between 1 and 15728640),
  pedacos int,
  sha256 bytea check (octet_length(sha256) = 32),
  onde text not null default 'banco' check (onde in ('banco')),
  enviado_por uuid not null,
  enviado_em timestamptz not null default now(),
  excluido_em timestamptz,
  excluido_por uuid,
  excluido_motivo text check (length(excluido_motivo) between 5 and 200),
  versao int not null default 1,
  primary key (clinica_id, id),
  check (situacao = 'subindo' or num_nonnulls(formato, tamanho, pedacos, sha256) = 4),
  check ((situacao = 'excluido') = (num_nonnulls(excluido_em, excluido_por, excluido_motivo) = 3)),
  foreign key (clinica_id, paciente_id) references pacientes
);
create index anexos_do_paciente on anexos (clinica_id, paciente_id, enviado_em desc, id desc);
create index anexos_pela_metade on anexos (clinica_id, enviado_em) where situacao = 'subindo';
create function anexo_fixo() returns trigger language plpgsql as $$
declare muda text[] := '{tipo,titulo,feito_em,situacao,excluido_em,excluido_por,excluido_motivo,versao}';
begin
  if new.situacao <> 'subindo' and to_jsonb(new) - muda = to_jsonb(old) - muda then return new; end if;
  raise exception 'arquivo enviado não pode ser trocado' using errcode = 'restrict_violation';
end $$;
create trigger anexo_enviado before update on anexos for each row
  when (old.situacao <> 'subindo') execute function anexo_fixo();
select proteger('anexos', 'select, insert, update');

create table anexo_pedacos (
  clinica_id uuid not null,
  anexo_id uuid not null,
  n int not null check (n >= 0),
  bytes bytea not null check (octet_length(bytes) between 1 and 1048576),
  primary key (clinica_id, anexo_id, n),
  foreign key (clinica_id, anexo_id) references anexos on delete cascade
);
-- PDF e foto já vêm apertados: tentar de novo gasta processador à toa.
alter table anexo_pedacos alter column bytes set storage external;
create function pedaco_so_enquanto_sobe() returns trigger language plpgsql as $$
declare linha record;
begin
  linha := case when tg_op = 'DELETE' then old else new end;
  if tg_op <> 'UPDATE' and not exists (select 1 from anexos a where a.clinica_id = linha.clinica_id
        and a.id = linha.anexo_id and a.situacao <> 'subindo') then
    return linha;
  end if;
  raise exception 'arquivo enviado não pode ser trocado' using errcode = 'restrict_violation';
end $$;
create trigger pedaco_fixo before insert or update or delete on anexo_pedacos for each row
  execute function pedaco_so_enquanto_sobe();
select proteger('anexo_pedacos', 'select, insert');

-- Envio que caiu no meio, ou este mesmo que está recomeçando. É a única coisa que se apaga aqui, e nunca chegou a
-- aparecer para ninguém.
create function tira_envios_pela_metade(p_este uuid) returns void language sql security definer set search_path = public, pg_temp as $$
  delete from anexos where clinica_id = clinica_atual() and situacao = 'subindo' and id in (
    select id from anexos where clinica_id = clinica_atual() and situacao = 'subindo'
      and (id = p_este or enviado_em < now() - interval '1 hour') order by id = p_este desc, enviado_em limit 5 for update skip locked)
$$;
revoke execute on function tira_envios_pela_metade(uuid) from public;
grant execute on function tira_envios_pela_metade(uuid) to silvea_app;

-- Resultados de exame ----------------------------------------------------------------------------------------------

create table exames (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  paciente_id uuid not null,
  nome text not null check (length(nome) between 2 and 120),
  feito_em date not null,
  laboratorio text check (length(laboratorio) <= 120),
  anexo_id uuid,
  registrado_por uuid not null,
  registrado_em timestamptz not null default now(),
  retirado_em timestamptz,
  retirado_por uuid,
  retirado_motivo text check (length(retirado_motivo) between 5 and 200),
  versao int not null default 1,
  primary key (clinica_id, id),
  check (num_nonnulls(retirado_em, retirado_por, retirado_motivo) in (0, 3)),
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, anexo_id) references anexos
);
create index exames_do_paciente on exames (clinica_id, paciente_id, feito_em desc, id desc);
-- Errou, retira com motivo e registra outro. Retirar se desfaz.
create function exame_fixo() returns trigger language plpgsql as $$
declare muda text[] := '{retirado_em,retirado_por,retirado_motivo,versao}';
begin
  if to_jsonb(new) - muda = to_jsonb(old) - muda then return new; end if;
  raise exception 'resultado registrado não pode ser alterado' using errcode = 'restrict_violation';
end $$;
create trigger exame_registrado before update on exames for each row execute function exame_fixo();
select proteger('exames', 'select, insert, update');

-- A faixa é a que veio escrita no laudo. `fora` é comparação de número com número, não leitura de ninguém.
create table exame_itens (
  clinica_id uuid not null,
  exame_id uuid not null,
  ordem smallint not null,
  nome text not null check (length(nome) between 1 and 120),
  valor numeric check (abs(valor) < 1e12),
  texto text check (length(texto) between 1 and 500),
  unidade text check (length(unidade) between 1 and 30),
  faixa_min numeric,
  faixa_max numeric,
  faixa_texto text check (length(faixa_texto) between 1 and 200),
  fora text generated always as (case when valor < faixa_min then 'abaixo' when valor > faixa_max then 'acima'
                                      when valor is not null and num_nonnulls(faixa_min, faixa_max) > 0 then 'dentro' end) stored,
  primary key (clinica_id, exame_id, ordem),
  check (num_nonnulls(valor, texto) >= 1),
  check (faixa_min <= faixa_max),
  foreign key (clinica_id, exame_id) references exames
);
create trigger exame_item_fixo before update or delete on exame_itens for each row execute function nao_muda();
select proteger('exame_itens', 'select, insert');

-- Planilha que entra -----------------------------------------------------------------------------------------------

create table importacoes (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  tipo text not null check (tipo in ('pacientes','agenda','procedimentos')),
  arquivo text not null check (length(arquivo) between 1 and 160),
  situacao text not null default 'recebendo'
    check (situacao in ('recebendo','lida','conferindo','conferida','entrando','pronta','desfazendo','desfeita')),
  -- [{"nome": "CPF", "exemplos": ["..."], "campo": "cpf"}] na ordem do arquivo.
  colunas jsonb not null check (jsonb_typeof(colunas) = 'array'),
  total int not null,
  -- Linhas já feitas no passo de agora.
  andou int not null default 0,
  -- O servidor que está fazendo dá sinal a cada lote. Parou de dar, quem olhar continua de onde ficou.
  vivo_em timestamptz,
  desfeita_motivo text check (length(desfeita_motivo) between 5 and 200),
  criada_por uuid not null,
  criada_em timestamptz not null default now(),
  confirmada_em timestamptz,
  desfeita_por uuid,
  desfeita_em timestamptz,
  versao int not null default 1,
  primary key (clinica_id, id)
);
select proteger('importacoes');
create table importacao_linhas (
  clinica_id uuid not null,
  importacao_id uuid not null,
  n int not null,
  -- Como veio, e depois de entendida. As duas somem quando a linha entra: o dado já está na ficha.
  celulas jsonb,
  dados jsonb,
  situacao text not null default 'lida' check (situacao in ('lida','nova','repete','erro','entrou','voltou','ficou')),
  porque text,
  -- O que nasceu desta linha, ou com quem ela repete.
  alvo_id uuid,
  primary key (clinica_id, importacao_id, n),
  foreign key (clinica_id, importacao_id) references importacoes on delete cascade
) with (fillfactor = 70);
create index linhas_por_situacao on importacao_linhas (clinica_id, importacao_id, situacao, n);
select proteger('importacao_linhas');

-- Tira o que a planilha trouxe, um lote por vez. Só sai o que ninguém tocou: quem mudou de versão ou já tem alguma
-- coisa ligada fica, e a linha diz por quê. É a própria chave estrangeira que barra, então tabela que nascer depois
-- já está protegida.
create function tira_importados(p_importacao uuid, p_lote int) returns int
language plpgsql security definer set search_path = public, pg_temp as $$
declare c uuid := clinica_atual(); t text; l record; k int; feitas int := 0; motivo text;
begin
  select tipo into t from importacoes where clinica_id = c and id = p_importacao and situacao = 'desfazendo';
  if t is null then return 0; end if;
  for l in select n, alvo_id from importacao_linhas
           where clinica_id = c and importacao_id = p_importacao and situacao = 'entrou' order by n limit p_lote loop
    motivo := 'mudou depois';
    begin
      if t = 'pacientes' then
        delete from pacientes p where p.clinica_id = c and p.id = l.alvo_id and p.versao = 1 and p.junto_de is null
          and not exists (select 1 from pacientes_ficha f where f.clinica_id = c and f.paciente_id = p.id and f.versao > 1);
      elsif t = 'agenda' then
        delete from compromissos x where x.clinica_id = c and x.id = l.alvo_id and x.versao = 1 and x.situacao = 'marcado';
      else
        delete from procedimentos x where x.clinica_id = c and x.id = l.alvo_id and x.versao = 1;
      end if;
      get diagnostics k = row_count;
    exception when foreign_key_violation or restrict_violation then
      k := 0;
      motivo := 'já está em uso';
    end;
    update importacao_linhas set situacao = case when k = 1 then 'voltou' else 'ficou' end,
      porque = case when k = 0 then motivo end where clinica_id = c and importacao_id = p_importacao and n = l.n;
    feitas := feitas + 1;
  end loop;
  return feitas;
end $$;
revoke execute on function tira_importados(uuid, int) from public;
grant execute on function tira_importados(uuid, int) to silvea_app;

-- Cadastro juntado -------------------------------------------------------------------------------------------------

-- Quem ficou no lugar deste. O cadastro juntado não some: sai da busca e aponta para o outro.
alter table pacientes add column junto_de uuid, add check (junto_de <> id),
  add foreign key (clinica_id, junto_de) references pacientes;
create index pacientes_juntados on pacientes (clinica_id, junto_de) where junto_de is not null;
-- O CPF continua escrito no cadastro juntado, mas quem responde por ele é o que ficou.
drop index paciente_cpf;
create unique index paciente_cpf on pacientes (clinica_id, cpf) where cpf is not null and junto_de is null;

create or replace function indexa_paciente() returns trigger language plpgsql as $$
declare
  ordem text := sem_acento(new.nome);
begin
  if tg_op = 'UPDATE' then
    delete from paciente_palavras where clinica_id = new.clinica_id and paciente_id = new.id;
  end if;
  if new.junto_de is not null then return null; end if;
  insert into paciente_palavras (clinica_id, palavra, nome, paciente_id)
  select distinct new.clinica_id, p, ordem, new.id
  from unnest(regexp_split_to_array(ordem || ' ' || sem_acento(coalesce(new.nome_social, '')), '\W+')
              || palavras_do_telefone(new.telefone) || coalesce(new.cpf, '') || ''::text) p
  where p = '' or length(p) > 1;
  return null;
end $$;
drop trigger indexa_ao_mudar on pacientes;
create trigger indexa_ao_mudar after update on pacientes for each row
  when ((old.nome, old.nome_social, old.telefone, old.cpf, old.junto_de)
        is distinct from (new.nome, new.nome_social, new.telefone, new.cpf, new.junto_de))
  execute function indexa_paciente();

create table juncoes (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  de uuid not null,
  para uuid not null,
  motivo text not null check (length(motivo) between 5 and 200),
  -- {"compromissos": 3}: quantas linhas foram, por tabela.
  levou jsonb not null default '{}',
  -- Campos vazios que ficaram preenchidos com os do outro. Só os nomes: o valor continua no cadastro juntado.
  completou text[] not null default '{}',
  feita_por uuid not null,
  feita_em timestamptz not null default now(),
  desfeita_por uuid,
  desfeita_em timestamptz,
  desfeita_motivo text check (length(desfeita_motivo) between 5 and 200),
  versao int not null default 1,
  primary key (clinica_id, id),
  check (num_nonnulls(desfeita_por, desfeita_em, desfeita_motivo) in (0, 3)),
  foreign key (clinica_id, de) references pacientes,
  foreign key (clinica_id, para) references pacientes
);
create unique index juncao_viva on juncoes (clinica_id, de) where desfeita_em is null;
create index juncoes_de_quem_ficou on juncoes (clinica_id, para);
select proteger('juncoes', 'select');
-- Cada linha que trocou de dono. É isto que faz o desfazer devolver a certa, e não todas.
create table juncao_linhas (
  clinica_id uuid not null,
  juncao_id uuid not null,
  tabela text not null,
  chave text not null,
  primary key (clinica_id, juncao_id, tabela, chave),
  foreign key (clinica_id, juncao_id) references juncoes
);
create index juncoes_da_linha on juncao_linhas (clinica_id, tabela, chave);
select proteger('juncao_linhas', 'select');

-- Toda tabela que tem `paciente_id` está aqui, e um teste compara com o catálogo do banco. Tabela nova de paciente:
-- ponha nesta lista e chame `tabela_de_paciente('nome')`.
--   muda     troca de dono. `chave` é a coluna que identifica a linha.
--   uma_so   cada paciente tem uma: vai junto só quando o outro não tem.
--   segue    vai atrás de outra pela chave estrangeira.
--   propria  é do próprio cadastro e fica com ele.
create function tabelas_do_paciente() returns table (tabela text, chave text, regra text) language sql immutable as $$
  values ('alergias','id','muda'), ('anexos','id','muda'), ('arcada_versoes','versao','segue'), ('arcadas','paciente_id','uma_so'),
    ('atendimentos','id','muda'), ('autorizacoes','id','muda'), ('avisos_paciente','id','muda'), ('compromissos','id','muda'),
    ('consentimentos','id','muda'), ('documentos','id','muda'), ('espera','id','muda'), ('exames','id','muda'),
    ('infusoes','id','muda'), ('lancamentos','id','muda'), ('links','token_hash','muda'), ('mensagens','id','muda'),
    ('opinioes','id','muda'), ('orcamentos','id','muda'), ('paciente_palavras','palavra','propria'),
    ('pacientes_ficha','paciente_id','propria'), ('producao','id','muda'), ('recados','id','muda'), ('receitas','id','muda'),
    ('tarefas','id','muda')
$$;

-- O que foi assinado, encerrado ou confirmado tem gatilho que barra qualquer mudança. Juntar muda só de quem é, e só
-- por dentro de `junta_cadastros` e `separa_cadastros`. A porta tem duas trancas: o aviso da transação, que qualquer
-- um poderia escrever, e correr como dono das tabelas, o que o servidor não consegue fora dessas funções.
create function juntando() returns boolean language plpgsql stable as $$
begin
  if coalesce(current_setting('app.juntando', true), '') <> 'sim' then return false; end if;
  return current_user = (select pg_get_userbyid(relowner) from pg_class where oid = 'public.pacientes'::regclass);
end $$;

-- Quem marca, cobra ou escreve num cadastro que acabou de ser juntado, com a tela velha aberta, grava no que ficou.
-- A trava espera a junção que estiver no meio.
create function segue_cadastro() returns trigger language plpgsql as $$
declare outro uuid;
begin
  for i in 1..10 loop
    select junto_de into outro from pacientes where clinica_id = new.clinica_id and id = new.paciente_id for key share;
    exit when outro is null;
    new.paciente_id := outro;
  end loop;
  return new;
end $$;

create function tabela_de_paciente(p regclass) returns void language plpgsql as $$
declare g record; novo text;
begin
  -- Cada trava de linha ganha "e não é junção". O resto dela continua como a área dona escreveu.
  for g in select t.tgname, pg_get_triggerdef(t.oid) as def from pg_trigger t
           where t.tgrelid = p and not t.tgisinternal and t.tgtype & 19 = 19 loop
    continue when g.def like '%juntando()%';
    if g.def like '% FOR EACH ROW WHEN (%' then
      novo := replace(replace(g.def, ' FOR EACH ROW WHEN (', ' FOR EACH ROW WHEN (('), ' EXECUTE FUNCTION', ' and not juntando()) EXECUTE FUNCTION');
    else
      novo := replace(g.def, ' FOR EACH ROW EXECUTE', ' FOR EACH ROW WHEN (not juntando()) EXECUTE');
    end if;
    execute format('drop trigger %I on %s', g.tgname, p);
    execute novo;
  end loop;
  -- O nome começa com `a`: o banco corre os gatilhos em ordem de nome, e os outros já veem o dono certo.
  execute format('create trigger a_segue_cadastro before insert on %s for each row when (new.paciente_id is not null) execute function segue_cadastro()', p);
end $$;
revoke execute on function tabela_de_paciente(regclass) from public;
-- As versões da arcada vão atrás dela.
do $$ declare f text; begin
  select conname into f from pg_constraint where conrelid = 'arcada_versoes'::regclass and confrelid = 'arcadas'::regclass;
  execute format('alter table arcada_versoes drop constraint %I, add constraint %I foreign key (clinica_id, paciente_id) references arcadas on update cascade', f, f);
end $$;
select tabela_de_paciente(tabela::regclass) from tabelas_do_paciente() where regra <> 'propria';

-- Juntar e tirar importação procuram por paciente em todas elas.
create index espera_do_paciente on espera (clinica_id, paciente_id);
create index lancamentos_do_paciente on lancamentos (clinica_id, paciente_id) where paciente_id is not null;
create index producao_do_paciente on producao (clinica_id, paciente_id);
create index links_do_paciente on links (clinica_id, paciente_id);
create index recados_do_paciente on recados (clinica_id, paciente_id) where paciente_id is not null;
create index tarefas_do_paciente on tarefas (clinica_id, paciente_id) where paciente_id is not null;
create index opinioes_do_paciente on opinioes (clinica_id, paciente_id);
create index avisos_todos_do_paciente on avisos_paciente (clinica_id, paciente_id);
create index espera_do_compromisso on espera (clinica_id, compromisso_id) where compromisso_id is not null;
create index lancamentos_do_compromisso on lancamentos (clinica_id, compromisso_id) where compromisso_id is not null;
create index producao_do_compromisso on producao (clinica_id, compromisso_id) where compromisso_id is not null;
create index infusoes_do_compromisso on infusoes (clinica_id, compromisso_id) where compromisso_id is not null;
create index producao_do_procedimento on producao (clinica_id, procedimento_id);
create index itens_do_procedimento on orcamento_itens (clinica_id, procedimento_id);

-- Campos que vão em grupo: endereço pela metade de um e metade do outro não é endereço de ninguém.
create function completa_ficha(p_de jsonb, p_para jsonb, p_grupos text[]) returns text[] language sql immutable as $$
  select coalesce(array_agg(k), '{}') from unnest(p_grupos) g, unnest(string_to_array(g, ',')) k
  where not exists (select 1 from unnest(string_to_array(g, ',')) x where p_para->>x is not null)
    and exists (select 1 from unnest(string_to_array(g, ',')) x where p_de->>x is not null)
    and p_de->>k is not null
$$;
create function so_os_campos(p jsonb, p_campos text[]) returns jsonb language sql immutable as $$
  select coalesce(jsonb_object_agg(k, p->k), '{}') from unnest(p_campos) k where p ? k
$$;

create function junta_cadastros(p_id uuid, p_de uuid, p_para uuid, p_usuario uuid, p_motivo text) returns jsonb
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
  if exists (select 1 from alergias x join alergias y on y.clinica_id = c and y.paciente_id = b.id and y.retirada_em is null
               and sem_acento(y.substancia) = sem_acento(x.substancia) and y.gravidade <> x.gravidade
             where x.clinica_id = c and x.paciente_id = a.id and x.retirada_em is null) then
    raise exception 'alergia com gravidade diferente' using errcode = 'check_violation', constraint = 'alergia_diferente';
  end if;
  if exists (select 1 from atendimentos x join atendimentos y on y.clinica_id = c and y.paciente_id = b.id
               and y.profissional_id = x.profissional_id and y.compromisso_id is null and y.situacao = 'aberto'
             where x.clinica_id = c and x.paciente_id = a.id and x.compromisso_id is null and x.situacao = 'aberto') then
    raise exception 'atendimento aberto nos dois' using errcode = 'check_violation', constraint = 'atendimento_aberto';
  end if;

  insert into juncoes (clinica_id, id, de, para, motivo, feita_por) values (c, p_id, a.id, b.id, p_motivo, p_usuario);
  perform set_config('app.juntando', 'sim', true);
  for t in select * from tabelas_do_paciente() where regra in ('muda','uma_so') order by tabela loop
    so := case
      -- A mesma alergia nos dois: a do cadastro que fica já protege, e a outra continua onde está.
      when t.tabela = 'alergias' then ' and (x.retirada_em is not null or not exists (select 1 from alergias y where y.clinica_id = $1 '
        || 'and y.paciente_id = $3 and y.retirada_em is null and sem_acento(y.substancia) = sem_acento(x.substancia)))'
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

-- Troca só os campos que vieram.
create function troca_ficha(p_paciente uuid, p jsonb) returns void language sql as $$
  update pacientes_ficha f set (cep, rua, numero, complemento, bairro, cidade, uf, ibge, mae, sexo, tratamento,
      responsavel_nome, responsavel_cpf, responsavel_parentesco, responsavel_telefone,
      emergencia_nome, emergencia_parentesco, emergencia_telefone, carteirinha, conheceu, observacao, ativo, falecido_em) =
    (select r.cep, r.rua, r.numero, r.complemento, r.bairro, r.cidade, r.uf, r.ibge, r.mae, r.sexo, r.tratamento,
      r.responsavel_nome, r.responsavel_cpf, r.responsavel_parentesco, r.responsavel_telefone,
      r.emergencia_nome, r.emergencia_parentesco, r.emergencia_telefone, r.carteirinha, r.conheceu, r.observacao,
      coalesce(r.ativo, true), r.falecido_em
     from jsonb_populate_record(f, p) r), versao = f.versao + 1
  where f.clinica_id = clinica_atual() and f.paciente_id = p_paciente
$$;

-- Devolve cada linha a quem era o dono. O que entrou depois da junção fica com o cadastro que ficou.
create function separa_cadastros(p_id uuid, p_usuario uuid, p_motivo text) returns jsonb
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
revoke execute on function junta_cadastros(uuid, uuid, uuid, uuid, text), separa_cadastros(uuid, uuid, text) from public;
grant execute on function junta_cadastros(uuid, uuid, uuid, uuid, text), separa_cadastros(uuid, uuid, text) to silvea_app;

-- O resumo de evolução, receita, documento e infusão leva o id do paciente do dia em que a pessoa assinou. Para
-- conferir um resumo depois de juntar, use este id, e não o de agora.
create function paciente_assinado(p_tabela text, p_id uuid, p_paciente uuid, p_assinado_em timestamptz) returns uuid
language sql stable as $$
  select coalesce((select j.de from juncao_linhas l join juncoes j on j.clinica_id = l.clinica_id and j.id = l.juncao_id
                   where l.clinica_id = clinica_atual() and l.tabela = p_tabela and l.chave = p_id::text
                     and j.desfeita_em is null and j.feita_em > p_assinado_em order by j.feita_em limit 1), p_paciente)
$$;

-- Prováveis repetidos: mesmo telefone ou mesmo nascimento. O CPF já é único, e entra quando um dos dois não tem.
create index pacientes_por_nascimento on pacientes (clinica_id, nascimento) where nascimento is not null and junto_de is null;
create table juncao_recusas (
  clinica_id uuid not null,
  -- O menor id primeiro: o par é um só, venha de que lado vier.
  um uuid not null,
  outro uuid not null,
  usuario_id uuid not null,
  quando timestamptz not null default now(),
  primary key (clinica_id, um, outro),
  check (um < outro),
  foreign key (clinica_id, um) references pacientes on delete cascade,
  foreign key (clinica_id, outro) references pacientes on delete cascade
);
create index recusas_do_outro on juncao_recusas (clinica_id, outro);
select proteger('juncao_recusas');
