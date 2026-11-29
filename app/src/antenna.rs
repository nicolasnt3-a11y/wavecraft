//! Géolocalisation de l'utilisateur et guide d'orientation d'antenne.
//!
//! À partir de la position de l'auditeur (détectée par IP sur demande ou
//! saisie à la main) et du lieu d'émission annoncé par Priyom, ce module
//! calcule l'azimut grand cercle, la distance, et explique simplement comment
//! tendre un fil ou orienter une antenne pour capter la station.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

/// Position géographique, en degrés décimaux.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Position {
    pub lat: f64,
    pub lon: f64,
    /// Nom lisible du lieu : « Bruxelles, Belgique ».
    #[serde(default)]
    pub label: String,
}

/// Orientation calculée pour une station donnée.
#[derive(Debug, Clone, PartialEq)]
pub struct Guidance {
    /// Lieu d'émission identifié (ex. « Moscou, Russie »).
    pub transmitter_label: String,
    /// Azimut vers l'émetteur, de 0° (Nord) à 359°.
    pub bearing_deg: f64,
    /// Distance grand cercle, en kilomètres.
    pub distance_km: f64,
    /// Axe conseillé pour tendre un fil (perpendiculaire à l'émetteur), de 0° à 179°.
    pub wire_axis_deg: f64,
    /// Direction cardinale de l'émetteur (« Est-Nord-Est »).
    pub direction: &'static str,
    /// Direction cardinale courte (« ENE »).
    pub direction_short: &'static str,
    /// Extrémités de l'axe du fil (« Nord-Nord-Ouest ↔ Sud-Sud-Est »).
    pub wire_axis_label: String,
    /// Conseil court et concret pour un fil tendu.
    pub wire_tip: String,
    /// Conseil pour un fouet télescopique ou une fenêtre.
    pub window_tip: String,
    /// Conseil pour une boucle magnétique (loop).
    pub loop_tip: String,
}

/// Détecte la position approximative de l'utilisateur par son adresse IP.
///
/// Aucun compte ni clé API n'est nécessaire. Utilise `ipwho.is` puis, en
/// secours, `ip-api.com`.
pub fn detect_location() -> Result<Position> {
    if let Ok(pos) = detect_ipwhois() {
        return Ok(pos);
    }
    detect_ipapi().context("géolocalisation impossible (vérifiez votre connexion Internet)")
}

#[derive(Deserialize)]
struct IpWhoIs {
    #[serde(default)]
    success: bool,
    #[serde(default)]
    latitude: f64,
    #[serde(default)]
    longitude: f64,
    #[serde(default)]
    city: String,
    #[serde(default)]
    country: String,
}

fn detect_ipwhois() -> Result<Position> {
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(6)))
        .build()
        .new_agent();
    let body = agent
        .get("https://ipwho.is/")
        .call()
        .context("interrogation de ipwho.is")?
        .body_mut()
        .read_to_string()
        .context("lecture de ipwho.is")?;
    let parsed: IpWhoIs = serde_json::from_str(&body).context("réponse ipwho.is illisible")?;
    if !parsed.success {
        bail!("ipwho.is a refusé la localisation");
    }
    Ok(Position {
        lat: parsed.latitude,
        lon: parsed.longitude,
        label: join_place(&parsed.city, &parsed.country),
    })
}

#[derive(Deserialize)]
struct IpApi {
    #[serde(default)]
    status: String,
    #[serde(default)]
    lat: f64,
    #[serde(default)]
    lon: f64,
    #[serde(default)]
    city: String,
    #[serde(default)]
    country: String,
}

fn detect_ipapi() -> Result<Position> {
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(6)))
        .build()
        .new_agent();
    let body = agent
        .get("http://ip-api.com/json/?fields=status,lat,lon,city,country")
        .call()
        .context("interrogation de ip-api.com")?
        .body_mut()
        .read_to_string()
        .context("lecture de ip-api.com")?;
    let parsed: IpApi = serde_json::from_str(&body).context("réponse ip-api.com illisible")?;
    if parsed.status != "success" {
        bail!("ip-api.com a refusé la localisation");
    }
    Ok(Position {
        lat: parsed.lat,
        lon: parsed.lon,
        label: join_place(&parsed.city, &parsed.country),
    })
}

fn join_place(city: &str, country: &str) -> String {
    match (city.trim(), country.trim()) {
        ("", "") => "Position détectée".to_string(),
        ("", c) => c.to_string(),
        (v, "") => v.to_string(),
        (v, c) => format!("{v}, {c}"),
    }
}

