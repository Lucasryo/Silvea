import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { AoVivo, ESQUECIDA, MUDO, type Fio } from './aovivo';
import { depoisDe, espera } from './espera';
import { uuid7 } from './id';
import { ErroApi, pede, quandoChegar, quandoPerderSessao } from './api';
import { demora, idade, instante, partes, segunda, semDomingo, somaDias } from './tempo';
import { iniciais, primeiro } from './texto';
import { destino } from './volta';

describe('uuid v7', () => {
  it('tem a hora na frente, versão 7 e ordem', () => {
    const a = uuid7(1_700_000_000_000);
    expect(a).toMatch(/^018bcfe5-6800-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/);
    expect(uuid7(1_700_000_000_001) > a).toBe(true);
    expect(uuid7()).not.toBe(uuid7());
  });
});

describe('esperas', () => {
  it('cresce, tem teto e espalha', () => {
    expect(espera(0, 1000, 30_000, () => 0)).toBe(500);
    expect(espera(0, 1000, 30_000, () => 1)).toBe(2000);
    expect(espera(20, 1000, 30_000, () => 0)).toBe(15_000);
    expect(depoisDe(2, () => 0)).toBe(2000);
    expect(depoisDe(2, () => 1)).toBe(6000);
  });
});

describe('tempo na hora da clínica', () => {
  const SP = 'America/Sao_Paulo';
  it('vai e volta', () => {
    expect(partes('2026-12-21T13:20:00Z', SP)).toEqual({ dia: '2026-12-21', min: 620 });
    expect(partes('2026-12-22T01:00:00Z', SP)).toEqual({ dia: '2026-12-21', min: 1320 });
    expect(instante('2026-12-21', 620, SP)).toBe('2026-12-21T13:20:00Z');
    expect(instante('2026-07-01', 0, 'America/New_York')).toBe('2026-07-01T04:00:00Z');
    // Dia em que o relógio adianta.
    expect(instante('2026-03-08', 600, 'America/New_York')).toBe('2026-03-08T14:00:00Z');
  });
  it('semana começa na segunda', () => {
    expect(segunda('2026-12-27')).toBe('2026-12-21');
    expect(segunda('2026-12-21')).toBe('2026-12-21');
    expect(somaDias('2026-12-31', 1)).toBe('2027-01-01');
    expect(['2026-12-27', '2026-12-26'].map(semDomingo)).toEqual(['2026-12-28', '2026-12-26']);
  });
  it('idade antes e depois do aniversário', () => {
    expect(idade('1968-05-14', '2026-12-21')).toBe(58);
    expect(idade('1968-12-22', '2026-12-21')).toBe(57);
  });
});

it('a espera é dita como o servidor diz, e nunca em milhares de segundos', () => {
  for (const [s, t] of [[0, '1 segundo'], [60, '60 segundos'], [91, '2 minutos'], [300, '5 minutos'], [3600, '1 hora'], [3601, '1 hora e 1 minuto'], [19_200, '5 horas e 20 minutos']] as const) expect(demora(s)).toBe(t);
});
describe('texto', () => {
  it('tira o título do nome', () => {
    expect(primeiro('Dra. Marina Falcão')).toBe('Marina');
    // Sem o ponto, o título continua sendo título. Nome que começa igual não perde pedaço.
    expect(['dr otavio lins', 'DRA Sônia', 'Dr Davi', 'enf paula', 'Doutora Lia', 'Drauzio Lins', 'Enzo Prado', 'Dr'].map(primeiro)).toEqual(['Otavio', 'Sônia', 'Davi', 'Paula', 'Lia', 'Drauzio', 'Enzo', 'Dr']);
    expect([iniciais('dr otavio lins'), iniciais('Dra. Marina Falcão')]).toEqual(['OL', 'MF']);
    expect(iniciais('Enf. Paula Reis')).toBe('PR');
    expect([iniciais('Maria (mãe)'), iniciais('💚 Joana'), iniciais('Ângela d’Ávila'), iniciais('')]).toEqual(['MM', 'J', 'ÂD', '']);
  });
  it('depois de entrar só volta para dentro', () => {
    expect(destino('/agenda?dia=2026-12-21')).toBe('/agenda?dia=2026-12-21');
    const ia = '/ligar-ia?client_id=https%3A%2F%2Fexemplo.com%2Fx.json&scope=agenda.ler+agenda.marcar&state=a~b:c';
    expect(destino(ia)).toBe(ia);
    for (const ruim of ['//mal.exemplo', 'https://mal.exemplo', '/\\mal', '/entrar?volta=/x', null]) expect(destino(ruim)).toBe('/');
  });
});

