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
      where ('x' || substr(md5('v' || h.dia || p || de), 1, 7))::bit(28)::int % 100 < cheia
        -- Feriado que passou continua fechado.
        and not exists (select 1 from bloqueios b where b.clinica_id = clinica_atual() and b.profissional_id is null and b.sala_id is null
                          and b.inicio < (h.dia + 1)::timestamp at time zone 'America/Sao_Paulo' and b.fim > h.dia::timestamp at time zone 'America/Sao_Paulo')) x;
-- Quem aparece no repasse esteve aqui naquele dia: uma das visitas já sorteadas passa a ser a dela, sem abrir horário novo.
create temp table com_repasse on commit drop as
select v.id, p.id as producao, p.paciente_id as pac, case when r.nome in ('Consulta', 'Retorno') then r.nome when r.nome = 'Eletrocardiograma' then 'Exame' else 'Procedimento' end as tipo
from (select p.*, row_number() over (partition by p.dia, p.profissional_id order by p.id) as n from producao p where p.clinica_id = clinica_atual() and p.situacao <> 'cancelado'
        and not exists (select 1 from compromissos c where c.clinica_id = p.clinica_id and c.id = p.compromisso_id and c.id not in (select id from historia))) p
join procedimentos r on r.clinica_id = p.clinica_id and r.id = p.procedimento_id
join (select h.*, row_number() over (partition by h.dia, h.p order by h.de) as n from historia h where h.situacao = 'finalizado' and h.s % 5 <> 1) v
  on v.dia = p.dia and md5('lumiar/prof/' || v.p)::uuid = p.profissional_id and v.n = p.n;
update historia h set pac = r.pac, tipo = r.tipo from com_repasse r where r.id = h.id;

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

-- O horário que já era de outra pessoa não aconteceu: nada do que vem abaixo fala dele.
delete from historia h where not exists (select 1 from compromissos c where c.clinica_id = clinica_atual() and c.id = h.id);

-- A linha do mês fechado só solta e prende de novo: a conta dela não muda.
create temp table ligada on commit drop as
select p.id, r.id as visita, p.fechamento_id, p.repasse_fixo from com_repasse r join producao p on p.clinica_id = clinica_atual() and p.id = r.producao
join compromissos c on c.clinica_id = p.clinica_id and c.id = r.id and c.paciente_id = p.paciente_id where p.compromisso_id is null;
update producao p set fechamento_id = null, repasse_fixo = false from ligada l where p.clinica_id = clinica_atual() and p.id = l.id and l.fechamento_id is not null;
update producao p set compromisso_id = l.visita from ligada l where p.clinica_id = clinica_atual() and p.id = l.id;
update producao p set fechamento_id = l.fechamento_id, repasse_fixo = l.repasse_fixo from ligada l where p.clinica_id = clinica_atual() and p.id = l.id and l.fechamento_id is not null;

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
-- A maquininha fica com 3% no crédito e 1,5% no débito. Confirmado não muda mais: a taxa entra junto.
insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, taxa, forma, vence_em, dia, confirmado_em, confirmado_por, paciente_id, compromisso_id, criado_por, criado_em)
select clinica_atual(), md5('lumiar/pago/' || id)::uuid, 'entrada', 'confirmado', case tipo when 'Retorno' then 'Retorno' when 'Exame' then 'Exame' else 'Consulta' end, 'atendimentos',
       x.valor, round(x.valor * case x.forma when 'credito' then 0.03 when 'debito' then 0.015 else 0 end), x.forma, dia, dia,
       i + interval '50 minutes', md5('lumiar/bia')::uuid, pac, id, md5('lumiar/bia')::uuid, i + interval '50 minutes'
from historia, lateral (select case tipo when 'Retorno' then 20000 when 'Exame' then 20000 else 40000 end as valor, (array['pix', 'credito', 'debito', 'pix'])[1 + (s / 5) % 4] as forma) x
where situacao = 'finalizado' and s % 5 = 1 and i + interval '50 minutes' < now() on conflict do nothing;

-- As receitas dessas consultas. Cada pessoa tem uma queixa com cada profissional, e a receita acompanha: é a mesma escolha do texto do prontuário.
insert into receitas (clinica_id, id, paciente_id, profissional_id, situacao, itens, criada_em, assinada_em, assinada_por, resumo_hash)
select clinica_atual(), md5('lumiar/receita/' || h.id)::uuid, h.pac, md5('lumiar/prof/' || h.p)::uuid, 'assinada',
       jsonb_build_array(jsonb_build_object('medicamento_id', m.id, 'nome', m.nome, 'unidade', m.unidade, 'tipo', m.tipo, 'folha', m.tipo, 'dose', 1,
         'vezes', x.vezes, 'se_precisar', x.precisa, 'dias', x.dias, 'continuo', x.dias is null, 'instrucao', x.como, 'quantidade', x.qtd)),
       h.i + interval '20 minutes', h.i + interval '24 minutes', md5('lumiar/' || h.p)::uuid, sha256(convert_to('lumiar/receita/' || h.id, 'UTF8'))
from historia h
join (values ('marina', 0, 'Losartana 50 mg', 1, false, null, '1 comprimido de manhã, uso contínuo', 30),
             ('marina', 1, 'Dipirona 500 mg', 4, true, 3, '1 comprimido de 6 em 6 horas se tiver dor, por 3 dias', 12),
             ('marina', 2, 'Vitamina D 1.000 UI', 1, false, 60, '1 comprimido no almoço por 60 dias', 60),
             ('marina', 3, 'Omeprazol 20 mg', 1, false, 28, '1 cápsula em jejum por 28 dias', 28),
             ('davi', 0, 'Ibuprofeno 400 mg', 3, false, 5, '1 comprimido de 8 em 8 horas por 5 dias', 15),
             ('davi', 1, 'Paracetamol 500 mg', 4, true, 5, '1 comprimido de 6 em 6 horas se tiver dor, por 5 dias', 20)) x(p, n, med, vezes, precisa, dias, como, qtd)
  on x.p = h.p and x.n = ('x' || substr(md5(h.p || h.pac), 1, 7))::bit(28)::int % case h.p when 'marina' then 4 else 2 end
