# OsaFarm 0.13.4

Prototype Rust / egui pour Windows 10/11. Utiliser uniquement sur un serveur autorisant ces actions.

## Installation
Installer Rust et Visual Studio Build Tools C++, puis lancer Lancer.cmd.

## Compiler un EXE Windows sans console

Ferme OsaFarm puis lance **Build.cmd** à la racine du dépôt sous Windows x64. La console sert à compiler. Le script vérifie le sous-système graphique du binaire et copie **OsaFarm.exe** à côté de Build.cmd. Double-clique ensuite sur **OsaFarm.exe** pour ouvrir uniquement l’interface. Relance Build.cmd après une mise à jour pour renouveler cette copie.

La commande équivalente pour produire le binaire Cargo est `cargo build --release --locked --bin osafarm`. Le résultat se trouve dans `target\release\osafarm.exe`. Le mode Debug conserve la console.

Tu peux copier le seul exécutable dans un dossier accessible en écriture. Les profils et le journal y seront créés. Pour conserver tes réglages, copie aussi le dossier `profiles`. L’OCR nécessite Tesseract 5.5.0 et son modèle anglais sur le PC cible. Build.cmd n’installe rien. Lancer.cmd conserve la préparation de l’OCR. Les emplacements standard de Tesseract sous Program Files et LocalAppData sont reconnus.

## Détecter et engager les monstres

1. Dans **Vision & OCR → Détecter les monstres**, vérifie les rectangles sur la carte. **Tester un clic unique** vise le premier candidat. La demande expire au bout de cinq secondes. Quitte le diagnostic avant de lancer la recherche automatique.
2. Si le jeu ignore les messages Windows, sélectionne **Combat → Clics de combat → Souris physique · VM** avec l’engagement désarmé. Cette option déplace aussi la souris pour engager les monstres. Remets le jeu au premier plan et relâche Ctrl et les boutons de souris. F8 désarme.
3. Démarre la session, arme l’engagement et relâche Ctrl. Le bandeau indique le nombre de silhouettes, la cible et la méthode. Dans `osafarm-events.log`, `ACTION CLICK` indique l’envoi. `ENGAGEMENT CONFIRMED` signale une entrée en combat observée.

Le détecteur privilégie les silhouettes bien dégagées qui ont un voisin sur la grille. Il compare le bord et le centre à plusieurs tailles, y compris en haut à gauche. Le filtre de couleur historique reste disponible pour les silhouettes isolées hors de cette zone. Une créature cachée par le décor peut manquer. OsaFarm ne recherche pas de chemin vers une autre carte quand aucun groupe n’est visible.

## Préparer les invocations

Le tableau de bord résume le combat et le dernier état des créatures. **Vision & OCR** regroupe les outils de personnage, de capture et de détection des groupes. Les commandes clavier restent accessibles dans **Raccourcis**.

1. Sélectionne la fenêtre du jeu. Dans **Combat → Choisir les sorts d’invocation**, coche les emplacements et nomme chaque créature. Les flèches changent la priorité.
2. Règle **Objectif** pour chaque emplacement. Par exemple, avec deux Tofus et un Bouftou, utilise respectivement 2 et 1. La valeur 0 conserve le fonctionnement sans plafond. Décoche un sort pour le désactiver.
3. Vérifie les raccourcis et utilise **Capturer et calibrer** pour la barre. Le réglage de la pipette se trouve dans **Diagnostic des cases et réglage de la teinte**.
4. Choisis un numéro de profil et clique sur **Sauvegarder**. Le fichier local `profiles/combat-N.json` contient les noms, l’ordre, la sélection, les objectifs, les compteurs, la calibration des icônes et le filtre de couleur. Une sauvegarde remplace celle du même numéro. **Charger et mettre en pause** désarme la session. Les raccourcis globaux et la méthode de clic restent indépendants. Recalibre la barre si la taille du jeu change.

Chaque entrée en combat réinitialise les compteurs et garde les objectifs. Un sort reste limité à une tentative par tour. La modification de la grille après un clic produit une **estimation** qui compte dans le quota. Un échec de transmission, une grille inchangée ou un redimensionnement ne l’incrémentent pas. Le jeu peut refuser un sort ou une créature peut mourir. Corrige alors **Présents**, ou clique sur **Confirmer** si la valeur est juste. Le compteur ne suit pas automatiquement les morts. Les derniers nombres restent visibles après la fin.

