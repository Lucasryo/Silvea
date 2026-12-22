-- O passado da Lumiar: dois meses de agenda, gente que faltou, opiniões e um dia que mudou depois de fechado.
-- Rode depois de `exemplo.sql`. Tudo é inventado, e o sorteio sai do próprio texto: rodar de novo dá o mesmo.
begin;
do $$ begin
  if not exists (select 1 from clinicas where id = md5('lumiar')::uuid) then raise exception 'rode exemplo.sql antes'; end if;
end $$;
select set_config('app.clinica', md5('lumiar')::uuid::text, true);

insert into pacientes (clinica_id, id, nome, nascimento, telefone, convenio, criado_em)
select clinica_atual(), md5('lumiar/pac/' || n)::uuid, n, date '1948-02-11' + (i * 601)::int, '(11) 90000-01' || lpad(i::text, 2, '0'),
       case when i % 3 = 0 then null else 'Convênio Exemplo' end, now() - make_interval(days => (i * 7 % 58)::int, hours => (i % 9)::int)
from unnest(array['Alice Bandeira','Breno Siqueira','Clara Figueira','Danilo Porto','Elisa Campelo','Fábio Aragão','Gilda Nogueira',
  'Heitor Valadares','Inês Carrasco','Jonas Peixoto','Karina Brandão','Leandro Cury','Mirela Assunção','Nelson Prates','Olga Sarmento',
  'Paulo Cordeiro','Quitéria Lemos','Renan Galvão','Sílvia Meireles','Tadeu Rangel','Úrsula Viana','Vitor Camargo','Wanda Fontes','Yara Bittencourt',
  'Zilda Marçal','André Quintela','Bianca Toledo','Cícero Amorim','Débora Lustosa','Emílio Fraga']) with ordinality x(n, i)
on conflict do nothing;

create temp table historia on commit drop as
select md5('lumiar/hist/' || dia || p || de)::uuid as id, x.*, md5('lumiar/pac/' || nomes[1 + ((s / 7) % array_length(nomes, 1))::int])::uuid as pac,
       case when s % 100 < 80 then 'finalizado' when s % 100 < 89 then 'faltou' else 'cancelado' end as situacao,
       (array['Consulta', 'Consulta', 'Retorno', 'Exame'])[1 + (s % 4)] as tipo,
       (dia + make_interval(mins => de)) at time zone 'America/Sao_Paulo' as i
from (select h.dia, p, sala, de, ('x' || substr(md5('h' || h.dia || p || de), 1, 7))::bit(28)::int as s, nomes
      from (select d::date as dia from (select (now() at time zone 'America/Sao_Paulo')::date as hoje) a,
              generate_series(hoje - 58, hoje - 1, interval '1 day') d where extract(isodow from d) < 6) h
        cross join (values ('marina', 'c1', 90), ('davi', 'c2', 78), ('paula', 'pr', 62)) q(p, sala, cheia)
        cross join unnest(array[480, 525, 570, 615, 660, 840, 885, 930, 975, 1020]) de
        cross join (select array_agg(nome order by nome) as nomes from pacientes
                    where clinica_id = clinica_atual() and nome not in ('Nair Coelho', 'Joana Tavares')) t
      where ('x' || substr(md5('v' || h.dia || p || de), 1, 7))::bit(28)::int % 100 < cheia) x;
insert into compromissos (clinica_id, id, paciente_id, profissional_id, sala_id, tipo_id, inicio, fim, situacao, chegou_em, comecou_em, terminou_em,
                          motivo, criado_por, criado_em)
select clinica_atual(), id, pac, md5('lumiar/prof/' || p)::uuid, md5('lumiar/' || sala)::uuid,
       md5('lumiar/' || case when p = 'paula' and tipo <> 'Exame' then 'Procedimento' when p = 'davi' and tipo = 'Exame' then 'Procedimento' else tipo end)::uuid,
       i, i + interval '45 minutes', situacao, case when situacao = 'finalizado' then i - make_interval(mins => 3 + s % 20) end,
       case when situacao = 'finalizado' then i + make_interval(mins => s % 14) end,
       case when situacao = 'finalizado' then i + make_interval(mins => 26 + s % 17) end,
       case when situacao = 'cancelado' then (array['Paciente pediu', 'Paciente pediu', 'Remarcou por telefone', 'Imprevisto de quem atende'])[1 + (s / 3) % 4] end,
       md5('lumiar/bia')::uuid, i - make_interval(days => 2 + s % 12)
