-- Uma clínica fictícia por profissão, cada uma com o sistema dela. Roda depois de `silvea migrar` (que põe o catálogo de
-- alimentos) e de `banco/exemplo.sql`. Rodar de novo não duplica: o passado fica, e a agenda de hoje nasce outra vez.
--   http://horta.localhost:8081     nutrição, sozinha: lia@horta.exemplo
--   http://vertice.localhost:8081   fisioterapia, fono e terapia ocupacional: caetano, nara, dora, ivo e berta
--   http://ipe.localhost:8081       psicologia, sozinha: inara@ipe.exemplo
--   http://alva.localhost:8081      estética e podologia: noemi, rita e caio
--   http://quintal.localhost:8081   veterinária: yara, ciro, teo e celia
-- A senha e o PIN são os mesmos de exemplo.sql. A anotação sigilosa não entra por aqui: o texto só fecha com o cofre do
-- servidor, então quem quiser ver uma escreve pela tela.
begin;
do $$ begin
  if not exists (select 1 from clinicas where id = md5('lumiar')::uuid) then raise exception 'rode exemplo.sql antes'; end if;
end $$;

create function pg_temp.hoje() returns date language sql stable as $$ select (now() at time zone 'America/Sao_Paulo')::date $$;
-- `ha` dias atrás, sem cair no fim de semana.
create function pg_temp.dia_util(ha int) returns date language sql stable as $$
  select d - greatest(0, extract(isodow from d)::int - 5) from (select pg_temp.hoje() - ha as d) x
$$;
create function pg_temp.as_horas(d date, h time) returns timestamptz language sql stable as $$ select (d + h) at time zone 'America/Sao_Paulo' $$;
-- O endereço de uma coisa da clínica da vez.
create function pg_temp.id(coisa text) returns uuid language sql stable as $$
  select md5((select slug from clinicas where id = clinica_atual()) || '/' || coisa)::uuid
$$;

-- A clínica, o contrato, o tipo de sistema com os módulos dele, os dias em que abre e os feriados.
create function pg_temp.casa(p_slug text, p_nome text, p_sub text, p_areas text[], p_jeito text, p_modulos text[], p_especialidade text, p_quem text, p_registro text, p_rua text, p_tel text)
returns void language plpgsql as $$
begin
  insert into clinicas (id, slug, nome) values (md5(p_slug)::uuid, p_slug, p_nome) on conflict do nothing;
  perform set_config('app.clinica', md5(p_slug)::uuid::text, true);
  update clinicas set subtitulo = p_sub, endereco = p_rua || ', Jardim Exemplo, São Paulo SP' where id = clinica_atual() and endereco is null;
  insert into clinica_ficha (clinica_id, telefone, email, cidade, uf, ibge, responsavel_nome, responsavel_registro)
    values (clinica_atual(), p_tel, 'contato@' || p_slug || '.exemplo', 'São Paulo', 'SP', '3550308', p_quem, p_registro) on conflict do nothing;
  insert into contratos (clinica_id, plano_id, situacao, passo, area, responsavel, desde) values (clinica_atual(), 'clinica', 'ativa', 5, p_especialidade, p_quem, pg_temp.hoje() - 90) on conflict do nothing;
  insert into clinica_areas (clinica_id, areas, jeito) values (clinica_atual(), p_areas, p_jeito) on conflict do nothing;
  insert into modulos_clinica (clinica_id, modulo, estado) select clinica_atual(), m, 'ligado' from unnest(p_modulos || '{modelos_especialidade}'::text[]) m on conflict do nothing;
  insert into horarios_clinica (clinica_id, dia, de_min, ate_min) select clinica_atual(), d, 480, 1140 from generate_series(1, 5) d on conflict do nothing;
  insert into feriados (clinica_id, dia, nome) select clinica_atual(), dia, nome from (values (date '2026-12-25', 'Natal'), (date '2027-01-01', 'Ano-novo')) x(dia, nome) on conflict do nothing;
  insert into motivos (clinica_id, id, uso, nome, ordem)
    select clinica_atual(), pg_temp.id('motivo/' || uso || nome), uso, nome, ordem
    from (values ('cancelamento', 'Desistiu', 1), ('cancelamento', 'Quer outro dia', 2), ('cancelamento', 'Quem atende não pode vir', 3),
                 ('falta', 'Não avisou', 1), ('falta', 'Avisou em cima da hora', 2)) x(uso, nome, ordem) on conflict do nothing;
end $$;
-- Uma pessoa da equipe. Com `curto`, ela também atende.
create function pg_temp.gente(k text, p_nome text, p_cargo text, p_curto text default null, p_conselho text default null, p_area text default null, p_sala text default null, p_ordem int default 1)
returns void language plpgsql as $$
begin
  insert into usuarios (clinica_id, id, nome, email, cargo, senha_hash, pin_hash)
    select clinica_atual(), pg_temp.id(k), p_nome, k || '@' || (select slug from clinicas where id = clinica_atual()) || '.exemplo', p_cargo, u.senha_hash, u.pin_hash
    from (select '$argon2id$v=19$m=19456,t=2,p=1$2wPFmDC9oOu13MzGf2/S1A$jsf85e+vG4RvWAWF3rjGf4/C2XcEUGwdSSMGR/kVQdk' as senha_hash,
                 '$argon2id$v=19$m=19456,t=2,p=1$mKRErtOrqV54Q/rpwCyZJw$TDQ9TIgrAyha1CSVP5JfKUAP+qNJ4HO1/oxXH5tj9jo' as pin_hash) u on conflict do nothing;
  if p_curto is null then return; end if;
  insert into salas (clinica_id, id, nome, ordem) values (clinica_atual(), pg_temp.id('sala/' || p_sala), p_sala, p_ordem) on conflict do nothing;
  insert into profissionais (clinica_id, id, usuario_id, nome, curto, conselho, area, sala_id, ordem)
    values (clinica_atual(), pg_temp.id('prof/' || k), pg_temp.id(k), p_nome, p_curto, p_conselho, p_area, pg_temp.id('sala/' || p_sala), p_ordem) on conflict do nothing;
  if p_conselho is not null then
    insert into profissionais_ficha (clinica_id, profissional_id, conselho, numero, uf)
      values (clinica_atual(), pg_temp.id('prof/' || k), split_part(p_conselho, ' ', 1), split_part(p_conselho, ' ', 2), split_part(p_conselho, ' ', 3)) on conflict do nothing;
  end if;
  insert into expedientes (clinica_id, id, profissional_id, dia, de_min, ate_min)
    select clinica_atual(), pg_temp.id('exp/' || k || d || de), pg_temp.id('prof/' || k), d, de, ate from generate_series(1, 5) d, (values (480, 720), (780, 1140)) h(de, ate) on conflict do nothing;
end $$;

create temp table tipo_de (casa text, ordem int, nome text, minutos int, preco int, volta int, online boolean, preparo text, quem text[]) on commit drop;
-- Quem é atendido: com quem, a hora de costume, de quantos em quantos dias, quantas vezes já veio e qual vez faltou.
create temp table pessoa_de (casa text, n int, nome text, anos int, sexo text, prof text, hora time, tipo text, passo int, vezes int, falta int) on commit drop;
create temp table hoje_de (casa text, k text, prof text, hora time, nome text, tipo text, situacao text, texto text) on commit drop;
-- O que se escreve de cada vez, da primeira à mais nova.
create temp table texto_de (casa text, prof text, n int, texto text) on commit drop;

-- Tipos, pacientes, a agenda de hoje, o passado com o texto de cada visita e as próximas semanas, tudo da clínica da vez.
create function pg_temp.vida(p_casa text, p_marca text) returns void language plpgsql as $$
begin
  insert into bloqueios (clinica_id, id, inicio, fim, motivo, sobre_marcados, criado_por)
    select clinica_id, pg_temp.id('feriado/' || dia), pg_temp.as_horas(dia, '00:00'), pg_temp.as_horas(dia + 1, '00:00'), nome, true, pg_temp.id(p_marca) from feriados where clinica_id = clinica_atual() on conflict do nothing;
  insert into tipos_atendimento (clinica_id, id, nome, duracao_min, ordem, preco, retorno_dias, online, preparo, por_video)
    select clinica_atual(), pg_temp.id(nome), nome, minutos, ordem, preco * 100, volta, online, preparo, nome like '% por vídeo' from tipo_de where casa = p_casa on conflict do nothing;
  insert into procedimentos (clinica_id, id, nome, preco) select clinica_atual(), pg_temp.id('proc/' || nome), nome, preco * 100 from tipo_de where casa = p_casa and preco > 0 on conflict do nothing;
  insert into profissional_tipos (clinica_id, profissional_id, tipo_id) select clinica_atual(), pg_temp.id('prof/' || q), pg_temp.id(nome) from tipo_de, unnest(quem) q where casa = p_casa on conflict do nothing;
  insert into pacientes (clinica_id, id, nome, nascimento, telefone, criado_em)
    select clinica_atual(), pg_temp.id('pac/' || nome), nome, (pg_temp.hoje() - make_interval(years => anos, days => 200))::date, '(11) 90000-0' || (300 + ascii(p_casa) % 7 * 100 + n), now() - interval '90 days'
    from pessoa_de where casa = p_casa and sexo is not null on conflict do nothing;
  insert into pacientes_ficha (clinica_id, paciente_id, sexo) select clinica_atual(), pg_temp.id('pac/' || nome), sexo from pessoa_de where casa = p_casa and sexo is not null on conflict do nothing;

  create temp table visita on commit drop as
  select pg_temp.id('visita/' || p.nome || v) as id, p.nome, p.prof, p.tipo, v, v = p.falta as faltou, i, i + make_interval(mins => t.minutos) as f, t.preco, p.n
  from pessoa_de p join tipo_de t on t.casa = p.casa and t.nome = p.tipo, generate_series(1, p.vezes) v,
       lateral (select pg_temp.as_horas(pg_temp.dia_util((p.vezes - v) * p.passo + 1 + p.n % p.passo), p.hora) as i) h
  where p.casa = p_casa;
  insert into compromissos (clinica_id, id, paciente_id, profissional_id, sala_id, tipo_id, inicio, fim, situacao, chegou_em, comecou_em, terminou_em, criado_por, criado_em)
    select clinica_atual(), v.id, pg_temp.id('pac/' || v.nome), p.id, p.sala_id, pg_temp.id(tipo), i, f, case when faltou then 'faltou' else 'finalizado' end,
           case when not faltou then i - interval '6 minutes' end, case when not faltou then i + interval '2 minutes' end, case when not faltou then f - interval '3 minutes' end,
           pg_temp.id(p_marca), i - interval '6 days'
    from visita v join profissionais p on p.id = pg_temp.id('prof/' || prof)
    where not exists (select 1 from bloqueios b where b.clinica_id = clinica_atual() and b.inicio < f and b.fim > i)
      and not exists (select 1 from compromissos c where not c.encaixe and c.situacao not in ('cancelado', 'faltou') and c.profissional_id = p.id and tstzrange(c.inicio, c.fim) && tstzrange(i, f))
    on conflict (clinica_id, id) do nothing;
  insert into atendimentos (clinica_id, id, paciente_id, profissional_id, compromisso_id, situacao, texto, comecou_em, encerrado_em, encerrado_por, resumo_hash)
    select c.clinica_id, pg_temp.id('atendimento/' || v.nome || v.v), c.paciente_id, c.profissional_id, c.id, 'encerrado', t.texto, c.comecou_em, c.terminou_em, pg_temp.id(v.prof), sha256(convert_to(t.texto, 'UTF8'))
    from visita v join compromissos c on c.id = v.id and c.situacao = 'finalizado'
      join (select *, count(*) over (partition by prof) as quantos from texto_de where casa = p_casa) t on t.prof = v.prof and t.n = 1 + (v.v - 1) % t.quantos on conflict do nothing;
  insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, forma, vence_em, dia, confirmado_em, confirmado_por, paciente_id, compromisso_id, criado_por)
    select c.clinica_id, pg_temp.id('pago/' || v.nome || v.v), 'entrada', 'confirmado', v.tipo || ', ' || v.nome, 'atendimentos', v.preco * 100, (array['pix', 'pix', 'debito', 'dinheiro'])[1 + (v.n + v.v) % 4],
           d, d, c.terminou_em, pg_temp.id(p_marca), c.paciente_id, c.id, pg_temp.id(p_marca)
    from visita v join compromissos c on c.id = v.id and c.situacao = 'finalizado', lateral (select (c.inicio at time zone 'America/Sao_Paulo')::date as d) x where v.preco > 0 on conflict do nothing;

  -- Hoje. O texto começado é o de quem está na sala.
  insert into compromissos (clinica_id, id, paciente_id, profissional_id, sala_id, tipo_id, inicio, fim, situacao, chegou_em, comecou_em, terminou_em, criado_por)
    select clinica_atual(), pg_temp.id('comp/' || pg_temp.hoje() || h.k), pg_temp.id('pac/' || h.nome), p.id, p.sala_id, pg_temp.id(h.tipo), i, f, h.situacao,
           case when h.situacao in ('chegou', 'atendimento', 'finalizado') then i - interval '8 minutes' end, case when h.situacao in ('atendimento', 'finalizado') then i end,
           case when h.situacao = 'finalizado' then f end, pg_temp.id(p_marca)
    from hoje_de h join profissionais p on p.id = pg_temp.id('prof/' || h.prof) join tipo_de t on t.casa = h.casa and t.nome = h.tipo,
         lateral (select pg_temp.as_horas(pg_temp.hoje(), h.hora) as i, pg_temp.as_horas(pg_temp.hoje(), h.hora) + make_interval(mins => t.minutos) as f) x
    where h.casa = p_casa and not exists (select 1 from bloqueios b where b.clinica_id = clinica_atual() and b.inicio < f and b.fim > i)
      and not exists (select 1 from compromissos c where not c.encaixe and c.situacao not in ('cancelado', 'faltou') and c.profissional_id = p.id and tstzrange(c.inicio, c.fim) && tstzrange(i, f))
    on conflict (clinica_id, id) do nothing;
  insert into atendimentos (clinica_id, id, paciente_id, profissional_id, compromisso_id, situacao, texto, comecou_em, encerrado_em, encerrado_por, resumo_hash)
    select c.clinica_id, pg_temp.id('atendimento/' || pg_temp.hoje() || h.k), c.paciente_id, c.profissional_id, c.id, case c.situacao when 'finalizado' then 'encerrado' else 'aberto' end, h.texto, c.comecou_em,
           c.terminou_em, case when c.situacao = 'finalizado' then pg_temp.id(h.prof) end, case when c.situacao = 'finalizado' then sha256(convert_to(h.texto, 'UTF8')) end
    from hoje_de h join compromissos c on c.id = pg_temp.id('comp/' || pg_temp.hoje() || h.k) and c.situacao = h.situacao where h.casa = p_casa and h.texto is not null on conflict do nothing;

  -- A próxima visita de cada um, na hora de costume.
  insert into compromissos (clinica_id, id, paciente_id, profissional_id, sala_id, tipo_id, inicio, fim, situacao, criado_por)
    select clinica_atual(), pg_temp.id('vem/' || p.nome || d), pg_temp.id('pac/' || p.nome), q.id, q.sala_id, pg_temp.id(p.tipo), i, f, case when d < pg_temp.hoje() + 4 then 'confirmado' else 'marcado' end, pg_temp.id(p_marca)
    from pessoa_de p join profissionais q on q.id = pg_temp.id('prof/' || p.prof) join tipo_de t on t.casa = p.casa and t.nome = p.tipo,
         lateral (select x - greatest(0, extract(isodow from x)::int - 5) + case when extract(isodow from x) > 5 then 3 else 0 end as d from (select pg_temp.hoje() + 1 + p.n * 3 % 12 as x) y) z,
         lateral (select pg_temp.as_horas(d, p.hora) as i, pg_temp.as_horas(d, p.hora) + make_interval(mins => t.minutos) as f) w
    where p.casa = p_casa and p.vezes > 0 and not exists (select 1 from bloqueios b where b.clinica_id = clinica_atual() and b.inicio < f and b.fim > i)
      and not exists (select 1 from compromissos c where c.paciente_id = pg_temp.id('pac/' || p.nome) and c.inicio > pg_temp.as_horas(pg_temp.hoje() + 1, '00:00'))
      and not exists (select 1 from compromissos c where not c.encaixe and c.situacao not in ('cancelado', 'faltou') and c.profissional_id = q.id and tstzrange(c.inicio, c.fim) && tstzrange(i, f))
    on conflict (clinica_id, id) do nothing;
  drop table visita;