## Fin de combat

Laisse le chat français visible en bas à gauche, avec les heures entre crochets. OsaFarm relève la dernière ligne « Combat terminé » contenant « Fin de combat » et son nombre d’occurrences dans la minute. Deux lectures concordantes d’un changement peuvent terminer le combat en l’absence de signal actif. Si le chat défile, masque une ligne ou remplace une ligne identique dans la même minute, cette indication peut manquer. Aucun texte brut du chat n’est enregistré.

Le panneau doré et sa croix sont recherchés indépendamment du chat. Avec l’engagement armé, deux captures stables autorisent un clic sur la croix, puis une seule nouvelle tentative après au moins 1,2 s si elle est toujours détectée. Sans croix, un panneau de résultat corroboré par le titre OCR ou le chat permet un seul Échap. Une ligne de chat seule ne déclenche aucune fermeture. La reprise attend deux captures sans panneau. Si le résultat reste ouvert, vérifie la méthode de clic et ferme-le manuellement. Le journal indique `TRANSITION CHAT_END`, `RESULT DISMISS` et `RESULT CLOSED` selon les signaux observés.

## Clics de combat et surcouche

Le bandeau affiche l’état, le temps et le message courant. Maintiens **Ctrl** pour accéder aux commandes, à la calibration et aux sorts. Relâche Ctrl après avoir armé. Au survol sans Ctrl, le bandeau s’efface pour laisser passer la souris.

Dans **Combat → Clics de combat**, choisis une méthode avec la fenêtre du jeu sélectionnée et l’engagement désarmé.

- **Messages Windows** reste le choix initial. Le jeu peut ignorer les messages même si Windows les accepte.
- **Souris physique · VM** utilise SendInput pour l’engagement, le ciblage, PRÊT et la fin de tour lorsqu’un clic est demandé. Utilise une VM dédiée et garde le jeu au premier plan. La souris de cette session se déplace et reste sur la cible. F8 désarme. Le choix est réinitialisé au changement de fenêtre cible. Les touches conservent leur méthode habituelle.

Après un clic d’invocation, la première grille exploitable à partir de 1,5 s est contrôlée si le tour est encore actif ou si la grille est visible. Si la même case reste détectée, l’engagement est désarmé. Vérifie le sort en jeu avant de réarmer. Le journal distingue `INVOCATION TARGET` (méthode et retour Windows), `INVOCATION UNCONFIRMED` (case encore visible ou redimensionnement) et `INVOCATION PREVIEW_CHANGED` (grille modifiée, effet inconnu).

## Tester une zone dans Combat

**Couleur seule** est le mode par défaut. Le détecteur garde les pixels de la teinte choisie qui viennent d’apparaître après le raccourci. Il vérifie la forme des losanges, leur alignement et les contours marqués déjà présents au centre avant le sort. Il n’exige aucune palette de terrain. Le réglage est conservé pendant la session sur la même fenêtre. **Ancien filtre de terrain** rétablit la méthode précédente.

**Près des murs**, si aucune paire de cases complètes ne ressort, le mode Couleur seule cherche des fragments de cases voisines sur deux axes différents de la grille. Les fragments servent uniquement à confirmer la position du losange entier. Le clic reste au centre de ce dernier. Si la seule case visible est elle-même masquée ou si les indices voisins sont insuffisants, le sort reste sans cible.

Pour régler une variante, affiche le sort à la main puis choisis **Voir les cases seules**. Active **Pipette** et clique dans le bleu d’un losange sur l’image figée. **Isoler la couleur** montre les pixels retenus sur fond noir. Ajuste **Tolérance** si nécessaire. Si le décor apparaît aussi, réduis la tolérance. Si les losanges sont troués, augmente-la. **Réinitialiser** revient à 230° ± 27°.

Dans le journal, `INVOCATION SCAN` donne le résultat final sous `selected=`. La présence de `adaptive=` indique que la deuxième analyse a été exécutée. `selected=None` signifie qu’aucun clic de ciblage n’a été décidé. Si `INVOCATION TARGET` apparaît, vérifier ensuite le retour Windows et la réaction visuelle.

