#!/usr/bin/env node
// Open-Core Entitlements i18n patcher: fills the empty msgstr of every new
// msgid introduced by this milestone across fr/en/de/es/pt_BR web catalogs.
// The pre-existing de/es/pt_BR backlog (~584 strings, M23-ui-dry deferred) is
// untouched — only the empty msgstr of msgids listed below are filled.
import { readFileSync, writeFileSync } from "node:fs";

// [msgid, en, fr, de, es, pt_BR] — msgids with straight apostrophes; the
// patcher folds curly apostrophes on lookup so source-style variants match.
const T = [
  ["Active model ready", "Active model ready", "Modèle actif prêt", "Aktives Modell bereit", "Modelo activo listo", "Modelo ativo pronto"],
  ["Activer une clé", "Activate a key", "Activer une clé", "Schlüssel aktivieren", "Activar una clave", "Ativar uma chave"],
  ["Activez une licence Pro (79 €/mois) pour personnaliser le cartouche", "Activate a Pro licence (€79/mo) to customize the title block", "Activez une licence Pro (79 €/mois) pour personnaliser le cartouche", "Aktivieren Sie eine Pro-Lizenz (79 €/Monat), um den Schriftblock anzupassen", "Active una licencia Pro (79 €/mes) para personalizar el cartucho", "Ative uma licença Pro (79 €/mês) para personalizar o cartucho"],
  ["Annexe nationale (FR / BE / DE / UK / EN), méthode EN 1990 6.10 ou 6.10a/b, cisaillement Timoshenko, P-Δ second ordre — et la suite de validation 41 / 41 benchmarks analytiques vérifie le solveur.", "National annex (FR / BE / DE / UK / EN), EN 1990 6.10 or 6.10a/b method, Timoshenko shear, second-order P-Δ — and the 41/41 analytical benchmark suite verifies the solver.", "Annexe nationale (FR / BE / DE / UK / EN), méthode EN 1990 6.10 ou 6.10a/b, cisaillement Timoshenko, P-Δ second ordre — et la suite de validation 41 / 41 benchmarks analytiques vérifie le solveur.", "Nationaler Anhang (FR / BE / DE / UK / EN), EN 1990 6.10 oder 6.10a/b-Verfahren, Timoshenko-Schub, P-Δ zweiter Ordnung — und die 41/41 analytische Benchmark-Suite verifiziert den Solver.", "Anexo nacional (FR / BE / DE / UK / EN), método EN 1990 6.10 o 6.10a/b, cortante Timoshenko, P-Δ de segundo orden — y la suite de validación 41/41 de benchmarks analíticos verifica el solver.", "Anexo nacional (FR / BE / DE / UK / EN), método EN 1990 6.10 ou 6.10a/b, cisalhamento Timoshenko, P-Δ de segunda ordem — e a suíte de validação 41/41 de benchmarks analíticos verifica o solver."],
  ["Annuel — 2 mois offerts", "Annual — 2 months free", "Annuel — 2 mois offerts", "Jährlich — 2 Monate gratis", "Anual — 2 meses gratis", "Anual — 2 meses grátis"],
  ["Audit-ready A4 vector PDF + Word .docx with a SHA-256 verification stamp and no watermark", "Audit-ready A4 vector PDF + Word .docx with a SHA-256 verification stamp and no watermark", "PDF vectoriel A4 prêt pour l'audit + Word .docx avec tampon de vérification SHA-256 et sans filigrane", "Prüfbarer A4-Vektor-PDF + Word .docx mit SHA-256-Verifikationsstempel und ohne Wasserzeichen", "PDF vectorial A4 listo para auditoría + Word .docx con sello de verificación SHA-256 y sin marca de agua", "PDF vetorial A4 pronto para auditoria + Word .docx com carimbo de verificação SHA-256 e sem marca d'água"],
  ["Branding du bureau d'études — Pro (79 €/mois)", "Engineering firm branding — Pro (€79/mo)", "Branding du bureau d'études — Pro (79 €/mois)", "Branding des Ingenieurbüros — Pro (79 €/Monat)", "Branding del gabinete de ingeniería — Pro (79 €/mes)", "Branding do escritório de engenharia — Pro (79 €/mês)"],
  ["Capture second-order effects the linear solver misses", "Capture second-order effects the linear solver misses", "Capturez les effets du second ordre que le solveur linéaire manque", "Erfassen Sie Effekte zweiter Ordnung, die der lineare Solver verpasst", "Capte los efectos de segundo orden que el solver lineal no detecta", "Capture os efeitos de segunda ordem que o solver linear não detecta"],
  ["Clé de démo : demandez une clé d'évaluation à votre chargé de compte.", "Demo key: request an evaluation key from your account manager.", "Clé de démo : demandez une clé d'évaluation à votre chargé de compte.", "Demo-Schlüssel: Fordern Sie einen Testschlüssel bei Ihrem Kundenbetreuer an.", "Clave de demo: solicite una clave de evaluación a su gestor de cuenta.", "Chave de demo: solicite uma chave de avaliação com seu gerente de conta."],
  ["Collez votre clé de licence Ed25519 (format RDM2|... ou RDM-PRO|...). La vérification est 100 % hors ligne — aucun aller-retour cloud.", "Paste your Ed25519 licence key (RDM2|... or RDM-PRO|... format). Verification is 100% offline — no cloud round-trip.", "Collez votre clé de licence Ed25519 (format RDM2|... ou RDM-PRO|...). La vérification est 100 % hors ligne — aucun aller-retour cloud.", "Fügen Sie Ihren Ed25519-Lizenzschlüssel ein (Format RDM2|... oder RDM-PRO|...). Die Verifikation ist zu 100 % offline — kein Cloud-Roundtrip.", "Pegue su clave de licencia Ed25519 (formato RDM2|... o RDM-PRO|...). La verificación es 100 % sin conexión — sin ida y vuelta a la nube.", "Cole sua chave de licença Ed25519 (formato RDM2|... ou RDM-PRO|...). A verificação é 100 % offline — sem ida e volta à nuvem."],
  ["Community", "Community", "Community", "Community", "Community", "Community"],
  ["Custom", "Custom", "Sur mesure", "Individuell", "Personalizado", "Personalizado"],
  ["Detail and verify every joint without a standalone connection tool", "Detail and verify every joint without a standalone connection tool", "Dimensionnez et vérifiez chaque assemblage sans outil de connexion dédié", "Detailieren und prüfen Sie jeden Anschluss ohne separates Verbindungswerkzeug", "Detallar y verificar cada unión sin una herramienta de conexiones dedicada", "Detalhe e verifique cada ligação sem uma ferramenta de conexões dedicada"],
  ["Déverrouiller ce livrable", "Unlock this deliverable", "Déverrouiller ce livrable", "Diesen Liefergegenstand freischalten", "Desbloquear este entregable", "Desbloquear este entregável"],
  ["EN 1993-1-8 bolted joints, end-plates, base-plates and gussets/splices", "EN 1993-1-8 bolted joints, end-plates, base-plates and gussets/splices", "Assemblages boulonnés, plaques d'extrémité, plaques d'assise et goussets/épissures EN 1993-1-8", "EN 1993-1-8 geschraubte Anschlüsse, Stirnplatten, Fußplatten und Knotenbleche/Stöße", "EN 1993-1-8 uniones atornilladas, placas extremas, placas base y cartelas/espalles", "EN 1993-1-8 ligações parafusadas, placas de extremidade, placas de base e cantoneiras/emendas"],
  ["Enterprise API", "Enterprise API", "Enterprise API", "Enterprise API", "Enterprise API", "Enterprise API"],
  ["Facturation", "Billing", "Facturation", "Abrechnung", "Facturación", "Faturamento"],
  ["Firm logo, title block and engineer stamp pre-filled on every calculation note", "Firm logo, title block and engineer stamp pre-filled on every calculation note", "Logo du cabinet, cartouche et tampon de l'ingénieur pré-remplis sur chaque note de calcul", "Firmenlogo, Schriftfeld und Ingenieurstempel auf jedem Berechnungsbericht vorausgefüllt", "Logo del gabinete, cartucho y sello del ingeniero prerellenados en cada nota de cálculo", "Logo do escritório, cartucho e carimbo do engenheiro pré-preenchidos em cada nota de cálculo"],
  ["Footings with bearing, sliding and settlement per EN 1997-1 / EC2", "Footings with bearing, sliding and settlement per EN 1997-1 / EC2", "Semelles avec portance, glissement et tassement selon EN 1997-1 / EC2", "Fundamentplatten mit Tragfähigkeit, Gleiten und Setzung nach EN 1997-1 / EC2", "Zapatas con capacidad portante, deslizamiento y asiento según EN 1997-1 / EC2", "Sapatas com capacidade de carga, deslizamento e recalque segundo EN 1997-1 / EC2"],
  ["Geometric nonlinear P-Δ and pushover analysis", "Geometric nonlinear P-Δ and pushover analysis", "Analyse P-Δ géométrique non linéaire et pushover", "Geometrisch nichtlineare P-Δ- und Pushover-Analyse", "Análisis P-Δ geométrico no lineal y pushover", "Análise P-Δ geométrica não linear e pushover"],
  ["Hand structural results to the BIM coordinator without a rebuild", "Hand structural results to the BIM coordinator without a rebuild", "Transmettez les résultats structuraux au coordinateur BIM sans reconstruction", "Strukturergebnisse an den BIM-Koordinator ohne Neuaufbau übergeben", "Entregue los resultados estructurales al coordinador BIM sin reconstrucción", "Entregue os resultados estruturais ao coordenador BIM sem reconstrução"],
  ["IFC4 + SAF structural export for BIM coordination", "IFC4 + SAF structural export for BIM coordination", "Export structurel IFC4 + SAF pour la coordination BIM", "IFC4 + SAF-Struktur-Export für die BIM-Koordination", "Exportación estructural IFC4 + SAF para la coordinación BIM", "Exportação estrutural IFC4 + SAF para a coordenação BIM"],
  ["Keep every engineer on the firm's approved materials and anchors", "Keep every engineer on the firm's approved materials and anchors", "Maintenez chaque ingénieur sur les matériaux et ancrages agréés du cabinet", "Halten Sie jeden Ingenieur bei den genehmigten Materialien und Ankern des Büros", "Mantenga a cada ingeniero en los materiales y anclajes aprobados del gabinete", "Mantenha cada engenheiro nos materiais e ancoragens aprovados do escritório"],
  ["Le moteur de calcul est 100 % gratuit et open source. La licence Pro (79 €/mois ou 790 €/an) déverrouille le cartouche bureau d'études sans filigrane.", "The calculation engine is 100% free and open source. The Pro licence (€79/mo or €790/yr) unlocks the engineering firm title block without a watermark.", "Le moteur de calcul est 100 % gratuit et open source. La licence Pro (79 €/mois ou 790 €/an) déverrouille le cartouche bureau d'études sans filigrane.", "Die Berechnungs-Engine ist zu 100 % kostenlos und Open Source. Die Pro-Lizenz (79 €/Monat oder 790 €/Jahr) schaltet den Schriftfeld des Ingenieurbüros ohne Wasserzeichen frei.", "El motor de cálculo es 100 % gratuito y de código abierto. La licencia Pro (79 €/mes o 790 €/año) desbloquea el cartucho del gabinete de ingeniería sin marca de agua.", "O motor de cálculo é 100 % gratuito e de código aberto. A licença Pro (79 €/mês ou 790 €/ano) desbloqueia o cartucho do escritório de engenharia sem marca d'água."],
  ["Let the optimizer propose lighter, code-compliant sections", "Let the optimizer propose lighter, code-compliant sections", "Laissez l'optimiseur proposer des sections plus légères et conformes", "Lassen Sie den Optimierer leichtere, normkonforme Querschnitte vorschlagen", "Deje que el optimizador proponga secciones más ligeras y conformes al código", "Deixe o otimizador propor seções mais leves e conformes à norma"],
  ["Licence Pro activée", "Pro licence activated", "Licence Pro activée", "Pro-Lizenz aktiviert", "Licencia Pro activada", "Licença Pro ativada"],
  ["Licence activée", "Licence activated", "Licence activée", "Lizenz aktiviert", "Licencia activada", "Licença ativada"],
  ["Locked company material, section and anchor packs with engineer sign-off", "Locked company material, section and anchor packs with engineer sign-off", "Packs de matériaux, profils et ancrages d'entreprise verrouillés avec validation de l'ingénieur", "Gesperrte Firmen-Material-, Profil- und Ankerpakete mit Ingenieur-Freigabe", "Paquetes de materiales, perfiles y anclajes de empresa bloqueados con validación del ingeniero", "Pacotes de materiais, perfis e ancoragens da empresa bloqueados com validação do engenheiro"],
  ["Mensuel", "Monthly", "Mensuel", "Monatlich", "Mensual", "Mensal"],
  ["Modal response spectrum (CQC/SRSS) and Newmark time-history per EN 1998", "Modal response spectrum (CQC/SRSS) and Newmark time-history per EN 1998", "Spectre de réponse modal (CQC/SRSS) et Newmark time-history selon EN 1998", "Modale Antwortspektren (CQC/SRSS) und Newmark-Zeithistorie nach EN 1998", "Espectro de respuesta modal (CQC/SRSS) y Newmark time-history según EN 1998", "Espectro de resposta modal (CQC/SRSS) e Newmark time-history segundo EN 1998"],
  ["Multi-criteria automated section optimization", "Multi-criteria automated section optimization", "Optimisation de section automatisée multi-critères", "Multikriterielle automatische Querschnittsoptimierung", "Optimización automatizada de sección multicriterio", "Otimização automatizada de seção multicritério"],
  ["Pro", "Pro", "Pro", "Pro", "Pro", "Pro"],
  ["Prove fire resistance without a dedicated fire tool", "Prove fire resistance without a dedicated fire tool", "Prouvez la résistance au feu sans outil dédié", "Weisen Sie den Brandschutz ohne spezielles Werkzeug nach", "Demuestre la resistencia al fuego sin una herramienta dedicada", "Comprove a resistência ao fogo sem uma ferramenta dedicada"],
  ["R30–R120 fire design per EN 1993-1-2", "R30–R120 fire design per EN 1993-1-2", "Calcul au feu R30–R120 selon EN 1993-1-2", "Brandschutznachweis R30–R120 nach EN 1993-1-2", "Cálculo al fuego R30–R120 según EN 1993-1-2", "Cálculo ao fogo R30–R120 segundo EN 1993-1-2"],
  ["Run seismic design inside the same model, no separate dynamics suite", "Run seismic design inside the same model, no separate dynamics suite", "Exécutez le calcul sismique dans le même modèle, sans suite dynamique séparée", "Führen Sie den Erdkalkül im selben Modell aus, ohne separate Dynamik-Suite", "Ejecute el cálculo sísmico en el mismo modelo, sin suite de dinámica separada", "Execute o cálculo sísmico no mesmo modelo, sem suíte de dinâmica separada"],
  ["Réglages normatifs & 41 benchmarks", "Normative settings & 41 benchmarks", "Réglages normatifs & 41 benchmarks", "Normative Einstellungen & 41 Benchmarks", "Ajustes normativos y 41 benchmarks", "Ajustes normativos e 41 benchmarks"],
  ["S'abonner", "Subscribe", "S'abonner", "Abonnieren", "Suscribirse", "Assinar"],
  ["S'abonner avec Stripe", "Subscribe with Stripe", "S'abonner avec Stripe", "Mit Stripe abonnieren", "Suscribirse con Stripe", "Assinar com Stripe"],
  ["Save about 3 hours per calculation note — generate audit-ready deliverables in one click", "Save about 3 hours per calculation note — generate audit-ready deliverables in one click", "Économisez environ 3 heures par note de calcul — générez des livrables prêts pour l'audit en un clic", "Sparen Sie etwa 3 Stunden pro Berechnungsbericht — erstellen Sie prüfbare Liefergegenstände mit einem Klick", "Ahorre unas 3 horas por nota de cálculo — genere entregables listos para auditoría en un clic", "Economize cerca de 3 horas por nota de cálculo — gere entregáveis prontos para auditoria em um clique"],
  ["Ship client-ready notes with your firm's identity, no manual cartouche", "Ship client-ready notes with your firm's identity, no manual cartouche", "Livrez des notes prêtes pour le client avec l'identité de votre cabinet, sans cartouche manuel", "Liefern Sie kundenfertige Berichte mit der Identität Ihres Büros, kein manuelles Schriftfeld", "Entregue notas listas para el cliente con la identidad de su gabinete, sin cartucho manual", "Entregue notas prontas para o cliente com a identidade do seu escritório, sem cartucho manual"],
  ["Size footings and check stability in the same workflow", "Size footings and check stability in the same workflow", "Dimensionnez les semelles et vérifiez la stabilité dans le même flux", "Dimensionieren Sie Fundamentplatten und prüfen Sie die Stabilität im selben Workflow", "Dimensione zapatas y verifique la estabilidad en el mismo flujo", "Dimensione sapatas e verifique a estabilidade no mesmo fluxo"],
  ["Team", "Team", "Team", "Team", "Team", "Team"],
  ["Unlock the deliverable", "Unlock the deliverable", "Déverrouiller le livrable", "Liefergegenstand freischalten", "Desbloquear el entregable", "Desbloquear o entregável"],
  ["Unlock this deliverable", "Unlock this deliverable", "Déverrouiller ce livrable", "Diesen Liefergegenstand freischalten", "Desbloquear este entregable", "Desbloquear este entregável"],
  ["Votre abonnement est dans la fenêtre de grâce de {GRACE_PERIOD_DAYS} jours — {0} jours restants. Renouvelez pour conserver vos livrables.", "Your subscription is in the {GRACE_PERIOD_DAYS}-day grace window — {0} days remaining. Renew to keep your deliverables.", "Votre abonnement est dans la fenêtre de grâce de {GRACE_PERIOD_DAYS} jours — {0} jours restants. Renouvelez pour conserver vos livrables.", "Ihr Abonnement befindet sich im {GRACE_PERIOD_DAYS}-tägigen Kulanzfenster — noch {0} Tage. Verlängern Sie, um Ihre Liefergegenstände zu behalten.", "Su suscripción está en la ventana de gracia de {GRACE_PERIOD_DAYS} días — quedan {0} días. Renueve para conservar sus entregables.", "Sua assinatura está na janela de carência de {GRACE_PERIOD_DAYS} dias — restam {0} dias. Renove para manter seus entregáveis."],
  ["Vous avez déjà une clé ? Activez-la hors ligne", "Already have a key? Activate it offline", "Vous avez déjà une clé ? Activez-la hors ligne", "Schon einen Schlüssel? Offline aktivieren", "¿Ya tiene una clave? Actívela sin conexión", "Já tem uma chave? Ative-a offline"],
  ["{TEAM_SEATS_INCLUDED} sièges + €{TEAM_SEAT_PRICE_EUR}/siège", "{TEAM_SEATS_INCLUDED} seats + €{TEAM_SEAT_PRICE_EUR}/seat", "{TEAM_SEATS_INCLUDED} sièges + €{TEAM_SEAT_PRICE_EUR}/siège", "{TEAM_SEATS_INCLUDED} Sitze + €{TEAM_SEAT_PRICE_EUR}/Sitz", "{TEAM_SEATS_INCLUDED} puestos + €{TEAM_SEAT_PRICE_EUR}/puesto", "{TEAM_SEATS_INCLUDED} assentos + €{TEAM_SEAT_PRICE_EUR}/assento"],
  ["{value} bolted joints in the active model", "{value} bolted joints in the active model", "{value} assemblages boulonnés dans le modèle actif", "{value} geschraubte Anschlüsse im aktiven Modell", "{value} uniones atornilladas en el modelo activo", "{value} ligações parafusadas no modelo ativo"],
  ["{value} footings in the active model", "{value} footings in the active model", "{value} semelles dans le modèle actif", "{value} Fundamentplatten im aktiven Modell", "{value} zapatas en el modelo activo", "{value} sapatas no modelo ativo"],
  ["{value} members in the active model", "{value} members in the active model", "{value} membrures dans le modèle actif", "{value} Stäbe im aktiven Modell", "{value} barras en el modelo activo", "{value} barras no modelo ativo"],
  ["{value} modes extracted", "{value} modes extracted", "{value} modes extraits", "{value} Modi extrahiert", "{value} modos extraídos", "{value} modos extraídos"],
  ["{value} sections candidate for optimization", "{value} sections candidate for optimization", "{value} sections candidates à l'optimisation", "{value} Querschnitte als Optimierungskandidaten", "{value} secciones candidatas a optimización", "{value} seções candidatas à otimização"],
  ["{value}-page A4 calculation note ready", "{value}-page A4 calculation note ready", "Note de calcul A4 de {value} pages prête", "{value}-seitiger A4-Berechnungsbericht bereit", "Nota de cálculo A4 de {value} páginas lista", "Nota de cálculo A4 de {value} páginas pronta"],
  ["€0", "€0", "€0", "€0", "€0", "€0"],
  ["€{amount}/mo", "€{amount}/mo", "€{amount}/mois", "€{amount}/Monat", "€{amount}/mes", "€{amount}/mês"],
  ["€{amount}/yr", "€{amount}/yr", "€{amount}/an", "€{amount}/Jahr", "€{amount}/año", "€{amount}/ano"],
];

