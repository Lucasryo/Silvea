-- Há banco que aceita a cobrança e só entrega o código depois. Ela fica em `nasce`, já com o número do banco, e a Silvea
-- volta a perguntar. Conta que fecha nesse meio tempo também cancela a cobrança lá.
create index pix_codigos_nascendo on pix_codigos (clinica_id, proxima_em) where situacao = 'nasce' and numero is not null;

create or replace function pix_codigo_sobrou() returns trigger language plpgsql as $$
begin
  update pix_codigos set proxima_em = now()
    where lancamento_id = new.id and (situacao = 'aberto' or (situacao = 'nasce' and numero is not null));
  if found then
    -- Quem já está com a linha da ligação na mão não faz o caixa esperar.
    update pix_banco set proxima_em = least(proxima_em, now())
      where clinica_id = (select b.clinica_id from pix_banco b where b.clinica_id = new.clinica_id for update skip locked);
  end if;
  return null;
end $$;
