<script lang="ts">
  import { onDestroy } from 'svelte';
  import { busca, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { envia, tamanho } from '../nucleo/envio';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import { plural, primeiro } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { enviados } from './enviados.svelte';
  import { doNome, type Anexo, type TipoAnexo } from './exames';
  import { reduz } from './reduz';

  /** O arquivo já chega com nome, tipo e data lidos do próprio nome. A pessoa confere e manda. */
  interface Props { id: Id; nome: string; arquivos: File[]; tipo?: TipoAnexo | undefined; de: Origem; onfecha: () => void; onpronto: () => void }
  const { id, nome, arquivos, tipo, de, onfecha, onpronto }: Props = $props();
  const TETO = 15 * 1024 * 1024;
  const grande = (a: File): string => (a.size > TETO ? 'Passa de 15 MB. Diminua e envie de novo.' : '');
  const serve = (a: File): string => (/\.(pdf|jpe?g|png|webp)$/i.test(a.name) ? '' : 'Só entra PDF, JPG, PNG ou WebP.');
  // svelte-ignore state_referenced_locally
  const l = $state(arquivos.slice(0, 20).map((a) => {
    const imagem = /^image\//.test(a.type);
    const lido = doNome(a.name, imagem, sessao.hoje);
    return { id: uuid7(), a, url: imagem ? URL.createObjectURL(a) : '', titulo: lido.titulo, tipo: tipo ?? lido.tipo, feito_em: lido.feito_em as string, andou: 0, foi: false, erro: serve(a), fora: Boolean(serve(a)), cabe: null as File | null };
  }));
  // Começa logo, enquanto a pessoa escreve o nome: no toque em Guardar a foto já está pronta para subir. Uma por vez, pela memória.
  const prontas = (async () => {
    for (const x of l) {
      if (x.fora) continue;
      const f = await reduz(x.a);
      const erro = grande(f);
      Object.assign(x, { cabe: f, erro, fora: Boolean(erro) });
    }
  })();
  onDestroy(() => l.forEach((x) => x.url && URL.revokeObjectURL(x.url)));
  let indo = $state(false);
  const vao = $derived(l.filter((x) => !x.fora && !x.foi));
  const falta = $derived(vao.some((x) => !x.titulo.trim()));
  const TIPOS: { v: TipoAnexo; t: string }[] = [{ v: 'exame', t: 'Exame' }, { v: 'laudo', t: 'Laudo' }, { v: 'foto', t: 'Foto' }, { v: 'documento', t: 'Documento' }];
  const pode = (t: TipoAnexo): boolean => (t === 'documento' ? sessao.pode('EditarPaciente') : sessao.pode('EditarProntuario') || sessao.pode('VerProntuario') || sessao.pode('EditarPaciente'));
  const volta = (v: Anexo[]) => async (): Promise<void> => {
    try {
      for (const a of v) enviados.guarda([await pede<Anexo>('POST', `/anexos/${a.id}/excluir`, { versao: a.versao, motivo: 'Desfeito logo depois do envio' })]);
      onpronto();
    } catch (e) {
      avisos.ruim(recado(e));
    }
  };
  async function manda(e: SubmitEvent, fecha: () => void): Promise<void> {
    e.preventDefault();
    if (indo || falta || !vao.length) return;
    indo = true;
    const foram: Anexo[] = [];
    // Um de cada vez: na internet da clínica, dois juntos demoram mais que dois seguidos.
    await prontas;
    for (const x of [...vao]) {
      x.erro = '';
      try {
        foram.push(await envia<Anexo>(`/pacientes/${id}/anexos/enviar${busca({ tipo: x.tipo, titulo: x.titulo.trim(), feito_em: x.feito_em, id: x.id })}`, x.cabe ?? x.a, (p) => (x.andou = p)));
        x.foi = true;
      } catch (r) {
        x.erro = recado(r);
        x.andou = 0;
      }
    }
    indo = false;
    enviados.guarda(foram);
    if (foram.length) onpronto();
    if (l.some((x) => x.erro && !x.fora)) return;
    avisos.mostra(`${plural(foram.length, 'arquivo guardado', 'arquivos guardados')} em ${primeiro(nome)}.`, () => void volta(foram)());
    fecha();
  }
</script>

<Pop capa="traz" titulo="Guardar em {primeiro(nome)}" sub={sessao.pode('VerProntuario') ? '' : 'Exame, laudo e foto vão para o prontuário. Depois de guardar, só quem atende abre.'} {de} tipo="centro" largura={560} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(e) => manda(e, fecha)}>
      {#each l as x, i (x.id)}
        <section class={['cartao sobe', { fora: x.fora, foi: x.foi }]} style:--i={i}>
          <span class="nivel" style:transform="scaleX({x.foi ? 1 : x.andou})"></span>
          <span class="mini">{#if x.url}<img src={x.url} alt="" />{:else}<Icone nome="documento" />{/if}</span>
          <div class="cresce">
            <p class="miudo corta">{x.a.name}, {tamanho(x.a.size)}{x.cabe && x.cabe.size < x.a.size ? `, vai com ${tamanho(x.cabe.size)}` : ''}</p>
            {#if x.fora}<p class="erro">{x.erro}</p>
            {:else if x.foi}<p class="certo">Guardado</p>
            {:else}
              <input class="entrada" aria-label="Nome do arquivo {i + 1}" placeholder="O que é? Por exemplo: hemograma" maxlength="160" data-foco={(!x.titulo && i === vao.length - 1) || undefined} bind:value={x.titulo} />
              <div class="linha quebra" role="radiogroup" aria-label="Tipo">{#each TIPOS as t (t.v)}{#if pode(t.v)}<button type="button" class="pilula" role="radio" aria-checked={x.tipo === t.v} onclick={() => (x.tipo = t.v)}>{t.t}</button>{/if}{/each}
                <label class="data">Feito em<input type="date" max={sessao.hoje} bind:value={x.feito_em} /></label></div>
              {#if x.erro}<p class="erro" role="alert">{x.erro}</p>{/if}
            {/if}
          </div>
        </section>
      {/each}
      {#if arquivos.length > 20}<p class="apoio">Só os 20 primeiros. Mande o resto em seguida.</p>{/if}
      <button class="bt tinta todo" disabled={indo || falta || !vao.length}>{#if indo}<span class="girando"></span>Guardando{:else if falta}Diga o que é cada um{:else}Guardar{vao.length > 1 ? ` os ${vao.length}` : ''}{/if}</button>
    </form>
  {/snippet}
</Pop>

<style>
  section {
    position: relative;
    display: flex;
    gap: 14px;
    padding: 14px;
    overflow: hidden;
  }
  section > :global(*) {
    position: relative;
  }
  .nivel {
    position: absolute;
    inset: 0;
    background: var(--suave);
    transform-origin: 0 0;
    transition: transform 260ms var(--curva);
  }
  .mini {
    display: grid;
    place-items: center;
    flex: none;
    width: 64px;
    height: 80px;
    border: 1px solid var(--linha);
    border-radius: var(--r-p);
    background: var(--folha, Canvas);
    color: var(--tinta-2);
    overflow: hidden;
  }
  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .cresce {
    display: grid;
    gap: 10px;
    min-width: 0;
    align-content: start;
  }
  .certo {
    display: flex;
    gap: 6px;
    color: var(--feito);
    font-weight: 600;
  }
  .data {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    min-height: var(--alvo);
    color: var(--tinta-2);
    font-size: 13px;
  }
  .data input {
    min-height: var(--alvo);
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    background: var(--folha, Canvas);
    padding: 4px 10px;
    color: var(--tinta);
  }
  .linha {
    gap: 8px;
  }
</style>