from historia
where not exists (select 1 from compromissos c where c.clinica_id = clinica_atual() and not c.encaixe and c.situacao not in ('cancelado','faltou')
        and (c.profissional_id = md5('lumiar/prof/' || p)::uuid or c.sala_id = md5('lumiar/' || sala)::uuid) and tstzrange(c.inicio, c.fim) && tstzrange(i, i + interval '45 minutes'))
on conflict (clinica_id, id) do nothing;

-- As próximas três semanas, mais vazias quanto mais longe: é daqui que sai quem pode adiantar quando uma vaga abre.
insert into compromissos (clinica_id, id, paciente_id, profissional_id, sala_id, tipo_id, inicio, fim, situacao, criado_por, criado_em)
select clinica_atual(), id, pac, md5('lumiar/prof/' || p)::uuid, md5('lumiar/' || sala)::uuid, md5('lumiar/' || tipo)::uuid, i, i + interval '45 minutes',
       case when s % 5 < 2 and dia < hoje + 8 then 'confirmado' else 'marcado' end, md5('lumiar/bia')::uuid, now() - make_interval(days => 1 + s % 9)
from (select md5('lumiar/vem/' || d.dia || p || de)::uuid as id, d.dia, d.hoje, p, sala, x.s, (array['Consulta', 'Retorno'])[1 + x.s % 2] as tipo,
             (d.dia + make_interval(mins => de)) at time zone 'America/Sao_Paulo' as i,
             (select id from pacientes where clinica_id = clinica_atual() and md5('lumiar/pac/' || nome)::uuid = id and nome in (select unnest(array['Alice Bandeira','Breno Siqueira',
                'Clara Figueira','Danilo Porto','Elisa Campelo','Fábio Aragão','Gilda Nogueira','Heitor Valadares','Inês Carrasco','Jonas Peixoto','Karina Brandão','Leandro Cury',
                'Mirela Assunção','Nelson Prates','Olga Sarmento','Paulo Cordeiro'])) order by md5(nome || d.dia || p || de) limit 1) as pac
      from (select g::date as dia, a.hoje from (select (now() at time zone 'America/Sao_Paulo')::date as hoje) a,
              generate_series(hoje + 2, hoje + 21, interval '1 day') g where extract(isodow from g) < 6) d
        cross join (values ('marina', 'c1', 62), ('davi', 'c2', 50)) q(p, sala, cheia)
        cross join unnest(array[480, 540, 600, 660, 840, 900, 960, 1020]) de
        cross join lateral (select ('x' || substr(md5('s' || d.dia || p || de), 1, 7))::bit(28)::int as s) x
      where x.s % 100 < cheia - (d.dia - d.hoje) * 2 and to_char(d.dia, 'MMDD') not in ('1225', '0101')) f
where not exists (select 1 from bloqueios b where b.clinica_id = clinica_atual() and (b.profissional_id = md5('lumiar/prof/' || p)::uuid or b.sala_id = md5('lumiar/' || sala)::uuid
          or (b.profissional_id is null and b.sala_id is null)) and tstzrange(b.inicio, b.fim) && tstzrange(i, i + interval '45 minutes'))
  and not exists (select 1 from compromissos c where c.clinica_id = clinica_atual() and not c.encaixe and c.situacao not in ('cancelado','faltou')
        and (c.profissional_id = md5('lumiar/prof/' || p)::uuid or c.sala_id = md5('lumiar/' || sala)::uuid) and tstzrange(c.inicio, c.fim) && tstzrange(i, i + interval '45 minutes'))
on conflict (clinica_id, id) do nothing;

-- Parte das consultas foi paga no balcão, com o pagamento ligado ao horário: é o que a tela Retorno soma.
insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, forma, vence_em, dia, confirmado_em, confirmado_por, paciente_id, compromisso_id, criado_por, criado_em)
select clinica_atual(), md5('lumiar/pago/' || id)::uuid, 'entrada', 'confirmado', case tipo when 'Retorno' then 'Retorno' when 'Exame' then 'Exame' else 'Consulta' end, 'atendimentos',
       case tipo when 'Retorno' then 20000 when 'Exame' then 20000 else 40000 end, (array['pix', 'credito', 'debito', 'pix'])[1 + (s / 5) % 4], dia, dia,
       i + interval '50 minutes', md5('lumiar/bia')::uuid, pac, id, md5('lumiar/bia')::uuid, i + interval '50 minutes'
from historia where situacao = 'finalizado' and s % 5 = 1 and i + interval '50 minutes' < now() on conflict do nothing;

