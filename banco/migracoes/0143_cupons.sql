-- Cupom de desconto na mensalidade. A clínica digita o código ao abrir a conta ou em Meu plano, antes de assinar. Quando
-- assina, ele vira o mesmo desconto que uma pessoa dá pelo painel (0074), e o valor cheio volta sozinho depois.

create table cupons (
  id uuid primary key,
  codigo text not null unique check (codigo ~ '^[A-Z0-9]{3,20}$'),
  -- Um dos dois. Não muda depois de criado: quem já digitou leu este desconto.
  por_cento smallint check (por_cento between 1 and 90),
  valor bigint check (valor > 0),
  -- Em quantas cobranças vale, a contar da primeira.
  meses smallint not null check (meses between 1 and 36),
  -- Até quando dá para digitar, e quantas clínicas podem. Quem já digitou continua com ele.
  vale_ate date,
  usos_ate int check (usos_ate between 1 and 10000),
  cortado_em timestamptz,
  por uuid references plataforma_usuarios,
  em timestamptz not null default now(),
  versao int not null default 1,
  check (num_nonnulls(por_cento, valor) = 1)
);
alter table cupons enable row level security;
alter table cupons force row level security;
create policy da_plataforma on cupons to silvea_plataforma using (true) with check (true);
grant select, insert, update on cupons to silvea_plataforma;

-- Quem digitou guarda o lugar, e quem assinou com ele não usa o mesmo outra vez.
create table cupom_usos (
  clinica_id uuid not null references clinicas,
  cupom_id uuid not null references cupons,
  em timestamptz not null default now(),
  usado_em timestamptz,
  primary key (clinica_id, cupom_id)
);
create unique index cupom_guardado on cupom_usos (clinica_id) where usado_em is null;
create index cupom_usos_do_cupom on cupom_usos (cupom_id);
select proteger('cupom_usos', 'select');
create policy da_plataforma on cupom_usos to silvea_plataforma using (true) with check (true);
grant select, insert, update, delete on cupom_usos to silvea_plataforma;

-- O que a página de pagamento prometeu: o valor sem o desconto, e até quando ele vale.
alter table assinatura_tentativas
  add column cheio bigint,
  add column desconto_ate date,
  add column cupom_id uuid references cupons,
  add constraint tentativa_com_desconto check (num_nonnulls(cheio, desconto_ate) in (0, 2) and (cheio is null or cheio > valor)
    and (cupom_id is null or cheio is not null));

-- O valor que volta a ser cobrado depois do último dia do desconto. Quem passa é a Silvea, sozinha: a clínica já leu este
-- valor quando assinou. Preço de plano que muda continua esperando uma pessoa.
alter table assinaturas
  add column volta_para bigint check (volta_para > 0),
  add column volta_em date,
  add constraint volta_inteira check (num_nonnulls(volta_para, volta_em) in (0, 2));

-- Quem já assina com desconto dado pelo painel ganha a volta também.
update assinaturas a set volta_para = coalesce(k.valor, p.preco), volta_em = k.desconto_ate
from contratos k join planos p on p.id = k.plano_id
where k.clinica_id = a.clinica_id and a.situacao in ('marcada', 'ativa', 'atrasada') and k.desconto is not null
  and a.valor = coalesce(k.valor, p.preco) - k.desconto;
