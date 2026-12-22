-- Documentos, links do paciente, pré-consulta, chegada pelo celular e consentimentos.

-- Só guarda o que a clínica mudou ou criou. Os modelos que já vêm prontos moram no código (documentos::modelos).
-- texto: o que está entre colchetes é campo, como [nome do paciente].
create table modelos_documento (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  tipo text not null check (tipo in ('atestado','exame','termo','declaracao','encaminhamento','outro')),
  nome text not null check (length(nome) between 2 and 120),
  texto text not null check (length(texto) between 1 and 20000),
  assina text not null check (assina in ('profissional','recepcao','paciente','os_dois')),
  ativo boolean not null default true,
  mudado_por uuid not null,
  mudado_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  check (tipo not in ('atestado','exame','encaminhamento') or assina in ('profissional','os_dois'))
);
select proteger('modelos_documento', 'select, insert, update');

create table documentos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  paciente_id uuid not null,
  -- Quem responde pelo conteúdo. Vazio quando quem emite é a recepção.
  profissional_id uuid,
  atendimento_id uuid,
  modelo_id uuid,
  tipo text not null check (tipo in ('atestado','exame','termo','declaracao','encaminhamento','outro')),
  assina text not null check (assina in ('profissional','recepcao','paciente','os_dois')),
  titulo text not null check (length(titulo) between 2 and 160),
  -- base é o texto com os campos entre colchetes, campos são as respostas e texto é o que sai no papel.
  base text not null check (length(base) between 1 and 20000),
  campos jsonb not null default '{}' check (jsonb_typeof(campos) = 'object'),
  texto text not null check (length(texto) between 1 and 20000),
  situacao text not null default 'rascunho' check (situacao in ('rascunho','emitido','aguarda_paciente','assinado','cancelado')),
  emitido_em timestamptz,
  emitido_por uuid,
  resumo_hash bytea,
  -- Primeira vez que o paciente abriu pelo link.
  visto_em timestamptz,
  paciente_assinou_em timestamptz,
  -- {"nome": ..., "modo": "dedo" ou "nome", "traco": caminho do desenho, "link": resumo do link}
  paciente_assinatura jsonb,
  -- Resumo do texto junto com a assinatura do paciente.
  paciente_resumo bytea,
  cancelado_em timestamptz,
  cancelado_por uuid,
  cancelado_motivo text,
  criado_por uuid not null,
  criado_em timestamptz not null default now(),
  -- O dia em que aparece na lista: o da emissão, ou o da criação enquanto é rascunho.
  quando timestamptz not null generated always as (coalesce(emitido_em, criado_em)) stored,
  versao int not null default 1,
  primary key (clinica_id, id),
  check (tipo not in ('atestado','exame','encaminhamento') or assina in ('profissional','os_dois')),
  check (assina not in ('profissional','os_dois') or profissional_id is not null),
  check (situacao = 'rascunho' or (emitido_em is not null and emitido_por is not null and resumo_hash is not null)),
  check (situacao not in ('aguarda_paciente','assinado') or assina in ('paciente','os_dois')),
  check (num_nonnulls(paciente_assinou_em, paciente_assinatura, paciente_resumo) in (0, 3)),
  check (situacao not in ('rascunho','emitido','aguarda_paciente') or paciente_assinou_em is null),
  check (situacao <> 'assinado' or paciente_assinou_em is not null),
  check ((situacao = 'cancelado') = (cancelado_motivo is not null and cancelado_por is not null and cancelado_em is not null)),
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, profissional_id) references profissionais,
  foreign key (clinica_id, atendimento_id) references atendimentos
);
create index documentos_do_paciente on documentos (clinica_id, paciente_id, quando desc, id desc);
create index documentos_do_dia on documentos (clinica_id, quando desc, id desc);
create index documentos_por_situacao on documentos (clinica_id, situacao, quando desc, id desc);
-- Quem não vê prontuário só enxerga estes, que podem ser poucos no meio de muitos.
create index documentos_do_balcao on documentos (clinica_id, quando desc, id desc) where assina in ('recepcao','paciente');
create index documentos_do_balcao_por_situacao on documentos (clinica_id, situacao, quando desc, id desc)
  where assina in ('recepcao','paciente');

-- Emitido não muda. Cada passo libera só as colunas dele, e coluna nova já nasce protegida. `quando` fica de
-- fora da comparação porque o banco só a calcula depois do gatilho.
create function documento_fixo() returns trigger language plpgsql as $$
declare livres text[] := '{quando,versao,visto_em}';
begin
  if tg_op = 'UPDATE' then
    if new.situacao = 'cancelado' and old.situacao <> 'cancelado' then
      livres := livres || '{situacao,cancelado_em,cancelado_por,cancelado_motivo}'::text[];
    elsif new.situacao = 'assinado' and old.situacao = 'aguarda_paciente' then
      livres := livres || '{situacao,paciente_assinou_em,paciente_assinatura,paciente_resumo}'::text[];
    end if;
    if (old.visto_em is null or new.visto_em is not distinct from old.visto_em) and old.situacao <> 'cancelado'
       and to_jsonb(new) - livres = to_jsonb(old) - livres then
      return new;
    end if;
  end if;
  raise exception 'documento emitido não pode ser alterado' using errcode = 'restrict_violation';
