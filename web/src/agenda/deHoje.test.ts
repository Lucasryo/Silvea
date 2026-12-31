import { expect, it } from 'vitest';
import type { Compromisso } from '../nucleo/tipos';
import { pessoasDoDia } from './deHoje';

const c = (paciente: string, situacao: Compromisso['situacao'], h: number, profissional_id = 'eu') => ({ paciente: { id: paciente }, situacao, inicio: `2026-01-05T${String(h).padStart(2, '0')}:00:00Z`, profissional_id });
const quem = (v: { paciente: { id: string } }[]): string => v.map((x) => x.paciente.id).join(' ');

it('quem está com você vem primeiro, sem repetir e sem quem não vem', () => {
  const dia = [c('ana', 'marcado', 9), c('bia', 'atendimento', 10), c('caio', 'chegou', 11), c('ana', 'confirmado', 15), c('davi', 'cancelado', 8), c('eva', 'atendimento', 8, 'outro')];
  expect(quem(pessoasDoDia(dia, 'eu', 9))).toBe('bia caio ana');
  expect(quem(pessoasDoDia(dia, 'eu', 2))).toBe('bia caio');
  // Quem não atende vê a casa toda.
  expect(quem(pessoasDoDia(dia, null, 9))).toBe('eva bia caio ana');
});
