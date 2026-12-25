-- Convênio de ponta a ponta: o que cada um pede e paga, a produção que nasce quando o atendimento acaba, o que foi
-- entregue, o que foi negado e até quando dá para contestar. Contrato em docs/API-GESTAO.md.

-- ---------------------------------------------------------------------------------------------------------
-- 1. A ficha do convênio. Todo prazo vem do contrato, escrito pela clínica: aqui não há número fixo.
-- ---------------------------------------------------------------------------------------------------------
alter table convenios
  -- Como a ficha do paciente também o chama. "Cedro" e "Convênio Cedro" já se acham sozinhos.
  add tambem text[] not null default '{}' check (cardinality(tambem) <= 20),
  add contato text check (length(contato) <= 300),
  -- O dia do mês em que a clínica entrega as guias.
  add dia_entrega smallint check (dia_entrega between 1 and 31),
  -- Prazos em dias. Enviar conta do atendimento; contestar, do dia em que se soube; responder, do dia em que se
  -- contestou; pagar, da entrega.
  add enviar_em smallint check (enviar_em between 1 and 730),
  add contestar_em smallint check (contestar_em between 1 and 730),
  add responde_em smallint check (responde_em between 1 and 730),
  add paga_em smallint check (paga_em between 1 and 730),
  -- O contrato conta dia útil, em vez de dia corrido.
  add dias_uteis boolean not null default false,
  -- Prazo que cai em dia sem expediente passa ao próximo útil, salvo combinado diferente.
  add cai_no_util boolean not null default true,
  -- O dia e o mês dele são o aniversário do contrato, quando se conversa sobre preço.
  add contrato_em date,
  add observacao text check (length(observacao) <= 1000);

-- O que cada serviço pede neste convênio. Sem linha, não pede nada.
create table convenio_servicos (
  clinica_id uuid not null references clinicas,
  convenio_id uuid not null,
  procedimento_id uuid not null,
  pede_senha boolean not null default false,
  -- O papel que vai junto, nas palavras da clínica: "relatório e exame de imagem".
  papel text check (length(papel) between 2 and 200),
  -- Como este convênio chama o serviço. Quem escreve é a clínica: nenhuma tabela de fora entra no sistema.
  codigo text check (length(codigo) between 1 and 40),
  versao int not null default 1,
  primary key (clinica_id, convenio_id, procedimento_id),
  foreign key (clinica_id, convenio_id) references convenios,
  foreign key (clinica_id, procedimento_id) references procedimentos
);
create index servicos_do_procedimento on convenio_servicos (clinica_id, procedimento_id);
select proteger('convenio_servicos');

-- O preço combinado, a partir de um dia. Vale o mais novo que já começou, e o de antes fica para o que foi feito
-- antes. Preço vazio volta a valer a tabela da clínica.
create table convenio_precos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  convenio_id uuid not null,
  procedimento_id uuid not null,
  preco bigint check (preco between 0 and 10000000000),
  de date not null,
  criado_por uuid not null,
  criado_em timestamptz not null default now(),
  primary key (clinica_id, id),
  constraint um_preco_por_dia unique (clinica_id, convenio_id, procedimento_id, de),
  foreign key (clinica_id, convenio_id) references convenios,
  foreign key (clinica_id, procedimento_id) references procedimentos
);
create index precos_do_procedimento on convenio_precos (clinica_id, procedimento_id);
select proteger('convenio_precos');

create function preco_do_convenio(p_clinica uuid, p_convenio uuid, p_procedimento uuid, p_dia date) returns bigint
language sql stable as $$
  select preco from convenio_precos where clinica_id = p_clinica and convenio_id = p_convenio
    and procedimento_id = p_procedimento and de <= p_dia order by de desc limit 1
$$;

create function nome_de_convenio(t text) returns text language sql immutable parallel safe strict
  return nullif(trim(regexp_replace(sem_acento(trim(t)), '^(convenio|plano)\s+', '')), '');