-- As receitas dessas consultas. Cada um repete o que costuma receitar, e a tela de receita aprende com isso.
insert into receitas (clinica_id, id, paciente_id, profissional_id, situacao, itens, criada_em, assinada_em, assinada_por, resumo_hash)
select clinica_atual(), md5('lumiar/receita/' || h.id)::uuid, h.pac, md5('lumiar/prof/' || h.p)::uuid, 'assinada',
       jsonb_build_array(jsonb_build_object('medicamento_id', m.id, 'nome', m.nome, 'unidade', m.unidade, 'tipo', m.tipo, 'folha', m.tipo, 'dose', 1,
         'vezes', x.vezes, 'se_precisar', x.precisa, 'dias', x.dias, 'continuo', x.dias is null, 'instrucao', x.como, 'quantidade', x.qtd)),
       h.i + interval '20 minutes', h.i + interval '24 minutes', md5('lumiar/' || h.p)::uuid, sha256(convert_to('lumiar/receita/' || h.id, 'UTF8'))
from historia h
join (values ('marina', 0, 'Losartana 50 mg', 1, false, null, '1 comprimido de manhã, uso contínuo', 30),
             ('marina', 1, 'Dipirona 500 mg', 4, true, 3, '1 comprimido de 6 em 6 horas se tiver dor, por 3 dias', 12),
             ('marina', 2, 'Vitamina D 1.000 UI', 1, false, 60, '1 cápsula no almoço por 60 dias', 60),
             ('marina', 3, 'Omeprazol 20 mg', 1, false, 28, '1 cápsula em jejum por 28 dias', 28),
             ('davi', 0, 'Ibuprofeno 400 mg', 3, false, 5, '1 comprimido de 8 em 8 horas por 5 dias', 15),
             ('davi', 1, 'Paracetamol 500 mg', 4, true, 5, '1 comprimido de 6 em 6 horas se tiver dor, por 5 dias', 20)) x(p, n, med, vezes, precisa, dias, como, qtd)
  on x.p = h.p and x.n = h.s / 11 % case h.p when 'marina' then 4 else 2 end
join medicamentos m on m.id = md5('med/' || x.med)::uuid
where h.situacao = 'finalizado' and h.tipo <> 'Exame' and h.s % 3 < 2 on conflict do nothing;

insert into opinioes (clinica_id, id, compromisso_id, paciente_id, profissional_id, nota, texto, quando)
select clinica_atual(), md5('lumiar/opiniao/' || c.id)::uuid, c.id, c.paciente_id, c.profissional_id, h.nota,
       case when s % 5 < 2 then case
         when h.nota >= 9 then (array['Fui ouvida com calma, coisa rara hoje.', 'Entrei na hora marcada.', 'Explicou tudo com o desenho do corpo na tela. Entendi.',
                                    'A recepção é um carinho.', 'Saí com a receita no celular.'])[1 + (s / 13) % 5]
         when h.nota >= 7 then (array['Bom atendimento, só esperei um pouco.', 'Gostei. O estacionamento é difícil.', 'Tudo certo.'])[1 + (s / 13) % 3]
         else (array['Esperei quase uma hora e ninguém avisou.', 'Tentei ligar três vezes para remarcar.', 'Achei a consulta corrida.'])[1 + (s / 13) % 3] end end,
       c.terminou_em + make_interval(hours => 1 + s % 20)
from (select h.*, case when s % 41 < 26 then 9 + s % 2 when s % 41 < 36 then 7 + s % 2 else 2 + s % 5 end as nota from historia h) h
join compromissos c on c.id = h.id
where c.situacao = 'finalizado' and (s / 11) % 100 < 34 and c.terminou_em + make_interval(hours => 1 + s % 20) < now()
on conflict do nothing;
update opinioes set tratada_em = quando + interval '5 hours', tratada_por = md5('lumiar/sofia')::uuid, versao = 2,
       tratamento = 'Liguei, pedi desculpa e remarquei no primeiro horário.'
where clinica_id = clinica_atual() and nota <= 6 and tratada_em is null and quando < now() - interval '9 days';

-- Um orçamento esquecido, para a direção ter o que cobrar.
insert into orcamentos (clinica_id, id, paciente_id, titulo, situacao, total, parcelas, valido_ate, chamar_em, enviado_em, visto_em, visto_vezes, criado_por, criado_em)
select clinica_atual(), md5('lumiar/orc/esquecido')::uuid, md5('lumiar/pac/Alice Bandeira')::uuid, 'Fisioterapia, 20 sessões', 'enviado', 240000, 4,
       (now() at time zone 'America/Sao_Paulo')::date + 9, (now() at time zone 'America/Sao_Paulo')::date - 6, now() - interval '21 days',
       now() - interval '20 days', 4, md5('lumiar/bia')::uuid, now() - interval '21 days'