/// Coordonnées approximatives d'un lieu d'émission tel qu'écrit dans Priyom.
///
/// Lit d'abord d'éventuelles coordonnées DMS (`52°25'46"N 20°52'53"E`), puis
/// reconnaît les villes et pays connus du catalogue.
pub fn resolve_transmitter(raw_location: &str) -> Option<Position> {
    let text = raw_location.trim();
    if text.is_empty() {
        return None;
    }

    if let Some((lat, lon)) = parse_dms(text) {
        // Garde la mention entre parenthèses si elle existe, ex. « Warsaw, Poland ».
        let label = text
            .split('(')
            .nth(1)
            .and_then(|s| s.split(')').next())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(text)
            .to_string();
        return Some(Position { lat, lon, label });
    }

    let lower = text.to_ascii_lowercase();
    // Villes précises d'abord, puis pays.
    const KNOWN: &[(&str, f64, f64, &str)] = &[
        ("saint petersburg", 59.93, 30.33, "Saint-Pétersbourg, Russie"),
        ("st. petersburg", 59.93, 30.33, "Saint-Pétersbourg, Russie"),
        ("moscow", 55.75, 37.62, "Moscou, Russie"),
        ("naro-fominsk", 55.39, 36.73, "Naro-Fominsk (Moscou), Russie"),
        ("rostov-on-don", 47.23, 39.70, "Rostov-sur-le-Don, Russie"),
        ("smolensk", 54.78, 32.04, "Smolensk, Russie"),
        ("orenburg", 51.77, 55.10, "Orenbourg, Russie"),
        ("chita", 52.03, 113.50, "Tchita, Russie"),
        ("khabarovsk", 48.48, 135.07, "Khabarovsk, Russie"),
        ("warsaw", 52.23, 21.01, "Varsovie, Pologne"),
        ("stuttgart", 48.78, 9.18, "Stuttgart, Allemagne"),
        ("bankya", 42.70, 23.15, "Bankya (Sofia), Bulgarie"),
        ("bulgaria", 42.70, 23.32, "Bulgarie"),
        ("belarus", 53.90, 27.56, "Biélorussie"),
        ("havana", 23.11, -82.37, "La Havane, Cuba"),
        ("cuba", 23.11, -82.37, "Cuba"),
        ("france", 47.08, 2.40, "France"),
        ("germany", 51.16, 10.45, "Allemagne"),
        ("poland", 52.23, 21.01, "Pologne"),
        ("taiwan", 25.03, 121.57, "Taïwan"),
        ("north korea", 39.04, 125.76, "Corée du Nord"),
        ("southern military district", 47.23, 39.70, "Sud de la Russie"),
        ("russia", 55.75, 37.62, "Russie (région de Moscou)"),
    ];

    for &(needle, lat, lon, label) in KNOWN {
        if lower.contains(needle) {
            return Some(Position {
                lat,
                lon,
                label: label.to_string(),
            });
        }
    }
    None
}

/// Extrait une paire de coordonnées DMS (`48°41'26"N 9°05'12"E`) si présente.
fn parse_dms(text: &str) -> Option<(f64, f64)> {
    let re = regex::Regex::new(
        r#"(\d{1,3})°\s*(\d{1,2})'\s*(\d{1,2})(?:\.\d+)?"?\s*([NSns])\s+(\d{1,3})°\s*(\d{1,2})'\s*(\d{1,2})(?:\.\d+)?"?\s*([EWew])"#,
    )
    .ok()?;
    let cap = re.captures(text)?;
    let dms = |d: &str, m: &str, s: &str, hemi: &str| -> Option<f64> {
        let deg: f64 = d.parse().ok()?;
        let min: f64 = m.parse().ok()?;
        let sec: f64 = s.parse().ok()?;
        let val = deg + min / 60.0 + sec / 3600.0;
        let sign = if matches!(hemi, "S" | "s" | "W" | "w") {
            -1.0
        } else {
            1.0
        };
        Some(val * sign)
    };
    let lat = dms(&cap[1], &cap[2], &cap[3], &cap[4])?;
    let lon = dms(&cap[5], &cap[6], &cap[7], &cap[8])?;
    Some((lat, lon))
}

/// Azimut initial grand cercle (en degrés, 0° = Nord, 90° = Est) de `from` vers `to`.
pub fn bearing_deg(from: &Position, to: &Position) -> f64 {
    let lat1 = from.lat.to_radians();
    let lat2 = to.lat.to_radians();
    let dlon = (to.lon - from.lon).to_radians();

    let y = dlon.sin() * lat2.cos();
    let x = lat1.cos() * lat2.sin() - lat1.sin() * lat2.cos() * dlon.cos();
    (y.atan2(x).to_degrees() + 360.0) % 360.0
}

/// Distance grand cercle (formule de Haversine), en kilomètres.
pub fn distance_km(from: &Position, to: &Position) -> f64 {
    const EARTH_RADIUS_KM: f64 = 6_371.0;
    let lat1 = from.lat.to_radians();
    let lat2 = to.lat.to_radians();
    let dlat = (to.lat - from.lat).to_radians();
    let dlon = (to.lon - from.lon).to_radians();

    let a = (dlat / 2.0).sin().powi(2) + lat1.cos() * lat2.cos() * (dlon / 2.0).sin().powi(2);
    let c = 2.0 * a.sqrt().atan2((1.0 - a).max(0.0).sqrt());
    EARTH_RADIUS_KM * c
}

