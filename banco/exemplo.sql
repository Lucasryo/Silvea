-- Clínicas fictícias para desenvolver. Todos entram com a senha `silvea-exemplo` e o PIN `2468`.
-- Nunca rode em servidor de verdade: a primeira linha para tudo se houver clínica que não é de exemplo.
do $$ begin
  if exists (select 1 from clinicas where slug not in ('lumiar', 'aroeira', 'quintal', 'horta', 'vertice', 'ipe', 'alva') and slug not like 'carga-%' and slug not like 'ex-%') then
    raise exception 'este banco tem clínica de verdade: exemplo não entra aqui';
  end if;
end $$;
begin;

insert into medicamentos (id, nome, busca, unidade, tipo, substancias) values
  (md5('med/Paracetamol 500 mg')::uuid, 'Paracetamol 500 mg', sem_acento('Paracetamol 500 mg'), 'comprimido', 'simples', '{paracetamol}'),
  (md5('med/Losartana 50 mg')::uuid, 'Losartana 50 mg', sem_acento('Losartana 50 mg'), 'comprimido', 'simples', '{losartana}'),
  (md5('med/Vitamina D 1.000 UI')::uuid, 'Vitamina D 1.000 UI', sem_acento('Vitamina D 1.000 UI'), 'comprimido', 'simples', '{colecalciferol}'),
  (md5('med/Loratadina 10 mg')::uuid, 'Loratadina 10 mg', sem_acento('Loratadina 10 mg'), 'comprimido', 'simples', '{loratadina}'),
  (md5('med/Omeprazol 20 mg')::uuid, 'Omeprazol 20 mg', sem_acento('Omeprazol 20 mg'), 'cápsula', 'simples', '{omeprazol}'),
  (md5('med/Ibuprofeno 400 mg')::uuid, 'Ibuprofeno 400 mg', sem_acento('Ibuprofeno 400 mg'), 'comprimido', 'simples', '{ibuprofeno,anti-inflamatorio}'),
  (md5('med/Dipirona 500 mg')::uuid, 'Dipirona 500 mg', sem_acento('Dipirona 500 mg'), 'comprimido', 'simples', '{dipirona}'),
  (md5('med/Amoxicilina 500 mg')::uuid, 'Amoxicilina 500 mg', sem_acento('Amoxicilina 500 mg'), 'cápsula', 'antibiotico', '{amoxicilina,penicilina}'),
  (md5('med/Amoxicilina com clavulanato 875 mg')::uuid, 'Amoxicilina com clavulanato 875 mg', sem_acento('Amoxicilina com clavulanato 875 mg'), 'comprimido', 'antibiotico', '{amoxicilina,penicilina,acido clavulanico}'),
  (md5('med/Azitromicina 500 mg')::uuid, 'Azitromicina 500 mg', sem_acento('Azitromicina 500 mg'), 'comprimido', 'antibiotico', '{azitromicina,macrolideo}'),
  (md5('med/Claritromicina 500 mg')::uuid, 'Claritromicina 500 mg', sem_acento('Claritromicina 500 mg'), 'comprimido', 'antibiotico', '{claritromicina,macrolideo}'),
  (md5('med/Doxiciclina 100 mg')::uuid, 'Doxiciclina 100 mg', sem_acento('Doxiciclina 100 mg'), 'comprimido', 'antibiotico', '{doxiciclina,tetraciclina}'),
  (md5('med/Sertralina 50 mg')::uuid, 'Sertralina 50 mg', sem_acento('Sertralina 50 mg'), 'comprimido', 'controlado', '{sertralina}'),
  (md5('med/Amitriptilina 25 mg')::uuid, 'Amitriptilina 25 mg', sem_acento('Amitriptilina 25 mg'), 'comprimido', 'controlado', '{amitriptilina}')
on conflict do nothing;

insert into clinicas (id, slug, nome) values
  (md5('lumiar')::uuid, 'lumiar', 'Lumiar'),
  (md5('aroeira')::uuid, 'aroeira', 'Aroeira Odontologia')
on conflict do nothing;

-- Lumiar
select set_config('app.clinica', md5('lumiar')::uuid::text, true);
insert into clinica_areas (clinica_id, areas) values (clinica_atual(), '{medica}') on conflict do nothing;
insert into salas (clinica_id, id, nome, ordem) values
  (clinica_atual(), md5('lumiar/c1')::uuid, 'Consultório 1', 1),
  (clinica_atual(), md5('lumiar/c2')::uuid, 'Consultório 2', 2),
  (clinica_atual(), md5('lumiar/pr')::uuid, 'Sala de procedimentos', 3)
on conflict do nothing;
insert into usuarios (clinica_id, id, nome, email, cargo, senha_hash, pin_hash) values
  (clinica_atual(), md5('lumiar/marina')::uuid, 'Dra. Marina Falcão', 'marina@lumiar.exemplo', 'Profissional', '$argon2id$v=19$m=19456,t=2,p=1$2wPFmDC9oOu13MzGf2/S1A$jsf85e+vG4RvWAWF3rjGf4/C2XcEUGwdSSMGR/kVQdk', '$argon2id$v=19$m=19456,t=2,p=1$mKRErtOrqV54Q/rpwCyZJw$TDQ9TIgrAyha1CSVP5JfKUAP+qNJ4HO1/oxXH5tj9jo'),
  (clinica_atual(), md5('lumiar/davi')::uuid, 'Dr. Davi Arantes', 'davi@lumiar.exemplo', 'Profissional', '$argon2id$v=19$m=19456,t=2,p=1$2wPFmDC9oOu13MzGf2/S1A$jsf85e+vG4RvWAWF3rjGf4/C2XcEUGwdSSMGR/kVQdk', '$argon2id$v=19$m=19456,t=2,p=1$mKRErtOrqV54Q/rpwCyZJw$TDQ9TIgrAyha1CSVP5JfKUAP+qNJ4HO1/oxXH5tj9jo'),
  (clinica_atual(), md5('lumiar/paula')::uuid, 'Enf. Paula Reis', 'paula@lumiar.exemplo', 'Enfermagem', '$argon2id$v=19$m=19456,t=2,p=1$2wPFmDC9oOu13MzGf2/S1A$jsf85e+vG4RvWAWF3rjGf4/C2XcEUGwdSSMGR/kVQdk', '$argon2id$v=19$m=19456,t=2,p=1$mKRErtOrqV54Q/rpwCyZJw$TDQ9TIgrAyha1CSVP5JfKUAP+qNJ4HO1/oxXH5tj9jo'),
  (clinica_atual(), md5('lumiar/bia')::uuid, 'Bia Moura', 'bia@lumiar.exemplo', 'Recepcao', '$argon2id$v=19$m=19456,t=2,p=1$2wPFmDC9oOu13MzGf2/S1A$jsf85e+vG4RvWAWF3rjGf4/C2XcEUGwdSSMGR/kVQdk', '$argon2id$v=19$m=19456,t=2,p=1$mKRErtOrqV54Q/rpwCyZJw$TDQ9TIgrAyha1CSVP5JfKUAP+qNJ4HO1/oxXH5tj9jo'),
  (clinica_atual(), md5('lumiar/nico')::uuid, 'Nico Tavares', 'nico@lumiar.exemplo', 'Financeiro', '$argon2id$v=19$m=19456,t=2,p=1$2wPFmDC9oOu13MzGf2/S1A$jsf85e+vG4RvWAWF3rjGf4/C2XcEUGwdSSMGR/kVQdk', '$argon2id$v=19$m=19456,t=2,p=1$mKRErtOrqV54Q/rpwCyZJw$TDQ9TIgrAyha1CSVP5JfKUAP+qNJ4HO1/oxXH5tj9jo'),
  (clinica_atual(), md5('lumiar/sofia')::uuid, 'Sofia Lins', 'sofia@lumiar.exemplo', 'Gerencia', '$argon2id$v=19$m=19456,t=2,p=1$2wPFmDC9oOu13MzGf2/S1A$jsf85e+vG4RvWAWF3rjGf4/C2XcEUGwdSSMGR/kVQdk', '$argon2id$v=19$m=19456,t=2,p=1$mKRErtOrqV54Q/rpwCyZJw$TDQ9TIgrAyha1CSVP5JfKUAP+qNJ4HO1/oxXH5tj9jo')
on conflict do nothing;
insert into profissionais (clinica_id, id, usuario_id, nome, curto, conselho, sala_id, ordem) values
  (clinica_atual(), md5('lumiar/prof/marina')::uuid, md5('lumiar/marina')::uuid, 'Dra. Marina Falcão', 'Dra. Marina', 'CRM 123456 SP', md5('lumiar/c1')::uuid, 1),
  (clinica_atual(), md5('lumiar/prof/davi')::uuid, md5('lumiar/davi')::uuid, 'Dr. Davi Arantes', 'Dr. Davi', 'CRM 654321 SP', md5('lumiar/c2')::uuid, 2),
  (clinica_atual(), md5('lumiar/prof/paula')::uuid, md5('lumiar/paula')::uuid, 'Enf. Paula Reis', 'Enf. Paula', 'COREN 112233 SP', md5('lumiar/pr')::uuid, 3)
on conflict do nothing;
insert into tipos_atendimento (clinica_id, id, nome, duracao_min, ordem) values
  (clinica_atual(), md5('lumiar/Consulta')::uuid, 'Consulta', 45, 1),
  (clinica_atual(), md5('lumiar/Retorno')::uuid, 'Retorno', 30, 2),
  (clinica_atual(), md5('lumiar/Exame')::uuid, 'Exame', 30, 3),
  (clinica_atual(), md5('lumiar/Procedimento')::uuid, 'Procedimento', 60, 4)
on conflict do nothing;
insert into profissional_tipos (clinica_id, profissional_id, tipo_id)
select clinica_atual(), md5('lumiar/prof/' || p)::uuid, md5('lumiar/' || t)::uuid
from (values ('marina','Consulta'),('marina','Retorno'),('marina','Exame'),('davi','Consulta'),('davi','Retorno'),
             ('davi','Procedimento'),('paula','Procedimento'),('paula','Exame')) x(p, t)
on conflict do nothing;
insert into expedientes (clinica_id, id, profissional_id, dia, de_min, ate_min)
select clinica_atual(), md5('lumiar/exp/' || p || d || de)::uuid, md5('lumiar/prof/' || p)::uuid, d, de, ate
from unnest(array['marina','davi','paula']) p, generate_series(1, 5) d, (values (480, 720), (840, 1080)) h(de, ate)
on conflict do nothing;
insert into pacientes (clinica_id, id, nome, nascimento, telefone, convenio, convenio_validade, criado_em)
select clinica_atual(), md5('lumiar/pac/' || n)::uuid, n, date '1950-03-01' + (i * 977)::int, '(11) 90000-00' || lpad(i::text, 2, '0'),
       case when n in ('Bruno Lacerda','Ângela Moura','Marta Queiroz') then null else 'Convênio Exemplo' end,
       case when n in ('Bruno Lacerda','Ângela Moura','Marta Queiroz') then null when n = 'Joana Tavares' then current_date - 21 else current_date + 200 end,
       -- Só a última é nova: a clínica já existia antes de hoje.
       now() - case when n = 'Odete Ramos' then interval '30 minutes' else make_interval(days => 45 + i::int * 23) end
from unnest(array['Rosa Amaral', 'Lívia Monteiro', 'Caio Bastos', 'Nair Coelho', 'Bruno Lacerda', 'Selma Duarte', 'Artur Lins', 'Joana Tavares', 'Pedro Vidal', 'Ângela Moura', 'Igor Matos', 'Rui Sampaio', 'Helena Prado', 'Otávio Senna', 'Teresa Nunes', 'Marta Queiroz', 'Dalva Pires', 'Odete Ramos']) with ordinality x(n, i)
on conflict do nothing;
update pacientes set nascimento = date '1968-05-14' where id = md5('lumiar/pac/Nair Coelho')::uuid;
insert into alergias (clinica_id, id, paciente_id, substancia, reacao, gravidade, registrada_por) values
  (clinica_atual(), md5('lumiar/alergia/nair')::uuid, md5('lumiar/pac/Nair Coelho')::uuid, 'Penicilina', 'Placas no corpo', 'grave', md5('lumiar/marina')::uuid)
on conflict do nothing;

-- A semana do protótipo, a partir de hoje. Rodar de novo em outro dia acrescenta a semana nova.
insert into compromissos (clinica_id, id, paciente_id, profissional_id, sala_id, tipo_id, inicio, fim, situacao, encaixe,
                          chegou_em, comecou_em, terminou_em, criado_por)
select clinica_atual(), md5('lumiar/comp/' || hoje || k)::uuid, md5('lumiar/pac/' || n)::uuid, md5('lumiar/prof/' || p)::uuid,
       md5('lumiar/' || s)::uuid, md5('lumiar/' || t)::uuid, i, f, st, e,
       case when st in ('chegou','atendimento','finalizado') then i - interval '10 minutes' end,
       case when st in ('atendimento','finalizado') then i end, case when st = 'finalizado' then f end, md5('lumiar/bia')::uuid
