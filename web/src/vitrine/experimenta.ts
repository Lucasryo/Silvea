import './experimenta.css';
import { no } from './oferta';
import { le, type Volta } from './pedido';

const p2 = (n: number): string => String(n).padStart(2, '0');
const MARCA: Record<Volta['jeito'], string> = { hora: 'Faz na hora', espera: 'Prepara e espera você', resposta: 'Responde', nao: 'Para e avisa' };

/** A pessoa escreve o próprio pedido, ou toca num da lista, e vê o que a Silvea entendeu. Sem este código, fica a lista. */
export function ligaExperimenta(caixa: HTMLElement, quieto: boolean): void {
  const listas = [...caixa.querySelectorAll('dl')];
  const campo = no('input');
  Object.assign(campo, { id: 'pedido', type: 'text', maxLength: 160, autocomplete: 'off', placeholder: 'Marca a Nair amanhã às 10h', enterKeyHint: 'go' });
  const rotulo = no('label', 'so-leitor', 'Escreva um pedido');
  rotulo.htmlFor = campo.id;
  const forma = no('form', 'escreve-aqui', rotulo, campo, no('button', 'bt', 'Pedir'));
  const fala = no('p', 'fala-dela');
  const saida = no('div', 'saida');
  // Quem ouve a tela recebe a resposta inteira, e só ela.
  saida.setAttribute('role', 'status');
  const gota = document.querySelector('.marca svg')!.cloneNode(true);
  const papo = no('div', 'papo', no('p', 'cabo', no('span', 'gotinha', gota), no('b', '', 'Assistente'), no('small', '', 'Nomes inventados')), fala, saida, forma, no('p', 'nada-sai', 'O que você escreve fica só nesta tela. Nada é marcado, cobrado ou enviado.'));

  const mostra = (v: Volta, frase: string): HTMLElement => {
    const lida = no('p', 'lida', ...v.partes.flatMap((x) => [x.b ? no('b', '', x.t) : x.falta ? no('b', 'falta', x.t) : x.t, ' ']));
    const chips = v.completa?.map((fim) => {
      const b = no('button', 'chip', fim);
      b.type = 'button';
      b.addEventListener('click', () => void pede(`${frase.replace(/[\s.?!]+$/, '')} ${fim}`, true));
      return b;
    });
    return no('article', `volta-dela e-${v.jeito}`, no('p', 'jeito', MARCA[v.jeito]), lida, v.texto ? no('p', 'recado', v.texto) : null, chips ? no('p', 'chips', ...chips) : null,
      v.jeito === 'espera' && !chips && v.botao ? no('p', 'fazeres', no('span', 'faz', v.botao)) : null, v.nota ? no('p', 'sub', v.nota) : null);
  };
  let pergunta: Parameters<typeof le>[3] = null;
  let vez = 0;
  async function pede(frase: string, escrita = false): Promise<void> {
    const dita = frase.replace(/\s+/g, ' ').trim();
    if (!dita) return campo.focus();
    const d = new Date();
    fala.textContent = dita;
    if (escrita) campo.value = dita;
    const minha = ++vez;
    const lida = (): Volta[] | null => le(dita, `${d.getFullYear()}-${p2(d.getMonth() + 1)}-${p2(d.getDate())}`, d.getHours() * 60 + d.getMinutes(), pergunta);
    let v = lida();
    if (!v) {
      pergunta = await import('../pergunta/entende').then((m) => m.entende, () => null);
      // Quem pediu outra coisa enquanto isto descia já tem a resposta dela na tela.
      if (minha !== vez) return;
      v = lida() ?? [{ jeito: 'nao', partes: [{ t: 'Não deu para ler agora.' }], nota: 'Confira a internet e peça de novo.' }];
    }
    saida.replaceChildren(...v.slice(0, 4).map((x) => mostra(x, dita)));
    if (!quieto) { papo.classList.remove('chegou'); void papo.offsetWidth; papo.classList.add('chegou'); }
    for (const x of caixa.querySelectorAll('.frases button')) x.setAttribute('aria-pressed', String(!escrita && x.textContent === dita));
  }
  forma.addEventListener('submit', (ev) => { ev.preventDefault(); void pede(campo.value, true); });

  for (const l of listas) {
    const botoes = [...l.querySelectorAll('dt')].map((dt) => {
      const b = no('button', '', dt.textContent);
      b.type = 'button';
      // No celular a resposta mora em cima da lista: a página só sobe se ela não estiver à vista.
      b.addEventListener('click', () => { campo.value = ''; void pede(dt.textContent!); papo.scrollIntoView({ block: 'nearest', behavior: quieto ? 'auto' : 'smooth' }); });
      return no('li', '', b);
    });
    const ul = no('ul', 'frases', ...botoes);
    ul.dataset['lista'] = '';
    ul.toggleAttribute('data-ligada', l.hasAttribute('data-ligada'));
    ul.setAttribute('aria-label', l.getAttribute('aria-label')!);
    l.replaceWith(ul);
  }
  // O exemplo entra antes de a caixa ir para a página: quem ouve a tela só recebe o que pedir.
  const primeira = (i: number): void => void pede(caixa.querySelectorAll('.frases')[i]!.querySelector('button')!.textContent!);
  primeira(0);
  caixa.append(papo);
  caixa.classList.add('de-verdade');
  caixa.querySelectorAll('.abas button').forEach((b, i) => b.addEventListener('click', () => { campo.value = ''; primeira(i); }));
}