/// Direction cardinale en français (8 secteurs) : (« Nord-Est », « NE »).
pub fn cardinal(deg: f64) -> (&'static str, &'static str) {
    let index = (((deg + 22.5) % 360.0) / 45.0).floor() as usize;
    const SECTORS: [(&str, &str); 8] = [
        ("Nord", "N"),
        ("Nord-Est", "NE"),
        ("Est", "E"),
        ("Sud-Est", "SE"),
        ("Sud", "S"),
        ("Sud-Ouest", "SO"),
        ("Ouest", "O"),
        ("Nord-Ouest", "NO"),
    ];
    SECTORS[index % 8]
}

/// Calcule les conseils simples d'orientation d'antenne entre l'auditeur et un émetteur.
pub fn guidance(user: &Position, tx: &Position) -> Guidance {
    let bearing = bearing_deg(user, tx);
    let distance = distance_km(user, tx);
    let (direction, direction_short) = cardinal(bearing);

    // Un fil tendu (dipôle ou long fil) capte au maximum perpendiculairement à son axe.
    let wire_a = (bearing + 90.0) % 180.0;
    let wire_b = (wire_a + 180.0) % 360.0;
    let (end_a, _) = cardinal(wire_a);
    let (end_b, _) = cardinal(wire_b);
    let wire_axis_label = format!("{end_a} ↔ {end_b}");

    let wire_tip = format!(
        "Antenne filaire : tendez votre fil sur l'axe {wire_axis_label} \
         (perpendiculaire à l'émetteur, qui se trouve au {direction}). \
         Un fil capte par ses côtés, pas par ses pointes."
    );
    let window_tip = format!(
        "Fenêtre / fouet vertical : placez l'antenne près d'une fenêtre dégagée \
         côté {direction}, le plus loin possible des chargeurs et écrans."
    );
    let loop_tip = format!(
        "Antenne boucle (loop) : pointez la tranche de la boucle vers le {direction} \
         ({:.0}°).",
        bearing
    );

    Guidance {
        transmitter_label: tx.label.clone(),
        bearing_deg: bearing,
        distance_km: distance,
        wire_axis_deg: wire_a,
        direction,
        direction_short,
        wire_axis_label,
        wire_tip,
        window_tip,
        loop_tip,
    }
}

/// Émetteur de référence (Moscou) utilisé quand aucune station précise n'est
/// encore choisie (par exemple dans l'assistant de premier lancement).
pub fn default_reference_tx() -> Position {
    Position {
        lat: 55.75,
        lon: 37.62,
        label: "Moscou, Russie (S28 / stations majeures)".to_string(),
    }
}

/// Réglage physique conseillé pour le kit dipôle télescopique RTL-SDR Blog V4.
#[derive(Debug, Clone, PartialEq)]
pub struct DipoleSetup {
    /// Longueur théorique quart d'onde par brin, en centimètres.
    pub ideal_arm_cm: f32,
    /// Longueur pratique à régler sur chaque brin télescopique (plafonnée à 100 cm).
    pub recommended_arm_cm: f32,
    /// Angle conseillé entre les deux brins (180° à plat en HF/VHF linéaire).
    pub angle_deg: u16,
    /// Vrai lorsque la demi-onde dépasse les ~2 m du kit télescopique (bande HF).
    pub is_electrically_short: bool,
    /// Consigne courte affichée dans le panneau d'alignement.
    pub summary: String,
}

/// Calcule la longueur de brin optimale pour un dipôle télescopique RTL-SDR Blog V4.
///
/// La formule quart d'onde avec facteur de vélocité 0,95 donne `L = 7125 / f_MHz` cm
/// par brin. Les brins télescopiques du kit RTL-SDR V4 mesurent au maximum ~100 cm
/// chacun (minimum ~15 cm).
pub fn dipole_setup(frequency_hz: u32) -> DipoleSetup {
    const MAX_ARM_CM: f32 = 100.0;
    const MIN_ARM_CM: f32 = 15.0;

    if frequency_hz == 0 {
        return DipoleSetup {
            ideal_arm_cm: MAX_ARM_CM,
            recommended_arm_cm: MAX_ARM_CM,
            angle_deg: 180,
            is_electrically_short: true,
            summary: "Dipôle RTL-SDR V4 : déployez les deux brins au maximum (~100 cm chacun), à plat (180°).".into(),
        };
    }

    let freq_mhz = (frequency_hz as f64 / 1_000_000.0).max(0.01);
    let ideal_arm_cm = (7_125.0 / freq_mhz) as f32;
    let is_electrically_short = ideal_arm_cm > MAX_ARM_CM;
    let recommended_arm_cm = ideal_arm_cm.clamp(MIN_ARM_CM, MAX_ARM_CM);

    let summary = if is_electrically_short {
        format!(
            "Dipôle V4 : brins au maximum (~100 cm × 2) · à plat 180° \
             (ondes courtes : l'orientation et le dégagement priment)."
        )
    } else if ideal_arm_cm < MIN_ARM_CM {
        format!(
            "Dipôle V4 : repliez les brins au minimum (~{:.0} cm × 2) · à plat 180°.",
            recommended_arm_cm
        )
    } else {
        format!(
            "Dipôle V4 : réglez chaque brin sur {:.0} cm · écartés à 180°.",
            recommended_arm_cm
        )
    };

    DipoleSetup {
        ideal_arm_cm,
        recommended_arm_cm,
        angle_deg: 180,
        is_electrically_short,
        summary,
    }
}

