-- Cada versão da boca sabe em que atendimento nasceu.
--
-- Quem abriu o prontuário errado leva o atendimento para a pessoa certa, e a arcada vai junto: a parte marcada nele
-- sai de uma boca e entra na outra. O resto das duas fica como estava. Versão gravada fora de um atendimento, ou antes
-- desta migração sem atendimento que a explique, não tem dono e nunca anda.
alter table arcada_versoes add column atendimento_id uuid;
alter table arcada_versoes disable trigger arcada_versao_fixa;
-- As de antes: o atendimento de quem gravou, naquela pessoa e naquela hora. Dois abertos juntos, o que começou depois.
update arcada_versoes v set atendimento_id = (
  select a.id from atendimentos a join profissionais p on p.clinica_id = a.clinica_id and p.id = a.profissional_id
  where a.clinica_id = v.clinica_id and a.paciente_id = v.paciente_id and p.usuario_id = v.usuario_id
    and v.quando >= a.comecou_em and v.quando <= coalesce(a.encerrado_em, 'infinity')
  order by a.comecou_em desc, a.id desc limit 1);
alter table arcada_versoes enable trigger arcada_versao_fixa;
alter table arcada_versoes add constraint arcada_versoes_atendimento_fkey
  foreign key (clinica_id, atendimento_id) references atendimentos;
create index arcada_do_atendimento on arcada_versoes (clinica_id, atendimento_id) where atendimento_id is not null;

-- A volta de um passo grava outra versão. Ela é do mesmo atendimento da que desfez: somadas, dão zero.
update passo_tabelas set depois = $$insert into arcada_versoes (clinica_id, paciente_id, versao, dentes, plano, usuario_id, atendimento_id)
    select a.clinica_id, a.paciente_id, a.versao, a.dentes, a.plano, $2,
      (select v.atendimento_id from arcada_versoes v where v.clinica_id = a.clinica_id and v.paciente_id = a.paciente_id
         and v.versao < a.versao order by v.versao desc limit 1)
    from arcadas a
    where a.clinica_id = ($1 ->> 'clinica_id')::uuid and a.paciente_id = ($1 ->> 'paciente_id')::uuid on conflict do nothing$$
  where tabela = 'arcadas';
