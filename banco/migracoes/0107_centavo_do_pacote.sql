-- O preço do pacote se reparte pelas sessões, e o centavo que sobra fica nas primeiras. Reabrir um atendimento e
-- finalizar de novo põe a sessão no fim da fila: a linha dela saía sem o centavo que tinha, e a soma ficava menor que
-- o preço. Agora o centavo é de quem ainda não o recebeu: conta quantas linhas já o levaram, e não a ordem da sessão.
do $$ declare
  f text := pg_get_functiondef('produz_do_pacote(uuid,uuid)'::regprocedure);
  de text := 'quanto := u.preco / u.total + case when k <= u.preco % u.total then 1 else 0 end;';
begin
  if position(de in f) = 0 then raise exception 'produz_do_pacote mudou'; end if;
  execute replace(f, de, 'quanto := u.preco / u.total + case when least(u.antes, u.preco % u.total) + (
      select count(*) from (select 1 from producao o join pacote_usos x on x.clinica_id = o.clinica_id and x.id = o.pacote_uso_id
        where x.clinica_id = p_clinica and x.pacote_id = u.pacote_id and o.situacao <> ''cancelado''
        group by x.id having sum(o.valor) > u.preco / u.total) c) < u.preco % u.total then 1 else 0 end;');
end $$;
