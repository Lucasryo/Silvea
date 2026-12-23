-- O que fazer em casa e as metas do tratamento, nas clínicas de áreas. Tudo inventado. Roda depois de exemplo-areas.sql,
-- e de novo sem repetir. Clínica ou pessoa que não existe fica de fora sem dar erro.
--   psql < banco/exemplo-para-casa.sql
begin;
create temp table programa_de (casa text, quem text, prof text, nome text, ha int, dura int, recado text) on commit drop;
insert into programa_de values
  ('horta', 'Rute Marques', 'lia', 'Diário da semana', 12, 30, 'Escreva logo depois de comer. Não precisa pesar nada.'),
  ('ipe', 'Clara Mendonça', 'inara', 'Registro da semana', 16, null, 'Duas linhas bastam. Conversamos sobre isso na sessão.'),
  ('ipe', 'Lídia Barcelos', 'inara', 'Sono e caminhada', 9, 40, null),
  ('vertice', 'Breno Falcato', 'caetano', 'Exercícios em casa', 14, 45, 'Se a dor passar de 6, pare e avise.'),
  ('vertice', 'Cora Belmonte', 'nara', 'Som do R', 10, null, 'Cinco minutos, brincando, na frente do espelho.'),
  ('vertice', 'Zuleica Prado', 'dora', 'Rotina da manhã', 8, 30, null),
  ('alva', 'Verônica Salles', 'noemi', 'Cuidado com a pele', 11, 60, 'Protetor todo dia, mesmo com chuva.'),
  ('alva', 'Osvaldo Rangel', 'rita', 'Cuidado com os pés', 9, 30, 'Viu ferida ou vermelhidão, não espere a próxima visita.'),
  ('quintal', 'Thor', 'yara', 'Cuidados em casa', 3, 10, 'Se ele parar de comer, avise no mesmo dia.');

-- `falha`: de quantos em quantos dias a pessoa esquece. `notas`: do começo para agora, quando o item pergunta.
create temp table item_de (casa text, quem text, n int, tipo text, nome text, como text, quantas text, dias int[], vezes int, pergunta text, falha int, notas int[], textos text[]) on commit drop;
insert into item_de values
  ('horta', 'Rute Marques', 1, 'registrar', 'O que comi', 'O que foi, mais ou menos quanto e onde.', null, '{}', 4, 'livre', 3, null,
    '{"Pão com queijo e café, em casa","Arroz, feijão, frango e salada, no trabalho","Mamão com aveia","Sopa de legumes e uma fatia de pão"}'),
  ('horta', 'Rute Marques', 2, 'fazer', 'Garrafa de água', 'Encha de manhã e termine até o fim da tarde.', '2 garrafas', '{}', 1, null, 4, null, null),
  ('ipe', 'Clara Mendonça', 1, 'registrar', 'Como foi o dia', 'O que aconteceu e o que você sentiu.', null, '{}', 1, 'humor', 5, '{4,4,5,5,6,7}',
    '{"Reunião puxada, fiquei calada","Consegui dizer que não","Dormi bem e saí para andar","Discuti e voltei para conversar"}'),
  ('ipe', 'Clara Mendonça', 2, 'fazer', 'Respirar por cinco minutos', 'Solte o ar mais devagar do que puxa.', '5 minutos', '{1,3,5}', 1, null, 4, null, null),
  ('ipe', 'Lídia Barcelos', 1, 'registrar', 'Como dormi', 'A que horas deitou e acordou.', null, '{}', 1, 'humor', 4, '{3,4,4,6}', '{"Deitei às 23h, acordei duas vezes","Dormi direto","Demorei a pegar no sono"}'),
  ('ipe', 'Lídia Barcelos', 2, 'fazer', 'Caminhar', 'No seu ritmo, de dia.', '20 minutos', '{2,4,6}', 1, null, 3, null, null),
  ('vertice', 'Breno Falcato', 1, 'fazer', 'Pêndulo', 'Incline o corpo, deixe o braço solto e faça círculos pequenos.', '3 vezes de 1 minuto', '{}', 2, 'dor', 4, '{6,6,5,4,3}', null),
  ('vertice', 'Breno Falcato', 2, 'fazer', 'Subir a mão pela parede', 'De frente para a parede, até onde vai sem dor. Desça devagar.', '3 vezes de 10', '{1,3,5}', 1, null, 5, null, null),
  ('vertice', 'Cora Belmonte', 1, 'fazer', 'Vibrar a língua', 'Imite um motor, primeiro sem voz, depois com voz.', '10 vezes', '{}', 2, null, 3, null, null),
  ('vertice', 'Cora Belmonte', 2, 'registrar', 'Uma palavra que saiu bem', 'Escreva a palavra do dia.', null, '{1,2,3,4,5}', 1, 'livre', 4, null, '{"Rato","Roda","Carro","Rua"}'),
  ('vertice', 'Zuleica Prado', 1, 'fazer', 'Fazer o café', 'Separe tudo antes. Alguém por perto com a água quente.', null, '{}', 1, null, 5, null, null),
  ('vertice', 'Zuleica Prado', 2, 'fazer', 'Abotoar a camisa', 'Comece pelo botão de baixo.', '1 camisa', '{}', 1, null, 3, null, null),
  ('alva', 'Verônica Salles', 1, 'fazer', 'Protetor solar', 'Rosto, pescoço e colo. Passe de novo depois do almoço.', '2 dedos', '{}', 2, null, 5, null, null),
  ('alva', 'Verônica Salles', 2, 'fazer', 'Limpar e hidratar', 'Água fria ou morna, sem esfregar.', null, '{}', 1, null, 6, null, null),
  ('alva', 'Osvaldo Rangel', 1, 'fazer', 'Olhar os pés', 'Embaixo e entre os dedos. Use um espelho se precisar.', null, '{}', 1, 'dor', 4, '{5,4,4,2}', null),
  ('alva', 'Osvaldo Rangel', 2, 'fazer', 'Passar o hidratante', 'No calcanhar e na planta. Entre os dedos, não.', null, '{}', 1, null, 5, null, null),
  ('quintal', 'Thor', 1, 'fazer', 'Passeio curto, na guia', 'Só em volta do quarteirão. Sem correr e sem pular.', '10 minutos', '{}', 2, null, 9, null, null),
  ('quintal', 'Thor', 2, 'registrar', 'Como ele está', 'Comeu, bebeu, andou? Conte em uma linha.', null, '{}', 1, 'livre', 9, null, '{"Comeu tudo e dormiu bem","Mancou um pouco depois do passeio","Bebeu bastante água"}');

