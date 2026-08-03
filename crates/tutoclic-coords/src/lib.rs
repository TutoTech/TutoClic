//! Conversion de coordonnées pour TutoClic.
//!
//! Voir SPEC.md §4.5.

/// Rotation appliquée à un moniteur par le compositeur.
///
/// Informationnel pour la conversion : Mutter rapporte la géométrie logique
/// déjà tournée et le flux ScreenCast arrive dans cette même orientation, donc
/// aucune rotation n'est à appliquer ici. Le champ est conservé pour les
/// métadonnées d'étape (SPEC.md §4.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transform {
    Normal,
    Rotate90,
    Rotate180,
    Rotate270,
}

/// Un moniteur tel que le compositeur le décrit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Monitor {
    pub logical_x: i32,
    pub logical_y: i32,
    pub logical_width: u32,
    pub logical_height: u32,
    pub scale: f64,
    pub transform: Transform,
}

/// Point dans le repère logique du bureau.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogicalPoint {
    pub x: f64,
    pub y: f64,
}

/// Point en pixels de l'image capturée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImagePoint {
    pub x: u32,
    pub y: u32,
}

/// Point normalisé entre 0 (inclus) et 1 (exclu) sur l'image originale non
/// recadrée.
///
/// SPEC.md §5.2 : c'est le repère de stockage des annotations. La borne haute
/// est exclue parce que la normalisation est prise au coin du pixel, ce qui
/// rend l'aller-retour exact : `floor(px / w * w) == px`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NormalizedPoint {
    pub x: f64,
    pub y: f64,
}

/// Rectangle en coordonnées logiques du bureau.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogicalRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Ce qui a été capturé : un moniteur, et la région de ce moniteur réellement
/// dans le flux.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CaptureGeometry {
    monitor: Monitor,
    region: LogicalRect,
}

impl CaptureGeometry {
    /// Le moniteur entier est capturé.
    pub fn whole_monitor(monitor: Monitor) -> Self {
        let region = LogicalRect {
            x: monitor.logical_x,
            y: monitor.logical_y,
            width: monitor.logical_width,
            height: monitor.logical_height,
        };
        Self { monitor, region }
    }

    /// Une sous-région du moniteur est capturée (SPEC.md §4.1).
    pub fn region(monitor: Monitor, region: LogicalRect) -> Self {
        Self { monitor, region }
    }

    /// Taille de l'image produite, en pixels.
    pub fn image_size(&self) -> (u32, u32) {
        (
            scale_len(self.region.width, self.monitor.scale),
            scale_len(self.region.height, self.monitor.scale),
        )
    }

    /// Convertit un point du repère logique du bureau vers le pixel de l'image
    /// qui le contient.
    ///
    /// Renvoie `None` si le point est hors de la région capturée. C'est
    /// volontaire : rendre (0, 0) placerait le repère de clic dans le coin de
    /// l'image alors que le pointeur était sur un autre écran.
    pub fn logical_to_image(&self, point: LogicalPoint) -> Option<ImagePoint> {
        let dx = point.x - f64::from(self.region.x);
        let dy = point.y - f64::from(self.region.y);
        if dx < 0.0 || dy < 0.0 {
            return None;
        }

        let px = (dx * self.monitor.scale).floor();
        let py = (dy * self.monitor.scale).floor();
        let (width, height) = self.image_size();
        if px >= f64::from(width) || py >= f64::from(height) {
            return None;
        }

        Some(ImagePoint {
            x: px as u32,
            y: py as u32,
        })
    }

    /// Convertit un pixel de l'image vers le repère normalisé de stockage.
    ///
    /// Renvoie `None` si le pixel est hors de l'image.
    pub fn image_to_normalized(&self, point: ImagePoint) -> Option<NormalizedPoint> {
        let (width, height) = self.image_size();
        if point.x >= width || point.y >= height {
            return None;
        }
        Some(NormalizedPoint {
            x: f64::from(point.x) / f64::from(width),
            y: f64::from(point.y) / f64::from(height),
        })
    }

    /// Convertit un point normalisé vers le pixel de l'image qui le contient.
    ///
    /// Renvoie `None` si l'image est vide. Un point normalisé hors de [0, 1)
    /// est ramené dans l'image plutôt que refusé : une annotation légèrement
    /// débordante après un changement de recadrage doit rester affichable
    /// (SPEC.md §5.3).
    pub fn normalized_to_image(&self, point: NormalizedPoint) -> Option<ImagePoint> {
        let (width, height) = self.image_size();
        if width == 0 || height == 0 {
            return None;
        }
        Some(ImagePoint {
            x: denormalize(point.x, width),
            y: denormalize(point.y, height),
        })
    }
}

/// Marge ajoutée avant l'arrondi vers le bas de la dénormalisation.
///
/// Sans elle, l'aller-retour perd un pixel sur certaines largeurs d'image, et
/// silencieusement. Contre-exemple trouvé par le test de propriété de
/// SPEC.md §15.5, pour une image de 3133 px de large :
///
/// ```text
/// px = 1607
/// n  = 1607 / 3133       = 0.5129269071177784
/// n * 3133               = 1606.9999999999998   (et non 1607)
/// floor(1606.9999999999998) = 1606              <- un pixel perdu
/// ```
///
/// L'erreur relative de la division f64 est majorée par 2^-52, donc l'écart
/// absolu reste très inférieur à 1e-9 pour toute dimension d'image réaliste.
/// La marge récupère le pixel exact sans jamais franchir une frontière
/// légitime : elle ne déplace un point continu que s'il est déjà à moins de
/// 1e-9 d'un bord de pixel, ce qui est invisible au rendu.
const DENORMALIZE_EPSILON: f64 = 1e-9;

/// Dénormalise vers l'indice du pixel qui contient le point, ramené dans
/// `0..len`.
fn denormalize(value: f64, len: u32) -> u32 {
    let scaled = value * f64::from(len) + DENORMALIZE_EPSILON;
    if scaled < 0.0 {
        return 0;
    }
    let max = len - 1;
    if scaled > f64::from(max) {
        return max;
    }
    scaled as u32
}

/// Une longueur logique convertie en pixels, arrondie au plus proche.
///
/// L'arrondi au plus proche, et non la troncature, parce qu'une échelle
/// fractionnaire de 1,25 sur 1080 donne 1350,0 mais que les erreurs de virgule
/// flottante peuvent produire 1349,9999.
fn scale_len(logical: u32, scale: f64) -> u32 {
    (f64::from(logical) * scale).round() as u32
}
