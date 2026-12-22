//! Approximate four-cylinder diesel, automatic clutch and four ratios in
//! low range. Crank radians/s, wheel speeds in m/s at the contact patch.
use super::RADIUS;

const RPM: f32 = 60. / std::f32::consts::TAU;
const LIMIT: f32 = 4200.;
const IDLE: f32 = 800.;
const PEAK: f32 = 185.; // N m
const FLYWHEEL: f32 = 0.30; // kg m²
pub(super) const WHEEL_MASS: f32 = 35.; // rim + axle inertia / radius²

#[derive(Clone, Copy, Debug)]
pub(super) struct Engine {
    pub gear: i8,
    crank: f32,
    shift: f32,
    load: f32,
}

impl Default for Engine {
    fn default() -> Self {
        Self {
            gear: 1,
            crank: IDLE / RPM,
            shift: 0.,
            load: 0.,
        }
    }
}

impl Engine {
    pub fn note(&self, throttle: f32) -> compose::door::sfx::EngineNote {
        compose::door::sfx::EngineNote {
            revs: self.crank * RPM,
            limit: LIMIT,
            cylinders: 4.,
            throttle,
            load: self.load,
            cut: self.cut(),
        }
    }

    fn cut(&self) -> bool {
        self.crank * RPM >= LIMIT || self.shift > 0.
    }

    fn ratio(&self) -> f32 {
        match self.gear {
            -1 => -22.,
            1 => 18.,
            2 => 11.6,
            3 => 8.4,
            _ => 6.5,
        }
    }

    pub fn select(&mut self, drive: f32, road: f32, dt: f32) {
        self.shift = (self.shift - dt).max(0.);
        if drive * f32::from(self.gear) < 0. && road.abs() < 0.35 {
            self.gear = if drive < 0. { -1 } else { 1 };
            self.shift = 0.;
        } else if self.gear > 0 && self.shift == 0. {
            // Don't confuse a spinning wheel on ice with forward progress.
            let road_rpm = road * self.ratio() / RADIUS * RPM;
            if self.gear < 4 && road_rpm > 3400. && self.crank * RPM > 3450. {
                self.gear += 1;
                self.shift = 0.17;
            } else if self.gear > 1 && road_rpm < 1550. {
                self.gear -= 1;
                self.shift = 0.13;
            }
        }
    }

    pub fn couple(&mut self, tread: &mut [f32; 4], throttle: f32, brake: bool, dt: f32) {
        let rpm = self.crank * RPM;
        let power = if self.cut() { 0. } else { throttle };
        let torque = PEAK * (1. - 0.52 * (rpm / 2350. - 1.).powi(2)).max(0.);
        let drag = (rpm - IDLE).max(0.) * 0.019 * (1. - power);
        self.crank += (torque * power - drag) * dt / FLYWHEEL;

        // Solve the angular impulse to match both shaft speeds. The four
        // driven wheels receive equal torque, not equal speed. A
        // centrifugal clutch bounds this impulse until fully engaged.
        let shaft = self.ratio() / RADIUS;
        let road = tread.iter().sum::<f32>() * 0.25;
        let mismatch = self.crank - road * shaft;
        let capacity = if brake || self.shift > 0. {
            0.
        } else {
            270. * ((rpm - IDLE) / 650.).clamp(0., 1.) * dt
        };
        let inverse = 1. / FLYWHEEL + shaft * shaft / (4. * WHEEL_MASS);
        let impulse = (mismatch / inverse).clamp(-capacity, capacity);
        self.crank -= impulse / FLYWHEEL;
        self.crank = self.crank.max(IDLE / RPM);
        self.load = (impulse / (dt * PEAK)).clamp(-0.1, 1.);
        // Viscous limited slip transfers torque away from a spinning corner.
        let coupling = 1. - (-14. * dt).exp();
        for v in tread {
            *v += impulse * shaft / (4. * WHEEL_MASS) + (road - *v) * coupling;
        }
    }
}
