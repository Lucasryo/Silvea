<script lang="ts">
  import { grava } from '../cadastro/grava';
  import type { FichaBase } from '../cadastro/campos';
  import { le, pede, recado } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { AgendaResposta, Id, Profissional } from '../nucleo/tipos';
  import CampoCpf from './CampoCpf.svelte';
  import { recebidoPor } from './recebeu';
  import { faltaNoPapel } from './regra';
  import type { Recebeu } from './tipos';

  /** Sem CNPJ, quem recebe é quem atendeu. O que falta saber dele se pergunta aqui, antes do papel, e vale em todo lugar. */
  interface Props { pagamento: Id; /** Outros pagamentos em que também falta dizer: a mensalidade de cada mês, por exemplo. */ mais?: Id[]; v: Recebeu[]; /** O dia em que se pergunta muitas vezes: sem a frase do que já se sabe. */ curto?: boolean; onmudou: (v: Recebeu[]) => void }
  const { pagamento, mais = [], v, curto = false, onmudou }: Props = $props();
  const falta = $derived(faltaNoPapel(v));
  const edita = $derived(falta?.profissional_id && (sessao.pode('GerenciarEquipe') || sessao.eu?.usuario.profissional_id === falta.profissional_id));
  let gente = $state.raw<Pick<Profissional, 'id' | 'nome'>[] | null>(null);
  let numero = $state({ v: '', vale: true });
  let todos = $state(false);
  let indo = $state(false);
  let erro = $state('');
  $effect(() => {
    if (falta && !falta.nome && !gente) void le<Pick<AgendaResposta, 'profissionais'>>(`/agenda?de=${sessao.hoje}&ate=${sessao.hoje}`).then((c) => (gente = c.profissionais), (e: unknown) => (erro = recado(e)));
  });
  async function faz(q: () => Promise<Recebeu[]>): Promise<void> {
    if (indo) return;
    indo = true;
    erro = '';
    try {
      onmudou(await q());
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
  const diz = (id: Id): Promise<void> => faz(async () => {
    const um = (l: Id): Promise<{ recebeu: Recebeu[] }> => pede('PUT', `/pagamentos/${l}/quem-atendeu`, { profissional_id: id });
    if (todos) for (const l of mais) await um(l);
    return (await um(pagamento)).recebeu;
  });
  const poe = (): Promise<void> => faz(async () => {
    const id = falta!.profissional_id!;
    const rota = `/profissionais/${id}/ficha`;
    await grava(rota, await le<FichaBase>(rota), { cpf: numero.v });
    numero.v = '';
    return v.map((r) => (r.profissional_id === id ? { ...r, falta_cpf: false } : r));
  });
</script>

{#if falta && !falta.nome}
  <fieldset disabled={indo}><legend>Quem atendeu?</legend><p class="apoio">A clínica recebeu no CPF, e o recibo sai no nome de quem atendeu.</p>
    <div class="linha quebra">{#each gente ?? [] as g (g.id)}<button type="button" class="bt" onclick={() => diz(g.id)}>{g.nome}</button>{/each}</div>
    {#if mais.length}<label class="marca"><input type="checkbox" bind:checked={todos} />{mais.length === 1 ? 'Vale também para o outro pagamento' : `Vale também para os outros ${mais.length} pagamentos`} sem essa resposta</label>{/if}</fieldset>
{:else if falta && edita}
  <div class="cpf"><CampoCpf de={falta.nome!} bind:v={numero.v} bind:vale={numero.vale} diz="Sem CNPJ, quem recebe é quem atendeu, e o recibo leva o CPF." /><button type="button" class="bt" disabled={indo || !numero.v || !numero.vale} onclick={poe}>Guardar na ficha</button></div>
{:else if falta}<p class="nota">Falta o CPF de {falta.nome}, que recebeu este pagamento. Quem cuida da equipe põe na ficha, em Equipe, e aí o recibo sai.</p>
{:else if !curto && recebidoPor(v)}<p class="apoio">{recebidoPor(v)}</p>{/if}
{#if erro}<p class="erro" role="alert">{erro}</p>{/if}

<style>
  fieldset,
  .cpf {
    display: grid;
    gap: 8px;
  }
  legend {
    padding: 0;
    margin-bottom: 2px;
    font-weight: 550;
  }
  .apoio {
    padding-left: 2px;
    font-size: 12.5px;
  }
  .marca {
    display: flex;
    align-items: center;
    gap: 9px;
    min-height: var(--alvo);
    cursor: pointer;
  }
  .marca input {
    width: 16px;
    height: 16px;
    accent-color: var(--cor);
  }
  .cpf .bt {
    justify-self: start;
  }
  .nota {
    padding: 10px 12px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
  }
</style>