1. Affiche le terrain sans sort sélectionné et clique sur **1 · Capturer le terrain**. La session se met en pause et désarme l’engagement.
2. Sélectionne une invocation dans le jeu, sans changer de fenêtre cible, de caméra ni de zoom. Clique sur **2 · Comparer la grille**.
3. Les repères blancs montrent les candidats visuels. Le repère vert indique le centre choisi par le même calcul que le ciblage automatique. Aucune commande de sort ou de ciblage n’est envoyée par ce test. Si les dimensions changent, recommence les deux captures.
4. Ferme l’aperçu. Pour reprendre, redémarre la session puis réarme l’engagement.

**Voir les cases seules** fonctionne sans première capture et ne valide pas l’occupation. Consulter `INVOCATION DIAGNOSTIC` dans le journal pour les rejets. L’apparition de la créature reste à vérifier dans le jeu.

## État actuel (0.13.4)
Sessions en mémoire, capture GDI de la zone client de la fenêtre du jeu, diagnostic FPS/latence et overlay BGRA/DWM sur la session sélectionnée. Changer de fenêtre au premier plan ne suspend pas la session ; changer d’onglet de session ou mettre en pause suspend son automatisation. Une fenêtre masquée, minimisée ou qui renvoie une image noire n’est pas exploitable.

Tesseract sert à lire le nom et six caractéristiques, à analyser les bandeaux de groupes et à chercher le titre de victoire. Les résultats restent expérimentaux, comme l’engagement et les invocations. Par défaut, les raccourcis et clics de combat sont envoyés à la fenêtre cible avec `PostMessage`, sans prendre le focus. Un retour positif de Windows ne prouve pas que le jeu a traité le message. Le bandeau affiche la première cause de blocage ; le journal `osafarm-events.log` l’enregistre quand elle change.

Le bouton vert ou une zone de placement reconnue fait entrer en combat. Un bouton grisé reconnaissable maintient le combat sans autoriser d’action. La sortie utilise le panneau ou le chat. À défaut, quatre captures successives sans ces signaux, hors chargement et écran de résultat, permettent une sortie d’issue inconnue. Une lecture du chat en cours peut prolonger cette vérification jusqu’à deux secondes depuis la disparition des signaux. En combat, aucun clic de groupe ; le test des monstres reste visuel. Deux captures concordantes autorisent le clic sur « PRÊT » ou un sort sur « FIN DE TOUR ». « FIN DE TOUR » permet aussi d’envoyer le raccourci « Passer son tour » s’il est configuré, une fois les tentatives d’invocation terminées.

Après le raccourci de sort, OsaFarm compare la capture à la précédente. Il vise le centre d’un losange nouvellement coloré et aligné avec la grille. Un contour marqué au cœur de la case peut l’exclure. Sans case confirmée (y compris une case isolée sans repère de grille), aucun clic n'est envoyé : le bandeau et le journal l’indiquent avant le passage au sort suivant. Chaque nouveau combat repart du premier emplacement configuré. Les seuils géométriques recalibrés sont regroupés dans `src/capture_geometry.rs`, avec pour référence la disposition du jeu en français sur une zone client de 1280 × 720 (hors bordures). Les anciennes tailles minimales de capture deviennent des bornes de proportions : une petite capture proportionnée n'est plus rejetée par sa seule taille. Les thèmes, zooms et occultations fins restent à valider en jeu sous Windows.

L’analyse manuelle des groupes attend une carte vérifiée avant d’envoyer Z. Si la carte n’est plus confirmée pendant le maintien, la demande s’arrête et Z n’est pas renvoyé automatiquement.

Sur la carte, l’engagement attend deux captures concordantes avant le premier clic. Si aucun combat n’est confirmé sous 4 s, il privilégie un candidat stable plus éloigné du premier, sans recliquer au même endroit. Un deuxième clic non confirmé, ou un envoi refusé par Windows, demande un réarmement manuel. Le journal distingue `ACTION CLICK`, `ENGAGEMENT CONFIRMED` et `ENGAGEMENT TIMEOUT`.

La détection hors combat inclut désormais les petites silhouettes mesurées sur la capture d’Incarnam, même à 2560 px de large. Le nombre affiché reste un nombre de silhouettes candidates, pas un décompte de groupes ; leur stabilité et la confirmation d’engagement sont vérifiées séparément.

### Validation du placement

