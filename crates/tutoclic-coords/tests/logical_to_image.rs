//! Conversion coordonnées logiques du bureau -> pixels de l'image capturée.
//!
//! SPEC.md §4.5 : quatre repères, un seul module autorisé à convertir.
//! SPEC.md §15.2 pt 7 et 8 : le point retenu doit tomber dans l'élément
//! réellement actionné, sur les quatre facteurs d'échelle et sur deux écrans
//! à échelles différentes, y compris avec un écran à coordonnées négatives.

use tutoclic_coords::{CaptureGeometry, LogicalPoint, LogicalRect, Monitor, Transform};

/// Un moniteur 1920x1080 sans mise à l'échelle, capturé en entier.
fn simple_monitor() -> Monitor {
    Monitor {
        logical_x: 0,
        logical_y: 0,
        logical_width: 1920,
        logical_height: 1080,
        scale: 1.0,
        transform: Transform::Normal,
    }
}

#[test]
fn pointer_at_monitor_origin_maps_to_image_origin() {
    let geometry = CaptureGeometry::whole_monitor(simple_monitor());

    let image = geometry
        .logical_to_image(LogicalPoint { x: 0.0, y: 0.0 })
        .expect("l'origine du moniteur est dans la région capturée");

    assert_eq!((image.x, image.y), (0, 0));
}

#[test]
fn pointer_left_of_monitor_is_outside_the_capture() {
    // Cas réel : deux écrans, celui de gauche à coordonnées négatives, et le
    // pointeur est sur l'écran qu'on ne capture pas. Renvoyer (0, 0) placerait
    // le repère de clic dans le coin de la mauvaise image (SPEC.md §4.5).
    let geometry = CaptureGeometry::whole_monitor(simple_monitor());

    assert_eq!(
        geometry.logical_to_image(LogicalPoint { x: -1.0, y: 540.0 }),
        None
    );
}

#[test]
fn pointer_past_the_right_edge_is_outside_the_capture() {
    let geometry = CaptureGeometry::whole_monitor(simple_monitor());

    assert_eq!(
        geometry.logical_to_image(LogicalPoint { x: 1920.0, y: 0.0 }),
        None
    );
}

#[test]
fn region_capture_is_relative_to_the_region_origin() {
    // SPEC.md §4.1 : la source peut être une région, pas seulement un moniteur.
    let geometry = CaptureGeometry::region(
        simple_monitor(),
        LogicalRect {
            x: 100,
            y: 50,
            width: 800,
            height: 600,
        },
    );

    let image = geometry
        .logical_to_image(LogicalPoint { x: 150.0, y: 80.0 })
        .expect("le point est dans la région");

    assert_eq!((image.x, image.y), (50, 30));
}

#[test]
fn image_size_accounts_for_the_scale_factor() {
    // Un moniteur logique de 1920x1080 à 200 % produit une image de 3840x2160.
    let monitor = Monitor {
        scale: 2.0,
        ..simple_monitor()
    };

    let geometry = CaptureGeometry::whole_monitor(monitor);

    assert_eq!(geometry.image_size(), (3840, 2160));
}
