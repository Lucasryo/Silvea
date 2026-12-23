-- O que muda por profissão no atendimento: as folhas, as perguntas antes de chegar e, na psicologia, o mapa das
-- relações. Contrato em docs/API-GESTAO.md e docs/API-AREAS.md.

-- ---------------------------------------------------------------------------------------------------------
-- 1. Folhas
-- ---------------------------------------------------------------------------------------------------------
-- Vazio serve a todas, que é o que a clínica já tinha mudado antes de haver área.
alter table modelos_documento add column areas text[] not null default '{}'
  constraint areas_do_modelo check (cardinality(areas) <= 20 and array_position(areas, null) is null);

-- Atendimento por vídeo: a pessoa não vai à clínica, e o celular dela não pode mandar que vá.
alter table tipos_atendimento add column por_video boolean not null default false;

-- "3 anos e 2 meses", "5 meses", "12 dias". Idade de animal se diz assim, e o papel também.
create function idade_escrita(p_nascimento date, p_hoje date) returns text language sql immutable as $$
  select case
    when p_nascimento is null or p_nascimento > p_hoje then null
    when a >= 1 then a || case when a = 1 then ' ano' else ' anos' end
      || case when m = 0 then '' when m = 1 then ' e 1 mês' else ' e ' || m || ' meses' end
    when m >= 1 then m || case when m = 1 then ' mês' else ' meses' end
    else (p_hoje - p_nascimento) || case when p_hoje - p_nascimento = 1 then ' dia' else ' dias' end
  end
  from (select extract(year from i)::int as a, extract(month from i)::int as m from (select age(p_hoje, p_nascimento) as i) x) y
$$;

-- ---------------------------------------------------------------------------------------------------------
-- 2. Antes de chegar
-- ---------------------------------------------------------------------------------------------------------
-- [{id, pergunta, resposta, valor}], com as palavras que a pessoa leu no dia. A pergunta pode mudar depois; o que ela
-- respondeu, não.
alter table preconsultas add column perguntas jsonb not null default '[]' check (jsonb_typeof(perguntas) = 'array');

-- ---------------------------------------------------------------------------------------------------------
-- 3. Mapa das relações
-- ---------------------------------------------------------------------------------------------------------
-- Material de trabalho de quem atende, com a mesma guarda da anotação sigilosa: chega fechado pelo cofre, sempre do
-- mesmo tamanho, e só o autor abre. Um por autor e paciente; dois só depois de juntar cadastros.
create table relacoes (
  clinica_id uuid not null,
  id uuid not null,
  paciente_id uuid not null,
  autor_id uuid not null,
  quando timestamptz not null default now(),
  cifra text not null constraint relacoes_fechada check (length(cifra) = 87428 and cifra ~ '^A[Q-Za-f][A-Za-z0-9+/]+={0,2}$'),
  versao int not null default 1,
  primary key (clinica_id, id),
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, autor_id) references usuarios
);
create index relacoes_do_paciente on relacoes (clinica_id, paciente_id, autor_id, quando desc);
select proteger('relacoes', 'select, insert, update, delete');
create trigger do_autor before update on relacoes for each row execute function sigilosa_e_do_autor();

-- Como o mapa terminou cada dia, na hora da clínica. Quem escreve aqui é só o gatilho: assim a volta de uma mudança
-- também acerta o dia. Ficam os 20 últimos dias em que ele mudou.
create table relacoes_versoes (
  clinica_id uuid not null,
  relacao_id uuid not null,
  dia date not null,
  quando timestamptz not null,
  versao int not null,
  cifra text not null constraint relacoes_versao_fechada check (length(cifra) = 87428 and cifra ~ '^A[Q-Za-f][A-Za-z0-9+/]+={0,2}$'),
  primary key (clinica_id, relacao_id, dia),
  foreign key (clinica_id, relacao_id) references relacoes on delete cascade
);
select proteger('relacoes_versoes', 'select');

create function guarda_relacoes_do_dia() returns trigger language plpgsql
security definer set search_path = public, pg_temp as $$
begin
  insert into relacoes_versoes (clinica_id, relacao_id, dia, quando, versao, cifra)
    select new.clinica_id, new.id, (now() at time zone c.fuso)::date, new.quando, new.versao, new.cifra
    from clinicas c where c.id = new.clinica_id
  on conflict (clinica_id, relacao_id, dia) do update set quando = excluded.quando, versao = excluded.versao, cifra = excluded.cifra;
  delete from relacoes_versoes v where v.clinica_id = new.clinica_id and v.relacao_id = new.id
    and v.dia < (select min(u.dia) from (select x.dia from relacoes_versoes x
      where x.clinica_id = new.clinica_id and x.relacao_id = new.id order by x.dia desc limit 20) u);
  return null;
end $$;
create trigger guarda_dia after insert or update of cifra on relacoes for each row execute function guarda_relacoes_do_dia();

select entra_no_paciente('relacoes');
-- Sem aviso ao vivo: nem que alguém mexeu agora sai para as outras telas.
select captura('relacoes');
