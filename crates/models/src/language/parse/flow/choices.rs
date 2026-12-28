use super::*;
use hexaforge_core::language::tr;

impl Parser<'_> {
    pub(super) fn choices(&mut self, scope: Scope, depth: usize) -> Result<Control> {
        self.expect("match")?;
        self.expect("(")?;
        let mut subjects = vec![self.value()?];
        while self.eat(",") {
            if subjects.len() >= 16 {
                return Err(self.error(tr("Limite de 16 valeurs dans match")));
            }
            subjects.push(self.value()?);
        }
        self.expect(")")?;
        self.expect("{")?;
        let mut cases = Vec::new();
        let mut fallback = None;
        while !self.eat("}") {
            let line = self.token().line;
            if cases.len() >= 256 {
                return Err(self.error(tr("Limite de 256 cas dans match")));
            }
            self.expect("(")?;
            let mut tests = Vec::new();
            for index in 0..subjects.len() {
                if index != 0 {
                    self.expect(",")?;
                }
                let mut alternatives = Vec::new();
                if !self.eat("_") {
                    loop {
                        if alternatives.len() >= 64 {
                            return Err(self.error(tr("Limite de 64 alternatives par valeur")));
                        }
                        // Stop at the case separator '|'. Parentheses still allow
                        // a full expression, including a bitwise OR.
                        let start = self.expression(4, 0, self.i)?;
                        let end = if self.eat("...") {
                            Some(self.expression(4, 0, self.i)?)
                        } else {
                            None
                        };
                        alternatives.push((start, end));
                        if !self.eat("|") {
                            break;
                        }
                    }
                }
                tests.push(alternatives);
            }
            self.expect(")")?;
            self.expect(":")?;
            let body = self.body(scope, depth)?;
            if tests.iter().all(Vec::is_empty) {
                if fallback.replace(body).is_some() {
                    return Err(Error::new(line, tr("Cas par défaut en double dans match")));
                }
            } else {
                cases.push(Case { line, tests, body });
            }
        }
        Ok(Control::Match {
            subjects,
            cases,
            fallback: fallback.unwrap_or_default(),
        })
    }
}
