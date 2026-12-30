-- O plano que a pessoa escolheu ao pedir para entrar. Quem aprova já manda o convite com ele; sem escolha, vale o da porta.
alter table abertura_pedidos add column plano_id text references planos;
