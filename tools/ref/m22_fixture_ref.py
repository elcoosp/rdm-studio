#!/usr/bin/env python3
"""N-version reference generator for the M22 Eurocode 3 fixtures (ROADMAP §5).

Every expected value written to `docs/fixtures/{ec3,manuf}/FX-*.json` is
computed here from the normative closed forms (EN 1993-1-1 / -1-5 / -1-8 /
-1-2), independently of the Rust implementation. The Rust tests compare the
crate outputs against the JSON emitted by this script, so the two
implementations only share the standard, never the code.

Usage:  python3 tools/ref/m22_fixture_ref.py [--out DIR]

Deterministic: no randomness, no network; run twice -> identical bytes.
"""
from __future__ import annotations

import argparse
import json
import math
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
DATA = REPO / "crates" / "rdm-eurocode" / "data"

E_STEEL = 210_000.0  # MPa
G_STEEL = 210_000.0 / 2.6  # MPa — derived like the Rust catalog (E/(2(1+nu)))


def profile(designation: str) -> dict:
    doc = json.loads((DATA / "en10365_profiles.json").read_text())
    for p in doc["profiles"]:
        if p["designation"] == designation:
            return p
    raise SystemExit(f"profile {designation} missing from en10365_profiles.json")


def r6(x: float) -> float:
    """Round to 6 significant decimals (fixture precision)."""
    return float(f"{x:.6g}")


def jdump(obj) -> str:
    return json.dumps(obj, indent=1, sort_keys=True, ensure_ascii=False) + "\n"


# ---------------------------------------------------------------------------
# FX-EC3-LTB — EN 1993-1-1 §6.3.2.2 / §6.3.2.3 worked examples
# ---------------------------------------------------------------------------

def mcr_general(c1, c2, zg, e, g, iz, iw, it, l, kz=1.0, kw=1.0):
    """EN 1993-1-1 §6.3.2.2 closed form (doubly symmetric I):

    Mcr = C1*pi²EIz/L²·(sqrt(kz·kw·Iw/Iz + L²GIt/(pi²EIz) + (C2·zg)²) - C2·zg)
    SI units (m, N, Pa); `iz` = weak-axis inertia.
    """
    pi2 = math.pi ** 2
    base = pi2 * e * iz / (l * l)
    inner = kz * kw * iw / iz + (l * l * g * it) / (pi2 * e * iz) + (c2 * zg) ** 2
    return c1 * base * (math.sqrt(inner) - c2 * zg)


def mcr_eigenvalue(e, g, iz, iw, it, l, n_modes=24):
    """Modal (sine-Galerkin) eigenvalue solution of the coupled LTB equations
    for a simply supported beam under uniform moment — the N-version
    verification of the closed form (§6.3.2.2).  For each sine mode n the
    coupled 2x2 system  EIz d4 u = M d2 phi,  (EIw d4 + GIt d2) phi = M d2 u
    yields M_n = sqrt((EIw d4 + GIt d2)·EIz d4)/d2; Mcr = min_n M_n."""
    vals = []
    for n in range(1, n_modes + 1):
        d2 = (n * math.pi / l) ** 2
        d4 = d2 * d2
        vals.append(math.sqrt((e * iw * d4 + g * it * d2) * e * iz * d4) / d2)
    return min(vals)


def chi_lt_general(lt, alpha):
    """EN 1993-1-1 (6.56), capped at 1.0."""
    phi = 0.5 * (1.0 + alpha * (lt - 0.2) + lt * lt)
    return min(1.0, 1.0 / (phi + math.sqrt(max(phi * phi - lt * lt, 0.0))))


def chi_lt_special(lt, alpha, lt0=0.4, beta=0.75, fz=1.0):
    """EN 1993-1-1 (6.57) + (6.58) with fz (rolled sections)."""
    phi = 0.5 * (1.0 + alpha * (lt - lt0) + beta * lt * lt)
    chi0 = 1.0 / (phi + math.sqrt(max(phi * phi - beta * lt * lt, 0.0)))
    return min(1.0, chi0 / fz)


def fixture_ltb():
    p400 = profile("IPE 400")
    p200 = profile("IPE 200")
    fy = 235e6
    e, g = E_STEEL * 1e6, G_STEEL * 1e6
    cases = []

    # C1: uniform moment, C1 = 1.0, load at shear centre, L = 6 m
    l = 6.0
    mcr = mcr_general(1.0, 0.0, 0.0, e, g, p400["iz"], p400["iw"], p400["it"], l)
    ev = mcr_eigenvalue(e, g, p400["iz"], p400["iw"], p400["it"], l)
    lt = math.sqrt(p400["wpl_y"] * fy / mcr)
    chi = chi_lt_general(lt, 0.34)  # rolled, h/b = 2.22 > 2 -> curve b
    cases.append({
        "id": "C1_uniform_moment",
        "description": "IPE 400, L = 6,0 m, moment uniforme psi = 1,0, charge au centre de cisaillement",
        "profile": "IPE 400", "fy_MPa": 235.0, "length_m": l, "psi": 1.0,
        "c1": 1.0, "c2": 0.0, "zg_m": 0.0, "buckling_curve": "b", "alpha_lt": 0.34,
        "expected": {
            "mcr_Nm": r6(mcr), "mcr_eigenvalue_Nm": r6(ev),
            "mcr_closed_over_eigen": r6(mcr / ev),
            "lambda_lt": r6(lt), "chi_lt": r6(chi),
            "mb_rd_Nm": r6(chi * p400["wpl_y"] * fy),
        },
    })

    # C2: end-moment diagram psi = 0 -> tabulated C1 = 1.77 (Table 6.3 anchors)
    l = 5.0
    mcr2 = mcr_general(1.77, 0.0, 0.0, e, g, p400["iz"], p400["iw"], p400["it"], l)
    lt2 = math.sqrt(p400["wpl_y"] * fy / mcr2)
    cases.append({
        "id": "C2_end_moment_psi0",
        "description": "IPE 400, L = 5,0 m, diagramme linéaire psi = 0 (C1 = 1,77)",
        "profile": "IPE 400", "fy_MPa": 235.0, "length_m": l, "psi": 0.0,
        "c1": 1.77, "c2": 0.0, "zg_m": 0.0, "buckling_curve": "b", "alpha_lt": 0.34,
        "expected": {
            "mcr_Nm": r6(mcr2), "lambda_lt": r6(lt2),
            "chi_lt": r6(chi_lt_general(lt2, 0.34)),
        },
    })

    # C3: UDL psi = 0 with C1 = 1.13, C2 = 0.45, load above (+h/2) / below (-h/2)
    l = 6.0
    mcr_top = mcr_general(1.13, 0.45, p400["h"] / 2.0, e, g,
                          p400["iz"], p400["iw"], p400["it"], l)
    mcr_bot = mcr_general(1.13, 0.45, -p400["h"] / 2.0, e, g,
                          p400["iz"], p400["iw"], p400["it"], l)
    cases.append({
        "id": "C3_udl_load_position",
        "description": "IPE 400, L = 6,0 m, charge répartie (C1 = 1,13, C2 = 0,45), effet de position de charge",
        "profile": "IPE 400", "fy_MPa": 235.0, "length_m": l, "psi": 0.0,
        "c1": 1.13, "c2": 0.45, "zg_m": r6(p400["h"] / 2.0),
        "buckling_curve": "b", "alpha_lt": 0.34,
        "expected": {
            "mcr_top_flange_Nm": r6(mcr_top),
            "mcr_bottom_flange_Nm": r6(mcr_bot),
            "ratio_top_over_bottom": r6(mcr_top / mcr_bot),
        },
    })

    # C4: special method §6.3.2.3, IPE 200, L = 3 m, uniform moment,
    #     kc = 1.0, Lc = Ltz = L -> fz = 1 - 0.5 (kc Lc/Ltz - 0.5)^2
    l = 3.0
    mcr4 = mcr_general(1.0, 0.0, 0.0, e, g, p200["iz"], p200["iw"], p200["it"], l)
    lt4 = math.sqrt(p200["wpl_y"] * fy / mcr4)
    fz = min(1.0, 1.0 - 0.5 * (1.0 * l / l - 0.5) ** 2)
    chi_spec = chi_lt_special(lt4, 0.21, fz=fz)  # rolled h/b = 2.0 -> curve a
    chi_gen = chi_lt_general(lt4, 0.21)
    cases.append({
        "id": "C4_special_method",
        "description": "IPE 200, L = 3,0 m, méthode spéciale 6.3.2.3 (lambda0 = 0,4, beta = 0,75, fz)",
        "profile": "IPE 200", "fy_MPa": 235.0, "length_m": l, "psi": 1.0,
        "c1": 1.0, "c2": 0.0, "zg_m": 0.0, "buckling_curve": "a", "alpha_lt": 0.21,
        "kc": 1.0, "lc_m": l, "ltz_m": l, "fz": r6(fz),
        "expected": {
            "mcr_Nm": r6(mcr4), "lambda_lt": r6(lt4),
            "chi_lt_general": r6(chi_gen),
            "chi_lt_special": r6(chi_spec),
            "mb_rd_special_Nm": r6(chi_spec * p200["wpl_y"] * fy),
        },
    })

    return {
        "fixture": "FX-EC3-LTB",
        "standard": "NF EN 1993-1-1:2005 §6.3.2.2 (6.56), §6.3.2.3 (6.57)-(6.58), Tableaux 6.3-6.6",
        "method": "Formes fermées recalculées par tools/ref/m22_fixture_ref.py ; "
                  "cas C1 vérifié par valeurs propres (Galerkin sinusoïdal, numpy)",
        "gamma_m0": 1.0, "gamma_m1": 1.0,
        "units": {"mcr": "N·m", "mb_rd": "N·m", "length": "m"},
        "cases": cases,
    }


