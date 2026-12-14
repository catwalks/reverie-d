use serde::Serialize;

pub const DAY: u64 = 86_400;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Model {
    Decay,
    Kalman,
}

#[derive(Debug, Serialize)]
pub struct Parameters {
    pub activation_half_life_s: u64,
    pub recovery_half_life_s: u64,
    pub baseline: f64,
    pub min_threshold: f64,
    pub max_threshold: f64,
    pub pair_bonus: f64,
    pub prior_variance: f64,
    pub measurement_variance: f64,
}

pub const PARAMETERS: Parameters = Parameters {
    activation_half_life_s: 3600,
    recovery_half_life_s: 2 * DAY,
    baseline: 0.70,
    min_threshold: 0.50,
    max_threshold: 0.90,
    pair_bonus: 0.20,
    prior_variance: 0.04,
    measurement_variance: 0.01,
};

pub fn retention(seconds: u64, half_life: u64) -> f64 {
    (-(seconds as f64) / half_life as f64).exp2()
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
pub struct Estimate {
    pub activation: f64,
    pub variance: Option<f64>,
}

impl Estimate {
    pub fn new(model: Model) -> Self {
        Self {
            activation: 0.0,
            variance: (model == Model::Kalman).then_some(PARAMETERS.prior_variance),
        }
    }

    pub fn predict(&mut self, dt: u64) {
        let a = retention(dt, PARAMETERS.activation_half_life_s);
        self.activation *= a;
        if let Some(p) = &mut self.variance {
            *p = a * a * *p + (1.0 - a * a) * PARAMETERS.prior_variance;
        }
    }

    pub fn observe(&mut self, signal: f64) {
        if let Some(p) = &mut self.variance {
            let gain = *p / (*p + PARAMETERS.measurement_variance);
            self.activation += gain * (signal - self.activation);
            *p *= 1.0 - gain;
        } else {
            self.activation += (1.0 - self.activation) * signal;
        }
    }
}
