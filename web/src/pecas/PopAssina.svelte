<script lang="ts">
  import type { Snippet } from 'svelte';
  import { cienciaDe, seReescreve, tituloDe } from '../receita/avisa';
  import Icone from './Icone.svelte';
  import type { Origem } from './lugar';
  import Pin from './Pin.svelte';
  import Pop from './Pop.svelte';

  /**
   * Assinar receita ou folha. Alergia e ritmo impossível travam: a primeira saída é trocar ou reescrever, a segunda é escrever por que manter.
   * Os outros avisos pedem só a ciência. O PIN só abre quando tudo foi respondido.
   */
  interface Props {
    titulo: string;
    sub: string;
    acao?: string;
    nota: string;
    ok: string;
    /** O que vai no papel, item por item, com a mesma frase. `trecho`: o que a consulta diz, quando não é igual. */
    itens?: { chave: string; nome: string; frase: string; nota: string; total: string; trecho: string }[];
    /** O que falta para poder assinar, com o item que resolve. */
    faltas: { chave: string; texto: string }[];
    /** O remédio que ficou no jeito de tomar de outro. Separar é o único caminho: não há como manter. */
    misturados?: { chave: string; nome: string; outro: string; noNome?: boolean }[];
    onsepara?: ((chave: string) => void) | undefined;
    /** O dado que falta na ficha, para preencher aqui mesmo. Não segura a assinatura. */
    ficha?: Snippet | undefined;
    /** Falta uma resposta da ficha: a janela não diz que está tudo certo. */
    semResposta?: boolean;
    /** Falta uma decisão que segura a assinatura, com o caminho dela em `ficha`. */
    espera?: boolean;
    avisos: { id: string; chave: string; nome: string; texto: string; trava: boolean; geral?: boolean; /** Dose ou ritmo improvável: os números a digitar de novo, com a frase original ao lado. */ digita?: { pergunta: string; certo: number }[] }[];
    fora: string[];
    /** Alergia que a pessoa contou e ninguém registrou. Avisa e leva a registrar; não trava, porque ela pode ter se enganado. */
    contada?: string | undefined;
    oncontada?: (() => void) | undefined;
    /** As alergias ainda não chegaram, ou a leitura falhou. Enquanto isso a janela não diz que está tudo certo. */
    semLer?: 'lendo' | 'falhou' | undefined;
    onler?: (() => void) | undefined;
    vazia: boolean;
    de: Origem;
    onfecha: () => void;
    ontroca: (chave: string) => void;
    onabre: (chave: string) => void;
    onassina: (pin: string, cientes: { id: string; justificativa?: string }[]) => Promise<void>;
    onpronto: () => void;
  }
  const { titulo, sub, acao = 'Assinar', nota, ok, itens = [], faltas, misturados = [], onsepara, ficha, semResposta = false, espera = false, avisos, fora, contada, oncontada, semLer, onler, vazia, de, onfecha, ontroca, onabre, onassina, onpronto }: Props = $props();
  let mantem = $state<Record<string, string>>({});
  let viu = $state<string[]>([]);
  const MINIMO = 10;
  const escrito = (id: string): number => mantem[id]?.match(/[\p{L}\p{N}]/gu)?.length ?? 0;
  /** O que foi digitado de novo, por aviso e por pergunta. Diferente da receita, o PIN não abre. */
  let denovo = $state<Record<string, string>>({});
  const numero = (t = ''): number => Number(t.trim().replace(/\.(?=\d{3}\b)/g, '').replace(',', '.') || NaN);
  const repetiu = (a: { id: string; digita?: { pergunta: string; certo: number }[] }): boolean => a.digita!.every((x, n) => Math.abs(numero(denovo[`${a.id} ${n}`]) - x.certo) < 0.0001);
  const pronto = $derived(!faltas.length && !misturados.length && !vazia && !espera && avisos.every((a) => (a.trava ? escrito(a.id) >= MINIMO : a.digita?.length ? repetiu(a) : viu.includes(a.id))));
  const vai = (fecha: () => void, f: (k: string) => void, k: string): void => {
    fecha();
    setTimeout(() => f(k), 150);
  };
