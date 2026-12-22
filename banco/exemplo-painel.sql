-- Um dia de vida para o painel da Silvea: mais dez clínicas fictícias, mensalidades, recursos em cada estado e
-- 24 horas de movimento. Só para desenvolver. Rode depois de exemplo.sql, com o papel que é dono do banco.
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
    insert into plataforma_uso_dias select c.id, current_date - d, u.id from generate_series(0, 13) d, usuarios u
      where u.clinica_id = c.id and not (c.slug = 'ex-varanda' and d < 6) and random() + 0 * length(u.nome) < case when c.slug in ('ex-farol', 'ex-serena') then 0.05 when extract(isodow from current_date - d) > 5 then 0.12 else 0.7 end on conflict do nothing;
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
  (date_trunc('hour', now() - interval '5 hours'), 'GET /api/v1/exames/linha/{paciente}', 41, now() - interval '4 hours 36 minutes'),
  (date_trunc('hour', now() - interval '5 hours'), 'POST /api/v1/estoque/{id}/saida', 3, now() - interval '4 hours 40 minutes') on conflict do nothing;
insert into plataforma_uso_horas (clinica_id, hora, pedidos, falhas)
select id, h, (random() * 900)::int, case when slug = 'ex-cais' and h > now() - interval '6 hours' and h < now() - interval '4 hours' then 19 else 0 end from ex, generate_series(date_trunc('hour', now() - interval '20 hours'), date_trunc('hour', now()), interval '1 hour') h where slug not in ('ex-farol', 'ex-serena') and random() < 0.6 on conflict do nothing;
insert into plataforma_marcas (nome, quando, certo, detalhe, numero) values
  ('copia', now() - interval '9 hours', true, 'diff', null), ('prova', now() - interval '2 days', true, null, null), ('vigia', now() - interval '3 minutes', true, null, 41), ('troca', now() - interval '5 hours', true, 'Subiu b7d21fe', null) on conflict do nothing;
commit;
