-- O convênio da ficha deixa de ser só um nome escrito e passa a apontar para o cadastro dele. Contrato em docs/API.md
-- (Pacientes) e docs/API-GESTAO.md (Convênios).

-- ---------------------------------------------------------------------------------------------------------
-- 1. O vínculo. `convenio` continua, porque muita coisa o lê: com vínculo é sempre o nome de agora do convênio; sem
--    vínculo é o texto que alguém escreveu, à espera de se dizer qual é. Os dois nulos é particular.
-- ---------------------------------------------------------------------------------------------------------
alter table pacientes add convenio_id uuid,
  add constraint paciente_do_convenio foreign key (clinica_id, convenio_id) references convenios;

-- O convênio em uso que atende por este texto: o nome igual pesa mais que o parecido e que um dos `tambem`.
create function convenio_do_texto(p_clinica uuid, p_texto text) returns uuid language sql stable as $$
  select v.id from convenios v where v.clinica_id = p_clinica and v.ativo and nome_de_convenio(p_texto) <> 'particular'
    and (nome_de_convenio(v.nome) = nome_de_convenio(p_texto)
         or exists (select 1 from unnest(v.tambem) x where nome_de_convenio(x) = nome_de_convenio(p_texto)))
  order by v.nome = trim(p_texto) desc, nome_de_convenio(v.nome) = nome_de_convenio(p_texto) desc, v.nome limit 1
$$;

-- O que já está escrito: liga o que casa, e o resto fica como está. Antes do gatilho, para olhar cada nome uma vez só.
with escrito as (select clinica_id, convenio, convenio_do_texto(clinica_id, convenio) as qual
                 from (select distinct clinica_id, convenio from pacientes where convenio is not null) x)
update pacientes p set convenio_id = v.id, convenio = v.nome
  from escrito e join convenios v on v.clinica_id = e.clinica_id and v.id = e.qual
  where p.clinica_id = e.clinica_id and p.convenio = e.convenio;
-- Particular é não ter convênio, e não um convênio com esse nome.
update pacientes set convenio = null where convenio_id is null and nome_de_convenio(convenio) = 'particular';

create index pacientes_do_convenio on pacientes (clinica_id, convenio_id) where convenio_id is not null;
create index pacientes_a_vincular on pacientes (clinica_id, convenio) where convenio is not null and convenio_id is null and junto_de is null;

-- Quem escreve só o texto (importação, programa ligado, o celular do paciente) também liga, se o nome casa.
create function vincula_convenio() returns trigger language plpgsql as $$
declare v_nome text;
begin
  -- Desfazer e juntar põem a ficha como estava: o texto que era solto volta solto, mesmo que hoje case com algum.
  if desfazendo() or juntando() then null;
  elsif (tg_op = 'INSERT' and new.convenio_id is null)
     or (tg_op = 'UPDATE' and new.convenio_id is not distinct from old.convenio_id and new.convenio is distinct from old.convenio) then
    -- O nome novo do mesmo convênio não procura outro: ele pode estar fora de uso.
    if new.convenio_id is null or not exists (select 1 from convenios where clinica_id = new.clinica_id and id = new.convenio_id and nome = new.convenio) then
      new.convenio_id := convenio_do_texto(new.clinica_id, new.convenio);
    end if;
  end if;
  if new.convenio_id is not null then
    select nome into v_nome from convenios where clinica_id = new.clinica_id and id = new.convenio_id;
    -- Não achou: o texto fica, e a chave estrangeira recusa.
    new.convenio := coalesce(v_nome, new.convenio);
  elsif nome_de_convenio(new.convenio) = 'particular' then
    new.convenio := null;
  end if;
  return new;
end $$;
create trigger vincula_o_convenio before insert or update of convenio, convenio_id on pacientes for each row execute function vincula_convenio();

-- Trocou o nome do convênio: as fichas acompanham. É consequência, e não mudança na ficha: fica fora do diário, para
-- desfazer a troca de nome não esbarrar em quem mexeu na ficha depois. Na volta, o nome volta por aqui também.
create function fichas_seguem_o_nome() returns trigger language plpgsql as $$
declare passo text := coalesce(current_setting('app.passo', true), '');
begin
  perform set_config('app.passo', '', true);
  update pacientes set convenio = new.nome where clinica_id = new.clinica_id and convenio_id = new.id;
  perform set_config('app.passo', passo, true);
  return null;
