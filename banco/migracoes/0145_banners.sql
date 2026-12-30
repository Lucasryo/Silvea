-- O que o site anuncia: a tira no alto das páginas e a janela de quem chega. O painel escreve, e o site só mostra.
create table site_banners (
  lugar text primary key check (lugar in ('faixa', 'entrada')),
  ligado boolean not null default false,
  titulo text not null default '' check (length(titulo) <= 80),
  texto text check (length(texto) between 1 and 200),
  botao text not null default 'Assinar agora' check (length(botao) between 2 and 30),
  -- Com ele, o site mostra os preços já com o desconto. Cupom que parou de valer tira o banner do ar.
  cupom_id uuid references cupons,
  de date,
  ate date,
  versao int not null default 1,
  check (not ligado or length(titulo) >= 3),
  check (de <= ate)
);
insert into site_banners (lugar) values ('faixa'), ('entrada');
alter table site_banners enable row level security;
alter table site_banners force row level security;
create policy da_plataforma on site_banners to silvea_plataforma using (true) with check (true);
grant select, update on site_banners to silvea_plataforma;
