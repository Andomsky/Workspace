//! Ближайшая допустимая линия. Ползунки складываются, и вместе они могут дать форму, какой у людей не бывает: излом, уступ, талию
//! на рёбрах. Тогда линия меняется ровно настолько, насколько нужно, чтобы выполнить правила, и ни на миллиметр больше: так
//! ползунки остаются связаны друг с другом, а не обрезаются каждый сам по себе (мысль владельца, 29.12).

/// Правило для трёх соседних точек: `least ≤ Σ aᵢ·xᵢ ≤ most`.
pub struct Rule {
    pub first: usize,
    pub terms: [f64; 3],
    pub least: f64,
    pub most: f64,
}

impl Rule {
    /// Наклон между точками `k` и `k + 1`, если между ними `gap`.
    pub fn slope(k: usize, gap: f64, least: f64, most: f64) -> Rule {
        Rule { first: k, terms: [-1.0, 1.0, 0.0], least: least * gap, most: most * gap }
    }

    /// Изгиб в точке `k + 1` на равном шаге `gap`: вторая производная.
    pub fn bend(k: usize, gap: f64, least: f64, most: f64) -> Rule {
        Rule { first: k, terms: [1.0, -2.0, 1.0], least: least * gap * gap, most: most * gap * gap }
    }

    fn of(&self, x: &[f64]) -> f64 {
        self.terms.iter().enumerate().filter(|t| *t.1 != 0.0).map(|(i, a)| a * x[self.first + i]).sum()
    }
}

/// Линия, которая выполняет все правила и меньше всего отличается от `line`. `firm`: насколько неохотно сдвигается каждая точка.
/// Правила должны быть выполнимы вместе. Метод внутренней точки: полтора десятка шагов, каждый решает пятидиагональную систему.
pub fn nearest(line: &[f64], firm: &[f64], rules: &[Rule]) -> Vec<f64> {
    let (n, mut x) = (line.len(), line.to_vec());
    // У каждого правила две стороны, у каждой запас до предела и её сила. Масштаб общий: пределы изгиба намного мельче самих размеров.
    let size: Vec<f64> = rules.iter().map(|r| 1.0 / (r.most - r.least).max(1e-9)).collect();
    let room = |r: &Rule, x: &[f64], k: f64| { let v = r.of(x); [(r.most - v) * k, (v - r.least) * k] };
    let mut slack: Vec<[f64; 2]> = rules.iter().zip(&size).map(|(r, k)| room(r, &x, *k).map(|s| s.max(0.1))).collect();
    let mut force = vec![[1e-3f64; 2]; rules.len()];
    // Место под расчёты одно на все шаги: память, взятая заново на каждое правило, занимала больше времени, чем сам счёт.
    let (mut miss, mut moves) = (vec![[0.0f64; 2]; rules.len()], vec![[[0.0f64; 2]; 2]; rules.len()]);
    let (mut matrix, mut step) = (vec![[0.0f64; 3]; n], vec![0.0f64; n]);
    for _ in 0..40 {
        let tight: f64 = slack.iter().zip(&force).map(|(s, f)| s[0] * f[0] + s[1] * f[1]).sum::<f64>() / (2.0 * rules.len() as f64);
        for (j, miss) in miss.iter_mut().enumerate() {
            let v = room(&rules[j], &x, size[j]);
            *miss = [slack[j][0] - v[0], slack[j][1] - v[1]];
        }
        if tight < 1e-10 && miss.iter().flatten().all(|m| m.abs() < 1e-5) {
            break;
        }
        let goal = 0.15 * tight;
        // Система на сдвиг точек: диагональ и две соседние с ней.
        for i in 0..n {
            matrix[i] = [firm[i], 0.0, 0.0];
            step[i] = firm[i] * (line[i] - x[i]);
        }
        for (j, r) in rules.iter().enumerate() {
            let k = size[j];
            let stiff = [force[j][0] / slack[j][0], force[j][1] / slack[j][1]];
            // Верхняя сторона толкает вниз, нижняя вверх.
            let push = |e: usize| force[j][e] + (goal - force[j][e] * slack[j][e] + force[j][e] * miss[j][e]) / slack[j][e];
            let total = k * (push(1) - push(0));
            for a in 0..3 {
                if r.terms[a] == 0.0 { continue; }
                step[r.first + a] += r.terms[a] * total;
                for b in 0..=a {
                    matrix[r.first + a][a - b] += r.terms[a] * r.terms[b] * (stiff[0] + stiff[1]) * k * k;
                }
            }
        }
        solve(&mut matrix, &mut step);
        let mut far = 1.0f64;
        for (j, r) in rules.iter().enumerate() {
            let v = r.of(&step) * size[j];
            for (e, dv) in [-v, v].into_iter().enumerate() {
                let ds = dv - miss[j][e];
                let df = (goal - force[j][e] * slack[j][e] - force[j][e] * ds) / slack[j][e];
                if ds < 0.0 { far = far.min(-0.98 * slack[j][e] / ds); }
                if df < 0.0 { far = far.min(-0.98 * force[j][e] / df); }
                moves[j][e] = [ds, df];
            }
        }
        x.iter_mut().zip(&step).for_each(|(x, d)| *x += far * d);
        for (j, sides) in moves.iter().enumerate() {
            for e in 0..2 {
                slack[j][e] += far * sides[e][0];
                force[j][e] += far * sides[e][1];
            }
        }
    }
    x
}