-- Quem paga esta visita: o que foi escolhido no horário ou, na falta, o convênio da ficha com o mesmo nome.
create function convenio_da_visita(p_clinica uuid, p_escolhido uuid, p_ficha text) returns uuid language sql stable as $$
  select coalesce(p_escolhido, (select v.id from convenios v where v.clinica_id = p_clinica and v.ativo
    and (nome_de_convenio(v.nome) = nome_de_convenio(p_ficha)
         or exists (select 1 from unnest(v.tambem) x where nome_de_convenio(x) = nome_de_convenio(p_ficha)))
    order by v.nome limit 1))
$$;

create function dia_util(p_clinica uuid, p_dia date) returns boolean language sql stable as $$
  select extract(isodow from p_dia) < 6 and not exists (select 1 from feriados f where f.clinica_id = p_clinica and f.dia = p_dia)
$$;

-- O prazo não conta o dia em que começa.
create function prazo_de(p_clinica uuid, p_de date, p_dias int, p_uteis boolean, p_passa boolean) returns date
language plpgsql stable as $$
declare d date := p_de; faltam int := p_dias;
begin
  if p_de is null or p_dias is null then return null; end if;
  if p_uteis then
    while faltam > 0 loop
      d := d + 1;
      if dia_util(p_clinica, d) then faltam := faltam - 1; end if;
    end loop;
    return d;
  end if;
  d := d + faltam;
  while p_passa and not dia_util(p_clinica, d) loop d := d + 1; end loop;
  return d;
end $$;

-- ---------------------------------------------------------------------------------------------------------
-- 2. O caminho de cada atendimento: feito, entregue, pago
-- ---------------------------------------------------------------------------------------------------------

-- O serviço que este tipo de atendimento lança. Vazio, vale o de mesmo nome.
alter table tipos_atendimento add procedimento_id uuid,
  -- Retorno que o convênio não paga, por exemplo: não vira conta nem pergunta.
  add fora_do_convenio boolean not null default false,
  add foreign key (clinica_id, procedimento_id) references procedimentos;
create index tipos_do_procedimento on tipos_atendimento (clinica_id, procedimento_id) where procedimento_id is not null;

create function servico_do_tipo(p_clinica uuid, p_tipo uuid) returns uuid language sql stable as $$
  select p.id from tipos_atendimento t join procedimentos p on p.clinica_id = t.clinica_id and p.ativo
    and (p.id = t.procedimento_id or sem_acento(p.nome) = sem_acento(t.nome))
  where t.clinica_id = p_clinica and t.id = p_tipo order by p.id = t.procedimento_id desc nulls last limit 1
$$;

alter table autorizacoes
  -- O número que o convênio deu.
  add senha text check (length(senha) between 2 and 40),
  add procedimento_id uuid,
  add foreign key (clinica_id, procedimento_id) references procedimentos;
create index autorizacoes_do_procedimento on autorizacoes (clinica_id, procedimento_id) where procedimento_id is not null;

-- Uma entrega de guias ao convênio. O arquivo eletrônico não é daqui: isto guarda o que foi, quando e até quando pagam.
create table convenio_entregas (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  convenio_id uuid not null,
  enviada_em date not null,
  protocolo text check (length(protocolo) between 1 and 60),
  paga_ate date,
  criada_por uuid not null,
  criada_em timestamptz not null default now(),
  primary key (clinica_id, id),
  foreign key (clinica_id, convenio_id) references convenios
);
create index entregas_do_convenio on convenio_entregas (clinica_id, convenio_id, enviada_em);
select proteger('convenio_entregas');

alter table producao
  -- Nasceu quando o atendimento acabou, sem ninguém lançar.
  add automatica boolean not null default false,
  add entrega_id uuid,
  add autorizacao_id uuid,
  add senha text check (length(senha) between 2 and 40),
  add foreign key (clinica_id, entrega_id) references convenio_entregas,
  add foreign key (clinica_id, autorizacao_id) references autorizacoes;
