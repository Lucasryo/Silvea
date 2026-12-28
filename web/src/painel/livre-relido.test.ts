// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, expect, it, vi } from 'vitest';
import { agenda } from '../agenda/estado.svelte';
import { sessao } from '../nucleo/sessao.svelte';
import { segunda, somaDias } from '../nucleo/tempo';
import type { Clinica, Eu } from '../nucleo/tipos';
import Livre from './Livre.svelte';

/** O dia vazio diz quem vem na semana que vem. A agenda relê tudo de vez em quando, e a frase tem de continuar lá, em dia. */
let janela: Record<string, unknown> | undefined;
afterEach(async () => {
  if (janela) await unmount(janela);
  janela = undefined;
  vi.unstubAllGlobals();
  document.body.innerHTML = '';
});

it('depois de a agenda reler tudo, a frase volta e quem vem é o de agora', async () => {
  const outra = segunda(somaDias(sessao.hoje, 7));
  let vem = { nome: 'Ana Prado', versao: 1 };
  vi.stubGlobal('fetch', async (alvo: string) => {
    const u = String(alvo);
    if (!u.includes('/agenda?')) return new Response('{}', { status: 500 });
    const compromissos = u.includes(`de=${outra}`)
      ? [{ id: `c${vem.versao}`, inicio: `${somaDias(outra, 2)}T11:00:00Z`, fim: `${somaDias(outra, 2)}T11:30:00Z`, situacao: 'marcado', profissional_id: 'eu', tipo_id: 't', sala_id: null, paciente: { id: `p${vem.versao}`, nome: vem.nome }, versao: 1 }]
      : [];
    return new Response(JSON.stringify({ agora: new Date().toISOString(), profissionais: [], salas: [], tipos: [{ id: 't', nome: 'Consulta' }], compromissos, bloqueios: [] }), { status: 200 });
  });
  sessao.clinica = { id: 'lumiar', fuso: 'America/Sao_Paulo' } as unknown as Clinica;
  sessao.eu = { usuario: { id: 'u', profissional_id: 'eu' }, permissoes: ['VerAgenda'], modulos: [], areas: ['medica'], area: 'medica' } as unknown as Eu;
  await agenda.mostra(sessao.hoje);
  const nada = (): void => {};
  janela = mount(Livre, { target: document.body, props: { atendidos: 0, busca: false, indo: '', onabre: nada, onatende: nada, onprocura: nada, onnovo: nada } });
  const frase = (): string | undefined => {
    flushSync();
    return document.querySelector('[role="status"]')?.textContent ?? undefined;
  };
  await vi.waitFor(() => expect(frase()).toBeTruthy());
  expect(document.body.textContent).toContain('Ana Prado');

  vem = { nome: 'Rui Vilela', versao: 2 };
  await agenda.recarrega();
  await vi.waitFor(() => expect(document.body.textContent).toContain('Rui Vilela'));
  expect(frase()).toBeTruthy();
  expect(document.body.textContent).not.toContain('Ana Prado');
});
