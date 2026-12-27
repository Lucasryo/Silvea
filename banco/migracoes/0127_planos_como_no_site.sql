-- O que cada plano leva, igual ao que o site mostra em Planos. Era tudo em todos: quem contratasse o menor receberia
-- o maior. Só entra onde ninguém escolheu ainda; plano já mexido no painel fica como a Silvea deixou.
-- A mesma lista está em `web/src/vitrine/no-site.json`, e um teste confere as duas.
update planos p set fora = s.fora, versao = p.versao + 1
from (values
  ('essencial', '{agendamento_online,api,assinar_lote,campanhas,consulta_falada,ia_escrita,ia_ligada,ia_numeros,margem,pasta_contador,pix_automatico,previsao_caixa,repasses,rotinas}'::text[]),
  ('clinica', '{api,consulta_falada,ia_ligada,margem}'::text[])) s(id, fora)
where p.id = s.id and p.fora = '{}';