join medicamentos m on m.id = md5('med/' || x.med)::uuid
where h.situacao = 'finalizado' and h.tipo <> 'Exame' and h.s % 3 < 2
  -- O prontuário das duas é contado à mão.
  and h.pac not in (md5('lumiar/pac/Nair Coelho')::uuid, md5('lumiar/pac/Joana Tavares')::uuid) on conflict do nothing;

-- O que foi escrito nessas consultas. Uma história por pessoa e por profissional: a primeira vez, a volta e o acompanhamento.
create temp table contado (p text, n int, vez int, queixa text, exame text, conduta text, orienta text, orgao jsonb, marca jsonb) on commit drop;
insert into contado values
('marina', 0, 1, 'Pressão alta medida em casa há duas semanas, sempre perto de 15 por 10. Sem dor no peito, sem falta de ar.', 'PA 150 x 96 mmHg nos dois braços. Ritmo regular, sem sopros. Sem inchaço nas pernas.', 'Hipertensão em início de tratamento. Pedidos creatinina, potássio e eletrocardiograma.', 'Medir a pressão em casa, de manhã e à noite, e anotar. Menos sal. Caminhar 30 minutos por dia.', '{"coracao": {"e": "alt", "t": ["Pressão alta"]}}', null),
('marina', 0, 2, 'Trouxe o caderno de medidas, a maioria perto de 13 por 8. Sem tontura.', 'PA 132 x 84 mmHg. Ritmo regular. Exames de rim e potássio normais.', 'Resposta boa ao tratamento. Mantida a dose.', 'Seguir com o caderno, agora três vezes por semana.', '{"coracao": {"e": "olho", "t": ["Pressão alta"]}}', null),
('marina', 0, 3, 'Esqueceu o remédio alguns dias na viagem. Teve dor de cabeça uma vez.', 'PA 138 x 88 mmHg. Exame do coração normal.', 'Mantida a dose. Combinado um lembrete no celular.', 'Tomar sempre no café da manhã. Voltar antes se passar de 16 por 10.', '{"coracao": {"e": "olho", "t": ["Pressão alta"]}}', null),
('marina', 0, 0, 'Sem queixas. Voltou a caminhar quatro vezes por semana.', 'PA 126 x 80 mmHg. Peso 1,5 kg a menos.', 'Pressão controlada.', 'Continuar igual. Repetir os exames em seis meses.', '{"coracao": {"e": "ok", "t": []}}', null),
('marina', 1, 1, 'Dor de cabeça no fim da tarde, três vezes por semana, há um mês. Aperta dos dois lados. Piora em dia de muito trabalho.', 'Força e reflexos preservados. Dor ao apertar a nuca e os ombros.', 'Dor de cabeça tensional.', 'Pausa de cinco minutos a cada hora de tela. Anotar os dias de dor.', '{"cerebro": {"e": "ok", "t": []}}', '[{"regiao": "testa", "lado": null, "tipo": "Aperta", "forca": 6}]'),
('marina', 1, 2, 'Caiu para uma vez por semana. Dorme melhor.', 'Nuca menos tensa. Exame neurológico normal.', 'Boa evolução. Encaminhamento para fisioterapia do pescoço.', 'Seguir com as pausas. Remédio só no dia da dor, no máximo dois dias por semana.', '{"cerebro": {"e": "ok", "t": []}}', '[{"regiao": "nuca", "lado": null, "tipo": "Aperta", "forca": 3}]'),
('marina', 1, 3, 'Voltou a doer na semana do balanço. Dormiu pouco.', 'Tensão no trapézio dos dois lados. Sem sinal de alerta.', 'Crise ligada a sono e postura. Sem necessidade de imagem agora.', 'Deitar no mesmo horário. Procurar atendimento se a dor for súbita e forte.', '{"cerebro": {"e": "ok", "t": []}}', '[{"regiao": "nuca", "lado": null, "tipo": "Aperta", "forca": 5}]'),
('marina', 1, 0, 'Um episódio só no período, leve.', 'Exame normal.', 'Controle bom. Alta desta queixa.', 'Voltar se passar de uma vez por semana.', '{"cerebro": {"e": "ok", "t": []}}', null),
('marina', 2, 1, 'Cansaço há dois meses, pior depois do almoço. Dorme sete horas. Sem perda de peso.', 'Corada, tireoide sem nódulos. Ritmo regular.', 'Pedidos hemograma, ferritina, TSH, B12 e vitamina D.', 'Trazer os resultados. Expor braços ao sol 15 minutos por dia, antes das 10h.', '{"tireoide": {"e": "ok", "t": []}}', null),
('marina', 2, 2, 'Trouxe os exames. O cansaço continua.', 'Vitamina D em 17. TSH, hemograma e ferritina normais.', 'Falta de vitamina D.', 'Tomar junto com o almoço. Repetir o exame ao fim do tratamento.', '{"tireoide": {"e": "ok", "t": []}}', null),
('marina', 2, 3, 'Mais disposta. Voltou à natação.', 'Exame normal.', 'Seguir até completar o tratamento.', 'Repetir a vitamina D no próximo retorno.', '{}', null),
('marina', 2, 0, 'Sem queixas.', 'Vitamina D em 34.', 'Nível recuperado.', 'Manter sol e atividade. Exame de novo em um ano.', '{}', null),
('marina', 3, 1, 'Queimação na boca do estômago há três semanas, pior à noite. Toma café forte e janta tarde.', 'Dor leve ao apertar a boca do estômago. Sem massas.', 'Refluxo provável. Sem sinal de alerta.', 'Jantar até três horas antes de deitar. Menos café. Levantar a cabeceira.', '{"estomago": {"e": "alt", "t": ["Azia"]}}', '[{"regiao": "boca do estômago", "lado": null, "tipo": "Queima", "forca": 5}]'),
('marina', 3, 2, 'Melhorou bastante. Azia só quando janta pizza.', 'Abdome sem dor.', 'Boa resposta. Completar o tempo de tratamento.', 'Seguir com o horário do jantar.', '{"estomago": {"e": "olho", "t": ["Azia"]}}', null),
('marina', 3, 3, 'Azia voltou depois de uma semana sem remédio.', 'Dor leve na boca do estômago.', 'Pedida endoscopia.', 'Jejum de oito horas antes do exame. Trazer o resultado.', '{"estomago": {"e": "alt", "t": ["Azia"]}}', '[{"regiao": "boca do estômago", "lado": null, "tipo": "Queima", "forca": 4}]'),
('marina', 3, 0, 'Trouxe a endoscopia. Sem azia há dez dias.', 'Gastrite leve, sem úlcera. Pesquisa de bactéria negativa.', 'Reduzir o remédio aos poucos.', 'Voltar se a azia passar de duas vezes por semana.', '{"estomago": {"e": "olho", "t": ["Gastrite"]}}', null),
('davi', 0, 1, 'Dor no joelho direito há um mês, pior ao descer escada. Começou depois de voltar a correr.', 'Dor na frente do joelho ao agachar. Sem inchaço. Ligamentos firmes.', 'Sobrecarga na frente do joelho. Acupuntura, 10 sessões.', 'Trocar a corrida por bicicleta por quatro semanas. Gelo 15 minutos depois do exercício.', '{}', '[{"regiao": "joelho", "lado": "direito", "tipo": "Pontada", "forca": 6}]'),
('davi', 0, 2, 'Fez quatro sessões. Desce escada quase sem dor.', 'Agacha até 60 graus sem dor. Coxa ainda fraca.', 'Seguir a fisioterapia, com foco em força.', 'Exercícios em casa três vezes por semana.', '{}', '[{"regiao": "joelho", "lado": "direito", "tipo": "Aperta", "forca": 3}]'),
('davi', 0, 3, 'Voltou a correr 2 km. Dói no dia seguinte.', 'Sem inchaço. Força melhor que na última vez.', 'Volta à corrida em etapas. Sem imagem por enquanto.', 'Correr em dias alternados e parar se a dor passar de 3.', '{}', '[{"regiao": "joelho", "lado": "direito", "tipo": "Aperta", "forca": 3}]'),
('davi', 0, 0, 'Corre 5 km sem dor.', 'Joelho estável, força igual dos dois lados.', 'Alta da fisioterapia.', 'Manter os exercícios de força duas vezes por semana.', '{}', null),
('davi', 1, 1, 'Dor na lombar há dez dias, depois de carregar caixas. Não desce para a perna.', 'Dor ao dobrar o corpo para a frente. Força e sensibilidade normais nas pernas.', 'Lombalgia sem sinal de alerta. Não precisa de imagem agora.', 'Continuar se mexendo, sem peso. Calor local 20 minutos.', '{}', '[{"regiao": "lombar", "lado": null, "tipo": "Aperta", "forca": 7}]'),
('davi', 1, 2, 'Bem melhor. Sente só ao ficar muito tempo sentado.', 'Movimento quase completo. Sem dor nas pernas.', 'Boa evolução. Fisioterapia para prevenir.', 'Levantar a cada 40 minutos. Exercícios de abdome.', '{}', '[{"regiao": "lombar", "lado": null, "tipo": "Aperta", "forca": 3}]'),
('davi', 1, 3, 'Travou de novo ao pegar o neto no colo.', 'Musculatura da lombar tensa. Reflexos normais.', 'Nova crise, sem sinal de alerta. Reforçada a fisioterapia.', 'Agachar com os joelhos para pegar peso. Procurar atendimento se perder força na perna.', '{}', '[{"regiao": "lombar", "lado": null, "tipo": "Pontada", "forca": 6}]'),
('davi', 1, 0, 'Sem dor há três semanas.', 'Exame normal.', 'Alta. Manter os exercícios.', 'Voltar se a dor durar mais de uma semana.', '{}', null);
create temp table consulta_de on commit drop as
select h.id, h.p, h.pac, h.i, t.queixa || e'\n\n' || t.exame || e'\n\n' || t.conduta ||
       coalesce(' ' || (select x ->> 'nome' || ': ' || (x ->> 'instrucao') || '.' from receitas r, jsonb_array_elements(r.itens) x where r.clinica_id = clinica_atual() and r.id = md5('lumiar/receita/' || h.id)::uuid limit 1), '') ||
       e'\n' || t.orienta as texto, t.orgao,
       coalesce((select jsonb_agg(m || jsonb_build_object('id', md5('lumiar/marca/' || h.id)::uuid, 'desde', null, 'nota', null)) from jsonb_array_elements(t.marca) m), '[]') as marcas
