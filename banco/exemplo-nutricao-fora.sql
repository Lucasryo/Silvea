-- A nutricionista fora do consultório, na clínica Horta: um box com oito alunos, duas empresas com visitas e pendências, e
-- um recordatório de 24 horas. Tudo inventado. Roda depois de exemplo-areas.sql, e de novo sem repetir.
--   psql < banco/exemplo-nutricao-fora.sql, e entre em http://horta.localhost:8081 com lia@horta.exemplo
begin;
do $$
declare
  c uuid := md5('horta')::uuid;
  lia uuid := md5('horta/lia')::uuid;
  prof uuid := md5('horta/prof/lia')::uuid;
  hoje date := (now() at time zone 'America/Sao_Paulo')::date;
begin
  if not exists (select 1 from clinicas where id = c) then
    raise notice 'sem a clínica Horta: rode exemplo-areas.sql antes';
    return;
  end if;
  perform set_config('app.clinica', c::text, true);
  insert into modulos_clinica (clinica_id, modulo, estado) values (c, 'grupos', 'ligado'), (c, 'empresas', 'ligado') on conflict do nothing;

  -- O box e os alunos. Quem ainda não tem medidas mostra o que falta para a conta do gasto.
  insert into grupos (clinica_id, id, nome, onde, contato, telefone, criado_por, criado_em)
    values (c, md5('horta/grupo/box')::uuid, 'Box Ferro e Fôlego', 'Rua do Galpão, 88, Jardim Exemplo', 'Coach Bento Amaral', '(11) 90000-0388', lia, now() - interval '40 days')
    on conflict do nothing;
  insert into grupo_pessoas (clinica_id, id, grupo_id, paciente_id, entrou_em, posta_por)
    select c, md5('horta/grupo/box/' || p.nome)::uuid, md5('horta/grupo/box')::uuid, p.id, now() - interval '40 days', lia
    from pacientes p where p.clinica_id = c and p.id in (select md5('horta/pac/' || n)::uuid
      from unnest(array['Davi Moreno', 'Otto Vieira', 'Celina Braga', 'Iara Tomaz', 'Nilo Sampaio', 'Pilar Antunes', 'Gael Torres', 'Ester Quintão']) n)
    on conflict do nothing;

  -- O que a Rute comeu ontem, com os alimentos do jeito que estão no catálogo hoje.
  with item (r, o, nome, g, medida, q) as (values
      (1, 1, 'Pão, trigo, forma, integral', 50, 'fatia', 2), (1, 2, 'Queijo, minas, frescal', 30, 'fatia', 1), (1, 3, 'Mamão, Papaia, cru', 150, 'fatia', 1),
      (2, 1, 'Arroz, tipo 1, cozido', 125, 'colher de servir', 3), (2, 2, 'Feijão, carioca, cozido', 100, 'concha', 1), (2, 3, 'Frango, peito, sem pele, grelhado', 100, 'filé', 1),
      (2, 4, 'Tomate, com semente, cru', 60, null, null), (3, 1, 'Maçã, Fuji, com casca, crua', 130, 'unidade', 1),
      (4, 1, 'Batata, doce, cozida', 150, null, null), (4, 2, 'Ovo, de galinha, inteiro, cozido, 10 minutos', 100, 'unidade', 2)),
    refeicao (r, nome, hora, nota) as (values (1, 'Café da manhã', '07:10', null), (2, 'Almoço', '12:40', 'Comeu no trabalho, em vinte minutos.'),
      (3, 'Lanche', '16:30', null), (4, 'Jantar', '21:00', 'Chegou tarde e com pouca fome.')),
    comida as (select i.*, a.id, a.grupo, a.fonte, a.por_100g from item i join alimentos a using (nome))
  insert into recordatorios (clinica_id, id, paciente_id, dia, refeicoes, nota, kcal, alimentos, criado_por)
    select c, md5('horta/recordatorio/rute')::uuid, p.id, hoje - 1,
      (select jsonb_agg(jsonb_build_object('id', md5('horta/recordatorio/rute' || f.r)::uuid, 'nome', f.nome, 'hora', f.hora, 'nota', f.nota, 'itens',
         coalesce((select jsonb_agg(jsonb_build_object('id', md5('horta/recordatorio/rute' || i.r || '/' || i.o)::uuid, 'alimento_id', i.id, 'nome', i.nome, 'gramas', i.g,
            'medida', i.medida, 'quantidade', i.q, 'trocas', '[]'::jsonb) order by i.o) from comida i where i.r = f.r), '[]')) order by f.r) from refeicao f),
      'Dia comum de trabalho. Tomou dois cafés sem açúcar.',
      (select round(sum(i.g * (i.por_100g ->> 'kcal')::numeric / 100))::int from comida i),
      (select jsonb_object_agg(i.id, jsonb_build_object('id', i.id, 'nome', i.nome, 'grupo', i.grupo, 'fonte', i.fonte, 'por_100g', i.por_100g, 'medidas', '[]'::jsonb, 'proprio', false)) from comida i),
      lia
    from pacientes p where p.clinica_id = c and p.id = md5('horta/pac/Rute Marques')::uuid
    on conflict do nothing;

  -- As empresas. Sem CNPJ, para não usar o de ninguém.
  insert into empresas (clinica_id, id, nome, tipo, endereco, contato, telefone, email, horas_mes, responsavel_tecnica, criada_por, criada_em) values
    (c, md5('horta/empresa/praca')::uuid, 'Cozinha da Praça', 'restaurante', 'Praça das Mangueiras, 14, Jardim Exemplo', 'Rosa Lacerda, gerente', '(11) 90000-0414', 'cozinha@praca.exemplo', 12, true, lia, now() - interval '70 days'),
    (c, md5('horta/empresa/massas')::uuid, 'Massas Dona Alba', 'industria', 'Rua dos Moinhos, 230, Distrito Exemplo', 'Tadeu Alba, produção', '(11) 90000-0423', 'producao@alba.exemplo', 20, true, lia, now() - interval '60 days')
    on conflict do nothing;

  -- Os itens de cada roteiro, os mesmos de servidor/crates/nutricao/src/roteiros.rs.
  create temp table do_roteiro (roteiro text, o int, grupo text, nome text, itens text[]) on commit drop;
  insert into do_roteiro values
    ('servico_de_alimentacao', 1, 'alim_predio', 'Prédio e instalações', '{alim_fluxo,alim_revestimento,alim_telas,alim_desuso,alim_luz,alim_ar,alim_sanitario,alim_pia}'),
    ('servico_de_alimentacao', 2, 'alim_limpeza', 'Equipamentos e limpeza', '{alim_superficies,alim_manutencao,alim_limpa,alim_gordura,alim_saneantes}'),
    ('servico_de_alimentacao', 3, 'alim_ambiente', 'Pragas, água e lixo', '{alim_pragas,alim_quimico,alim_agua,alim_reservatorio,alim_lixeira,alim_lixo}'),
    ('servico_de_alimentacao', 4, 'alim_equipe', 'Quem manipula', '{alim_saude,alim_afasta,alim_uniforme,alim_maos,alim_adorno,alim_treino}'),
    ('servico_de_alimentacao', 5, 'alim_estoque', 'Compra e estoque', '{alim_fornecedor,alim_recebe,alim_reprovado,alim_validade,alim_estrado}'),
    ('servico_de_alimentacao', 6, 'alim_preparo', 'Preparo e conservação', '{alim_cruzada,alim_fracionado,alim_cozimento,alim_oleo,alim_descongela,alim_quente,alim_resfria,alim_etiqueta,alim_crus}'),
    ('servico_de_alimentacao', 7, 'alim_servico', 'Transporte e exposição', '{alim_transporte,alim_balcao,alim_barreira,alim_caixa}'),
    ('servico_de_alimentacao', 8, 'alim_papeis', 'Documentos e responsável', '{alim_manual,alim_pops,alim_registros,alim_responsavel}'),
    ('industria_de_alimentos', 1, 'ind_predio', 'Prédio e instalações', '{ind_externa,ind_acesso,ind_piso,ind_ralo,ind_teto,ind_parede,ind_portas,ind_janelas,ind_sanitario,ind_vestiario,ind_pia,ind_luminaria,ind_ar,ind_areas}'),
    ('industria_de_alimentos', 2, 'ind_ambiente', 'Limpeza, pragas, água e resíduos', '{ind_limpeza,ind_saneantes,ind_pragas,ind_quimico,ind_reservatorio,ind_potavel,ind_residuos,ind_residuos_area}'),
    ('industria_de_alimentos', 3, 'ind_equipamentos', 'Equipamentos e utensílios', '{ind_superficies,ind_termometro,ind_temperatura,ind_manutencao,ind_calibracao,ind_utensilios,ind_limpa_maquina}'),
    ('industria_de_alimentos', 4, 'ind_equipe', 'Quem manipula', '{ind_uniforme,ind_asseio,ind_maos,ind_cartaz,ind_doente,ind_exames,ind_treino,ind_supervisor}'),
    ('industria_de_alimentos', 5, 'ind_producao', 'Produção e transporte', '{ind_recebe,ind_reprovado,ind_estrado,ind_validade,ind_area_suja,ind_fluxo,ind_rotulo,ind_devolvido,ind_laudo,ind_carga,ind_veiculo}'),
    ('industria_de_alimentos', 6, 'ind_papeis', 'Documentos', '{ind_manual,ind_pop_limpeza,ind_pop_agua,ind_pop_equipe,ind_pop_residuos,ind_pop_manutencao,ind_pop_pragas,ind_pop_compra,ind_recolhe}');
  -- O que não estava certo em cada visita. `ha` é quantos dias atrás, e `prazo` conta a partir da visita.
  create temp table da_visita (k text, empresa text, roteiro text, ha int, fechada boolean, antes text, texto text) on commit drop;
  insert into da_visita values
    ('praca1', 'praca', 'servico_de_alimentacao', 48, true, null, 'Primeira visita. A equipe é cuidadosa, e falta escrever o que já é feito.'),
    ('praca2', 'praca', 'servico_de_alimentacao', 13, true, 'praca1', 'Manual pronto e na parede da cozinha. A tela da janela continua furada.'),
    ('massas1', 'massas', 'industria_de_alimentos', 27, true, null, 'Produção organizada. Os registros de temperatura e de manutenção param no meio do mês.'),
    ('massas2', 'massas', 'industria_de_alimentos', 0, false, null, 'Começamos pelo estoque.');
  create temp table achado (k text, item text, vale text, nota text, quem text, prazo int) on commit drop;
  insert into achado values
    ('praca1', 'alim_telas', 'nao', 'Tela da janela do preparo furada', 'Rosa Lacerda', 20), ('praca1', 'alim_pia', 'nao', 'Pia das mãos sem papel toalha', 'Rosa Lacerda', 3),
    ('praca1', 'alim_fracionado', 'nao', 'Molhos abertos sem data', 'Bento Luz', 7), ('praca1', 'alim_manual', 'nao', 'Manual ainda não foi escrito', 'Lia Prado', 30),
    ('praca1', 'alim_reservatorio', 'nao', 'Sem o registro da última limpeza', 'Rosa Lacerda', 60), ('praca1', 'alim_oleo', 'nao_se_aplica', 'Não faz fritura', null, null),
    ('praca2', 'alim_telas', 'nao', 'Tela da janela do preparo ainda furada', 'Rosa Lacerda', 7), ('praca2', 'alim_reservatorio', 'nao', 'Limpeza marcada, falta o registro', 'Rosa Lacerda', 25),
    ('praca2', 'alim_treino', 'nao', 'Dois novos na equipe sem capacitação', 'Lia Prado', 20), ('praca2', 'alim_oleo', 'nao_se_aplica', 'Não faz fritura', null, null),
    ('massas1', 'ind_temperatura', 'nao', 'Câmara fria sem registro nos últimos dez dias', 'Tadeu Alba', 5), ('massas1', 'ind_manutencao', 'nao', 'Amassadeira sem registro de manutenção', 'Tadeu Alba', 40),
    ('massas1', 'ind_cartaz', 'nao', 'Falta o cartaz na entrada da produção', 'Tadeu Alba', 10), ('massas1', 'ind_recolhe', 'nao', 'Procedimento de recolhimento não foi escrito', 'Lia Prado', 45),
    ('massas1', 'ind_sanitario', 'nao_se_aplica', 'Banheiro em outro prédio', null, null),
    ('massas2', 'ind_recebe', 'sim', null, null, null), ('massas2', 'ind_estrado', 'nao', 'Dois sacos de farinha no chão', 'Tadeu Alba', 2), ('massas2', 'ind_validade', 'sim', null, null, null);
  -- Na visita fechada, o que não está na lista de cima estava certo.
  create temp table resposta on commit drop as
    select v.k, d.o, i.n, d.grupo, i.item, coalesce(a.vale, case when v.fechada then 'sim' end) as vale, a.nota, a.quem, hoje - v.ha + a.prazo as ate
    from da_visita v join do_roteiro d using (roteiro) cross join lateral unnest(d.itens) with ordinality i(item, n) left join achado a on a.k = v.k and a.item = i.item;
  create temp table soma on commit drop as
    select k, o, grouping(o) = 1 as tudo, count(*) filter (where vale = 'sim') as sim, count(*) filter (where vale = 'nao') as nao,
      count(*) filter (where vale = 'nao_se_aplica') as nsa, count(*) filter (where vale is null) as sem from resposta group by grouping sets ((k, o), (k));
  create temp table conta on commit drop as
    select s.k, s.o, s.tudo, jsonb_build_object('conforme_pct', 100 * sim / nullif(sim + nao, 0), 'sim', sim, 'nao', nao, 'nao_se_aplica', nsa, 'sem_resposta', sem) as j from soma s;
  insert into visitas_tecnicas (clinica_id, id, empresa_id, dia, roteiro, situacao, respostas, texto, conforme_pct, fechado, anterior_id, profissional_id, fechada_em, criada_por, criada_em)
    select c, md5('horta/visita/' || v.k)::uuid, md5('horta/empresa/' || v.empresa)::uuid, hoje - v.ha, v.roteiro, case when v.fechada then 'fechada' else 'rascunho' end,
      (select jsonb_agg(jsonb_build_object('item_id', r.item, 'vale', r.vale, 'nota', r.nota, 'quem', r.quem, 'ate', r.ate) order by r.o, r.n) from resposta r where r.k = v.k and r.vale is not null),
      v.texto, (t.j ->> 'conforme_pct')::smallint,
      case when v.fechada then jsonb_build_object('por', jsonb_build_object('nome', 'Lia Prado', 'conselho', 'CRN 12345 SP'), 'conta', t.j || jsonb_build_object('por_grupo',
        (select jsonb_agg(g.j || jsonb_build_object('id', d.grupo, 'nome', d.nome) order by d.o) from conta g join do_roteiro d on d.roteiro = v.roteiro and d.o = g.o where g.k = v.k and not g.tudo))) end,
      md5('horta/visita/' || v.antes)::uuid, case when v.fechada then prof end, case when v.fechada then ((hoje - v.ha) + time '16:30') at time zone 'America/Sao_Paulo' end,
      lia, ((hoje - v.ha) + time '09:00') at time zone 'America/Sao_Paulo'
    from da_visita v join conta t on t.k = v.k and t.tudo order by v.ha desc on conflict do nothing;

  -- O que ficou para acertar. Item que apareceu de novo é a mesma pendência, com o prazo da última visita.
  insert into empresa_pendencias (clinica_id, id, empresa_id, visita_id, item, texto, quem, ate, situacao, resolvida_em, resolvida_por, criada_por, criada_em)
    select c, md5('horta/pendencia/' || v.empresa || a.item)::uuid, md5('horta/empresa/' || v.empresa)::uuid, md5('horta/visita/' || p.k)::uuid, a.item, a.nota, a.quem, hoje - v.ha + a.prazo,
      case when feita.item is null then 'aberta' else 'resolvida' end, now() - make_interval(days => feita.ha), case when feita.item is not null then lia end, lia,
      ((hoje - p.ha) + time '16:30') at time zone 'America/Sao_Paulo'
    from (select distinct on (v.empresa, a.item) v.empresa, v.ha, a.* from achado a join da_visita v using (k) where v.fechada and a.vale = 'nao' order by v.empresa, a.item, v.ha) a
      join da_visita v on v.k = a.k
      cross join lateral (select x.k, x.ha from da_visita x join achado y on y.k = x.k and y.item = a.item and y.vale = 'nao' where x.empresa = v.empresa and x.fechada order by x.ha desc limit 1) p
      left join (values ('alim_pia', 45), ('alim_fracionado', 40), ('alim_manual', 14), ('ind_cartaz', 20)) feita(item, ha) on feita.item = a.item
    on conflict do nothing;
  insert into empresa_pendencias (clinica_id, id, empresa_id, texto, quem, ate, criada_por)
    values (c, md5('horta/pendencia/avulsa')::uuid, md5('horta/empresa/praca')::uuid, 'Mandar o cardápio novo para revisão', 'Rosa Lacerda', hoje + 4, lia) on conflict do nothing;
end $$;
commit;
