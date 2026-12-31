import './arrasta.css';
/**
 * A cena em que a agenda e a frase são a mesma coisa: arrastar a consulta reescreve a frase, e trocar uma palavra da
 * frase leva a consulta. Sair do horário deixa a vaga à vista, com o nome de quem espera. Ao entrar na tela ela se
 * mostra uma vez, em menos de cinco segundos, e a primeira mão de verdade toma conta. O que se mostra é função do
 * tempo (`roteiro`): dá para parar em qualquer instante e conferir. Acaba na cena que já vem pronta no HTML.
 */
export interface Casa { d: number; h: number }
export interface Ponto { x: number; y: number }
export const nomeDa = (c: Casa): string => `${c.d}.${c.h}`;

/** A casa livre mais perto de um ponto medido em casas: `0.5, 0.5` é o meio da primeira. */
export function perto(p: Ponto, dias: number, horas: number, ocupadas: ReadonlySet<string>): Casa {
  let melhor: Casa = { d: 0, h: 0 };
  let menos = Infinity;
  for (let d = 0; d < dias; d += 1) {
    for (let h = 0; h < horas; h += 1) {
      const longe = Math.hypot(d + 0.5 - p.x, h + 0.5 - p.y);
      if (longe < menos && !ocupadas.has(nomeDa({ d, h }))) [melhor, menos] = [{ d, h }, longe];
    }
  }
  return melhor;
}

const entre = (t: number, de: number, ate: number): number => Math.min(1, Math.max(0, (t - de) / (ate - de)));
const suave = (p: number): number => p * p * (3 - 2 * p);
/** Vai de um ponto a outro por uma curva rasa: mão de gente não anda em linha reta. */
function curva(a: Ponto, b: Ponto, p: number, arco: number): Ponto {
  const s = suave(p);
  return { x: a.x + (b.x - a.x) * s, y: a.y + (b.y - a.y) * s - Math.sin(Math.PI * s) * arco };
}

export const DURA = 4.4;
/** Chega, pega, leva e solta; espera a pessoa ler; vai até a palavra, toca e sai do caminho. */
export function roteiro(t: number, p: { fora: Ponto; pega: Ponto; solta: Ponto; palavra: Ponto }): Ponto & { ve: number; aperta: number; leva: boolean; toca: boolean; tocou: boolean } {
  const onde =
    t < 0.8 ? curva(p.fora, p.pega, entre(t, 0, 0.65), 12)
    : t < 2.8 ? curva(p.pega, p.solta, entre(t, 0.8, 1.95), 22)
    : t < 3.8 ? curva(p.solta, p.palavra, entre(t, 2.8, 3.4), 16)
    : curva(p.palavra, { x: p.palavra.x + 30, y: p.palavra.y + 74 }, entre(t, 3.8, DURA), 0);
  const aperta = t < 2.4 ? Math.min(entre(t, 0.67, 0.8), 1 - entre(t, 1.95, 2.1)) : Math.min(entre(t, 3.43, 3.54), 1 - entre(t, 3.54, 3.7));
  return { ...onde, ve: Math.min(entre(t, 0, 0.2), 1 - entre(t, 4, DURA)), aperta, leva: t >= 0.8 && t < 1.95, toca: t >= 3.43 && t < 3.7, tocou: t >= 3.54 };
}

const CURVA = 'cubic-bezier(0.22, 1, 0.36, 1)';