from (select h.*, ('x' || substr(md5(h.p || h.pac), 1, 7))::bit(28)::int % case h.p when 'marina' then 4 else 2 end as n, row_number() over (partition by h.p, h.pac order by h.i) as v
      from historia h join compromissos c on c.clinica_id = clinica_atual() and c.id = h.id
      where h.p <> 'paula' and h.situacao = 'finalizado' and h.tipo <> 'Exame' and h.pac not in (md5('lumiar/pac/Nair Coelho')::uuid, md5('lumiar/pac/Joana Tavares')::uuid)) h
join contado t on t.p = h.p and t.n = h.n and t.vez = case when h.v < 4 then h.v else (array[0, 2, 3])[1 + (h.v - 4) % 3] end;
insert into atendimentos (clinica_id, id, paciente_id, profissional_id, compromisso_id, situacao, texto, marcas, exame, comecou_em, encerrado_em, encerrado_por, resumo_hash)
select clinica_atual(), md5('lumiar/atendimento/' || a.id)::uuid, a.pac, md5('lumiar/prof/' || a.p)::uuid, a.id, 'encerrado', a.texto, a.marcas, a.orgao,
       c.comecou_em, c.terminou_em, md5('lumiar/' || a.p)::uuid, sha256(convert_to(a.texto, 'UTF8'))
