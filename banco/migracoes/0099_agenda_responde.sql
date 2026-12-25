-- A agenda responde na hora de marcar: quem pediu a confirmação, a vaga que não se perde, o teto de encaixes e a
-- hora em que se desmarcou.

-- ---------------------------------------------------------------------------------------------------------
-- 1. A hora em que desmarcou. Em cima da hora é menos de um dia antes: é o que não dá mais tempo de preencher.
-- ---------------------------------------------------------------------------------------------------------
alter table compromissos add column cancelado_em timestamptz;
update compromissos c set cancelado_em = coalesce(
    (select max(a.quando) from auditoria a where a.clinica_id = c.clinica_id and a.alvo_id = c.id and a.alvo = 'compromisso' and a.acao = 'cancelou'),
    c.criado_em)
  where c.situacao = 'cancelado';
create function anota_cancelado() returns trigger language plpgsql as $$
begin
  new.cancelado_em := case when new.situacao = 'cancelado' then now() end;
  return new;
end $$;
-- No desfazer, a hora de antes volta com a linha.
create trigger cancelado_quando before update of situacao on compromissos for each row
  when ((new.situacao = 'cancelado') is distinct from (old.situacao = 'cancelado') and not desfazendo() and not juntando())
  execute function anota_cancelado();

-- ---------------------------------------------------------------------------------------------------------
-- 2. Quantos encaixes por dia cada um aceita. Vazio é sem teto. Quem barra é o banco.
-- ---------------------------------------------------------------------------------------------------------
alter table profissionais add column encaixes_dia smallint check (encaixes_dia between 0 and 50);
create function confere_encaixes() returns trigger language plpgsql as $$
declare teto smallint; f text; d timestamp;
begin
  if desfazendo() or coalesce(current_setting('app.acima_do_teto', true), '') = 'sim' then return new; end if;
  select p.encaixes_dia into teto from profissionais p where p.clinica_id = new.clinica_id and p.id = new.profissional_id;
  if teto is null then return new; end if;
  -- Duas recepções no mesmo segundo: uma espera a outra, e a conta não passa do teto.
  perform fila_da_agenda(new.clinica_id);
  select c.fuso into f from clinicas c where c.id = new.clinica_id;
  d := date_trunc('day', new.inicio at time zone f);
  if (select count(*) from compromissos c
      where c.clinica_id = new.clinica_id and c.profissional_id = new.profissional_id and c.encaixe and c.id <> new.id
        and c.situacao not in ('cancelado','faltou')
        and c.inicio >= d at time zone f and c.inicio < (d + interval '1 day') at time zone f) >= teto then
    raise exception 'teto de encaixes' using errcode = 'exclusion_violation', constraint = 'teto_de_encaixe';
  end if;
  return new;
end $$;
create trigger teto_ao_marcar before insert on compromissos for each row
  when (new.encaixe and new.situacao not in ('cancelado','faltou')) execute function confere_encaixes();
create trigger teto_ao_mudar before update on compromissos for each row
  when (new.encaixe and new.situacao not in ('cancelado','faltou') and not juntando()
        and (not old.encaixe or old.situacao in ('cancelado','faltou')
             or (old.inicio, old.profissional_id) is distinct from (new.inicio, new.profissional_id)))
  execute function confere_encaixes();

-- ---------------------------------------------------------------------------------------------------------
-- 3. Confirmação com memória. Uma linha por pedido feito por gente. O pedido que sai pela fila de mensagens já mora
--    em `mensagens` (assunto 'confirmacao', assunto_id o horário): a leitura junta os dois.
-- ---------------------------------------------------------------------------------------------------------
create table pedidos_confirmacao (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  compromisso_id uuid not null,
  paciente_id uuid not null,
  -- A hora que se pediu para confirmar. Mudou o horário, o pedido antigo não vale mais.
  inicio timestamptz not null,
  por text not null check (por in ('mensagem','ligacao','pessoalmente')),
  resposta text check (resposta in ('nao_atendeu','vai_ver')),
  usuario_id uuid,
  quando timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  foreign key (clinica_id, compromisso_id) references compromissos on delete cascade,
  foreign key (clinica_id, paciente_id) references pacientes
);
create index pedidos_do_horario on pedidos_confirmacao (clinica_id, compromisso_id, quando desc);
create index pedidos_do_paciente on pedidos_confirmacao (clinica_id, paciente_id);
select proteger('pedidos_confirmacao');
select entra_no_paciente('pedidos_confirmacao'::regclass);
select captura('pedidos_confirmacao', p_evento => 'confirmacao:compromisso_id');

-- ---------------------------------------------------------------------------------------------------------
-- 4. A espera sabe quando a pessoa pode.
-- ---------------------------------------------------------------------------------------------------------
alter table espera
  add column dias smallint[] check (dias <@ '{0,1,2,3,4,5,6}'::smallint[] and cardinality(dias) between 1 and 7),
  add column periodos text[] check (periodos <@ '{manha,tarde,noite}'::text[] and cardinality(periodos) between 1 and 3),
  -- Com quantos minutos de aviso ela consegue chegar.
  add column aviso_min int check (aviso_min between 0 and 20160);

