-- Ligações com fora: chaves, API aberta, avisos assinados, calendário, WhatsApp oficial. Contrato em
-- docs/API-LIGACOES.md. Duas regras valem em toda tabela daqui: segredo só cifrado ou em resumo, e o registro diz o
-- que aconteceu sem dizer o que passou.

-- ---------------------------------------------------------------------------------------------------------
-- 1. Central
-- ---------------------------------------------------------------------------------------------------------

create table ligacoes (
  clinica_id uuid not null references clinicas,
  ligacao text collate "C" not null check (ligacao ~ '^[a-z_]{3,40}$'),
  ligada boolean not null default false,
  campos jsonb not null default '{}' check (jsonb_typeof(campos) = 'object'),
  -- O cofre fecha, com a clínica e a ligação no assunto.
  segredos bytea,
  -- As quatro últimas letras de cada um, para a tela.
  finais jsonb not null default '{}' check (jsonb_typeof(finais) = 'object'),
  -- O resumo do endereço por onde o outro lado chama.
  chega_resumo bytea check (length(chega_resumo) = 32),
  mudou_em timestamptz not null default now(),
  mudou_por uuid,
  versao int not null default 1,
  primary key (clinica_id, ligacao),
  check (ligada or segredos is null),
  foreign key (clinica_id, mudou_por) references usuarios
);
select proteger('ligacoes', 'select, insert, update');

-- Parar em todas: uma linha aqui e nada mais sai nem entra por ela, sem tocar no que cada clínica configurou. A fila
-- espera e anda sozinha quando a linha sai. Não tem clínica: vale para todas.
create table ligacoes_paradas (
  ligacao text collate "C" primary key check (ligacao ~ '^[a-z_]{3,40}$'),
  motivo text not null check (length(motivo) between 3 and 300),
  desde timestamptz not null default now(),
  quem uuid references plataforma_usuarios
);
grant select on ligacoes_paradas to silvea_app;
grant select, insert, update, delete on ligacoes_paradas to silvea_plataforma;

-- Quanto deu certo e errado, por hora. É o que a tela chama de saúde e o que o painel soma.
create table ligacoes_contas (
  clinica_id uuid not null references clinicas,
  ligacao text collate "C" not null,
  hora timestamptz not null,
  certas int not null default 0,
  erradas int not null default 0,
  ultima_em timestamptz not null default now(),
  ultima_certa boolean not null,
  ultimo_erro text check (length(ultimo_erro) <= 200),
  primary key (clinica_id, ligacao, hora)
);
select proteger('ligacoes_contas', 'select, insert, update');
create index ligacoes_contas_da_hora on ligacoes_contas (hora);

create function conta_ligacao(p_ligacao text, p_certa boolean, p_erro text default null) returns void language sql as $$
  insert into ligacoes_contas as c (clinica_id, ligacao, hora, certas, erradas, ultima_certa, ultimo_erro)
  values (clinica_atual(), p_ligacao, date_trunc('hour', now()), p_certa::int, (not p_certa)::int, p_certa, left(p_erro, 200))
  on conflict (clinica_id, ligacao, hora) do update set certas = c.certas + excluded.certas, erradas = c.erradas + excluded.erradas,
    ultima_em = now(), ultima_certa = excluded.ultima_certa, ultimo_erro = coalesce(excluded.ultimo_erro, c.ultimo_erro)
$$;

-- O que passou, sem o que passou por dentro. Trinta dias. A entrega dos avisos tem linha própria, em ligacoes_entregas.
create table ligacoes_registro (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  quando timestamptz not null default now(),
  ligacao text collate "C" not null,
  sentido text not null check (sentido in ('saiu','entrou')),
  o_que text not null check (length(o_que) between 2 and 120),
  situacao text not null check (situacao in ('certa','errada','espera')),
  status smallint,
  ms int,
  tentativa smallint not null default 1,
  erro text check (length(erro) <= 200),
  proxima_em timestamptz,
  primary key (clinica_id, id)
);
select proteger('ligacoes_registro', 'select, insert, update');
create index ligacoes_registro_por_ligacao on ligacoes_registro (clinica_id, ligacao, id desc);
create index ligacoes_registro_velho on ligacoes_registro (quando);

-- ---------------------------------------------------------------------------------------------------------
-- 2. Chaves e API aberta
-- ---------------------------------------------------------------------------------------------------------