end $$;

insert into tipo_de values
  ('horta', 1, 'Primeira consulta', 60, 280, 30, true, 'Traga os exames mais novos e anote o que comeu nos últimos três dias.', '{lia}'),
  ('horta', 2, 'Retorno', 40, 160, 30, true, 'Venha com roupa leve: vamos medir de novo.', '{lia}'),
  ('horta', 3, 'Medidas do corpo', 30, 120, 30, false, 'Não treine nas quatro horas antes.', '{lia}'),
  ('horta', 4, 'Consulta por vídeo', 40, 160, 30, true, null, '{lia}'),
  ('vertice', 1, 'Avaliação', 50, 220, null, true, 'Traga os exames e venha com roupa confortável.', '{caetano,nara,dora}'),
  ('vertice', 2, 'Sessão de fisioterapia', 45, 130, null, false, 'Venha com roupa de ginástica.', '{caetano}'),
  ('vertice', 3, 'Sessão de fonoaudiologia', 40, 140, null, false, null, '{nara}'),
  ('vertice', 4, 'Sessão de terapia ocupacional', 45, 140, null, false, null, '{dora}'),
  ('vertice', 5, 'Reavaliação', 30, 120, null, false, null, '{caetano,nara,dora}'),
  ('ipe', 1, 'Primeira conversa', 60, 200, null, true, null, '{inara}'),
  ('ipe', 2, 'Sessão', 50, 180, null, false, null, '{inara}'),
  ('ipe', 3, 'Sessão por vídeo', 50, 180, null, false, 'Procure um lugar reservado e use fone.', '{inara}'),
  ('alva', 1, 'Avaliação', 40, 150, null, true, 'Venha sem maquiagem.', '{noemi,rita}'),
  ('alva', 2, 'Aplicação', 40, 900, 15, false, 'Não use anti-inflamatório por conta própria antes de vir.', '{noemi}'),
  ('alva', 3, 'Cuidado da pele', 60, 320, 30, false, 'Venha sem maquiagem e sem ácido na véspera.', '{noemi}'),
  ('alva', 4, 'Podologia', 45, 140, 30, true, 'Venha sem esmalte.', '{rita}'),
  ('alva', 5, 'Retorno', 20, 0, null, false, null, '{noemi,rita}'),
  ('quintal', 1, 'Consulta', 30, 180, 15, true, 'Traga a carteira de vacinas.', '{yara}'),
  ('quintal', 2, 'Vacina', 15, 110, null, true, 'O animal precisa estar bem no dia.', '{yara}'),
  ('quintal', 3, 'Retorno', 20, 0, null, false, null, '{yara}'),
  ('quintal', 4, 'Coleta de exame', 15, 90, null, false, 'Jejum de oito horas, água pode.', '{yara}');

insert into pessoa_de values
  ('horta', 1, 'Rute Marques', 41, 'feminino', 'lia', '08:00', 'Retorno', 21, 4, 0),
  ('horta', 2, 'Davi Moreno', 34, 'masculino', 'lia', '09:00', 'Retorno', 21, 4, 0),
  ('horta', 3, 'Celina Braga', 52, 'feminino', 'lia', '10:00', 'Retorno', 21, 4, 0),
  ('horta', 4, 'Otto Vieira', 28, 'masculino', 'lia', '11:00', 'Medidas do corpo', 15, 4, 0),
  ('horta', 5, 'Iara Tomaz', 37, 'feminino', 'lia', '13:00', 'Retorno', 28, 2, 0),
  ('horta', 6, 'Nilo Sampaio', 45, 'masculino', 'lia', '14:00', 'Retorno', 24, 3, 2),
  ('horta', 7, 'Pilar Antunes', 31, 'feminino', 'lia', '15:00', 'Consulta por vídeo', 28, 2, 0),
  ('horta', 8, 'Gael Torres', 23, 'masculino', 'lia', '16:00', 'Medidas do corpo', 15, 3, 0),
  ('horta', 9, 'Mirtes Lobo', 63, 'feminino', 'lia', '17:00', 'Retorno', 30, 2, 0),
  ('horta', 10, 'Ester Quintão', 26, 'feminino', 'lia', '18:00', 'Primeira consulta', 30, 0, 0),
  ('vertice', 1, 'Breno Falcato', 38, 'masculino', 'caetano', '08:00', 'Sessão de fisioterapia', 6, 9, 4),
  ('vertice', 2, 'Selene Duprat', 55, 'feminino', 'caetano', '09:00', 'Sessão de fisioterapia', 7, 3, 0),
  ('vertice', 3, 'Artur Bicalho', 29, 'masculino', 'caetano', '10:00', 'Sessão de fisioterapia', 5, 6, 0),
  ('vertice', 4, 'Dalila Fróes', 61, 'feminino', 'caetano', '11:00', 'Sessão de fisioterapia', 7, 5, 2),
  ('vertice', 5, 'Lorenzo Maia', 6, 'masculino', 'nara', '08:00', 'Sessão de fonoaudiologia', 7, 7, 3),
  ('vertice', 6, 'Hélio Pimentel', 70, 'masculino', 'nara', '09:00', 'Sessão de fonoaudiologia', 7, 5, 0),
  ('vertice', 7, 'Cora Belmonte', 5, 'feminino', 'nara', '10:00', 'Sessão de fonoaudiologia', 7, 2, 0),
  ('vertice', 8, 'Zuleica Prado', 66, 'feminino', 'dora', '08:00', 'Sessão de terapia ocupacional', 7, 6, 0),
  ('vertice', 9, 'Murilo Assis', 47, 'masculino', 'dora', '09:00', 'Sessão de terapia ocupacional', 7, 4, 1),
  ('vertice', 10, 'Tarsila Gomes', 9, 'feminino', 'dora', '10:00', 'Sessão de terapia ocupacional', 7, 8, 0),
  ('vertice', 11, 'Benedito Rosa', 74, 'masculino', 'caetano', '14:00', 'Avaliação', 7, 0, 0),
  ('vertice', 12, 'Olívia Santoro', 33, 'feminino', 'nara', '14:00', 'Avaliação', 7, 0, 0),
  ('ipe', 1, 'Clara Mendonça', 29, 'feminino', 'inara', '08:00', 'Sessão', 7, 8, 0),
  ('ipe', 2, 'Rafael Tinoco', 36, 'masculino', 'inara', '09:00', 'Sessão', 7, 7, 3),
  ('ipe', 3, 'Lídia Barcelos', 44, 'feminino', 'inara', '10:00', 'Sessão', 7, 8, 0),
  ('ipe', 4, 'Tadeu Vilar', 51, 'masculino', 'inara', '11:00', 'Sessão', 14, 4, 0),
  ('ipe', 5, 'Bianca Serrano', 22, 'feminino', 'inara', '13:00', 'Sessão por vídeo', 7, 6, 2),
  ('ipe', 6, 'Jorge Amparo', 58, 'masculino', 'inara', '14:00', 'Sessão', 14, 3, 0),
  ('ipe', 7, 'Melina Castro', 31, 'feminino', 'inara', '15:00', 'Sessão', 7, 5, 0),
  ('ipe', 8, 'Enzo Barreto', 27, 'masculino', 'inara', '16:00', 'Sessão por vídeo', 7, 4, 0),
  ('ipe', 9, 'Sônia Leitão', 64, 'feminino', 'inara', '17:00', 'Sessão', 7, 2, 0),
  ('alva', 1, 'Verônica Salles', 39, 'feminino', 'noemi', '08:00', 'Cuidado da pele', 15, 4, 0),
  ('alva', 2, 'Aline Montes', 46, 'feminino', 'noemi', '09:00', 'Cuidado da pele', 15, 3, 2),
  ('alva', 3, 'Heloísa Brum', 53, 'feminino', 'noemi', '10:00', 'Cuidado da pele', 30, 2, 0),
  ('alva', 4, 'Fábio Leal', 42, 'masculino', 'noemi', '11:00', 'Cuidado da pele', 20, 2, 0),
  ('alva', 5, 'Janete Paiva', 48, 'feminino', 'noemi', '14:00', 'Cuidado da pele', 21, 3, 0),
  ('alva', 6, 'Osvaldo Rangel', 67, 'masculino', 'rita', '08:00', 'Podologia', 14, 4, 0),
  ('alva', 7, 'Norma Siqueira', 71, 'feminino', 'rita', '09:00', 'Podologia', 21, 3, 0),
  ('alva', 8, 'Wagner Dias', 35, 'masculino', 'rita', '10:00', 'Podologia', 14, 3, 1),
  ('alva', 9, 'Luzia Campelo', 59, 'feminino', 'rita', '11:00', 'Podologia', 30, 2, 0),
  ('alva', 10, 'Priscila Rezende', 33, 'feminino', 'noemi', '15:00', 'Avaliação', 30, 0, 0),
  -- O animal entra mais embaixo, com o tutor. Aqui fica só a rotina dele.
  ('quintal', 1, 'Mingau', null, null, 'yara', '08:00', 'Consulta', 28, 2, 0),
  ('quintal', 2, 'Thor', null, null, 'yara', '08:40', 'Consulta', 18, 4, 0),
  ('quintal', 3, 'Fubá', null, null, 'yara', '09:20', 'Consulta', 25, 2, 0),
  ('quintal', 4, 'Pipoca', null, null, 'yara', '10:00', 'Consulta', 20, 3, 2),
  ('quintal', 5, 'Louro', null, null, 'yara', '10:40', 'Consulta', 30, 2, 0),
  ('quintal', 6, 'Nina', null, null, 'yara', '11:20', 'Consulta', 18, 4, 0),
  ('quintal', 7, 'Bolota', null, null, 'yara', '14:00', 'Consulta', 24, 2, 0),
  ('quintal', 8, 'Farofa', null, null, 'yara', '14:40', 'Consulta', 30, 1, 0),
  ('quintal', 9, 'Tapioca', null, null, 'yara', '15:20', 'Consulta', 30, 1, 0);

