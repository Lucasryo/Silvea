-- Quem atende sozinho muitas vezes não tem CNPJ: atende com o CPF. Só fica guardado, para a ficha da clínica não cobrar
-- um CNPJ que não existe. Não sai em papel nem no endereço público, e a nota fiscal continua pedindo CNPJ.
alter table clinica_ficha add column cpf text check (cpf ~ '^[0-9]{11}$');