create table ligacoes_chaves (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  nome text not null check (length(nome) between 2 and 60),
  resumo bytea not null check (length(resumo) = 32),
  comeco text not null check (length(comeco) between 6 and 12),
  alcance text[] not null check (cardinality(alcance) between 1 and 20),
  criada_por uuid not null,
  criada_em timestamptz not null default now(),
  expira_em timestamptz not null,
  usada_em timestamptz,
  usos_dia date,
  usos_hoje int not null default 0,
  cortada_em timestamptz,
  cortada_por uuid,
  cortada_motivo text check (length(cortada_motivo) between 3 and 300),
  versao int not null default 1,
  primary key (clinica_id, id),
  check (num_nonnulls(cortada_em, cortada_por, cortada_motivo) in (0, 3)),
  foreign key (clinica_id, criada_por) references usuarios,
  foreign key (clinica_id, cortada_por) references usuarios
) with (fillfactor = 80);
create unique index chave_pelo_resumo on ligacoes_chaves (clinica_id, resumo);
select proteger('ligacoes_chaves', 'select, insert, update');
-- Chave cortada não volta e o que ela alcança não muda: quem precisa de outra coisa faz outra chave.
create function chave_fixa() returns trigger language plpgsql as $$
declare livres text[] := '{usada_em,usos_dia,usos_hoje,cortada_em,cortada_por,cortada_motivo,versao}';
begin
  if to_jsonb(new) - livres = to_jsonb(old) - livres then return new; end if;
  raise exception 'chave não muda' using errcode = 'restrict_violation';
end $$;
create trigger chave_fixa before update of nome, resumo, comeco, alcance, criada_por, criada_em, expira_em, cortada_em on ligacoes_chaves
  for each row when (old.cortada_em is not null or new.cortada_em is null) execute function chave_fixa();

-- A chave entra: acha pelo resumo na clínica do endereço, confere se vale, conta o pedido no teto do dia e na saúde, tudo
-- numa ida só. Sem linha, não vale. `restam` nulo é sem teto. Pedido recusado não gasta o dia.
create function chave_entra(p_clinica uuid, p_resumo bytea) returns table (id uuid, nome text, criada_por uuid, alcance text[],
  expira_em timestamptz, restam int, passou boolean, parada text, volta_em_s int)
language plpgsql security definer set search_path = public, pg_temp as $$
declare k ligacoes_chaves; teto int; n bigint; aqui timestamp; hoje date; p text; foi boolean;
begin
  select * into k from ligacoes_chaves x where x.clinica_id = p_clinica and x.resumo = p_resumo and x.cortada_em is null and x.expira_em > now();
  if not found then return; end if;
  aqui := now() at time zone fuso_da_clinica(p_clinica);
  hoje := aqui::date;
  select x.motivo into p from ligacoes_paradas x where x.ligacao = 'chaves';
  if p is null then
    teto := teto_do_limite(p_clinica, 'chamadas_dia');
    if teto is null or teto > 0 then
      insert into limites_usos as u (clinica_id, recurso, dia, quantos) values (p_clinica, 'chamadas_dia', hoje, 1)
        on conflict (clinica_id, recurso, dia) do update set quantos = u.quantos + 1 where teto is null or u.quantos < teto
        returning u.quantos into n;
    end if;
    foi := n is not null;
    if foi then
      update ligacoes_chaves x set usada_em = now(), usos_dia = hoje, usos_hoje = case when x.usos_dia = hoje then x.usos_hoje else 0 end + 1
        where x.clinica_id = p_clinica and x.id = k.id;
    end if;
    insert into ligacoes_contas as c (clinica_id, ligacao, hora, certas, erradas, ultima_certa, ultimo_erro)
      values (p_clinica, 'chaves', date_trunc('hour', now()), foi::int, (not foi)::int, foi, case when not foi then 'O teto do dia acabou.' end)
      on conflict (clinica_id, ligacao, hora) do update set certas = c.certas + excluded.certas, erradas = c.erradas + excluded.erradas,
        ultima_em = now(), ultima_certa = excluded.ultima_certa, ultimo_erro = coalesce(excluded.ultimo_erro, c.ultimo_erro);
  end if;
  return query select k.id, k.nome, k.criada_por, k.alcance, k.expira_em, case when teto is not null then greatest(teto - coalesce(n, teto), 0)::int end,
    p is null and n is null, p, ceil(extract(epoch from (hoje + 1)::timestamp - aqui))::int;
end $$;
revoke execute on function chave_entra(uuid, bytea) from public;
grant execute on function chave_entra(uuid, bytea) to silvea_app;
-- Contou como certa na entrada e deu errado depois.
create function chave_errou(p_erro text) returns void language sql as $$
  update ligacoes_contas set certas = greatest(certas - 1, 0), erradas = erradas + 1, ultima_certa = false, ultimo_erro = left(p_erro, 200)
   where clinica_id = clinica_atual() and ligacao = 'chaves'
     and hora = (select max(hora) from ligacoes_contas where clinica_id = clinica_atual() and ligacao = 'chaves')
$$;

