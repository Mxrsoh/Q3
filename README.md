# Q3 : duels chrono sur Assetto Corsa

Application Windows pour deux pilotes. On crée des **événements** (circuit, voiture(s),
conditions, fenêtre de temps), chacun roule de son côté quand il veut, et Q3 enregistre
automatiquement les tours, la télémétrie et le classement.

- **Événements** : plusieurs en parallèle, créés dans l'appli à partir des voitures et
  circuits installés. Les conditions reprennent celles de Content Manager : heure, météo,
  températures, vent, adhérence de piste, ABS, antipatinage, stabilité, embrayage et boîte
  auto, talon-pointe, trajectoire, consommation, usure, dégâts, couvertures chauffantes,
  pénalités, roues hors piste tolérées.
- **Quick Play** : un clic écrit la session de l'événement et démarre Assetto Corsa, même
  jeu fermé.
- **Contenu manquant** : si l'autre a créé un événement avec un mod absent de ton PC, Q3
  affiche son nom, son auteur, sa version et le lien vers sa page.
- **Tours** : chronométrés par Q3 lui-même (compatible Active Reset), avec la
  **conformité** aux conditions de l'événement (relevées dans le jeu à chaque tour). Les
  limites de piste ne sont pas jugées : fair-play. Classement trié par temps, départage au
  deuxième meilleur tour.
- **Télémétrie** : superposition de deux tours, écart cumulé, grand plan du circuit à l'échelle
  (largeur de piste lue dans la ligne d'IA du jeu, trajectoires comparées, zoom), replay des
  deux tours en temps réel sur le tour, un secteur ou une portion, avec l'écart en direct ;
  mini-secteurs, analyse des freinages.
- **Setups** : publication, installation en un clic dans le bon dossier, comparaison.
- **Championnat** : regroupe des événements, barème au choix.

## Mise en route (une seule fois, par l'organisateur)

### 1. Supabase (données partagées, gratuit)

1. Créer un projet sur [supabase.com](https://supabase.com).
2. **SQL Editor** : coller tout `supabase/schema.sql`, exécuter.
3. **Authentication > Sign In / Providers > Email** : laisser les inscriptions ouvertes,
   désactiver « Confirm email ». Chaque pilote crée ensuite son compte dans Q3.
4. **Project Settings > API** : noter l'URL du projet et la clé publique (`anon` /
   `publishable`).

### 2. GitHub (compilation et mises à jour, gratuit)

Le dépôt doit être **public** : l'appli télécharge ses mises à jour depuis les « Releases »,
ce qu'elle ne peut pas faire sur un dépôt privé. Aucun secret n'est dans le code.

1. Créer le dépôt et y pousser ce dossier.
2. **Settings > Secrets and variables > Actions** :
   - onglet *Secrets* : `TAURI_SIGNING_PRIVATE_KEY` = contenu du fichier `q3-updater.key`
     (clé de signature des mises à jour, à garder hors du dépôt) ;
   - onglet *Variables* : `SUPABASE_URL` et `SUPABASE_ANON_KEY`.
3. **Actions > Publier une version > Run workflow**, version `0.1.0`.
4. L'installateur `Q3_0.1.0_x64-setup.exe` apparaît dans **Releases**.

Pour chaque nouvelle version : augmenter `version` dans `src-tauri/tauri.conf.json` et pousser
sur `main`. La Release est créée automatiquement (« Publier une version » reste lançable à la main).
Les applis installées se mettent à jour seules.

### 3. Installation (chaque pilote)

Télécharger l'installateur dans *Releases* et le lancer. Au premier lancement, Windows peut
afficher « Windows a protégé votre ordinateur » : *Informations complémentaires > Exécuter
quand même* (l'installateur n'est pas signé par un certificat payant). Puis *Créer un compte*
avec un pseudo, un e-mail et un mot de passe.

## Fonctionnement

### Lecture du jeu

Q3 lit la mémoire partagée d'Assetto Corsa (`acpmf_physics`, `acpmf_graphics`,
`acpmf_static`) à 60 Hz et **chronomètre les tours lui-même** : avec un Active Reset
(téléportation avant la ligne pour relancer un tour), le chrono d'AC continue de tourner
et ajoute au tour suivant le temps perdu (+15 s ou plus). Q3 n'en tient pas compte.

