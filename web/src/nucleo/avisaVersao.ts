import { app } from './app.svelte';
import { avisos } from './avisos.svelte';
import type { Porque } from './pecaVelha';

/** O recado de quando a tela não pôde se atualizar sozinha. A faixa de versão nova fica depois que ele some. */
export function avisaVersao(porque: Porque, atualiza: () => void): void {
  if (porque === 'versao') app.nova = true;
  avisos.ruim(porque === 'versao' ? 'Saiu uma versão nova da Silvea, e esta parte só abre nela. Termine o que está escrevendo e atualize.' : 'A internet falhou e uma parte da tela não abriu. Quando ela voltar, atualize.', atualiza, 'Atualizar');
}
