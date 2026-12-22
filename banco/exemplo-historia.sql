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
from historia on conflict do nothing;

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
select clinica_atual(), md5('lumiar/dobro/hist/' || fechado.dia)::uuid, l.cancelado_em, l.cancelado_por, 'cancelou', 'caixa', l.id, jsonb_build_object('motivo', l.cancelado_motivo)
from fechado join lancamentos l on l.clinica_id = clinica_atual() and l.id = md5('lumiar/dobro/' || fechado.dia)::uuid on conflict do nothing;
insert into rdo_fechados (clinica_id, dia, numeros, fechado_em)
select clinica_atual(), dia, jsonb_build_object('recebido', 40000 + (select coalesce(sum(valor), 0) from lancamentos l
         where l.clinica_id = clinica_atual() and l.dia = fechado.dia and l.tipo = 'entrada' and l.situacao = 'confirmado')), em
from fechado on conflict do nothing;
commit;
