-- O painel manda no site: quais planos aparecem, em que ordem, qual leva o destaque e o que se diz de cada um. Até aqui os
-- três estavam escritos no programa. Plano que sai do site não se compra mais, e quem já está nele continua nele.
alter table planos
  add column no_site boolean not null default false,
  add column ordem smallint not null default 100 check (ordem between 1 and 100),
  add column destaque boolean not null default false,
  -- Para quem é, e o que resolve. Nulo, o site escreve uma frase pelo tamanho.
  add column para text check (length(para) between 3 and 90),
  add column resolve text check (length(resolve) between 3 and 120),
  add constraint destaque_no_site check (no_site or not destaque);
grant update (no_site, ordem, destaque, para, resolve) on planos to silvea_plataforma;

-- As frases que o site já dizia. As mesmas estão em `web/src/vitrine/no-site.json`, e um teste confere.
update planos p set no_site = true, ordem = s.ordem, destaque = s.destaque, para = s.para, resolve = s.resolve
from (values
  ('essencial', 1, false, 'Para quem atende e cuida de tudo sozinho.', 'Agenda, consulta, papel e dinheiro saem do caderno e ficam num lugar só.'),
  ('clinica', 2, true, 'Para a equipe pequena. A recepção também conta.', 'Ninguém mais confere Pix na mão nem fecha repasse em planilha.'),
  ('rede', 3, false, 'Para a casa com mais gente: quem atende, recepção, financeiro e gerência.', 'Você vê quanto cada procedimento deixa e liga a Silvea ao que já usa.')
) s(id, ordem, destaque, para, resolve)
where p.id = s.id;
