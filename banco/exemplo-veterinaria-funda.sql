-- O que cada profissão tem de mais fundo, com gente e bicho inventados: prevenção, cirurgia e óbito na Quintal
-- (veterinária), mapa do pé na Alva (podologia), boca e garganta e a casa por cômodos na Vértice (fono e terapia
-- ocupacional) e a prescrição de cuidado na Ipê (psicologia). Roda depois de `banco/exemplo-areas.sql`. Rodar de novo não duplica.
begin;
create function pg_temp.id(coisa text) returns uuid language sql stable as $$
  select md5((select slug from clinicas where id = clinica_atual()) || '/' || coisa)::uuid
$$;
create function pg_temp.hoje() returns date language sql stable as $$ select (now() at time zone 'America/Sao_Paulo')::date $$;
create function pg_temp.as_horas(d date, h time) returns timestamptz language sql stable as $$ select (d + h) at time zone 'America/Sao_Paulo' $$;

-- ---------------------------------------------------------------------------------------------------------
-- Quintal
-- ---------------------------------------------------------------------------------------------------------
select set_config('app.clinica', md5('quintal')::uuid::text, true);
insert into modulos_clinica (clinica_id, modulo, estado)
  select clinica_atual(), m, 'ligado' from unnest('{cirurgia_animal,fotos_comparadas}'::text[]) m where exists (select 1 from clinicas where id = clinica_atual())
  on conflict do nothing;

insert into prevencoes (clinica_id, id, paciente_id, tipo, produto, dado_em, peso_kg, proxima_em, em_casa, por, criada_em)
select clinica_atual(), pg_temp.id('prevencao/' || k), p.id, tipo, produto, pg_temp.hoje() - ha, kg, pg_temp.hoje() - ha + de_novo, casa, u.id, now() - ha * interval '1 day'
from (values
    ('thor1', 'Thor', 'vermifugo', 'Vermífugo Exemplo, comprimido', 95, 34.7, 90, false),
    ('thor2', 'Thor', 'pulgas', 'Antipulgas Exemplo, comprimido', 24, 33.6, 30, true),
    ('mingau1', 'Mingau', 'pulgas', 'Antipulgas Exemplo, pipeta', 40, 5.2, 30, false),
    ('fuba1', 'Fubá', 'outro', 'Coleira repelente Exemplo', 170, 14.0, 180, false),
    ('nina1', 'Nina', 'vermifugo', 'Vermífugo Exemplo, pasta', 60, 3.7, 90, false),
    ('bolota1', 'Bolota', 'carrapato', 'Carrapaticida Exemplo', 12, 6.3, 84, true),
    ('tapioca1', 'Tapioca', 'vermifugo', 'Vermífugo Exemplo, pasta', 8, 1.9, 15, false)
  ) x(k, bicho, tipo, produto, ha, kg, de_novo, casa)
  join pacientes p on p.clinica_id = clinica_atual() and p.id = pg_temp.id('pac/' || bicho)
  join usuarios u on u.clinica_id = clinica_atual() and u.id = pg_temp.id('ciro')
on conflict do nothing;

-- A limpeza de dentes do Mingau, inteira, e a de hoje, em preparo. O ponto só entra com a cirurgia aberta: ela fecha no fim.
insert into cirurgias (clinica_id, id, paciente_id, procedimento, situacao, marcada_para, jejum_desde, risco, equipe, checagem, comecou_em, terminou_em, criada_por, criada_em)
select clinica_atual(), pg_temp.id('cirurgia/mingau'), p.id, 'Limpeza dos dentes com extração de um pré-molar', 'recuperacao',
  pg_temp.as_horas(pg_temp.hoje() - 34, '09:00'), pg_temp.as_horas(pg_temp.hoje() - 35, '21:00'), 2,
  '[{"papel":"cirurgia","nome":"Dra. Yara Monte"},{"papel":"anestesia","nome":"Dra. Yara Monte"},{"papel":"auxiliar","nome":"Ciro Paz"}]',
  '{"antes":["certo","autorizacao","jejum","peso","alergias","aparelhos","emergencia"],"pausa":["equipe","lugar","antibiotico","material","riscos"],"fim":["contagem","dor","aquecido","vigia"]}',
  pg_temp.as_horas(pg_temp.hoje() - 34, '09:05'), pg_temp.as_horas(pg_temp.hoje() - 34, '10:10'), u.id, pg_temp.as_horas(pg_temp.hoje() - 36, '11:00')
