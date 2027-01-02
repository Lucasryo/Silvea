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
use time::PrimitiveDateTime;

mod cobranca;

/// O que chega na caixa da pessoa. Para a equipe, sem o nome dela nem o da clínica: quem abre uma clínica escreve o que
/// quiser nos dois, e a Silvea não leva recado de ninguém para um endereço que ainda não provou de quem é. Ao paciente a
/// clínica diz o nome, porque só escreve quem o painel liberou. Nem ali se lê o serviço, a especialidade ou quem atende:
/// e-mail abre na tela bloqueada, ao lado de qualquer um.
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

const BOAS_VINDAS: Capa = Capa(
    "boas-vindas.jpg",
    "Primeiros passos: clínica aberta, horários e serviços, primeiro horário marcado",
);
const CONTINUAR: Capa = Capa("continuar.jpg", "Primeiro dia: o próximo passo espera por você");
const ENSAIO: Capa = Capa("ensaio.jpg", "Consulta de ensaio: chegar, escrever, receitar e receber");
const SEMANA: Capa = Capa("semana.jpg", "A semana da clínica, com os dias preenchidos");
const MES: Capa = Capa("mes.jpg", "O mês da clínica, com os dias preenchidos");
const EQUIPE: Capa = Capa("equipe.jpg", "Uma equipe na Silvea, com um lugar para você");
const SENHA_TROCADA: Capa = Capa("senha-trocada.jpg", "Senha trocada. A de antes não abre mais.");
const EMAIL_TROCADO: Capa = Capa("email-trocado.jpg", "O e-mail da conta mudou");
const APARELHO: Capa = Capa("aparelho.jpg", "Aparelho novo entrou na conta");
const DOIS_PASSOS: Capa = Capa("dois-passos.jpg", "Entrada em dois passos ligada");
const UM_PASSO: Capa = Capa("um-passo.jpg", "Entrada em dois passos desligada");
const ABRIR: Capa = Capa("abrir.jpg", "Primeira pergunta da abertura: qual é a sua profissão?");
const FALTA_PAGAR: Capa =
    Capa("falta-pagar.jpg", "Clínica, endereço e acesso prontos. Falta só o pagamento.");
const ENDERECO: Capa = Capa("endereco.jpg", "O endereço da clínica no navegador, e a porta dela aberta");
const AJUDA: Capa = Capa("ajuda.jpg", "O seu pedido e a resposta da Silvea");
const PLANO: Capa = Capa("plano.jpg", "O plano novo da clínica");
const VENCIMENTO: Capa = Capa("vencimento.jpg", "Calendário com o dia do vencimento marcado");
const INSTAVEL: Capa = Capa("instavel.jpg", "Situação da Silvea: instável");
const DE_VOLTA: Capa = Capa("de-volta.jpg", "Situação da Silvea: de volta");
const MARCADA: Capa = Capa("marcada.jpg", "Agenda com o seu horário marcado");
const LEMBRETE: Capa = Capa("lembrete.jpg", "Agenda com o seu horário chegando");
const REMARCADA: Capa = Capa("remarcada.jpg", "Agenda com o horário no lugar novo");
const CANCELADA: Capa = Capa("cancelada.jpg", "Agenda com o horário cancelado");
const DOCUMENTO: Capa = Capa("documento.jpg", "Um documento pronto");
const RECIBO: Capa = Capa("recibo.jpg", "Recibo de pagamento");

/// Quem já confirmou vem sem `prova`, e não ouve a promessa de novo.
fn tambem_confirma(prova: &str) -> &'static str {
    if prova.is_empty() { "" } else { " Entrando por este botão, o seu e-mail também fica confirmado." }
}

const NAO_FUI: &str = "Não foi você? Troque a senha agora e avise a gerência da clínica.";
/// Falta na ficha o que o link pede para abrir: sem botão, quem responde é a clínica.
const SEM_BOTAO: &str = "Não vai poder ir? Avise a clínica, e o horário fica livre para outra pessoa.";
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
.h1{font-size:25px!important}.cod{font-size:36px!important;letter-spacing:7px!important}.bts{width:100%!important}.bt{display:block!important;text-align:center!important}.hora{font-size:30px!important}}\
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

/// O botão e, embaixo, o endereço por extenso: há programa que não abre o botão. O corpo dele se repete na célula porque
/// o Outlook do Windows não lê espaço de dentro em link.
fn botao(nome: &str, link: &str) -> Bloco {
    let (n, u) = (seguro(nome), seguro(link));
    Bloco {
        html: format!(
            "<table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" width=\"100%\" style=\"margin:8px 0 22px\"><tr><td>\
             <table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" class=\"bts\"><tr><td align=\"center\" bgcolor=\"#F9B52B\" style=\"background:#F9B52B;border-radius:11px;mso-padding-alt:15px 28px\">\
             <a href=\"{u}\" class=\"bt\" style=\"display:inline-block;background:#F9B52B;border-radius:11px;padding:15px 28px;{F};font-size:16px;line-height:20px;font-weight:600;color:#1D1608;text-decoration:none\">{n}</a></td></tr></table></td></tr></table>\
             <p class=\"t3\" style=\"margin:0 0 18px;{F};font-size:13px;line-height:1.55;color:#6C6E72\">O botão não abriu? Copie este endereço:<br>\
             <span class=\"t2\" style=\"color:#54565A;word-break:break-all\">{u}</span></p>"
        ),
        texto: format!("{nome}:\n{link}"),
    }
}

/// O link que para as cartas. Pequeno e no fim, mas sempre à vista: achar a saída não pode dar trabalho.
fn saida(link: &str) -> Bloco {
    const NOME: &str = "Não quero mais estas dicas";
    Bloco {
        html: format!(
            "<p class=\"t3\" style=\"margin:0 0 18px;{F};font-size:13px;line-height:1.55\"><a href=\"{}\" class=\"t3\" style=\"color:#6C6E72;text-decoration:underline\">{NOME}</a></p>",
            seguro(link)
        ),
        texto: format!("{NOME}:\n{link}"),
    }
}

/// Os passos da chegada como o banco os chama: o nome dito no meio da frase e onde ele se faz.
const PASSOS: &[(&str, &str, &str)] = &[
    ("trazer", "trazer os seus pacientes", "/comecar/trazer"),
    ("horario", "dizer quando você atende", "/comecar/salas"),
    ("precos", "dizer quanto custa cada atendimento", "/comecar/precos"),
    ("convenio", "cadastrar os convênios que você atende", "/comecar/convenio"),
    ("equipe", "chamar quem trabalha com você", "/comecar/equipe"),
    ("marcar", "marcar o primeiro horário", "/comecar/marcar"),
];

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