create index producao_da_entrega on producao (clinica_id, entrega_id) where entrega_id is not null;
create index producao_da_autorizacao on producao (clinica_id, autorizacao_id) where autorizacao_id is not null;
create index producao_de_convenio on producao (clinica_id, convenio_id, dia) where convenio_id is not null;
create unique index uma_automatica_por_visita on producao (clinica_id, compromisso_id) where automatica and situacao <> 'cancelado';

-- A linha já repassada por valor fixo ainda anda no convênio: entrega e senha não mudam o repasse.
do $$ declare f text := pg_get_functiondef('producao_no_mes()'::regprocedure); begin
  if position('{situacao,recebido_em,taxa,lancamento_id,explicacao,versao}' in f) = 0 then raise exception 'producao_no_mes mudou'; end if;
  execute replace(f, '{situacao,recebido_em,taxa,lancamento_id,explicacao,versao}',
    '{situacao,recebido_em,taxa,lancamento_id,explicacao,versao,entrega_id,autorizacao_id,senha}');
end $$;

-- ---------------------------------------------------------------------------------------------------------
-- 3. O que foi negado
-- ---------------------------------------------------------------------------------------------------------
create table glosas (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  convenio_id uuid not null,
  paciente_id uuid not null,
  producao_id uuid not null,
  motivo text not null check (motivo in ('falta_senha','senha_vencida','carteirinha','dados','fora_do_prazo','papel','nao_cobre','repetido','pagou_menos','outro')),
  texto text check (length(texto) <= 300),
  valor bigint not null check (valor > 0),
  soube_em date not null,
  contesta_ate date,
  situacao text not null default 'aberta' check (situacao in ('aberta','recorrida','recuperada','perdida','cancelada')),
  -- O que a clínica respondeu: é o corpo da carta.
  recurso text check (length(recurso) <= 4000),
  recorreu_em date,
  responde_ate date,
  respondida_em date,
  recuperado bigint not null default 0 check (recuperado >= 0),
  -- O pagamento que veio curto. Vazio, o convênio negou tudo.
  origem_id uuid,
  -- O pagamento que trouxe o dinheiro de volta.
  lancamento_id uuid,
  -- Quando o mês de quem atendeu já estava fechado, a parte dele voltou por aqui.
  ajuste_id uuid,
  criada_por uuid not null,
  criada_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  constraint recuperou_demais check (recuperado <= valor),
  foreign key (clinica_id, convenio_id) references convenios,
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, producao_id) references producao,
  foreign key (clinica_id, origem_id) references lancamentos,
  foreign key (clinica_id, lancamento_id) references lancamentos,
  foreign key (clinica_id, ajuste_id) references repasse_ajustes
);
create index glosas_abertas on glosas (clinica_id, contesta_ate) where situacao in ('aberta','recorrida');
create index glosas_do_convenio on glosas (clinica_id, convenio_id, soube_em);
create index glosas_do_paciente on glosas (clinica_id, paciente_id);
create index glosas_do_pagamento on glosas (clinica_id, lancamento_id) where lancamento_id is not null;
create index glosas_da_origem on glosas (clinica_id, origem_id) where origem_id is not null;
create index glosas_do_ajuste on glosas (clinica_id, ajuste_id) where ajuste_id is not null;
create unique index uma_glosa_viva on glosas (clinica_id, producao_id) where situacao in ('aberta','recorrida');
select proteger('glosas');

-- ---------------------------------------------------------------------------------------------------------
-- 4. O que anda sozinho. Nada daqui escreve no histórico: o passo é de quem encerrou, pagou ou negou, e leva o nome
--    do que a pessoa fez. Na volta, as linhas voltam uma a uma pelo diário, e estes gatilhos ficam quietos.
-- ---------------------------------------------------------------------------------------------------------