on conflict do nothing;
insert into orcamento_itens (clinica_id, orcamento_id, ordem, procedimento_id, descricao, quantidade, preco) values
  (clinica_atual(), md5('lumiar/orc/esquecido')::uuid, 1, md5('lumiar/proc/Fisioterapia, 1 sessão')::uuid, 'Fisioterapia, 1 sessão', 20, 12000)
on conflict do nothing;

-- O plano que a clínica vende, com quem já está dentro: mensalidades pagas, duas atrasadas e uma pessoa que saiu.
insert into clube_planos (clinica_id, id, nome, texto, preco, carencia_dias, dependentes, desconto)
values (clinica_atual(), md5('lumiar/clube/cuidado')::uuid, 'Cuidado contínuo', 'Uma consulta a cada mês e o eletro do ano.', 18900, 0, 2, 10),
       (clinica_atual(), md5('lumiar/clube/movimento')::uuid, 'Movimento', 'Fisioterapia toda semana.', 39900, 15, 0, 10) on conflict do nothing;
insert into clube_inclui (clinica_id, plano_id, procedimento_id, vezes, cada)
select clinica_atual(), md5('lumiar/clube/' || p)::uuid, md5('lumiar/proc/' || n)::uuid, v, c
from (values ('cuidado', 'Consulta', 1, 'mes'), ('cuidado', 'Eletrocardiograma', 1, 'ano'), ('movimento', 'Fisioterapia, 1 sessão', 4, 'mes')) x(p, n, v, c)
on conflict do nothing;
create temp table no_plano on commit drop as
select p.id, p.nome, n, case when n % 3 = 0 then 'movimento' else 'cuidado' end as plano, (array[5, 10, 15, 20])[1 + (n % 4)::int] as vence,
       ((now() at time zone 'America/Sao_Paulo')::date - (12 + (n * 23) % 260)::int) as inicio
from (select id, nome, row_number() over (order by md5(nome)) as n from pacientes
      where clinica_id = clinica_atual()) p where n <= 23;
insert into clube_adesoes (clinica_id, id, plano_id, paciente_id, contrato, inicio, dia_vence, criada_por, criada_em, situacao, cancelada_em, motivo)
select clinica_atual(), md5('lumiar/adesao/' || a.id)::uuid, k.id, a.id,
       jsonb_build_object('nome', k.nome, 'preco', k.preco, 'carencia_dias', k.carencia_dias, 'dependentes', k.dependentes, 'desconto', k.desconto,
         'inclui', (select jsonb_agg(jsonb_build_object('procedimento_id', r.id, 'nome', r.nome, 'vezes', c.vezes, 'cada', c.cada) order by r.nome)
                    from clube_inclui c join procedimentos r on r.clinica_id = c.clinica_id and r.id = c.procedimento_id where c.plano_id = k.id and c.clinica_id = k.clinica_id)),
       a.inicio, a.vence, md5('lumiar/bia')::uuid, (a.inicio + time '10:00') at time zone 'America/Sao_Paulo',
       case n when 23 then 'cancelada' else 'ativa' end, case n when 23 then now() - interval '6 days' end, case n when 23 then 'Vai mudar de cidade' end
from no_plano a join clube_planos k on k.clinica_id = clinica_atual() and k.id = md5('lumiar/clube/' || a.plano)::uuid on conflict do nothing;
insert into clube_pessoas (clinica_id, adesao_id, paciente_id, titular, desde, saiu_em)
select clinica_atual(), md5('lumiar/adesao/' || id)::uuid, id, true, inicio, case n when 23 then (now() at time zone 'America/Sao_Paulo')::date - 6 end from no_plano on conflict do nothing;
create temp table do_plano on commit drop as
select md5('lumiar/mensal/' || a.id || '/' || m)::uuid as id, md5('lumiar/adesao/' || a.id)::uuid as adesao, a.id as paciente, a.n, m, k.nome, k.preco,
       case m when 1 then a.inicio else (date_trunc('month', a.inicio) + make_interval(months => m - 1, days => a.vence - 1))::date end as vence
