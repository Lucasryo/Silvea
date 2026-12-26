-- O serviço tem especialidade, e cada horário diz quem paga.
--
-- 1. "Consulta de gastro" e "Consulta de cardiologia" são serviços diferentes, com quem faz e preço próprios. A
--    especialidade é a mesma palavra da ficha do profissional, e serve para agrupar e para achar.
alter table tipos_atendimento add especialidade text check (length(especialidade) between 2 and 80);

-- 2. Sem convênio escolhido, vale o da ficha. Faltava poder dizer que desta vez a pessoa paga do bolso dela.
alter table compromissos add particular boolean not null default false,
  add constraint um_pagador_so check (not (particular and convenio_id is not null));

-- O atendimento feito segue a mesma escolha: particular desta vez não vira conta de convênio.
do $$ declare
  f text := pg_get_functiondef('produz_da_visita(uuid,uuid)'::regprocedure);
  n text := regexp_replace(f, '(quem := convenio_da_visita\([^;]+;)', 'if not c.particular then \1 end if;');
  fora text := 'if coalesce(c.ficha, ''Particular'') <> ''Particular'' then return null; end if;'; begin
  if n = f or position(fora in n) = 0 then raise exception 'produz_da_visita mudou'; end if;
  execute replace(n, fora, 'if not c.particular and coalesce(c.ficha, ''Particular'') <> ''Particular'' then return null; end if;');
end $$;
