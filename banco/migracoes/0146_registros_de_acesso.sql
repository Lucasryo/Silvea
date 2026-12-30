-- Os registros de acesso que o Marco Civil da Internet manda guardar por seis meses (Lei 12.965/2014, artigo 15): de que
-- endereço de rede, e em que dia e hora, cada conta usou o sistema. Uma linha por conta, endereço e hora.
-- Não diz o que foi visto nem escrito. Nenhuma tela lê, nem a da clínica nem o painel: os programas só acrescentam e
-- apagam o que venceu, pelas duas funções daqui. Quem lê é o dono do banco, para cumprir ordem da Justiça.
create table registros_de_acesso (
  hora timestamptz not null,
  -- Sem clínica é página aberta, do site ou das telas, a abertura ou o painel. Sem pessoa é quem ainda não entrou, ou o paciente com o link.
  clinica_id uuid,
  usuario_id uuid,
  rede inet not null,
  primeira timestamptz not null,
  ultima timestamptz not null,
  vezes int not null check (vezes > 0),
  constraint registro_de_acesso_da_hora unique nulls not distinct (hora, clinica_id, usuario_id, rede),
  check (ultima >= primeira)
);
alter table registros_de_acesso enable row level security;
alter table registros_de_acesso force row level security;
create policy do_dono on registros_de_acesso to current_user using (true) with check (true);
revoke all on registros_de_acesso from public, silvea_app, silvea_plataforma;

create function guarda_acessos(p_clinicas uuid[], p_pessoas uuid[], p_redes text[], p_primeiras timestamptz[], p_ultimas timestamptz[], p_vezes int[])
returns void language sql security definer set search_path = public, pg_temp as $$
  insert into registros_de_acesso as r (hora, clinica_id, usuario_id, rede, primeira, ultima, vezes)
  -- Sempre na mesma ordem: dois servidores escrevendo juntos não se travam.
  select date_trunc('hour', p), c, u, n::inet, min(p), max(q), sum(v)
  from unnest(p_clinicas, p_pessoas, p_redes, p_primeiras, p_ultimas, p_vezes) x(c, u, n, p, q, v)
  group by 1, 2, 3, 4 order by 1, 2, 3, 4
  on conflict on constraint registro_de_acesso_da_hora do update set
    primeira = least(r.primeira, excluded.primeira), ultima = greatest(r.ultima, excluded.ultima), vezes = r.vezes + excluded.vezes
$$;
create function apaga_acessos() returns void language sql security definer set search_path = public, pg_temp as $$
  -- `hora` é sempre mais velha que `ultima`: está aqui para achar pelo índice.
  delete from registros_de_acesso where hora < now() - interval '6 months' and ultima < now() - interval '6 months'
$$;
revoke execute on function guarda_acessos(uuid[], uuid[], text[], timestamptz[], timestamptz[], int[]), apaga_acessos() from public;
grant execute on function guarda_acessos(uuid[], uuid[], text[], timestamptz[], timestamptz[], int[]), apaga_acessos() to silvea_plataforma;

-- Quantas vagas do cupom estão tomadas, sem contar a clínica que pergunta. Quem assinou toma para sempre. Quem só digitou
-- segura por sete dias, ou até sete dias depois do fim dos dias grátis: quem desiste no pagamento não esgota a promoção.
create function cupom_segura(u cupom_usos) returns boolean language sql stable set search_path = public, pg_temp as $$
  select u.usado_em is not null or exists (select from contratos k where k.clinica_id = u.clinica_id and k.situacao <> 'encerrada'
    and greatest(u.em, (k.teste_ate + 1)::timestamp at time zone 'America/Sao_Paulo') > now() - interval '7 days')
$$;
create function cupom_tomadas(p_cupom uuid, p_menos uuid default null) returns bigint
language sql stable set search_path = public, pg_temp as $$
  select count(*) from cupom_usos u where u.cupom_id = p_cupom and u.clinica_id is distinct from p_menos and cupom_segura(u)
$$;
revoke execute on function cupom_segura(cupom_usos), cupom_tomadas(uuid, uuid) from public;
grant execute on function cupom_segura(cupom_usos), cupom_tomadas(uuid, uuid) to silvea_plataforma;
