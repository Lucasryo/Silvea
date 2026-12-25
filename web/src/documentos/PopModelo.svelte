<script lang="ts">
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { diaCheio, partes } from '../nucleo/tempo';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { AreaId } from '../areas/tipos';
  import type { ModeloDocumento, QuemAssina } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Fonte from './Fonte.svelte';
  import { ASSINA, DO_ANIMAL, exemplo, pedacos, sozinho, SOZINHOS } from './texto';

  /** O texto da clínica. Documento já feito não muda. */
  const { m, de, onfecha, onsalvo }: { m: ModeloDocumento; de: Origem; onfecha: () => void; onsalvo: () => void } = $props();
  // svelte-ignore state_referenced_locally
  let f = $state({ nome: m.nome, texto: m.texto, assina: m.assina, ativo: m.ativo, areas: m.areas });
  /** Numa casa de várias áreas, dá para dizer de quem é a folha. Nenhuma marcada é de todas. */
  const areas = $derived(sessao.eu?.areas ?? []);
  const bicho = $derived(areas.includes('veterinaria'));
  const preenche = $derived([...new Set([...(bicho && areas.length === 1 ? [] : SOZINHOS), ...(bicho ? DO_ANIMAL : [])])]);
  const usa = (a: AreaId): void => void (f.areas = f.areas.includes(a) ? f.areas.filter((x) => x !== a) : [...f.areas, a]);
  let campo = $state<HTMLTextAreaElement>();
  let erro = $state('');
  let indo = $state(false);
  const igual = $derived(f.nome === m.nome && f.texto === m.texto && f.assina === m.assina && f.ativo === m.ativo && f.areas.join() === m.areas.join() && m.nome !== '');
  const perguntas = $derived([...new Set(pedacos(f.texto).flatMap((p) => ('campo' in p && !sozinho(p.campo) ? [p.campo] : [])))]);
  // Atestado, exame e encaminhamento são sempre de quem atende.
  const quem = $derived((Object.keys(ASSINA) as QuemAssina[]).filter((q) => !['atestado', 'exame', 'encaminhamento'].includes(m.tipo) || q === 'profissional' || q === 'os_dois'));
  function poe(nome: string): void {
    campo!.focus();
    campo!.setRangeText(`[${nome}]`, campo!.selectionStart, campo!.selectionEnd, 'end');
    f.texto = campo!.value;
  }
  async function salva(fecha: () => void): Promise<void> {
    indo = true;
    erro = '';
    try {
      await pede('PUT', `/documentos/modelos/${m.id}`, { versao: m.versao, tipo: m.tipo, ...f, nome: f.nome.trim() }, { repete: true });
      onsalvo();
      fecha();
      avisos.mostra('Modelo guardado. Documentos já feitos não mudam.');
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

<Pop titulo={m.nome ? `Modelo de ${m.nome.toLowerCase()}` : 'Modelo novo'} sub={m.mudado_em ? `Mudado em ${diaCheio(partes(m.mudado_em, sessao.fuso).dia)}${m.mudado_por ? ` por ${m.mudado_por}` : ''}.` : ''} {de} tipo="gaveta" largura={520} {onfecha}>
  {#snippet children()}
    <div class="pilha">
      {#if m.conferir || m.normas.length}<section class="de"><Fonte de={[m]} />{#if m.conferir}<p class="miudo">Leu e mudou o que precisava? Ao guardar, o texto passa a ser da clínica.</p>{/if}</section>{/if}
      <label class="campo"><span>Nome</span><input class="entrada" maxlength="80" data-foco={!m.nome || undefined} bind:value={f.nome} /></label>
      <label class="campo"><span>Texto</span><textarea class="entrada" rows="8" maxlength="20000" bind:this={campo} bind:value={f.texto} data-foco={m.nome ? true : undefined}></textarea></label>
      <section>
        <h3><i class="cor"></i>O sistema preenche</h3>
        <p class="miudo">Toque para pôr onde o cursor está.</p>
        <div class="linha quebra">{#each preenche as c (c)}<button class="chip" onclick={() => poe(c)}>{c}</button>{/each}</div>
      </section>
      <section>
        <h3><i></i>Pergunta na hora</h3>
        <p class="miudo">{perguntas.length ? 'Cada um vira uma lacuna na folha.' : 'Escreva entre colchetes, como [prazo], e vira lacuna na folha.'}</p>
        <div class="linha quebra">{#each perguntas as c (c)}<span class="chip pergunta">{c}</span>{/each}</div>
      </section>
      <section>
        <h3>Quem assina</h3>
        <div class="linha quebra" role="radiogroup" aria-label="Quem assina">{#each quem as q (q)}<button class="chip" role="radio" aria-checked={f.assina === q} onclick={() => (f.assina = q)}>{ASSINA[q]}</button>{/each}</div>
      </section>
      {#if areas.length > 1}
        <section>
          <h3>Quem usa</h3>
          <p class="miudo">{f.areas.some((a) => areas.includes(a)) ? 'Só estas veem o modelo.' : 'Sem nenhuma marcada, todas veem.'}</p>
          <div class="linha quebra" role="group" aria-label="Quem usa">{#each areas as a (a)}<button class="chip" aria-pressed={f.areas.includes(a)} onclick={() => usa(a)}>{sessao.sistemas!.SISTEMAS[a].nome}</button>{/each}</div>
        </section>
      {/if}
      <section>
        <h3>Como fica</h3>
        <p class="previa">{#each pedacos(f.texto) as p, i (i)}{#if 't' in p}{p.t}{:else}<span class={{ cor: sozinho(p.campo) }}>{sozinho(p.campo) ? p.campo : exemplo(p.campo)}</span>{/if}{/each}</p>
      </section>
      {#if m.nome}<label class="linha usa"><input type="checkbox" bind:checked={f.ativo} />Mostrar este modelo para a equipe</label>{/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    </div>
  {/snippet}
  {#snippet pe(fecha)}<button class="bt tinta todo" disabled={igual || indo || !f.nome.trim() || !f.texto.trim()} onclick={() => salva(fecha)}>Guardar modelo</button>{/snippet}
</Pop>

<style>
  textarea {
    line-height: 1.6;
    resize: vertical;
  }
  h3 {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  h3 i {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: color-mix(in srgb, var(--atencao) 55%, var(--papel));
  }
  h3 i.cor {
    background: var(--cor);
  }
  section .linha {
    gap: 8px;
    margin-top: 8px;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    min-height: var(--alvo);
    padding: 0 14px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    font-size: 13px;
    font-weight: 500;
  }
  .chip[aria-checked='true'],
  .chip[aria-pressed='true'] {
    border-color: var(--cor);
    background: var(--suave);
    color: var(--link);
    font-weight: 600;
  }
  .de {
    display: grid;
    gap: 6px;
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
  .pergunta {
    min-height: 34px;
    border-color: transparent;
    background: var(--atencao-suave);
    color: var(--atencao);
  }
  .previa {
    margin-top: 8px;
    padding: 18px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    line-height: 1.7;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .previa span {
    padding: 0 5px;
    border-radius: 6px;
    background: var(--atencao-suave);
  }
  .previa .cor {
    background: var(--suave);
    color: var(--link);
  }
  .usa {
    min-height: var(--alvo);
    cursor: pointer;
  }
  .usa input {
    width: 22px;
    height: 22px;
    accent-color: var(--cor);
  }
</style>
