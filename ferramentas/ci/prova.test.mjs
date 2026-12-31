// Cada regra é quebrada de propósito, só na memória, e tem de acusar. O caso certo ao lado não pode ser acusado.
// Rodar: node --test ferramentas/ci/prova.test.mjs
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { abre } from './arvore.mjs';
import { dinheiroQuebrado, migracaoNoAr, nomeDeMigracao } from './banco.mjs';
import { REGRAS } from './confere.mjs';
import { caminho, comando, prova } from './documentos.mjs';
import { esteira, naImagem } from './esteira.mjs';
import { avisoExplicado, fraseEmPar, permissaoEmPar, rotaComVolta, tabelaCercada, tabelaDePaciente, tabelaLevada, tabelaNoDiario } from './pares.mjs';
import { bancoDireto, consulta, contrato, painel, paraFora } from './servidor.mjs';
import { capa, corEscrita, diaDoAparelho, htmlSolto, palavraDeUma, pedidoSolto, textoLimpo } from './telas.mjs';

const limpa = abre();
const provadas = new Set();
/** O que a regra acusa a mais, nos arquivos trocados, do que no código como está. */
const novos = (regra, sobre, antes) => {
  provadas.add(regra);
  const velhos = new Set(regra.roda(limpa).map((x) => `${x.arquivo} ${x.texto}`));
  return regra.roda(abre(sobre, antes)).filter((x) => !velhos.has(`${x.arquivo} ${x.texto}`));
};
const pega = (regra, sobre, texto, antes) => {
  const l = novos(regra, sobre, antes);
  assert.ok(l.some((x) => texto.test(x.texto)), `${regra.nome} deixou passar: ${JSON.stringify(l)}`);
};
const passa = (regra, sobre) => assert.deepEqual(novos(regra, sobre), []);
const tela = (corpo, estilo = '') => ({ 'web/src/telas/Prova.svelte': `<script lang="ts">\n</script>\n${corpo}\n<style>\n${estilo}\n</style>` });
const rust = (corpo) => ({ 'servidor/crates/agenda/src/prova.rs': corpo });

test('migração fora do padrão ou fora da ordem', () => {
  pega(nomeDeMigracao, { 'banco/migracoes/99_x.sql': '' }, /padrão/);
  pega(nomeDeMigracao, { 'banco/migracoes/0000_atrasada.sql': '' }, /número menor/, 'HEAD');
  assert.deepEqual(novos(nomeDeMigracao, { 'banco/migracoes/9999_a_seguinte.sql': '' }, 'HEAD').filter((x) => x.arquivo.includes('9999')), []);
});

test('migração com gente usando', () => {
  const no = (sql) => ({ 'banco/no-ar': '9000\n', 'banco/migracoes/9001_prova.sql': sql });
  pega(migracaoNoAr, no('create index p_nome on pacientes (nome);'), /trava a tabela/);
  pega(migracaoNoAr, no('create index concurrently p_nome on pacientes (nome);'), /dentro de transação/);
  pega(migracaoNoAr, no('alter table pacientes drop column nome;'), /no ar/);
  pega(migracaoNoAr, no('alter table pacientes rename column nome to chamado;'), /no ar/);
  passa(migracaoNoAr, no('-- no-transaction\ncreate index concurrently p_nome on pacientes (nome);'));
  passa(migracaoNoAr, no('create table provas (id uuid);\ncreate index provas_id on provas (id);'));
  passa(migracaoNoAr, no('-- ninguém usa mais: saiu na entrega de antes\nalter table pacientes drop column nome;'));
  passa(migracaoNoAr, { 'banco/no-ar': '0000\n', 'banco/migracoes/9001_prova.sql': 'create index p_nome on pacientes (nome);' });
});

test('dinheiro em número quebrado', () => {
  pega(dinheiroQuebrado, { 'banco/migracoes/9001_prova.sql': 'create table x (preco numeric(10,2));' }, /preco/);
  pega(dinheiroQuebrado, { 'servidor/crates/financeiro/src/prova.rs': 'struct X { desconto: Option<f64> }' }, /desconto/);
  passa(dinheiroQuebrado, { 'banco/migracoes/9001_prova.sql': 'create table x (preco bigint, valor numeric);' });
});