from (select x.*, hoje, (hoje + d + de) at time zone 'America/Sao_Paulo' i, (hoje + d + ate) at time zone 'America/Sao_Paulo' f
      from (values
  ('a1', 0, 'marina', 'c1', '08:15'::time, '09:00'::time, 'Rosa Amaral', 'Consulta', 'finalizado', false),
  ('a2', 0, 'marina', 'c1', '09:00'::time, '09:45'::time, 'Lívia Monteiro', 'Consulta', 'finalizado', false),
  ('a3', 0, 'marina', 'c1', '09:45'::time, '10:14'::time, 'Caio Bastos', 'Retorno', 'finalizado', true),
  ('a4', 0, 'marina', 'c1', '10:15'::time, '11:00'::time, 'Nair Coelho', 'Consulta', 'atendimento', false),
  ('a5', 0, 'marina', 'c1', '11:00'::time, '11:45'::time, 'Bruno Lacerda', 'Consulta', 'chegou', false),
  ('a6', 0, 'marina', 'c1', '14:00'::time, '14:45'::time, 'Selma Duarte', 'Retorno', 'confirmado', false),
  ('a7', 0, 'marina', null, '14:45'::time, '15:30'::time, 'Artur Lins', 'Retorno', 'confirmado', false),
  ('b1', 0, 'davi', 'c2', '08:30'::time, '09:15'::time, 'Joana Tavares', 'Consulta', 'finalizado', false),
  ('b2', 0, 'davi', 'c2', '10:00'::time, '10:45'::time, 'Pedro Vidal', 'Consulta', 'atendimento', false),
  ('b3', 0, 'davi', 'c2', '11:15'::time, '12:00'::time, 'Ângela Moura', 'Retorno', 'confirmado', false),
  ('b4', 0, 'davi', 'pr', '14:15'::time, '15:00'::time, 'Igor Matos', 'Procedimento', 'confirmado', false),
  ('c1', 0, 'paula', 'pr', '08:00'::time, '08:45'::time, 'Rui Sampaio', 'Procedimento', 'finalizado', false),
  ('c2', 0, 'paula', 'pr', '09:30'::time, '10:00'::time, 'Helena Prado', 'Exame', 'finalizado', false),
  ('c3', 0, 'paula', 'pr', '10:00'::time, '10:30'::time, 'Otávio Senna', 'Exame', 'atendimento', false),
  ('c4', 0, 'paula', 'pr', '11:00'::time, '12:00'::time, 'Teresa Nunes', 'Procedimento', 'marcado', false),
  ('c5', 0, 'paula', 'pr', '15:00'::time, '15:30'::time, 'Nair Coelho', 'Exame', 'confirmado', false),
  ('t1', 1, 'marina', 'c1', '08:30'::time, '09:00'::time, 'Rui Sampaio', 'Retorno', 'confirmado', false),
  ('t2', 1, 'marina', 'c1', '10:00'::time, '10:45'::time, 'Ângela Moura', 'Consulta', 'marcado', false),
  ('t3', 1, 'marina', 'c1', '14:00'::time, '14:45'::time, 'Joana Tavares', 'Consulta', 'confirmado', false),
  ('t4', 1, 'davi', 'c2', '09:45'::time, '10:30'::time, 'Pedro Vidal', 'Retorno', 'confirmado', false),
  ('t5', 1, 'davi', 'c2', '11:00'::time, '11:45'::time, 'Igor Matos', 'Consulta', 'marcado', false),
  ('t8', 1, 'davi', 'pr', '15:00'::time, '16:00'::time, 'Bruno Lacerda', 'Procedimento', 'confirmado', false),
  ('t6', 1, 'paula', 'pr', '09:30'::time, '10:00'::time, 'Helena Prado', 'Exame', 'confirmado', false),
  ('t7', 1, 'paula', 'pr', '10:30'::time, '11:30'::time, 'Rosa Amaral', 'Procedimento', 'marcado', false),
  ('u1', 2, 'marina', 'c1', '09:00'::time, '09:45'::time, 'Selma Duarte', 'Consulta', 'confirmado', false),
  ('u2', 2, 'marina', 'c1', '09:45'::time, '10:15'::time, 'Otávio Senna', 'Retorno', 'confirmado', true),
  ('u3', 2, 'marina', 'c1', '15:00'::time, '15:45'::time, 'Teresa Nunes', 'Consulta', 'marcado', false),
  ('u4', 2, 'paula', 'pr', '09:30'::time, '10:30'::time, 'Artur Lins', 'Procedimento', 'confirmado', false),
  ('u5', 2, 'paula', 'pr', '14:00'::time, '14:30'::time, 'Lívia Monteiro', 'Exame', 'marcado', false),
  ('u6', 2, 'paula', 'pr', '11:00'::time, '11:30'::time, 'Ângela Moura', 'Exame', 'marcado', false),
  ('w1', 3, 'marina', 'c1', '08:30'::time, '09:15'::time, 'Caio Bastos', 'Consulta', 'confirmado', false),
  ('w2', 3, 'marina', 'c1', '10:30'::time, '11:15'::time, 'Artur Lins', 'Consulta', 'marcado', false),
  ('w3', 3, 'davi', 'c2', '09:00'::time, '09:45'::time, 'Bruno Lacerda', 'Consulta', 'confirmado', false),
  ('w4', 3, 'paula', 'pr', '08:30'::time, '09:30'::time, 'Teresa Nunes', 'Procedimento', 'marcado', false)
      ) x(k, d, p, s, de, ate, n, t, st, e), (select (now() at time zone 'America/Sao_Paulo')::date hoje) h) y
-- Feriado que já fechou a agenda fica fechado: sem isto, rodar de novo na semana do Natal para no meio.
where not exists (select 1 from bloqueios b where b.inicio < f and b.fim > i)
  and (e or not exists (select 1 from compromissos c where c.clinica_id = clinica_atual() and not c.encaixe and c.situacao not in ('cancelado','faltou')
        and (c.profissional_id = md5('lumiar/prof/' || p)::uuid or c.sala_id = md5('lumiar/' || s)::uuid) and tstzrange(c.inicio, c.fim) && tstzrange(i, f)))
on conflict (clinica_id, id) do nothing;
insert into espera (clinica_id, id, paciente_id, profissional_id, tipo_id, preferencia) values
  (clinica_atual(), md5('lumiar/espera/1')::uuid, md5('lumiar/pac/Dalva Pires')::uuid, md5('lumiar/prof/marina')::uuid, md5('lumiar/Consulta')::uuid, 'De manhã'),
  (clinica_atual(), md5('lumiar/espera/2')::uuid, md5('lumiar/pac/Odete Ramos')::uuid, null, md5('lumiar/Retorno')::uuid, 'Qualquer dia depois das 15h')
on conflict do nothing;
insert into frases (clinica_id, id, atalho, texto) values
  (clinica_atual(), md5('lumiar/frase/retorno')::uuid, 'retorno', 'Retorno em ___ dias, antes se piorar.'),
  (clinica_atual(), md5('lumiar/frase/sem-queixa')::uuid, 'sem-queixa', 'Sem queixas hoje.')
on conflict do nothing;

-- Aroeira
select set_config('app.clinica', md5('aroeira')::uuid::text, true);
insert into clinica_areas (clinica_id, areas) values (clinica_atual(), '{odonto}') on conflict do nothing;
insert into salas (clinica_id, id, nome) values (clinica_atual(), md5('aroeira/cadeira')::uuid, 'Cadeira 1') on conflict do nothing;
insert into usuarios (clinica_id, id, nome, email, cargo, senha_hash, pin_hash) values
  (clinica_atual(), md5('aroeira/taina')::uuid, 'Dra. Tainá Rocha', 'taina@aroeira.exemplo', 'Profissional', '$argon2id$v=19$m=19456,t=2,p=1$2wPFmDC9oOu13MzGf2/S1A$jsf85e+vG4RvWAWF3rjGf4/C2XcEUGwdSSMGR/kVQdk', '$argon2id$v=19$m=19456,t=2,p=1$mKRErtOrqV54Q/rpwCyZJw$TDQ9TIgrAyha1CSVP5JfKUAP+qNJ4HO1/oxXH5tj9jo'),
  (clinica_atual(), md5('aroeira/gerente')::uuid, 'Gerência Aroeira', 'gerencia@aroeira.exemplo', 'Gerencia', '$argon2id$v=19$m=19456,t=2,p=1$2wPFmDC9oOu13MzGf2/S1A$jsf85e+vG4RvWAWF3rjGf4/C2XcEUGwdSSMGR/kVQdk', '$argon2id$v=19$m=19456,t=2,p=1$mKRErtOrqV54Q/rpwCyZJw$TDQ9TIgrAyha1CSVP5JfKUAP+qNJ4HO1/oxXH5tj9jo')
on conflict do nothing;
insert into profissionais (clinica_id, id, usuario_id, nome, curto, conselho, sala_id) values
  (clinica_atual(), md5('aroeira/prof/taina')::uuid, md5('aroeira/taina')::uuid, 'Dra. Tainá Rocha', 'Dra. Tainá', 'CRO 98765 SP', md5('aroeira/cadeira')::uuid)
on conflict do nothing;
insert into tipos_atendimento (clinica_id, id, nome, duracao_min) values (clinica_atual(), md5('aroeira/Avaliação')::uuid, 'Avaliação', 40) on conflict do nothing;
insert into profissional_tipos (clinica_id, profissional_id, tipo_id) values (clinica_atual(), md5('aroeira/prof/taina')::uuid, md5('aroeira/Avaliação')::uuid) on conflict do nothing;
insert into expedientes (clinica_id, id, profissional_id, dia, de_min, ate_min)
select clinica_atual(), md5('aroeira/exp/' || d)::uuid, md5('aroeira/prof/taina')::uuid, d, 480, 1080 from generate_series(1, 5) d on conflict do nothing;
insert into pacientes (clinica_id, id, nome, nascimento) values (clinica_atual(), md5('aroeira/pac/raul')::uuid, 'Raul Pimenta', date '1985-08-02') on conflict do nothing;
insert into modulos_clinica (clinica_id, modulo, estado) values (clinica_atual(), 'arcada_3d', 'ligado') on conflict do nothing;
commit;

-- Financeiro da Lumiar: os números das telas de Repasses, Orçamentos e Dono. Os dias andam com o mês de hoje.
begin;
select set_config('app.clinica', md5('lumiar')::uuid::text, true);
insert into convenios (clinica_id, id, nome)
select clinica_atual(), md5('lumiar/conv/' || n)::uuid, 'Convênio ' || n from unnest(array['Cedro', 'Lavanda']) n on conflict do nothing;
insert into procedimentos (clinica_id, id, nome, preco)
select clinica_atual(), md5('lumiar/proc/' || n)::uuid, n, v * 100
from (values ('Consulta', 400), ('Retorno', 200), ('Infiltração', 600), ('Ultrassom', 400), ('Eletrocardiograma', 200), ('Curativo', 150),
             ('Retirada de pontos', 80), ('Acupuntura, 1 sessão', 120), ('Cuidado da pele, 1 sessão', 600), ('Palmilha sob medida', 600),
             ('Órtese de punho', 400), ('Avaliação completa anual', 900)) x(n, v)
on conflict do nothing;
insert into repasse_regras (clinica_id, id, profissional_id, procedimento_id, convenio_id, tipo, valor, de, criada_por)
select clinica_atual(), md5('lumiar/regra/' || k)::uuid, md5('lumiar/prof/' || p)::uuid, md5('lumiar/proc/' || proc)::uuid,
       md5('lumiar/conv/' || conv)::uuid, t, v, date '2026-01-01', md5('lumiar/nico')::uuid
from (values (1, 'marina', 'Consulta', 'Cedro', 'percentual', 4000), (2, 'marina', null, 'Lavanda', 'percentual', 4500),
             (3, 'marina', null, null, 'percentual', 5000), (4, 'davi', 'Infiltração', 'Cedro', 'percentual', 5000),
             (5, 'davi', 'Infiltração', null, 'percentual', 5500), (6, 'davi', null, null, 'percentual', 6000),
             (7, 'paula', 'Curativo', null, 'fixo', 4500)) x(k, p, proc, conv, t, v)
on conflict do nothing;