fn passos(linhas: &[(&str, &str)]) -> Bloco {
    let mut html = String::new();
    let mut texto = vec![];
    for (n, (forte, resto)) in (1..).zip(linhas) {
        html += &format!(
            "<tr><td width=\"34\" valign=\"top\" style=\"padding:9px 0\"><table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\"><tr>\
             <td width=\"26\" height=\"26\" align=\"center\" style=\"background:#F9B52B;border-radius:13px;{F};font-size:13px;line-height:26px;font-weight:700;color:#1D1608\">{n}</td></tr></table></td>\
             <td class=\"t2\" style=\"padding:10px 0 9px 6px;{F};font-size:15px;line-height:23px;color:#54565A\"><b class=\"t1\" style=\"font-weight:600;color:#17181A\">{}</b> {}</td></tr>",
            seguro(forte),
            seguro(resto)
        );
        texto.push(format!("{n}. {forte} {resto}").trim_end().to_owned());
    }
    Bloco {
        html: format!(
            "<table role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" style=\"margin:0 0 18px\">{html}</table>"
        ),
        texto: texto.join("\n"),
    }
}

/// O horário em tamanho de folhinha. Cancelado, a folha perde a cor e o dia sai riscado.
fn folhinha(q: Hora, onde: &str, cancelado: bool) -> Bloco {
    let (cor, risco) = if cancelado { ("#DCDCD9", ";text-decoration:line-through") } else { ("#F9B52B", "") };
    let (dia, mes, hora, onde_h) = (q.0.day(), q.mes(), q.hora(), seguro(onde));
    let semana = maiuscula(q.semana());
    Bloco {
        html: format!(
            "<table role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" class=\"band\" style=\"background:#F5F5F4;border-radius:14px;margin:4px 0 22px\"><tr>\
             <td width=\"92\" style=\"padding:16px 0 16px 16px\"><table role=\"presentation\" width=\"92\" cellpadding=\"0\" cellspacing=\"0\">\
             <tr><td align=\"center\" style=\"background:{cor};border-radius:11px 11px 0 0;padding:5px 0;{F};font-size:13px;line-height:18px;font-weight:600;color:#1D1608\">{semana}</td></tr>\
             <tr><td align=\"center\" class=\"papel t1\" style=\"background:#FFFFFF;padding:5px 0 0;{F};font-size:34px;line-height:38px;font-weight:700;color:#17181A{risco}\">{dia}</td></tr>\
             <tr><td align=\"center\" class=\"papel t3\" style=\"background:#FFFFFF;border-radius:0 0 11px 11px;padding:0 0 9px;{F};font-size:13px;line-height:17px;color:#6C6E72\">{mes}</td></tr></table></td>\
             <td style=\"padding:16px 16px 16px 20px\"><span class=\"hora t1\" style=\"{F};font-size:36px;line-height:42px;font-weight:700;letter-spacing:-1px;color:#17181A{risco}\">{hora}</span><br>\
             <span class=\"t2\" style=\"{F};font-size:15px;line-height:22px;color:#54565A\">{onde_h}</span></td></tr></table>"
        ),
        texto: format!("{}{semana}, {dia} de {mes}, às {hora}\n{onde}", if cancelado { "Era: " } else { "" }),
    }
}

fn maiuscula(t: &str) -> String {
    let mut l = t.chars();
    l.next().map(|c| c.to_uppercase().chain(l).collect()).unwrap_or_default()
}

/// Uma hora já no relógio da clínica.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Hora(pub PrimitiveDateTime);
impl Hora {
    /// O dia da semana, como se fala: "quinta".
    fn semana(self) -> &'static str {
        const S: [&str; 7] = ["segunda", "terça", "quarta", "quinta", "sexta", "sábado", "domingo"];
        S[usize::from(self.0.weekday().number_days_from_monday())]
    }
    fn mes(self) -> &'static str {
        const M: [&str; 12] = [
            "janeiro",
            "fevereiro",
            "março",
            "abril",
            "maio",
            "junho",
            "julho",
            "agosto",
            "setembro",
            "outubro",
            "novembro",
            "dezembro",
        ];
        M[usize::from(u8::from(self.0.month())) - 1]
    }
    fn hora(self) -> String {
        format!("{:02}:{:02}", self.0.hour(), self.0.minute())
    }
    /// "quinta, 14 de janeiro, às 15:30"
    fn por_extenso(self) -> String {
        format!("{}, {} de {}, às {}", self.semana(), self.0.day(), self.mes(), self.hora())
    }
    /// "14/01/2027"
    fn data(self) -> String {
        format!("{:02}/{:02}/{}", self.0.day(), u8::from(self.0.month()), self.0.year())
    }
    /// "14/01/2027, 15:30"
    pub fn curta(self) -> String {
        format!("{}, {}", self.data(), self.hora())
    }
}

