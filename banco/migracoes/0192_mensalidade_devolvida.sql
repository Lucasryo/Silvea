-- A mensalidade da Silvea devolvida em parte continua paga, e diz quanto voltou. Nulo é que ainda ninguém perguntou desde que
-- isto existe. O acerto de uma troca de plano é outra compra, com o prazo dela para desistir.
alter table assinatura_faturas
  add column if not exists devolvido bigint,
  add column if not exists acerto boolean not null default false;
alter table assinaturas drop constraint if exists assinaturas_olhar_check,
  add constraint assinaturas_olhar_check check (olhar in ('devolvida', 'encerrada', 'parte'));

-- Quem pediu o dinheiro de volta acompanha o pedido em Meu plano, no lugar do botão.
alter table ajuda_chamados add column if not exists devolver boolean not null default false;

-- As cartas da cobrança, com os tipos que já existiam.
do $$ declare antes text; novas text[] := '{cobranca_recusada,vai_para_leitura,assinatura_acabou,devolvido,nao_devolvido}'; begin
  select string_agg(distinct quote_literal(m[1]), ', ') into antes
  from pg_constraint c, regexp_matches(pg_get_constraintdef(c.oid), '''([a-z_0-9]+)''', 'g') m
  where c.conrelid = 'correio_avisos'::regclass and c.conname = 'correio_avisos_tipo_check' and m[1] <> all(novas);
  execute 'alter table correio_avisos drop constraint correio_avisos_tipo_check, add constraint correio_avisos_tipo_check check (tipo in ('
    || antes || (select string_agg(', ' || quote_literal(n), '') from unnest(novas) n) || '))';
end $$;

-- O que é do dinheiro da própria clínica não espera o limite do dia.
create or replace function aviso_fora_do_teto(p_tipo text) returns boolean language sql immutable parallel safe as $$
  select aviso_de_seguranca(p_tipo) or p_tipo in ('boas_vindas', 'falta_pagar', 'plano', 'vencimento', 'preco',
    'cobranca_recusada', 'vai_para_leitura', 'assinatura_acabou', 'devolvido', 'nao_devolvido')
$$;

-- Uma carta a quem paga a Silvea, uma vez por fato: a chave diz qual é. Vai para quem comprou, no mesmo endereço do recibo.
-- Não dá para saber quem foi, vai para a gerência que confirmou o e-mail.
create or replace function avisa_quem_paga(p_clinica uuid, p_tipo text, p_chave text, p_dados jsonb, p_espera interval) returns void
language plpgsql security definer set search_path = public, pg_temp as $$
declare q record;
begin
  select * into q from quem_comprou(p_clinica);
  if not found then
    perform avisa_da_silvea(p_clinica, null, p_tipo, p_chave, p_dados, now() + p_espera, now() + interval '3 days');
    return;
  end if;
  insert into correio_avisos (clinica_id, tipo, usuario_id, email, chave, dados, proxima_em, vale_ate)
  select c.id, p_tipo, q.usuario_id, q.email, p_chave || ' ' || q.usuario_id, p_dados, now() + p_espera, now() + interval '3 days'
  from clinicas c where c.id = p_clinica and c.ativa
  on conflict do nothing;
end $$;
-- Deixou de ser verdade antes de sair: a carta não sai.
create or replace function larga_carta_de_quem_paga(p_clinica uuid, p_tipo text) returns void
language sql security definer set search_path = public, pg_temp as $$
  update correio_avisos set situacao = 'desistiu', versao = versao + 1
  where clinica_id = p_clinica and tipo = p_tipo and situacao = 'espera'
$$;
revoke execute on function avisa_quem_paga(uuid, text, text, jsonb, interval), larga_carta_de_quem_paga(uuid, text) from public;
grant execute on function avisa_quem_paga(uuid, text, text, jsonb, interval), larga_carta_de_quem_paga(uuid, text) to silvea_plataforma;
