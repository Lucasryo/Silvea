<script lang="ts">
  import type { Tarefa } from '../gestao/tipos';
  import { recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { conversas } from '../nucleo/conversas.svelte';
  import type { Id } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Quem, { type Alvo } from './Quem.svelte';
  import { cria, lida, quandoVence } from './tarefas';

  /** Uma tarefa para alguém. O prazo sai da frase: "ligar para Nair às 15h". */
  interface Props { texto?: string; /** Quem já vem escolhido. */ para?: Alvo; /** Veio de "Pedir a alguém": o nome da janela é o do botão. */ outra?: boolean; recado_id?: Id | undefined; paciente?: { id: Id; nome: string } | null; de: Origem; onfecha: () => void; oncriou: (t: Tarefa) => void }
  const { texto: comeco = '', para = {}, outra = false, recado_id, paciente = null, de, onfecha, oncriou }: Props = $props();
  // svelte-ignore state_referenced_locally
  let texto = $state(comeco);
  // svelte-ignore state_referenced_locally
  let alvo = $state<Alvo>(para);
  const nome = $derived(alvo.para ? conversas.gente.find((p) => p.id === alvo.para)?.nome : undefined);
  let erro = $state('');
  let indo = $state(false);
  const l = $derived(lida(texto));
  async function guarda(e: SubmitEvent, fecha: () => void): Promise<void> {
    e.preventDefault();
    if (indo) return;
    if (!l.texto) return void (erro = 'Escreva o que precisa ser feito.');
    indo = true;
    erro = '';
    try {
      const t = await cria({ texto: l.texto, prazo: l.prazo, ...alvo, paciente_id: paciente?.id, recado_id });
      fecha();
      oncriou(t);
      avisos.mostra(t.para ? `${t.para.nome} recebeu a tarefa.` : 'Tarefa criada.');
    } catch (x) {
      erro = recado(x);
    }
    indo = false;
  }
</script>

<Pop capa="tarefa" titulo={recado_id ? 'Virar tarefa' : outra ? 'Pedir a alguém' : 'Nova tarefa'} sub={paciente ? `Sobre ${paciente.nome}` : ''} {de} largura={460} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(e) => guarda(e, fecha)}>
      <label class="campo"><span>O que fazer</span><textarea class="entrada" rows="2" maxlength="500" placeholder="Ligar para Nair às 15h" data-foco bind:value={texto} onkeydown={(e) => { if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); e.currentTarget.form?.requestSubmit(); } }}></textarea></label>
      <p class="miudo prazo">{l.prazo ? `Para ${quandoVence(l.prazo)}` : 'Sem prazo. Escreva "às 15h" ou "amanhã" na frase.'}</p>
      <div class="campo"><span>Para quem</span><Quem valor={alvo} onmuda={(a) => (alvo = a)} /></div>
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo" disabled={indo}>{nome ? `Mandar para ${nome}` : 'Criar a tarefa'}</button>
    </form>
  {/snippet}
</Pop>

<style>
  .prazo {
    display: flex;
    align-items: center;
    gap: 7px;
    margin-top: -6px;
  }
</style>
