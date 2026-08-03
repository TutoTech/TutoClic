//! Repère normalisé et invariant d'aller-retour.
//!
//! SPEC.md §5.2 : toutes les coordonnées d'annotation sont normalisées entre 0
//! et 1 par rapport à l'image originale non recadrée.
//! SPEC.md §15.5 : ce module reçoit un test de propriété, parce qu'un scénario
//! manuel ne couvre qu'un point de l'espace des géométries d'écran.

use proptest::prelude::*;
use tutoclic_coords::{
    CaptureGeometry, ImagePoint, LogicalPoint, Monitor, NormalizedPoint, Transform,
};

fn monitor(width: u32, height: u32, scale: f64) -> Monitor {
    Monitor {
        logical_x: 0,
        logical_y: 0,
        logical_width: width,
        logical_height: height,
        scale,
        transform: Transform::Normal,
    }
}

#[test]
fn image_origin_normalizes_to_zero() {
    let geometry = CaptureGeometry::whole_monitor(monitor(1920, 1080, 1.0));

    let n = geometry
        .image_to_normalized(ImagePoint { x: 0, y: 0 })
        .expect("l'origine est dans l'image");

    assert_eq!((n.x, n.y), (0.0, 0.0));
}

#[test]
fn image_centre_normalizes_to_one_half() {
    let geometry = CaptureGeometry::whole_monitor(monitor(1920, 1080, 1.0));

    let n = geometry
        .image_to_normalized(ImagePoint { x: 960, y: 540 })
        .expect("le centre est dans l'image");

    assert_eq!((n.x, n.y), (0.5, 0.5));
}

#[test]
fn a_point_outside_the_image_has_no_normalized_form() {
    let geometry = CaptureGeometry::whole_monitor(monitor(1920, 1080, 1.0));

    assert_eq!(
        geometry.image_to_normalized(ImagePoint { x: 1920, y: 0 }),
        None
    );
}

#[test]
fn fractional_scale_of_150_percent_maps_exactly() {
    // SPEC.md §15.1 : les échelles 125 % et 150 % sont dans la matrice de test.
    let geometry = CaptureGeometry::whole_monitor(monitor(1920, 1080, 1.5));

    assert_eq!(geometry.image_size(), (2880, 1620));

    let image = geometry
        .logical_to_image(LogicalPoint { x: 100.0, y: 100.0 })
        .expect("le point est dans la région");

    assert_eq!((image.x, image.y), (150, 150));
}

#[test]
fn second_monitor_with_a_different_scale_converts_from_its_own_origin() {
    // SPEC.md §15.1 : deux écrans à échelles différentes. Le deuxième commence
    // à x = 1920 en coordonnées logiques et tourne à 200 %.
    let second = Monitor {
        logical_x: 1920,
        logical_y: 0,
        logical_width: 1280,
        logical_height: 720,
        scale: 2.0,
        transform: Transform::Normal,
    };

    let geometry = CaptureGeometry::whole_monitor(second);

    let image = geometry
        .logical_to_image(LogicalPoint { x: 1930.0, y: 5.0 })
        .expect("le point est sur le deuxième écran");

    assert_eq!((image.x, image.y), (20, 10));
}

#[test]
fn a_monitor_at_a_negative_origin_converts_correctly() {
    // Un écran placé à gauche du principal a une abscisse logique négative.
    let left = Monitor {
        logical_x: -1920,
        logical_y: 0,
        logical_width: 1920,
        logical_height: 1080,
        scale: 1.0,
        transform: Transform::Normal,
    };

    let geometry = CaptureGeometry::whole_monitor(left);

    let image = geometry
        .logical_to_image(LogicalPoint {
            x: -1910.0,
            y: 10.0,
        })
        .expect("le point est sur l'écran de gauche");

    assert_eq!((image.x, image.y), (10, 10));
}

#[test]
fn a_rotated_monitor_uses_its_post_transform_logical_size() {
    // Mutter rapporte la géométrie logique DÉJÀ tournée, et le flux ScreenCast
    // arrive dans cette même orientation. La conversion n'a donc aucune
    // rotation à appliquer : un écran 1920x1080 tourné de 90° se présente
    // comme 1080x1920. Le champ `transform` est conservé pour les
    // métadonnées d'étape (SPEC.md §4.6), pas pour le calcul.
    let rotated = Monitor {
        logical_x: 0,
        logical_y: 0,
        logical_width: 1080,
        logical_height: 1920,
        scale: 1.0,
        transform: Transform::Rotate90,
    };

    let geometry = CaptureGeometry::whole_monitor(rotated);

    assert_eq!(geometry.image_size(), (1080, 1920));
    assert_eq!(
        geometry.logical_to_image(LogicalPoint {
            x: 1079.0,
            y: 1919.0
        }),
        Some(ImagePoint { x: 1079, y: 1919 })
    );
    assert_eq!(
        geometry.logical_to_image(LogicalPoint { x: 1080.0, y: 0.0 }),
        None
    );
}

proptest! {
    /// L'invariant d'aller-retour de SPEC.md §15.5.
    ///
    /// Tout pixel de l'image doit survivre au passage par le repère normalisé
    /// et revenir identique, sur des géométries d'écran arbitraires : échelles
    /// fractionnaires, origines négatives, rapports d'image variés.
    #[test]
    fn image_to_normalized_round_trips_exactly(
        logical_width in 320u32..7680,
        logical_height in 240u32..4320,
        scale_pct in 100u32..300,
        origin_x in -8000i32..8000,
        origin_y in -8000i32..8000,
        fx in 0.0f64..1.0,
        fy in 0.0f64..1.0,
    ) {
        let m = Monitor {
            logical_x: origin_x,
            logical_y: origin_y,
            logical_width,
            logical_height,
            scale: f64::from(scale_pct) / 100.0,
            transform: Transform::Normal,
        };
        let geometry = CaptureGeometry::whole_monitor(m);
        let (w, h) = geometry.image_size();
        prop_assume!(w > 0 && h > 0);

        // Un pixel quelconque de l'image, tiré des fractions générées.
        let px = ((fx * f64::from(w)) as u32).min(w - 1);
        let py = ((fy * f64::from(h)) as u32).min(h - 1);
        let start = ImagePoint { x: px, y: py };

        let n = geometry.image_to_normalized(start).unwrap();
        prop_assert!((0.0..1.0).contains(&n.x), "n.x hors [0,1) : {}", n.x);
        prop_assert!((0.0..1.0).contains(&n.y), "n.y hors [0,1) : {}", n.y);

        let back = geometry.normalized_to_image(n).unwrap();
        prop_assert_eq!(start, back);
    }

    /// Un point normalisé arbitraire tombe toujours dans l'image.
    #[test]
    fn normalized_to_image_always_lands_inside_the_image(
        logical_width in 320u32..7680,
        logical_height in 240u32..4320,
        scale_pct in 100u32..300,
        nx in 0.0f64..1.0,
        ny in 0.0f64..1.0,
    ) {
        let geometry = CaptureGeometry::whole_monitor(
            monitor(logical_width, logical_height, f64::from(scale_pct) / 100.0),
        );
        let (w, h) = geometry.image_size();
        prop_assume!(w > 0 && h > 0);

        let p = geometry
            .normalized_to_image(NormalizedPoint { x: nx, y: ny })
            .unwrap();

        prop_assert!(p.x < w, "x={} hors largeur {}", p.x, w);
        prop_assert!(p.y < h, "y={} hors hauteur {}", p.y, h);
    }
}