/// A clínica que fala com o paciente: o nome que ele conhece e onde fica.
pub struct Clinica<'a> {
    pub nome: &'a str,
    pub endereco: Option<&'a str>,
}
impl Clinica<'_> {
    fn quem(&self) -> String {
        format!("Enviado pela Silvea em nome de {}. Não quer mais estes avisos? Peça à clínica.", self.nome)
    }
    /// O endereço, e o que mais houver para dizer antes dele. Sem nada, não há quadro.
    fn com_endereco(&self, antes: &[(&str, &str)]) -> Option<Bloco> {
        let mut l = antes.to_vec();
        l.extend(self.endereco.map(|e| ("Endereço", e)));
        (!l.is_empty()).then(|| dados(&l))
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
            quem: None,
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
            quem: None,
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
            quem: None,
        })
    }

    fn situacao(&self) -> String {
        format!("{}/situacao", self.site)
    }

    /// `prova` é o que se junta ao endereço para o toque também confirmar o e-mail. Vazio para quem já confirmou.
    pub fn da_abertura(&self, casa: &str, url: &str, prova: &str) -> Carta {
        let link = format!("{url}{prova}");
        self.monta(&Folha {
            assunto: "Sua clínica está aberta na Silvea",
            previa: "Três passos para o primeiro dia.",
            capa: &BOAS_VINDAS,
            titulo: "Está aberta. Agora é a sua vez.",
            blocos: &[
                frase(
                    "A sua clínica já funciona na Silvea. Para o primeiro dia sair redondo, comece por aqui:",
                    "",
                    "",
                ),
                passos(&[
                    ("Diga quando você atende.", "A agenda nasce dos seus horários."),
                    ("Escreva seus serviços e preços.", "Quem marca já vê quanto sai."),
                    ("Marque o primeiro horário.", "Pode ser pedindo, por escrito: a Silvea faz."),
                ]),
                botao("Entrar na clínica", &link),
            ],
            fim: &format!(
                "O endereço da sua clínica é {casa}. Guarde nos favoritos.{}",
                tambem_confirma(prova)
            ),
            leva: Some(url),
            quem: None,
        })
    }

    /// As cartas dos dias 1, 3, 7 e 30. `passo` é onde a clínica está agora, e `para` o link que para estas cartas.
    pub fn da_chegada(&self, dia: i64, url: &str, passo: &str, prova: &str, para: &str) -> Carta {
        let parada = PASSOS.iter().find(|p| p.0 == passo);
        let confirma = match tambem_confirma(prova).trim_start() {
            "" => "Precisa de alguém? Em Ajuda, uma pessoa da Silvea responde.",
            t => t,
        };
        let monta = |assunto, previa, capa, titulo, texto: Bloco, toque, onde: &str, fim| {
            let link = format!("{url}{onde}{}", prova.trim_start_matches('/'));
            self.monta(&Folha {
                assunto,
                previa,
                capa,
                titulo,
                blocos: &[texto, botao(toque, &link), saida(para)],
                fim,
                leva: Some(&link),
                quem: None,
            })
        };
        match (dia, parada) {
            (1, Some((_, nome, onde))) => monta(
                "O próximo passo da sua clínica",
                "Já vem preenchido. É só conferir.",
                &CONTINUAR,
                "Continue de onde parou",
                frase("Agora falta ", nome, ". Já vem preenchido: é conferir e seguir."),
                "Continuar daqui",
                onde,
                confirma,
            ),
            (1, None) if passo == "atender" => monta(
                "Ensaie antes do primeiro paciente",
                "Uma consulta inteira, sem gravar nada.",
                &ENSAIO,
                "Ensaie antes do primeiro paciente",
                frase(
                    "A agenda já tem o primeiro horário. Antes dele, faça uma ",
                    "consulta de ensaio",
                    ": chegar, escrever, receitar e receber, com um paciente inventado. Nada fica gravado.",
                ),
                "Ensaiar agora",
                "/ensaio",
                confirma,
            ),
            (1, None) => monta(
                "A sua clínica já está andando",
                "Em Hoje está o que vale fazer agora.",
                &SEMANA,
                "A sua clínica já está andando",
                frase(
                    "O começo está feito. Em ",
                    "Hoje",
                    ", a Silvea mostra uma coisa por vez, na hora em que ela serve.",
                ),
                "Abrir a clínica",
                "/",
                confirma,
            ),
            (3, _) => {
                let (nome, onde) = parada.map_or(("marcar o primeiro horário", "/comecar"), |p| (p.1, p.2));
                monta(
                    "Travou em alguma coisa?",
                    "Uma pessoa da Silvea ajuda a terminar.",
                    &AJUDA,
                    "Travou em alguma coisa?",
                    frase(
                        "Ainda falta ",
                        nome,
                        ". Se algo não ficou claro, abra a tela e toque em Falar com a Silvea: quem responde é uma pessoa, e ela já recebe em que passo você está.",
                    ),
                    "Abrir a tela",
                    onde,
                    confirma,
                )
            }
            (30, _) => monta(
                "Um mês de Silvea",
                "Veja o que a sua clínica já fez.",
                &MES,
                "Um mês de Silvea",
                frase(
                    "Em ",
                    "Hoje",
                    " está o que a clínica já fez neste mês, em números que só você vê, e uma ideia do que ligar agora.",
                ),
                "Ver o meu mês",
                "/",
                "Esta é a última carta dos primeiros dias. A Ajuda continua no mesmo lugar.",
            ),
            _ => monta(
                "Uma semana de Silvea",
                "Veja o que a sua clínica já fez.",
                &SEMANA,
                "Uma semana de Silvea",
                frase(
                    "Em ",
                    "Hoje",
                    " está o que a clínica já fez nesta semana, em números que só você vê, e uma ideia do que ligar agora.",
                ),
                "Ver a minha semana",
                "/",
                "Os números ficam só dentro da Silvea, porque são da sua clínica.",
            ),
        }
    }

    /// Criou a clínica e parou no pagamento. Vai uma hora depois e, a última, três dias depois.
    pub fn do_que_falta(&self, casa: &str, url: &str, prova: &str, ultima: bool) -> Carta {
        let link = format!("{url}{prova}");
        let (despede, ignora) = if ultima {
            ("Esta é a última mensagem sobre isso.", "Pode ignorar.")
        } else {
            ("", "Pode ignorar: sem pagamento, nada abre e nada se cobra.")
        };
        self.monta(&Folha {
            assunto: if ultima { "Sua clínica na Silvea ainda espera por você" } else { "Falta só o pagamento para abrir a sua clínica" },
            previa: "Está tudo guardado. É só continuar de onde parou.",
            capa: &FALTA_PAGAR,
            titulo: "Falta só o pagamento",
            blocos: &[
                frase("A clínica que você criou na Silvea já está montada em ", casa, ". Ela abre sozinha quando o pagamento passar, e nada foi cobrado até agora."),
                frase("Entre com o e-mail e a senha que você escolheu, e continue de onde parou. No mesmo lugar dá para trocar o plano ou falar com a gente.", "", ""),
                botao("Continuar", &link),
            ],
            fim: format!("{despede}{} Não foi você? {ignora}", tambem_confirma(prova)).trim_start(),
            leva: Some(url),
            quem: None,
        })
    }

    /// Alguém procurou a clínica pelo e-mail, na página de abrir.
    pub fn do_endereco(&self, casa: &str, url: &str) -> Carta {
        self.monta(&Folha {
            assunto: "O endereço da sua clínica",
            previa: "É por ele que você entra todo dia.",
            capa: &ENDERECO,
            titulo: "O endereço da sua clínica",
            blocos: &[
                frase("Você entra por ", casa, ", com este e-mail e a sua senha."),
                frase("Guarde nos favoritos, ou ponha a Silvea na tela inicial do celular.", "", ""),
                botao("Entrar na clínica", url),
            ],
            fim: "Se não foi você quem pediu, não precisa fazer nada.",
            leva: Some(url),
            quem: None,
        })
    }

    /// O acesso já existe, e a primeira senha quem dá é quem criou: por e-mail ela não passa.
    pub fn da_equipe(&self, casa: &str, url: &str) -> Carta {
        let link = format!("{url}/entrar");
        self.monta(&Folha {
            assunto: "Você tem um acesso novo na Silvea",
            previa: "Peça a primeira senha a quem criou o seu acesso.",
            capa: &EQUIPE,
            titulo: "Tem um lugar para você na equipe",
            blocos: &[
                frase(
                    "Uma clínica que usa a Silvea criou um acesso com este e-mail. Você entra por ",
                    casa,
                    ".",
                ),
                passos(&[
                    ("Peça a primeira senha.", "Quem criou o acesso tem ela."),
                    ("Entre e escolha a sua.", "A primeira serve só para começar."),
                ]),
                botao("Entrar", &link),
            ],
            fim: "Não esperava por isto? Ignore: sem a senha, ninguém entra com o seu e-mail.",
            leva: Some(&link),
            quem: None,
        })
    }

    pub fn da_senha_trocada(&self, casa: &str, url: &str, quando: Hora) -> Carta {
        let link = format!("{url}/entrar");
        self.monta(&Folha {
            assunto: "A sua senha foi trocada",
            previa: "Se foi você, está tudo certo.",
            capa: &SENHA_TROCADA,
            titulo: "A sua senha foi trocada",
            blocos: &[
                frase("Se foi você, está tudo certo. Os outros aparelhos saíram da conta e vão pedir a senha nova.", "", ""),
                dados(&[("Quando", &quando.curta()), ("Onde", casa)]),
                botao("Não fui eu", &link),
            ],
            fim: "Não foi você? Em Entrar, toque em Esqueci a senha e avise a gerência. A Silvea nunca pede a sua senha por e-mail, telefone ou mensagem.",
            leva: None,
            quem: None,
        })
    }

    /// Alguém pediu para confirmar a identidade só com a espera. Se não foi a dona da conta, ela tem até o fim da espera.
    pub fn da_prova_que_espera(&self, casa: &str, url: &str, quando: Hora, ate: Hora) -> Carta {
        let link = format!("{url}/entrar");
        self.monta(&Folha {
            assunto: "Pediram para trocar o seu PIN sem o PIN antigo",
            previa: "Se foi você, é só esperar.",
            capa: &SENHA_TROCADA,
            titulo: "Foi você que pediu?",
            blocos: &[
                frase("A sua senha foi dada por outra pessoa, e quem entrou com ela disse que não tem o PIN antigo. Se foi você, é só esperar.", "", ""),
                dados(&[("Pedido em", &quando.curta()), ("Vale a partir de", &ate.curta()), ("Onde", casa)]),
                botao("Entrar e ver", &link),
            ],
            fim: "Não foi você? Fale agora com a gerência. Até a hora acima, ninguém assina nem lê anotação sigilosa em seu nome. Quem tem o seu PIN cancela o pedido na hora.",
            leva: None,
            quem: None,
        })
    }

    pub fn das_tentativas(&self, casa: &str, url: &str, quando: Hora, do_pin: bool) -> Carta {
        let link = format!("{url}/entrar");
        let (titulo, texto) = if do_pin {
            (
                "Erraram o seu PIN várias vezes",
                "O PIN foi errado cinco vezes dentro da sua conta, e agora espera um pouco antes de aceitar outro.",
            )
        } else {
            (
                "Tentaram entrar na sua conta",
                "Alguém errou a sua senha várias vezes. Ninguém entrou, e o lugar de onde tentaram está esperando.",
            )
        };
        self.monta(&Folha {
            assunto: titulo,
            previa: "Se foi você, está tudo certo.",
            capa: &SENHA_TROCADA,
            titulo,
            blocos: &[
                frase(texto, "", ""),
                dados(&[("Quando", &quando.curta()), ("Onde", casa)]),
                botao("Ver os meus aparelhos", &link),
            ],
            fim: "Não foi você? Troque a sua senha em Minha conta. Você continua entrando do seu aparelho de sempre.",
            leva: None,
            quem: None,
        })
    }

    pub fn do_email_trocado(&self, casa: &str, quando: Hora, novo: &str) -> Carta {
        self.monta(&Folha {
            assunto: "O e-mail da sua conta foi trocado",
            previa: "Este endereço não entra mais na Silvea.",
            capa: &EMAIL_TROCADO,
            titulo: "O e-mail da sua conta mudou",
            blocos: &[
                frase(
                    "Este endereço não serve mais para entrar. A partir de agora, a conta usa outro e-mail.",
                    "",
                    "",
                ),
                dados(&[("Quando", &quando.curta()), ("Onde", casa), ("E-mail novo", novo)]),
            ],
            fim: "Não foi você? Fale hoje com a gerência da clínica: ela pode fechar o acesso na hora.",
            leva: None,
            quem: None,
        })
    }

    pub fn do_aparelho(&self, casa: &str, url: &str, quando: Hora, qual: &str) -> Carta {
        self.monta(&Folha {
            assunto: "Entraram na sua conta por um aparelho novo",
            previa: "Confira se foi você.",
            capa: &APARELHO,
            titulo: "Foi você que entrou?",
            blocos: &[
                frase("A sua conta foi aberta num aparelho que a Silvea ainda não conhecia.", "", ""),
                dados(&[("Quando", &quando.curta()), ("Aparelho", qual), ("Onde", casa)]),
                botao("Não fui eu", &format!("{url}/conta")),
            ],
            fim: &format!("Foi você? Então não precisa fazer nada. {NAO_FUI}"),
            leva: None,
            quem: None,
        })
    }

    pub fn dos_dois_passos(&self, casa: &str, quando: Hora) -> Carta {
        self.monta(&Folha {
            assunto: "A entrada em dois passos foi ligada",
            previa: "Agora só a senha não basta para entrar.",
            capa: &DOIS_PASSOS,
            titulo: "Sua conta ganhou mais uma tranca",
            blocos: &[
                frase("A entrada em dois passos está ligada. Além da senha, a Silvea vai pedir o número que aparece no seu celular.", "", ""),
                dados(&[("Quando", &quando.curta()), ("Onde", casa)]),
            ],
            fim: &format!("Guarde os códigos de reserva fora do celular. {NAO_FUI}"),
            leva: None,
            quem: None,
        })
    }

    pub fn do_um_passo(&self, casa: &str, url: &str, quando: Hora) -> Carta {
        self.monta(&Folha {
            assunto: "A entrada em dois passos foi desligada",
            previa: "Agora só a senha abre a sua conta.",
            capa: &UM_PASSO,
            titulo: "Agora só a senha abre a sua conta",
            blocos: &[
                frase(
                    "A entrada em dois passos foi desligada. Quem souber a sua senha consegue entrar.",
                    "",
                    "",
                ),
                dados(&[("Quando", &quando.curta()), ("Onde", casa)]),
                botao("Ligar de novo", &format!("{url}/conta")),
            ],
            fim: NAO_FUI,
            leva: None,
            quem: None,
        })
    }

    /// `vale` já vem por extenso no dia. `usos` é quantas clínicas o convite ainda abre.
    pub fn do_convite(&self, link: &str, vale: Hora, usos: i16) -> Carta {
        let serve =
            if usos == 1 { "serve uma vez".to_owned() } else { format!("abre até {usos} clínicas") };
        self.monta(&Folha {
            assunto: "Seu convite para abrir a clínica na Silvea",
            previa: "Menos de três minutos, no celular ou no computador.",
            capa: &ABRIR,
            titulo: "Sua clínica abre em três minutos",
            blocos: &[
                frase("Este convite é seu. Você diz a profissão, e a Silvea já abre com a agenda, as palavras e os papéis dela.", "", ""),
                passos(&[
                    ("Escolha a profissão.", ""),
                    ("Dê um nome e um endereço à clínica.", ""),
                    ("Crie a sua senha e entre.", ""),
                ]),
                botao("Abrir a minha clínica", link),
            ],
            fim: &format!("O convite vale até {} e {serve}. Se não era para você, ignore.", vale.data()),
            leva: Some(link),
            quem: None,
        })
    }

    pub fn da_ajuda(&self, url: &str, numero: i64, quando: Hora) -> Carta {
        let link = format!("{url}/ajuda");
        self.monta(&Folha {
            assunto: "A Silvea respondeu o seu pedido",
            previa: "A resposta está na tela de Ajuda.",
            capa: &AJUDA,
            titulo: "Tem resposta para você",
            blocos: &[
                frase("Respondemos o pedido que você fez na Ajuda. Se ficou dúvida, continue na mesma conversa.", "", ""),
                dados(&[("Pedido", &format!("nº {numero}")), ("Respondido em", &quando.curta())]),
                botao("Ler a resposta", &link),
            ],
            fim: "A resposta fica só dentro da Silvea, porque o pedido pode falar da sua clínica.",
            leva: Some(&link),
            quem: None,
        })
    }

    pub fn do_plano(&self, url: &str, antes: &str, agora: &str, quando: Hora) -> Carta {
        let link = format!("{url}/meu-plano");
        self.monta(&Folha {
            assunto: "O plano da sua clínica mudou",
            previa: "A mudança já vale.",
            capa: &PLANO,
            titulo: &format!("Seu plano agora é o {agora}"),
            blocos: &[
                frase("A mudança já vale, e nada do que você guardou se perde. Em Meu plano você vê o que faz parte dele.", "", ""),
                dados(&[("Antes", antes), ("Agora", agora), ("Desde", &quando.data())]),
                botao("Ver o meu plano", &link),
            ],
            fim: "Não pediu esta mudança? Fale com a gente pela Ajuda, dentro da Silvea.",
            leva: Some(&link),
            quem: None,
        })
    }

    /// O e-mail da compra foi corrigido, e este é o certo.
    pub fn do_email_corrigido(&self, casa: &str, url: &str, prova: &str) -> Carta {
        let link = format!("{url}{}", if prova.is_empty() { "/entrar" } else { prova });
        self.monta(&Folha {
            assunto: "Este é o e-mail da sua conta agora",
            previa: "Toque no botão para confirmar que ele é seu.",
            capa: &EMAIL_TROCADO,
            titulo: "Confirme o e-mail novo",
            blocos: &[
                frase("O e-mail da sua conta foi corrigido para este. É com ele que você entra, recebe os recibos e troca a senha se esquecer.", "", ""),
                dados(&[("Onde", casa)]),
                botao("Confirmar e entrar", &link),
            ],
            fim: "Não conhece a Silvea? Alguém escreveu o seu e-mail por engano. Não toque em nada, e nada acontece.",
            leva: None,
            quem: None,
        })
    }

    /// O preço vai subir. Diz quanto, desde quando e o que a clínica pode fazer até lá.
    pub fn do_preco_novo(&self, url: &str, de: i64, para: i64, em: Hora) -> Carta {
        let link = format!("{url}/meu-plano");
        self.monta(&Folha {
            assunto: "A mensalidade da Silvea vai mudar",
            previa: "Nada muda antes do dia que está aqui.",
            capa: &VENCIMENTO,
            titulo: &format!("Muda a partir de {}", em.data()),
            blocos: &[
                frase("Até esse dia você paga o de sempre. Se assina com cartão, o valor novo começa na primeira cobrança depois dele.", "", ""),
                dados(&[("Hoje, por mês", &reais(de)), ("Depois, por mês", &reais(para)), ("A partir de", &em.data())]),
                botao("Ver o meu plano", &link),
            ],
            fim: "Não quer continuar com o valor novo? Em Meu plano você muda de plano ou cancela antes, sem multa.",
            leva: Some(&link),
            quem: None,
        })
    }

    /// A clínica que nasceu e nunca pagou. `em` é o dia em que o endereço fica livre.
    pub fn do_endereco_que_vai(&self, casa: &str, url: &str, em: Hora) -> Carta {
        let link = format!("{url}/entrar");
        self.monta(&Folha {
            assunto: "O endereço da sua clínica vai ser liberado",
            previa: "Falta só o pagamento para ele continuar seu.",
            capa: &FALTA_PAGAR,
            titulo: &format!("Guardamos até {}", em.data()),
            blocos: &[
                frase("A clínica está pronta, e falta o primeiro pagamento. Sem ele, o endereço volta a ficar livre para outra clínica.", "", ""),
                dados(&[("Endereço", casa), ("Guardado até", &em.data())]),
                botao("Entrar e pagar", &link),
            ],
            fim: "Mudou de ideia? Não precisa fazer nada. Nada foi cobrado, e nada será.",
            leva: Some(&link),
            quem: None,
        })
    }

    pub fn do_vencimento(&self, url: &str, vence: Hora) -> Carta {
        let (link, dia) = (format!("{url}/meu-plano"), vence.0.day());
        self.monta(&Folha {
            assunto: &format!("A mensalidade da Silvea vence dia {dia}"),
            previa: "É só um lembrete.",
            capa: &VENCIMENTO,
            titulo: &format!("A mensalidade vence dia {dia}"),
            blocos: &[
                frase("É só um lembrete, para a data não passar no meio da correria.", "", ""),
                dados(&[("Vencimento", &format!("{}, {}", vence.semana(), vence.data()))]),
                botao("Ver a mensalidade", &link),
            ],
            fim: "Já pagou? Então está tudo certo. Este aviso não muda nada no seu acesso.",
            leva: Some(&link),
            quem: None,
        })
    }

    pub fn da_falha(&self, comecou: Hora, o_que: &str) -> Carta {
        let link = self.situacao();
        self.monta(&Folha {
            assunto: "A Silvea está instável agora",
            previa: "Já estamos cuidando.",
            capa: &INSTAVEL,
            titulo: "A Silvea está instável agora",
            blocos: &[
                frase("Algumas telas podem demorar ou não abrir. Já estamos cuidando, e avisamos por aqui quando voltar.", "", ""),
                dados(&[("Começou", &comecou.curta()), ("O que houve", o_que)]),
                botao("Acompanhar", &link),
            ],
            fim: "Se uma tela não confirmou que guardou, confira quando voltar.",
            leva: Some(&link),
            quem: None,
        })
    }

    pub fn da_volta(&self, comecou: Hora, voltou: Hora) -> Carta {
        let link = self.situacao();
        self.monta(&Folha {
            assunto: "A Silvea voltou ao normal",
            previa: "Pode trabalhar como sempre.",
            capa: &DE_VOLTA,
            titulo: "Voltou. Pode trabalhar.",
            blocos: &[
                frase("Está tudo no ar outra vez. Se você fazia algo na hora da falha, confira se ficou guardado.", "", ""),
                dados(&[
                    ("Começou", &comecou.curta()),
                    ("Voltou", &voltou.curta()),
                    ("Durou", &duracao((voltou.0 - comecou.0).whole_minutes())),
                ]),
                botao("Ver o que houve", &link),
            ],
            fim: "Desculpe pelo transtorno.",
            leva: Some(&link),
            quem: None,
        })
    }

    /// `mais` é quantos outros horários da mesma série vêm depois deste.
    pub fn do_marcado(&self, c: &Clinica<'_>, q: Hora, link: Option<&str>, mais: i64) -> Carta {
        let depois = match mais {
            0 => None,
            1 => Some("Mais 1 horário já marcado".to_owned()),
            n => Some(format!("Mais {n} horários já marcados")),
        };
        let antes: Vec<_> = depois.iter().map(|t| ("Depois deste", t.as_str())).collect();
        let mut blocos = vec![folhinha(q, c.nome, false)];
        blocos.extend(c.com_endereco(&antes));
        blocos.extend(link.map(|l| botao("Ver ou mudar o horário", l)));
        self.monta(&Folha {
            assunto: "Seu horário está marcado",
            previa: &format!("{}.", maiuscula(&q.por_extenso())),
            capa: &MARCADA,
            titulo: "Seu horário está marcado",
            blocos: &blocos,
            fim: if link.is_some() {
                "Não vai poder ir? Avise pelo botão, e o horário fica livre para outra pessoa."
            } else {
                SEM_BOTAO
            },
            leva: link,
            quem: Some(&c.quem()),
        })
    }

    pub fn do_lembrete(&self, c: &Clinica<'_>, q: Hora, link: Option<&str>, confirmado: bool) -> Carta {
        let mut blocos = vec![folhinha(q, c.nome, false)];
        blocos.extend(c.com_endereco(&[]));
        let toque = if confirmado { "Ver o horário" } else { "Confirmar que eu vou" };
        blocos.extend(link.map(|l| botao(toque, l)));
        self.monta(&Folha {
            assunto: &format!("Seu horário é amanhã, às {}", q.hora()),
            previa: match (confirmado, link) {
                (true, _) => "Você já confirmou.",
                (_, Some(_)) => "Confirme com um toque.",
                _ => "A clínica espera por você.",
            },
            capa: &LEMBRETE,
            titulo: &format!("É amanhã, às {}", q.hora()),
            blocos: &blocos,
            fim: if link.is_some() { "Não vai poder ir? Pelo mesmo botão você avisa." } else { SEM_BOTAO },
            leva: link,
            quem: Some(&c.quem()),
        })
    }

    pub fn do_remarcado(&self, c: &Clinica<'_>, antes: Hora, q: Hora, link: Option<&str>) -> Carta {
        let mut blocos = vec![folhinha(q, c.nome, false)];
        blocos.extend(c.com_endereco(&[("Antes era", &antes.por_extenso())]));
        blocos.extend(link.map(|l| botao("Ver o horário novo", l)));
        self.monta(&Folha {
            assunto: "Seu horário mudou",
            previa: &format!("Agora é {}.", q.por_extenso()),
            capa: &REMARCADA,
            titulo: "Seu horário mudou",
            blocos: &blocos,
            fim: if link.is_some() {
                "O horário novo não serve? Avise pelo mesmo botão."
            } else {
                "O horário novo não serve? Fale com a clínica."
            },
            leva: link,
            quem: Some(&c.quem()),
        })
    }

    /// Sem `link`, a clínica não deixa marcar pelo celular: quem quiser outro dia fala com ela.
    pub fn do_cancelado(&self, c: &Clinica<'_>, q: Hora, link: Option<&str>) -> Carta {
        let mut blocos = vec![folhinha(q, c.nome, true)];
        blocos.push(frase(
            if link.is_some() {
                "Você não precisa ir. Se ainda quiser ser atendido, escolha outro dia."
            } else {
                "Você não precisa ir. Se ainda quiser ser atendido, peça outro dia à clínica."
            },
            "",
            "",
        ));
        blocos.extend(link.map(|l| botao("Escolher outro horário", l)));
        self.monta(&Folha {
            assunto: "Seu horário foi cancelado",
            previa: &format!("Era {}.", q.por_extenso()),
            capa: &CANCELADA,
            titulo: "Seu horário foi cancelado",
            blocos: &blocos,
            fim: "Ficou alguma dúvida? Fale direto com a clínica.",
            leva: link,
            quem: Some(&c.quem()),
        })
    }

    /// `abre` é o que a pessoa digita para abrir, e até quando. Sem ele, a ficha não tem o que o link pede.
    pub fn do_documento(&self, c: &Clinica<'_>, abre: Option<(&str, &str, Hora)>) -> Carta {
        let mut blocos = vec![frase(
            "",
            c.nome,
            " deixou um documento para você. Por segurança, ele não vem neste e-mail.",
        )];
        if let Some((link, chave, ate)) = abre {
            blocos.push(dados(&[("Para abrir", chave), ("Este link vale até", &ate.curta())]));
            blocos.push(botao("Abrir o documento", link));
        } else {
            blocos.push(frase("Para receber, fale com a clínica.", "", ""));
        }
        self.monta(&Folha {
            assunto: "Tem um documento pronto para você",
            previa: "Por segurança, ele não vem neste e-mail.",
            capa: &DOCUMENTO,
            titulo: "Seu documento está pronto",
            blocos: &blocos,
            fim: if abre.is_some() {
                "Este link é só seu. Não encaminhe a mensagem. Passou do prazo? A clínica manda outro."
            } else {
                "A Silvea nunca pede senha nem dado seu por e-mail."
            },
            leva: abre.map(|a| a.0),
            quem: Some(&c.quem()),
        })
    }

    pub fn do_recibo(&self, c: &Clinica<'_>, valor: &str, formas: &str, dia: Hora, numero: &str) -> Carta {
        self.monta(&Folha {
            assunto: "Seu recibo chegou",
            previa: "O pagamento foi registrado.",
            capa: &RECIBO,
            titulo: "Pagamento recebido. Obrigado.",
            blocos: &[dados(&[
                ("Valor", valor),
                ("Pago com", formas),
                ("Quando", &dia.data()),
                ("Recebido por", c.nome),
                ("Recibo", numero),
            ])],
            fim: "O recibo completo, para guardar ou imprimir, está com a clínica: é só pedir.",
            leva: None,
            quem: Some(&c.quem()),
        })
    }

    fn monta(&self, f: &Folha<'_>) -> Carta {
        let (img, quem) = (format!("{}/correio", seguro(&self.site)), seguro(f.quem.unwrap_or(&self.nome)));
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
            .chain([f.fim, PE, f.quem.unwrap_or(&self.nome)])
            .collect::<Vec<_>>()
            .join("\n\n");
        Carta { assunto: f.assunto.to_owned(), texto: texto + "\n", html }
    }
}