insert into hoje_de values
  -- Quem trabalha sozinho não tem quem marque a chegada: a pessoa entra e a consulta começa.
  ('horta', 'a1', 'lia', '08:20', 'Otto Vieira', 'Medidas do corpo', 'finalizado', e'Treina cinco vezes por semana, no fim da tarde. Dormiu melhor desde que passou o café para antes das 14h.\n\nMedidas feitas hoje. O peso subiu e a cintura ficou igual.\n\nManter o plano e juntar um lanche depois do treino. Medir de novo em 15 dias.'),
  ('horta', 'a2', 'lia', '10:00', 'Rute Marques', 'Retorno', 'atendimento', e'Seguiu o plano em quase todos os dias. No fim de semana jantou fora duas vezes e não se culpou. Sente menos fome à tarde.\n\n'),
  ('horta', 'a3', 'lia', '11:00', 'Celina Braga', 'Retorno', 'confirmado', null),
  ('horta', 'a4', 'lia', '14:00', 'Pilar Antunes', 'Consulta por vídeo', 'confirmado', null),
  ('horta', 'a5', 'lia', '15:00', 'Ester Quintão', 'Primeira consulta', 'confirmado', null),
  ('horta', 'a6', 'lia', '16:30', 'Gael Torres', 'Medidas do corpo', 'marcado', null),
  ('vertice', 'a1', 'caetano', '08:00', 'Artur Bicalho', 'Sessão de fisioterapia', 'finalizado', e'Chegou andando sem mancar. Dor 2 para descer escada.\n\nFortalecimento da coxa e do quadril, equilíbrio em uma perna e subida de degrau.\n\nEvoluindo bem. Próxima sessão com salto leve.'),
  ('vertice', 'a2', 'caetano', '10:00', 'Breno Falcato', 'Sessão de fisioterapia', 'atendimento', e'Última sessão do tratamento. Já alcança a prateleira alta sem dor e voltou a nadar.\n\n'),
  ('vertice', 'a3', 'caetano', '11:00', 'Selene Duprat', 'Sessão de fisioterapia', 'chegou', null),
  ('vertice', 'a4', 'caetano', '14:00', 'Benedito Rosa', 'Avaliação', 'confirmado', null),
  ('vertice', 'a5', 'caetano', '15:00', 'Dalila Fróes', 'Sessão de fisioterapia', 'confirmado', null),
  ('vertice', 'b1', 'nara', '08:30', 'Cora Belmonte', 'Sessão de fonoaudiologia', 'finalizado', e'Mãe conta que ela já pede para repetir as palavras em casa.\n\nTreino do som de R no começo da palavra, com figuras. Acertou 7 de 10.\n\nMandar a lista de figuras da semana.'),
  ('vertice', 'b2', 'nara', '10:00', 'Hélio Pimentel', 'Sessão de fonoaudiologia', 'atendimento', e'Tomou o café todo com o líquido espessado e engasgou uma vez.\n\n'),
  ('vertice', 'b3', 'nara', '11:00', 'Lorenzo Maia', 'Sessão de fonoaudiologia', 'confirmado', null),
  ('vertice', 'b4', 'nara', '14:00', 'Olívia Santoro', 'Avaliação', 'marcado', null),
  ('vertice', 'c1', 'dora', '09:00', 'Tarsila Gomes', 'Sessão de terapia ocupacional', 'finalizado', e'Amarrou o tênis sozinha na segunda tentativa.\n\nTreino de laço, tesoura e botão. Usou as duas mãos o tempo todo.\n\nTreinar em casa com o casaco da escola.'),
  ('vertice', 'c2', 'dora', '10:15', 'Zuleica Prado', 'Sessão de terapia ocupacional', 'chegou', null),
  ('vertice', 'c3', 'dora', '14:00', 'Murilo Assis', 'Sessão de terapia ocupacional', 'confirmado', null),
  ('ipe', 'a1', 'inara', '08:00', 'Tadeu Vilar', 'Sessão', 'finalizado', e'Falou da mudança de setor e de como dividiu as tarefas com a colega.\n\nRetomamos o combinado de pausar antes de responder. Usou em duas situações da semana.\n\nPara a próxima, trazer o registro dos momentos difíceis.'),
  ('ipe', 'a2', 'inara', '10:00', 'Lídia Barcelos', 'Sessão', 'atendimento', e'Dormiu melhor nesta semana, seis noites de sete. Voltou a caminhar com a vizinha.\n\n'),
  ('ipe', 'a3', 'inara', '11:00', 'Clara Mendonça', 'Sessão', 'confirmado', null),
  ('ipe', 'a4', 'inara', '14:00', 'Bianca Serrano', 'Sessão por vídeo', 'confirmado', null),
  ('ipe', 'a5', 'inara', '15:00', 'Melina Castro', 'Sessão', 'confirmado', null),
  ('ipe', 'a6', 'inara', '17:00', 'Sônia Leitão', 'Sessão', 'marcado', null),
  ('alva', 'a1', 'noemi', '08:30', 'Janete Paiva', 'Cuidado da pele', 'finalizado', e'Terceira sessão. Diz que a pele repuxa menos e que usou o protetor todos os dias.\n\nLimpeza, hidratação e máscara calmante. Sem vermelhidão ao fim.\n\nManter o protetor e voltar em 21 dias.'),
  ('alva', 'a2', 'noemi', '10:00', 'Verônica Salles', 'Aplicação', 'atendimento', e'Veio para repetir a aplicação da testa. Não está grávida, não usa remédio novo e não teve reação da outra vez.\n\n'),
  ('alva', 'a3', 'noemi', '11:00', 'Fábio Leal', 'Cuidado da pele', 'chegou', null),
  ('alva', 'a4', 'noemi', '14:00', 'Priscila Rezende', 'Avaliação', 'confirmado', null),
  ('alva', 'a5', 'noemi', '15:00', 'Aline Montes', 'Cuidado da pele', 'confirmado', null),
  ('alva', 'b1', 'rita', '09:00', 'Wagner Dias', 'Podologia', 'finalizado', e'Unha do dedão direito sem dor há uma semana.\n\nCorte reto e troca do curativo. Pele em volta seca e sem inchaço.\n\nSapato mais largo no trabalho. Voltar em 14 dias.'),
  ('alva', 'b2', 'rita', '10:10', 'Norma Siqueira', 'Podologia', 'atendimento', e'Tem diabetes. Conta que o calcanhar esquerdo rachou com o calor.\n\n'),
  ('alva', 'b3', 'rita', '11:15', 'Osvaldo Rangel', 'Podologia', 'chegou', null),
  ('alva', 'b4', 'rita', '14:30', 'Luzia Campelo', 'Podologia', 'confirmado', null),
  ('quintal', 'a1', 'yara', '08:15', 'Bolota', 'Consulta', 'finalizado', e'Coça a orelha direita há quatro dias. Come e brinca normal.\n\nOrelha direita vermelha por dentro, com cera escura. Esquerda limpa.\n\nLimpeza da orelha uma vez por dia, por sete dias. Voltar se cheirar mal.'),
  ('quintal', 'a2', 'yara', '09:00', 'Tapioca', 'Vacina', 'finalizado', e'Veio para o reforço. Comendo bem, sem vômito e sem diarreia.\n\nTemperatura e batimentos dentro do comum. Vacina aplicada, sem reação em 15 minutos.\n\nPróxima dose na carteira.'),
  ('quintal', 'a3', 'yara', '10:00', 'Thor', 'Consulta', 'atendimento', e'Helena conta que ele manca da pata de trás depois do passeio longo de domingo. Alergia a dipirona.\n\n'),
  ('quintal', 'a4', 'yara', '10:45', 'Nina', 'Consulta', 'chegou', null),
  ('quintal', 'a5', 'yara', '11:30', 'Pipoca', 'Retorno', 'confirmado', null),
  ('quintal', 'a6', 'yara', '14:30', 'Farofa', 'Coleta de exame', 'confirmado', null),
  ('quintal', 'a7', 'yara', '15:30', 'Louro', 'Consulta', 'marcado', null);

insert into texto_de values
  ('horta', 'lia', 1, e'Come depressa e pula o café da manhã na maioria dos dias. Quer mais disposição para o trabalho. Sem remédio de uso contínuo.\n\nMedidas feitas hoje e anotadas na ficha.\n\nComeçar pelo café da manhã e pela água ao longo do dia. Trazer três dias de anotação.'),
  ('horta', 'lia', 2, e'Trouxe a anotação dos três dias. Fez o café da manhã em cinco dos sete dias.\n\nMedidas parecidas com as da última vez.\n\nPlano novo com quatro refeições. Trocas combinadas para quem almoça fora.'),
  ('horta', 'lia', 3, e'Adaptou bem o almoço. O jantar ainda é o ponto difícil, porque chega tarde.\n\nMedidas de hoje na ficha.\n\nDuas opções de jantar rápido. Deixar o feijão congelado em porções.'),
  ('horta', 'lia', 4, e'Fome bem distribuída no dia. Contou que cozinhou no domingo para a semana.\n\nMedidas de hoje na ficha.\n\nManter o plano e revisar as trocas de fruta no próximo mês.'),
  ('vertice', 'caetano', 1, e'Dor que piora no fim do dia e melhora com repouso.\n\nAvaliação do movimento e da força, anotada na ficha. Exercícios leves e orientação para casa.\n\nFazer a série de casa duas vezes por dia.'),
  ('vertice', 'caetano', 2, e'Fez os exercícios de casa quase todos os dias. Dor um pouco menor.\n\nMobilidade, alongamento e começo da força com elástico.\n\nManter o elástico em casa, três séries de dez.'),
  ('vertice', 'caetano', 3, e'Dormiu a noite toda sem acordar de dor.\n\nForça com carga leve e treino do gesto do dia a dia.\n\nAumentar a carga na próxima sessão se não doer amanhã.'),
  ('vertice', 'nara', 1, e'Família conta o que mudou desde a última vez.\n\nAvaliação da fala e da mastigação, anotada na ficha.\n\nTreinar dez minutos por dia, na hora da brincadeira ou da refeição.'),
  ('vertice', 'nara', 2, e'Fizeram o treino em cinco dias da semana.\n\nExercícios de língua e de sopro, depois treino em frase curta.\n\nLista nova para a semana.'),
  ('vertice', 'dora', 1, e'Quer voltar a fazer as coisas de casa sem ajuda.\n\nTreino de vestir, com o lado mais fraco primeiro.\n\nDeixar a roupa separada na cadeira, na ordem de vestir.'),
  ('vertice', 'dora', 2, e'Conseguiu preparar o próprio café.\n\nTreino na cozinha, com panela leve e tábua presa.\n\nUsar a tábua com ventosa em casa.'),
  ('ipe', 'inara', 1, e'Falou do que trouxe até aqui e do que espera do acompanhamento.\n\nCombinamos horário, faltas e sigilo.\n\nAnotar em uma linha o momento mais difícil de cada dia.'),
  ('ipe', 'inara', 2, e'Trouxe as anotações da semana. As noites são o momento mais difícil.\n\nConversamos sobre a rotina antes de dormir.\n\nTestar o celular fora do quarto por sete dias.'),
  ('ipe', 'inara', 3, e'Testou a mudança em cinco noites. Percebeu diferença no dia seguinte.\n\nRetomamos a situação do trabalho e o que está ao alcance agora.\n\nEscolher uma conversa adiada e marcar o dia.'),
  ('ipe', 'inara', 4, e'Teve a conversa que vinha adiando e contou como foi.\n\nOlhamos juntos o que ajudou e o que faria diferente.\n\nSeguir com as anotações, agora só dos dias diferentes.'),
  ('alva', 'noemi', 1, e'Quer uniformizar a pele. Usa protetor às vezes.\n\nFicha da pele preenchida e foto feita com autorização.\n\nProtetor todos os dias, de manhã e no almoço.'),
  ('alva', 'noemi', 2, e'Pele menos oleosa. Ardeu um pouco no primeiro dia e passou.\n\nLimpeza e hidratação. Sem vermelhidão ao fim.\n\nNão usar ácido por três dias.'),
  ('alva', 'rita', 1, e'Conta que o sapato aperta no fim do dia.\n\nFicha do pé preenchida. Corte das unhas e lixamento do calo.\n\nCreme no calcanhar à noite. Sapato meio número maior.'),
  ('alva', 'rita', 2, e'Melhorou com o creme. Sem dor para andar.\n\nPele do calcanhar mais fina. Unhas cortadas retas.\n\nManter o creme e olhar os pés todos os dias.'),
  ('quintal', 'yara', 1, e'Veio para acompanhamento. Come bem e bebe água normal.\n\nSinais e peso anotados na ficha.\n\nManter a ração e pesar de novo na próxima visita.'),
  ('quintal', 'yara', 2, e'Tutor conta que está mais ativo.\n\nSem parasita à vista. Sinais dentro do comum.\n\nReforço de vacina na data da carteira.');

select pg_temp.casa('horta', 'Horta Nutrição', 'Consultório de nutrição', '{nutricao}', 'sozinho', '{nutricao,fotos_comparadas,para_casa,telemedicina}', 'Nutrição', 'Lia Prado', 'CRN 12345 SP', 'Rua das Hortênsias, 30', '(11) 90000-0300');
select pg_temp.gente('lia', 'Lia Prado', 'Gerencia', 'Lia', 'CRN 12345 SP', null, 'Consultório');
select pg_temp.vida('horta', 'lia');

