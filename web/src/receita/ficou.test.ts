import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import { leRemedios } from '../atendimento/le';
import { DoTexto } from './doTexto.svelte';
import { deixaFora, mesmoNome, volta } from './ficou';
import { completa, dicas, leInstrucao, comoTomar } from './leitura';
import { doisNoNome, prontos } from './separa';
import { tituloDe } from './avisa';

beforeAll(() => prontos());
const de = async (t: string, nomes: string[] = [], onde = t): Promise<string[]> => {
  const x = new DoTexto('nair', onde);
  await x.le(() => t);
  return x.ficou(nomes).map((y) => y.trecho.toLowerCase());
};

describe('o que o texto manda tomar e não está na receita aparece', () => {
  it.each(['Prescrevo Amoxi+clav 875/125 1cp de 12/12h por 7 dias.', 'Passar Nebacetin no local 2x/dia.', 'Lacrifilm 1 gota em cada olho 4x ao dia.', 'Vitamina D 50.000 1x por semana.', 'Prednisona 40mg/dia por 5 dias; salbutamol 2 jatos se falta de ar.'])('%s', async (t) => {
    const nome = /amoxi|nebacetin|lacrifilm|vitamina d|salbutamol/i.exec(t)![0].toLowerCase();
    expect((await de(t)).join(' | ')).toContain(nome);
  });
  it('o que já está na receita não se repete, com ou sem o tamanho', async () => {
    const t = 'Receito losartana 50 mg 1 comprimido por dia, uso contínuo.';
    expect(await de(t)).toHaveLength(1);
    expect(await de(t, ['Losartana potássica 50 mg'])).toEqual([]);
  });
  it('deixar de fora vale até desfazer', async () => {
    const t = 'Receito losartana 50 mg 1 comprimido por dia.', x = new DoTexto('nair', 'c1');
    await x.le(() => t);
    const [y] = x.ficou([]);
    deixaFora('c1', y!);
    expect(x.ficou([])).toEqual([]);
    volta('c1', y!);
    expect(x.ficou([])).toHaveLength(1);
  });
  it('vitamina D e vitamina B12 são dois remédios', () => expect([mesmoNome('Vitamina D 1000 UI', 'vitamina B12'), mesmoNome('Dipirona 500 mg', 'dipirona')]).toEqual([false, true]));
  it('o item diz o pedaço como foi escrito', () => expect(leRemedios('Receito losartana 50 mg 1cp/dia.').itens[0]!.dito).toMatch(/1cp\/dia/));
});

describe('a sugestão tocada nunca põe a dose duas vezes', () => {
  it.each(['1cp de 12 em 12 horas uso contínuo', '1 cp 12/12h', '1 comp de 8/8h', '1 cpr 2x/dia', '1/2 cp 2x/dia por 30d', '1 cp 1x/dia 30d'])('%s', (t) => {
    let f = t;
    for (let n = 0; n < 4; n++) {
      const d = dicas(leInstrucao(f), 'comprimido', false)[0];
      if (!d) break;
      f = completa(f, d);
    }
    const papel = comoTomar({ nome: 'Losartana 50 mg', unidade: 'comprimido', instrucao: f, dose: leInstrucao(f).dose, vezes: leInstrucao(f).vezes, dias: null, continuo: false, se_precisar: false } as never);
    expect(papel.match(/(?<![a-z])(?:comprimidos?|comp|cpr?)(?![a-z])/gi), papel).toHaveLength(1);
  });
  it('as abreviações do dia são lidas', () => {
    const l = (t: string) => { const x = leInstrucao(t); return [x.dose, x.vezes, x.dias]; };
    expect([l('1 cp 2x/dia por 30d'), l('1 comp 12/12h 7d'), l('1/2 cpr 1x/dia por 30 dias')]).toEqual([[1, 2, 30], [1, 2, 7], [0.5, 1, 30]]);
  });
  it('número sem dono segura a sugestão de dose', () => expect(dicas(leInstrucao('2 7 de 8 em 8 horas'), 'comprimido', false).map((d) => d.t).join()).not.toMatch(/1 comprimido/));
});

describe('dois remédios no nome de um item', () => {
  it('separados por vírgula ou linha, a Silvea vê e diz quais são', () => {
    expect(doisNoNome('Dipirona 500 mg, amoxicilina 500 mg')).toEqual({ um: 'Dipirona 500 mg', outro: 'amoxicilina 500 mg' });
    expect(doisNoNome('Losartana 50 mg\nomeprazol 20 mg')).toMatchObject({ outro: 'omeprazol 20 mg' });
  });
  it('um remédio só, mistura conhecida e fórmula não são dois', () => {
    for (const t of ['Dipirona 500 mg', 'Losartana + hidroclorotiazida 50/12,5 mg', 'Fórmula: dipirona 300 mg, cafeína 30 mg', 'Amoxicilina 500 mg, cápsula', 'Dipirona 500 mg, 20 comprimidos']) expect(doisNoNome(t), t).toBeNull();
  });
  it('juntos por "+" ou mal escritos, quem diz é o servidor', () => expect(doisNoNome('Dipirona 500 mg + amoxacilina 500 mg', { um: 'Dipirona 500 mg', outro: 'amoxacilina 500 mg' })).toEqual({ um: 'Dipirona 500 mg', outro: 'amoxacilina 500 mg' }));
  it('o aviso de ritmo não se chama alergia', () => expect(tituloDe({ id: 'dose:x', tipo: 'ritmo', trava: true })).not.toMatch(/alergia/i));
});

