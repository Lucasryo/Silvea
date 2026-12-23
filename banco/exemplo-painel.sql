-- Um dia de vida para o painel da Silvea: mais dez clínicas fictícias, mensalidades, recursos em cada estado e
-- 24 horas de movimento, erros, registros, incidentes e três meses de disponibilidade. Só para desenvolver. Rode depois de exemplo.sql, com o papel que é dono do banco.
do $$ begin
  if exists (select 1 from clinicas where slug not in ('lumiar', 'aroeira', 'quintal', 'horta', 'vertice', 'ipe', 'alva') and slug not like 'ex-%') then
    raise exception 'Este banco tem clínica que não é de exemplo.';
  end if;
end $$;
begin;
select setseed(0.42);
create temp table ex on commit drop as
select row_number() over () n, md5('ex/' || slug)::uuid id, * from (values
  ('ex-ipe', 'Ipê Sul', 'clinica', 'ativa', 5, 'Dermatologia', 'Clara Nunes Prado', 7, 420),
  ('ex-maresia', 'Maresia Fisioterapia', 'essencial', 'ativa', 5, 'Fisioterapia', 'Otto Brandão', 3, 300),
  ('ex-horizonte', 'Horizonte Olhos', 'rede', 'ativa', 5, 'Oftalmologia', 'Lívia Amaral', 5, 610),
  ('ex-pequi', 'Pequi Pediatria', 'essencial', 'atencao', 5, 'Pediatria', 'Renato Lobo', 10, 190),
  ('ex-aurora', 'Aurora Mulher', 'clinica', 'ativa', 5, 'Ginecologia', 'Helena Dorta', 10, 260),
  ('ex-varanda', 'Varanda Psicologia', 'essencial', 'ativa', 5, 'Psicologia', 'Iago Teles', 15, 80),
  ('ex-cais', 'Cais do Porto', 'rede', 'ativa', 5, 'Clínica integrada', 'Mirela Fontes', 20, 700),
  ('ex-jatoba', 'Jatobá Ortopedia', 'clinica', 'ativa', 5, 'Ortopedia', 'Caio Sampaio', 12, 340),
  ('ex-serena', 'Serena Nutrição', 'essencial', 'implantacao', 3, 'Nutrição', 'Bruna Leal', 10, 20),
  ('ex-farol', 'Farol Cardiologia', 'clinica', 'suspensa', 5, 'Cardiologia', 'Ari Vidal', 5, 500)
) v(slug, nome, plano, situacao, passo, area, quem, dia, casa);
insert into clinicas (id, slug, nome) select id, slug, nome from ex on conflict do nothing;
insert into clinica_areas (clinica_id, areas, jeito)
select id, array[case area when 'Fisioterapia' then 'fisioterapia' when 'Psicologia' then 'psicologia' when 'Nutrição' then 'nutricao' else 'medica' end], case slug when 'ex-serena' then 'sozinho' else 'equipe' end from ex on conflict do nothing;
insert into contratos (clinica_id, plano_id, situacao, passo, area, responsavel, desde, dia_vence, telefone, email, aviso)
select id, plano, situacao, passo, area, quem, current_date - casa, dia, '1190000' || lpad(n::text, 4, '0'), 'contato@' || slug || '.exemplo',
       case situacao when 'atencao' then 'Cartão recusado duas vezes' when 'suspensa' then 'Três mensalidades em aberto' end from ex on conflict do nothing;
update contratos set telefone = '11900000100', email = 'sofia@lumiar.exemplo' where clinica_id = md5('lumiar')::uuid and telefone is null;
update contratos set valor = 15000 where clinica_id = md5('ex/ex-ipe')::uuid;

-- Doze meses de mensalidade, menos as três que a Farol deve. No mês de agora, quem vence depois ainda está em aberto.
insert into plataforma_faturas (clinica_id, mes, situacao, valor, em, como)
select c.clinica_id, m::date, case when random() < 0.04 then 'perdoada' else 'paga' end, coalesce(c.valor, p.preco), least(current_date, m::date + c.dia_vence - 1 + (random() * 3)::int), (array['Pix','Pix','Boleto','Cartão'])[1 + (random() * 3)::int]
from contratos c join planos p on p.id = c.plano_id, generate_series(date_trunc('month', current_date) - interval '11 months', date_trunc('month', current_date), interval '1 month') m
where c.situacao in ('ativa', 'atencao', 'suspensa') and c.desde < m + interval '1 month'
  and not (c.situacao = 'suspensa' and m > date_trunc('month', current_date) - interval '3 months')
  and not (m = date_trunc('month', current_date) and (c.dia_vence > extract(day from current_date) or c.situacao <> 'ativa'))
on conflict do nothing;

update planos set fora = '{margem,pasta_contador,campanhas,previsao_caixa,repasses,assinar_lote,consulta_falada}' where id = 'essencial' and fora = '{}';
update planos set fora = '{consulta_falada,margem}' where id = 'clinica' and fora = '{}';
insert into recursos (modulo, alcance, porcentagem, motivo) values
  ('agendamento_online', 'parte', 45, null), ('nota_fiscal', 'nenhuma', 0, 'A prefeitura mudou o formato. Volta amanhã de manhã.') on conflict do nothing;