</script>

<Pop capa="assina" {titulo} {sub} {de} tipo="centro" largura={480} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      {#if itens.length}<ol class="papel" aria-label="O que vai no papel">
        {#each itens as x (x.chave)}<li><p class="linha"><b class="cresce">{x.nome}</b>{#if x.total}<span>{x.total}</span>{/if}</p>{#if x.frase}<p>{x.frase}</p>{/if}{#if x.nota}<p>{x.nota}</p>{/if}{#if x.trecho}<p class="no-texto"><small>Na consulta</small>{x.trecho}</p>{/if}</li>{/each}
      </ol>{/if}
      {#each misturados as x (x.chave)}
        <section class="cx critico sobe" role="alert">
          <p class="linha"><Icone nome="alerta" /><span class="cresce"><b>{x.noNome ? `Há dois remédios no nome: ${x.nome} e ${x.outro}` : `${x.outro} está no jeito de tomar de ${x.nome}`}</b><br />Assim, o papel mistura os dois. Separe para cada um ter a sua dose.</span></p>
          <button class="bt tinta todo" onclick={() => onsepara?.(x.chave)}>Separar em dois itens</button>
        </section>
      {/each}
      {#each faltas as x, i (x.chave)}
        <button class="cx atencao linha sobe" style:--i={i} onclick={() => vai(fecha, onabre, x.chave)}><Icone nome="alerta" /><span class="cresce">{x.texto}</span><b>Completar</b></button>
      {/each}
      {#if semLer === 'falhou'}<button class="cx atencao linha sobe" onclick={() => onler?.()}><Icone nome="alerta" /><span class="cresce"><b>Não deu para ler as alergias</b><br />Pode faltar aviso aqui. Confira com a pessoa antes de assinar.</span><b>Tentar de novo</b></button>
      {:else if semLer}<p class="cx linha lendo" role="status">Lendo as alergias da ficha</p>{/if}
      {@render ficha?.()}
      {#if contada && !avisos.some((a) => a.geral && a.texto.includes(contada))}<button class="cx critico linha sobe" onclick={() => vai(fecha, () => oncontada?.(), '')}><Icone nome="alerta" /><span class="cresce"><b>Contou alergia a {contada}</b><br />Ainda não está na ficha. Confirme com a pessoa e registre.</span><b>Registrar</b></button>{/if}
      {#each avisos as a, i (a.id)}
        <section class={['cx sobe', a.trava ? 'critico' : 'atencao']} style:--i={i}>
          <p class="linha"><Icone nome="alerta" /><span class="cresce"><b>{tituloDe(a, a.nome)}</b><br />{a.texto}</span></p>
          {#if a.trava}
            <button class="bt tinta todo" data-foco={i === 0 || undefined} onclick={() => vai(fecha, seReescreve(a) ? onabre : ontroca, a.chave)}>{seReescreve(a) ? 'Reescrever' : 'Trocar o remédio'}</button>
            {#if mantem[a.id] === undefined}
              <button class="bt solto todo" onclick={() => (mantem[a.id] = '')}>Manter e justificar</button>
            {:else}
              <label class="campo surge"><span>Por que manter?</span><textarea class="entrada" rows="2" maxlength="500" bind:value={mantem[a.id]} {@attach (n) => n.focus()}></textarea></label>
              <p class="conta" aria-live="polite">{escrito(a.id) < MINIMO ? `Escreva ao menos ${MINIMO} letras. Fica registrado na folha.` : 'Fica registrado na folha com o seu nome.'}</p>
            {/if}
          {:else if a.digita?.length}
            {#each a.digita as x, n (x.pergunta)}
              {const v = $derived(denovo[`${a.id} ${n}`] ?? '')}
              <label class="campo"><span>Digite de novo. {x.pergunta}</span><input class="entrada" inputmode="decimal" autocomplete="off" maxlength="8" value={v} oninput={(e) => (denovo[`${a.id} ${n}`] = e.currentTarget.value)} /></label>
              {#if v && Math.abs(numero(v) - x.certo) >= 0.0001}<p class="conta" role="status">A receita diz outro número. Corrija lá ou digite o mesmo.</p>{/if}
            {/each}
            <button class="bt todo" onclick={() => vai(fecha, onabre, a.chave)}>Reescrever</button>
          {:else}
            {#if a.geral && oncontada && !/^(?:nao_|citado)/.test(a.id)}<button class="bt todo" onclick={() => vai(fecha, () => oncontada(), '')}>Registrar na ficha</button>{/if}
            {#if a.id.startsWith('dois_no_nome:') && onsepara}<button class="bt todo" onclick={() => onsepara(a.chave)}>Separar em dois itens</button>{/if}
            {#if a.id.startsWith('nao_bate:')}<button class="bt todo" onclick={() => vai(fecha, onabre, a.chave)}>Reescrever</button>{/if}
            <label class="ciente"><input type="checkbox" checked={viu.includes(a.id)} onchange={(e) => (viu = e.currentTarget.checked ? [...viu, a.id] : viu.filter((x) => x !== a.id))} />{cienciaDe(a)}</label>
          {/if}
        </section>
      {:else}{#if !faltas.length && !misturados.length && !fora.length && !contada && !semLer && !semResposta && !espera}<p class="ok linha">{ok}</p>{/if}{/each}
      {#if fora.length}<p class="cx atencao linha"><Icone nome="alerta" /><span class="cresce"><b>{fora.join(', ')}</b> {fora.length > 1 ? 'são nomes que não conheço' : 'é um nome que não conheço'}. Confira a alergia você.</span></p>{/if}
      <Pin {acao} {pronto} foco={pronto} onassina={async (pin) => {
        await onassina(pin, avisos.map((a) => ({ id: a.id, ...(a.trava && { justificativa: mantem[a.id]!.trim() }) })));
        fecha();
        onpronto();
      }} />
      <p class="miudo">{nota}</p>
    </div>
  {/snippet}
</Pop>

<style>
  .cx {
    display: grid;
    gap: 10px;
    width: 100%;
    padding: 14px;
    border-radius: var(--r-g);
    font-size: 13.5px;
  }
  .cx.linha {
    display: flex;
    min-height: 44px;
  }
  .cx p {
    align-items: flex-start;
  }
  b {
    font-weight: 600;
  }
  .atencao {
    background: var(--atencao-suave);
    color: var(--atencao);
  }
  .lendo {
    background: var(--nevoa);
    color: var(--tinta-2);
  }
  .critico {
    background: var(--critico-suave);
    color: var(--critico);
  }
  .critico .solto {
    color: var(--critico);
  }
  .critico .solto:hover {
    background: rgb(180 35 42 / 0.08);
  }
  .papel {
    display: grid;
    gap: 12px;
    padding: 14px 16px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    overflow-wrap: anywhere;
  }
  .papel .linha {
    align-items: baseline;
    font-size: 15px;
  }
  .papel .linha span,
  .no-texto {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .no-texto {
    margin-top: 4px;
    padding-left: 10px;
    border-left: 2px solid var(--linha-forte);
  }
  .no-texto small {
    display: block;
  }
  textarea,
  .campo .entrada {
    background: var(--papel);
    color: var(--tinta);
    resize: vertical;
  }
  .conta {
    font-size: 12.5px;
  }
  .ciente {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: var(--alvo);
    font-weight: 600;
    cursor: pointer;
  }
  .ciente input {
    width: 22px;
    height: 22px;
    accent-color: var(--tinta);
  }
  .ok {
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--feito-suave);
    color: var(--feito);
    font-weight: 600;
  }
</style>
