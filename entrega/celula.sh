#!/usr/bin/env bash
# Leva uma clínica para o sistema só dela (a célula): mesmo programa, outra máquina, outro banco. Veja LEIAME.md.
#   celula.sh tira <endereço curto>          no sistema geral. Escreve na saída a clínica inteira, e não muda nada aqui.
#   celula.sh poe <endereço completo>        na célula. Lê da entrada, confere tabela por tabela e só então grava.
# De uma vez, sem arquivo parado no caminho:
#   sudo ./celula.sh tira lumiar | ssh celula 'cd /opt/silvea && sudo ./celula.sh poe lumiar.exemplo.com.br'
# Lê SILVEA_BANCO_DONO ou usa o Postgres do compose.
set -euo pipefail
[ -z "${SILVEA_BANCO_DONO:-}" ] || SEM_ENV=1
. "$(dirname "$0")/comum.sh"
no() { if [ -n "${SILVEA_BANCO_DONO:-}" ]; then psql "$SILVEA_BANCO_DONO" -qAtX -v ON_ERROR_STOP=1 "$@"; else na_principal; no_banco "$@"; fi; }

tira() {
  [[ ${1:-} =~ ^[a-z0-9-]+$ ]] || para "diga o endereço curto da clínica, como lumiar"
  [ ! -t 1 ] || para "isto é o prontuário inteiro da clínica: mande direto para a célula, como no começo deste arquivo"
  no -v slug="$1" <<'SQL'
begin isolation level repeatable read read only;
set local timezone = 'UTC'; set local datestyle = 'ISO'; set local intervalstyle = 'postgres';
select (select id from clinicas where slug = :'slug') as c \gset
\if :{?c}
\else
  do $$ begin raise exception 'não há clínica com este endereço'; end $$;
\endif
-- O que é da clínica e a linha dela. O que é do painel da Silvea e da abertura fica: não é da clínica.
\set lista '(select c.relname as t, case when c.relname = $$clinicas$$ then $$id$$ else $$clinica_id$$ end as k, (select string_agg(quote_ident(a.attname), $$, $$ order by a.attnum) from pg_attribute a where a.attrelid = c.oid and a.attnum > 0 and not a.attisdropped and a.attgenerated = $$$$) as cols from pg_class c where c.relnamespace = $$public$$::regnamespace and c.relkind = $$r$$ and c.relname not like all (array[$$plataforma%$$, $$abertura%$$]) and (c.relname = $$clinicas$$ or exists (select from pg_attribute a where a.attrelid = c.oid and a.attname = $$clinica_id$$ and not a.attisdropped))) l'
select format($$begin;
set local session_replication_role = replica; set local timezone = 'UTC'; set local datestyle = 'ISO'; set local intervalstyle = 'postgres';
do $q$ begin
  if (select string_agg(version::text, ',' order by version) from _sqlx_migrations) <> %L then raise exception 'os dois sistemas estão em versões diferentes: deixe a célula na mesma versão antes'; end if;
  if exists (select from clinicas where id = %L or slug = %L) then raise exception 'esta clínica já está aqui'; end if;
end $q$;
create temp table plano (like planos) on commit drop;
copy plano from stdin;$$, (select string_agg(version::text, ',' order by version) from _sqlx_migrations), :'c', :'slug');
select format('copy (select * from planos where id in (select plano_id from contratos where clinica_id = %L)) to stdout', :'c') \gexec
select '\.' || chr(10) || 'insert into planos select * from plano on conflict do nothing;';
select format('select %L', format('copy %I (%s) from stdin;', t, cols)), format('copy (select %s from %I where %I = %L) to stdout', cols, t, k, :'c'), format('select %L', '\.') from :lista order by t \gexec
-- Cada tabela é conferida do outro lado, linha por linha, contra a conta feita aqui na mesma foto.
\set conta 'count(*) || md5(coalesce(string_agg(md5(x::text), $$$$ order by md5(x::text)), $$$$))'
select format('select format(%L, %s) from %I x where %I = %L',
  format('do $q$ begin if (select %s from %I x where %I = %L) <> %%L then raise exception ''a tabela %s não chegou inteira''; end if; end $q$;', :'conta', t, k, :'c', t),
  :'conta', t, k, :'c') from :lista order by t \gexec
-- Contador de linha segue de onde a tabela parou.
select format('select setval(%L, greatest((select max(%I) from %I), 1)) \g /dev/null', d.objid::regclass, a.attname, l.t)
from :lista join pg_depend d on d.refobjid = l.t::regclass and d.classid = 'pg_class'::regclass and d.deptype in ('a', 'i')
join pg_class q on q.oid = d.objid and q.relkind = 'S' join pg_attribute a on a.attrelid = d.refobjid and a.attnum = d.refobjsubid;
select format('update clinicas set dominio = :%L where id = %L;', 'dominio', :'c');
select '-- inteira';
SQL
}

poe_aqui() {
  [[ ${1:-} =~ ^[a-z0-9.-]+\.[a-z]+$ ]] || para "diga o endereço completo que a clínica já usa, como lumiar.exemplo.com.br"
  # O começo e o fim precisam ter chegado: ligação que cai no meio desfaz tudo, porque só o fim manda gravar.
  { awk '{ print; ultima = $0 } END { exit ultima != "-- inteira" }' && echo 'commit;'; } | no -v dominio="$1" >/dev/null ||
    para "não chegou inteira, e nada foi gravado aqui"
  diz "A clínica está aqui, conferida tabela por tabela, e atende em https://$1 quando o DNS apontar."
}

case ${1:-} in tira) tira "${2:-}" ;; poe) poe_aqui "${2:-}" ;; *) para "diga tira ou poe. Veja o começo deste arquivo." ;; esac
