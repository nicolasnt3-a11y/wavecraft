//! La page servie aux navigateurs.
//!
//! Une seule page, sans framework ni ressource extérieure : la feuille de style
//! reprend les variables de [`crate::theme`], donc exactement les gris du site.
//! Le son est reconstruit dans le navigateur à partir des échantillons bruts
//! servis par `/api/son`, ce qui évite tout format audio intermédiaire.

use crate::theme;

/// Page d'entrée, quand un mot de passe protège le serveur.
pub fn login() -> String {
    format!(
        r#"<!doctype html>
<html lang="fr"><head>
<meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>Wavecraft</title>
<style>{style}
.entree {{ max-width: 380px; margin: 18vh auto; }}
</style></head>
<body><div class="entree">
<h1 class="marque">WAVECRAFT</h1>
<p class="discret">Ce poste d'écoute est protégé par un mot de passe.</p>
<form method="post" action="/entrer">
  <input type="password" name="mot" autofocus placeholder="Mot de passe">
  <button type="submit">Entrer</button>
</form>
</div></body></html>"#,
        style = style()
    )
}

/// Le poste d'écoute.
pub fn index() -> String {
    format!(
        r#"<!doctype html>
<html lang="fr"><head>
<meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>Wavecraft</title>
<style>{style}</style></head>
<body>
<header>
  <span class="marque">WAVECRAFT</span>
  <span class="discret espace">SERVEUR · NAVIGATEUR</span>
  <a href="/antenne" class="discret espace" style="margin-left:12px;">◎ Alignement dipôle</a>
  <span class="horloge" id="horloge"></span>
</header>

<main>
  <section class="colonne">
    <p class="discret espace" id="entete">—</p>
    <p class="frequence"><span id="frequence">—</span> <span class="unite">kHz</span></p>
    <canvas id="cascade" width="512" height="300"></canvas>
    <div class="barre">
      <button id="son">▶ Écouter</button>
      <span class="smetre"><span id="jauge"></span></span>
      <span id="smetre" class="discret">S0</span>
      <button id="enregistrer">● Enregistrer</button>
    </div>
    <div class="barre">
      <label class="discret"><input type="checkbox" id="morseactif"> Décoder le Morse</label>
      <span class="discret" id="vitesse"></span>
      <button id="effacer">Effacer</button>
    </div>
    <pre id="morse" class="morse"></pre>
  </section>

  <aside class="colonne">
    <p class="discret espace">Catalogue</p>
    <div id="stations" class="liste"></div>
    <p class="discret espace">Journal</p>
    <div id="journal" class="liste journal"></div>
  </aside>
</main>

<footer>
  <span id="message" class="discret"></span>
  <span class="discret">Priyom.org · GPL-3.0 · <a href="https://nthill.be/wavecraft/">nthill.be/wavecraft</a></span>
</footer>

<script>{script}</script>
</body></html>"#,
        style = style(),
        script = script()
    )
}

