//! Quanto da agenda aberta teve gente. Uma conta só: a Direção e os Relatórios leem daqui, para o mesmo mês dar o
//! mesmo número nos dois.

/// Minutos abertos e marcados de cada pessoa, por dia, num `p` com `fuso`, `de`, `ate`, `i_de` e `i_ate`, como o dos
/// relatórios. Devolve `profissional_id`, `dia`, `abertos` e `marcados`.
///
/// Aberto é o expediente menos folga, bloqueio e feriado. Marcado é o que não foi cancelado nem virou falta. O dia
/// que a pessoa não abriu fica fora dos dois lados: o encaixe de um domingo não enche a segunda. O período que passa
/// por hoje vai até ontem, porque hoje ainda não acabou; pedido só de hoje em diante conta o que está marcado.
#[macro_export]
macro_rules! horas_da_agenda {
    () => {
        "(select m.profissional_id, m.dia, m.minutos as abertos, coalesce(o.minutos, 0)::bigint as marcados \
          from p cross join lateral (select (now() at time zone p.fuso)::date as hoje) h \
          cross join lateral minutos_abertos(p.fuso, p.de, case when p.de < h.hoje then least(p.ate, h.hoje - 1) else p.ate end) m \
          left join (select c.profissional_id, (c.inicio at time zone p.fuso)::date as dia, \
              sum(extract(epoch from c.fim - c.inicio) / 60) as minutos \
            from p join compromissos c on c.inicio >= p.i_de and c.inicio < p.i_ate \
            where c.situacao not in ('cancelado','faltou') group by 1, 2) o \
            on o.profissional_id = m.profissional_id and o.dia = m.dia \
          where m.minutos > 0)"
    };
}

/// Em centésimos de porcento, arredondado, ou nada quando a agenda não abriu. Encaixe pode passar de 100%.
#[must_use]
pub fn porcento(parte: i64, todo: i64) -> Option<i64> {
    let r = (i128::from(parte) * 20_000 / i128::from(todo.max(1)) + 1).div_euclid(2);
    (todo > 0).then(|| i64::try_from(r).unwrap_or(i64::MAX))
}

#[cfg(test)]
mod testes {
    use super::porcento;

    #[test]
    fn porcento_arredonda_e_nao_divide_por_zero() {
        assert_eq!((porcento(1, 3), porcento(2, 3), porcento(0, 5)), (Some(3333), Some(6667), Some(0)));
        assert_eq!((porcento(3, 0), porcento(15, 10)), (None, Some(15000)));
        assert_eq!(porcento(i64::MAX / 2, i64::MAX), Some(5000));
    }
}
