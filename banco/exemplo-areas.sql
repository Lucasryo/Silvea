-- Áreas da saúde e vigilância, tudo fictício. Roda depois de `silvea migrar` (que põe o catálogo de alimentos) e de
-- `banco/exemplo.sql`. Rodar de novo não muda nada. Traz a clínica veterinária Quintal, http://quintal.localhost:8081.

-- Um pouco de cada área na Lumiar: fichas, vacinas, sessões e mapa de aplicação. Roda depois do exemplo.sql, e de
-- novo sem duplicar. Tudo inventado. A anotação sigilosa não entra por aqui: o texto só fecha com o cofre do
-- servidor, então quem quiser ver uma escreve pela tela.
begin;
select set_config('app.clinica', md5('lumiar')::uuid::text, true);
insert into clinica_areas (clinica_id, areas) values (clinica_atual(), '{medica,fisioterapia,estetica,psicologia}') on conflict do nothing;
insert into modulos_clinica (clinica_id, modulo, estado)
select clinica_atual(), m, 'ligado' from unnest(array['vacinas', 'sessoes_fisio', 'nota_sigilosa', 'mapa_aplicacao']) m
on conflict (clinica_id, modulo) do update set estado = 'ligado';

-- Três medidas da Nair, para a linha do tempo ter o que mostrar.
insert into avaliacoes (clinica_id, id, paciente_id, ficha, quando, valores, contas, faltou, nota, feita_por)
select clinica_atual(), md5('lumiar/avaliacao/' || k)::uuid, md5('lumiar/pac/' || pac)::uuid, ficha, now() - make_interval(days => dias),
       valores::jsonb, contas::jsonb, faltou::jsonb, nota, md5('lumiar/' || quem)::uuid
from (values
  ('nair-1', 'Nair Coelho', 'antropometria', 120, 'marina',
   '{"altura":162.0,"atividade":1.5,"cintura":94.0,"peso":78.0,"quadril":106.0}',
   '{"cintura_altura":0.58,"cintura_quadril":0.89,"gasto_dia":2012.0,"gasto_repouso":1342.0,"imc":29.7}',
   '{"gordura_3":"Preencha tríceps, suprailíaca e coxa.","gordura_7":"Preencha peitoral, axilar média, tríceps, subescapular, abdominal, suprailíaca e coxa.","massa_magra":"Preencha tríceps, suprailíaca e coxa."}', 'Começo do acompanhamento'),
  ('nair-2', 'Nair Coelho', 'antropometria', 60, 'marina',
   '{"altura":162.0,"atividade":1.5,"cintura":92.0,"peso":76.4,"quadril":105.0}',
   '{"cintura_altura":0.57,"cintura_quadril":0.88,"gasto_dia":1988.0,"gasto_repouso":1326.0,"imc":29.1}',
   '{"gordura_3":"Preencha tríceps, suprailíaca e coxa.","gordura_7":"Preencha peitoral, axilar média, tríceps, subescapular, abdominal, suprailíaca e coxa.","massa_magra":"Preencha tríceps, suprailíaca e coxa."}', null),
  ('nair-3', 'Nair Coelho', 'antropometria', 7, 'marina',
   '{"altura":162.0,"atividade":1.5,"cintura":90.0,"peso":74.9,"quadril":104.0}',
   '{"cintura_altura":0.56,"cintura_quadril":0.87,"gasto_dia":1966.0,"gasto_repouso":1311.0,"imc":28.5}',
   '{"gordura_3":"Preencha tríceps, suprailíaca e coxa.","gordura_7":"Preencha peitoral, axilar média, tríceps, subescapular, abdominal, suprailíaca e coxa.","massa_magra":"Preencha tríceps, suprailíaca e coxa."}', 'Caminhando três vezes por semana'),
  ('bruno-1', 'Bruno Lacerda', 'dor_e_movimento', 58, 'davi',
   '{"articulacao":"ombro","dor":7.0,"forca":{"d":4,"e":5},"graus":{"d":95.0,"e":170.0},"movimento":"flexao"}',
   '{}',
   '{}', null),
  ('bruno-2', 'Bruno Lacerda', 'dor_e_movimento', 28, 'davi',
   '{"articulacao":"ombro","dor":4.0,"forca":{"d":4,"e":5},"graus":{"d":125.0,"e":170.0},"movimento":"flexao"}',
   '{}',
   '{}', null),
  ('bruno-3', 'Bruno Lacerda', 'dor_e_movimento', 8, 'davi',
   '{"articulacao":"ombro","dor":2.0,"forca":{"d":4,"e":5},"graus":{"d":150.0,"e":170.0},"movimento":"flexao"}',
   '{}',
   '{}', 'Já penteia o cabelo com a mão direita'),
  ('igor-1', 'Igor Matos', 'gad7', 14, 'marina',
   '{"p1":2,"p2":2,"p3":1,"p4":2,"p5":1,"p6":1,"p7":1}',
   '{"faixa":"Moderada, de 10 a 14","soma":10}',
   '{}', null)
) x(k, pac, ficha, dias, quem, valores, contas, faltou, nota)
on conflict do nothing;