select pg_temp.casa('vertice', 'Vértice Reabilitação', 'Fisioterapia, fonoaudiologia e terapia ocupacional', '{fisioterapia,fono,terapia_ocupacional}', 'equipe', '{sessoes_fisio,fotos_comparadas,para_casa}', 'Reabilitação', 'Berta Nunes', null, 'Rua dos Ciprestes, 77', '(11) 90000-0400');
select pg_temp.gente('caetano', 'Caetano Brito', 'Profissional', 'Caetano', 'CREFITO 12345 SP', 'fisioterapia', 'Ginásio', 1),
       pg_temp.gente('nara', 'Nara Lisboa', 'Profissional', 'Nara', 'CRFA 12345 SP', null, 'Sala da fala', 2),
       pg_temp.gente('dora', 'Dora Quintela', 'Profissional', 'Dora', 'CREFITO 54321 SP', 'terapia_ocupacional', 'Oficina', 3),
       pg_temp.gente('ivo', 'Ivo Salles', 'Recepcao'), pg_temp.gente('berta', 'Berta Nunes', 'Gerencia');
select pg_temp.vida('vertice', 'ivo');

select pg_temp.casa('ipe', 'Ipê Psicologia', 'Consultório de psicologia', '{psicologia}', 'sozinho', '{sessoes_fisio,nota_sigilosa,mapa_relacoes,para_casa,telemedicina}', 'Psicologia', 'Inara Veiga', 'CRP 12345 SP', 'Alameda dos Ipês, 12', '(11) 90000-0500');
select pg_temp.gente('inara', 'Inara Veiga', 'Gerencia', 'Inara', 'CRP 12345 SP', null, 'Sala');
select pg_temp.vida('ipe', 'inara');

select pg_temp.casa('alva', 'Alva Estética', 'Estética e podologia', '{estetica,podologia}', 'equipe', '{mapa_aplicacao,sessoes_fisio,mapa_pe,fotos_comparadas,para_casa}', 'Estética e podologia', 'Noemi Prata', 'CRBM 12345 SP', 'Rua das Camélias, 210', '(11) 90000-0600');
select pg_temp.gente('noemi', 'Dra. Noemi Prata', 'Gerencia', 'Dra. Noemi', 'CRBM 12345 SP', null, 'Sala de estética', 1),
       pg_temp.gente('rita', 'Rita Sarmento', 'Profissional', 'Rita', null, 'podologia', 'Sala dos pés', 2), pg_temp.gente('caio', 'Caio Lemos', 'Recepcao');
select pg_temp.vida('alva', 'caio');

-- Quintal: o animal entra com o tutor, e o banco leva o telefone e o e-mail do tutor para a ficha dele.
select pg_temp.casa('quintal', 'Quintal Veterinária', 'Clínica veterinária', '{veterinaria}', 'equipe', '{veterinaria,internacao,vacinas,cirurgia_animal,fotos_comparadas,para_casa}', 'Veterinária', 'Célia Rocha', null, 'Rua das Mangueiras, 40', '(19) 95555-0100');
select pg_temp.gente('yara', 'Dra. Yara Monte', 'Profissional', 'Dra. Yara', 'CRMV 12345 SP', null, 'Consultório 1'),
       pg_temp.gente('ciro', 'Ciro Paz', 'Enfermagem'), pg_temp.gente('teo', 'Téo Brandão', 'Recepcao'), pg_temp.gente('celia', 'Célia Rocha', 'Gerencia');
insert into salas (clinica_id, id, nome, ordem) values (clinica_atual(), pg_temp.id('ci'), 'Sala de cirurgia', 2) on conflict do nothing;
insert into tutores (clinica_id, id, nome, telefone, email, endereco)
select clinica_atual(), pg_temp.id('tutor/' || k), nome, '(19) 95555-01' || n, mail, rua
from (values ('helena', 'Helena Tavares', 41, 'helena@tutor.exemplo', 'Rua das Mangueiras, 40'), ('bento', 'Bento Arruda', 42, null, null), ('lia', 'Lia Moraes', 43, 'lia@tutor.exemplo', null),
             ('ravi', 'Ravi Coutinho', 44, null, 'Travessa das Pitangas, 9'), ('dulce', 'Dulce Ferraz', 45, 'dulce@tutor.exemplo', null)) x(k, nome, n, mail, rua) on conflict do nothing;
create temp table animal_de (nome text, tutor text, especie text, raca text, sexo text, castrado boolean, pelagem text, porte text, estimado boolean, dias int) on commit drop;
insert into animal_de values
  ('Mingau', 'helena', 'gato', 'Sem raça definida', 'macho', true, 'Cinza rajado', null, true, 2560),
  ('Thor', 'helena', 'cao', 'Labrador', 'macho', true, 'Amarela', 'Grande', false, 1500),
  ('Fubá', 'bento', 'cao', 'Sem raça definida', 'femea', false, 'Caramelo', 'Médio', true, 800),
  ('Pipoca', 'lia', 'coelho', 'Mini Lop', 'femea', null, 'Branca', null, false, 400),
  ('Louro', 'lia', 'ave', 'Papagaio', null, null, 'Verde', null, true, 4000),
  ('Nina', 'ravi', 'gato', 'Siamês', 'femea', true, 'Creme com pontas escuras', null, false, 3900),
  ('Bolota', 'dulce', 'cao', 'Shih-tzu', 'macho', false, 'Branca e dourada', 'Pequeno', false, 1100),
  ('Farofa', 'bento', 'cao', 'Sem raça definida', 'macho', true, 'Preta', 'Médio', true, 2900),
  ('Tapioca', 'dulce', 'gato', 'Sem raça definida', 'femea', false, 'Branca', null, true, 120);
insert into pacientes (clinica_id, id, nome, nascimento, criado_em)
select clinica_atual(), pg_temp.id('pac/' || nome), nome, pg_temp.hoje() - dias, now() - interval '90 days' from animal_de on conflict do nothing;
insert into animais (clinica_id, paciente_id, tutor_id, especie, raca, sexo, castrado, pelagem, porte, nascimento_estimado)
select clinica_atual(), pg_temp.id('pac/' || nome), pg_temp.id('tutor/' || tutor), especie, raca, sexo, castrado, pelagem, porte, estimado from animal_de on conflict do nothing;
insert into alergias (clinica_id, id, paciente_id, substancia, gravidade, registrada_por) values
  (clinica_atual(), pg_temp.id('al/thor'), pg_temp.id('pac/Thor'), 'Dipirona', 'moderada', pg_temp.id('yara')) on conflict do nothing;
select pg_temp.vida('quintal', 'teo');

-- As fichas. Cada uma é de uma visita: `v` é a primeira, a segunda, até a mais nova.
create temp table ficha_de (casa text, nome text, ficha text, v int, valores jsonb, contas jsonb, faltou jsonb, nota text) on commit drop;
-- PHQ-9 e GAD-7: só as respostas. A pergunta 9 fica sempre em nenhuma vez.
create function pg_temp.escala(p_ficha text, r int[]) returns table (valores jsonb, contas jsonb) language sql as $$
  select (select jsonb_object_agg('p' || i, r[i]) from generate_subscripts(r, 1) i), jsonb_build_object('soma', s, 'faixa', case
      when s < 5 then 'Mínima, de 0 a 4' when s < 10 then 'Leve, de 5 a 9' when s < 15 then 'Moderada, de 10 a 14'
      when p_ficha = 'gad7' then 'Grave, de 15 a 21' when s < 20 then 'Moderadamente grave, de 15 a 19' else 'Grave, de 20 a 27' end)
  from (select sum(x)::int as s from unnest(r) x) t
$$;
insert into ficha_de
select 'ipe', nome, ficha, v, e.valores, e.contas, '{}', null
from (values
  ('Clara Mendonça', 'gad7', 1, '{3,2,2,2,1,2,2}'::int[]), ('Clara Mendonça', 'gad7', 3, '{2,2,2,2,1,1,1}'), ('Clara Mendonça', 'gad7', 6, '{2,1,1,2,0,1,1}'), ('Clara Mendonça', 'gad7', 8, '{1,1,1,1,0,1,0}'),
  ('Lídia Barcelos', 'phq9', 1, '{2,2,3,2,1,2,2,1,0}'), ('Lídia Barcelos', 'phq9', 3, '{2,2,2,2,1,1,1,1,0}'), ('Lídia Barcelos', 'phq9', 5, '{1,1,2,2,1,1,1,0,0}'), ('Lídia Barcelos', 'phq9', 8, '{1,1,1,1,0,1,0,0,0}'),
  ('Rafael Tinoco', 'phq9', 1, '{1,2,2,2,2,1,2,0,0}'), ('Rafael Tinoco', 'phq9', 5, '{1,1,2,2,1,1,1,0,0}'), ('Rafael Tinoco', 'gad7', 1, '{2,2,3,2,1,2,1}'), ('Rafael Tinoco', 'gad7', 5, '{2,1,2,1,1,1,1}'),
  ('Bianca Serrano', 'gad7', 1, '{2,1,2,2,1,1,0}'), ('Bianca Serrano', 'gad7', 6, '{1,1,1,1,0,1,0}'), ('Melina Castro', 'phq9', 2, '{1,1,1,2,1,0,1,0,0}')) x(nome, ficha, v, r), pg_temp.escala(ficha, r) e;
