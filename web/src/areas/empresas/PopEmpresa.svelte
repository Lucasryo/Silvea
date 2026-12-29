<script lang="ts">
  import { cnpj } from '../../cadastro/campos';
  import { pede, recado } from '../../nucleo/api';
  import { avisos } from '../../nucleo/avisos.svelte';
  import { uuid7 } from '../../nucleo/id';
  import { TELEFONE_PEDE, telefoneCerto } from '../../pacientes/diz';
  import type { Origem } from '../../pecas/lugar';
  import Pop from '../../pecas/Pop.svelte';
  import { escreve, leNumero } from '../numero';
  import { TIPOS, type Empresa, type TipoEmpresa } from './tipos';

  /** Nome e tipo bastam para a primeira visita. O resto sai no relatório quando houver. */
  const { e = null, de, onfecha, onpronto }: { e?: Empresa | null; de: Origem; onfecha: () => void; onpronto: (e: Empresa) => void } = $props();
  // svelte-ignore state_referenced_locally
  let v = $state({ nome: e?.nome ?? '', tipo: e?.tipo ?? ('restaurante' as TipoEmpresa), cnpj: cnpj(e?.cnpj ?? ''), endereco: e?.endereco ?? '', contato: e?.contato ?? '', telefone: e?.telefone ?? '', email: e?.email ?? '', horas: escreve(e?.horas_mes, 1), rt: e?.responsavel_tecnica ?? false });
  let erro = $state('');
  let indo = $state(false);
  const id = uuid7();
  const ou = (t: string): string | null => t.trim() || null;
  const horas = $derived(leNumero(v.horas));
  async function guarda(fecha: () => void, situacao?: Empresa['situacao']): Promise<void> {
    if (indo || (!situacao && v.nome.trim().length < 2)) return;
    if (!situacao && v.telefone.trim() && v.telefone !== (e?.telefone ?? '') && !telefoneCerto(v.telefone)) return void (erro = `Telefone: ${TELEFONE_PEDE}`);
    indo = true;
    erro = '';
    const corpo = { nome: v.nome.trim(), tipo: v.tipo, cnpj: ou(v.cnpj.replace(/[^0-9A-Za-z]/g, '')), endereco: ou(v.endereco), contato: ou(v.contato), telefone: ou(v.telefone), email: ou(v.email), horas_mes: horas, responsavel_tecnica: v.rt };
    try {
      const r = await (e ? pede<Empresa>('PATCH', `/empresas/${e.id}`, { versao: e.versao, ...(situacao ? { situacao } : corpo) }, { repete: true }) : pede<Empresa>('POST', '/empresas', { id, ...corpo }, { repete: true }));
      fecha();
      onpronto(r);
      avisos.mostra(situacao === 'encerrada' ? 'Encerrada. As visitas e os relatórios continuam aqui' : situacao ? 'Empresa ativa de novo' : e ? 'Empresa guardada' : `${r.nome} entrou nas empresas`);
    } catch (x) {
      erro = recado(x);
    }
    indo = false;
  }
</script>

<Pop capa="empresa" titulo={e ? 'Mudar a empresa' : 'Nova empresa'} sub={e ? '' : 'Nome e tipo bastam para começar.'} {de} tipo="centro" largura={460} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(x) => { x.preventDefault(); void guarda(fecha); }}>
      <label class="campo"><span>Nome</span><input class="entrada" maxlength="160" data-foco autocomplete="off" bind:value={v.nome} /></label>
      <div class="campo"><span>Tipo</span><div class="linha quebra tipos" role="radiogroup" aria-label="Tipo">{#each Object.entries(TIPOS) as [k, t] (k)}<button type="button" class="pilula" role="radio" aria-checked={v.tipo === k} onclick={() => (v.tipo = k as TipoEmpresa)}>{t}</button>{/each}</div></div>
      <label class="campo"><span>Falar com</span><input class="entrada" maxlength="120" autocomplete="off" placeholder="Quem recebe você lá" bind:value={v.contato} /></label>
      <div class="dois"><label class="campo"><span>Telefone</span><input class="entrada" type="tel" maxlength="30" autocomplete="off" placeholder="(11) 90000-0000" bind:value={v.telefone} /></label>
        <label class="campo"><span>E-mail</span><input class="entrada" type="email" maxlength="160" autocomplete="off" bind:value={v.email} /></label></div>
      <label class="campo"><span>Endereço</span><input class="entrada" maxlength="240" autocomplete="off" placeholder="Rua, número, bairro e cidade" bind:value={v.endereco} /></label>
      <div class="dois"><label class="campo"><span>CNPJ</span><input class="entrada" autocomplete="off" placeholder="00.000.000/0000-00" value={v.cnpj} oninput={(x) => (v.cnpj = x.currentTarget.value = cnpj(x.currentTarget.value))} /></label>
        <label class="campo"><span>Horas por mês</span><input class="entrada" inputmode="decimal" autocomplete="off" aria-invalid={Number.isNaN(horas) || undefined} bind:value={v.horas} /></label></div>
      <label class="rt"><input type="checkbox" bind:checked={v.rt} />Sou responsável técnica desta empresa</label>
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="so-leitor" tabindex="-1" aria-hidden="true">Guardar</button>
    </form>
  {/snippet}
  {#snippet pe(fecha)}
    {#if e}<button class="bt solto" disabled={indo} onclick={() => guarda(fecha, e.situacao === 'ativa' ? 'encerrada' : 'ativa')}>{e.situacao === 'ativa' ? 'Encerrar o trabalho' : 'Voltar a atender'}</button><span class="cresce"></span>{/if}
    <button class="bt tinta" disabled={indo || v.nome.trim().length < 2 || Number.isNaN(horas)} onclick={() => guarda(fecha)}>{e ? 'Guardar' : 'Criar a empresa'}</button>
  {/snippet}
</Pop>

<style>
  .dois {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }
  .tipos {
    gap: 6px;
  }
  .rt {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: var(--alvo);
    font-weight: 550;
    cursor: pointer;
  }
  .rt input {
    width: 18px;
    height: 18px;
    accent-color: var(--tinta);
  }
</style>
