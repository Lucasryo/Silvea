import { le } from '../nucleo/api';
import { sessao } from '../nucleo/sessao.svelte';
import type { ModeloDocumento } from '../nucleo/tipos';
import { clinico } from './texto';

/** Quem assina o quê: folha clínica é de quem atende, e o resto é de quem colhe assinatura. */
export const assino = (m: Pick<ModeloDocumento, 'assina' | 'tipo'>): boolean => (clinico(m) ? sessao.pode('Prescrever') && Boolean(sessao.eu?.usuario.profissional_id) : sessao.pode('ColherAssinaturaPaciente'));

/** Esta pessoa tem alguma folha para fazer? Enquanto não se sabe, não se oferece: botão que abre uma caixa vazia não ajuda. */
class Faz {
  #tem = $state<{ de: string; tem: boolean } | null>(null);
  #indo = '';
  get tem(): boolean {
    return this.#tem?.de === sessao.eu?.usuario.id && Boolean(this.#tem?.tem);
  }
  olha(): void {
    const de = sessao.eu?.usuario.id;
    if (!de || !sessao.pode('VerDocumentos') || this.#indo === de || this.#tem?.de === de) return;
    this.#indo = de;
    void le<{ itens: ModeloDocumento[] }>('/documentos/modelos')
      .then((l) => void (this.#tem = { de, tem: l.itens.some((m) => m.ativo && assino(m)) }), () => {})
      .finally(() => (this.#indo = ''));
  }
}
export const fazDocumento = new Faz();