from no_plano a join clube_planos k on k.clinica_id = clinica_atual() and k.id = md5('lumiar/clube/' || a.plano)::uuid cross join generate_series(1, 12) m;
insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, forma, vence_em, dia, confirmado_em, confirmado_por, paciente_id,
                         criado_por, criado_em, cancelado_em, cancelado_por, cancelado_motivo)
select clinica_atual(), d.id, 'entrada', d.s, 'Plano ' || nome || ', mês ' || m, 'plano', preco, case d.s when 'confirmado' then 'pix' end, vence, vence,
       case d.s when 'confirmado' then least(now(), (vence + time '09:20') at time zone 'America/Sao_Paulo') end, case d.s when 'confirmado' then md5('lumiar/nico')::uuid end,
       paciente, md5('lumiar/bia')::uuid, now() - interval '200 days',
       case d.s when 'cancelado' then now() - interval '6 days' end, case d.s when 'cancelado' then md5('lumiar/bia')::uuid end, case d.s when 'cancelado' then 'Saiu do plano' end
from (select *, case when vence > (now() at time zone 'America/Sao_Paulo')::date - 1 then case n when 23 then 'cancelado' else 'previsto' end
                     when n in (4, 11) and vence > (now() at time zone 'America/Sao_Paulo')::date - 31 then 'previsto' else 'confirmado' end as s from do_plano) d
on conflict do nothing;
insert into clube_mensalidades (clinica_id, adesao_id, numero, lancamento_id) select clinica_atual(), adesao, m, id from do_plano on conflict do nothing;
insert into clube_usos (clinica_id, id, adesao_id, paciente_id, procedimento_id, dia, valor, por, criado_em)
select clinica_atual(), md5('lumiar/uso/' || a.id || r.id)::uuid, md5('lumiar/adesao/' || a.id)::uuid, a.id, r.id, d.dia, r.preco, md5('lumiar/bia')::uuid, (d.dia + time '11:00') at time zone 'America/Sao_Paulo'
from no_plano a join clube_inclui c on c.clinica_id = clinica_atual() and c.plano_id = md5('lumiar/clube/' || a.plano)::uuid
join procedimentos r on r.clinica_id = c.clinica_id and r.id = c.procedimento_id
cross join lateral (select greatest(a.inicio, (now() at time zone 'America/Sao_Paulo')::date - (a.n % 9)::int) as dia) d
where a.n % 2 = 0 and a.n < 23 on conflict do nothing;

-- A lista vem na ordem do identificador, que carrega a hora: por isso ele é montado aqui, e não sorteado.
create function pg_temp.na_hora(quando timestamptz, de text) returns uuid language sql immutable as $$
  select (lpad(to_hex((extract(epoch from quando) * 1000)::bigint), 12, '0') || '7' || substr(md5(de), 1, 3) || '8' || substr(md5(de), 4, 15))::uuid $$;
-- O último dia útil fechou com um pagamento em dobro, estornado na manhã seguinte: o relatório do dia mostra as duas coisas.
create temp table fechado on commit drop as
select max(dia) as dia, (max(dia) + 1 + time '00:05') at time zone 'America/Sao_Paulo' as em from historia;
insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, forma, vence_em, dia, confirmado_em, confirmado_por, paciente_id, criado_por,
                         cancelado_em, cancelado_por, cancelado_motivo)
select clinica_atual(), md5('lumiar/dobro/' || dia)::uuid, 'entrada', 'cancelado', 'Consulta, Rosa Amaral', 'atendimentos', 40000, 'pix', dia, dia,
       (dia + time '17:10') at time zone 'America/Sao_Paulo', md5('lumiar/bia')::uuid, md5('lumiar/pac/Rosa Amaral')::uuid, md5('lumiar/bia')::uuid,
       greatest(em + interval '1 minute', least(now(), em + interval '8 hours')), md5('lumiar/nico')::uuid, 'Lançado duas vezes'
from fechado where not exists (select 1 from rdo_fechados r where r.clinica_id = clinica_atual() and r.dia = fechado.dia) on conflict do nothing;
insert into auditoria (clinica_id, id, quando, usuario_id, acao, alvo, alvo_id, detalhe)
select clinica_atual(), pg_temp.na_hora(l.cancelado_em, 'lumiar/dobro/hist/' || fechado.dia), l.cancelado_em, l.cancelado_por, 'cancelou', 'caixa', l.id, jsonb_build_object('motivo', l.cancelado_motivo)
from fechado join lancamentos l on l.clinica_id = clinica_atual() and l.id = md5('lumiar/dobro/' || fechado.dia)::uuid on conflict do nothing;
insert into rdo_fechados (clinica_id, dia, numeros, fechado_em)
select clinica_atual(), dia, jsonb_build_object('recebido', 40000 + (select coalesce(sum(valor), 0) from lancamentos l
         where l.clinica_id = clinica_atual() and l.dia = fechado.dia and l.tipo = 'entrada' and l.situacao = 'confirmado')), em
