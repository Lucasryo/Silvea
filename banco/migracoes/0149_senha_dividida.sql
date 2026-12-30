-- O sinal de senha dividida. O plano conta pessoas com acesso, e o mesmo acesso em dois computadores ao mesmo tempo, em
-- vários dias, pode ser gente dividindo a senha. É sinal, nunca prova: nada aqui barra, avisa a clínica nem muda a conta.
-- Uma linha por acesso e dia, só quando houve mais de um computador. Não guarda aparelho, endereço de rede nem horário.
create table acessos_juntos (
  clinica_id uuid not null,
  usuario_id uuid not null,
  -- O dia de Brasília, como em plataforma_uso_dias.
  dia date not null,
  -- O maior número de computadores ao mesmo tempo naquele dia.
  maior int not null check (maior >= 2),
  primary key (clinica_id, usuario_id, dia),
  foreign key (clinica_id, usuario_id) references usuarios on delete cascade
);
create index acessos_juntos_no_dia on acessos_juntos (dia);
select proteger('acessos_juntos', 'select');
-- O painel lê a conta, sem a coluna que diz de quem é. Quem escreve e apaga são só as funções daqui.
create policy da_plataforma on acessos_juntos for select to silvea_plataforma using (true);
grant select (clinica_id, dia, maior) on acessos_juntos to silvea_plataforma;
create policy do_dono on acessos_juntos to current_user using (true) with check (true);

-- Celular e tablet ao lado do computador são uso normal. Na dúvida, não conta: o iPad no Safari se diz Mac, e tablet com
-- Android pode se dizer Linux. Por isso Mac só fora do Safari, e Linux nunca.
create function agente_de_computador(p_agente text) returns boolean language sql immutable parallel safe as $$
  select coalesce(p_agente ~ '(Windows NT|Macintosh|CrOS)' and p_agente !~ '(iPhone|iPad|Android|CriOS|FxiOS|EdgiOS|Version/)', false)
$$;

-- Olha as sessões de agora e anota. A visita de cada sessão se atualiza de cinco em cinco minutos: doze cobrem quem está
-- usando. Rodar de novo, ou em dois servidores, só guarda o maior número: nada se soma.
create function anota_acessos_juntos() returns void language plpgsql security definer set search_path = public, pg_temp as $$
declare c record; antes text := current_setting('app.clinica', true); hoje date := (now() at time zone 'America/Sao_Paulo')::date;
begin
  -- Sempre na mesma ordem: dois servidores escrevendo juntos não se travam.
  for c in select k.id from clinicas k order by k.id loop
    perform set_config('app.clinica', c.id::text, true);
    insert into acessos_juntos as a (clinica_id, usuario_id, dia, maior)
    with agora as materialized (
      select s.usuario_id, s.token_hash, s.criada_em, s.vista_em from sessoes s
      where s.clinica_id = c.id and s.vista_em > now() - interval '12 minutes' and s.expira_em > now() and agente_de_computador(s.agente)
    ), junto as (
      -- Junto é o que seguiu em uso depois que o outro entrou. Sair de um e entrar no outro não é.
      select n.usuario_id, count(*)::int as quantos from agora n
      join agora v on v.usuario_id = n.usuario_id and v.criada_em <= n.criada_em and v.vista_em >= n.criada_em
      group by n.usuario_id, n.token_hash
    )
    select c.id, j.usuario_id, hoje, max(j.quantos) from junto j group by j.usuario_id having max(j.quantos) >= 2 order by j.usuario_id
    on conflict (clinica_id, usuario_id, dia) do update set maior = excluded.maior where excluded.maior > a.maior;
  end loop;
  perform set_config('app.clinica', coalesce(antes, ''), true);
  -- O prazo está na página de privacidade.
  delete from acessos_juntos where dia < hoje - 90;
end $$;

-- Mais uma janela que só mostra contas: por clínica, quantos acessos, em quantos dos últimos 30 dias e o maior número ao
-- mesmo tempo. Só entra o acesso que repetiu em três dias: uma vez pode ser só a troca de sala.
create function acessos_juntos_das_clinicas() returns table (clinica_id uuid, acessos bigint, dias bigint, maior int)
language sql stable security definer set search_path = public, pg_temp as $$
  with d as (
    select a.clinica_id, a.usuario_id, a.dia, a.maior, count(*) over (partition by a.clinica_id, a.usuario_id) as vezes
    from acessos_juntos a where a.dia > (now() at time zone 'America/Sao_Paulo')::date - 30
  )
  select d.clinica_id, count(distinct d.usuario_id), count(distinct d.dia), max(d.maior) from d where d.vezes >= 3 group by d.clinica_id
$$;
revoke execute on function anota_acessos_juntos(), acessos_juntos_das_clinicas() from public;
grant execute on function anota_acessos_juntos(), acessos_juntos_das_clinicas() to silvea_plataforma;