from pacientes p join usuarios u on u.clinica_id = p.clinica_id and u.id = pg_temp.id('yara')
where p.clinica_id = clinica_atual() and p.id = pg_temp.id('pac/Mingau')
on conflict do nothing;

insert into cirurgia_linha (clinica_id, id, cirurgia_id, quando, chegou_em, tipo, fc, fr, spo2, temp, pas, etco2, nota, remedio, dose, por)
select clinica_atual(), pg_temp.id('cirurgia/mingau/' || h || tipo), c.id, pg_temp.as_horas(pg_temp.hoje() - 34, h), pg_temp.as_horas(pg_temp.hoje() - 34, h),
  tipo, fc, fr, spo2, temp, pas, etco2, nota, remedio, dose, u.id
from (values
    (time '09:06', 'remedio', null::int, null::int, null::int, null::numeric, null::int, null::int, null, 'Sedativo Exemplo', '0,2 ml no músculo'),
    ('09:12', 'medida', 168, 30, 97, 38.5, 128, null, null, null, null),
    ('09:16', 'remedio', null, null, null, null, null, null, null, 'Indutor Exemplo', '1,1 ml na veia, devagar'),
    ('09:18', 'evento', null, null, null, null, null, null, 'Tubo no lugar, conferido nos dois lados', null, null),
    ('09:20', 'medida', 150, 18, 99, 38.2, 112, 38, null, null, null),
    ('09:25', 'medida', 142, 16, 99, 38.0, 104, 40, null, null, null),
    ('09:30', 'medida', 138, 15, 99, 37.8, 98, 41, null, null, null),
    ('09:35', 'medida', 136, 14, 98, 37.6, 92, 43, null, null, null),
    ('09:37', 'evento', null, null, null, null, null, null, 'Pressão caindo: gás reduzido e soro mais rápido', null, null),
    ('09:40', 'medida', 140, 15, 99, 37.4, 96, 42, null, null, null),
    ('09:45', 'medida', 141, 16, 99, 37.3, 104, 40, null, null, null),
    ('09:50', 'medida', 139, 16, 99, 37.3, 106, 39, null, null, null),
    ('09:54', 'remedio', null, null, null, null, null, null, 'Antes de acordar', 'Analgésico Exemplo', '0,3 ml sob a pele'),
    ('09:55', 'medida', 144, 17, 99, 37.4, 108, 38, null, null, null),
    ('10:00', 'medida', 150, 20, 99, 37.5, 114, 37, null, null, null),
    ('10:05', 'medida', 158, 24, 98, 37.7, 120, null, null, null, null),
    ('10:08', 'evento', null, null, null, null, null, null, 'Tubo retirado, engolindo sozinho', null, null)
  ) x(h, tipo, fc, fr, spo2, temp, pas, etco2, nota, remedio, dose)
  join cirurgias c on c.clinica_id = clinica_atual() and c.id = pg_temp.id('cirurgia/mingau') and c.situacao <> 'encerrada'
  join usuarios u on u.clinica_id = c.clinica_id and u.id = pg_temp.id('ciro')
on conflict do nothing;
update cirurgias set situacao = 'encerrada', encerrada_em = pg_temp.as_horas(pg_temp.hoje() - 34, '10:40'), encerrada_por = pg_temp.id('yara'), profissional_id = pg_temp.id('prof/yara'), versao = versao + 1,
  descricao = e'Limpeza das duas arcadas com ultrassom e polimento. O pré-molar de cima, à esquerda, estava solto e foi extraído. Dois pontos, que caem sozinhos.\n\nA pressão baixou no meio e voltou ao reduzir o gás. Acordou calmo e com boa temperatura.\n\nComida macia por sete dias. Voltar em dez dias para olhar os pontos.'
  where clinica_id = clinica_atual() and id = pg_temp.id('cirurgia/mingau') and situacao <> 'encerrada';