insert into vacinas (clinica_id, id, paciente_id, vacina, dose, aplicada_em, lote, fabricante, validade, local, fora, proxima_em, registrada_por)
select clinica_atual(), md5('lumiar/vacina/' || k)::uuid, md5('lumiar/pac/' || pac)::uuid, v, dose, current_date - ha, lote, fab,
       current_date + vence, onde, fora, current_date + prox, md5('lumiar/marina')::uuid
from (values
  ('nair-1', 'Nair Coelho', 'Hepatite B', '1ª dose', 24, 'EX-4410', 'Laboratório Exemplo', 300, 'Braço esquerdo', false, 6),
  ('nair-2', 'Nair Coelho', 'Dupla adulto (dT)', 'Reforço', 2900, null, null, null, 'Posto de saúde', true, null),
  ('caio-1', 'Caio Bastos', 'Hepatite B', '2ª dose', 160, 'EX-3902', 'Laboratório Exemplo', 120, 'Braço direito', false, -3),
  ('livia-1', 'Lívia Monteiro', 'Influenza', 'Dose do ano', 12, 'EX-5077', 'Laboratório Exemplo', 90, 'Braço esquerdo', false, 353)
) x(k, pac, v, dose, ha, lote, fab, vence, onde, fora, prox)
on conflict do nothing;

insert into tratamentos (clinica_id, id, paciente_id, nome, area, total, objetivo, profissional_id, situacao, criado_por, criado_em)
select clinica_atual(), md5('lumiar/tratamento/' || k)::uuid, md5('lumiar/pac/' || pac)::uuid, nome, 'fisioterapia', total, objetivo,
       md5('lumiar/prof/davi')::uuid, sit, md5('lumiar/davi')::uuid, now() - make_interval(days => ha)
from (values
  ('bruno', 'Bruno Lacerda', 'Ombro direito', 10, 'Levantar o braço acima da cabeça sem dor', 'andando', 60),
  ('selma', 'Selma Duarte', 'Coluna lombar', 8, 'Ficar sentada o dia de trabalho inteiro', 'andando', 25),
  ('artur', 'Artur Lins', 'Joelho esquerdo', 5, 'Voltar a subir escada', 'terminado', 90)
) x(k, pac, nome, total, objetivo, sit, ha)
on conflict do nothing;
insert into tratamento_sessoes (clinica_id, id, tratamento_id, quando, como, nota, marcada_por)
select clinica_atual(), md5('lumiar/sessao/' || k || n)::uuid, md5('lumiar/tratamento/' || k)::uuid,
       now() - make_interval(days => ha - n * 5), case when n = falta then 'faltou' else 'feita' end,
       case when n = falta then 'Avisou no mesmo dia' end, md5('lumiar/davi')::uuid
from (values ('bruno', 10, 4, 58), ('selma', 3, 0, 22), ('artur', 5, 0, 85)) x(k, quantas, falta, ha), generate_series(1, quantas) n
on conflict do nothing;

