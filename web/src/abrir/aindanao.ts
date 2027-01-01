import type { AreaId } from '../areas/tipos';

/** O nome do ofício no meio de uma frase. Curto de propósito: esta tela abre sem o resto do sistema. */
export const OFICIOS: Record<AreaId, string> = {
  medica: 'medicina', odonto: 'odontologia', nutricao: 'nutrição', veterinaria: 'veterinária', psicologia: 'psicologia', fisioterapia: 'fisioterapia',
  fono: 'fonoaudiologia', terapia_ocupacional: 'terapia ocupacional', estetica: 'estética', podologia: 'podologia',
};
/** Quem veio do site com uma profissão que a compra ainda não aceita. Nulo é seguir em frente. */
export function aindaNao(busca: string, abertas: { id: AreaId }[], convidada: boolean): AreaId | null {
  const quis = new URLSearchParams(busca).get('area');
  return !convidada && quis && Object.hasOwn(OFICIOS, quis) && !abertas.some((a) => a.id === quis) ? (quis as AreaId) : null;
}
/** A conversa com o número que o painel guarda. Sem número, não há botão. */
export const numeroDe = (whatsapp: string | null | undefined, texto: string): string => {
  const n = (whatsapp ?? '').replace(/\D/g, '');
  return n ? `https://wa.me/${n}?text=${encodeURIComponent(texto)}` : '';
};