insert into ficha_de
select casa, nome, 'antropometria', v, valores::jsonb, contas::jsonb, faltou::jsonb, nota from (values
  ('horta', 'Rute Marques', 1, '{"peso":78.4,"altura":164.0,"cintura":92.0,"quadril":106.0,"braco":31.0,"panturrilha":37.0,"atividade":1.5,"triceps":26,"biceps":14,"subescapular":24,"suprailiaca":25,"abdominal":30,"coxa":34,"peitoral":14,"axilar_media":18}', '{"imc":29.1,"cintura_altura":0.56,"cintura_quadril":0.87,"gordura_3":32.5,"gordura_7":31.6,"massa_magra":53.6,"gasto_repouso":1443.0,"gasto_dia":2165.0}', '{}', 'Começo do acompanhamento'),
  ('horta', 'Rute Marques', 2, '{"peso":77.1,"altura":164.0,"cintura":90.5,"quadril":105.0,"braco":30.8,"panturrilha":37.0,"atividade":1.5,"triceps":25,"biceps":13.5,"subescapular":23,"suprailiaca":24,"abdominal":28.5,"coxa":33,"peitoral":13.5,"axilar_media":17}', '{"imc":28.7,"cintura_altura":0.55,"cintura_quadril":0.86,"gordura_3":31.6,"gordura_7":30.7,"massa_magra":53.4,"gasto_repouso":1430.0,"gasto_dia":2145.0}', '{}', null),
  ('horta', 'Rute Marques', 3, '{"peso":75.9,"altura":164.0,"cintura":89.0,"quadril":104.0,"braco":30.5,"panturrilha":36.8,"atividade":1.5,"triceps":24,"biceps":13,"subescapular":22,"suprailiaca":22.5,"abdominal":27,"coxa":32,"peitoral":13,"axilar_media":16.5}', '{"imc":28.2,"cintura_altura":0.54,"cintura_quadril":0.86,"gordura_3":30.6,"gordura_7":29.7,"massa_magra":53.3,"gasto_repouso":1418.0,"gasto_dia":2127.0}', '{}', null),
  ('horta', 'Rute Marques', 4, '{"peso":74.8,"altura":164.0,"cintura":87.5,"quadril":103.0,"braco":30.2,"panturrilha":36.8,"atividade":1.5,"triceps":23,"biceps":12.5,"subescapular":21,"suprailiaca":21,"abdominal":25.5,"coxa":31,"peitoral":12.5,"axilar_media":16}', '{"imc":27.8,"cintura_altura":0.53,"cintura_quadril":0.85,"gordura_3":29.5,"gordura_7":28.8,"massa_magra":53.3,"gasto_repouso":1407.0,"gasto_dia":2111.0}', '{}', 'Caminhando três vezes por semana'),
  ('horta', 'Davi Moreno', 1, '{"peso":74.2,"altura":178.0,"cintura":82.0,"quadril":95.0,"braco":31.5,"panturrilha":36.5,"atividade":1.75,"triceps":10,"biceps":5,"subescapular":12,"suprailiaca":13,"abdominal":17,"coxa":14,"peitoral":9,"axilar_media":10}', '{"imc":23.4,"cintura_altura":0.46,"cintura_quadril":0.86,"gordura_3":12.6,"gordura_7":13.0,"massa_magra":64.6,"gasto_repouso":1690.0,"gasto_dia":2957.0}', '{}', null),
  ('horta', 'Davi Moreno', 2, '{"peso":75.0,"altura":178.0,"cintura":82.0,"quadril":95.5,"braco":32.0,"panturrilha":36.8,"atividade":1.75,"triceps":9.5,"biceps":5,"subescapular":12,"suprailiaca":12.5,"abdominal":16.5,"coxa":13.5,"peitoral":8.5,"axilar_media":10}', '{"imc":23.7,"cintura_altura":0.46,"cintura_quadril":0.86,"gordura_3":12.1,"gordura_7":12.6,"massa_magra":65.6,"gasto_repouso":1698.0,"gasto_dia":2971.0}', '{}', null),
  ('horta', 'Davi Moreno', 3, '{"peso":75.9,"altura":178.0,"cintura":82.5,"quadril":96.0,"braco":32.6,"panturrilha":37.0,"atividade":1.75,"triceps":9.5,"biceps":4.5,"subescapular":11.5,"suprailiaca":12,"abdominal":16,"coxa":13,"peitoral":8.5,"axilar_media":9.5}', '{"imc":24.0,"cintura_altura":0.46,"cintura_quadril":0.86,"gordura_3":11.8,"gordura_7":12.2,"massa_magra":66.6,"gasto_repouso":1707.0,"gasto_dia":2986.0}', '{}', null),
  ('horta', 'Davi Moreno', 4, '{"peso":76.6,"altura":178.0,"cintura":82.0,"quadril":96.0,"braco":33.1,"panturrilha":37.3,"atividade":1.75,"triceps":9,"biceps":4.5,"subescapular":11,"suprailiaca":11.5,"abdominal":15,"coxa":12.5,"peitoral":8,"axilar_media":9}', '{"imc":24.2,"cintura_altura":0.46,"cintura_quadril":0.85,"gordura_3":11.2,"gordura_7":11.6,"massa_magra":67.7,"gasto_repouso":1714.0,"gasto_dia":2999.0}', '{}', 'Mais peso com a mesma cintura'),
  ('horta', 'Celina Braga', 1, '{"peso":70.6,"altura":159.0,"cintura":91.0,"quadril":101.0,"braco":29.5,"panturrilha":35.0,"atividade":1.45}', '{"imc":27.9,"cintura_altura":0.57,"cintura_quadril":0.9,"gasto_repouso":1279.0,"gasto_dia":1854.0}', '{"gordura_3":"Preencha tríceps, suprailíaca e coxa.","gordura_7":"Preencha peitoral, axilar média, tríceps, subescapular, abdominal, suprailíaca e coxa.","massa_magra":"Preencha tríceps, suprailíaca e coxa."}', null),
  ('horta', 'Celina Braga', 2, '{"peso":70.1,"altura":159.0,"cintura":90.5,"quadril":101.0,"braco":29.5,"panturrilha":35.0,"atividade":1.45}', '{"imc":27.7,"cintura_altura":0.57,"cintura_quadril":0.9,"gasto_repouso":1274.0,"gasto_dia":1847.0}', '{"gordura_3":"Preencha tríceps, suprailíaca e coxa.","gordura_7":"Preencha peitoral, axilar média, tríceps, subescapular, abdominal, suprailíaca e coxa.","massa_magra":"Preencha tríceps, suprailíaca e coxa."}', null),
  ('horta', 'Celina Braga', 3, '{"peso":69.3,"altura":159.0,"cintura":89.0,"quadril":100.0,"braco":29.2,"panturrilha":34.8,"atividade":1.45}', '{"imc":27.4,"cintura_altura":0.56,"cintura_quadril":0.89,"gasto_repouso":1266.0,"gasto_dia":1835.0}', '{"gordura_3":"Preencha tríceps, suprailíaca e coxa.","gordura_7":"Preencha peitoral, axilar média, tríceps, subescapular, abdominal, suprailíaca e coxa.","massa_magra":"Preencha tríceps, suprailíaca e coxa."}', null),
  ('horta', 'Celina Braga', 4, '{"peso":68.4,"altura":159.0,"cintura":88.0,"quadril":99.5,"braco":29.0,"panturrilha":34.8,"atividade":1.45}', '{"imc":27.1,"cintura_altura":0.55,"cintura_quadril":0.88,"gasto_repouso":1257.0,"gasto_dia":1822.0}', '{"gordura_3":"Preencha tríceps, suprailíaca e coxa.","gordura_7":"Preencha peitoral, axilar média, tríceps, subescapular, abdominal, suprailíaca e coxa.","massa_magra":"Preencha tríceps, suprailíaca e coxa."}', null)
) x(casa, nome, v, valores, contas, faltou, nota);
insert into ficha_de
select casa, nome, ficha, v, valores::jsonb, '{}', '{}', nota from (values
  ('vertice', 'Breno Falcato', 'dor_e_movimento', 1, '{"dor":7,"articulacao":"ombro","movimento":"flexao","graus":{"d":95,"e":170},"forca":{"d":3,"e":5}}', 'Começou depois de pintar o teto'),
  ('vertice', 'Breno Falcato', 'dor_e_movimento', 3, '{"dor":5,"articulacao":"ombro","movimento":"flexao","graus":{"d":115,"e":170},"forca":{"d":4,"e":5}}', null),
  ('vertice', 'Breno Falcato', 'dor_e_movimento', 6, '{"dor":3,"articulacao":"ombro","movimento":"flexao","graus":{"d":140,"e":170},"forca":{"d":4,"e":5}}', 'Já penteia o cabelo com a mão direita'),
  ('vertice', 'Breno Falcato', 'dor_e_movimento', 9, '{"dor":1,"articulacao":"ombro","movimento":"flexao","graus":{"d":162,"e":170},"forca":{"d":5,"e":5}}', null),
  ('vertice', 'Artur Bicalho', 'dor_e_movimento', 1, '{"dor":6,"articulacao":"joelho","movimento":"flexao","graus":{"d":135,"e":90},"forca":{"d":5,"e":3}}', null),
  ('vertice', 'Artur Bicalho', 'dor_e_movimento', 3, '{"dor":4,"articulacao":"joelho","movimento":"flexao","graus":{"d":135,"e":108},"forca":{"d":5,"e":4}}', null),
  ('vertice', 'Artur Bicalho', 'dor_e_movimento', 6, '{"dor":2,"articulacao":"joelho","movimento":"flexao","graus":{"d":135,"e":124},"forca":{"d":5,"e":4}}', 'Desce escada sem segurar'),
  ('vertice', 'Dalila Fróes', 'dor_e_movimento', 1, '{"dor":6,"articulacao":"lombar","movimento":"flexao","graus":{"d":35}}', null),
  ('vertice', 'Dalila Fróes', 'dor_e_movimento', 5, '{"dor":4,"articulacao":"lombar","movimento":"flexao","graus":{"d":50}}', null),
  ('vertice', 'Selene Duprat', 'dor_e_movimento', 1, '{"dor":5,"articulacao":"cervical","movimento":"rotacao","graus":{"d":45,"e":62}}', null),
  ('vertice', 'Lorenzo Maia', 'fala_e_degluticao', 1, '{"entende":4,"voz":"sem_mudanca","fluencia":"pausas","sons":"Troca R por L e omite o S no fim","alimenta":"boca","tosse":"nao"}', null),
  ('vertice', 'Lorenzo Maia', 'fala_e_degluticao', 4, '{"entende":6,"voz":"sem_mudanca","fluencia":"pausas","sons":"Troca R por L","alimenta":"boca","tosse":"nao"}', null),
  ('vertice', 'Lorenzo Maia', 'fala_e_degluticao', 7, '{"entende":8,"voz":"sem_mudanca","fluencia":"fluente","sons":"R ainda some no meio da palavra","alimenta":"boca","tosse":"nao"}', 'A professora notou a diferença'),
  ('vertice', 'Hélio Pimentel', 'fala_e_degluticao', 1, '{"entende":6,"voz":"fraca","fluencia":"pausas","alimenta":"boca","consistencia":"liquido","tosse":"durante","voz_molhada":"sim","engasgos":5,"refeicao":50}', null),
  ('vertice', 'Hélio Pimentel', 'fala_e_degluticao', 3, '{"entende":7,"voz":"fraca","fluencia":"pausas","alimenta":"boca","consistencia":"espessado","tosse":"durante","voz_molhada":"nao","engasgos":3,"refeicao":42}', null),
  ('vertice', 'Hélio Pimentel', 'fala_e_degluticao', 5, '{"entende":8,"voz":"sem_mudanca","fluencia":"fluente","alimenta":"boca","consistencia":"espessado","tosse":"nao","voz_molhada":"nao","engasgos":1,"refeicao":32}', null),
  ('vertice', 'Cora Belmonte', 'fala_e_degluticao', 1, '{"entende":5,"voz":"sem_mudanca","fluencia":"fluente","sons":"Omite o R no começo da palavra","alimenta":"boca","tosse":"nao"}', null),
  ('vertice', 'Zuleica Prado', 'atividades_do_dia', 1, '{"comer":"sozinho","banho":"com_ajuda","vestir":"nao_faz","banheiro":"com_ajuda","cama":"com_ajuda","andar":"com_ajuda","escada":"nao_faz","cozinhar":"nao_faz","remedios":"com_ajuda","telefone":"sozinho","transporte":"nao_faz","meta":"Fazer o próprio café","satisfacao":3}', null),
  ('vertice', 'Zuleica Prado', 'atividades_do_dia', 3, '{"comer":"sozinho","banho":"com_ajuda","vestir":"com_ajuda","banheiro":"sozinho","cama":"sozinho","andar":"com_ajuda","escada":"nao_faz","cozinhar":"com_ajuda","remedios":"com_ajuda","telefone":"sozinho","transporte":"com_ajuda","meta":"Fazer o próprio café","satisfacao":5}', null),
  ('vertice', 'Zuleica Prado', 'atividades_do_dia', 6, '{"comer":"sozinho","banho":"sozinho","vestir":"com_ajuda","banheiro":"sozinho","cama":"sozinho","andar":"sozinho","escada":"com_ajuda","cozinhar":"com_ajuda","remedios":"sozinho","telefone":"sozinho","transporte":"com_ajuda","meta":"Receber a família no domingo","satisfacao":7}', 'Fez o café sozinha pela primeira vez'),
  ('vertice', 'Murilo Assis', 'atividades_do_dia', 2, '{"comer":"sozinho","banho":"sozinho","vestir":"com_ajuda","cozinhar":"nao_faz","dinheiro":"sozinho","transporte":"com_ajuda","meta":"Voltar a digitar com as duas mãos","satisfacao":4}', null),
  ('vertice', 'Murilo Assis', 'atividades_do_dia', 4, '{"comer":"sozinho","banho":"sozinho","vestir":"sozinho","cozinhar":"com_ajuda","dinheiro":"sozinho","transporte":"com_ajuda","meta":"Voltar a digitar com as duas mãos","satisfacao":6}', null),
  ('vertice', 'Tarsila Gomes', 'atividades_do_dia', 1, '{"comer":"com_ajuda","banho":"com_ajuda","vestir":"com_ajuda","meta":"Amarrar o tênis sozinha","satisfacao":4}', null),
  ('vertice', 'Tarsila Gomes', 'atividades_do_dia', 8, '{"comer":"sozinho","banho":"com_ajuda","vestir":"sozinho","meta":"Amarrar o tênis sozinha","satisfacao":8}', null),
  ('alva', 'Verônica Salles', 'pele', 1, '{"fototipo":"3","oleosidade":"mista","sensivel":"nao","protetor":"as_vezes","manchas":"muitas","linhas":"no_movimento","cicatriz":"nao","onde":"Bochechas e testa","incomoda":"As manchas do verão passado","satisfacao":4}', null),
  ('alva', 'Verônica Salles', 'pele', 4, '{"fototipo":"3","oleosidade":"normal","sensivel":"nao","protetor":"todo_dia","manchas":"poucas","linhas":"no_movimento","cicatriz":"nao","onde":"Bochecha direita","incomoda":"As manchas do verão passado","satisfacao":7}', null),
  ('alva', 'Aline Montes', 'pele', 1, '{"fototipo":"4","oleosidade":"oleosa","sensivel":"sim","protetor":"nao","manchas":"poucas","linhas":"nao","cicatriz":"sim","onde":"Queixo","incomoda":"Marcas de espinha","satisfacao":3}', null),
  ('alva', 'Janete Paiva', 'pele', 1, '{"fototipo":"2","oleosidade":"seca","sensivel":"sim","protetor":"as_vezes","manchas":"poucas","linhas":"no_repouso","cicatriz":"nao","onde":"Em volta dos olhos","incomoda":"A pele repuxa","satisfacao":5}', null),
  ('alva', 'Janete Paiva', 'pele', 3, '{"fototipo":"2","oleosidade":"normal","sensivel":"nao","protetor":"todo_dia","manchas":"poucas","linhas":"no_repouso","cicatriz":"nao","onde":"Em volta dos olhos","incomoda":"A pele repuxa","satisfacao":7}', null),
  ('alva', 'Norma Siqueira', 'pe', 1, '{"diabetes":"sim","calcado":"aperta","dor":4,"pele":{"d":"ressecada","e":"fissura"},"unhas":{"d":"grossa","e":"grossa"},"onde":"Calcanhar esquerdo","sensibilidade":{"d":"sente","e":"nao_sente"},"pulso":{"d":"presente","e":"fraco"},"temperatura":{"d":"morno","e":"frio"}}', 'Combinado mostrar o pé esquerdo ao médico dela'),
  ('alva', 'Norma Siqueira', 'pe', 3, '{"diabetes":"sim","calcado":"adequado","dor":2,"pele":{"d":"sem_alteracao","e":"ressecada"},"unhas":{"d":"grossa","e":"grossa"},"onde":"Calcanhar esquerdo, fechado","sensibilidade":{"d":"sente","e":"nao_sente"},"pulso":{"d":"presente","e":"fraco"},"temperatura":{"d":"morno","e":"morno"}}', null),
  ('alva', 'Osvaldo Rangel', 'pe', 1, '{"diabetes":"nao","calcado":"aperta","dor":5,"pele":{"d":"calo","e":"calo"},"unhas":{"d":"grossa","e":"sem_alteracao"},"onde":"Embaixo do dedinho, dos dois lados"}', null),
  ('alva', 'Osvaldo Rangel', 'pe', 4, '{"diabetes":"nao","calcado":"adequado","dor":1,"pele":{"d":"sem_alteracao","e":"calo"},"unhas":{"d":"grossa","e":"sem_alteracao"}}', null),
  ('alva', 'Wagner Dias', 'pe', 2, '{"diabetes":"nao","calcado":"aperta","dor":7,"pele":{"d":"sem_alteracao","e":"sem_alteracao"},"unhas":{"d":"encravada","e":"sem_alteracao"},"onde":"Dedão direito, canto de fora"}', null),
  ('quintal', 'Thor', 'sinais_animal', 1, '{"temperatura":38.4,"fc":96,"fr":24,"mucosas":"rosadas","hidratacao":"normal","peso":36.8,"escore":7}', null),
  ('quintal', 'Thor', 'sinais_animal', 2, '{"temperatura":38.6,"fc":92,"fr":22,"mucosas":"rosadas","hidratacao":"normal","peso":35.9,"escore":7}', null),
  ('quintal', 'Thor', 'sinais_animal', 3, '{"temperatura":38.5,"fc":90,"fr":22,"mucosas":"rosadas","hidratacao":"normal","peso":34.7,"escore":6}', 'Ração na medida e um passeio a mais por dia'),
  ('quintal', 'Thor', 'sinais_animal', 4, '{"temperatura":38.5,"fc":88,"fr":22,"mucosas":"rosadas","hidratacao":"normal","peso":33.6,"escore":5}', null),
  ('quintal', 'Nina', 'sinais_animal', 1, '{"temperatura":38.7,"fc":136,"fr":28,"mucosas":"rosadas","hidratacao":"leve","peso":3.9,"escore":4}', null),
  ('quintal', 'Nina', 'sinais_animal', 2, '{"temperatura":38.6,"fc":132,"fr":26,"mucosas":"rosadas","hidratacao":"normal","peso":3.75,"escore":4}', null),
  ('quintal', 'Nina', 'sinais_animal', 3, '{"temperatura":38.6,"fc":134,"fr":26,"mucosas":"rosadas","hidratacao":"normal","peso":3.66,"escore":4}', null),
  ('quintal', 'Nina', 'sinais_animal', 4, '{"temperatura":38.8,"fc":138,"fr":28,"mucosas":"palidas","hidratacao":"leve","peso":3.52,"escore":3}', 'Emagreceu de novo. Pedidos exames de rim'),
  ('quintal', 'Pipoca', 'sinais_animal', 1, '{"temperatura":39.1,"fc":240,"mucosas":"rosadas","hidratacao":"normal","peso":1.48,"escore":5}', null),
  ('quintal', 'Pipoca', 'sinais_animal', 3, '{"temperatura":39.0,"fc":232,"mucosas":"rosadas","hidratacao":"normal","peso":1.55,"escore":5}', null),
  ('quintal', 'Mingau', 'sinais_animal', 1, '{"temperatura":38.5,"fc":130,"fr":24,"mucosas":"rosadas","hidratacao":"normal","peso":5.2,"escore":6}', null),
  ('quintal', 'Bolota', 'sinais_animal', 1, '{"temperatura":38.3,"fc":110,"fr":26,"mucosas":"rosadas","hidratacao":"normal","peso":6.3,"escore":5}', null)
) x(casa, nome, ficha, v, valores, nota);