insert into aplicacoes (clinica_id, id, paciente_id, quando, desenho, pontos, limites, feita_por)
select clinica_atual(), md5('lumiar/aplicacao/livia')::uuid, md5('lumiar/pac/Lívia Monteiro')::uuid, now() - interval '130 days', 'rosto',
       jsonb_agg(jsonb_build_object('id', 'p' || i, 'x', x, 'y', y, 'produto', 'Produto Exemplo A', 'lote', 'EX-A21',
         'validade', to_char(current_date + 60, 'YYYY-MM-DD'), 'quantidade', q, 'unidade', 'U', 'plano', null, 'nota', null) order by i),
       '[{"produto": "Produto Exemplo A", "maximo": 25}]', md5('lumiar/marina')::uuid
from (values (1, 0.42, 0.22, 4), (2, 0.50, 0.24, 4), (3, 0.58, 0.22, 4), (4, 0.30, 0.38, 3), (5, 0.70, 0.38, 3)) p(i, x, y, q)
on conflict do nothing;
commit;

-- Nutrição na Lumiar e a Quintal.
begin;

-- Lumiar: um plano alimentar valendo para a Rosa Amaral.
select set_config('app.clinica', md5('lumiar')::uuid::text, true);
insert into modulos_clinica (clinica_id, modulo, estado) values (clinica_atual(), 'nutricao', 'ligado') on conflict do nothing;
insert into receitas_de_cozinha (clinica_id, id, nome, porcoes, gramas, ingredientes, preparo, minutos, alergenos, criado_por)
select clinica_atual(), md5('lumiar/receita/panqueca')::uuid, 'Panqueca de banana com aveia', 2, 180,
       (select jsonb_agg(jsonb_build_object('alimento_id', a.id, 'nome', a.nome, 'gramas', x.g, 'medida', null, 'quantidade', null) order by x.o)
          from (values (1, 'Banana, prata, crua', 100), (2, 'Ovo, de galinha, inteiro, cozido, 10 minutos', 50), (3, 'Aveia, flocos, crua', 40)) x(o, nome, g)
          join alimentos a using (nome)),
       'Amasse a banana, junte o ovo e a aveia e doure dos dois lados em fogo baixo.', 15, '{Ovo,Aveia}', md5('lumiar/marina')::uuid
on conflict do nothing;
insert into alimentos_da_clinica (clinica_id, id, nome, grupo, por_100g, medidas, criado_por) values
  (clinica_atual(), md5('lumiar/alimento/pao')::uuid, 'Pão de forma da padaria, exemplo', 'Cereais e derivados',
   '{"kcal":250,"proteina":9,"carbo":48,"gordura":3,"fibra":5}', '[{"nome":"fatia","gramas":25}]', md5('lumiar/marina')::uuid)
on conflict do nothing;

