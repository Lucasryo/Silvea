//! Os relatórios que existem. Cada um é uma consulta, as colunas dela, quem pode ver e o que os números querem
//! dizer. Relatório novo é um item novo aqui: tela, planilha e papel saem sozinhos.
//!
//! Toda consulta enxerga `p`: `fuso`, `de`, `ate`, `prof` (vazio é todo mundo), `i_de` e `i_ate` (instantes, o
//! segundo fica de fora). Devolve as colunas na ordem, e a rota junta cada linha num vetor.

use nucleo::Permissao::{self, *};

use crate::forma::{
    Coluna,
    Tipo::{self, *},
    Total::{self, *},
};

pub struct Modelo {
    pub id: &'static str,
    pub grupo: &'static str,
    pub nome: &'static str,
    pub diz: &'static str,
    /// Precisa de todas.
    pub pede: &'static [Permissao],
    pub por_profissional: bool,
    /// Traz nome de paciente: baixar o arquivo entra no histórico.
    pub tem_paciente: bool,
    pub colunas: &'static [Coluna],
    pub sql: &'static str,
    pub definicoes: &'static [&'static str],
}

pub const fn c(nome: &'static str, tipo: Tipo, total: Total) -> Coluna {
    Coluna { nome, tipo, total }
}

/// A forma de pagamento como se fala. Nula fica nula.
macro_rules! forma {
    () => {
        "case l.forma when 'pix' then 'Pix' when 'credito' then 'Cartão de crédito' when 'debito' then 'Cartão de débito' \
           when 'dinheiro' then 'Dinheiro' when 'boleto' then 'Boleto' when 'convenio' then 'Convênio' \
           when 'transferencia' then 'Transferência' end"
    };
}

/// CPF com pontuação. Nulo fica nulo.
macro_rules! cpf {
    ($c:literal) => {
        concat!("regexp_replace(", $c, ", '(...)(...)(...)(..)', '\\1.\\2.\\3-\\4')")
    };
}

/// Número inteiro ou a frase: conta que falta uma parte não vira zero.
macro_rules! sem_dado {
    ($e:literal) => {
        concat!("coalesce(to_jsonb(round(", $e, ")::bigint), '\"sem dado\"')")
    };
}

/// `$1` a `$6` entram com tipo aqui, então a consulta usa só o que precisa. Um a mais que o limite diz se cortou.
macro_rules! consulta {
    ($($sql:tt)+) => {
        com_fim!("select to_jsonb(array(select value from jsonb_each(to_jsonb(r)) order by key)) from r limit $7"; $($sql)+)
    };
}
/// As mesmas linhas, `r`, com outro final.
macro_rules! com_fim {
    ($fim:literal; $($sql:tt)+) => {
        concat!(
            "with p as (select $1::text as fuso, $2::date as de, $3::date as ate, $4::uuid as prof, \
               $5::timestamptz as i_de, $6::timestamptz as i_ate), r as (",
            $($sql)+,
            ") ",
            $fim
        )
    };
}

pub(crate) use {com_fim, consulta, forma};

const SITUACAO: &str =
    "Falta e cancelamento contam o que está registrado agora. O que foi desfeito não entra.";