const rota = (caminho, corpo, pede = 'State(app): State<App>, Quem(s): Quem') =>
  rust(`pub fn r() -> Router<App> { Router::new().route("${caminho}", get(prova::ve_a_prova)) }\npub async fn ve_a_prova(${pede}) -> Resposta<()> { ${corpo} }`);

test('rota fora do contrato', () => {
  pega(contrato, rota('/coisa-nova/{id}', ''), /coisa-nova/);
  passa(contrato, rota('/pacientes/{outro}', ''));
  passa(contrato, { ...rota('/coisa-nova/{id}/fecha', ''), 'docs/API-PROVA.md': '| `POST /coisa-nova/{id}/abre`, `/fecha` | Abre e fecha. |' });
});

test('rota do painel sem papel', () => {
  const no = (metodo, pede) => ({ 'servidor/crates/plataforma/src/prova.rs': `fn r() { Router::new().route("/plataforma/prova", ${metodo}(prova::faz_a_prova)) }\npub async fn faz_a_prova(${pede}) -> Resposta<()> { Ok(()) }` });
  pega(painel, no('post', 'q: Quem'), /sem pedir papel/);
  pega(painel, no('get', 'State(casa): State<Casa>'), /sem entrar/);
  passa(painel, no('post', 'q: Manda'));
  passa(painel, no('get', 'q: Quem'));
});

test('banco sem dizer a clínica', () => {
  pega(bancoDireto, rust('fn x() { sqlx::query("select 1").execute(&app.banco) }'), /sem dizer a clínica/);
  passa(bancoDireto, rust('fn x() { app.tx(&s) }\n#[cfg(test)]\nmod testes { fn y() { app.banco } }'));
});