-- Cada atendimento e o pagamento dele. `m` 0 é este mês e 1 é o anterior. O que ainda não entrou fica sem pagamento.
create temp table exemplo_linhas on commit drop as
select md5('lumiar/prod/' || mes || '/' || k)::uuid as id, md5('lumiar/pago/' || mes || '/' || k)::uuid as pago, least(mes + d - 1, hoje) as dia, x.*
from (select row_number() over () as k, v.* from (values
  (0, 2, 'marina', 'Nair Coelho', 'Consulta', null, 400, 0, 12, 'credito', 'recebido', null),
  (0, 4, 'marina', 'Bruno Lacerda', 'Consulta', 'Cedro', 160, 0, 0, 'convenio', 'recebido', null),
  (0, 7, 'marina', 'Teresa Nunes', 'Eletrocardiograma', null, 200, 0, 0, 'pix', 'recebido', null),
  (0, 9, 'marina', 'Otávio Senna', 'Retorno', 'Lavanda', 200, 0, 0, 'convenio', 'recebido', null),
  (0, 11, 'marina', 'Ângela Moura', 'Consulta', 'Cedro', 160, 0, 0, null, 'glosa', 'O Convênio Cedro recusou a guia: faltou a autorização.'),
  (0, 14, 'marina', 'Helena Prado', 'Consulta', null, 400, 0, 12, 'credito', 'recebido', null),
  (0, 16, 'marina', 'Selma Duarte', 'Consulta', 'Lavanda', 200, 0, 0, null, 'aguarda', 'O Convênio Lavanda ainda não pagou esta guia.'),
  (0, 21, 'marina', 'Rosa Amaral', 'Consulta', null, 400, 0, 0, 'pix', 'recebido', null),
  (0, 21, 'marina', 'Lívia Monteiro', 'Consulta', null, 400, 0, 12, 'credito', 'recebido', null),
  (0, 21, 'marina', 'Caio Bastos', 'Consulta', 'Cedro', 160, 0, 0, null, 'aguarda', 'O Convênio Cedro ainda vai pagar.'),
  (0, 3, 'davi', 'Pedro Vidal', 'Consulta', null, 400, 0, 0, 'pix', 'recebido', null),
  (0, 8, 'davi', 'Joana Tavares', 'Infiltração', null, 600, 60, 0, 'pix', 'recebido', null),
  (0, 10, 'davi', 'Igor Matos', 'Infiltração', 'Cedro', 420, 60, 0, 'convenio', 'recebido', null),
  (0, 15, 'davi', 'Artur Lins', 'Retorno', null, 200, 0, 0, 'dinheiro', 'recebido', null),
  (0, 17, 'davi', 'Ângela Moura', 'Ultrassom', null, 400, 0, 0, 'pix', 'recebido', null),
  (0, 18, 'davi', 'Rui Sampaio', 'Infiltração', 'Cedro', 420, 60, 0, null, 'aguarda', 'O Convênio Cedro ainda não pagou esta guia.'),
  (0, 21, 'davi', 'Joana Tavares', 'Consulta', null, 400, 0, 0, 'pix', 'recebido', null),
  (0, 2, 'paula', 'Helena Prado', 'Curativo', null, 150, 30, 0, 'pix', 'recebido', null),
  (0, 7, 'paula', 'Otávio Senna', 'Curativo', 'Lavanda', 120, 30, 0, 'convenio', 'recebido', null),
  (0, 9, 'paula', 'Rui Sampaio', 'Curativo', 'Cedro', 120, 30, 0, 'convenio', 'recebido', null),
  (0, 11, 'paula', 'Teresa Nunes', 'Curativo', null, 150, 30, 0, 'pix', 'recebido', null),
  (0, 14, 'paula', 'Lívia Monteiro', 'Curativo', null, 150, 30, 0, 'dinheiro', 'recebido', null),
  (0, 16, 'paula', 'Nair Coelho', 'Curativo', 'Cedro', 120, 30, 0, null, 'aguarda', 'O Convênio Cedro ainda não pagou esta guia.'),
  (0, 18, 'paula', 'Selma Duarte', 'Retirada de pontos', null, 80, 0, 0, 'pix', 'recebido', null),
  (0, 21, 'paula', 'Rui Sampaio', 'Curativo', 'Cedro', 120, 30, 0, null, 'aguarda', 'O Convênio Cedro ainda vai pagar.'),
  (1, 4, 'marina', 'Nair Coelho', 'Consulta', null, 400, 0, 0, 'pix', 'recebido', null),
  (1, 11, 'marina', 'Helena Prado', 'Consulta', null, 400, 0, 12, 'credito', 'recebido', null),
  (1, 18, 'marina', 'Bruno Lacerda', 'Consulta', 'Cedro', 160, 0, 0, 'convenio', 'recebido', null),
  (1, 25, 'marina', 'Otávio Senna', 'Consulta', 'Lavanda', 200, 0, 0, 'convenio', 'recebido', null),
  (1, 5, 'davi', 'Pedro Vidal', 'Consulta', null, 400, 0, 0, 'pix', 'recebido', null),
  (1, 12, 'davi', 'Igor Matos', 'Infiltração', 'Cedro', 420, 60, 0, 'convenio', 'recebido', null),
  (1, 19, 'davi', 'Joana Tavares', 'Infiltração', null, 600, 60, 0, 'pix', 'recebido', null),
  (1, 6, 'paula', 'Rui Sampaio', 'Curativo', 'Cedro', 120, 30, 0, 'convenio', 'recebido', null),
  (1, 13, 'paula', 'Teresa Nunes', 'Curativo', null, 150, 30, 0, 'pix', 'recebido', null),
  (1, 20, 'paula', 'Lívia Monteiro', 'Curativo', null, 150, 30, 0, 'pix', 'recebido', null),
  (1, 27, 'paula', 'Otávio Senna', 'Curativo', 'Lavanda', 120, 30, 0, 'convenio', 'recebido', null)
    ) v(m, d, prof, pac, proc, conv, valor, material, taxa, forma, situacao, porque)) x,
  lateral (select (now() at time zone 'America/Sao_Paulo')::date as hoje) h,
  lateral (select (date_trunc('month', hoje) - make_interval(months => m))::date as mes) i
-- Rodando de novo no mês seguinte, o mês que virou anterior já tem as linhas dele.
where m = 0 or not exists (select 1 from producao p where p.dia >= mes and p.dia < date_trunc('month', hoje));
insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, taxa, forma, vence_em, dia, confirmado_em, confirmado_por,
                         paciente_id, convenio_id, criado_por)
select clinica_atual(), pago, 'entrada', 'confirmado', proc || ', ' || pac, 'atendimentos', valor * 100, taxa * 100, forma, dia, dia,
       least(now(), (dia + time '18:00') at time zone 'America/Sao_Paulo'), md5('lumiar/nico')::uuid, md5('lumiar/pac/' || pac)::uuid,
       md5('lumiar/conv/' || conv)::uuid, md5('lumiar/bia')::uuid
from exemplo_linhas where situacao = 'recebido' on conflict do nothing;
insert into producao (clinica_id, id, profissional_id, paciente_id, procedimento_id, convenio_id, lancamento_id, dia, valor, desconto, desconto_nome,
                      taxa, situacao, recebido_em, explicacao)
select clinica_atual(), id, md5('lumiar/prof/' || prof)::uuid, md5('lumiar/pac/' || pac)::uuid, md5('lumiar/proc/' || proc)::uuid,
       md5('lumiar/conv/' || conv)::uuid, case when situacao = 'recebido' then pago end, dia, valor * 100, material * 100,
       case when material > 0 then 'Material usado' end, taxa * 100, situacao, case when situacao = 'recebido' then dia end, porque
from exemplo_linhas on conflict do nothing;
-- Quem foi atendido no mesmo dia, pela mesma pessoa: o começo e o fim da visita dizem quanto tempo a sala ficou ocupada.
update producao p set compromisso_id = c.id
from exemplo_linhas e join compromissos c on c.clinica_id = clinica_atual() and c.situacao = 'finalizado' and c.paciente_id = md5('lumiar/pac/' || e.pac)::uuid
  and c.profissional_id = md5('lumiar/prof/' || e.prof)::uuid and (c.inicio at time zone 'America/Sao_Paulo')::date = e.dia
where p.clinica_id = clinica_atual() and p.id = e.id and p.compromisso_id is null and p.fechamento_id is null;

-- O mês anterior já fechou, com a conta da regra de cada um, e foi pago na primeira semana deste mês, um por dia.
create temp table exemplo_repasse on commit drop as
select x.*, md5('lumiar/fecha/' || mes || x.prof)::uuid as fechamento, r.id as regra, r.tipo = 'fixo' as fixo,
       case r.tipo when 'fixo' then r.valor else x.liquido * r.valor / 10000 end as repasse
from (select e.*, date_trunc('month', e.dia)::date as mes, e.valor * 100::bigint as bruto, (e.valor - e.material - e.taxa) * 100::bigint as liquido from exemplo_linhas e where e.m = 1) x,
     lateral (select g.* from repasse_regras g where g.clinica_id = clinica_atual() and g.profissional_id = md5('lumiar/prof/' || x.prof)::uuid
                and (g.procedimento_id is null or g.procedimento_id = md5('lumiar/proc/' || x.proc)::uuid) and (g.convenio_id is null or g.convenio_id = md5('lumiar/conv/' || x.conv)::uuid)
              order by g.procedimento_id is null, g.convenio_id is null limit 1) r;
create temp table exemplo_fecha on commit drop as
select t.*, md5('lumiar/prof/' || prof)::uuid as profissional, least(now(), (d.pago - 1 + time '16:20') at time zone 'America/Sao_Paulo') as em, d.pago
from (select fechamento, prof, mes, sum(repasse)::bigint as total, row_number() over (order by prof) as n,
             jsonb_build_object('produzido', sum(bruto), 'nao_entrou', 0, 'retido', 0, 'descontos', sum(bruto - liquido), 'base', sum(liquido), 'repasse', sum(repasse),
               'fica', sum(liquido - repasse), 'ajuste', 0, 'a_receber', sum(repasse), 'linhas', count(*), 'ajustes', '[]'::jsonb) as resumo
      from exemplo_repasse group by 1, 2, 3) t,
     lateral (select g::date as pago from generate_series(mes + interval '1 month 2 days', mes + interval '1 month 9 days', interval '1 day') g
              where extract(isodow from g) < 6 order by g offset t.n - 1 limit 1) d;
insert into repasse_fechamentos (clinica_id, id, profissional_id, mes, total, resumo, resumo_hash, fechado_por, fechado_em)
select clinica_atual(), fechamento, profissional, mes, total, resumo, sha256(convert_to(resumo::text, 'UTF8')), md5('lumiar/nico')::uuid, min(em) over ()
from exemplo_fecha on conflict do nothing;
insert into repasse_linhas (clinica_id, fechamento_id, producao_id, dia, situacao, valor, desconto, taxa, regra_id, repasse, retido)
select clinica_atual(), fechamento, id, dia, situacao, bruto, material * 100, taxa * 100, regra, repasse, 0 from exemplo_repasse on conflict do nothing;
update producao p set fechamento_id = x.fechamento, repasse_fixo = x.fixo from exemplo_repasse x where p.clinica_id = clinica_atual() and p.id = x.id;
insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, forma, vence_em, dia, confirmado_em, confirmado_por, criado_por, criado_em, repasse_de)
select clinica_atual(), md5('lumiar/repasse/' || fechamento)::uuid, 'saida', case when foi then 'confirmado' else 'previsto' end,
       'Repasse de ' || (array['janeiro','fevereiro','março','abril','maio','junho','julho','agosto','setembro','outubro','novembro','dezembro'])[extract(month from mes)::int]
         || ', ' || (select curto from profissionais where clinica_id = clinica_atual() and id = profissional), 'equipe', total, case when foi then 'transferencia' end, pago, pago,
       case when foi then (pago + time '15:00') at time zone 'America/Sao_Paulo' end, case when foi then md5('lumiar/nico')::uuid end, md5('lumiar/nico')::uuid, em, fechamento
from (select f.*, pago < (now() at time zone 'America/Sao_Paulo')::date as foi from exemplo_fecha f) f on conflict do nothing;
insert into repasse_ajustes (clinica_id, id, profissional_id, mes, valor, motivo, criado_por)
select clinica_atual(), md5('lumiar/ajuste/' || mes)::uuid, md5('lumiar/prof/davi')::uuid, mes, 6000,
       'Cobriu o plantão, combinado com a direção', md5('lumiar/nico')::uuid
from (select date_trunc('month', now() at time zone 'America/Sao_Paulo')::date as mes) h
where not exists (select 1 from repasse_fechamentos f where f.mes = h.mes) on conflict do nothing;

-- Orçamentos: dias contados a partir de hoje.
insert into orcamentos (clinica_id, id, paciente_id, titulo, situacao, total, parcelas, valido_ate, chamar_em, motivo, enviado_em, visto_em,
                        visto_vezes, respondido_em, criado_por, criado_em, versao)
select clinica_atual(), md5('lumiar/orc/' || k)::uuid, md5('lumiar/pac/' || pac)::uuid, titulo, s, valor * 100, x, hoje + env + 30, hoje + chamar, mot,
       now() + make_interval(days => env), now() + make_interval(days => visto), vezes, now() + make_interval(days => resp),
       md5('lumiar/bia')::uuid, now() + make_interval(days => env, mins => -10), case when s = 'enviado' then 2 else 3 end
from (values (1, 'Otávio Senna', 'Avaliação completa anual', 900, 1, 'enviado', -10, null, 0, -3, null, null),
             (2, 'Bruno Lacerda', 'Acupuntura, 10 sessões', 1200, 3, 'enviado', -7, -6, 3, 0, null, null),
             (3, 'Rosa Amaral', 'Cuidado da pele, 3 sessões', 1800, 3, 'enviado', -5, -5, 2, 0, null, null),
             (4, 'Joana Tavares', 'Palmilha sob medida', 600, 1, 'enviado', -3, -3, 1, 2, null, null),
             (5, 'Teresa Nunes', 'Pequeno procedimento', 2500, 5, 'enviado', -4, -2, 2, 7, null, null),
             (6, 'Lívia Monteiro', 'Cuidado da pele, 2 sessões', 1400, 2, 'fechado', -9, -9, 2, null, null, -3),
             (7, 'Pedro Vidal', 'Acupuntura, 10 sessões', 1200, 3, 'fechado', -14, -13, 1, null, null, -11),
             (8, 'Ângela Moura', 'Órtese de punho', 400, 1, 'fechado', -12, -12, 1, null, null, -10),
             (9, 'Caio Bastos', 'Pequeno procedimento', 2000, 1, 'recusado', -20, -19, 1, 30, 'Preço', -6),
             (10, 'Rui Sampaio', 'Acupuntura, 8 sessões', 1000, 1, 'recusado', -18, -17, 1, 21, 'Vai esperar', -4))
     o(k, pac, titulo, valor, x, s, env, visto, vezes, chamar, mot, resp),
     (select (now() at time zone 'America/Sao_Paulo')::date as hoje) h
