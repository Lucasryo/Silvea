/** As peças de texto de um artigo. Ver as regras em `web/ferramentas/site-artigos.mjs`. */
export const p = (...l) => l.map((x) => `<p>${x}</p>`).join('');
export const lista = (...l) => `<ul>${l.map((x) => `<li>${x}</li>`).join('')}</ul>`;
export const passos = (...l) => `<ol>${l.map((x) => `<li>${x}</li>`).join('')}</ol>`;
/** Primeira coluna é o nome da linha. No celular a tabela vira ficha: no máximo quatro colunas. */
export const tabela = (nome, alto, linhas) => `<div class="rola" tabindex="0" role="region" aria-label="${nome}"><table><thead><tr>${alto.map((x) => `<th scope="col">${x}</th>`).join('')}</tr></thead><tbody>${linhas.map(([a, ...r]) => `<tr><th scope="row">${a}</th>${r.map((x, i) => `<td data-coluna="${alto[i + 1]}">${x}</td>`).join('')}</tr>`).join('')}</tbody></table></div>`;
/** Um texto pronto para copiar: mensagem, aviso, regra da casa. */
export const modelo = (...l) => `<blockquote>${l.map((x) => `<p>${x}</p>`).join('')}</blockquote>`;
/** Leva a outra página do site: `leva('guias/faltas', 'como diminuir faltas')`. */
export const leva = (caminho, nome) => `<a href="{casa}${caminho}/">${nome}</a>`;
