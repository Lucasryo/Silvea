import { prontos } from '../receita/separa';
import { alcanca, entende, type Contexto, type Pedido } from './entende';

/**
 * Quem lê a frase. Hoje são regras, aqui mesmo no aparelho: nada sai da clínica. Outro leitor que venha no lugar
 * devolve os mesmos passos e passa pela mesma peneira: o que a profissão ou o cargo não faz cai fora antes da tela,
 * todo campo chega com o trecho de onde saiu, e a pessoa continua conferindo e assinando do mesmo jeito.
 */
export type Leitor = (frase: string, c: Contexto) => Pedido | Promise<Pedido>;
let leitor: Leitor = entende;
export const troca = (outro: Leitor): void => void (leitor = outro);

export async function lePedido(frase: string, c: Contexto): Promise<Pedido> {
  // Os nomes de remédio descem uma vez só. Sem internet, a dose escrita ainda separa um do outro.
  await prontos().catch(() => {});
  // O leitor que falha não deixa a pessoa na mão: as regras estão sempre aqui.
  const r = await Promise.resolve().then(() => leitor(frase, c)).catch(() => entende(frase, c));
  return { lida: r.lida, passos: r.passos.filter((p) => alcanca(p, c)) };
}
