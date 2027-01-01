import { escolhida } from './escolha';
import { cupomDe, daPagina, jaViu, type Oferta } from './oferta';

const quieto = matchMedia('(prefers-reduced-motion: reduce)').matches;
const todos = <T extends Element>(s: string, de: ParentNode = document): T[] => [...de.querySelectorAll<T>(s)];
/** O endereço do site sem o `www`: é dele que saem o da abertura e o de cada clínica. */
const BASE = location.host.replace(/^www\./, '');

const AREA = escolhida(document.querySelector<HTMLElement>('main [data-area]')?.dataset['area'], location.search);
/** Leva a profissão da página, o plano do cartão e o cupom da promoção: quem já escolheu aqui não escolhe de novo lá. */
const abertura = (escolha: DOMStringMap): string => {
  const d: DOMStringMap = { area: AREA, ...escolha };
  const leva = (['area', 'plano', 'cupom'] as const).flatMap((k) => (d[k] ? [`${k}=${encodeURIComponent(d[k])}`] : [])).join('&');
  return `${location.protocol}//abrir.${BASE}/abrir/${leva && `?${leva}`}`;
};
function ligaAbrir(a: HTMLAnchorElement): void {
  a.href = abertura(a.dataset);
}
todos<HTMLAnchorElement>('[data-abrir]').forEach(ligaAbrir);
// Quem veio da odontologia e foi ver os preços assina como odontologia. Vai no endereço: o site não guarda nada no aparelho.
if (AREA) for (const a of todos<HTMLAnchorElement>('a:is([href="/planos/"], [href="/assistente/"], [href="/seguranca/"])')) a.search = `area=${AREA}`;

const base = document.querySelector('[data-base]');
if (base) base.textContent = `.${BASE}`;
const entrar = document.querySelector<HTMLElement>('#pop-entrar')!;
// O que lê o endereço só desce para quem abre a janela.
const leitor = (): Promise<typeof import('./endereco')> => import('./endereco');
entrar.addEventListener('beforetoggle', () => void leitor().catch(() => undefined));
document.querySelector<HTMLFormElement>('[data-entrar]')!.addEventListener('submit', async (ev) => {
  ev.preventDefault();
  await leitor().then(({ entra }) => entra(BASE), () => (document.querySelector('#diz-slug')!.textContent = 'Não abriu. Confira a internet e toque de novo.'));
});
// A profissão que ainda não se assina: o que manda o e-mail só desce para quem abre a janela.
const avise = document.querySelector<HTMLFormElement>('[data-avise]');
if (avise) document.querySelector('#pop-avise')!.addEventListener('beforetoggle', () => void import('./avise').then(({ ligaAvise }) => ligaAvise(avise), () => undefined), { once: true });
// No celular, uma janela sai para a outra entrar.
for (const b of todos<HTMLElement>('.menu-celular [popovertarget]')) b.addEventListener('click', (ev) => {
  ev.preventDefault();
  document.querySelector<HTMLElement>('#menu-celular')!.hidePopover();
  document.getElementById(b.getAttribute('popovertarget')!)!.showPopover();
});
// Quem errou o endereço volta para cá, já no lugar de escrever de novo.
if (location.hash === '#entrar') {
  entrar.showPopover();
  history.replaceState(null, '', location.pathname);
}

/** O que entra na tela se mostra uma vez, em cascata. */
const aparece = new IntersectionObserver(
  (vistos) => {
    for (const v of vistos) {
      if (!v.isIntersecting) continue;
      v.target.classList.add('viva');
      aparece.unobserve(v.target);
    }
  },
  { rootMargin: '0px 0px -8% 0px' },
);
if (!quieto) {
  document.documentElement.classList.add('anima');
  todos<HTMLElement>('[data-revela]').forEach((el) => {
    el.style.setProperty('--i', String([...el.parentElement!.children].indexOf(el) % 5));
    aparece.observe(el);
  });
  todos('.barras').forEach((el) => aparece.observe(el));
  todos<HTMLElement>('.gotas i').forEach((el, i) => el.style.setProperty('--n', String(i)));
}

// O Assistente trabalhando no topo. O que move a cena desce depois da página: parada, ela já se lê inteira.
if (document.querySelector('[data-palco]')) void import('./palco').then(({ ligaPalco }) => ligaPalco(quieto), () => undefined);

