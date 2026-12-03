//! Dimensional SI newtypes for public physics boundaries (AGENTS.md R6 & Gate G2).

use core::ops::{Add, Div, Mul, Neg, Sub};
use serde::{Deserialize, Serialize};

macro_rules! si_newtype {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[repr(transparent)]
        #[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub f64);

        impl $name {
            pub const fn new(value: f64) -> Self { Self(value) }
            pub const fn get(self) -> f64 { self.0 }
            pub const fn is_finite(self) -> bool { self.0.is_finite() }
        }
        impl Add for $name { type Output = Self; fn add(self, rhs: Self) -> Self { Self(self.0 + rhs.0) } }
        impl Sub for $name { type Output = Self; fn sub(self, rhs: Self) -> Self { Self(self.0 - rhs.0) } }
        impl Neg for $name { type Output = Self; fn neg(self) -> Self { Self(-self.0) } }
        impl Mul<f64> for $name { type Output = Self; fn mul(self, rhs: f64) -> Self { Self(self.0 * rhs) } }
        impl Mul<$name> for f64 { type Output = $name; fn mul(self, rhs: $name) -> $name { $name(self * rhs.0) } }
        impl Div<f64> for $name { type Output = Self; fn div(self, rhs: f64) -> Self { Self(self.0 / rhs) } }
        impl Div<$name> for $name { type Output = f64; fn div(self, rhs: $name) -> f64 { self.0 / rhs.0 } }
    };
}

si_newtype!(
    /// Linear dimension in metres (`m`).
    Length
);
si_newtype!(
    /// Area in square metres (`m^2`).
    Area
);
si_newtype!(
    /// Elastic or plastic section modulus in `m^3`.
    SectionModulus
);
si_newtype!(
    /// Second moment of area in `m^4`.
    SecondMoment
);
si_newtype!(
    /// Saint-Venant torsion constant in `m^4`.
    TorsionConstant
);
si_newtype!(
    /// Vlasov warping constant in `m^6`.
    WarpingConstant
);
si_newtype!(
    /// Force in newtons (`N`).
    Force
);
si_newtype!(
    /// Bending or torsional moment in `N*m`.
    Moment
);
si_newtype!(
    /// Stress, pressure, or elastic modulus in pascals (`Pa`).
    Stress
);
si_newtype!(
    /// Mass density in `kg/m^3`.
    Density
);
si_newtype!(
    /// Ratio, factor, or angle in degrees — the only quantity carried bare at
    /// a public boundary (AGENTS.md R6: dimensional quantities are typed,
    /// dimensionless coefficients may be too).
    Dimensionless
);

impl Mul<Length> for Length {
    type Output = Area;
    fn mul(self, r: Length) -> Area {
        Area(self.0 * r.0)
    }
}
impl Mul<Length> for Area {
    type Output = SectionModulus;
    fn mul(self, r: Length) -> SectionModulus {
        SectionModulus(self.0 * r.0)
    }
}
impl Mul<Length> for SectionModulus {
    type Output = SecondMoment;
    fn mul(self, r: Length) -> SecondMoment {
        SecondMoment(self.0 * r.0)
    }
}
impl Mul<Area> for SecondMoment {
    type Output = WarpingConstant;
    fn mul(self, r: Area) -> WarpingConstant {
        WarpingConstant(self.0 * r.0)
    }
}
impl Mul<Length> for Force {
    type Output = Moment;
    fn mul(self, r: Length) -> Moment {
        Moment(self.0 * r.0)
    }
}
impl Div<Length> for Moment {
    type Output = Force;
    fn div(self, r: Length) -> Force {
        Force(self.0 / r.0)
    }
}
impl Div<Area> for Force {
    type Output = Stress;
    fn div(self, r: Area) -> Stress {
        Stress(self.0 / r.0)
    }
}
impl Mul<Area> for Stress {
    type Output = Force;
    fn mul(self, r: Area) -> Force {
        Force(self.0 * r.0)
    }
}
impl Mul<SectionModulus> for Stress {
    type Output = Moment;
    fn mul(self, r: SectionModulus) -> Moment {
        Moment(self.0 * r.0)
    }
}
impl Div<SectionModulus> for Moment {
    type Output = Stress;
    fn div(self, r: SectionModulus) -> Stress {
        Stress(self.0 / r.0)
    }
}
impl Div<Length> for SecondMoment {
    type Output = SectionModulus;
    /// Elastic modulus `W = I / c` (`m^4 / m = m^3`).
    fn div(self, r: Length) -> SectionModulus {
        SectionModulus(self.0 / r.0)
    }
}
impl Mul<SecondMoment> for Stress {
    type Output = Moment;
    /// `N/m^2 * m^4 = N*m` (stress times second moment).
    fn mul(self, r: SecondMoment) -> Moment {
        Moment(self.0 * r.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dimensional_algebra_and_serde() {
        let (b, h) = (Length::new(0.15), Length::new(0.30));
        let area: Area = b * h;
        let w: SectionModulus = area * h / 6.0;
        let i: SecondMoment = w * h / 2.0;
        let iw: WarpingConstant = i * (h * h) / 4.0;
        assert!((i.get() - 0.15 * 0.30_f64.powi(3) / 12.0).abs() < 1.0e-15);
        assert!(iw.get() > 0.0);
        let fy = Stress::new(235.0e6);
        let n_rd: Force = fy * area;
        let m_rd: Moment = fy * w;
        assert!((n_rd.get() - 235.0e6 * 0.045).abs() < 1.0e-6);
        assert!((m_rd.get() - 235.0e6 * w.get()).abs() < 1.0e-6);
        let json = serde_json::to_string(&h).expect("serialize");
        assert_eq!(json, "0.3");
        assert_eq!(
            serde_json::from_str::<Length>(&json).expect("deserialize"),
            h
        );
    }

    /// Boundary adapters (AGENTS.md R6): lever arm, elastic modulus and
    /// stress-times-second-moment algebra plus the Dimensionless carrier.
    #[test]
    fn dimensionless_and_boundary_adapters() {
        // Moment / lever arm = Force.
        let m = Moment::new(3_000.0);
        let arm = Length::new(2.0);
        let f: Force = m / arm;
        assert!((f.get() - 1_500.0).abs() < 1e-12);
        // W = I / c.
        let i = SecondMoment::new(1.943e-5);
        let w: SectionModulus = i / Length::new(0.1);
        assert!((w.get() - 1.943e-4).abs() < 1e-15);
        // Stress * I = Moment.
        let sigma = Stress::new(100.0e6);
        let m2: Moment = sigma * i;
        assert!((m2.get() - 100.0e6 * 1.943e-5).abs() < 1e-9);
        // Dimensionless carries factors/angles transparently (serde f64).
        let psi = Dimensionless::new(0.75);
        assert_eq!(serde_json::to_string(&psi).expect("serialize"), "0.75");
        assert_eq!(Dimensionless::default().get(), 0.0_f64);
    }
}