# ---------------------------------------------------------------------------
# FX-EC3-CLASS4 — EN 1993-1-5 §4.4 iterative effective widths
# ---------------------------------------------------------------------------

def k_sigma_internal(psi):
    """EN 1993-1-5 Table 4.1 buckling factor of an internal element."""
    if psi >= 1.0:
        return 4.0
    if psi >= 0.0:
        return 8.2 / (1.05 + psi)
    if psi >= -1.0:
        return 7.81 - 6.29 * psi + 9.78 * psi * psi
    return 5.98 * (1.0 - psi) ** 2


def rho_internal(psi, lam_p):
    """EN 1993-1-5 (4.2)."""
    lim = 0.5 + math.sqrt(max(0.085 - 0.055 * psi, 0.0))
    if lam_p <= lim:
        return 1.0
    return min(1.0, (lam_p - 0.055 * (3.0 + psi)) / lam_p ** 2)


def rho_outstand(lam_p):
    """EN 1993-1-5 (4.3)."""
    if lam_p <= 0.748:
        return 1.0
    return min(1.0, (lam_p - 0.188) / lam_p ** 2)


def fixture_class4():
    """Welded I 620x300x8x10, S235, pure major-axis bending: iterative
    effective widths of the Class 4 outstand flanges and web per §4.4."""
    hw, tw = 0.600, 0.008   # web panel between flanges
    bf, tf = 0.300, 0.010
    fy = 235e6
    eps = 1.0

    c_flange = (bf - tw) / 2.0            # welded: no root radius
    c_web = hw
    af = bf * tf

    # Flange: uniform compression (psi = 1), k_sigma = 0.43 (Table 4.2).
    lam_f = (c_flange / tf) / (28.4 * eps * math.sqrt(0.43))
    rho_f = rho_outstand(lam_f)
    beff_f = rho_f * c_flange             # per outstand

    # Web iteration: psi of the compression edge of the web panel.
    psi = -1.0
    be1 = be2 = rho_w = lam_w = 0.0
    H = hw + 2.0 * tf
    for _ in range(500):
        bc = c_web if psi >= 0.0 else c_web / (1.0 - psi)
        lam_w = (c_web / tw) / (28.4 * eps * math.sqrt(k_sigma_internal(psi)))
        rho_w = rho_internal(psi, lam_w)
        beff = rho_w * bc
        be1 = 0.5 * beff                  # adjacent to the compression flange
        be2 = 0.5 * beff                  # at the neutral axis / far edge
        hc = bc                           # compression zone height (top)
        z2 = tf + be1 + (hc - be1 - be2) + be2 / 2.0
        z_web_tens = tf + hc + (hw - hc) / 2.0
        a_fl_eff = (2.0 * beff_f + tw) * tf
        areas = [(a_fl_eff, tf / 2.0), (be1 * tw, tf + be1 / 2.0),
                 (be2 * tw, z2 if psi < 0.0 else tf + (hc - be2 / 2.0)),
                 ((hw - hc) * tw, z_web_tens), (af, H - tf / 2.0)]
        a_eff = sum(a for a, _ in areas)
        s_top = sum(a * z for a, z in areas)
        z_na = s_top / a_eff
        psi_new = -z_na / (H - z_na)
        if abs(psi_new - psi) < 1e-14:
            psi = psi_new
            break
        psi = psi_new

    # Final effective properties with the converged psi.
    bc = c_web if psi >= 0.0 else c_web / (1.0 - psi)
    lam_w = (c_web / tw) / (28.4 * eps * math.sqrt(k_sigma_internal(psi)))
    rho_w = rho_internal(psi, lam_w)
    beff = rho_w * bc
    be1 = 0.5 * beff
    be2 = 0.5 * beff
    H = hw + 2.0 * tf
    hc = bc
    z2 = tf + be1 + (hc - be1 - be2) + be2 / 2.0
    a_fl_eff = (2.0 * beff_f + tw) * tf
    areas = [(a_fl_eff, tf / 2.0), (be1 * tw, tf + be1 / 2.0),
             (be2 * tw, z2 if psi < 0.0 else tf + (hc - be2 / 2.0)),
             ((hw - hc) * tw, tf + hc + (hw - hc) / 2.0), (af, H - tf / 2.0)]
    a_eff = sum(a for a, _ in areas)
    s_top = sum(a * z for a, z in areas)
    z_na = s_top / a_eff
    i_eff = sum(a * (z - z_na) ** 2 for a, z in areas)
    i_own = ((2.0 * beff_f + tw) * tf ** 3 / 12.0) + (be1 * tw ** 3 / 12.0) \
        + (be2 * tw ** 3 / 12.0) + ((hw - hc) * tw ** 3 / 12.0) \
        + (bf * tf ** 3 / 12.0)
    i_eff += i_own
    w_eff_compression = i_eff / z_na
    w_eff_tension = i_eff / (H - z_na)
    e_n = z_na - H / 2.0

    # Gross reference properties
    a_gross = 2.0 * af + hw * tw
    z_gross = H / 2.0
    i_gross = 2.0 * (bf * tf ** 3 / 12.0 + af * (H / 2.0 - tf / 2.0) ** 2) \
        + hw * tw ** 3 / 12.0

    # --- EN 1993-1-5 §5 shear buckling case (simple post-critical) ---
    # Web hw = 600 mm, tw = 8 mm, S235, no intermediate stiffeners, rigid end
    # posts, eta = 1.2 (EN 1993-1-5 NOTE).
    hw_sb, tw_sb = 0.600, 0.008
    eta_sb = 1.2
    lam_w_sb = (hw_sb / tw_sb) / (86.4 * 1.0)     # (5.3)-(5.4), kw = 1
    if lam_w_sb < 0.83 / eta_sb:
        chi_w_sb = eta_sb
    elif lam_w_sb < 1.08:
        chi_w_sb = 0.83 / lam_w_sb
    else:
        chi_w_sb = 1.37 / (0.7 + lam_w_sb)
    vb_rd_c = chi_w_sb * 235e6 * hw_sb * tw_sb / (math.sqrt(3.0) * 1.0)
    v_limit = eta_sb * 235e6 * hw_sb * tw_sb / math.sqrt(3.0)
    return {
        "fixture": "FX-EC3-CLASS4",
        "standard": "NF EN 1993-1-5:2006 §4.4 (4.1)-(4.4), Tableaux 4.1/4.2, §4.3(3) eN, §4.6 (4.14)",
        "method": "Itération 4.4(4) jusqu'à |Delta psi| < 1e-14 (tools/ref/m22_fixture_ref.py)",
        "gamma_m0": 1.0,
        "section": {
            "description": "I soudé 620x300x8x10 (sans rayon, section soudée)",
            "h_m": r6(H), "b_m": r6(bf), "tw_m": tw, "tf_m": tf,
            "fy_MPa": 235.0, "eps": 1.0,
        },
        "expected": {
            "c_flange_m": r6(c_flange), "c_flange_over_tf": r6(c_flange / tf),
            "c_web_m": r6(c_web), "c_web_over_tw_at_psi1": r6(c_web / tw),
            "lam_bar_p_flange": r6(lam_f), "rho_flange": r6(rho_f),
            "beff_flange_m": r6(beff_f),
            "lam_bar_p_web": r6(lam_w), "psi_web": r6(psi), "rho_web": r6(rho_w),
            "be1_m": r6(be1), "be2_m": r6(be2), "beff_web_m": r6(beff),
            "a_eff_m2": r6(a_eff), "a_gross_m2": r6(a_gross),
            "i_eff_m4": r6(i_eff), "i_gross_m4": r6(i_gross),
            "w_eff_compression_m3": r6(w_eff_compression),
            "w_eff_tension_m3": r6(w_eff_tension),
            "e_n_m": r6(e_n), "z_na_from_top_m": r6(z_na),
        },
        "shear_buckling_1993_1_5_s5": {
            "hw_m": hw_sb, "tw_m": tw_sb, "eta": eta_sb, "end_post": "rigide",
            "expected": {
                "lam_bar_w": r6(lam_w_sb), "chi_w": r6(chi_w_sb),
                "vb_rd_c_N": r6(vb_rd_c), "v_limit_N": r6(v_limit),
            },
        },
    }


# ---------------------------------------------------------------------------
# FX-EC3-ANNEX-AB — EN 1993-1-1 Annex A / Annex B interaction factors
# ---------------------------------------------------------------------------

def cmi0_annex_a2(psi, n_cr_ratio):
    """Table A.2 linear diagram: Cmi,0 = 0.79 + 0.21 psi + 0.36 (psi - 0.33) NEd/Ncr,i."""
    return 0.79 + 0.21 * psi + 0.36 * (psi - 0.33) * n_cr_ratio


