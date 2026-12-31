// @vitest-environment happy-dom
import { readFileSync } from 'node:fs';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cuidaDasPecas, pecaEsperada, temTrabalho, type Porque } from './pecaVelha';

let recarregou: ReturnType<typeof vi.fn>;
let ditos: Porque[];
let botao: () => void;
let responde: boolean;
const FALTOU = new TypeError('error loading dynamically imported module: https://painel.exemplo/pecas/Visao-velha.js');
const some = async (): Promise<void> => {
  dispatchEvent(new Event('vite:preloadError'));
  await vi.advanceTimersByTimeAsync(0);
};
function escreve(html: string, valor: string): HTMLElement {
  document.body.innerHTML = html;
  const c = document.body.querySelector<HTMLInputElement>('[data-c]')!;
  c.value = valor;
  c.dispatchEvent(new Event('input', { bubbles: true }));
  return c;
}
beforeEach(() => {
  vi.useFakeTimers();
  sessionStorage.clear();
  document.body.innerHTML = '';
  [ditos, responde] = [[], true];
  recarregou = vi.fn();
  vi.spyOn(location, 'reload').mockImplementation(recarregou as () => void);
  vi.stubGlobal('fetch', vi.fn(async () => { if (!responde) throw new TypeError('sem rede'); return { ok: true }; }));
});
afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});
// Um ouvinte por página, como de verdade.
cuidaDasPecas('/', (q, atualiza) => {
  ditos.push(q);
  botao = atualiza;
});

describe('versão nova no ar com a tela aberta', () => {
  it('nada escrito: a tela se atualiza sozinha, e várias peças que faltam juntas valem por uma', async () => {
    dispatchEvent(new Event('vite:preloadError'));
    await some();
    expect(recarregou).toHaveBeenCalledTimes(1);
    expect(ditos).toEqual([]);
  });
  it('com texto numa janela, não recarrega: avisa, e o botão atualiza quando a pessoa quer', async () => {
    escreve('<dialog open><input data-c></dialog>', 'Rua das Flores, 12');
    await some();
    expect(recarregou).not.toHaveBeenCalled();
    expect(ditos).toEqual(['versao']);
    botao();
    expect(recarregou).toHaveBeenCalledTimes(1);
  });
  it('faltou de novo depois de recarregar: não entra em laço, e não fica calada', async () => {
    await some();
    await some();
    expect(recarregou).toHaveBeenCalledTimes(1);
    expect(ditos).toEqual(['versao']);
  });
  it('sem internet a tela fica, e o botão só recarrega depois que ela volta', async () => {
    responde = false;
    await some();
    expect(ditos).toEqual(['rede']);
    botao();
    await vi.advanceTimersByTimeAsync(0);
    expect(recarregou).not.toHaveBeenCalled();
    expect(ditos).toEqual(['rede', 'rede']);
    responde = true;
    botao();
    await vi.advanceTimersByTimeAsync(0);
    expect(recarregou).toHaveBeenCalledTimes(1);
  });
});
describe('o que se perderia', () => {
  it('conta texto, e não conta busca, senha, campo vazio nem campo que já saiu da tela', () => {
    escreve('<textarea data-c></textarea>', 'Dor há dois dias');
    expect(temTrabalho()).toBe(true);
    document.body.innerHTML = '';
    expect(temTrabalho()).toBe(false);
    escreve('<input data-c>', '  ');
    expect(temTrabalho()).toBe(false);
    escreve('<input type="search" data-c>', 'Nair');
    expect(temTrabalho()).toBe(false);
    escreve('<input type="password" data-c>', 'segredo');
    expect(temTrabalho()).toBe(false);
  });
  it('pergunta à própria tela o que falta guardar', () => {
    const segura = (e: Event): void => e.preventDefault();
    addEventListener('beforeunload', segura);
    expect(temTrabalho()).toBe(true);
    removeEventListener('beforeunload', segura);
    expect(temTrabalho()).toBe(false);
  });
});
describe('o que vai para o painel como erro', () => {
  it('peça que falta uma vez é a troca de versão; em seguida, é defeito', () => {
    expect(pecaEsperada(FALTOU, 100_000)).toBe(true);
    expect(pecaEsperada(new TypeError('x is not a function'), 100_000)).toBe(false);
    sessionStorage.setItem('silvea.recarregou', '90000');
    expect(pecaEsperada(FALTOU, 100_000)).toBe(false);
  });
});
describe('a primeira peça da página', () => {
  const chega = readFileSync('public/chega.js', 'utf8');
  const falha = (): void => {
    const s = document.createElement('script');
    s.type = 'module';
    document.head.append(s);
    s.dispatchEvent(new Event('error'));
  };
  it('tenta mais duas vezes e então diz, em vez de ficar em branco', async () => {
    for (let i = 1; i <= 2; i++) {
      document.body.innerHTML = '<div id="app"></div>';
      new Function(chega)();
      falha();
      await vi.advanceTimersByTimeAsync(3000);
      expect(document.body.textContent).toBe('');
    }
    expect(recarregou).toHaveBeenCalled();
    recarregou.mockClear();
    document.body.innerHTML = '<div id="app"></div>';
    new Function(chega)();
    falha();
    await vi.advanceTimersByTimeAsync(5000);
    expect(recarregou).not.toHaveBeenCalled();
    expect(document.querySelector('[role=alert]')?.textContent).toMatch(/tente de novo/);
    expect(document.querySelector('button')?.textContent).toBe('Tentar de novo');
  });
  it('com a tela desenhada, não mexe em nada', async () => {
    document.body.innerHTML = '<div id="app"><p>agenda</p></div>';
    new Function(chega)();
    falha();
    await vi.advanceTimersByTimeAsync(5000);
    expect(recarregou).not.toHaveBeenCalled();
    expect(document.body.textContent).toBe('agenda');
  });
});
