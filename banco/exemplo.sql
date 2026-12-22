-- Clínicas fictícias para desenvolver. Todos entram com a senha `silvea-exemplo` e o PIN `2468`.
-- Nunca rode em servidor de verdade: a primeira linha para tudo se houver clínica que não é de exemplo.
do $$ begin
  if exists (select 1 from clinicas where slug not in ('lumiar','aroeira') and slug not like 'carga-%') then
    raise exception 'este banco tem clínica de verdade: exemplo não entra aqui';
  end if;
end $$;
begin;

insert into medicamentos (id, nome, busca, unidade, tipo, substancias) values
  (md5('med/Paracetamol 500 mg')::uuid, 'Paracetamol 500 mg', sem_acento('Paracetamol 500 mg'), 'comprimido', 'simples', '{paracetamol}'),
  (md5('med/Losartana 50 mg')::uuid, 'Losartana 50 mg', sem_acento('Losartana 50 mg'), 'comprimido', 'simples', '{losartana}'),
  (md5('med/Vitamina D 1.000 UI')::uuid, 'Vitamina D 1.000 UI', sem_acento('Vitamina D 1.000 UI'), 'cápsula', 'simples', '{colecalciferol}'),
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

insert into clinicas (id, slug, nome, cor, suave) values
  (md5('lumiar')::uuid, 'lumiar', 'Lumiar', '#0F6478', '#E7F1F3'),
  (md5('aroeira')::uuid, 'aroeira', 'Aroeira Odontologia', '#566218', '#F0F2E4')
on conflict do nothing;

-- Lumiar
select set_config('app.clinica', md5('lumiar')::uuid::text, true);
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
insert into pacientes (clinica_id, id, nome, nascimento, telefone, convenio, convenio_validade)
select clinica_atual(), md5('lumiar/pac/' || n)::uuid, n, date '1950-03-01' + (i * 977)::int, '(11) 90000-00' || lpad(i::text, 2, '0'),
       case when n in ('Bruno Lacerda','Ângela Moura','Marta Queiroz') then null else 'Convênio Exemplo' end,
       case when n in ('Bruno Lacerda','Ângela Moura','Marta Queiroz') then null when n = 'Joana Tavares' then current_date - 21 else current_date + 200 end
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
on conflict do nothing;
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