on conflict do nothing;
insert into orcamento_itens (clinica_id, orcamento_id, ordem, procedimento_id, descricao, quantidade, preco)
select clinica_atual(), md5('lumiar/orc/' || k)::uuid, 1, md5('lumiar/proc/' || proc)::uuid, d, q, v * 100
from (values (1, 'Avaliação completa anual', 'Avaliação completa anual', 1, 900), (2, 'Acupuntura, 1 sessão', 'Acupuntura, 1 sessão', 10, 120),
             (3, 'Cuidado da pele, 1 sessão', 'Cuidado da pele, 1 sessão', 3, 600), (4, 'Palmilha sob medida', 'Palmilha sob medida', 1, 600),
             (5, null, 'Pequeno procedimento', 1, 2500), (6, null, 'Cuidado da pele, 1 sessão', 2, 700),
             (7, 'Acupuntura, 1 sessão', 'Acupuntura, 1 sessão', 10, 120), (8, 'Órtese de punho', 'Órtese de punho', 1, 400),
             (9, null, 'Pequeno procedimento', 1, 2000), (10, null, 'Acupuntura, 1 sessão', 8, 125)) x(k, proc, d, q, v)
on conflict do nothing;
insert into orcamento_contatos (clinica_id, id, orcamento_id, quando, usuario_id, resposta, texto, chamar_em)
select clinica_atual(), md5('lumiar/contato/' || k)::uuid, md5('lumiar/orc/' || k)::uuid, now() + make_interval(days => em), md5('lumiar/bia')::uuid,
       r, t, (now() at time zone 'America/Sao_Paulo')::date + chamar
from (values (2, -6, 'pensando', 'Perguntou se dá para dividir em 3', 0), (6, -3, 'fechou', null, null), (7, -11, 'fechou', null, null),
             (8, -10, 'fechou', null, null), (9, -6, 'recusou', 'Preço', 30), (10, -4, 'recusou', 'Vai esperar', 21)) x(k, em, r, t, chamar)
on conflict do nothing;
insert into lancamentos (clinica_id, id, tipo, descricao, categoria, valor, vence_em, dia, paciente_id, orcamento_id, parcela, parcelas, criado_por)
select clinica_atual(), md5('lumiar/parcela/' || k || '/' || n)::uuid, 'entrada', o.titulo, 'orcamentos', o.total / o.parcelas, dia, dia, o.paciente_id,
       o.id, n, o.parcelas, o.criado_por
from generate_series(6, 8) k join orcamentos o on o.id = md5('lumiar/orc/' || k)::uuid cross join lateral generate_series(1, o.parcelas) n,
     lateral (select ((now() at time zone 'America/Sao_Paulo')::date + 5 + make_interval(months => n - 1))::date as dia) v
on conflict do nothing;
insert into autorizacoes (clinica_id, id, paciente_id, convenio_id, descricao, situacao, sessoes, usadas, pedida_em, vence_em, recurso_ate, motivo)
select clinica_atual(), md5('lumiar/aut/' || pac)::uuid, md5('lumiar/pac/' || pac)::uuid, md5('lumiar/conv/' || conv)::uuid, d, s, n, u, hoje - ha,
       hoje + vence, hoje + recurso, mot
from (values ('Rui Sampaio', 'Ressonância do joelho', 'Cedro', 'negada', null, 0, 6, null, 7, 'Faltou o laudo.'),
             ('Pedro Vidal', 'Acupuntura, 10 sessões', 'Lavanda', 'autorizada', 10, 4, 28, 2, null, null),
             ('Teresa Nunes', 'Pequeno procedimento', 'Cedro', 'pedida', null, 0, 7, null, null, 'Pediram um relatório.'),
             ('Ângela Moura', 'Ultrassom do punho', 'Cedro', 'pedida', null, 0, 9, null, null, null),
             ('Joana Tavares', 'Acupuntura, 10 sessões', 'Lavanda', 'autorizada', 10, 2, 20, 39, null, null),
             ('Lívia Monteiro', 'Consulta de retorno', 'Cedro', 'autorizada', 1, 0, 5, 25, null, null)) x(pac, d, conv, s, n, u, ha, vence, recurso, mot),
     (select (now() at time zone 'America/Sao_Paulo')::date as hoje) h
on conflict do nothing;

-- O resto do movimento do mês, um lançamento por dia útil, até somar o que a tela da direção mostra em milhares.
-- `m` 0 vai até ontem; 1 é o mês anterior até o mesmo dia; 2 é o que faltava dele.
insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, taxa, forma, vence_em, dia, confirmado_em, confirmado_por, criado_por)
select clinica_atual(), md5('lumiar/dia/' || tipo || nome || dia)::uuid, tipo, 'confirmado', descricao,
       case when tipo = 'entrada' then 'atendimentos' else nome end, falta / dias + case when ordem <= falta % dias then 1 else 0 end
         -- O repasse pago naquele dia já é parte da equipe.
         - case when nome = 'equipe' then coalesce((select sum(l.valor) from lancamentos l where l.repasse_de is not null and l.situacao = 'confirmado' and l.dia = y.dia), 0)::bigint else 0 end,
       -- A maquininha fica com 3% do crédito.
       case when nome = 'credito' then round((falta / dias + case when ordem <= falta % dias then 1 else 0 end) * 0.03) else 0 end,
       case when tipo = 'entrada' then nome else 'transferencia' end, dia, dia,
       (dia + time '19:00') at time zone 'America/Sao_Paulo', md5('lumiar/nico')::uuid, md5('lumiar/nico')::uuid
from (select x.*, t.dia, count(*) over j as dias, row_number() over (partition by x.m, x.tipo, x.nome order by t.dia) as ordem,
             x.mil * 100000 - coalesce((select sum(l.valor) from lancamentos l join exemplo_linhas e on e.pago = l.id
                                        where x.tipo = 'entrada' and l.forma = x.nome and l.dia >= x.de and l.dia < x.ate), 0)::bigint as falta
      from (select v.*, case m when 0 then m1 when 1 then p1 else p2 end as de, case m when 0 then hoje when 1 then p2 else m1 end as ate
            from (values (0, 'entrada', 'pix', 31, 'Recebimentos do dia em Pix'), (0, 'entrada', 'credito', 30, 'Recebimentos do dia no cartão'),
                         (0, 'entrada', 'dinheiro', 4, 'Recebimentos do dia em dinheiro'), (0, 'entrada', 'convenio', 20, 'Pagamento de convênios'),
                         (0, 'saida', 'equipe', 30, 'Equipe'), (0, 'saida', 'aluguel', 12, 'Aluguel e contas'),
                         (0, 'saida', 'material', 6, 'Material'), (0, 'saida', 'impostos', 4, 'Impostos'),
                         (1, 'entrada', 'pix', 27, 'Recebimentos do dia em Pix'), (1, 'entrada', 'credito', 26, 'Recebimentos do dia no cartão'),
                         (1, 'entrada', 'dinheiro', 4, 'Recebimentos do dia em dinheiro'), (1, 'entrada', 'convenio', 18, 'Pagamento de convênios'),
                         (1, 'saida', 'equipe', 28, 'Equipe'), (1, 'saida', 'aluguel', 10, 'Aluguel e contas'),
                         (1, 'saida', 'material', 6, 'Material'), (1, 'saida', 'impostos', 4, 'Impostos'),
                         (2, 'entrada', 'pix', 15, 'Recebimentos do dia em Pix'), (2, 'entrada', 'credito', 14, 'Recebimentos do dia no cartão'),
                         (2, 'entrada', 'dinheiro', 2, 'Recebimentos do dia em dinheiro'), (2, 'entrada', 'convenio', 9, 'Pagamento de convênios'),
                         (2, 'saida', 'equipe', 14, 'Equipe'), (2, 'saida', 'aluguel', 4, 'Aluguel e contas'),
                         (2, 'saida', 'material', 4, 'Material'), (2, 'saida', 'impostos', 2, 'Impostos')) v(m, tipo, nome, mil, descricao),
                 (select hoje, m1, p1, least(m1, p1 + (hoje - m1)) as p2
                  from (select hoje, date_trunc('month', hoje)::date as m1, (date_trunc('month', hoje) - interval '1 month')::date as p1
                        from (select (now() at time zone 'America/Sao_Paulo')::date as hoje) a) b) c) x
      join lateral (select d::date as dia from generate_series(x.de, x.ate - 1, interval '1 day') d where extract(isodow from d) < 6) t on true
      where not exists (select 1 from lancamentos l where l.dia >= x.de and l.dia < x.ate and l.descricao = x.descricao)
      window j as (partition by x.m, x.tipo, x.nome)) y
where falta >= dias on conflict do nothing;
insert into lancamentos (clinica_id, id, tipo, descricao, categoria, valor, vence_em, dia, criado_por)
select clinica_atual(), md5('lumiar/previsto/' || d || fim)::uuid, tipo, d, c, mil * 100000 - coalesce(menos, 0), fim, fim, md5('lumiar/nico')::uuid
from (select (date_trunc('month', now() at time zone 'America/Sao_Paulo') + interval '1 month - 1 day')::date as fim) h,
     lateral (select sum(valor)::bigint as o from lancamentos where categoria = 'orcamentos' and dia <= fim and situacao = 'previsto') s,
     lateral (select sum(valor)::bigint as r from lancamentos where repasse_de is not null and situacao = 'previsto') q,
     lateral (values ('entrada', 'Consultas já marcadas', 'atendimentos', 11, 0::bigint), ('entrada', 'Convênios, com data', 'convenios', 9, 0),
                     ('entrada', 'Parcelas de cartão', 'cartao', 6, s.o), ('saida', 'Equipe', 'equipe', 9, q.r),
                     ('saida', 'Aluguel e contas', 'aluguel', 5, 0)) v(tipo, d, c, mil, menos)
on conflict do nothing;
insert into metas (clinica_id, mes, valor)
select clinica_atual(), date_trunc('month', now() at time zone 'America/Sao_Paulo')::date, 7200000 on conflict do nothing;
commit;

-- Operação e plataforma. Tudo aqui é da Lumiar, com os números das telas aprovadas. `dia` é hoje, ou ontem
-- quando a clínica ainda não chegou na hora do último recado.
begin;
select set_config('app.clinica', md5('lumiar')::uuid::text, true);
update clinicas set subtitulo = 'Clínica médica'
where id = clinica_atual() and versao = 1;

insert into estoque_itens (clinica_id, id, nome, unidade, unidades, passo, criado_em)
select clinica_atual(), md5('lumiar/estoque/' || nome)::uuid, nome, um, muitos, passo, now() - interval '60 days'
from (values ('Luva M', 'caixa', 'caixas', 5), ('Gaze estéril', 'pacote', 'pacotes', 50), ('Álcool 70%', 'frasco', 'frascos', 6),
             ('Papel para maca', 'rolo', 'rolos', 6), ('Seringa 5 mL', 'unidade', 'unidades', 50), ('Eletrodo de eletro', 'unidade', 'unidades', 50),
             ('Curativo adesivo', 'unidade', 'unidades', 50), ('Agulha 25x7', 'unidade', 'unidades', 100),
             ('Máscara cirúrgica', 'caixa', 'caixas', 4)) x(nome, um, muitos, passo)
on conflict do nothing;
-- Saldo de hoje, lote e quantos dias faltam para vencer. O primeiro lote de cada item é o que vem sendo usado: de
-- `cada` em `cada` dias sai `usa`.
create temp table exemplo_lotes on commit drop as
select *, md5('lumiar/estoque/' || nome)::uuid as item, md5('lumiar/lote/' || lote)::uuid as lote_id,
       case when usa > 0 then usa * (29 / cada + 1) else 0 end as gasto
from (values ('Luva M', 2, 'LV-204', 300, 1, 2), ('Gaze estéril', 90, 'GZ-118', 210, 9, 1), ('Álcool 70%', 9, 'AL-077', 400, 1, 2),
             ('Papel para maca', 10, 'PM-031', 900, 1, 2), ('Seringa 5 mL', 100, 'SR-412', 10, 8, 1), ('Seringa 5 mL', 140, 'SR-530', 500, 0, 1),
             ('Eletrodo de eletro', 155, 'EL-009', 360, 5, 1), ('Curativo adesivo', 120, 'CA-260', 18, 5, 1),
             ('Curativo adesivo', 80, 'CA-301', 420, 0, 1), ('Agulha 25x7', 320, 'AG-155', 700, 8, 1),
             ('Máscara cirúrgica', 12, 'MC-090', 600, 1, 4)) x(nome, saldo, lote, vence, usa, cada);
insert into estoque_lotes (clinica_id, id, item_id, lote, vence_em)
select clinica_atual(), lote_id, item, lote, (now() at time zone 'America/Sao_Paulo')::date + vence from exemplo_lotes on conflict do nothing;
create function pg_temp.id_da_hora(t timestamptz, semente text) returns uuid language sql as $$
  select (lpad(to_hex(floor(extract(epoch from t) * 1000)::bigint), 12, '0') || '7' || substr(md5(semente), 1, 3) || '8' || substr(md5(semente), 4, 15))::uuid
$$;
insert into estoque_movimentos (clinica_id, id, item_id, lote_id, pedido, tipo, quantidade, usuario_id, quando)
select clinica_atual(), pg_temp.id_da_hora(t, lote), item, lote_id, md5('lumiar/entrada/' || lote)::uuid, 'entrada', saldo + gasto,
       md5('lumiar/paula')::uuid, t