-- A visita acabou: nasce o que ela vale. Só quando dá para saber o serviço e quem paga; o resto a tela mostra e pergunta.
create function produz_da_visita(p_clinica uuid, p_visita uuid) returns uuid language plpgsql as $$
<<aqui>>
declare
  c record; servico record; quem uuid; dia date; quanto bigint; novo uuid := id_em_ordem(); a record; pago record;
  cheio bigint; abate bigint := 0; taxa bigint := 0; fuso text;
begin
  if exists (select 1 from producao where clinica_id = p_clinica and compromisso_id = p_visita and situacao <> 'cancelado') then return null; end if;
  select k.fuso into fuso from clinicas k where k.id = p_clinica;
  select v.*, p.convenio as ficha, coalesce(pt.preco, t.preco) as preco_do_tipo, t.nome as tipo_nome, t.fora_do_convenio into c
    from compromissos v join pacientes p on p.clinica_id = v.clinica_id and p.id = v.paciente_id
    join tipos_atendimento t on t.clinica_id = v.clinica_id and t.id = v.tipo_id
    left join profissional_tipos pt on pt.clinica_id = v.clinica_id and pt.tipo_id = v.tipo_id and pt.profissional_id = v.profissional_id
    where v.clinica_id = p_clinica and v.id = p_visita;
  select p.id, p.nome, p.preco into servico from procedimentos p where p.clinica_id = p_clinica and p.id = servico_do_tipo(p_clinica, c.tipo_id);
  if servico.id is null then return null; end if;
  dia := (c.inicio at time zone fuso)::date;
  quem := convenio_da_visita(p_clinica, c.convenio_id, nullif(c.ficha, 'Particular'));

  if quem is not null then
    if c.fora_do_convenio then return null; end if;
    quanto := coalesce(preco_do_convenio(p_clinica, quem, servico.id, dia), servico.preco);
    -- A sessão sai da autorização que vence antes, e só da que é deste serviço.
    select x.* into a from autorizacoes x
      where x.clinica_id = p_clinica and x.paciente_id = c.paciente_id and x.convenio_id = quem and x.situacao = 'autorizada'
        and (x.vence_em is null or x.vence_em >= dia) and (x.sessoes is null or x.usadas < x.sessoes)
        and (x.procedimento_id = servico.id or x.procedimento_id is null
             and (position(sem_acento(servico.nome) in sem_acento(x.descricao)) > 0 or position(sem_acento(c.tipo_nome) in sem_acento(x.descricao)) > 0))
      order by x.procedimento_id is null, x.vence_em nulls last, x.pedida_em, x.id limit 1 for update;
    if a.id is not null then
      update autorizacoes set usadas = usadas + 1, situacao = case when usadas + 1 >= sessoes then 'usada' else situacao end, versao = versao + 1
        where clinica_id = p_clinica and id = a.id;
      perform avisa('autorizacao', a.id, a.versao + 1);
    end if;
    insert into producao (clinica_id, id, profissional_id, paciente_id, procedimento_id, convenio_id, compromisso_id, dia, valor, automatica, autorizacao_id, senha)
      values (p_clinica, novo, c.profissional_id, c.paciente_id, servico.id, quem, p_visita, dia, quanto, true, a.id, a.senha);
    perform avisa('producao', novo, 1);
    return novo;
  end if;

  -- Convênio que a clínica não cadastrou: não é particular, e também não dá para cobrar.
  if coalesce(c.ficha, 'Particular') <> 'Particular' then return null; end if;
  quanto := coalesce(c.preco_do_tipo, servico.preco);
  if coalesce(quanto, 0) = 0
     -- Já está pago por outro caminho: o plano da clínica ou o orçamento fechado.
     or exists (select 1 from clube_usos u where u.clinica_id = p_clinica and u.paciente_id = c.paciente_id and u.desfeito_em is null
                and (u.compromisso_id = p_visita or u.dia = aqui.dia))
     or exists (select 1 from orcamentos o where o.clinica_id = p_clinica and o.paciente_id = c.paciente_id and o.situacao = 'fechado'
                and o.respondido_em > now() - interval '12 months'
                and exists (select 1 from lancamentos l where l.clinica_id = p_clinica and l.orcamento_id = o.id and l.situacao <> 'cancelado')) then
    return null;
  end if;
  -- Pagou antes de entrar: a linha já nasce ligada a esse dinheiro, para o balcão não cobrar de novo.
  select l.id, l.situacao, l.dia, l.valor + l.desconto + coalesce(p.cheio, 0) as cheio, l.desconto + coalesce(p.desconto, 0) + coalesce(d.valor, 0) as abate,
         l.taxa + coalesce(p.taxa, 0) as taxa into pago
    from lancamentos l
    left join lateral (select sum(x.valor + x.desconto)::bigint as cheio, sum(x.desconto)::bigint as desconto, sum(x.taxa)::bigint as taxa from lancamentos x
                       where x.clinica_id = p_clinica and x.parte_de = l.id and x.situacao <> 'cancelado') p on true
    left join lateral (select sum(x.valor)::bigint as valor from lancamentos x where x.clinica_id = p_clinica and x.situacao <> 'cancelado'
                       and (x.estorno_de = l.id or x.estorno_de in (select y.id from lancamentos y where y.clinica_id = p_clinica and y.parte_de = l.id))) d on true
    where l.clinica_id = p_clinica and l.compromisso_id = p_visita and l.tipo = 'entrada' and l.situacao <> 'cancelado' and l.convenio_id is null
      and l.estorno_de is null and l.parte_de is null and l.orcamento_id is null
      and not exists (select 1 from producao o where o.clinica_id = p_clinica and o.lancamento_id = l.id and o.situacao <> 'cancelado')
    order by l.situacao = 'confirmado' desc, l.id limit 1;
  if pago.id is not null and pago.abate < pago.cheio then
    cheio := least(quanto, pago.cheio);
    if pago.situacao = 'confirmado' then
      abate := pago.abate * cheio / pago.cheio;
      taxa := least(pago.taxa * cheio / pago.cheio, cheio - abate);
    end if;
    insert into producao (clinica_id, id, profissional_id, paciente_id, procedimento_id, compromisso_id, dia, valor, desconto, abatido, desconto_nome, taxa,
                          lancamento_id, situacao, recebido_em, automatica)
      values (p_clinica, novo, c.profissional_id, c.paciente_id, servico.id, p_visita, dia, cheio, abate, abate,
              case when abate > 0 then 'Abatido no pagamento' end, taxa, pago.id,
              case pago.situacao when 'confirmado' then 'recebido' else 'aguarda' end, case pago.situacao when 'confirmado' then pago.dia end, true);
  elsif c.preco_do_tipo > 0 then
    insert into producao (clinica_id, id, profissional_id, paciente_id, procedimento_id, compromisso_id, dia, valor, automatica)
      values (p_clinica, novo, c.profissional_id, c.paciente_id, servico.id, p_visita, dia, quanto, true);
  else
    -- Tipo sem preço e nada pago: a clínica não disse que cobra, e ninguém fica devendo por palpite.
    return null;
  end if;
  perform avisa('producao', novo, 1);
  return novo;