| Règle | Détail |
|---|---|
| Horloge | Temps de jeu (arrêté en pause), recousu quand AC remet son chrono à zéro |
| Ligne | Passage de la position sur le tour de 0,99 à 0,00, instant interpolé entre deux trames |
| Téléportation | Déplacement impossible vu la vitesse : le tour en cours est abandonné, le suivant part au prochain passage de la ligne |
| Tour | De ligne à ligne, sans téléportation, en passant par tout le circuit. Si AC a chronométré le même tour (écart ≤ 50 ms), son temps officiel est repris |
| Tour lancé | Sans passage par la voie des stands (sinon tour de sortie ou de rentrée) |
| Session | Une sortie en piste : nouvelle session au retour au stand |
| Secteurs | Limites apprises de l'index de secteur du jeu, temps recalculés par Q3 |
| Limites de piste | Non jugées (fair-play) ; Quick Play coupe les pénalités du jeu |
| Conformité | Consommation, usure, dégâts identiques à l'événement ; aides au plus égales ; températures à ±2 °C (air) et ±3 °C (piste) ; adhérence au moins égale au départ prévu |

Les tours des versions précédentes (chrono d'AC) restent affichés ; ceux de moins de 15 s,
produits par une téléportation, ne comptent pas.

Heure et météo ne sont pas exposées par le jeu : Quick Play les impose. Une session lancée
autrement reste vérifiée sur tout le reste.

### Quick Play

Q3 écrit `Documents\Assetto Corsa\cfg\race.ini` et `assists.ini` (une copie des fichiers
précédents est gardée en `*.avant-q3`), place `steam_appid.txt` dans le dossier du jeu
(méthode « AppID » de Content Manager), démarre Steam s'il ne tourne pas, puis lance
`acs.exe`. CSP se charge normalement.

### Données

| Où | Quoi |
|---|---|
| Supabase, tables | profils, championnats, événements, tours, setups |
| Supabase, fichiers | télémétrie compressée (≈ 40 Ko par tour), fichiers de setup |
| PC, `%APPDATA%\fr.q3.duel` | file d'envoi, archive locale, réglages |

Les classements sont calculés par l'appli à partir des tours (une seule règle, la même en
ligne et en démonstration).

## Développement

```
crates/q3-core   cœur Rust : mémoire partagée, tours, télémétrie, contenu, lancement, simulateur
src-tauri        application (fil d'enregistrement, commandes, zone de notification)
ui               interface Svelte
supabase         schéma de la base
```

- Tests : `cargo test --workspace`
- Interface seule (données de démonstration) : `npm --prefix ui install && npm --prefix ui run dev`
- Appli complète : `npm install && npm run dev`
- Sans Assetto Corsa : *Réglages > Enregistreur > Simulateur* (tours marqués « simulé »,
  jamais comptés).
- Données de démonstration : `npm run demo-data`
- Sans `VITE_SUPABASE_URL`, l'appli tourne en mode démonstration (rien n'est envoyé).

## À valider sur un PC Windows avec AC

Ces points ne peuvent pas être testés hors de Windows :

1. Lecture de la mémoire partagée (structures vérifiées par tests de décalage).
2. Chronométrage maison : passage de la ligne, détection des téléportations (Active Reset),
   reprise du temps officiel d'AC quand il correspond.
3. Quick Play : démarrage de `acs.exe` via Steam.
4. Unités des réglages relevés (dégâts et stabilité en fraction ou en %, gérés des deux façons).
