import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import { leRemedios } from '../atendimento/le';
import { DoTexto } from './doTexto.svelte';
import { deixaFora, mesmoNome, volta } from './ficou';
import { doisNoNome } from './outro';
import { prontos } from './separa';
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
  it('"+" e "com" são o mesmo antibiótico', () => expect([mesmoNome('Amoxicilina + clavulanato 875 mg + 125 mg', 'amoxicilina com clavulanato'), mesmoNome('Amoxi+clav 875/125', 'Amoxicilina com clavulanato 875 mg'), mesmoNome('Amoxicilina 500 mg', 'amoxicilina com clavulanato')]).toEqual([true, true, false]));
  it('o item diz o pedaço como foi escrito', () => expect(leRemedios('Receito losartana 50 mg 1cp/dia.').itens[0]!.dito).toMatch(/1cp\/dia/));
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
  const nada = { alergias: [], respondidas: [] }, sei = (nome: string, trecho: string): object => ({ trecho, porque: 'nao_sei', itens: [{ nome, como: '', trecho }] });
  afterEach(() => {
    foram.length = 0;
    vi.unstubAllGlobals();
  });

  it('a marca que a tela não conhece aparece, e sobe o texto antes de perguntar', async () => {
    const x = await abre('Olho seco. Vou passar lacrifilm.', { ...nada, faltam: [sei('Lacrifilm', 'Vou passar lacrifilm')] });
    expect(foram).toEqual(['salvou', 'GET /atendimentos/a1/relido', 'GET /atendimentos/a1/trechos']);
    expect(x.ficou([])).toMatchObject([{ nome: 'Lacrifilm', trecho: 'Vou passar lacrifilm', como: '', entendi: true }]);
    expect(x.ficou(['Lacrifilm 15 mL'])).toEqual([]);
  });
  it('duas marcas na mesma frase são uma linha, que fica até a segunda', async () => {
    const trecho = 'Vou passar lacrifilm e lacrilube';
    const x = await abre(`${trecho}.`, { ...nada, faltam: [sei('Lacrifilm', trecho), sei('Lacrilube', trecho)] }, 'a3');
    expect(x.ficou([]).map((y) => y.nome)).toEqual(['Lacrifilm']);
    expect(x.ficou(['Lacrifilm']).map((y) => y.nome)).toEqual(['Lacrilube']);
    expect(x.ficou(['Lacrifilm', 'Lacrilube'])).toEqual([]);
  });
  it('o que a tela já leu não aparece duas vezes', async () => {
    const t = 'Receito losartana 50 mg 1 comprimido por dia.';
    const x = await abre(t, { ...nada, faltam: [sei('losartana 50 mg', 'Receito losartana 50 mg 1 comprimido por dia')] }, 'a2');
    expect(x.ficou([])).toHaveLength(1);
    for (const y of x.ficou([])) deixaFora('a2', y);
    expect(x.ficou([])).toEqual([]);
  });
  it('"Não é para a receita" fica na consulta, e a tela não pergunta mais', async () => {
    const t = 'Prescrevo Zarbinol 20 mg 1 cp à noite.', x = await abre(t, { ...nada, faltam: [{ trecho: 'Prescrevo Zarbinol 20 mg 1 cp à noite', porque: 'nao_sei', itens: [] }] }, 'a5');
    expect(x.ficou([])).toMatchObject([{ nome: 'Zarbinol 20 mg', entendi: true }]);
    relido = { ...nada, faltam: [] };
    await x.naoVai(x.ficou([]));
    expect(foram).toContain('POST /atendimentos/a5/trechos {"trechos":["Prescrevo Zarbinol 20 mg 1 cp à noite"]}');
    expect(x.ficou([])).toEqual([]);
    // Desfeita a resposta, o servidor volta a perguntar, e a tela também.
    relido = { ...nada, faltam: [{ trecho: 'Prescrevo Zarbinol 20 mg 1 cp à noite', porque: 'nao_sei', itens: [] }] };
    await x.rele();
    expect(x.ficou([])).toHaveLength(1);
  });
  it('a correção responde-se com a leitura escolhida, e não com o papel que ainda leva o "digo"', async () => {
    const x = await abre('Prescrevo dipirona 1 g por 5 dias, digo, 7 dias.', null, 'a6'), [q] = x.ficou([]);
    expect([q?.porque, q?.leituras?.length]).toEqual(['corrige', 2]);
    expect(x.ficou([{ nome: 'Dipirona 1 g', trecho: q!.frase, frase: 'por 5 dias, digo, 7 dias' }])).toHaveLength(1);
    expect(x.ficou([{ nome: 'Dipirona 1 g', trecho: q!.frase, frase: 'por 7 dias' }])).toEqual([]);
  });
  it('o que já usa não pergunta e não some: aparece com o motivo, e entra num toque', async () => {
    const x = await abre('Em uso de losartana 50 mg. Prescrevo dipirona 1 g se dor.', null, 'a7');
    expect(x.fora([])).toMatchObject([{ diz: 'já usa', itens: [{ nome: 'losartana 50 mg' }] }]);
    expect(x.fora([{ nome: 'Losartana 50 mg', trecho: x.fora([])[0]!.trecho }])).toEqual([]);
  });
  it('a frase colada ao remédio vai com ele, ou aparece fora: nunca some', async () => {
    const d = new DoTexto('p', 'e');
    await d.le(() => 'Receito levonorgestrel 1 cp por dia. Início no primeiro dia da menstruação. Proibido fumar. Retorno em 30 dias.');
    expect(d.agora('levonorgestrel')?.como).toBe('1 cp por dia. Início no primeiro dia da menstruação');
    expect(d.ficou([{ nome: 'Levonorgestrel', trecho: d.agora('levonorgestrel')!.trecho }])).toEqual([]);
    const f = d.fora([]);
    expect(f).toEqual([{ trecho: 'Proibido fumar', diz: 'não entrou', itens: [] }]);
    expect(d.fora([{ nome: 'Proibido fumar', trecho: 'Proibido fumar' }])).toEqual([]);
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
