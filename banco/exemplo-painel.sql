-- Um dia de vida para o painel da Silvea: mais dez clínicas fictícias, mensalidades, recursos em cada estado e
-- 24 horas de movimento, erros, registros, incidentes e três meses de disponibilidade. Só para desenvolver. Rode depois de exemplo.sql, com o papel que é dono do banco.
do $$ begin
  if exists (select 1 from clinicas where slug not in ('lumiar', 'aroeira') and slug not like 'ex-%') then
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
insert into contratos (clinica_id, plano_id, situacao, passo, area, responsavel, desde, dia_vence, telefone, email, aviso)
select id, plano, situacao, passo, area, quem, current_date - casa, dia, '1190000' || lpad(n::text, 4, '0'), 'contato@' || slug || '.exemplo',
       case situacao when 'atencao' then 'Cartão recusado duas vezes' when 'suspensa' then 'Três mensalidades em aberto' end from ex on conflict do nothing;
update contratos set telefone = '11900000100', email = 'sofia@lumiar.exemplo' where clinica_id = md5('lumiar')::uuid and telefone is null;
update contratos set valor = 15000 where clinica_id = md5('ex/ex-ipe')::uuid;

-- Seis meses de mensalidade. No mês de agora, quem vence depois ainda está em aberto.
insert into plataforma_faturas (clinica_id, mes, situacao, valor, em, como)
select c.clinica_id, m::date, case when random() < 0.04 then 'perdoada' else 'paga' end, coalesce(c.valor, p.preco), least(current_date, m::date + c.dia_vence - 1 + (random() * 3)::int), (array['Pix','Pix','Boleto','Cartão'])[1 + (random() * 3)::int]
from contratos c join planos p on p.id = c.plano_id, generate_series(date_trunc('month', current_date) - interval '5 months', date_trunc('month', current_date), interval '1 month') m
where c.situacao in ('ativa', 'atencao', 'suspensa') and c.desde < m + interval '1 month'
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
