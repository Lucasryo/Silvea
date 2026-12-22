<script lang="ts">
  import { onMount } from 'svelte';
  import type { PessoaDaEquipe } from '../gestao/tipos';
  import { le } from '../nucleo/api';
  import { liga } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { plural } from '../nucleo/texto';
  import Icone from '../pecas/Icone.svelte';

  /** Os primeiros passos da clínica nova. Cada gota enche quando o passo acontece de verdade, e o cartão some no fim. */
  const CHAVE = 'silvea.chegada';
  interface Passo { t: string; diz: string; para: string; feito: boolean }
  let v = $state.raw<Passo[] | null>(null);
  let fechou = $state(localStorage.getItem(CHAVE) === sessao.clinica?.id);
  onMount(async () => {
    if (fechou) return;
    try {
      const [m, e, p] = await Promise.all([le<{ endereco: string | null }>('/clinica/dados'), le<{ itens: PessoaDaEquipe[] }>('/equipe'), le<{ itens: unknown[] }>('/pacientes?busca=')]);
      v = [
        { t: 'Diga onde a clínica fica', diz: 'Endereço e registro saem em todo papel', para: '/clinica', feito: Boolean(m.endereco) },
        { t: 'Traga a equipe', diz: 'Cada pessoa com o próprio acesso', para: '/equipe', feito: e.itens.length > 1 },
        { t: 'Cadastre o primeiro paciente', diz: 'Nome e telefone já bastam', para: '/pacientes', feito: p.itens.length > 0 },
      ];
    } catch {
      /* sem resposta o cartão não aparece: nada depende dele */
    }
  });
  const falta = $derived(v?.filter((p) => !p.feito) ?? []);
  function some(): void {
    localStorage.setItem(CHAVE, sessao.clinica!.id);
    fechou = true;
  }
</script>

{#if v && falta.length && !fechou}
  <section class="sobe" aria-label="Primeiros passos">
    <div class="linha larga"><div><h2>A casa é nova. {falta.length === 1 ? 'Falta uma coisa.' : `Faltam ${falta.length} coisas.`}</h2><p class="apoio">{plural(v.length - falta.length, 'passo pronto', 'passos prontos')} de {v.length}. Em qualquer ordem, no seu tempo.</p></div><button class="bt solto" onclick={some}>Esconder</button></div>
    <ol>{#each v as p, i (p.para)}<li class="sobe" style:--i={i + 1}><a href={p.para} class={{ feito: p.feito, vez: p === falta[0] }} {@attach liga}><i></i><span class="cresce"><b>{p.t}</b><small>{p.feito ? 'Pronto' : p.diz}</small></span><Icone nome={p.feito ? 'certo' : 'dir'} t={18} /></a></li>{/each}</ol>
  </section>
{/if}

<style>
  section {
    margin-bottom: 26px;
    padding: 24px;
    border-radius: var(--r-g);
    background: var(--nevoa);
  }
  ol {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(250px, 1fr));
    gap: 12px;
    margin-top: 18px;
  }
  a {
    display: flex;
    align-items: center;
    gap: 16px;
    height: 100%;
    min-height: 84px;
    padding: 14px 18px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: #fff;
    color: inherit;
    text-decoration: none;
    transition: transform 220ms var(--curva), border-color 220ms;
  }
  a:hover {
    transform: translateY(-3px);
    border-color: var(--linha-forte);
  }
  .vez {
    border-color: var(--ambar);
    box-shadow: 0 0 0 3px var(--atencao-suave);
  }
  i {
    width: 22px;
    height: 22px;
    flex: none;
    border: 2px solid var(--ambar);
    border-radius: 0 50% 50% 50%;
    transform: rotate(45deg);
  }
  .feito i {
    background: var(--ambar);
  }
  b {
    font-weight: 600;
  }
  .feito b {
    color: var(--tinta-2);
  }
  small {
    display: block;
    font-size: 13px;
    color: var(--tinta-2);
  }
</style>