def cm_annex_b3(psi):
    """Table B.3 linear moment diagram (-1 <= psi <= 1): Cm = 0.6 + 0.4 psi >= 0.4."""
    return max(0.4, 0.6 + 0.4 * psi)


def flexural_chi(curve_alpha, lam_bar):
    """EN 1993-1-1 (6.49)."""
    phi = 0.5 * (1.0 + curve_alpha * (lam_bar - 0.2) + lam_bar * lam_bar)
    return min(1.0, 1.0 / (phi + math.sqrt(max(phi * phi - lam_bar * lam_bar, 0.0))))


def fixture_annex_ab():
    """HEA 240 column, S235, L = 4.0 m (pinned-pinned), NEd = -800 kN,
    MyEd = +120 kN·m, MzEd = +12 kN·m, laterally unrestrained along the span,
    uniform (non-sway) moment diagram psi = 1.0 about both axes."""
    p = profile("HEA 240")
    fy = 235e6
    e, g = E_STEEL * 1e6, G_STEEL * 1e6
    l = 4.0
    n_ed = -800e3
    my_ed = 120e3
    mz_ed = 12e3
    # HEA 240: h/b = 0.97 <= 1.2, tf <= 100 mm -> curves c/c (Table 6.2)
    n_cr_y = math.pi ** 2 * e * p["iy"] / l ** 2
    n_cr_z = math.pi ** 2 * e * p["iz"] / l ** 2
    lam_y = math.sqrt(p["a"] * fy / n_cr_y)
    lam_z = math.sqrt(p["a"] * fy / n_cr_z)
    chi_y = flexural_chi(0.49, lam_y)   # curve c
    chi_z = flexural_chi(0.49, lam_z)
    n_b_rd_y = chi_y * p["a"] * fy      # gamma_M1 = 1.0
    n_b_rd_z = chi_z * p["a"] * fy
    # LTB of the unrestrained column under MyEd (h/b = 0.97 <= 2 -> curve a)
    mcr = mcr_general(1.0, 0.0, 0.0, e, g, p["iz"], p["iw"], p["it"], l)
    lam_lt = math.sqrt(p["wpl_y"] * fy / mcr)
    chi_lt = chi_lt_general(lam_lt, 0.21)
    m_pl_y_rd = p["wpl_y"] * fy
    m_pl_z_rd = p["wpl_z"] * fy

    wy = min(p["wpl_y"] / p["wel_y"], 1.5)
    wz = min(p["wpl_z"] / p["wel_z"], 1.5)
    n_pl_rd = p["a"] * fy
    n_pl_ratio = abs(n_ed) / n_pl_rd          # npl (gamma_M0 = 1.0)
    lam_max = max(lam_y, lam_z)
    a_lt = 1.0 - p["it"] / p["iy"]            # >= 0
    n_cr_t = (g * p["it"] + math.pi ** 2 * e * p["iw"] / l ** 2) / (p["iy"] + p["iz"])

    # --- Annex A (Table A.1, plastic class 1) --------------------------------
    psi = 1.0
    n_ratio_y = abs(n_ed) / n_cr_y
    n_ratio_z = abs(n_ed) / n_cr_z
    cmy0 = cmi0_annex_a2(psi, n_ratio_y)
    cmz0 = cmi0_annex_a2(psi, n_ratio_z)
    cmlt = max(1.0, cmy0 ** 2
               * a_lt / math.sqrt((1.0 - n_ratio_y) * (1.0 - n_ratio_z)))
    # lambda0 = lambda_lt for uniform moment (psi = 1)
    lam0 = lam_lt
    # lambda-bar > 0.2 sqrt(C1) with C1 = kc^2 = 1.0 -> Cmy/Cmz corrections
    thr = 0.2 * math.sqrt(1.0)
    cmy = cmz = cmy0 if False else (cmy0 if lam_max <= thr
                                    else cmy0 + (1.0 - cmy0)
                                    * math.sqrt(eps_y(my_ed, n_ed, p, fy)) * a_lt
                                    / (1.0 + math.sqrt(eps_y(my_ed, n_ed, p, fy)) * a_lt))
    # eps_y = MyEd/NEd * A/Wel,y for class 1..3
    eps_y_val = abs(my_ed / n_ed) * p["a"] / p["wel_y"]

    def cm_a(cm0, eps_val, a_val):
        return cm0 + (1.0 - cm0) * math.sqrt(eps_val) * a_val / (1.0 + math.sqrt(eps_val) * a_val)

    cmy = cm_a(cmy0, eps_y_val, a_lt)
    cmz = cmz0
    cmlt = cmy0 ** 2 * a_lt / math.sqrt((1.0 - n_ratio_y) * (1.0 - n_ratio_z))
    cmlt = max(1.0, cmlt)

    mu_y = (1.0 - n_ratio_y) / (1.0 - chi_y * n_ratio_y)
    mu_z = (1.0 - n_ratio_z) / (1.0 - chi_z * n_ratio_z)
    b_lt = 0.5 * a_lt * lam0 ** 2 / chi_lt * (abs(my_ed) / m_pl_y_rd) * (abs(mz_ed) / m_pl_z_rd)
    c_lt = 10.0 * a_lt * lam0 ** 2 / (5.0 + lam0 ** 4) * (abs(my_ed) / m_pl_y_rd)
    d_lt = 2.0 * a_lt * lam0 / (0.1 + lam0 ** 4) * (abs(my_ed) / m_pl_y_rd) \
        * (abs(mz_ed) / m_pl_z_rd)
    e_lt = 1.7 * a_lt * lam0 / (0.1 + lam0 ** 4) * (abs(my_ed) / m_pl_y_rd)
    cyy = max(p["wel_y"] / p["wpl_y"],
              1.0 + (wy - 1.0) * ((2.0 - 1.6 / wy * cmy ** 2 * lam_max
                                   - 1.6 / wy * cmy ** 2 * lam_max ** 2) * n_pl_ratio - b_lt))
    # Czy for kyz (wz / Cmz pairing) and Czy for kzy (wy / Cmy pairing)
    czy_yz = max(0.6 * math.sqrt(wz / wy) * p["wel_z"] / p["wpl_z"],
                 1.0 + (wz - 1.0) * ((2.0 - 14.0 * cmz ** 2 * lam_max ** 2 / wz ** 5) * n_pl_ratio - c_lt))
    czy_zy = max(0.6 * math.sqrt(wy / wz) * p["wel_y"] / p["wpl_y"],
                 1.0 + (wy - 1.0) * ((2.0 - 14.0 * cmy ** 2 * lam_max ** 2 / wy ** 5) * n_pl_ratio - d_lt))
    czz = max(p["wel_z"] / p["wpl_z"],
              1.0 + (wz - 1.0) * ((2.0 - 1.6 / wz * cmz ** 2 * lam_max
                                   - 1.6 / wz * cmz ** 2 * lam_max ** 2 - e_lt) * n_pl_ratio))

    kyy_a = cmy * cmlt * mu_y / (1.0 - n_ratio_y) / cyy
    kyz_a = cmz * mu_y / (1.0 - n_ratio_z) / czy_yz - 0.6 * math.sqrt(wz / wy)
    kzy_a = cmy * cmlt * mu_z / (1.0 - n_ratio_y) / czy_zy - 0.6 * math.sqrt(wy / wz)
    kzz_a = cmz * mu_z / (1.0 - n_ratio_z) / czz

    # --- Annex B (Tables B.1-B.3, plastic class 1, torsion susceptible) ------
    cmy_b = cm_annex_b3(psi)
    cmz_b = cm_annex_b3(psi)
    cmlt_b = cm_annex_b3(psi)   # uniform moment between braces -> 0.6+0.4 psi
    n_y = abs(n_ed) / n_b_rd_y
    n_z = abs(n_ed) / n_b_rd_z
    kyy_b = min(cmy_b * (1.0 + (lam_y - 0.2) * n_y),
                cmy_b * (1.0 + 0.8 * n_y))
    kzz_b = min(cmz_b * (1.0 + (2.0 * lam_z - 0.6) * n_z),
                cmz_b * (1.0 + 1.4 * n_z))
    kyz_b = 0.6 * kzz_b                      # plastic I-section (Table B.1)
    if lam_z < 0.4:
        kzy_b = min(0.6 + lam_z,
                    1.0 - 0.1 * lam_z * abs(n_ed) / n_b_rd_z / cmlt_b)
    else:
        kzy_b = max(1.0 - 0.1 * lam_z * abs(n_ed) / (cmlt_b * n_b_rd_z),
                    1.0 - 0.1 * abs(n_ed) / (cmlt_b * n_b_rd_z))
        kzy_b = max(kzy_b, 1.0 - 0.1 * lam_z * abs(n_ed) / (cmlt_b * n_b_rd_z))
    # Eq. 6.61 / 6.62 utilizations for both annexes
    def utilization(kyy, kyz, kzy, kzz):
        # (6.61): buckling about y -> kyy (My) + kyz (Mz);
        # (6.62): buckling about z -> kzy (My / Mb,Rd) + kzz (Mz).
        u61 = (abs(n_ed) / n_b_rd_y + kyy * abs(my_ed) / m_pl_y_rd
               + kyz * abs(mz_ed) / m_pl_z_rd)
        u62 = (abs(n_ed) / n_b_rd_z + kzy * abs(my_ed) / (chi_lt * m_pl_y_rd)
               + kzz * abs(mz_ed) / m_pl_z_rd)
        return {"eq_6_61": r6(u61), "eq_6_62": r6(u62)}

    return {
        "fixture": "FX-EC3-ANNEX-AB",
        "standard": "NF EN 1993-1-1:2005 Annexe A (Tableaux A.1/A.2) et Annexe B (Tableaux B.1-B.3), §6.3.3 (6.61)/(6.62)",
        "method": "Facteurs recalculés par tools/ref/m22_fixture_ref.py, indépendamment du Rust",
        "gamma_m0": 1.0, "gamma_m1": 1.0,
        "case": {
            "profile": "HEA 240", "fy_MPa": 235.0, "length_m": l,
            "n_ed_N": n_ed, "my_ed_Nm": my_ed, "mz_ed_Nm": mz_ed,
            "psi": 1.0, "buckling_curves": "c/c", "ltb_curve": "a",
            "sway_mode": False,
        },
        "intermediate": {
            "n_cr_y_N": r6(n_cr_y), "n_cr_z_N": r6(n_cr_z), "n_cr_t_N": r6(n_cr_t),
            "lambda_bar_y": r6(lam_y), "lambda_bar_z": r6(lam_z),
            "lambda_bar_lt": r6(lam_lt), "chi_y": r6(chi_y), "chi_z": r6(chi_z),
            "chi_lt": r6(chi_lt), "mcr_Nm": r6(mcr),
            "a_lt": r6(a_lt), "wy": r6(wy), "wz": r6(wz), "n_pl_ratio": r6(n_pl_ratio),
            "cmy_annex_a": r6(cmy), "cmz_annex_a": r6(cmz), "cmlt_annex_a": r6(cmlt),
            "cyy": r6(cyy), "czy_yz": r6(czy_yz), "czy_zy": r6(czy_zy), "czz": r6(czz),
            "cmy_annex_b": r6(cmy_b), "cmz_annex_b": r6(cmz_b), "cmlt_annex_b": r6(cmlt_b),
        },
        "expected": {
            "annex_a": {"kyy": r6(kyy_a), "kyz": r6(kyz_a), "kzy": r6(kzy_a),
                        "kzz": r6(kzz_a), **utilization(kyy_a, kyz_a, kzy_a, kzz_a)},
            "annex_b": {"kyy": r6(kyy_b), "kyz": r6(kyz_b), "kzy": r6(kzy_b),
                        "kzz": r6(kzz_b), **utilization(kyy_b, kyz_b, kzy_b, kzz_b)},
        },
    }