describe('cliente da API', () => {
  beforeEach(() => void vi.useFakeTimers());
  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });
  const resposta = (status: number, corpo: unknown, h: Record<string, string> = {}): Response => new Response(JSON.stringify(corpo), { status, headers: h });

  it('escrita leva a marca e o corpo', async () => {
    const f = vi.fn(async (_u: string, _i: RequestInit) => resposta(200, { ok: 1 }));
    vi.stubGlobal('fetch', f);
    await pede('POST', '/x', { a: 1 });
    expect(f.mock.calls[0]?.[0]).toBe('/api/v1/x');
    expect(f.mock.calls[0]?.[1].headers).toMatchObject({ 'x-silvea': '1', 'content-type': 'application/json' });
  });
  it('cheio espera o que o servidor pediu e repete', async () => {
    const f = vi.fn().mockResolvedValueOnce(resposta(503, { erro: { codigo: 'cheio', mensagem: 'm' } }, { 'retry-after': '2' })).mockResolvedValue(resposta(200, 7));
    vi.stubGlobal('fetch', f);
    const p = pede<number>('GET', '/x');
    await vi.advanceTimersByTimeAsync(1999);
    expect(f).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(5000);
    expect(await p).toBe(7);
  });
  it('avisa que o servidor respondeu só quando ele respondeu', async () => {
    const chegou = vi.fn();
    quandoChegar(chegou);
    vi.stubGlobal('fetch', vi.fn().mockRejectedValue(new TypeError('rede')));
    await expect(pede('POST', '/x', {})).rejects.toMatchObject({ codigo: 'sem_conexao' });
    expect(chegou).not.toHaveBeenCalled();
    vi.stubGlobal('fetch', vi.fn(async () => resposta(200, 7)));
    await pede('GET', '/x');
    expect(chegou).toHaveBeenCalledOnce();
    quandoChegar(() => {});
  });
  it('escrita que não sabe repetir falha na primeira queda', async () => {
    const f = vi.fn().mockRejectedValue(new TypeError('rede'));
    vi.stubGlobal('fetch', f);
    await expect(pede('POST', '/x', {})).rejects.toMatchObject({ codigo: 'sem_conexao' });
    expect(f).toHaveBeenCalledTimes(1);
  });
  it('o servidor saiu do ar no meio da gravação: só vai de novo o que sabe repetir', async () => {
    const f = vi.fn(async () => new Response('<h1>502 Bad Gateway</h1>', { status: 502 }));
    vi.stubGlobal('fetch', f);
    const p = pede('POST', '/x', {}).then(() => null, (e: ErroApi) => e);
    await vi.advanceTimersByTimeAsync(10_000);
    expect(await p).toMatchObject({ codigo: 'sem_conexao', message: expect.stringMatching(/confira se já valeu/) });
    expect(f).toHaveBeenCalledTimes(1);
    f.mockImplementationOnce(async () => new Response('', { status: 502 })).mockImplementationOnce(async () => resposta(200, 7));
    const q = pede<number>('POST', '/x', {}, { repete: true });
    await vi.advanceTimersByTimeAsync(10_000);
    expect(await q).toBe(7);
  });
  /** Responde como o navegador: só acaba quando desistem dele. */
  const parada = (_u: string, i: RequestInit): Promise<Response> => new Promise((_, nao) => i.signal!.addEventListener('abort', () => nao(new DOMException('', 'AbortError'))));
  it('internet que parou sem cair: a escrita desiste em um minuto e diz que pode ter valido', async () => {
    const f = vi.fn(parada);
    vi.stubGlobal('fetch', f);
    const p = pede('POST', '/x', {}).then(() => null, (e: ErroApi) => e);
    await vi.advanceTimersByTimeAsync(59_000);
    let acabou = false;
    void p.then(() => (acabou = true));
    await vi.advanceTimersByTimeAsync(0);
    expect(acabou).toBe(false);
    await vi.advanceTimersByTimeAsync(1_000);
    expect(await p).toMatchObject({ codigo: 'sem_conexao', message: expect.stringMatching(/confira se já valeu/) });
    expect(f).toHaveBeenCalledTimes(1);
  });
  it('a leitura parada tenta de novo sozinha', async () => {
    const f = vi.fn(parada).mockImplementationOnce(parada).mockImplementationOnce(async () => resposta(200, 7));
    vi.stubGlobal('fetch', f);
    const p = pede<number>('GET', '/x');
    await vi.advanceTimersByTimeAsync(25_000);
    expect(await p).toBe(7);
  });
  it('quem desistiu do pedido recebe a desistência, e não erro de internet', async () => {
    vi.stubGlobal('fetch', vi.fn(parada));
    const c = new AbortController();
    const p = pede('GET', '/x', undefined, { sinal: c.signal }).catch((e: Error) => e.name);
    c.abort();
    expect(await p).toBe('AbortError');
  });
  it('a resposta cortada no meio é queda da internet, e a leitura repete', async () => {
    const cortada = (): Response => new Response(new ReadableStream({ start: (c) => c.error(new TypeError('network error')) }), { status: 200, headers: { etag: 'a' } });
    const f = vi.fn().mockImplementationOnce(async () => cortada()).mockResolvedValue(resposta(200, 7));
    vi.stubGlobal('fetch', f);
    const p = pede<number>('GET', '/x', undefined, { etiqueta: { v: '' } });
    await vi.advanceTimersByTimeAsync(3000);
    expect(await p).toBe(7);
    // A etiqueta da que não chegou inteira não vale: senão o servidor diria que já temos.
    expect((f.mock.calls[1]?.[1] as RequestInit).headers).not.toHaveProperty('if-none-match');
    f.mockImplementation(async () => cortada());
    await expect(pede('POST', '/x', {})).rejects.toMatchObject({ codigo: 'sem_conexao' });
  });
  it('401 avisa que a sessão acabou, menos ao entrar', async () => {
    const saiu = vi.fn();
    quandoPerderSessao(saiu);
    vi.stubGlobal('fetch', vi.fn(async () => resposta(401, { erro: { codigo: 'sem_sessao', mensagem: 'm' } })));
    await expect(pede('GET', '/x')).rejects.toBeInstanceOf(ErroApi);
    expect(saiu).toHaveBeenCalledTimes(1);
    await expect(pede('POST', '/entrar', {}, { publica: true })).rejects.toBeInstanceOf(ErroApi);
    expect(saiu).toHaveBeenCalledTimes(1);
  });
});

