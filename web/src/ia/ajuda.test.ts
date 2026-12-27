import { describe, expect, it } from 'vitest';
import type { AjudaIa } from '../nucleo/tipos';
import { dizAjuda, dizCurto, dizUso } from './ajuda';

const uso = (linhas: number, de: AjudaIa['de'] = 'notas'): AjudaIa => ({ pedido_id: `p${linhas}`, de, linhas, em: '2026-12-21T13:20:00Z' });

describe('a ajuda da IA, dita por extenso', () => {
  it('escrito à mão não diz nada', () => {
    expect(dizAjuda({ ajuda_ia: [], ajuda_ia_contada_em: null }, 'Dra. Marina Falcão', 'paciente')).toBe('');
  });
  it('diz quantas linhas, de onde, quem conferiu e se a pessoa soube', () => {
    const a = { ajuda_ia: [uso(2), uso(1, 'conversa')], ajuda_ia_contada_em: null };
    expect(dizAjuda(a, 'Dra. Marina Falcão', 'paciente')).toBe('Uma inteligência artificial organizou 3 linhas deste texto, a partir das anotações e da conversa ouvida. Dra. Marina Falcão conferiu.');
    expect(dizAjuda({ ...a, ajuda_ia_contada_em: '2026-12-21T13:25:00Z' }, 'Dra. Yara Monte', 'tutor')).toContain('Dra. Yara Monte conferiu. O tutor soube.');
  });
  it('uma linha só se lê no singular', () => {
    expect(dizCurto([uso(1)])).toBe('A IA ajudou em 1 linha');
    expect(dizUso(uso(1, 'conversa'))).toBe('1 linha, a partir da conversa ouvida');
  });
});
