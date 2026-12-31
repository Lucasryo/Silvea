-- no-transaction
-- A última leitura do aparelho até uma hora. `vig_leituras_do_turno` não serve: a correção guarda o dia da leitura errada, e a hora
-- em que foi feita.
create index concurrently vig_leituras_por_hora on vig_leituras (clinica_id, aparelho_id, quando desc, id desc);
