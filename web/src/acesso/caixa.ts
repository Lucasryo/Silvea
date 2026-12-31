/** Onde a pessoa lê o e-mail dela, quando o endereço já diz. Abre a caixa e não leva nada junto. */
const CAIXAS: [RegExp, string, string][] = [
  [/^(gmail|googlemail)\.com$/, 'Gmail', 'https://mail.google.com/'],
  [/^(outlook|hotmail|live|msn)\.com(\.br)?$/, 'Outlook', 'https://outlook.live.com/mail/'],
  [/^(yahoo|ymail)\.com(\.br)?$/, 'Yahoo', 'https://mail.yahoo.com/'],
  [/^(icloud|me|mac)\.com$/, 'iCloud', 'https://www.icloud.com/mail'],
];
export function caixa(email: string): { nome: string; onde: string } | null {
  const casa = email.trim().toLowerCase().split('@')[1] ?? '';
  const c = CAIXAS.find(([r]) => r.test(casa));
  return c ? { nome: c[1], onde: c[2] } : null;
}

/** O segredo do link, que vem depois do `#`. Qualquer outra coisa não é link nosso. */
export function doLink(pedaco: string): string | null {
  return /^#nova=([0-9a-f]{64})$/.exec(pedaco)?.[1] ?? null;
}
/** O link das mensagens de quem abriu a clínica: tocar nele, já dentro, diz que o e-mail é da pessoa. */
export function daProva(pedaco: string): string | null {
  return /^#prova=([0-9a-f]{64})$/.exec(pedaco)?.[1] ?? null;
}
