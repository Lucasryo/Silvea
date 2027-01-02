// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { expect, it, vi } from 'vitest';
import { SISTEMAS } from '../areas/sistemas';
import type { Eu } from '../nucleo/tipos';

const papel = (id: string, nome: string) => ({ tipo: 'receita', id, versao: 1, titulo: 'Receita', dentro: 'Amoxicilina 500 mg', quando: '2026-12-21T12:00:00Z', paciente: { id: `p${id}`, nome } });
const fila = [papel('r1', 'Nair Coelho'), papel('r2', 'Raul Pimenta'), papel('r3', 'Teresa Prado')];
const recado = 'Item 1: dipirona está no jeito de tomar de Amoxicilina 500 mg. Abra a receita e ponha cada remédio no item dele.';
const pergunta = 'Há um aviso que você ainda não viu. Leia e confirme antes de assinar.';
const pede = vi.fn(async (): Promise<unknown> => ({ digital: false, aviso_certificado: null, itens: [{ id: 'r1', assinado: false, erro: { codigo: 'remedio_dentro', mensagem: recado } }, { id: 'r2', assinado: true }, { id: 'r3', assinado: false, erro: { codigo: 'aviso_sem_ciencia', mensagem: pergunta } }] }));
vi.mock('../nucleo/api', async (de) => ({ ...(await de<object>()), pede, le: async (r: string) => (r === '/eu/nuvem' ? { prestadores: [], horas: [1], estado: 'viva', certificado: null } : { itens: fila }) }));
const { sessao } = await import('../nucleo/sessao.svelte');
const { rota } = await import('../nucleo/rota.svelte');
const { default: Assinar } = await import('./Assinar.svelte');

const botao = (nome: RegExp): HTMLButtonElement => {
  const l = [...document.querySelectorAll('button')], b = l.find((x) => nome.test(x.textContent ?? ''));
  if (!b) throw new Error(`Não achei ${nome} entre: ${l.map((x) => x.textContent?.trim()).join(' | ')}`);
  return b;
};

const comeca = async (): Promise<Record<string, unknown>> => {
  sessao.sistemas = { SISTEMAS } as unknown as typeof sessao.sistemas;
  sessao.eu = { permissoes: ['Prescrever'], modulos: ['assinar_lote'], usuario: { id: 'u', profissional_id: 'marina' } } as unknown as Eu;
  const janela = mount(Assinar, { target: document.body });
  await vi.waitFor(() => botao(/3 papéis esperam/));
  botao(/3 papéis esperam/).click();
  return janela;
};
const assina = async (): Promise<void> => {
  const campo = await vi.waitFor(() => {
    flushSync();
    const c = document.querySelector<HTMLInputElement>('input[inputmode="numeric"]:not(:disabled)');
    if (!c) throw new Error('sem o PIN ainda');
    return c;
  });
  campo.value = '2468';
  campo.dispatchEvent(new Event('input', { bubbles: true }));
  campo.form?.dispatchEvent(new SubmitEvent('submit', { bubbles: true, cancelable: true }));
};
const falta = (id: string) => ({ id, assinado: false, erro: { codigo: 'falta', mensagem: 'Este ainda não saiu.' } });

it('lote em partes mostra quantos já saíram e termina sozinho, com um PIN só', async () => {
  let solta = (): void => {};
  pede
    .mockResolvedValueOnce({ aviso_certificado: null, itens: [{ id: 'r1', assinado: true }, falta('r2'), falta('r3')] })
    .mockImplementationOnce(() => new Promise((ok) => (solta = () => ok({ aviso_certificado: null, itens: [{ id: 'r2', assinado: true }, { id: 'r3', assinado: true }] }))));
  const janela = await comeca();
  await assina();
  await vi.waitFor(() => expect(document.body.textContent).toContain('1 de 3 assinados. O resto segue sozinho.'));
  expect(document.body.textContent).not.toContain('Este ainda não saiu');
  solta();
  await vi.waitFor(() => botao(/^Pronto$/));
  expect(pede.mock.calls.map((c) => ((c as unknown[])[2] as { itens: { id: string }[] }).itens.map((i) => i.id))).toEqual([['r1', 'r2', 'r3'], ['r2', 'r3']]);
  await unmount(janela);
});

it('o prestador parou no meio: o motivo fica ao lado do PIN, e tentar de novo leva só os que faltam', async () => {
  pede.mockClear();
  const fora = (id: string) => ({ id, assinado: false, erro: { codigo: 'nuvem_nao_confere', mensagem: 'O VIDaaS respondeu de um jeito que não dá para confirmar.' } });
  pede.mockResolvedValueOnce({ aviso_certificado: null, itens: [{ id: 'r1', assinado: true }, fora('r2'), fora('r3')] });
  pede.mockResolvedValueOnce({ aviso_certificado: null, itens: [{ id: 'r2', assinado: true }, { id: 'r3', assinado: true }] });
  const janela = await comeca();
  await assina();
  await vi.waitFor(() => expect(document.querySelector('[role=alert]')?.textContent).toContain('não dá para confirmar'));
  botao(/Assinar 2 papéis/);
  await assina();
  await vi.waitFor(() => botao(/^Pronto$/));
  await unmount(janela);
});

it('o que o servidor recusa no lote aparece com o motivo, e o botão abre a receita', async () => {
  sessao.sistemas = { SISTEMAS } as unknown as typeof sessao.sistemas;
  sessao.eu = { permissoes: ['Prescrever'], modulos: ['assinar_lote'], usuario: { id: 'u', profissional_id: 'marina' } } as unknown as Eu;
  const vai = vi.spyOn(rota, 'vai').mockImplementation(() => {});
  const janela = mount(Assinar, { target: document.body });
  await vi.waitFor(() => botao(/3 papéis esperam/));
  botao(/3 papéis esperam/).click();
  const campo = await vi.waitFor(() => {
    flushSync();
    const c = document.querySelector<HTMLInputElement>('input[inputmode="numeric"], input[type="password"]');
    if (!c) throw new Error('sem o PIN ainda');
    return c;
  });
  campo.value = '2468';
  campo.dispatchEvent(new Event('input', { bubbles: true }));
  campo.form?.dispatchEvent(new SubmitEvent('submit', { bubbles: true, cancelable: true }));
  await vi.waitFor(() => expect(document.body.textContent).toContain(recado));
  expect(document.body.textContent).toContain('1 assinado. 2 ainda precisam de você.');
  expect(botao(/Teresa Prado/).textContent).toContain(pergunta);
  botao(/Abrir receita de Nair/).click();
  await vi.waitFor(() => expect(vai).toHaveBeenCalledWith('/receita/r1'));
  await unmount(janela);
});
