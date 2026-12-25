import { readFileSync } from 'node:fs';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { lembrada, muda } from './tela';

const pinta = readFileSync('public/tela.js', 'utf8');
let guarda: Map<string, string>;
let noite: { matches: boolean; addEventListener: (n: string, f: () => void) => void };
let virou: () => void;
let escura: boolean;
const barra = { content: '' };

beforeEach(() => {
  guarda = new Map();
  escura = false;
  noite = { matches: false, addEventListener: (_, f) => void (virou = f) };
  const ouve = new EventTarget();
  vi.stubGlobal('localStorage', { getItem: (k: string) => guarda.get(k) ?? null, setItem: (k: string, v: string) => void guarda.set(k, v), removeItem: (k: string) => void guarda.delete(k) });
  vi.stubGlobal('matchMedia', () => noite);
  vi.stubGlobal('addEventListener', ouve.addEventListener.bind(ouve));
  vi.stubGlobal('dispatchEvent', ouve.dispatchEvent.bind(ouve));
  vi.stubGlobal('document', { documentElement: { toggleAttribute: (_: string, v: boolean) => void (escura = v) }, querySelector: () => barra });
});
afterEach(() => vi.unstubAllGlobals());
const abre = (): void => void new Function(pinta)();

test('quem não escolheu fica na clara, mesmo com o aparelho escuro', () => {
  noite.matches = true;
  abre();
  expect(lembrada()).toBe('clara');
  expect(escura).toBe(false);
  expect(barra.content).toBe('#ffffff');
});

test('a escolha pinta na hora e continua na próxima vez que abre', () => {
  abre();
  muda('escura');
  expect(escura).toBe(true);
  escura = false;
  abre();
  expect(escura).toBe(true);
  muda('clara');
  expect(escura).toBe(false);
  expect(guarda.size).toBe(0);
});

test('como o aparelho acompanha a noite dele', () => {
  abre();
  muda('aparelho');
  expect(escura).toBe(false);
  noite.matches = true;
  virou();
  expect(escura).toBe(true);
});

test('navegador que não guarda fica na clara e não quebra', () => {
  const nega = (): never => {
    throw new Error('negado');
  };
  vi.stubGlobal('localStorage', { getItem: nega, setItem: nega, removeItem: nega });
  abre();
  muda('escura');
  expect(lembrada()).toBe('clara');
  expect(escura).toBe(false);
});
