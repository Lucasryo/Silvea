<script lang="ts">
  import { separa } from '../../pecas/acha';
  import { aoChegar } from '../../pecas/chegada';
  import { recente } from '../../pecas/recente.svelte';
  import type { FichaBase } from '../../cadastro/campos';
  import { grava } from '../../cadastro/grava';
  import Carteirinha from '../../convenios/Carteirinha.svelte';
  import Escolhe from '../../convenios/Escolhe.svelte';
  import { opcoes } from '../../convenios/opcoes.svelte';
  import { le, pede, recado } from '../../nucleo/api';
  import { uuid7 } from '../../nucleo/id';
  import { sessao } from '../../nucleo/sessao.svelte';
  import type { Id, Paciente } from '../../nucleo/tipos';
  import { TELEFONE_PEDE, telefone, telefoneCerto } from '../../pacientes/diz';
  import type { Tutor } from '../tipos';
  import AchaTutor from './AchaTutor.svelte';
  import Campos, { paraMandar, vazio } from './Campos.svelte';

  /** O animal e quem o traz, num passo só. Quem já é tutor é achado pelo telefone, e não se cadastra de novo. */
  const { nome: comeco = '', tutor: deQuem = null, completa, onpronto }: { nome?: string; tutor?: Tutor | null; /** Ficha que já existe e só não diz que animal é. */ completa?: string; onpronto: (p: Paciente) => void } = $props();
  // svelte-ignore state_referenced_locally
  const dito = separa(comeco);
  let a = $state(vazio(dito.nome));
  // svelte-ignore state_referenced_locally
  let tutor = $state.raw<Tutor | null>(deQuem);
  // svelte-ignore state_referenced_locally
  let novo = $state<{ nome: string; telefone: string; cpf: string; email: string } | null>(!deQuem && (dito.telefone || dito.cpf) ? { nome: '', telefone: telefone(dito.telefone), cpf: dito.cpf, email: '' } : null);
  let acha = $state<ReturnType<typeof AchaTutor>>();
  let digitado = $state('');
  let erro = $state('');
  let onde = $state<'' | 'nome' | 'tutor' | 'fone'>('');
  let indo = $state(false);
  let convenio = $state<Id | null>(null);
  let numero = $state('');
  let validade = $state('');
  // svelte-ignore state_referenced_locally
  const id = completa ?? uuid7();
  const repetido = $derived(tutor?.animais.find((x) => x.nome.trim().toLowerCase() === a.nome.trim().toLowerCase()));

  const comNumero = (t: string): boolean => /^[\d\s()+-]{6,}$/.test(t);
  const comeca = (t: string): void => void (novo = { nome: comNumero(t) ? '' : t, telefone: comNumero(t) ? telefone(t) : '', cpf: '', email: '' });
  /** Escreveu o nome e foi direto ao botão: ninguém com esse nome, é tutor novo. Havendo, a pessoa diz se é um deles. */
  async function doDigitado(): Promise<boolean> {
    const t = digitado.trim();
    indo = true;
    const l = await le<{ itens: Tutor[] }>(`/tutores?busca=${encodeURIComponent(t)}`).then((r) => r.itens, (x: unknown) => void (erro = recado(x)));
    indo = false;
    if (l?.length) [onde, erro] = ['tutor', 'Toque em quem é o tutor na lista, ou em Novo tutor.'];
    if (l?.length) acha?.abre();
    if (l && !l.length) comeca(t);
    return Boolean(l && !l.length);
  }
  async function salva(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    erro = onde = '';
    if (!a.nome.trim()) return void ((onde = 'nome'), (erro = 'Escreva o nome do animal.'));
    if (a.idadeRuim) return void (erro = 'Confira a idade.');
    if (indo || (!tutor && !novo && digitado.trim().length > 1 && !(await doDigitado()))) return;
    if (!tutor && !novo?.nome.trim()) return void ((onde = 'tutor'), (erro = novo ? 'Escreva o nome do tutor.' : 'Diga quem é o tutor.'));
    if (!tutor && novo?.telefone.trim() && !telefoneCerto(novo.telefone)) return void ((onde = 'fone'), (erro = `Telefone: ${TELEFONE_PEDE}`));
    indo = true;
    try {
      const r = await pede<{ paciente_id?: string; id?: string }>('POST', '/animais', { id, nome: a.nome.trim(), ...paraMandar(a), ...(tutor ? { tutor_id: tutor.id } : { tutor: { nome: novo!.nome.trim(), telefone: novo!.telefone.trim() || null, cpf: novo!.cpf.replace(/\D/g, '') || null, email: novo!.email.trim() || null } }) }, { repete: true });
      const dele = `/pacientes/${r.paciente_id ?? r.id ?? id}`;
      let p = await le<Paciente>(dele);
      if (convenio) {
        p = (await grava(dele, p as unknown as FichaBase, { convenio_id: convenio, convenio_validade: validade || null })) as unknown as Paciente;
        if (numero.trim()) await grava(`${dele}/ficha`, await le<FichaBase>(`${dele}/ficha`), { carteirinha: numero.trim() });
      }
      if (!completa) recente.poe(p);
      onpronto(p);
    } catch (x) {
      erro = recado(x);
    }
    indo = false;
  }
