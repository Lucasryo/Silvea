import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

/** O navegador que a sessão enxerga: o bastante para dizer para onde a página foi. */
const foi: string[] = [];
const guarda = new Map<string, string>();
const ouvem = new Map<string, ((e: { key: string; newValue: string | null }) => void)[]>();
const caixa = { getItem: (k: string) => guarda.get(k) ?? null, setItem: (k: string, v: string) => void guarda.set(k, v), removeItem: (k: string) => void guarda.delete(k) };
let atende: string | null = null;
const eu = (id: string) => ({ usuario: { id, profissional_id: atende }, clinica: { fuso: 'America/Sao_Paulo' }, permissoes: atende ? ['VerProntuario', 'EditarProntuario'] : [], modulos: [], areas: ['medica'], area: 'medica' });
let quem = 'marina';

beforeEach(() => {
  vi.resetModules();
  foi.length = 0;
  guarda.clear();
  ouvem.clear();
  quem = 'marina';
  atende = null;
  vi.stubGlobal('document', { addEventListener: () => {}, querySelectorAll: () => [], hidden: false, title: '' });
  vi.stubGlobal('location', { pathname: '/pacientes/1', search: '', replace: (u: string) => void foi.push(u) });
  vi.stubGlobal('history', { pushState: () => {}, replaceState: () => {} });
  vi.stubGlobal('addEventListener', (t: string, f: never) => void ouvem.set(t, [...(ouvem.get(t) ?? []), f]));
  vi.stubGlobal('dispatchEvent', () => true);
  vi.stubGlobal('localStorage', caixa);
  vi.stubGlobal('sessionStorage', {});
  vi.stubGlobal('fetch', (u: string) => Promise.resolve(new Response(u.endsWith('/eu') ? JSON.stringify(eu(quem)) : null, { status: u.endsWith('/eu') ? 200 : 204 })));
});
afterEach(() => void vi.unstubAllGlobals());
const deixa = () => new Promise((ok) => setTimeout(ok, 5));

describe('a sessão e quem está nela', () => {
  it('venceu no meio: a página recomeça, uma vez só, e sabe voltar', async () => {
    const { sessao } = await import('./sessao.svelte');
    await sessao.abre();
    sessao.perdeu();
    sessao.perdeu();
    await deixa();
    expect(sessao.eu).toBeNull();
    expect(foi).toEqual(['/entrar?volta=%2Fpacientes%2F1']);
  });
  it('venceu com algo escrito: a tela se cobre, espera a senha de quem estava e continua', async () => {
    const { sessao } = await import('./sessao.svelte');
    await sessao.abre();
    // Alguém na tela diz que falta guardar.
    vi.stubGlobal('dispatchEvent', () => false);
    sessao.perdeu();
    sessao.perdeu();
    await deixa();
    expect([sessao.venceu, sessao.eu?.usuario.id, foi]).toEqual([true, 'marina', []]);
    expect(await sessao.entraDeNovo('a senha')).toBeNull();
    expect([sessao.venceu, sessao.eu?.usuario.id, foi]).toEqual([false, 'marina', []]);
  });
  it('saiu e tocou em voltar: a página guardada pelo navegador não mostra o que estava aberto', async () => {
    const { sessao } = await import('./sessao.svelte');
    await sessao.abre();
    const volta = (): void => ouvem.get('pageshow')!.forEach((f) => f({ persisted: true } as never));
    volta();
    expect([sessao.eu?.usuario.id, foi]).toEqual(['marina', []]);
    guarda.delete('silvea.quem');
    volta();
    await deixa();
    expect([sessao.eu, foi]).toEqual([null, ['/entrar?volta=%2Fpacientes%2F1']]);
  });
  it('venceu com algo escrito, e em outra aba a pessoa saiu: aqui não fica nada', async () => {
    const { sessao } = await import('./sessao.svelte');
    await sessao.abre();
    vi.stubGlobal('dispatchEvent', () => false);
    sessao.perdeu();
    for (const f of ouvem.get('storage')!) f({ key: 'silvea.quem', newValue: null });
    await deixa();
    expect([sessao.eu, foi]).toEqual([null, ['/entrar?volta=%2Fpacientes%2F1']]);
  });
  it('outra pessoa entrou em outra aba: esta larga o que mostrava', async () => {
    const { sessao } = await import('./sessao.svelte');
    await sessao.abre();
    for (const f of ouvem.get('storage')!) f({ key: 'silvea.quem', newValue: 'marina' });
    await deixa();
    expect(foi).toEqual([]);
    for (const f of ouvem.get('storage')!) f({ key: 'silvea.quem', newValue: 'bia' });
    await deixa();
    expect([sessao.eu, foi]).toEqual([null, ['/']]);
  });
  it('a mesma aba nunca veste outra pessoa por cima', async () => {
    const { sessao } = await import('./sessao.svelte');
    await sessao.abre();
    quem = 'bia';
    await sessao.abre();
    await deixa();
    expect([sessao.eu, foi]).toEqual([null, ['/']]);
  });
  it('a dona que passa a atender ganha o prontuário sem recarregar a página', async () => {
    const { sessao } = await import('./sessao.svelte');
    const { TELAS } = await import('./telas');
    const noMenu = () => TELAS.filter((t) => t.pode()).some((t) => t.raiz === 'atendimento');
    await sessao.abre();
    expect([sessao.pode('EditarProntuario'), noMenu()]).toEqual([false, false]);
    atende = 'p1';
    // Pôr outra pessoa na agenda não muda nada nesta aba.
    await sessao.mudou('bia');
    await sessao.mudou('');
    expect(sessao.eu?.usuario.profissional_id).toBeNull();
    await sessao.mudou('marina');
    expect([sessao.eu?.usuario.profissional_id, sessao.pode('EditarProntuario'), noMenu(), foi]).toEqual(['p1', true, true, []]);
  });
  it('sair sobe antes o que falta; se não sobe, avisa e fica', async () => {
    const { sessao } = await import('./sessao.svelte');
    const { Fila } = await import('./fila');
    const { avisos } = await import('./avisos.svelte');
    await sessao.abre();
    const subiu: string[] = [];
    let rede = false;
    const f = new Fila<string>(1, { manda: (t) => (rede ? (subiu.push(t), Promise.resolve({ versao: 2 })) : Promise.reject(new Error('rede'))), entende: () => 'repete', muda: () => {} });
    f.poe('Dor há dois dias');
    await sessao.sai();
    expect([foi, avisos.atual?.acao?.nome]).toEqual([[], 'Sair mesmo assim']);
    rede = true;
    await sessao.sai();
    expect([subiu, foi]).toEqual([['Dor há dois dias'], ['/entrar']]);
    f.encerra();
  });
});