- **PRÊT vert** au même centre sur deux captures de même taille → clic au centre dès la première tentative, avec la méthode sélectionnée dans Combat. Au maximum trois essais espacés d’au moins 750 ms, uniquement si le bouton est encore reconnu.
- **Bouton disparu ou désactivé** après détection → attente du tour, même si les cases de placement restent visibles. Dès le premier tour confirmé, les commandes de placement sont bloquées jusqu’au combat suivant.
- **Grille de placement seule** → F1 reste un secours avant toute détection de PRÊT et avant le premier tour. Les trois tentatives clavier éventuelles ne consomment pas les tentatives de clic.
- Le journal distingue `ACTION READY CLICK` avec le centre mesuré, `ACTION F1` pour le secours, `READY PHASE_CHANGED` pour le passage au tour actif et `READY UNCONFIRMED` si la phase reste inchangée. Un retour positif de Windows ne garantit pas la validation en jeu.

Pour un sort muet, comparez `INVOCATION SELECT`, `INVOCATION SCAN` et `INVOCATION TARGET` ou `INVOCATION NO TARGET`. En tour actif, l’intervalle minimal entre captures est de 125 ms. La recherche peut cliquer une case confirmée dès la première capture exploitable après 80 ms ; elle continue jusqu’à la capture suivant 900 ms si aucune case n’est confirmée. Un clic transmis ne confirme pas l’apparition de la créature.

Avec l’ancien filtre de terrain, si `INVOCATION SCAN` indique `before_not_floor`, `floor` donne le nombre de pixels de sol reconnus sur le nombre inspecté, `core_misses` les défauts dans le cœur, `before_blue` le bleu déjà visible avant la sélection et `center_rgb` la teinte centrale avant le sort. De petites irrégularités limitées au bord sont permises, pas un cœur masqué ni un aperçu déjà bleu.

Dans cet ancien mode, la référence de sol accepte le sol clair et le vert tactique mesuré en jeu. Pour vérifier la sélection, commencez un tour sans aperçu déjà bleu : ce dernier reste volontairement exclu des cibles, même si un autre raccourci est transmis.

Si aucun des sorts d’invocation configurés ne produit de cible valide (par exemple faute de PA ou à la limite d’invocations), OsaFarm passe le tour après les essais bornés. Sans raccourci utilisable, il clique sur FIN DE TOUR après deux captures concordantes. Le journal `ACTION END TURN` indique l’envoi et `END TURN PHASE_CHANGED` la confirmation visuelle de la phase inactive. Le nombre de PA et la limite ne sont pas lus directement.

Calibrez la barre quand les invocations sont disponibles et leurs icônes en couleur. OsaFarm peut ignorer une icône nettement grisée par rapport à cette référence et passer le tour si tous les sorts restants sont grisés sur deux captures (`INVOCATION GREY`). Une simple différence de couleur ne suffit pas. Après un redimensionnement, recalibrez pour réactiver cette comparaison ; sinon les tentatives bornées restent le mode de secours.

Si FIN DE TOUR reste visible et actif pendant 1,2 s après l’envoi, un seul clic de secours est possible (`ACTION END TURN … retry=1`). La disparition du bouton annule cette relance.

Dans **Raccourcis → Ordre des invocations**, coche les emplacements à utiliser et déplace-les avec les flèches. Le rang 1 passe en premier, sauf si le sort est grisé ou a déjà été essayé. L’ordre est conservé pour la fenêtre sélectionnée pendant la session.

Dans **Raccourcis**, clique sur **Capturer et calibrer**, trace un rectangle autour des deux rangées de sorts sur l’image figée et vérifie la grille avant de valider. Les icônes doivent être en couleur sur la capture. Rien n’est envoyé au jeu et les Ctrl + clics dans le jeu ne sont pas nécessaires ; la méthode de la surcouche reste disponible. Réactive ensuite l’engagement si nécessaire.

Les raccourcis d’automatisation sont adressés à la fenêtre sélectionnée, sans exiger qu’elle soit au premier plan. Un envoi accepté ne garantit pas que le jeu traite la touche. Une fenêtre minimisée ne fournit pas de capture exploitable.

L’ancien filtre de terrain recherche un losange devenu bleu après le sort, sans exiger une teinte exacte. Il reconnaît aussi le dégradé vert de déplacement sur le sol olive. Sur un sol inconnu, il exige un cœur homogène et deux voisins de grille au sol similaire. Le journal distingue une case écartée (`INVOCATION SCAN`, `INVOCATION NO TARGET`) d’un clic envoyé (`INVOCATION TARGET`) ; `sent=true` ne confirme pas que Dofus a exécuté le sort.

