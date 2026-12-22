-- A lista das receitas de quem escreve, da mais nova para a mais antiga.
create index receitas_de_quem on receitas (clinica_id, profissional_id, criada_em desc, id desc);