-- O mesmo pedido de novo, com a mesma `Idempotency-Key`, ganha a mesma resposta. Vale por um dia.
create table ligacoes_pedidos (
  clinica_id uuid not null references clinicas,
  chave_id uuid not null,
  marca text collate "C" not null check (length(marca) between 1 and 200),
  -- O pedido, em resumo: a mesma marca com outro pedido é engano de quem chama.
  resumo bytea not null check (length(resumo) = 32),
  status smallint,
  resposta jsonb,
  quando timestamptz not null default now(),
  primary key (clinica_id, chave_id, marca),
  foreign key (clinica_id, chave_id) references ligacoes_chaves
);
select proteger('ligacoes_pedidos', 'select, insert, update');
create index ligacoes_pedidos_velhos on ligacoes_pedidos (quando);

-- Achar o paciente pelo telefone, escrito de qualquer jeito. Oito números: o nove na frente e o código do país vêm e vão.
create function fim_do_telefone(t text) returns text language sql immutable parallel safe
  return nullif(right(regexp_replace(t, '\D', '', 'g'), 8), '');
create index pacientes_por_telefone on pacientes (clinica_id, fim_do_telefone(telefone)) where telefone is not null and junto_de is null;

-- ---------------------------------------------------------------------------------------------------------
-- 3. Avisos
-- ---------------------------------------------------------------------------------------------------------

create function eventos_que_existem() returns text[] language sql immutable parallel safe
  return array['horario.marcado','horario.mudou','horario.confirmado','horario.desmarcado','paciente.chegou','atendimento.encerrado',
               'paciente.criado','pagamento.recebido','pagamento.devolvido','contato.criado','opiniao.recebida','documento.emitido'];

create table ligacoes_avisos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  nome text not null check (length(nome) between 2 and 60),
  -- O endereço também é segredo: o de muita ferramenta é a própria senha. A tela vê `dica`.
  endereco bytea not null,
  dica text not null check (length(dica) <= 160),
  eventos text[] not null check (cardinality(eventos) between 1 and 20 and eventos <@ eventos_que_existem()),
  leva_contato boolean not null default false,
  segredo bytea not null,
  -- Depois da troca, os dois assinam por um dia.
  segredo_antigo bytea,
  antigo_ate timestamptz,
  ativo boolean not null default true,
  -- Desde quando só dá errado. Um certo limpa.
  falhando_desde timestamptz,
  desligado_porque text check (length(desligado_porque) between 3 and 200),
  criado_por uuid not null,
  criado_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  check ((segredo_antigo is null) = (antigo_ate is null)),
  foreign key (clinica_id, criado_por) references usuarios
);
select proteger('ligacoes_avisos');
-- Em banco onde a 0073 já entrou, o limite dela ainda não achou esta tabela.
do $$ begin
  if to_regproc('barra_no_limite') is not null then
    create trigger limite_ao_criar after insert on ligacoes_avisos for each row execute function barra_no_limite('avisos');
  end if;
end $$;

-- A fila e a história de cada entrega. `dados` só tem ids, horas, valor e nota: nome e telefone são lidos na hora de
-- mandar, e só para quem marcou `leva_contato`. Texto de prontuário não passa por aqui em hora nenhuma.
create table ligacoes_entregas (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  aviso_id uuid not null,
  tipo text collate "C" not null check (tipo = any(eventos_que_existem()) or tipo = 'aviso.desfeito'),
  alvo_id uuid not null,
  dados jsonb not null,
  aconteceu_em timestamptz not null default now(),
  -- `retirada`: a pessoa desfez antes de sair.
  situacao text not null default 'espera' check (situacao in ('espera','mandando','certa','errada','retirada')),
  tentativa smallint not null default 0,
  proxima_em timestamptz,
  -- Quem pegou tem até aqui para contar o que houve. Caiu no meio, outro pega.
  mandando_ate timestamptz,
  -- A primeira vez que alguém pegou: dali em diante já pode ter chegado.
  saiu_em timestamptz,
  status smallint,
  ms int,
  erro text check (length(erro) <= 200),
  terminou_em timestamptz,
  primary key (clinica_id, id),
  foreign key (clinica_id, aviso_id) references ligacoes_avisos on delete cascade
);
select proteger('ligacoes_entregas', 'select, insert, update');
create index entregas_na_fila on ligacoes_entregas (coalesce(mandando_ate, proxima_em)) where situacao in ('espera','mandando');
create index entregas_do_aviso on ligacoes_entregas (clinica_id, aviso_id, id desc);
create index entregas_do_alvo on ligacoes_entregas (clinica_id, alvo_id, id desc);
create index entregas_velhas on ligacoes_entregas (aconteceu_em);