from (select *, now() - case when usa > 0 then interval '45 days' else interval '5 days' end as t from exemplo_lotes) x
on conflict do nothing;
insert into estoque_movimentos (clinica_id, id, item_id, lote_id, pedido, tipo, quantidade, destino, usuario_id, quando)
select clinica_atual(), pg_temp.id_da_hora(t, lote || n), item, lote_id, md5('lumiar/uso/' || lote || n)::uuid, 'uso', -usa,
       (array['Consultório 1', 'Consultório 2', 'Sala de procedimentos'])[1 + n % 3], md5('lumiar/paula')::uuid, t
from (select l.*, n, now() - make_interval(days => n * l.cada, mins => 20) as t from exemplo_lotes l, generate_series(0, 29) n
      where l.usa > 0 and n <= 29 / l.cada) x
on conflict do nothing;

create temp table exemplo_dia on commit drop as
select (n::date - case when n::time < '10:30' then 1 else 0 end)::date as dia from (select now() at time zone 'America/Sao_Paulo' as n) x;
create function pg_temp.as_horas(p_dia date, p_hora text) returns timestamptz language sql as $$
  select (p_dia + p_hora::time) at time zone 'America/Sao_Paulo'
$$;
create temp table exemplo_canais (canal text, nome text, gente text[]) on commit drop;
insert into exemplo_canais values ('rec', 'Recepção', '{bia,paula,marina,davi,sofia}'), ('enf', 'Enfermagem', '{paula,marina,davi}'),
  ('fin', 'Financeiro', '{nico,sofia}'), ('dir', 'Direção', '{marina,sofia}'), ('bia+paula', null, '{bia,paula}'), ('bia+nico', null, '{bia,nico}');
-- A conversa de duas pessoas tem o endereço que o servidor daria a ela.
create function pg_temp.canal(p text) returns uuid language sql as $$
  select case when p like '%+%' then md5('direta/' || least(a, b) || '/' || greatest(a, b))::uuid else md5('lumiar/canal/' || p)::uuid end
  from (select md5('lumiar/' || split_part(p, '+', 1))::uuid as a, md5('lumiar/' || split_part(p, '+', 2))::uuid as b) x
$$;
insert into canais (clinica_id, id, nome, direta)
select clinica_atual(), pg_temp.canal(canal), nome, nome is null from exemplo_canais on conflict do nothing;
insert into canal_pessoas (clinica_id, canal_id, usuario_id, lido_ate)
select clinica_atual(), pg_temp.canal(c.canal), md5('lumiar/' || p)::uuid, coalesce(pg_temp.as_horas(d.dia, n.ate), now())
from exemplo_dia d, exemplo_canais c cross join lateral unnest(c.gente) p
left join (values ('enf', 'paula', '10:11'), ('bia+nico', 'bia', '09:50'), ('rec', 'marina', '10:10'), ('rec', 'davi', '10:10'),
                  ('rec', 'sofia', '10:10'), ('fin', 'sofia', '09:00')) n(canal, quem, ate) on n.canal = c.canal and n.quem = p
on conflict do nothing;
create temp table exemplo_recados on commit drop as
select * from (values
  (1, 'rec', 'davi', '09:18', 'Joana precisa voltar em 30 dias. Dá para marcar antes de ela sair?', 'Joana Tavares', '{}'::text[]),
  (2, 'rec', 'marina', '09:47', 'Quando o exame da Rosa chegar, me avisem.', 'Rosa Amaral', '{bia}'),
  (3, 'rec', 'paula', '10:04', 'Sala de procedimentos pronta para o Pedro.', null, '{davi,bia}'),
  (4, 'rec', 'bia', '10:16', 'Chegou o exame da Rosa por e-mail. Paula, você confere?', 'Rosa Amaral', '{}'),
  (5, 'enf', 'marina', '09:46', 'Caio pode passar aí para o curativo.', 'Caio Bastos', '{paula}'),
  (6, 'enf', 'paula', '10:10', 'Curativo feito. Ele já saiu.', null, '{marina}'),
  (7, 'enf', 'davi', '10:12', 'Vou precisar de você com o Pedro às 10:45.', 'Pedro Vidal', '{}'),
  (8, 'fin', 'nico', '09:30', 'Faltam dois recibos de sexta.', null, '{}'),
  (9, 'dir', 'sofia', '08:20', 'O aviso do recesso já está no mural.', null, '{marina}'),
  (10, 'bia+paula', 'bia', '08:05', 'Bom dia! Você almoça às 12:00 hoje?', null, '{}'),
  (11, 'bia+paula', 'paula', '08:07', 'Sim. Volto às 13:00.', null, '{bia}'),
  (12, 'bia+nico', 'nico', '09:55', 'O recibo da Joana já pode sair.', 'Joana Tavares', '{}')) x(n, canal, de, hora, texto, paciente, ok);
insert into recados (clinica_id, id, canal_id, de, texto, paciente_id, enviado_em)
select clinica_atual(), md5('lumiar/recado/' || n)::uuid, pg_temp.canal(canal), md5('lumiar/' || de)::uuid, texto,
       md5('lumiar/pac/' || paciente)::uuid, pg_temp.as_horas(dia, hora)
from exemplo_recados, exemplo_dia on conflict do nothing;
insert into recado_respostas (clinica_id, recado_id, usuario_id, resposta, quando)
select clinica_atual(), md5('lumiar/recado/' || n)::uuid, md5('lumiar/' || p)::uuid, 'entendi', pg_temp.as_horas(dia, hora) + interval '2 minutes'
from exemplo_dia, exemplo_recados cross join lateral unnest(ok) p on conflict do nothing;
insert into tarefas (clinica_id, id, texto, de, para, recado_id, prazo, feita_em, feita_por, criada_em)
select clinica_atual(), md5('lumiar/tarefa/' || n)::uuid, texto, md5('lumiar/' || de)::uuid, md5('lumiar/' || para)::uuid,
       md5('lumiar/recado/' || recado)::uuid, pg_temp.as_horas(dia, prazo), pg_temp.as_horas(dia, feita),
       case when feita is not null then md5('lumiar/' || para)::uuid end, pg_temp.as_horas(dia, '08:00')
from exemplo_dia, (values
  (1, 'Marcar o retorno da Joana em 30 dias', 'davi', 'bia', 1, '09:30', '09:26'),
  (2, 'Avisar a Dra. Marina quando o exame da Rosa chegar', 'marina', 'bia', 2, '12:00', null),
  (3, 'Ajudar o Dr. Davi com o Pedro', 'davi', 'paula', 7, '10:45', null),
  (4, 'Repor as luvas do Consultório 2', 'paula', 'paula', null, '18:00', null),
  (5, 'Ligar para a Teresa e confirmar as 11:00', 'paula', 'bia', null, '10:30', null),
  (6, 'Achar os dois recibos de sexta', 'sofia', 'nico', 8, '18:00', null)) x(n, texto, de, para, recado, prazo, feita)
on conflict do nothing;
create temp table exemplo_mural on commit drop as
select *, md5('lumiar/mural/' || n)::uuid as id from (values
  (1, 'sofia', 0, '08:15', 'Dias 24 e 31 fechamos ao meio-dia', 'Em 25 de dezembro e 1 de janeiro não abrimos. Se você tem paciente marcado nesses dias, fale com a Bia até quarta.', '{sofia,marina,bia,nico}'::text[]),
  (2, 'sofia', 3, '17:00', 'Recado de trabalho, só por aqui', 'Nada de paciente no WhatsApp pessoal. Aqui o recado fica guardado, e só vê quem pode.', '{sofia,marina,paula,bia,nico}'),
  (3, 'marina', 4, '12:00', 'Peça documento com foto na primeira vez', 'Vale para todos, até para quem a gente conhece.', '{sofia,marina,paula,bia,nico,davi}')) x(n, de, dias, hora, titulo, texto, leram);
insert into mural (clinica_id, id, titulo, texto, de, criado_em)
select clinica_atual(), id, titulo, texto, md5('lumiar/' || de)::uuid, pg_temp.as_horas(dia - dias, hora) from exemplo_mural, exemplo_dia
on conflict do nothing;
insert into mural_leituras (clinica_id, aviso_id, usuario_id, quando)
select clinica_atual(), id, md5('lumiar/' || p)::uuid, pg_temp.as_horas(dia - dias, hora) + interval '10 minutes'
from exemplo_dia, exemplo_mural cross join lateral unnest(leram) p on conflict do nothing;

insert into horarios_clinica (clinica_id, dia, de_min, ate_min)
select clinica_atual(), d, 480, case when d = 6 then 720 else 1080 end from generate_series(1, 6) d on conflict do nothing;
-- O feriado e o bloqueio dele, como o servidor grava.
insert into feriados (clinica_id, dia, nome)
select clinica_atual(), dia, nome from (values (date '2026-12-25', 'Natal'), (date '2027-01-01', 'Ano-novo')) x(dia, nome) on conflict do nothing;
insert into bloqueios (clinica_id, id, inicio, fim, motivo, sobre_marcados, criado_por)
select clinica_id, md5('feriado/' || clinica_id::text || '/' || dia::text)::uuid, dia::timestamp at time zone 'America/Sao_Paulo',
       (dia + 1)::timestamp at time zone 'America/Sao_Paulo', nome, true, md5('lumiar/sofia')::uuid
from feriados where clinica_id = clinica_atual() on conflict do nothing;

create temp table exemplo_regras on commit drop as
select *, md5('lumiar/regra/' || n)::uuid as id from (values
  (1, 'conf', 60, 'ligar', 'encaixe', null), (2, 'cart', null, 'naomarca', 'partic', null), (3, 'cart', null, 'deixa', null, 'davi'),
  (4, 'espera', 20, 'quem', 'avisado', null), (5, 'semass', 60, 'lembra', null, null), (6, 'desc', 10, 'ger', 'direcao', null),
  (7, 'noite', 1080, 'manha', 'cedo', null), (8, 'alheio', null, 'motivo', 'direcao', null)) x(n, quando, limite, acao, exceto, prof);
insert into regras (clinica_id, id, ordem, quando, limite, acao, exceto, profissional_id, criada_por)
select clinica_atual(), id, n, quando, limite, acao, exceto, md5('lumiar/prof/' || prof)::uuid, md5('lumiar/sofia')::uuid from exemplo_regras
on conflict do nothing;
insert into regra_versoes (clinica_id, regra_id, versao, dados, usuario_id)
select clinica_atual(), id, 1, jsonb_build_object('quando', quando, 'limite', limite, 'acao', acao, 'exceto', exceto,
         'profissional_id', md5('lumiar/prof/' || prof)::uuid, 'ligada', true, 'nota', null), md5('lumiar/sofia')::uuid
from exemplo_regras on conflict do nothing;

insert into mensagens (clinica_id, id, paciente_id, texto, assunto, criada_em)
select clinica_atual(), md5('lumiar/mensagem/' || nome)::uuid, md5('lumiar/pac/' || nome)::uuid, texto, assunto, pg_temp.as_horas(dia, hora)
from exemplo_dia, (values
  ('Teresa Nunes', 'Oi, Teresa. Sua consulta na Lumiar é hoje, às 11:00. Você confirma?', 'confirmacao', '09:40'),
  ('Joana Tavares', 'Oi, Joana. O Dr. Davi pediu um retorno em 30 dias. Qual dia é melhor para você?', 'retorno', '09:26')) x(nome, texto, assunto, hora)
on conflict do nothing;

-- Plataforma: `http://painel.localhost:8081`, com `equipe@silvea.exemplo` e a mesma senha dos outros exemplos.
insert into plataforma_usuarios (id, nome, email, senha_hash)
values (md5('plataforma/equipe')::uuid, 'Equipe Silvea', 'equipe@silvea.exemplo', '$argon2id$v=19$m=19456,t=2,p=1$2wPFmDC9oOu13MzGf2/S1A$jsf85e+vG4RvWAWF3rjGf4/C2XcEUGwdSSMGR/kVQdk') on conflict do nothing;
-- Valores de mentira, redondos de propósito: preço de verdade não se escreve neste repositório.
update planos set preco = x.preco, usuarios_ate = x.ate
from (values ('essencial', 10000, 3), ('clinica', 20000, 25), ('rede', 30000, 60)) x(id, preco, ate) where planos.id = x.id and planos.preco = 0;
insert into contratos (clinica_id, plano_id, situacao, passo, area, responsavel, desde) values
  (md5('lumiar')::uuid, 'clinica', 'ativa', 5, 'Clínica médica', 'Sofia Lins', '2026-03-02'),
  (md5('aroeira')::uuid, 'clinica', 'implantacao', 2, 'Odontologia', 'Dra. Tainá Rocha', '2026-12-01')
on conflict do nothing;
commit;

-- Fichas completas. Os CPF e CNPJ são os que todo exemplo da internet usa, e as ruas não existem.
begin;
select set_config('app.clinica', md5('lumiar')::uuid::text, true);
update clinicas set cnpj = '11222333000181', cnes = '1234567', endereco = 'Rua das Acácias Azuis, 120, Jardim Exemplo, São Paulo SP, CEP 01000-000'
  where id = clinica_atual() and cnpj is null;