Les entrées de version ci-dessous sont historiques. La vérification du comportement réel sur Windows 10/11 reste à faire pour les correctifs non publiés.

Sur le dégradé vert, le ciblage reconnaît aussi la transition vers le bleu en comparant les pixels correspondants. Le journal indique `transition` et `transition_core_misses` si la case est écartée.

Sur un sol hors palette, l’ancien filtre peut aussi s’appuyer sur deux voisins de grille sur des axes différents et sur un changement cohérent avec le centre du losange. Le journal indique alors les contrôles `grid_axes` et `coherent` en cas de rejet.

Pour isoler la détection du clic, ouvre **Raccourcis → Diagnostic des cases d’invocation** : mets en pause, sélectionne un sort dans Dofus sans le lancer, puis clique sur **Voir les cases détectées**. Les croix indiquent les candidats vus sur la capture seule, pas une validation de la cible en jeu. Fermer la capture ne réarme pas l’automatisation.

Correctif v0.3.4 : erreur E0502 signalee sous Windows, corrigee en detachant le libelle de la liste des fenetres. Recompilation a confirmer.

## Sessions
Chaque session possede sa fenetre, son worker de capture et son personnage en memoire. Le nom est editable manuellement ; les autres statistiques restent inconnues sans OCR. Seule la session selectionnee affiche son overlay. Les sessions ne sont pas sauvegardees. Compilation 0.4.0 a confirmer.

Version 0.4.1 : cartes de session, creation explicite et confirmation de fermeture. Compilation a confirmer.

Version 0.4.2 : commandes de capture cliquables sur le bandeau de la session selectionnee. Bandeau visible au survol. Compilation et clics Windows a verifier.

Version 0.4.3 : etat et chronometre actif par session sur le bandeau. Pause conserve le temps, arret remet a zero. Validation Windows en attente.

Version 0.4.4 : contour de la fenetre synchronise avec la couleur du logo selon l'etat. Validation Windows en attente.

Version 0.4.5 : bouton contextuel lecture/pause unique sur le bandeau ; arret dans application principale. Validation Windows en attente.

Version 0.4.6 : maintenir Ctrl pour garder le bandeau visible et utiliser le bouton lecture/pause. Masquage au survol sans Ctrl. Arret dans application principale. Validation Windows en attente.

## Diagnostic des entrées
Le diagnostic souris expose uniquement l'arrière-plan strict par PostMessage ou SendMessageTimeout, sans déplacement du curseur ni activation de la fenêtre. Coordonnées client, délai de trois secondes, F8 annule les tests différés. Il ne propose ni SendInput, ni activation temporaire, ni mode VM. Les tests clavier et UI Automation sont distincts ; une invocation UIA déjà lancée n'est pas annulable par F8. Les versions ci-dessous retracent des modes anciens, pas les options actuelles.

Version 0.5.1 : avertissement overlay avant et après test, erreurs Win32 et validation des fenêtres enfants pour SendInput. Réaction du jeu non confirmée.

Version 0.5.2 : armer le test dans Souris et entrées, viser dans le jeu puis appuyer sur ² ou F9. Cercle de ciblage pendant trois secondes. Compilation non vérifiée.

Version 0.5.3 : destinataire HWND sous le point au moment du clic, coordonnées enfant, classe et focus dans le journal. SendInput hors VM avec tentative de restauration du curseur. Compilation non vérifiée.

Version 0.5.4 : modes premier plan, arrière-plan strict (messages vers descendants HWND même masqués), activation temporaire (SendInput avec consentement et tentative de restauration du focus). Fenêtre minimisée refusée. Compilation et réaction du jeu non vérifiées.

Version 0.5.5 : test clavier I en arrière-plan, PostMessage ou SendMessage, délai 3 secondes et F8. Réaction et compilation à vérifier.

Version 0.5.6 : clavier ciblé via les dernières coordonnées souris, recherche HWND enfant et essai WM_CHAR séparé. Compilation et réaction non vérifiées.

Version 0.5.7 : arrière-plan strict seul dans le diagnostic, SendMessage par défaut, PostMessage disponible. Tests clavier retirés de l'interface après échec utilisateur ; utiliser les icônes du jeu. Compilation à vérifier.