/// Симметричная система с двумя соседними диагоналями: `matrix[i] = [aᵢᵢ, aᵢ,ᵢ₋₁, aᵢ,ᵢ₋₂]`. Решение встаёт на место правой части.
fn solve(matrix: &mut [[f64; 3]], right: &mut [f64]) {
    let n = matrix.len();
    for i in 0..n {
        let two = if i > 1 { matrix[i][2] / matrix[i - 2][0] } else { 0.0 };
        let one = if i > 0 { (matrix[i][1] - if i > 1 { two * matrix[i - 2][0] * matrix[i - 1][1] } else { 0.0 }) / matrix[i - 1][0] } else { 0.0 };
        let mut own = matrix[i][0];
        if i > 0 { own -= one * one * matrix[i - 1][0]; right[i] -= one * right[i - 1]; }
        if i > 1 { own -= two * two * matrix[i - 2][0]; right[i] -= two * right[i - 2]; }
        matrix[i] = [own, one, two];
    }
    for i in 0..n {
        right[i] /= matrix[i][0];
    }
    for i in (0..n).rev() {
        if i + 1 < n { right[i] -= matrix[i + 1][1] * right[i + 1]; }
        if i + 2 < n { right[i] -= matrix[i + 2][2] * right[i + 2]; }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_good_line_stays_and_a_bad_one_moves_as_little_as_it_can() {
        let gap = 0.1;
        let rules = |n: usize| (0..n - 2).map(|k| Rule::bend(k, gap, -1.0, 1.0)).chain((0..n - 1).map(|k| Rule::slope(k, gap, -0.6, 0.6))).collect::<Vec<_>>();
        let good: Vec<f64> = (0..40).map(|k| 1.5 + 0.2 * (k as f64 * 0.1 * 1.5).sin()).collect();
        let kept = nearest(&good, &vec![1.0; 40], &rules(40));
        assert!(kept.iter().zip(&good).all(|(a, b)| (a - b).abs() < 2e-3), "хорошая линия сдвинулась");
        // Угол: изгиб в нём бесконечный, допустимая линия срезает его с обеих сторон поровну.
        let corner: Vec<f64> = (0..41).map(|k| 1.0 + 0.5 * (k as f64 - 20.0).abs() * gap).collect();
        let fair = nearest(&corner, &vec![1.0; 41], &rules(41));
        for r in rules(41) {
            let v = r.of(&fair);
            assert!(v < r.most * 1.01 + 1e-6 && v > r.least * 1.01 - 1e-6, "правило не выполнено: {v}");
        }
        assert!((fair[10] - fair[30]).abs() < 1e-4 && fair[20] > 1.05 && fair[20] < 1.20, "угол срезан не так: {:.3}", fair[20]);
    }
}