from consulta_de a join compromissos c on c.clinica_id = clinica_atual() and c.id = a.id on conflict do nothing;

-- A Nair está na sala agora: a história dela é contada à mão, para o atendimento abrir com o que ler.
insert into atendimentos (clinica_id, id, paciente_id, profissional_id, situacao, texto, marcas, exame, comecou_em, encerrado_em, encerrado_por, resumo_hash)
select clinica_atual(), md5('lumiar/antes/' || quem || atras)::uuid, md5('lumiar/pac/' || quem)::uuid, md5('lumiar/prof/' || p)::uuid, 'encerrado', texto, marcas, orgao, i, i + interval '26 minutes',
       md5('lumiar/' || p)::uuid, sha256(convert_to(texto, 'UTF8'))
from (select x.*, ((now() at time zone 'America/Sao_Paulo')::date - atras - case extract(isodow from (now() at time zone 'America/Sao_Paulo')::date - atras) when 7 then 2 when 6 then 1 else 0 end + hora) at time zone 'America/Sao_Paulo' as i
from (values
 ('Nair Coelho', 'marina', 118, time '09:10', e'Pressão alta há seis anos, em tratamento. Veio para renovar a receita e ver os exames.\n\nPA 138 x 86 mmHg. Ritmo regular. Glicose 98, creatinina normal.\n\nMantida losartana 50 mg, 1 comprimido de manhã.\nMedir a pressão três vezes por semana. Voltar em dois meses.', '[]'::jsonb, '{"coracao": {"e": "olho", "t": ["Pressão alta"]}}'::jsonb),
 ('Nair Coelho', 'marina', 47, time '10:05', e'Dor no ombro direito há três semanas, depois de pendurar cortinas. Piora ao levantar o braço e à noite. Pressão boa em casa.\n\nPA 132 x 84 mmHg. Dor ao levantar o braço acima do ombro. Força preservada.\n\nTendinite provável no ombro direito. Pedido ultrassom. Acupuntura, 10 sessões. Sem anti-inflamatório por causa da pressão.\nEvitar peso acima da cabeça. Gelo 15 minutos, duas vezes por dia. Lembrar a alergia a penicilina em qualquer atendimento.', '[{"id": "7b6f0c1e-5b0a-4c53-9a52-0d1f3f6f1a01", "regiao": "ombro", "lado": "direito", "tipo": "Pontada", "forca": 7, "desde": null, "nota": null}]', '{"coracao": {"e": "ok", "t": []}}'),
 ('Nair Coelho', 'marina', 19, time '10:15', e'Fez seis sessões. O ombro dói menos de dia, mas ainda acorda à noite quando vira para o lado direito.\n\nPA 130 x 82 mmHg. Levanta o braço até 140 graus. Ultrassom com inflamação do tendão, sem ruptura.\n\nSeguir a fisioterapia até completar. Reavaliar em três semanas.\nDormir do lado esquerdo com um travesseiro embaixo do braço.', '[{"id": "7b6f0c1e-5b0a-4c53-9a52-0d1f3f6f1a02", "regiao": "ombro", "lado": "direito", "tipo": "Aperta", "forca": 4, "desde": null, "nota": null}]', '{"coracao": {"e": "ok", "t": []}}')
) x(quem, p, atras, hora, texto, marcas, orgao)) y on conflict do nothing;

-- Quem ainda vai entrar hoje já contou pelo celular por que veio.
insert into preconsultas (clinica_id, compromisso_id, respostas, enviada_em, termo)
select clinica_atual(), c.id, jsonb_build_object('dados_certos', true, 'cadastro', '{}'::jsonb, 'motivo', v.motivo, 'conta', v.conta, 'alergia', v.alergia, 'alergias', v.alergias, 'sem_remedio', v.remedios = '[]',
       'remedios', v.remedios, 'autorizacao', jsonb_build_object('nome', v.quem, 'traco', null), 'chamar', split_part(v.quem, ' ', 1), 'ajudas', '[]'::jsonb), least(now(), c.inicio - interval '14 hours'), null
from (values ('Bruno Lacerda', 'Dor ou incômodo', 'Desde sexta sinto tontura quando levanto rápido da cama. Passa em um minuto. Queria saber se é o remédio.', 'nao', '[]'::jsonb, '["Losartana 50 mg"]'::jsonb),
             ('Selma Duarte', 'Mostrar exames', 'Fiz os exames de sangue que a doutora pediu. Levo impresso.', 'sim', '[{"substancia": "Dipirona", "reacao": "Coceira"}]', '[]')) v(quem, motivo, conta, alergia, alergias, remedios)
