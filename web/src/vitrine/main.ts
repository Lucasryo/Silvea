import './vitrine.css';
import { conversa, WHATSAPP } from './contato';

// Com o número, todo botão abre a conversa já dizendo a clínica. Sem ele, leva ao fim da página.
const botoes = document.querySelectorAll<HTMLAnchorElement>('[data-contato]');
if (WHATSAPP) {
  for (const a of botoes) {
    a.href = conversa(WHATSAPP, a.dataset['clinica'] ?? null);
    a.target = '_blank';
    a.rel = 'noreferrer';
  }
} else {
  const aviso = document.querySelector('#contato .acoes');
  if (aviso) aviso.textContent = 'O contato entra aqui em breve.';
}