insert into recursos_clinica (clinica_id, modulo, estado, ate) values
  (md5('ex/ex-maresia')::uuid, 'campanhas', 'ligado', current_date + 9), (md5('ex/ex-ipe')::uuid, 'consulta_falada', 'ligado', null),
  (md5('ex/ex-cais')::uuid, 'levar_dados', 'fora', null) on conflict do nothing;
do $$ declare c record; begin
  for c in select id, slug from ex loop
    perform set_config('app.clinica', c.id::text, true);
    insert into modulos_clinica (clinica_id, modulo, estado) select c.id, m, 'ligado' from unnest('{estoque,campanhas,repasses,margem,pasta_contador,planos,agendamento_online,ditado,retorno_no_prazo,painel_chamada,exames_no_tempo,novos_contatos,previsao_caixa,consulta_falada}'::text[]) m where random() < 0.62 on conflict do nothing;
    insert into modulos_clinica (clinica_id, modulo, estado) select c.id, m, 'ligado' from unnest(case c.slug when 'ex-maresia' then '{sessoes_fisio}' when 'ex-varanda' then '{sessoes_fisio,nota_sigilosa}' when 'ex-serena' then '{nutricao}' else '{}' end::text[]) m on conflict do nothing;
    if c.slug in ('ex-maresia', 'ex-varanda', 'ex-aurora') then
      insert into recursos_pedidos (clinica_id, modulo, quem, em) select c.id, case c.slug when 'ex-aurora' then 'consulta_falada' else 'repasses' end, quem, now() - interval '1 day' * n / 3 from ex where slug = c.slug on conflict do nothing;
    end if;
    insert into usuarios (clinica_id, id, nome, email, cargo, senha_hash)
      select c.id, md5(c.slug || g)::uuid, case g when 1 then e.quem else 'Pessoa ' || g || ' da ' || e.nome end, 'p' || g || '@' || c.slug || '.exemplo',
             (case g when 1 then 'Gerencia' when 2 then 'Recepcao' else 'Profissional' end), (select senha_hash from plataforma_usuarios limit 1)
      from ex e, generate_series(1, case e.plano when 'essencial' then 3 when 'rede' then 14 else 21 end - e.n::int % 3) g where e.slug = c.slug on conflict do nothing;
    insert into sessoes (clinica_id, token_hash, usuario_id, vista_em, expira_em)
      select c.id, sha256(u.id::text::bytea), u.id, now() - case c.slug when 'ex-farol' then interval '40 days' when 'ex-varanda' then interval '6 days' else interval '1 hour' end, now() + interval '1 day' from usuarios u where u.clinica_id = c.id and c.slug <> 'ex-serena' on conflict do nothing;
    insert into plataforma_uso_dias select c.id, current_date - d, u.id from generate_series(0, 74) d, usuarios u
      where u.clinica_id = c.id and not (c.slug = 'ex-varanda' and d < 6) and random() + 0 * length(u.nome) + d * 0.002 < case when c.slug in ('ex-farol', 'ex-serena') then 0.05 when extract(isodow from current_date - d) > 5 then 0.12 else 0.7 end on conflict do nothing;
  end loop;
end $$;

-- Um dia de trabalho: enche de manhã, cai no almoço, cala de madrugada. Às nove e meia uma versão nova traz falhas.
insert into plataforma_pulsos (servidor, minuto, versao, pedidos, falhas, recusas, lentos, p95_ms, banco_ms, telas, vagas_livres, conexoes, conexoes_livres, memoria_mb)
select s, m, case when m > now() - interval '5 hours' then 'b7d21fe' else '6ddea33' end, pedidos, case when m between now() - interval '5 hours' and now() - interval '4 hours 35 minutes' then (pedidos * random() * 0.12)::int else 0 end, 0, 0,
       (14 + random() * 12 + pedidos / 25)::int, (1 + random() * 2)::int, (pedidos / 9)::int, 256, 6, 14, (118 + random() * 9)::int
from (values ('silvea1'), ('silvea2')) v(s), generate_series(date_trunc('minute', now() - interval '24 hours'), date_trunc('minute', now()), interval '1 minute') m,
  lateral (select greatest(0, (260 * greatest(0.012, exp(-power(h - 10, 2) / 6) + 0.9 * exp(-power(h - 15.5, 2) / 7)) * (0.75 + random() * 0.5)))::int pedidos from (select extract(hour from m at time zone 'America/Sao_Paulo') + extract(minute from m) / 60.0 h) t) p
on conflict do nothing;
insert into plataforma_falhas (hora, rota, quantas, ultima) values
  (date_trunc('hour', now() - interval '5 hours'), 'GET /exames/linha/{paciente}', 41, now() - interval '4 hours 36 minutes'),
  (date_trunc('hour', now() - interval '5 hours'), 'POST /estoque/{id}/saida', 3, now() - interval '4 hours 40 minutes') on conflict do nothing;
insert into plataforma_uso_horas (clinica_id, hora, pedidos, falhas)
select id, h, (random() * 900)::int, case when slug = 'ex-cais' and h > now() - interval '6 hours' and h < now() - interval '4 hours' then 19 else 0 end from ex, generate_series(date_trunc('hour', now() - interval '20 hours'), date_trunc('hour', now()), interval '1 hour') h where slug not in ('ex-farol', 'ex-serena') and random() < 0.6 on conflict do nothing;
insert into plataforma_marcas (nome, quando, certo, detalhe, numero) values
  ('copia', now() - interval '9 hours', true, 'diff', null), ('prova', now() - interval '2 days', true, null, null), ('vigia', now() - interval '3 minutes', true, null, 41), ('troca', now() - interval '5 hours', true, 'Subiu b7d21fe', null) on conflict do nothing;