/// `R$ 1.234,50`.
fn reais(centavos: i64) -> String {
    let inteiro = (centavos / 100).to_string();
    let partes: Vec<&str> =
        inteiro.as_bytes().rchunks(3).rev().filter_map(|p| std::str::from_utf8(p).ok()).collect();
    format!("R$ {},{:02}", partes.join("."), centavos % 100)
}

fn duracao(minutos: i64) -> String {
    let um = |n: i64, nome: &str| format!("{n} {nome}{}", if n == 1 { "" } else { "s" });
    match (minutos / 60, minutos % 60) {
        (0, m) => um(m.max(1), "minuto"),
        (h, 0) => um(h, "hora"),
        (h, m) => format!("{} e {}", um(h, "hora"), um(m, "minuto")),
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
    /// Em nome de quem a carta vai, quando não é da própria Silvea.
    quem: Option<&'a str>,
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use time::macros::datetime;

    const URL: &str = "https://horta.silvea.exemplo";
    const LINK: &str = "https://horta.silvea.exemplo/entrar#nova=abc";
    const CASA: &str = "horta.silvea.exemplo";
    const PARA: &str = "https://horta.silvea.exemplo/#cartas=abc";
    const Q: Hora = Hora(datetime!(2027-01-14 15:30));
    const ANTES: Hora = Hora(datetime!(2027-01-12 09:00));

    fn silvea() -> Silvea {
        Silvea { site: "https://silvea.exemplo".into(), nome: "silvea.exemplo".into() }
    }
    fn da_equipe() -> Vec<Carta> {
        let s = silvea();
        vec![
            s.da_senha(CASA, LINK),
            s.do_codigo(CASA, "004217"),
            s.do_teste("30/12/2026, 09:14", Some("avisos@silvea.exemplo")),
            s.da_abertura(CASA, URL, ""),
            s.da_abertura(CASA, URL, "/#prova=abc"),
            s.do_que_falta(CASA, URL, "/#prova=abc", false),
            s.do_que_falta(CASA, URL, "", true),
            s.da_chegada(1, URL, "precos", "/#prova=abc", PARA),
            s.da_chegada(1, URL, "atender", "", PARA),
            s.da_chegada(1, URL, "pronto", "", PARA),
            s.da_chegada(3, URL, "marcar", "", PARA),
            s.da_chegada(7, URL, "pronto", "", PARA),
            s.da_chegada(30, URL, "pronto", "", PARA),
            s.do_endereco(CASA, URL),
            s.da_equipe(CASA, URL),
            s.da_senha_trocada(CASA, URL, Q),
            s.da_prova_que_espera(CASA, URL, Q, Q),
            s.das_tentativas(CASA, URL, Q, false),
            s.das_tentativas(CASA, URL, Q, true),
            s.do_email_trocado(CASA, Q, "m***@horta.exemplo"),
            s.do_aparelho(CASA, URL, Q, "Chrome no Windows"),
            s.dos_dois_passos(CASA, Q),
            s.do_um_passo(CASA, URL, Q),
            s.do_convite(LINK, Q, 1),
            s.do_convite(LINK, Q, 5),
            s.da_ajuda(URL, 12, Q),
            s.do_plano(URL, "Essencial", "Completo", Q),
            s.do_vencimento(URL, Q),
            s.do_email_corrigido(CASA, URL, "/#prova=abc"),
            s.do_email_corrigido(CASA, URL, ""),
            s.do_preco_novo(URL, 10_000, 1_234_567, Q),
            s.do_endereco_que_vai(CASA, URL, Q),
            s.da_falha(ANTES, "A agenda demora a abrir"),
            s.da_volta(ANTES, Q),
        ]
    }
    fn do_paciente(c: &Clinica<'_>) -> Vec<Carta> {
        let (s, l) = (silvea(), Some(LINK));
        vec![
            s.do_marcado(c, Q, l, 0),
            s.do_marcado(c, Q, None, 3),
            s.do_lembrete(c, Q, l, false),
            s.do_lembrete(c, Q, l, true),
            s.do_lembrete(c, Q, None, false),
            s.do_remarcado(c, ANTES, Q, l),
            s.do_remarcado(c, ANTES, Q, None),
            s.do_cancelado(c, Q, l),
            s.do_cancelado(c, Q, None),
            s.do_documento(c, Some((LINK, "a data de nascimento", Q))),
            s.do_documento(c, None),
            s.do_recibo(c, "R$ 180,00", "Pix e Dinheiro", Q, "2027/00012"),
        ]
    }
    const HORTA: Clinica<'_> =
        Clinica { nome: "Clínica Horta", endereco: Some("Rua das Flores, 120, Centro") };
    fn todas() -> Vec<Carta> {
        da_equipe().into_iter().chain(do_paciente(&HORTA)).collect()
    }
    /// Tudo que está em `atributo="..."`.
    fn valores<'a>(html: &'a str, atributo: &str) -> Vec<&'a str> {
        html.split(&format!(" {atributo}=\"")).skip(1).map(|t| t.split('"').next().unwrap()).collect()
    }

    #[test]
    fn a_carta_diz_so_o_necessario() {
        let s = silvea();
        let (c, k) = (s.da_senha(CASA, LINK), s.do_codigo(CASA, "004217"));
        assert!(c.texto.contains(&format!("{LINK}\n")), "{}", c.texto);
        assert!(!c.assunto.contains("abc") && c.texto.contains("30 minutos"));
        assert!(k.assunto.starts_with("004217 ") && k.texto.contains("15 minutos"));
        assert!(k.html.contains(">004217</span>"), "o código é texto, inteiro, para copiar de uma vez");
        for c in todas() {
            for t in [&c.assunto, &c.texto, &c.html] {
                assert!(!t.contains(['\u{2014}', '\u{2013}']), "{t}");
            }
            assert!(c.assunto.chars().count() <= 48, "o celular corta o assunto: {}", c.assunto);
        }
        // A clínica só aparece para o paciente, que já a conhece.
        assert!(da_equipe().iter().all(|c| !c.texto.contains("em nome de")));
        for c in do_paciente(&HORTA) {
            assert!(
                !c.assunto.contains("Horta") && c.texto.contains("em nome de Clínica Horta"),
                "{}",
                c.texto
            );
        }
    }

    #[test]
    fn dia_hora_e_quanto_durou_saem_como_se_fala() {
        let s = silvea();
        let m = s.do_marcado(&HORTA, Q, None, 1).texto;
        assert!(m.contains("Quinta, 14 de janeiro, às 15:30\nClínica Horta"), "{m}");
        assert!(m.contains("Depois deste: Mais 1 horário já marcado"), "{m}");
        assert!(m.contains("Endereço: Rua das Flores, 120, Centro"), "{m}");
        assert!(
            !s.do_marcado(&Clinica { nome: "Horta", endereco: None }, Q, None, 0).texto.contains("Endereço")
        );
        let r = s.do_remarcado(&HORTA, ANTES, Q, None).texto;
        assert!(r.contains("Antes era: terça, 12 de janeiro, às 09:00"), "{r}");
        assert!(s.do_cancelado(&HORTA, Q, None).texto.contains("Era: Quinta, 14 de janeiro"));
        assert_eq!(s.do_lembrete(&HORTA, Q, None, false).assunto, "Seu horário é amanhã, às 15:30");
        assert!(s.do_convite(LINK, Q, 1).texto.contains("vale até 14/01/2027 e serve uma vez"));
        for (n, t) in [
            (0, "1 minuto"),
            (1, "1 minuto"),
            (59, "59 minutos"),
            (60, "1 hora"),
            (125, "2 horas e 5 minutos"),
        ] {
            assert_eq!(duracao(n), t);
        }
    }

    #[test]
    fn o_preco_novo_diz_quanto_e_desde_quando() {
        let t = silvea().do_preco_novo(URL, 10_000, 1_234_567, Q).texto;
        assert!(t.contains("Hoje, por mês: R$ 100,00"), "{t}");
        assert!(t.contains("Depois, por mês: R$ 12.345,67"), "{t}");
        assert!(t.contains("A partir de: 14/01/2027"), "{t}");
        let t = silvea().do_email_corrigido(CASA, URL, "/#prova=abc").texto;
        assert!(t.contains(&format!("{URL}/#prova=abc")), "{t}");
    }

    #[test]
    fn nada_que_vem_de_fora_vira_pagina() {
        let mal = "\"><b onclick='x'>&";
        let certo = "&quot;&gt;&lt;b onclick=&#39;x&#39;&gt;&amp;";
        let s = silvea();
        let torta = Clinica { nome: mal, endereco: Some(mal) };
        let mut l = vec![
            s.da_senha(mal, mal),
            s.do_codigo(mal, mal),
            s.do_teste(mal, Some(mal)),
            s.da_abertura(mal, mal, mal),
            s.do_que_falta(mal, mal, mal, false),
            s.da_chegada(3, mal, "marcar", "", mal),
            s.do_endereco(mal, mal),
            s.da_equipe(mal, mal),
            s.da_senha_trocada(mal, mal, Q),
            s.da_prova_que_espera(mal, mal, Q, Q),
            s.das_tentativas(mal, mal, Q, false),
            s.do_email_trocado(mal, Q, mal),
            s.do_aparelho(mal, mal, Q, mal),
            s.dos_dois_passos(mal, Q),
            s.do_um_passo(mal, mal, Q),
            s.do_convite(mal, Q, 1),
            s.da_ajuda(mal, 1, Q),
            s.do_plano(mal, mal, mal, Q),
            s.do_vencimento(mal, Q),
            s.da_falha(Q, mal),
            s.do_documento(&torta, Some((mal, mal, Q))),
            s.do_recibo(&torta, mal, mal, Q, mal),
        ];
        l.extend(do_paciente(&torta));
        for c in l {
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

    #[test]
    fn o_pe_conta_que_o_botao_tambem_confirma_o_email() {
        let s = silvea();
        for ultima in [false, true] {
            let confirma = |prova| {
                let c = s.do_que_falta(CASA, URL, prova, ultima);
                assert_eq!(c.texto.contains("última mensagem"), ultima, "{}", c.texto);
                [c.texto, c.html].map(|t| t.contains("o seu e-mail também fica confirmado"))
            };
            assert_eq!(confirma("/#prova=abc"), [true; 2], "última: {ultima}");
            assert_eq!(confirma(""), [false; 2], "já confirmou, última: {ultima}");
        }
    }

    /// Cada carta cai no passo em que a clínica parou, e todas têm a saída.
    #[test]
    fn a_carta_da_chegada_cai_no_passo_certo() {
        let s = silvea();
        let c = |dia, passo, prova| s.da_chegada(dia, URL, passo, prova, PARA);
        for (id, nome, onde) in PASSOS {
            for dia in [1, 3] {
                let t = c(dia, id, "").texto;
                assert!(t.contains(nome) && t.contains(&format!("{URL}{onde}\n")), "{t}");
            }
        }
        assert!(c(1, "precos", "/#prova=abc").texto.contains(&format!("{URL}/comecar/precos#prova=abc")));
        assert!(c(1, "atender", "").texto.contains("/ensaio"));
        for ja in ["ensaiou", "receber", "pronto"] {
            assert!(!c(1, ja, "").texto.to_lowercase().contains("ensai"), "{ja}: já ensaiou ou já atendeu");
        }
        assert!(c(30, "pronto", "").texto.contains("última carta"));
        for dia in [1, 3, 7, 30] {
            let t = c(dia, "pronto", "").texto;
            assert!(t.contains(&format!("Não quero mais estas dicas:\n{PARA}")), "{t}");
        }
    }

    /// Quem já montou a clínica não pode achar que vai começar de novo, nem que já pagou.
    #[test]
    fn a_capa_combina_com_o_momento() {
        let s = silvea();
        let capa = |c: Carta| {
            let i =
                c.html.split("/correio/").find(|t| !t.starts_with("gota") && !t.starts_with('<')).unwrap();
            i.split('"').next().unwrap().to_owned()
        };
        assert_eq!(capa(s.do_que_falta(CASA, URL, "", false)), "falta-pagar.jpg");
        assert_eq!(capa(s.do_endereco(CASA, URL)), "endereco.jpg");
        assert_eq!(capa(s.da_abertura(CASA, URL, "")), "boas-vindas.jpg");
        assert_eq!(capa(s.do_convite(LINK, Q, 1)), "abrir.jpg");
    }

    /// O Outlook do Windows ignora o espaço de dentro de um link: sem a célula, o botão vira uma tarja rente à letra.
    #[test]
    fn o_botao_tem_corpo_tambem_no_outlook() {
        let mut botoes = 0;
        for c in todas() {
            for (i, _) in c.html.match_indices("class=\"bt\"") {
                let antes = &c.html[..i];
                let celula = &antes[antes.rfind("<td").unwrap()..];
                for pede in ["bgcolor=\"#F9B52B\"", "mso-padding-alt:15px 28px", "border-radius:11px"] {
                    assert!(celula.contains(pede), "falta {pede} em: {celula}");
                }
                botoes += 1;
            }
        }
        assert!(botoes > 0);
    }

    /// Sem rastreio: a mesma imagem para todos, da Silvea, e só se abre o endereço da clínica ou o da própria Silvea.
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
            for l in valores(&c.html, "href") {
                let nosso = l == URL
                    || [URL, "https://silvea.exemplo"].iter().any(|u| l.starts_with(&format!("{u}/")));
                assert!(nosso, "endereço de terceiros: {l}");
            }
            // Script, letra de fora e formulário: ou não abrem, ou jogam a carta no lixo.
            for nao in ["<script", "<link", "<form", "@import", "url(", "http-equiv"] {
                assert!(!c.html.contains(nao), "{nao}");
            }
            // Acima disto o Gmail corta a mensagem no meio.
            assert!(c.html.len() < 40 * 1024, "{}", c.html.len());
        }
    }
}
