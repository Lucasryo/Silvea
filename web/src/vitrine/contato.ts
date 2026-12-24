/**
 * O número de WhatsApp de quem atende quem quer ver o sistema, só com números e com o 55 na frente.
 * Fica público. Vazio, o botão leva ao fim da página, que diz que o contato vem depois.
 */
export const WHATSAPP: string = '';

/** A conversa já começa dizendo de que clínica se trata. */
export const conversa = (numero: string, clinica: string | null): string =>
  `https://wa.me/${numero}?text=${encodeURIComponent(`Olá! ${clinica ? `Minha clínica é de ${clinica.replace(/^Clínica médica$/, 'medicina').toLowerCase()} e quero` : 'Quero'} ver a Silvea funcionando.`)}`;
