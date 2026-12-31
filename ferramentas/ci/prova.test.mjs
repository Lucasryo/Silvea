// Cada regra é quebrada de propósito, só na memória, e tem de acusar. O caso certo ao lado não pode ser acusado.
// Rodar: node --test ferramentas/ci/prova.test.mjs
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { abre } from './arvore.mjs';
import { dinheiroQuebrado, migracaoNoAr, nomeDeMigracao } from './banco.mjs';
import { REGRAS } from './confere.mjs';
import { caminho, comando, prova } from './documentos.mjs';
import { esteira, naImagem } from './esteira.mjs';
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

test('toda regra tem prova', () => {
  assert.deepEqual(REGRAS.filter((r) => !provadas.has(r)).map((r) => r.nome), []);
});
