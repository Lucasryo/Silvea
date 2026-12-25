// Clara ou escura, antes do primeiro desenho: por isso é um arquivo à parte, que o navegador espera. Ver src/nucleo/tela.ts.
(() => {
  const noite = matchMedia('(prefers-color-scheme: dark)');
  const poe = () => {
    let v;
    try {
      v = localStorage.getItem('silvea:tela');
    } catch {
      // Navegador que não guarda: fica clara.
    }
    const escura = v === 'escura' || (v === 'aparelho' && noite.matches);
    document.documentElement.toggleAttribute('data-escura', escura);
    document.querySelector('meta[name=theme-color]').content = escura ? '#1b1a18' : '#ffffff';
  };
  poe();
  noite.addEventListener('change', poe);
  addEventListener('storage', poe);
  addEventListener('silvea:tela', poe);
})();
