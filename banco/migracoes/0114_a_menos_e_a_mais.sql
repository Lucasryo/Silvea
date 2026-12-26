-- Quem paga pelo código pode mudar o valor no aplicativo do banco. Pagou a menos: o que entrou fecha, e o que falta fica
-- numa conta aberta, ligada a ela. Pagou a mais: a conta fecha, e o que sobrou fica de crédito da pessoa.
alter table lancamentos
  -- O que faltou daquela conta.
  add column resto_de uuid,
  -- Dinheiro que entrou a mais naquela conta e ainda não pagou nada. Usado, encolhe; usado inteiro, sai.
  add column credito_de uuid,
  add foreign key (clinica_id, resto_de) references lancamentos,
  add foreign key (clinica_id, credito_de) references lancamentos;
create index lancamentos_do_resto on lancamentos (clinica_id, resto_de) where resto_de is not null;
create index lancamentos_de_credito on lancamentos (clinica_id, paciente_id) where credito_de is not null and situacao = 'confirmado';

-- Quanto a pessoa tem na clínica, já sem o que voltou para ela.
create function credito_da_pessoa(p_paciente uuid) returns bigint language sql stable as $$
  select coalesce(sum(l.valor - (select coalesce(sum(d.valor), 0) from lancamentos d
      where d.clinica_id = l.clinica_id and d.estorno_de = l.id and d.situacao <> 'cancelado')), 0)::bigint
    from lancamentos l where l.clinica_id = clinica_atual() and l.paciente_id = p_paciente and l.credito_de is not null and l.situacao = 'confirmado'
$$;

-- Uma linha automática por visita, sem contar as partes dela.
drop index uma_automatica_por_visita;
create unique index uma_automatica_por_visita on producao (clinica_id, compromisso_id) where automatica and situacao <> 'cancelado' and parte_de is null;

-- Pagou a menos antes de ser atendida: o atendimento se reparte pelas duas contas, como na que virou parcelas.
do $$ declare
  f text := pg_get_functiondef('produz_da_visita(uuid,uuid)'::regprocedure);
  de text := '  elsif c.preco_do_tipo > 0 then
    insert into producao'; begin
  if position(de in f) = 0 then raise exception 'produz_da_visita mudou'; end if;
  execute replace(f, de, '    for pago in with recursive r as (select l.id from lancamentos l where l.clinica_id = p_clinica and l.resto_de = pago.id
                    union all select l.id from r join lancamentos l on l.clinica_id = p_clinica and l.resto_de = r.id)
        select l.id, l.situacao, l.dia, l.valor + l.desconto as cheio, l.desconto as abate, l.taxa from r join lancamentos l on l.clinica_id = p_clinica and l.id = r.id
          where l.situacao <> ''cancelado'' and not exists (select 1 from producao o where o.clinica_id = p_clinica and o.lancamento_id = l.id and o.situacao <> ''cancelado'')
          order by l.id loop
      exit when cheio >= quanto;
      abate := least(pago.cheio, quanto - cheio);
      cheio := cheio + abate;
      insert into producao (clinica_id, id, profissional_id, paciente_id, procedimento_id, compromisso_id, dia, valor, desconto, abatido, desconto_nome, taxa,
                            lancamento_id, situacao, recebido_em, automatica, parte_de)
        values (p_clinica, id_em_ordem(), c.profissional_id, c.paciente_id, servico.id, p_visita, dia, abate, pago.abate * abate / pago.cheio, pago.abate * abate / pago.cheio,
                case when pago.abate > 0 then ''Abatido no pagamento'' end, case pago.situacao when ''confirmado'' then pago.taxa * abate / pago.cheio else 0 end, pago.id,
                case pago.situacao when ''confirmado'' then ''recebido'' else ''aguarda'' end, case pago.situacao when ''confirmado'' then pago.dia end, true, novo);
    end loop;
' || de);
end $$;
