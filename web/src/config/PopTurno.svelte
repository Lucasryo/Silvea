<script lang="ts">
  import { onMount } from 'svelte';
  import { agenda } from '../agenda/estado.svelte';
  import CampoHora from '../agenda/CampoHora.svelte';
  import { pal } from '../areas/palavras.svelte';
  import type { Aberta, Horarios } from '../gestao/tipos';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, SEMANA, somaDias } from '../nucleo/tempo';
  import { plural, primeiro } from '../nucleo/texto';
  import type { AgendaResposta, Compromisso } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import type { Atende } from '../primeiro/passos';
  import { ORDEM } from './abre';
  import { blocos, comoAClinica, daClinica, falta, foraDoTurno, segueAClinica, turnos, viraDia, type Bloco } from './turno';

  /** Os dias e as horas em que uma pessoa atende. É o que a agenda oferece e o que o paciente vê para marcar. */
  interface Props { a: Atende; de: Origem; onfecha: () => void; onpronto: (a: Atende) => void }
  const { a, de, onfecha, onpronto }: Props = $props();
  // svelte-ignore state_referenced_locally
  let v = $state.raw<Bloco[]>(blocos(a.expediente));
  let clinica = $state.raw<Aberta[]>([]);
  let marcados = $state.raw<Compromisso[]>([]);
  let erro = $state('');
  let ruim = $state(false);
  let indo = $state(false);
  onMount(() => {
    void le<Horarios>('/horarios').then((h) => {
      clinica = h.dias;
      if (!v.length) v = blocos(h.dias);
    }, () => {});
    // As próximas seis semanas, para dizer quem ficaria de fora antes de guardar.
    if (a.horarios_futuros) void le<AgendaResposta>(`/agenda?de=${sessao.hoje}&ate=${somaDias(sessao.hoje, 41)}`).then((r) => (marcados = r.compromissos.filter((c) => c.profissional_id === a.id)), () => {});
  });
  const novo = $derived(turnos(v));
  const mudou = $derived(JSON.stringify(novo) !== JSON.stringify(turnos(blocos(a.expediente))));
  const igual = $derived(segueAClinica(novo, clinica));
  const fora = $derived(mudou && !falta(v) ? foraDoTurno(marcados, novo, sessao.fuso).length : 0);
  const muda = (n: number, m: Partial<Bloco>): void => {
    erro = '';
    v = v.map((b, i) => (i === n ? { ...b, ...m } : b));
  };
  const livres = $derived(ORDEM.filter((d) => !v.some((b) => b.dias.includes(d))));
  function pausa(n: number): void {
    const b = v[n]!, m = Math.round((b.de_min + b.ate_min) / 120) * 60;
    const p = b.de_min < 720 && b.ate_min > 780 ? { de_min: 720, ate_min: 780 } : { de_min: m, ate_min: m + 30 };
    muda(n, { pausas: [p] });
  }
  /** Quem atende sozinho é a clínica: o horário dela anda junto, e o site marca nos mesmos dias. */
  async function manda(alvo: Atende, e: Aberta[]): Promise<Atende> {
    const x = await pede<Atende>('PATCH', `/profissionais/${alvo.id}`, { versao: alvo.versao, expediente: e });
    if (pal.sozinho) await pede('PUT', '/horarios', { dias: daClinica(e) });
    void agenda.recarrega();
    onpronto(x);
    return x;
  }
  async function guarda(e: SubmitEvent, fecha: () => void): Promise<void> {
    e.preventDefault();
    if (indo) return;
    erro = ruim ? 'Confira as horas.' : falta(v);
    if (erro) return;
    if (!mudou) return fecha();
    indo = true;
    const antes = a.expediente;
    try {
      const x = await manda(a, novo);
      avisos.mostra(pal.sozinho ? 'O seu horário mudou.' : `O horário de ${primeiro(a.nome)} mudou.`, () => void manda(x, antes).then(() => avisos.mostra('O horário voltou ao que era.'), (y: unknown) => avisos.ruim(recado(y))));
      fecha();
    } catch (x) {
      erro = ehErro(x, 'versao_antiga') ? 'Alguém mexeu nesta pessoa agora. Feche e abra de novo.' : recado(x);
    }
    indo = false;
  }