end $$;

-- A visita não aconteceu: a linha que nasceu dela sai, se ninguém a levou adiante.
create function recolhe_da_visita(p_clinica uuid, p_visita uuid, p_porque text) returns void language plpgsql as $$
declare x record;
begin
  for x in update producao set situacao = 'cancelado', explicacao = p_porque, versao = versao + 1
      where clinica_id = p_clinica and compromisso_id = p_visita and automatica and situacao = 'aguarda' and lancamento_id is null
        and entrega_id is null and fechamento_id is null returning id, versao loop
    perform avisa('producao', x.id, x.versao);
  end loop;
end $$;

create function visita_vira_producao() returns trigger language plpgsql as $$
begin
  if new.situacao = 'finalizado' then
    perform produz_da_visita(new.clinica_id, new.id);
  else
    perform recolhe_da_visita(new.clinica_id, new.id, 'O atendimento foi reaberto');
  end if;
  return null;
end $$;
create trigger vira_producao after update of situacao on compromissos for each row
  when ((old.situacao = 'finalizado') <> (new.situacao = 'finalizado') and not desfazendo() and not juntando()) execute function visita_vira_producao();

create function engano_recolhe_producao() returns trigger language plpgsql as $$
begin
  perform recolhe_da_visita(new.clinica_id, new.compromisso_id, 'O atendimento foi marcado como engano');
  return null;
