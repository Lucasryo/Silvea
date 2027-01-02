import { describe, expect, it } from 'vitest';
import { EMPRESA, PLANOS, RESERVA } from '../../ferramentas/site-agora.mjs';
import { paginas, paraRobos } from '../../ferramentas/site.mjs';
import { cartao, frases, MOLDES, pedacos, semMarca, type CupomNoSite, type Empresa, type PlanoNoSite } from '../../ferramentas/site-planos.mjs';

const plano = (id: string, mais: Partial<PlanoNoSite> = {}): PlanoNoSite => ({ ...PLANOS.find((p) => p.id === id) ?? { id, nome: id, ate: 5, preco: 0, pessoa: null, fora: [], para: null, resolve: null, destaque: false }, ...mais });
const [essencial, clinica, rede] = PLANOS as [PlanoNoSite, PlanoNoSite, PlanoNoSite];
const texto = (h: string): string => h.replace(/<[^>]+>/g, ' ').replace(/\s+/g, ' ').trim();

/** Os mesmos casos passam pelo servidor, em `servidor/silvea/src/vitrine.rs`, que tem de escrever igual. */
const CASOS: Record<string, { planos: PlanoNoSite[]; cupom: CupomNoSite | null; empresa?: Partial<Empresa>; aberta?: boolean; areas?: string[] }> = {
  'como nasceu': { planos: PLANOS, cupom: null },
  'com preço, cupom e pessoa a mais': { planos: [{ ...essencial, preco: 19900 }, { ...clinica, ate: 5, preco: 123450, pessoa: 4900 }, { ...rede, preco: 250000, pessoa: 3990 }], cupom: { meses: 3, precos: { essencial: 15920, clinica: 98760 } }, empresa: { razao_social: 'Empresa "Inventada" & <Cia> Ltda.', cnpj: '11.222.333/0001-81', endereco: 'Rua dos Testes, 10, Cidade Fictícia', email: 'contato@silvea.exemplo', encarregado: 'Pessoa <b>Inventada</b>' } },
  'quatro planos, um sem limite e com nome torto': {
    planos: [{ ...essencial, ate: 2, preco: 100 }, { ...clinica, fora: ['repasses', 'ditado'], destaque: false }, plano('meio', { nome: 'A & B <b>"%nome%"', preco: 5005, fora: ['pix_automatico', 'vigilancia'], destaque: true, para: 'Um "teste" & <i>só</i>.' }), { ...rede, ate: null }],
    cupom: { meses: 1, precos: { meio: 4000 } },
    empresa: { endereco: 'Só o endereço, 1', encarregado: 'Outra Pessoa' },
  },
  'um plano só, sem o Assistente nem o Pix': { planos: [plano('unico', { nome: 'Único', ate: 1, preco: 90000, fora: ['assistente', 'pix_automatico', 'repasses', 'estoque', 'vigilancia', 'api'] })], cupom: { meses: null, precos: { unico: 80000 } } },
  'frase escrita sem ponto no painel': { planos: [{ ...clinica, para: 'Para a equipe que cresce junto', resolve: 'Ninguém fecha repasse em planilha' }], cupom: null },
  'entrada por pedido': { planos: [{ ...essencial, preco: 19900 }, clinica], cupom: null, aberta: false },
  'duas profissões à venda': { planos: PLANOS, cupom: null, areas: ['medica', 'terapia_ocupacional'] },
  'todas à venda': { planos: PLANOS, cupom: null, areas: (MOLDES['areas'] as [string, string][]).map(([id]) => id) },
};

