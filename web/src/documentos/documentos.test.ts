import { describe, expect, it } from 'vitest';
import { chave, junta, pedacos, situacao, sugere, tracos, valores } from './texto';

const BASE = 'Atesto que [nome do paciente] veio (hoje) em [data], das [hora de chegada] às [hora de saída].\n[exames]';
describe('texto do documento', () => {
  it('separa campo de colchete solto', () => {
    expect(pedacos('a [b] c [d\ne] []')).toEqual([{ t: 'a ' }, { campo: 'b' }, { t: ' c [d\ne] []' }]);
    expect(chave(' Hora de  Saída ')).toBe('hora de saida');
  });
  it('lê o que o servidor preencheu, sem confundir com o que falta', () => {
    const t = 'Atesto que Nair Coelho veio (hoje) em 21/12/2026, das 10:05 às [hora de saída].\nHemograma\nGlicemia';
    expect(valores(BASE, t)).toEqual({ 'nome do paciente': 'Nair Coelho', data: '21/12/2026', 'hora de chegada': '10:05', exames: 'Hemograma\nGlicemia' });
    expect(valores(BASE, 'outro texto')).toEqual({});
  });
  it('miniatura marca o que pergunta', () => {
    const l = tracos(BASE).flat();
    expect(l.filter((x) => x.tom === 'cor')).toHaveLength(4);
    expect(l.filter((x) => x.tom === 'ambar')).toHaveLength(1);
  });
  it('resposta de um toque some depois de usada, e exame soma', () => {
    expect(sugere('Dias de afastamento', '')).toContain('2 dias');
    expect(sugere('dias de afastamento', '5 dias')).toEqual([]);
    expect(sugere('exames', 'Hemograma completo, ferritina')).not.toContain('hemograma completo');
    expect(junta('exames', 'ferritina, ', 'TSH')).toBe('ferritina, TSH');
    expect([junta('validade', '', '30 dias'), sugere('outro', '')]).toEqual(['30 dias', []]);
  });
  it('a situação tem palavra, não só cor', () => {
    expect(situacao({ situacao: 'aguarda_paciente', visto_em: null, paciente_assinou_em: null }, String).t).toBe('Espera o paciente');
    expect(situacao({ situacao: 'emitido', visto_em: '09:00', paciente_assinou_em: null }, String).t).toBe('Visto às 09:00');
  });
});
