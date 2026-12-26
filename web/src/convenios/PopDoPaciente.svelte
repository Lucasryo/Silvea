<script lang="ts">
  import { onMount } from 'svelte';
  import type { FichaBase } from '../cadastro/campos';
  import { grava } from '../cadastro/grava';
  import { ehErro, le, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { primeiro } from '../nucleo/texto';
  import type { Id, Paciente } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Carteirinha from './Carteirinha.svelte';
  import Escolhe from './Escolhe.svelte';
  import { opcoes } from './opcoes.svelte';

  /** Quem paga por esta pessoa. Escolhe na lista e, se for convênio, preenche a carteirinha. */
  interface Props {
    p: Paciente;
    /** O que a pessoa escreveu pelo celular, para a equipe conferir. */
    disse?: string;
    de: Origem;
    onfecha: () => void;
    onmudou: (p: Paciente, carteirinha: string | null) => void;
  }
  const { p, disse = '', de, onfecha, onmudou }: Props = $props();
  const nome = $derived(p.nome_social ?? p.nome);
  // svelte-ignore state_referenced_locally
  let quem = $state<Id | null>(p.convenio_id ?? null);
  // svelte-ignore state_referenced_locally
  let validade = $state(p.convenio_validade ?? '');
  let numero = $state('');
  let ficha = $state.raw<FichaBase | null>(null);
  let erro = $state('');
  let indo = $state(false);
  const rota = $derived(`/pacientes/${p.id}`);
  const carteirinha = (f: FichaBase | null): string => (typeof f?.carteirinha === 'string' ? f.carteirinha : '');
  onMount(() => void le<FichaBase>(`${rota}/ficha`).then((f) => { ficha = f; numero ||= carteirinha(f); }, (e: unknown) => void (erro = recado(e))));
  /** Escrito à mão e sem vínculo: nada do financeiro anda até alguém escolher. */
  const solto = $derived(p.convenio && !p.convenio_id ? p.convenio : '');
  const escolhido = $derived(quem ? (opcoes.itens?.find((o) => o.id === quem)?.nome ?? p.convenio ?? '') : '');
  function escolhe(id: Id | null): void {
    // A carteirinha é de um convênio só. Voltou ao que era, volta a que estava guardada.
    const mesmo = id === (p.convenio_id ?? null);
    if (id !== quem) [numero, validade] = mesmo ? [carteirinha(ficha), p.convenio_validade ?? ''] : solto && !quem ? [numero, validade] : ['', ''];
    quem = id;
  }
  const mudouFicha = $derived({ ...((quem !== (p.convenio_id ?? null) || (solto && !quem)) && { convenio_id: quem }), ...((quem ? validade || null : null) !== p.convenio_validade && { convenio_validade: quem ? validade || null : null }) });
  const novoNumero = $derived(quem ? numero.trim() : '');
  const mudou = $derived(Object.keys(mudouFicha).length > 0 || (ficha && novoNumero !== carteirinha(ficha)));
  async function guarda(e: SubmitEvent, fecha: () => void): Promise<void> {
    e.preventDefault();
    if (indo || !mudou || !ficha) return;
    indo = true;
    erro = '';
    const antes = p, fAntes = ficha;
    try {
      const n = Object.keys(mudouFicha).length ? ((await grava(rota, p as unknown as FichaBase, mudouFicha)) as unknown as Paciente) : p;
      const f = novoNumero !== carteirinha(fAntes) ? await grava(`${rota}/ficha`, fAntes, { carteirinha: novoNumero || null }) : fAntes;
      onmudou(n, carteirinha(f) || null);
      fecha();
      avisos.mostra(quem ? `${primeiro(nome)} é do ${escolhido}` : `${primeiro(nome)} é particular`, () => void volta(antes, n, fAntes, f));
    } catch (x) {
      erro = ehErro(x, 'versao_antiga') ? 'Outra pessoa mudou isto agora. Feche, confira e tente de novo.' : recado(x);
    }
    indo = false;
  }
  async function volta(antes: Paciente, agora: Paciente, fAntes: FichaBase, fAgora: FichaBase): Promise<void> {
    try {
      const era = antes.convenio_id || !antes.convenio ? { convenio_id: antes.convenio_id ?? null } : { convenio: antes.convenio };
      const n = agora === antes ? antes : ((await grava(rota, agora as unknown as FichaBase, { ...era, convenio_validade: antes.convenio_validade })) as unknown as Paciente);
      if (fAgora !== fAntes) await grava(`${rota}/ficha`, fAgora, { carteirinha: carteirinha(fAntes) || null });
      onmudou(n, carteirinha(fAntes) || null);
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
</script>

<Pop capa="paciente" titulo="Quem paga por {primeiro(nome)}?" sub={disse ? `Pelo celular, escreveu "${disse}".` : solto ? `Na ficha está escrito "${solto}". Escolha na lista para ligar.` : 'Deste vínculo saem o preço, a senha, o prazo e o extrato.'} {de} tipo="centro" largura={440} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(e) => guarda(e, fecha)}>
      <Escolhe valor={quem} nome={p.convenio} escrito={disse || solto} onmuda={escolhe} />
      {#if quem}{#key quem}<Carteirinha convenio={escolhido} pessoa={nome} bind:numero bind:validade />{/key}{/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo" disabled={indo || !mudou || !ficha}>{#if indo}<span class="girando"></span>{/if}Guardar</button>
    </form>
  {/snippet}
</Pop>
