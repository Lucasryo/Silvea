import { readdirSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { conhecido, daCobranca, explica, ondeFoi, tituloDe } from './explica';
import { TELAS } from './menu';

const tarefa = (titulo: string) => explica({ origem: 'tarefa', titulo, onde: 'x' });

describe('o erro em palavras de gente', () => {
  it('diz o motivo da cobrança e leva aonde se resolve', () => {
    const e = tarefa('quem cobra não respondeu direito: a chave não serve: falta permissão nela em Products');
    expect(e.t).toBe('Falta permissão na chave do Stripe');
    expect(e.ir?.h).toBe('provedores');
    expect(tarefa('a página de pagamento não abriu: o plano está sem preço').ir?.h).toBe('planos');
    expect(tarefa('quem cobra não respondeu direito: o Stripe demorou a responder').tom).toBe('passa');
    expect(tarefa('quem cobra não respondeu direito: o Stripe recusou o pedido (#, parameter_unknown)').tom).toBe('agora');
    // O registro antigo, sem o motivo, ainda se explica.
    expect(tarefa('quem cobra não respondeu direito').ir?.h).toBe('assinaturas');
    expect(daCobranca('a chave não serve').t).toBe('O Stripe recusou a nossa chave');
    expect(daCobranca(null).ir?.h).toBe('assinaturas');
  });

  it('não deixa inglês nem código no título', () => {
    const casos = [
      { origem: 'tela', titulo: "TypeError: Cannot read properties of undefined (reading …)", onde: '/agenda' },
      { origem: 'servidor', titulo: 'Banco: a consulta demorou demais e parou, código "57014"', onde: 'GET /exames/linha/{paciente}' },
      { origem: 'servidor', titulo: 'interno: a chave não abriu', onde: 'GET /desconhecido' },
      { origem: 'tarefa', titulo: 'slow statement: execution time exceeded alert threshold: select distinct on (servidor)', onde: 'sqlx::query' },
      { origem: 'tarefa', titulo: 'qualquer coisa nova', onde: 'x' },
    ];
    expect(casos.map(tituloDe)).toEqual(['Uma tela quebrou, na Agenda', 'Uma busca demorou demais e foi cortada, nos exames', 'Um pedido falhou no servidor', 'Uma busca no banco demorou', 'Uma tarefa que roda sozinha falhou']);
    expect(ondeFoi({ origem: 'tela', onde: 'faixa' })).toBe('');
  });

  it('todo aviso de fundo do servidor tem explicação própria', () => {
    const raiz = fileURLToPath(new URL('../../../servidor/', import.meta.url));
    const fontes = (d: string): string[] => readdirSync(d, { withFileTypes: true }).flatMap((f) => (f.name === 'target' || f.name === 'tests' ? [] : f.isDirectory() ? fontes(`${d}${f.name}/`) : f.name.endsWith('.rs') ? [`${d}${f.name}`] : []));
    // Estes são de pedido ou da lotação: não viram erro de fundo.
    const FORA = ['erro interno', 'pedido falhou', '{falhou}', 'recusei pedidos'];
    const frases = fontes(raiz).flatMap((f) => [...readFileSync(f, 'utf8').split('#[cfg(test)]')[0]!.matchAll(/tracing::(?:warn|error)!\(([\s\S]*?)\);?\n/g)].map((m) => /"([^"]+)"\s*,?\s*\)?$/.exec(m[1]!.trim())?.[1] ?? ''));
    const nossas = frases.filter((f) => f && !FORA.some((x) => f.includes(x)));
    expect(nossas.length).toBeGreaterThan(40);
    expect(nossas.filter((f) => !conhecido(f))).toEqual([]);
  });

  it('o botão leva a uma tela que existe', () => {
    const velhos = ['planos', 'assinaturas', 'provedores'];
    const fonte = readFileSync(new URL('./explica.ts', import.meta.url), 'utf8');
    const destinos = [...fonte.matchAll(/\bh: '([a-z]+)'/g)].map((m) => m[1]!);
    expect(destinos.length).toBeGreaterThan(5);
    expect(destinos.filter((h) => !velhos.includes(h) && !TELAS.some((t) => t.v === h))).toEqual([]);
  });
});