-- Põe na fila, na mesma transação da mudança: ou as duas valem, ou nenhuma. Quem não tem aviso paga uma olhada no
-- índice, e só.
--
-- Voltou atrás: `p_era` é o que a mudança desfeita tinha avisado. Se aquilo ainda não saiu, some da fila e ninguém
-- soube. Se já saiu, vai o contrário, com `desfeito`. Quem não pediu para ouvir o contrário recebe `aviso.desfeito`,
-- que aponta o aviso que deixou de valer: ninguém fica com notícia falsa por não ter marcado uma caixa.
create function avisa_fora(p_clinica uuid, p_id uuid, p_foi text[], p_era text[], p_dados jsonb, p_voltou boolean) returns void
language plpgsql as $$
declare
  a record; e record; t text; tirou boolean; saiu boolean; manda text[];
  espera constant interval := '10 seconds';
begin
  for a in select x.id, x.eventos from ligacoes_avisos x where x.clinica_id = p_clinica and x.ativo loop
    manda := array(select f from unnest(p_foi) f where f = any(a.eventos));
    if p_voltou then
      tirou := false; saiu := false;
      foreach t in array p_era loop
        select x.id, x.situacao, x.saiu_em into e from ligacoes_entregas x
          where x.clinica_id = p_clinica and x.alvo_id = p_id and x.aviso_id = a.id and x.tipo = t and x.situacao <> 'retirada'
          order by x.id desc limit 1 for update;
        if not found then continue; end if;
        if e.saiu_em is null and e.situacao = 'espera' then
          update ligacoes_entregas x set situacao = 'retirada', proxima_em = null, terminou_em = now()
            where x.clinica_id = p_clinica and x.id = e.id;
          tirou := true;
        else
          saiu := true;
          if cardinality(manda) = 0 then
            insert into ligacoes_entregas (clinica_id, id, aviso_id, tipo, alvo_id, dados, proxima_em)
            values (p_clinica, id_em_ordem(), a.id, 'aviso.desfeito', p_id, jsonb_build_object('aviso', e.id, 'tipo', t, 'id', p_id), now() + espera);
          end if;
        end if;
      end loop;
      if tirou and not saiu then continue; end if;
      p_dados := p_dados || '{"desfeito": true}';
    end if;
    insert into ligacoes_entregas (clinica_id, id, aviso_id, tipo, alvo_id, dados, proxima_em)
    select p_clinica, id_em_ordem(), a.id, f, p_id, p_dados, now() + espera from unnest(manda) f;
  end loop;
end $$;

-- O que dizer de um horário que era assim e ficou assim. Vale nos dois sentidos, e é por isso que desfazer sabe o que
-- já tinha sido dito.
create function fala_do_horario(era compromissos, ficou compromissos) returns text[] language sql immutable as $$
  select array_remove(case
    when ficou.id is null or (ficou.situacao = 'cancelado' and era.situacao is distinct from 'cancelado') then
      array[case when era.situacao <> 'cancelado' then 'horario.desmarcado' end]
    when ficou.situacao = 'cancelado' then '{}'
    when era.id is null or era.situacao = 'cancelado' then
      array['horario.marcado', case when ficou.situacao = 'chegou' then 'paciente.chegou' end]
    else array[
      case when (era.inicio, era.fim, era.profissional_id, era.tipo_id) is distinct from (ficou.inicio, ficou.fim, ficou.profissional_id, ficou.tipo_id)
             or (era.situacao <> ficou.situacao and (ficou.situacao = 'faltou' or era.situacao = 'faltou'
                 or (ficou.situacao = 'marcado' and era.situacao in ('confirmado','chegou'))
                 or (ficou.situacao = 'confirmado' and era.situacao = 'chegou'))) then 'horario.mudou' end,
      case when ficou.situacao = 'confirmado' and era.situacao = 'marcado' then 'horario.confirmado' end,
      case when ficou.situacao = 'chegou' and era.situacao in ('marcado','confirmado','faltou') then 'paciente.chegou' end]
    end, null)
$$;
create function avisa_horario() returns trigger language plpgsql as $$
declare era compromissos; ficou compromissos; c compromissos; foi text[]; antes text[] := '{}'; d jsonb;
begin
  if tg_op <> 'INSERT' then era := old; end if;
  if tg_op <> 'DELETE' then ficou := new; end if;
  c := case when tg_op = 'DELETE' then era else ficou end;
  -- A pergunta barata primeiro.
  if not exists (select 1 from ligacoes_avisos x where x.clinica_id = c.clinica_id and x.ativo) then return null; end if;
  foi := fala_do_horario(era, ficou);
  if desfazendo() then antes := fala_do_horario(ficou, era); end if;
  if cardinality(foi) = 0 and cardinality(antes) = 0 then return null; end if;
  d := jsonb_build_object('horario_id', c.id, 'paciente_id', c.paciente_id, 'profissional_id', c.profissional_id, 'tipo_id', c.tipo_id,
         'comeca_em', c.inicio, 'termina_em', c.fim, 'situacao', case when tg_op = 'DELETE' then 'cancelado' else c.situacao end);
  if tg_op = 'UPDATE' and 'horario.mudou' = any(foi) then
    d := d || jsonb_build_object('antes', jsonb_build_object('comeca_em', era.inicio, 'termina_em', era.fim, 'profissional_id', era.profissional_id,
           'tipo_id', era.tipo_id, 'situacao', era.situacao));
  end if;
  perform avisa_fora(c.clinica_id, c.id, foi, antes, d, desfazendo());
  return null;