-- A de hoje nasce outra vez a cada rodada, enquanto ninguém mexeu nela.
delete from cirurgias c where clinica_id = clinica_atual() and id = pg_temp.id('cirurgia/fuba') and situacao = 'preparo' and versao = 1
  and not exists (select 1 from cirurgia_linha l where l.clinica_id = c.clinica_id and l.cirurgia_id = c.id);
insert into cirurgias (clinica_id, id, paciente_id, procedimento, marcada_para, jejum_desde, risco, equipe, checagem, criada_por, criada_em)
select clinica_atual(), pg_temp.id('cirurgia/fuba'), p.id, 'Castração', pg_temp.as_horas(pg_temp.hoje(), '13:30'), pg_temp.as_horas(pg_temp.hoje() - 1, '22:00'), 1,
  '[{"papel":"cirurgia","nome":"Dra. Yara Monte"},{"papel":"auxiliar","nome":"Ciro Paz"}]', '{"antes":["certo","autorizacao","jejum"],"pausa":[],"fim":[]}', u.id, now() - interval '2 days'
from pacientes p join usuarios u on u.clinica_id = p.clinica_id and u.id = pg_temp.id('yara')
where p.clinica_id = clinica_atual() and p.id = pg_temp.id('pac/Fubá')
on conflict do nothing;

-- A cadela antiga da Helena, que morreu faz tempo. Fica na ficha, e ninguém liga por causa dela.
insert into pacientes (clinica_id, id, nome, nascimento, criado_em)
  select clinica_atual(), pg_temp.id('pac/Amora'), 'Amora', pg_temp.hoje() - 5600, now() - interval '900 days' from tutores where clinica_id = clinica_atual() and id = pg_temp.id('tutor/helena')
  on conflict do nothing;
insert into animais (clinica_id, paciente_id, tutor_id, especie, raca, sexo, castrado, pelagem, porte, nascimento_estimado)
  select clinica_atual(), pg_temp.id('pac/Amora'), id, 'cao', 'Sem raça definida', 'femea', true, 'Preta com o peito branco', 'Médio', true from tutores where clinica_id = clinica_atual() and id = pg_temp.id('tutor/helena')
  on conflict do nothing;
-- A prevenção antes do óbito: depois dele, a ficha não aceita. O `not exists` é para a segunda rodada.
insert into prevencoes (clinica_id, id, paciente_id, tipo, produto, dado_em, peso_kg, proxima_em, por, criada_em)
  select clinica_atual(), pg_temp.id('prevencao/amora'), p.id, 'vermifugo', 'Vermífugo Exemplo, comprimido', pg_temp.hoje() - 480, 17.2, pg_temp.hoje() - 390, pg_temp.id('ciro'), now() - interval '480 days'
  from pacientes p where p.clinica_id = clinica_atual() and p.id = pg_temp.id('pac/Amora')
    and not exists (select 1 from obitos o where o.clinica_id = p.clinica_id and o.paciente_id = p.id)
  on conflict do nothing;
insert into pacientes_ficha as f (clinica_id, paciente_id, falecido_em)
  select clinica_atual(), id, pg_temp.hoje() - 420 from pacientes where clinica_id = clinica_atual() and id = pg_temp.id('pac/Amora')
  on conflict (clinica_id, paciente_id) do update set falecido_em = excluded.falecido_em where f.falecido_em is null;
insert into obitos (clinica_id, paciente_id, quando, como, nota, por, registrado_em)
  select clinica_atual(), id, pg_temp.hoje() - 420, 'natural', 'Quinze anos. Morreu em casa, dormindo. Helena ligou para contar.', pg_temp.id('yara'), now() - interval '419 days'
  from pacientes where clinica_id = clinica_atual() and id = pg_temp.id('pac/Amora')
  on conflict do nothing;

