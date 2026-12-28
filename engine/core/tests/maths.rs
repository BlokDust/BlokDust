//! dmath stands in for libm and must stay as accurate.
#![allow(clippy::disallowed_methods)]
use blokdust_engine::dmath;
use blokdust_engine::rng::Pcg32;

fn spread(rng: &mut Pcg32, width: f64) -> f64 {
    (f64::from(rng.next_u32()) / 4_294_967_296.0 - 0.5) * width
}

#[test]
fn sin_and_cos_match_libm() {
    let mut rng = Pcg32::seeded(3);
    for _ in 0..200_000 {
        let x = spread(&mut rng, 2000.0);
        let allowed = 4e-16 * (x.abs() / 100.0).max(1.0);
        assert!((dmath::sin(x) - x.sin()).abs() <= allowed, "sin {x}");
        assert!((dmath::cos(x) - x.cos()).abs() <= allowed, "cos {x}");
    }
    assert_eq!((dmath::sin(0.0), dmath::cos(0.0)), (0.0, 1.0));
}

#[test]
fn exp2_and_exp10_match_libm() {
    let mut rng = Pcg32::seeded(4);
    for _ in 0..200_000 {
        let x = spread(&mut rng, 60.0);
        assert!((dmath::exp2(x) / x.exp2() - 1.0).abs() < 1e-15, "exp2 {x}");
        assert!((dmath::exp10(x / 4.0) / 10f64.powf(x / 4.0) - 1.0).abs() < 1e-14, "exp10 {x}");
    }
    assert_eq!([0.0, 10.0, -1.0].map(dmath::exp2), [1.0, 1024.0, 0.5]);
}

#[test]
fn pow_and_asin_match_libm() {
    for i in 0..=2000 {
        let x = -1.0 + f64::from(i) / 1000.0;
        assert!((dmath::asin(x) - x.asin()).abs() < 1e-14, "asin {x}");
    }
    for x in [1e-6, 0.25, 0.5, 1.0, 3.0, 100.0] {
        for y in [-3.0, -0.6, 0.0, 0.6, 1.0 / 2400.0, 2.5] {
            assert!((dmath::pow(x, y) / x.powf(y) - 1.0).abs() < 1e-13, "{x}^{y}");
        }
    }
    assert_eq!([1.0 / 2400.0, 0.6, 2.5].map(|y| dmath::pow(0.0, y)), [0.0; 3]);
}

#[test]
fn logs_and_exp_match_libm() {
    let mut rng = Pcg32::seeded(5);
    for _ in 0..200_000 {
        let x = dmath::exp2(spread(&mut rng, 200.0));
        assert!((dmath::log2(x) - x.log2()).abs() <= 1e-15 * x.log2().abs().max(1.0), "log2 {x}");
        assert!(
            (dmath::log10(x) - x.log10()).abs() <= 1e-15 * x.log10().abs().max(1.0),
            "log10 {x}"
        );
    }
    for _ in 0..100_000 {
        let x = spread(&mut rng, 40.0);
        assert!((dmath::exp(x) / x.exp() - 1.0).abs() < 4e-15, "exp {x}");
    }
    assert_eq!([1.0, 8.0].map(dmath::log2), [0.0, 3.0]);
}