end $$;
create trigger documento_emitido before update or delete on documentos for each row
  when (old.situacao <> 'rascunho') execute function documento_fixo();
select proteger('documentos');

-- Link que vai para o celular do paciente. Guarda só o resumo do segredo, vale pouco e abre uma coisa só.
create table links (
  clinica_id uuid not null references clinicas,
  token_hash bytea not null check (octet_length(token_hash) = 32),
  paciente_id uuid not null,
  assunto text not null check (assunto in ('documento','receita','orcamento','preconsulta','chegada')),
  assunto_id uuid not null,
  expira_em timestamptz not null,
  -- Resumo do segredo do aparelho que acertou a data de nascimento. Só o último aparelho vale.
  passe_hash bytea check (octet_length(passe_hash) = 32),
  aberto_em timestamptz,
  aberturas int not null default 0,
  erros smallint not null default 0 check (erros between 0 and 5),
  encerrado_em timestamptz,
  criado_por uuid not null,
  criado_em timestamptz not null default now(),
  primary key (clinica_id, token_hash),
  check (erros < 5 or encerrado_em is not null),
  foreign key (clinica_id, paciente_id) references pacientes
);
-- Um link vivo por assunto: o novo encerra o anterior.
create unique index link_do_assunto on links (clinica_id, assunto, assunto_id) where encerrado_em is null;
select proteger('links', 'select, insert, update');

-- O que o paciente respondeu antes da consulta. Conferida pela equipe, não muda mais.
create table preconsultas (
  clinica_id uuid not null,
  compromisso_id uuid not null,
  respostas jsonb not null default '{}' check (jsonb_typeof(respostas) = 'object'),
  enviada_em timestamptz,
  -- O termo que o paciente autorizou, com as palavras do dia do envio.
  termo text,
  conferida_por uuid,
  conferida_em timestamptz,
  versao int not null default 1,
  primary key (clinica_id, compromisso_id),
  check (num_nonnulls(conferida_por, conferida_em) in (0, 2)),
  check (conferida_em is null or enviada_em is not null),
  foreign key (clinica_id, compromisso_id) references compromissos
);
create trigger preconsulta_conferida before update on preconsultas for each row
  when (old.conferida_em is not null) execute function nao_muda();
select proteger('preconsultas', 'select, insert, update');

-- O que o paciente disse pelo celular e uma pessoa da equipe precisa conferir. Nada daqui vira registro sozinho.
-- alergia: {"substancia": ..., "reacao": ...} ou {"nega": true, "registradas": n}. "retirada": true quando o paciente
-- mudou a resposta depois de enviar: quem confere precisa saber das duas. cadastro: {"telefone": ..., ...}.
-- orcamento: {"resposta": ..., "texto": ...}.
create table avisos_paciente (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  paciente_id uuid not null,
  tipo text not null check (tipo in ('alergia','cadastro','orcamento')),
  -- O compromisso da pré-consulta ou o orçamento.
  assunto_id uuid not null,
  -- A substância sem acento, para a mesma alergia não virar dois avisos.
  chave text not null default '',
  dados jsonb not null check (jsonb_typeof(dados) = 'object'),
  criado_em timestamptz not null default now(),
  conferido_em timestamptz,
  conferido_por uuid,
  resultado text check (resultado in ('registrado','descartado','visto')),
  nota text check (length(nota) <= 500),
  primary key (clinica_id, id),
  check (num_nonnulls(conferido_em, conferido_por, resultado) in (0, 3)),
  foreign key (clinica_id, paciente_id) references pacientes
);
create unique index aviso_aberto on avisos_paciente (clinica_id, assunto_id, tipo, chave) where conferido_em is null;
-- Também os conferidos: o que alguém já resolveu não volta quando o paciente envia de novo.
create index avisos_do_assunto on avisos_paciente (clinica_id, assunto_id, tipo, criado_em desc);
create index avisos_na_fila on avisos_paciente (clinica_id, criado_em, id) where conferido_em is null;
create index avisos_do_paciente on avisos_paciente (clinica_id, paciente_id) where conferido_em is null;
create trigger aviso_conferido before update on avisos_paciente for each row
  when (old.conferido_em is not null) execute function nao_muda();
select proteger('avisos_paciente', 'select, insert, update');

-- Cada resposta é uma linha nova: vale a última.
create table consentimentos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  paciente_id uuid not null,
  finalidade text not null check (finalidade in ('mensagens','campanhas','imagem','pesquisa')),
  aceita boolean not null,
  origem text not null check (length(origem) between 2 and 120),
  usuario_id uuid,
  quando timestamptz not null default now(),
  primary key (clinica_id, id),
  foreign key (clinica_id, paciente_id) references pacientes
);
create index consentimentos_do_paciente on consentimentos (clinica_id, paciente_id, quando desc, id desc);
create trigger consentimento_fixo before update or delete on consentimentos for each row execute function nao_muda();
select proteger('consentimentos', 'select, insert');