-- ---------------------------------------------------------------------------------------------------------
-- Alva
-- ---------------------------------------------------------------------------------------------------------
select set_config('app.clinica', md5('alva')::uuid::text, true);
insert into modulos_clinica (clinica_id, modulo, estado)
  select clinica_atual(), m, 'ligado' from unnest('{mapa_pe,fotos_comparadas}'::text[]) m where exists (select 1 from clinicas where id = clinica_atual())
  on conflict do nothing;
insert into pes_achados (clinica_id, id, paciente_id, lado, vista, x, y, tipo, tamanho_mm, nota, situacao, resolvido_em, feita_por, criada_em)
select clinica_atual(), pg_temp.id('pe/' || k), p.id, lado, vista, x, y, tipo, mm, nota, case when sarou is null then 'aberto' else 'resolvido' end,
  now() - sarou * interval '1 day', u.id, now() - ha * interval '1 day'
from (values
    ('norma1', 'Norma Siqueira', 'esquerdo', 'planta', 0.50, 0.91, 'fissura', 14, 'Rachou com o calor. Tem diabetes: olhar todo dia.', 2, null::int),
    ('norma2', 'Norma Siqueira', 'direito', 'planta', 0.47, 0.90, 'calosidade', 20, null, 44, 2),
    ('osvaldo1', 'Osvaldo Rangel', 'direito', 'planta', 0.20, 0.30, 'calo', 6, 'Embaixo do dedinho. Sapato apertado.', 56, 14),
    ('osvaldo2', 'Osvaldo Rangel', 'esquerdo', 'planta', 0.80, 0.30, 'calo', 8, 'Embaixo do dedinho.', 56, null),
    ('wagner1', 'Wagner Dias', 'direito', 'dorso', 0.27, 0.10, 'unha_encravada', null, 'Canto de fora do dedão.', 28, null),
    ('luzia1', 'Luzia Campelo', 'esquerdo', 'dorso', 0.72, 0.12, 'micose', null, 'Unha do dedão grossa e amarelada.', 30, null)
  ) x(k, nome, lado, vista, x, y, tipo, mm, nota, ha, sarou)
  join pacientes p on p.clinica_id = clinica_atual() and p.nome = x.nome
  join usuarios u on u.clinica_id = clinica_atual() and u.id = pg_temp.id('rita')
on conflict do nothing;

-- ---------------------------------------------------------------------------------------------------------
-- Vértice
-- ---------------------------------------------------------------------------------------------------------
select set_config('app.clinica', md5('vertice')::uuid::text, true);
insert into modulos_clinica (clinica_id, modulo, estado)
  select clinica_atual(), m, 'ligado' from unnest('{boca_garganta,casa_comodos}'::text[]) m where exists (select 1 from clinicas where id = clinica_atual())
  on conflict do nothing;
insert into mapa_achados (clinica_id, id, paciente_id, mapa, lugar, tipo, grau, nota, combinado, situacao, resolvido_em, feita_por, criada_em)
select clinica_atual(), pg_temp.id('mapa/' || k), p.id, mapa, lugar, tipo, grau, nota, combinado, case when fim is null then 'aberto' else 'resolvido' end,
  now() - fim * interval '1 day', u.id, now() - ha * interval '1 day'