end $$;
create trigger avisa_fora_ao_criar after insert or delete on compromissos for each row execute function avisa_horario();
create trigger avisa_fora_ao_mudar after update on compromissos for each row
  when (old.situacao is distinct from new.situacao or old.inicio is distinct from new.inicio or old.fim is distinct from new.fim
        or old.profissional_id is distinct from new.profissional_id or old.tipo_id is distinct from new.tipo_id)
  execute function avisa_horario();

create function avisa_paciente() returns trigger language plpgsql as $$
declare p pacientes := case when tg_op = 'DELETE' then old else new end;
begin
  perform avisa_fora(p.clinica_id, p.id, case when tg_op = 'INSERT' then '{paciente.criado}'::text[] else '{}' end,
    case when tg_op = 'DELETE' then '{paciente.criado}'::text[] else '{}' end, jsonb_build_object('paciente_id', p.id), tg_op = 'DELETE');
  return null;
end $$;
create trigger avisa_fora after insert or delete on pacientes for each row execute function avisa_paciente();

-- Encerrou. A marca de que foi escrito na pessoa errada tira o que foi dito: não há aviso contrário para isso.
create function avisa_atendimento() returns trigger language plpgsql as $$
declare vale boolean := new.situacao = 'encerrado' and new.enganado_em is null;
begin
  perform avisa_fora(new.clinica_id, new.id, case when vale then '{atendimento.encerrado}'::text[] else '{}' end,
    case when vale then '{}' else '{atendimento.encerrado}'::text[] end,
    jsonb_build_object('atendimento_id', new.id, 'horario_id', new.compromisso_id, 'paciente_id', new.paciente_id, 'profissional_id', new.profissional_id),
    not vale);
  return null;
end $$;
create trigger avisa_fora after update of situacao, enganado_em on atendimentos for each row
  when ((old.situacao = 'encerrado' and old.enganado_em is null) <> (new.situacao = 'encerrado' and new.enganado_em is null))
  execute function avisa_atendimento();

-- Dinheiro. Entrada confirmada é recebido; deixou de ser, ou saiu uma devolução dela, é devolvido. Trocar a forma ou
-- dividir em partes não muda o que foi recebido.
create function fala_do_dinheiro(era lancamentos, ficou lancamentos) returns text[] language sql immutable as $$
  select array_remove(array[
    case when coalesce(ficou.situacao = 'confirmado', false) and not coalesce(era.situacao = 'confirmado', false) then
      case when ficou.tipo = 'entrada' then 'pagamento.recebido' when ficou.estorno_de is not null then 'pagamento.devolvido' end end,
    case when coalesce(era.situacao = 'confirmado', false) and not coalesce(ficou.situacao = 'confirmado', false) then
      case when era.tipo = 'entrada' then 'pagamento.devolvido' when era.estorno_de is not null then 'pagamento.recebido' end end], null)
$$;
create function avisa_dinheiro() returns trigger language plpgsql as $$
declare era lancamentos; antes text[] := '{}';
begin
  if tg_op = 'UPDATE' then era := old; end if;
  if coalesce(current_setting('app.corrige', true), '') = 'sim' then return null; end if;
  if desfazendo() then antes := fala_do_dinheiro(new, era); end if;
  perform avisa_fora(new.clinica_id, new.id, fala_do_dinheiro(era, new), antes,
    jsonb_build_object('lancamento_id', new.id, 'paciente_id', new.paciente_id, 'horario_id', new.compromisso_id, 'valor', new.valor,
      'forma', new.forma, 'dia', new.dia, 'devolve', new.estorno_de), desfazendo());
  return null;
end $$;
create trigger avisa_fora_ao_criar after insert on lancamentos for each row
  when (new.situacao = 'confirmado' and (new.tipo = 'entrada' or new.estorno_de is not null)) execute function avisa_dinheiro();
create trigger avisa_fora_ao_mudar after update of situacao on lancamentos for each row
  when (old.situacao <> new.situacao and 'confirmado' in (old.situacao, new.situacao) and (new.tipo = 'entrada' or new.estorno_de is not null))
  execute function avisa_dinheiro();

create function avisa_contato() returns trigger language plpgsql as $$
declare nasceu boolean := tg_op = 'INSERT' or (old.apagado_em is not null and new.apagado_em is null);
begin
  perform avisa_fora(new.clinica_id, new.id, case when nasceu then '{contato.criado}'::text[] else '{}' end,
    case when nasceu then '{}' else '{contato.criado}'::text[] end, jsonb_build_object('contato_id', new.id, 'origem_id', new.origem_id), not nasceu);
  return null;
