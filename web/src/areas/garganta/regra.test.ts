import { describe, expect, it } from 'vitest';
import type { Achado } from '../mapas/regra';
import { emTexto, LUGARES, NIVEIS, ondePara, tempoDe, valendo, type Prova } from './regra';

const prova = (p: Partial<Prova>): Prova => ({ id: 'a', atendimento_id: null, nivel: 0, libera: 'sim', sinais: [], parou_em: null, manobra: null, nota: null, quando: '2026-12-21T13:00:00Z', por: null, versao: 1, ...p });
const achado = (a: Partial<Achado>): Achado => ({ id: 'x', paciente_id: 'p', atendimento_id: null, mapa: 'garganta', lugar: 'lingua_dorso', tipo: 'forca', grau: null, nota: null, combinado: null, situacao: 'aberto', quando: '2026-12-21T13:00:00Z', resolvido_em: null, por: null, pode_mudar: true, versao: 1, ...a });

describe('boca e garganta', () => {
  it('vale a prova mais nova de cada consistência', () => {
    const l = [prova({ id: 'nova', nivel: 0, libera: 'cuidado' }), prova({ id: 'velha', nivel: 0, libera: 'nao' }), prova({ id: 'c', nivel: 4 })];
    expect(valendo(l).map((x) => x?.id)).toEqual(['nova', undefined, undefined, undefined, 'c', undefined, undefined, undefined]);
  });
  it('a gota tem onde parar em todo lugar, e só o ar e o nariz desviam', () => {
    for (const l of LUGARES) expect(ondePara(l.v).ate).toBeGreaterThan(0);
    expect(ondePara('laringe').rota).toBe('laringe');
    expect(ondePara('nariz').rota).toBe('nariz');
    expect(ondePara(null)).toEqual({ rota: 'esofago', ate: 1 });
  });
  it('o grosso demora mais que o fino, e só comida se mastiga', () => {
    expect(tempoDe(4).desce).toBeGreaterThan(tempoDe(0).desce);
    expect(NIVEIS.map((x) => tempoDe(x.n).mastiga > 0)).toEqual([false, false, false, false, false, true, true, true]);
  });
  it('o texto diz só o que foi marcado', () => {
    expect(emTexto([prova({ libera: 'nao', sinais: ['tosse', 'voz_molhada'], parou_em: 'epiglote', manobra: 'Queixo para baixo' })], [achado({})], null)).toBe(
      'IDDSI 0, líquido fino: não liberado, com tosse e voz molhada; sobra em epiglote. Manobra: queixo para baixo.\nDorso da língua: pouca força.',
    );
    expect(emTexto([], [achado({ situacao: 'resolvido' })], null)).toBe('');
  });
});
