import type { FichaBase } from '../cadastro/campos';
import { le, pede } from '../nucleo/api';
import type { Id, Paciente } from '../nucleo/tipos';

/**
 * Põe na ficha o CPF de quem paga: o da própria pessoa, ou o do responsável quando é ele que sai no recibo.
 * Sem achar de quem é, não grava: CPF no nome errado é pior do que faltar.
 */
export async function guardaCpf(paciente: Id, nome: string, cpf: string): Promise<void> {
  const p = await le<Paciente>(`/pacientes/${paciente}`);
  if (p.nome === nome) {
    await pede<Paciente>('PATCH', `/pacientes/${paciente}`, { versao: p.versao, cpf });
    return;
  }
  const rota = `/pacientes/${paciente}/ficha`;
  const f = await le<FichaBase>(rota);
  if (f.responsavel_nome !== nome) throw new Error(`Este CPF não foi guardado. Abra a ficha e confira quem é ${nome}.`);
  const { grava } = await import('../cadastro/grava');
  await grava(rota, f, { responsavel_cpf: cpf });
}
