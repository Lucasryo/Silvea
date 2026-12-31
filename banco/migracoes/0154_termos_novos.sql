-- Os termos mudaram: quem cuida do sistema da clínica lê o que mudou e aceita, uma vez.
-- A versão mais nova que alguém da clínica já aceitou, ao abrir, ao assinar, ao mudar de plano ou pelo aviso. Nulo é a
-- clínica montada pela equipe da Silvea, que combinou de outro jeito e não vê aviso.
create function termos_aceitos() returns text language sql stable security definer set search_path = public, pg_temp as $$
  select max(x.versao) from (
    select versao from aceites where clinica_id = clinica_atual()
    union all select termos from assinatura_tentativas where clinica_id = clinica_atual()
    union all select termos from assinatura_mudancas where clinica_id = clinica_atual()) x
$$;
-- Falso é que esta pessoa já tinha aceitado esta versão.
create function aceita_termos(p_usuario uuid, p_versao text, p_resumo bytea) returns boolean language plpgsql
security definer set search_path = public, pg_temp as $$
begin
  insert into aceites (clinica_id, versao, usuario_id, texto_resumo) values (clinica_atual(), p_versao, p_usuario, p_resumo)
  on conflict do nothing;
  return found;
end $$;
revoke execute on function termos_aceitos(), aceita_termos(uuid, text, bytea) from public;
grant execute on function termos_aceitos(), aceita_termos(uuid, text, bytea) to silvea_app;