fn style() -> String {
    format!(
        r#"{variables}
* {{ box-sizing: border-box; }}
body {{
  margin: 0; background: var(--bg); color: var(--ink);
  font-family: var(--mono); font-size: 13px; line-height: 1.5;
}}
a {{ color: var(--ink); }}
header {{
  display: flex; align-items: center; gap: 16px; height: 48px; padding: 0 20px;
  background: var(--bg-2); border-bottom: 1px solid var(--line);
}}
.marque {{ letter-spacing: 3px; font-weight: 600; color: var(--white); }}
.espace {{ letter-spacing: 2px; text-transform: uppercase; font-size: 11px; }}
.horloge {{ margin-left: auto; color: var(--ink-2); letter-spacing: 2px; font-size: 12px; }}
main {{ display: flex; gap: 24px; padding: 24px 20px; align-items: flex-start; flex-wrap: wrap; }}
.colonne {{ flex: 1 1 420px; min-width: 320px; }}
.discret {{ color: var(--ink-t); }}
.frequence {{ font-size: 44px; margin: 4px 0 14px; color: var(--white); }}
.unite {{ font-size: 15px; color: var(--ink-t); }}
canvas {{
  width: 100%; height: 300px; display: block; background: var(--bg);
  border: 1px solid var(--line); image-rendering: pixelated;
}}
.barre {{ display: flex; align-items: center; gap: 14px; margin: 14px 0; flex-wrap: wrap; }}
.barre label {{ display: flex; align-items: center; gap: 8px; }}
.barre input[type=checkbox] {{ width: auto; margin: 0; accent-color: var(--white); }}
button, input {{
  font-family: var(--mono); font-size: 13px; color: var(--ink);
  background: var(--bg); border: 1px solid var(--ink-4); padding: 8px 14px;
}}
button:hover {{ background: var(--white); color: var(--bg); cursor: pointer; }}
input {{ width: 100%; margin-bottom: 10px; }}
.smetre {{
  flex: 1 1 140px; height: 14px; background: var(--bg);
  border: 1px solid var(--ink-4); display: block; max-width: 280px;
}}
.smetre > span {{ display: block; height: 100%; width: 0; background: var(--white); }}
.morse {{
  margin: 0; padding: 14px; min-height: 90px; white-space: pre-wrap; word-break: break-all;
  background: var(--bg-2); border: 1px solid var(--ink-4);
  font-size: 20px; letter-spacing: 4px; color: var(--ink);
}}
.liste {{ border-top: 1px solid var(--line); margin-bottom: 20px; }}
.ligne {{
  display: flex; align-items: center; gap: 12px; padding: 10px 8px;
  border-bottom: 1px solid var(--line); cursor: pointer;
}}
.ligne:hover {{ background: var(--bg-3); }}
.ligne .id {{ width: 56px; color: var(--white); }}
.ligne .nom {{ flex: 1; color: var(--ink); }}
.ligne .freq {{ width: 90px; color: var(--ink-2); text-align: right; }}
.ligne .quand {{ width: 150px; text-align: right; font-size: 11px; letter-spacing: 1px; color: var(--ink-t); }}
.ligne.encours .quand {{ color: var(--white); }}
.ligne.encours {{ background: var(--bg-3); }}
.journal .ligne {{ cursor: default; }}
footer {{
  display: flex; gap: 20px; justify-content: space-between; flex-wrap: wrap;
  padding: 12px 20px; border-top: 1px solid var(--line); font-size: 11px;
}}
@media (max-width: 900px) {{ .frequence {{ font-size: 32px; }} }}"#,
        variables = theme::css_variables()
    )
}

