//! История изменений: шаги назад и вперёд, подписи к ним. Каждый шаг помнит, что человек к этому
//! времени настроил своими руками: перед заменой этого готовым шаблоном редактор предупреждает.

use crate::person::Person;
use std::collections::BTreeSet;

struct Step {
    label: String,
    person: Person,
    /// Настроенное руками: имена ползунков из файла персонажа, а также вес, мускулы и другое.
    by_hand: BTreeSet<String>,
}

pub struct History {
    steps: Vec<Step>,
    now: usize,
    /// Пока тянут один ползунок, все движения сливаются в один шаг.
    open: Option<String>,
}

/// Больше шагов хранить незачем, старые забываются.
const LIMIT: usize = 300;

impl History {
    pub fn new(start: Person) -> Self {
        History { steps: vec![Step { label: "Начало".into(), person: start, by_hand: BTreeSet::new() }], now: 0, open: None }
    }

    /// Записывает состояние. Подряд идущие изменения с одной подписью это один шаг.
    pub fn record(&mut self, label: &str, person: &Person) {
        if self.steps[self.now].person == *person {
            return;
        }
        if self.open.as_deref() == Some(label) && self.now + 1 == self.steps.len() && self.now > 0 {
            self.steps[self.now].person = person.clone();
            return;
        }
        self.steps.truncate(self.now + 1);
        let by_hand = self.steps[self.now].by_hand.clone();
        self.steps.push(Step { label: label.into(), person: person.clone(), by_hand });
        if self.steps.len() > LIMIT {
            self.steps.remove(0);
        }
        self.now = self.steps.len() - 1;
        self.open = Some(label.into());
    }

    /// Что настроено руками к текущему шагу.
    pub fn by_hand(&self) -> &BTreeSet<String> {
        &self.steps[self.now].by_hand
    }

    /// Это человек настроил сам.
    pub fn touch(&mut self, what: &str) {
        self.steps[self.now].by_hand.insert(what.into());
    }

    /// Это теперь из шаблона, а не настроено руками.
    pub fn forget(&mut self, which: impl Fn(&str) -> bool) {
        self.steps[self.now].by_hand.retain(|what| !which(what));
    }

    /// Ползунок отпустили: следующее движение станет новым шагом.
    pub fn close(&mut self) {
        self.open = None;
    }

    pub fn can_undo(&self) -> bool {
        self.now > 0
    }

    pub fn can_redo(&self) -> bool {
        self.now + 1 < self.steps.len()
    }

    pub fn undo(&mut self) -> &Person {
        self.go(self.now.saturating_sub(1))
    }

    pub fn redo(&mut self) -> &Person {
        self.go(self.now + 1)
    }

    /// Переходит к шагу с этим номером.
    pub fn go(&mut self, step: usize) -> &Person {
        self.now = step.min(self.steps.len() - 1);
        self.open = None;
        &self.steps[self.now].person
    }

    pub fn now(&self) -> usize {
        self.now
    }

    pub fn labels(&self) -> impl DoubleEndedIterator<Item = (usize, &str)> + ExactSizeIterator {
        self.steps.iter().enumerate().map(|(i, s)| (i, s.label.as_str()))
    }

    pub fn person(&self, step: usize) -> &Person {
        &self.steps[step.min(self.steps.len() - 1)].person
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sliders::Slider;

    fn nose(v: f32) -> Person {
        let mut p = Person::default();
        p.set(Slider::NoseLength, v);
        p
    }

    #[test]
    fn dragging_is_one_step_and_undo_returns_the_start() {
        let mut h = History::new(Person::default());
        for v in [55.0, 60.0, 70.0] {
            h.record("Нос", &nose(v));
        }
        h.close();
        h.record("Нос", &nose(80.0));
        assert_eq!(h.labels().len(), 3);
        assert_eq!(h.undo(), &nose(70.0));
        assert_eq!(h.undo(), &Person::default());
        assert!(!h.can_undo());
        assert_eq!(h.redo(), &nose(70.0));
    }

    #[test]
    fn undo_also_returns_what_was_set_by_hand() {
        let mut h = History::new(Person::default());
        h.record("Нос", &nose(60.0));
        h.touch("nose_length");
        h.record("Ген: Римский", &nose(20.0));
        assert!(h.by_hand().contains("nose_length"), "правки остаются, пока о них не забыли");
        h.forget(|what| what.starts_with("nose"));
        assert!(h.by_hand().is_empty());
        h.undo();
        assert!(h.by_hand().contains("nose_length"));
        h.undo();
        assert!(h.by_hand().is_empty());
    }

    #[test]
    fn a_new_change_drops_undone_steps() {
        let mut h = History::new(Person::default());
        h.record("a", &nose(60.0));
        h.record("b", &nose(70.0));
        h.undo();
        h.record("c", &nose(20.0));
        assert!(!h.can_redo());
        assert_eq!(h.labels().map(|l| l.1).collect::<Vec<_>>(), ["Начало", "a", "c"]);
        h.record("c", &nose(20.0));
        assert_eq!(h.labels().len(), 3, "без изменений шаг не появляется");
    }

    #[test]
    fn history_does_not_grow_forever() {
        let mut h = History::new(Person::default());
        for i in 0..1000 {
            h.record(&format!("{i}"), &nose((i % 100) as f32));
        }
        assert!(h.labels().len() <= LIMIT);
        assert_eq!(h.person(h.now()), &nose(99.0));
    }
}
