-- A cópia avulsa volta. O Postgres restaura com o caminho de busca vazio, e estas duas, que são travas de `planos` e
-- `limites_clinica`, chamam outras funções da casa: sem dizer onde procurar, a volta parava na primeira linha com limite.
alter function tetos_certos(jsonb) set search_path = public, pg_temp;
alter function excecoes_certas(jsonb) set search_path = public, pg_temp;
