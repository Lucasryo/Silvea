//! O desenho das cartas. Cada bloco nasce em página e em texto de uma vez, então a versão em texto nunca fica para trás.
//!
//! Tabela e estilo na própria peça, porque o Outlook e o Gmail só entendem assim. Código, botão e dado são sempre texto:
//! com a imagem bloqueada, a carta continua inteira. A capa é a mesma para todo mundo e o endereço dela não diz quem
//! abriu. Trocar uma capa é trocar a linha dela aqui embaixo e pôr o arquivo em `web/public/correio`.

use nucleo::{
    App,
    correio::{CODIGO_MIN, LINK_MIN},
    seguro,
};

/// O que chega na caixa da pessoa. Sem o nome dela nem o da clínica: quem abre uma clínica escreve o que quiser nos
/// dois, e a Silvea não leva recado de ninguém para um endereço que ainda não provou de quem é.
pub struct Carta {
    pub assunto: String,
    pub texto: String,
    pub html: String,
}

/// O arquivo e o que se lê no lugar dele.
struct Capa(&'static str, &'static str);
const SENHA: Capa = Capa("senha.gif", "Tela da Silvea para escolher a senha nova");
const CODIGO: Capa = Capa("codigo.jpg", "Tela da Silvea esperando o código");
const TESTE: Capa = Capa("teste.jpg", "A mensagem saiu da Silvea e chegou");

const PE: &str = "Esta mensagem saiu sozinha. Ninguém lê as respostas.";
/// Aspas simples: a letra mora dentro de `style="..."`.
const F: &str = "font-family:Inter,'Segoe UI',Helvetica,Arial,sans-serif";

/// Só acrescenta: quem não lê esta parte, como o Outlook, já tem tudo no estilo de cada peça.
const CSS: &str = "\
:root{color-scheme:light dark;supported-color-schemes:light dark}\
body{margin:0;padding:0;width:100%!important;-webkit-text-size-adjust:100%}\
table{border-collapse:separate;border-spacing:0}img{border:0;display:block}\
a:hover .bt,.bt:hover{background:#F2A60F!important}\
@media (max-width:480px){.fora{padding:16px 10px 28px!important}.d{padding-left:22px!important;padding-right:22px!important}\
.h1{font-size:25px!important}.cod{font-size:36px!important;letter-spacing:7px!important}.bt{display:block!important;text-align:center!important}}\
@media (prefers-color-scheme:dark){.fundo{background:#1B1A18!important}.papel{background:#23211F!important;border-color:#383531!important}\
.t1{color:#F2F0EC!important}.t2{color:#BFBBB4!important}.t3{color:#A39F98!important}.band{background:#2E2C29!important}.lin{border-color:#383531!important}}\
@keyframes sobe{0%{transform:translateY(0)}40%{transform:translateY(-3px)}100%{transform:translateY(0)}}\
@media (prefers-reduced-motion:no-preference){.cod{animation:sobe 700ms cubic-bezier(.22,1,.36,1) 500ms 1}}";

/// Um pedaço da carta. O que entra em `html` já passou por `seguro`.
struct Bloco {
    html: String,
    texto: String,
}

/// Uma frase, com um pedaço em destaque no meio quando `forte` não é vazio.
fn frase(antes: &str, forte: &str, depois: &str) -> Bloco {
    let destaque = if forte.is_empty() {
        String::new()
    } else {
        format!("<span class=\"t1\" style=\"font-weight:600;color:#17181A\">{}</span>", seguro(forte))
    };
    Bloco {
        html: format!(
            "<p class=\"t2\" style=\"margin:0 0 18px;{F};font-size:16px;line-height:1.6;color:#54565A\">{}{destaque}{}</p>",
            seguro(antes),
            seguro(depois)
        ),
        texto: format!("{antes}{forte}{depois}"),
    }
}

/// O botão e, embaixo, o endereço por extenso: há programa que não abre o botão.
fn botao(nome: &str, link: &str) -> Bloco {
    let (n, u) = (seguro(nome), seguro(link));
    Bloco {
        html: format!(
            "<table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" width=\"100%\" style=\"margin:8px 0 22px\"><tr><td>\
             <a href=\"{u}\" class=\"bt\" style=\"display:inline-block;background:#F9B52B;border-radius:11px;padding:15px 28px;{F};font-size:16px;line-height:20px;font-weight:600;color:#1D1608;text-decoration:none\">{n}</a></td></tr></table>\
             <p class=\"t3\" style=\"margin:0 0 18px;{F};font-size:13px;line-height:1.55;color:#6C6E72\">O botão não abriu? Copie este endereço:<br>\
             <span class=\"t2\" style=\"color:#54565A;word-break:break-all\">{u}</span></p>"
        ),
        texto: format!("{nome}:\n{link}"),
    }
}

