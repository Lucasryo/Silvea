import { avisos } from '../nucleo/avisos.svelte';

/** Campo curto é código, hora ou número: ali o limite se vê sozinho, e avisar só atrapalha. */
const CURTO = 40;
/** Quantas letras ficam de fora se `novo` entrar onde `sai` está escolhido. */
export const sobra = (tem: number, sai: number, novo: number, cabe: number): number => (cabe < CURTO ? 0 : Math.max(0, tem - sai + novo - cabe));
export const frase = (cabe: number, colou: boolean): string => `Cabem ${cabe.toLocaleString('pt-BR')} letras aqui. ${colou ? 'O fim do que você colou ficou de fora.' : 'Encurte para continuar escrevendo.'}`;

/** Texto que passa do limite nunca some calado: um só ouvinte diz quanto cabe, em qualquer tela. */
export function avisaLimite(): void {
  let disse = 0;
  addEventListener('beforeinput', (e) => {
    const c = e.target as HTMLInputElement | HTMLTextAreaElement | null;
    if (!c || !('maxLength' in c) || c.maxLength < 0 || !e.inputType.startsWith('insert')) return;
    const colou = e.inputType !== 'insertText' && e.inputType !== 'insertCompositionText' && e.inputType !== 'insertLineBreak';
    // No `textarea` o que foi colado vem no `dataTransfer`; a quebra de linha não vem em lugar nenhum.
    const novo = (e.data ?? e.dataTransfer?.getData('text/plain') ?? '').replace(/\r\n/g, '\n').length || (e.inputType === 'insertLineBreak' ? 1 : 0);
    if (!sobra(c.value.length, (c.selectionEnd ?? 0) - (c.selectionStart ?? 0), novo, c.maxLength) || (!colou && Date.now() - disse < 8000)) return;
    disse = Date.now();
    avisos.mostra(frase(c.maxLength, colou), undefined, '', 'ruim');
  });
}
