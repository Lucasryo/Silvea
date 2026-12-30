-- Sem teste grátis (pedido do cliente em 30/12/2026): quem abre a clínica pelo site paga antes de usar. Ela nasce só para
-- leitura, com o primeiro pagamento por fazer, e o próprio pagamento a solta, pelo mesmo caminho de quem pagou o atraso.
-- Dias grátis continuam existindo só no convite, quando alguém da Silvea combina.
alter table contratos add column a_pagar boolean not null default false;

-- Saiu de só para leitura, por pagamento ou pela mão de alguém: não falta mais o primeiro pagamento.
create function contrato_ja_entrou() returns trigger language plpgsql set search_path = public, pg_temp as $$
begin
  new.a_pagar := false;
  return new;
end $$;
create trigger ja_entrou before insert or update of situacao, a_pagar on contratos for each row
  when (new.a_pagar and new.situacao <> 'suspensa') execute function contrato_ja_entrou();

-- Zero é pagar antes de entrar. Nulo, no convite, continua sendo entrar com a cobrança combinada à parte.
alter table abertura_porta drop constraint abertura_porta_teste_dias_check,
  add constraint abertura_porta_teste_dias_check check (teste_dias between 0 and 90),
  alter column teste_dias set default 0;
update abertura_porta set teste_dias = 0;
alter table abertura_convites drop constraint abertura_convites_teste_dias_check,
  add constraint abertura_convites_teste_dias_check check (teste_dias between 0 and 90);