</script>

<form class="pilha" onsubmit={salva}>
  <label class="campo"><span>Nome do animal</span><input class="entrada" bind:value={a.nome} autocomplete="off" maxlength="80" data-foco {@attach aoChegar} aria-invalid={onde === 'nome' ? 'true' : undefined} />{#if repetido}<small class="ja">{tutor!.nome} já traz {repetido.nome} aqui. É outro animal?</small>{/if}</label>
  <Campos bind:a />
  <div class="corte"></div>
  {#if novo}
    <div class="linha larga"><b>Novo tutor</b><button type="button" class="bt solto" onclick={() => (novo = null)}>Procurar de novo</button></div>
    <div class="dois">
      <label class="campo"><span>Nome completo</span><!-- svelte-ignore a11y_autofocus --><input class="entrada" bind:value={novo.nome} autocomplete="off" maxlength="120" autofocus={!novo.nome && !dito.telefone && !dito.cpf} aria-invalid={onde === 'tutor' ? 'true' : undefined} /></label>
      <label class="campo"><span>Telefone</span><!-- svelte-ignore a11y_autofocus --><input class="entrada" type="tel" bind:value={() => novo!.telefone, (t) => (novo!.telefone = telefone(t))} aria-invalid={onde === 'fone' ? 'true' : undefined} autocomplete="off" placeholder="(11) 90000-0000" autofocus={Boolean(novo.nome)} /></label>
      <label class="campo"><span>CPF, para a nota</span><input class="entrada" bind:value={novo.cpf} inputmode="numeric" autocomplete="off" maxlength="14" /></label>
      <label class="campo"><span>E-mail</span><input class="entrada" type="email" bind:value={novo.email} autocomplete="off" maxlength="160" /></label>
    </div>
  {:else}
    <AchaTutor bind:this={acha} bind:texto={digitado} escolhido={tutor} onescolhe={(t) => (tutor = t)} onnovo={comeca} />
  {/if}
  {#if sessao.eu?.convenios && !completa}
    <Escolhe valor={convenio} onmuda={(x) => { if (x !== convenio) numero = validade = ''; convenio = x; }} />
    {#if convenio}{#key convenio}<Carteirinha convenio={opcoes.itens?.find((o) => o.id === convenio)?.nome ?? ''} pessoa={a.nome.trim()} bind:numero bind:validade />{/key}{/if}
  {/if}
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  <button class="bt tinta todo" disabled={indo}>{completa ? 'Guardar' : 'Criar a ficha'}</button>
</form>

<style>
  .dois {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
  }
  .corte {
    height: 1px;
    background: var(--linha);
  }
  b {
    font-weight: 600;
  }
  .ja {
    color: var(--atencao);
    font-size: 12.5px;
    font-weight: 600;
  }
  @media (max-width: 430px) {
    .dois {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