fn codigo(c: &str) -> Bloco {
    Bloco {
        html: format!(
            "<table role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" style=\"margin:6px 0 22px\"><tr>\
             <td class=\"band\" align=\"center\" style=\"background:#F5F5F4;border-radius:14px;padding:22px 8px 20px;border-bottom:4px solid #F9B52B\">\
             <span class=\"cod t1\" style=\"display:inline-block;{F};font-size:44px;line-height:52px;font-weight:700;letter-spacing:10px;color:#17181A;padding-left:10px\">{}</span></td></tr></table>",
            seguro(c)
        ),
        texto: format!("O seu código é {c}."),
    }
}

fn dados(linhas: &[(&str, &str)]) -> Bloco {
    let mut html = String::new();
    let mut texto = vec![];
    for (i, (nome, valor)) in linhas.iter().enumerate() {
        let fio = if i == 0 { "" } else { ";border-top:1px solid #E6E6E3" };
        html += &format!(
            "<tr><td class=\"t3 lin\" style=\"padding:13px 0;{F};font-size:15px;line-height:20px;color:#6C6E72{fio}\">{}</td>\
             <td class=\"t1 lin\" align=\"right\" style=\"padding:13px 0 13px 14px;word-break:break-word;{F};font-size:15px;line-height:20px;font-weight:600;color:#17181A{fio}\">{}</td></tr>",
            seguro(nome),
            seguro(valor)
        );
        texto.push(format!("{nome}: {valor}"));
    }
    Bloco {
        html: format!(
            "<table role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" class=\"band\" style=\"background:#F5F5F4;border-radius:14px;margin:4px 0 22px\"><tr><td style=\"padding:5px 20px\">\
             <table role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\">{html}</table></td></tr></table>"
        ),
        texto: texto.join("\n"),
    }
}

/// De onde as imagens saem: o domínio principal, que abre sem entrar, nunca o endereço da clínica.
pub struct Silvea {
    site: String,
    nome: String,
}
impl Silvea {
    pub fn de(app: &App) -> Self {
        let c = &app.config;
        let site = if c.cookie_seguro {
            format!("https://{}", c.dominio_base)
        } else {
            format!("http://{}:{}", c.dominio_base, c.porta)
        };
        Self { site, nome: c.dominio_base.clone() }
    }

    pub fn da_senha(&self, casa: &str, link: &str) -> Carta {
        self.monta(&Folha {
            assunto: "Escolha uma senha nova",
            previa: &format!("O link vale por {LINK_MIN} minutos e serve uma vez."),
            capa: &SENHA,
            titulo: "Escolha uma senha nova",
            blocos: &[
                frase("Alguém pediu uma senha nova para entrar em ", casa, " com este e-mail."),
                frase(&format!("O link vale por {LINK_MIN} minutos e serve uma vez."), "", ""),
                botao("Escolher a senha", link),
            ],
            fim: "Se não foi você, não precisa fazer nada: a senha continua a mesma.",
            leva: Some(link),
        })
    }

    pub fn do_codigo(&self, casa: &str, numero: &str) -> Carta {
        self.monta(&Folha {
            assunto: &format!("{numero} é o seu código da Silvea"),
            previa: &format!("Vale por {CODIGO_MIN} minutos, na tela em que você pediu."),
            capa: &CODIGO,
            titulo: "O seu código",
            blocos: &[
                frase("Digite na tela em que você pediu. Ele confirma este e-mail em ", casa, "."),
                codigo(numero),
                frase(&format!("Vale por {CODIGO_MIN} minutos."), "", ""),
            ],
            fim: "A Silvea nunca pede este código por telefone nem por mensagem. Se não foi você, ignore.",
            leva: None,
        })
    }

    pub fn do_teste(&self, quando: &str, saida: Option<&str>) -> Carta {
        let mut l = vec![("Saiu do painel", quando)];
        l.extend(saida.map(|s| ("Endereço de saída", s)));
        self.monta(&Folha {
            assunto: "Teste do correio da Silvea",
            previa: "Se você está lendo, está funcionando.",
            capa: &TESTE,
            titulo: "Chegou. O correio funciona.",
            blocos: &[
                frase(
                    "Este é o teste que você pediu no painel. As mensagens da Silvea já podem sair por aqui.",
                    "",
                    "",
                ),
                dados(&l),
            ],
            fim: "Caiu no lixo eletrônico? Marque como confiável, para as próximas virem para a caixa de entrada.",
            leva: None,
        })
    }

