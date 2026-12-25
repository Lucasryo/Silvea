-- O Pix que entrou no caixa pelo extrato não sabe de quem é: nasce sem paciente. Quando o balcão recebe a visita, este
-- dinheiro é o dela, e lançar outro contaria duas vezes. O lançamento fechado continua sem mudar de valor, de dia nem de
-- forma: só ganha o paciente e a visita, uma vez, e só se estava sem dono.
do $$ declare
  f text := pg_get_functiondef('lancamento_fixo()'::regprocedure);
  de text := 'if old.situacao = ''confirmado'' then';
begin
  if position(de in f) = 0 then raise exception 'lancamento_fixo mudou'; end if;
  execute replace(f, de, de || '
    if old.paciente_id is null and old.convenio_id is null and old.compromisso_id is null and new.paciente_id is not null
       and to_jsonb(new) - ''{paciente_id,compromisso_id,versao}''::text[] = to_jsonb(old) - ''{paciente_id,compromisso_id,versao}''::text[]
       and exists (select 1 from extrato_fechadas f where f.clinica_id = old.clinica_id and f.lancamento_id = old.id and f.vale and f.nasceu) then return new; end if;');
end $$;
