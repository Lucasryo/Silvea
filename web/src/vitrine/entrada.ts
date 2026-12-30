import './entrada.css';
import capa from './fotos/inicio-1000.avif';
import { ateQuando, jaViu, lembra, no, quanto, reais, type Aviso, type Plano } from './oferta';

/** A janela de entrada: o desconto é um canhoto, o mesmo papel com que o Assistente responde no alto da página. */
function abreEntrada(a: Aviso, planos: Plano[], link: (cupom: string | undefined) => string): void {
  if (document.querySelector('.entrada')) return;
  const c = a.cupom;
  const janela = no('dialog', 'entrada');
  janela.setAttribute('aria-labelledby', 'entrada-t');
  janela.tabIndex = -1;
  const foto = no('img');
  Object.assign(foto, { src: capa, alt: '', width: 1000, height: 600 });
  const titulo = no('h2', '', a.titulo);
  titulo.id = 'entrada-t';
  const fecha = no('button', 'fecha');
  fecha.type = 'button';
  fecha.setAttribute('aria-label', 'Fechar');
  const vai = no('a', 'bt', a.botao);
  vai.href = link(c?.codigo);
  const depoisVejo = no('button', 'liso', 'Agora não');
  depoisVejo.type = 'button';

  const partes: (Node | string | null)[] = [titulo, a.texto && no('p', 'conta-tudo', a.texto)];
  if (c) {
    const menos = c.por_cento ? `${c.por_cento}%` : c.valor ? reais(c.valor) : null;
    const contas = planos.flatMap((p) => { const q = quanto(p, c); return q?.cheio ? [{ nome: p.nome, hoje: q.hoje, cheio: q.cheio }] : []; });
    const linhas = no('dl', '', ...contas.map((p) => no('div', '', no('dt', '', p.nome), no('dd', '', no('s', '', reais(p.cheio)), ' ', no('b', '', reais(p.hoje))))));
    if (menos) partes.push(no('div', 'canhoto-d', no('p', 'menos', no('b', c.por_cento ? '' : 'longo', menos), no('small', '', c.meses === 1 ? 'a menos no primeiro mês' : c.meses ? `a menos por ${c.meses} meses` : 'a menos por mês')), contas.length ? linhas : no('p', 'codigo', no('small', '', 'Cupom'), no('b', '', c.codigo))));
  }
  const letras = [a.ate && `Para quem assina ${ateQuando(a.ate)}.`, c?.meses && 'Depois do desconto, vale o preço cheio do plano.', 'Não gostou em 7 dias, devolvemos tudo.'].filter(Boolean).join(' ');
  janela.append(foto, fecha, no('div', 'dentro', ...partes, no('p', 'acoes', vai, depoisVejo), no('p', 'letrinha', letras)));

  const sai = (): void => janela.close();
  fecha.addEventListener('click', sai);
  depoisVejo.addEventListener('click', sai);
  // O fundo é da própria janela: tocar nele é tocar fora do que está dentro.
  janela.addEventListener('pointerdown', (ev) => { if (ev.target === janela) sai(); });
  janela.addEventListener('close', () => setTimeout(() => janela.remove(), 200));
  document.body.append(janela);
  lembra('entrada', a);
  janela.showModal();
  // O foco começa na janela, para quem ouve a tela começar pelo título, e nenhum botão nasce apertado.
  janela.focus({ preventScroll: true });
}

/** A janela só vem para quem já está lendo: depois de um tempo ou de descer um pouco, e nunca por cima de outra ou de quem escreve. */
export function esperaEntrada(a: Aviso, planos: Plano[], link: (cupom: string | undefined) => string): void {
  const chegou = performance.now();
  const tenta = (): void => {
    const cedo = performance.now() - chegou < 5000;
    const leu = scrollY > innerHeight * 1.2 || performance.now() - chegou > 14_000;
    if (cedo || !leu || document.hidden || document.querySelector(':popover-open, dialog[open]') || document.activeElement?.matches('input, select')) return;
    clearInterval(relogio);
    if (!jaViu('entrada', a)) abreEntrada(a, planos, link);
  };
  const relogio = setInterval(tenta, 1000);
}
