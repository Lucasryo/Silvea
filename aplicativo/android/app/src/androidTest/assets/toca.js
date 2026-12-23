// Toca no botão que se apresenta com este texto, na janela de cima ou na tela. Devolve o que achou, ou vazio.
(function (texto) {
  // `#canvas` só traz a peça para o meio da tela.
  if (texto[0] === '#') { const p = document.querySelector('main ' + texto.slice(1)); p?.scrollIntoView({ block: 'center' }); return p ? texto : ''; }
  const janela = [...document.querySelectorAll('dialog[open]')].at(-1);
  const nome = (e) => (e.getAttribute('aria-label') || e.textContent || '').trim().replace(/\s+/g, ' ');
  const todos = [...(janela || document).querySelectorAll('button, a, summary, [role=tab], [role=button], [role=option], label')].filter((e) => e.checkVisibility() && !e.disabled);
  const e = todos.find((x) => nome(x) === texto) || todos.find((x) => nome(x).startsWith(texto)) || todos.find((x) => nome(x).includes(texto));
  if (!e) return '';
  e.scrollIntoView({ block: 'center' });
  e.click();
  return nome(e).slice(0, 60);
})
