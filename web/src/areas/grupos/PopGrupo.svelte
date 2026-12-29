<script lang="ts">
  import { pede, recado } from '../../nucleo/api';
  import { avisos } from '../../nucleo/avisos.svelte';
  import { uuid7 } from '../../nucleo/id';
  import { TELEFONE_PEDE, telefoneCerto } from '../../pacientes/diz';
  import type { Origem } from '../../pecas/lugar';
  import Pop from '../../pecas/Pop.svelte';
  import type { GrupoAberto } from './tipos';

  /** O nome e com quem falar. O resto da turma é a gente dela. */
  const { g = null, de, onfecha, onpronto }: { g?: GrupoAberto | null; de: Origem; onfecha: () => void; onpronto: (g: GrupoAberto) => void } = $props();
  // svelte-ignore state_referenced_locally
  let v = $state({ nome: g?.nome ?? '', onde: g?.onde ?? '', contato: g?.contato ?? '', telefone: g?.telefone ?? '' });
  let erro = $state('');
  let indo = $state(false);
  const id = uuid7();
  async function guarda(fecha: () => void, situacao?: 'ativo' | 'encerrado'): Promise<void> {
    if (indo || (!situacao && v.nome.trim().length < 2)) return;
    if (!situacao && v.telefone.trim() && v.telefone !== (g?.telefone ?? '') && !telefoneCerto(v.telefone)) return void (erro = `Telefone: ${TELEFONE_PEDE}`);
    indo = true;
    erro = '';
    const corpo = { nome: v.nome.trim(), onde: v.onde.trim() || null, contato: v.contato.trim() || null, telefone: v.telefone.trim() || null };
    try {
      const r = await (g ? pede<GrupoAberto>('PATCH', `/grupos/${g.id}`, { versao: g.versao, ...(situacao ? { situacao } : corpo) }, { repete: true }) : pede<GrupoAberto>('POST', '/grupos', { id, ...corpo }, { repete: true }));
      fecha();
      onpronto(r);
      avisos.mostra(situacao === 'encerrado' ? 'Grupo encerrado. A ficha de cada um continua igual' : situacao ? 'Grupo ativo de novo' : g ? 'Grupo guardado' : `${r.nome}: grupo criado`);
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

<Pop capa="gente" titulo={g ? 'Mudar o grupo' : 'Novo grupo'} sub={g ? '' : 'Depois é só pôr a gente.'} {de} tipo="centro" largura={440} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" id="do-grupo" onsubmit={(e) => { e.preventDefault(); void guarda(fecha); }}>
      <label class="campo"><span>Nome</span><input class="entrada" maxlength="120" data-foco autocomplete="off" placeholder="Turma das 7, CrossFit Vila" bind:value={v.nome} /></label>
      <label class="campo"><span>Onde fica</span><input class="entrada" maxlength="200" autocomplete="off" placeholder="Rua, número e bairro" bind:value={v.onde} /></label>
      <label class="campo"><span>Falar com</span><input class="entrada" maxlength="120" autocomplete="off" placeholder="Quem cuida da turma lá" bind:value={v.contato} /></label>
      <label class="campo"><span>Telefone</span><input class="entrada" type="tel" maxlength="30" autocomplete="off" placeholder="(11) 90000-0000" bind:value={v.telefone} /></label>
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="so-leitor" tabindex="-1" aria-hidden="true">Guardar</button>
    </form>
  {/snippet}
  {#snippet pe(fecha)}
    {#if g}<button class="bt solto" disabled={indo} onclick={() => guarda(fecha, g.situacao === 'ativo' ? 'encerrado' : 'ativo')}>{g.situacao === 'ativo' ? 'Encerrar o grupo' : 'Voltar a usar'}</button><span class="cresce"></span>{/if}
    <button class="bt tinta" disabled={indo || v.nome.trim().length < 2} onclick={() => guarda(fecha)}>{g ? 'Guardar' : 'Criar o grupo'}</button>
  {/snippet}
</Pop>