from (values
    ('helio1', 'Hélio Pimentel', 'nara', 'garganta', 'lingua_base', 'forca', 2, 'Depois do derrame. Empurra pouco o bolo.', 'Língua contra a espátula, 3 vezes de 10.', 28, null::int),
    ('helio2', 'Hélio Pimentel', 'nara', 'garganta', 'epiglote', 'sobra', 2, null, 'Engolir duas vezes a cada colherada.', 28, null),
    ('helio3', 'Hélio Pimentel', 'nara', 'garganta', 'labios', 'forca', 1, 'Escapava pelo canto direito.', null, 35, 7),
    ('cora1', 'Cora Belmonte', 'nara', 'garganta', 'lingua_ponta', 'movimento', 2, 'Não vibra no R.', 'Vibrar a língua na frente do espelho.', 14, null),
    ('zuleica1', 'Zuleica Prado', 'dora', 'casa', 'banheiro', 'sem_apoio', 3, 'Segura no toalheiro para sair do box.', 'Barra presa na parede, no box e ao lado do vaso.', 21, null),
    ('zuleica2', 'Zuleica Prado', 'dora', 'casa', 'banheiro', 'molhado', 2, null, 'Faixa que não escorrega no piso do box, e banco para o banho.', 21, null),
    ('zuleica3', 'Zuleica Prado', 'dora', 'casa', 'sala', 'tapete', 2, null, 'Tirar o tapete, ou prender com fita dos dois lados.', 21, 7),
    ('zuleica4', 'Zuleica Prado', 'dora', 'casa', 'cozinha', 'alcance', 2, 'Sobe no banco para pegar o café.', 'Descer para a altura da cintura o que usa todo dia. Nada de subir em cadeira.', 14, null),
    ('zuleica5', 'Zuleica Prado', 'dora', 'casa', 'corredor', 'escuro', 1, 'Levanta duas vezes por noite.', 'Luz de noite com sensor, e interruptor nas duas pontas.', 14, null)
  ) x(k, nome, quem, mapa, lugar, tipo, grau, nota, combinado, ha, fim)
  join pacientes p on p.clinica_id = clinica_atual() and p.nome = x.nome
  join usuarios u on u.clinica_id = clinica_atual() and u.id = pg_temp.id(x.quem)
on conflict do nothing;
insert into degluticoes (clinica_id, id, paciente_id, nivel, libera, sinais, parou_em, manobra, nota, feita_por, criada_em)
select clinica_atual(), pg_temp.id('prova/' || k), p.id, nivel, libera, sinais::text[], parou, manobra, nota, u.id, now() - ha * interval '1 day'
from (values
    ('h0a', 0, 'nao', '{tosse,voz_molhada}', 'laringe', null, '5 ml no copo.', 28),
    ('h0b', 0, 'nao', '{pigarro}', 'epiglote', 'Queixo para baixo', '3 ml na colher.', 7),
    ('h2a', 2, 'cuidado', '{pigarro}', 'epiglote', 'Queixo para baixo', '5 ml no copo, três vezes.', 7),
    ('h3a', 3, 'sim', '{}', null, null, null, 7),
    ('h4a', 4, 'sim', '{varios_goles}', null, 'Engolir duas vezes', null, 7),
    ('h6a', 6, 'cuidado', '{demora,sobra_boca}', 'bochecha', 'Engolir duas vezes', 'Banana e pão macio.', 7)
  ) x(k, nivel, libera, sinais, parou, manobra, nota, ha)
  join pacientes p on p.clinica_id = clinica_atual() and p.nome = 'Hélio Pimentel'
  join usuarios u on u.clinica_id = clinica_atual() and u.id = pg_temp.id('nara')
on conflict do nothing;

-- ---------------------------------------------------------------------------------------------------------
-- Ipê
-- ---------------------------------------------------------------------------------------------------------
select set_config('app.clinica', md5('ipe')::uuid::text, true);
insert into receitas (clinica_id, id, paciente_id, profissional_id, cuidado, itens, criada_em)
select clinica_atual(), pg_temp.id('prescricao/clara'), p.id, d.id, true, '[
    {"nome": "Respiração lenta", "instrucao": "Com as costas apoiadas, puxe o ar pelo nariz contando até 4 e solte pela boca contando até 6. Faça por 5 minutos.", "vezes": 2, "dias": 15},
    {"nome": "Registro de pensamentos", "instrucao": "Quando o humor mudar, anote a situação, o que passou pela cabeça e o que sentiu, de 0 a 10.", "se_precisar": true, "continuo": true}
  ]'::jsonb, now() - interval '50 minutes'
from pacientes p, profissionais d
where p.clinica_id = clinica_atual() and p.nome = 'Clara Mendonça' and d.clinica_id = clinica_atual()
on conflict do nothing;
commit;