end $$;
create trigger recolhe_producao after update of enganado_em on atendimentos for each row
  when (old.enganado_em is null and new.enganado_em is not null and new.compromisso_id is not null and not desfazendo() and not juntando())
  execute function engano_recolhe_producao();

-- Cancelou o pagamento que tinha recuperado uma glosa: a linha volta a ser glosa, e não uma conta à espera.
create function volta_a_ser_glosa() returns trigger language plpgsql as $$
begin
  if exists (select 1 from glosas g where g.clinica_id = new.clinica_id and g.producao_id = new.id and g.situacao = 'recuperada'
               and g.origem_id is null and g.lancamento_id = old.lancamento_id) then
    new.situacao := 'glosa';
  end if;
  return new;
end $$;
create trigger antes_volta_a_ser_glosa before update of situacao on producao for each row
  when (old.situacao = 'recebido' and new.situacao = 'aguarda' and not desfazendo() and not juntando()) execute function volta_a_ser_glosa();

-- O que a linha vira, a glosa e a sessão acompanham.
create function producao_andou() returns trigger language plpgsql as $$
declare k record;
begin
  if new.situacao = 'cancelado' then
    update glosas set situacao = 'cancelada', versao = versao + 1
      where clinica_id = new.clinica_id and producao_id = new.id and situacao in ('aberta','recorrida');
    if new.autorizacao_id is not null then
      update autorizacoes set usadas = usadas - 1, situacao = case when situacao = 'usada' then 'autorizada' else situacao end, versao = versao + 1
        where clinica_id = new.clinica_id and id = new.autorizacao_id and usadas > 0;
      update producao set autorizacao_id = null, senha = null where clinica_id = new.clinica_id and id = new.id;
    end if;
    return null;
  end if;
  if new.convenio_id is null then return null; end if;
  if new.situacao = 'glosa' then
    if old.situacao = 'recebido' then
      update glosas set situacao = case when recorreu_em is null then 'aberta' else 'recorrida' end, recuperado = 0, lancamento_id = null, respondida_em = null, versao = versao + 1
        where clinica_id = new.clinica_id and producao_id = new.id and situacao = 'recuperada' and origem_id is null and lancamento_id = old.lancamento_id;
    end if;
    -- Marcada na própria linha, sem passar pela fila: entra nela com o que a pessoa escreveu.
    if new.valor > 0 and not exists (select 1 from glosas where clinica_id = new.clinica_id and producao_id = new.id and situacao in ('aberta','recorrida','perdida') and origem_id is null) then
      select v.*, (now() at time zone k2.fuso)::date as hoje into k from convenios v join clinicas k2 on k2.id = v.clinica_id where v.clinica_id = new.clinica_id and v.id = new.convenio_id;
      insert into glosas (clinica_id, id, convenio_id, paciente_id, producao_id, motivo, texto, valor, soube_em, contesta_ate, criada_por)
        select new.clinica_id, id_em_ordem(), new.convenio_id, new.paciente_id, new.id, 'outro', new.explicacao, new.valor, k.hoje,
               prazo_de(new.clinica_id, k.hoje, k.contestar_em, k.dias_uteis, k.cai_no_util), current_setting('app.quem', true)::uuid
        where nullif(current_setting('app.quem', true), '') is not null;
    end if;
  elsif new.situacao = 'recebido' then
    update glosas set situacao = 'recuperada', recuperado = least(valor, new.valor - new.abatido), lancamento_id = new.lancamento_id, respondida_em = new.recebido_em, versao = versao + 1
      where clinica_id = new.clinica_id and producao_id = new.id and situacao in ('aberta','recorrida','perdida') and origem_id is null;
  elsif old.situacao = 'glosa' then
    update glosas set situacao = 'cancelada', versao = versao + 1
      where clinica_id = new.clinica_id and producao_id = new.id and situacao in ('aberta','recorrida','perdida') and origem_id is null;
  elsif old.situacao = 'recebido' then
    -- O pagamento curto não vale mais: a diferença dele também não.
    update glosas set situacao = 'cancelada', versao = versao + 1
      where clinica_id = new.clinica_id and producao_id = new.id and situacao in ('aberta','recorrida','perdida') and origem_id = old.lancamento_id;
  end if;
  return null;