describe('o que o servidor lê a mais no texto', () => {
  let relido: Record<string, unknown> | null = null;
  const foram: string[] = [];
  const abre = async (t: string, r: typeof relido, c = 'a1'): Promise<DoTexto> => {
    relido = r;
    vi.stubGlobal('fetch', async (u: string, o?: RequestInit) => {
      foram.push(`${o?.method ?? 'GET'} ${String(u).replace(/^.*v1/, '')} ${typeof o?.body === 'string' ? o.body : ''}`.trim());
      return o?.method === 'POST' ? new Response(null, { status: 204 }) : new Response(JSON.stringify(relido ?? {}), { status: relido ? 200 : 500, headers: { 'content-type': 'application/json' } });
    });
    const x = new DoTexto('teresa', c, c);
    await x.le(() => t, async () => void foram.push('salvou'));
    return x;
  };
  const nada = { citados: [], alergias: [], respondidas: [] };
  afterEach(() => {
    foram.length = 0;
    vi.unstubAllGlobals();
  });

  it('a marca que a tela não conhece aparece, e sobe o texto antes de perguntar', async () => {
    const x = await abre('Olho seco. Vou passar lacrifilm.', { ...nada, citados: [{ nome: 'Lacrifilm', trecho: 'Vou passar lacrifilm' }] });
    expect(foram).toEqual(['salvou', 'GET /atendimentos/a1/relido']);
    expect(x.ficou([])).toEqual([{ nome: 'Lacrifilm', trecho: 'Vou passar lacrifilm', como: '', entendi: true }]);
    expect(x.ficou(['Lacrifilm 15 mL'])).toEqual([]);
    expect([x.cobre({ id: 'citado:lacrifilm' }), x.cobre({ id: 'citado:dipirona,lacrifilm' }), x.cobre({ id: 'dose:1' })]).toEqual([true, false, false]);
  });
  it('duas marcas na mesma frase são uma linha, que fica até a segunda', async () => {
    const trecho = 'Vou passar lacrifilm e lacrilube';
    const x = await abre(`${trecho}.`, { ...nada, citados: [{ nome: 'Lacrifilm', trecho }, { nome: 'Lacrilube', trecho }] }, 'a3');
    expect(x.ficou([]).map((y) => y.nome)).toEqual(['Lacrifilm']);
    expect(x.ficou(['Lacrifilm']).map((y) => y.nome)).toEqual(['Lacrilube']);
    expect(x.ficou(['Lacrifilm', 'Lacrilube'])).toEqual([]);
  });
  it('o que a tela já leu não aparece duas vezes', async () => {
    const t = 'Receito losartana 50 mg 1 comprimido por dia.';
    const x = await abre(t, { ...nada, citados: [{ nome: 'Losartana', trecho: 'Receito losartana 50 mg' }] }, 'a2');
    expect(x.ficou([])).toHaveLength(1);
    expect(x.citou(x.ficou([])[0]!)).toBe(true);
    for (const y of x.ficou([])) deixaFora('a2', y);
    expect(x.ficou([])).toEqual([]);
  });
  it('a alergia respondida em outro aparelho não volta, e a frase nova volta', async () => {
    const t = 'Mãe refere alergia a penicilina.';
    expect((await abre(t, nada)).alergias([]).tem.map((s) => s.toLowerCase())).toEqual(['penicilina']);
    expect((await abre(t, { ...nada, respondidas: ['penicilina'] })).alergias([]).tem).toEqual([]);
    const x = await abre(t, nada);
    await x.naoEhDele('Penicilina');
    expect(foram).toContain('POST /atendimentos/a1/alergias-de-outro {"substancia":"Penicilina"}');
    expect(x.alergias([]).tem).toEqual([]);
    expect((await abre('Ela tem alergia a penicilina.', { ...nada, alergias: ['Penicilina'] })).alergias([]).tem).toEqual(['Penicilina']);
  });
  it('sem o servidor, fica a leitura da tela', async () => {
    const x = await abre('Alergia a dipirona.', null);
    expect([x.estado, x.alergias([]).tem.map((s) => s.toLowerCase())]).toEqual(['pronto', ['dipirona']]);
  });
});
