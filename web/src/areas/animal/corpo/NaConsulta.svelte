<script lang="ts">
  import { avisos } from '../../../nucleo/avisos.svelte';
  import { le, pede, recado } from '../../../nucleo/api';
  import { uuid7 } from '../../../nucleo/id';
  import type { Id, Marca } from '../../../nucleo/tipos';
  import type { Animal, Avaliacao } from '../../tipos';
  import Bicho3D from './Bicho3D.svelte';

  /** O animal ao lado do que se escreve: o achado vai para esta consulta, e o escore vai para a ficha de exame. */
  interface Props { paciente: Id; atendimento: Id; marcas: Marca[]; leitura: boolean; vez: number; onmarcas: (m: Marca[]) => void; onmediu: () => void; corpo?: Bicho3D | undefined }
  let { paciente, atendimento, marcas, leitura, vez, onmarcas, onmediu, corpo = $bindable() }: Props = $props();
  let a = $state.raw<Animal | null>(null);
  let fichas = $state.raw<Avaliacao[]>([]);
  let erro = $state('');
  $effect(() => {
    void vez;
    Promise.all([le<Animal>(`/pacientes/${paciente}/animal`), le<{ itens: Avaliacao[] }>(`/pacientes/${paciente}/avaliacoes?ficha=sinais_animal`)]).then(([x, r]) => { a = x; fichas = r.itens; erro = ''; }, (e: unknown) => (erro = recado(e)));
  });
  /** O desta consulta. Sem ele, o último que se anotou, para ver de onde o animal vem. */
  const desta = $derived(fichas.find((x) => x.atendimento_id === atendimento));
  const nota = $derived((desta?.valores.escore ?? fichas.find((x) => x.valores.escore)?.valores.escore ?? null) as number | null);
  let fila: Promise<void> = Promise.resolve();
  /** Um de cada vez: arrastar duas vezes seguidas muda a mesma ficha, não cria outra. */
  const grava = (n: number): void => void (fila = fila.then(async () => {
    try {
      const x = desta ? await pede<Avaliacao>('PATCH', `/avaliacoes/${desta.id}`, { versao: desta.versao, valores: { ...desta.valores, escore: n } }, { repete: true })
        : await pede<Avaliacao>('POST', `/pacientes/${paciente}/avaliacoes`, { id: uuid7(), ficha: 'sinais_animal', valores: { escore: n }, nota: null, atendimento_id: atendimento }, { repete: true });
      fichas = [x, ...fichas.filter((y) => y.id !== x.id)];
      onmediu();
    } catch (e) {
      fichas = [...fichas];
      avisos.ruim(recado(e));
    }
  }));
</script>

{#if a}<Bicho3D bind:this={corpo} especie={a.especie} porte={a.porte} escore={nota} {marcas} {leitura} {onmarcas} onescore={grava} />
{:else if erro}<p class="apoio">{erro}</p>{/if}