/// Mesure instantanée du signal dans la bande passante par rapport au bruit voisin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SignalMetrics {
    /// Puissance de crête dans le canal accordé, en dB.
    pub signal_db: f32,
    /// Plancher de bruit médian autour du canal, en dB.
    pub noise_floor_db: f32,
    /// Rapport signal sur bruit (SNR = signal - bruit), en dB (≥ 0).
    pub snr_db: f32,
}

/// Mesure le rapport signal/bruit (SNR) de la station accordée à partir du spectre FFT.
///
/// `spectrum` est centré sur la fréquence écoutée et couvre `sample_rate / 2` Hz.
/// Le plancher de bruit est estimé par la médiane des canaux adjacents afin de
/// rester insensible aux stations voisines.
pub fn measure_signal_snr(
    spectrum: &[f32],
    sample_rate: u32,
    bandwidth_hz: f32,
) -> Option<SignalMetrics> {
    if spectrum.len() < 32 || sample_rate == 0 {
        return None;
    }
    let center = spectrum.len() / 2;
    let hz_per_bin = (sample_rate as f32 * 0.5) / spectrum.len() as f32;
    if !hz_per_bin.is_finite() || hz_per_bin <= 0.0 {
        return None;
    }

    let half_passband = ((bandwidth_hz.max(400.0) * 0.5) / hz_per_bin)
        .ceil()
        .clamp(2.0, 32.0) as usize;
    let sig_lo = center.saturating_sub(half_passband);
    let sig_hi = (center + half_passband).min(spectrum.len() - 1);

    let mut signal_db = f32::NEG_INFINITY;
    for &v in &spectrum[sig_lo..=sig_hi] {
        if v.is_finite() && v > signal_db {
            signal_db = v;
        }
    }
    if !signal_db.is_finite() {
        return None;
    }

    let guard = half_passband + 4;
    let outer = (half_passband + 80).min(center);
    let mut noise_bins: Vec<f32> = Vec::with_capacity(160);
    if outer > guard {
        for i in (center - outer)..=(center - guard) {
            let v = spectrum[i];
            if v.is_finite() {
                noise_bins.push(v);
            }
        }
        for i in (center + guard)..=(center + outer).min(spectrum.len() - 1) {
            let v = spectrum[i];
            if v.is_finite() {
                noise_bins.push(v);
            }
        }
    }
    if noise_bins.is_empty() {
        return None;
    }
    let mid = noise_bins.len() / 2;
    let noise_floor_db = *noise_bins.select_nth_unstable_by(mid, f32::total_cmp).1;
    let snr_db = (signal_db - noise_floor_db).max(0.0);

    Some(SignalMetrics {
        signal_db,
        noise_floor_db,
        snr_db,
    })
}

/// Écart angulaire minimal (en degrés, dans `[-90°, +90°]`) entre l'axe actuel
/// d'un dipôle (`current_deg`) et son axe cible (`target_axis_deg`).
///
/// Un dipôle symétrique possède une périodicité de 180° : 30° et 210° sont
/// équivalents. Un résultat positif signifie « tourner dans le sens horaire
/// (vers la droite) », négatif « dans le sens anti-horaire (vers la gauche) ».
pub fn dipole_angular_error(current_deg: f64, target_axis_deg: f64) -> f64 {
    let mut diff = (target_axis_deg - current_deg).rem_euclid(180.0);
    if diff > 90.0 {
        diff -= 180.0;
    }
    diff
}

/// État courant de l'assistant d'alignement en temps réel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlignmentState {
    /// Aucun signal actif (moteur arrêté).
    Waiting,
    /// Collecte initiale (< 1 s) avant de guider la rotation.
    Calibrating,
    /// Balayage en cours : l'utilisateur tourne le dipôle pour maximiser le SNR.
    Sweeping,
    /// Alignement optimal verrouillé (proche du pic et stable, ou axe aligné).
    Locked,
}

