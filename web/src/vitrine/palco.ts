import './palco.css';
const todos = <T extends Element>(s: string, de: ParentNode = document): T[] => [...de.querySelectorAll<T>(s)];

const LE = 8000;

/** O Assistente trabalhando: a frase é escrita, sobe, a gota lê e a resposta chega. Tudo já está no HTML. */
export function ligaPalco(quieto: boolean): void {
  for (const palco of todos<HTMLElement>('[data-palco]')) {
    const demo = palco.querySelector<HTMLElement>('[data-demo]');
    if (!demo) continue;
    const cenas = todos<HTMLElement>('[data-cena]', demo);
    const botoes = todos<HTMLButtonElement>('.trilho button', palco);
    const pausa = palco.querySelector<HTMLButtonElement>('[data-pausa]')!;
    const digita = demo.querySelector<HTMLElement>('[data-digita]')!;
    let atual = 0;
    let parado = quieto;
    let visivel = true;
    let vez = 0;
    let relogio: ReturnType<typeof setTimeout> | undefined;
    const espera = (ms: number): Promise<void> => new Promise((ok) => setTimeout(ok, ms));

    const anda = (dura = LE): void => {
      clearTimeout(relogio);
      const vai = !parado && visivel && !document.hidden;
      palco.classList.toggle('andando', vai);
      palco.style.setProperty('--dura', `${dura}ms`);
      if (vai) relogio = setTimeout(() => void mostra(atual + 1), dura);
    };
    async function mostra(n: number): Promise<void> {
      clearTimeout(relogio);
      const minha = (vez += 1);
      atual = (n + cenas.length) % cenas.length;
      const c = cenas[atual]!;
      const b = botoes[atual]!;
      botoes.forEach((x) => x.setAttribute('aria-pressed', String(x === b)));
      // Só o trilho anda: rolar a página tiraria a pessoa de onde ela está lendo.
      const trilho = b.parentElement!;
      trilho.scrollTo({ left: b.offsetLeft - (trilho.clientWidth - b.offsetWidth) / 2, behavior: quieto ? 'auto' : 'smooth' });
      cenas.forEach((x) => x.toggleAttribute('data-ligada', x === c));
      if (quieto) return;
      const texto = c.querySelector('.fala-dela')!.textContent!;
      // A barra do botão corre pelo tempo todo da cena: escrever, ler e responder.
      anda(texto.length * 26 + 1200 + LE);
      demo!.dataset['passo'] = 'escreve';
      for (let i = 1; i <= texto.length; i += 1) {
        digita.textContent = texto.slice(0, i);
        digita.scrollLeft = digita.scrollWidth;
        await espera(26);
        if (minha !== vez) return;
      }
      await espera(280);
      if (minha !== vez) return;
      digita.textContent = '';
      demo!.dataset['passo'] = 'pensa';
      await espera(950);
      if (minha === vez) demo!.dataset['passo'] = 'responde';
    }
    const para = (v: boolean): void => {
      parado = v;
      pausa.setAttribute('aria-pressed', String(v));
      pausa.textContent = v ? 'Continuar' : 'Pausar';
      anda();
    };
    // Quem escolheu passou a mandar: a volta automática para, e o botão dela sai do caminho.
    botoes.forEach((b, i) => b.addEventListener('click', () => { para(true); pausa.hidden = true; void mostra(i); }));
    pausa.addEventListener('click', () => para(!parado));
    document.addEventListener('visibilitychange', () => anda());
    new IntersectionObserver(([v]) => { if (visivel !== v!.isIntersecting) { visivel = v!.isIntersecting; anda(); } }, { threshold: 0.2 }).observe(demo);
    if (quieto) pausa.hidden = true;
    else void mostra(0);
  }
}