    fn monta(&self, f: &Folha<'_>) -> Carta {
        let (img, quem) = (format!("{}/correio", seguro(&self.site)), seguro(&self.nome));
        let (assunto, previa, titulo, fim) =
            (seguro(f.assunto), seguro(f.previa), seguro(f.titulo), seguro(f.fim));
        let corpo: String = f.blocos.iter().map(|b| b.html.as_str()).collect();
        // O vazio depois da prévia não deixa a caixa de entrada emendar o começo da carta nela.
        let vazio = "&#8199;&#847; ".repeat(40);
        // Com a imagem bloqueada sobra uma faixa que se lê: o texto tem letra e cor próprias.
        let capa = format!(
            "<img src=\"{img}/{}\" width=\"598\" alt=\"{}\" class=\"band t2\" style=\"width:100%;height:auto;border-radius:19px 19px 0 0;background:#F5F5F4;{F};font-size:15px;line-height:24px;color:#54565A;text-align:center\">",
            f.capa.0,
            seguro(f.capa.1)
        );
        let capa = f.leva.map_or_else(
            || capa.clone(),
            |u| format!("<a href=\"{}\" style=\"text-decoration:none\">{capa}</a>", seguro(u)),
        );
        let html = format!(
            "<!doctype html><html lang=\"pt-BR\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
             <meta name=\"color-scheme\" content=\"light dark\"><meta name=\"supported-color-schemes\" content=\"light dark\">\
             <meta name=\"format-detection\" content=\"telephone=no,date=no,address=no,email=no\"><title>{assunto}</title><style>{CSS}</style></head>\n\
             <body class=\"fundo\" style=\"margin:0;padding:0;background:#F1F1EF\"><div style=\"display:none;max-height:0;overflow:hidden;mso-hide:all\">{previa}{vazio}</div>\n\
             <table role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" class=\"fundo\" style=\"background:#F1F1EF\"><tr><td align=\"center\" class=\"fora\" style=\"padding:32px 16px 40px\">\n\
             <!--[if mso]><table role=\"presentation\" width=\"600\" cellpadding=\"0\" cellspacing=\"0\"><tr><td><![endif]-->\n\
             <table role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" style=\"max-width:600px\"><tr><td style=\"padding:0 6px 18px\">\
             <table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\"><tr><td style=\"padding-right:9px\"><img src=\"{img}/gota.png\" width=\"26\" height=\"26\" alt=\"\" style=\"width:26px;height:26px\"></td>\
             <td class=\"t1\" style=\"{F};font-size:23px;line-height:28px;font-weight:700;letter-spacing:-1px;color:#17181A\">silvea</td></tr></table></td></tr>\n\
             <tr><td class=\"papel\" style=\"background:#FFFFFF;border:1px solid #E6E6E3;border-radius:20px\"><table role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\"><tr><td>{capa}</td></tr>\n\
             <tr><td class=\"d\" style=\"padding:32px 40px 14px\"><h1 class=\"h1 t1\" style=\"margin:0 0 14px;{F};font-size:30px;line-height:1.2;font-weight:700;letter-spacing:-.6px;color:#17181A\">{titulo}</h1>{corpo}</td></tr>\n\
             <tr><td class=\"d\" style=\"padding:0 40px 30px\"><p class=\"t3 lin\" style=\"margin:0;border-top:1px solid #E6E6E3;padding-top:18px;{F};font-size:14px;line-height:1.6;color:#6C6E72\">{fim}</p></td></tr></table></td></tr>\n\
             <tr><td align=\"center\" class=\"t3\" style=\"padding:22px 20px 0;{F};font-size:13px;line-height:1.7;color:#6C6E72\">{PE}<br><span class=\"t2\" style=\"font-weight:600;color:#54565A\">{quem}</span></td></tr></table>\n\
             <!--[if mso]></td></tr></table><![endif]--></td></tr></table></body></html>\n"
        );
        let texto = std::iter::once(f.titulo)
            .chain(f.blocos.iter().map(|b| b.texto.as_str()))
            .chain([f.fim, PE, &self.nome])
            .collect::<Vec<_>>()
            .join("\n\n");
        Carta { assunto: f.assunto.to_owned(), texto: texto + "\n", html }
    }
}