end $$;
create trigger avisa_fora_ao_criar after insert on contatos for each row when (new.apagado_em is null) execute function avisa_contato();
create trigger avisa_fora_ao_mudar after update of apagado_em on contatos for each row
  when ((old.apagado_em is null) <> (new.apagado_em is null)) execute function avisa_contato();

create function avisa_opiniao() returns trigger language plpgsql as $$
begin
  perform avisa_fora(new.clinica_id, new.id, '{opiniao.recebida}', '{}',
    jsonb_build_object('opiniao_id', new.id, 'horario_id', new.compromisso_id, 'profissional_id', new.profissional_id, 'nota', new.nota), false);
  return null;
end $$;
create trigger avisa_fora after insert on opinioes for each row execute function avisa_opiniao();

-- O tipo do documento fica de fora: atestado e pedido de exame dizem da saúde de quem recebeu.
create function avisa_documento() returns trigger language plpgsql as $$
declare vale boolean := new.situacao not in ('rascunho','cancelado');
begin
  perform avisa_fora(new.clinica_id, new.id, case when vale then '{documento.emitido}'::text[] else '{}' end,
    case when vale then '{}' else '{documento.emitido}'::text[] end, jsonb_build_object('documento_id', new.id, 'paciente_id', new.paciente_id), not vale);
  return null;
end $$;
create trigger avisa_fora_ao_criar after insert on documentos for each row when (new.situacao not in ('rascunho','cancelado')) execute function avisa_documento();
create trigger avisa_fora_ao_mudar after update of situacao on documentos for each row
  when ((old.situacao in ('rascunho','cancelado')) <> (new.situacao in ('rascunho','cancelado'))) execute function avisa_documento();

-- Pega as que estão na hora, de todas as clínicas, uma vez cada: quem chega junto pula as que já têm dono. O prazo de
-- quem pegou é maior que a espera pela resposta. Um endereço lento leva quatro por vez, para não segurar os outros.
create function entregas_para_mandar(p_cabem int) returns table (clinica uuid, entrega uuid) language sql
security definer set search_path = public, pg_temp as $$
  with fila as (
    select e.clinica_id, e.id, e.aviso_id, row_number() over (partition by e.clinica_id, e.aviso_id order by coalesce(e.mandando_ate, e.proxima_em)) as n
    from (select * from ligacoes_entregas x where x.situacao in ('espera','mandando') and coalesce(x.mandando_ate, x.proxima_em) <= now()
          order by coalesce(x.mandando_ate, x.proxima_em) limit 1000) e
    where not exists (select 1 from ligacoes_paradas p where p.ligacao = 'avisos')),
  vez as (
    select e.clinica_id, e.id from ligacoes_entregas e join fila f on f.clinica_id = e.clinica_id and f.id = e.id
    where f.n <= 4 and e.situacao in ('espera','mandando') and coalesce(e.mandando_ate, e.proxima_em) <= now()
    order by coalesce(e.mandando_ate, e.proxima_em) limit p_cabem for update of e skip locked)
  update ligacoes_entregas e set situacao = 'mandando', mandando_ate = now() + interval '45 seconds', tentativa = least(e.tentativa + 1, 99),
      saiu_em = coalesce(e.saiu_em, now())
    from vez v where e.clinica_id = v.clinica_id and e.id = v.id returning e.clinica_id, e.id
$$;
revoke execute on function entregas_para_mandar(int) from public;
grant execute on function entregas_para_mandar(int) to silvea_app;

-- ---------------------------------------------------------------------------------------------------------
-- 4. Calendário
-- ---------------------------------------------------------------------------------------------------------

create table ligacoes_calendarios (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  -- Nulo é a agenda de todos.
  profissional_id uuid,
  mostra text not null check (mostra in ('ocupado','iniciais')),
  resumo bytea not null check (length(resumo) = 32),
  criado_por uuid not null,
  criado_em timestamptz not null default now(),
  lido_em timestamptz,
  versao int not null default 1,
  primary key (clinica_id, id),
  foreign key (clinica_id, profissional_id) references profissionais,
  foreign key (clinica_id, criado_por) references usuarios
);
create unique index calendario_pelo_resumo on ligacoes_calendarios (clinica_id, resumo);
select proteger('ligacoes_calendarios');

-- ---------------------------------------------------------------------------------------------------------
-- 5. O que chega, e o WhatsApp oficial
-- ---------------------------------------------------------------------------------------------------------

-- Uma vez por evento. O que veio fica fechado pelo cofre até ser tratado, e então sai.
create table ligacoes_chegou (
  clinica_id uuid not null references clinicas,
  ligacao text collate "C" not null,
  evento text collate "C" not null check (length(evento) between 1 and 300),
  quando timestamptz not null default now(),
  veio bytea,
  tratado_em timestamptz,
  tentativas smallint not null default 0,
  primary key (clinica_id, ligacao, evento),
  check ((veio is null) = (tratado_em is not null))
);
select proteger('ligacoes_chegou', 'select, insert, update');
create index chegou_e_espera on ligacoes_chegou (quando) where tratado_em is null;
create index chegou_velho on ligacoes_chegou (quando);

