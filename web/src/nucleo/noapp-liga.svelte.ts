import { agenda } from '../agenda/estado.svelte';
import { diz, ouve } from './noapp';
import { parado } from './parado.svelte';
import { rota } from './rota.svelte';
import { aoVivo, sessao } from './sessao.svelte';

type Aba = { raiz: string; nome: string; n: number };
export type Abre = 'mais' | 'busca' | 'criar' | 'perfil';

/**
 * Só carrega dentro do aplicativo. Conta onde a pessoa está, para o dia dela aparecer por cima na hora certa, e atende o
 * que vem de lá. O menu também sai daqui: a barra do aplicativo é sempre a mesma desta tela.
 */
export function ligaNoApp(menu: () => { abas: Aba[]; mais: boolean; busca: boolean }, abre: (q: Abre) => void): () => void {
  let janelas = $state(0);
  const conta = (): void => void (janelas = document.querySelectorAll('dialog[open]').length);
  const olho = new MutationObserver(conta);
  olho.observe(document.body, { subtree: true, childList: true, attributeFilter: ['open'] });
  conta();
  const soltos = [
    $effect.root(() => {
      $effect(() => diz({ t: 'onde', caminho: rota.caminho, aberto: janelas > 0, travada: parado.travada || sessao.venceu }));
      $effect(() => diz({ t: 'menu', ...menu() }));
      // Um horário que mudou chega aqui pelo fio ao vivo: o aplicativo pergunta de novo, e não abre outro fio.
      $effect(() => {
        void agenda.comps.size;
        diz({ t: 'mudou' });
      });
    }),
    aoVivo.ouve('compromisso', () => diz({ t: 'mudou' })),
    aoVivo.ouve('recarregue', () => diz({ t: 'mudou' })),
    ouve('vai', (m) => {
      if (typeof m.caminho === 'string' && m.caminho.startsWith('/')) rota.vai(m.caminho);
    }),
    ouve('abre', (m) => abre(m.q as Abre)),
    // O voltar do aparelho fecha a janela de cima, como Esc.
    ouve('volta', () => void [...document.querySelectorAll<HTMLDialogElement>('dialog[open]')].at(-1)?.dispatchEvent(new Event('cancel', { cancelable: true }))),
    // Quem mexe no dia, que é do aplicativo, também está aqui: a tela não trava embaixo.
    ouve('mexeu', () => void dispatchEvent(new Event('pointerdown'))),
  ];
  return () => {
    olho.disconnect();
    soltos.forEach((f) => f());
    if (!sessao.eu) diz({ t: 'onde', caminho: rota.caminho, aberto: false, travada: false });
  };
}