Version 0.5.8 : interface diagnostic en cartes, état cible, progression du délai, journal copiable et effaçable. Moteur de clic inchangé. Compilation à vérifier.

Correctif v0.5.8 : compilation Windows réussie selon utilisateur ; type f32 explicite pour supprimer l'avertissement de compatibilité future. Recompilation à confirmer.

Version 0.5.9 : tests clavier I restaurés et exploration UI Automation via Windows PowerShell, invocation explicite par nom unique, worker avec délai maximal 15 s. Aucun focus demandé. F8 ne peut annuler une invocation UIA déjà lancée. Compilation et tests à confirmer.

Version 0.6.0 : profil de raccourcis AZERTY éditable dans Paramètres, 24 sorts, I/Y/Z renseignés, autres touches à confirmer. Configuration en mémoire, non reliée à l'émission clavier. PostMessage I validé par utilisateur en arrière-plan en v0.5.9.

Version 0.6.1 : paramètres en cartes adaptatives, recherche, catégories et deux barres de sorts distinctes. Compilation à vérifier.

Version 0.6.2 : correction du débordement des cartes de raccourcis, disposition verticale et largeur bornée. Rendu à confirmer.

Version 0.6.3 : raccourci C pour les caractéristiques, confirmé par utilisateur ; future ouverture du panneau pour OCR.

Version 0.6.4 : résolution du destinataire clavier Chromium sans ciblage préalable, refus si ambigu. Compilation et réaction à confirmer.

Version 0.6.5 : validation manuelle du test I PostMessage, bouton OK renvoyant I au même HWND pour fermer l'inventaire. Validation par session en mémoire, invalidation si cible indisponible. Compilation à confirmer.

Version 0.6.6 : bandeau de confirmation clavier persistant sur le jeu jusqu'à réponse ou annulation. Validation Windows à confirmer.

Version 0.6.7 : panneau clavier central interactif, test conditionné au focus du jeu, confirmation et fermeture I, possibilité de continuer sans validation. Compilation Windows à confirmer.

Version 0.6.8 : surveillance continue du focus de la session sélectionnée, pause de la capture et du chronomètre si perte de focus, reprise automatique si pause due au focus. Panneau central récurrent. Validation Windows à confirmer.

Version 0.6.9 : panneaux centraux arrondis, Segoe UI, icônes et carte de pause compacte. Rendu Windows à confirmer.

Version 0.7.0 : détection expérimentale du panneau Caractéristiques par couleurs et géométrie, contour turquoise en coordonnées client pendant observation. Ouvrir C manuellement. OCR non implémenté.

Version 0.7.1 : test dédié Vision/OCR, ouverture C après activation du jeu et validation clavier, contour expérimental avec proportions de référence. Compilation à confirmer.

Version 0.7.2 : recherche de régions bleues connexes, contour candidat orange 4 px. Validation réelle à effectuer.

Version 0.7.3 : capture écran de la zone client active pour diagnostiquer le décalage GDI. Les overlays peuvent apparaître dans la capture. Validation Windows requise.

Version 0.7.4 : exclusion de capture demandée pour le contour, zone morte de 6–8 px et maintien 450 ms en cas de perte brève. Validation Windows requise.

Version 0.7.5 : verrouillage des dimensions après cinq observations concordantes ; rejet des variations excessives, recalibration au changement de dimensions de capture ou redémarrage du worker. Validation Windows requise.

Version 0.7.6 : suppression du verrouillage permanent, retour au suivi v0.7.4 avec limitation des agrandissements brusques. Validation Windows requise.

Version 0.7.7 : notation des candidats selon le ratio 0,584 et ajustement intérieur à proportions constantes. Validation Windows requise.

Version 0.7.8 : période cible 16 ms en test vision, actualisation overlay après réception du dernier échantillon, seuil de déplacement 2 px. Fréquence réelle à mesurer sous Windows.

Version 0.7.9 : priorité spatiale au candidat suivi, raffinement local par contraste des bordures, confirmation des grands sauts sur trois observations et maintien 800 ms. Validation Windows requise.

Version 0.7.10 : fréquence cible du suivi adaptée au mode du moniteur du jeu, repli 60 Hz. Validation Windows requise.