fn script() -> String {
    // Le script est écrit à la main, sans dépendance : il tient en une page et
    // n'a besoin que de `fetch`, d'un canevas et de l'API audio du navigateur.
    r#"
const $ = (id) => document.getElementById(id);
const cascade = $('cascade');
const dessin = cascade.getContext('2d');
let etat = null;
let audio = null, prochain = 0, joue = false, horloge = 0;

async function commande(ordre, valeur, texte) {
  const q = new URLSearchParams();
  if (valeur !== undefined) q.set('valeur', valeur);
  if (texte !== undefined) q.set('texte', texte);
  await fetch(`/api/commande/${ordre}?${q}`, { method: 'POST' });
}

async function rafraichir() {
  try {
    const reponse = await fetch('/api/etat');
    if (!reponse.ok) { return; }
    etat = await reponse.json();
  } catch (e) { return; }

  $('horloge').textContent = etat.horloge + (etat.auditeurs ? ` · ${etat.auditeurs} auditeur${etat.auditeurs > 1 ? 's' : ''}` : '');
  const entete = [etat.station || 'libre', etat.nom, etat.mode].filter(Boolean);
  $('entete').textContent = entete.join(' · ');
  $('frequence').textContent = etat.frequence_texte || '—';
  $('smetre').textContent = etat.smetre;
  $('message').textContent = etat.message || '';
  $('morseactif').checked = etat.morse_actif;
  $('vitesse').textContent = etat.morse_actif && etat.morse_vitesse > 0
    ? `${Math.round(etat.morse_vitesse)} mots/min` : '';
  $('morse').textContent = etat.morse || '';
  $('enregistrer').textContent = etat.enregistre ? '■ Arrêter' : '● Enregistrer';

  // Le S-mètre va de S0 à S9+30, comme dans la fenêtre.
  const niveau = Math.max(0, Math.min(1, (etat.niveau + 74) / 84));
  $('jauge').style.width = `${(niveau * 100).toFixed(0)}%`;

  if (etat.spectre && etat.spectre.length) { ligneCascade(etat.spectre); }
  listeStations(etat.stations || []);
  listeJournal(etat.log || []);
}

function ligneCascade(spectre) {
  const l = cascade.width, h = cascade.height;
  // On pousse l'image d'un point vers le bas, puis on écrit la ligne du haut.
  dessin.drawImage(cascade, 0, 1);
  const image = dessin.createImageData(l, 1);
  for (let x = 0; x < l; x++) {
    const v = spectre[Math.floor(x * spectre.length / l)];
    const i = x * 4;
    image.data[i] = image.data[i + 1] = image.data[i + 2] = v;
    image.data[i + 3] = 255;
  }
  dessin.putImageData(image, 0, 0);
  // Repère central : la station écoutée est au milieu.
  dessin.fillStyle = '#fff';
  dessin.fillRect(l / 2, 0, 1, h);
}

function listeStations(stations) {
  const hote = $('stations');
  const signature = stations.map((s) => s.id + s.quand).join('|');
  if (hote.dataset.signature === signature) { return; }
  hote.dataset.signature = signature;
  hote.innerHTML = '';
  for (const station of stations) {
    const ligne = document.createElement('div');
    ligne.className = 'ligne' + (station.encours ? ' encours' : '');
    ligne.innerHTML = `<span class="id"></span><span class="nom"></span>
      <span class="freq"></span><span class="quand"></span>`;
    ligne.children[0].textContent = station.id;
    ligne.children[1].textContent = station.nom || '';
    ligne.children[2].textContent = station.frequence ? `${station.frequence} kHz` : '—';
    ligne.children[3].textContent = station.quand;
    ligne.onclick = () => fetch(`/api/ecouter/${encodeURIComponent(station.id)}`, { method: 'POST' });
    hote.appendChild(ligne);
  }
}

function listeJournal(entrees) {
  const hote = $('journal');
  const signature = entrees.map((e) => e.at + e.station + e.rating).join('|');
  if (hote.dataset.signature === signature) { return; }
  hote.dataset.signature = signature;
  hote.innerHTML = '';
  for (const entree of entrees) {
    const ligne = document.createElement('div');
    ligne.className = 'ligne';
    ligne.innerHTML = `<span class="nom"></span><span class="freq"></span><span class="quand"></span>`;
    ligne.children[0].textContent = `${entree.at}  ${entree.station}`;
    ligne.children[1].textContent = `${entree.frequency_khz} kHz`;
    ligne.children[2].textContent = '★'.repeat(entree.rating) + (entree.tags ? ` ${entree.tags}` : '');
    hote.appendChild(ligne);
  }
}

// ----- Son ------------------------------------------------------------------
// Le serveur sert des échantillons bruts à 48 kHz, précédés de l'indice du
// premier d'entre eux. Le navigateur les enchaîne sans jamais recoller deux
// morceaux au même instant, ce qui éviterait les craquements.
async function pomper() {
  if (!joue) { return; }
  try {
    const reponse = await fetch(`/api/son?depuis=${horloge}&ms=700`);
    const octets = await reponse.arrayBuffer();
    if (octets.byteLength > 8) {
      const vue = new DataView(octets);
      const depart = Number(vue.getBigUint64(0, true));
      const nombre = (octets.byteLength - 8) / 2;
      const tampon = audio.createBuffer(1, nombre, 48000);
      const canal = tampon.getChannelData(0);
      for (let n = 0; n < nombre; n++) { canal[n] = vue.getInt16(8 + n * 2, true) / 32768; }
      horloge = depart + nombre;
      const source = audio.createBufferSource();
      source.buffer = tampon;
      source.connect(audio.destination);
      const maintenant = audio.currentTime;
      if (prochain < maintenant + 0.05) { prochain = maintenant + 0.25; }
      source.start(prochain);
      prochain += tampon.duration;
    }
  } catch (e) { /* une coupure réseau ne doit pas arrêter la boucle */ }
  setTimeout(pomper, 350);
}

$('son').onclick = async () => {
  if (joue) {
    joue = false;
    $('son').textContent = '▶ Écouter';
    await commande('quitter');
    return;
  }
  audio = audio || new (window.AudioContext || window.webkitAudioContext)({ sampleRate: 48000 });
  await audio.resume();
  horloge = etat ? etat.son_prochain : 0;
  prochain = 0;
  joue = true;
  $('son').textContent = '■ Couper';
  await commande('rejoindre');
  pomper();
};

$('enregistrer').onclick = () => commande('enregistrer', etat && etat.enregistre ? 0 : 1);
$('morseactif').onchange = (e) => commande('morse', e.target.checked ? 1 : 0);
$('effacer').onclick = () => commande('morse-effacer');
window.addEventListener('beforeunload', () => { if (joue) { navigator.sendBeacon('/api/commande/quitter'); } });

rafraichir();
setInterval(rafraichir, 250);
"#
    .to_string()
}