join compromissos c on c.clinica_id = clinica_atual() and c.paciente_id = md5('lumiar/pac/' || v.quem)::uuid and c.profissional_id = md5('lumiar/prof/marina')::uuid
  and (c.inicio at time zone 'America/Sao_Paulo')::date = (now() at time zone 'America/Sao_Paulo')::date and c.situacao in ('chegou', 'confirmado', 'marcado')
on conflict do nothing;
-- Enviar pelo celular grava também o aviso: é dele que a receita sabe da alergia contada, mesmo fora da consulta.
insert into avisos_paciente (clinica_id, id, paciente_id, tipo, assunto_id, chave, dados, criado_em)
select p.clinica_id, md5('lumiar/contou/' || p.compromisso_id || (x.a ->> 'substancia'))::uuid, c.paciente_id, 'alergia', p.compromisso_id, lower(x.a ->> 'substancia'), x.a, p.enviada_em
from preconsultas p join compromissos c on c.clinica_id = p.clinica_id and c.id = p.compromisso_id, jsonb_array_elements(p.respostas -> 'alergias') x(a)
where p.clinica_id = clinica_atual() and p.enviada_em is not null and p.respostas ->> 'alergia' = 'sim'
on conflict do nothing;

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
select clinica_atual(), md5('lumiar/orc/esquecido')::uuid, md5('lumiar/pac/Alice Bandeira')::uuid, 'Acupuntura, 20 sessões', 'enviado', 240000, 4,
       (now() at time zone 'America/Sao_Paulo')::date + 9, (now() at time zone 'America/Sao_Paulo')::date - 6, now() - interval '21 days',
       now() - interval '20 days', 4, md5('lumiar/bia')::uuid, now() - interval '21 days'
on conflict do nothing;
insert into orcamento_itens (clinica_id, orcamento_id, ordem, procedimento_id, descricao, quantidade, preco) values
  (clinica_atual(), md5('lumiar/orc/esquecido')::uuid, 1, md5('lumiar/proc/Acupuntura, 1 sessão')::uuid, 'Acupuntura, 1 sessão', 20, 12000)
on conflict do nothing;

-- O plano que a clínica vende, com quem já está dentro: mensalidades pagas, duas atrasadas e uma pessoa que saiu.
insert into clube_planos (clinica_id, id, nome, texto, preco, carencia_dias, dependentes, desconto)
values (clinica_atual(), md5('lumiar/clube/cuidado')::uuid, 'Cuidado contínuo', 'Uma consulta a cada mês e o eletro do ano.', 18900, 0, 2, 10),
       (clinica_atual(), md5('lumiar/clube/movimento')::uuid, 'Movimento', 'Acupuntura toda semana.', 39900, 15, 0, 10) on conflict do nothing;
insert into clube_inclui (clinica_id, plano_id, procedimento_id, vezes, cada)
select clinica_atual(), md5('lumiar/clube/' || p)::uuid, md5('lumiar/proc/' || n)::uuid, v, c
from (values ('cuidado', 'Consulta', 1, 'mes'), ('cuidado', 'Eletrocardiograma', 1, 'ano'), ('movimento', 'Acupuntura, 1 sessão', 4, 'mes')) x(p, n, v, c)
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
       (array['Consulta', 'Ultrassom', 'Avaliação anual', 'Acupuntura'])[1 + (n % 4)::int], (array[40000, 40000, 90000, 240000])[1 + (n % 4)::int],
       'conversa', md5('lumiar/bia')::uuid, p.id, md5('lumiar/bia')::uuid, p.criado_em, p.criado_em
from (select p.*, row_number() over (order by p.nome) as n from pacientes p where p.clinica_id = clinica_atual() and p.criado_em > now() - interval '40 days') p
where n <= 14 on conflict do nothing;
insert into contatos (clinica_id, id, nome, telefone, origem_id, interesse, valor, etapa, motivo, chamar_em, responsavel, criado_por, criado_em, mudou_em)
select clinica_atual(), md5('lumiar/contato/' || n)::uuid, n, '1190000' || lpad((200 + h)::text, 4, '0'), md5('lumiar/origem/' || o)::uuid, q, v, e, m,
       (now() at time zone 'America/Sao_Paulo')::date + c, md5('lumiar/bia')::uuid, md5('lumiar/bia')::uuid, now() - h * interval '1 hour', now() - h * interval '30 minutes'
from (values ('Lívia Sampaio', 'Instagram', 'Consulta, dor no ombro', 40000, 'novo', null, 0, 1), ('Otávio Brito', 'Google', 'Ultrassom', 40000, 'novo', null, null, 3),
             ('Marta Queiroz', 'Indicação', 'Avaliação anual', 90000, 'novo', null, null, 20), ('Ivo Carneiro', 'Google', 'Acupuntura, 20 sessões', 240000, 'conversa', null, 0, 48),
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
insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, taxa, forma, vence_em, dia, confirmado_em, confirmado_por, paciente_id, compromisso_id, criado_por, criado_em)
select c.clinica_id, md5('lumiar/hoje/' || c.id)::uuid, 'entrada', 'confirmado', x.d, 'atendimentos', x.v, round(x.v * case x.f when 'credito' then 0.03 when 'debito' then 0.015 else 0 end), x.f, h.hoje, h.hoje,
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

-- Uns desmarcam dias antes, outros em cima da hora: é o que o mapa de onde a agenda vaza separa.
update compromissos set cancelado_em = inicio - (array['3 hours', '4 days', '40 minutes', '2 days', '20 hours']::interval[])[1 + abs(hashtext(id::text)) % 5]
where clinica_id = clinica_atual() and situacao = 'cancelado' and cancelado_em is null and inicio < now();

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

