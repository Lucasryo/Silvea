import { ErroApi, pede } from '../nucleo/api';
import { plural } from '../nucleo/texto';
import type { Id } from '../nucleo/tipos';

export interface Vai { tipo: 'receita' | 'infusao' | 'documento'; id: Id; versao: number; cientes?: { id: string }[]; cid_autorizado?: true }
export interface Foi { id: Id; assinado: boolean; em_papel?: boolean; erro?: { codigo: string; mensagem: string } }

/** O certificado em nuvem parou: o motivo é um só para todos, e quem resolve é a pessoa, ao lado do PIN. */
const daNuvem = (x: Foi): boolean => /^nuvem_|revoga/.test(x.erro?.codigo ?? '');

/**
 * Assina todos com um PIN. O servidor anda por partes e diz quais ainda faltam: daqui se pede o resto até acabar, e `anda`
 * recebe o que já se sabe a cada volta. Caiu no meio, o que saiu está assinado, e mandar de novo não repete nenhum.
 */
export async function assinaLote(pin: string, l: Vai[], anda: (foi: Foi[]) => void = () => {}): Promise<{ aviso: string | null; itens: Foi[] }> {
  const itens: Foi[] = [];
  for (let falta = l; ; ) {
    const r = await pede<{ aviso_certificado?: string | null; itens: Foi[] }>('POST', '/assinar-lote', { pin, itens: falta }, { repete: true });
    // Já estava assinado: quase sempre foi este mesmo pedido, que valeu e a resposta se perdeu no caminho.
    const vieram = r.itens.map((i) => (i.erro?.codigo === 'assinada' || i.erro?.codigo === 'emitido' ? { id: i.id, assinado: true } : i));
    const depois = new Set(vieram.filter((i) => i.erro?.codigo === 'falta').map((i) => i.id));
    const resto = falta.filter((x) => depois.has(x.id));
    // Toda volta tira ao menos um da fila. Se não tirou, insistir não acaba nunca.
    const acabou = !resto.length || resto.length === falta.length;
    const sabidos = acabou ? vieram : vieram.filter((i) => !depois.has(i.id));
    const parou = acabou ? sabidos.find(daNuvem) : undefined;
    itens.push(...sabidos.filter((i) => !parou || !daNuvem(i)));
    anda(itens);
    if (parou?.erro) {
      const n = itens.filter((i) => i.assinado).length;
      // O servidor fala do papel dele. De todos, já pode ter saído algum.
      const m = n ? parou.erro.mensagem.replace(/Nada foi assinado(, e o que você escreveu continua aqui)?/, `${plural(n, 'papel já saiu assinado', 'papéis já saíram assinados')}, e o resto continua esperando`) : parou.erro.mensagem;
      throw new ErroApi(409, parou.erro.codigo, m);
    }
    if (acabou) return { aviso: r.aviso_certificado ?? null, itens };
    falta = resto;
  }
}