-- A chave é inventada e não existe em banco nenhum: o QR de exemplo abre, mas não recebe.
insert into pix_recebe (clinica_id, tipo, chave, nome, cidade)
values (clinica_atual(), 'aleatoria', '00000000-0000-4000-8000-000000000000', 'Clinica Lumiar', 'Sao Paulo') on conflict do nothing;
insert into clinica_ficha (clinica_id, razao_social, inscricao_municipal, telefone, email, cep, rua, numero, bairro, cidade, uf, ibge, responsavel_nome, responsavel_registro)
values (clinica_atual(), 'Lumiar Clínica Integrada Ltda.', '1234567', '(11) 90000-0100', 'contato@lumiar.exemplo', '01000000', 'Rua das Acácias Azuis', '120',
        'Jardim Exemplo', 'São Paulo', 'SP', '3550308', 'Marina Falcão', 'CRM 123456 SP')
on conflict do nothing;
insert into profissionais_ficha (clinica_id, profissional_id, conselho, numero, uf, especialidades, cpf, telefone, endereco) values
  (clinica_atual(), md5('lumiar/prof/marina')::uuid, 'CRM', '123456', 'SP', '[{"nome": "Clínica médica", "rqe": "11111"}, {"nome": "Cardiologia", "rqe": "11112"}]', '12345678909', '(11) 90000-0101', 'Rua das Acácias Azuis, 120, São Paulo SP'),
  (clinica_atual(), md5('lumiar/prof/davi')::uuid, 'CRM', '654321', 'SP', '[{"nome": "Ortopedia e traumatologia", "rqe": "22222"}]', '98765432100', '(11) 90000-0102', 'Rua das Acácias Azuis, 120, São Paulo SP'),
  (clinica_atual(), md5('lumiar/prof/paula')::uuid, 'COREN', '112233', 'SP', '[]', '11122233396', '(11) 90000-0103', 'Rua das Acácias Azuis, 120, São Paulo SP')
on conflict do nothing;
update pacientes set cpf = '52998224725', email = 'nair@paciente.exemplo'
  where id = md5('lumiar/pac/Nair Coelho')::uuid and cpf is null and not exists (select 1 from pacientes where cpf = '52998224725');
insert into pacientes_ficha (clinica_id, paciente_id, cep, rua, numero, complemento, bairro, cidade, uf, ibge, mae, sexo, tratamento,
  emergencia_nome, emergencia_parentesco, emergencia_telefone, carteirinha, conheceu, observacao)
values (clinica_atual(), md5('lumiar/pac/Nair Coelho')::uuid, '01000000', 'Rua dos Ipês Roxos', '45', 'Apto 32', 'Jardim Exemplo', 'São Paulo', 'SP', '3550308',
        'Alzira Coelho', 'feminino', 'Dona Nair', 'Lia Coelho', 'Filha', '(11) 90000-0199', '000111222333', 'Indicação de amiga', 'Prefere horário de manhã.')
on conflict do nothing;

select set_config('app.clinica', md5('aroeira')::uuid::text, true);
update clinicas set cnpj = '11444777000161', endereco = 'Avenida das Aroeiras, 800, Vila Exemplo, São Paulo SP, CEP 02000-000'
  where id = clinica_atual() and cnpj is null;
insert into clinica_ficha (clinica_id, razao_social, inscricao_municipal, telefone, email, cep, rua, numero, bairro, cidade, uf, ibge, responsavel_nome, responsavel_registro)
values (clinica_atual(), 'Aroeira Odontologia Ltda.', '7654321', '(11) 90000-0200', 'contato@aroeira.exemplo', '02000000', 'Avenida das Aroeiras', '800',
        'Vila Exemplo', 'São Paulo', 'SP', '3550308', 'Tainá Rocha', 'CRO 98765 SP')
on conflict do nothing;
insert into profissionais_ficha (clinica_id, profissional_id, conselho, numero, uf, especialidades, cpf, telefone, endereco)
values (clinica_atual(), md5('aroeira/prof/taina')::uuid, 'CRO', '98765', 'SP', '[{"nome": "Implantodontia", "rqe": null}]', '12345678909', '(11) 90000-0201', 'Avenida das Aroeiras, 800, São Paulo SP')
on conflict do nothing;
update pacientes set cpf = '11144477735', telefone = '(11) 90000-0210', email = 'raul@paciente.exemplo'
  where id = md5('aroeira/pac/raul')::uuid and cpf is null and not exists (select 1 from pacientes where cpf = '11144477735');
insert into pacientes_ficha (clinica_id, paciente_id, cep, rua, numero, bairro, cidade, uf, ibge, mae, sexo, emergencia_nome, emergencia_parentesco, emergencia_telefone, conheceu)
values (clinica_atual(), md5('aroeira/pac/raul')::uuid, '02000000', 'Rua dos Jacarandás Brancos', '210', 'Vila Exemplo', 'São Paulo', 'SP', '3550308',
        'Inês Pimenta', 'masculino', 'Olga Pimenta', 'Irmã', '(11) 90000-0211', 'Busca na internet')
on conflict do nothing;
commit;

-- Listas da Portaria 344 dos remédios de exemplo, e um de cada talonário para ver a receita se separar.
begin;
insert into medicamentos (id, nome, busca, unidade, tipo, substancias, lista) values
  (md5('med/Clonazepam 2 mg')::uuid, 'Clonazepam 2 mg', sem_acento('Clonazepam 2 mg'), 'comprimido', 'controlado', '{clonazepam}', 'B1'),
  (md5('med/Morfina 10 mg')::uuid, 'Morfina 10 mg', sem_acento('Morfina 10 mg'), 'comprimido', 'controlado', '{morfina}', 'A1')
on conflict do nothing;
update medicamentos set lista = 'C1' where substancias[1] in ('sertralina', 'amitriptilina') and lista is null;

commit;

-- Recepção da Lumiar: cor e preparo de cada tipo, equipamento com agenda própria e os motivos de quem não veio.
begin;
select set_config('app.clinica', md5('lumiar')::uuid::text, true);
update tipos_atendimento t set cor = x.cor, preparo = x.preparo, preco = x.preco, retorno_dias = x.volta, online = x.online
from (values
  ('Consulta', null, 'Traga os exames que já fez e a lista dos remédios que toma.', 35000, 30, true),
  ('Retorno', null, 'Traga os exames pedidos na última consulta.', 0, null, true),
  ('Exame', null, 'Use roupa confortável. Não passe creme no peito no dia.', 12050, null, false),
  ('Procedimento', '#A85800', 'Venha com alguém para acompanhar a volta.', 60000, 15, false)) x(nome, cor, preparo, preco, volta, online)
where t.clinica_id = clinica_atual() and t.id = md5('lumiar/' || x.nome)::uuid and t.cor is null;
insert into equipamentos (clinica_id, id, nome, ordem) values
  (clinica_atual(), md5('lumiar/eq/eletro')::uuid, 'Eletrocardiógrafo', 1),
  (clinica_atual(), md5('lumiar/eq/ultrassom')::uuid, 'Ultrassom', 2)
on conflict do nothing;
insert into motivos (clinica_id, id, uso, nome, ordem)
select clinica_atual(), md5('lumiar/motivo/' || uso || nome)::uuid, uso, nome, ordem
from (values
  ('cancelamento', 'O paciente desistiu', 1), ('cancelamento', 'O paciente quer outro dia', 2),
  ('cancelamento', 'Convênio não autorizou', 3), ('cancelamento', 'Quem atende não pode vir', 4),
  ('falta', 'Não avisou', 1), ('falta', 'Avisou em cima da hora', 2), ('falta', 'Não conseguiu chegar', 3)) x(uso, nome, ordem)
on conflict do nothing;
insert into modulos_clinica (clinica_id, modulo, estado) values
  (clinica_atual(), 'agendamento_online', 'ligado'), (clinica_atual(), 'painel_chamada', 'ligado')
on conflict do nothing;
commit;

-- Serviços de especialidades diferentes na Lumiar, cada um com quem faz, tempo e preço. A avaliação antes de cirurgia tem
-- preço próprio com o Dr. Davi. Tudo inventado.
begin;
select set_config('app.clinica', md5('lumiar')::uuid::text, true);
create temp table novos on commit drop as select * from (values
  ('Consulta de cardiologia', 'Cardiologia', 45, 42000, 30, true, '#B83A6E', 5, 'Traga os exames do coração que já fez.', 21000),
  ('Consulta de gastro', 'Gastroenterologia', 40, 46000, 30, true, '#5B6BD6', 6, 'Traga os exames da barriga que já fez e a lista dos remédios que toma.', 23000),
  ('Consulta de ortopedia', 'Ortopedia e traumatologia', 30, 40000, 30, true, '#8A6D3B', 7, 'Traga as radiografias que já fez.', 20000),
  ('Avaliação antes de cirurgia', 'Clínica médica', 30, 38000, null, false, '#7A5AA6', 8, 'Traga o pedido de quem vai operar.', null),
  ('Teste do hálito', 'Gastroenterologia', 60, 28000, null, false, '#5B6BD6', 9, 'Venha em jejum de seis horas.', null),
  ('Infiltração no joelho', 'Ortopedia e traumatologia', 30, 52000, 30, false, '#8A6D3B', 10, 'Venha com alguém para acompanhar a volta.', null)
) x(nome, area, dura, preco, volta, online, cor, ordem, preparo, cedro);
insert into procedimentos (clinica_id, id, nome, preco)
select clinica_atual(), md5('lumiar/proc/' || nome)::uuid, nome, preco from novos on conflict do nothing;
insert into tipos_atendimento (clinica_id, id, nome, especialidade, duracao_min, preco, retorno_dias, online, cor, ordem, preparo, procedimento_id)
select clinica_atual(), md5('lumiar/' || nome)::uuid, nome, area, dura, preco, volta, online, cor, ordem, preparo, md5('lumiar/proc/' || nome)::uuid
from novos on conflict do nothing;
insert into profissional_tipos (clinica_id, profissional_id, tipo_id, preco)
select clinica_atual(), md5('lumiar/prof/' || p)::uuid, md5('lumiar/' || t)::uuid, preco
from (values ('marina', 'Consulta de cardiologia', null::bigint), ('marina', 'Avaliação antes de cirurgia', null), ('davi', 'Avaliação antes de cirurgia', 34000),
             ('davi', 'Consulta de gastro', null), ('davi', 'Consulta de ortopedia', null), ('davi', 'Teste do hálito', null), ('davi', 'Infiltração no joelho', null)) x(p, t, preco)
on conflict do nothing;
insert into convenio_precos (clinica_id, id, convenio_id, procedimento_id, preco, de, criado_por)
select clinica_atual(), md5('lumiar/combinado/novo/' || nome)::uuid, md5('lumiar/conv/Cedro')::uuid, md5('lumiar/proc/' || nome)::uuid, cedro, date '2026-01-01', md5('lumiar/sofia')::uuid
from novos where cedro is not null on conflict do nothing;
update profissionais_ficha set especialidades = especialidades || '[{"nome": "Gastroenterologia", "rqe": "22223"}]'
where clinica_id = clinica_atual() and profissional_id = md5('lumiar/prof/davi')::uuid and not especialidades @> '[{"nome": "Gastroenterologia"}]';
commit;

-- Papéis que a Dra. Marina começou de manhã e ainda não assinou: receita simples, controlada e atestado.
begin;
select set_config('app.clinica', md5('lumiar')::uuid::text, true);
insert into receitas (clinica_id, id, paciente_id, profissional_id, itens, criada_em)
select clinica_atual(), md5('lumiar/papel/receita/' || pac)::uuid, md5('lumiar/pac/' || pac)::uuid, md5('lumiar/prof/marina')::uuid,
  jsonb_agg(jsonb_build_object('medicamento_id', md5('med/' || med)::uuid, 'nome', med, 'unidade', m.unidade, 'tipo', m.tipo, 'folha', m.tipo,
    'dose', 1, 'vezes', vezes, 'se_precisar', precisa, 'dias', case when dias = 0 then null else dias end, 'continuo', dias = 0,
    'instrucao', instrucao, 'quantidade', qtd) || case when m.lista is null then '{}' else jsonb_build_object('lista', m.lista) end order by n),
  now() - interval '1 minute' * (90 - 20 * min(ordem))
from (values
  (1, 1, 'Rosa Amaral', 'Losartana 50 mg', 1, false, 0, 'De manhã, com água.', 60),
  (1, 2, 'Rosa Amaral', 'Vitamina D 1.000 UI', 1, false, 60, 'Junto do almoço.', 60),
  (2, 1, 'Lívia Monteiro', 'Sertralina 50 mg', 1, false, 30, 'De manhã. Não pare por conta própria.', 30),
  (3, 1, 'Caio Bastos', 'Paracetamol 500 mg', 3, true, 5, 'Se tiver dor. No máximo três por dia.', 15)
) x(ordem, n, pac, med, vezes, precisa, dias, instrucao, qtd) join medicamentos m on m.id = md5('med/' || med)::uuid
group by pac on conflict do nothing;
insert into documentos (clinica_id, id, paciente_id, profissional_id, tipo, assina, titulo, base, campos, texto, criado_por, criado_em)
values (clinica_atual(), md5('lumiar/papel/atestado')::uuid, md5('lumiar/pac/Caio Bastos')::uuid, md5('lumiar/prof/marina')::uuid, 'atestado', 'profissional', 'Atestado',
  'Atesto que [nome do paciente] esteve em consulta nesta clínica e precisa de [dias de afastamento] de afastamento.',
  '{"respostas": {"dias de afastamento": "2 dias"}, "sozinhos": {"nome do paciente": "Caio Bastos"}}',
  'Atesto que Caio Bastos esteve em consulta nesta clínica e precisa de 2 dias de afastamento.', md5('lumiar/marina')::uuid, now() - interval '25 minutes')