def eps_y(my_ed, n_ed, p, fy):
    return abs(my_ed / n_ed) * p["a"] / p["wel_y"]


# ---------------------------------------------------------------------------
# FX-EC3-ANNEX-BB — portal rafter / haunch stable lengths (BB.3)
# ---------------------------------------------------------------------------

def fixture_annex_bb():
    """Portal rafter IPE 450, S275: Annex BB stable lengths with a plastic
    hinge, tension-flange (purlin) restraint, linear moment gradient."""
    p = profile("IPE 450")
    fy_mn2 = 275.0                     # S275 (N/mm2)
    e_mn2 = E_STEEL                    # 210000 N/mm2
    g_mn2 = G_STEEL                    # 81000 N/mm2
    n_mm = 120_000.0                   # axial compression (N)
    a_mm = 30.0                        # purlin centroid offset (mm)
    lt_mm = 2100.0                     # spacing between torsional restraints (mm)
    psi_t = 0.0                        # hinge moment at one end, zero at the other
    c1 = 1.0                           # uniform moment between adjacent restraints

    a_mm2 = p["a"] * 1e6
    it_mm4 = p["it"] * 1e12
    iy_mm4 = p["iy"] * 1e12
    iw_mm6 = p["iw"] * 1e18
    iz_mm = math.sqrt(p["iz"] / p["a"]) * 1e3      # radius of gyration (mm)
    wpl_mm3 = p["wpl_y"] * 1e9
    h_mm = p["h"] * 1e3
    tf_mm = p["tf"] * 1e3

    # BB.5 — stable length between adjacent lateral restraints (Lm)
    lm_mm = 38.0 * iz_mm / math.sqrt(
        n_mm / (57.4 * a_mm2)
        + (1.0 / 756.0) * c1 ** 2 * (wpl_mm3 ** 2 / (a_mm2 * it_mm4))
        * (fy_mn2 / 235.0) ** 2)

    # BB.6 — stable length under constant moment between torsional restraints (Lk)
    lk_mm = ((5.4 + 600.0 * fy_mn2 / e_mn2) * (h_mm / tf_mm) * iz_mm) \
        / math.sqrt(5.4 * (fy_mn2 / e_mn2) * (h_mm / tf_mm) ** 2 - 1.0)

    # BB.3.3.1 — Cm (BB.13), eta = NcrE / NcrT, NcrT per SCI P399 C.4
    i_s2 = (iy_mm4 / a_mm2) + (p["iz"] * 1e12 / a_mm2) + a_mm ** 2
    ncr_t = (1.0 / i_s2) * (math.pi ** 2 * e_mn2 * (p["iz"] * 1e12) * a_mm ** 2
                            / lt_mm ** 2
                            + math.pi ** 2 * e_mn2 * iw_mm6 / lt_mm ** 2
                            + g_mn2 * it_mm4)
    ncr_e = math.pi ** 2 * e_mn2 * (p["iz"] * 1e12) / lt_mm ** 2
    eta = ncr_e / ncr_t
    b0 = (1.0 + 10.0 * eta) / (1.0 + 20.0 * eta)
    b1 = 5.0 * math.sqrt(eta) / (math.pi + 10.0 * math.sqrt(eta))
    b2 = 0.5 / (1.0 + math.pi * math.sqrt(eta)) - 0.5 / (1.0 + 20.0 * eta)
    cm = min(2.7, 1.0 / (b0 + b1 * psi_t + b2 * psi_t ** 2))

    # BB.7 — Ls between torsional restraints under linear gradient + axial
    n_ratio = n_mm / (a_mm2 * fy_mn2)
    m_pl = wpl_mm3 * fy_mn2
    m_n_y_rk = m_pl * (1.0 - n_ratio) / (1.0 - 0.5 * n_ratio)
    ls_mm = math.sqrt(cm) * lk_mm * math.sqrt(m_pl / (m_n_y_rk + a_mm * n_mm))

    return {
        "fixture": "FX-EC3-ANNEX-BB",
        "standard": "NF EN 1993-1-1:2005 Annexe BB.3.1.1 (BB.5), BB.3.1.2 (BB.6)-(BB.7), "
                    "BB.3.3.1 (BB.13); NcrT verifie SCI P399 Annexe C.4",
        "method": "Stable lengths recalculees par tools/ref/m22_fixture_ref.py",
        "case": {
            "profile": "IPE 450", "fy_MPa": 275.0,
            "n_ed_N": n_mm, "psi_t": psi_t, "a_offset_mm": a_mm,
            "lt_torsional_spacing_mm": lt_mm,
            "hinge_restraint": "semelle tendue (pannes) + refent lateral au niveau de la rotule plastique",
        },
        "intermediate": {
            "iz_gyr_mm": r6(iz_mm), "i_s2_mm2": r6(i_s2),
            "ncr_t_N": r6(ncr_t), "ncr_e_N": r6(ncr_e), "eta": r6(eta),
            "b0": r6(b0), "b1": r6(b1), "b2": r6(b2),
            "n_ratio": r6(n_ratio), "m_pl_y_rk_Nmm": r6(m_pl),
            "m_n_y_rk_Nmm": r6(m_n_y_rk),
        },
        "expected": {
            "lm_mm": r6(lm_mm), "lk_mm": r6(lk_mm), "cm": r6(cm),
            "ls_mm": r6(ls_mm),
            "lm_m": r6(lm_mm / 1e3), "lk_m": r6(lk_mm / 1e3), "ls_m": r6(ls_mm / 1e3),
        },
    }


# ---------------------------------------------------------------------------
# FX-EC3-BASE / FX-EC3-ENDPLATE — EN 1993-1-8 joints and bases
# ---------------------------------------------------------------------------

def t_stub_tension(leff, tp, fy, m, n_bolt, ft_bolt_rd):
    """EN 1993-1-8 Table 6.2 T-stub with prying (modes 1/2/3)."""
    gm0 = 1.0
    mpl = leff * tp ** 2 * fy / (4.0 * gm0)
    ft1 = 4.0 * mpl / m
    ft2 = (2.0 * mpl + n_bolt * ft_bolt_rd) / (m + n_bolt)
    ft3 = n_bolt * ft_bolt_rd
    modes = {"mode_1": ft1, "mode_2": ft2, "mode_3": ft3}
    governing = min(modes, key=modes.get)
    return governing, modes[governing], modes


def t_stub_no_prying(leff, tp, fy, m):
    mpl = leff * tp ** 2 * fy / 4.0
    return 2.0 * mpl / m