from fechado on conflict do nothing;

-- Comercial: quem perguntou, de onde veio, uma campanha pronta para revisar e o plano da clínica.
insert into modulos_clinica (clinica_id, modulo, estado)
select clinica_atual(), m, 'ligado' from unnest(array['novos_contatos', 'campanhas', 'planos']) m
on conflict (clinica_id, modulo) do update set estado = 'ligado';
insert into origens (clinica_id, id, nome)
select clinica_atual(), md5('lumiar/origem/' || n)::uuid, n from unnest(array['Indicação', 'Instagram', 'Google', 'Passou na frente', 'Convênio']) n
on conflict do nothing;
insert into origem_gastos (clinica_id, origem_id, mes, valor)
select clinica_atual(), md5('lumiar/origem/' || n)::uuid, (date_trunc('month', now() at time zone 'America/Sao_Paulo') - make_interval(months => m))::date, v
from (values ('Instagram', 90000), ('Google', 140000)) g(n, v) cross join generate_series(0, 2) m on conflict do nothing;

-- Quem já é paciente entra pela agenda: o cartão anda até onde ela estiver.
insert into contatos (clinica_id, id, nome, telefone, origem_id, interesse, valor, etapa, responsavel, paciente_id, criado_por, criado_em, mudou_em)
select clinica_atual(), md5('lumiar/contato/' || p.nome)::uuid, p.nome, regexp_replace(p.telefone, '\D', '', 'g'),
       md5('lumiar/origem/' || (array['Indicação', 'Instagram', 'Google', 'Google', 'Convênio'])[1 + (n % 5)::int])::uuid,
       (array['Consulta', 'Ultrassom', 'Avaliação anual', 'Fisioterapia'])[1 + (n % 4)::int], (array[40000, 40000, 90000, 240000])[1 + (n % 4)::int],
       'conversa', md5('lumiar/bia')::uuid, p.id, md5('lumiar/bia')::uuid, p.criado_em, p.criado_em
from (select p.*, row_number() over (order by p.nome) as n from pacientes p where p.clinica_id = clinica_atual() and p.criado_em > now() - interval '40 days') p
where n <= 14 on conflict do nothing;
insert into contatos (clinica_id, id, nome, telefone, origem_id, interesse, valor, etapa, motivo, chamar_em, responsavel, criado_por, criado_em, mudou_em)
select clinica_atual(), md5('lumiar/contato/' || n)::uuid, n, '1190000' || lpad((200 + h)::text, 4, '0'), md5('lumiar/origem/' || o)::uuid, q, v, e, m,
       (now() at time zone 'America/Sao_Paulo')::date + c, md5('lumiar/bia')::uuid, md5('lumiar/bia')::uuid, now() - h * interval '1 hour', now() - h * interval '30 minutes'
from (values ('Lívia Sampaio', 'Instagram', 'Consulta, dor no ombro', 40000, 'novo', null, 0, 1), ('Otávio Brito', 'Google', 'Ultrassom', 40000, 'novo', null, null, 3),
             ('Marta Queiroz', 'Indicação', 'Avaliação anual', 90000, 'novo', null, null, 20), ('Ivo Carneiro', 'Google', 'Fisioterapia, 20 sessões', 240000, 'conversa', null, 0, 48),
             ('Nádia Freire', 'Instagram', 'Consulta', 40000, 'conversa', null, 1, 70), ('Rui Machado', 'Passou na frente', 'Palmilha sob medida', 60000, 'conversa', null, -2, 120),
             ('Selma Arruda', 'Google', 'Consulta', 40000, 'perdido', 'Achou caro', null, 200), ('Hugo Pestana', 'Instagram', 'Ultrassom', 40000, 'perdido', 'Marcou em outro lugar', null, 260))
     x(n, o, q, v, e, m, c, h) on conflict do nothing;
