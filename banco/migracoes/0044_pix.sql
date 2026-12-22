-- A chave Pix da clínica. Com ela a cobrança vira um código com valor, sem provedor no meio e sem taxa.
-- Trocar a chave desvia dinheiro: só com PIN, e fica no histórico com a de antes e a de depois.
create table pix_recebe (
  clinica_id uuid primary key references clinicas,
  tipo text not null check (tipo in ('cpf','cnpj','telefone','email','aleatoria')),
  chave text not null check (length(chave) between 5 and 77),
  -- Como aparece no aplicativo do banco de quem paga: sem acento, nos tamanhos que o Banco Central manda.
  nome text not null check (nome ~ '^[A-Za-z0-9 .&/-]{2,25}$'),
  cidade text not null check (cidade ~ '^[A-Za-z0-9 .-]{2,15}$'),
  versao int not null default 1
);
select proteger('pix_recebe', 'select, insert, update, delete');
select captura('pix_recebe', '{clinica_id}', p_evento => 'clinica');