create temp table meta_de (casa text, quem text, n int, nome text, comeco jsonb, alvo jsonb, unidade text, passos float8[], palavras text[]) on commit drop;
insert into meta_de values
  ('vertice', 'Breno Falcato', 1, 'Levantar o braço', '90', '160', 'graus', '{90,110,125,135}', null),
  ('vertice', 'Breno Falcato', 2, 'Pegar no armário de cima', '"Não alcança"', '"Pega com peso"', null, '{2,4,6}', '{"Encosta na porta","Alcança a prateleira","Pega um copo"}'),
  ('vertice', 'Cora Belmonte', 1, 'Palavras certas com R', '3', '18', 'de 20', '{3,7,11}', null),
  ('vertice', 'Zuleica Prado', 1, 'Fazer o próprio café', '"Com ajuda"', '"Sozinha"', null, '{3,5,7}', '{"Separa tudo sozinha","Faz com alguém ao lado","Faz com alguém na casa"}'),
  ('ipe', 'Lídia Barcelos', 1, 'Noites bem dormidas', '2', '6', 'por semana', '{2,3,4}', null),
  ('alva', 'Osvaldo Rangel', 1, 'Dor ao andar', '6', '1', 'de 10', '{6,5,3}', null);

create temp table modelo_de (casa text, prof text, area text, nome text, recado text, itens jsonb) on commit drop;
insert into modelo_de values
  ('horta', 'lia', 'nutricao', 'Diário de três dias', 'Escolha dois dias comuns e um de fim de semana.', '[{"tipo": "registrar", "nome": "O que comi", "como": "O que foi, quanto e onde.", "vezes_por_dia": 5, "pergunta": "livre"}]'),
  ('ipe', 'inara', 'psicologia', 'Registro da semana', null, '[{"tipo": "registrar", "nome": "Como foi o dia", "como": "O que aconteceu e o que você sentiu.", "vezes_por_dia": 1, "pergunta": "humor"}]'),
  ('vertice', 'caetano', 'fisioterapia', 'Costas, primeira semana', 'Sem pressa e sem dor forte.', '[{"tipo": "fazer", "nome": "Ponte", "como": "Suba o quadril devagar.", "quantas": "3 vezes de 10", "vezes_por_dia": 1, "pergunta": "dor"}, {"tipo": "fazer", "nome": "Joelhos ao peito", "quantas": "3 vezes de 20 segundos", "vezes_por_dia": 2, "pergunta": null}]'),
  ('alva', 'rita', 'podologia', 'Cuidado com os pés', null, '[{"tipo": "fazer", "nome": "Olhar os pés", "como": "Embaixo e entre os dedos.", "vezes_por_dia": 1, "pergunta": "dor"}]'),
  ('quintal', 'yara', 'veterinaria', 'Depois da castração', 'Sangrou ou abriu, venha.', '[{"tipo": "fazer", "nome": "Olhar os pontos", "como": "Sem vermelho, sem inchaço, secos.", "vezes_por_dia": 2, "pergunta": null}, {"tipo": "registrar", "nome": "Como ele está", "vezes_por_dia": 1, "pergunta": "livre"}]');

do $$
declare
  casa record; c uuid; hoje date; fuso text;
