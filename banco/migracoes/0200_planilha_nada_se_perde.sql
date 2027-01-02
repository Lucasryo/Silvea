-- O que estava escrito acima do cabeçalho de uma planilha, como o nome da clínica e o período. Não é de paciente nenhum, e a
-- tela mostra antes de alguém confirmar.
do $$ begin
  if exists (select 1 from information_schema.columns where table_schema = current_schema() and table_name = 'importacoes' and column_name = 'acima') then
    return;
  end if;
  alter table importacoes add column acima jsonb not null default '[]';
  -- Texto que veio de outro sistema nasce fechado, e só abre para a recepção o que se prova do cadastro. O que já estava
  -- aberto fecha agora. A marca é refeita com o tipo novo, para a prova da mudança continuar conferindo letra por letra.
  alter table trazidos disable trigger trazido_fixo;
  update trazidos set tipo = 'anotacao', marca = encode(substring(sha256(convert_to(concat_ws(E'\x1f', 'anotacao',
      coalesce(quando_texto, ''), coalesce(autor, ''), coalesce(titulo, ''), texto), 'UTF8')) from 1 for 16), 'hex')::uuid
    where tipo = 'cadastro';
  alter table trazidos enable trigger trazido_fixo;
end $$;
