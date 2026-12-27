-- O texto que a IA ajudou a escrever diz isso no próprio prontuário, na tela, no papel e no que o paciente leva.
-- Quem encerra tranca junto: `atendimento_fixo` compara a linha inteira, e coluna nova já nasce fixa.

alter table atendimentos
  -- `[{"pedido_id": uuid, "de": "notas" ou "conversa", "linhas": 3, "em": hora}]`. Uma por ajuda aceita. `linhas` são as
  -- que quem atende conferiu e pôs no texto.
  add ajuda_ia jsonb not null default '[]' check (jsonb_typeof(ajuda_ia) = 'array'),
  -- Quando quem foi atendido soube. Sem ajuda não há o que contar.
  add ajuda_ia_contada_em timestamptz,
  add check (ajuda_ia_contada_em is null or ajuda_ia <> '[]');
