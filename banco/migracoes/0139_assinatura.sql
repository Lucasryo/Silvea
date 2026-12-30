-- A mensalidade que a clínica assina e o fornecedor de pagamento cobra sozinho. O cartão nunca passa por aqui: só o que
-- identifica a assinatura lá fora. Quem escreve é a Silvea; a clínica lê a dela. O preço mora em `planos` e `contratos`.

create table assinaturas (
  clinica_id uuid primary key references clinicas,
  fornecedor text not null check (fornecedor in ('stripe')),
  -- Quem paga e o que assina, nos números de lá. A clínica se acha por aqui, e nunca pelo que o aviso diz dela.
  cliente text not null check (length(cliente) between 3 and 200),
  fora text check (length(fora) between 3 and 200),
  -- `espera`: ainda não assinou. `marcada`: assinou, e a primeira cobrança é no fim do teste.
  situacao text not null default 'espera' check (situacao in ('espera', 'marcada', 'ativa', 'atrasada', 'cancelada')),
  plano_id text references planos,
  -- O que é cobrado por mês, em centavos. Mudar o preço do plano não muda isto: quem passa o valor novo é uma pessoa.
  valor bigint check (valor > 0),
  como text check (como in ('cartao', 'boleto')),
  final text check (length(final) <= 4),
  pago_ate date,
  cobra_em date,
  -- A gerência cancelou, e vale até este dia.
  cancela_em date,
  -- Desde quando falta pagar. É daqui que se contam os dias até poder ficar só para leitura.
  atrasada_desde date,
  -- Uma pessoa da Silvea marcou: se até lá não pagar, fica só para leitura. É sempre de madrugada.
  leitura_em timestamptz,
  leitura_aviso text check (length(leitura_aviso) between 3 and 300),
  -- Quando perguntar de novo ao fornecedor.
  proxima_em timestamptz not null default now(),
  falhas smallint not null default 0,
  visto_em timestamptz,
  versao int not null default 1,
  check (situacao = 'espera' or (fora is not null and plano_id is not null and valor is not null)),
  check ((leitura_em is null) = (leitura_aviso is null)),
  unique (fornecedor, cliente),
  unique (fornecedor, fora)
);
create index assinaturas_na_vez on assinaturas (proxima_em);

-- Cada ida à página de pagamento. O número é a chave que impede cobrar duas vezes pelo mesmo clique.
create table assinatura_tentativas (
  id uuid primary key,
  clinica_id uuid not null references clinicas,
  plano_id text not null references planos,
  valor bigint not null check (valor > 0),
  usuario_id uuid not null,
  -- O que a pessoa aceitou ao continuar: a versão dos termos e o resumo do texto.
  termos text not null check (termos ~ '^\d{4}-\d{2}-\d{2}$'),
  termos_resumo bytea not null check (octet_length(termos_resumo) = 32),
  -- Quando a primeira cobrança acontece. Nulo é na hora.
  comeca_em date,
  fora text unique check (length(fora) between 3 and 200),
  ir text check (length(ir) between 8 and 4000),
  situacao text not null default 'aberta' check (situacao in ('aberta', 'paga', 'venceu')),
  criada_em timestamptz not null default now(),
  expira_em timestamptz not null,
  foreign key (clinica_id, usuario_id) references usuarios
);
create unique index assinatura_tentativa_aberta on assinatura_tentativas (clinica_id) where situacao = 'aberta';
create index assinatura_tentativas_da_clinica on assinatura_tentativas (clinica_id, criada_em desc);

-- O que cada cobrança virou, como o fornecedor conta.
create table assinatura_faturas (
  clinica_id uuid not null references clinicas,
  fora text not null check (length(fora) between 3 and 200),
  valor bigint not null check (valor >= 0),
  situacao text not null check (situacao in ('aberta', 'paga', 'devolvida', 'contestada', 'perdida')),
  de date not null,
  ate date not null,
  paga_em date,
  -- A página do fornecedor com o recibo, ou com o boleto de quem ainda não pagou.
  ver text check (length(ver) between 8 and 2000),
  mudou_em timestamptz not null default now(),
  primary key (clinica_id, fora),
  check (ate >= de),
  check (situacao <> 'paga' or paga_em is not null)
);

do $$ declare t text; begin
  foreach t in array array['assinaturas', 'assinatura_tentativas', 'assinatura_faturas'] loop
    perform proteger(t::regclass, 'select');
    execute format('create policy da_plataforma on %I to silvea_plataforma using (true) with check (true)', t);
    execute format('grant select, insert, update on %I to silvea_plataforma', t);
  end loop;
end $$;

-- O aviso que o fornecedor já mandou, para o repetido não fazer nada. Sem o corpo dele, e só por uns dias.
create table assinatura_avisos (
  fornecedor text not null check (fornecedor in ('stripe')),
  evento text not null check (length(evento) between 3 and 200),
  tipo text not null check (length(tipo) between 1 and 100),
  chegou_em timestamptz not null default now(),
  primary key (fornecedor, evento)
);
create index assinatura_avisos_velhos on assinatura_avisos (chegou_em);
grant select, insert, delete on assinatura_avisos to silvea_plataforma;

-- A situação e o aviso do contrato foram postos pela cobrança. O pagamento só desfaz o que a cobrança fez: clínica que
-- uma pessoa parou por outro motivo continua parada.
alter table contratos add por_cobranca boolean not null default false;

-- A conta do fornecedor de pagamento mora junto da conta do correio, com o segredo no cofre.
alter table plataforma_provedores drop constraint plataforma_provedores_id_check;
alter table plataforma_provedores add constraint plataforma_provedores_id_check check (id in ('email', 'cobranca')) not valid;
alter table plataforma_provedores validate constraint plataforma_provedores_id_check;
