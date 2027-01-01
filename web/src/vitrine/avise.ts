import { no } from './oferta';

/** Guarda o e-mail de quem é de uma profissão que ainda não se assina. Só vai o e-mail, a profissão e o sim da pessoa. */
export function ligaAvise(f: HTMLFormElement): void {
  const email = f.querySelector<HTMLInputElement>('[name=email]')!;
  const aceito = f.querySelector<HTMLInputElement>('[name=aceito]')!;
  const diz = f.querySelector<HTMLElement>('[role=status]')!;
  const botao = f.querySelector('button')!;
  const erra = (campo: HTMLInputElement, t: string): void => {
    diz.textContent = t;
    diz.classList.add('ruim');
    campo.setAttribute('aria-invalid', 'true');
    campo.focus();
  };
  f.addEventListener('submit', async (ev) => {
    ev.preventDefault();
    for (const c of [email, aceito]) c.removeAttribute('aria-invalid');
    if (!email.value.trim() || !email.checkValidity()) return erra(email, 'Confira o e-mail. Ele tem esta forma: nome@exemplo.com.');
    if (!aceito.checked) return erra(aceito, 'Marque que aceita receber o aviso. Sem isso, não guardamos o seu e-mail.');
    botao.disabled = true;
    const r = await fetch('/api/v1/interesse', {
      method: 'POST', headers: { 'content-type': 'application/json', 'x-silvea': '1' },
      body: JSON.stringify({ email: email.value.trim(), area: f.dataset['avise'], aceito: true }),
    }).then((x) => x.status, () => 0);
    botao.disabled = false;
    if (r >= 200 && r < 300) {
      const fim = no('p', 'diz-slug', 'Anotado. A gente escreve uma vez, no dia em que abrir. Para sair da lista, é só responder ao e-mail.');
      fim.setAttribute('role', 'status');
      fim.tabIndex = -1;
      f.replaceWith(fim);
      return fim.focus();
    }
    erra(email, r === 429 ? 'Muitos pedidos deste lugar. Tente de novo daqui a pouco.' : r === 422 ? 'Não deu para usar este e-mail. Confira e tente de novo.' : 'Não deu para guardar agora. Confira a internet e tente de novo.');
  });
}