describe('ao vivo', () => {
  beforeEach(() => void vi.useFakeTimers());
  afterEach(() => void vi.useRealTimers());
  class Falso implements Fio {
    onopen: Fio['onopen'] = null;
    onerror: Fio['onerror'] = null;
    fechado = false;
    ouve = new Map<string, (e: MessageEvent<string>) => void>();
    addEventListener(t: string, f: (e: MessageEvent<string>) => void): void {
      this.ouve.set(t, f);
    }
    close(): void {
      this.fechado = true;
    }
  }
  function monta() {
    const fios: Falso[] = [];
    const confere = vi.fn(async () => {});
    const vivo = new AoVivo({ abre: () => (fios.push(new Falso()), fios.at(-1)!), confere, sorte: () => 0.5 });
    return { fios, vivo, confere };
  }
  const E = {} as Event;

  it('entrega o aviso e para quando a pessoa larga', () => {
    const { fios, vivo } = monta();
    const f = vi.fn();
    const larga = vivo.ouve('compromisso', f);
    vivo.liga();
    fios[0]!.ouve.get('compromisso')!({ data: '{"id":"a"}' } as MessageEvent<string>);
    larga();
    fios[0]!.ouve.get('compromisso')!({ data: '{"id":"b"}' } as MessageEvent<string>);
    expect(f.mock.calls).toEqual([[{ id: 'a' }]]);
  });
  it('cai, volta sozinho com espera crescente e manda recarregar', async () => {
    const { fios, vivo, confere } = monta();
    const recarrega = vi.fn();
    vivo.ouve('recarregue', recarrega);
    vivo.liga();
    fios[0]!.onopen?.(E);
    expect(recarrega).not.toHaveBeenCalled();
    for (let i = 0; i < 3; i++) {
      fios.at(-1)!.onerror?.(E);
      await vi.advanceTimersByTimeAsync(60_000);
    }
    expect(fios).toHaveLength(4);
    expect(confere).toHaveBeenCalledTimes(1);
    fios.at(-1)!.onopen?.(E);
    expect(recarrega).toHaveBeenCalledTimes(1);
  });
  it('o banco voltou: cada tela na sua hora, e pedido repetido na espera é uma busca só', async () => {
    const { fios, vivo } = monta();
    const recarrega = vi.fn();
    vivo.ouve('recarregue', recarrega);
    vivo.liga();
    fios[0]!.onopen?.(E);
    const pede = (data: string): void => fios[0]!.ouve.get('recarregue')!({ data } as MessageEvent<string>);
    pede('{"espalha":4000}');
    await vi.advanceTimersByTimeAsync(1999);
    pede('{"espalha":4000}');
    expect(recarrega).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(4001);
    expect(recarrega).toHaveBeenCalledTimes(1);
    // Bloqueio, nome novo e marcação desfeita vêm sem o campo: na hora, e a busca que esperava vai junto.
    pede('{"espalha":4000}');
    pede('{}');
    expect(recarrega).toHaveBeenCalledTimes(2);
    await vi.advanceTimersByTimeAsync(4000);
    expect(recarrega).toHaveBeenCalledTimes(2);
    // O fio caiu durante a espera e voltou antes dela: a volta busca na hora, e só ela.
    pede('{"espalha":4000}');
    fios[0]!.onerror?.(E);
    vivo.acorda();
    await vi.advanceTimersByTimeAsync(500);
    fios[1]!.onopen?.(E);
    await vi.advanceTimersByTimeAsync(4000);
    expect(recarrega).toHaveBeenCalledTimes(3);
  });
  it('quem saiu não busca mais nada', () => {
    const { fios, vivo } = monta();
    vivo.liga();
    fios[0]!.onopen?.(E);
    fios[0]!.ouve.get('recarregue')!({ data: '{"espalha":4000}' } as MessageEvent<string>);
    expect(vi.getTimerCount()).toBe(1);
    vivo.desliga();
    expect(vi.getTimerCount()).toBe(0);
  });
  it('fio que para sem avisar é trocado, e a tela busca de novo', async () => {
    const { fios, vivo } = monta();
    const recarrega = vi.fn();
    vivo.ouve('recarregue', recarrega);
    vivo.liga();
    fios[0]!.onopen?.(E);
    // Servidor de antes não dá sinal com nome: parado ali é o normal.
    await vi.advanceTimersByTimeAsync(MUDO * 3);
    expect(fios).toHaveLength(1);
    const sinal = (): void => fios[0]!.ouve.get('vivo')!({ data: '{}' } as MessageEvent<string>);
    for (let i = 0; i < 5; i++) {
      sinal();
      await vi.advanceTimersByTimeAsync(20_000);
    }
    expect(fios).toHaveLength(1);
    await vi.advanceTimersByTimeAsync(MUDO);
    expect([fios.length, fios[0]!.fechado]).toEqual([2, true]);
    fios[1]!.onopen?.(E);
    expect(recarrega).toHaveBeenCalledTimes(1);
  });
  it('a internet voltou: abre logo, sem esperar a vez', async () => {
    const { fios, vivo } = monta();
    vivo.liga();
    for (let i = 0; i < 6; i++) {
      fios.at(-1)!.onerror?.(E);
      if (i < 5) await vi.advanceTimersByTimeAsync(60_000);
    }
    vivo.acorda();
    await vi.advanceTimersByTimeAsync(1000);
    expect(fios).toHaveLength(7);
  });
  it('caiu muitas vezes: quem volta a olhar não espera a vez', async () => {
    const { fios, vivo } = monta();
    vivo.liga();
    for (let i = 0; i < 6; i++) {
      fios.at(-1)!.onerror?.(E);
      if (i < 5) await vi.advanceTimersByTimeAsync(60_000);
    }
    vivo.visivel(true);
    await vi.advanceTimersByTimeAsync(1000);
    expect(fios).toHaveLength(7);
  });
  it('sinais seguidos de que a internet voltou não empurram a hora, e com o fio aberto não fazem nada', async () => {
    const { fios, vivo } = monta();
    vivo.liga();
    fios[0]!.onopen?.(E);
    vivo.acorda();
    await vi.advanceTimersByTimeAsync(5000);
    expect(fios).toHaveLength(1);
    fios[0]!.onerror?.(E);
    for (let i = 0; i < 6; i++) {
      vivo.acorda();
      await vi.advanceTimersByTimeAsync(100);
    }
    expect(fios).toHaveLength(2);
    // Caiu de novo: a hora volta a valer para a próxima vez.
    fios[1]!.onerror?.(E);
    vivo.acorda();
    await vi.advanceTimersByTimeAsync(500);
    expect(fios).toHaveLength(3);
  });
  it('a API responde e o fio não abre: tenta no máximo a cada cinco segundos', async () => {
    const { fios, vivo } = monta();
    vivo.liga();
    for (let i = 0; i < 6; i++) {
      fios.at(-1)!.onerror?.(E);
      if (i < 5) await vi.advanceTimersByTimeAsync(60_000);
    }
    expect(fios).toHaveLength(6);
    for (let i = 0; i < 100; i++) {
      vivo.chegou();
      await vi.advanceTimersByTimeAsync(100);
      if (fios.length > 6) fios.at(-1)!.onerror?.(E);
    }
    expect(fios.length).toBeGreaterThan(6);
    expect(fios.length).toBeLessThanOrEqual(9);
  });
  it('aba esquecida fecha e reabre ao voltar', async () => {
    const { fios, vivo } = monta();
    vivo.liga();
    vivo.visivel(false);
    await vi.advanceTimersByTimeAsync(ESQUECIDA - 1);
    expect(fios[0]!.fechado).toBe(false);
    await vi.advanceTimersByTimeAsync(1);
    expect(fios[0]!.fechado).toBe(true);
    vivo.visivel(true);
    await vi.advanceTimersByTimeAsync(1000);
    expect(fios).toHaveLength(2);
  });
});