/** O que se mexe mais embaixo só desce quando está para aparecer. Sem ele, fica na tela o que já veio no HTML. */
const perto = (s: string, traz: (el: HTMLElement) => Promise<unknown>): void => todos<HTMLElement>(s).forEach((el) => {
  const chega = new IntersectionObserver(([v]) => { if (v!.isIntersecting) { chega.disconnect(); void traz(el).catch(() => undefined); } }, { rootMargin: '1200px' });
  chega.observe(el);
});
perto('[data-muda]', async (el) => (await import('./arrasta')).ligaMuda(el, quieto));
perto('[data-conta]', async (el) => (await import('./conta')).ligaConta(el));

perto('[data-abas]', async (el) => (await import('./abas')).ligaAbas(el));

// A caixa de escrever um pedido traz o leitor de verdade, que pesa: só desce para quem chega perto dela, ou toca na do alto.
const prova = document.querySelector<HTMLElement>('[data-experimenta]');
if (prova) {
  let veio: Promise<unknown> | undefined;
  const traz = (): Promise<unknown> => (veio ??= import('./experimenta').then(({ ligaExperimenta }) => ligaExperimenta(prova, quieto), () => undefined));
  perto('[data-experimenta]', traz);
  // Quem já passou por ela tem o leitor pronto: o link daria a volta depois e tiraria o cursor do campo.
  document.querySelector('.caixa[href^="#"]')?.addEventListener('click', (ev) => {
    ev.preventDefault();
    void traz().then(() => {
      (document.querySelector('.papo') ?? prova).scrollIntoView({ behavior: quieto ? 'auto' : 'smooth' });
      document.querySelector<HTMLElement>('#pedido')?.focus({ preventScroll: true });
    });
  });
}

// O que só os guias usam desce só neles: o índice que acompanha a leitura e a lista por profissão.
if (document.querySelector('.meio-guia, .por-area')) void import('./guia').then(({ ligaGuia }) => ligaGuia(), () => undefined);

// O dia do canhoto é sempre o próximo de verdade: quem abre o site em junho não vê dezembro.
for (const d of todos<HTMLElement>('[data-dia]')) {
  const hoje = new Date();
  const falta = (Number(d.dataset['dia']) - hoje.getDay() + 7) % 7 || 7;
  const dia = new Date(hoje.getFullYear(), hoje.getMonth(), hoje.getDate() + falta);
  d.querySelector('b')!.textContent = String(dia.getDate());
  d.querySelector('small:last-child')!.textContent = dia.toLocaleDateString('pt-BR', { month: 'long' });
}

// O passador de profissões só existe nas páginas de dentro: a inicial não baixa o que o move.
if (document.querySelector('[data-passa]')) void import('./passa').then(({ ligaPassa }) => ligaPassa(quieto), () => undefined);

// Tocar em qualquer parte do campo do endereço, até no fim dele, já deixa escrever.
for (const c of todos<HTMLElement>('.endereco')) c.addEventListener('click', () => c.querySelector('input')!.focus());

// A página já sai do servidor com os preços e as promoções do painel. Se saiu sem eles, tenta de novo daqui, e ela se lê inteira do mesmo jeito.
const comCupom = (cupom: string | undefined): string => abertura({ cupom });
const anuncia = (o: Oferta): void => {
  const cupom = cupomDe(o);
  // O cupom só tem preço para os planos em que cabe: o botão de um plano de fora vai sem ele.
  if (cupom) {
    for (const a of todos<HTMLAnchorElement>('[data-abrir]')) {
      if (a.dataset['plano'] && cupom.precos[a.dataset['plano']] === undefined) continue;
      a.dataset['cupom'] = cupom.codigo;
      ligaAbrir(a);
    }
  }
  const { faixa } = o;
  if (faixa && !jaViu('faixa', faixa)) void import('./faixa').then(({ poeFaixa }) => poeFaixa(faixa, comCupom), () => undefined);
  const { entrada } = o;
  if (entrada && 'entrada' in document.body.dataset && !jaViu('entrada', entrada)) void import('./entrada').then(({ esperaEntrada }) => esperaEntrada(entrada, o.planos, comCupom), () => undefined);
};
const pronta = daPagina();
if (pronta) anuncia(pronta);
else void import('./pede').then(async ({ pedeOferta, poePrecos }) => { const o = await pedeOferta(); if (o) { poePrecos(o); anuncia(o); } }, () => undefined);

// No celular, o botão de assinar acompanha a leitura.
const fixa = document.querySelector<HTMLElement>('.fixa');
if (fixa) void import('./fixa').then(({ ligaFixa }) => ligaFixa(fixa), () => undefined);