begin
  for casa in select slug, id, clinicas.fuso from clinicas where slug in ('horta', 'ipe', 'vertice', 'alva', 'quintal') order by slug loop
    c := casa.id; fuso := casa.fuso; hoje := (now() at time zone fuso)::date;
    perform set_config('app.clinica', c::text, true);
    insert into modulos_clinica (clinica_id, modulo, estado) values (c, 'para_casa', 'ligado') on conflict do nothing;

    insert into casa_programas (clinica_id, id, paciente_id, nome, de, ate, andando_desde, recado, criado_por, criado_em, itens)
      select c, md5(casa.slug || '/casa/' || p.quem)::uuid, x.id, p.nome, hoje - p.ha, hoje - p.ha + p.dura, hoje - p.ha, p.recado, u.id, now() - make_interval(days => p.ha),
             (select jsonb_agg(jsonb_build_object('id', md5(casa.slug || '/casa/' || i.quem || i.n)::uuid, 'tipo', i.tipo, 'nome', i.nome, 'como', i.como, 'quantas', i.quantas,
                'dias', to_jsonb(i.dias), 'vezes_por_dia', i.vezes, 'pergunta', i.pergunta, 'desde', hoje - p.ha) order by i.n) from item_de i where i.casa = p.casa and i.quem = p.quem)
      from programa_de p join pacientes x on x.clinica_id = c and x.id = md5(casa.slug || '/pac/' || p.quem)::uuid
        join usuarios u on u.clinica_id = c and u.id = md5(casa.slug || '/' || p.prof)::uuid
      where p.casa = casa.slug on conflict do nothing;

    -- Até ontem, com os dias em que a pessoa esqueceu. Hoje fica por marcar, menos a primeira vez do primeiro item.
    insert into casa_marcas (clinica_id, id, programa_id, item_id, item, pergunta, dia, vez, quando, nota, texto)
      select c, md5(casa.slug || '/marca/' || i.quem || i.n || '/' || p.ha - d || '/' || v)::uuid, g.id, md5(casa.slug || '/casa/' || i.quem || i.n)::uuid, i.nome, i.pergunta,
             hoje - d, v, least(((hoje - d)::timestamp + make_interval(hours => 7 + v * 3, mins => (d * 7 + v * 11) % 50)) at time zone fuso, now()),
             i.notas[1 + (p.ha - d) * cardinality(i.notas) / (p.ha + 1)], i.textos[1 + (d + v) % cardinality(i.textos)]
      from item_de i join programa_de p on p.casa = i.casa and p.quem = i.quem
        join casa_programas g on g.clinica_id = c and g.id = md5(casa.slug || '/casa/' || i.quem)::uuid
        cross join lateral generate_series(0, p.ha) d cross join lateral generate_series(1, i.vezes) v
      where i.casa = casa.slug and (i.dias = '{}' or extract(dow from hoje - d)::int = any (i.dias))
        and (case when d = 0 then i.n = 1 and v = 1 else (d * 3 + v + i.n) % i.falha <> 0 end)
      on conflict do nothing;

    insert into casa_modelos (clinica_id, id, area, nome, recado, criado_por, itens)
      select c, md5(casa.slug || '/casa-modelo/' || m.nome)::uuid, m.area, m.nome, m.recado, u.id,
             (select jsonb_agg(jsonb_build_object('como', null, 'quantas', null, 'dias', '[]'::jsonb) || i.v || jsonb_build_object('id', md5(casa.slug || '/casa-modelo/' || m.nome || i.n)::uuid) order by i.n)
              from jsonb_array_elements(m.itens) with ordinality i(v, n))
      from modelo_de m join usuarios u on u.clinica_id = c and u.id = md5(casa.slug || '/' || m.prof)::uuid where m.casa = casa.slug on conflict do nothing;

    insert into tratamento_metas (clinica_id, id, tratamento_id, nome, comeco, alvo, unidade, criada_por, criada_em)
      select c, md5(casa.slug || '/meta/' || m.quem || m.n)::uuid, t.id, m.nome, m.comeco, m.alvo, m.unidade, t.criado_por, t.criado_em + make_interval(mins => 10 * m.n)
      from meta_de m join tratamentos t on t.clinica_id = c and t.id = md5(casa.slug || '/tratamento/' || m.quem)::uuid where m.casa = casa.slug on conflict do nothing;
    insert into tratamento_meta_passos (clinica_id, id, meta_id, quando, valor, agora, feita_por, criada_em)
      select c, md5(casa.slug || '/medida/' || m.quem || m.n || '/' || k)::uuid, x.id, q.em, m.passos[k], m.palavras[k], x.criada_por, q.em
      from meta_de m join tratamento_metas x on x.clinica_id = c and x.id = md5(casa.slug || '/meta/' || m.quem || m.n)::uuid
        cross join lateral generate_series(1, cardinality(m.passos)) k
        cross join lateral (select x.criada_em + (now() - x.criada_em) * (k - 1) / cardinality(m.passos) as em) q
      where m.casa = casa.slug on conflict do nothing;
  end loop;
end $$;
commit;
