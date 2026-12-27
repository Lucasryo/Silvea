import { doisPrazos } from './prazos';

/** A frase só com o prazo escolhido. O resto fica como a pessoa escreveu. */
export function ficaCom(qual: 'dias' | 'sempre', frase: string): string {
  let t = frase.normalize('NFC');
  for (let d = doisPrazos(t); d; d = doisPrazos(t)) {
    const [de, ate] = qual === 'dias' ? d.sempre : d.dias;
    t = `${t.slice(0, de).replace(/[\s,]+(?:e|ou)?\s*$/, '')} ${t.slice(ate).replace(/^\s*(?:(?:e|ou)\s+)?/, '')}`;
  }
  return t.replace(/\s+(?:e|ou)\s*$/, '').replace(/\s+([,.;])/g, '$1').replace(/([,;])[\s,;]*(?=[,;.]|$)/g, '').replace(/\s+/g, ' ').trim();
}
