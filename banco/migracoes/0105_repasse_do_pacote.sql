-- Quem atende recebe pelo que fez, também quando a pessoa pagou de outro jeito: em pacote ou em parcelas.
--
-- 1. A sessão de pacote gera linha de repasse, pelo preço do pacote repartido pelas sessões. Ela se liga à parcela que
--    paga aquela sessão, e o repasse por percentual espera essa parcela entrar.
-- 2. A conta que virou parcelas reparte o atendimento por elas. `parte_de` diz de qual linha saiu a parte: é um atendimento
--    só, e nenhum relatório conta dois.
-- 3. Visita que já foi cobrada avulsa, ou que o plano da clínica cobre, não gasta sessão do pacote.
alter table producao add column pacote_uso_id uuid, add column parte_de uuid,
  add foreign key (clinica_id, pacote_uso_id) references pacote_usos (clinica_id, id),
  add foreign key (clinica_id, parte_de) references producao (clinica_id, id);
create index producao_do_uso on producao (clinica_id, pacote_uso_id) where pacote_uso_id is not null;
create index producao_em_partes on producao (clinica_id, parte_de) where parte_de is not null;
-- O pacote pago antes da Silvea não tem lançamento, e a sessão dele já está paga.
alter table producao drop constraint producao_check1,
  add constraint recebido_de_onde check (situacao <> 'recebido' or lancamento_id is not null or pacote_uso_id is not null);

-- Cobrada avulsa ou coberta pelo plano: é o mesmo que `produz_da_visita` olha.
create function paga_sem_pacote(p_clinica uuid, p_visita uuid, p_paciente uuid, p_dia date) returns boolean language sql stable as $$
  select exists (select 1 from lancamentos l where l.clinica_id = p_clinica and l.compromisso_id = p_visita and l.tipo = 'entrada' and l.situacao <> 'cancelado'
                   and l.convenio_id is null and l.estorno_de is null and l.parte_de is null and l.orcamento_id is null and l.pacote_id is null)
      or exists (select 1 from clube_usos u where u.clinica_id = p_clinica and u.paciente_id = p_paciente and u.desfeito_em is null
                   and (u.compromisso_id = p_visita or u.dia = p_dia))
$$;