Version 0.7.11 : filtre chromatique bleu-violet calibré sur deux captures et fermeture morphologique locale. Validation Windows requise.

Version 0.7.12 : recherche prioritaire du bandeau de titre et validation de la surface interne, avec ancien détecteur en secours. Validation Windows requise.

Version 0.8.0 : OCR expérimental du nom et des six caractéristiques, HUD et actualisation. Installer Tesseract OCR avec eng.traineddata et ajouter tesseract.exe au PATH. Fermer C avant actualisation si le panneau n'est pas détecté. Validation Windows requise.

Version 0.8.1 : correction de l'import egui dans le module OCR (E0433). Recompilation Windows requise.

Version 0.8.2 : HUD en cartes avec pictogrammes colorés, zones OCR élargies. Validation Windows requise.

Version 0.8.3 : bouton Actualiser sur le HUD, pictogrammes système Windows. Validation Windows requise.

## OCR v0.8.4
Lancer.cmd et Update-Test.cmd provisionnent automatiquement Tesseract 5.5.0 et le modèle anglais figé dans runtime/ocr/5.5.0. Internet nécessaire au premier lancement ; aucun PATH requis. Installation silencieuse NSIS, pouvant demander une élévation Windows. Les empreintes SHA256 du téléchargement et du modèle sont contrôlées. Validation Windows requise.

## OCR v0.8.5
Remplace le provisionnement v0.8.4 par une recherche locale puis installation winget de Tesseract 5.5.0.20241111 si nécessaire. Vérification version et langue eng, chemin enregistré sans PATH. Le modèle fourni par le paquet est utilisé ; son empreinte individuelle n'est plus verrouillée. Disponibilité du paquet et installation Windows à confirmer.

Version 0.8.6 : pictogrammes élémentaires originaux antialiasés, démarrage possible sans OCR et recherche supplémentaire via PATH. Validation Windows requise.

Version 0.8.7 : pictogrammes terre (montagne), air (vent) et sagesse (cerveau). Validation Windows requise.

Version 0.8.8 : test Vision et OCR déclenche la même actualisation que Personnage, avec rectangle de diagnostic ; seconde lecture des chiffres isolés ou illisibles (PSM 10), désaccord signalé comme inconnu.

Version 0.8.9 : zones OCR recalibrées sur panneau 462 × 792, valeurs espacées de 113 px à cette échelle, recadrage des glyphes et agrandissement adaptatif. Validation Windows requise.

Version 0.8.10 : contrôle topologique complémentaire des chiffres isolés 0 et 8 ; tests synthétiques ajoutés, non exécutés.

Version 0.8.11 : séparation du diagnostic visuel manuel et du test OCR complet, géométrie et résultats affichés. Moteur OCR inchangé.

Version 0.9.0 : bouton Combat auto en mode observation, envoi Z et lecture niveau/XP des bandeaux. Aucun clic automatique tant que l'ancrage n'est pas validé.

Version 0.9.1 : demande Combat auto conservée pendant une perte de focus ou de validation clavier ; reprise par nouvelle observation. Pause manuelle, arrêt, F8 ou second clic annulent la demande. Observation uniquement.

Version 0.9.2 : HUD compact trois colonnes, état farming et clavier intégrés, bouton contextuel. Validation visuelle Windows requise.

Version 0.9.3 : tiny-skia 0.11.4 pour les surfaces vectorielles du HUD ; texte GDI et fenêtres Win32 conservés. Validation Windows requise.

Version 0.9.4 : Combat auto démarre la session si nécessaire ; commande de diagnostic alternative dans Souris et entrées, état visible.

Version 0.9.5 : réaffichage de la validation clavier tant que la demande farming reste active ; test I explicite.

Version 0.9.6 : pression Z temporisée à 80 ms, attente visuelle 1,2 s et diagnostic explicite si aucun bandeau reconnu.

Version 0.9.7 : analyse des groupes, rectangles temporaires sur les lignes niveau/XP, meilleur en jaune, autres fiables en turquoise, lectures partielles en orange.

Version 0.9.8 : maintien Z 2,5 s jusqu’à la capture, relâchement avant OCR ; HUD masqué au survol sauf Ctrl.

Version 0.9.9 : capture après 350 ms, seuil OCR XP abaissé pour le texte coloré et résultats bruts dans Souris et entrées.

