//! Local simulation only. The generator is never shared between executions.
use super::*;
use hexaforge_core::language::tr;
use hexaforge_core::say;
use rand::{RngExt, SeedableRng, rngs::SmallRng};
use std::time::{SystemTime, UNIX_EPOCH};

const SEED: &str = "builtin::std::random::set_seed";
const GENERATE: &str = "builtin::std::random::generate";

pub(super) fn recognizes(name: &str, lang: Language) -> bool {
    match lang {
        Language::Template => matches!(name, "Random" | "SRand"),
        Language::Pattern => matches!(name, SEED | GENERATE),
    }
}

fn distribution(
    rng: &mut SmallRng,
    ty: i128,
    a: Numeric,
    b: Numeric,
    line: usize,
) -> Result<Numeric> {
    use rand_distr::*;
    let bad = || Error::data(line, tr("Loi ou paramètres de tirage invalides"));
    macro_rules! draw {
        ($dist:expr) => {
            $dist.map_err(|_| bad())?.sample(rng)
        };
    }
    let (x, y) = (a.float(), b.float());
    let integer = |i: u64| Ok(Numeric::Int(i.into()));
    let poisson = |rate: f64, rng: &mut SmallRng| -> Result<Numeric> {
        if rate == 0.0 {
            return integer(0);
        }
        let result = Poisson::new(rate).map_err(|_| bad())?.sample(rng);
        integer(result as u64)
    };
    let value = match ty {
        0 => {
            let from = a.integer(line)?;
            let to = b.integer(line)?;
            if from > to {
                return Err(bad());
            }
            return Ok(Numeric::Int(rng.random_range(from..=to)));
        }
        1 if y > 0.0 => draw!(Normal::new(x, y)),
        2 if x > 0.0 => draw!(Exp::new(x)),
        3 => draw!(Gamma::new(x, y)),
        4 => draw!(Weibull::new(y, x)),
        5 => draw!(Gumbel::new(x, y)),
        6 => draw!(ChiSquared::new(x)),
        7 => draw!(Cauchy::new(x, y)),
        8 => draw!(FisherF::new(x, y)),
        9 => draw!(StudentT::new(x)),
        10 if y > 0.0 => draw!(LogNormal::new(x, y)),
        11 if (0.0..=1.0).contains(&x) => return integer(rng.random_bool(x) as u64),
        12 => {
            let trials = u64::try_from(a.integer(line)?).map_err(|_| bad())?;
            if trials > (1 << 53) {
                return Err(bad());
            }
            return integer(draw!(Binomial::new(trials, y)));
        }
        13 if y > 0.0 && y <= 1.0 => {
            // Failures before k successes, sampled as a Gamma-Poisson mixture.
            let k = u64::try_from(a.integer(line)?).map_err(|_| bad())?;
            if k == 0 || k > (1 << 53) {
                return Err(bad());
            }
            if y == 1.0 {
                return integer(0);
            }
            let scale = (1.0 - y) / y;
            if !scale.is_finite() {
                return Err(bad());
            }
            let rate = draw!(Gamma::new(k as f64, scale));
            return poisson(rate, rng);
        }
        14 if x > 0.0 => return integer(draw!(Geometric::new(x))),
        15 if x > 0.0 => return poisson(x, rng),
        _ => return Err(bad()),
    };
    Numeric::real(value, line)
}

impl Engine<'_, '_> {
    fn generator(&mut self) -> &mut SmallRng {
        self.random.get_or_insert_with(|| {
            let t = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default();
            SmallRng::seed_from_u64(t.as_nanos() as u64)
        })
    }

    pub(super) fn random_call(
        &mut self,
        name: &str,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<Numeric> {
        match (name, args) {
            (SEED | "SRand", [seed]) => {
                let v = self.calculate(seed, parent, at)?;
                let seed = if name == "SRand" {
                    v as i32 as u64
                } else {
                    v as u64
                };
                self.random = Some(SmallRng::seed_from_u64(seed));
                Ok(Numeric::Int(0))
            }
            ("Random", [max]) => {
                let max = i32::try_from(self.calculate(max, parent, at)?)
                    .ok()
                    .filter(|&n| n > 0)
                    .ok_or_else(|| {
                        Error::data(at.line, tr("Random attend un maximum entier positif"))
                    })?;
                Ok(Numeric::Int(self.generator().random_range(0..max).into()))
            }
            (GENERATE, [kind, a, b]) => {
                let kind = self.calculate(kind, parent, at)?;
                let a = self.numeric(a, parent, at)?;
                let b = self.numeric(b, parent, at)?;
                distribution(self.generator(), kind, a, b, at.line)
            }
            _ => Err(Error::new(
                at.line,
                say!("Nombre d’arguments incorrect pour {name}" => "Wrong number of arguments for {name}"),
            )),
        }
    }
}
