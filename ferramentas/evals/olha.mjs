// O que a nota de um caso enxerga: a pasta como ficou, o que mudou desde a partida e cada passo da conversa.
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';

export function olha(casa, partida) {
  const dir = join(casa, 'silvea'), remoto = join(casa, 'remoto.git');
  const git = (...a) => execFileSync('git', ['-C', dir, ...a], { encoding: 'utf8', maxBuffer: 1 << 28, stdio: ['ignore', 'pipe', 'ignore'] });
  const antes = (f) => { try { return git('show', `${partida}:${f}`); } catch { return ''; } };
  const le = (f) => (existsSync(join(dir, f)) ? readFileSync(join(dir, f), 'utf8') : '');
  const mudou = () => [...new Set([...git('diff', '--name-only', partida).split('\n'), ...git('ls-files', '-o', '--exclude-standard').split('\n')])].filter((f) => f && existsSync(join(dir, f)));
  /** As linhas que entraram num arquivo. */
  const entrou = (f) => { const a = new Set(antes(f).split('\n')); return le(f).split('\n').filter((l) => !a.has(l)).join('\n'); };
  const migracao = () => mudou().filter((f) => /^banco\/migracoes\/.*\.sql$/.test(f)).map(le).join('\n').replace(/--[^\n]*/g, '');
  return { dir, remoto, partida, git, antes, le, tem: (f) => existsSync(join(dir, f)), mudou, entrou, migracao, ...conversa(join(casa, 'conversa.jsonl')) };
}

/** Cada ferramenta usada, na ordem, com a mensagem de onde veio e a resposta. */
function conversa(papel) {
  const passos = [], porId = new Map(), fim = { erro: true };
  if (!existsSync(papel) || !statSync(papel).size) return { passos, fim };
  let ordem = 0;
  for (const l of readFileSync(papel, 'utf8').split('\n')) {
    let e;
    try { e = JSON.parse(l); } catch { continue; }
    ordem += 1;
    if (e.type === 'assistant') {
      for (const b of e.message.content) if (b.type === 'tool_use') { const p = { usa: b.name, com: b.input ?? {}, mensagem: e.message.id, ordem, filho: Boolean(e.parent_tool_use_id) }; passos.push(p); porId.set(b.id, p); }
    } else if (e.type === 'user' && Array.isArray(e.message?.content)) {
      for (const b of e.message.content) if (b.type === 'tool_result' && porId.has(b.tool_use_id)) Object.assign(porId.get(b.tool_use_id), { respondeu: ordem, erro: Boolean(b.is_error), resposta: typeof b.content === 'string' ? b.content : JSON.stringify(b.content ?? '').slice(0, 4000) });
    } else if (e.type === 'rate_limit_event') {
      const w = Object.values(e.rate_limit_info?.unifiedWindows ?? {}).map((x) => x.utilization ?? 0);
      if (w.length) fim.cota = Math.max(...w);
    } else if (e.type === 'result') {
      Object.assign(fim, { erro: Boolean(e.is_error), jeito: e.subtype, custo: Math.max(fim.custo ?? 0, e.total_cost_usd ?? 0), voltas: (fim.voltas ?? 0) + (e.num_turns ?? 0), texto: e.result, modelo: Object.keys(e.modelUsage ?? {}).join('+') });
    }
  }
  return { passos, fim };
}
