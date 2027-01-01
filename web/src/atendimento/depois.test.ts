import { beforeEach, expect, it, vi } from 'vitest';

const le = vi.fn();
vi.mock('../nucleo/api', () => ({ le, busca: (o: Record<string, string>) => `?${new URLSearchParams(o)}` }));
const { bateDepois } = await import('./depois');

const receita = (p: object = {}): object => ({ id: 'r1', situacao: 'assinada', cuidado: false, itens: [{ nome: 'Amoxicilina 500 mg' }], avisos: [], ...p });
const ficha = [{ id: 'alergia:a1:amoxicilina', texto: 'Alergia a penicilina.' }];
const serve = (r: object): void => void le.mockImplementation(async (u: string) => (u.startsWith('/receitas/') ? r : { paciente: { avisos: ficha } }));
beforeEach(() => void le.mockReset());

it('alergia registrada depois da assinatura aponta a receita que bate com ela', async () => {
  serve(receita());
  expect(await bateDepois(['r1'], 'nair')).toEqual([{ receita: 'r1', remedio: 'Amoxicilina 500 mg', texto: 'Alergia a penicilina.' }]);
  expect(le).toHaveBeenCalledWith('/medicamentos/duvida?busca=Amoxicilina&paciente_id=nair');
});
it('a que já tinha sido justificada ao assinar não volta, e a receita cancelada não conta', async () => {
  serve(receita({ avisos: [{ id: 'alergia:a1:amoxicilina-500', item: 0, texto: '' }] }));
  expect(await bateDepois(['r1'], 'nair')).toEqual([]);
  serve(receita({ situacao: 'cancelada' }));
  expect(await bateDepois(['r1'], 'nair')).toEqual([]);
});

it('em tela baixa o rodapé da consulta não fica preso por cima da caixa do texto', () => {
  const folha = import.meta.glob<string>('./Folha.svelte', { query: '?raw', import: 'default', eager: true })['./Folha.svelte']!;
  expect(folha).toMatch(/@media \(max-height: \d+px\) \{\s*\.pe \{\s*position: static;/);
});
