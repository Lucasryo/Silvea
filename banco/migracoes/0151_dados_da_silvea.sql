-- Quem é a Silvea para quem lê o site: o rodapé, a página de segurança, os termos, a privacidade e o botão de conversar.
-- Uma linha só. Vazio não aparece em lugar nenhum. Sem `whatsapp`, vale o número que já está no site.
create table silvea_dados (
  um boolean primary key default true check (um),
  razao_social text check (length(razao_social) between 3 and 160),
  -- Com ponto, barra e traço, como se lê.
  cnpj text check (cnpj ~ '^[0-9A-Z]{2}\.[0-9A-Z]{3}\.[0-9A-Z]{3}/[0-9A-Z]{4}-[0-9]{2}$'),
  endereco text check (length(endereco) between 8 and 240),
  email text check (length(email) between 6 and 160),
  encarregado text check (length(encarregado) between 3 and 160),
  -- Só números, com o 55 na frente.
  whatsapp text check (whatsapp ~ '^55[1-9][0-9]{9,10}$'),
  versao int not null default 1
);
insert into silvea_dados default values;
alter table silvea_dados enable row level security;
alter table silvea_dados force row level security;
create policy da_plataforma on silvea_dados to silvea_plataforma using (true) with check (true);
grant select, update on silvea_dados to silvea_plataforma;
