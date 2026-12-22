-- O que entrou por um orçamento fechado, com parcela dividida e tudo. O índice que havia só enxerga a parcela inteira
-- e em aberto, e "Quem voltou" lia o caixa da clínica uma vez para cada orçamento.
create index lancamentos_do_orcamento on lancamentos (clinica_id, orcamento_id) where orcamento_id is not null;
