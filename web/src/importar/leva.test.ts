import { expect, it } from 'vitest';
import { dizArquivos, dizFechado, type Previa } from './leva';

const p = (fechadas: Previa['fechadas']): Previa => ({ arquivos: 2, bytes: 3 * 1024 * 1024, fechadas });

it('quem lê tudo não ouve nada sobre senha', () => expect(dizFechado(p([]))).toBeNull());
it('diz com quem está a senha', () => {
  const d = dizFechado(p([{ area: null, quem_abre: ['Dra. Marina Falcão'] }]))!;
  expect(d.grave).toBe(false);
  expect(d.texto).toContain('A senha aparece para Dra. Marina Falcão, em Minha conta, e essa pessoa recebe um aviso.');
});
it('avisa antes quando ninguém conseguiria abrir', () => {
  const d = dizFechado(p([{ area: 'Médica', quem_abre: ['Dr. Davi Arantes'] }, { area: 'Psicologia', quem_abre: [] }]))!;
  expect(d.grave).toBe(true);
  expect(d.texto).toContain('a senha de psicologia');
});
it('conta os arquivos e o peso', () => expect(dizArquivos(p([]))).toBe('2 exames, fotos e papéis, 3,0 MB'));
