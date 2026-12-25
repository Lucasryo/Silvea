-- O dinheiro dos exemplos: pacotes de sessões na Vértice e na Alva, contas vencidas com conversa e o saldo na Lumiar.
-- Só dado fictício. Rode depois de exemplo-areas.sql. Rodar de novo não repete nada.
begin;
do $$
declare hoje date := (now() at time zone 'America/Sao_Paulo')::date; c uuid; quem uuid; r record; pac uuid; id_p uuid; i int; v bigint;
begin
  for r in select * from (values
      -- clínica, quem vendeu, ordem do paciente, nome, tipo, sessões, preço, feitas, parcelas pagas, parcelas, vence em, vendido há
      ('vertice', 'berta', 1, 'Dez sessões de fisioterapia', 'Sessão de fisioterapia', 10, 110000, 7, 1, 2, 75, 40),
      ('vertice', 'berta', 2, 'Dez sessões de fisioterapia', 'Sessão de fisioterapia', 10, 110000, 3, 2, 2, 120, 20),
      ('vertice', 'berta', 5, 'Vinte sessões de fono', 'Sessão de fonoaudiologia', 20, 240000, 7, 2, 4, 150, 55),
      ('vertice', 'berta', 8, 'Oito sessões de terapia ocupacional', 'Sessão de terapia ocupacional', 8, 96000, 5, 1, 1, -6, 100),
      ('alva', 'caio', 1, 'Seis cuidados da pele', 'Cuidado da pele', 6, 168000, 4, 1, 3, 90, 65),
      ('alva', 'caio', 2, 'Quatro cuidados da pele', 'Cuidado da pele', 4, 115000, 1, 2, 2, 160, 15)
    ) x(slug, vende, n, nome, tipo, total, preco, feitas, pagas, vezes, vale, ha)
  loop
    select id into c from clinicas where slug = r.slug;
    if c is null then continue; end if;
    perform set_config('app.clinica', c::text, true);
    insert into modulos_clinica (clinica_id, modulo, estado) values (c, 'pacotes', 'ligado') on conflict do nothing;
    select id into quem from usuarios where clinica_id = c and email like r.vende || '@%';
    select x.id into pac from (select p.id, row_number() over (order by p.criado_em, p.id) as n from pacientes p where p.clinica_id = c) x where x.n = r.n;
    if quem is null or pac is null then continue; end if;
    id_p := md5(r.slug || '/pacote/' || r.n)::uuid;
    if exists (select 1 from pacotes where clinica_id = c and id = id_p) then continue; end if;
    insert into pacotes (clinica_id, id, paciente_id, nome, tipo_id, total, preco, validade, vendido_em, criado_por)
      values (c, id_p, pac, r.nome, (select id from tipos_atendimento where clinica_id = c and nome = r.tipo), r.total, r.preco, hoje + r.vale, hoje - r.ha, quem);
    for i in 1..r.feitas loop
      insert into pacote_usos (clinica_id, id, pacote_id, dia, nota, por)
        values (c, md5(r.slug || '/uso/' || r.n || '/' || i)::uuid, id_p, hoje - r.ha + (i - 1) * (r.ha / r.feitas), 'Exemplo', quem);
    end loop;
    for i in 1..r.vezes loop
      v := r.preco / r.vezes;
      insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, forma, vence_em, dia, paciente_id, pacote_id, parcela, parcelas, criado_por, confirmado_em, confirmado_por)
        values (c, md5(r.slug || '/parcela/' || r.n || '/' || i)::uuid, 'entrada', case when i <= r.pagas then 'confirmado' else 'previsto' end, r.nome, 'pacotes', v,
          case when i <= r.pagas then 'pix' end, hoje - r.ha + (i - 1) * 30, hoje - r.ha + (i - 1) * 30, pac, id_p, i, r.vezes, quem,
          case when i <= r.pagas then now() - make_interval(days => r.ha) end, case when i <= r.pagas then quem end);
    end loop;
  end loop;

  -- Na Lumiar, quem deve: um que ninguém chamou, um que prometeu, um cuja promessa passou e um que já ouviu três vezes.
  select id into c from clinicas where slug = 'lumiar';
  if c is null then return; end if;
  perform set_config('app.clinica', c::text, true);
  select id into quem from usuarios where clinica_id = c and email like 'nico@%';
  if quem is null then return; end if;
  if not exists (select 1 from caixa_saldos where clinica_id = c) then
    insert into caixa_saldos (clinica_id, id, valor, dia, por) values (c, md5('lumiar/saldo')::uuid, 1840000, hoje, quem);
  end if;
  insert into custos_da_casa (clinica_id, id, categoria, onde, valor) values
    (c, md5('lumiar/custo/contas')::uuid, 'contas_da_casa', 'casa', 98000) on conflict do nothing;
  -- Uma compra grande no caminho: é ela que faz faltar, e adiar é o que resolve.
  insert into lancamentos (clinica_id, id, tipo, descricao, categoria, valor, vence_em, dia, criado_por)
    values (c, md5('lumiar/autoclave')::uuid, 'saida', 'Autoclave nova', 'outros', 5600000, hoje + 13, hoje + 13, quem) on conflict do nothing;
  i := 0;
  for r in select * from (values (4, 38000, 'Consulta', null, null), (18, 42000, 'Consulta', 'prometeu', 6), (33, 60000, 'Curativo e consulta', 'prometeu', -2), (71, 38000, 'Consulta', 'falou', null)) x(ha, valor, nome, como, promete) loop
    i := i + 1;
    select x.id into pac from (select p.id, row_number() over (order by p.nome desc) as n from pacientes p where p.clinica_id = c) x where x.n = i * 2;
    insert into lancamentos (clinica_id, id, tipo, descricao, categoria, valor, vence_em, dia, paciente_id, criado_por)
      values (c, md5('lumiar/deve/' || i)::uuid, 'entrada', r.nome, 'atendimentos', r.valor, hoje - r.ha, hoje - r.ha, pac, quem) on conflict do nothing;
    if r.como is not null then
      insert into cobrancas (clinica_id, id, paciente_id, como, texto, promete, dia, em, por)
        select c, md5('lumiar/conversa/' || i || '/' || k)::uuid, pac, r.como, case when r.como = 'prometeu' then 'Pediu para esperar o salário' end, hoje + r.promete, hoje - 4 * k, now() - make_interval(days => 4 * k), quem
        from generate_series(1, case when r.como = 'falou' then 3 else 1 end) k on conflict do nothing;
    end if;
  end loop;
end $$;
commit;
