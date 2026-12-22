-- Senha dada pela gerência, histórico com nome e filtro por ação, e o horário de mandar mensagem.

-- Quem recebeu senha de outra pessoa ainda não escolheu a própria. Trocar a senha apaga a linha.
create table senhas_provisorias (
  clinica_id uuid not null,
  usuario_id uuid not null,
  dada_por uuid not null,
  dada_em timestamptz not null default now(),
  primary key (clinica_id, usuario_id),
  foreign key (clinica_id, usuario_id) references usuarios on delete cascade,
  foreign key (clinica_id, dada_por) references usuarios
);
select proteger('senhas_provisorias');

create index auditoria_da_acao on auditoria (clinica_id, acao, id);

-- As ações que já aconteceram nesta clínica, pulando no índice: uma busca por ação, e não por linha.
create function acoes_do_historico() returns setof text language sql stable as $$
  with recursive a as (
    (select acao from auditoria where clinica_id = clinica_atual() order by acao limit 1)
    union all
    select (select x.acao from auditoria x where x.clinica_id = clinica_atual() and x.acao > a.acao order by x.acao limit 1)
    from a where a.acao is not null)
  select acao from a where acao is not null
$$;

-- De quem ou do que o histórico fala. O nome do paciente vem à parte: nem todo mundo que lê o histórico pode vê-lo.
create function paciente_do_alvo(p_alvo text, p_id uuid) returns uuid language sql stable as $$
  select case p_alvo
    when 'paciente' then p_id
    when 'compromisso' then (select paciente_id from compromissos where clinica_id = clinica_atual() and id = p_id)
    when 'atendimento' then (select paciente_id from atendimentos where clinica_id = clinica_atual() and id = p_id)
    when 'receita' then (select paciente_id from receitas where clinica_id = clinica_atual() and id = p_id)
    when 'documento' then (select paciente_id from documentos where clinica_id = clinica_atual() and id = p_id)
    when 'orcamento' then (select paciente_id from orcamentos where clinica_id = clinica_atual() and id = p_id)
    when 'infusao' then (select paciente_id from infusoes where clinica_id = clinica_atual() and id = p_id)
    when 'mensagem' then (select paciente_id from mensagens where clinica_id = clinica_atual() and id = p_id)
    when 'espera' then (select paciente_id from espera where clinica_id = clinica_atual() and id = p_id)
    when 'serie' then (select paciente_id from series where clinica_id = clinica_atual() and id = p_id)
    when 'autorizacao' then (select paciente_id from autorizacoes where clinica_id = clinica_atual() and id = p_id)
    when 'opiniao' then (select paciente_id from opinioes where clinica_id = clinica_atual() and id = p_id)
    when 'aviso' then (select paciente_id from avisos_paciente where clinica_id = clinica_atual() and id = p_id)
    when 'tarefa' then (select paciente_id from tarefas where clinica_id = clinica_atual() and id = p_id)
    when 'caixa' then (select paciente_id from lancamentos where clinica_id = clinica_atual() and id = p_id)
  end
$$;
create function nome_do_alvo(p_alvo text, p_id uuid) returns text language sql stable as $$
  select case p_alvo
    when 'usuario' then (select nome from usuarios where clinica_id = clinica_atual() and id = p_id)
    when 'profissional' then (select nome from profissionais where clinica_id = clinica_atual() and id = p_id)
    when 'clinica' then (select nome from clinicas where id = clinica_atual() and id = p_id)
    when 'sala' then (select nome from salas where clinica_id = clinica_atual() and id = p_id)
    when 'equipamento' then (select nome from equipamentos where clinica_id = clinica_atual() and id = p_id)
    when 'procedimento' then (select nome from procedimentos where clinica_id = clinica_atual() and id = p_id)
    when 'convenio' then (select nome from convenios where clinica_id = clinica_atual() and id = p_id)
    when 'tipo' then (select nome from tipos_atendimento where clinica_id = clinica_atual() and id = p_id)
    when 'canal' then (select nome from canais where clinica_id = clinica_atual() and id = p_id)
    when 'estoque' then (select nome from estoque_itens where clinica_id = clinica_atual() and id = p_id)
    when 'importacao' then (select arquivo from importacoes where clinica_id = clinica_atual() and id = p_id)
  end
$$;

-- Mensagem aprovada sai só no horário que a clínica escolheu, das 8h às 18h quando ninguém escolheu. Vale para todo
-- caminho que aprova, e desfazer passa por aqui também.
create function hora_de_mandar(p_clinica uuid, p timestamptz) returns timestamptz language sql stable as $$
  select case when l::time < '08:00' then (l::date + time '08:00') at time zone f
              when l::time >= ate then (l::date + 1 + time '08:00') at time zone f
              else p end
  from (select p at time zone c.fuso as l, c.fuso as f,
               case (select a.valor #>> '{}' from ajustes a where a.clinica_id = c.id and a.chave = 'horario_mensagens')
                 when '8a20' then time '20:00' else time '18:00' end as ate
        from clinicas c where c.id = p_clinica) x
$$;
create function espera_a_hora() returns trigger language plpgsql as $$
begin
  new.sair_em := coalesce(hora_de_mandar(new.clinica_id, greatest(new.sair_em, now())), new.sair_em);
  return new;
end $$;
create trigger espera_a_hora before insert or update of situacao, sair_em on mensagens for each row
  when (new.situacao = 'aprovada' and not juntando()) execute function espera_a_hora();
