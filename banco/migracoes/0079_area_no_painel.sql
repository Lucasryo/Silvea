-- O tipo de sistema da clínica passa a ser escolhido pela Silvea, no painel, na hora da venda. É configuração do
-- contrato, como o plano: não diz nada de paciente. A clínica só lê.
create policy da_plataforma on clinica_areas to silvea_plataforma using (true) with check (true);
grant select, insert, update on clinica_areas to silvea_plataforma;

-- Quem atende sozinho não tem recepção nem equipe: a tela dele é outra. O servidor não recusa nada por isto.
alter table clinica_areas add column jeito text not null default 'equipe' check (jeito in ('sozinho', 'equipe'));

-- Deixa de ser passo da clínica: quem não escolhe também não volta atrás. O histórico antigo continua lido.
-- tira linhas de passo_tabelas
drop trigger z_anota_passo on clinica_areas;
delete from passo_tabelas where tabela = 'clinica_areas';

-- A área nova liga as ferramentas dela. Só liga: o painel não desliga nada da clínica nem lê quem usa.
create function liga_modulos(p_clinica uuid, p_modulos text[]) returns void
language plpgsql security definer set search_path = public, pg_temp as $$
declare antes text := current_setting('app.clinica', true);
begin
  perform set_config('app.clinica', p_clinica::text, true);
  insert into modulos_clinica (clinica_id, modulo, estado) select p_clinica, m, 'ligado' from unnest(p_modulos) m
  on conflict (clinica_id, modulo) do update set estado = 'ligado', versao = modulos_clinica.versao + 1
    where modulos_clinica.estado = 'desligado';
  perform set_config('app.clinica', coalesce(antes, ''), true);
end $$;
revoke execute on function liga_modulos(uuid, text[]) from public;
grant execute on function liga_modulos(uuid, text[]) to silvea_plataforma;