test('cliente de rede próprio ou sem prazo', () => {
  pega(paraFora, rust('let c = reqwest::Client::new();'), /próprio cliente/);
  const saida = limpa.le('servidor/crates/nucleo/src/saida.rs');
  assert.match(saida, /\.timeout\(/);
  pega(paraFora, { 'servidor/crates/nucleo/src/saida.rs': saida.replace(/\.timeout\([^\n]*/g, '') }, /sem prazo/);
});

test('página por offset e dia do servidor', () => {
  pega(consulta, rust('"select * from x limit 50 offset $2"'), /offset/);
  pega(consulta, rust('"select * from x where dia = current_date"'), /dia do servidor/);
  passa(consulta, rust('// nunca current_date\n"select (now() at time zone $1)::date from x offset 0"'));
});

test('cor escrita à mão', () => {
  pega(corEscrita, tela('', '.x { background: #fff; }'), /#fff/);
  pega(corEscrita, tela('', '.x { border: 1px solid #ECECEA; }'), /#ECECEA/);
  pega(corEscrita, tela('', '.x { color: white; }'), /white/);
  passa(corEscrita, tela('<a href="#abc">cor</a>', '.x { color: var(--forca-1, #A85800); white-space: nowrap; }'));
});

test('travessão e emoji', () => {
  pega(textoLimpo, tela('<p>Hoje \u2014 e amanhã</p>'), /travessão/);
  pega(textoLimpo, tela('<p>Pronto \u{1F389}</p>'), /no texto/);
  pega(textoLimpo, rust('fn x() { "de 1 \u2013 2" }'), /travessão/);
  passa(textoLimpo, tela('<!-- nota \u2014 minha --><p>© 2026, 3 · 4</p>'));
});

test('HTML montado com texto', () => {
  pega(htmlSolto, tela('{@html nome}'), /@html/);
  pega(htmlSolto, { 'web/src/nucleo/prova.ts': 'x.innerHTML = nome;' }, /innerHTML/);
  passa(htmlSolto, tela('<!-- {@html} não --><p>{nome}</p>'));
});

test('janela de criar sem capa', () => {
  pega(capa, tela('<Pop titulo="Novo pacote" onfecha={() => (a > 1 ? x : y)}>'), /Novo pacote/);
  pega(capa, tela(`<Pop titulo={'Cadastrar aparelho'} {de}>`), /Cadastrar aparelho/);
  passa(capa, tela('<Pop capa="regra" titulo="Novo pacote" {de}><Pop titulo="Criar" limpo><Pop titulo="Escolha o dia">'));
});

test('palavra de médico em tela de todos', () => {
  pega(palavraDeUma, tela('<p>Fale com o médico</p>'), /o médico/);
  pega(palavraDeUma, tela('<p>Fale com a médica</p>'), /a médica/);
  passa(palavraDeUma, tela(`<p>{pal.bicho ? 'o veterinário' : 'o médico'}</p><p>exame médico</p>`));
});

test('dia tirado do aparelho', () => {
  pega(diaDoAparelho, tela("{new Date().toLocaleDateString('pt-BR')}"), /aparelho/);
  pega(diaDoAparelho, { 'web/src/nucleo/prova.ts': 'const d = new Date().toISOString().slice(0, 10);' }, /aparelho/);
  passa(diaDoAparelho, { 'web/src/nucleo/prova.ts': 'const d = new Date().toISOString(); const e = new Date(dia).getDay();' });
});

test('pedido fora do núcleo das telas', () => {
  pega(pedidoSolto, { 'web/src/agenda/prova.ts': "await fetch('/api/v1/agenda');" }, /conta própria/);
  passa(pedidoSolto, { 'web/src/agenda/prova.ts': "await api.prefetch(); await busca('/agenda');" });
});

test('documento que aponta para o vazio', () => {
  const doc = (t) => ({ 'docs/PROVA.md': t });
  pega(caminho, doc('Veja [ali](NAO-HA.md).'), /NAO-HA/);
  pega(caminho, doc('Está em `servidor/crates/nada/src/lib.rs`.'), /nada/);
  pega(caminho, doc('Rode `sumiu.mjs`.'), /sumiu/);
  passa(caminho, doc('Veja [ali](API.md#rotas), `banco/migracoes/`, `web/src/app.css:12`, `docs/API*.md` e `nucleo/src/areas.rs`.'));
  pega(comando, doc('Rode `npm run nada`.'), /npm run nada/);
  pega(comando, doc('Rode `cargo run -p nada`.'), /-p nada/);
  pega(comando, doc('Rode `node ferramentas/nada.js`.'), /nada\.js/);
  passa(comando, doc('Rode `npm run check`, `cargo run -p silvea` e `node ferramentas/volta.js 390`.'));
  pega(prova, { 'docs/AUDITORIA.md': '| Isto | `ia`: `este_teste_nao_existe` |' }, /este_teste_nao_existe/);
});

test('travas da esteira', () => {
  const f = '.github/workflows/ci.yml';
  const ci = limpa.le(f);
  const troca = (de, por) => {
    const t = ci.replace(de, por);
    assert.notEqual(t, ci, `nada a trocar: ${de}`);
    return { [f]: t };
  };
  pega(esteira, troca(/actions\/checkout@\w+/, 'actions/checkout@v7'), /código do commit/);
  pega(esteira, troca(/(actions\/checkout@\w+) # v\S+/, '$1'), /diga a versão/);
  pega(esteira, troca('  contents: read\n', '  contents: write\n'), /contents: read/);
  pega(esteira, troca(/^ {4}timeout-minutes: \d+\n/m, ''), /não tem prazo/);
  pega(esteira, troca('persist-credentials: false', 'persist-credentials: true'), /checkout/);
  pega(esteira, troca(/\| (sha256sum -c)/, '| cat'), /soma/);
  pega(esteira, troca(/^ {4}needs: \[\w+, /m, '    needs: ['), /não espera por/);
  pega(esteira, troca('  pull_request:\n', '  pull_request_target:\n'), /pedido de fora/);
  pega(esteira, troca('jobs:\n', 'jobs:\n  novo:\n    name: Novo\n    timeout-minutes: 5\n    steps:\n      - run: echo "${{ github.event.pull_request.title }}"\n'), /env/);
  pega(esteira, troca('jobs:\n', 'jobs:\n  novo:\n    name: Novo\n    timeout-minutes: 5\n    steps:\n      - run: |\n          echo oi\n          echo "${{ github.head_ref }}"\n'), /env/);
});

test('arquivo dentro do programa e fora da imagem', () => {
  pega(naImagem, rust('const X: &str = include_str!("../../../../web/src/vitrine/outro.json");'), /outro\.json/);
  passa(naImagem, rust('const X: &str = include_str!("../../../../web/src/vitrine/termos.json");\nconst Y: &str = include_str!("../modelos/a.typ");'));
  passa(naImagem, rust('#[cfg(test)]\nmod testes { const X: &str = include_str!("../../../../docs/API.md"); }'));
  passa(naImagem, rust('#[cfg(test)]\npub mod testes { const X: &str = include_str!("../../../../docs/API.md"); }'));
  passa(naImagem, { ...rust('const X: &str = include_str!("../../../../docs/API.md");'), 'servidor/crates/agenda/src/lib.rs': '#[cfg(test)]\nmod prova;' });
});

// Os pares. Cada um quebra como já quebrou no histórico, e o caminho certo ao lado passa.
const migra = (...sql) => Object.fromEntries(sql.map((t, i) => [`banco/migracoes/900${i + 1}_prova.sql`, t]));
const PROVAS = "create table provas (\n  clinica_id uuid not null, -- select proteger('provas');\n  id uuid not null, nota text default 'a, b (c; d',\n  primary key (clinica_id, id)\n);\n";
const mexe = (f, de, por) => {
  const t = limpa.le(f);
  assert.ok(t.includes(de), `${f} não tem ${de}`);
  return { [f]: t.replace(de, () => por) };
};

test('tabela sem proteger', () => {
  pega(tabelaCercada, migra(PROVAS), /`provas`.*proteger/);
  pega(tabelaCercada, migra(`${PROVAS}alter table provas enable row level security;\ncreate policy da_clinica on provas using (true);`), /`provas`/);
  pega(tabelaCercada, migra('create table provas (id uuid primary key);'), /nem está na lista/);
  pega(tabelaCercada, migra('drop table site_banners;'), /site_banners.*não é mais/);
  passa(tabelaCercada, migra(`${PROVAS}select proteger('provas', 'select');`));
  // Nasce numa migração e se protege noutra, muda de nome no meio, ou some.
  passa(tabelaCercada, migra(PROVAS.replace('provas', 'ensaios'), "alter table ensaios rename to provas;\nselect proteger('provas');"));
  passa(tabelaCercada, migra(PROVAS, 'drop table if exists provas;'));
  passa(tabelaCercada, migra(`${PROVAS}do $$ declare t text; begin\n  foreach t in array array['provas'] loop\n    perform proteger(t::regclass, 'select');\n  end loop;\nend $$;`));
  passa(tabelaCercada, migra(`${PROVAS}alter table provas enable row level security;\nalter table provas force row level security;\ncreate policy da_clinica on provas using (true);`));
  // Forma que não diz as colunas fica para o teste de verdade.
  passa(tabelaCercada, migra('create table provas as select 1 as n;'));
  passa(tabelaCercada, { ...migra('create table provas (id uuid primary key);'), ...mexe('servidor/crates/nucleo/tests/isolamento.rs', '"alimentos",', '"alimentos", "provas",') });
});

test('tabela de paciente que ninguém pôs na junção', () => {
  const comPaciente = PROVAS.replace('id uuid not null,', 'id uuid not null, paciente_id uuid,');
  pega(tabelaDePaciente, migra(comPaciente), /`provas` tem `paciente_id`/);
  pega(tabelaDePaciente, migra(PROVAS, 'alter table provas add column paciente_id uuid;'), /`provas` tem `paciente_id`/);
  pega(tabelaDePaciente, migra(`${comPaciente}do $$ begin perform 1 from (select * from tabelas_do_paciente() union all values ('provas', 'id', 'muda')) x; end $$;`), /ninguém chamou/);
  const trava = (quando) => `create trigger prova_fixa before update on provas for each row ${quando}execute function nao_muda();`;
  pega(tabelaDePaciente, migra(`${comPaciente}select entra_no_paciente('provas');\n${trava('')}`), /`prova_fixa` barra/);
  passa(tabelaDePaciente, migra(`${comPaciente}${trava('')}`, "select entra_no_paciente('provas');"));
  passa(tabelaDePaciente, migra(`${comPaciente}select entra_no_paciente('provas');\n${trava('when (not juntando()) ')}`));
  passa(tabelaDePaciente, migra(`${comPaciente}select entra_no_paciente('provas');\n${trava('')}`, 'drop trigger prova_fixa on provas;'));
  passa(tabelaDePaciente, migra(`${comPaciente}select entra_no_paciente('provas', 'paciente_id', 'propria');`));
  passa(tabelaDePaciente, migra(`${comPaciente}select entra_no_paciente(t::regclass) from unnest('{provas}'::text[]) t;`));
  passa(tabelaDePaciente, migra(comPaciente, 'alter table provas drop column paciente_id;'));
  // O corpo de uma função não roda quando a migração passa.
  passa(tabelaDePaciente, migra(`create function faz() returns void language plpgsql as $$ begin ${comPaciente.replace(/--.*/, '')} end $$;`));
});

test('tabela que ninguém disse se sai no arquivo da clínica', () => {
  const levar = 'servidor/crates/cadastro/src/levar.rs';
  const [vai, fica] = ['pub const VAI: &[(&str, P)] = &[', 'pub const FICA: &[(&str, &str)] = &['];
  pega(tabelaLevada, migra(PROVAS), /`provas` não está em `VAI`/);
  pega(tabelaLevada, migra('drop table mural cascade;'), /`mural` não é mais/);
  pega(tabelaLevada, migra('alter table mural rename to murais;'), /`murais` não está/);
  pega(tabelaLevada, mexe(levar, fica, `${fica}\n    ("mural", "de novo"),`), /em `VAI` e em `FICA`/);
  passa(tabelaLevada, { ...migra(PROVAS), ...mexe(levar, vai, `${vai}\n    ("provas", P::VerAgenda),`) });
  passa(tabelaLevada, { ...migra(PROVAS), ...mexe(levar, fica, `${fica}\n    (\n        "provas",\n        "só de prova",\n    ),`) });
  passa(tabelaLevada, migra('create table provas (id uuid);'));
});

test('tabela fora do diário', () => {
  const lista = 'const FORA_DO_DIARIO: &[(&str, &str)] = &[';
  const frase = rust('const T: &[Tabela] = &[Tabela::nova(\n    "provas", "a prova", &[])];');
  pega(tabelaNoDiario, migra(PROVAS), /`provas` não passa por `captura`/);
  pega(tabelaNoDiario, migra(`${PROVAS}select captura('provas');`), /sem frase/);
  pega(tabelaNoDiario, mexe('servidor/silvea/src/cobertura.rs', lista, `${lista}\n    ("compromissos", "de novo"),`), /e na lista de fora/);
  passa(tabelaNoDiario, { ...migra(PROVAS, "select captura('provas', p_fora => '{nota}');"), ...frase });
  passa(tabelaNoDiario, { ...migra(PROVAS), ...mexe('servidor/silvea/src/cobertura.rs', lista, `${lista}\n    ("provas", "só de prova"),`) });
});

test('escrita que não diz como volta', () => {
  const grava = '.route("/provas/{id}", get(prova::le).put(prova::grava))';
  const [motor, doc] = ['const ROTAS: &[(&str, &str, Rota)] = &[', 'docs/DESFAZER.md'];
  pega(rotaComVolta, rust(`fn r() { Router::new()${grava} }`), /`PUT \/provas\/\{id\}` grava/);
  pega(rotaComVolta, rust(`${motor}("PUT", "/provas/{id}", Rota::Passo(&["prova.mudou"]))];`), /não existe mais/);
  pega(rotaComVolta, rust(`${motor}("PUT", "/provas/{id}", Rota::Sem("Mude de novo."))]; fn r() { Router::new()${grava} }`), /não está em docs\/DESFAZER\.md/);
  pega(rotaComVolta, rust('const A: &[Acao] = &[Acao::nova("prova", "mudou", "Prova", Leve, EDITA)];'), /`prova\.mudou` não está/);
  pega(rotaComVolta, rust(`fn x() {}\n#[cfg(test)]\nmod testes { fn f() { Router::new().route("/v1/de-mentira", post(move || 1)) } }`), /de teste/);
  passa(rotaComVolta, rust(`${motor}\n(\n"PUT",\n"/provas/{id}",\nRota::Passo(&["prova.mudou"]),\n)]; fn r() { Router::new()${grava} }`));
  passa(rotaComVolta, { ...rust(`${motor}("PUT", "/provas/{id}", Rota::Sem("Mude de novo."))]; fn r() { Router::new()${grava} }`), [doc]: `${limpa.le(doc)}\n| \`PUT /provas/{id}\` | Mude de novo |` });
  passa(rotaComVolta, rust('fn r() { Router::new().route("/provas", get(prova::le)) }'));
});

test('permissão que só um dos lados conhece', () => {
  const [rs, ts] = ['servidor/crates/nucleo/src/permissao.rs', 'web/src/acesso/permissoes.ts'];
  const nova = mexe(rs, 'RegistrarRotina = 34,', 'RegistrarRotina = 34, VerProvas = 35,');
  const naTela = (l) => mexe(ts, 'export const PERMS: Perm[] = [\n', `export const PERMS: Perm[] = [\n${l}\n`);
  const [comum, deSaude] = ["  p('VerProvas', 'dir', 'Ver', 'Provas.'),", "  { ...p('VerProvas', 'clin', 'Ver', 'Provas.'), saude: true },"];
  pega(permissaoEmPar, nova, /`VerProvas` não está em web/);
  pega(permissaoEmPar, naTela(deSaude), /`VerProvas` não existe no servidor/);
  pega(permissaoEmPar, { ...nova, ...naTela(comum) }, /Gerencia começa com `VerProvas` aqui/);
  pega(permissaoEmPar, mexe(ts, "Recepcao: [...A, 'EditarAgenda',", 'Recepcao: [...A,'), /Recepcao começa com `EditarAgenda` no servidor/);
  passa(permissaoEmPar, { ...nova, ...naTela(deSaude) });
  passa(permissaoEmPar, mexe(ts, "Recepcao: [...A, 'EditarAgenda',", "Recepcao: ['EditarAgenda', ...A,"));
});

test('frase do histórico que só a tela sabe', () => {
  const [ts, rs] = ['web/src/acesso/historico.ts', 'servidor/crates/relatorios/src/palavras.rs'];
  const [fez, na] = ['const FEZ: Record<string, string> = {', 'const NA: Record<string, string> = {'];
  const braco = (b) => mexe(rs, '    let t = match (alvo, acao) {', `    let t = match (alvo, acao) {\n        ${b}`);
  pega(fraseEmPar, mexe(ts, fez, `${fez} aceitou_prova: 'aceitou a prova',`), /`aceitou_prova`/);
  pega(fraseEmPar, mexe(ts, na, `${na} 'prova_nova.aprovou': 'aprovou uma prova',`), /`prova_nova\.aprovou`/);
  passa(fraseEmPar, { ...mexe(ts, fez, `${fez} aceitou_prova: 'aceitou a prova',`), ...braco('(_, "refez_prova" | "aceitou_prova") => {\n            "aceitou a prova"\n        }') });
  passa(fraseEmPar, { ...mexe(ts, na, `${na} 'prova_nova.aprovou': 'aprovou uma prova',`), ...braco('("prova_nova", "aprovou") => "aprovou uma prova",') });
  // O verbo solto se completa com a coisa, e há frase que é o próprio nome da ação.
  passa(fraseEmPar, mexe(ts, fez, `${fez} provou: 'provou de tudo', passou_a_prova: 'passou a prova',`));
  passa(fraseEmPar, mexe(ts, na, `${na} 'orcamento.provou': 'provou o orçamento',`));
});

test('aviso de fundo sem explicação', () => {
  pega(avisoExplicado, rust('fn x() {\n    tracing::warn!(erro = %e, "a prova parou no meio");\n}'), /a prova parou no meio/);
  passa(avisoExplicado, rust('fn x() {\n    tracing::warn!(erro = %e, "não deu para guardar a prova");\n    tracing::info!("a prova começou");\n    tracing::error!("erro interno");\n}'));
  passa(avisoExplicado, rust('fn x() {}\n#[cfg(test)]\nmod testes { fn y() {\n    tracing::warn!("só de teste");\n} }'));
});

test('par que mudou de nome não se cala', () => {
  for (const [regra, f, de] of [
    [tabelaCercada, 'servidor/crates/nucleo/tests/isolamento.rs', 'comuns,\n'],
    [tabelaLevada, 'servidor/crates/cadastro/src/levar.rs', 'const VAI:'],
    [tabelaNoDiario, 'servidor/silvea/src/cobertura.rs', 'const FORA_DO_DIARIO:'],
    [permissaoEmPar, 'web/src/acesso/permissoes.ts', 'const DO_CARGO:'],
    [fraseEmPar, 'servidor/crates/relatorios/src/palavras.rs', 'pub fn fez('],
    [avisoExplicado, 'web/src/plataforma/explica.ts', 'const TAREFAS:'],
  ]) pega(regra, mexe(f, de, 'outro nome '), /não achei/);
});

test('toda regra tem prova', () => {
  assert.deepEqual(REGRAS.filter((r) => !provadas.has(r)).map((r) => r.nome), []);
});