-- Tratamentos contados: cada sessão é uma visita da agenda, com o atendimento dela.
create temp table tratamento_de (casa text, nome text, titulo text, area text, total int, situacao text, objetivo text) on commit drop;
insert into tratamento_de values
  ('vertice', 'Breno Falcato', 'Ombro direito', 'fisioterapia', 9, 'andando', 'Levantar o braço acima da cabeça sem dor'),
  ('vertice', 'Selene Duprat', 'Pescoço', 'fisioterapia', 10, 'andando', 'Dirigir e olhar para os lados sem dor'),
  ('vertice', 'Artur Bicalho', 'Joelho esquerdo, depois da cirurgia', 'fisioterapia', 20, 'andando', 'Voltar a correr'),
  ('vertice', 'Dalila Fróes', 'Coluna lombar', 'fisioterapia', 8, 'andando', 'Ficar sentada o dia de trabalho inteiro'),
  ('vertice', 'Lorenzo Maia', 'Fala', 'fono', 20, 'andando', 'Ser entendido na escola'),
  ('vertice', 'Hélio Pimentel', 'Deglutição', 'fono', 12, 'andando', 'Comer sem engasgar'),
  ('vertice', 'Cora Belmonte', 'Som do R', 'fono', 16, 'andando', 'Falar o próprio nome'),
  ('vertice', 'Zuleica Prado', 'Rotina em casa', 'terapia_ocupacional', 10, 'andando', 'Fazer o próprio café e se vestir'),
  ('vertice', 'Murilo Assis', 'Mão esquerda', 'terapia_ocupacional', 10, 'parado', 'Voltar a digitar com as duas mãos'),
  ('vertice', 'Tarsila Gomes', 'Coordenação das mãos', 'terapia_ocupacional', 12, 'andando', 'Amarrar o tênis e usar a tesoura'),
  ('ipe', 'Clara Mendonça', 'Acompanhamento semanal', 'psicologia', 12, 'andando', null),
  ('ipe', 'Rafael Tinoco', 'Acompanhamento semanal', 'psicologia', 12, 'andando', null),
  ('ipe', 'Lídia Barcelos', 'Acompanhamento semanal', 'psicologia', 9, 'andando', 'Dormir melhor e voltar às caminhadas'),
  ('ipe', 'Tadeu Vilar', 'Acompanhamento quinzenal', 'psicologia', 10, 'andando', null),
  ('ipe', 'Bianca Serrano', 'Acompanhamento por vídeo', 'psicologia', 12, 'andando', null),
  ('ipe', 'Melina Castro', 'Acompanhamento semanal', 'psicologia', 10, 'andando', null),
  ('ipe', 'Enzo Barreto', 'Acompanhamento por vídeo', 'psicologia', 8, 'parado', null),
  ('ipe', 'Jorge Amparo', 'Acompanhamento quinzenal', 'psicologia', 3, 'terminado', null),
  ('alva', 'Verônica Salles', 'Manchas do rosto', 'estetica', 5, 'andando', 'Uniformizar o tom da pele'),
  ('alva', 'Aline Montes', 'Marcas de espinha', 'estetica', 6, 'andando', null),
  ('alva', 'Janete Paiva', 'Hidratação', 'estetica', 6, 'andando', 'Pele sem repuxar'),
  ('alva', 'Osvaldo Rangel', 'Calos dos pés', 'podologia', 8, 'andando', 'Andar sem dor no fim do dia'),
  ('alva', 'Wagner Dias', 'Unha do dedão direito', 'podologia', 4, 'andando', 'Voltar ao futebol');

create function pg_temp.prontuario(p_casa text) returns void language plpgsql as $$
begin
  perform set_config('app.clinica', md5(p_casa)::uuid::text, true);
  insert into avaliacoes (clinica_id, id, paciente_id, ficha, quando, valores, contas, faltou, nota, feita_por)
    select c.clinica_id, pg_temp.id('ficha/' || f.nome || f.ficha || f.v), c.paciente_id, f.ficha, c.inicio + interval '10 minutes', f.valores, f.contas, f.faltou, f.nota, p.usuario_id
    from ficha_de f join compromissos c on c.clinica_id = clinica_atual() and c.id = pg_temp.id('visita/' || f.nome || f.v) and c.situacao = 'finalizado'
      join profissionais p on p.clinica_id = c.clinica_id and p.id = c.profissional_id where f.casa = p_casa on conflict do nothing;
  insert into tratamentos (clinica_id, id, paciente_id, nome, area, total, objetivo, profissional_id, situacao, criado_por, criado_em)
    select clinica_atual(), pg_temp.id('tratamento/' || t.nome), pg_temp.id('pac/' || t.nome), t.titulo, t.area, t.total, t.objetivo, pg_temp.id('prof/' || p.prof), t.situacao, pg_temp.id(p.prof),
           (select min(c.inicio) from compromissos c where c.clinica_id = clinica_atual() and c.paciente_id = pg_temp.id('pac/' || t.nome))
    from tratamento_de t join pessoa_de p on p.casa = t.casa and p.nome = t.nome where t.casa = p_casa on conflict do nothing;
  insert into tratamento_sessoes (clinica_id, id, tratamento_id, quando, como, atendimento_id, nota, marcada_por)
    select c.clinica_id, pg_temp.id('sessao/' || t.nome || v), pg_temp.id('tratamento/' || t.nome), coalesce(a.encerrado_em, c.inicio), case c.situacao when 'faltou' then 'faltou' else 'feita' end, a.id,
           case when c.situacao = 'faltou' then 'Avisou no mesmo dia' end, pg_temp.id(p.prof)
    from tratamento_de t join pessoa_de p on p.casa = t.casa and p.nome = t.nome cross join lateral generate_series(1, p.vezes) v
      join compromissos c on c.clinica_id = clinica_atual() and c.id = pg_temp.id('visita/' || t.nome || v) left join atendimentos a on a.clinica_id = c.clinica_id and a.compromisso_id = c.id
    where t.casa = p_casa on conflict do nothing;
end $$;
select pg_temp.prontuario(c) from unnest('{horta,vertice,ipe,alva,quintal}'::text[]) c;

-- Alva: mapas de aplicação com o lote em cada ponto. O de hoje da Verônica parte do que foi feito há doze semanas.
select set_config('app.clinica', md5('alva')::uuid::text, true);
insert into aplicacoes (clinica_id, id, paciente_id, quando, desenho, pontos, limites, feita_por)
select clinica_atual(), pg_temp.id('aplicacao/' || nome), pg_temp.id('pac/' || nome), pg_temp.as_horas(pg_temp.dia_util(ha), '15:20'), 'rosto',
       jsonb_agg(jsonb_build_object('id', 'p' || i, 'x', x, 'y', y, 'produto', 'Produto Exemplo A', 'lote', lote, 'validade', to_char(pg_temp.hoje() + 60, 'YYYY-MM-DD'), 'quantidade', q, 'unidade', 'U',
         'plano', null, 'nota', null) order by i), '[{"produto": "Produto Exemplo A", "maximo": 25}]', pg_temp.id('noemi')
from (values ('Verônica Salles', 84, 'EX-A21', 1, 0.42, 0.22, 4), ('Verônica Salles', 84, 'EX-A21', 2, 0.50, 0.24, 4), ('Verônica Salles', 84, 'EX-A21', 3, 0.58, 0.22, 4),
             ('Verônica Salles', 84, 'EX-A21', 4, 0.30, 0.38, 3), ('Verônica Salles', 84, 'EX-A21', 5, 0.70, 0.38, 3),
             ('Heloísa Brum', 26, 'EX-A34', 1, 0.30, 0.38, 4), ('Heloísa Brum', 26, 'EX-A34', 2, 0.70, 0.38, 4), ('Heloísa Brum', 26, 'EX-A34', 3, 0.50, 0.26, 5)) p(nome, ha, lote, i, x, y, q)
group by nome, ha on conflict do nothing;
insert into alergias (clinica_id, id, paciente_id, substancia, reacao, gravidade, registrada_por) values
  (clinica_atual(), pg_temp.id('al/aline'), pg_temp.id('pac/Aline Montes'), 'Ácido salicílico', 'Vermelhidão e ardor', 'moderada', pg_temp.id('noemi')) on conflict do nothing;

-- Horta: alimento da casa, receitas de cozinha, dois planos valendo, um rascunho e um modelo.
select set_config('app.clinica', md5('horta')::uuid::text, true);
insert into alergias (clinica_id, id, paciente_id, substancia, reacao, gravidade, registrada_por) values
  (clinica_atual(), pg_temp.id('al/davi'), pg_temp.id('pac/Davi Moreno'), 'Amendoim', 'Coceira na boca', 'moderada', pg_temp.id('lia')) on conflict do nothing;
insert into alimentos_da_clinica (clinica_id, id, nome, grupo, por_100g, medidas, criado_por) values
  (clinica_atual(), pg_temp.id('alimento/pao'), 'Pão de forma da padaria, exemplo', 'Cereais e derivados', '{"kcal":250,"proteina":9,"carbo":48,"gordura":3,"fibra":5}', '[{"nome":"fatia","gramas":25}]', pg_temp.id('lia'))
