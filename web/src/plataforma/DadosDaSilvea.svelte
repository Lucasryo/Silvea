<script lang="ts">
  import { ehErro, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { Fonte } from '../nucleo/fonte.svelte';
  import Espera from '../pecas/novas/Espera.svelte';
  import { dono as quemResponde } from '../../ferramentas/site-planos.mjs';
  import { WHATSAPP } from '../vitrine/contato';
  import { telefone } from './noSite';

  /** Quem responde pela Silvea e como falar com ela: uma ficha só, que alimenta o rodapé, os termos, a privacidade e a conversa. */
  const { dono }: { dono: boolean } = $props();
  const CAMPOS = [
    { k: 'razao_social', t: 'Razão social', n: 160, dica: '' },
    { k: 'cnpj', t: 'CNPJ', n: 24, dica: '' },
    { k: 'endereco', t: 'Endereço', n: 240, dica: 'Rua, número, cidade, estado e CEP' },
    { k: 'email', t: 'E-mail de contato', n: 160, dica: '' },
    { k: 'encarregado', t: 'Encarregado pelos dados pessoais', n: 160, dica: 'O nome de quem responde quando alguém pergunta dos dados dele' },
  ] as const;
  type Campo = (typeof CAMPOS)[number]['k'] | 'whatsapp';
  type Dados = Record<Campo, string | null> & { versao: number };
  const f = new Fonte<Dados>(() => '/plataforma/dados');
  void f.olha();
  let v = $state<Record<Campo, string>>({ razao_social: '', cnpj: '', endereco: '', email: '', encarregado: '', whatsapp: '' });
  const escritos = (d: Dados): Record<Campo, string> => ({ razao_social: d.razao_social ?? '', cnpj: d.cnpj ?? '', endereco: d.endereco ?? '', email: d.email ?? '', encarregado: d.encarregado ?? '', whatsapp: d.whatsapp ? telefone(d.whatsapp) : '' });
  let lida = 0;
  $effect(() => { if (f.v && f.v.versao !== lida) { lida = f.v.versao; v = escritos(f.v); } });
  const igual = $derived(!!f.v && Object.entries(escritos(f.v)).every(([k, x]) => v[k as Campo].trim() === x));
  const linha = $derived(quemResponde({ razao_social: v.razao_social.trim() || null, cnpj: v.cnpj.trim() || null, endereco: v.endereco.trim() || null, email: null, encarregado: null }));
  let erro = $state('');
  let indo = $state(false);
  const manda = (x: Record<Campo, string>, versao: number): Promise<Dados> => pede<Dados>('PUT', '/plataforma/dados', { versao, ...x }, { repete: false });
  async function guarda(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (!f.v || igual) return;
    indo = true;
    erro = '';
    try {
      const antes = escritos(f.v);
      f.v = await manda($state.snapshot(v), f.v.versao);
      const { versao } = f.v;
      avisos.mostra('Guardado. O site já mostra.', () => void manda(antes, versao).then((d) => (f.v = d), (x) => avisos.ruim(recado(x))));
    } catch (x) {
      erro = recado(x);
      if (ehErro(x, 'versao_antiga')) await f.olha();
    }
    indo = false;
  }
</script>

<div class="pagina-p">
  <Espera {f} n={5} />
  {#if f.v}
    <form class="pilha" onsubmit={guarda}>
      <fieldset class="pilha" disabled={!dono}>
        {#each CAMPOS as c (c.k)}<label class="campo"><span>{c.t}</span><input class="entrada" type={c.k === 'email' ? 'email' : 'text'} maxlength={c.n} autocomplete="off" bind:value={v[c.k]} />{#if c.dica}<small>{c.dica}</small>{/if}</label>{/each}
        <label class="campo"><span>WhatsApp de quem atende</span><input class="entrada" inputmode="tel" maxlength="24" autocomplete="off" placeholder={telefone(WHATSAPP)} bind:value={v.whatsapp} /><small>É para onde vai o botão Conversar, e por onde a clínica pede o cancelamento. Vazio, vale o {telefone(WHATSAPP)}.</small></label>
      </fieldset>
      <p class="site" aria-live="polite"><b>No rodapé do site</b>{linha || 'Nada ainda. O que fica vazio não aparece.'}</p>
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      {#if dono}<button class="bt tinta" disabled={indo || igual}>Guardar</button>{:else}<p class="apoio">Só quem é dono muda estes dados.</p>{/if}
    </form>
  {/if}
</div>

<style>
  form {
    max-width: 560px;
    justify-items: start;
  }
  fieldset,
  .site {
    width: 100%;
  }
  .campo small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .site {
    padding: 12px 14px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    overflow-wrap: anywhere;
  }
  .site b {
    display: block;
    margin-bottom: 2px;
    font-weight: 600;
  }
</style>
