import { le, recado } from '../nucleo/api';
import type { Id } from '../nucleo/tipos';
import type { Curto, DoPaciente, NoTempo, Pedido } from './tipos';

/** As imagens de uma pessoa: os exames, o que ainda se espera e as medidas que se repetem. */
export class Dela {
  readonly paciente: Id;
  estudos = $state.raw<Curto[]>([]);
  pedidos = $state.raw<Pedido[]>([]);
  medidas = $state.raw<NoTempo[]>([]);
  pronto = $state(false);
  erro = $state('');
  constructor(paciente: Id) {
    this.paciente = paciente;
  }
  busca = async (): Promise<void> => {
    try {
      const [a, m] = await Promise.all([le<DoPaciente>(`/pacientes/${this.paciente}/imagens`), le<{ itens: NoTempo[] }>(`/pacientes/${this.paciente}/imagens/medidas`)]);
      this.estudos = a.estudos;
      this.pedidos = a.pedidos;
      this.medidas = m.itens;
      this.erro = '';
      this.pronto = true;
    } catch (e) {
      this.erro = recado(e);
    }
  };
}