on conflict do nothing;
insert into receitas_de_cozinha (clinica_id, id, nome, porcoes, gramas, ingredientes, preparo, minutos, alergenos, criado_por)
select clinica_atual(), pg_temp.id('receita/' || r.nome), r.nome, r.porcoes, r.gramas,
       (select jsonb_agg(jsonb_build_object('alimento_id', a.id, 'nome', a.nome, 'gramas', x.g, 'medida', null, 'quantidade', null) order by x.o)
          from (values ('Panqueca de banana com aveia', 1, 'Banana, prata, crua', 100), ('Panqueca de banana com aveia', 2, 'Ovo, de galinha, inteiro, cozido, 10 minutos', 50), ('Panqueca de banana com aveia', 3, 'Aveia, flocos, crua', 40),
                       ('Creme de abóbora com frango', 1, 'Abóbora, cabotian, cozida', 400), ('Creme de abóbora com frango', 2, 'Frango, peito, sem pele, cozido', 200), ('Creme de abóbora com frango', 3, 'Azeite, de oliva, extra virgem', 10),
                       ('Salada de lentilha', 1, 'Lentilha, cozida', 300), ('Salada de lentilha', 2, 'Tomate, com semente, cru', 120), ('Salada de lentilha', 3, 'Cenoura, crua', 80), ('Salada de lentilha', 4, 'Azeite, de oliva, extra virgem', 15)) x(r, o, nome, g)
          join alimentos a using (nome) where x.r = r.nome),
       r.preparo, r.minutos, r.alergenos::text[], pg_temp.id('lia')
from (values ('Panqueca de banana com aveia', 2, 180, 'Amasse a banana, junte o ovo e a aveia e doure dos dois lados em fogo baixo.', 15, '{Ovo,Aveia}'),
             ('Creme de abóbora com frango', 3, 600, 'Bata a abóbora com um pouco da água do cozimento, junte o frango desfiado e aqueça. Finalize com o azeite.', 30, '{}'),
             ('Salada de lentilha', 4, 510, 'Misture a lentilha fria com o tomate e a cenoura ralada. Tempere com o azeite e limão.', 20, '{}')) r(nome, porcoes, gramas, preparo, minutos, alergenos)
on conflict do nothing;

create temp table plano_de (k text, pac text, nome text, situacao text, ha int, meta jsonb, orientacoes text) on commit drop;
insert into plano_de values
  ('rute', 'Rute Marques', 'Rotina com mais fibras', 'valendo', 21, '{"kcal":1500,"proteina":90,"carbo":190,"gordura":40}', 'Beba água ao longo do dia. Se um horário não der, junte com o próximo e siga em frente.'),
  ('davi', 'Davi Moreno', 'Mais energia para o treino', 'valendo', 14, '{"kcal":2400,"proteina":140,"carbo":300,"gordura":70}', 'No dia de treino, faça o lanche uma hora antes. Durma antes das onze.'),
  ('celina', 'Celina Braga', 'Jantar mais leve', 'rascunho', 0, null, 'Combinar com ela se o jantar pode ser às 19h.'),
  ('modelo', null, 'Quatro refeições, base', 'rascunho', 0, null, 'Troque as frutas pela que estiver na estação.');
create temp table refeicao_de (k text, r int, nome text, hora text, nota text) on commit drop;
insert into refeicao_de
select k, r, nome, hora, nota from unnest('{rute,davi,celina,modelo}'::text[]) k,
  (values (1, 'Café da manhã', '07:30', null), (2, 'Almoço', '12:30', 'Comece pela salada, sem pressa.'), (3, 'Lanche', '16:00', null), (4, 'Jantar', '19:30', null)) x(r, nome, hora, nota);
create temp table item_de (k text, r int, o int, nome text, g numeric, trocas text[]) on commit drop;
insert into item_de values
  ('rute', 1, 1, 'Iogurte, natural, desnatado', 200, '{}'), ('rute', 1, 2, 'Aveia, flocos, crua', 40, '{}'), ('rute', 1, 3, 'Mamão, Papaia, cru', 150, '{"Banana, prata, crua:61"}'),
  ('rute', 2, 1, 'Arroz, integral, cozido', 180, '{"Arroz, tipo 1, cozido:174"}'), ('rute', 2, 2, 'Feijão, carioca, cozido', 140, '{}'), ('rute', 2, 3, 'Frango, peito, sem pele, grelhado', 120, '{}'),
  ('rute', 2, 4, 'Brócolis, cozido', 80, '{"Abóbora, cabotian, cozida:42"}'), ('rute', 2, 5, 'Azeite, de oliva, extra virgem', 10, '{}'), ('rute', 3, 1, 'Maçã, Fuji, com casca, crua', 130, '{}'),
  ('rute', 4, 1, 'Batata, doce, cozida', 220, '{}'), ('rute', 4, 2, 'Ovo, de galinha, inteiro, cozido, 10 minutos', 100, '{}'), ('rute', 4, 3, 'Alface, crespa, crua', 60, '{}'),
  ('davi', 1, 1, 'Pão, trigo, forma, integral', 100, '{}'), ('davi', 1, 2, 'Ovo, de galinha, inteiro, cozido, 10 minutos', 150, '{}'), ('davi', 1, 3, 'Banana, prata, crua', 120, '{"Mamão, Papaia, cru:290"}'), ('davi', 1, 4, 'Leite, de vaca, desnatado, UHT', 200, '{}'),
  ('davi', 2, 1, 'Arroz, tipo 1, cozido', 250, '{}'), ('davi', 2, 2, 'Feijão, preto, cozido', 200, '{}'), ('davi', 2, 3, 'Carne, bovina, patinho, sem gordura, grelhado', 160, '{"Frango, peito, sem pele, grelhado:220"}'),
  ('davi', 2, 4, 'Tomate, com semente, cru', 100, '{}'), ('davi', 2, 5, 'Azeite, de oliva, extra virgem', 15, '{}'), ('davi', 3, 1, 'Iogurte, natural', 200, '{}'), ('davi', 3, 2, 'Aveia, flocos, crua', 50, '{}'), ('davi', 3, 3, 'Mel, de abelha', 15, '{}'),
  ('davi', 4, 1, 'Mandioca, cozida', 250, '{}'), ('davi', 4, 2, 'Frango, peito, sem pele, grelhado', 150, '{}'), ('davi', 4, 3, 'Couve, manteiga, refogada', 80, '{}'),
  ('celina', 1, 1, 'Pão, trigo, forma, integral', 50, '{}'), ('celina', 1, 2, 'Queijo, minas, frescal', 40, '{}'), ('celina', 2, 1, 'Arroz, integral, cozido', 120, '{}'), ('celina', 2, 2, 'Lentilha, cozida', 120, '{}'),
  ('celina', 2, 3, 'Merluza, filé, assado', 120, '{}'), ('celina', 3, 1, 'Morango, cru', 150, '{}'), ('celina', 4, 1, 'Abóbora, cabotian, cozida', 250, '{}'), ('celina', 4, 2, 'Frango, peito, sem pele, cozido', 90, '{}'),
  ('modelo', 1, 1, 'Pão, trigo, forma, integral', 50, '{}'), ('modelo', 1, 2, 'Ovo, de galinha, inteiro, cozido, 10 minutos', 50, '{}'), ('modelo', 1, 3, 'Mamão, Papaia, cru', 150, '{}'), ('modelo', 2, 1, 'Arroz, integral, cozido', 150, '{}'),
  ('modelo', 2, 2, 'Feijão, carioca, cozido', 120, '{}'), ('modelo', 2, 3, 'Frango, peito, sem pele, grelhado', 120, '{}'), ('modelo', 2, 4, 'Cenoura, crua', 60, '{}'), ('modelo', 3, 1, 'Iogurte, natural, desnatado', 170, '{}'),
  ('modelo', 4, 1, 'Batata, doce, cozida', 180, '{}'), ('modelo', 4, 2, 'Pescada, branca, crua', 130, '{}'), ('modelo', 4, 3, 'Alface, crespa, crua', 60, '{}');
do $$ declare t text; begin
  select string_agg(nome, '; ') into t from item_de where nome not in (select nome from alimentos);
  if t is not null then raise exception 'fora do catálogo de alimentos: %', t; end if;
end $$;
-- O plano que vale leva os alimentos e o texto do celular junto, como o servidor faz.
with tr as (select i.k, i.r, i.o, t.n, a.id, a.nome, split_part(t.t, ':', 2)::float8 as g
    from item_de i, unnest(i.trocas) with ordinality t(t, n) join alimentos a on a.nome = split_part(t.t, ':', 1)),
  ref as (select f.k, jsonb_agg(jsonb_build_object('id', pg_temp.id('plano/' || f.k || f.r), 'nome', f.nome, 'hora', f.hora, 'nota', f.nota, 'itens',
      (select jsonb_agg(jsonb_build_object('id', pg_temp.id('plano/' || i.k || i.r || '/' || i.o), 'alimento_id', a.id, 'nome', a.nome, 'gramas', i.g::float8, 'medida', null, 'quantidade', null, 'trocas',
          coalesce((select jsonb_agg(jsonb_build_object('alimento_id', tr.id, 'nome', tr.nome, 'gramas', tr.g, 'medida', null, 'quantidade', null) order by tr.n) from tr where tr.k = i.k and tr.r = i.r and tr.o = i.o), '[]')) order by i.o)
        from item_de i join alimentos a using (nome) where i.k = f.k and i.r = f.r)) order by f.r) as l from refeicao_de f group by f.k),
  usados as (select i.k, a.* from item_de i join alimentos a using (nome) union select tr.k, a.* from tr join alimentos a using (id)),
  gela as (select k, jsonb_object_agg(id, jsonb_build_object('id', id, 'nome', nome, 'grupo', grupo, 'fonte', fonte, 'por_100g', por_100g, 'medidas', '[]'::jsonb, 'proprio', false)) as l from usados group by k),
  compras as (select k, jsonb_agg(jsonb_build_object('nome', grupo, 'itens', l) order by sem_acento(grupo)) as l from (
      select k, grupo, jsonb_agg(jsonb_build_object('nome', nome, 'gramas', g * 7, 'medida', null, 'quantidade', null) order by sem_acento(nome)) as l
      from (select i.k, a.grupo, a.nome, sum(i.g)::float8 as g from item_de i join alimentos a using (nome) group by 1, 2, 3) s group by 1, 2) c group by k),
  soma as (select i.k, round(sum(i.g * (a.por_100g ->> 'kcal')::numeric / 100))::int as kcal from item_de i join alimentos a using (nome) group by 1)
insert into planos_alimentares (clinica_id, id, paciente_id, modelo, nome, situacao, meta, kcal, refeicoes, orientacoes, de, ate, alimentos, celular, profissional_id, valendo_em, criado_por)
select clinica_atual(), pg_temp.id('plano/' || p.k), pg_temp.id('pac/' || p.pac), p.pac is null, p.nome, p.situacao, p.meta, soma.kcal, ref.l, p.orientacoes, d.de, d.de + 60, case when d.vale then gela.l end,
       case when d.vale then jsonb_build_object('nome', p.nome, 'por', jsonb_build_object('nome', 'Lia Prado', 'conselho', 'CRN 12345 SP'), 'de', to_jsonb(d.de), 'ate', to_jsonb(d.de + 60),
         'orientacoes', p.orientacoes, 'refeicoes', ref.l, 'compras', jsonb_build_object('grupos', compras.l), 'compras_dias', 7, 'receitas', '[]'::jsonb) end,
       case when d.vale then pg_temp.id('prof/lia') end, case when d.vale then now() - make_interval(days => p.ha) end, pg_temp.id('lia')
from plano_de p join ref using (k) join gela using (k) join compras using (k) join soma using (k),
     lateral (select p.situacao = 'valendo' as vale, case when p.situacao = 'valendo' then pg_temp.hoje() - p.ha end as de) d
on conflict do nothing;
insert into alimento_usos (clinica_id, alimento_id, vezes)
select clinica_atual(), k::uuid, count(*) from planos_alimentares p, jsonb_object_keys(p.alimentos) k where p.clinica_id = clinica_atual() and p.situacao = 'valendo' group by 2 on conflict do nothing;

-- Quintal: vacinas com uma vencendo e outra atrasada, e dois internados com o que fazer em cada hora.
select set_config('app.clinica', md5('quintal')::uuid::text, true);
insert into vacinas (clinica_id, id, paciente_id, vacina, dose, aplicada_em, lote, fabricante, validade, local, fora, proxima_em, registrada_por)
select clinica_atual(), pg_temp.id('vacina/' || k), pg_temp.id('pac/' || bicho), v, dose, pg_temp.hoje() - ha, lote, case when lote is not null then 'Laboratório Exemplo' end, case when lote is not null then pg_temp.hoje() + 200 end,
       case when lote is not null then 'Pata de trás, direita' else 'Outra clínica' end, lote is null, pg_temp.hoje() + prox, pg_temp.id('yara')
from (values ('thor-raiva', 'Thor', 'Raiva', 'Reforço do ano', 360, 'EX-7710', 5), ('thor-v10', 'Thor', 'Múltipla do cão', 'Reforço do ano', 40, 'EX-7802', 325),
             ('nina-raiva', 'Nina', 'Raiva', 'Reforço do ano', 372, null, -7), ('mingau-v4', 'Mingau', 'Múltipla do gato', 'Reforço do ano', 60, 'EX-7655', 305),
             ('tapioca-1', 'Tapioca', 'Múltipla do gato', '1ª dose', 21, 'EX-7820', null), ('tapioca-2', 'Tapioca', 'Múltipla do gato', '2ª dose', 0, 'EX-7820', 21),
             ('bolota-raiva', 'Bolota', 'Raiva', 'Reforço do ano', 90, 'EX-7710', 275), ('farofa-v10', 'Farofa', 'Múltipla do cão', 'Reforço do ano', 340, 'EX-7431', 25)) x(k, bicho, v, dose, ha, lote, prox)
