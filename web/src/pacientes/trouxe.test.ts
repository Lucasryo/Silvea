import { expect, it } from 'vitest';
import type { Trazido } from '../atendimento/linha';
import type { Alergia } from '../nucleo/tipos';
import { trouxeDe } from './trouxe';

const t = (tipo: Trazido['tipo'], texto: string): Trazido => ({ id: texto, tipo, quando: '2026-01-01T00:00:00Z', quando_texto: null, autor: null, titulo: null, texto, fonte: 'Planilha', conferido_em: null, conferido_por: null });
const a = (substancia: string, mais: Partial<Alergia>): Alergia => ({ id: substancia, substancia, reacao: null, gravidade: 'desconhecida', ...mais });

it('na primeira consulta, o remédio em uso e a alergia a conferir do outro sistema aparecem', () => {
  const v = trouxeDe([t('remedio', 'Losartana 50 mg'), t('remedio', 'Metformina 850 mg'), t('evolucao', 'Hipertensa.'), t('evolucao', 'A de antes.')], [a('Penicilina', { trazida: true }), a('Dipirona', { trazida: true, conferida: true }), a('Látex', {})])!;
  expect(v.t).toBe('Usava Losartana 50 mg; Metformina 850 mg');
  expect(v.sub).toBe('1 alergia a conferir e última evolução');
  expect(v.ultima?.texto).toBe('Hipertensa.');
  expect(v.alergias.map((x) => x.substancia)).toEqual(['Penicilina']);
});
it('quem não trouxe nada de saúde não vê o aviso', () => {
  expect(trouxeDe([], [])).toBeNull();
  expect(trouxeDe([t('cadastro', 'Indicação: vizinha')], [a('Látex', {})])).toBeNull();
});