impl AlignmentState {
    pub fn code(self) -> &'static str {
        match self {
            AlignmentState::Waiting => "waiting",
            AlignmentState::Calibrating => "calibrating",
            AlignmentState::Sweeping => "sweeping",
            AlignmentState::Locked => "locked",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            AlignmentState::Waiting => "EN ATTENTE",
            AlignmentState::Calibrating => "CALIBRATION",
            AlignmentState::Sweeping => "ALIGNEMENT EN COURS",
            AlignmentState::Locked => "ALIGNEMENT OPTIMAL",
        }
    }
}

/// Tendance instantanée du signal pendant la rotation du dipôle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlignmentTrend {
    Rising,
    Falling,
    Steady,
}

impl AlignmentTrend {
    pub fn code(self) -> &'static str {
        match self {
            AlignmentTrend::Rising => "rising",
            AlignmentTrend::Falling => "falling",
            AlignmentTrend::Steady => "steady",
        }
    }
}

/// Instantané consultable par l'interface bureau et par le serveur web.
#[derive(Debug, Clone, PartialEq)]
pub struct AlignmentSnapshot {
    pub state: AlignmentState,
    pub trend: AlignmentTrend,
    pub snr_db: f32,
    pub signal_db: f32,
    pub noise_floor_db: f32,
    pub peak_snr_db: f32,
    pub min_snr_db: f32,
    pub delta_from_peak_db: f32,
    pub quality_pct: u8,
    pub history: Vec<f32>,
    /// Cap actuel du dipôle (0..360°), si fourni par la boussole mobile ou le cadran.
    pub heading_deg: Option<f64>,
    /// Vrai si le cap provient d'un capteur (boussole téléphone) et non d'un réglage manuel.
    pub heading_from_sensor: bool,
    /// Écart angulaire vers l'axe cible (`[-90°, +90°]`), si cap et cible connus.
    pub angular_error_deg: Option<f64>,
    /// Carte polaire mesurée : meilleur SNR relevé par tranche de 5° (0°..175°).
    pub polar_snr: [Option<f32>; 36],
    /// Consigne claire en français, style application Starlink.
    pub instruction: String,
}

impl Default for AlignmentSnapshot {
    fn default() -> Self {
        Self {
            state: AlignmentState::Waiting,
            trend: AlignmentTrend::Steady,
            snr_db: 0.0,
            signal_db: -120.0,
            noise_floor_db: -120.0,
            peak_snr_db: 0.0,
            min_snr_db: 0.0,
            delta_from_peak_db: 0.0,
            quality_pct: 0,
            history: Vec::new(),
            heading_deg: None,
            heading_from_sensor: false,
            angular_error_deg: None,
            polar_snr: [None; 36],
            instruction: "Lancez l'écoute d'une station pour activer l'alignement en temps réel.".into(),
        }
    }
}

/// Suivi temps réel de l'orientation du dipôle par mesure RF (SNR) et boussole optionnelle.
pub struct AlignmentTracker {
    frequency_hz: u32,
    samples: u32,
    snr_fast: f32,
    snr_slow: f32,
    signal_db: f32,
    noise_floor_db: f32,
    peak_snr_db: f32,
    min_snr_db: f32,
    steady_near_peak: u32,
    history: VecDeque<f32>,
    heading_deg: Option<f64>,
    heading_from_sensor: bool,
    heading_updated_at: Option<Instant>,
    polar_snr: [Option<f32>; 36],
}

impl Default for AlignmentTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl AlignmentTracker {
    const HISTORY_CAP: usize = 120;
    /// Durée au-delà de laquelle un cap envoyé par un smartphone est considéré expiré.
    const SENSOR_TIMEOUT: Duration = Duration::from_secs(6);

    pub fn new() -> Self {
        Self {
            frequency_hz: 0,
            samples: 0,
            snr_fast: 0.0,
            snr_slow: 0.0,
            signal_db: -120.0,
            noise_floor_db: -120.0,
            peak_snr_db: 0.0,
            min_snr_db: 0.0,
            steady_near_peak: 0,
            history: VecDeque::with_capacity(Self::HISTORY_CAP),
            heading_deg: None,
            heading_from_sensor: false,
            heading_updated_at: None,
            polar_snr: [None; 36],
        }
    }

    /// Réinitialise le pic, la courbe et la carte polaire pour un nouveau balayage 180°.
    pub fn reset_peak(&mut self) {
        self.samples = 0;
        self.peak_snr_db = 0.0;
        self.min_snr_db = 0.0;
        self.steady_near_peak = 0;
        self.history.clear();
        self.polar_snr = [None; 36];
    }

    /// Met à jour l'angle physique connu du dipôle (boussole téléphone ou cadran manuel).
    pub fn set_heading(&mut self, heading_deg: Option<f64>, from_sensor: bool) {
        self.heading_deg = heading_deg.map(|d| d.rem_euclid(360.0));
        self.heading_from_sensor = from_sensor && self.heading_deg.is_some();
        self.heading_updated_at = self.heading_deg.map(|_| Instant::now());
    }