-- A equipe Silvea, com um papel de cada.
insert into plataforma_usuarios (id, nome, email, senha_hash, papel)
select md5('silvea/' || email)::uuid, nome, email || '@silvea.exemplo', (select senha_hash from plataforma_usuarios where email = 'equipe@silvea.exemplo'), papel
from (values ('lia', 'Lia Prado', 'operacao'), ('rafa', 'Rafael Nogueira', 'atendimento'), ('ines', 'Inês Couto', 'financeiro'), ('auditor', 'Auditoria externa', 'leitura')) v(email, nome, papel)
on conflict do nothing;

-- Erros: o mesmo defeito é uma linha. `t` diz a forma da curva.
create temp table er on commit drop as select md5('erro/' || k)::uuid id, * from (values
  ('exame', 'servidor', 'Banco: a consulta demorou demais e parou, código "57014"', 'GET /exames/linha/{paciente}', 'linha.rs:88:9', 'b7d21fe', 'aberto', 41, 5.0, 4.6),
  ('estoque', 'servidor', 'Banco: duas gravações se travaram, código "40P01", tabela estoque_lotes', 'POST /estoque/{id}/saida', 'estoque.rs:214:9', '6ddea33', 'aberto', 17, 150.0, 4.7),
  ('grade', 'tela', 'TypeError: Cannot read properties of undefined (reading …)', '/agenda', 'Grade.svelte:112:7
Agenda.svelte:58:7', '6ddea33', 'aberto', 126, 96.0, 0.3),
  ('ditado', 'tela', 'NotAllowedError', '/atendimento/{id}', 'ditado.ts:41:7', '5c01b9a', 'ignorado', 233, 300.0, 1.2),
  ('resumo', 'tarefa', 'error sending request: connection closed before message completed', 'Mandar resumo do dia', null, '5c01b9a', 'aberto', 9, 220.0, 11.0),
  ('recibo', 'servidor', 'pagina sem fonte carregada', 'GET /recibos/{id}/pdf', 'pagina.rs:61:9', '5c01b9a', 'resolvido', 62, 310.0, 60.0),
  ('mapa', 'tela', 'RangeError: Invalid typed array length: …', '/atendimento/{id}', 'malha.ts:29:7', '6ddea33', 'aberto', 8, 70.0, 2.4)
) v(k, origem, titulo, onde, pilha, versao, estado, vezes, de_h, ate_h);
insert into plataforma_erros (id, impressao, origem, titulo, onde, pilha, primeira, ultima, vezes, versao_primeira, versao_ultima, estado, resolvido_em, resolvido_na, voltou_em, dono_id)
select id, sha256(k::bytea), origem, titulo, onde, pilha, now() - de_h * interval '1 hour', now() - ate_h * interval '1 hour', vezes, versao, case when ate_h < 5 then 'b7d21fe' else '6ddea33' end, estado,
  case estado when 'resolvido' then now() - interval '58 hours' end, null, case k when 'estoque' then now() - interval '4 hours 42 minutes' end, case when k in ('estoque', 'recibo') then md5('silvea/lia')::uuid end from er on conflict do nothing;
insert into plataforma_erros_horas (erro_id, hora, vezes)
select id, date_trunc('hour', now() - h * interval '1 hour'), greatest(1, round(vezes / greatest(1, least(60, de_h - ate_h)) * (0.4 + random() * 1.3)))::int from er, generate_series(1, 330) h
where h between ate_h and de_h and (de_h - ate_h < 6 or random() + 0 * h < 0.35) on conflict do nothing;

-- Os pedidos que ficaram escritos, com o nível que cada um ganhou.
insert into plataforma_registros (id, em, nivel, servidor, versao, metodo, rota, status, ms, codigo, texto, clinica_id, aparelho, origem, erro_id)
select md5('reg/' || g || random())::uuid, em, nivel, 'silvea' || 1 + (random() * 1)::int, case when em > now() - interval '5 hours' then 'b7d21fe' else '6ddea33' end, metodo, rota, status,
  (case nivel when 'lento' then 1700 + random() * 2600 when 'erro' then 900 + random() * 4200 when 'recusado' then 3 + random() * 9 else 9 + random() * 55 end)::int, codigo, texto,
  case when rota = '/entrar' then null else (select id from ex where n = 1 + (g * 7) % 8) end, (array['Chrome 143, Windows','Chrome 143, Windows','Chrome 143, Android','Safari 19, iPhone','Edge 143, Windows','Firefox 146, Linux'])[1 + (random() * 5)::int],
  case when rota = '/entrar' then '203.0.113.0' end, null
from (select g, now() - power(random(), 1.15) * interval '24 hours' em, 1 + (random() * 13)::int k from generate_series(1, 520) g) g,
  lateral (select * from (values
    (1, 'normal', 'GET', '/agenda', 200, null, null), (2, 'normal', 'GET', '/hoje', 200, null, null), (3, 'normal', 'POST', '/agendamentos', 201, null, null), (4, 'normal', 'GET', '/pacientes/{id}', 200, null, null),
    (5, 'normal', 'PATCH', '/atendimentos/{id}/rascunho', 200, null, null), (6, 'normal', 'GET', '/pacientes', 200, null, null), (7, 'normal', 'GET', '/estoque', 200, null, null),
    (8, 'lento', 'GET', '/relatorios/{id}', 200, null, null), (9, 'lento', 'POST', '/documentos/{id}/pdf', 200, null, null), (10, 'recusado', 'POST', '/entrar', 401, 'senha_errada', 'E-mail ou senha não conferem.'),
    (11, 'aviso', 'PATCH', '/agendamentos/{id}', 409, 'horario_ocupado', 'Esse horário acabou de ser marcado.'), (12, 'normal', 'GET', '/caixa', 200, null, null), (13, 'recusado', 'GET', '/relatorios/{id}', 403, 'sem_acesso', 'Seu cargo não abre isto.'), (14, 'aviso', 'POST', '/pacientes', 422, 'cpf_invalido', 'Esse CPF não existe.')
  ) t(k, nivel, metodo, rota, status, codigo, texto) where t.k = g.k) t on conflict do nothing;
insert into plataforma_registros (id, em, nivel, servidor, versao, metodo, rota, status, ms, codigo, texto, clinica_id, aparelho, erro_id)
select md5('regerro/' || e.k || g)::uuid, now() - (e.ate_h + random() * (least(e.de_h, 23) - e.ate_h)) * interval '1 hour', 'erro', 'silvea' || 1 + (random() * 1)::int, 'b7d21fe', case when e.origem = 'tela' then 'TELA' else split_part(e.onde, ' ', 1) end,
  case when e.origem = 'tela' then e.onde else split_part(e.onde, ' ', 2) end, case when e.origem = 'tela' then 0 else 500 end, (900 + random() * 4200)::int * (e.origem <> 'tela')::int, 'interno', e.titulo, (select id from ex where n = 1 + (g * 3) % 8), (array['Chrome 143, Windows','Safari 19, iPhone','Chrome 143, Android'])[1 + g % 3], e.id
from er e, generate_series(1, 14) g where e.origem <> 'tarefa' and e.k <> 'recibo' on conflict do nothing;
-- O total do erro é a soma das horas, e as clínicas são as dos registros: as contas da tela batem.
update plataforma_erros e set vezes = t.n from (select erro_id, sum(vezes)::int n from plataforma_erros_horas group by 1) t where t.erro_id = e.id and e.id in (select id from er);
insert into plataforma_erros_clinicas (erro_id, clinica_id, vezes, ultima)
select r.erro_id, r.clinica_id, greatest(1, round(count(*) * e.vezes / sum(count(*)) over (partition by r.erro_id)))::int, max(r.em) from plataforma_registros r join plataforma_erros e on e.id = r.erro_id
where r.erro_id in (select id from er) and r.clinica_id is not null group by r.erro_id, r.clinica_id, e.vezes on conflict do nothing;

-- Oito dias de cada caminho, para comparar com a semana passada.
insert into plataforma_rotas_horas (hora, rota, pedidos, falhas, recusados, soma_ms, faixas)
select h, rota, n, case when rota = 'GET /exames/linha/{paciente}' and h between now() - interval '6 hours' and now() - interval '4 hours' then 20 else 0 end, case rota when 'POST /entrar' then (n * 0.14)::int else (n * 0.004)::int end, n * meio,
  array[(n * p[1])::int, (n * p[2])::int, (n * p[3])::int, (n * p[4])::int, (n * p[5])::int, (n * p[6])::int, (n * p[7])::int, (n * p[8])::int, (n * p[9])::int, 0, 0]
from (values ('GET /agenda', 900, 9, '{.2,.5,.22,.06,.02,0,0,0,0}'::float8[]), ('GET /hoje', 520, 14, '{.05,.4,.4,.1,.04,.01,0,0,0}'), ('GET /pacientes', 610, 8, '{.3,.5,.15,.05,0,0,0,0,0}'), ('GET /pacientes/{id}', 430, 12, '{.1,.5,.3,.08,.02,0,0,0,0}'),
  ('POST /agendamentos', 160, 21, '{0,.2,.5,.2,.08,.02,0,0,0}'), ('PATCH /atendimentos/{id}/rascunho', 700, 7, '{.4,.45,.1,.05,0,0,0,0,0}'), ('GET /exames/linha/{paciente}', 90, 310, '{0,0,.05,.1,.2,.25,.2,.12,.08}'), ('GET /relatorios/{id}', 34, 640, '{0,0,0,.05,.1,.2,.3,.2,.15}'),
  ('POST /documentos/{id}/pdf', 48, 420, '{0,0,0,.05,.15,.3,.3,.15,.05}'), ('POST /estoque/{id}/saida', 60, 18, '{.05,.35,.4,.15,.05,0,0,0,0}'), ('GET /caixa', 120, 16, '{.05,.4,.4,.1,.05,0,0,0,0}'), ('POST /entrar', 40, 96, '{0,0,0,.2,.6,.2,0,0,0}')) r(rota, base, meio, p),
  generate_series(date_trunc('hour', now() - interval '8 days'), date_trunc('hour', now()), interval '1 hour') h,
  lateral (select greatest(1, base * exp(-power(extract(hour from h at time zone 'America/Sao_Paulo') - 13, 2) / 14) * (0.8 + random() * 0.4))::int n) m on conflict do nothing;
-- Três meses fechados. Dois dias ruins, para a conta da folga ter o que contar.
insert into plataforma_dias (dia, pedidos, falhas, recusas, p95_ms, no_ar, esperados, banco_mb)
select current_date - d, p, case d when 12 then p / 900 when 41 then p / 140 when 63 then p / 300 else (random() * 5)::int end, case d when 41 then 380 else 0 end, (24 + random() * 14 + case d when 41 then 420 else 0 end)::int, case d when 41 then 1413 when 12 then 1436 else 1440 end, 1440, 880 - d * 4
from (select d, (case when extract(isodow from current_date - d) > 5 then 30000 else 190000 end * (1 - d * 0.004) * (0.9 + random() * 0.2))::int p from generate_series(1, 89) d) x on conflict do nothing;
insert into plataforma_tarefas (nome, servidor, ultima, certo, ms, cada_s, falhas) values
  ('Mandar resumo do dia', 'silvea1', now() - interval '11 minutes', false, 5012, 900, 2), ('Mandar nota ao governo', 'silvea1', now() - interval '2 minutes', true, 310, 300, 0) on conflict do nothing;

-- Dois incidentes que já fecharam, contados para as clínicas.
insert into plataforma_incidentes (id, regra, chave, nivel, titulo, texto, abriu_em, visto_em, fechou_em, assumido_em, assumido_por, publico, versao) values
  (md5('inc/exames')::uuid, 'falhas', '', 'mal', 'Linha do tempo dos exames fora do ar', 'A versão b7d21fe pedia exames demais de uma vez, e o banco desistia.', now() - interval '5 hours', now() - interval '4 hours 35 minutes', now() - interval '4 hours 30 minutes', now() - interval '4 hours 56 minutes', md5('silvea/lia')::uuid, true, 4),
  (md5('inc/lento')::uuid, 'lentidao', '', 'olhar', 'Sistema lento de manhã', 'Um relatório de seis meses segurou o banco.', now() - interval '41 days', now() - interval '41 days' + interval '27 minutes', now() - interval '41 days' + interval '30 minutes', now() - interval '41 days' + interval '6 minutes', md5('silvea/lia')::uuid, true, 3) on conflict do nothing;
insert into plataforma_incidentes_notas (id, incidente_id, quando, usuario_id, situacao, texto, publico) values
  (md5('nota/1')::uuid, md5('inc/exames')::uuid, now() - interval '4 hours 54 minutes', md5('silvea/lia')::uuid, 'investigando', 'A linha do tempo dos exames não abre em algumas clínicas. O resto do sistema segue normal.', true),
  (md5('nota/2')::uuid, md5('inc/exames')::uuid, now() - interval '4 hours 46 minutes', md5('silvea/lia')::uuid, 'identificado', 'Falta um índice na busca por paciente. Recurso parado enquanto sobe.', false),
  (md5('nota/3')::uuid, md5('inc/exames')::uuid, now() - interval '4 hours 30 minutes', md5('silvea/lia')::uuid, 'resolvido', 'Os exames voltaram a abrir. Nenhum resultado se perdeu.', true) on conflict do nothing;
insert into plataforma_chaves (id, nome, resumo, comeco, alcance, criada_por, criada_em, expira_em, usada_em, usos)
select md5('chave/' || nome)::uuid, nome, sha256(('exemplo/' || nome)::bytea), 'slv_ex' || n, alcance, (select id from plataforma_usuarios where email = 'equipe@silvea.exemplo'), now() - n * interval '20 days', now() + dias * interval '1 day', now() - n * interval '3 minutes', usos
from (values (1, 'Painel da operação', '{metricas}'::text[], 340, 28400), (2, 'Cofre da auditoria', '{auditoria}', 11, 1730)) v(n, nome, alcance, dias, usos) on conflict do nothing;
insert into plataforma_historico (id, quando, usuario_id, acao, clinica_id, detalhe, origem, aparelho)
select md5('hist/' || i)::uuid, now() - h * interval '1 hour', case quem when 'equipe' then (select id from plataforma_usuarios where email = 'equipe@silvea.exemplo') else md5('silvea/' || quem)::uuid end, acao, case when slug <> '' then md5('ex/' || slug)::uuid end, d::jsonb, '203.0.113.0', 'Chrome 143, Windows'
from (values
  (1, 71.0, 'equipe', 'entrou', '', '{}'), (2, 70.6, 'equipe', 'mudou_papel', '', '{"nome":"Lia Prado","de":"leitura","para":"operacao"}'), (3, 58.0, 'lia', 'resolveu_erro', '', '{"titulo":"pagina sem fonte carregada","na_proxima":false}'),
  (4, 50.2, 'rafa', 'anotou', 'ex-pequi', '{"texto":"Vão trocar o cartão na segunda."}'), (5, 27.0, 'ines', 'exportou', '', '{"o_que":"uso","linhas":12}'), (6, 26.4, 'lia', 'mudou_regra', '', '{"nome":"Sistema lento","ligada":null,"limite":1200,"unidade":"ms"}'),
  (7, 4.93, 'lia', 'assumiu_incidente', '', '{"titulo":"Linha do tempo dos exames fora do ar"}'), (8, 4.9, 'lia', 'publicou_incidente', '', '{"titulo":"Linha do tempo dos exames fora do ar"}'), (9, 3.1, 'lia', 'assumiu_erro', '', '{"titulo":"Banco: duas gravações se travaram, código \"40P01\", tabela estoque_lotes"}'), (10, 1.4, 'rafa', 'entrou', '', '{}')
) v(i, h, quem, acao, slug, d) where not exists (select 1 from plataforma_historico where id = md5('hist/1')::uuid) order by i;
commit;

-- A Silvea como empresa: receita, gastos, ajuda, chegada, limites e avisos. Todo valor daqui é de exemplo.
begin;
create temp table quem on commit drop as select s, coalesce((select id from plataforma_usuarios where id = md5('silvea/' || s)::uuid),
  (select id from plataforma_usuarios where email = 'equipe@silvea.exemplo')) id from unnest('{lia,rafa,ines}'::text[]) s;

-- Doze meses de receita. O gatilho só sabe escrever hoje: aqui a história das dez é contada no dia em que foi.
update contratos set desconto = 3000, desconto_ate = current_date + 40, desconto_motivo = 'Exemplo: três meses para começar'
 where clinica_id = md5('ex/ex-varanda')::uuid and desconto is null;
alter table plataforma_receita disable trigger plataforma_receita_fixa;
delete from plataforma_receita r using clinicas c where c.id = r.clinica_id and c.slug like 'ex-%';
insert into plataforma_receita (clinica_id, quando, tipo, contava, conta, de, para, cheio, desconto_ate, motivo, deduzido, anotado_em)
select clinica_id, em, tipo, contava, conta, case when not contava then 0 when antes_ate < em::date then antes_cheio else antes_para end,
       case when conta then cheio - tira else 0 end, case when conta then cheio else 0 end, case when conta and tira > 0 then ate end, motivo, false, em
from (select x.*, lag(conta, 1, false) over w as contava, lag(cheio) over w as antes_cheio, lag(cheio - tira) over w as antes_para,
        lag(case when tira > 0 then ate end) over w as antes_ate
  from (select k.clinica_id, (current_date - dias)::timestamp + interval '15 hours' as em, tipo, tipo not in ('suspendeu', 'saiu') as conta,
          round(p.preco * parte)::bigint as cheio, round(p.preco * tira)::bigint as tira, current_date - ate as ate, motivo
    from (values
      ('ex-cais', 700, 'entrou', .67, 0, null, 'Contrato novo'), ('ex-cais', 150, 'mudou', 1, 0, null, 'Do plano Clínica para o Rede'),
      ('ex-horizonte', 610, 'entrou', 1, .2, 245, 'Primeiro ano com desconto'),
      ('ex-farol', 500, 'entrou', 1, 0, null, 'Contrato novo'), ('ex-farol', 62, 'suspendeu', 0, 0, null, 'Três mensalidades em aberto'),
      ('ex-ipe', 420, 'entrou', 1, 0, null, 'Contrato novo'), ('ex-ipe', least(4, extract(day from current_date)::int - 1), 'mudou', .75, 0, null, 'Valor combinado'),
      ('ex-jatoba', 340, 'entrou', 1, .3, 250, 'Três meses para começar'),
      ('ex-maresia', 300, 'entrou', 1, 0, null, 'Contrato novo'), ('ex-maresia', 170, 'suspendeu', 0, 0, null, 'Reforma da sala'), ('ex-maresia', 118, 'voltou', 1, 0, null, 'Ficou ativa'),
      ('ex-aurora', 260, 'entrou', .5, 0, null, 'Contrato novo'), ('ex-aurora', least(9, extract(day from current_date)::int - 1), 'mudou', 1, 0, null, 'Do plano Essencial para o Clínica'),
      ('ex-pequi', 190, 'entrou', 1, 0, null, 'Contrato novo'), ('ex-varanda', 80, 'entrou', 1, .3, -40, 'Três meses para começar')
    ) v(slug, dias, tipo, parte, tira, ate, motivo) join contratos k on k.clinica_id = md5('ex/' || v.slug)::uuid join planos p on p.id = k.plano_id) x
  window w as (partition by clinica_id order by em)) y order by em;
alter table plataforma_receita enable trigger plataforma_receita_fixa;
-- A história precisa terminar no contrato de hoje. Se alguém mudar as dez clínicas acima, isto avisa.
do $$ declare t text; begin
  select string_agg(c.slug, ', ') into t from contratos k join clinicas c on c.id = k.clinica_id join planos p on p.id = k.plano_id
   where c.slug like 'ex-%' and receita_vale(c.id, current_date) is distinct from
     case when k.situacao in ('ativa', 'atencao') then coalesce(k.valor, p.preco) - coalesce(k.desconto, 0) end;
  if t is not null then raise exception 'receita de exemplo fora do contrato: %', t; end if;
end $$;

insert into plataforma_gastos (id, nome, valor, tipo, mes, todo_mes, ate, criado_por)
select md5('gasto/' || nome)::uuid, nome, valor, tipo, (date_trunc('month', current_date) - make_interval(months => de))::date, todo, (date_trunc('month', current_date) - make_interval(months => ate))::date, (select id from quem where s = 'ines')
from (values ('Exemplo: máquinas', 18000, 'servidor', 11, true, 5), ('Exemplo: máquinas, com a reserva', 29000, 'servidor', 4, true, null), ('Exemplo: depósito das cópias', 4000, 'servidor', 8, true, null),
  ('Exemplo: ferramentas da equipe', 6500, 'ferramenta', 11, true, null), ('Exemplo: atendimento de meio período', 60000, 'gente', 6, true, null), ('Exemplo: imposto do mês', 7200, 'imposto', 11, true, null),
  ('Exemplo: evento de clínicas', 35000, 'venda', 3, false, null), ('Exemplo: análise da marca', 28000, 'outro', 1, false, null)) v(nome, valor, tipo, de, todo, ate)
on conflict do nothing;

-- Mais duas que estão chegando, para cada etapa ter alguém.
insert into clinicas (id, slug, nome) values (md5('ex/ex-arara')::uuid, 'ex-arara', 'Arara Otorrino'), (md5('ex/ex-lagoa')::uuid, 'ex-lagoa', 'Lagoa Reumato') on conflict do nothing;
insert into clinica_areas (clinica_id, areas) values (md5('ex/ex-arara')::uuid, '{medica}'), (md5('ex/ex-lagoa')::uuid, '{medica}') on conflict do nothing;
insert into contratos (clinica_id, plano_id, situacao, passo, area, responsavel, desde, dia_vence, telefone, email) values
  (md5('ex/ex-arara')::uuid, 'clinica', 'implantacao', 1, null, 'Dalva Pires', current_date - 2, 10, '11900000011', 'contato@ex-arara.exemplo'),
  (md5('ex/ex-lagoa')::uuid, 'essencial', 'implantacao', 5, 'Reumatologia', 'Tadeu Rios', current_date - 33, 5, '11900000012', 'contato@ex-lagoa.exemplo') on conflict do nothing;
update contratos k set passo_desde = now() - v.dias * interval '1 day', cuida_id = (select id from quem where s = v.quem)
from (values ('ex-arara', 2, null), ('ex-serena', 8, 'rafa'), ('ex-lagoa', 3, 'rafa')) v(slug, dias, quem) where k.clinica_id = md5('ex/' || v.slug)::uuid;

-- Pedidos de ajuda: um parado, um fora do prazo, um esperando a clínica, dois resolvidos.
create temp table pede on commit drop as select md5('ajuda/' || i)::uuid id, md5('ex/' || slug)::uuid clinica_id, u.id usuario_id, u.nome quem, v.*
from (values
  (1, 'ex-cais', 'Fechamento do mês não bate', 'O repasse do mês passado mostra um valor e a planilha mostra outro.', 'resolvido', 'alta', 'repasse', 190, 2.0, 5, 'Eram dois horários marcados depois do fechamento. Reabrimos o mês e agora bate.'),
  (2, 'ex-jatoba', 'Como trocar a cor da pasta', 'Queria outra cor para a agenda de um médico.', 'resolvido', 'normal', 'ajustes', 140, 5.5, 4, 'Fica em Ajustes, Quem atende. Mudou, vale na hora para todos.'),
  (3, 'ex-aurora', 'Impressora corta a última linha', 'A receita sai sem o rodapé na folha pequena.', 'espera_clinica', 'normal', 'documentos', 27, 3.0, null, 'Pode mandar uma foto da folha, sem dado de paciente?'),
  (4, 'ex-pequi', 'Lembrete não saiu ontem', 'As mensagens da tarde ficaram aprovadas e não saíram.', 'andando', 'alta', 'mensagens', 6, null, null, null),
  (5, 'ex-horizonte', 'Agenda não abre na recepção', 'A tela fica em branco nos dois computadores da frente.', 'novo', 'parou', 'agenda', .4, null, null, null),
  (6, 'ex-ipe', 'Importar pacientes do outro sistema', 'Tenho a planilha pronta. Quem pode olhar comigo?', 'novo', 'normal', 'importar', 3, null, null, null)
) v(i, slug, assunto, texto, situacao, prioridade, tela, horas, respondeu_h, nota, resposta)
cross join lateral (select id, nome from usuarios where clinica_id = md5('ex/' || v.slug)::uuid order by (cargo = 'Gerencia') desc, id limit 1) u;
insert into ajuda_chamados (clinica_id, id, usuario_id, quem, assunto, situacao, prioridade, dono_id, tela, criado_em, mexeu_em, respondido_em, resolvido_em, prazo_em, nota)
select clinica_id, id, usuario_id, quem, assunto, situacao, prioridade, case when situacao <> 'novo' then (select id from quem where s = 'rafa') end, tela, now() - horas * interval '1 hour',
  now() - (horas - coalesce(respondeu_h, 0)) * interval '1 hour', now() - (horas - respondeu_h) * interval '1 hour', case when situacao = 'resolvido' then now() - (horas - respondeu_h - 1) * interval '1 hour' end,
  case when situacao in ('novo', 'andando') then now() - horas * interval '1 hour' + case prioridade when 'parou' then interval '1 hour' when 'alta' then interval '4 hours' else interval '1 day' end end, nota
from pede order by i on conflict do nothing;
insert into ajuda_mensagens (clinica_id, id, chamado_id, quando, de, quem, texto)
select clinica_id, md5('fala/' || i)::uuid, id, now() - horas * interval '1 hour', 'clinica', quem, texto from pede
union all select clinica_id, md5('volta/' || i)::uuid, id, now() - (horas - respondeu_h) * interval '1 hour', 'silvea', 'Rafael Nogueira', resposta from pede where resposta is not null
union all select clinica_id, md5('nota/' || i)::uuid, id, now() - (horas - 1) * interval '1 hour', 'nota', 'Lia Prado', 'A fila ficou parada das 14 às 15. Já anda.' from pede where i = 4
on conflict do nothing;

insert into plataforma_afazeres (id, texto, clinica_id, para_id, ate, criado_por, criado_em, feito_em, feito_por)
select md5('tarefa/' || i)::uuid, texto, case when slug <> '' then md5('ex/' || slug)::uuid end, (select id from quem where s = para), current_date + dia, (select id from quem where s = 'lia'), now() - interval '3 days', case when feita then now() - interval '5 hours' end, case when feita then (select id from quem where s = para) end
from (values (1, 'Ligar para combinar as mensalidades abertas', 'ex-farol', 'ines', 0, false), (2, 'Ajudar a trazer a planilha de pacientes', 'ex-serena', 'rafa', 1, false), (3, 'Conferir se a cópia volta inteira', '', 'lia', 4, false),
  (4, 'Mostrar o relatório de faltas', 'ex-varanda', 'rafa', null, false), (5, 'Explicar o plano novo', 'ex-aurora', 'rafa', -1, true)) v(i, texto, slug, para, dia, feita) on conflict do nothing;
insert into plataforma_saude_dias (clinica_id, dia, pontos)
select md5('ex/' || slug)::uuid, current_date - d, greatest(0, least(100, agora + round((antes - agora) * d / 45.0)::int + (d % 3) - 1)) from generate_series(1, 45) d,
  (values ('ex-ipe', 88, 92), ('ex-maresia', 60, 78), ('ex-horizonte', 90, 85), ('ex-pequi', 74, 55), ('ex-aurora', 80, 88), ('ex-varanda', 70, 62), ('ex-cais', 93, 94), ('ex-jatoba', 86, 84)) v(slug, antes, agora) on conflict do nothing;

-- Tetos perto do fim, e um combinado à parte.
insert into limites_usos (clinica_id, recurso, dia, quantos) values (md5('ex/ex-cais')::uuid, 'chamadas_dia', current_date, 1790) on conflict do nothing;
insert into limites_clinica (clinica_id, limites) values
  (md5('ex/ex-horizonte')::uuid, jsonb_build_object('pessoas', jsonb_build_object('teto', 16, 'ate', null, 'motivo', 'Exemplo: começou menor'))),
  (md5('ex/ex-cais')::uuid, jsonb_build_object('chamadas_dia', jsonb_build_object('teto', 2000, 'ate', current_date + 60, 'motivo', 'Exemplo: troca do sistema de senhas'))) on conflict do nothing;

-- A máquina, como os scripts da entrega contariam.
insert into plataforma_maquina (nome, numero, detalhe) values ('disco_usado_mb', 41000, 'Exemplo'), ('disco_total_mb', 160000, 'Exemplo') on conflict do nothing;

-- Avisos para outros sistemas. O endereço e o segredo não abrem: nada disto sai daqui.
insert into ligacoes_avisos (clinica_id, id, nome, endereco, dica, eventos, segredo, ativo, falhando_desde, desligado_porque, criado_por)
select md5('ex/' || slug)::uuid, md5('aviso/' || slug)::uuid, 'Exemplo', '\x00', 'https://' || slug || '.exemplo/...', '{horario.marcado,pagamento.recebido}', '\x00', ativo, falha, porque,
  (select id from usuarios where clinica_id = md5('ex/' || slug)::uuid order by id limit 1)
from (values ('ex-cais', true, null::timestamptz, null), ('ex-horizonte', true, now() - interval '7 hours', null), ('ex-jatoba', false, now() - interval '6 days', 'Cinco dias só com falha')) v(slug, ativo, falha, porque) on conflict do nothing;
insert into ligacoes_entregas (clinica_id, id, aviso_id, tipo, alvo_id, dados, aconteceu_em, situacao, tentativa, proxima_em, saiu_em, status, ms, erro, terminou_em)
select md5('ex/' || slug)::uuid, md5('entrega/' || slug || i)::uuid, md5('aviso/' || slug)::uuid, case i % 3 when 0 then 'pagamento.recebido' else 'horario.marcado' end, md5('alvo/' || slug || i)::uuid, '{}',
  t, sit, case sit when 'certa' then 1 when 'espera' then 3 else 8 end, case when sit = 'espera' then now() + interval '2 days' end, t, case sit when 'certa' then 200 else 503 end, case sit when 'certa' then 90 + i * 7 % 160 else 10000 end,
  case when sit <> 'certa' then 'O outro lado respondeu 503' end, case when sit <> 'espera' then t + interval '1 second' end
from (select s as slug, i, now() - i * interval '37 minutes' as t, case when s = 'ex-cais' then case when i = 9 then 'errada' else 'certa' end when s = 'ex-horizonte' and i < 11 then 'espera' when s = 'ex-jatoba' then 'errada' else 'certa' end as sit
  from unnest('{ex-cais,ex-horizonte,ex-jatoba}'::text[]) s, generate_series(1, 30) i) x on conflict do nothing;
insert into ligacoes_contas (clinica_id, ligacao, hora, certas, erradas, ultima_em, ultima_certa, ultimo_erro)
select clinica_id, 'avisos', date_trunc('hour', aconteceu_em), count(*) filter (where situacao = 'certa'), count(*) filter (where situacao <> 'certa'), max(aconteceu_em),
  (array_agg(situacao = 'certa' order by aconteceu_em desc))[1], max(erro) from ligacoes_entregas where clinica_id in (select id from clinicas where slug like 'ex-%') group by 1, 3 on conflict do nothing;
commit;