pub const MODELOS: &[Modelo] = &[
    Modelo {
        id: "atendimentos",
        grupo: "Agenda",
        nome: "Atendimentos por profissional",
        diz: "Marcados, atendidos, faltas e quanto a agenda encheu.",
        pede: &[VerIndicadores],
        por_profissional: true,
        tem_paciente: false,
        colunas: &[
            c("Profissional", Texto, Nada),
            c("Marcados", Numero, Soma),
            c("Atendidos", Numero, Soma),
            c("Faltas", Numero, Soma),
            c("Falta", Porcento, Por(3, 1)),
            c("Cancelados", Numero, Soma),
            c("Encaixes", Numero, Soma),
            c("Primeira vez", Numero, Soma),
            c("Horas marcadas, em minutos", Minutos, Soma),
            c("Horas abertas, em minutos", Minutos, Soma),
            c("Agenda ocupada", Porcento, Por(8, 9)),
        ],
        sql: consulta!(
            "select f.nome as a, coalesce(x.marcados, 0) as b, coalesce(x.atendidos, 0) as c, coalesce(x.faltas, 0) as d, \
               round(10000.0 * x.faltas / nullif(x.marcados, 0))::bigint as e, coalesce(x.cancelados, 0) as f, \
               coalesce(x.encaixes, 0) as g, coalesce(x.primeira, 0) as h, coalesce(g.marcados, 0) as i, \
               coalesce(g.abertos, 0) as j, round(10000.0 * g.marcados / nullif(g.abertos, 0))::bigint as k \
             from p cross join profissionais f \
             left join (select c.profissional_id, count(*) filter (where c.situacao <> 'cancelado') as marcados, \
                 count(*) filter (where c.situacao = 'finalizado') as atendidos, \
                 count(*) filter (where c.situacao = 'faltou') as faltas, \
                 count(*) filter (where c.situacao = 'cancelado' and not c.pelo_atendimento) as cancelados, \
                 count(*) filter (where c.encaixe and c.situacao <> 'cancelado') as encaixes, \
                 count(*) filter (where c.situacao = 'finalizado' and not exists (select 1 from compromissos a \
                   where a.paciente_id = c.paciente_id and a.situacao = 'finalizado' and a.inicio < c.inicio)) as primeira \
               from p join compromissos c on c.inicio >= p.i_de and c.inicio < p.i_ate group by 1) x on x.profissional_id = f.id \
             left join (select m.profissional_id, sum(m.abertos)::bigint as abertos, sum(m.marcados)::bigint as marcados \
               from ",
            nucleo::horas_da_agenda!(),
            " m group by 1) g on g.profissional_id = f.id \
             where (p.prof is null or f.id = p.prof) and (x.marcados > 0 or x.cancelados > 0 or g.abertos > 0) \
             order by f.ordem, f.nome, f.id"
        ),
        definicoes: &[
            "Marcados: tudo que ocupou a agenda, menos os cancelados. Encaixe e falta contam.",
            "Falta: faltas divididas pelos marcados.",
            "Agenda ocupada: tempo marcado, sem cancelados nem faltas, dividido pelo tempo aberto, que é o expediente menos folga, bloqueio e feriado. Encaixe pode passar de 100%. É a mesma conta da Direção.",
            "As horas e a agenda ocupada contam só os dias em que a pessoa abriu a agenda, e param em ontem quando o período passa por hoje: o dia de hoje ainda não acabou.",
            "Primeira vez: pacientes sem nenhum atendimento finalizado antes.",
        ],
    },
    Modelo {
        id: "tipos",
        grupo: "Agenda",
        nome: "Atendimentos por tipo",
        diz: "Consulta, retorno, procedimento: o que enche a agenda e quanto demora de verdade.",
        pede: &[VerIndicadores],
        por_profissional: true,
        tem_paciente: false,
        colunas: &[
            c("Tipo", Texto, Nada),
            c("Marcados", Numero, Soma),
            c("Atendidos", Numero, Soma),
            c("Faltas", Numero, Soma),
            c("Tempo previsto", Minutos, Nada),
            c("Tempo real", Minutos, Nada),
        ],
        sql: consulta!(
            "select t.nome as a, count(*) filter (where c.situacao <> 'cancelado') as b, \
               count(*) filter (where c.situacao = 'finalizado') as c, count(*) filter (where c.situacao = 'faltou') as d, \
               round(avg(extract(epoch from c.fim - c.inicio) / 60) filter (where c.situacao = 'finalizado'))::bigint as e, \
               round(percentile_cont(0.5) within group (order by extract(epoch from c.terminou_em - c.comecou_em) / 60) \
                 filter (where c.situacao = 'finalizado' and c.terminou_em > c.comecou_em))::bigint as f \
             from p join compromissos c on c.inicio >= p.i_de and c.inicio < p.i_ate and (p.prof is null or c.profissional_id = p.prof) \
             join tipos_atendimento t on t.id = c.tipo_id group by t.id, t.nome order by 2 desc, 1"
        ),
        definicoes: &[
            "Tempo real: a metade dos atendimentos durou menos que isto. Um que ficou aberto por esquecimento não estraga a conta.",
            SITUACAO,
        ],
    },
    Modelo {
        id: "faltas",
        grupo: "Agenda",
        nome: "Quem faltou",
        diz: "Para ligar, entender e remarcar.",
        pede: &[VerAgenda, VerFichaPaciente],
        por_profissional: true,
        tem_paciente: true,
        colunas: &[
            c("Quando", Hora, Nada),
            c("Paciente", Texto, Nada),
            c("Telefone", Texto, Nada),
            c("Profissional", Texto, Nada),
            c("Tipo", Texto, Nada),
            c("Motivo", Texto, Nada),
            c("Faltas em um ano", Numero, Nada),
            c("Já remarcou", Texto, Nada),
        ],
        sql: consulta!(
            "select to_char(c.inicio at time zone p.fuso, 'DD/MM/YYYY HH24:MI') as a, coalesce(x.nome_social, x.nome) as b, \
               x.telefone as c, f.curto as d, t.nome as e, c.motivo as f, \
               (select count(*) from compromissos y where y.paciente_id = c.paciente_id and y.situacao = 'faltou' \
                  and y.inicio > c.inicio - interval '1 year' and y.inicio <= c.inicio) as g, \
               case when exists (select 1 from compromissos y where y.paciente_id = c.paciente_id and y.inicio > c.inicio \
                  and y.situacao not in ('cancelado','faltou')) then 'Sim' else 'Não' end as h \
             from p join compromissos c on c.inicio >= p.i_de and c.inicio < p.i_ate and c.situacao = 'faltou' \
               and (p.prof is null or c.profissional_id = p.prof) \
             join pacientes x on x.id = c.paciente_id join profissionais f on f.id = c.profissional_id \
             join tipos_atendimento t on t.id = c.tipo_id order by c.inicio desc, c.id"
        ),
        definicoes: &["Já remarcou: tem outro horário depois da falta, que não foi cancelado nem perdido."],
    },
    Modelo {
        id: "cancelamentos",
        grupo: "Agenda",
        nome: "Por que cancelaram",
        diz: "Os motivos, do mais comum ao mais raro.",
        pede: &[VerIndicadores],
        por_profissional: true,
        tem_paciente: false,
        colunas: &[
            c("Motivo", Texto, Nada),
            c("Cancelados", Numero, Soma),
            c("Pacientes", Numero, Nada),
            c("Voltaram a marcar", Numero, Soma),
        ],
        sql: consulta!(
            "select coalesce(nullif(trim(c.motivo), ''), 'Sem motivo escrito') as a, count(*) as b, \
               count(distinct c.paciente_id) as c, count(*) filter (where exists (select 1 from compromissos y \
                 where y.paciente_id = c.paciente_id and y.inicio > c.inicio and y.situacao not in ('cancelado','faltou'))) as d \
             from p join compromissos c on c.inicio >= p.i_de and c.inicio < p.i_ate and c.situacao = 'cancelado' and not c.pelo_atendimento \
               and (p.prof is null or c.profissional_id = p.prof) group by 1 order by 2 desc, 1"
        ),
        definicoes: &["O período é o do horário cancelado, não o do dia em que cancelaram."],
    },
    Modelo {
        id: "espera",
        grupo: "Agenda",
        nome: "Tempo de espera",
        diz: "Da chegada até entrar, por hora do dia.",
        pede: &[VerIndicadores],
        por_profissional: true,
        tem_paciente: false,
        colunas: &[
            c("Hora", Texto, Nada),
            c("Atendidos", Numero, Soma),
            c("Espera comum", Minutos, Nada),
            c("Um em cada dez esperou mais que", Minutos, Nada),
            c("Começou depois da hora", Numero, Soma),
            c("Atraso", Porcento, Por(4, 1)),
        ],
        sql: consulta!(
            "select to_char(c.inicio at time zone p.fuso, 'HH24') || 'h' as a, count(*) as b, \
               round(percentile_cont(0.5) within group (order by extract(epoch from c.comecou_em - c.chegou_em) / 60))::bigint as c, \
               round(percentile_cont(0.9) within group (order by extract(epoch from c.comecou_em - c.chegou_em) / 60))::bigint as d, \
               count(*) filter (where c.comecou_em > c.inicio + interval '10 minutes') as e, \
               round(10000.0 * count(*) filter (where c.comecou_em > c.inicio + interval '10 minutes') / count(*))::bigint as f \
             from p join compromissos c on c.inicio >= p.i_de and c.inicio < p.i_ate and c.comecou_em >= c.chegou_em \
               and c.situacao in ('atendimento','finalizado') and (p.prof is null or c.profissional_id = p.prof) \
             group by 1 order by 1"
        ),
        definicoes: &[
            "Espera comum: metade das pessoas esperou menos que isto.",
            "Começou depois da hora: mais de 10 minutos depois do horário marcado.",
        ],
    },
    Modelo {
        id: "recebido",
        grupo: "Dinheiro",
        nome: "Recebido por forma",
        diz: "Pix, cartão, dinheiro e convênio, com a taxa de cada um.",
        pede: &[VerFinanceiro],
        por_profissional: false,
        tem_paciente: false,
        colunas: &[
            c("Forma", Texto, Nada),
            c("Pagamentos", Numero, Soma),
            c("Recebido", Dinheiro, Soma),
            c("Taxas", Dinheiro, Soma),
            c("Ficou", Dinheiro, Soma),
            c("Descontos", Dinheiro, Soma),
        ],
        sql: consulta!(
            "select coalesce(",
            forma!(),
            ", 'Sem forma') as a, \
               count(*) as b, sum(l.valor)::bigint as c, sum(l.taxa)::bigint as d, sum(l.valor - l.taxa)::bigint as e, \
               coalesce(sum(l.desconto) filter (where l.convenio_id is null), 0)::bigint as f \
             from p join lancamentos l on l.dia between p.de and p.ate and l.tipo = 'entrada' and l.situacao = 'confirmado' \
             group by 1 order by 3 desc, 1"
        ),
        definicoes: &[
            "Conta no dia em que o dinheiro foi confirmado. Estornado não entra.",
            "Descontos: o que se tirou da conta do paciente antes de receber. Recebido já vem sem ele.",
        ],
    },
    Modelo {
        id: "movimento",
        grupo: "Dinheiro",
        nome: "Entradas e saídas, uma a uma",
        diz: "Tudo que foi confirmado, com quem confirmou.",
        pede: &[VerFinanceiro],
        por_profissional: false,
        tem_paciente: true,
        colunas: &[
            c("Dia", Dia, Nada),
            c("Entrada ou saída", Texto, Nada),
            c("Descrição", Texto, Nada),
            c("Paciente", Texto, Nada),
            c("Forma", Texto, Nada),
            c("Entrou", Dinheiro, Soma),
            c("Saiu", Dinheiro, Soma),
            c("Taxa", Dinheiro, Soma),
            c("Quem confirmou", Texto, Nada),
        ],
        sql: consulta!(
            "select l.dia as a, case l.tipo when 'entrada' then 'Entrada' else 'Saída' end as b, l.descricao as c, \
               coalesce(x.nome_social, x.nome) as d, ",
            forma!(),
            " as e, case when l.tipo = 'entrada' then l.valor end as f, \
               case when l.tipo = 'saida' then l.valor end as g, l.taxa as h, coalesce(u.nome, case when l.pelo_banco then 'O banco' end) as i \
             from p join lancamentos l on l.dia between p.de and p.ate and l.situacao = 'confirmado' \
             left join pacientes x on x.id = l.paciente_id left join usuarios u on u.id = l.confirmado_por \
             order by l.dia, l.confirmado_em, l.id"
        ),
        definicoes: &["Conta no dia em que foi confirmado, na hora da clínica."],
    },
    Modelo {
        id: "saidas",
        grupo: "Dinheiro",
        nome: "Para onde foi o dinheiro",
        diz: "As saídas por categoria.",
        pede: &[VerFinanceiro],
        por_profissional: false,
        tem_paciente: false,
        colunas: &[
            c("Categoria", Texto, Nada),
            c("Quantas", Numero, Soma),
            c("Saiu", Dinheiro, Soma),
            c("Ainda vai sair", Dinheiro, Soma),
        ],
        sql: consulta!(
            "select upper(left(l.categoria, 1)) || substr(l.categoria, 2) as a, count(*) as b, \
               coalesce(sum(l.valor) filter (where l.situacao = 'confirmado'), 0)::bigint as c, \
               coalesce(sum(l.valor) filter (where l.situacao = 'previsto'), 0)::bigint as d \
             from p join lancamentos l on l.dia between p.de and p.ate and l.tipo = 'saida' and l.situacao <> 'cancelado' \
             group by 1 order by 3 desc, 4 desc, 1"
        ),
        definicoes: &["Ainda vai sair: vence no período e ninguém confirmou o pagamento."],
    },
    Modelo {
        id: "a_receber",
        grupo: "Dinheiro",
        nome: "O que falta receber",
        diz: "Cada conta aberta, com os dias de atraso.",
        pede: &[VerFinanceiro],
        por_profissional: false,
        tem_paciente: true,
        colunas: &[
            c("Vencimento", Dia, Nada),
            c("Paciente", Texto, Nada),
            c("Telefone", Texto, Nada),
            c("Descrição", Texto, Nada),
            c("Parcela", Texto, Nada),
            c("Valor", Dinheiro, Soma),
            c("Dias de atraso", Numero, Nada),
        ],
        sql: consulta!(
            "select l.vence_em as a, coalesce(x.nome_social, x.nome) as b, x.telefone as c, l.descricao as d, \
               l.parcela || ' de ' || l.parcelas as e, l.valor as f, \
               greatest(0, (now() at time zone p.fuso)::date - l.vence_em)::bigint as g \
             from p join lancamentos l on l.dia between p.de and p.ate and l.tipo = 'entrada' and l.situacao = 'previsto' \
             left join pacientes x on x.id = l.paciente_id order by l.vence_em, l.id"
        ),
        definicoes: &["O período é o do vencimento. Para ver tudo que já venceu, comece alguns meses atrás."],
    },
    Modelo {
        id: "devolucoes",
        grupo: "Dinheiro",
        nome: "Devoluções",
        diz: "Dinheiro que voltou para quem tinha pago, no dia em que saiu.",
        pede: &[VerFinanceiro],
        por_profissional: false,
        tem_paciente: true,
        colunas: &[
            c("Dia", Dia, Nada),
            c("Descrição", Texto, Nada),
            c("Paciente", Texto, Nada),
            c("Valor", Dinheiro, Soma),
            c("Pago em", Dia, Nada),
            c("Quem devolveu", Texto, Nada),
        ],
        sql: consulta!(
            "select l.dia as a, l.descricao as b, coalesce(x.nome_social, x.nome) as c, l.valor as d, o.dia as e, u.nome as f \
             from p join lancamentos l on l.dia between p.de and p.ate and l.tipo = 'saida' and l.situacao = 'confirmado' \
               and (l.estorno_de is not null or l.categoria = 'devolucoes') \
             left join lancamentos o on o.id = l.estorno_de left join pacientes x on x.id = l.paciente_id \
             left join usuarios u on u.id = l.confirmado_por order by l.dia desc, l.id"
        ),
        definicoes: &["Pagamento cancelado e conta da clínica cancelada estão em Cancelados no caixa."],
    },
    Modelo {
        id: "estornos",
        grupo: "Dinheiro",
        nome: "Cancelados no caixa",
        diz: "Dinheiro que tinha entrado ou saído e foi cancelado, com quem e por quê.",
        pede: &[VerFinanceiro],
        por_profissional: false,
        tem_paciente: true,
        colunas: &[
            c("Quando", Hora, Nada),
            c("Descrição", Texto, Nada),
            c("Paciente", Texto, Nada),
            c("Valor", Dinheiro, Soma),
            c("Era do dia", Dia, Nada),
            c("Motivo", Texto, Nada),
            c("Quem cancelou", Texto, Nada),
        ],
        sql: consulta!(
            "select to_char(l.cancelado_em at time zone p.fuso, 'DD/MM/YYYY HH24:MI') as a, l.descricao as b, \
               coalesce(x.nome_social, x.nome) as c, case l.tipo when 'entrada' then l.valor else -l.valor end as d, \
               l.dia as e, l.cancelado_motivo as f, u.nome as g \
             from p join lancamentos l on l.cancelado_em >= p.i_de and l.cancelado_em < p.i_ate and l.confirmado_em is not null \
             left join pacientes x on x.id = l.paciente_id left join usuarios u on u.id = l.cancelado_por \
             order by l.cancelado_em desc, l.id"
        ),
        definicoes: &["Saída cancelada aparece com sinal de menos: o dinheiro voltou para a clínica."],
    },
    Modelo {
        id: "producao",
        grupo: "Dinheiro",
        nome: "Produção por profissional",
        diz: "O que cada pessoa fez, quanto vale e quanto já entrou.",
        pede: &[VerFinanceiro],
        por_profissional: true,
        tem_paciente: false,
        colunas: &[
            c("Profissional", Texto, Nada),
            c("Procedimento", Texto, Nada),
            c("Quantos", Numero, Soma),
            c("Atendido", Dinheiro, Soma),
            c("Já entrou", Dinheiro, Soma),
            c("Aguarda", Dinheiro, Soma),
            c("Convênio negou (glosa)", Dinheiro, Soma),
        ],
        sql: consulta!(
            "select f.nome as a, q.nome as b, count(distinct coalesce(d.parte_de, d.id)) as c, sum(d.valor)::bigint as d, \
               coalesce(sum(d.valor - greatest(coalesce(z.abatido, d.abatido), g.falta)) filter (where d.situacao = 'recebido'), 0)::bigint as e, \
               coalesce(sum(d.valor - d.abatido) filter (where d.situacao = 'aguarda' and d.devolvida_em is null), 0)::bigint as f, \
               coalesce(sum(case d.situacao when 'recebido' then g.falta when 'glosa' then d.valor - d.abatido else 0 end), 0)::bigint as g \
             from p join producao d on d.dia between p.de and p.ate and d.situacao <> 'cancelado' \
               and (p.prof is null or d.profissional_id = p.prof) \
             left join lateral (select least(d.valor, coalesce(sum(x.valor - x.recuperado), 0))::bigint as falta from glosas x \
                 where x.producao_id = d.id and x.situacao <> 'cancelada') g on true \
             left join voltou_depois_do_repasse() z on z.producao_id = d.id \
             join profissionais f on f.id = d.profissional_id join procedimentos q on q.id = d.procedimento_id \
             group by f.id, f.ordem, f.nome, q.nome order by f.ordem, f.nome, 4 desc, 2"
        ),
        definicoes: &[
            "O período é o do dia do atendimento, mesmo que o dinheiro entre depois.",
            "Atendido é o preço cheio. Já entrou e Aguarda são sem o desconto e sem o que foi devolvido.",
            "O que o convênio negou (glosa) tem coluna própria, e não conta em Já entrou.",
        ],
    },
    Modelo {
        id: "margem",
        grupo: "Dinheiro",
        nome: "Margem por procedimento",
        diz: "O que cada um deixa, depois de material, taxa e repasse.",
        pede: &[VerFinanceiro],
        por_profissional: true,
        tem_paciente: false,
        colunas: &[
            c("Procedimento", Texto, Nada),
            c("Quantos", Numero, Soma),
            c("Preço", Dinheiro, Nada),
            c("Material", Dinheiro, Nada),
            c("Taxa", Dinheiro, Nada),
            c("Repasse", Dinheiro, Nada),
            c("Sobra", Dinheiro, Nada),
            c("Margem", Porcento, Nada),
            c("Sala, em minutos", Minutos, Nada),
            c("Sobra por hora", Dinheiro, Nada),
        ],
        // Cada valor é a média por atendimento. A sobra sai das somas e se arredonda uma vez só.
        sql: consulta!(
            "select x.nome as a, x.n::bigint as b, round(x.preco / x.n)::bigint as c, ",
            sem_dado!("x.material / x.n"),
            " as d, \
               round(x.taxa / x.n)::bigint as e, ",
            sem_dado!("x.repasse / x.n"),
            " as f, ",
            sem_dado!("x.sobra / x.n"),
            " as g, \
               ",
            sem_dado!("10000 * x.sobra / nullif(x.preco, 0)"),
            " as h, ",
            sem_dado!("x.minutos"),
            " as i, \
               ",
            sem_dado!("x.sobra / x.n * 60 / nullif(x.minutos, 0)"),
            " as j \
             from (select y.*, y.preco - coalesce(y.material, 0) - y.taxa - y.repasse as sobra from ( \
               select q.id, q.nome, count(distinct coalesce(d.parte_de, d.id))::numeric as n, sum(d.valor - coalesce(z.abatido, d.abatido))::numeric as preco, \
                 nullif(sum(d.desconto - d.abatido), 0)::numeric as material, sum(d.taxa)::numeric as taxa, \
                 case when bool_and(d.fechamento_id is not null) then sum(coalesce(r.repasse, 0)) end::numeric as repasse, \
                 avg(extract(epoch from s.terminou_em - s.comecou_em) / 60) as minutos \
               from p join producao d on d.situacao = 'recebido' and d.recebido_em between p.de and p.ate \
                 and (p.prof is null or d.profissional_id = p.prof) \
               join procedimentos q on q.id = d.procedimento_id \
               left join lateral (select sum(x.repasse) as repasse from (select l.repasse from repasse_linhas l \
                   join repasse_fechamentos f on f.id = l.fechamento_id and f.reaberto_em is null where l.producao_id = d.id \
                 union all select a.valor from repasse_ajustes a where a.producao_id = d.id and a.desfeito_em is null) x) r on true \
               left join voltou_depois_do_repasse() z on z.producao_id = d.id \
               left join compromissos s on s.id = d.compromisso_id and s.terminou_em > s.comecou_em \
                 and not exists (select 1 from producao o where o.compromisso_id = s.id and coalesce(o.parte_de, o.id) <> coalesce(d.parte_de, d.id) and o.situacao <> 'cancelado') \
               group by q.id, q.nome) y) x order by x.preco desc, x.nome, x.id"
        ),
        definicoes: &[
            "Cada valor é a média por atendimento. O período é o do dia em que o dinheiro entrou.",
            "Preço: o que foi recebido, já sem desconto e sem o que foi devolvido.",
            "Margem: quanto do preço sobra.",
            "Material: o que foi lançado junto do atendimento. Se diz sem dado, ninguém lançou, e a sobra está maior do que deve.",
            "Repasse: só depois que o mês da pessoa fecha. Antes disso não há como saber a sobra.",
            "Sala: do começo ao fim marcados na agenda, quando a pessoa fez só esse procedimento na visita.",
            "Aluguel, equipe e impostos não entram nesta conta: eles estão em Quanto custa abrir a porta.",
        ],
    },
    Modelo {
        id: "convenios",
        grupo: "Dinheiro",
        nome: "Convênio por convênio",
        diz: "Quanto cada um paga, demora e nega.",
        pede: &[VerFinanceiro],
        por_profissional: true,
        tem_paciente: false,
        colunas: &[
            c("Quem paga", Texto, Nada),
            c("Atendimentos", Numero, Soma),
            c("Atendido", Dinheiro, Soma),
            c("Já entrou", Dinheiro, Soma),
            c("Convênio negou (glosa)", Dinheiro, Soma),
            c("Quanto negou", Porcento, Por(4, 2)),
            c("Dias até pagar", Numero, Nada),
        ],
        sql: consulta!(
            "select coalesce(v.nome, 'Particular') as a, count(distinct coalesce(d.parte_de, d.id)) as b, sum(d.valor)::bigint as c, \
               coalesce(sum(d.valor - greatest(coalesce(z.abatido, d.abatido), g.falta)) filter (where d.situacao = 'recebido'), 0)::bigint as d, \
               coalesce(sum(case d.situacao when 'recebido' then g.falta when 'glosa' then d.valor - d.abatido else 0 end), 0)::bigint as e, \
               round(10000.0 * coalesce(sum(case d.situacao when 'recebido' then g.falta when 'glosa' then d.valor - d.abatido else 0 end), 0) / nullif(sum(d.valor), 0))::bigint as f, \
               round(avg(d.recebido_em - d.dia) filter (where d.situacao = 'recebido'))::bigint as g \
             from p join producao d on d.dia between p.de and p.ate and d.situacao <> 'cancelado' \
               and (p.prof is null or d.profissional_id = p.prof) \
             left join lateral (select least(d.valor, coalesce(sum(x.valor - x.recuperado), 0))::bigint as falta from glosas x \
                 where x.producao_id = d.id and x.situacao <> 'cancelada') g on true \
             left join voltou_depois_do_repasse() z on z.producao_id = d.id \
             left join convenios v on v.id = d.convenio_id group by v.id, v.nome order by 3 desc, 1"
        ),
        definicoes: &[
            "Atendido é o preço cheio. Já entrou é sem o desconto e sem o que foi devolvido.",
            "Dias até pagar: média entre o atendimento e o dinheiro na conta, só do que já entrou.",
        ],
    },
    Modelo {
        id: "orcamentos",
        grupo: "Dinheiro",
        nome: "Orçamentos e descontos",
        diz: "O que foi enviado, o que fechou e quanto se deu de desconto.",
        pede: &[VerFinanceiro],
        por_profissional: true,
        tem_paciente: true,
        colunas: &[
            c("Enviado em", Dia, Nada),
            c("Paciente", Texto, Nada),
            c("Orçamento", Texto, Nada),
            c("Profissional", Texto, Nada),
            c("Situação", Texto, Nada),
            c("Total", Dinheiro, Soma),
            c("Desconto", Dinheiro, Soma),
            c("Desconto dado", Porcento, Por(6, 5)),
            c("Quem aprovou", Texto, Nada),
            c("Motivo", Texto, Nada),
        ],
        sql: consulta!(
            "select (o.enviado_em at time zone p.fuso)::date as a, coalesce(x.nome_social, x.nome) as b, o.titulo as c, \
               f.curto as d, case o.situacao when 'enviado' then 'Esperando' when 'fechado' then 'Fechou' \
                 when 'recusado' then 'Recusou' when 'cancelado' then 'Cancelado' else 'Rascunho' end as e, \
               o.total as f, o.desconto as g, round(10000.0 * o.desconto / nullif(o.total, 0))::bigint as h, \
               u.nome as i, o.motivo as j \
             from p join orcamentos o on o.enviado_em >= p.i_de and o.enviado_em < p.i_ate \
               and (p.prof is null or o.profissional_id = p.prof) \
             join pacientes x on x.id = o.paciente_id left join profissionais f on f.id = o.profissional_id \
             left join usuarios u on u.id = o.desconto_aprovado_por order by o.enviado_em desc, o.id"
        ),
        definicoes: &["Quem aprovou só aparece quando o desconto passou do limite da clínica."],
    },
    Modelo {
        id: "receita_saude",
        grupo: "Dinheiro",
        nome: "Para lançar no Receita Saúde",
        diz: "Cada pagamento de paciente a quem atende como pessoa física, e quais já foram lançados.",
        pede: &[VerFinanceiro],
        por_profissional: true,
        tem_paciente: true,
        colunas: &[
            c("Dia do pagamento", Dia, Nada),
            c("Profissional", Texto, Nada),
            c("Quem pagou", Texto, Nada),
            c("CPF de quem pagou", Texto, Nada),
            c("Paciente", Texto, Nada),
            c("CPF do paciente", Texto, Nada),
            c("O que foi", Texto, Nada),
            c("Valor", Dinheiro, Soma),
            c("O que falta", Texto, Nada),
            c("Lançado em", Dia, Nada),
        ],
        sql: consulta!(
            "select r.dia as a, f.nome as b, r.pagador as c, ",
            cpf!("r.pagador_cpf"),
            " as d, r.paciente as e, ",
            cpf!("r.paciente_cpf"),
            " as f, r.o_que as g, r.valor as h, case \
                 when r.lancado = r.valor then null \
                 when r.lancado is not null and r.valor = 0 then 'O dinheiro voltou: cancele na Receita' \
                 when r.lancado is not null then 'O valor mudou: cancele na Receita e lance de novo' \
                 else concat_ws(', ', 'Lançar', case when r.pagador_cpf is null then 'falta o CPF de quem pagou' end, \
                   case when r.outro_paga and r.paciente_cpf is null then 'falta o CPF do paciente' end, \
                   case when r.profissional_id is null then 'falta dizer quem atendeu' end) end as i, r.lancado_em as j \
             from p cross join lateral receita_saude(p.de, p.ate, (now() at time zone p.fuso)::date) r \
             left join profissionais f on f.id = r.profissional_id \
             where p.prof is null or r.profissional_id = p.prof order by r.dia, f.nome, r.lancamento_id"
        ),
        definicoes: &[
            "A Silvea não lança na Receita. Quem lança é o profissional, no aplicativo Receita Saúde, e depois marca aqui.",
            "O recibo é do dia do pagamento, um para cada parcela paga. O que atrasou se lança até o fim de fevereiro do ano seguinte.",
            "Lançado errado se cancela no aplicativo em até dez dias, e se lança de novo.",
            "Valor é o que entrou, sem o desconto e sem o que foi devolvido. Pagamento adiantado e parcela também entram.",
            "Quem recebe pela clínica, como empresa, não usa o Receita Saúde. Confirme com o contador.",
        ],
    },
    Modelo {
        id: "novos",
        grupo: "Pacientes",
        nome: "Pacientes novos",
        diz: "Quem chegou, e se já foi atendido.",
        pede: &[VerFichaPaciente],
        por_profissional: false,
        tem_paciente: true,
        colunas: &[
            c("Cadastro", Dia, Nada),
            c("Paciente", Texto, Nada),
            c("Telefone", Texto, Nada),
            c("Convênio", Texto, Nada),
            c("Atendimentos", Numero, Soma),
            c("Próximo horário", Hora, Nada),
        ],
        sql: consulta!(
            "select (x.criado_em at time zone p.fuso)::date as a, coalesce(x.nome_social, x.nome) as b, x.telefone as c, \
               x.convenio as d, (select count(*) from compromissos c where c.paciente_id = x.id and c.situacao = 'finalizado') as e, \
               (select to_char(min(c.inicio) at time zone p.fuso, 'DD/MM/YYYY HH24:MI') from compromissos c \
                 where c.paciente_id = x.id and c.inicio > now() and c.situacao in ('marcado','confirmado')) as f \
             from p join pacientes x on x.criado_em >= p.i_de and x.criado_em < p.i_ate order by x.criado_em desc, x.id"
        ),
        definicoes: &[],
    },
    Modelo {
        id: "sumidos",
        grupo: "Pacientes",
        nome: "Quem não voltou",
        diz: "Última consulta no período, e nada marcado depois.",
        pede: &[VerFichaPaciente],
        por_profissional: true,
        tem_paciente: true,
        colunas: &[
            c("Última consulta", Dia, Nada),
            c("Paciente", Texto, Nada),
            c("Telefone", Texto, Nada),
            c("Profissional", Texto, Nada),
            c("Tipo", Texto, Nada),
            c("Dias sem voltar", Numero, Nada),
        ],
        sql: consulta!(
            "select (c.inicio at time zone p.fuso)::date as a, coalesce(x.nome_social, x.nome) as b, x.telefone as c, \
               f.curto as d, t.nome as e, ((now() at time zone p.fuso)::date - (c.inicio at time zone p.fuso)::date)::bigint as f \
             from p join compromissos c on c.inicio >= p.i_de and c.inicio < p.i_ate and c.situacao = 'finalizado' \
               and (p.prof is null or c.profissional_id = p.prof) \
             join pacientes x on x.id = c.paciente_id join profissionais f on f.id = c.profissional_id \
             join tipos_atendimento t on t.id = c.tipo_id \
             where not exists (select 1 from compromissos y where y.paciente_id = c.paciente_id and y.inicio > c.inicio \
               and y.situacao not in ('cancelado','faltou')) \
             and not exists (select 1 from pacientes_ficha y where y.paciente_id = c.paciente_id and y.falecido_em is not null) \
             order by c.inicio, c.id"
        ),
        definicoes: &["Ter faltado ou cancelado depois não conta como volta.", "Quem faleceu não entra."],
    },
    Modelo {
        id: "opiniao",
        grupo: "Pacientes",
        nome: "Opinião por profissional",
        diz: "A nota de 0 a 10 e quanto ela vale.",
        pede: &[VerIndicadores],
        por_profissional: true,
        tem_paciente: false,
        colunas: &[
            c("Profissional", Texto, Nada),
            c("Respostas", Numero, Soma),
            c("Notas 9 e 10", Numero, Soma),
            c("Notas 7 e 8", Numero, Soma),
            c("Notas até 6", Numero, Soma),
            c("Quanto recomendaria a clínica", Numero, Nps(2, 4, 1)),
            c("Atendidos", Numero, Soma),
            c("Responderam", Porcento, Por(1, 6)),
        ],
        sql: consulta!(
            "select f.nome as a, o.n as b, o.bom as c, o.n - o.bom - o.ruim as d, o.ruim as e, \
               floor(100.0 * (o.bom - o.ruim) / o.n + 0.5)::bigint as f, coalesce(v.n, 0) as g, \
               round(10000.0 * o.n / nullif(v.n, 0))::bigint as h \
             from p join (select o.profissional_id, count(*) as n, count(*) filter (where o.nota >= 9) as bom, \
                 count(*) filter (where o.nota <= 6) as ruim from p join opinioes o on o.quando >= p.i_de and o.quando < p.i_ate \
                 group by 1) o on p.prof is null or o.profissional_id = p.prof \
             join profissionais f on f.id = o.profissional_id \
             left join (select c.profissional_id, count(*) as n from p join compromissos c on c.inicio >= p.i_de \
                 and c.inicio < p.i_ate and c.situacao = 'finalizado' group by 1) v on v.profissional_id = f.id \
             order by 6 desc, 2 desc, 1"
        ),
        definicoes: &[
            "De 0 a 10, quanto você recomendaria a clínica? O resultado é a porcentagem de notas 9 e 10 menos a de notas até 6, e vai de -100 a 100.",
            "Com poucas respostas, uma pessoa muda muito o resultado. Olhe a coluna Respostas antes de concluir.",
        ],
    },
    Modelo {
        id: "estoque",
        grupo: "Clínica",
        nome: "Uso e perda do estoque",
        diz: "O que mais sai e o que se perde.",
        pede: &[VerIndicadores],
        por_profissional: false,
        tem_paciente: false,
        colunas: &[
            c("Item", Texto, Nada),
            c("Entrou", Numero, Nada),
            c("Usado", Numero, Nada),
            c("Perdido", Numero, Nada),
            c("Perda", Porcento, Nada),
            c("Acerto de contagem", Numero, Nada),
            c("Tem agora", Numero, Nada),
        ],
        sql: consulta!(
            "select i.nome || ' (' || i.unidade || ')' as a, coalesce(sum(m.quantidade) filter (where m.tipo = 'entrada'), 0)::bigint as b, \
               coalesce(-sum(m.quantidade) filter (where m.tipo = 'uso'), 0)::bigint as c, \
               coalesce(-sum(m.quantidade) filter (where m.tipo = 'perda'), 0)::bigint as d, \
               round(10000.0 * coalesce(sum(m.quantidade) filter (where m.tipo = 'perda'), 0) \
                 / nullif(sum(m.quantidade) filter (where m.tipo in ('uso','perda')), 0))::bigint as e, \
               coalesce(sum(m.quantidade) filter (where m.tipo = 'contagem'), 0)::bigint as f, \
               (select coalesce(sum(l.saldo), 0) from estoque_lotes l where l.item_id = i.id)::bigint as g \
             from p join estoque_movimentos m on m.quando >= p.i_de and m.quando < p.i_ate \
             join estoque_itens i on i.id = m.item_id group by i.id, i.nome, i.unidade order by 3 desc, 1"
        ),
        definicoes: &["Perda: do que saiu, quanto foi perdido em vez de usado."],
    },
    Modelo {
        id: "equipe",
        grupo: "Clínica",
        nome: "O que a equipe fez",
        diz: "Quantas vezes cada pessoa fez cada coisa.",
        pede: &[VerAuditoria],
        por_profissional: false,
        tem_paciente: false,
        colunas: &[
            c("Pessoa", Texto, Nada),
            c("Onde", Texto, Nada),
            c("O que fez", Texto, Nada),
            c("Vezes", Numero, Soma),
            c("Última vez", Hora, Nada),
        ],
        sql: consulta!(
            "select coalesce(u.nome, 'Sistema') as a, h.alvo as b, h.acao as c, count(*) as d, \
               to_char(max(h.quando) at time zone (select fuso from p), 'DD/MM/YYYY HH24:MI') as e \
             from p join auditoria h on h.quando >= p.i_de and h.quando < p.i_ate left join usuarios u on u.id = h.usuario_id \
             group by u.id, u.nome, h.alvo, h.acao order by 1, 4 desc, 2, 3"
        ),
        definicoes: &[
            "Serve para entender o trabalho, não para medir ninguém: cada função faz coisas diferentes.",
        ],
    },
];
