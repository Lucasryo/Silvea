<script lang="ts">
  import { untrack } from 'svelte';
  import { pede, recado } from '../nucleo/api';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import Pin from '../pecas/Pin.svelte';
  import Provas from './Provas.svelte';
  import type { Ligacao, Teste } from './tipos';
  import UmaVez from './UmaVez.svelte';

  /** Ligar o que pede só alguns campos: escreve, confirma com o PIN, e o teste corre na hora, sem a pessoa pedir. */
  const { l, onmudou, fecha }: { l: Ligacao; onmudou: () => void; fecha: () => void } = $props();
  const ligada = $derived(l.estado !== 'desligada');
  let campos = $state<Record<string, string>>(untrack(() => Object.fromEntries(l.precisa.map((p) => [p.campo, l.campos?.[p.campo] ?? '']))));
  let muda = $state(untrack(() => !ligada));
  let teste = $state.raw<Teste | null>(null);
  let indo = $state(false);
  let erro = $state('');
  let certeza = $state(false);
  /** O endereço por onde o outro lado responde. Nasce na primeira vez e não aparece de novo. */
  let chega = $state.raw<{ endereco: string; verificacao: string } | null>(null);
  /** O servidor diz na ajuda do campo quando ele pode ficar em branco. */
  const OPCIONAL = /em branco|para escrever antes/i;
  const falta = $derived(l.precisa.some((p) => !campos[p.campo]?.trim() && !(p.segredo && ligada) && !OPCIONAL.test(p.ajuda)));
  async function testa(): Promise<void> {
    indo = true;
    erro = '';
    try {
      teste = await pede<Teste>('POST', `/ligacoes/${l.id}/testar`, undefined, { repete: false });
      onmudou();
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
  async function guarda(pin: string): Promise<void> {
    const r = await pede<{ chega: typeof chega }>('PUT', `/ligacoes/${l.id}`, { versao: l.versao, campos: Object.fromEntries(Object.entries(campos).filter(([, v]) => v.trim()).map(([k, v]) => [k, v.trim()])), pin }, { repete: false });
    const nova = !ligada;
    chega = r.chega;
    for (const p of l.precisa) if (p.segredo) campos[p.campo] = '';
    muda = false;
    onmudou();
    await testa();
    if (nova && teste?.certo) festa.mostra(`${l.nome} no ar`, 'O teste passou.');
  }
  async function desliga(): Promise<void> {
    indo = true;
    erro = '';
    try {
      await pede('POST', `/ligacoes/${l.id}/desligar`, { versao: l.versao }, { repete: false });
      onmudou();
      avisos.mostra(`${l.nome}: desligado, e a senha dele foi apagada daqui.`);
      fecha();
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

{#if ligada && !muda}
  {#if l.saude?.ultimo_erro && l.estado === 'com_problema'}<p class="parou"><b>{l.saude.ultimo_erro}</b> Teste de novo depois de acertar do outro lado, ou troque os dados aqui.</p>{/if}
  {#if l.final}<p>A senha guardada termina em <b>{l.final}</b>. Ela não aparece inteira para ninguém.</p>{/if}
  <div class="linha quebra"><button class="bt tinta" data-foco disabled={indo} onclick={testa}>{indo ? 'Testando' : 'Testar agora'}</button><button class="bt" onclick={() => (muda = true)}>Trocar os dados</button><button class="bt critico" onclick={() => (certeza = true)}>Desligar</button></div>
  {#if certeza}<div class="certeza surge" role="alertdialog" aria-label="Desligar {l.nome}?"><p><b>Desligar {l.nome}?</b> Para na hora, e a senha é apagada. Para voltar, é preciso escrever de novo.</p><div class="linha"><button class="bt critico" disabled={indo} onclick={desliga}>Desligar</button><button class="bt" onclick={() => (certeza = false)}>Deixar ligado</button></div></div>{/if}
{:else}
  <div class="pilha">
    {#each l.precisa as p, i (p.campo)}<label class="campo"><span>{p.nome}</span><input class="entrada" type={p.segredo ? 'password' : 'text'} autocomplete="off" autocapitalize="off" spellcheck="false" maxlength="1000" data-foco={i === 0 || undefined} bind:value={campos[p.campo]} /><small>{p.segredo && ligada && l.finais?.[p.campo] ? `Em branco, fica a que termina em ${l.finais[p.campo]}. ` : ''}{p.ajuda}</small></label>{/each}
    <Pin acao={ligada ? 'Guardar e testar' : 'Ligar e testar'} pronto={!falta} onassina={guarda} />
    {#if ligada}<button class="bt todo" onclick={() => (muda = false)}>Deixar como está</button>{/if}
  </div>
{/if}
{#if erro}<p class="erro" role="alert">{erro}</p>{/if}
{#if chega}<p><b>Falta um passo do outro lado.</b> Cole estes dois lá, para as respostas chegarem aqui. Eles aparecem só agora.</p><UmaVez nome="Endereço de resposta" valor={chega.endereco} foco /><UmaVez nome="Código de verificação" valor={chega.verificacao} />{/if}
{#if teste}{#key teste}<Provas t={teste} />{/key}{/if}

<style>
  .parou,
  .certeza {
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
  }
  .parou b {
    display: block;
    color: var(--atencao);
  }
  .certeza .linha {
    margin-top: 12px;
  }
</style>
