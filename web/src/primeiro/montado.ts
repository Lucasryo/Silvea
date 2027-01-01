import type { Respostas } from './respostas';

/** O primeiro dia que as respostas montam, na ordem em que acontece. */
export function primeiroDia(r: Respostas, uns = 'pacientes'): string[] {
  return [
    ...(r.vem === 'sistema' ? [`Trazer os seus ${uns}`] : []),
    r.com === 'sozinho' ? 'O seu horário' : 'Salas e horário',
    'Quanto custa',
    ...(r.recebe && r.recebe !== 'particular' ? ['Os seus convênios'] : []),
    ...(r.com && r.com !== 'sozinho' ? [r.com === 'secretaria' ? 'A senha da secretária' : 'Quem trabalha com você'] : []),
    'O primeiro horário marcado',
  ];
}
