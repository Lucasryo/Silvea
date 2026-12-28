// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, expect, it, vi } from 'vitest';
import PopRecebi from '../plataforma/PopRecebi.svelte';
import { soude } from '../plataforma/posso.svelte';
import type { Fatura } from '../plataforma/sistema';
import PopPeriodo from '../relatorios/PopPeriodo.svelte';

/** O calendário abre por cima de um formulário. Desistir dele, no X, não pode enviar o formulário de baixo. */
const de = { x: 0, y: 0, w: 0, h: 0 };
let janela: Record<string, unknown> | undefined;
afterEach(async () => {
  if (janela) await unmount(janela);
  janela = undefined;
  document.body.innerHTML = '';
});
async function abreEFecha(dia: string): Promise<void> {
  flushSync();
  document.querySelector<HTMLButtonElement>(`button[aria-label^="${dia}"]`)!.click();
  flushSync();
  const calendario = await vi.waitUntil(() => [...document.querySelectorAll('dialog')][1], { timeout: 10_000 });
  calendario.querySelector<HTMLButtonElement>('button[aria-label="Fechar"]')!.click();
  flushSync();
}

it('fechar o calendário não marca a mensalidade como recebida', async () => {
  soude('dono');
  const onmarca = vi.fn();
  const f: Fatura = { id: 'c', nome: 'Aroeira', responsavel: 'Rui Vilela', telefone: null, email: null, contrato: 'ativa', plano: 'p', valor: 10_000, combinado: false, vence: '2026-12-10', situacao: 'aberta', em: null, como: null, versao: 1 };
  janela = mount(PopRecebi, { target: document.body, props: { f, hoje: '2026-12-27', mes: 'dezembro', de, onmarca, onclinica: () => {}, onfecha: () => {} } });
  await abreEFecha('Dia do pagamento');
  expect(onmarca).not.toHaveBeenCalled();
});
it('fechar o calendário não troca o período do relatório', async () => {
  const onescolhe = vi.fn();
  janela = mount(PopPeriodo, { target: document.body, props: { p: { de: '2026-12-01', ate: '2026-12-20' }, de, onescolhe, onfecha: () => {} } });
  await abreEFecha('Do dia');
  expect(onescolhe).not.toHaveBeenCalled();
});
