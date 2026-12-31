<script lang="ts">
  import type { Plano } from '../gestao/tipos';
  import { plural } from '../nucleo/texto';
  import { cabem, precoDe, trocaDeRecursos } from './dados';
  /** Os planos em linhas. O que não cabe na clínica diz por quê e não se escolhe. Na ficha, `troca` diz o que muda para quem já usa. */
  const { planos, valor, atual = valor, usuarios = 0, a_mais = 0, parado = false, troca = false, leva = [], onmuda }: { planos: Plano[]; valor: string; /** O de hoje, quando `valor` é só o escolhido. */ atual?: string; usuarios?: number; /** As que a clínica já comprou além das do plano. */ a_mais?: number; parado?: boolean; troca?: boolean; /** Os recursos que ela guardou de quando o plano mudou. */ leva?: string[]; onmuda: (id: string) => void } = $props();
  const teto = (p: Plano): number | null => cabem({ a_mais }, p.usuarios_ate);
  /** O plano em que ela já está cabe sempre: ela pode ter ficado com o limite de antes. */
  const passa = (p: Plano): boolean => usuarios > (teto(p) ?? Infinity);
  const cabe = (p: Plano): boolean => !passa(p) || (troca && p.id === atual);
  const agora = $derived(planos.find((p) => p.id === atual));
  function muda(p: Plano): string {
    if (!troca || !agora || p === agora) return '';
    const { menos, mais } = trocaDeRecursos(agora, p, leva);
    return [menos && plural(menos, 'recurso a menos', 'recursos a menos'), mais && plural(mais, 'recurso a mais', 'recursos a mais')].filter(Boolean).map((x) => `, ${x}`).join('');
  }
</script>

<div class="planos" role="radiogroup" aria-label="Plano">{#each planos as p (p.id)}<button type="button" role="radio" aria-checked={valor === p.id} disabled={parado || !cabe(p)} onclick={() => valor === p.id || onmuda(p.id)}><i></i><span><b>{p.nome}</b><small>{cabe(p) ? (passa(p) ? 'O plano dela' : teto(p) === null ? 'Sem limite de pessoas' : teto(p) === 1 ? 'Uma pessoa' : `Até ${teto(p)} pessoas${a_mais ? `, já com ${a_mais} a mais` : ''}`) : `Não cabe, já são ${usuarios}`}{cabe(p) ? muda(p) : ''}</small></span><em>{precoDe(p)}</em></button>{/each}</div>

<style>
  .planos {
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    overflow: hidden;
  }
  button {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: 50px;
    padding: 6px 14px;
    text-align: left;
  }
  button + button {
    border-top: 1px solid var(--linha);
  }
  button:hover:not(:disabled) {
    background: var(--nevoa);
  }
  button:focus-visible {
    outline-offset: -2px;
  }
  button:disabled {
    color: var(--tinta-2);
  }
  [aria-checked='true'] {
    background: var(--suave);
  }
  i {
    width: 17px;
    height: 17px;
    flex: none;
    border: 1.5px solid var(--tinta-3);
    border-radius: 50%;
    transition: border 160ms var(--curva);
  }
  [aria-checked='true'] i {
    border: 5.5px solid var(--cor);
  }
  span {
    flex: 1;
  }
  b,
  small {
    display: block;
  }
  b {
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  em {
    font-style: normal;
  }
</style>
