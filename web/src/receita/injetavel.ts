/** O que vai na veia, no músculo ou debaixo da pele vem antes; dentro de cada parte, a ordem do catálogo. */
export function injetaveisAntes<T extends { nome: string }>(l: T[]): T[] {
  const sim = (m: T): boolean => /injet[aá]vel|ampola|intraven/i.test(m.nome);
  return [...l.filter(sim), ...l.filter((m) => !sim(m))];
}
