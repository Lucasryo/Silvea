/** Compara linha a linha, para mostrar o que mudou quando duas pessoas mexeram no mesmo texto. */
export function diferenca(meu: string, outro: string): { t: string; de: 'igual' | 'meu' | 'outro' }[] {
  const a = meu.split('\n');
  const b = outro.split('\n');
  const m = Array.from({ length: a.length + 1 }, () => new Uint16Array(b.length + 1));
  for (let i = a.length - 1; i >= 0; i--) {
    for (let j = b.length - 1; j >= 0; j--) m[i]![j] = a[i] === b[j] ? m[i + 1]![j + 1]! + 1 : Math.max(m[i + 1]![j]!, m[i]![j + 1]!);
  }
  const r: { t: string; de: 'igual' | 'meu' | 'outro' }[] = [];
  let i = 0;
  let j = 0;
  while (i < a.length || j < b.length) {
    if (i < a.length && j < b.length && a[i] === b[j]) {
      r.push({ t: a[i]!, de: 'igual' });
      i++;
      j++;
    } else if (j >= b.length || (i < a.length && m[i + 1]![j]! >= m[i]![j + 1]!)) r.push({ t: a[i++]!, de: 'meu' });
    else r.push({ t: b[j++]!, de: 'outro' });
  }
  return r;
}
/** Fica com as linhas dos dois lados. */
export const junta = (meu: string, outro: string): string => diferenca(meu, outro).map((x) => x.t).join('\n');