-- O plano entra já valendo: leva os alimentos e o texto do celular junto, como o servidor faz.
with itens(r, o, nome, g, trocas) as (values
    (1, 1, 'Iogurte, natural, desnatado', 200, '{}'::text[]),
    (1, 2, 'Aveia, flocos, crua', 40, '{}'),
    (1, 3, 'Mamão, Papaia, cru', 150, '{"Banana, prata, crua:61"}'),
    (2, 1, 'Arroz, integral, cozido', 180, '{"Arroz, tipo 1, cozido:174"}'),
    (2, 2, 'Feijão, carioca, cozido', 140, '{}'),
    (2, 3, 'Frango, peito, sem pele, grelhado', 120, '{}'),
    (2, 4, 'Brócolis, cozido', 80, '{"Abóbora, cabotian, cozida:42"}'),
    (2, 5, 'Azeite, de oliva, extra virgem', 10, '{}'),
    (3, 1, 'Maçã, Fuji, com casca, crua', 130, '{}'),
    (4, 1, 'Batata, doce, cozida', 220, '{}'),
    (4, 2, 'Ovo, de galinha, inteiro, cozido, 10 minutos', 100, '{}'),
    (4, 3, 'Alface, crespa, crua', 60, '{}')),
  refeicoes(r, nome, hora, nota) as (values (1, 'Café da manhã', '07:30', null), (2, 'Almoço', '12:30', 'Comece pela salada, sem pressa.'),
    (3, 'Lanche', '16:00', null), (4, 'Jantar', '19:30', null)),
  tr as (select i.r, i.o, t.n, a.id, a.nome, split_part(t.t, ':', 2)::float8 as g
    from itens i, unnest(i.trocas) with ordinality t(t, n) join alimentos a on a.nome = split_part(t.t, ':', 1)),
  ref as (select jsonb_agg(jsonb_build_object('id', md5('plano/r' || f.r)::uuid, 'nome', f.nome, 'hora', f.hora, 'nota', f.nota, 'itens',
      (select jsonb_agg(jsonb_build_object('id', md5('plano/i' || i.r || i.o)::uuid, 'alimento_id', a.id, 'nome', a.nome, 'gramas', i.g::float8, 'medida', null, 'quantidade', null, 'trocas',
          coalesce((select jsonb_agg(jsonb_build_object('alimento_id', tr.id, 'nome', tr.nome, 'gramas', tr.g, 'medida', null, 'quantidade', null) order by tr.n) from tr where tr.r = i.r and tr.o = i.o), '[]')) order by i.o)
        from itens i join alimentos a using (nome) where i.r = f.r)) order by f.r) as l from refeicoes f),
  usados as (select a.* from alimentos a where a.nome in (select nome from itens) or a.id in (select id from tr)),
  gela as (select jsonb_object_agg(id, jsonb_build_object('id', id, 'nome', nome, 'grupo', grupo, 'fonte', fonte, 'por_100g', por_100g, 'medidas', '[]'::jsonb, 'proprio', false)) as l from usados),
  compras as (select jsonb_agg(jsonb_build_object('nome', grupo, 'itens', l) order by sem_acento(grupo)) as l from (
      select grupo, jsonb_agg(jsonb_build_object('nome', nome, 'gramas', g * 7, 'medida', null, 'quantidade', null) order by sem_acento(nome)) as l
      from (select a.grupo, a.nome, sum(i.g)::float8 as g from itens i join alimentos a using (nome) group by 1, 2) s group by 1) c)
insert into planos_alimentares (clinica_id, id, paciente_id, nome, situacao, meta, kcal, refeicoes, orientacoes, de, ate, alimentos, celular, profissional_id, valendo_em, criado_por)
select clinica_atual(), md5('lumiar/plano/rosa')::uuid, md5('lumiar/pac/Rosa Amaral')::uuid, 'Rotina com mais fibras', 'valendo',
       '{"kcal":1450,"proteina":90,"carbo":190,"gordura":35}', (select round(sum(i.g * (a.por_100g ->> 'kcal')::numeric / 100)) from itens i join alimentos a using (nome)),
       ref.l, o.t, current_date - 7, current_date + 53, gela.l,
       jsonb_build_object('nome', 'Rotina com mais fibras', 'por', jsonb_build_object('nome', 'Dra. Marina Falcão', 'conselho', 'CRM 123456 SP'), 'de', to_jsonb(current_date - 7),
         'ate', to_jsonb(current_date + 53), 'orientacoes', o.t, 'refeicoes', ref.l, 'compras', jsonb_build_object('grupos', compras.l), 'compras_dias', 7, 'receitas', '[]'::jsonb),
       md5('lumiar/prof/marina')::uuid, now() - interval '7 days', md5('lumiar/marina')::uuid
from ref, gela, compras, (values ('Beba água ao longo do dia. Se um horário não der, junte com o próximo e siga em frente.')) o(t)
on conflict do nothing;
insert into alimento_usos (clinica_id, alimento_id, vezes)
select clinica_atual(), k::uuid, 1 from planos_alimentares p, jsonb_object_keys(p.alimentos) k where p.clinica_id = clinica_atual() and p.id = md5('lumiar/plano/rosa')::uuid
on conflict do nothing;

