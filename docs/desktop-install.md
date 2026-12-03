# Guide d'installation — atelier desktop / Desktop install guide (M18.40)

> Bilingue : français puis anglais. / Bilingual: French first, then English.
> S'applique à la version **v2.11.0** et au-delà (canaux `v3.x` inclus).
> Applies to **v2.11.0** and later (including the `v3.x` channels).

---

## 1. Français — Guide de l'utilisateur final

### 1.1 Prérequis par plateforme

| Plateforme               | Prérequis                                                                             | Liaison                       |
| ------------------------ | ------------------------------------------------------------------------------------- | ----------------------------- |
| Windows 10/11 (x64)      | WebView2 Runtime **inclus** dans l'installeur (mode hors ligne)                       | NSIS `.exe` / WiX `.msi`      |
| macOS 10.15+ (x64/arm64) | Aucun (WebKit système)                                                                | `.dmg`                        |
| Linux (x64)              | `libwebkit2gtk-4.1-0`, `libgtk-3-0` (paquets listés dans les métadonnées `deb`/`rpm`) | `.AppImage` / `.deb` / `.rpm` |

L'application fonctionne **entièrement hors ligne** : aucun compte, aucune
télémétrie, aucune requête réseau (voir la page _Confidentialité_ intégrée,
M18.31). Un poste jamais connecté à Internet peut installer et exécuter le
produit sans aucune erreur réseau.

### 1.2 Windows — installation offline WebView2

1. Récupérez `{productName}_2.11.0_x64-setup.exe` (NSIS) ou
   `{productName}_2.11.0_x64_fr-FR.msi` (WiX) depuis la page _Releases_ du dépôt
   (SBOM CycloneDX + `SHA256SUMS` + attestation de provenance joints).
2. Vérifiez l'intégrité : `certutil -hashfile "{productName}_2.11.0_x64-setup.exe" SHA256`
   doit correspondre à la ligne du fichier `SHA256SUMS`.
