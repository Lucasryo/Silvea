import { tamanho } from '../nucleo/envio';
import { lista, plural } from '../nucleo/texto';

/** O que vai sair: os arquivos dos pacientes, e o que sai fechado para quem não lê prontuário. */
export interface Previa { arquivos: number; bytes: number; fechadas: { area: string | null; quem_abre: string[] }[] }

/** Quem baixa precisa saber antes: o prontuário vai, fechado, e com quem está a senha. */
export function dizFechado(p: Previa): { titulo: string; texto: string; grave: boolean } | null {
  if (!p.fechadas.length) return null;
  const gente = [...new Set(p.fechadas.flatMap((f) => f.quem_abre))];
  const sem = p.fechadas.filter((f) => !f.quem_abre.length);
  if (sem.length)
    return { titulo: 'Ninguém ativo consegue abrir o prontuário', texto: `Ele sai fechado, e hoje não há quem veja a senha${sem[0]!.area ? ` de ${lista(sem.map((f) => f.area!.toLowerCase()))}` : ''}. Antes de baixar, reative em Equipe uma pessoa que atende.`, grave: true };
  const quem = gente.length > 3 ? `${gente.slice(0, 2).join(', ')} e mais ${gente.length - 2}` : lista(gente);
  return { titulo: 'O prontuário vai junto, fechado com senha', texto: `O seu acesso não inclui o prontuário. A senha aparece para ${quem}, em Minha conta, e ${gente.length === 1 ? 'essa pessoa recebe' : 'eles recebem'} um aviso.`, grave: false };
}
export const dizArquivos = (p: Previa): string => `${plural(p.arquivos, 'exame, foto ou papel', 'exames, fotos e papéis')}, ${tamanho(p.bytes)}`;
