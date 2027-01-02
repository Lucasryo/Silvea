<script lang="ts">
  import Chips from '../dinheiro/Chips.svelte';
  import { le, pede } from '../nucleo/api';
  import { reais } from '../nucleo/dinheiro';
  import { uuid7 } from '../nucleo/id';
  import type { Origem } from '../pecas/lugar';
  import Pin from '../pecas/Pin.svelte';
  import Pop from '../pecas/Pop.svelte';
  import QuemPagou from './QuemPagou.svelte';
  import { emPalavras } from './recebeu';
  import { nomeDo } from './regra';
  import type { DoAno, Pagador, Recibo } from './tipos';

  /** Cancelar não apaga: o número fica, dizendo que não vale. Trocar quem pagou cancela este e faz outro na mesma hora. */
  const { r, trocar, refaz = false, de, onfecha, onfeito }: { r: Recibo; trocar: boolean; /** O mesmo papel outra vez, com quem recebeu de verdade. */ refaz?: boolean; de: Origem; onfecha: () => void; onfeito: (velho: Recibo, novo: Recibo | null) => void } = $props();
  const MOTIVOS = ['Nome errado', 'Valor errado', 'Feito duas vezes', 'Outro'];
  // svelte-ignore state_referenced_locally
  let motivo = $state<string | null>(trocar ? 'Outra pessoa pagou' : refaz ? 'Saiu no nome de quem não recebeu' : null);
  let texto = $state('');
  let v = $state({ nome: '', cpf: '' });
  let certo = $state(false);
  let sugere = $state.raw<Pagador[]>([]);
  const id = uuid7();
  const dito = $derived([motivo && motivo !== 'Outro' ? motivo : '', texto.trim()].filter(Boolean).join(': '));
  const vale = $derived(dito.length >= 5 && dito.length <= 200 && (!trocar || (certo && (v.nome.trim() !== r.pagador || v.cpf.replace(/\D/g, '') !== (r.pagador_cpf ?? '')))));
  $effect(() => {
    if (!trocar || !r.paciente_id) return;
    void le<DoAno>(`/pacientes/${r.paciente_id}/pagamentos?ano=${r.pago_em.slice(0, 4)}`).then((d) => (sugere = d.pagadores.filter((p) => p.nome !== r.pagador)), () => {});
  });
  async function manda(pin: string, fecha: () => void): Promise<void> {
    const x = await pede<{ recibo: Recibo; novo: Recibo | null }>('POST', `/recibos/${r.id}/cancelar`, { versao: r.versao, motivo: dito, pin, ...(trocar && { refazer: { id, pagador: { nome: v.nome.trim(), ...(v.cpf && { cpf: v.cpf }) } } }), ...(refaz && { refazer: { id } }) });
    fecha();
    onfeito(x.recibo, x.novo);
  }
</script>

<Pop titulo={trocar ? 'Trocar quem pagou' : refaz ? 'Fazer de novo' : `Cancelar o ${r.numero}?`} sub={trocar || refaz ? `${nomeDo(r)}, de ${reais(r.valor)}, é cancelado. O novo sai com outro número.` : `${reais(r.valor)}, no nome de ${r.pagador}. O pagamento continua no caixa.`} tipo="centro" {de} largura={420} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      {#if trocar}<QuemPagou bind:v bind:vale={certo} {sugere} />
      {:else if refaz && r.recebeu_outro}<p>O novo diz que quem recebeu foi {emPalavras(r.recebeu_outro.foi)}. Quem pagou, o valor e o dia ficam como estão. Se o de antes já foi entregue, troque o papel com a pessoa.</p>
      {:else}<Chips nome="Por quê?" opcoes={MOTIVOS.map((m) => ({ v: m, t: m }))} valor={motivo} onmuda={(m) => (motivo = m)} />
        <label class="campo"><span>{motivo === 'Outro' ? 'Conte o motivo' : 'Algo mais?'}</span><input class="entrada" maxlength="170" bind:value={texto} /></label>{/if}
      <Pin acao={trocar || refaz ? 'Cancelar e fazer o novo' : 'Cancelar com meu PIN'} pronto={vale} onassina={(p) => manda(p, fecha)} />
    </div>
  {/snippet}
</Pop>