insert into contato_passos (clinica_id, id, contato_id, tipo, texto, por, quando)
select clinica_atual(), md5('lumiar/contato/passo/' || n)::uuid, md5('lumiar/contato/' || n)::uuid, t, x, md5('lumiar/bia')::uuid, now() - h * interval '1 hour'
from (values ('Ivo Carneiro', 'ligacao', 'Quer começar em janeiro, pediu para ver o parcelamento.', 26), ('Nádia Freire', 'mensagem', 'Mandei os horários de quinta.', 30),
             ('Rui Machado', 'ligacao', 'Não atendeu. Tentar depois do almoço.', 60)) p(n, t, x, h) on conflict do nothing;

-- Metade das pessoas aceitou receber campanha.
insert into consentimentos (clinica_id, id, paciente_id, finalidade, aceita, origem, quando)
select clinica_atual(), md5('lumiar/sim/' || nome)::uuid, id, 'campanhas', true, 'no balcão', now() - interval '20 days'
from (select id, nome, row_number() over (order by nome) as n from pacientes where clinica_id = clinica_atual() and telefone is not null) p
where n % 2 = 0 on conflict do nothing;
insert into campanhas (clinica_id, id, nome, publico, dias, texto, criada_por)
values (clinica_atual(), md5('lumiar/campanha/parabens')::uuid, 'Parabéns do mês', 'aniversario', 30,
        'Oi, {nome}! A equipe da {clinica} deseja um feliz aniversário.', md5('lumiar/bia')::uuid) on conflict do nothing;

-- Quem voltou porque alguém foi atrás: vaga aberta que a espera ocupou, e mensagem de retorno que virou consulta.
create temp table voltou on commit drop as
select c.*, row_number() over (order by md5(c.id::text)) as n from compromissos c
where c.clinica_id = clinica_atual() and c.situacao = 'finalizado' and c.inicio < now() - interval '1 day';
insert into espera (clinica_id, id, paciente_id, profissional_id, tipo_id, situacao, compromisso_id, criado_em)
select clinica_id, md5('lumiar/veio-da-espera/' || id)::uuid, paciente_id, profissional_id, tipo_id, 'marcado', id, criado_em - interval '3 days'
from voltou where n % 9 = 0 on conflict do nothing;
insert into mensagens (clinica_id, id, paciente_id, texto, assunto, situacao, aprovada_por, enviada_em, sair_em, criada_em)
select clinica_id, md5('lumiar/veio-da-mensagem/' || id)::uuid, paciente_id, 'Oi! Está na hora do seu retorno. Quer que a gente veja um horário?', 'retorno', 'enviada',
       md5('lumiar/bia')::uuid, criado_em - interval '2 days', criado_em - interval '2 days', criado_em - interval '3 days'
from voltou where n % 9 = 4 on conflict do nothing;

-- O dia de hoje no balcão: quem já saiu do consultório pagou antes de ir embora.
insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, forma, vence_em, dia, confirmado_em, confirmado_por, paciente_id, compromisso_id, criado_por, criado_em)
select c.clinica_id, md5('lumiar/hoje/' || c.id)::uuid, 'entrada', 'confirmado', x.d, 'atendimentos', x.v, x.f, h.hoje, h.hoje,
       least(now(), c.fim + interval '4 minutes'), md5('lumiar/bia')::uuid, c.paciente_id, c.id, md5('lumiar/bia')::uuid, least(now(), c.fim + interval '4 minutes')
from (select (now() at time zone 'America/Sao_Paulo')::date as hoje) h,
     (values ('Rosa Amaral', 'Consulta', 40000, 'pix'), ('Joana Tavares', 'Consulta', 40000, 'credito'), ('Lívia Monteiro', 'Consulta', 40000, 'pix'),
             ('Helena Prado', 'Exame', 28000, 'debito')) x(pac, d, v, f)
     join compromissos c on c.clinica_id = clinica_atual() and c.paciente_id = md5('lumiar/pac/' || x.pac)::uuid
where c.situacao = 'finalizado' and (c.inicio at time zone 'America/Sao_Paulo')::date = h.hoje on conflict do nothing;

-- Recibos do que foi pago no balcão, na ordem do dinheiro. Um saiu no nome errado: foi cancelado e refeito.
create temp table recibo_de on commit drop as
select l.*, p.nome as pagador, row_number() over (order by l.confirmado_em, l.id) as n, count(*) over () as todos,
       (select jsonb_build_array(q.nome, q.conselho) from compromissos c join profissionais q on q.clinica_id = c.clinica_id and q.id = c.profissional_id
        where c.clinica_id = l.clinica_id and c.id = l.compromisso_id) as quem