</script>

<Pop capa="agenda" titulo={pal.sozinho ? 'O seu horário' : `Horário de ${primeiro(a.nome)}`} sub="Os dias e as horas que a agenda oferece." {de} tipo="centro" largura={460} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(e) => guarda(e, fecha)}>
      {#each v as b, n (n)}
        <fieldset class={{ varios: v.length > 1 }}>
          <legend class="so-leitor">{n ? `Outro horário, ${n + 1}` : 'Horário'}</legend>
          <div class="dias" role="group" aria-label="Dias">{#each ORDEM as d (d)}<button type="button" class="pilula" aria-label={alta(SEMANA[d]!)} aria-pressed={b.dias.includes(d)} data-foco={!n && d === 1 ? true : undefined} onclick={() => { erro = ''; v = viraDia(v, n, d); }}>{alta(SEMANA[d]!.slice(0, 3))}</button>{/each}</div>
          <div class="dois">
            <CampoHora nome="Das" min={b.de_min} ate={1410} onmuda={(m) => muda(n, { de_min: m, ate_min: Math.max(b.ate_min, m + 30) })} onruim={(x) => (ruim = x)} />
            <CampoHora nome="Às" min={b.ate_min} de={b.de_min + 5} onmuda={(m) => muda(n, { ate_min: m })} onruim={(x) => (ruim = x)} />
          </div>
          {#each b.pausas as p, i (i)}{const troca = $derived((m: object) => muda(n, { pausas: b.pausas.map((x, j) => (j === i ? { ...x, ...m } : x)) }))}
            <div class="dois surge">
              <CampoHora nome="Pausa das" min={p.de_min} onmuda={(m) => troca({ de_min: m, ate_min: Math.max(p.ate_min, m + 15) })} onruim={(x) => (ruim = x)} />
              <CampoHora nome="Às" min={p.ate_min} de={p.de_min + 5} onmuda={(m) => troca({ ate_min: m })} onruim={(x) => (ruim = x)} />
            </div>
          {/each}
          <div class="linha quebra">
            {#if b.pausas.length}<button type="button" class="bt solto" onclick={() => muda(n, { pausas: [] })}>{b.pausas.length > 1 ? 'Sem pausas' : 'Sem pausa'}</button>{:else}<button type="button" class="bt solto" onclick={() => pausa(n)}>Pôr uma pausa</button>{/if}
            {#if v.length > 1}<button type="button" class="bt solto" onclick={() => { erro = ''; v = v.filter((_, i) => i !== n); }}>Tirar este horário</button>{/if}
          </div>
        </fieldset>
      {/each}
      <div class="linha quebra">
        {#if livres.length}<button type="button" class="bt" onclick={() => (v = [...v, { dias: [livres[0]!], de_min: 480, ate_min: 720, pausas: [] }])}>Outro horário em outro dia</button>{/if}
        {#if clinica.length && !igual && !pal.sozinho}<button type="button" class="bt" onclick={() => { erro = ''; v = comoAClinica(v, clinica); }}>Igual ao da clínica</button>{/if}
      </div>
      {#if fora}<p class="fora surge" role="status"><b>{plural(fora, `${pal.pessoa} marcada fica`, `${pal.pessoas} marcadas ficam`)} fora deste horário.</b> Ninguém sai da agenda: combine com cada uma por lá.</p>{/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo" disabled={indo}>Guardar</button>
    </form>
  {/snippet}
</Pop>

<style>
  fieldset {
    display: grid;
    gap: 12px;
    min-width: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }
  .varios {
    padding: 14px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  .dias {
    display: grid;
    grid-template-columns: repeat(7, 1fr);
    gap: 4px;
  }
  .dias .pilula {
    text-align: center;
    min-width: 0;
    padding: 0;
  }
  .dois {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }
  .fora {
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
  }
</style>