3. Lancez l'installeur. Le **mode `offlineInstaller`** de WebView2 embarque le
   runtime complet : aucune connexion n'est nécessaire même sur une machine
   sans WebView2 préinstallé (cas Windows 10 LTSC fréquent en bureaux
   d'études).
4. NSIS propose **par machine** (`perMachine`, `C:\Program Files\{productName}`)
   avec sélection de la langue d'installation (français ou anglais) ; le MSI
   WiX est bilingue `fr-FR`/`en-US`.
5. Les extensions **`.rdm`** (projet) et **`.rdmx`** (projet chiffré Argon2id +
   XChaCha20-Poly1305) sont déclarées en association de fichiers (`role: Editor`)
   : un double-clic ouvre le projet dans l'atelier, et _Ouvrir avec → RDM
   Studio_ est disponible dans l'explorateur.

Silencieux (déploiement IT) :

```powershell
# NSIS — par machine, sans assistant
.\RDM.Studio_2.11.0_x64-setup.exe /S
# WiX MSI — journalisé, par machine
msiexec /i "{productName}_2.11.0_x64_fr-FR.msi" /qn /l*v "%TEMP%\rdm-install.log"
```

### 1.3 macOS — `.dmg`, notarisation et Gatekeeper

1. Ouvrez `{productName}_2.11.0_x64.dmg` et glissez l'application dans
   `Applications`.
2. Les artefacts de release sont **signés** et **notarisés** (Apple
   notarization, stapling du ticket) : Gatekeeper accepte le premier lancement
   sans clic droit. En cas de message « app non vérifiée » (build local non
   notarisé) : clic droit → _Ouvrir_, puis confirmer.
3. Vérification IT : `spctl -a -vv "{productName}"` doit répondre
   `accepted`, et `stapler info "l'atelier"` confirme le ticket de
   notarisation embarqué.
4. macOS 10.15 minimum (`minimumSystemVersion` de la configuration de bundle) ;
   les binaires universels couvrent Apple Silicon et Intel.
5. Les associations `.rdm`/`.rdmx` sont enregistrées automatiquement au
   premier lancement (LaunchServices) ; les fichiers reçus par courriel
   s'ouvrent par glisser-déposer dans la fenêtre (drag-drop activé).

### 1.4 Linux — AppImage / deb / rpm

- **AppImage** (portable, sans droits root) :
  ```bash
  chmod +x RDM.Studio_2.11.0_x64.AppImage && ./RDM.Studio_2.11.0_x64.AppImage
  ```
  Nécessite `libfuse2` sur les distributions récentes. Aucun enregistrement
  système : les associations de fichiers peuvent être ajoutées en copiant le
  `.desktop` généré (`--appimage-extract` puis `xdg-mime`).
- **Deb** (Debian 12 / Ubuntu 22.04+) :
  ```bash
  sudo apt install ./rdm-studio_2.11.0_amd64.deb
  ```
  Dépendances déclarées : `libwebkit2gtk-4.1-0`, `libgtk-3-0`.
- **RPM** (Fedora 39+ / RHEL 9) :
  ```bash
  sudo dnf install ./rdm-studio-2.11.0-1.x86_64.rpm
  ```
  Dépendances déclarées : `webkit2gtk-4.1`, `gtk3`.
- Les associations `.rdm`/`.rdmx` sont posées par les paquets
  (`fileAssociations` de la configuration Tauri) ; vérification :
  `xdg-mime query default application/x-rdm-project`.

### 1.5 Journal de crash local (M18.38)

En cas d'incident, un rapport sanitisé est écrit **localement** dans le
dossier de données de l'application :

- Windows : `%APPDATA%\fr.rdm-studio.desktop\crash-logs\`
- macOS : `~/Library/Application Support/fr.rdm-studio.desktop/crash-logs/`
- Linux : `$XDG_DATA_HOME/fr.rdm-studio.desktop/crash-logs/` (par défaut
  `~/.local/share/fr.rdm-studio.desktop/crash-logs/`)

Les 20 derniers rapports sont conservés ; aucun envoi automatique — joignez
manuellement le fichier à votre ticket si vous le souhaitez (le rapport ne
contient ni nom d'utilisateur ni chemin hors `~`).

---

## 2. English — End-user guide

### 2.1 Platform prerequisites

| Platform                 | Prerequisite                                                               | Package                       |
| ------------------------ | -------------------------------------------------------------------------- | ----------------------------- |
| Windows 10/11 (x64)      | WebView2 runtime **bundled** in the installer (offline mode)               | NSIS `.exe` / WiX `.msi`      |
| macOS 10.15+ (x64/arm64) | None (system WebKit)                                                       | `.dmg`                        |
| Linux (x64)              | `libwebkit2gtk-4.1-0`, `libgtk-3-0` (declared as `deb`/`rpm` dependencies) | `.AppImage` / `.deb` / `.rpm` |

The application runs **fully offline**: no account, no telemetry, no network
request (see the in-app _Privacy_ page, M18.31). A machine that has never
been online can install and run the product with zero network errors.

### 2.2 Windows — offline WebView2 install

1. Download `{productName}_2.11.0_x64-setup.exe` (NSIS) or
   `{productName}_2.11.0_x64_fr-FR.msi` (WiX) from the repository _Releases_
   page (CycloneDX SBOM + `SHA256SUMS` + provenance attestation attached).
2. Verify integrity: `certutil -hashfile "{productName}_2.11.0_x64-setup.exe" SHA256`
   must match the `SHA256SUMS` entry.
3. Run the installer. The WebView2 **`offlineInstaller` mode** embeds the full
   runtime: no connection is required even on machines without a preinstalled
   WebView2 (the common Windows 10 LTSC case).
4. NSIS installs **per machine** (`perMachine`, `C:\Program Files\{productName}`)
   with an install-language selector (French or English); the WiX MSI ships
   both `fr-FR` and `en-US` transforms.
5. The **`.rdm`** (project) and **`.rdmx`** (Argon2id + XChaCha20-Poly1305
   encrypted project) extensions are registered file associations
   (`role: Editor`): double-click opens the project in l'atelier, and
   _Open with → l'atelier_ is available in Explorer.

Silent deployment (IT):

```powershell
# NSIS — per machine, no wizard
.\RDM.Studio_2.11.0_x64-setup.exe /S
# WiX MSI — logged, per machine
msiexec /i "{productName}_2.11.0_x64_fr-FR.msi" /qn /l*v "%TEMP%\rdm-install.log"
```

### 2.3 macOS — `.dmg`, notarization and Gatekeeper

1. Open `{productName}_2.11.0_x64.dmg` and drag the app to `Applications`.
2. Release artifacts are **signed** and **notarized** (Apple notarization with
   stapled ticket): Gatekeeper accepts the first launch without a
   right-click. For a local unsigned build: right-click → _Open_, then
   confirm.
3. IT verification: `spctl -a -vv "{productName}"` must answer `accepted`, and
   `stapler info "l'atelier"` confirms the embedded notarization ticket.
4. macOS 10.15 minimum (bundle `minimumSystemVersion`); universal binaries
   cover Apple Silicon and Intel.
5. `.rdm`/`.rdmx` associations register at first launch (LaunchServices);
   emailed files open by drag-and-drop into the window (drag-drop enabled).

### 2.4 Linux — AppImage / deb / rpm

- **AppImage** (portable, no root):
  ```bash
  chmod +x RDM.Studio_2.11.0_x64.AppImage && ./RDM.Studio_2.11.0_x64.AppImage
  ```
  Needs `libfuse2` on newer distributions. No system registration: file
  associations can be added by copying the generated `.desktop`
  (`--appimage-extract` then `xdg-mime`).
- **Deb** (Debian 12 / Ubuntu 22.04+):
  ```bash
  sudo apt install ./rdm-studio_2.11.0_amd64.deb
  ```
  Declared dependencies: `libwebkit2gtk-4.1-0`, `libgtk-3-0`.
- **RPM** (Fedora 39+ / RHEL 9):
  ```bash
  sudo dnf install ./rdm-studio-2.11.0-1.x86_64.rpm
  ```
  Declared dependencies: `webkit2gtk-4.1`, `gtk3`.
- `.rdm`/`.rdmx` associations ship with the packages (Tauri
  `fileAssociations`); verify with
  `xdg-mime query default application/x-rdm-project`.

### 2.5 Local crash logs (M18.38)

On an incident, a sanitized report is written **locally** under the
application data directory:

- Windows: `%APPDATA%\fr.rdm-studio.desktop\crash-logs\`
- macOS: `~/Library/Application Support/fr.rdm-studio.desktop/crash-logs/`
- Linux: `$XDG_DATA_HOME/fr.rdm-studio.desktop/crash-logs/`
  (default `~/.local/share/fr.rdm-studio.desktop/crash-logs/`)

The last 20 reports are kept; nothing is ever uploaded — attach the file to
your support ticket manually if you wish (the report contains no username
and no path outside `~`).

---

## 3. Guide de déploiement IT hors ligne / Offline IT deployment

### 3.1 Déploiement sans proxy ni compte / No proxy, no account

Le produit ne **nécessite aucun proxy** et **aucune exception pare-feu** :
aucun flux sortant n'existe. Les postes peuvent être déployés sur un VLAN
isolé (aucune règle à créer, aucune URL à autoriser) — c'est la garantie
vérifiée par le job CI `desktop-zero-egress` (`unshare -n` +
`strace -f -e trace=connect`, attendu : 0 appel `connect()`).

### 3.2 Procédure de déploiement offline (SCCM/Intune/Ansible)

1. Miroir interne : copiez l'installeur + `SHA256SUMS` + SBOM + attestation
   sur le partage interne (ex. `\\depot\rdm-studio\2.11.0\`).
2. Installez silencieusement (voir §1.2 / §2.2 pour Windows ; pour Linux,
   `apt/dnf install ./paquet` depuis un dépôt interne ou
   `rpm -i --quiet`).
3. Vérification post-install :
   - Windows : `Get-AppxPackage`/registry `HKLM\SOFTWARE\l'atelier` ou
     présence de `C:\Program Files\{productName}\rdm-studio.exe` ;
   - macOS : `spctl -a -vv "{productName}"` = `accepted` ;
   - Linux : `dpkg -l | grep rdm-studio` ou `rpm -q rdm-studio`, puis
     `xdg-mime query default application/x-rdm-project` = bureau RDM.
4. Mises à jour **manuelles** : importez le manifeste de mise à jour signé
   (Ed25519) via _Aide → Mettre à jour depuis un fichier_. L'application ne
   sonde **jamais** un serveur (`createUpdaterArtifacts: false`, aucun
   endpoint configuré).
5. Audit binaire : `scripts/repro-check.sh` recompile depuis la source et
   compare les empreintes ; le SBOM CycloneDX liste chaque dépendance
   embarquée.

### 3.3 Vérification « zéro fuite » par le service informatique

- **Pare-feu :** bloquez la totalité du trafic sortant des postes —
  l'application reste pleinement fonctionnelle.
- **Capture de paquets :** `tcpdump -i any 'tcp or udp'` pendant une session
  complète (modélisation → calcul → rapport → export → chiffrement) : aucune
  trame sortante.
- **Namespace sans réseau :** `unshare -n ./rdm-studio` puis
  `strace -f -e trace=connect -o /tmp/rdm.strace` : aucun `connect()`.
- **Page intégrée :** _Confidentialité — aucune donnée ne quitte cette
  machine_ (M18.31) documente ces procédures dans l'application avec la
  table de correspondance affirmations → tests.