from lancamentos l join pacientes p on p.clinica_id = l.clinica_id and p.id = l.paciente_id
where l.clinica_id = clinica_atual() and l.tipo = 'entrada' and l.situacao = 'confirmado' and l.compromisso_id is not null and l.estorno_de is null and l.parte_de is null
  and l.forma in ('pix', 'credito', 'debito', 'dinheiro') and (l.confirmado_em > now() - interval '12 hours' or get_byte(sha256(l.id::text::bytea), 0) < 150)
  and not exists (select 1 from recibos r where r.clinica_id = clinica_atual());
insert into recibos (clinica_id, id, tipo, paciente_id, pagador, valor, pago_em, dados, refaz, emitido_por, emitido_em, cancelado_em, cancelado_por, cancelado_motivo)
select clinica_id, pg_temp.na_hora(confirmado_em + v.min * interval '1 minute' + n * interval '1 millisecond', v.k || id), 'recibo', paciente_id, case v.k when 'torto/' then split_part(pagador, ' ', 1) || ' Teixeira' else pagador end, valor, dia,
       jsonb_build_object('paciente', case v.k when 'torto/' then pagador end, 'itens', jsonb_build_array(jsonb_build_array(descricao, valor)),
         'formas', jsonb_build_array(jsonb_build_array(case forma when 'pix' then 'Pix' when 'credito' then 'Cartão de crédito' when 'debito' then 'Cartão de débito' else 'Dinheiro' end, valor)),
         'profissional', quem, 'por', 'Bia Moura', 'de_que', null, 'motivo', null),
       case when v.k = '' and n = todos - 6 then pg_temp.na_hora(confirmado_em + interval '1 minute' + n * interval '1 millisecond', 'torto/' || id) end, md5('lumiar/bia')::uuid,
       least(now(), confirmado_em + v.min * interval '1 minute'), case v.k when 'torto/' then confirmado_em + interval '6 minutes' end,
       case v.k when 'torto/' then md5('lumiar/bia')::uuid end, case v.k when 'torto/' then 'Saiu com o sobrenome errado' end
from recibo_de cross join (values ('torto/', 1), ('', 7)) v(k, min)
where v.k = '' or n = todos - 6 order by n, v.min;
insert into recibo_lancamentos (clinica_id, recibo_id, lancamento_id, valor, vale)
select d.clinica_id, r.id, d.id, d.valor, r.cancelado_em is null
from recibo_de d join recibos r on r.clinica_id = d.clinica_id and r.id in (pg_temp.na_hora(d.confirmado_em + interval '7 minutes' + d.n * interval '1 millisecond', d.id::text), pg_temp.na_hora(d.confirmado_em + interval '1 minute' + d.n * interval '1 millisecond', 'torto/' || d.id));

-- O Histórico de ontem e de hoje: quem marcou, quem recebeu na porta, quem atendeu, quem pegou o dinheiro e deu o recibo.
insert into auditoria (clinica_id, id, quando, usuario_id, acao, alvo, alvo_id)
select clinica_atual(), pg_temp.na_hora(quando, acao || alvo_id), quando, quem, acao, alvo, alvo_id
from (select x.quando, x.quem, x.acao, 'compromisso' as alvo, c.id as alvo_id
      from compromissos c join profissionais p on p.clinica_id = c.clinica_id and p.id = c.profissional_id,
           lateral (values (c.chegou_em, md5('lumiar/bia')::uuid, 'chegou'), (c.comecou_em, p.usuario_id, 'comecou'), (c.terminou_em, p.usuario_id, 'finalizou'),
                           (case when c.situacao = 'faltou' then c.inicio + interval '40 minutes' end, md5('lumiar/bia')::uuid, 'faltou')) x(quando, quem, acao)
      where c.clinica_id = clinica_atual() and c.inicio > now() - interval '4 days'
      union all
      select l.confirmado_em, l.confirmado_por, 'confirmou', 'caixa', l.id from lancamentos l
      where l.clinica_id = clinica_atual() and l.situacao = 'confirmado' and l.compromisso_id is not null and l.confirmado_em > now() - interval '4 days'
      union all
      select r.emitido_em, r.emitido_por, 'emitiu', 'recibo', r.id from recibos r where r.clinica_id = clinica_atual() and r.emitido_em > now() - interval '4 days'
      union all
      select r.assinada_em, r.assinada_por, 'assinou', 'receita', r.id from receitas r where r.clinica_id = clinica_atual() and r.assinada_em > now() - interval '4 days') t
where quando < now() and quem is not null on conflict do nothing;
commit;