describe('o painel manda no site', () => {
  it('o servidor escreve com os mesmos moldes e as mesmas contas daqui', async () => {
    // `cartoes-h2` é o `cartoes-h3` com outra letra.
    const casos = Object.entries(CASOS).map(([nome, v]) => { const x = { ...v, areas: v.areas ?? ['medica'], empresa: { ...EMPRESA, ...v.empresa } }; return { nome, ...x, sai: Object.fromEntries(Object.entries(pedacos(x)).filter(([k]) => k !== 'cartoes-h2')) }; });
    await expect(`${JSON.stringify({ moldes: MOLDES, casos }, null, 1)}\n`).toMatchFileSnapshot('./planos-prova.json');
  });

  it('mudou o número de pessoas no painel, mudou em toda frase que fala dele', () => {
    const f = frases([essencial, { ...clinica, ate: 5 }, { ...rede, ate: 20, pessoa: 3000 }]);
    expect(f['planos-cabem']).toBe('O plano Essencial é para 1 pessoa, o Clínica vai até 5 e o Rede vai até 20');
    expect(f['planos-resumo']).toBe('Essencial para 1 pessoa, Clínica até 5 e Rede até 20');
    expect(f['mais-gente']).toBe('Mais de 20 pessoas? Fale com a gente');
    expect(f['falta-lugar']).toBe('muda de plano ou põe pessoas a mais');
    // Nenhum plano vende pessoa a mais: o site não promete.
    expect(RESERVA['falta-lugar']).toBe('muda de plano');
    expect(frases([{ ...clinica, ate: null }])['mais-gente']).toBe('Equipe grande? Fale com a gente');
  });

  it('o cartão só diz "tudo do" quando é verdade, e resume o que não cabe', () => {
    expect(texto(cartao(clinica, essencial, null))).toContain('Tudo do plano Essencial, e Pix que se confirma sozinho');
    expect(texto(cartao({ ...clinica, fora: [...clinica.fora, 'estoque'] }, essencial, null))).toContain('Já vem com O sistema da sua profissão');
    expect(texto(cartao({ ...rede, fora: clinica.fora }, clinica, null))).toMatch(/Tudo do plano Clínica, para mais gente$/);
    expect(texto(cartao(rede, essencial, null))).toMatch(/E mais \d+, na comparação$/);
    expect(cartao(plano('x', { nome: '<img src=x>' }), undefined, null)).not.toContain('<img');
    expect(texto(cartao({ ...clinica, para: 'Para a equipe que cresce junto', resolve: 'Sem planilha!' }, undefined, null))).toContain('cresce junto. Sem planilha!');
  });

  it('com a entrada por pedido, nenhum botão promete assinar na hora', () => {
    const p = pedacos({ planos: PLANOS, cupom: null, empresa: EMPRESA, aberta: false });
    expect([p['assinar'], /Assinar (o|agora)/.test(p['cartoes-h2']! + p['cartoes-h3']!)]).toEqual(['Pedir acesso', false]);
    // E nenhum está escrito à mão na página: todos passam pelo servidor.
    const soltos = paginas('/', true).map(([c, h]) => [c, /data-abrir[^>]*>Assinar/.exec(h.replace(/\{\{[a-z0-9:-]+\|[\s\S]*?\|\}\}/g, ' '))?.[0]]);
    expect(soltos.filter(([, x]) => x)).toEqual([]);
  });

  it('nenhum número de plano está escrito à mão: só nos lugares que o painel troca', () => {
    const fora = (t: string): string => t.replace(/\{\{[a-z0-9:-]+\|[\s\S]*?\|\}\}/g, ' ');
    const suspeito = /(plano|planos|o|e) (Essencial|Clínica|Rede)\b[^.]{0,30}\d|[Aa]té \d+ pessoas|\d+ pessoas? com acesso|(Dois|Três|Quatro) planos|plano (Essencial|Clínica|Rede)|CNPJ \d|wa\.me\/\d/;
    const todas = [...paginas('/', true), ['llms.txt', paraRobos(true)['llms.txt']!] as [string, string]];
    expect(todas.map(([c, h]) => [c, suspeito.exec(fora(h))?.[0]]).filter(([, x]) => x)).toEqual([]);
    expect(todas.some(([, h]) => suspeito.test(semMarca(h)))).toBe(true);
  });

  it('a marca não aparece para quem lê sem o servidor, e cada nome tem quem o escreva', () => {
    for (const [c, h] of paginas()) expect(/\{\{|\|\}\}/.test(h), c).toBe(false);
    for (const [, h] of paginas('/', true)) for (const [, m] of h.matchAll(/\{\{(?:[a-z]+:)?([a-z0-9-]+)\|/g)) expect(RESERVA).toHaveProperty(m!);
  });
});