on conflict do nothing;
commit;

-- Aroeira inteira: um consultório de dentista em uso, com duas cadeiras, agenda do dia, a boca do Raul, orçamentos e
-- caixa. Tudo inventado, e os dias andam com hoje.
begin;
select set_config('app.clinica', md5('aroeira')::uuid::text, true);
insert into salas (clinica_id, id, nome, ordem) values (clinica_atual(), md5('aroeira/cadeira2')::uuid, 'Cadeira 2', 2) on conflict do nothing;
insert into usuarios (clinica_id, id, nome, email, cargo, senha_hash, pin_hash)
select clinica_atual(), md5('aroeira/' || k)::uuid, x.nome, k || '@aroeira.exemplo', x.cargo, g.senha_hash, g.pin_hash
from (values ('breno', 'Dr. Breno Couto', 'Profissional'), ('iris', 'Íris Sales', 'Recepcao'), ('gil', 'Gil Barreto', 'Financeiro')) x(k, nome, cargo),
     usuarios g where g.clinica_id = clinica_atual() and g.id = md5('aroeira/gerente')::uuid
on conflict do nothing;
insert into profissionais (clinica_id, id, usuario_id, nome, curto, conselho, sala_id, ordem) values
  (clinica_atual(), md5('aroeira/prof/breno')::uuid, md5('aroeira/breno')::uuid, 'Dr. Breno Couto', 'Dr. Breno', 'CRO 54321 SP', md5('aroeira/cadeira2')::uuid, 2)
on conflict do nothing;
insert into profissionais_ficha (clinica_id, profissional_id, conselho, numero, uf, especialidades, telefone) values
  (clinica_atual(), md5('aroeira/prof/breno')::uuid, 'CRO', '54321', 'SP', '[{"nome": "Endodontia", "rqe": null}]', '(11) 90000-0202')
on conflict do nothing;
insert into expedientes (clinica_id, id, profissional_id, dia, de_min, ate_min)
select clinica_atual(), md5('aroeira/exp/breno/' || d)::uuid, md5('aroeira/prof/breno')::uuid, d, 480, 1080 from generate_series(1, 5) d on conflict do nothing;
insert into horarios_clinica (clinica_id, dia, de_min, ate_min)
select clinica_atual(), d, 480, 1080 from generate_series(1, 5) d on conflict do nothing;
insert into feriados (clinica_id, dia, nome)
select clinica_atual(), dia, nome from (values (date '2026-12-25', 'Natal'), (date '2027-01-01', 'Ano-novo')) x(dia, nome) on conflict do nothing;
insert into bloqueios (clinica_id, id, inicio, fim, motivo, sobre_marcados, criado_por)
select clinica_id, md5('feriado/' || clinica_id::text || '/' || dia::text)::uuid, dia::timestamp at time zone 'America/Sao_Paulo',
       (dia + 1)::timestamp at time zone 'America/Sao_Paulo', nome, true, md5('aroeira/gerente')::uuid
from feriados where clinica_id = clinica_atual() on conflict do nothing;

insert into tipos_atendimento (clinica_id, id, nome, duracao_min, ordem)
select clinica_atual(), md5('aroeira/' || nome)::uuid, nome, dura, ordem
from (values ('Limpeza', 40, 2), ('Restauração', 50, 3), ('Canal', 90, 4), ('Implante', 80, 5), ('Retorno', 20, 6)) x(nome, dura, ordem)
on conflict do nothing;
update tipos_atendimento t set cor = x.cor, preparo = x.preparo, preco = x.preco, retorno_dias = x.volta, online = x.online
from (values
  ('Avaliação', null, 'Traga a radiografia mais nova, se tiver.', 18000, null::int, true),
  ('Limpeza', null, 'Escove os dentes antes de vir.', 22000, 180, true),
  ('Restauração', null, 'Coma antes: a boca fica anestesiada por algumas horas.', 33000, 180, false),
  ('Canal', null, 'Coma antes e tome os remédios de costume.', 98000, 15, false),
  ('Implante', '#A85800', 'Venha com alguém para acompanhar a volta.', 240000, 7, false),
  ('Retorno', null, 'Traga o que foi pedido na última visita.', 0, null, true)) x(nome, cor, preparo, preco, volta, online)
where t.clinica_id = clinica_atual() and t.id = md5('aroeira/' || x.nome)::uuid and t.cor is null;
insert into profissional_tipos (clinica_id, profissional_id, tipo_id)
select clinica_atual(), md5('aroeira/prof/' || p)::uuid, md5('aroeira/' || t)::uuid
from unnest(array['taina', 'breno']) p, unnest(array['Avaliação', 'Limpeza', 'Restauração', 'Canal', 'Implante', 'Retorno']) t
where not (p = 'breno' and t = 'Implante') on conflict do nothing;
insert into motivos (clinica_id, id, uso, nome, ordem)
select clinica_atual(), md5('aroeira/motivo/' || uso || nome)::uuid, uso, nome, ordem
from (values ('cancelamento', 'O paciente desistiu', 1), ('cancelamento', 'O paciente quer outro dia', 2), ('cancelamento', 'Quem atende não pode vir', 3),
             ('falta', 'Não avisou', 1), ('falta', 'Avisou em cima da hora', 2)) x(uso, nome, ordem)
on conflict do nothing;

insert into pacientes (clinica_id, id, nome, nascimento, telefone)
select clinica_atual(), md5('aroeira/pac/' || nome)::uuid, nome, nasce, '(11) 90000-02' || (20 + n)
from (values (1, 'Marta Vilela', date '1979-03-14'), (2, 'Cícero Brandão', date '1962-10-02'), (3, 'Yara Fonseca', date '1994-06-21'),
             (4, 'Edson Prates', date '1988-01-09'), (5, 'Luana Teles', date '2001-11-30'), (6, 'Tomás Arruda', date '2015-04-17'),
             (7, 'Zélia Campos', date '1955-07-25'), (8, 'Noel Farias', date '1970-12-05'), (9, 'Olga Pimenta', date '1990-02-11'),
             (10, 'Benício Rocha', date '1983-09-08')) x(n, nome, nasce)
on conflict do nothing;
insert into alergias (clinica_id, id, paciente_id, substancia, reacao, gravidade, registrada_por)
select clinica_atual(), md5('aroeira/alergia/' || pac)::uuid, md5('aroeira/pac/' || pac)::uuid, s, r, g, md5('aroeira/taina')::uuid
from (values ('Zélia Campos', 'Látex', 'Coceira e vermelhidão', 'moderada'), ('Cícero Brandão', 'Dipirona', 'Falta de ar', 'grave')) x(pac, s, r, g)
on conflict do nothing;

insert into compromissos (clinica_id, id, paciente_id, profissional_id, sala_id, tipo_id, inicio, fim, situacao, chegou_em, comecou_em, terminou_em, criado_por)
select clinica_atual(), md5('aroeira/comp/' || hoje || k)::uuid, pac, prof, sala, md5('aroeira/' || t)::uuid, i, f, st,
       case when st in ('chegou', 'atendimento', 'finalizado') then i - interval '10 minutes' end,
       case when st in ('atendimento', 'finalizado') then i end, case when st = 'finalizado' then f end, md5('aroeira/iris')::uuid
from (select x.*, hoje, md5('aroeira/pac/' || n)::uuid pac, md5('aroeira/prof/' || p)::uuid prof,
             md5('aroeira/' || case p when 'taina' then 'cadeira' else 'cadeira2' end)::uuid sala,
             (hoje + d + de) at time zone 'America/Sao_Paulo' i, (hoje + d + ate) at time zone 'America/Sao_Paulo' f
      from (values
  ('a1', 0, 'taina', '08:20'::time, '09:00'::time, 'Marta Vilela', 'Limpeza', 'finalizado'),
  ('a2', 0, 'taina', '09:00'::time, '09:50'::time, 'Edson Prates', 'Restauração', 'finalizado'),
  ('a3', 0, 'taina', '10:00'::time, '10:40'::time, 'raul', 'Avaliação', 'atendimento'),
  ('a4', 0, 'taina', '10:50'::time, '11:30'::time, 'Yara Fonseca', 'Avaliação', 'chegou'),
  ('a5', 0, 'taina', '14:00'::time, '15:20'::time, 'Noel Farias', 'Implante', 'confirmado'),
  ('a6', 0, 'taina', '15:40'::time, '16:00'::time, 'Zélia Campos', 'Retorno', 'marcado'),
  ('b1', 0, 'breno', '08:30'::time, '10:00'::time, 'Cícero Brandão', 'Canal', 'finalizado'),
  ('b2', 0, 'breno', '10:10'::time, '10:50'::time, 'Tomás Arruda', 'Limpeza', 'atendimento'),
  ('b3', 0, 'breno', '11:00'::time, '11:50'::time, 'Luana Teles', 'Restauração', 'confirmado'),
  ('b4', 0, 'breno', '14:30'::time, '15:10'::time, 'Benício Rocha', 'Limpeza', 'confirmado'),
  ('c1', 1, 'taina', '09:00'::time, '09:50'::time, 'Yara Fonseca', 'Restauração', 'confirmado'),
  ('c2', 1, 'taina', '10:30'::time, '11:10'::time, 'Olga Pimenta', 'Avaliação', 'marcado'),
  ('c3', 1, 'breno', '09:30'::time, '11:00'::time, 'Benício Rocha', 'Canal', 'confirmado'),
  ('d1', 2, 'taina', '08:40'::time, '09:30'::time, 'Luana Teles', 'Restauração', 'marcado'),
  ('d2', 2, 'breno', '10:00'::time, '10:20'::time, 'Cícero Brandão', 'Retorno', 'marcado'),
  ('e1', 7, 'taina', '09:00'::time, '09:20'::time, 'Noel Farias', 'Retorno', 'marcado'),
  ('e2', 15, 'taina', '10:00'::time, '10:50'::time, 'raul', 'Restauração', 'marcado')
      ) x(k, d, p, de, ate, n, t, st), (select (now() at time zone 'America/Sao_Paulo')::date hoje) h) y
where not exists (select 1 from bloqueios b where b.inicio < f and b.fim > i)
  and not exists (select 1 from compromissos c where c.clinica_id = clinica_atual() and not c.encaixe and c.situacao not in ('cancelado', 'faltou')
        and (c.profissional_id = prof or c.sala_id = sala) and tstzrange(c.inicio, c.fim) && tstzrange(i, f))
on conflict (clinica_id, id) do nothing;
-- O que a Dra. Tainá já escreveu do Raul, que está na cadeira, e o que ficou dos que saíram.
insert into atendimentos (clinica_id, id, paciente_id, profissional_id, compromisso_id, situacao, texto, comecou_em, encerrado_em, encerrado_por, resumo_hash)
select c.clinica_id, md5('aroeira/atendimento/' || c.id)::uuid, c.paciente_id, c.profissional_id, c.id, case c.situacao when 'finalizado' then 'encerrado' else 'aberto' end, x.texto, c.comecou_em,
       c.terminou_em, case when c.situacao = 'finalizado' then p.usuario_id end, case when c.situacao = 'finalizado' then sha256(convert_to(x.texto, 'UTF8')) end
from (values
  ('a1', e'Limpeza de rotina. Conta que usa fio dental quase todo dia.\n\nPouco tártaro atrás dos dentes de baixo. Gengiva sem sangramento.\n\nVoltar em seis meses.'),
  ('a2', e'Dente 36 sensível com gelado há duas semanas.\n\nRestauração antiga com a borda aberta. Trocada hoje, com anestesia, sem intercorrência.\n\nComer do outro lado até a anestesia passar. Pode ficar sensível por alguns dias.'),
  ('a3', e'Quebrou um pedaço do dente da frente em novembro e sente um vão no fundo, do lado direito.\n\nTrinca no 21. Cárie no 46, nas faces de cima e de trás. Falta o 36.\n\n'),
  ('b1', e'Segunda visita do canal. Sem dor desde a última.\n\nCanais limpos e fechados. Radiografia final feita.\n\nMarcar a coroa em até 30 dias.'),
  ('b2', e'Veio com a mãe. Escova sozinho à noite.\n\n')) x(k, texto)
join compromissos c on c.clinica_id = clinica_atual() and c.id = md5('aroeira/comp/' || (now() at time zone 'America/Sao_Paulo')::date || x.k)::uuid and c.situacao in ('finalizado', 'atendimento')
join profissionais p on p.clinica_id = c.clinica_id and p.id = c.profissional_id
on conflict do nothing;
insert into espera (clinica_id, id, paciente_id, profissional_id, tipo_id, preferencia) values
  (clinica_atual(), md5('aroeira/espera/1')::uuid, md5('aroeira/pac/Olga Pimenta')::uuid, md5('aroeira/prof/taina')::uuid, md5('aroeira/Limpeza')::uuid, 'Depois das 16h')
on conflict do nothing;

insert into procedimentos (clinica_id, id, nome, preco)
select clinica_atual(), md5('aroeira/proc/' || n)::uuid, n, v * 100
from (values ('Avaliação', 180), ('Limpeza', 220), ('Restauração', 330), ('Tratamento de canal', 980), ('Coroa', 1650), ('Canal e coroa', 2630),
             ('Implante', 2400), ('Coroa do implante', 1650), ('Implante e coroa', 4050), ('Preparo da ponte', 1500), ('Ponte', 1950),
             ('Ponte de três dentes', 3450), ('Extração', 420), ('Clareamento', 900)) x(n, v)
