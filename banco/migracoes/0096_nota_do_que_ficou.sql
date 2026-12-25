-- A nota é do dinheiro que ficou. Antes a conta era com o valor cheio do pagamento: depois de devolver uma parte, a nota
-- certa não saía e a do valor cheio saía. A função é a mesma da 0046, só esta conta mudou.
create or replace function nota_anda() returns trigger language plpgsql security definer set search_path = public, pg_temp as $$
declare
  livres text[] := '{situacao,versao,enviando_em,incerta,tentar_em,tentativas,paciente_id,chave,numero_nfse,emitida_em,recusa_codigo,recusa_texto,cancelada_em,cancelada_motivo,ambiente,serie,numero}';
begin
  if new.situacao <> old.situacao and (old.situacao, new.situacao) not in (values
      ('rascunho','na_fila'), ('rascunho','cancelada'), ('na_fila','rascunho'), ('na_fila','emitida'), ('na_fila','recusada'),
      ('na_fila','cancelada'), ('recusada','na_fila'), ('recusada','rascunho'), ('recusada','cancelada'),
      ('emitida','cancelada'), ('emitida','substituida'))
     -- Rascunho jogado fora volta. Nota que o governo cancelou, não.
     and not (old.situacao = 'cancelada' and old.chave is null and new.situacao in ('rascunho','recusada')) then
    raise exception 'a nota não faz esse caminho' using errcode = 'restrict_violation', constraint = 'nota_anda';
  end if;
  if old.numero is not null and (new.ambiente, new.serie, new.numero) is distinct from (old.ambiente, old.serie, old.numero)
     or old.chave is not null and new.chave is distinct from old.chave
     or old.situacao not in ('rascunho','recusada') and (to_jsonb(new) - livres) is distinct from (to_jsonb(old) - livres) then
    raise exception 'nota que saiu não muda' using errcode = 'restrict_violation', constraint = 'nota_fixa';
  end if;
  -- Ninguém tira da fila o que pode já ter chegado ao governo. Só a resposta dele resolve.
  if old.incerta and old.situacao = 'na_fila' and new.situacao in ('rascunho','cancelada') then
    raise exception 'a nota está saindo agora' using errcode = 'restrict_violation', constraint = 'nota_saindo';
  end if;
  if new.situacao = 'na_fila' and old.situacao <> 'na_fila' then
    -- Quem põe na fila monta o arquivo na mesma hora, e marca a hora. Voltar um passo não monta arquivo.
    if new.tentar_em is null or new.tentar_em is not distinct from old.tentar_em then
      raise exception 'nota vai para a fila com o arquivo novo' using errcode = 'restrict_violation', constraint = 'nota_anda';
    end if;
    -- Enquanto era rascunho o pagamento estava solto. Agora ele precisa estar como a nota diz, e fica preso.
    perform 1 from lancamentos x join nota_lancamentos l on l.clinica_id = x.clinica_id and l.lancamento_id = x.id
      where l.clinica_id = new.clinica_id and l.nota_id = new.id order by x.id for update of x;
    if exists (select 1 from nota_lancamentos l join lancamentos x on x.clinica_id = l.clinica_id and x.id = l.lancamento_id
               where l.clinica_id = new.clinica_id and l.nota_id = new.id
                 and (x.situacao <> 'confirmado' or l.valor <> x.valor - (select coalesce(sum(d.valor), 0) from lancamentos d
                   where d.clinica_id = x.clinica_id and d.estorno_de = x.id and d.situacao <> 'cancelado'))) then
      raise exception 'o pagamento mudou' using errcode = 'restrict_violation', constraint = 'pagamento_mudou';
    end if;
  end if;
  if new.situacao = 'na_fila' and new.numero is null then
    select c.ambiente, c.serie into new.ambiente, new.serie from nota_config c where c.clinica_id = new.clinica_id;
    new.numero := proximo_numero(new.clinica_id, 'nota:' || new.ambiente || ':' || new.serie);
  end if;
  return new;
end $$;