-- O caminho de cada mensagem que saiu pelo WhatsApp.
create table mensagens_fora (
  clinica_id uuid not null references clinicas,
  mensagem_id uuid not null,
  situacao text not null default 'mandando' check (situacao in ('mandando','espera','saiu','entregue','lida','falhou')),
  -- O número que o outro lado deu, para casar com as notícias dela.
  fora_id text collate "C" check (length(fora_id) between 1 and 300),
  tentativa smallint not null default 1,
  proxima_em timestamptz,
  mandando_ate timestamptz,
  erro text check (length(erro) <= 200),
  mudou_em timestamptz not null default now(),
  primary key (clinica_id, mensagem_id),
  foreign key (clinica_id, mensagem_id) references mensagens on delete cascade
);
create unique index mensagem_pelo_numero_de_fora on mensagens_fora (clinica_id, fora_id) where fora_id is not null;
select proteger('mensagens_fora', 'select, insert, update');

-- O que a pessoa respondeu. De quem é sai do telefone, na hora de mostrar: assim juntar duas fichas não deixa
-- resposta para trás.
create table mensagens_recebidas (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  fora_id text collate "C" not null check (length(fora_id) between 1 and 300),
  telefone text not null check (telefone ~ '^\d{8,15}$'),
  texto text check (length(texto) between 1 and 4000),
  quando timestamptz not null default now(),
  responde_a uuid,
  -- "Confirmo" ou "Não vou" vira sugestão. Quem muda a agenda é gente.
  sugere text check (sugere in ('confirmar','desmarcar')),
  compromisso_id uuid,
  sugestao text check (sugestao in ('aberta','aceita','recusada')),
  decidida_em timestamptz,
  decidida_por uuid,
  lida_em timestamptz,
  lida_por uuid,
  versao int not null default 1,
  primary key (clinica_id, id),
  constraint recebida_repetida unique (clinica_id, fora_id),
  check (num_nonnulls(sugere, compromisso_id, sugestao) in (0, 3)),
  check ((lida_em is null) = (lida_por is null)),
  check ((decidida_em is null) = (decidida_por is null)),
  foreign key (clinica_id, responde_a) references mensagens on delete set null (responde_a),
  foreign key (clinica_id, compromisso_id) references compromissos on delete cascade,
  foreign key (clinica_id, lida_por) references usuarios,
  foreign key (clinica_id, decidida_por) references usuarios
);
select proteger('mensagens_recebidas', 'select, insert, update');
create index recebidas_por_telefone on mensagens_recebidas (clinica_id, fim_do_telefone(telefone), quando desc);
create index recebidas_do_horario on mensagens_recebidas (clinica_id, compromisso_id) where compromisso_id is not null;
select captura('mensagens_recebidas', p_fora => '{texto,lida_em,lida_por}', p_muda => '{sugestao}', p_evento => 'resposta', p_quando => 'update');

-- As aprovadas que estão na hora, das clínicas com a ligação de pé. Só endereços.
create function mensagens_para_mandar(p_cabem int) returns table (clinica uuid, mensagem uuid) language sql stable
security definer set search_path = public, pg_temp as $$
  select m.clinica_id, m.id from mensagens m
    join ligacoes l on l.clinica_id = m.clinica_id and l.ligacao = 'whatsapp_oficial' and l.ligada
    left join mensagens_fora f on f.clinica_id = m.clinica_id and f.mensagem_id = m.id
  where m.situacao = 'aprovada' and m.canal = 'whatsapp' and m.sair_em <= now()
    and (f.mensagem_id is null or f.situacao = 'falhou' or coalesce(f.mandando_ate, f.proxima_em) <= now())
    and not exists (select 1 from ligacoes_paradas p where p.ligacao = 'whatsapp_oficial')
  order by m.sair_em limit p_cabem
$$;
create function chegou_para_tratar(p_cabem int) returns table (clinica uuid, ligacao text, evento text) language sql stable
security definer set search_path = public, pg_temp as $$
  select c.clinica_id, c.ligacao, c.evento from ligacoes_chegou c
  where c.tratado_em is null and c.quando + c.tentativas * interval '1 minute' <= now() order by c.quando limit p_cabem
$$;
revoke execute on function mensagens_para_mandar(int), chegou_para_tratar(int) from public;
grant execute on function mensagens_para_mandar(int), chegou_para_tratar(int) to silvea_app;

-- ---------------------------------------------------------------------------------------------------------
-- 6. Limpeza, e o que o painel da Silvea vê
-- ---------------------------------------------------------------------------------------------------------