-- As rotinas: quem confirmou, quem desmarcou a tempo, e duas que já andam há duas semanas. É daqui que a prova no
-- passado e "O que a Silvea fez" tiram os números.
insert into auditoria (clinica_id, id, quando, usuario_id, acao, alvo, alvo_id)
select clinica_id, pg_temp.na_hora(quando, acao || id), quando, md5('lumiar/bia')::uuid, acao, 'compromisso', id
from (select c.clinica_id, c.id, case c.situacao when 'cancelado' then 'cancelou' else 'confirmou' end as acao,
             c.inicio - make_interval(mins => case when c.situacao = 'cancelado' then 180 + s % 2600 when s % 10 < 5 then 1500 + s % 2400 else 240 + s % 900 end) as quando, c.situacao, s
      from (select c.*, ('x' || substr(md5('sim' || c.id), 1, 7))::bit(28)::int as s from compromissos c where c.clinica_id = clinica_atual()) c) c
where quando < now() and (situacao = 'cancelado' or (situacao in ('finalizado', 'confirmado') and s % 10 < 8) or (situacao = 'faltou' and s % 10 < 2))
on conflict do nothing;

insert into regras (clinica_id, id, ordem, quando, limite, acao, exceto, profissional_id, ligada, criada_por, nivel, passos, valendo_em, normal)
select clinica_atual(), md5('lumiar/rotina/' || q)::uuid, 900 + n, q, null, 'rotina', null, null, true, md5('lumiar/sofia')::uuid, 'prepara', p::jsonb, now() - interval '14 days', '{"media": 9, "pico": 16}'
from (values (1, 'r_confirma', '[{"n": 0, "dias": -1, "hora": 960, "fazer": "mensagem"}, {"n": 1, "min": -180, "fazer": "mensagem"}]'),
             (2, 'r_falta', '[{"n": 0, "dias": 1, "hora": 600, "fazer": "mensagem"}, {"n": 1, "dias": 3, "hora": 600, "fazer": "mensagem"}]')) v(n, q, p) on conflict do nothing;
create temp table feito on commit drop as
select c.clinica_id, c.id as sobre, c.paciente_id, 'r_confirma' as q, c.id::text || '/' || extract(epoch from c.inicio)::bigint as alvo, 'confirmacao' as assunto,
       (((c.inicio at time zone 'America/Sao_Paulo')::date - 1) + time '16:00') at time zone 'America/Sao_Paulo' as em, c.inicio, p.nome, f.curto
from compromissos c join pacientes p on p.clinica_id = c.clinica_id and p.id = c.paciente_id join profissionais f on f.clinica_id = c.clinica_id and f.id = c.profissional_id
where c.clinica_id = clinica_atual() and c.situacao <> 'cancelado' and p.telefone is not null and c.inicio between now() - interval '13 days' and now()
  and not exists (select 1 from auditoria h where h.clinica_id = c.clinica_id and h.alvo_id = c.id and h.acao = 'confirmou'
                    and h.quando < (((c.inicio at time zone 'America/Sao_Paulo')::date - 1) + time '16:00') at time zone 'America/Sao_Paulo')
union all
select c.clinica_id, c.id, c.paciente_id, 'r_falta', c.id::text, 'retorno',
       (((c.inicio at time zone 'America/Sao_Paulo')::date + 1) + time '10:00') at time zone 'America/Sao_Paulo', c.inicio, p.nome, f.curto
from compromissos c join pacientes p on p.clinica_id = c.clinica_id and p.id = c.paciente_id join profissionais f on f.clinica_id = c.clinica_id and f.id = c.profissional_id
where c.clinica_id = clinica_atual() and c.situacao = 'faltou' and p.telefone is not null and c.inicio between now() - interval '13 days' and now() - interval '1 day';
delete from feito where em > now() - interval '3 hours';
insert into mensagens (clinica_id, id, paciente_id, texto, assunto, assunto_id, situacao, aprovada_por, enviada_em, sair_em, criada_em)
select clinica_id, pg_temp.na_hora(em, 'rotina/' || q || sobre), paciente_id,
       case q when 'r_confirma' then format('Olá, %s. Sua consulta com %s é %s às %s. Você vem? Responda sim ou não.', split_part(nome, ' ', 1), curto, to_char(inicio at time zone 'America/Sao_Paulo', 'DD/MM'), to_char(inicio at time zone 'America/Sao_Paulo', 'HH24:MI'))
              else format('Olá, %s. Sentimos sua falta na consulta com %s. Quer que a gente veja outro horário?', split_part(nome, ' ', 1), curto) end,
       assunto, sobre, 'enviada', md5('lumiar/bia')::uuid, em + interval '9 minutes', em, em
from feito on conflict do nothing;
insert into rotina_feitos (clinica_id, id, regra_id, alvo, passo, dia, quando, situacao, sobre, paciente_id, mensagem_id)
select clinica_id, pg_temp.na_hora(em, 'feito/' || q || sobre), md5('lumiar/rotina/' || q)::uuid, alvo, 0, (em at time zone 'America/Sao_Paulo')::date, em, 'fez', sobre, paciente_id, pg_temp.na_hora(em, 'rotina/' || q || sobre)
from feito on conflict do nothing;
-- Convênios de ponta a ponta: o combinado de cada um, guias por enviar, enviadas e atrasadas, e o que foi negado.
update pacientes set convenio = case when nome in ('Clara Figueira', 'Paulo Cordeiro') then 'Convênio Cedro' when nome in ('Elisa Campelo', 'Yara Bittencourt') then 'Convênio Lavanda' end
where clinica_id = clinica_atual() and convenio = 'Convênio Exemplo' and nome <> 'Breno Siqueira';
update pacientes set convenio = v.c from (values ('Nair Coelho', 'Convênio Cedro'), ('Lívia Monteiro', 'Convênio Cedro'), ('Selma Duarte', 'Convênio Cedro'), ('Rui Sampaio', 'Convênio Cedro'),
    ('Joana Tavares', 'Convênio Lavanda'), ('Pedro Vidal', 'Convênio Lavanda'), ('Otávio Senna', 'Convênio Lavanda')) v(n, c)
