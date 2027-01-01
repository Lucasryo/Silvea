import { Window } from 'happy-dom';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { paginas } from '../../ferramentas/site.mjs';
import { fecha } from '../../ferramentas/site-planos.mjs';
import { PROFISSOES } from '../../ferramentas/site-conteudo.mjs';
import { ligaAvise } from './avise';

const TODAS = new Map(paginas());
const CRUAS = new Map(paginas('/', true));

describe('a profissão que ainda não se assina', () => {
  it('só a médica mostra o botão de assinar, e quem manda nisso é o painel', () => {
    for (const p of PROFISSOES) {
      const h = TODAS.get(p.caminho)!;
      expect(/<body class="[^"]* fechada"/.test(h), p.id).toBe(p.area !== 'medica');
      expect(h, p.id).toContain(`data-avise="${p.area}"`);
      expect(CRUAS.get(p.caminho)!, p.id).toContain(`{{html:${fecha(p.area)}|`);
      // Todo botão de assinar da página sai do caminho quando ela fecha.
      const soltos = [...h.matchAll(/<a class="([^"]*)" href="\/abrir\/" data-abrir(?! data-plano)[^>]*>([^<]*)/g)].filter(([, c, t]) => /Assinar/.test(t!) && !c!.includes('so-aberta'));
      const nosPlanos = h.slice(h.indexOf('class="precos so-aberta"'), h.indexOf('</section>', h.indexOf('class="precos so-aberta"')));
      expect(soltos.filter(([x]) => !nosPlanos.includes(x)).map(([x]) => x), p.id).toEqual([]);
    }
  });
  it('a inicial leva à médica, e diz como as outras ficam', () => {
    const h = TODAS.get('')!;
    expect(h).toMatch(/data-abrir data-area="medica">Assinar agora/);
    expect(h).toContain('Hoje você assina como clínica médica.');
  });
  it('guarda só o e-mail e a profissão, e só com o sim da pessoa', async () => {
    const w = new Window();
    vi.stubGlobal('document', w.document);
    document.body.innerHTML = TODAS.get('sistema-para-clinica-odontologica')!.match(/<form data-avise[\s\S]*?<\/form>/)![0];
    const f = document.querySelector('form')!;
    const manda = vi.fn(async () => new Response(null, { status: 204 }));
    vi.stubGlobal('fetch', manda);
    ligaAvise(f);
    const envia = async (): Promise<void> => { f.dispatchEvent(new w.Event('submit', { cancelable: true }) as unknown as Event); await new Promise((ok) => setTimeout(ok)); };
    await envia();
    expect(document.body.textContent).toContain('Confira o e-mail');
    f.querySelector<HTMLInputElement>('[name=email]')!.value = 'ana@exemplo.com';
    await envia();
    expect(document.body.textContent).toContain('Marque que aceita');
    expect(manda).not.toHaveBeenCalled();
    f.querySelector<HTMLInputElement>('[name=aceito]')!.checked = true;
    await envia();
    const [onde, o] = manda.mock.calls[0] as unknown as [string, RequestInit];
    expect([onde, JSON.parse(String(o.body))]).toEqual(['/api/v1/interesse', { email: 'ana@exemplo.com', area: 'odonto', aceito: true }]);
    expect((o.headers as Record<string, string>)['x-silvea'], 'sem a marca o servidor recusa').toBe('1');
    expect(document.body.textContent).toContain('Anotado.');
  });
  afterEach(() => { vi.unstubAllGlobals(); });
});