Version 0.10.0 : OCR numérique double lecture, normalisation des glyphes, diagnostic graphique des captures et masques dans Vision et OCR.

Version 0.10.1 : lecture des lignes complètes niveau et XP, hauteurs proportionnelles 20 % et 18,5 % de la largeur.

Version 0.10.2 : test manuel Z dans Vision et OCR, rectangles des candidats sans OCR ni validation clavier.

Version 0.10.3 : diagnostic continu sans dépendance à la touche Z, filtre chromatique élargi, dimensions et erreurs de capture affichées.

Version 0.10.4 : détection du bandeau entier par composantes chromatiques connexes, puis extraction des deux lignes pour OCR.

Version 0.10.5 : tableau des XP proposées par les deux lectures OCR, y compris les candidats non confirmés.

Version 0.11.0 : détection directe expérimentale des monstres noirs, rectangles et test de clic unique SendMessage depuis Farming. OCR conservé.

Version 0.11.1 : compteur permanent dans le bandeau et interrupteur d’engagement à clic unique, désarmé après émission.

Version 0.11.2 : reconnaissance expérimentale du placement par couleurs des cases et bouton vert, F1 unique après engagement OsaFarm et deux observations.

Version 0.11.3 : autorisation d’engagement persistante pendant le combat ; OFF suspend les actions. Reprise après combat en attente d’un détecteur de fin fiable.

Version 0.11.4 : validation clavier avant engagement ; aucun dialogue clavier pendant le combat verrouillé. F1 manuel si validation perdue.

Version 0.11.5 : détection expérimentale du résultat doré, Échap unique et reprise après disparition confirmée et présence de candidats.

Version 0.11.6 : détection du ruban doré multi-échelle et diagnostic du verrou de combat ; reprise de la recherche même sans monstre immédiatement visible.

Version 0.11.7 : HUD farming compact sans caractéristiques, confirmation manuelle de fin de combat avec désarmement, détection du résultat même hors verrou.

Version 0.11.8 : détection du résultat limitée au combat verrouillé et diagnostic des conditions bloquant l’engagement.

Version 0.11.9 : journal local osafarm-events.log à la racine du dépôt, événements d’action, changements d’état et rappel toutes les 10 secondes. Horodatage Unix UTC. Fichier ignoré par Git.

Version 0.11.10 : Échap interdit pendant placement et avant cinq secondes après F1 ; confirmation OCR VICTOIRE en arrière-plan obligatoire.

Version 0.11.11 : attente du chargement noir et de quatre captures non noires avant reprise. Journal MAP_LOADING / MAP_STABLE.

Version 0.11.12 : reprise alternative après écran noir observé en combat, carte stabilisée et trois observations avec monstres, sans placement ni indice visuel de résultat.

Version 0.11.13 : délai minimal de cinq secondes après Échap transmis, reprise sans écran noir si résultat disparu et captures valides.

Version 0.12.0 : huit boutons Inv. ON/OFF sur le HUD, sélection indépendante par session. Configuration uniquement ; aucun lancement de sort automatique.

Version 0.12.1 : 24 emplacements et raccourcis issus du profil existant, sélection par session. Aucun envoi automatique.

Version 0.12.2 : grille compacte, calibration F9 aux deux coins, miniatures capturées en mémoire. F8 annule.

Version 0.12.3 : survol masque les panneaux sauf Ctrl ; calibration Ctrl + clic aux deux coins, journal des points.

Version 0.12.4 : correction des indices du HUD et quadrillage de calibration sur la barre originale lorsque Ctrl est maintenu.

## Invocation automatique expérimentale (main, après 0.12.4)
- Sélection par le raccourci de l'emplacement coché, attente 800 ms, comparaison des pixels bleus avant/après, clic candidat, attente 1500 ms. La calibration fournit les miniatures et le quadrillage de repérage, pas le raccourci.
- Détection du tour visuelle uniquement ; OCR du tour, confirmation de réussite, double calibration et passage automatique non implémentés.
- Compilation et validation Windows non effectuées. Utilisation expérimentale uniquement.


## Correctif engagement et combat
Réinitialisation à l'armement, priorité au HUD de tour, récupération d'un combat déjà commencé, délai de confirmation de 12 secondes avec désarmement si échec, calibration combat indépendante du verrou d'engagement. Compilation et validation Windows non effectuées.
