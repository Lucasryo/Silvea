// A primeira peça da página pode não chegar: internet que falha no meio, ou versão que mudou neste instante. Sem isto a
// tela fica em branco, sem dizer nada. Tenta mais duas vezes sozinha, e depois diz o que houve, com o botão.
(() => {
  const CHAVE = 'silvea.chega';
  let foi = false;
  const vezes = () => {
    try {
      const [n, em] = JSON.parse(sessionStorage.getItem(CHAVE) || '[0,0]');
      return Date.now() - em < 60000 ? n : 0;
    } catch {
      return 2; // Navegador que não guarda: sem a conta, tentar sozinha viraria laço.
    }
  };
  const diz = (casa) => {
    const escura = document.documentElement.hasAttribute('data-escura');
    const [caixa, titulo, texto, botao] = ['main', 'h1', 'p', 'button'].map((x) => document.createElement(x));
    caixa.style.cssText = `display:grid;place-content:center;justify-items:center;gap:12px;min-height:100vh;padding:24px;text-align:center;font:15px/1.5 Inter,system-ui,sans-serif;color:${escura ? '#f2f0ec' : '#17181a'};background:${escura ? '#1b1a18' : '#fff'}`;
    titulo.style.cssText = 'margin:0;font-size:21px;font-weight:600';
    texto.style.cssText = 'margin:0;max-width:340px';
    botao.style.cssText = 'min-height:44px;margin-top:8px;padding:0 20px;border:0;border-radius:9px;background:#f9b52b;color:#1d1608;font:inherit;font-weight:600;cursor:pointer';
    titulo.textContent = 'A página não abriu inteira';
    texto.textContent = 'Pode ser a internet deste aparelho. Espere um instante e tente de novo.';
    texto.setAttribute('role', 'alert');
    botao.textContent = 'Tentar de novo';
    botao.onclick = () => location.reload();
    caixa.append(titulo, texto, botao);
    casa.replaceChildren(caixa);
    botao.focus();
  };
  addEventListener(
    'error',
    (e) => {
      const x = e.target;
      if (foi || !(x instanceof Element) || !x.matches('script[type="module"], link[rel="stylesheet"]')) return;
      const casa = document.getElementById('app');
      // Com a tela já desenhada, quem cuida da peça que falta é ela.
      if (casa?.firstElementChild) return;
      foi = true;
      const n = vezes();
      if (n >= 2) return casa ? diz(casa) : addEventListener('DOMContentLoaded', () => diz(document.getElementById('app')));
      try {
        sessionStorage.setItem(CHAVE, JSON.stringify([n + 1, Date.now()]));
      } catch {
        return;
      }
      setTimeout(() => location.reload(), n ? 3000 : 800);
    },
    true,
  );
})();
