<script lang="ts">
  import { onMount } from 'svelte';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import type { Mudou } from '../nucleo/aovivo';
  import { avisos } from '../nucleo/avisos.svelte';
  import { aoVivo, sessao } from '../nucleo/sessao.svelte';
  import { diaFalado, horaDe, partes } from '../nucleo/tempo';
  import { primeiro } from '../nucleo/texto';
  import type { AvisoPaciente, Lista } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import type { NomeIcone } from '../pecas/icones';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pessoa from '../pecas/Pessoa.svelte';
  import Pop from '../pecas/Pop.svelte';

  /** O que o paciente contou pelo celular. Nada vira registro sozinho: alguém da equipe confere. */
  let itens = $state.raw<AvisoPaciente[]>([]);
  let mais = $state<string | null>(null);
  let aberto = $state<{ a: AvisoPaciente; de: Origem } | null>(null);
  let nota = $state('');
  let indo = $state(false);
  let erro = $state('');
  const CAMPO: Record<string, string> = { nome: 'Nome', telefone: 'Telefone', email: 'E-mail', convenio: 'Convênio' };
  const RESPOSTA: Record<string, string> = { quero: 'Quer fazer', pensando: 'Está pensando', nao_quero: 'Não quer agora' };
  const txt = (v: unknown): string => (typeof v === 'string' || typeof v === 'number' ? String(v) : '');

  async function busca(cursor = ''): Promise<void> {
    try {
      const l = await le<Lista<AvisoPaciente>>(`/avisos${cursor && `?cursor=${encodeURIComponent(cursor)}`}`);
      itens = cursor ? [...itens, ...l.itens] : l.itens;
      mais = l.cursor ?? null;
    } catch (e) {
      if (!ehErro(e, 'sem_permissao')) avisos.ruim(recado(e), () => void busca(cursor));
    }
  }
  onMount(() => {
    void busca();
    const a = aoVivo.ouve('mudou', (x) => (x as Mudou).tipo === 'aviso' && void busca());
    const b = aoVivo.ouve('recarregue', () => void busca());
    return () => {
      a();
      b();
    };
  });
  function diz(a: AvisoPaciente): { icone: NomeIcone; t: string; s: string; tom: string } {
    const d = a.dados;
    if (a.tipo === 'alergia') {
      if (d.nega) return { icone: 'alerta', t: 'Diz que não tem alergia', s: 'A ficha tem alergia registrada', tom: 'critico' };
      return { icone: 'alerta', t: `Alergia a ${txt(d.substancia).toLowerCase()}`, s: `${d.reacao ? `Reação: ${txt(d.reacao)}` : 'Não contou a reação'}${d.retirada ? '. Depois tirou da resposta' : ''}`, tom: 'critico' };
    }
    if (a.tipo === 'cadastro') return { icone: 'pessoa', t: 'Mudou o cadastro', s: Object.keys(CAMPO).filter((k) => k in d).map((k) => CAMPO[k]!.toLowerCase()).join(', '), tom: 'cor' };
    return { icone: 'receita', t: RESPOSTA[txt(d.resposta)] ?? 'Respondeu o orçamento', s: txt(d.texto) || txt(d.titulo) || 'Orçamento', tom: d.resposta === 'quero' ? 'feito' : 'cor' };
  }
  async function confere(resultado: 'registrado' | 'descartado' | 'visto', fecha: () => void): Promise<void> {
    const a = aberto!.a;
    indo = true;
    erro = '';
    try {
      await pede('POST', `/avisos/${a.id}/conferir`, { resultado, ...(nota.trim() && { nota: nota.trim() }) });
    } catch (e) {
      if (!ehErro(e, 'ja_conferido')) {
        erro = recado(e);
        indo = false;
        return;
      }
    }
    indo = false;
    itens = itens.filter((x) => x.id !== a.id);
    fecha();
    avisos.mostra('Conferido');
  }
</script>

