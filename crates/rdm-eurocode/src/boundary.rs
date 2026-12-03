//! Typed SI boundary for the EN 1993 / EN 1990 owners (AGENTS.md R6, Gate G2).
//!
//! Every function here **delegates** to the verified `f64` owner of its clause
//! and converts only at the boundary — no normative expression is re-derived
//! (AGENTS.md R1). The bare-`f64` owners stay public so existing callers are
//! untouched.

use rdm_model::SectionProperties;
use rdm_model::units::{Area, Dimensionless, Force, Length, SecondMoment, SectionModulus, Stress};

use crate::Ec3Error;
use crate::en1993::BucklingCurve;

/// Shear area for major-axis shear `Av` (EN 1993-1-1:6.2.6-Av owner).
///
/// # Errors
///
/// Forwards [`Ec3Error::CheckUnavailable`] from the owner.
pub fn shear_area_major(props: &SectionProperties) -> Result<Area, Ec3Error> {
    crate::en1993::shear_area_major(props).map(Area::new)
}

/// Shear area for minor-axis shear `Av,z` (EN 1993-1-1:6.2.6-Avz owner).
///
/// # Errors
///
/// Forwards [`Ec3Error::CheckUnavailable`] from the owner.
pub fn shear_area_minor(props: &SectionProperties) -> Result<Area, Ec3Error> {
    crate::en1993::shear_area_minor(props).map(Area::new)
}

/// Euler critical force `Ncr = pi^2 E I / Lcr^2` (EN 1993-1-1:6.3.1.2-Ncr
/// owner) with typed stress / second moment / length inputs.
#[must_use]
pub fn euler_critical_force(e: Stress, inertia: SecondMoment, l_cr: Length) -> Force {
    Force::new(crate::en1993::euler_critical_force(
        e.get(),
        inertia.get(),
        l_cr.get(),
    ))
}

/// Non-dimensional slenderness `lambda_bar = sqrt(A fy / Ncr)`
/// (EN 1993-1-1:6.3.1.2-lambdabar owner) with typed inputs.
#[must_use]
pub fn lambda_bar(area: Area, fy: Stress, n_cr: Force) -> Dimensionless {
    Dimensionless::new(crate::en1993::lambda_bar(area.get(), fy.get(), n_cr.get()))
}

/// Flexural buckling reduction factor `chi` (clause owner
/// `EN1993-1-1:6.50`) with a typed dimensionless slenderness.
#[must_use]
pub fn flexural_buckling_chi(curve: BucklingCurve, lambda_bar: Dimensionless) -> Dimensionless {
    Dimensionless::new(crate::en1993::flexural_buckling_chi(
        curve,
        lambda_bar.get(),
    ))
}

/// Design plastic normal resistance `Npl,Rd = A fy / gamma_M0`
/// (EN 1993-1-1:6.19 owner) with typed area / yield stress.
#[must_use]
pub fn plastic_resistance_n_pl_rd(area: Area, fy: Stress) -> Force {
    Force::new(crate::en1993::plastic_resistance_n_pl_rd(
        area.get(),
        fy.get(),
    ))
}

/// Design plastic shear resistance `Vpl,Rd = Av (fy / sqrt(3)) / gamma_M0`
/// (EN 1993-1-1:6.18 owner) with typed shear area / yield stress.
#[must_use]
pub fn plastic_shear_resistance_v_pl_rd(av: Area, fy: Stress) -> Force {
    Force::new(crate::en1993::plastic_shear_resistance_v_pl_rd(
        av.get(),
        fy.get(),
    ))
}

/// Elastic section-modulus wrapper for the typed boundary: `Wel = Iy / c`
/// uses the `SecondMoment / Length` dimensional algebra of
/// [`rdm_model::units`] (no normative content).
#[must_use]
pub fn elastic_modulus_from_inertia(inertia: SecondMoment, fibre: Length) -> SectionModulus {
    inertia / fibre
}

#[cfg(test)]
mod tests {
    use super::*;
    use rdm_model::MaterialProperties;

    fn ipe200() -> SectionProperties {
        crate::profile_catalog()
            .properties("IPE 200")
            .expect("IPE 200")
    }

    fn s235() -> MaterialProperties {
        crate::material_catalog()
            .properties("S235JR")
            .expect("S235")
    }

    // oracle: EN 1993-1-1:2005 §6.2.3/§6.2.6/§6.3.1 closed forms (registry G4)
    #[test]
    fn typed_boundary_matches_f64_owners() {
        let props = ipe200();
        let mat = s235();
        let fy = Stress::new(mat.fy);

        let n_pl = plastic_resistance_n_pl_rd(Area::new(props.a), fy);
        assert!(
            (n_pl.get() - crate::en1993::plastic_resistance_n_pl_rd(props.a, mat.fy)).abs() < 1e-9
        );
        // IPE 200 in S235: 669.28 kN.
        assert!((n_pl.get() - 669_280.0).abs() < 1.0);

        let av = shear_area_major(&props).expect("Av");
        let v_pl = plastic_shear_resistance_v_pl_rd(av, fy);
        assert!(
            (v_pl.get()
                - crate::en1993::shear_area_major(&props).expect("av") * mat.fy
                    / crate::en1993::SQRT_3)
                .abs()
                < 1e-9
        );

        let l_cr = Length::new(4.0);
        let n_cr = euler_critical_force(Stress::new(mat.e), SecondMoment::new(props.iz), l_cr);
        let lam = lambda_bar(Area::new(props.a), fy, n_cr);
        let chi = flexural_buckling_chi(BucklingCurve::B, lam);
        let chi_f64 = crate::en1993::flexural_buckling_chi(BucklingCurve::B, lam.get());
        assert!((chi.get() - chi_f64).abs() < 1e-15);
        assert!(chi.get() > 0.0 && chi.get() <= 1.0);

        let w_el = elastic_modulus_from_inertia(SecondMoment::new(props.iy), Length::new(0.1));
        assert!((w_el.get() - props.iy / 0.1).abs() < 1e-15);
    }
}