end $$;
create trigger fichas_seguem_o_nome after update on convenios for each row when (old.nome <> new.nome) execute function fichas_seguem_o_nome();

-- ---------------------------------------------------------------------------------------------------------
-- 2. Quem paga a visita: o escolhido no horário, o vínculo da ficha e, por último, o texto
-- ---------------------------------------------------------------------------------------------------------
create function convenio_da_visita(p_clinica uuid, p_escolhido uuid, p_ficha text, p_vinculo uuid) returns uuid language sql stable as $$
  select coalesce(p_escolhido, (select v.id from convenios v where v.clinica_id = p_clinica and v.id = p_vinculo and v.ativo),
    convenio_do_texto(p_clinica, p_ficha))
$$;
-- A de antes fica para o programa que ainda está no ar durante a troca. Com vínculo, o texto é o nome exato: dá no mesmo.
create or replace function convenio_da_visita(p_clinica uuid, p_escolhido uuid, p_ficha text) returns uuid language sql stable as $$
  select convenio_da_visita(p_clinica, p_escolhido, p_ficha, null)
$$;

-- Troca um pedaço de uma função que já existe, e para tudo se o pedaço não está lá.
create function pg_temp.troca(p_funcao regprocedure, p_de text, p_para text) returns void language plpgsql as $$
declare f text := pg_get_functiondef(p_funcao);
begin
  if position(p_de in f) = 0 then raise exception '% mudou: falta %', p_funcao, p_de; end if;
  execute replace(f, p_de, p_para);
end $$;

select pg_temp.troca('produz_da_visita(uuid,uuid)', 'p.convenio as ficha,', 'p.convenio as ficha, p.convenio_id as vinculo,');
select pg_temp.troca('produz_da_visita(uuid,uuid)', $$nullif(c.ficha, 'Particular'))$$, $$nullif(c.ficha, 'Particular'), c.vinculo)$$);

-- ---------------------------------------------------------------------------------------------------------
-- 3. Juntar fichas, trazer de fora e desfazer levam o vínculo
-- ---------------------------------------------------------------------------------------------------------
select pg_temp.troca('junta_cadastros(uuid,uuid,uuid,uuid,text)', '"convenio,convenio_validade"', '"convenio,convenio_id,convenio_validade"');
select pg_temp.troca(f, 'email, convenio, convenio_validade) =', 'email, convenio, convenio_id, convenio_validade) ='),
       pg_temp.troca(f, 'r.convenio, r.convenio_validade', 'r.convenio, r.convenio_id, r.convenio_validade')
  from unnest(array['junta_cadastros(uuid,uuid,uuid,uuid,text)', 'separa_cadastros(uuid,uuid,text)']::regprocedure[]) f;

-- O arquivo escreveu "cedro" e a ficha ficou "Cedro Saúde": guarda como ficou, porque é assim que a volta reconhece.
select pg_temp.troca('completa_trazido(uuid,jsonb)', E'  end if;\n  select to_jsonb(x) into f from pacientes_ficha', E'    select coalesce(jsonb_object_agg(k, to_jsonb(x) -> k), ''{}'') into novo_a
      from pacientes x, jsonb_object_keys(novo_a) k where x.clinica_id = c and x.id = p_paciente;
  end if;
  select to_jsonb(x) into f from pacientes_ficha');

-- Com vínculo, o nome escrito na ficha vem do convênio: ele mudar não é alguém ter mexido na ficha.
select pg_temp.troca('desfaz_linhas(uuid[],uuid,text,jsonb)', 'where atual -> e.key is distinct from e.value limit 1;',
  $$where atual -> e.key is distinct from e.value
        and not (l.tabela = 'pacientes' and e.key = 'convenio' and atual ->> 'convenio_id' is not null and l.depois ->> 'convenio_id' = atual ->> 'convenio_id') limit 1;$$);
drop function pg_temp.troca(regprocedure, text, text);