-- ---------------------------------------------------------------------------------------------------------
-- 5. A vaga que não se perde. Nasce sozinha quando alguém sai de um horário dos próximos dias, por qualquer caminho:
--    a recepção, o celular do paciente, a série. Fica até alguém preencher, fechar, ou a hora passar. Se está
--    preenchida quem diz é a própria agenda: a vaga com alguém no lugar não aparece.
-- ---------------------------------------------------------------------------------------------------------
create table vagas_abertas (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  profissional_id uuid not null,
  sala_id uuid,
  inicio timestamptz not null,
  fim timestamptz not null,
  -- De quem era o horário.
  compromisso_id uuid not null,
  -- Quem está cuidando dela. Vazio é de quem pegar.
  dono uuid,
  situacao text not null default 'aberta' check (situacao in ('aberta','fechada')),
  motivo text check (length(motivo) <= 200),
  criada_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  constraint uma_vaga_por_horario unique (clinica_id, profissional_id, inicio),
  check (fim > inicio),
  foreign key (clinica_id, profissional_id) references profissionais,
  foreign key (clinica_id, sala_id) references salas,
  foreign key (clinica_id, compromisso_id) references compromissos on delete cascade
);
create index vagas_por_hora on vagas_abertas (clinica_id, inicio) where situacao = 'aberta';
select proteger('vagas_abertas', 'select, insert, update');
-- Ela nasce, ou abre de novo, dentro do cancelamento, que já é um passo. O que se desfaz aqui é pegar, soltar e
-- fechar: o que o próprio banco escreve pelo gatilho abaixo não entra no diário.
select captura('vagas_abertas', p_quando => 'update', p_evento => 'vaga');
do $$
declare d text;
begin
  select replace(pg_get_triggerdef(oid), ' EXECUTE FUNCTION ', ' WHEN (pg_trigger_depth() = 0) EXECUTE FUNCTION ') into d
    from pg_trigger where tgrelid = 'vagas_abertas'::regclass and tgname = 'z_anota_passo';
  drop trigger z_anota_passo on vagas_abertas;
  execute d;
end $$;

create table vaga_chamados (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  vaga_id uuid not null,
  paciente_id uuid not null,
  espera_id uuid,
  usuario_id uuid not null,
  chamado_em timestamptz not null default now(),
  -- Até quando a vaga fica com esta pessoa antes de chamar outra.
  responder_ate timestamptz not null,
  por text not null check (por in ('mensagem','ligacao')),
  resposta text check (resposta in ('quer','recusou')),
  versao int not null default 1,
  primary key (clinica_id, id),
  check (responder_ate > chamado_em),
  foreign key (clinica_id, vaga_id) references vagas_abertas on delete cascade,
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, espera_id) references espera
);
-- Duas recepções não chamam a mesma pessoa para a mesma vaga.
create unique index um_chamado_por_pessoa on vaga_chamados (clinica_id, vaga_id, paciente_id) where resposta is null;
create index chamados_da_vaga on vaga_chamados (clinica_id, vaga_id, chamado_em);
create index chamados_do_paciente on vaga_chamados (clinica_id, paciente_id);
select proteger('vaga_chamados');
select entra_no_paciente('vaga_chamados'::regclass);
-- As duas fichas chamadas para a mesma vaga, sem resposta: juntar daria dois chamados iguais. Alguém responde antes.
do $$ begin
  execute regexp_replace(pg_get_functiondef('impede_juntar(uuid, uuid)'::regprocedure), 'select case', $r$select case
    when exists (select 1 from vaga_chamados a join vaga_chamados b on b.clinica_id = a.clinica_id and b.vaga_id = a.vaga_id and b.paciente_id = p_para and b.resposta is null
                 where a.clinica_id = clinica_atual() and a.paciente_id = p_de and a.resposta is null) then 'mesma_vaga'$r$);
  -- O Histórico diz de quem é o pedido e a vaga.
  execute regexp_replace(pg_get_functiondef('alvo_do_historico(text, uuid)'::regprocedure), 'case p_alvo', $r$case p_alvo
    when 'confirmacao' then (select paciente_id from pedidos_confirmacao where clinica_id = clinica_atual() and id = p_id)
    when 'vaga' then (select c.paciente_id from vagas_abertas v join compromissos c on c.clinica_id = v.clinica_id and c.id = v.compromisso_id
                      where v.clinica_id = clinica_atual() and v.id = p_id)$r$, 1, 2);
end $$;
select captura('vaga_chamados', p_evento => 'vaga:vaga_id');

create function abre_vaga() returns trigger language plpgsql as $$
declare v uuid;
begin
  if old.inicio <= now() or old.inicio > now() + interval '8 days' then return null; end if;
  insert into vagas_abertas as a (clinica_id, id, profissional_id, sala_id, inicio, fim, compromisso_id)
  values (old.clinica_id, id_em_ordem(), old.profissional_id, old.sala_id, old.inicio, old.fim, old.id)
  -- O mesmo horário abriu de novo: a vaga recomeça, sem o dono e os chamados de antes.
  on conflict on constraint uma_vaga_por_horario do update set situacao = 'aberta', dono = null, motivo = null, criada_em = now(),
    sala_id = excluded.sala_id, fim = excluded.fim, compromisso_id = excluded.compromisso_id, versao = a.versao + 1
  returning id into v;
  perform avisa('vaga', v, 1);
  return null;
end $$;
create trigger abre_vaga after update on compromissos for each row
  when (old.situacao in ('marcado','confirmado') and not old.encaixe and not desfazendo()
        and (new.situacao = 'cancelado'
             or (new.situacao in ('marcado','confirmado') and new.fim > new.inicio
                 and (old.profissional_id is distinct from new.profissional_id
                      or not tstzrange(old.inicio, old.fim) && tstzrange(new.inicio, new.fim)))))
  execute function abre_vaga();