def fixture_base():
    """Pinned base plate (T-stub in compression) and fixed base (lever arm +
    anchors), EN 1993-1-8 6.2.5 / 6.2.6.9-6.2.6.12."""
    col = profile("HEA 200")
    fy = 235e6
    bp, bl, tp = 0.320, 0.240, 0.020
    fcd = 25e6 / 1.5
    beta_j = 2.0 / 3.0
    ratio_ac1 = 2.0
    fjd = min(beta_j * fcd * math.sqrt(ratio_ac1), 3.0 * beta_j * fcd)
    c = tp * math.sqrt(fy / (3.0 * fjd))          # (6.5)
    n_ed = 500e3
    leff_zone = min(col["b"] + 2.0 * c, 0.5 * bl + 2.0 * c)
    beff_zone = min(col["h"] + 2.0 * c, bp)
    f_c_pl_rd = fjd * beff_zone * leff_zone * 2.0  # two flange zones
    c_b = (bp - col["b"]) / 2.0 - c
    m_cant = fjd * c_b * c_b / 2.0
    m_pl_plate = tp * tp * fy / 4.0
    util_plate = m_cant / m_pl_plate

    m_ed = 120e3
    n_ed_f = 250e3
    as_bolt, fub, fyb = 353e-6, 800e6, 640e6
    ft_b_rd = 0.9 * as_bolt * fub / 1.25
    fv_b_rd1 = 0.5 * as_bolt * fub / 1.25
    fv_b_rd2 = (0.44 - 0.0003 * fyb) * as_bolt * fub / 1.25
    fv_b_rd = min(fv_b_rd1, fv_b_rd2)
    beff_f = min(col["b"] + 2.0 * c, bp)
    y = n_ed_f / (fjd * beff_f)
    z = 0.260 - y / 2.0
    ft_anchors = m_ed / z
    ft_per_anchor = ft_anchors / 2.0
    util_anchor = ft_per_anchor / ft_b_rd
    ft_plate_rd = t_stub_no_prying(beff_f, tp, fy, 0.040) * 2.0
    return {
        "fixture": "FX-EC3-BASE",
        "standard": "NF EN 1993-1-8:2005 6.2.2 (6.2)/(6.3), 6.2.4 Table 6.2, 6.2.5 (6.4)-(6.6), 6.2.6.9-6.2.6.12",
        "method": "Resistances recalculees par tools/ref/m22_fixture_ref.py",
        "gamma_m0": 1.0, "gamma_m1": 1.0, "gamma_m2": 1.25,
        "materials": {"concrete": "C25/30", "fcd_MPa": r6(fcd), "beta_j": r6(beta_j),
                      "steel_plate": "S235", "anchor": "M24 8.8 (ISO 898-1)"},
        "geometry": {"plate_bp_m": bp, "plate_bl_m": bl, "plate_tp_m": tp,
                     "column": "HEA 200"},
        "cases": [
            {
                "id": "pinned_base",
                "description": "Pied articule HEA 200, NEd = 500 kN, semelle 320x240x20",
                "n_ed_N": n_ed, "m_ed_Nm": 0.0,
                "expected": {
                    "fjd_Pa": r6(fjd), "c_m": r6(c),
                    "leff_zone_m": r6(leff_zone), "beff_zone_m": r6(beff_zone),
                    "fc_pl_rd_N": r6(f_c_pl_rd),
                    "m_cant_Nm": r6(m_cant), "m_pl_plate_Nm": r6(m_pl_plate),
                    "util_plate": r6(util_plate),
                },
            },
            {
                "id": "fixed_base",
                "description": "Pied encastre HEA 200, MEd = 120 kN.m, NEd = 250 kN, 2 ancrages M24",
                "n_ed_N": n_ed_f, "m_ed_Nm": m_ed,
                "expected": {
                    "beff_f_m": r6(beff_f), "y_m": r6(y), "z_m": r6(z),
                    "ft_anchors_N": r6(ft_anchors), "ft_per_anchor_N": r6(ft_per_anchor),
                    "ft_b_rd_N": r6(ft_b_rd), "fv_b_rd_N": r6(fv_b_rd),
                    "util_anchor": r6(util_anchor),
                    "ft_plate_rd_N": r6(ft_plate_rd),
                },
            },
        ],
    }


def fixture_endplate():
    """Replica of the public JRC workshop worked example (Weynand, "Design of
    steel buildings with worked examples", Brussels 16-17 Oct 2014, joints
    module): extended end plate HEB140 / IPE220 / M16 8.8, component method.
    Published values: Mj,Rd = 22.91 kN·m, Sj,ini = 6234 kN·m/rad."""
    # geometry (mm)
    tfc, twc, rc = 12.0, 7.0, 12.0          # HEB140 flange/web/radius
    hwc = 140.0 - 2.0 * tfc - 2.0 * rc      # 92 mm
    avc = 4295.6 - 2.0 * 140.0 * tfc + (twc + 2.0 * rc) * tfc   # 1307.6 mm2
    tfb = 9.2                                # IPE220 flange
    hb = 220.0
    tp = 15.0
    w_spacing = 80.0                          # column-side bolt rows spacing
    m = (w_spacing - twc) / 2.0 - 0.8 * rc    # 26.9 mm (column flange lever arm)
    e_col = (140.0 - w_spacing) / 2.0          # 30 mm
    mp = 33.66                                # end-plate lever arm (extended row)
    ep_edge = 30.0                            # extended-part edge distance
    ex = 33.66                                # alpha chart input
    p_row = 60.0                              # bolt-row pitch
    u = 10.0
    bp_width = 140.0 + 2.0 * ep_edge
    z = hb + u - tfb / 2.0 - p_row            # 165.4 mm lever arm
    # bolts M16 8.8
    as_b, fub = 157.0, 800.0                  # mm2, N/mm2
    bt_rd = 0.9 * as_b * fub / 1.25           # 90.43 kN
    lbolt = tfc + tp + 0.5 * (10.0 + 14.8) + 2.0 * 4.0   # 47.4 mm
    # material
    fy = 235.0
    e_mod = 210_000.0
    # effective lengths
    # column flange (Table 6.4, row considered individually)
    leff_cp_fl = 2.0 * math.pi * m
    leff_nc_fl = 4.0 * m + 1.25 * e_col
    leff_fl = min(leff_nc_fl, leff_cp_fl)     # 145.10 mm
    # end plate (Table 6.6, row outside the tension flange)
    alpha = 5.5                                # Figure 6.11 (lambda1, lambda2)
    leff_cp_ep = min(2.0 * math.pi * mp, math.pi * mp + w_spacing)
    leff_nc_ep = min(4.0 * mp + 1.25 * ex,
                     ep_edge + 2.0 * mp + 0.625 * ex,
                     0.5 * bp_width + 2.0 * mp + 0.625 * ex)
    leff_ep = min(alpha * mp, leff_cp_ep)      # 185.0 mm
    # plastic moments per mm of effective length
    mpl_fc = 0.25 * tfc ** 2 * fy / 1.0        # 8460 Nmm/mm
    mpl_p = 0.25 * tp ** 2 * fy / 1.0          # 13218.75 Nmm/mm
    n_p = min(ep_edge, 1.25 * mp, e_col)       # 30 mm
    # component resistances (kN) — omega = 1.0 assumed (see fixture note)
    frd1 = 0.9 * avc * fy / (math.sqrt(3.0) * 1.0)          # web shear
    beff_cwc = min(tfb + 2.0 * math.sqrt(2.0) * 5.0 + 2.0 * tp + 5.0 * (tfc + rc),
                   tfb + math.sqrt(2.0) * 5.0 + tp + u + 5.0 * (tfc + rc))
    frd2 = beff_cwc * twc * fy / 1.0
    frd3 = leff_fl * twc * fy / 1.0
    frd4_1 = 4.0 * leff_fl * mpl_fc / m
    frd4_2 = (2.0 * leff_fl * mpl_fc + 2.0 * bt_rd * n_p) / (m + n_p)
    frd4_3 = 2.0 * bt_rd
    frd4 = min(frd4_1, frd4_2, frd4_3)
    frd5_1 = 4.0 * leff_ep * mpl_p / mp
    frd5_2 = (2.0 * leff_ep * mpl_p + 2.0 * bt_rd * n_p) / (mp + n_p)
    frd5_3 = frd4_3
    frd5 = min(frd5_1, frd5_2, frd5_3)
    frd7 = 318.2e3                              # beam flange+web compression (published)
    frd_n = min(frd1, frd2, frd3, frd4, frd5, frd4_3, frd7)
    m_j_rd = frd_n * z / 1e6                    # kNm
    # stiffness coefficients (Table 6.11, mm)
    k1 = 0.38 * avc / z
    k2 = 0.7 * beff_cwc * twc / hwc
    k3 = 0.7 * leff_fl * twc / hwc
    k4 = 0.9 * leff_fl * tfc ** 3 / m ** 3
    k5 = 0.9 * leff_ep * tp ** 3 / mp ** 3
    k10 = 1.6 * as_b / lbolt
    inv_sum = 1.0 / k1 + 1.0 / k2 + 1.0 / k3 + 1.0 / k4 + 1.0 / k5 + 1.0 / k10
    s_j_ini_nmm = e_mod * z * z / inv_sum       # N·mm
    s_j_ini = s_j_ini_nmm / 1e6                 # kNm/rad
    # classification 5.2.2.5 (unbraced frame, Lb = 4800 mm)
    lb_beam = 4800.0
    iy_b = 1.209e7                              # IPE220 Iy (mm4)
    e_i_b = e_mod * iy_b
    limit_rigid = 25.0 * e_i_b / lb_beam / 1e6  # kNm/rad
    limit_pinned = 0.5 * e_i_b / lb_beam / 1e6
    if s_j_ini >= limit_rigid:
        cls = "rigide"
    elif s_j_ini <= limit_pinned:
        cls = "articulee"
    else:
        cls = "semi-rigide"
    return {
        "fixture": "FX-EC3-ENDPLATE",
        "standard": "NF EN 1993-1-8:2005 6.2.4 (Table 6.2), Tableaux 6.4/6.6, 6.2.6.1-6.2.6.7, "
                    "Tableau 6.11, 6.3.3 (6.29)-(6.31), 5.2.2.5",
        "source": "JRC workshop 'Design of steel buildings with worked examples' (Weynand et al.), "
                  "Brussels 16-17 Oct 2014, joints module worked example",
        "published_expected": {"m_j_rd_kNm": 22.91, "s_j_ini_kNm_per_rad": 6234},
        "gamma_m0": 1.0, "gamma_m1": 1.0, "gamma_m2": 1.25,
        "case": {
            "column": "HEB140", "beam": "IPE220", "bolt": "M16 8.8 (2 per row)",
            "end_plate_tp_mm": tp, "m_mm": r6(m), "e_mm": r6(e_col),
            "mp_mm": mp, "ep_edge_mm": ep_edge, "alpha": alpha,
            "lever_arm_z_mm": r6(z), "bolt_elongation_lb_mm": r6(lbolt),
            "avc_mm2": r6(avc), "hwc_mm": r6(hwc), "beam_Lb_mm": lb_beam,
            "omega_assumption": 1.0,
        },
        "intermediate": {
            "leff_fl_cp_mm": r6(leff_cp_fl), "leff_fl_nc_mm": r6(leff_nc_fl),
            "leff_fl_mm": r6(leff_fl),
            "leff_ep_cp_mm": r6(leff_cp_ep), "leff_ep_nc_mm": r6(leff_nc_ep),
            "leff_ep_mm": r6(leff_ep),
            "beff_cwc_mm": r6(beff_cwc),
            "mpl_fc_Nmm_per_mm": r6(mpl_fc), "mpl_p_Nmm_per_mm": r6(mpl_p),
            "frd4_modes_kN": {"mode_1": r6(frd4_1 / 1e3), "mode_2": r6(frd4_2 / 1e3),
                              "mode_3": r6(frd4_3 / 1e3)},
            "frd5_modes_kN": {"mode_1": r6(frd5_1 / 1e3), "mode_2": r6(frd5_2 / 1e3),
                              "mode_3": r6(frd5_3 / 1e3)},
            "k1_mm": r6(k1), "k2_mm": r6(k2), "k3_mm": r6(k3),
            "k4_mm": r6(k4), "k5_mm": r6(k5), "k10_mm": r6(k10),
            "inv_sum_1_over_mm": r6(inv_sum),
        },
        "expected": {
            "bt_rd_kN": r6(bt_rd / 1e3),
            "frd4_kN": r6(frd4 / 1e3), "frd5_kN": r6(frd5 / 1e3),
            "frd_governing_kN": r6(frd_n / 1e3),
            "m_j_rd_Nm": r6(m_j_rd * 1e3),
            "s_j_ini_Nm_per_rad": r6(s_j_ini * 1e3),
            "classification": cls,
            "limit_rigid_kNm_per_rad": r6(limit_rigid),
            "limit_pinned_kNm_per_rad": r6(limit_pinned),
        },
    }


