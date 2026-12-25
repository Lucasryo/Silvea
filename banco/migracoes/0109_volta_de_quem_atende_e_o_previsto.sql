-- Desfazer mexe em quem atende por fora das rotas, e a profissão vai na sessão da pessoa: a volta também precisa avisar.
-- `evento` avisa quem estava no cadastro; `depois`, quem ficou nele. A versão anda para a tela aberta antes não gravar por cima.
update passo_tabelas set evento = 'sessao:usuario_id', tem_versao = true,
  depois = $$select avisa('sessao', ($1 ->> 'usuario_id')::uuid, 0) where $1 ->> 'usuario_id' is not null and $2 is not null$$
where tabela = 'profissionais';

-- O que ainda se espera é pouco perto do que já entrou: a previsão, os devedores e as guias liam a clínica inteira.
create index lancamentos_previstos on lancamentos (clinica_id, dia, id) where situacao = 'previsto';