    /// Efface les mesures RF lorsque la réception s'arrête.
    pub fn clear_signal(&mut self) {
        self.frequency_hz = 0;
        self.reset_peak();
    }

    /// Alimente le suivi avec un nouveau spectre FFT (typiquement à ~10 Hz).
    pub fn update(
        &mut self,
        spectrum: &[f32],
        sample_rate: u32,
        bandwidth_hz: f32,
        frequency_hz: u32,
    ) {
        // Expire le cap du capteur mobile s'il n'envoie plus rien.
        if self.heading_from_sensor
            && self
                .heading_updated_at
                .map(|t| t.elapsed() > Self::SENSOR_TIMEOUT)
                .unwrap_or(false)
        {
            self.heading_deg = None;
            self.heading_from_sensor = false;
            self.heading_updated_at = None;
        }

        // Changement de station (> 5 kHz) : nouveau balayage automatique.
        if frequency_hz != 0
            && self.frequency_hz != 0
            && frequency_hz.abs_diff(self.frequency_hz) > 5_000
        {
            self.reset_peak();
        }
        self.frequency_hz = frequency_hz;

        let Some(metrics) = measure_signal_snr(spectrum, sample_rate, bandwidth_hz) else {
            return;
        };

        if self.samples == 0 {
            self.snr_fast = metrics.snr_db;
            self.snr_slow = metrics.snr_db;
            self.signal_db = metrics.signal_db;
            self.noise_floor_db = metrics.noise_floor_db;
            self.peak_snr_db = metrics.snr_db;
            self.min_snr_db = metrics.snr_db;
        } else {
            // Double lissage exponentiel : rapide pour réagir à la main, lent pour la tendance.
            self.snr_fast = self.snr_fast * 0.65 + metrics.snr_db * 0.35;
            self.snr_slow = self.snr_slow * 0.90 + metrics.snr_db * 0.10;
            self.signal_db = self.signal_db * 0.70 + metrics.signal_db * 0.30;
            self.noise_floor_db = self.noise_floor_db * 0.85 + metrics.noise_floor_db * 0.15;
            if self.snr_fast > self.peak_snr_db {
                self.peak_snr_db = self.snr_fast;
            }
            if self.snr_fast < self.min_snr_db {
                self.min_snr_db = self.snr_fast;
            }
        }
        self.samples = self.samples.saturating_add(1);

        if self.history.len() == Self::HISTORY_CAP {
            self.history.pop_front();
        }
        self.history.push_back(self.snr_fast);

        // Si l'orientation est connue, alimenter la carte polaire mesurée (tranches de 5° sur 0..180°).
        if let Some(heading) = self.heading_deg {
            let sector = ((heading.rem_euclid(180.0) / 5.0).floor() as usize).min(35);
            let best = self.polar_snr[sector].map_or(self.snr_fast, |prev| prev.max(self.snr_fast));
            self.polar_snr[sector] = Some(best);
        }

        let delta_peak = self.snr_fast - self.peak_snr_db;
        let trend_diff = self.recent_trend_diff();
        if self.samples >= 10 && delta_peak >= -1.5 && trend_diff.abs() < 0.8 {
            self.steady_near_peak = self.steady_near_peak.saturating_add(1);
        } else {
            self.steady_near_peak = 0;
        }
    }

    /// Variation récente du SNR (~0,4 s) pour détecter montée, dépassement ou stabilité.
    fn recent_trend_diff(&self) -> f32 {
        let ref_snr = if self.history.len() >= 5 {
            self.history[self.history.len() - 5]
        } else {
            self.snr_slow
        };
        self.snr_fast - ref_snr
    }

