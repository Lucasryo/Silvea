<script lang="ts">
  import type { Mensagem } from '../gestao/tipos';
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import { lista, plural, primeiro } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';

  /** Uma mensagem para várias pessoas, com o nome de cada uma. Nada sai sozinho: elas ficam prontas para alguém mandar. */
  const { quem, de, onfecha, onfoi }: { quem: { id: Id; nome: string }[]; de: Origem; onfecha: () => void; onfoi: () => void } = $props();
  let texto = $state(`Oi, {nome}. Aqui é da ${sessao.clinica?.nome ?? 'clínica'}. `);
  let erro = $state('');
  let feitas = $state(0);
  let indo = $state(false);
  const para = (n: string): string => texto.trim().replaceAll('{nome}', primeiro(n));
  async function cria(fecha: () => void): Promise<void> {
    indo = true;
    erro = '';
    feitas = 0;
    const foram: Mensagem[] = [];
    const nao: string[] = [];
    let porque = '';
    // Uma de cada vez, para uma lista grande não atropelar quem está atendendo.
    for (const p of quem) {
      try {
        const m = await pede<Mensagem>('POST', '/mensagens', { id: uuid7(), paciente_id: p.id, texto: para(p.nome), assunto: 'aviso' }, { repete: true });
        // Quem disse não às mensagens não entra na fila, mesmo marcado na lista.
        if (m.paciente_aceita === false) {
          await pede('POST', `/mensagens/${m.id}/cancelar`, { versao: m.versao });
          nao.push(p.nome);
          porque = `${p.nome} pediu para não receber mensagens.`;
        } else foram.push(m);
      } catch (e) {
        nao.push(p.nome);
        porque = recado(e);
      }
      feitas++;
    }
    indo = false;
    if (!foram.length) return void (erro = porque);
    fecha();
    onfoi();
    avisos.mostra(`${plural(foram.length, 'mensagem pronta', 'mensagens prontas')} para mandar.${nao.length ? ` Ficou sem: ${lista(nao.slice(0, 3))}${nao.length > 3 ? ` e mais ${nao.length - 3}` : ''}.` : ''}`, () => void Promise.allSettled(foram.map((m) => pede('POST', `/mensagens/${m.id}/cancelar`, { versao: m.versao }))));
  }
</script>

<Pop capa="aviso" titulo="Mensagem para {quem.length}" sub={lista(quem.slice(0, 3).map((p) => primeiro(p.nome))) + (quem.length > 3 ? ` e mais ${quem.length - 3}` : '')} tipo="gaveta" largura={440} {de} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(e) => { e.preventDefault(); void cria(fecha); }}>
      <label class="campo"><span>Texto</span><textarea class="entrada" rows="5" maxlength="900" data-foco bind:value={texto}></textarea></label>
      <p class="miudo">Onde estiver {'{nome}'} entra o primeiro nome de cada pessoa.</p>
      <div class="campo"><span>Como chega para {primeiro(quem[0]!.nome)}</span><p class="balao">{para(quem[0]!.nome)}</p></div>
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo" disabled={indo || para('').length < 12}>{indo ? `Preparando ${feitas} de ${quem.length}` : `Preparar ${plural(quem.length, 'mensagem', 'mensagens')}`}</button>
      <p class="miudo">Nada é enviado daqui. Elas ficam prontas em Recados, e alguém da equipe manda.</p>
    </form>
  {/snippet}
</Pop>

<style>
  .balao {
    padding: 11px 14px;
    border-radius: 12px 12px 12px 4px;
    background: var(--suave);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
</style>