where clinica_id = clinica_atual() and id = md5('lumiar/pac/' || v.n)::uuid and convenio is distinct from v.c;
update convenios set contato = v.contato, dia_entrega = v.entrega, enviar_em = v.enviar, contestar_em = v.contestar, responde_em = v.responde, paga_em = v.paga,
       dias_uteis = v.uteis, contrato_em = v.desde
from (values ('Cedro', 'Portal do prestador, ou Berta em (11) 90000-0301', 5, 60, 30, 30, 30, false, date '2022-02-10'),
             ('Lavanda', 'guias@lavanda.example', 20, 45, 15, 20, 30, true, date '2024-08-01')) v(n, contato, entrega, enviar, contestar, responde, paga, uteis, desde)
where clinica_id = clinica_atual() and id = md5('lumiar/conv/' || v.n)::uuid and enviar_em is null;
insert into convenio_servicos (clinica_id, convenio_id, procedimento_id, pede_senha, papel, codigo)
select clinica_atual(), md5('lumiar/conv/' || c)::uuid, md5('lumiar/proc/' || s)::uuid, pede, papel, codigo
from (values ('Cedro', 'Consulta', true, null, 'CE-101'), ('Cedro', 'Infiltração', true, 'Relatório e imagem do exame', 'CE-240'), ('Cedro', 'Ultrassom', true, 'Pedido do médico', 'CE-310'),
             ('Lavanda', 'Consulta', false, null, 'L10'), ('Lavanda', 'Acupuntura, 1 sessão', true, 'Relatório a cada 10 sessões', 'L55')) x(c, s, pede, papel, codigo)
on conflict do nothing;
insert into convenio_precos (clinica_id, id, convenio_id, procedimento_id, preco, de, criado_por)
select clinica_atual(), md5('lumiar/combinado/' || c || s || de)::uuid, md5('lumiar/conv/' || c)::uuid, md5('lumiar/proc/' || s)::uuid, v * 100, de, md5('lumiar/sofia')::uuid
from (values ('Cedro', 'Consulta', 160, date '2025-02-10'), ('Cedro', 'Retorno', 90, date '2025-02-10'), ('Cedro', 'Infiltração', 420, date '2025-02-10'), ('Cedro', 'Curativo', 120, date '2025-02-10'), ('Cedro', 'Eletrocardiograma', 90, date '2025-02-10'), ('Cedro', 'Ultrassom', 230, date '2025-02-10'),
             ('Lavanda', 'Consulta', 200, date '2025-08-01'), ('Lavanda', 'Retorno', 200, date '2025-08-01'), ('Lavanda', 'Curativo', 120, date '2025-08-01'), ('Lavanda', 'Eletrocardiograma', 110, date '2025-08-01'), ('Lavanda', 'Acupuntura, 1 sessão', 95, date '2025-08-01')) x(c, s, v, de)
on conflict do nothing;
update autorizacoes a set senha = v.senha, procedimento_id = md5('lumiar/proc/' || v.s)::uuid
from (values ('Pedro Vidal', '55201', 'Acupuntura, 1 sessão'), ('Joana Tavares', '55340', 'Acupuntura, 1 sessão'), ('Lívia Monteiro', '88147', 'Retorno')) v(n, senha, s)
where a.clinica_id = clinica_atual() and a.id = md5('lumiar/aut/' || v.n)::uuid and a.senha is null;

-- Visitas do passado que eram de convênio. Só na primeira vez: rodar de novo não leva outras.
create temp table contas on commit drop as
select c.id as visita, c.profissional_id, c.paciente_id, (c.inicio at time zone 'America/Sao_Paulo')::date as dia,
       case t.nome when 'Exame' then 'Eletrocardiograma' when 'Procedimento' then 'Curativo' else t.nome end as servico, h.hoje,
       row_number() over (order by c.inicio, c.id) as n, substr(a.convenio, 10) as conv
from (select (now() at time zone 'America/Sao_Paulo')::date as hoje) h join compromissos c on c.clinica_id = clinica_atual() and c.situacao = 'finalizado'
     join tipos_atendimento t on t.clinica_id = c.clinica_id and t.id = c.tipo_id
     join pacientes a on a.clinica_id = c.clinica_id and a.id = c.paciente_id and a.convenio in ('Convênio Cedro', 'Convênio Lavanda')
where c.inicio > now() - interval '64 days' and c.inicio < now() - interval '12 hours'
  and not exists (select 1 from producao p where p.clinica_id = c.clinica_id and p.compromisso_id = c.id)
  and not exists (select 1 from convenio_entregas e where e.clinica_id = c.clinica_id);
insert into convenio_entregas (clinica_id, id, convenio_id, enviada_em, protocolo, paga_ate, criada_por)
select v.clinica_id, md5('lumiar/entrega/' || x.c || x.ha)::uuid, v.id, h.hoje - x.ha, x.protocolo, prazo_de(v.clinica_id, h.hoje - x.ha, v.paga_em, v.dias_uteis, v.cai_no_util), md5('lumiar/nico')::uuid
from (values ('Cedro', 38, '40018'), ('Lavanda', 12, 'L-771')) x(c, ha, protocolo) join convenios v on v.clinica_id = clinica_atual() and v.id = md5('lumiar/conv/' || x.c)::uuid,
     (select (now() at time zone 'America/Sao_Paulo')::date as hoje) h
