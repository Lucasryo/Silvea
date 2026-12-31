-- A assinatura que falhou diz por quê. Antes, só a última conversa da casa inteira guardava o motivo, e a clínica que
-- estava com problema não tinha como ser achada.

alter table assinaturas add column falhou_porque text check (length(falhou_porque) <= 200);
comment on column assinaturas.falhou_porque is
  'Por que a última conversa com quem cobra não deu certo, em palavras nossas. Vale enquanto falhas é maior que zero.';

-- Consulta demorada não é falha: a resposta chegou, só tarde. Fica anotada em Erros, à parte, sem chamar ninguém.
create function erro_e_lentidao(e plataforma_erros) returns boolean language sql immutable
  set search_path = public, pg_temp as
$$ select e.origem = 'tarefa' and e.onde like 'sqlx::%' and e.titulo like 'slow %' $$;
revoke all on function erro_e_lentidao(plataforma_erros) from public;
grant execute on function erro_e_lentidao(plataforma_erros) to silvea_plataforma;