def gamma_k(b0, t0):
    return b0 / (2.0 * t0)


def fixture_rhs_joints():
    """EN 1993-1-8 section 7 welded RHS joints: validity ranges, T/X chord
    face, K-gap chord face + chord shear, with refusal reasons."""
    fy0 = 235e6
    gm5 = 1.0
    cases = []

    b0, h0, t0 = 0.120, 0.120, 0.006
    b1, h1, t1 = 0.060, 0.060, 0.003
    beta = b1 / b0
    chord_face = fy0 * t0 ** 2 / ((1.0 - beta)) * (2.0 * beta + 4.0 * math.sqrt(1.0 - beta)) / gm5
    punching = 0.58 * fy0 * t0 * (2.0 * b1 + 2.0 * h1 - 4.0 * t1) / gm5
    cases.append({
        "id": "T_joint_60x60_on_120x120",
        "type": "T", "chord_m": [b0, h0, t0], "brace_m": [b1, h1, t1],
        "theta_deg": 90.0, "beta": r6(beta), "gamma": r6(gamma_k(b0, t0)), "n": 0.0,
        "valid": True, "refusal_reason": None,
        "expected": {"kn": 1.0, "chord_face_N": r6(chord_face),
                     "punching_N": r6(punching),
                     "governing_N": r6(min(chord_face, punching))},
    })

    b1x, h1x, t1x = 0.090, 0.090, 0.003
    betax = b1x / b0
    nx = 0.25
    knx = min((betax - 0.4 * nx) / betax, 1.0)
    chord_face_x = knx * fy0 * t0 ** 2 / (1.0 - betax) \
        * (2.0 * betax + 4.0 * math.sqrt(1.0 - betax))
    cases.append({
        "id": "X_joint_90x90_preloaded",
        "type": "X", "chord_m": [b0, h0, t0], "brace_m": [b1x, h1x, t1x],
        "theta_deg": 90.0, "beta": r6(betax), "gamma": r6(gamma_k(b0, t0)), "n": nx,
        "valid": True, "refusal_reason": None,
        "expected": {"kn": r6(knx), "chord_face_N": r6(chord_face_x),
                     "governing_N": r6(chord_face_x)},
    })

    b0k, h0k, t0k = 0.120, 0.120, 0.005
    b1k, h1k, t1k = 0.050, 0.050, 0.0025
    betak = b1k / b0k
    gk = 0.025
    thetak = math.radians(45.0)
    alphak = 1.0 / math.sqrt(1.0 + 4.0 * gk ** 2 / (3.0 * t0k ** 2))
    avk = (2.0 * h0k + alphak * b0k) * t0k
    chord_face_k = 8.9 * gamma_k(b0k, t0k) ** 0.5 * fy0 * t0k ** 2 \
        / math.sin(thetak) * ((b1k + b1k) / (2.0 * b0k))
    n0_ed = 100e3
    a0k = 2.0 * (b0k + h0k) * t0k - 4.0 * t0k ** 2
    v_max = avk * fy0 / math.sqrt(3.0) \
        * math.sqrt(max(0.0, 1.0 - (n0_ed / (a0k * fy0)) ** 2))
    cases.append({
        "id": "K_gap_45deg",
        "type": "K", "chord_m": [b0k, h0k, t0k], "brace_m": [b1k, h1k, t1k],
        "theta_deg": 45.0, "gap_m": gk, "beta": r6(betak),
        "gamma": r6(gamma_k(b0k, t0k)), "n": 0.0,
        "n0_ed_N": n0_ed,
        "valid": True, "refusal_reason": None,
        "expected": {"alpha": r6(alphak), "av_m2": r6(avk),
                     "chord_face_N": r6(chord_face_k),
                     "v_chord_shear_N": r6(v_max)},
    })

    cases.append({
        "id": "K_gap_invalid_too_small",
        "type": "K", "chord_m": [b0k, h0k, t0k], "brace_m": [b1k, h1k, t1k],
        "theta_deg": 45.0, "gap_m": 0.004,
        "valid": False,
        "refusal_reason": "gap 4 mm < t1 + t2 = 5 mm (EN 1993-1-8 Tableau 7.1)",
    })
    cases.append({
        "id": "T_joint_invalid_slender_brace",
        "type": "T", "chord_m": [b0, h0, t0], "brace_m": [0.072, 0.072, 0.002],
        "theta_deg": 90.0,
        "valid": False,
        "refusal_reason": "b1/t1 = 36 > 35 (EN 1993-1-8 Tableau 7.1)",
    })
    return {
        "fixture": "FX-EC3-RHS-JOINTS",
        "standard": "NF EN 1993-1-8:2005 7.2 (Tableau 7.1), 7.4 (Tableaux 7.10-7.12)",
        "method": "Resistances recalculees par tools/ref/m22_fixture_ref.py",
        "gamma_m5": gm5, "fy0_MPa": 235.0,
        "validity_table_71": {
            "T_Y_X": {"beta_min": 0.25, "beta_max": 0.85, "b1_over_t1_max": 35,
                      "b0_over_t0_max": 35},
            "K_N_gap": {"beta_over_2b1_min": 0.6, "beta_over_2b1_max": 1.3,
                        "b0_over_t0_max": 35, "gap_min": "t1 + t2"},
        },
        "cases": cases,
    }