/// Viseur mobile d'alignement de l'antenne dipôle (style Starlink).
///
/// Utilise le magnétomètre du téléphone (`DeviceOrientationEvent`) pour envoyer
/// l'orientation physique du dipôle en temps réel au poste Wavecraft, tout en
/// affichant le SNR en direct et la consigne de rotation.
pub fn antenne() -> String {
    format!(
        r#"<!doctype html>
<html lang="fr"><head>
<meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1, maximum-scale=1">
<title>Wavecraft — Alignement dipôle</title>
<style>{style}
.antenne-wrap {{ max-width: 520px; margin: 0 auto; padding: 18px 16px 32px; }}
.radar-box {{ display: flex; justify-content: center; margin: 14px 0; }}
#radar {{ width: 310px; height: 310px; border: 1px solid var(--line); background: var(--bg); }}
#courbe {{ width: 100%; height: 64px; border: 1px solid var(--line); background: var(--bg); margin: 10px 0; }}
.badge {{ display: inline-block; padding: 4px 10px; border: 1px solid var(--ink-4); font-size: 11px; letter-spacing: 2px; }}
.badge.locked {{ background: var(--white); color: var(--bg); border-color: var(--white); font-weight: 600; }}
.consigne {{ font-size: 15px; color: var(--white); margin: 12px 0; min-height: 44px; }}
.metrics {{ display: grid; grid-template-columns: repeat(4, 1fr); gap: 8px; margin: 10px 0; }}
.metric {{ border: 1px solid var(--line); padding: 8px; background: var(--bg-2); text-align: center; }}
.metric .k {{ font-size: 10px; color: var(--ink-t); letter-spacing: 1px; display: block; }}
.metric .v {{ font-size: 15px; color: var(--white); }}
.actions {{ display: flex; gap: 10px; flex-wrap: wrap; margin: 12px 0; }}
.actions button {{ flex: 1 1 140px; }}
.manuel {{ margin-top: 12px; padding: 10px; border: 1px solid var(--line); background: var(--bg-2); }}
</style></head>
<body>
<header>
  <span class="marque">WAVECRAFT</span>
  <span class="discret espace">ALIGNEMENT DIPÔLE</span>
  <a href="/" class="horloge">← Poste</a>
</header>

<div class="antenne-wrap">
  <div style="display:flex;align-items:center;justify-content:space-between;gap:8px;flex-wrap:wrap;">
    <span id="badge" class="badge">EN ATTENTE</span>
    <span id="station" class="discret">—</span>
  </div>

  <p id="consigne" class="consigne">Posez votre téléphone le long de la barre du dipôle RTL-SDR V4…</p>

  <div class="radar-box">
    <canvas id="radar" width="310" height="310"></canvas>
  </div>

  <div class="metrics">
    <div class="metric"><span class="k">SNR</span><span class="v" id="snr">—</span></div>
    <div class="metric"><span class="k">PIC</span><span class="v" id="pic">—</span></div>
    <div class="metric"><span class="k">QUALITÉ</span><span class="v" id="qualite">—</span></div>
    <div class="metric"><span class="k">CAP</span><span class="v" id="cap">—</span></div>
  </div>

  <canvas id="courbe" width="480" height="64"></canvas>

  <div class="actions">
    <button id="boussole">◎ Activer la boussole</button>
    <button id="raz">↺ Réinitialiser le pic</button>
  </div>

  <p id="conseil" class="discret"></p>
  <p id="info" class="discret"></p>

  <div class="manuel">
    <label class="discret" style="display:flex;justify-content:space-between;">
      <span>Orientation manuelle du dipôle</span>
      <span id="manuel-val">—</span>
    </label>
    <input id="manuel" type="range" min="0" max="180" step="1" value="90">
  </div>
</div>

<script>{antenne_script}</script>
</body></html>"#,
        style = style(),
        antenne_script = antenne_script()
    )
}