on conflict do nothing;
insert into repasse_regras (clinica_id, id, profissional_id, tipo, valor, de, criada_por)
select clinica_atual(), md5('aroeira/regra/' || p)::uuid, md5('aroeira/prof/' || p)::uuid, 'percentual', v, date '2026-01-01', md5('aroeira/gerente')::uuid
from (values ('taina', 5000), ('breno', 4500)) x(p, v) on conflict do nothing;

-- A boca do Raul como a tela mostra: dois dentes pedem cuidado hoje, e o plano já virou orçamento.
insert into orcamentos (clinica_id, id, paciente_id, profissional_id, titulo, origem, situacao, total, parcelas, valido_ate, chamar_em, motivo,
                        enviado_em, visto_em, visto_vezes, respondido_em, criado_por, criado_em, versao)
select clinica_atual(), md5('aroeira/orc/' || k)::uuid, md5('aroeira/pac/' || pac)::uuid, md5('aroeira/prof/' || p)::uuid, titulo, o, s, valor * 100, x,
       case when env is not null then hoje + env + 30 end, hoje + chamar, mot, now() + make_interval(days => env), now() + make_interval(days => visto),
       vezes, now() + make_interval(days => resp), md5('aroeira/iris')::uuid, now() + make_interval(days => coalesce(env, 0), mins => -10), v
from (values (1, 'raul', 'taina', 'Duas restaurações', 'arcada', 660, 3, 'rascunho', null::int, null::int, 0, null::int, null::text, null::int, 1),
             (2, 'Noel Farias', 'taina', 'Implante e coroa, dente 36', 'arcada', 4050, 10, 'fechado', -20, -20, 3, null, null, -18, 3),
             (3, 'Zélia Campos', 'taina', 'Ponte de três dentes', 'balcao', 3450, 6, 'enviado', -6, -5, 4, 0, null, null, 2),
             (4, 'Benício Rocha', 'breno', 'Canal e coroa, dente 46', 'arcada', 2630, 5, 'enviado', -3, -3, 1, 2, null, null, 2),
             (5, 'Luana Teles', 'breno', 'Clareamento', 'balcao', 900, 2, 'recusado', -15, -14, 2, 20, 'Vai esperar', -9, 3))
     q(k, pac, p, titulo, o, valor, x, s, env, visto, vezes, chamar, mot, resp, v),
     (select (now() at time zone 'America/Sao_Paulo')::date as hoje) h
on conflict do nothing;
insert into orcamento_itens (clinica_id, orcamento_id, ordem, procedimento_id, descricao, detalhe, preco)
select clinica_atual(), md5('aroeira/orc/' || k)::uuid, n, md5('aroeira/proc/' || proc)::uuid, d, j::jsonb, v * 100
from (values (1, 1, 'Restauração', 'Restauração, dente 46', '{"dente": 46, "faces": ["O", "D"], "tratamento": "rest", "visita": 1}', 330),
             (1, 2, 'Restauração', 'Restauração, dente 21', '{"dente": 21, "faces": [], "tratamento": "rest", "visita": 1}', 330),
             (2, 1, 'Implante e coroa', 'Implante e coroa, dente 36', '{"dente": 36, "faces": [], "tratamento": "impl", "visita": 1}', 4050),
             (3, 1, 'Ponte de três dentes', 'Ponte de três dentes', null, 3450),
             (4, 1, 'Canal e coroa', 'Canal e coroa, dente 46', '{"dente": 46, "faces": ["O"], "tratamento": "canal", "visita": 1}', 2630),
             (5, 1, 'Clareamento', 'Clareamento', null, 900)) x(k, n, proc, d, j, v)
on conflict do nothing;
insert into orcamento_contatos (clinica_id, id, orcamento_id, quando, usuario_id, resposta, texto, chamar_em)
select clinica_atual(), md5('aroeira/contato/' || k)::uuid, md5('aroeira/orc/' || k)::uuid, now() + make_interval(days => em), md5('aroeira/iris')::uuid,
       r, t, (now() at time zone 'America/Sao_Paulo')::date + chamar
from (values (2, -18, 'fechou', null, null), (3, -3, 'pensando', 'Vai conversar com a filha', 0), (5, -9, 'recusou', 'Vai esperar', 20)) x(k, em, r, t, chamar)
on conflict do nothing;
insert into arcadas (clinica_id, paciente_id, dentes, plano, orcamento_id, mudada_por, mudada_em)
select clinica_atual(), md5('aroeira/pac/' || pac)::uuid, d::jsonb, p::jsonb, md5('aroeira/orc/' || orc)::uuid, md5('aroeira/' || quem)::uuid, now() - make_interval(days => ha)
from (values
  ('raul', '{"21": {"trinca": 1, "nota": "Quebrou em novembro."}, "24": {"canal": 1, "coroa": 1, "nota": "Canal e coroa em 2019."}, "26": {"f": {"O": "rest"}, "nota": "Restaurado em 2021."}, "36": {"falta": 1, "nota": "Extraído em 2023."}, "46": {"f": {"O": "carie", "D": "carie"}, "nota": "Visto hoje no exame."}}',
   '[{"id": 1, "n": 46, "k": "rest"}, {"id": 2, "n": 21, "k": "rest"}]', 1, 'taina', 0),
  ('Noel Farias', '{"36": {"falta": 1}, "16": {"f": {"O": "rest"}}}', '[{"id": 1, "n": 36, "k": "impl"}]', 2, 'taina', 20),
  ('Benício Rocha', '{"46": {"f": {"O": "carie"}, "polpa": 1}}', '[{"id": 1, "n": 46, "k": "canal"}]', 4, 'breno', 3)) x(pac, d, p, orc, quem, ha)
on conflict do nothing;
insert into arcada_versoes (clinica_id, paciente_id, versao, dentes, plano, usuario_id, quando)
select clinica_id, paciente_id, versao, dentes, plano, mudada_por, mudada_em from arcadas where clinica_id = clinica_atual() and versao = 1 on conflict do nothing;

-- Caixa: três atendimentos pagos por dia útil nos últimos 45 dias, os de hoje, as contas do mês e as parcelas do implante.
-- Rodando de novo no mês seguinte, o que já entrou fica.
create temp table exemplo_aroeira on commit drop as
select d::date as dia, n, md5('aroeira/pago/' || d::date || '/' || n)::uuid as pago, md5('aroeira/prod/' || d::date || '/' || n)::uuid as id,
       (array['taina', 'breno'])[1 + n % 2] as prof,
       (array['Marta Vilela', 'Cícero Brandão', 'Yara Fonseca', 'Edson Prates', 'Luana Teles', 'Tomás Arruda', 'Zélia Campos', 'Noel Farias', 'Olga Pimenta', 'Benício Rocha'])[1 + (h * 3 + n * 7) % 10] as pac,
       (array['Limpeza', 'Restauração', 'Avaliação', 'Tratamento de canal', 'Limpeza', 'Extração'])[1 + (h + n) % 6] as proc,
       (array['pix', 'credito', 'debito', 'dinheiro'])[1 + (h + n * 3) % 4] as forma
from (select (now() at time zone 'America/Sao_Paulo')::date as hoje) t, generate_series(hoje - 45, hoje, interval '1 day') d,
     lateral (select d::date - date '2026-01-01' as h) x, generate_series(1, 3) n
where extract(isodow from d) < 6 and not exists (select 1 from feriados f where f.clinica_id = clinica_atual() and f.dia = d::date);
insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, taxa, forma, vence_em, dia, confirmado_em, confirmado_por, paciente_id, criado_por)
select clinica_atual(), pago, 'entrada', 'confirmado', proc || ', ' || pac, 'atendimentos', p.preco, case when forma = 'credito' then p.preco * 3 / 100 else 0 end, forma,
       dia, dia, least(now(), (dia + time '09:30' + make_interval(hours => n)) at time zone 'America/Sao_Paulo'), md5('aroeira/iris')::uuid,
       md5('aroeira/pac/' || pac)::uuid, md5('aroeira/iris')::uuid
from exemplo_aroeira x join procedimentos p on p.id = md5('aroeira/proc/' || x.proc)::uuid on conflict do nothing;
insert into producao (clinica_id, id, profissional_id, paciente_id, procedimento_id, lancamento_id, dia, valor, taxa, situacao, recebido_em)
select clinica_atual(), x.id, md5('aroeira/prof/' || prof)::uuid, l.paciente_id, p.id, l.id, x.dia, l.valor, l.taxa, 'recebido', x.dia
from exemplo_aroeira x join procedimentos p on p.id = md5('aroeira/proc/' || x.proc)::uuid join lancamentos l on l.id = x.pago
where not exists (select 1 from repasse_fechamentos f where f.clinica_id = clinica_atual() and f.mes = date_trunc('month', x.dia)::date) on conflict do nothing;
insert into lancamentos (clinica_id, id, tipo, descricao, categoria, valor, vence_em, dia, paciente_id, orcamento_id, parcela, parcelas, criado_por)
select clinica_atual(), md5('aroeira/parcela/' || n)::uuid, 'entrada', o.titulo, 'orcamentos', o.total / o.parcelas, dia, dia, o.paciente_id, o.id, n, o.parcelas, o.criado_por
from orcamentos o cross join lateral generate_series(1, o.parcelas) n,
     lateral (select ((now() at time zone 'America/Sao_Paulo')::date + 5 + make_interval(months => n - 1))::date as dia) v
where o.id = md5('aroeira/orc/2')::uuid on conflict do nothing;
insert into lancamentos (clinica_id, id, tipo, descricao, categoria, valor, vence_em, dia, criado_por)
select clinica_atual(), md5('aroeira/conta/' || mes || nome)::uuid, 'saida', nome, cat, v * 100, mes + d, mes + d, md5('aroeira/gil')::uuid
from (select date_trunc('month', now() at time zone 'America/Sao_Paulo')::date as mes) m,
     (values ('Aluguel da sala', 'aluguel', 3800, 9), ('Laboratório de prótese', 'materiais', 2150, 19), ('Resina e anestésico', 'materiais', 640, 22),
             ('Energia', 'contas', 520, 24)) x(nome, cat, v, d)
on conflict do nothing;
insert into metas (clinica_id, mes, valor)
select clinica_atual(), date_trunc('month', now() at time zone 'America/Sao_Paulo')::date, 3500000 on conflict do nothing;

insert into estoque_itens (clinica_id, id, nome, unidade, unidades, passo, criado_em)
select clinica_atual(), md5('aroeira/estoque/' || nome)::uuid, nome, um, muitos, passo, now() - interval '60 days'
from (values ('Resina A2', 'seringa', 'seringas', 2), ('Anestésico', 'tubete', 'tubetes', 50), ('Luva P', 'caixa', 'caixas', 5),
             ('Sugador', 'unidade', 'unidades', 40)) x(nome, um, muitos, passo)
on conflict do nothing;
insert into estoque_lotes (clinica_id, id, item_id, lote, vence_em)
select clinica_atual(), md5('aroeira/lote/' || nome)::uuid, md5('aroeira/estoque/' || nome)::uuid, lote, (now() at time zone 'America/Sao_Paulo')::date + vence
from (values ('Resina A2', 'RS-091', 24), ('Anestésico', 'AN-310', 400), ('Luva P', 'LV-118', 600), ('Sugador', 'SG-207', 900)) x(nome, lote, vence)
on conflict do nothing;
insert into estoque_movimentos (clinica_id, id, item_id, lote_id, pedido, tipo, quantidade, usuario_id, quando)
select clinica_atual(), md5('aroeira/entrada/' || nome)::uuid, md5('aroeira/estoque/' || nome)::uuid, md5('aroeira/lote/' || nome)::uuid,
       md5('aroeira/pedido/' || nome)::uuid, 'entrada', q, md5('aroeira/gerente')::uuid, now() - interval '20 days'
from (values ('Resina A2', 7), ('Anestésico', 180), ('Luva P', 9), ('Sugador', 320)) x(nome, q) on conflict do nothing;
insert into mensagens (clinica_id, id, paciente_id, texto, assunto, criada_em)
select clinica_atual(), md5('aroeira/mensagem/' || nome)::uuid, md5('aroeira/pac/' || nome)::uuid, texto, assunto, now() - interval '20 minutes'
from (values ('Zélia Campos', 'Oi, Zélia. Seu retorno na Aroeira é hoje, às 15:40. Você confirma?', 'confirmacao'),
             ('Olga Pimenta', 'Oi, Olga. Sua avaliação na Aroeira é amanhã, às 10:30. Você confirma?', 'confirmacao')) x(nome, texto, assunto)
on conflict do nothing;
insert into modulos_clinica (clinica_id, modulo, estado) values
  (clinica_atual(), 'agendamento_online', 'ligado'), (clinica_atual(), 'painel_chamada', 'ligado')
on conflict do nothing;
commit;

-- Nota de serviço da Lumiar no ambiente de teste do governo. Nada sai daqui: o envio está desligado.
begin;
select set_config('app.clinica', md5('lumiar')::uuid::text, true);
insert into modulos_clinica (clinica_id, modulo, estado) values (clinica_atual(), 'nota_fiscal', 'ligado') on conflict do nothing;
insert into nota_config (clinica_id, simples, simples_apuracao, servico, tributos_federais, descricao)
values (clinica_atual(), 'me_epp', 1, '040303', 600, 'Serviços de saúde') on conflict do nothing;
commit;