on conflict do nothing;
insert into internacoes (clinica_id, id, paciente_id, box, motivo, desde, por) values
  (clinica_atual(), pg_temp.id('int/fuba'), pg_temp.id('pac/Fubá'), 'Box 1', 'Vômito há dois dias, em observação.', now() - interval '20 hours', pg_temp.id('yara')),
  (clinica_atual(), pg_temp.id('int/mingau'), pg_temp.id('pac/Mingau'), 'Gatil 2', 'Recuperação depois do procedimento de ontem.', now() - interval '26 hours', pg_temp.id('yara')) on conflict do nothing;
insert into internacao_cuidados (clinica_id, id, internacao_id, texto, a_cada_h, desde)
select clinica_atual(), pg_temp.id('cui/' || i || t), pg_temp.id('int/' || i), t, h, now() - interval '20 hours'
from (values ('fuba', 'Temperatura', 6), ('fuba', 'Conferir o soro', 2), ('fuba', 'Oferecer água', 4), ('mingau', 'Olhar o curativo', 8), ('mingau', 'Oferecer comida', 6)) x(i, t, h) on conflict do nothing;
-- Um atrasado, um quase na hora e o resto em dia.
insert into internacao_feitos (clinica_id, id, internacao_id, cuidado_id, texto, quando, por, nota)
select clinica_atual(), pg_temp.id('fez/' || i || t || atras), pg_temp.id('int/' || i), pg_temp.id('cui/' || i || t), t, now() - make_interval(mins => atras), pg_temp.id('ciro'), nota
from (values ('fuba', 'Temperatura', 500, null), ('fuba', 'Temperatura', 130, 'Tranquila, sem febre.'), ('fuba', 'Conferir o soro', 145, null), ('fuba', 'Oferecer água', 200, 'Bebeu um pouco.'),
             ('mingau', 'Olhar o curativo', 100, 'Seco e limpo.'), ('mingau', 'Oferecer comida', 330, 'Comeu metade.')) x(i, t, atras, nota) on conflict do nothing;

-- O que cada uma escreve sempre, a um `/` de distância.
insert into frases (clinica_id, id, atalho, texto)
select md5(casa)::uuid, md5(casa || '/frase/' || atalho)::uuid, atalho, texto
from (values ('horta', 'retorno', 'Retorno em ___ dias, com a anotação do que comeu.'), ('horta', 'agua', 'Beber ___ copos de água ao longo do dia.'),
             ('vertice', 'casa', 'Fazer em casa ___ séries de ___, uma vez por dia.'), ('vertice', 'sem-dor', 'Terminou a sessão sem dor.'),
             ('ipe', 'combinado', 'Combinado para a semana: ___.'), ('alva', 'protetor', 'Protetor solar todos os dias, de manhã e no almoço.'),
             ('alva', 'pes', 'Olhar os pés todos os dias e avisar se abrir ferida.'), ('quintal', 'normal', 'Comendo e bebendo normal, sem vômito e sem diarreia.'),
             ('quintal', 'volta', 'Voltar em ___ dias, antes se parar de comer.')) x(casa, atalho, texto)
where set_config('app.clinica', md5(casa)::uuid::text, true) is not null on conflict do nothing;
commit;

-- Vigilância da Lumiar: dois meses de temperatura, ocorrências, papéis e lotes. Tudo é inventado.
-- Rode depois de `exemplo.sql`. O sorteio sai do próprio texto: rodar de novo não muda nada.
begin;
do $$ begin
  if not exists (select 1 from clinicas where id = md5('lumiar')::uuid) then raise exception 'rode exemplo.sql antes'; end if;
end $$;
select set_config('app.clinica', md5('lumiar')::uuid::text, true);
insert into modulos_clinica (clinica_id, modulo, estado) values (clinica_atual(), 'vigilancia', 'ligado'), (clinica_atual(), 'esterilizacao', 'ligado')
on conflict (clinica_id, modulo) do update set estado = 'ligado';

insert into vig_aparelhos (clinica_id, id, nome, onde, tipo, de, ate, turnos, todo_dia, calibrado_ate, revisado_ate, criado_em)
select clinica_atual(), md5('lumiar/vig/' || k)::uuid, n, o, t, de, ate, tu::text[], td, h + cal, h + rev, now() - interval '40 days'
from (select (now() at time zone 'America/Sao_Paulo')::date as h) d, (values
  ('vacina', 'Geladeira de vacina', 'Sala de procedimentos', 'geladeira_vacina', 2, 8, '{manha,tarde}', false, 143, null::int),
  ('remedio', 'Geladeira de medicamento', 'Farmácia', 'geladeira_medicamento', 2, 8, '{manha,tarde}', false, 18, null),
  ('farmacia', 'Farmácia', 'Corredor', 'ambiente', 15, 30, '{manha,tarde}', false, 200, null),
  ('autoclave', 'Autoclave', 'Expurgo', 'autoclave', null, null, '{}', false, 96, 61)) x(k, n, o, t, de, ate, tu, td, cal, rev)
on conflict do nothing;

-- Trinta e cinco dias de leitura nos turnos que a clínica abre. Um ou outro ficou sem, e um dia a de medicamento esquentou.
insert into vig_leituras (clinica_id, id, aparelho_id, quando, atual, minima, maxima, por)
select clinica_atual(), md5('lumiar/leitura/' || k || dia || turno)::uuid, md5('lumiar/vig/' || k)::uuid, q,
  case when k = 'remedio' and dia = quente and turno = 'tarde' then 10.4 else v end,
  case when k = 'vacina' and turno = 'manha' then v - 0.6 - (s % 5) / 10.0 end, case when k = 'vacina' and turno = 'manha' then v + 0.7 + (s % 7) / 10.0 end,
  md5('lumiar/' || case when s % 3 = 0 then 'bia' else 'paula' end)::uuid
from (select *, (dia + make_interval(mins => m + s % 40)) at time zone 'America/Sao_Paulo' as q, base + (s % 13) / 10.0 as v from (
    select h, quente, d::date as dia, k, base, turno, m, ('x' || substr(md5(k || d::date || turno), 1, 7))::bit(28)::int as s
    from (select h, h - 8 - greatest(0, extract(isodow from h - 8)::int - 5) as quente from (select (now() at time zone 'America/Sao_Paulo')::date as h) x) a, generate_series(h - 35, h, interval '1 day') d,
      (values ('vacina', 4.2), ('remedio', 4.6), ('farmacia', 22.1)) p(k, base), (values ('manha', 490), ('tarde', 850)) t(turno, m)
    where extract(isodow from d) < 6 or (extract(isodow from d) = 6 and turno = 'manha')) y) z
where q < now() and (dia < h or turno = 'manha') and (s % 19 <> 0 or dia = h or (k = 'remedio' and dia = quente)) and not exists (select from vig_leituras where clinica_id = clinica_atual())
order by q
on conflict do nothing;
update vig_ocorrencias set acao = 'Passei tudo para a geladeira de vacina e chamei a manutenção. Avisei a Dra. Marina antes de usar o que estava lá.',
    responsavel_id = md5('lumiar/paula')::uuid, prazo = (aberta_em at time zone 'America/Sao_Paulo')::date + 1,
    conferida_em = aberta_em + interval '19 hours', conferida_por = md5('lumiar/sofia')::uuid, como_ficou = 'Borracha da porta trocada. Duas leituras seguidas dentro da faixa.'
  where clinica_id = clinica_atual() and origem = 'leitura' and conferida_em is null and aparelho_id = md5('lumiar/vig/remedio')::uuid;

insert into vig_ocorrencias (clinica_id, id, o_que, origem, aberta_em, por, acao, responsavel_id, prazo)
select clinica_atual(), md5('lumiar/ocorrencia/' || k)::uuid, o, 'pessoa', now() - make_interval(days => d), md5('lumiar/' || p)::uuid, a, md5('lumiar/' || r)::uuid, (now() at time zone 'America/Sao_Paulo')::date + pz
from (values ('pia', 'A torneira da sala de procedimentos não fecha direito', 3, 'paula', 'Fechei o registro e chamei o encanador.', 'bia', 1),
             ('descarte', 'Coletor de perfurocortante passou da linha', 1, 'bia', null, null, null)) x(k, o, d, p, a, r, pz)
on conflict do nothing;

insert into vig_listas (clinica_id, id, nome, itens, cada_dias, criado_em) values
  (clinica_atual(), md5('lumiar/lista/abertura')::uuid, 'Abertura da sala de procedimentos',
   '[{"id":"a1","texto":"A maca foi limpa?"},{"id":"a2","texto":"Há sabonete e papel na pia?"},{"id":"a3","texto":"O coletor de perfurocortante está abaixo da linha?"},{"id":"a4","texto":"O carrinho está completo?"}]', 1, now() - interval '40 days')
on conflict do nothing;
insert into vig_respostas (clinica_id, id, lista, nome, quando, por, itens, sim, nao)
select clinica_atual(), md5('lumiar/resposta/abertura')::uuid, id::text, nome, now() - interval '1 day', md5('lumiar/paula')::uuid,
  (select jsonb_agg(i || jsonb_build_object('resposta', case when i->>'id' = 'a3' then 'nao' else 'sim' end, 'nota', null)) from jsonb_array_elements(itens) i), 3, 1
from vig_listas where clinica_id = clinica_atual() and id = md5('lumiar/lista/abertura')::uuid on conflict do nothing;

insert into vig_papeis (clinica_id, id, nome, tipo, numero, onde, vence_em, criado_em)
select clinica_atual(), md5('lumiar/papel/' || k)::uuid, n, t, nu, o, (now() at time zone 'America/Sao_Paulo')::date + d, now() - interval '40 days'
from (values ('licenca', 'Licença sanitária', 'licenca', 'EX-0412', 'Quadro da recepção', 52), ('agua', 'Limpeza da caixa d''água', 'agua', null, 'Pasta azul da recepção', 6),
  ('pragas', 'Controle de pragas', 'pragas', 'EX-77', 'Pasta azul da recepção', -4), ('alvara', 'Alvará de funcionamento', 'alvara', 'EX-2210', 'Quadro da recepção', 211),
  ('residuos', 'Plano de resíduos', 'residuos', null, 'Pasta azul da recepção', 154), ('treino', 'Treinamento de higiene das mãos', 'treinamento', null, 'Rede, pasta Equipe', 27)) x(k, n, t, nu, o, d)
on conflict do nothing;

-- Cinco lotes: três liberados, um reprovado depois de usado e o de hoje esperando o indicador.
do $$ declare c uuid := clinica_atual(); paula uuid := md5('lumiar/paula')::uuid; r record; l uuid; q timestamptz; i int; begin
  if exists (select from vig_ciclos where clinica_id = c) then return; end if;
  for r in select * from (values ('a', 12, 'solta'), ('b', 7, 'solta'), ('c', 5, 'reprova'), ('d', 1, 'solta'), ('e', 0, 'espera')) x(k, d, como) loop
    l := md5('lumiar/lote/' || r.k)::uuid; q := now() - make_interval(days => r.d, mins => 45);
    insert into vig_ciclos (clinica_id, id, numero, aparelho_id, quando, por, metodo, biologico) values (c, l, null, md5('lumiar/vig/autoclave')::uuid, q, paula, 'Vapor, 134 °C, 5 min', case when r.k in ('c', 'd') then 'incubando' end);
    for i in 1..9 loop
      insert into vig_pacotes (clinica_id, id, ciclo_id, n, codigo, o_que, vence_em) values (c, md5('lumiar/pacote/' || r.k || i)::uuid, l, i, '', case when i < 5 then 'Kit curativo' when i < 8 then 'Kit retirada de pontos' else 'Pinça avulsa' end,
        (q at time zone 'America/Sao_Paulo')::date + case when i < 8 then 30 else 7 end);
    end loop;
    if r.como = 'espera' then continue; end if;
    update vig_ciclos set quimico = 'passou', situacao = 'liberado', liberado_em = q + interval '50 minutes', liberado_por = paula, versao = versao + 1 where clinica_id = c and id = l;
    insert into vig_usos (clinica_id, id, pacote_id, paciente_id, quando, por)
      select c, md5('lumiar/uso/' || r.k || o)::uuid, md5('lumiar/pacote/' || r.k || o)::uuid, p.id, q + make_interval(hours => 1 + o::int), paula
      from (select id, row_number() over (order by nome) as o from pacientes where clinica_id = c and nome <> 'Nair Coelho') p where o <= case when r.k = 'd' then 0 else 2 end;
    if r.como = 'reprova' then
      update vig_ciclos set biologico = 'positivo', situacao = 'reprovado', reprovado_em = q + interval '2 days', reprovado_por = paula, motivo = 'Indicador biológico positivo', versao = versao + 1 where clinica_id = c and id = l;
    end if;
  end loop;
end $$;
commit;