-- Quintal, clínica veterinária: http://quintal.localhost:8081
insert into clinicas (id, slug, nome) values (md5('quintal')::uuid, 'quintal', 'Quintal Veterinária') on conflict do nothing;
select set_config('app.clinica', md5('quintal')::uuid::text, true);
insert into modulos_clinica (clinica_id, modulo, estado)
select clinica_atual(), m, 'ligado' from unnest('{veterinaria,internacao,vacinas,modelos_especialidade}'::text[]) m on conflict do nothing;
insert into salas (clinica_id, id, nome, ordem) values
  (clinica_atual(), md5('quintal/c1')::uuid, 'Consultório 1', 1), (clinica_atual(), md5('quintal/ci')::uuid, 'Sala de cirurgia', 2) on conflict do nothing;
insert into usuarios (clinica_id, id, nome, email, cargo, senha_hash, pin_hash)
select clinica_atual(), md5('quintal/' || x.quem)::uuid, x.nome, x.quem || '@quintal.exemplo', x.cargo,
       '$argon2id$v=19$m=19456,t=2,p=1$2wPFmDC9oOu13MzGf2/S1A$jsf85e+vG4RvWAWF3rjGf4/C2XcEUGwdSSMGR/kVQdk', '$argon2id$v=19$m=19456,t=2,p=1$mKRErtOrqV54Q/rpwCyZJw$TDQ9TIgrAyha1CSVP5JfKUAP+qNJ4HO1/oxXH5tj9jo'
from (values ('yara', 'Dra. Yara Monte', 'Profissional'), ('ciro', 'Ciro Paz', 'Enfermagem'), ('teo', 'Téo Brandão', 'Recepcao'), ('celia', 'Célia Rocha', 'Gerencia')) x(quem, nome, cargo)
on conflict do nothing;
insert into profissionais (clinica_id, id, usuario_id, nome, curto, conselho, sala_id, ordem) values
  (clinica_atual(), md5('quintal/prof/yara')::uuid, md5('quintal/yara')::uuid, 'Dra. Yara Monte', 'Dra. Yara', 'CRMV 12345 SP', md5('quintal/c1')::uuid, 1) on conflict do nothing;
insert into tipos_atendimento (clinica_id, id, nome, duracao_min, ordem) values
  (clinica_atual(), md5('quintal/Consulta')::uuid, 'Consulta', 30, 1), (clinica_atual(), md5('quintal/Vacina')::uuid, 'Vacina', 15, 2), (clinica_atual(), md5('quintal/Retorno')::uuid, 'Retorno', 20, 3) on conflict do nothing;
insert into profissional_tipos (clinica_id, profissional_id, tipo_id)
select clinica_atual(), md5('quintal/prof/yara')::uuid, md5('quintal/' || t)::uuid from unnest('{Consulta,Vacina,Retorno}'::text[]) t on conflict do nothing;
insert into expedientes (clinica_id, id, profissional_id, dia, de_min, ate_min)
select clinica_atual(), md5('quintal/exp/' || d || de)::uuid, md5('quintal/prof/yara')::uuid, d, de, ate from generate_series(1, 6) d, (values (480, 720), (840, 1080)) h(de, ate) on conflict do nothing;

insert into tutores (clinica_id, id, nome, cpf, telefone, email, endereco) values
  (clinica_atual(), md5('quintal/tutor/helena')::uuid, 'Helena Tavares', null, '(19) 95555-0141', 'helena@exemplo.com.br', 'Rua das Mangueiras, 40'),
  (clinica_atual(), md5('quintal/tutor/bento')::uuid, 'Bento Arruda', null, '(19) 95555-0142', null, null),
  (clinica_atual(), md5('quintal/tutor/lia')::uuid, 'Lia Moraes', null, '(19) 95555-0143', 'lia@exemplo.com.br', null) on conflict do nothing;
