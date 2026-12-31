// O que mora em dois lugares e tem de andar junto. Cada par tem o seu teste de verdade, em Rust ou na web, e é ele quem
// decide; mas ele só fala depois de compilar tudo. Aqui o mesmo esquecimento aparece em um segundo, antes de enviar.
// Forma que estas regras não sabem ler não é acusada: fica para o teste.
import { fecha, fontes, guarda, linhaDe, rotas, semComentario, semTestes } from './arvore.mjs';

const LEVAR = 'servidor/crates/cadastro/src/levar.rs';
const COBERTURA = 'servidor/silvea/src/cobertura.rs';
const ISOLAMENTO = 'servidor/crates/nucleo/tests/isolamento.rs';
const DESFAZER = 'docs/DESFAZER.md';
const PERMISSAO = 'servidor/crates/nucleo/src/permissao.rs';
const PERMISSOES = 'web/src/acesso/permissoes.ts';
const PALAVRAS = 'servidor/crates/relatorios/src/palavras.rs';
const HISTORICO = 'web/src/acesso/historico.ts';
const EXPLICA = 'web/src/plataforma/explica.ts';

/** O pedaço de um arquivo que vem depois de `comeco`, de `abre` até fechar. Se mudou de nome, a regra fala em vez de se calar. */
const pedaco = (a, f, comeco, abre = '[', fim = ']') => {
  const t = a.tem(f) ? a.le(f) : '';
  const i = t.indexOf(comeco);
  if (i < 0) return { arquivo: f, de: 0, texto: '', perdido: [{ arquivo: f, linha: 1, texto: `não achei \`${comeco}\`: a regra lê este nome e precisa mudar junto` }] };
  const de = t.indexOf(abre, i + comeco.length);
  return { arquivo: f, de, texto: t.slice(de, fecha(t, de, abre, fim) + 1), inteiro: t, perdido: [] };
};
/** Os nomes entre aspas de uma lista, cada um com a linha dele. `r` diz onde está o nome. */
const nomes = (p, r) => new Map([...semComentario(p.texto).matchAll(r)].map((m) => [m[1], { arquivo: p.arquivo, linha: linhaDe(p.inteiro, p.de + m.index) }]));

// ---------------------------------------------------------------------------------------------------------------------
// O banco como as migrações o deixam, lidas em ordem: tabela que nasce numa e se registra noutra, que muda de nome ou some.
// ---------------------------------------------------------------------------------------------------------------------
const CHAMADAS = 'proteger|tabela_de_paciente|entra_no_paciente|captura';
const CABECAS = new RegExp(`\\b(?:(create (?:or replace )?(?:function|procedure))|(create (?:unlogged )?table)|(alter table)|(drop table)|(create policy)|(create (?:or replace )?trigger)|(drop trigger)|(foreach)|(delete from passo_tabelas)|(from tabelas_do_paciente\\(\\)\\s*union all values)|(${CHAMADAS})\\s*\\()`, 'gi');
const NAO_E_COLUNA = /^(?:constraint|primary|unique|check|foreign|exclude|like)\b/i;
const semNota = (t) => t.replace(/'(?:[^']|'')*'|--[^\n]*/g, (c) => (c[0] === '-' ? ' '.repeat(c.length) : c));
const trincas = (t) => [...t.matchAll(/\(\s*'(\w+)'\s*,\s*'\w+'\s*,\s*'(\w+)'\s*\)/g)].map((m) => [m[1], m[2]]);
/** O texto entre aspas vira x, para parêntese e ponto e vírgula de dentro dele não contarem. */
const semAspas = (t) => t.replace(/'(?:[^']|'')*'/g, (c) => `'${'x'.repeat(c.length - 2)}'`);

