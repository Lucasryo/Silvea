<script lang="ts">
  import { onMount } from 'svelte';
  import { zap } from '../comercial/regra';
  import { busca, le } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { uuid7 } from '../nucleo/id';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, horaDe, partes, somaDias } from '../nucleo/tempo';
  import type { Compromisso, Instante, Lista } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { agenda } from './estado.svelte';
  import { quemSao } from './quem.svelte';
  import type { VagaPerto } from './serie';
  import { recadoDaFalta, tresPerto } from './vaga';

  /** Quem não veio: três horários parecidos com o que a pessoa tinha, a mensagem pronta e um toque para marcar o que ela escolher. */
  interface Props { c: Compromisso; de: Origem | undefined; onfecha: () => void }
  const { c, de, onfecha }: Props = $props();
  let livres = $state.raw<VagaPerto[] | null>(null);
  let texto = $state('');
  let mexeu = false;
  let indo = $state<Instante | ''>('');
  const q = $derived(quemSao.de(c.paciente.id));
  const proximo = $derived(q?.proximos[0]);
  const curto = $derived(agenda.prof(c.profissional_id)?.curto ?? '');
  const fone = $derived(q?.telefone?.replace(/[^\d+]/g, ''));

  // A lista de vagas é curta: com a agenda vazia, um pedido só mal passa de três dias. Pede de semana em semana.
  onMount(() => {
    void quemSao.busca(c.paciente.id, true);
    void (async () => {
      const achou: VagaPerto[] = [];
      let dia = somaDias(sessao.hoje, 1);
      for (let i = 0; i < 4 && new Set(achou.map((x) => partes(x.inicio, sessao.fuso).dia)).size < 4; i++) {
        const { itens } = await le<Lista<VagaPerto>>(`/agenda/vagas${busca({ profissional_id: c.profissional_id, tipo_id: c.tipo_id, de: dia, dias: 7 })}`).catch(() => ({ itens: [] as VagaPerto[] }));
        achou.push(...itens);
        dia = itens.length ? somaDias(partes(itens.at(-1)!.inicio, sessao.fuso).dia, 1) : somaDias(dia, 7);
      }
      livres = tresPerto(achou, c.inicio, sessao.fuso);
      if (!mexeu) texto = recadoDaFalta(c.paciente.nome, c.inicio, livres, curto, sessao.clinica?.nome ?? 'clínica', sessao.hoje, sessao.fuso);
    })();
  });
  const fala = (i: Instante): string => `${diaFalado(partes(i, sessao.fuso).dia, sessao.hoje)} às ${horaDe(i, sessao.fuso)}`;
  /** Um por janela: tocar duas vezes marca uma. */
  const id = uuid7();
  async function marca(x: VagaPerto, fecha: () => void): Promise<void> {
    if (indo) return;
    indo = x.inicio;
    const erro = await agenda.marca({ id, paciente: c.paciente, profissional_id: c.profissional_id, sala_id: c.sala_id, tipo_id: c.tipo_id, inicio: x.inicio, duracao_min: Math.round((Date.parse(c.fim) - Date.parse(c.inicio)) / 60_000), encaixe: false, nota: null, espera_id: null, confirmado: true, ...(c.convenio_id && { convenio_id: c.convenio_id }), ...(c.particular && { particular: true }) });
    indo = '';
    if (erro) avisos.ruim(erro.message);
    else fecha();
  }
  function outro(fecha: () => void): void {
    pedidos.marcar = { paciente: { id: c.paciente.id, nome: c.paciente.nome }, tipo_id: c.tipo_id };
    fecha();
    rota.vai('/agenda');
  }
</script>

<Pop capa="agenda" titulo="Outro horário para {c.paciente.nome}" sub="{alta(agenda.nomeTipo(c.tipo_id))} com {curto}, perto da hora de costume." {de} tipo="centro" largura={480} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      {#if proximo}<p class="ja"><b>Já tem horário {fala(proximo.inicio)}.</b> Talvez só falte confirmar esse.</p>{/if}
      <div>
        <p class="rotulo">Quando a pessoa escolher, toque para marcar</p>
        <div class="tres" aria-busy={!livres}>
          {#each livres ?? [] as x, i (x.inicio)}<button class="ponto sobe" style:--i={i} disabled={indo !== ''} data-foco={i === 0 || undefined} onclick={() => marca(x, fecha)}><small>{alta(diaFalado(partes(x.inicio, sessao.fuso).dia, sessao.hoje))}</small><b>{horaDe(x.inicio, sessao.fuso)}</b></button>
          {:else}<p class="apoio">{livres ? 'Nada livre nas próximas semanas com esta pessoa.' : 'Procurando horários'}</p>{/each}
        </div>
      </div>
      <label class="campo"><span>Mensagem pronta</span><textarea class="entrada" rows="5" maxlength="800" bind:value={() => texto, (v) => { mexeu = true; texto = v; }}></textarea></label>
      {#if q && !q.aceita_mensagem}<p class="miudo">Esta pessoa pediu para não receber mensagem. Prefira ligar.</p>{/if}
      <div class="linha quebra">
        {#if fone && q?.aceita_mensagem}<a class="bt tinta cresce" href={zap(fone, texto)} target="_blank" rel="noopener noreferrer">Abrir a conversa</a>{/if}
        {#if fone}<a class="bt cresce" href="tel:{fone}">Ligar</a>{/if}
        <button class="bt cresce" onclick={() => outro(fecha)}>Outro dia</button>
      </div>
      {#if q && !fone}<p class="miudo">A ficha está sem telefone.</p>{/if}
    </div>
  {/snippet}
</Pop>

<style>
  .ja {
    padding-left: 11px;
    border-left: 2px solid var(--linha-forte);
    font-size: 13px;
  }
  .tres {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 8px;
    margin-top: 6px;
    min-height: 62px;
  }
  .tres .apoio {
    grid-column: 1 / -1;
  }
  .ponto {
    display: grid;
    align-content: center;
    min-height: 62px;
    padding: 6px 12px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    transition: border-color 180ms, background-color 180ms;
  }
  .ponto:hover:not(:disabled) {
    border-color: var(--cor);
    background: var(--suave);
  }
  .ponto b {
    font-size: 17px;
    font-weight: 600;
  }
  .ponto small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  a.bt {
    text-align: center;
  }
</style>