def fixture_fire():
    """EN 1993-1-2: ISO 834 heating of an unprotected and a protected IPE 360,
    critical temperature by degree of utilisation (JRC-WS 2012 example)."""
    def theta_g(t_min):
        return 20.0 + 345.0 * math.log10(8.0 * t_min + 1.0)

    am_v, am_v_box = 186.0, 146.0
    ksh = 0.9 * am_v_box / am_v
    rho_a, ca = 7850.0, 600.0
    dt = 3.0
    eps_res, alpha_c, phi_v = 0.7, 25.0, 1.0

    def heat_unprotected(theta_a, t_min):
        g0, g1 = theta_g(t_min), theta_g(t_min + dt / 60.0)
        hr = 5.67e-8 * phi_v * eps_res * (((g0 + 273.0) ** 4 + (g1 + 273.0) ** 4) / 2.0
                                          - (theta_a + 273.0) ** 4)
        hc = alpha_c * (g0 - theta_a)
        hnet = hr + hc
        return ksh * am_v * hnet * dt / (ca * rho_a)

    def run_unprotected(minutes_limit):
        theta = 20.0
        t_min = 0.0
        hist = [theta]
        while t_min < minutes_limit:
            theta += heat_unprotected(theta, t_min)
            t_min += dt / 60.0
            hist.append(theta)
        return hist

    hist_u = run_unprotected(240.0)

    def theta_at(hist, minutes):
        return round(hist[int(round(minutes * 60.0 / dt))], 2)

    def theta_cr(mu0):
        return 39.19 * math.log(1.0 / (0.9674 * mu0 ** 3.833) - 1.0) + 482.0

    mu0 = 0.308
    theta_cr_u = theta_cr(mu0)
    tc = 0.0
    th = 20.0
    while th < theta_cr_u and tc < 240.0:
        th += heat_unprotected(th, tc)
        tc += dt / 60.0

    lam_p, d_p, rho_p, cp = 0.12, 0.010, 350.0, 1200.0
    am_v_p = 163.0
    phi_c = cp * rho_p / (ca * rho_a) * d_p * am_v_p
    theta_p = 20.0
    t_min = 0.0
    while t_min < 60.0:
        g0 = theta_g(t_min)
        dg = theta_g(t_min + dt / 60.0) - g0
        theta_p += ((lam_p / d_p) * am_v_p / (ca * rho_a * (1.0 + phi_c / 3.0))
                    * (g0 - theta_p) * dt
                    - (math.exp(phi_c / 10.0) - 1.0 + phi_c) * dg)
        t_min += dt / 60.0
    return {
        "fixture": "FX-EC3-FIRE",
        "standard": "NF EN 1993-1-2:2004 4.2.4 (4.22), 4.2.5.1 (4.25), 4.2.5.2 (4.27), courbe ISO 834",
        "method": "Integration pas a pas dt = 3 s (tools/ref/m22_fixture_ref.py), "
                  "valeurs de reference JRC Workshop fire design 2012 (exemple IPE 360)",
        "case": {
            "profile": "IPE 360", "am_v_m1": am_v, "am_v_box_m1": am_v_box,
            "ksh": r6(ksh), "dt_s": dt, "rho_a_kg_m3": rho_a, "ca_J_kgK": ca,
            "eps_res": eps_res, "alpha_c_W_m2K": alpha_c, "phi": phi_v,
            "protection": {"lambda_p_W_mK": lam_p, "dp_m": d_p, "rho_p_kg_m3": rho_p,
                           "cp_J_kgK": cp, "am_v_protected_m1": am_v_p,
                           "phi_factor": r6(phi_c)},
        },
        "expected": {
            "theta_g_30_C": r6(theta_g(30.0)), "theta_g_60_C": r6(theta_g(60.0)),
            "theta_g_90_C": r6(theta_g(90.0)),
            "theta_unprotected_15_C": theta_at(hist_u, 15.0),
            "theta_unprotected_30_C": theta_at(hist_u, 30.0),
            "theta_unprotected_60_C": theta_at(hist_u, 60.0),
            "theta_unprotected_90_C": theta_at(hist_u, 90.0),
            "mu0": mu0, "theta_cr_C": r6(theta_cr_u),
            "t_critical_min": round(tc, 1),
            "theta_protected_60_C": round(theta_p, 1),
        },
    }


def fixture_imperf():
    """EN 1993-1-1 5.3 global sway imperfections and Table 5.1 bow e0."""
    h0 = 10.0
    h = 8.0
    m = 7
    alpha_h = min(1.0, max(2.0 / 3.0, math.sqrt(2.0 / (h / h0))))
    alpha_m = math.sqrt(0.5 * (1.0 + 1.0 / m))
    phi = (1.0 / 200.0) * alpha_h * alpha_m
    n_ed_total = 7 * 450e3
    h_ed = phi * n_ed_total
    h2 = 14.0
    alpha_h2 = min(1.0, max(2.0 / 3.0, math.sqrt(2.0 / (h2 / h0))))
    phi2 = (1.0 / 200.0) * alpha_h2 * math.sqrt(0.5 * (1.0 + 1.0 / 3.0))
    return {
        "fixture": "FX-EC3-IMPERF",
        "standard": "NF EN 1993-1-1:2005 5.3.2 (5.5)-(5.7), Tableau 5.1",
        "method": "Recalcul direct par tools/ref/m22_fixture_ref.py",
        "cases": [
            {
                "id": "hall_8m_7columns",
                "h_m": h, "m_columns": m, "n_ed_total_N": n_ed_total,
                "expected": {"alpha_h": r6(alpha_h), "alpha_m": r6(alpha_m),
                             "phi": r6(phi), "h_ed_N": r6(h_ed),
                             "h_ed_kN": r6(h_ed / 1e3)},
            },
            {
                "id": "tall_frame_14m_3columns",
                "h_m": h2, "m_columns": 3, "n_ed_total_N": 3 * 450e3,
                "expected": {"alpha_h": r6(alpha_h2),
                             "alpha_m": r6(math.sqrt(0.5 * (1.0 + 1.0 / 3.0))),
                             "phi": r6(phi2)},
            },
        ],
        "bow_imperfections_table_51": {
            "a0": {"elastic": 1 / 350, "plastic": 1 / 300},
            "a": {"elastic": 1 / 300, "plastic": 1 / 250},
            "b": {"elastic": 1 / 250, "plastic": 1 / 200},
            "c": {"elastic": 1 / 200, "plastic": 1 / 150},
            "d": {"elastic": 1 / 150, "plastic": 1 / 100},
        },
    }


# ---------------------------------------------------------------------------
# FX-MANUF-ANCHOR / FX-MANUF-PURLIN — manufacturer data packs
# ---------------------------------------------------------------------------

def fixture_manuf_anchor():
    """Anchor bolt data pack (steel-side resistances only, all values derived
    from published standard formulas — zero invented resistances)."""
    pack = []
    for name, d_mm, as_mm2 in [("M16", 16.0, 157.0), ("M20", 20.0, 245.0),
                               ("M24", 24.0, 353.0), ("M30", 30.0, 561.0)]:
        for grade, fub_nmm2, fyb_nmm2 in [("4.6", 400.0, 240.0), ("8.8", 800.0, 640.0)]:
            ft_rd = 0.9 * as_mm2 * fub_nmm2 / 1.25          # EN 1993-1-8 3.6.1
            fv_rd = 0.5 * as_mm2 * fub_nmm2 / 1.25          # 3.6.1
            fv_rd_anchor = (0.44 - 0.0003 * fyb_nmm2) * as_mm2 * fub_nmm2 / 1.25  # (6.2)
            pack.append({
                "designation": f"{name}-{grade}",
                "d_mm": d_mm, "as_mm2": as_mm2, "fuk_MPa": fub_nmm2,
                "fyk_MPa": fyb_nmm2,
                "expected": {
                    "ft_rd_N": r6(ft_rd), "fv_rd_N": r6(fv_rd),
                    "fv_rd_anchor_N": r6(fv_rd_anchor),
                },
            })
    return {
        "fixture": "FX-MANUF-ANCHOR",
        "kind": "manufacturer_data_pack",
        "source": "Résistances acier dérivées des formules publiées EN 1993-1-8:2005 §3.6.1 ( Ft,Rd = "
                  "0.9 fub As / gamma_M2 ; Fv,Rd = 0.5 fub As / gamma_M2 ) et §6.2.2 (6.2) "
                  "(alpha_b = 0.44 - 0.0003 fyb pour les ancrages). Aucune valeur inventée.",
        "reviewer": "PROVISOIRE — à signer par un ingénieur structure avant tout usage en production",
        "reviewed_on": "2026-12-01",
        "draft_mode": True,
        "scope_note": "Résistances acier uniquement : la vérification béton (cône, adhérence) "
                      "relève de l'EN 1992-4 avec un pack réel du fabricant (ETA) en production.",
        "gamma_m2": 1.25,
        "anchors": pack,
    }