-- Trinta dias de registro, um dia de pedido repetido. Em pedaços, para não segurar ninguém.
create function limpa_ligacoes() returns int language plpgsql security definer set search_path = public, pg_temp as $$
declare n int; soma int := 0;
begin
  delete from ligacoes_registro where ctid = any(array(select ctid from ligacoes_registro where quando < now() - interval '30 days' limit 5000));
  get diagnostics n = row_count; soma := soma + n;
  delete from ligacoes_entregas where ctid = any(array(select ctid from ligacoes_entregas where aconteceu_em < now() - interval '30 days' limit 5000));
  get diagnostics n = row_count; soma := soma + n;
  delete from ligacoes_pedidos where ctid = any(array(select ctid from ligacoes_pedidos where quando < now() - interval '1 day' limit 5000));
  get diagnostics n = row_count; soma := soma + n;
  delete from ligacoes_chegou where ctid = any(array(select ctid from ligacoes_chegou where quando < now() - interval '30 days' limit 5000));
  get diagnostics n = row_count; soma := soma + n;
  delete from ligacoes_contas where ctid = any(array(select ctid from ligacoes_contas where hora < now() - interval '30 days' limit 5000));
  get diagnostics n = row_count; soma := soma + n;
  return soma;
end $$;
revoke execute on function limpa_ligacoes() from public;
grant execute on function limpa_ligacoes() to silvea_app;

-- O painel vê contas e situação, coluna por coluna. Fica de fora nome de chave, endereço, segredo, campo, `dados` e
-- tudo o que chegou.
grant select (clinica_id, ligacao, ligada, mudou_em) on ligacoes to silvea_plataforma;
grant select on ligacoes_contas to silvea_plataforma;
grant select (clinica_id, id, quando, ligacao, sentido, o_que, situacao, status, ms, tentativa, erro, proxima_em) on ligacoes_registro to silvea_plataforma;
grant select (clinica_id, id, comeco, alcance, criada_em, expira_em, usada_em, usos_dia, usos_hoje, cortada_em) on ligacoes_chaves to silvea_plataforma;
grant select (clinica_id, id, ativo, falhando_desde, desligado_porque, criado_em) on ligacoes_avisos to silvea_plataforma;
grant select (clinica_id, id, aviso_id, tipo, aconteceu_em, situacao, tentativa, proxima_em, mandando_ate, status, ms, erro, terminou_em) on ligacoes_entregas to silvea_plataforma;
grant select (clinica_id, id, criado_em, lido_em) on ligacoes_calendarios to silvea_plataforma;
do $$ declare t text; begin
  foreach t in array '{ligacoes,ligacoes_contas,ligacoes_registro,ligacoes_chaves,ligacoes_avisos,ligacoes_entregas,ligacoes_calendarios}'::text[] loop
    execute format('create policy da_plataforma on %I for select to silvea_plataforma using (true)', t);
  end loop;
end $$;

-- Uma linha por clínica e ligação em uso, com as últimas 24 horas.
create view ligacoes_em_uso with (security_invoker = true) as
  with usa as (
    select clinica_id, ligacao from ligacoes where ligada
    union select clinica_id, 'chaves' from ligacoes_chaves where cortada_em is null and expira_em > now()
    union select clinica_id, 'avisos' from ligacoes_avisos where ativo or desligado_porque is not null
    union select clinica_id, 'calendario' from ligacoes_calendarios),
  contas as (
    select clinica_id, ligacao, sum(certas) as certas, sum(erradas) as erradas, max(ultima_em) as ultima_em,
           (array_agg(ultima_certa order by hora desc))[1] as ultima_certa,
           (array_agg(ultimo_erro order by hora desc) filter (where ultimo_erro is not null))[1] as ultimo_erro
    from ligacoes_contas where hora > now() - interval '24 hours' group by 1, 2),
  fila as (
    select clinica_id, count(*) as esperando, min(aconteceu_em) as mais_velha
    from ligacoes_entregas where situacao in ('espera','mandando') group by 1),
  parou as (select distinct clinica_id from ligacoes_avisos where not ativo and desligado_porque is not null)
  select u.clinica_id, u.ligacao, coalesce(c.certas, 0)::bigint as certas, coalesce(c.erradas, 0)::bigint as erradas, c.ultima_em, c.ultimo_erro,
         case when u.ligacao = 'avisos' then coalesce(f.esperando, 0) else 0 end as esperando,
         case when u.ligacao = 'avisos' then f.mais_velha end as mais_velha,
         coalesce(not c.ultima_certa, false) or (u.ligacao = 'avisos' and p.clinica_id is not null) as com_problema
  from usa u left join contas c using (clinica_id, ligacao) left join fila f using (clinica_id) left join parou p using (clinica_id);
grant select on ligacoes_em_uso to silvea_plataforma, silvea_app;