end $$;
create trigger convenio_anda after update of situacao on producao for each row
  when (old.situacao <> new.situacao and not desfazendo() and not juntando()) execute function producao_andou();

-- O dinheiro recuperado de um pagamento curto foi cancelado no caixa.
create function recuperado_sai() returns trigger language plpgsql as $$
declare g record;
begin
  for g in select x.*, p.fechamento_id from glosas x join producao p on p.clinica_id = x.clinica_id and p.id = x.producao_id
           where x.clinica_id = new.clinica_id and x.lancamento_id = new.id and x.origem_id is not null and x.situacao = 'recuperada' loop
    if g.ajuste_id is not null then
      perform set_config('app.corrige', 'sim', true);
      update repasse_ajustes set desfeito_em = now(), desfeito_por = new.cancelado_por where clinica_id = new.clinica_id and id = g.ajuste_id and desfeito_em is null;
      perform set_config('app.corrige', '', true);
    elsif g.fechamento_id is null then
      update producao set desconto = desconto + g.recuperado, abatido = abatido + g.recuperado, desconto_nome = coalesce(desconto_nome, 'Abatido no pagamento'), versao = versao + 1
        where clinica_id = new.clinica_id and id = g.producao_id and situacao = 'recebido' and desconto + taxa + g.recuperado <= valor;
    end if;
    update glosas set situacao = case when recorreu_em is null then 'aberta' else 'recorrida' end, recuperado = 0, lancamento_id = null, ajuste_id = null, respondida_em = null, versao = versao + 1
      where clinica_id = new.clinica_id and id = g.id;
  end loop;
  return null;
end $$;
create trigger recuperado_sai after update of situacao on lancamentos for each row
  when (old.situacao = 'confirmado' and new.situacao = 'cancelado' and not desfazendo() and not juntando()) execute function recuperado_sai();

-- ---------------------------------------------------------------------------------------------------------
-- 5. A volta, a história e a junção de fichas
-- ---------------------------------------------------------------------------------------------------------
select captura('convenio_servicos', '{convenio_id,procedimento_id}');
select captura('convenio_precos');
select captura('convenio_entregas');
select captura('glosas', p_evento => 'glosa');

do $$
declare f text;
begin
  select string_agg(format('(%L, %L, %L)', tabela, chave, regra), ', ' order by tabela collate "C") into f
    from (select * from tabelas_do_paciente() union all values ('glosas', 'id', 'muda')) x;
  execute 'create or replace function tabelas_do_paciente() returns table (tabela text, chave text, regra text) language sql immutable as $l$ values ' || f || ' $l$';

  f := pg_get_functiondef('alvo_do_historico(text, uuid)'::regprocedure);
  execute regexp_replace(f, 'case p_alvo', $r$case p_alvo
    when 'glosa' then (select paciente_id from glosas where clinica_id = clinica_atual() and id = p_id)$r$, 1, 2);

  f := pg_get_functiondef('coisas_da_pessoa(uuid)'::regprocedure);
  execute regexp_replace(f, 'select p_paciente', $r$select p_paciente
  union all select id from glosas where clinica_id = clinica_atual() and paciente_id = p_paciente$r$);
end $$;
select tabela_de_paciente('glosas');
