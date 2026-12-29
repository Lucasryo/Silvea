<script lang="ts">
  import { ehErro, le, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, somaDias } from '../nucleo/tempo';
  import type { Dia } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Data from '../pecas/novas/Data.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Cita from './Cita.svelte';
  import { cria, juntaPapel, muda, type NoPapel, type Papeis, type Papel, TIPO_PAPEL, type TipoPapel } from './dados';
  interface Props { p: Papel | null; ajuda: Papeis['ajuda']; tipos: TipoPapel[]; de: Origem; onmudou: () => void; onfecha: () => void }
  const { p, ajuda, tipos, de, onmudou, onfecha }: Props = $props();
  /** Como o papel está no servidor, pelo que se sabe. Muda se outra pessoa guardar no meio. */
  // svelte-ignore state_referenced_locally
  let la = $state.raw(p);
  const DIZ: Record<keyof NoPapel, string> = { tipo: 'o que é', nome: 'o nome', numero: 'o número', onde: 'onde está', vence_em: 'a validade' };
  /** A janela não fecha nem perde o que foi digitado: junta com o que chegou, diz o que mudou e deixa guardar. */
  async function confereDeNovo(): Promise<void> {
    const antes = la!;
    const novo = (await le<Papeis>('/papeis-da-casa')).itens.find((x) => x.id === antes.id);
    if (!novo) return;
    const r = juntaPapel({ ...f }, antes, novo);
    Object.assign(f, { ...r.f, numero: r.f.numero ?? '', onde: r.f.onde ?? '' });
    la = novo;
    const v = r.troca.map((k) => `${DIZ[k]} (${k === 'vence_em' ? diaCheio(novo.vence_em) : k === 'tipo' ? TIPO_PAPEL[novo.tipo] : (novo[k] ?? 'vazio')})`);
    erro = `Outra pessoa mudou este papel agora. ${v.length ? `Ela trocou ${v.join(', ')}. O que você escreveu continua aqui, e guardar põe o seu no lugar.` : 'O que ela mudou já está aqui, junto com o que você escreveu. Confira e toque em Guardar.'}`;
  }
  // svelte-ignore state_referenced_locally
  let f = $state({ tipo: (p?.tipo ?? null) as TipoPapel | null, nome: p?.nome ?? '', numero: p?.numero ?? '', onde: p?.onde ?? '', vence_em: (p?.vence_em ?? null) as Dia | null });
  let indo = $state(false);
  let erro = $state('');
  const a = $derived(ajuda.find((x) => x.tipo === f.tipo));
  function meses(n: number): Dia {
    const h = new Date(`${sessao.hoje}T12:00:00Z`);
    const dia = h.getUTCDate();
    h.setUTCDate(1);
    h.setUTCMonth(h.getUTCMonth() + n);
    h.setUTCDate(Math.min(dia, new Date(Date.UTC(h.getUTCFullYear(), h.getUTCMonth() + 1, 0)).getUTCDate()));
    return h.toISOString().slice(0, 10);
  }
  function escolhe(t: TipoPapel): void {
    if (f.tipo && f.nome === TIPO_PAPEL[f.tipo]) f.nome = '';
    f.tipo = t;
    if (!f.nome.trim() && t !== 'outro') f.nome = TIPO_PAPEL[t];
  }
  async function guarda(fecha: () => void, ativo?: boolean): Promise<void> {
    indo = true;
    erro = '';
    const corpo = { nome: f.nome.trim(), tipo: f.tipo, numero: f.numero.trim() || null, onde: f.onde.trim() || null, vence_em: f.vence_em };
    try {
      await (p ? muda(`/papeis-da-casa/${p.id}`, ativo === undefined ? { versao: la!.versao, ...corpo } : { versao: la!.versao, ativo }) : cria('/papeis-da-casa', corpo));
      onmudou();
      fecha();
      avisos.mostra(ativo === false ? 'Fora de uso. Não avisa mais.' : p && p.vence_em !== f.vence_em ? 'Validade renovada. A de antes fica no histórico.' : 'Guardado. O sistema avisa antes de vencer.');
    } catch (e) {
      erro = recado(e);
      if (p && ehErro(e, 'versao_antiga')) await confereDeNovo().catch(() => {});
    } finally {
      indo = false;
    }
  }
  /** O que falta para guardar, dito antes de a pessoa tocar num botão apagado. */
  const falta = $derived(!f.tipo ? 'Escolha o que é, para guardar.' : f.nome.trim().length < 2 ? 'Falta o nome.' : !f.vence_em ? 'Falta dizer até quando vale.' : '');
</script>

<Pop capa="papel" titulo={p ? p.nome : 'Guardar validade'} tipo="centro" largura={440} {de} {onfecha}>
  <div class="pilha">
    <div class="campo"><span>O que é</span><div class="linha quebra" role="radiogroup" aria-label="O que é">{#each tipos as t (t)}<button class="pilula" role="radio" aria-checked={f.tipo === t} onclick={() => escolhe(t)}>{TIPO_PAPEL[t]}</button>{/each}</div></div>
    {#if a}<p class="apoio">{a.texto} <Cita norma={a.norma} onde={a.onde} /></p>{/if}
    {#if f.tipo}
      <label class="campo"><span>Nome</span><input class="entrada" maxlength="120" bind:value={f.nome} /></label>
      <div class="campo"><span>Vale até</span><div class="linha quebra"><Data nome="Vale até" valor={f.vence_em} min={somaDias(sessao.hoje, -3650)} onmuda={(x) => (f.vence_em = x)} />
        {#if a?.meses}<button class="pilula" onclick={() => (f.vence_em = meses(a.meses!))}>Feito hoje, vale {a.meses} meses</button>{:else}<button class="pilula" onclick={() => (f.vence_em = meses(12))}>Daqui a um ano</button>{/if}</div></div>
      <label class="campo"><span>Número, se tiver</span><input class="entrada" maxlength="60" bind:value={f.numero} /></label>
      <label class="campo"><span>Onde está o papel</span><input class="entrada" maxlength="200" placeholder="Pasta azul do armário" bind:value={f.onde} /></label>
    {/if}
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    {#if falta && !erro}<p class="miudo" role="status">{falta}</p>{/if}
  </div>
  {#snippet pe(fecha)}{#if p}<button class="bt solto" disabled={indo} onclick={() => guarda(fecha, !p.ativo)}>{p.ativo ? 'Tirar de uso' : 'Voltar a usar'}</button><span class="cresce"></span>{/if}<button class="bt tinta" disabled={indo || !f.tipo || f.nome.trim().length < 2 || !f.vence_em} onclick={() => guarda(fecha)}>Guardar</button>{/snippet}
</Pop>