fn antenne_script() -> String {
    r#"
const $ = id => document.getElementById(id);
const radar = $('radar').getContext('2d');
const courbe = $('courbe').getContext('2d');
let dernierEtat = null;
let capLocal = null;
let capteurActif = false;
let dernierEnvoi = 0;
let dejaVerrouille = false;

async function envoyerCap(deg, estCapteur) {
  const maintenant = Date.now();
  if (estCapteur && maintenant - dernierEnvoi < 180) return;
  dernierEnvoi = maintenant;
  const q = '?valeur=' + encodeURIComponent(deg.toFixed(1)) + '&texte=' + (estCapteur ? 'capteur' : 'manuel');
  try { await fetch('/api/commande/antenne-cap' + q, { method: 'POST' }); } catch (e) {}
}

function vers(cx, cy, deg, r) {
  const rad = (deg * Math.PI / 180) - Math.PI / 2;
  return [cx + r * Math.cos(rad), cy + r * Math.sin(rad)];
}

function erreurDipole(actuel, cible) {
  let d = ((cible - actuel) % 180 + 180) % 180;
  if (d > 90) d -= 180;
  return d;
}

function dessinerRadar(a) {
  const W = 310, H = 310, cx = W / 2, cy = H / 2, R = 124;
  radar.fillStyle = '#050505';
  radar.fillRect(0, 0, W, H);

  // Cercles concentriques + croix.
  [0.33, 0.66, 1.0].forEach((f, idx) => {
    radar.beginPath();
    radar.arc(cx, cy, R * f, 0, Math.PI * 2);
    radar.strokeStyle = idx === 2 ? '#3A3A3A' : '#222222';
    radar.lineWidth = 1;
    radar.stroke();
  });
  radar.strokeStyle = '#222222';
  radar.beginPath();
  radar.moveTo(cx - R, cy); radar.lineTo(cx + R, cy);
  radar.moveTo(cx, cy - R); radar.lineTo(cx, cy + R);
  radar.stroke();

  // Repères N / E / S / O.
  radar.font = '12px monospace';
  radar.textAlign = 'center';
  radar.textBaseline = 'middle';
  [['N', 0, -R - 14, '#FFFFFF'], ['E', R + 14, 0, '#8A8A8A'], ['S', 0, R + 14, '#8A8A8A'], ['O', -R - 14, 0, '#8A8A8A']]
    .forEach(([t, dx, dy, c]) => { radar.fillStyle = c; radar.fillText(t, cx + dx, cy + dy); });

  const cap = capLocal !== null ? capLocal : a.cap;
  const axeLobe = cap !== null && cap !== undefined ? cap : a.axe_dipole;

  // Lobes en 8 du dipôle.
  if (axeLobe !== null && axeLobe !== undefined) {
    radar.beginPath();
    for (let i = 0; i <= 72; i++) {
      const th = i * 5;
      const g = Math.abs(Math.sin((th - axeLobe) * Math.PI / 180));
      const [x, y] = vers(cx, cy, th, R * 0.82 * g);
      if (i === 0) radar.moveTo(x, y); else radar.lineTo(x, y);
    }
    radar.strokeStyle = a.etat === 'locked' ? '#A3A3A3' : '#3A3A3A';
    radar.lineWidth = 1.2;
    radar.stroke();
  }

  // Anneau RF temps réel.
  if (a.etat !== 'waiting') {
    const q = Math.max(0, Math.min(1, (a.qualite || 0) / 100));
    radar.beginPath();
    radar.arc(cx, cy, R * (0.18 + 0.76 * q), 0, Math.PI * 2);
    radar.strokeStyle = a.etat === 'locked' ? '#FFFFFF' : '#A3A3A3';
    radar.lineWidth = a.etat === 'locked' ? 2.5 : 1.4;
    radar.stroke();
  }

  // Axe cible + flèche vers l'émetteur.
  if (a.axe_dipole !== null && a.axe_dipole !== undefined) {
    const [x1, y1] = vers(cx, cy, a.axe_dipole, R * 0.85);
    const [x2, y2] = vers(cx, cy, a.axe_dipole + 180, R * 0.85);
    radar.save();
    radar.setLineDash([6, 4]);
    radar.beginPath(); radar.moveTo(x1, y1); radar.lineTo(x2, y2);
    radar.strokeStyle = '#8A8A8A'; radar.lineWidth = 2; radar.stroke();
    radar.restore();
  }
  if (a.azimut !== null && a.azimut !== undefined) {
    const [px, py] = vers(cx, cy, a.azimut, R * 0.90);
    radar.beginPath(); radar.moveTo(cx, cy); radar.lineTo(px, py);
    radar.strokeStyle = '#FFFFFF'; radar.lineWidth = 2; radar.stroke();
  }

  // Barre physique du dipôle + arc de guidage.
  if (cap !== null && cap !== undefined) {
    const [t1x, t1y] = vers(cx, cy, cap, R * 0.85);
    const [t2x, t2y] = vers(cx, cy, cap + 180, R * 0.85);
    const err = (a.axe_dipole !== null && a.axe_dipole !== undefined) ? erreurDipole(cap, a.axe_dipole) : null;
    const aligne = err !== null && Math.abs(err) <= 8;
    radar.beginPath(); radar.moveTo(t1x, t1y); radar.lineTo(t2x, t2y);
    radar.strokeStyle = (aligne || a.etat === 'locked') ? '#FFFFFF' : '#E4E4E4';
    radar.lineWidth = 3.5; radar.stroke();
    [[t1x, t1y], [t2x, t2y]].forEach(([x, y]) => {
      radar.beginPath(); radar.arc(x, y, 4.5, 0, Math.PI * 2);
      radar.fillStyle = '#FFFFFF'; radar.fill();
    });
    if (err !== null && Math.abs(err) > 4) {
      radar.beginPath();
      const steps = Math.max(4, Math.ceil(Math.abs(err) / 4));
      for (let i = 0; i <= steps; i++) {
        const [ax, ay] = vers(cx, cy, cap + err * (i / steps), R * 0.56);
        if (i === 0) radar.moveTo(ax, ay); else radar.lineTo(ax, ay);
      }
      radar.strokeStyle = '#FFFFFF'; radar.lineWidth = 2.2; radar.stroke();
    }
  }

  // Réticule central.
  if (a.etat === 'locked') {
    radar.beginPath(); radar.arc(cx, cy, 8, 0, Math.PI * 2);
    radar.strokeStyle = '#FFFFFF'; radar.lineWidth = 1.8; radar.stroke();
  }
  radar.beginPath(); radar.arc(cx, cy, 3, 0, Math.PI * 2);
  radar.fillStyle = '#FFFFFF'; radar.fill();
}

function dessinerCourbe(a) {
  const W = 480, H = 64;
  courbe.fillStyle = '#050505';
  courbe.fillRect(0, 0, W, H);
  const h = a.historique || [];
  if (h.length < 2) return;
  const max = Math.max(12, a.pic_snr_db || 0) * 1.15;
  const yOf = v => H - 5 - Math.max(0, Math.min(1, v / max)) * (H - 10);

  const py = yOf(a.pic_snr_db || 0);
  courbe.save();
  courbe.setLineDash([4, 4]);
  courbe.beginPath(); courbe.moveTo(0, py); courbe.lineTo(W, py);
  courbe.strokeStyle = '#616161'; courbe.stroke();
  courbe.restore();

  courbe.beginPath();
  for (let i = 0; i < h.length; i++) {
    const x = 4 + (W - 8) * (i / (h.length - 1));
    const y = yOf(h[i]);
    if (i === 0) courbe.moveTo(x, y); else courbe.lineTo(x, y);
  }
  courbe.strokeStyle = '#E4E4E4';
  courbe.lineWidth = 1.8;
  courbe.stroke();
}

function majAffichage(e) {
  const a = e.antenne || {};
  $('station').textContent = e.station ? (e.station + ' · ' + e.frequence_texte + ' kHz') : 'Aucune station';
  $('badge').textContent = a.etat_libelle || 'EN ATTENTE';
  $('badge').className = 'badge' + (a.etat === 'locked' ? ' locked' : '');
  $('consigne').textContent = a.consigne || '—';
  $('snr').textContent = a.etat === 'waiting' ? '—' : ('+' + (a.snr_db || 0).toFixed(1) + ' dB');
  $('pic').textContent = a.etat === 'waiting' ? '—' : ('+' + (a.pic_snr_db || 0).toFixed(1) + ' dB');
  $('qualite').textContent = a.etat === 'waiting' ? '—' : ((a.qualite || 0) + ' %');
  const cap = capLocal !== null ? capLocal : a.cap;
  $('cap').textContent = (cap !== null && cap !== undefined) ? (Math.round(cap) + '°') : '—';
  $('conseil').textContent = a.dipole_conseil ? ('━ ' + a.dipole_conseil) : '';
  $('info').textContent = a.emetteur
    ? ('→ Émetteur : ' + a.emetteur + ' (' + Math.round(a.azimut) + '° · ' + a.distance_km + ' km) · axe cible : ' + a.axe_libelle)
    : 'Localisez-vous dans Wavecraft pour afficher l\'azimut théorique de l\'émetteur.';

  if (a.etat === 'locked' && !dejaVerrouille) {
    dejaVerrouille = true;
    if (navigator.vibrate) navigator.vibrate(45);
  } else if (a.etat !== 'locked') {
    dejaVerrouille = false;
  }

  dessinerRadar(a);
  dessinerCourbe(a);
}

async function rafraichir() {
  try {
    const r = await fetch('/api/etat');
    if (!r.ok) return;
    dernierEtat = await r.json();
    majAffichage(dernierEtat);
  } catch (e) {}
}

function surOrientation(ev) {
  let heading = null;
  if (typeof ev.webkitCompassHeading === 'number' && !isNaN(ev.webkitCompassHeading)) {
    heading = ev.webkitCompassHeading;
  } else if (typeof ev.alpha === 'number' && !isNaN(ev.alpha)) {
    heading = (360 - ev.alpha) % 360;
  }
  if (heading === null) return;
  capLocal = (heading % 360 + 360) % 360;
  envoyerCap(capLocal, true);
  if (dernierEtat) majAffichage(dernierEtat);
}

$('boussole').onclick = async () => {
  if (capteurActif) return;
  try {
    if (typeof DeviceOrientationEvent !== 'undefined' && typeof DeviceOrientationEvent.requestPermission === 'function') {
      const perm = await DeviceOrientationEvent.requestPermission();
      if (perm !== 'granted') {
        $('consigne').textContent = 'Autorisation boussole refusée : utilisez le curseur manuel ci-dessous.';
        return;
      }
    }
    window.addEventListener('deviceorientationabsolute', surOrientation, true);
    window.addEventListener('deviceorientation', surOrientation, true);
    capteurActif = true;
    $('boussole').textContent = '● Boussole active';
  } catch (e) {
    $('consigne').textContent = 'Capteur indisponible (HTTPS requis sur certains mobiles) : utilisez le curseur manuel.';
  }
};

$('raz').onclick = async () => {
  try { await fetch('/api/commande/antenne-raz', { method: 'POST' }); } catch (e) {}
};

$('manuel').oninput = (ev) => {
  const val = Number(ev.target.value);
  $('manuel-val').textContent = val + '°';
  capLocal = val;
  envoyerCap(val, false);
  if (dernierEtat) majAffichage(dernierEtat);
};

rafraichir();
setInterval(rafraichir, 250);
"#
    .to_string()
}