const LOCALES = ["en", "fr", "de", "es", "pt_BR"];
const COL = { en: 1, fr: 2, de: 3, es: 4, pt_BR: 5 };

// Normalize for lookup: NFC + fold curly apostrophes/quotes to straight.
function norm(s) {
  return s.normalize("NFC").replace(/[\u2018\u2019\u02BC]/g, "'").replace(/\u201C/g, '"').replace(/\u201D/g, '"');
}

// Build a normalized-key map per locale: norm(msgid) -> raw msgid (from T[0]).
const byNorm = new Map();
for (const row of T) byNorm.set(norm(row[0]), row);

function poEscape(s) {
  return s.replace(/\\/g, "\\\\").replace(/"/g, '\\"');
}

let totalFilled = 0;
for (const locale of LOCALES) {
  const path = `apps/web/src/i18n/locales/${locale}.po`;
  const lines = readFileSync(path, "utf8").split("\n");
  let filled = 0;
  for (let i = 0; i < lines.length - 1; i += 1) {
    const m = lines[i].match(/^msgid "(.*)"$/);
    if (!m) continue;
    // Skip the header entry (msgid "" is the header).
    if (m[1] === "") continue;
    const row = byNorm.get(norm(m[1]));
    if (!row) continue;
    const value = row[COL[locale]];
    if (!value) continue;
    // Overwrite (fr is the sourceLocale: extract auto-filled it with the
    // msgid, which is English for English-source msgids — replace with the
    // French translation; en/de/es/pt_BR were empty and are filled idempotently).
    const next = `msgstr "${poEscape(value)}"`;
    if (lines[i + 1] !== next) {
      lines[i + 1] = next;
      filled += 1;
    }
  }
  writeFileSync(path, lines.join("\n"));
  console.log(`${locale}: filled ${filled}`);
  totalFilled += filled;
}
console.log(`TOTAL filled: ${totalFilled}`);
