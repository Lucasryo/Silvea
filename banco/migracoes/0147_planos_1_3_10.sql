-- Quantas pessoas cabem em cada plano, como o site mostra: 1, 3 e 10. Conta toda pessoa com acesso, e a recepção também.
-- Só muda onde ainda está o número com que o plano nasceu; plano já mexido no painel fica como a Silvea deixou.
-- `usuarios_ate` vai junto, pelo gatilho da 0073. Clínica que hoje tem mais gente não perde ninguém: só não entra mais um.
-- O mesmo número está em `web/src/vitrine/no-site.json`, e um teste confere os dois.
update planos p set limites = p.limites || jsonb_build_object('pessoas', s.ate), versao = p.versao + 1
from (values ('essencial', 5, 1), ('clinica', 25, 3), ('rede', null, 10)) s(id, antes, ate)
where p.id = s.id and p.usuarios_ate is not distinct from s.antes;