def fixture_manuf_purlin():
    """Cold-formed Z purlin pack extracted from the public Steelway SBS
    Z-section limit-states table (2004 NAS Canada, imperial), converted to SI.
    The capacity model used for the fixture: w_allow(L) = 8 Mr(Lu=L) / L^2 with
    linear interpolation of Mr between tabulated unbraced lengths."""
    lbft_to_kgm = 1.48816
    kipft_to_knm = 1.35582
    # (designation, mass_lb_ft, mr_kipft at Lu = 6/8/10/12/14/16/18/20 ft)
    # Source: Steelway SBS Z-Section Load Table (2024), rows 06Z14, 09Z10, 10Z12.
    rows = [
        ("06Z14", 3.17, [6.7, 6.2, 5.0, 3.5, 2.5, 1.8, 1.4, 1.2]),
        ("09Z10", 7.45, [24.4, 22.3, 18.6, 14.1, 10.1, 7.6, 6.0, 4.0]),
        ("10Z12", 6.36, [22.6, 21.5, 18.4, 14.4, 10.3, 7.7, 5.9, 4.8]),
    ]
    spans_ft = [6.0, 8.0, 10.0, 12.0, 14.0, 16.0, 18.0, 20.0]
    sections = []
    for des, mass, mr in rows:
        mr_knm = [kipft_to_knm * v for v in mr]
        w_allow = [8.0 * mr_knm[i] / (spans_ft[i] * 0.3048) ** 2
                   for i in range(len(spans_ft))]
        sections.append({
            "designation": des,
            "mass_kg_m": r6(mass * lbft_to_kgm),
            "lu_ft": 4.04 if des.startswith("06") else (4.48 if des.startswith("09") else 4.73),
            "unbraced_lengths_m": [r6(sp * 0.3048) for sp in spans_ft],
            "mr_kNm": [r6(v) for v in mr_knm],
            "w_allow_kN_per_m": [r6(v) for v in w_allow],
        })

    # interpolation check: 09Z10 at Lu = 9.0 ft (2.7432 m) -> between 8 and 10 ft
    def interp(xs, ys, x):
        for i in range(len(xs) - 1):
            if xs[i] <= x <= xs[i + 1]:
                t = (x - xs[i]) / (xs[i + 1] - xs[i])
                return ys[i] + t * (ys[i + 1] - ys[i])
        raise ValueError("out of range")

    x9 = 9.0 * 0.3048
    mr_9ft = interp([sp * 0.3048 for sp in spans_ft],
                    [kipft_to_knm * v for v in rows[1][2]], x9)
    # M22.29 semantics: the pack lookup interpolates the published w_allow
    # column at the demand span (NOT a re-derivation from Mr).
    lu_grid = [sp * 0.3048 for sp in spans_ft]
    w_allow_grid = [8.0 * kipft_to_knm * v / (sp * 0.3048) ** 2
                    for sp, v in zip(spans_ft, rows[1][2])]
    w_allow_9 = interp(lu_grid, w_allow_grid, x9)
    return {
        "fixture": "FX-MANUF-PURLIN",
        "kind": "manufacturer_data_pack",
        "source": "Steelway Building Systems, 'Z-Section Load Table' (LIMIT STATES DESIGN - "
                  "2004 NAS Canada), https://steelway.com/wp-content/uploads/SBS_Z-Section-Load-Table-1.pdf "
                  "(imperial -> SI: 1 kip-ft = 1.35582 kN·m, 1 lb/ft = 1.48816 kg/m, 1 ft = 0.3048 m)",
        "reviewer": "PROVISOIRE — à signer par un ingénieur structure avant tout usage en production",
        "reviewed_on": "2026-12-01",
        "draft_mode": True,
        "notes": "Fy = 55 ksi = 380 MPa; résistances conformes au 2004 NAS Canada (LSD); "
                 "w_allow = 8·Mr(Lu)/L² pour une travée isostatique sous charge uniforme.",
        "gamma_m0": 1.1,
        "sections": sections,
        "expected_interpolation": {
            "designation": "09Z10", "lu_query_m": r6(x9),
            "mr_interpolated_kNm": r6(mr_9ft), "w_allow_kN_per_m": r6(w_allow_9),
        },
    }


# ---------------------------------------------------------------------------
# FX-SCI-WORKED / FX-JRC-EC3 — public worked-example validation bundles
# ---------------------------------------------------------------------------

def fixture_sci_worked():
    """Portal rafter validation following SCI P399 methodology (section 8:
    rafter design, restraint positions; Annex BB stable lengths)."""
    p = profile("IPE 450")
    fy = 275e6
    # 24 m span portal, 5 deg pitch, rafter segment L = 6.0 m under UDL
    l = 6.0
    q_uls = 12.0e3            # N/m on the rafter projected length
    m_ed = q_uls * l * l / 8.0
    m_pl_rd = p["wpl_y"] * fy
    # restraint positions: compression flange restrained by purlins at 2.0 m
    lc = 2.0
    lam_c = (lc * math.sqrt(fy / 1e6)) / 1.0
    # 6.3.2.4(1): lambda_bar_c = kc Lc / (93.9 i_fz eps), i_fz of the
    # equivalent compression flange (flange + 1/3 of the compressed web)
    tfv, bv, hwv = p["tf"], p["b"], p["h"] - 2.0 * p["tf"]
    a_fz = bv * tfv + hwv * p["tw"] / 3.0
    i_fz = math.sqrt((tfv * bv ** 3 / 12.0) / a_fz)
    eps = math.sqrt(235.0 / (fy / 1e6))
    lam_bar_c = 1.0 * lc / (93.9 * i_fz * eps)
    ok = lam_bar_c <= 0.5
    # BB stable lengths cross-check (same numbers as FX-EC3-ANNEX-BB)
    return {
        "fixture": "FX-SCI-WORKED",
        "kind": "validation_bundle",
        "source": "SCI P399 'Design of steel portal frame buildings to Eurocode 3' (2015), "
                  "sections 8-9 et annexe C ; exemple recalculé (valeurs N-version)",
        "url": "https://steelconstruction.info/upload/Wiki-Files/4/45/SCI_P399.pdf",
        "cases": [
            {
                "id": "rafter_bending",
                "profile": "IPE 450", "fy_MPa": 275.0, "segment_m": l,
                "q_uls_kN_per_m": r6(q_uls / 1e3),
                "expected": {"m_ed_Nm": r6(m_ed), "m_pl_rd_Nm": r6(m_pl_rd),
                             "utilization": r6(m_ed / m_pl_rd)},
            },
            {
                "id": "rafter_lateral_restraint_6_3_2_4",
                "lc_m": lc, "kc": 1.0, "eps": 1.0,
                "expected": {"i_fz_m": r6(i_fz), "lambda_bar_c": r6(lam_bar_c),
                             "limit": 0.5, "not_susceptible": ok},
            },
            {
                "id": "rafter_stable_lengths_bb",
                "cross_reference": "FX-EC3-ANNEX-BB",
                "expected": {"lm_m": 1.55298, "ls_m": 4.54278},
            },
        ],
    }


def fixture_jrc_ec3():
    """JRC worked-example validation bundle (joints + fire + column buckling)."""
    e = 210e9
    fy = 235e6
    l = 3.5
    p = profile("HEA 200")
    n_cr = math.pi ** 2 * e * p["iy"] / l ** 2
    lam = math.sqrt(p["a"] * fy / n_cr)
    chi = flexural_chi(0.49, lam)      # rolled h/b = 1.0 -> curve c
    n_b_rd = chi * p["a"] * fy
    return {
        "fixture": "FX-JRC-EC3",
        "kind": "validation_bundle",
        "source": "JRC workshop 'Design of steel buildings with worked examples' (Brussels, "
                  "16-17 Oct 2014) - joints (Weynand) et fire (Zhao) modules",
        "cases": [
            {
                "id": "end_plate_heb140_ipe220",
                "cross_reference": "FX-EC3-ENDPLATE",
                "published": {"m_j_rd_kNm": 22.91, "s_j_ini_kNm_per_rad": 6234},
            },
            {
                "id": "fire_ipe360_unprotected",
                "cross_reference": "FX-EC3-FIRE",
                "published": {"theta_cr_C": 660, "mu0": 0.308},
            },
            {
                "id": "column_buckling_heb140_3p5m",
                "profile": "HEA 200", "fy_MPa": 235.0, "length_m": l,
                "curve": "c",
                "expected": {"n_cr_N": r6(n_cr), "lambda_bar": r6(lam),
                             "chi": r6(chi), "n_b_rd_N": r6(n_b_rd)},
            },
        ],
    }


PART1 = {"FX-EC3-LTB": fixture_ltb, "FX-EC3-CLASS4": fixture_class4,
         "FX-EC3-ANNEX-AB": fixture_annex_ab, "FX-EC3-ANNEX-BB": fixture_annex_bb}
PART3 = {"FX-EC3-BASE": fixture_base, "FX-EC3-ENDPLATE": fixture_endplate,
         "FX-EC3-RHS-JOINTS": fixture_rhs_joints, "FX-EC3-FIRE": fixture_fire,
         "FX-EC3-IMPERF": fixture_imperf}
MANUF = {"FX-MANUF-ANCHOR": fixture_manuf_anchor, "FX-MANUF-PURLIN": fixture_manuf_purlin,
         "FX-SCI-WORKED": fixture_sci_worked, "FX-JRC-EC3": fixture_jrc_ec3}
ALL = dict(PART1)
ALL.update(PART3)
ALL.update(MANUF)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=str(REPO / "docs" / "fixtures"))
    args = ap.parse_args()
    out = Path(args.out)
    (out / "ec3").mkdir(parents=True, exist_ok=True)
    (out / "manuf").mkdir(parents=True, exist_ok=True)
    written = []
    for name, fn in ALL.items():
        doc = fn()
        subdir = "manuf" if name.startswith(("FX-MANUF", "FX-SCI", "FX-JRC")) else "ec3"
        path = out / subdir / f"{name}.json"
        path.write_text(jdump(doc))
        written.append(str(path.relative_to(REPO)))
        print(f"{path.relative_to(REPO)}")
    print(f"{len(written)} ec3 fixture JSON(s) written")


if __name__ == "__main__":
    main()