const banco = guarda((a) => {
  const tabelas = new Map();
  let doPaciente = new Map();
  const diario = new Set();
  const uma = (n) => tabelas.get(n?.replace(/^public\./, ''));

  // Nas travas que já existem, a própria função acrescenta "e não é junção". Nas que vierem depois, é quem escreve.
  const registra = (n) => uma(n) && Object.assign(uma(n), { segue: true, travas: new Map() });
  const chama = (qual, n, args) => {
    if (qual === 'proteger' && uma(n)) Object.assign(uma(n), { ligada: true, forcada: true, politica: true });
    if (qual === 'captura') diario.add(n);
    if (qual === 'tabela_de_paciente') registra(n);
    if (qual === 'entra_no_paciente') {
      const regra = /^[^,]*,[^,]*,\s*'(\w+)'/.exec(args)?.[1] ?? 'muda';
      doPaciente.set(n, regra);
      if (regra !== 'propria') registra(n);
    }
  };

  const le = (t, arquivo, linha) => {
    const [r, liso] = [new RegExp(CABECAS), semAspas(t)];
    for (let m; (m = r.exec(t)); ) {
      const resto = t.slice(r.lastIndex);
      const fim = liso.indexOf(';', r.lastIndex);
      const frase = fim < 0 ? resto : t.slice(r.lastIndex, fim);
      const onde = { arquivo, linha: linha ?? linhaDe(t, m.index) };
      const [, funcao, cria, muda, tira, politica, gatilho, semGatilho, laco, semDiario, mais, chamada] = m;
      if (funcao) {
        // O corpo de uma função não roda agora. Só a lista de quem tem paciente interessa.
        const c = /^\s+([\w.]+)[^$;]*?\bas\s+(\$\w*\$)/i.exec(resto);
        if (!c) continue;
        const acaba = resto.indexOf(c[2], c[0].length);
        const lista = trincas(resto.slice(c[0].length, acaba));
        if (c[1] === 'tabelas_do_paciente' && lista.length) doPaciente = new Map(lista);
        r.lastIndex += acaba + c[2].length;
      } else if (cria) {
        const c = /^\s+(?:if not exists )?(?:public\.)?(\w+)\s*(\(?)/i.exec(resto);
        if (!c) continue;
        const colunas = new Set();
        // `as select` e `partition of` não dizem as colunas: a tabela existe, e o resto fica para o teste.
        if (c[2]) {
          const i = r.lastIndex + c[0].length - 1;
          const acaba = fecha(liso, i);
          for (const p of partes(liso.slice(i + 1, acaba))) if (!NAO_E_COLUNA.test(p)) colunas.add(/^\w+/.exec(p)?.[0]);
          r.lastIndex = acaba;
        }
        if (!tabelas.has(c[1])) tabelas.set(c[1], { ...onde, nome: c[1], cega: !c[2], colunas, travas: new Map() });
      } else if (muda) {
        const c = /^\s+(?:if exists )?(?:only )?(?:public\.)?(\w+)/i.exec(frase);
        const x = uma(c?.[1]);
        if (!x) continue;
        for (const [, n] of frase.matchAll(/\badd (?:column )?(?:if not exists )?(?!(?:constraint|primary|unique|check|foreign|exclude|column)\b)(\w+)/gi)) x.colunas.add(n);
        for (const [, n] of frase.matchAll(/\bdrop column (?:if exists )?(\w+)/gi)) x.colunas.delete(n);
        for (const [, de, para] of frase.matchAll(/\brename column (\w+) to (\w+)/gi)) if (x.colunas.delete(de)) x.colunas.add(para);
        if (/\benable row level security/i.test(frase)) x.ligada = true;
        if (/\bforce row level security/i.test(frase)) x.forcada = !/\bno force/i.test(frase);
        const novo = /^\s+\S+ rename to (\w+)/i.exec(frase)?.[1];
        if (novo) {
          tabelas.delete(x.nome);
          tabelas.set(novo, Object.assign(x, { nome: novo }));
        }
      } else if (tira) {
        for (const n of frase.replace(/\bif exists\b|\bcascade\b/gi, '').matchAll(/\w+/g)) tabelas.delete(n[0]);
      } else if (politica) {
        const x = uma(/^\s+\S+\s+on\s+(?:public\.)?(\w+)/i.exec(frase)?.[1]);
        if (x) x.politica = true;
      } else if (gatilho) {
        const c = /^\s+(\w+)\s+before\s+([\w\s,]*?)\s+on\s+(?:public\.)?(\w+)\b([\s\S]*)/i.exec(frase);
        const x = uma(c?.[3]);
        if (x?.segue && /\bupdate\b/i.test(c[2]) && /\bfor each row\b/i.test(c[4]) && !/juntando\(\)/.test(c[4])) x.travas.set(c[1], onde);
      } else if (semGatilho) {
        const c = /^\s+(?:if exists )?(\w+)\s+on\s+(?:public\.)?(\w+)/i.exec(frase);
        uma(c?.[2])?.travas.delete(c[1]);
      } else if (laco) {
        // `foreach t in array ... loop` vale uma vez para cada nome.
        const c = /^\s+(\w+)\s+in\s+array\s+([\s\S]*?)\bloop\b([\s\S]*?)\bend loop\b/i.exec(resto);
        if (!c) continue;
        for (const [n] of c[2].replace(/::[\w[\]]+|\barray\b/gi, '').matchAll(/\w+/g)) {
          le(c[3].replace(/%[Is]/g, n).replace(new RegExp(`\\(\\s*${c[1]}(?:::regclass)?(?=\\s*[,)])`, 'g'), `('${n}'`), arquivo, onde.linha);
        }
        r.lastIndex += c[0].length;
      } else if (semDiario) {
        for (const [, n] of frase.matchAll(/'(\w+)'/g)) diario.delete(n);
      } else if (mais) {
        for (const [n, regra] of trincas(frase)) doPaciente.set(n, regra);
      } else {
        const direto = /^\s*'(?:public\.)?(\w+)'/.exec(resto);
        if (direto) chama(chamada, direto[1], frase);
        else if (/\bfrom tabelas_do_paciente\(\)/i.test(frase)) for (const [n, regra] of doPaciente) regra !== 'propria' && chama(chamada, n, '');
        else for (const [n] of (/\bfrom unnest\(\s*(?:array\s*\[|')([^)\]]*)/i.exec(frase)?.[1] ?? '').matchAll(/\w+/g)) chama(chamada, n, frase.replace(/\)\s*from unnest[\s\S]*/i, ''));
      }
    }
  };
  for (const f of a.acha(/^banco\/migracoes\/\d{4}_\w+\.sql$/)) le(semNota(a.le(f)), f);
  return { tabelas, doPaciente, diario, lidas: [...tabelas.values()].filter((x) => !x.cega) };
});
/** Separa pelas vírgulas de fora dos parênteses. */
function partes(t) {
  const l = [];
  let [n, de] = [0, 0];
  for (const m of t.matchAll(/[(),]/g)) {
    if (m[0] === '(') n++;
    else if (m[0] === ')') n--;
    else if (m[0] === ',' && !n) {
      l.push(t.slice(de, m.index).trim());
      de = m.index + 1;
    }
  }
  return [...l, t.slice(de).trim()];
}
const deClinica = (b) => b.lidas.filter((x) => x.colunas.has('clinica_id'));
const diz = (x, texto) => ({ arquivo: x.arquivo, linha: x.linha, texto });

export const tabelaCercada = {
  nome: 'Tabela sem cerca',
  conserta: "chame `select proteger('nome');` na migração. Tabela que não é de clínica nenhuma entra na lista de servidor/crates/nucleo/tests/isolamento.rs, com o motivo escrito na migração",
  roda(a) {
    const b = banco(a);
    const p = pedaco(a, ISOLAMENTO, 'comuns,');
    if (p.perdido.length) return p.perdido;
    const comuns = nomes(p, /"(\w+)"/g);
    return [
      ...deClinica(b).filter((x) => !(x.ligada && x.forcada && x.politica)).map((x) => diz(x, `\`${x.nome}\` tem \`clinica_id\` e não passa por \`proteger()\``)),
      ...b.lidas.filter((x) => !x.colunas.has('clinica_id') && !comuns.has(x.nome)).map((x) => diz(x, `\`${x.nome}\` não tem \`clinica_id\` nem está na lista das que são de todos`)),
      ...[...comuns].filter(([n]) => n !== '_sqlx_migrations' && (b.tabelas.get(n)?.colunas.has('clinica_id') ?? true)).map(([n, x]) => diz(x, `\`${n}\` está na lista das que são de todos, e não é mais`)),
    ];
  },
};

export const tabelaDePaciente = {
  nome: 'Tabela de paciente fora da junção',
  conserta: "chame `select entra_no_paciente('nome');` na migração, depois dos gatilhos da tabela. Trava de linha que nasce depois leva `when (not juntando())`",
  roda(a) {
    const b = banco(a);
    const achados = [];
    for (const x of b.lidas.filter((t) => t.colunas.has('paciente_id'))) {
      if (!b.doPaciente.has(x.nome)) achados.push(diz(x, `\`${x.nome}\` tem \`paciente_id\` e ficaria para trás ao juntar dois cadastros`));
      else if (b.doPaciente.get(x.nome) !== 'propria' && !x.segue) achados.push(diz(x, `\`${x.nome}\` está na lista de quem tem paciente, mas ninguém chamou \`tabela_de_paciente('${x.nome}')\``));
      for (const [n, onde] of x.travas) achados.push(diz(onde, `o gatilho \`${n}\` barra a junção em \`${x.nome}\``));
    }
    for (const n of b.doPaciente.keys()) {
      const x = b.tabelas.get(n);
      if (x && !x.cega && !x.colunas.has('paciente_id')) achados.push(diz(x, `\`${n}\` está na lista de quem tem paciente e não tem \`paciente_id\``));
    }
    return achados;
  },
};

export const tabelaLevada = {
  nome: 'Tabela que ninguém disse se sai',
  conserta: 'ponha em `VAI`, com a permissão de quem pode levar, ou em `FICA`, com o motivo, em servidor/crates/cadastro/src/levar.rs',
  roda(a) {
    const b = banco(a);
    const [vai, fica] = ['const VAI: &[(&str, P)]', 'const FICA: &[(&str, &str)]'].map((c) => pedaco(a, LEVAR, c));
    if (vai.perdido.length + fica.perdido.length) return [...vai.perdido, ...fica.perdido];
    const [v, f] = [vai, fica].map((p) => nomes(p, /\(\s*"(\w+)"\s*,/g));
    return [
      ...deClinica(b).filter((x) => !v.has(x.nome) && !f.has(x.nome)).map((x) => diz(x, `\`${x.nome}\` não está em \`VAI\` nem em \`FICA\``)),
      ...[...f].filter(([n]) => v.has(n)).map(([n, x]) => diz(x, `\`${n}\` está em \`VAI\` e em \`FICA\``)),
      ...[...v, ...f].filter(([n]) => !b.tabelas.get(n)?.cega && !b.tabelas.get(n)?.colunas.has('clinica_id')).map(([n, x]) => diz(x, `\`${n}\` não é mais tabela de clínica`)),
    ];
  },
};

export const tabelaNoDiario = {
  nome: 'Tabela fora do diário',
  conserta: 'chame `captura(...)` na migração e dê a frase da tabela na `Area` dela, ou ponha em `FORA_DO_DIARIO`, com o motivo, em servidor/silvea/src/cobertura.rs',
  roda(a) {
    const b = banco(a);
    const p = pedaco(a, COBERTURA, 'const FORA_DO_DIARIO: &[(&str, &str)]');
    if (p.perdido.length) return p.perdido;
    const fora = nomes(p, /\(\s*"(\w+)"\s*,/g);
    const frases = new Set(doMotor(a).flatMap(({ t }) => [...t.matchAll(/\bTabela::nova\(\s*"(\w+)"/g)].map((m) => m[1])));
    return [
      ...deClinica(b).filter((x) => !b.diario.has(x.nome) && !fora.has(x.nome)).map((x) => diz(x, `\`${x.nome}\` não passa por \`captura\` nem diz por que não`)),
      ...[...fora].filter(([n]) => b.diario.has(n)).map(([n, x]) => diz(x, `\`${n}\` está no diário e na lista de fora`)),
      ...b.lidas.filter((x) => b.diario.has(x.nome) && !frases.has(x.nome)).map((x) => diz(x, `\`${x.nome}\` está no diário sem frase: falta \`Tabela::nova("${x.nome}", ...)\``)),
    ];
  },
};

// ---------------------------------------------------------------------------------------------------------------------
// Rota que grava e o que ela diz de como volta.
// ---------------------------------------------------------------------------------------------------------------------
/** Os fontes do servidor que falam com o motor do desfazer, sem comentário nem teste. */
const doMotor = guarda((a) =>
  fontes(a).filter((f) => !f.startsWith('servidor/crates/apoio/') && /\bRota::|\bAcao::nova\(|\bTabela::nova\(/.test(a.le(f))).map((f) => ({ f, t: semComentario(semTestes(a.le(f))) })));

export const rotaComVolta = {
  nome: 'Escrita sem volta',
  conserta: 'diga nas `ROTAS` da `Area` dela o passo que grava ou por que não volta, e escreva a linha em docs/DESFAZER.md',
  roda(a) {
    const chave = (metodo, caminho) => `${metodo} ${caminho}`;
    const codigo = new Map();
    for (const r of rotas(a)) for (const q of r.quem) if (q.verbo !== 'GET') codigo.set(chave(q.verbo, r.caminho), r);
    // As da API aberta nascem de uma tabela, a mesma do documento dela.
    for (const f of a.acha(/^servidor\/crates\/ligacoes\/src\/aberta\/\w+\.rs$/)) {
      for (const m of semTestes(a.le(f)).matchAll(/metodo: Method::(POST|PUT|PATCH|DELETE),\s*caminho: "([^"]+)"/g)) codigo.set(chave(m[1], m[2]), { arquivo: f, linha: linhaDe(a.le(f), m.index) });
    }
    for (const n of ['desfazer', 'refazer']) codigo.delete(`POST /passos/{id}/${n}`);
    const [ditas, achados, doc] = [new Map(), [], a.le(DESFAZER)];
    for (const { f, t } of doMotor(a)) {
      for (const m of t.matchAll(/\(\s*"(POST|PUT|PATCH|DELETE)",\s*"([^"]+)",\s*(?:Rota::)?(Passo|Sem|Rapida)\(/g)) ditas.set(chave(m[1], m[2]), { arquivo: f, linha: linhaDe(t, m.index), volta: m[3] === 'Passo' });
      for (const m of t.matchAll(/\bAcao::nova\(\s*"(\w+)",\s*"(\w+)"/g)) {
        if (!doc.includes(`\`${m[1]}.${m[2]}\``)) achados.push({ arquivo: f, linha: linhaDe(t, m.index), texto: `\`${m[1]}.${m[2]}\` não está em ${DESFAZER}` });
      }
    }
    // A prova em Rust lê o arquivo inteiro: servidor de mentira feito com `.route` passa por rota do sistema.
    for (const f of fontes(a)) {
      const [t, de] = [a.le(f), semTestes(a.le(f)).length];
      for (const m of t.slice(de).matchAll(/\.route\(\s*"([^"]+)",\s*(?:post|put|patch|delete)\(/g)) achados.push({ arquivo: f, linha: linhaDe(t, de + m.index), texto: `\`${m[1]}\` é de teste e parece rota do sistema: use \`.fallback\`` });
    }
    for (const [n, r] of codigo) if (!ditas.has(n)) achados.push(diz(r, `\`${n}\` grava e não diz como volta`));
    for (const [n, r] of ditas) {
      if (!codigo.has(n)) achados.push(diz(r, `\`${n}\` não existe mais`));
      if (!r.volta && !doc.includes(`\`${n}\``)) achados.push(diz(r, `\`${n}\` não está em ${DESFAZER}`));
    }
    return achados;
  },
};

// ---------------------------------------------------------------------------------------------------------------------
// O que a tela e o servidor dizem cada um do seu lado.
// ---------------------------------------------------------------------------------------------------------------------
export const permissaoEmPar = {
  nome: 'Permissão diferente na tela e no servidor',
  conserta: 'a lista e o ponto de partida de cada cargo são os mesmos em web/src/acesso/permissoes.ts e em servidor/crates/nucleo/src/permissao.rs',
  roda(a) {
    const servidor = pedaco(a, PERMISSAO, 'permissoes! ', '{', '}');
    const tela = pedaco(a, PERMISSOES, 'const PERMS: Perm[] =');
    const cargos = pedaco(a, PERMISSOES, 'const DO_CARGO: Record<Cargo, string[]> =', '{', '}');
    const perdido = [servidor, tela, cargos].flatMap((p) => p.perdido);
    if (perdido.length) return perdido;
    const [todas, minhas] = [nomes(servidor, /(\w+) = \d+/g), nomes(tela, /(?:\bp\(|\bid: )'(\w+)'/g)];
    const achados = [
      ...[...todas].filter(([n]) => !minhas.has(n)).map(([n, x]) => diz(x, `\`${n}\` não está em ${PERMISSOES}`)),
      ...[...minhas].filter(([n]) => !todas.has(n)).map(([n, x]) => diz(x, `\`${n}\` não existe no servidor`)),
    ];
    // Uma permissão por linha. A gerência começa com todas, menos as de saúde.
    const deSaude = new Set(tela.texto.split('\n').filter((l) => /\bsaude: true/.test(l)).flatMap((l) => /(?:\bp\(|\bid: )'(\w+)'/.exec(l)?.[1] ?? []));
    const rs = a.le(PERMISSAO);
    for (const m of cargos.texto.matchAll(/^ {2}(\w+): (\[[^\]]*\]|PERMS\.filter\(\(x\) => !x\.saude\)\.map\(\(x\) => x\.id\)),?$/gm)) {
      const i = rs.indexOf(`Self::${m[1]} => Permissoes::de(`);
      if (i < 0) continue;
      const la = new Set([...rs.slice(i, rs.indexOf(']', i)).matchAll(/P::(\w+)/g)].map((x) => x[1]));
      const juntas = m[2].replace(/\.\.\.(\w+)/g, (_, n) => new RegExp(`const ${n} = (\\[[^\\]]*\\])`).exec(tela.inteiro)?.[1] ?? '');
      const aqui = new Set(m[2][0] === '[' ? [...juntas.matchAll(/'(\w+)'/g)].map((x) => x[1]) : [...minhas.keys()].filter((n) => !deSaude.has(n)));
      const onde = { arquivo: PERMISSOES, linha: linhaDe(tela.inteiro, cargos.de + m.index) };
      for (const n of la) if (!aqui.has(n)) achados.push(diz(onde, `${m[1]} começa com \`${n}\` no servidor, e aqui não`));
      for (const n of aqui) if (!la.has(n)) achados.push(diz(onde, `${m[1]} começa com \`${n}\` aqui, e no servidor não`));
    }
    return achados;
  },
};

export const fraseEmPar = {
  nome: 'Frase do histórico só na tela',
  conserta: 'ponha a mesma ação em `fez`, em servidor/crates/relatorios/src/palavras.rs: a planilha e o papel dizem o que a tela diz',
  roda(a) {
    const [fez, coisa] = [pedaco(a, PALAVRAS, 'pub fn fez(', '{', '}'), pedaco(a, PALAVRAS, 'fn coisa(', '{', '}')];
    const telas = ['const FEZ: Record<string, string> =', 'const NA: Record<string, string> ='].map((c) => pedaco(a, HISTORICO, c, '{', '}'));
    const perdido = [fez, coisa, ...telas].flatMap((p) => p.perdido);
    if (perdido.length) return perdido;
    const LADO = '(?:_|"[^"]*"(?:\\s*\\|\\s*"[^"]*")*)';
    const PAR = `\\(\\s*(${LADO})\\s*,\\s*(${LADO})\\s*,?\\s*\\)`;
    const bracos = [...semComentario(fez.texto).matchAll(new RegExp(`((?:${PAR}\\s*\\|?\\s*)+)=>\\s*\\{?\\s*"([^"]*)"`, 'g'))].map((m) => ({
      pares: [...m[1].matchAll(new RegExp(PAR, 'g'))].map((p) => [p[1], p[2]]),
      texto: m.at(-1),
    }));
    const serve = (lado, v) => lado === '_' || lado.includes(`"${v}"`);
    const coisas = new Set([...semComentario(coisa.texto).matchAll(/((?:"\w+"\s*\|?\s*)+)=>/g)].flatMap((m) => [...m[1].matchAll(/"(\w+)"/g)].map((x) => x[1])));
    const achados = [];
    for (const p of telas) {
      for (const m of p.texto.matchAll(/(?<=[{,]\s*)(?:'([\w.]+)'|(\w+)): '([^']*)'/g)) {
        const nome = m[1] ?? m[2];
        const [alvo, acao] = nome.includes('.') ? nome.split('.') : ['nada', nome];
        const cru = acao.replaceAll('_', ' ');
        // Verbo solto se completa com a coisa e já sai legível. E há frase que é o próprio nome da ação.
        if (m[3] === cru || (alvo === 'nada' && !acao.includes('_'))) continue;
        const braco = bracos.find((b) => b.pares.some(([x, y]) => serve(x, alvo) && serve(y, acao)));
        if (braco ? braco.texto !== cru : !acao.includes('_') && coisas.has(alvo)) continue;
        achados.push({ arquivo: HISTORICO, linha: linhaDe(p.inteiro, p.de + m.index), texto: `\`${nome}\` não tem frase em ${PALAVRAS}` });
      }
    }
    return achados;
  },
};

// Estes são de pedido ou da lotação: não viram erro de fundo. É a mesma lista de `explica.test.ts`.
const NAO_E_DE_FUNDO = ['erro interno', 'pedido falhou', '{falhou}', 'recusei pedidos'];
export const avisoExplicado = {
  nome: 'Aviso de fundo sem explicação',
  conserta: 'dê a ele uma linha em `TAREFAS`, em web/src/plataforma/explica.ts: o que é, o que a clínica sente e o que fazer',
  roda(a) {
    const t = a.tem(EXPLICA) ? a.le(EXPLICA) : '';
    const bloco = /const TAREFAS: Regra\[\] = \[\n([\s\S]*?)\n\];/.exec(t)?.[1];
    if (!bloco) return pedaco(a, EXPLICA, 'const TAREFAS: Regra[] = [\n').perdido;
    // Uma regra por linha. A última é a geral, para o que ninguém previu.
    const regras = [...bloco.matchAll(/^ {2}\[\/((?:[^/\\\n]|\\.)+)\/([a-z]*), /gm)].map((m) => new RegExp(m[1], m[2])).slice(0, -1);
    const achados = [];
    for (const f of a.acha(/^servidor\/(?!(?:.*\/)?tests\/).*\.rs$/)) {
      const rs = a.le(f).split('#[cfg(test)]')[0];
      for (const m of rs.matchAll(/tracing::(?:warn|error)!\(([\s\S]*?)\);?\n/g)) {
        const frase = /"([^"]+)"\s*,?\s*\)?$/.exec(m[1].trim())?.[1];
        if (!frase || NAO_E_DE_FUNDO.some((x) => frase.includes(x)) || regras.some((r) => r.test(frase))) continue;
        achados.push({ arquivo: f, linha: linhaDe(rs, m.index), texto: `"${frase}" chega ao painel sem explicação própria` });
      }
    }
    return achados;
  },
};