insert into pacientes (clinica_id, id, nome, nascimento, criado_em)
select clinica_atual(), md5('quintal/pac/' || n)::uuid, n, current_date - dias, now() - interval '90 days'
from (values ('Mingau', 2560), ('Thor', 1500), ('Fubá', 800), ('Pipoca', 400), ('Louro', 4000)) x(n, dias) on conflict do nothing;
-- O banco leva o telefone e o e-mail do tutor para a ficha de cada um.
insert into animais (clinica_id, paciente_id, tutor_id, especie, raca, sexo, castrado, pelagem, porte, nascimento_estimado)
select clinica_atual(), md5('quintal/pac/' || n)::uuid, md5('quintal/tutor/' || t)::uuid, e, r, s, c, p, porte, est
from (values ('Mingau', 'helena', 'gato', 'Sem raça definida', 'macho', true, 'Cinza rajado', null, true),
             ('Thor', 'helena', 'cao', 'Labrador', 'macho', true, 'Amarela', 'Grande', false),
             ('Fubá', 'bento', 'cao', 'Sem raça definida', 'femea', false, 'Caramelo', 'Médio', true),
             ('Pipoca', 'lia', 'coelho', 'Mini Lop', 'femea', null, 'Branca', null, false),
             ('Louro', 'lia', 'ave', 'Papagaio', null, null, 'Verde', null, true)) x(n, t, e, r, s, c, p, porte, est) on conflict do nothing;
insert into alergias (clinica_id, id, paciente_id, substancia, gravidade, registrada_por) values
  (clinica_atual(), md5('quintal/al/thor')::uuid, md5('quintal/pac/Thor')::uuid, 'Dipirona', 'moderada', md5('quintal/yara')::uuid) on conflict do nothing;

insert into internacoes (clinica_id, id, paciente_id, box, motivo, desde, por) values
  (clinica_atual(), md5('quintal/int/fuba')::uuid, md5('quintal/pac/Fubá')::uuid, 'Box 1', 'Vômito há dois dias, em observação.', now() - interval '20 hours', md5('quintal/yara')::uuid),
  (clinica_atual(), md5('quintal/int/mingau')::uuid, md5('quintal/pac/Mingau')::uuid, 'Gatil 2', 'Recuperação depois do procedimento de ontem.', now() - interval '26 hours', md5('quintal/yara')::uuid) on conflict do nothing;
insert into internacao_cuidados (clinica_id, id, internacao_id, texto, a_cada_h, desde)
select clinica_atual(), md5('quintal/cui/' || i || t)::uuid, md5('quintal/int/' || i)::uuid, t, h, now() - interval '20 hours'
from (values ('fuba', 'Temperatura', 6), ('fuba', 'Conferir o soro', 2), ('fuba', 'Oferecer água', 4), ('mingau', 'Olhar o curativo', 8), ('mingau', 'Oferecer comida', 6)) x(i, t, h) on conflict do nothing;
-- Um atrasado, um quase na hora e o resto em dia.
insert into internacao_feitos (clinica_id, id, internacao_id, cuidado_id, texto, quando, por, nota)
select clinica_atual(), md5('quintal/fez/' || i || t || atras)::uuid, md5('quintal/int/' || i)::uuid, md5('quintal/cui/' || i || t)::uuid, t, now() - make_interval(mins => atras), md5('quintal/ciro')::uuid, nota
from (values ('fuba', 'Temperatura', 500, null), ('fuba', 'Temperatura', 130, 'Tranquila, sem febre.'), ('fuba', 'Conferir o soro', 145, null), ('fuba', 'Oferecer água', 200, 'Bebeu um pouco.'),
             ('mingau', 'Olhar o curativo', 100, 'Seco e limpo.'), ('mingau', 'Oferecer comida', 330, 'Comeu metade.')) x(i, t, atras, nota) on conflict do nothing;

insert into compromissos (clinica_id, id, paciente_id, profissional_id, sala_id, tipo_id, inicio, fim, situacao, criado_por)
select clinica_atual(), md5('quintal/comp/' || n)::uuid, md5('quintal/pac/' || n)::uuid, md5('quintal/prof/yara')::uuid, md5('quintal/c1')::uuid, md5('quintal/' || t)::uuid,
       h.i, h.i + make_interval(mins => m), 'marcado', md5('quintal/teo')::uuid
from (values ('Thor', 'Consulta', 600, 30), ('Pipoca', 'Retorno', 660, 20), ('Louro', 'Consulta', 900, 30)) x(n, t, min, m),
     lateral (select ((now() at time zone c.fuso)::date + make_interval(mins => x.min)) at time zone c.fuso as i from clinicas c where c.id = clinica_atual()) h on conflict (clinica_id, id) do nothing;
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