{#if itens.length}
  <section aria-labelledby="t-rec">
    <h2 id="t-rec">Chegou do celular dos pacientes</h2>
    <div class="faixa">
      {#each itens as a, i (a.id)}
        {const x = $derived(diz(a))}
        <button class={['cartao carta sobe', { vivo: i === 0 }]} style:--i={Math.min(i, 8)} onclick={(e) => { nota = ''; erro = ''; aberto = { a, de: origemDe(e) }; }}>
          <i class={x.tom}><Icone nome={x.icone} /></i><span class="cresce"><b class="corta">{x.t}</b><small class="corta">{a.paciente.nome}</small></span>
        </button>
      {/each}
      {#if mais}<button class="bt solto" onclick={() => busca(mais!)}>Ver mais</button>{/if}
    </div>
  </section>
{/if}

{#if aberto}
  {const a = $derived(aberto.a)}
  {const x = $derived(diz(a))}
  <Pop titulo={x.t} sub="{diaFalado(partes(a.criado_em, sessao.fuso).dia, sessao.hoje)}, {horaDe(a.criado_em, sessao.fuso)}, pelo celular" de={aberto.de} largura={400} onfecha={() => (aberto = null)}>
    {#snippet children(fecha)}
      <div class="pilha">
        <p><b><Pessoa id={a.paciente.id} nome={a.paciente.nome} /></b></p>
        {#if a.tipo === 'cadastro'}
          <dl>{#each Object.keys(CAMPO).filter((k) => k in a.dados) as k (k)}<div><dt>{CAMPO[k]}</dt><dd>{txt(a.dados[k])}</dd></div>{/each}</dl>
          <p class="apoio">Mude na ficha se estiver certo. O sistema não troca sozinho.</p>
        {:else if a.tipo === 'alergia'}
          <p>{x.s}.</p>
          <p class="apoio">Converse com {primeiro(a.paciente.nome)} e registre no atendimento. Só depois a receita avisa.</p>
        {:else}<p>{x.s}</p><p class="apoio">A resposta não fecha o orçamento. Combine o pagamento com {primeiro(a.paciente.nome)}.</p>{/if}
        <label class="campo"><span>Nota, se precisar</span><input class="entrada" maxlength="300" bind:value={nota} /></label>
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
        {#if a.tipo === 'orcamento'}<button class="bt tinta todo" data-foco disabled={indo} onclick={() => confere('visto', fecha)}>Já vi</button>
        {:else}
          <button class="bt tinta todo" data-foco disabled={indo} onclick={() => confere('registrado', fecha)}>{a.tipo === 'alergia' ? 'Já registrei no prontuário' : 'Já mudei na ficha'}</button>
          <button class="bt todo" disabled={indo} onclick={() => confere('descartado', fecha)}>Conferi e não se aplica</button>
        {/if}
      </div>
    {/snippet}
  </Pop>
{/if}

<style>
  .faixa {
    display: flex;
    gap: 12px;
    margin: 12px -4px 0;
    padding: 4px;
    overflow-x: auto;
    scrollbar-width: thin;
  }
  .faixa button.cartao {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 280px;
    flex: none;
    min-height: 58px;
    padding: 10px 16px 10px 12px;
  }
  .faixa .vivo {
    border-color: var(--ambar);
  }
  i {
    display: grid;
    place-items: center;
    width: 42px;
    height: var(--alvo);
    flex: none;
    border-radius: var(--r);
  }
  i.critico {
    background: var(--critico-suave);
    color: var(--critico);
  }
  i.cor {
    background: var(--suave);
    color: var(--link);
  }
  i.feito {
    background: var(--feito-suave);
    color: var(--feito);
  }
  b,
  small {
    display: block;
  }
  b {
    font-weight: 600;
  }
  small {
    font-size: 13px;
    color: var(--tinta-2);
  }
  dl {
    display: grid;
    gap: 8px;
  }
  dl div {
    display: flex;
    justify-content: space-between;
    gap: 16px;
  }
  dt {
    color: var(--tinta-2);
  }
  dd {
    font-weight: 600;
    text-align: right;
    overflow-wrap: anywhere;
  }
</style>