    /// Produit un instantané prêt à afficher dans la fenêtre ou le navigateur.
    pub fn snapshot(&self, target_axis_deg: Option<f64>) -> AlignmentSnapshot {
        if self.samples == 0 {
            return AlignmentSnapshot {
                heading_deg: self.heading_deg,
                heading_from_sensor: self.heading_from_sensor,
                angular_error_deg: self
                    .heading_deg
                    .zip(target_axis_deg)
                    .map(|(h, t)| dipole_angular_error(h, t)),
                ..AlignmentSnapshot::default()
            };
        }

        let delta_from_peak_db = (self.snr_fast - self.peak_snr_db).min(0.0);
        let trend_diff = self.recent_trend_diff();
        let trend = if trend_diff > 0.45 {
            AlignmentTrend::Rising
        } else if trend_diff < -0.45 {
            AlignmentTrend::Falling
        } else {
            AlignmentTrend::Steady
        };

        let angular_error_deg = self
            .heading_deg
            .zip(target_axis_deg)
            .map(|(h, t)| dipole_angular_error(h, t));

        // Qualité en % : si on a déjà observé un pic réel, rapport au pic ; sinon échelle absolue (0..25 dB).
        let quality_f = if self.peak_snr_db >= 3.0 {
            (self.snr_fast / self.peak_snr_db).clamp(0.0, 1.0)
        } else {
            (self.snr_fast / 20.0).clamp(0.0, 1.0)
        };
        let quality_pct = (quality_f * 100.0).round().clamp(0.0, 100.0) as u8;

        let compass_locked = angular_error_deg.map(|e| e.abs() <= 8.0).unwrap_or(false);
        let rf_locked = self.steady_near_peak >= 8 && self.peak_snr_db >= 4.0 && quality_pct >= 88;

        let state = if self.samples < 8 {
            AlignmentState::Calibrating
        } else if (angular_error_deg.is_some() && compass_locked && (rf_locked || self.snr_fast >= 4.0))
            || (angular_error_deg.is_none() && rf_locked)
        {
            AlignmentState::Locked
        } else {
            AlignmentState::Sweeping
        };

        let instruction = match (state, angular_error_deg, trend) {
            (AlignmentState::Calibrating, _, _) => {
                "Stabilisez le dipôle 1 seconde, puis tournez-le lentement…".into()
            }
            (AlignmentState::Locked, Some(err), _) => format!(
                "✓ Alignement optimal — axe calé (±{:.0}°) · SNR +{:.1} dB ({quality_pct} % du pic)",
                err.abs(),
                self.snr_fast
            ),
            (AlignmentState::Locked, None, _) => format!(
                "✓ Alignement optimal — ne bougez plus le dipôle (SNR +{:.1} dB · {quality_pct} % du pic)",
                self.snr_fast
            ),
            (_, Some(err), _) if err > 8.0 => format!(
                "↻ Tournez le dipôle de {:.0}° vers la droite (sens horaire) · SNR +{:.1} dB",
                err, self.snr_fast
            ),
            (_, Some(err), _) if err < -8.0 => format!(
                "↺ Tournez le dipôle de {:.0}° vers la gauche (sens anti-horaire) · SNR +{:.1} dB",
                err.abs(),
                self.snr_fast
            ),
            (_, _, AlignmentTrend::Rising) => format!(
                "▲ Signal en hausse (+{:.1} dB) — continuez à tourner dans ce sens",
                trend_diff
            ),
            (_, _, AlignmentTrend::Falling) if delta_from_peak_db < -1.5 => format!(
                "↺ Pic dépassé ({:.1} dB sous le max) — revenez légèrement en arrière",
                delta_from_peak_db
            ),
            _ if delta_from_peak_db < -2.0 => format!(
                "↺ Signal {:.1} dB sous le meilleur pic (+{:.1} dB) — revenez vers le pic",
                delta_from_peak_db, self.peak_snr_db
            ),
            _ => format!(
                "↻ Tournez lentement le dipôle sur 180° pour repérer le pic (actuel +{:.1} dB)",
                self.snr_fast
            ),
        };

        AlignmentSnapshot {
            state,
            trend,
            snr_db: self.snr_fast,
            signal_db: self.signal_db,
            noise_floor_db: self.noise_floor_db,
            peak_snr_db: self.peak_snr_db,
            min_snr_db: self.min_snr_db,
            delta_from_peak_db,
            quality_pct,
            history: self.history.iter().copied().collect(),
            heading_deg: self.heading_deg,
            heading_from_sensor: self.heading_from_sensor,
            angular_error_deg,
            polar_snr: self.polar_snr,
            instruction,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_calcul_d_azimut_et_de_distance_est_coherent() {
        let bruxelles = Position {
            lat: 50.85,
            lon: 4.35,
            label: "Bruxelles".into(),
        };
        let moscou = Position {
            lat: 55.75,
            lon: 37.62,
            label: "Moscou".into(),
        };
        let az = bearing_deg(&bruxelles, &moscou);
        let dist = distance_km(&bruxelles, &moscou);
        // De Bruxelles vers Moscou : ~64° (Nord-Est / Est) et ~2 250 km.
        assert!((az - 64.0).abs() < 4.0, "azimut inattendu : {az:.1}°");
        assert!((dist - 2_250.0).abs() < 80.0, "distance inattendue : {dist:.0} km");
    }

    #[test]
    fn les_coordonnees_dms_de_priyom_sont_lues() {
        let e11 = resolve_transmitter("52°25'46\"N 20°52'53\"E (Warsaw, Poland)").unwrap();
        assert!((e11.lat - 52.429).abs() < 0.01);
        assert!((e11.lon - 20.881).abs() < 0.01);
        assert_eq!(e11.label, "Warsaw, Poland");

        let v32 = resolve_transmitter("48°41'26\"N 9°05'12\"E (Stuttgart, Germany)").unwrap();
        assert!((v32.lat - 48.69).abs() < 0.02);
        assert!((v32.lon - 9.086).abs() < 0.02);
    }

    #[test]
    fn les_villes_et_pays_du_catalogue_sont_reconnus() {
        assert!(resolve_transmitter("Moscow, Russia").is_some());
        assert!(resolve_transmitter("Controlled from Saint Petersburg").is_some());
        assert!(resolve_transmitter("Republic of Belarus").is_some());
        assert!(resolve_transmitter("Taiwan").is_some());
        assert!(resolve_transmitter("").is_none());
    }

    #[test]
    fn le_conseil_filaire_est_perpendiculaire_a_l_emetteur() {
        let paris = Position {
            lat: 48.86,
            lon: 2.35,
            label: "Paris".into(),
        };
        let moscou = default_reference_tx();
        let g = guidance(&paris, &moscou);
        // Vers l'Est-Nord-Est (~60°) -> le fil doit être tendu Nord-Ouest ↔ Sud-Est (~150°).
        let diff = ((g.wire_axis_deg - g.bearing_deg).abs() % 180.0 - 90.0).abs();
        assert!(diff < 1.0, "axe fil non perpendiculaire : diff={diff}");
        assert!(g.wire_tip.contains("perpendiculaire"));
        assert!(g.window_tip.contains(g.direction));
    }

    #[test]
    fn le_reglage_dipole_v4_s_adapte_a_la_frequence() {
        // Ondes courtes (4625 kHz) : brins au max (100 cm), électriquement court.
        let hf = dipole_setup(4_625_000);
        assert!(hf.is_electrically_short);
        assert!((hf.recommended_arm_cm - 100.0).abs() < 0.1);
        assert_eq!(hf.angle_deg, 180);

        // VHF (144 MHz) : ~49.5 cm par brin.
        let vhf = dipole_setup(144_000_000);
        assert!(!vhf.is_electrically_short);
        assert!((vhf.recommended_arm_cm - 49.5).abs() < 1.0);
    }

    #[test]
    fn la_mesure_snr_distingue_le_signal_du_plancher_de_bruit() {
        let mut spectrum = vec![-90.0f32; 1024];
        // Signal fort au centre (+22 dB au-dessus du bruit) + station voisine hors bande.
        spectrum[512] = -68.0;
        spectrum[513] = -70.0;
        spectrum[650] = -40.0; // station voisine : la médiane doit l'ignorer.

        let m = measure_signal_snr(&spectrum, 960_000, 2_700.0).unwrap();
        assert!((m.signal_db - (-68.0)).abs() < 0.01);
        assert!((m.noise_floor_db - (-90.0)).abs() < 0.01);
        assert!((m.snr_db - 22.0).abs() < 0.01);
    }

    #[test]
    fn l_erreur_angulaire_du_dipole_respecte_la_symetrie_180() {
        // Un dipôle à 210° est identique à 30°.
        assert!(dipole_angular_error(210.0, 30.0).abs() < 0.01);
        assert!((dipole_angular_error(10.0, 40.0) - 30.0).abs() < 0.01);
        assert!((dipole_angular_error(40.0, 10.0) - (-30.0)).abs() < 0.01);
        // Passage par 0° / 180° : de 170° vers 10° = +20° (horaire).
        assert!((dipole_angular_error(170.0, 10.0) - 20.0).abs() < 0.01);
    }

    #[test]
    fn le_suivi_d_alignement_detecte_pic_depassement_et_verrouillage() {
        let mut tracker = AlignmentTracker::new();
        let make_spec = |snr: f32| {
            let mut s = vec![-90.0f32; 1024];
            s[512] = -90.0 + snr;
            s
        };

        // Montée progressive jusqu'au pic à 20 dB.
        for step in 0..12 {
            let snr = 6.0 + step as f32 * 1.2;
            tracker.update(&make_spec(snr), 960_000, 2_700.0, 4_625_000);
        }
        let rising = tracker.snapshot(None);
        assert_eq!(rising.trend, AlignmentTrend::Rising);
        assert!(rising.peak_snr_db > 15.0);

        // Dépassement du pic : le signal redescend.
        for _ in 0..6 {
            tracker.update(&make_spec(10.0), 960_000, 2_700.0, 4_625_000);
        }
        let fallen = tracker.snapshot(None);
        assert_eq!(fallen.trend, AlignmentTrend::Falling);
        assert!(fallen.delta_from_peak_db < -1.5);
        assert!(fallen.instruction.contains("Pic dépassé"));

        // Retour stable au pic : verrouillage optimal.
        for _ in 0..20 {
            tracker.update(&make_spec(20.0), 960_000, 2_700.0, 4_625_000);
        }
        let locked = tracker.snapshot(None);
        assert_eq!(locked.state, AlignmentState::Locked);
        assert!(locked.quality_pct >= 90);
    }
}
