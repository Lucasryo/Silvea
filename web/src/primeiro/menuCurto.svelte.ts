import { noAparelho } from '../nucleo/caixa';
import { sessao } from '../nucleo/sessao.svelte';
import { comeco, type Chegada } from './chegada.svelte';
import { noPrimeiroDia, semConvenio, soOQueUsa } from './enxuto';

const CHAVE = 'silvea.enxuto';
class Enxuto {
  // O menu nasce do tamanho que tinha na última visita: encolher na frente da pessoa assusta.
  #antes = $state.raw(noAparelho.le(CHAVE));
  liga(): void {
    const id = sessao.clinica!.id;
    void comeco.olha(id).then(() => {
      if (!comeco.veio) return;
      const curto = noPrimeiroDia(comeco.v);
      if (curto || comeco.recebe === 'particular') noAparelho.poe(CHAVE, `${id} ${comeco.recebe}${curto ? ' curto' : ''}`);
      else if (this.#antes?.startsWith(id)) noAparelho.tira(CHAVE);
      this.#antes = null;
    });
  }
  telas<T extends { raiz: string }>(l: T[], aberta: string | undefined): T[] {
    const [id, disse, tamanho] = this.#antes?.split(' ') ?? [], antes = !comeco.veio && id === sessao.clinica?.id;
    const recebe = comeco.veio ? comeco.recebe : antes ? (disse as Chegada['recebe']) : null;
    const curto = comeco.veio ? noPrimeiroDia(comeco.v) : antes && tamanho === 'curto';
    const cabem = semConvenio(l, recebe, Boolean(sessao.eu?.convenios), aberta);
    return curto && !sessao.areas.some((a) => a !== 'medica') ? soOQueUsa(cabem, recebe, aberta) : cabem;
  }
}
export const enxuto = new Enxuto();