export function ligaMuda(cena: HTMLElement, quieto: boolean): void {
  const acha = <T extends Element>(s: string): T => cena.querySelector<T>(s)!;
  const tudo = <T extends Element>(s: string): T[] => [...cena.querySelectorAll<T>(s)];
  const grade = acha<HTMLElement>('.dias');
  const carta = acha<HTMLButtonElement>('.carta');
  const mira = acha<HTMLElement>('.mira');
  const mao = acha<SVGElement>('.mao');
  const saiu = acha<HTMLElement>('.saiu');
  const volta = acha<HTMLButtonElement>('[data-volta]');
  const denovo = acha<HTMLButtonElement>('[data-denovo]');
  const trocas = tudo<HTMLElement>('.troca');
  const nomes = [tudo<HTMLElement>('[data-dia-nome]'), tudo<HTMLElement>('[data-hora-nome]')] as const;
  const escolhas = trocas.map((x) => x.querySelector('select')!);
  const [dias, horas] = escolhas.map((s) => [...s.options].map((o) => o.text)) as [string[], string[]];
  const ocupadas = new Set(grade.dataset['ocupadas']!.split(' '));
  const casaDe = (s: string): Casa => { const [d, h] = s.split('.').map(Number); return { d: d!, h: h! }; };
  const [nasceu, vai, chega] = [casaDe(grade.dataset['de']!), casaDe(grade.dataset['mostra']!), casaDe(grade.dataset['para']!)];
  /** Onde a consulta está marcada, e onde a frase diz que ela está: enquanto se arrasta, a frase vai na frente. */
  let agora = chega;
  let dita = chega;
  const antes: Casa[] = [];
  let voo: Animation | undefined;

  /** Só a palavra que mudou rola, dentro do espaço dela. Mais tarde vem de baixo, mais cedo vem de cima. */
  function rola(i: number, novo: string, tarde: boolean): void {
    const giro = trocas[i]!.querySelector('.giro')!;
    const sai = giro.lastElementChild as HTMLElement;
    const de = getComputedStyle(sai).translate;
    const entra = document.createElement('b');
    entra.textContent = novo;
    while (giro.firstElementChild !== sai) giro.firstElementChild!.remove();
    giro.append(entra);
    if (quieto) { sai.remove(); return; }
    const jeito = { duration: cena.classList.contains('levando') ? 180 : 260, easing: 'cubic-bezier(0.4, 0, 0.2, 1)' };
    const lado = tarde ? 105 : -105;
    sai.getAnimations().forEach((a) => a.cancel());
    // Quem foi interrompida sai de onde estava, e não do meio.
    void sai.animate({ translate: [de === 'none' ? '0 0' : de, `0 ${-lado}%`] }, { ...jeito, fill: 'forwards' }).finished.then(() => sai.remove(), () => undefined);
    entra.animate({ translate: [`0 ${lado}%`, '0 0'] }, jeito);
  }
  function diz(c: Casa): void {
    for (const [i, novo, velho] of [[0, c.d, dita.d], [1, c.h, dita.h]] as const) {
      if (novo === velho) continue;
      rola(i, (i ? horas : dias)[novo]!, novo > velho);
      escolhas[i]!.selectedIndex = novo;
      nomes[i]!.forEach((x, k) => x.classList.toggle('vale', k === novo));
    }
    dita = c;
    mira.style.gridArea = `${c.h + 2} / ${c.d + 2}`;
  }

  /** A consulta assenta na casa nova partindo de onde ela está na tela, mesmo no meio de outro voo. */
  function pousa(c: Casa, dura = 560): void {
    const meio = (): Ponto => { const r = carta.getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2 }; };
    const de = meio();
    voo?.cancel();
    carta.style.translate = '';
    carta.style.gridArea = `${c.h + 2} / ${c.d + 2}`;
    agora = c;
    diz(c);
    const ate = meio();
    const [x, y] = [de.x - ate.x, de.y - ate.y];
    if (!quieto && dura && Math.hypot(x, y) > 1) voo = carta.animate({ translate: [`${x}px ${y}px`, '0 0'] }, { duration: dura, easing: CURVA });
    const emCasa = nomeDa(c) === nomeDa(nasceu);
    cena.classList.toggle('em-casa', emCasa);
    saiu.textContent = emCasa ? `Rosa está no horário dela: ${dias[c.d]}, às ${horas[c.h]}.` : `Rosa está na ${dias[c.d]}, às ${horas[c.h]}. A vaga da ${dias[nasceu.d]} às ${horas[nasceu.h]} já tem quem queira.`;
    volta.disabled = !antes.length;
  }
  function muda(c: Casa, dura?: number): void {
    if (nomeDa(c) !== nomeDa(agora)) antes.push(agora);
    pousa(c, dura);
  }

  /** Onde a grade começa dentro da cena e o tamanho de cada casa. Mede-se uma vez, ao pegar. */
  let g = { x: 0, y: 0, l: 1, a: 1 };
  function mede(): void {
    const [c, [a, b], [e, f]] = [cena.getBoundingClientRect(), nomes[0].map((x) => x.getBoundingClientRect()), nomes[1].map((x) => x.getBoundingClientRect())];
    g = { x: a!.left - c.left, y: e!.top - c.top, l: b!.left - a!.left, a: f!.top - e!.top };
  }
  const meioDa = (c: Casa): Ponto => ({ x: g.x + (c.d + 0.5) * g.l, y: g.y + (c.h + 0.5) * g.a });
  /** Leva a carta com o meio dela no ponto. A frase acompanha pela casa que está embaixo. */
  function leva(p: Ponto): void {
    voo?.cancel();
    const m = meioDa(agora);
    carta.style.translate = `${p.x - m.x}px ${p.y - m.y}px`;
    const c = perto({ x: (p.x - g.x) / g.l, y: (p.y - g.y) / g.a }, dias.length, horas.length, ocupadas);
    if (nomeDa(c) !== nomeDa(dita)) diz(c);
  }

  /* ---------- a mão de demonstração ---------- */
  let quadro = 0;
  function some(): void {
    cancelAnimationFrame(quadro);
    quadro = 0;
    mao.toggleAttribute('hidden', true);
    cena.classList.remove('levando');
    trocas[1]!.classList.remove('tocada');
    denovo.hidden = false;
  }
  function mostra(): void {
    some();
    denovo.hidden = true;
    saiu.setAttribute('aria-live', 'off');
    antes.length = 0;
    pousa(nasceu, 360);
    mede();
    const { left, top, width } = cena.getBoundingClientRect();
    const hora = trocas[1]!.getBoundingClientRect();
    // A mão segura pelo canto de baixo: no meio ela taparia o nome.
    const canto = { x: g.l * 0.28, y: g.a * 0.18 };
    const segura = (c: Casa): Ponto => { const m = meioDa(c); return { x: m.x + canto.x, y: m.y + canto.y }; };
    const pega = segura(nasceu);
    const pontos = { fora: { x: pega.x + g.l, y: pega.y + g.a * 1.9 }, pega, solta: segura(vai), palavra: { x: hora.left + hora.width / 2 - left, y: hora.top + hora.height * 0.62 - top } };
    let [t, antesN, levou, tocou] = [0, 0, false, false];
    const passo = (n: number): void => {
      // A aba escondida não faz a cena pular: o relógio só anda com o que se viu.
      t += antesN ? Math.min(n - antesN, 50) / 1000 : 0;
      antesN = n;
      // Girou o aparelho no meio: os pontos medidos não valem mais, e a cena vai direto ao fim.
      if (t >= DURA || cena.clientWidth !== Math.round(width)) { some(); if (!tocou) pousa(chega, 320); return; }
      const q = roteiro(t, pontos);
      mao.style.translate = `${q.x}px ${q.y}px`;
      mao.style.opacity = String(q.ve);
      mao.style.setProperty('--aperta', String(q.aperta));
      cena.classList.toggle('levando', q.leva);
      trocas[1]!.classList.toggle('tocada', q.toca);
      if (q.leva) { levou = true; leva({ x: q.x - canto.x, y: q.y - canto.y }); } else if (levou) { levou = false; muda(vai, 200); }
      if (q.tocou && !tocou) { tocou = true; muda(chega); }
      quadro = requestAnimationFrame(passo);
    };
    passo(performance.now());
    mao.toggleAttribute('hidden', false);
  }

  /* ---------- a mão de verdade ---------- */
  /** Quem mexeu manda: a demonstração para onde está, e o que muda passa a ser lido em voz alta. */
  function assume(): void {
    olho.disconnect();
    if (quadro) { some(); muda(dita, 200); }
    denovo.hidden = quieto;
    saiu.setAttribute('aria-live', 'polite');
  }
  carta.addEventListener('pointerdown', (ev) => {
    if (ev.button || !ev.isPrimary) return;
    assume();
    mede();
    const r = carta.getBoundingClientRect();
    const [dx, dy] = [ev.clientX - r.left - r.width / 2, ev.clientY - r.top - r.height / 2];
    let puxou = false;
    const fim = new AbortController();
    const so = { signal: fim.signal };
    const solta = (vale: boolean): void => {
      fim.abort();
      cena.classList.remove('levando');
      if (!puxou) return;
      if (vale) muda(dita, 320);
      else pousa(agora, 320);
    };
    carta.setPointerCapture(ev.pointerId);
    carta.addEventListener('pointermove', (e) => {
      if (!puxou && Math.hypot(e.clientX - ev.clientX, e.clientY - ev.clientY) < 4) return;
      puxou = true;
      cena.classList.add('levando');
      const c = cena.getBoundingClientRect();
      leva({ x: e.clientX - dx - c.left, y: e.clientY - dy - c.top });
    }, so);
    carta.addEventListener('pointerup', () => solta(true), so);
    carta.addEventListener('pointercancel', () => solta(false), so);
    addEventListener('keydown', (e) => { if (e.key === 'Escape') solta(false); }, so);
  });
  carta.addEventListener('keydown', (ev) => {
    const lado = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[ev.key];
    if (!lado) return;
    ev.preventDefault();
    assume();
    // Pula o que está ocupado, no sentido da seta.
    for (let c = { d: agora.d + lado[0]!, h: agora.h + lado[1]! }; dias[c.d] && horas[c.h]; c = { d: c.d + lado[0]!, h: c.h + lado[1]! }) {
      if (!ocupadas.has(nomeDa(c))) { muda(c, 320); return; }
    }
  });
  escolhas.forEach((s, i) => {
    s.addEventListener('pointerdown', assume);
    s.addEventListener('focus', assume);
    s.addEventListener('change', () => {
      const quer = i ? { d: agora.d, h: s.selectedIndex } : { d: s.selectedIndex, h: agora.h };
      // Já tem gente nessa hora: fica no dia escolhido, na hora livre mais perto. Ou na hora, no dia mais perto.
      const fora = new Set(ocupadas);
      for (let d = 0; d < dias.length; d += 1) for (let h = 0; h < horas.length; h += 1) if (i ? h !== quer.h : d !== quer.d) fora.add(nomeDa({ d, h }));
      muda(perto({ x: quer.d + 0.5, y: quer.h + 0.5 }, dias.length, horas.length, fora));
      s.selectedIndex = i ? agora.h : agora.d;
    });
  });
  volta.addEventListener('click', () => { assume(); const c = antes.pop(); if (c) pousa(c); });
  denovo.addEventListener('click', mostra);

  volta.hidden = false;
  carta.setAttribute('aria-label', 'Rosa retorno. Arraste, ou use as setas do teclado, para mudar de horário.');
  // Só quando a frase e a agenda cabem juntas na tela: é a ligação entre as duas que se mostra.
  const olho = new IntersectionObserver(([v]) => { if (v!.isIntersecting) { olho.disconnect(); setTimeout(() => { if (saiu.getAttribute('aria-live') !== 'polite') mostra(); }, 400); } }, { threshold: 0.8, rootMargin: '-70px 0px 0px' });
  if (quieto) return;
  pousa(nasceu, 0);
  olho.observe(grade);
}