on conflict do nothing;
insert into producao (clinica_id, id, profissional_id, paciente_id, procedimento_id, convenio_id, compromisso_id, dia, valor, automatica, entrega_id, senha)
select clinica_atual(), md5('lumiar/conta/' || visita)::uuid, profissional_id, paciente_id, md5('lumiar/proc/' || servico)::uuid, md5('lumiar/conv/' || conv)::uuid, visita, dia,
       coalesce(preco_do_convenio(clinica_atual(), md5('lumiar/conv/' || conv)::uuid, md5('lumiar/proc/' || servico)::uuid, dia), pr.preco), true,
       case when conv = 'Cedro' and dia < hoje - 38 then md5('lumiar/entrega/Cedro38')::uuid when conv = 'Lavanda' and dia < hoje - 12 then md5('lumiar/entrega/Lavanda12')::uuid end,
       case when conv = 'Cedro' and servico = 'Consulta' and (dia < hoje - 20 or n % 3 > 0) then (88000 + n)::text end
from contas join procedimentos pr on pr.clinica_id = clinica_atual() and pr.id = md5('lumiar/proc/' || servico)::uuid on conflict do nothing;
insert into producao (clinica_id, id, profissional_id, paciente_id, procedimento_id, convenio_id, dia, valor, entrega_id, senha)
select clinica_atual(), md5('lumiar/negada/' || k)::uuid, md5('lumiar/prof/marina')::uuid, md5('lumiar/pac/' || n)::uuid, md5('lumiar/proc/' || s)::uuid, md5('lumiar/conv/' || c)::uuid, h.hoje - ha,
       preco_do_convenio(clinica_atual(), md5('lumiar/conv/' || c)::uuid, md5('lumiar/proc/' || s)::uuid, h.hoje - ha), md5('lumiar/entrega/' || case c when 'Cedro' then 'Cedro38' else 'Lavanda12' end)::uuid, senha
from (values (1, 'Alice Bandeira', 'Consulta', 'Cedro', 44, '87120'), (2, 'Gilda Nogueira', 'Consulta', 'Cedro', 46, null), (3, 'Inês Carrasco', 'Infiltração', 'Cedro', 43, '87133'),
             (4, 'Nelson Prates', 'Consulta', 'Lavanda', 30, null), (5, 'Olga Sarmento', 'Consulta', 'Cedro', 47, null)) x(k, n, s, c, ha, senha),
     (select (now() at time zone 'America/Sao_Paulo')::date as hoje) h
on conflict do nothing;
insert into glosas (clinica_id, id, convenio_id, paciente_id, producao_id, motivo, texto, valor, soube_em, contesta_ate, situacao, recurso, recorreu_em, responde_ate, respondida_em, criada_por)
select p.clinica_id, md5('lumiar/glosa/' || x.k)::uuid, p.convenio_id, p.paciente_id, p.id, x.motivo, x.texto, p.valor, h.hoje - x.ha, prazo_de(p.clinica_id, h.hoje - x.ha, v.contestar_em, v.dias_uteis, v.cai_no_util),
       x.situacao, x.recurso, h.hoje - x.foi, prazo_de(p.clinica_id, h.hoje - x.foi, v.responde_em, v.dias_uteis, v.cai_no_util), case when x.situacao = 'perdida' then h.hoje - 2 end, md5('lumiar/nico')::uuid
from (values (1, 'falta_senha', null, 27, 'aberta', null, null::int), (2, 'falta_senha', null, 8, 'aberta', null, null), (3, 'papel', 'Pediram a imagem do exame.', 9, 'recorrida', 'A imagem do exame segue junto com esta carta.', 4),
             (4, 'carteirinha', null, 3, 'aberta', null, null), (5, 'falta_senha', 'Não havia senha pedida.', 20, 'perdida', null, null)) x(k, motivo, texto, ha, situacao, recurso, foi)
     join producao p on p.clinica_id = clinica_atual() and p.id = md5('lumiar/negada/' || x.k)::uuid join convenios v on v.clinica_id = p.clinica_id and v.id = p.convenio_id,
     (select (now() at time zone 'America/Sao_Paulo')::date as hoje) h
on conflict do nothing;
-- A recusa que já estava na produção, com o motivo dela.
insert into glosas (clinica_id, id, convenio_id, paciente_id, producao_id, motivo, texto, valor, soube_em, contesta_ate, criada_por)
select p.clinica_id, md5('lumiar/glosa/' || p.id)::uuid, p.convenio_id, p.paciente_id, p.id, 'falta_senha', p.explicacao, p.valor, h.hoje - 2, prazo_de(p.clinica_id, h.hoje - 2, v.contestar_em, v.dias_uteis, v.cai_no_util), md5('lumiar/nico')::uuid
from producao p join convenios v on v.clinica_id = p.clinica_id and v.id = p.convenio_id, (select (now() at time zone 'America/Sao_Paulo')::date as hoje) h
where p.clinica_id = clinica_atual() and p.situacao = 'glosa' and not exists (select 1 from glosas g where g.clinica_id = p.clinica_id and g.producao_id = p.id) on conflict do nothing;
update producao p set situacao = 'glosa', explicacao = coalesce(g.texto, 'O convênio recusou a guia') from glosas g
where p.clinica_id = clinica_atual() and g.clinica_id = p.clinica_id and g.producao_id = p.id and p.situacao = 'aguarda' and g.situacao <> 'cancelada';
commit;
