import { ehErro, pede, recado } from '../nucleo/api';
import { avisos } from '../nucleo/avisos.svelte';
import { uuid7 } from '../nucleo/id';
import { rota } from '../nucleo/rota.svelte';
import type { Atendimento, Id } from '../nucleo/tipos';
import type { Origem } from '../pecas/lugar';

type Corpo = { compromisso_id: Id } | { paciente_id: Id };
/** Começar ou continuar uma consulta, de qualquer tela. Quem já foi atendido hoje, ou está agora com um colega, vira pergunta antes de nascer outra folha. */
class Comeca {
  duvida = $state.raw<{ diz: string; corpo: Corpo; de: Origem | undefined; jaFoi: boolean } | null>(null);
  /** Devolve `true` quando a consulta abriu. */
  async abre(corpo: Corpo, de?: Origem, certo = false): Promise<boolean> {
    try {
      const a = await pede<Atendimento>('POST', '/atendimentos', { id: uuid7(), ...corpo, ...(!certo && { pergunta: true }) }, { repete: true });
      avisos.naTela();
      rota.vai(`/atendimento/${a.id}`);
      return true;
    } catch (e) {
      if (ehErro(e, 'ja_atendeu_hoje', 'com_colega')) this.duvida = { diz: recado(e), corpo, de, jaFoi: ehErro(e, 'ja_atendeu_hoje') };
      else avisos.ruim(recado(e));
      return false;
    }
  }
}
export const comeca = new Comeca();