do $$ declare f text := pg_get_functiondef('pacote_da_baixa()'::regprocedure); de text := 'perform 1 from pacotes t where'; begin
  if position(de in f) = 0 then raise exception 'pacote_da_baixa mudou'; end if;
  execute replace(f, de, 'if paga_sem_pacote(new.clinica_id, new.id, new.paciente_id, hoje) then return null; end if;
  ' || de);
end $$;

-- A linha da sessão. O preço se reparte como na tela do pacote: o centavo que sobra fica nas primeiras.
create function produz_do_pacote(p_clinica uuid, p_uso uuid) returns uuid language plpgsql as $$
declare
  u record; k bigint; ate bigint; quanto bigint; qual uuid; pago record; servico uuid; novo uuid := id_em_ordem();
  abate bigint := 0; taxa bigint := 0; entrou date;
begin
  select x.pacote_id, x.dia, x.compromisso_id, p.total, p.preco, p.antes, p.pago_antes, p.paciente_id, v.profissional_id, v.tipo_id into u
    from pacote_usos x join pacotes p on p.clinica_id = x.clinica_id and p.id = x.pacote_id
    join compromissos v on v.clinica_id = x.clinica_id and v.id = x.compromisso_id
    where x.clinica_id = p_clinica and x.id = p_uso;
  servico := servico_do_tipo(p_clinica, u.tipo_id);
  if servico is null then return null; end if;
  select u.antes + count(*) into k from pacote_usos x where x.clinica_id = p_clinica and x.pacote_id = u.pacote_id and x.vale;
  quanto := u.preco / u.total + case when k <= u.preco % u.total then 1 else 0 end;
  ate := k * (u.preco / u.total) + least(k, u.preco % u.total);
  if ate > u.pago_antes then
    -- A primeira parcela que chega até esta sessão. As que já entraram vêm na frente: é o dinheiro que existe.
    select z.id into qual from (
      select l.id, l.situacao, l.vence_em, l.parcela, sum(l.valor + l.desconto + coalesce(d.cheio, 0)) over (order by l.situacao = 'confirmado' desc, l.vence_em, l.parcela, l.id) as soma
        from lancamentos l left join lateral (select sum(x.valor + x.desconto) as cheio from lancamentos x
          where x.clinica_id = p_clinica and x.parte_de = l.id and x.situacao <> 'cancelado') d on true
        where l.clinica_id = p_clinica and l.pacote_id = u.pacote_id and l.tipo = 'entrada' and l.situacao <> 'cancelado'
          and l.parte_de is null and l.estorno_de is null) z
      where u.pago_antes + z.soma >= ate order by z.soma, z.id limit 1;
  end if;
  if qual is not null then
    -- Alguém pode estar confirmando agora: espera, e lê como ficou.
    perform 1 from lancamentos l where l.clinica_id = p_clinica and l.id = qual for share;
    select l.situacao, l.dia, sum(x.valor + x.desconto)::bigint as cheio, sum(x.taxa)::bigint as taxa,
           sum(x.desconto + coalesce((select sum(d.valor) from lancamentos d where d.clinica_id = p_clinica and d.estorno_de = x.id and d.situacao <> 'cancelado'), 0))::bigint as abate
      into pago from lancamentos l join lancamentos x on x.clinica_id = l.clinica_id and (x.id = l.id or x.parte_de = l.id) and x.situacao <> 'cancelado'
      where l.clinica_id = p_clinica and l.id = qual and l.situacao <> 'cancelado' group by l.situacao, l.dia;
    if pago.situacao is null then
      qual := null;
    else
      if pago.cheio > 0 then abate := least(pago.abate * quanto / pago.cheio, quanto); end if;
      if pago.situacao = 'confirmado' then
        entrou := pago.dia;
        if pago.cheio > 0 then taxa := least(pago.taxa * quanto / pago.cheio, quanto - abate); end if;
      end if;
    end if;
  elsif ate <= u.pago_antes then
    entrou := u.dia;
  end if;
  insert into producao (clinica_id, id, profissional_id, paciente_id, procedimento_id, compromisso_id, dia, valor, desconto, abatido, desconto_nome, taxa,
                        lancamento_id, situacao, recebido_em, automatica, pacote_uso_id)
    values (p_clinica, novo, u.profissional_id, u.paciente_id, servico, u.compromisso_id, u.dia, quanto, abate, abate,
            case when abate > 0 then 'Abatido no pagamento' end, taxa, qual,
            case when entrou is null then 'aguarda' else 'recebido' end, entrou, true, p_uso);
  perform avisa('producao', novo, 1);
  return novo;
end $$;

do $$ declare
  f text := pg_get_functiondef('produz_da_visita(uuid,uuid)'::regprocedure);
  de text := 'if exists (select 1 from pacote_usos u where u.clinica_id = p_clinica and u.compromisso_id = p_visita and u.vale) then return null; end if;';
begin
  if position(de in f) = 0 then raise exception 'produz_da_visita mudou'; end if;
  execute replace(f, de, 'select u.id into quem from pacote_usos u where u.clinica_id = p_clinica and u.compromisso_id = p_visita and u.vale limit 1;
  if quem is not null then return produz_do_pacote(p_clinica, quem); end if;');
end $$;

-- A sessão voltou para o saldo: a linha dela sai junto. A que já foi repassada em mês fechado fica como está.
create function uso_leva_producao() returns trigger language plpgsql as $$
declare x record;
begin
  for x in update producao set situacao = 'cancelado', recebido_em = null, taxa = 0, lancamento_id = null, explicacao = 'A sessão voltou para o pacote', versao = versao + 1
      where clinica_id = new.clinica_id and pacote_uso_id = new.id and situacao <> 'cancelado' and fechamento_id is null returning id, versao loop
    perform avisa('producao', x.id, x.versao);
  end loop;
  return null;
end $$;
create trigger leva_producao after update of vale on pacote_usos for each row
  when (old.vale and not new.vale and not desfazendo() and not juntando()) execute function uso_leva_producao();

-- Reabriu o atendimento: as partes que voltaram a esperar saem junto com a primeira.
do $$ declare f text := pg_get_functiondef('recolhe_da_visita(uuid,uuid,text)'::regprocedure); de text := 'and automatica and'; begin
  if position(de in f) = 0 then raise exception 'recolhe_da_visita mudou'; end if;
  execute replace(f, de, 'and (automatica or parte_de is not null) and');
end $$;
