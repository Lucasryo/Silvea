import { ErroApi, le, pede } from '../nucleo/api';
import type { Mudou } from '../nucleo/aovivo';
import { uuid7 } from '../nucleo/id';
import { aoVivo } from '../nucleo/sessao.svelte';
import type { Ajuda } from './ajuda';
import type { Pedido, Situacao } from './tipos';

/** O que há ligado aqui. Pergunta uma vez por visita: a tela só oferece o que existe. */
class Ligada {
  s = $state.raw<Situacao | null>(null);
  /** Pode pedir agora: há fornecedor e a gerência ligou. */
  pronta = $derived(Boolean(this.s?.cabeca && this.s.acordo?.aceita));
  busca = async (): Promise<void> => {
    this.s = await le<Situacao>('/ia');
  };
}
export const ia = new Ligada();

/** Manda o pedido e espera a resposta pelo aviso ao vivo, perguntando de novo se ele não vier. */
export async function pergunta<T>(caminho: string, corpo: object, sinal?: AbortSignal): Promise<Pedido<T> & { resultado: T }> {
  const id = uuid7();
  let acorda = (): void => {};
  const solta = aoVivo.ouve('mudou', (d) => (d as Mudou).id === id && acorda());
  // Quem manda parar não espera a próxima pergunta ao servidor.
  sinal?.addEventListener('abort', () => acorda(), { once: true });
  try {
    let p = await pede<Pedido<T>>('POST', caminho, { id, ...corpo }, { repete: true, sinal });
    while (p.situacao === 'indo') {
      await new Promise<void>((r) => {
        const t = setTimeout(r, 2500);
        acorda = () => (clearTimeout(t), r());
      });
      sinal?.throwIfAborted();
      p = await le<Pedido<T>>(`/ia/pedidos/${id}`, { sinal });
    }
    if (p.situacao === 'falhou' || !p.resultado) throw new ErroApi(200, 'ia_falhou', p.erro ?? 'Não deu desta vez. Tente de novo.');
    return { ...p, resultado: p.resultado };
  } finally {
    solta();
  }
}

/** As linhas que entram no texto de um atendimento, zero para tirar. O prontuário guarda na mesma hora: sem resposta, o texto não entra. */
export const anota = (id: string, aceitos: number): Promise<Ajuda> => pede<Ajuda>('POST', `/ia/pedidos/${id}/decidir`, { aceitos }, { repete: true });
/** Quem foi atendido soube que a IA ajudou, ou o toque foi engano. */
export const conta = (atendimento: string, contada: boolean): Promise<Ajuda> => pede<Ajuda>('PUT', `/atendimentos/${atendimento}/ajuda-ia`, { contada }, { repete: true });

/** Conta quantas a pessoa aceitou, fora do prontuário. Se não chegar, só a estatística perde. */
export const decide = (id: string, aceitos: number): void => void pede('POST', `/ia/pedidos/${id}/decidir`, { aceitos }).catch(() => {});
