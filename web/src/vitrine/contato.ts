/**
 * O número de WhatsApp de quem atende quem quer ver o sistema, só com números e com o 55 na frente.
 * Fica público. Vazio, o botão Conversar não aparece.
 */
export const WHATSAPP: string = '5522997775254';

/** A conversa já começa dizendo de que clínica se trata. */
export const conversa = (numero: string, clinica: string | null): string =>
  `https://wa.me/${numero}?text=${encodeURIComponent(`Olá! ${clinica ? `Minha clínica é de ${clinica.replace(/^Clínica médica$/, 'medicina').toLowerCase()} e quero` : 'Quero'} ver a Silvea funcionando.`)}`;

/** Quem chega na porta fechada pede o convite por aqui: nada de nome ou telefone fica no site. */
export const pedeConvite = (numero: string, area: string | null): string =>
  `https://wa.me/${numero}?text=${encodeURIComponent(`Olá! Quero testar a Silvea${area ? ` na minha clínica de ${area.toLowerCase()}` : ''} e preciso do convite para abrir a clínica.`)}`;