struct Folha<'a> {
    assunto: &'a str,
    previa: &'a str,
    capa: &'a Capa,
    titulo: &'a str,
    blocos: &'a [Bloco],
    fim: &'a str,
    /// Para onde a capa leva, quando a carta tem um botão.
    leva: Option<&'a str>,
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use super::*;

    const LINK: &str = "https://horta.silvea.exemplo/entrar#nova=abc";

    fn silvea() -> Silvea {
        Silvea { site: "https://silvea.exemplo".into(), nome: "silvea.exemplo".into() }
    }
    fn todas() -> Vec<Carta> {
        let s = silvea();
        vec![
            s.da_senha("horta.silvea.exemplo", LINK),
            s.do_codigo("horta.silvea.exemplo", "004217"),
            s.do_teste("30/12/2026, 09:14", Some("avisos@silvea.exemplo")),
        ]
    }
    /// Tudo que está em `atributo="..."`.
    fn valores<'a>(html: &'a str, atributo: &str) -> Vec<&'a str> {
        html.split(&format!(" {atributo}=\"")).skip(1).map(|t| t.split('"').next().unwrap()).collect()
    }

    #[test]
    fn a_carta_diz_so_o_necessario() {
        let [c, k, t] = <[Carta; 3]>::try_from(todas()).ok().unwrap();
        assert!(c.texto.contains(&format!("{LINK}\n")), "{}", c.texto);
        assert!(!c.assunto.contains("abc") && c.texto.contains("30 minutos"));
        assert!(k.assunto.starts_with("004217 ") && k.texto.contains("15 minutos"));
        assert!(k.html.contains(">004217</span>"), "o código é texto, inteiro, para copiar de uma vez");
        assert!(t.texto.contains("30/12/2026, 09:14") && t.texto.contains("avisos@silvea.exemplo"));
        for c in todas() {
            for t in [&c.assunto, &c.texto, &c.html] {
                assert!(!t.contains(['\u{2014}', '\u{2013}']), "{t}");
            }
        }
    }

    #[test]
    fn nada_que_vem_de_fora_vira_pagina() {
        let mal = "\"><b onclick='x'>&";
        let certo = "&quot;&gt;&lt;b onclick=&#39;x&#39;&gt;&amp;";
        let s = silvea();
        for c in [s.da_senha(mal, mal), s.do_codigo(mal, mal), s.do_teste(mal, Some(mal))] {
            assert!(
                c.html.contains(certo) && !c.html.contains("<b onclick") && !c.html.contains(mal),
                "{}",
                c.html
            );
            assert!(c.texto.contains(mal), "no texto vai como é: {}", c.texto);
        }
    }

    #[test]
    fn o_texto_diz_tudo_o_que_a_pagina_diz() {
        for c in todas() {
            let corpo = &c.html[c.html.find("<h1").unwrap()..];
            for t in corpo.split('<').filter_map(|t| t.split_once('>')).map(|(_, t)| t.trim()) {
                // Só faz sentido ao lado do botão.
                if t.is_empty() || t.starts_with("O botão não abriu?") {
                    continue;
                }
                assert!(c.texto.contains(t), "falta no texto: {t}\n{}", c.texto);
            }
            assert!(!c.texto.contains(['<', '>']), "{}", c.texto);
        }
    }

    /// Sem rastreio: a mesma imagem para todos, da Silvea, e o único endereço que se abre é o do pedido.
    #[test]
    fn a_imagem_e_a_mesma_para_todos_e_a_carta_vive_sem_ela() {
        let pasta = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../web/public/correio");
        for c in todas() {
            let imagens = valores(&c.html, "src");
            assert_eq!(imagens.len(), valores(&c.html, "alt").len(), "toda imagem tem texto no lugar");
            assert!(valores(&c.html, "alt").iter().any(|a| a.len() > 10));
            for i in imagens {
                let nome = i.strip_prefix("https://silvea.exemplo/correio/").unwrap();
                assert!(!nome.contains(['?', '#', '/']), "{i}");
                let peso =
                    std::fs::metadata(pasta.join(nome)).unwrap_or_else(|_| panic!("falta {nome}")).len();
                assert!(peso < 130 * 1024, "{nome} pesa {peso}");
            }
            assert!(valores(&c.html, "href").iter().all(|l| *l == LINK), "nenhum endereço de terceiros");
            // Script, letra de fora e formulário: ou não abrem, ou jogam a carta no lixo.
            for nao in ["<script", "<link", "<form", "@import", "url(", "http-equiv"] {
                assert!(!c.html.contains(nao), "{nao}");
            }
            // Acima disto o Gmail corta a mensagem no meio.
            assert!(c.html.len() < 40 * 1024, "{}", c.html.len());
        }
    }
}
