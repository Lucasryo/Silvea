import { quemAberto } from '../faz/mundo';
import { rota } from '../nucleo/rota.svelte';
import { conversa } from './conversa.svelte';
import { desliza } from './desliza';

/** A gota sai do canto e vai para o centro. De uma ficha ou consulta, a conversa já começa sabendo de quem se fala. */
export async function abreAssistente(): Promise<void> {
  const [quem] = await Promise.all([rota.pedacos[1] ? quemAberto() : null, import('../telas/Assistente.svelte')]);
  conversa.comeca();
  if (quem && quem.id !== conversa.pessoa?.id) {
    conversa.nova();
    conversa.pessoa = { id: quem.id, nome: quem.nome };
  }
  await desliza(async () => {
    rota.vai('/assistente');
    // A foto da tela nova só pode sair quando ela já estiver montada.
    for (let i = 0; i < 40 && !document.querySelector('.assistente'); i++) await new Promise((ok) => setTimeout(ok, 12));
  });
}
